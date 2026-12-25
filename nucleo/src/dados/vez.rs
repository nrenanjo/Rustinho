//! A vez do balcão (0.9.20): um trabalho de fundo nunca faz uma venda esperar até ser recusada.
//!
//! O banco deixa um só gravar por vez, e quem está no balcão espera poucos segundos por essa vez. Quase tudo que roda por
//! trás grava em milésimos, mas grava uma vez atrás da outra (os lotes que chegam de outro caixa): antes de cada vez,
//! deixa passar quem já está à espera, que senão podia nunca achar a vez livre. E o que é grande e só pode entrar inteiro
//! (uma tabela de preço de milhares de peças vinda de outro caixa) pergunta aqui, enquanto grava, se alguém do balcão está
//! à espera. Se está há tempo demais, desfaz o que fez, deixa passar e tenta de novo depois.
//!
//! O balcão não precisa saber disso: cada pedido dele (`Servico::chamar`) só diz que começou e que acabou.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use rusqlite::Connection;

/// Quanto o trabalho de fundo espera pelo pedido que já está no balcão, antes de cada gravação. Quem espera pelo banco
/// olha de novo a cada décimo de segundo: dá para passar várias vezes. Um pedido mais demorado do que isso (um relatório)
/// não para a troca.
const DEIXAR_PASSAR: Duration = Duration::from_secs(1);

struct Pedido {
    numero: u64,
    banco: String,
    linha: ThreadId,
    desde: Instant,
}

static PEDIDOS: Mutex<Vec<Pedido>> = Mutex::new(Vec::new());

/// Um pedido do balcão em andamento (até ser solto).
pub(crate) struct NoBalcao(u64);

impl Drop for NoBalcao {
    fn drop(&mut self) {
        PEDIDOS.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| p.numero != self.0);
    }
}

/// O arquivo da conexão, como o SQLite o conhece (o mesmo em todas as conexões dele). `None`: banco em memória, que só
/// tem uma conexão.
fn banco(conn: &Connection) -> Option<&str> {
    conn.path().filter(|c| !c.is_empty())
}

/// Começou um pedido de quem está no balcão, neste banco.
pub(crate) fn no_balcao(conn: &Connection) -> Option<NoBalcao> {
    static PROXIMO: AtomicU64 = AtomicU64::new(1);
    let numero = PROXIMO.fetch_add(1, Ordering::Relaxed);
    let banco = banco(conn)?.to_string();
    let pedido = Pedido { numero, banco, linha: std::thread::current().id(), desde: Instant::now() };
    PEDIDOS.lock().unwrap_or_else(|e| e.into_inner()).push(pedido);
    Some(NoBalcao(numero))
}

/// Quem trabalha no fundo olha daqui para o balcão do seu banco.
#[derive(Clone)]
pub(crate) struct Balcao {
    pub(crate) banco: String,
    eu: ThreadId,
}

impl Balcao {
    /// `None`: banco em memória, sem balcão.
    pub(crate) fn de(conn: &Connection) -> Option<Balcao> {
        Some(Balcao { banco: banco(conn)?.to_string(), eu: std::thread::current().id() })
    }

    /// Há quanto tempo o balcão está à espera. O pedido desta mesma linha de execução não conta: é ele que está
    /// trabalhando.
    pub(crate) fn espera(&self) -> Option<Duration> {
        let pedidos = PEDIDOS.lock().unwrap_or_else(|e| e.into_inner());
        pedidos.iter().filter(|p| p.linha != self.eu && p.banco == self.banco).map(|p| p.desde.elapsed()).max()
    }

    /// Antes de o trabalho de fundo começar a gravar: quem já está no balcão passa primeiro.
    pub(crate) fn deixar_passar(&self) {
        let prazo = DEIXAR_PASSAR;
        #[cfg(test)]
        let prazo = prazo * no_teste::alguem_espera(self);
        let ate = Instant::now() + prazo;
        while self.espera().is_some() && Instant::now() < ate {
            std::thread::sleep(Duration::from_millis(2));
            #[cfg(test)]
            no_teste::continua_a_espera();
        }
    }
}

/// Para os testes acompanharem a vez sem depender da pressa do computador.
#[cfg(test)]
pub(crate) mod no_teste {
    use std::cell::RefCell;

    thread_local! {
        /// Nesta linha de execução: o que fazer quando o trabalho de fundo encontra alguém à espera, antes de gravar. Quem
        /// pede isto diz quando o balcão acabou (soltando o `NoBalcao`): o prazo fica muito maior (mas sem prazo nenhum
        /// continua não havendo espera).
        pub(crate) static AO_ESPERAR: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) };
        /// E a cada vez que ele olha de novo, e o balcão ainda não acabou.
        pub(crate) static CONTINUA: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) };
    }

    /// Avisa quem está à escuta. Devolve quantas vezes maior fica o prazo.
    pub(super) fn alguem_espera(balcao: &super::Balcao) -> u32 {
        AO_ESPERAR.with(|g| match &mut *g.borrow_mut() {
            Some(avisar) if balcao.espera().is_some() => {
                avisar();
                600
            }
            _ => 1,
        })
    }

    pub(super) fn continua_a_espera() {
        CONTINUA.with(|g| {
            if let Some(avisar) = &mut *g.borrow_mut() {
                avisar();
            }
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Quem está no balcão ganha mesmo o tempo dele: o trabalho de fundo espera até ele acabar ou até o prazo, que dá para
    /// quem olha o banco a cada décimo de segundo passar várias vezes. Sem ninguém, não espera. (Só se mede o mínimo: um
    /// computador lento espera mais, nunca menos.)
    #[test]
    fn o_trabalho_de_fundo_espera_por_quem_ja_esta_no_balcao() {
        let banco = "banco-do-teste-da-vez".to_string();
        let balcao = Balcao { banco: banco.clone(), eu: std::thread::current().id() };
        let de_outra_linha = std::thread::spawn(|| std::thread::current().id()).join().unwrap();
        let pedido = |numero| Pedido { numero, banco: banco.clone(), linha: de_outra_linha, desde: Instant::now() };
        PEDIDOS.lock().unwrap().push(pedido(u64::MAX));
        let _sai = NoBalcao(u64::MAX);
        let comeco = Instant::now();
        balcao.deixar_passar();
        assert!(comeco.elapsed() >= Duration::from_millis(500), "não esperou: {:?}", comeco.elapsed());
        assert!(balcao.espera().is_some(), "e segue adiante com o balcão ainda ocupado: um relatório não para a troca");
    }
}
