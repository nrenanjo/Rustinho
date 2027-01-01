//! Escrita exclusiva da lembrança de pesquisa. Cada edição entra inteira na
//! ordem da janela. Só o fim do COMMIT permite confirmar a edição à tela.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, OnceLock, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OpenFlags, TransactionBehavior};

use crate::erro::Resultado;
use crate::recuperacao::lembranca::{Atendente, Pedido};

type Concluir = Box<dyn FnOnce(bool) + Send>;
struct Edicao {
    pedido: Arc<Pedido>,
    concluir: Concluir,
}

pub(super) struct Gravador {
    // A leitura de uma nova visita pode enxergar o texto em trânsito sem
    // drenar a fila ou considerar a gravação confirmada.
    ultimas: HashMap<String, Weak<Pedido>>,
    fechando: Arc<OnceLock<Instant>>,
    enviar: Option<Sender<Edicao>>,
    tarefa: Option<JoinHandle<()>>,
}

impl Gravador {
    pub(crate) fn abrir(caminho: PathBuf, dispositivo: String, pessoa: String) -> Option<Self> {
        let (enviar, fila) = mpsc::channel::<Edicao>();
        let fechando = Arc::new(OnceLock::<Instant>::new());
        let fim = fechando.clone();
        let tarefa = thread::Builder::new()
            .name("rustinho-lembranca".into())
            .spawn(move || {
                let mut conexao = None;
                let mut desistiu = false;
                for edicao in fila {
                    if desistiu {
                        (edicao.concluir)(false);
                        continue;
                    }
                    let ok = loop {
                        let gravar = || -> Resultado<bool> {
                            let conn = match &mut conexao {
                                Some(conn) => conn,
                                None => conexao.insert(abrir(&caminho)?),
                            };
                            // Entre duas teclas, uma venda que já espera tem a vez.
                            // Na saída a própria janela está aguardando o fim da fila.
                            if fim.get().is_none() {
                                if let Some(balcao) = crate::dados::vez::Balcao::de(conn) {
                                    balcao.deixar_passar();
                                }
                            }
                            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
                            if !crate::usuarios::buscar(&tx, &pessoa)?.ativo {
                                return Ok(false);
                            }
                            let servico = Atendente {
                                conn: &tx,
                                dispositivo: &dispositivo,
                                usuario: Some(&pessoa),
                                modo_seguro: false,
                            };
                            let resposta = servico.guardar(&edicao.pedido)?;
                            if resposta["guardado"] != true {
                                return Ok(false);
                            }
                            tx.commit()?;
                            Ok(true)
                        };
                        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(gravar)) {
                            Ok(Ok(ok)) => break ok,
                            Ok(Err(crate::erro::Erro::Banco(e)))
                                if matches!(
                                    e.sqlite_error_code(),
                                    Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked)
                                ) =>
                            {
                                // A mesma edição permanece na frente. Na saída, toda a fila
                                // compartilha o prazo de espera, sem somar um por tecla.
                                if fim.get().is_some_and(|inicio| inicio.elapsed() >= Duration::from_secs(5)) {
                                    crate::registro::anotar("busca: banco ocupado ao fechar a fila");
                                    desistiu = true;
                                    break false;
                                }
                                thread::sleep(Duration::from_millis(10));
                            }
                            _ => {
                                conexao = None;
                                crate::registro::anotar("busca: falha ao guardar a edição");
                                break false;
                            }
                        }
                    };
                    // A confirmação apenas enfileira o sinal. A janela pode estar
                    // aguardando o término da última gravação antes de sair.
                    drop(edicao.pedido);
                    (edicao.concluir)(ok);
                }
            })
            .ok()?;
        Some(Self { ultimas: HashMap::new(), fechando, enviar: Some(enviar), tarefa: Some(tarefa) })
    }

    pub(crate) fn pendente(&self, tela: &str) -> Option<Arc<Pedido>> {
        self.ultimas.get(tela.trim())?.upgrade()
    }

    pub(crate) fn aguardar(&self, prazo: Duration) -> bool {
        let inicio = Instant::now();
        while self.ultimas.values().any(|p| p.strong_count() != 0) {
            if inicio.elapsed() >= prazo {
                return false;
            }
            thread::sleep(Duration::from_millis(1));
        }
        true
    }

    pub(crate) fn enviar(&mut self, pedido: Pedido, concluir: Concluir) -> bool {
        let pedido = Arc::new(pedido);
        self.ultimas.retain(|_, p| p.strong_count() != 0);
        self.ultimas.insert(pedido.tela.trim().to_owned(), Arc::downgrade(&pedido));
        self.enviar.as_ref().is_some_and(|tx| tx.send(Edicao { pedido, concluir }).is_ok())
    }
}

impl Drop for Gravador {
    fn drop(&mut self) {
        // Fechar o canal deixa a tarefa consumir as edições restantes. Ao
        // voltar, a conexão já fechou e não há escrita tardia nesse banco.
        let _ = self.fechando.set(Instant::now());
        self.enviar.take();
        if let Some(tarefa) = self.tarefa.take() {
            if tarefa.join().is_err() {
                crate::registro::anotar("busca: falha ao fechar a fila de gravação");
            }
        }
    }
}

fn abrir(caminho: &std::path::Path) -> Resultado<Connection> {
    let c = Connection::open_with_flags(caminho, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    c.busy_timeout(Duration::from_millis(100))?;
    c.pragma_update(None, "foreign_keys", true)?;
    c.pragma_update(None, "synchronous", "FULL")?;
    crate::banco::registrar_funcoes(&c)?;
    Ok(c)
}
