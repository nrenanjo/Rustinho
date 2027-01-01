//! Ponte entre as telas (QML) e o núcleo em Rust.
//!
//! As telas chamam `Sistema.chamar("comando", "{...json...}")` e recebem a
//! resposta em JSON. Toda a lógica fica no núcleo (`rustinho_nucleo`).
//!
//! Funções demoradas (0.9.15): `Sistema.chamarDemorado(...)` roda o comando
//! numa tarefa à parte e avisa no sinal `terminou(pedido, resposta)`; a tela
//! mostra a espera com a barra andando. Enquanto isso, qualquer outra
//! chamada responde "aguarde" na hora, sem esperar (a janela nunca trava e
//! nada roda duas vezes). A abertura do banco (que pode atualizar a
//! estrutura) também roda assim: `abrirEmSegundoPlano()` e o sinal `aberto`.
//!
//! Consultas fora da linha da janela (dev.3.3, passo 7.6): `Sistema.consultar(
//! canal, comando, dados)` devolve o número do pedido na hora, e a resposta
//! chega no sinal `consultado(canal, pedido, resposta)`. Só as leituras da
//! lista do núcleo (`api::CONSULTAS_FORA_DA_JANELA`); a tarefa de leitura e a
//! regra "a última vence" são do núcleo (`consulta::Leitor`).

#[cxx_qt::bridge]
pub mod qobject {
    extern "Rust" {
        fn rustinho_tecla_ou_mouse();
        type PedidoCartao;
        fn rustinho_liberar_cartao(pedido: &mut PedidoCartao) -> bool;
        fn rustinho_publicar_cartao(pedido: &mut PedidoCartao, entrega: &EntregaDoCartao) -> bool;
    }

    #[cfg(not(windows))]
    extern "Rust" {
        type SessaoPdf;
        fn rustinho_impressao_vigente(sessao: &mut SessaoPdf, restante_ms: i32) -> bool;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("rustinho/cpp/pdf.h");
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
        fn rustinho_gerar_pdf(html: &QString, caminho: &QString) -> QByteArray;
        fn rustinho_abrir_arquivo(caminho: &QString) -> bool;
        fn rustinho_pdf_de_etiquetas(json: &QString) -> QByteArray;
        #[cfg(windows)]
        fn rustinho_imprimir_html(html: &QString) -> bool;
        #[cfg(windows)]
        fn rustinho_imprimir_etiquetas(json: &QString) -> bool;

        include!("rustinho/cpp/janela.h");
        fn rustinho_preparar_janela();
        fn rustinho_desenhar_sem_placa() -> bool;
        fn rustinho_arquivo_local(endereco: &QString) -> QString;
        fn rustinho_identidade_do_computador() -> QString;
        fn rustinho_movimento_reduzido_sistema() -> bool;

        include!("rustinho/cpp/coleta.h");
        fn rustinho_preparar_coleta();

        include!("rustinho/cpp/print.h");
        type EntregaDoCartao;
        fn rustinho_entregar_e_esperar(entrega: &EntregaDoCartao) -> bool;
        #[cfg(windows)]
        fn rustinho_mesmo_arquivo(antes: usize, agora: usize) -> bool;
        #[cfg(not(windows))]
        fn rustinho_pdf_inalterado(
            fd: i32,
            tamanho: u64,
            segundos: i64,
            nanos: i64,
            mudanca: i64,
            mudanca_nanos: i64,
        ) -> bool;
        #[cfg(not(windows))]
        fn rustinho_enviar_verificado(pdf: &QByteArray, espera_ms: i32, sessao: &mut SessaoPdf) -> i32;
        fn rustinho_salvar_cartao(caminho: &QString, dados: &[u8], pedido: &mut PedidoCartao) -> i32;
        fn rustinho_receber_png() -> i32;
        fn rustinho_aceitar_pdf() -> bool;
        fn rustinho_sair_ja(codigo: i32);
        fn rustinho_salvar_pdf(caminho: &QString, pdf: &QByteArray) -> bool;
        fn rustinho_nomear_pdf(temporario: &QString, destino: &QString) -> bool;
        fn rustinho_excluir_da_captura(ligar: bool) -> bool;
    }

    extern "RustQt" {
        /// Objeto único, visível em todas as telas como `Sistema`.
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type Sistema = super::SistemaRust;

        /// Executa um comando do núcleo e devolve a resposta em JSON.
        #[qinvokable]
        fn chamar(self: Pin<&mut Self>, comando: &QString, dados: &QString) -> QString;

        /// Gera o PDF A4 (venda, orçamento ou caixa) e abre ou imprime.
        /// Devolve o número. A resposta vem em terminou, vazia se a sessão mudou.
        #[qinvokable]
        fn imprimir(self: Pin<&mut Self>, tipo: &QString, id: &QString) -> i32;

        /// Arquivo escolhido na tela → caminho que o núcleo consegue abrir.
        /// No Android, o "content://" vira uma cópia na pasta do app.
        #[qinvokable]
        fn arquivo_local(self: &Self, endereco: &QString) -> QString;

        /// Conferências locais, sem abrir a loja nem disputar o serviço a cada tecla.
        #[qinvokable]
        fn conferir_campo(self: &Self, tipo: &QString, texto: &QString) -> bool;

        #[qinvokable]
        fn sugerir_vale(self: &Self, saldo: &QString, total: &QString) -> QString;

        /// Roda um comando demorado numa tarefa à parte. Devolve o número do
        /// pedido (0 = não começou: já há outro rodando).
        #[qinvokable]
        fn chamar_demorado(self: Pin<&mut Self>, comando: &QString, dados: &QString) -> i32;

        /// Cancela o aperto daquela abertura antes de aplicar o resultado.
        #[qinvokable]
        fn cancelar_aperto(self: Pin<&mut Self>, pedido: i32);

        /// Um comando demorado terminou.
        #[qsignal]
        fn terminou(self: Pin<&mut Self>, pedido: i32, resposta: QString);

        /// Uma consulta (só leitura) fora da linha da janela (7.6). Devolve o
        /// número do pedido na hora; a resposta chega em `consultado`. No mesmo
        /// canal, a última vence: um pedido mais velho não responde.
        #[qinvokable]
        fn consultar(self: Pin<&mut Self>, canal: &QString, comando: &QString, dados: &QString) -> i32;

        /// R8. Grava cada edição sem ocupar a janela ou a fila de consultas.
        #[qinvokable]
        fn guardar_busca(self: Pin<&mut Self>, dados: &QString) -> i32;

        #[qsignal]
        fn memorizou(self: Pin<&mut Self>, pedido: i32, ok: bool, ms: i32);

        /// A resposta de uma consulta (o mesmo JSON do `chamar`).
        #[qsignal]
        fn consultado(self: Pin<&mut Self>, canal: QString, pedido: i32, resposta: QString);

        /// Há um comando demorado (ou a abertura do banco) rodando.
        #[qinvokable]
        fn ocupado(self: &Self) -> bool;

        /// O que está sendo feito agora (para a tela de espera).
        #[qinvokable]
        fn fazendo(self: &Self) -> QString;

        /// 024 T011: quantos XMLs da importação já foram lidos, em JSON: `{"lidos":36,"total":48}`. `total` nulo: ainda
        /// não se sabe quantos são. Vazio: nenhuma leitura. Responde também com o programa ocupado lendo.
        #[qinvokable]
        fn leitura_dos_xmls(self: &Self) -> QString;

        /// 024 T118: ninguém mais espera pela prévia que está sendo lida (a pessoa mudou uma escolha ou voltou). Ela para
        /// no arquivo em que está; o cadastro em andamento nunca para.
        #[qinvokable]
        fn largar_previa_dos_xmls(self: &Self);

        /// Abre o banco numa tarefa à parte (pode atualizar a estrutura de um
        /// banco antigo, com cópia e conferência). Avisa em `aberto`.
        #[qinvokable]
        fn abrir_em_segundo_plano(self: Pin<&mut Self>);

        /// O banco abriu ("" = deu certo; senão, o erro).
        #[qsignal]
        fn aberto(self: Pin<&mut Self>, erro: QString);

        /// Depois de uma atualização da estrutura que falhou (o banco de
        /// antes já voltou): libera uma nova tentativa ao abrir de novo.
        #[qinvokable]
        fn tentar_atualizacao_de_novo(self: Pin<&mut Self>) -> bool;

        /// 010 (T009b, M-30): a abertura recusou a loja deste computador por ser de antes da Beta.
        #[qinvokable]
        fn loja_de_antes_da_beta(self: &Self) -> bool;

        /// 010 (T024b, N-1): a abertura recusou porque a atualização dos dados falhou (o banco de antes voltou).
        #[qinvokable]
        fn atualizacao_falhou(self: &Self) -> bool;

        /// 010 (T024b, AQ-14): a abertura recusou porque os dados são de uma versão mais nova do Rustinho.
        #[qinvokable]
        fn dados_de_versao_mais_nova(self: &Self) -> bool;

        /// 010 (T024b, AQ-1): esquece o erro guardado da abertura, para a próxima abrir de novo. `false` = não há o
        /// que esquecer (o banco já abriu, a recusa é a da loja de antes da Beta, ou outra operação está rodando).
        #[qinvokable]
        fn tentar_abrir_de_novo(self: Pin<&mut Self>) -> bool;

        /// 010 (T009b, M-30): guarda a loja de antes da Beta (sem mudança, em "lojas-guardadas") numa tarefa à parte,
        /// para a próxima abertura começar uma loja nova. `false` = não começou (outra operação rodando, ou a loja
        /// não é de antes da Beta). Avisa em `guardou`.
        #[qinvokable]
        fn comecar_loja_nova(self: Pin<&mut Self>) -> bool;

        /// A loja antiga foi guardada ("" = deu certo; senão, o erro) e o nome da pasta onde ficou.
        #[qsignal]
        fn guardou(self: Pin<&mut Self>, erro: QString, pasta: QString);

        /// Preferência de movimento reduzido do sistema operacional (P6 / MG-8).
        #[qinvokable]
        fn movimento_reduzido_sistema(self: &Self) -> bool;

        #[qinvokable]
        fn olho_restante_ms(self: &Self) -> i32;

        #[qinvokable]
        fn cobrir_olho(self: &Self);

        /// 016 T089: anota no registro técnico o desenho da janela (o número da api do Qt).
        #[qinvokable]
        fn anotar_desenho(self: &Self, api: i32);

        /// 016 T024 (D17): o nome sugerido no diálogo do Print, `Rustinho-<AAAA-MM-DD>.png`, pelo `geradoEm`.
        #[qinvokable]
        fn nome_do_print(self: &Self, gerado_em: &QString) -> QString;

        /// 016 T024 (D17, D31): grava o cartão do código no endereço escolhido no diálogo. Antes, confere o destino:
        /// a pasta das cópias recusa; nuvem ou rede pedem `mesmo_assim`. Devolve JSON {situacao: "salvo" | "copias" |
        /// "nuvem" | "outro_lugar" | "erro", erro}; o erro é uma frase simples, sem caminho. Em "outro_lugar" o
        /// diálogo abre de novo; em "erro" (desenho que não saiu, serviço ocupado) a escolha acaba.
        /// R2.8: a conferência e a gravação rodam fora da linha da janela. Aqui volta a recusa ou a pergunta que saiu
        /// na hora, ou {situacao: "salvando", pedido}: a resposta desse pedido chega no sinal `salvou`.
        #[qinvokable]
        fn salvar_cartao_do_codigo(
            self: Pin<&mut Self>,
            endereco: &QString,
            dados: &QString,
            mesmo_assim: bool,
        ) -> QString;

        /// Só desiste do cartão deste pedido e antes da autorização definitiva.
        #[qinvokable]
        fn desistir_cartao(self: &Self, pedido: i32) -> bool;

        /// A resposta de um "salvando" do `salvar_cartao_do_codigo` (o mesmo JSON), uma vez por pedido.
        #[qsignal]
        fn salvou(self: Pin<&mut Self>, pedido: i32, resposta: QString);

        /// 016 T024 (D18, S-17): no Windows, tira (ou devolve) a janela das capturas enquanto o código está à vista.
        #[qinvokable]
        fn excluir_da_captura(self: &Self, ligar: bool) -> bool;

        /// 016 T024 (S-13): só no build de teste, o próximo destino dado por `--teste-destino-salvar=<a>|<b>|…` (o
        /// endereço `file://`, ou "cancelar"); acabada a lista, "cancelar". No programa da loja, sempre "" (o diálogo
        /// de verdade abre).
        #[qinvokable]
        fn destino_de_teste_do_print(self: Pin<&mut Self>) -> QString;

        #[qinvokable]
        fn esquecer_destino_cartao(self: &Self);

        /// 016 T024 (T-21): só no build de teste, quantas vezes o cartão foi desenhado para gravar; -1 no da loja.
        #[qinvokable]
        fn desenhos_do_print(self: &Self) -> i32;
    }

    impl cxx_qt::Threading for Sistema {}
}

use core::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use rustinho_nucleo::Servico;

type Guardado = Arc<Mutex<Option<Result<Servico, String>>>>;

/// Guarda o serviço do núcleo (aberto na primeira chamada ou em segundo plano).
#[derive(Default)]
pub struct SistemaRust {
    servico: Guardado,
    /// Um comando demorado (ou a abertura) está rodando.
    ocupado: Arc<AtomicBool>,
    aperto_em_curso: Arc<AtomicBool>,
    pedido_aperto: Option<i32>,
    impressoes: std::collections::VecDeque<ImpressaoPronta>,
    aperto_pronto: Option<(i32, Result<rustinho_nucleo::api::ConclusaoDeAperto, String>, Liberacao)>,
    pedidos: i32,
    /// R2.8 (R7): o lugar da última pergunta da nuvem ou da rede. O "Salvar aqui mesmo assim" só vale para ele.
    print_perguntado: Arc<Mutex<Option<ConfirmacaoDoPrint>>>,
    /// 016 T024: quantos destinos de teste do Print já foram entregues (só no build de teste).
    #[cfg(feature = "build-de-teste")]
    print_destinos_usados: usize,
}

/// 016 T024 (T-21): os desenhos do cartão para gravar, contados só no build de teste.
static DESENHOS_DO_PRINT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// O caminho não serve para gravar (relativo ou de rede): o cartão nem é desenhado. Os outros resultados são do print.h.
pub const PRINT_CAMINHO_INVALIDO: i32 = 1;

/// 016 T024 (D17, D31): as frases do Print para a tela (sem caminho nem detalhe técnico).
const PRINT_ERRO_GRAVAR: &str = "Não deu para salvar a imagem aí. Escolha outro lugar.";
const PRINT_ERRO_LUGAR: &str = "Esse lugar não serve para salvar a imagem. Escolha uma pasta deste computador.";
const PRINT_ERRO_DESENHO: &str = "Não deu para montar a imagem. O código continua na tela: anote no papel.";
const PRINT_ERRO_OCUPADO: &str = "Não deu para salvar agora. Toque em Print de novo.";

/// T099 (Astra #10, rev36 m6): as pastas das cópias para o Print, ou `None` quando não se sabe (sem serviço aberto, ou
/// o ajuste das cópias que não se lê). Com `None` o Print não grava.
fn pastas_para_o_print(s: &Option<Result<Servico, String>>) -> Option<Vec<std::path::PathBuf>> {
    match s {
        Some(Ok(servico)) => servico.pastas_das_copias().ok(),
        _ => None,
    }
}

/// 016 T024 (revisão 32, achado 4): lê o que a trava guarda sem prender a linha da janela. Tenta `tentativas` vezes,
/// com 10 ms entre uma e outra; com a trava ocupada até o fim, devolve `None`, e quem chama recusa. A trava
/// envenenada (um pânico de outra linha com ela presa) é recuperada, como no resto do app (revisão 36, m3): senão o
/// Print ficaria recusado para sempre, e o "Toque em Print de novo" nunca se cumpriria.
fn ler_sem_esperar<T, R>(m: &Mutex<T>, tentativas: u32, ler: impl Fn(&T) -> R) -> Option<R> {
    for i in 0..tentativas {
        match m.try_lock() {
            Ok(g) => return Some(ler(&g)),
            Err(std::sync::TryLockError::Poisoned(e)) => return Some(ler(&e.into_inner())),
            Err(std::sync::TryLockError::WouldBlock) => {}
        }
        if i + 1 < tentativas {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    None
}

/// O texto com o código (o JSON do cartão) que passa para a outra linha: apagado da memória ao sair de cena (D18, S-15).
struct Segredo(Vec<u8>);

impl Drop for Segredo {
    fn drop(&mut self) {
        self.0.fill(0);
        std::hint::black_box(&mut self.0);
    }
}

/// O que o Print recebe da tela, para conferir e gravar fora da linha da janela.
struct ConfirmacaoDoPrint {
    lugar: crate::print::Lugar,
    sessao: Arc<Vinculo>,
    nuvem: bool,
    substituir: bool,
}

struct PedidoDoPrint {
    endereco: String,
    dados: Segredo,
    mesmo_assim: bool,
    perguntado: Arc<Mutex<Option<ConfirmacaoDoPrint>>>,
    sessao: Arc<Vinculo>,
    guardado: Guardado,
}

impl PedidoDoPrint {
    /// D31 e R7: o destino, resolvido uma vez. Devolve o lugar conferido (None se a pasta não abre) e os dados, ou a
    /// resposta para a tela quando não é para gravar.
    fn conferir(self) -> Result<(Option<crate::print::Lugar>, Segredo, crate::print::Destino), String> {
        use crate::print::Destino;
        #[cfg(feature = "build-de-teste")]
        if self.mesmo_assim {
            crate::teste_cartao::pausa("trocado");
        } else {
            crate::teste_cartao::pausa("aceite");
        }
        let Some(caminho) =
            crate::print::caminho_do_endereco(&self.endereco).filter(|c| crate::print::caminho_aceito(c))
        else {
            return Err(resposta_do_print("outro_lugar", PRINT_ERRO_LUGAR));
        };
        // A pasta das cópias vem do núcleo. Tenta por até ~200 ms e, com o serviço ainda ocupado por outra operação,
        // recusa e pede para tentar de novo. Na dúvida, não grava (revisão 32, achado 4: a pasta das cópias é "não
        // grava", D31). T099 (Astra #10, rev36 m6): sem serviço aberto, ou com o ajuste das cópias que não se lê,
        // também não grava (antes a escolha seguia sem saber nem a pasta padrão).
        let Some(Some(copias)) = ler_sem_esperar(&self.guardado, 20, pastas_para_o_print) else {
            return Err(resposta_do_print("erro", PRINT_ERRO_OCUPADO));
        };
        let montagens = std::fs::read_to_string("/proc/self/mountinfo").ok();
        let ambiente = |v: &str| std::env::var_os(v);
        let caminho = std::path::PathBuf::from(caminho);
        let (destino, atual) = crate::print::conferir_destino(&caminho, &copias, &ambiente, montagens.as_deref());
        let anterior = self.perguntado.lock().unwrap_or_else(|e| e.into_inner()).take();
        if destino == Destino::DasCopias {
            return Err(resposta_do_print("copias", ""));
        }
        let Some(mut lugar) = atual else {
            // P10: a tentativa local passa pelo desenho e pela mesma resposta
            // de falha do gravador. Sem pasta aberta não há nome para entregar.
            if destino == Destino::Comum && !self.mesmo_assim {
                return Ok((None, self.dados, destino));
            }
            return Err(resposta_do_print("outro_lugar", PRINT_ERRO_GRAVAR));
        };
        // O diálogo nativo indica o nome. Só depois de identificar o arquivo
        // real pedimos para substituí-lo. A resposta não vale para outro
        // arquivo que ocupe o nome durante a pergunta ou para uma nova sessão.
        let mut nuvem = false;
        let mut substituir = false;
        if self.mesmo_assim && anterior.as_ref().is_none_or(|a| a.lugar.real() != lugar.real()) {
            // A pergunta da nuvem pode ser refeita para outra nuvem. A
            // confirmação de troca nunca se transforma em uma escolha nova.
            let perguntar_de_novo = destino == Destino::NuvemOuRede && anterior.as_ref().is_none_or(|a| !a.substituir);
            if !perguntar_de_novo {
                return Err(resposta_do_print("outro_lugar", PRINT_ERRO_GRAVAR));
            }
        }
        if let Some(aceite) = anterior.filter(|a| self.mesmo_assim && a.lugar.real() == lugar.real()) {
            if aceite.lugar.para_gravar().is_none() || !vigente(&self.guardado, &aceite.sessao) {
                return Err(resposta_do_print("outro_lugar", PRINT_ERRO_GRAVAR));
            }
            lugar = aceite.lugar;
            nuvem = aceite.nuvem;
            substituir = aceite.substituir;
        }
        let perguntar_nuvem = destino == Destino::NuvemOuRede && !nuvem;
        let perguntar_troca = lugar.existe() && !substituir;
        if perguntar_nuvem || perguntar_troca {
            let confirmacao = ConfirmacaoDoPrint {
                lugar,
                sessao: self.sessao,
                nuvem: nuvem || perguntar_nuvem,
                substituir: substituir || (!perguntar_nuvem && perguntar_troca),
            };
            *self.perguntado.lock().unwrap_or_else(|e| e.into_inner()) = Some(confirmacao);
            return Err(resposta_do_print(if perguntar_nuvem { "nuvem" } else { "substituir" }, ""));
        }
        Ok((Some(lugar), self.dados, destino))
    }
}

fn sessao_para_cartao(guardado: &Guardado, dados: &str) -> Option<Vinculo> {
    // Como em ler_sem_esperar, só recusar a trava ocupada. Depois de um
    // erro de outra tarefa é preciso reconferir a sessão a cada tentativa.
    let mut g = match guardado.try_lock() {
        Ok(g) => g,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return None,
    };
    g.as_mut()?.as_mut().ok()?.sessao_do_cartao_para(dados).ok()
}

fn destino_e_sessao_do_cartao(
    guardado: &Guardado,
    sessao: &Vinculo,
    lugar: &crate::print::Lugar,
    destino: crate::print::Destino,
    liberar: impl FnOnce() -> bool,
) -> bool {
    let Some(Some(copias)) = ler_sem_esperar(guardado, 20, pastas_para_o_print) else { return false };
    let montagens = std::fs::read_to_string("/proc/self/mountinfo").ok();
    let (agora, real) =
        crate::print::conferir_destino(&lugar.real(), &copias, &|v| std::env::var_os(v), montagens.as_deref());
    if agora == crate::print::Destino::DasCopias
        || (agora == crate::print::Destino::NuvemOuRede && destino != agora)
        || !real.is_some_and(|r| r.real() == lugar.real())
    {
        return false;
    }
    // A saída, a troca do banco e a autorização definitiva passam pela
    // mesma trava até a troca de nome. O arquivo já está escrito e sincronizado.
    let mut servico = travar(guardado);
    let Some(Ok(s)) = servico.as_mut() else { return false };
    s.impressao_vigente(sessao) && s.pastas_das_copias().is_ok_and(|pastas| pastas == copias) && liberar()
}

/// O gravador precisa de dois sinais, ambos no mesmo destino e no mesmo pedido.
pub struct PedidoCartao {
    cartao: Arc<crate::print::Cartao>,
    lugar: Option<crate::print::Lugar>,
    caminho: String,
    conferir: Box<ConferirCartao>,
}

type ConferirCartao = dyn Fn(&crate::print::Lugar, bool, &dyn Fn() -> bool) -> bool;

fn rustinho_liberar_cartao(pedido: &mut PedidoCartao) -> bool {
    decidir_cartao(pedido, false, &|| true)
}

fn rustinho_publicar_cartao(pedido: &mut PedidoCartao, entrega: &qobject::EntregaDoCartao) -> bool {
    decidir_cartao(pedido, true, &|| qobject::rustinho_entregar_e_esperar(entrega))
}

fn decidir_cartao(pedido: &mut PedidoCartao, definitivo: bool, entregar: &dyn Fn() -> bool) -> bool {
    let Some(lugar) = pedido.lugar.as_ref() else { return false };
    if lugar.para_gravar().as_ref() != Some(&pedido.caminho)
        || !(pedido.conferir)(lugar, definitivo, &|| {
            #[cfg(feature = "build-de-teste")]
            if definitivo {
                crate::teste_cartao::sessao_em_entrega();
            }
            pedido.cartao.liberar(definitivo) && entregar()
        })
    {
        pedido.cartao.desistir();
        return false;
    }
    true
}

pub fn gravar_o_cartao(
    lugar: Option<crate::print::Lugar>,
    dados: &[u8],
    cartao: Arc<crate::print::Cartao>,
    conferir: impl Fn(&crate::print::Lugar, bool, &dyn Fn() -> bool) -> bool + 'static,
) -> i32 {
    #[cfg(feature = "build-de-teste")]
    crate::print::pausa_de_teste();
    if cfg!(feature = "build-de-teste") {
        DESENHOS_DO_PRINT.fetch_add(1, Ordering::SeqCst);
    }
    let caminho = lugar.as_ref().and_then(crate::print::Lugar::para_gravar).unwrap_or_default();
    let destino = QString::from(&caminho);
    let mut pedido = PedidoCartao { lugar, caminho, cartao, conferir: Box::new(conferir) };
    qobject::rustinho_salvar_cartao(&destino, dados, &mut pedido)
}

/// 016 T024: o resultado do Print para a tela.
fn resposta_do_print(situacao: &str, erro: &str) -> String {
    serde_json::json!({ "situacao": situacao, "erro": erro }).to_string()
}

pub fn resposta_da_gravacao(cartao: &crate::print::Cartao, codigo: i32) -> String {
    if codigo == 0 {
        return resposta_do_print("salvo", "");
    }
    if cartao.desistiu() && codigo != 6 {
        return resposta_do_print("erro", "A imagem do código não foi salva.");
    }
    if codigo == 6 {
        rustinho_nucleo::registro::anotar("Print do código: reversão ou limpeza sem confirmação. Conferir a pasta.");
    } else {
        rustinho_nucleo::registro::anotar(&format!("Print do código: não gravou (resultado {codigo})."));
    }
    let (situacao, frase) = resultado_do_print(codigo);
    resposta_do_print(situacao, frase)
}

// Manter o pedido vivo até registrar o resultado, inclusive se a janela
// acabou de sair e já não pode aceitar o aviso na fila do Qt.
pub fn responder_print(
    cartao: Arc<crate::print::Cartao>,
    responder: impl FnOnce(String) + Send + 'static,
) -> impl FnOnce(String) + Send + 'static {
    move |resposta| {
        if resposta != resposta_do_print("salvo", "") {
            cartao.anotar_falha(resposta == resposta_do_print("erro", crate::print::CONFERIR_PASTA));
        }
        responder(resposta);
    }
}

/// 016 T024: a situação e a frase de cada resultado do `rustinho_salvar_cartao` (print.h). Revisão 32, achado 5
/// (contrato §9 "Depois"): o lugar que não serve e a gravação que falhou são "outro_lugar", e o diálogo abre de novo;
/// o desenho que não saiu (e o teto) é "erro": o código continua na tela, para anotar no papel.
fn resultado_do_print(codigo: i32) -> (&'static str, &'static str) {
    match codigo {
        PRINT_CAMINHO_INVALIDO => ("outro_lugar", PRINT_ERRO_LUGAR),
        2 | 3 => ("erro", PRINT_ERRO_DESENHO),
        6 => ("erro", crate::print::CONFERIR_PASTA),
        _ => ("outro_lugar", PRINT_ERRO_GRAVAR),
    }
}

/// 016 T024 (S-13): os destinos de teste do Print, de `--teste-destino-salvar=<a>|<b>|…`.
#[cfg(feature = "build-de-teste")]
fn destinos_de_teste(args: &[String]) -> Option<Vec<String>> {
    args.iter()
        .find_map(|a| a.strip_prefix("--teste-destino-salvar="))
        .map(|lista| lista.split('|').map(str::to_string).collect())
}

impl SistemaRust {
    fn aguardar_para(&self, comando: &str) -> bool {
        self.ocupado.load(Ordering::SeqCst)
            || (self.aperto_em_curso.load(Ordering::SeqCst)
                && (rustinho_nucleo::api::TrabalhoDeAperto::trata(comando)
                    || rustinho_nucleo::api::TROCAM_O_BANCO.contains(&comando)))
    }
}

const AGUARDE: &str = "Aguarde: o Rustinho ainda está terminando a operação anterior.";

/// J06 (dev.3.3): a impressão direta estava ligada e a impressora não
/// imprimiu; o PDF abriu no lugar.
const NAO_IMPRIMIU: &str = "Não imprimiu na impressora; abri o PDF.";

/// J06: a resposta da impressão para a tela. Com a impressão direta ligada e
/// a impressora que não imprimiu (ausente, desligada, sem papel...), o PDF abre
/// no lugar e a tela avisa, com o aviso de erro de sempre (`ok: false`); antes,
/// a pessoa achava que tinha impresso. Com a impressão direta desligada, o PDF
/// é o esperado e não há aviso.
fn resposta_da_impressao(caminho: &str, direto: bool, impresso: bool) -> String {
    if direto && !impresso {
        return serde_json::json!({
            "ok": false,
            "erro": NAO_IMPRIMIU,
            "campo": "impressora",
            "dados": { "caminho": caminho, "impresso": false }
        })
        .to_string();
    }
    serde_json::json!({ "ok": true, "dados": { "caminho": caminho, "impresso": impresso } }).to_string()
}

/// T-04 (duplo clique): começa uma operação demorada. `None` se já há outra
/// rodando. A trava é solta quando a `Liberacao` sai de cena, inclusive se a
/// tarefa parar por um erro inesperado.
fn comecar(ocupado: &Arc<AtomicBool>) -> Option<Liberacao> {
    if ocupado.swap(true, Ordering::SeqCst) {
        None
    } else {
        Some(Liberacao(ocupado.clone()))
    }
}

/// Solta a trava das operações demoradas ao sair de cena.
struct Liberacao(Arc<AtomicBool>);

impl Drop for Liberacao {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

// A atividade não depende do banco livre e não mantém viva uma sessão encerrada.
static ATIVIDADE: Mutex<std::sync::Weak<rustinho_nucleo::api::AtividadeNaJanela>> = Mutex::new(std::sync::Weak::new());

fn atividade() -> Option<Arc<rustinho_nucleo::api::AtividadeNaJanela>> {
    ATIVIDADE.lock().unwrap_or_else(|e| e.into_inner()).upgrade()
}

fn rustinho_tecla_ou_mouse() {
    if let Some(a) = atividade() {
        a.tecla_ou_mouse();
    }
}

/// Abre o serviço do núcleo (só uma vez).
fn abrir_servico() -> Result<Servico, String> {
    let servico = iniciar_servico()?;
    *ATIVIDADE.lock().unwrap_or_else(|e| e.into_inner()) = servico.atividade_na_janela();
    Ok(servico)
}

fn iniciar_servico() -> Result<Servico, String> {
    #[cfg(feature = "build-de-teste")]
    if crate::teste_cartao::janela_de_teste() {
        return Servico::em_memoria().map_err(|e| e.para_a_tela());
    }
    // PEND-09: programa montado com a raiz de TESTE da NF-e não abre.
    if rustinho_nucleo::nfe_assinatura::ANCORAS_DE_TESTE_COMPILADAS {
        return Err("Este Rustinho foi montado com as âncoras de TESTE da NF-e e não pode ser usado.".into());
    }
    let caminho = rustinho_nucleo::caminho_padrao();
    // Parecer 81, B-1 (U1, U3) e 010 (T024b, A3): a tela mostra só a frase do núcleo, que diz o que fazer, sem o
    // caminho do arquivo nem o detalhe técnico (eles vão ao registro). A loja de antes da Beta, a versão mais nova e a
    // atualização que falhou chegam com a frase própria; o resto, com a frase segura.
    Servico::abrir(&caminho).map_err(|e| rustinho_nucleo::api::frase_da_abertura(&e, &caminho))
}

/// 010 (T024b, N-1): a abertura guardou a recusa da atualização que falhou (o texto exato do núcleo).
fn e_atualizacao_falhou(g: &Option<Result<Servico, String>>) -> bool {
    matches!(g, Some(Err(m)) if m == rustinho_nucleo::migracao::TEXTO_ATUALIZACAO_FALHOU)
}

/// 010 (T024b, AQ-14): a abertura guardou a recusa dos dados de uma versão mais nova (o texto exato do núcleo).
fn e_versao_mais_nova(g: &Option<Result<Servico, String>>) -> bool {
    matches!(g, Some(Err(m)) if m == rustinho_nucleo::banco::TEXTO_VERSAO_MAIS_NOVA)
}

/// 010 (T024b, AQ-1): tentar abrir de novo só sem outra operação rodando (nem a abertura, nem o aperto).
fn pode_tentar(ocupado: bool, aperto: bool) -> bool {
    !ocupado && !aperto
}

/// 010 (T024b, AQ-1): esquece o erro guardado da abertura, para a próxima chamada abrir de novo. `true` = a próxima
/// abre (não havia nada guardado, ou o erro foi esquecido); `false` = o banco já abriu ou a recusa é a da loja de
/// antes da Beta (essa tem o botão próprio).
fn zerar_para_tentar(g: &mut Option<Result<Servico, String>>) -> bool {
    match g {
        None => true,
        Some(Ok(_)) => false,
        Some(Err(m)) if m == rustinho_nucleo::banco::TEXTO_ANTES_DA_BETA => false,
        Some(Err(_)) => {
            *g = None;
            true
        }
    }
}

/// 010 (T009b): a abertura guardou a recusa da loja de antes da Beta (o texto exato que o `abrir_servico` manda).
fn e_recusa_de_antes_da_beta(g: &Option<Result<Servico, String>>) -> bool {
    matches!(g, Some(Err(m)) if m == rustinho_nucleo::banco::TEXTO_ANTES_DA_BETA)
}

/// 010 (T009b, parecer 95, B-7): a guarda falhou e a loja continua de antes da Beta (nada saiu do lugar): a recusa
/// volta a ser a guardada, para a tela manter o botão e mostrar o erro embaixo (sem isso, a próxima abertura leria o
/// banco de novo e, com outro Rustinho aberto, mostraria o erro genérico com o caminho inteiro).
fn repor_a_recusa(g: &mut Option<Result<Servico, String>>, ainda_de_antes_da_beta: bool) {
    if g.is_none() && ainda_de_antes_da_beta {
        *g = Some(Err(rustinho_nucleo::banco::TEXTO_ANTES_DA_BETA.to_string()));
    }
}

/// 010 (T009b): o resultado de guardar a loja antiga para a tela: o erro ("" = deu certo) e o nome da pasta (só o
/// nome, sem o caminho inteiro).
fn resultado_da_loja_nova(
    r: rustinho_nucleo::Resultado<(std::path::PathBuf, Vec<rustinho_nucleo::loja_antiga::ArquivoGuardado>)>,
) -> (String, String) {
    match r {
        Ok((pasta, _)) => {
            let nome = pasta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            (String::new(), format!("{}/{nome}", rustinho_nucleo::loja_antiga::PASTA_DAS_GUARDADAS))
        }
        Err(e) => (e.para_a_tela(), String::new()),
    }
}

/// A tarefa pode obter a sessão depois de a janela consultar "ocupado".
/// Uma única tentativa cobre a abertura e a operação até devolver a resposta.
fn sessao_da_janela(g: &Guardado) -> Option<MutexGuard<'_, Option<Result<Servico, String>>>> {
    let s = match g.try_lock() {
        Ok(s) => s,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return None,
    };
    if s.is_none() {
        rustinho_nucleo::computador::definir(&qobject::rustinho_identidade_do_computador().to_string());
    }
    Some(s)
}

fn na_janela<T>(g: &Guardado, f: impl FnOnce(&mut Servico) -> T, erro: impl FnOnce(&str) -> T) -> T {
    let Some(mut s) = sessao_da_janela(g) else { return erro(AGUARDE) };
    match s.get_or_insert_with(abrir_servico) {
        Ok(servico) => f(servico),
        Err(m) => erro(m),
    }
}

fn travar(g: &Guardado) -> MutexGuard<'_, Option<Result<Servico, String>>> {
    g.lock().unwrap_or_else(|e| e.into_inner())
}

/// Roda `f` com o serviço (aberto agora, se ainda não estava).
fn com_servico<T>(g: &Guardado, f: impl FnOnce(&mut Servico) -> T, erro: impl FnOnce(&str) -> T) -> T {
    let mut s = travar(g);
    match s.get_or_insert_with(abrir_servico) {
        Ok(servico) => f(servico),
        Err(m) => erro(m),
    }
}

fn conferir_campo(tipo: &str, texto: &str) -> bool {
    use rustinho_nucleo::{documento, gtin, numeros};
    match tipo {
        "gtin" => gtin::gtin_valido(&gtin::limpar_codigo_barras(texto)),
        "dinheiro_positivo" => matches!(numeros::ler_dinheiro(texto), Ok(Some(v)) if v > 0),
        "percentual_positivo" => matches!(numeros::ler_percentual(texto), Ok(Some(v)) if v > 0),
        "documento" | "cpf" | "cnpj" => {
            let limpo = documento::limpar(texto);
            (tipo != "cnpj" && documento::cpf_valido(&limpo)) || (tipo != "cpf" && documento::cnpj_valido(&limpo))
        }
        _ => false,
    }
}

fn sugerir_vale(saldo: &str, total: &str) -> serde_json::Value {
    use rustinho_nucleo::numeros::{escrever_dinheiro, ler_dinheiro};
    let valor = |s: &str| ler_dinheiro(s).ok().flatten().unwrap_or(0).max(0);
    let total = valor(total);
    let usar = valor(saldo).min(total);
    let campo = |v| escrever_dinheiro(v).replace('.', "");
    serde_json::json!({
        "vale": campo(usar),
        "dinheiro": if total > usar { campo(total - usar) } else { String::new() }
    })
}

impl qobject::Sistema {
    fn guardado(&self) -> Guardado {
        self.rust().servico.clone()
    }

    pub fn arquivo_local(&self, endereco: &QString) -> QString {
        qobject::rustinho_arquivo_local(endereco)
    }

    pub fn conferir_campo(&self, tipo: &QString, texto: &QString) -> bool {
        conferir_campo(&tipo.to_string(), &texto.to_string())
    }

    pub fn sugerir_vale(&self, saldo: &QString, total: &QString) -> QString {
        QString::from(&sugerir_vale(&saldo.to_string(), &total.to_string()).to_string())
    }

    pub fn movimento_reduzido_sistema(&self) -> bool {
        qobject::rustinho_movimento_reduzido_sistema()
    }

    pub fn olho_restante_ms(&self) -> i32 {
        atividade().map_or(0, |a| a.restante_ms())
    }

    pub fn cobrir_olho(&self) {
        if let Some(a) = atividade() {
            a.cobrir();
        }
    }

    pub fn anotar_desenho(&self, api: i32) {
        rustinho_nucleo::registro::anotar_desenho(api);
    }

    pub fn nome_do_print(&self, gerado_em: &QString) -> QString {
        QString::from(&crate::print::nome_sugerido(&gerado_em.to_string()))
    }

    pub fn desistir_cartao(&self, pedido: i32) -> bool {
        crate::print::desistir(pedido)
    }

    pub fn esquecer_destino_cartao(&self) {
        self.rust().print_perguntado.lock().unwrap_or_else(|e| e.into_inner()).take();
    }

    pub fn salvar_cartao_do_codigo(
        mut self: Pin<&mut Self>,
        endereco: &QString,
        dados: &QString,
        mesmo_assim: bool,
    ) -> QString {
        let pedido = {
            let mut r = self.as_mut().rust_mut();
            r.pedidos = r.pedidos.wrapping_add(1).max(1);
            r.pedidos
        };
        // Capturar o vínculo antes de sair da linha da janela. Outro login
        // (mesmo com o mesmo nome) não pode autorizar a entrega.
        let guardado = self.guardado();
        let texto = Segredo(String::from(dados).into_bytes());
        let Some(sessao) = sessao_para_cartao(&guardado, std::str::from_utf8(&texto.0).unwrap_or_default()) else {
            return QString::from(&resposta_do_print("erro", PRINT_ERRO_OCUPADO));
        };
        let sessao = Arc::new(sessao);
        let cartao = crate::print::Cartao::novo(pedido);
        let dados = PedidoDoPrint {
            sessao: sessao.clone(),
            endereco: endereco.to_string(),
            dados: texto,
            mesmo_assim,
            perguntado: self.rust().print_perguntado.clone(),
            guardado: self.guardado(),
        };
        let linha = self.qt_thread();
        let ocupado = self.rust().ocupado.clone();
        let responder = responder_print(cartao.clone(), move |resposta| {
            let _ = linha.queue(move |mut obj| {
                obj.as_mut().salvou(pedido, QString::from(&resposta));
                crate::print::avisado(pedido);
                obj.concluir_pendentes();
            });
        });
        let gravar = move |(lugar, dados, destino): (Option<crate::print::Lugar>, Segredo, crate::print::Destino)| {
            let codigo = gravar_o_cartao(lugar, &dados.0, cartao.clone(), move |lugar, definitivo, liberar| {
                // A janela pode continuar processando eventos sem aguardar
                // a trava do serviço enquanto o disco troca o nome final.
                let _reserva = if definitivo {
                    #[cfg(feature = "build-de-teste")]
                    crate::teste_cartao::antes_da_reserva();
                    let Some(reserva) = comecar(&ocupado) else { return false };
                    Some(reserva)
                } else {
                    None
                };
                destino_e_sessao_do_cartao(&guardado, &sessao, lugar, destino, liberar)
            });
            resposta_da_gravacao(&cartao, codigo)
        };
        let na_hora = crate::print::fora_da_janela(
            crate::print::ESPERA_DA_CONFERENCIA,
            resposta_do_print("erro", PRINT_ERRO_DESENHO),
            move || dados.conferir(),
            gravar,
            responder,
        );
        QString::from(
            &na_hora.unwrap_or_else(|| serde_json::json!({ "situacao": "salvando", "pedido": pedido }).to_string()),
        )
    }

    pub fn excluir_da_captura(&self, ligar: bool) -> bool {
        qobject::rustinho_excluir_da_captura(ligar)
    }

    #[cfg(feature = "build-de-teste")]
    pub fn destino_de_teste_do_print(self: Pin<&mut Self>) -> QString {
        let args: Vec<String> = std::env::args().collect();
        let Some(lista) = destinos_de_teste(&args) else {
            return QString::default();
        };
        let mut r = self.rust_mut();
        let i = r.print_destinos_usados;
        r.print_destinos_usados += 1;
        QString::from(lista.get(i).map(String::as_str).unwrap_or("cancelar"))
    }

    #[cfg(not(feature = "build-de-teste"))]
    pub fn destino_de_teste_do_print(self: Pin<&mut Self>) -> QString {
        QString::default()
    }

    pub fn desenhos_do_print(&self) -> i32 {
        if cfg!(feature = "build-de-teste") {
            DESENHOS_DO_PRINT.load(Ordering::SeqCst)
        } else {
            -1
        }
    }

    pub fn ocupado(&self) -> bool {
        self.rust().ocupado.load(Ordering::SeqCst)
    }

    pub fn fazendo(&self) -> QString {
        let m = rustinho_nucleo::migracao::andamento();
        QString::from(&if m.is_empty() { rustinho_nucleo::backup::fazendo() } else { m })
    }

    pub fn leitura_dos_xmls(&self) -> QString {
        let leitura = rustinho_nucleo::importar::andamento().and_then(|a| serde_json::to_string(&a).ok());
        QString::from(&leitura.unwrap_or_default())
    }

    pub fn largar_previa_dos_xmls(&self) {
        rustinho_nucleo::importar::largar_a_previa();
    }

    pub fn chamar(self: Pin<&mut Self>, comando: &QString, dados: &QString) -> QString {
        let (comando, dados) = (comando.to_string(), dados.to_string());
        if self.rust().aguardar_para(&comando) {
            return QString::from(&rustinho_nucleo::api::resposta_de_erro(AGUARDE));
        }
        #[cfg(feature = "build-de-teste")]
        if comando == "sair" {
            crate::teste_cartao::entre_consulta_e_trava("chamar");
        }
        let resposta =
            na_janela(&self.guardado(), |s| s.chamar(&comando, &dados), rustinho_nucleo::api::resposta_de_erro);
        QString::from(&resposta)
    }

    pub fn guardar_busca(mut self: Pin<&mut Self>, dados: &QString) -> i32 {
        if self.ocupado() {
            return 0;
        }
        let pedido = {
            let mut r = self.as_mut().rust_mut();
            r.pedidos = r.pedidos.wrapping_add(1).max(1);
            r.pedidos
        };
        let linha = self.qt_thread();
        let comeco = std::time::Instant::now();
        let devolver = move |ok: bool| {
            let ms = comeco.elapsed().as_millis().min(i32::MAX as u128) as i32;
            let _ = linha.queue(move |obj| obj.memorizou(pedido, ok, ms));
        };
        let dados = dados.to_string();
        if na_janela(&self.guardado(), |s| s.guardar_edicao_busca(&dados, Box::new(devolver)), |_| false) {
            pedido
        } else {
            0
        }
    }

    pub fn consultar(mut self: Pin<&mut Self>, canal: &QString, comando: &QString, dados: &QString) -> i32 {
        let pedido = {
            let mut r = self.as_mut().rust_mut();
            r.pedidos = r.pedidos.wrapping_add(1).max(1);
            r.pedidos
        };
        let (canal, comando, dados) = (canal.to_string(), comando.to_string(), dados.to_string());
        let linha = self.qt_thread();
        let canal_da_resposta = canal.clone();
        // A resposta volta pela fila da linha da janela (também a recusa feita
        // aqui mesmo): a tela sempre a recebe no sinal, depois de pedir.
        let devolver = move |resposta: String| {
            let _ = linha
                .queue(move |obj| obj.consultado(QString::from(&canal_da_resposta), pedido, QString::from(&resposta)));
        };
        if self.ocupado() {
            devolver(rustinho_nucleo::api::resposta_de_erro(AGUARDE));
            return pedido;
        }
        #[cfg(feature = "build-de-teste")]
        if canal == "prova" {
            crate::teste_cartao::entre_consulta_e_trava("consultar");
        }
        let guardado = self.guardado();
        let Some(mut s) = sessao_da_janela(&guardado) else {
            devolver(rustinho_nucleo::api::resposta_de_erro(AGUARDE));
            return pedido;
        };
        match s.get_or_insert_with(abrir_servico) {
            Ok(servico) => servico.consultar(&canal, &comando, &dados, Box::new(devolver)),
            Err(m) => devolver(rustinho_nucleo::api::resposta_de_erro(m)),
        }
        pedido
    }

    pub fn cancelar_aperto(mut self: Pin<&mut Self>, pedido: i32) {
        if self.rust().pedido_aperto == Some(pedido) {
            self.as_mut().rust_mut().pedido_aperto = None;
            // Se o resultado já chegou e está parado, ele é descartado agora (parecer 71, B-1).
            self.concluir_pendentes();
        }
    }

    /// Sempre na fila do Qt. Fechar ou substituir o painel antes desta chamada invalida o pedido: o resultado
    /// desistido não chega à tela, mas a senha errada conta como tentativa (parecer 71, B-1). Com uma operação
    /// normal em curso (que segura o serviço), o resultado espera o fim dela; a linha do Qt nunca espera a trava.
    fn concluir_aperto_pronto(mut self: Pin<&mut Self>) {
        if self.ocupado() || self.rust().aperto_pronto.is_none() {
            return;
        }
        // A entrega pode ter tomado o serviço no intervalo. Deixar a
        // resposta na fila, inclusive quando o painel já foi fechado.
        let guardado = self.guardado();
        let Some(mut s) = sessao_da_janela(&guardado) else {
            if !self.ocupado() {
                let _ = self.qt_thread().queue(|obj| obj.concluir_pendentes());
            }
            return;
        };
        let pronto = self.as_mut().rust_mut().aperto_pronto.take();
        if let Some((pedido, resultado, liberacao)) = pronto {
            if destino_do_aperto(self.rust().pedido_aperto, pedido) == DestinoDoAperto::Descartar {
                if let (Ok(prova), Ok(servico)) = (resultado, s.get_or_insert_with(abrir_servico)) {
                    servico.descartar_aperto(prova);
                }
                drop(liberacao);
                return;
            }
            self.as_mut().rust_mut().pedido_aperto = None;
            let resposta = match resultado {
                Ok(prova) => match s.get_or_insert_with(abrir_servico) {
                    Ok(servico) => servico.concluir_aperto(prova),
                    Err(m) => rustinho_nucleo::api::resposta_de_erro(m),
                },
                Err(erro) => erro,
            };
            drop(s);
            drop(liberacao);
            self.terminou(pedido, QString::from(&resposta));
        }
    }

    pub fn chamar_demorado(mut self: Pin<&mut Self>, comando: &QString, dados: &QString) -> i32 {
        let (comando, dados) = (comando.to_string(), dados.to_string());
        let aperto = rustinho_nucleo::api::TrabalhoDeAperto::trata(&comando);
        if self.rust().aguardar_para(&comando) {
            return 0;
        }
        let trava = if aperto { &self.rust().aperto_em_curso } else { &self.rust().ocupado };
        let Some(liberacao) = comecar(trava) else {
            return 0;
        };
        let pedido = {
            let mut r = self.as_mut().rust_mut();
            r.pedidos = r.pedidos.wrapping_add(1).max(1);
            r.pedidos
        };
        let guardado = self.guardado();
        let linha = self.qt_thread();
        if aperto {
            self.as_mut().rust_mut().pedido_aperto = Some(pedido);
            let preparado = na_janela(
                &guardado,
                |s| s.preparar_aperto(&comando, &dados),
                |e| Err(rustinho_nucleo::api::resposta_de_erro(e)),
            );
            std::thread::spawn(move || {
                let resultado =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| preparado.and_then(|p| p.conferir())))
                        .unwrap_or_else(|_| {
                            // 010 (T024b, A2): a frase que diz o que fazer quando não se sabe se gravou.
                            Err(rustinho_nucleo::api::resposta_de_erro(rustinho_nucleo::erro::TEXTO_PELA_METADE))
                        });
                let _ = linha.queue(move |mut obj| {
                    // Guarda sempre: o pedido desistido ainda precisa contar a senha errada (parecer 71, B-1).
                    obj.as_mut().rust_mut().aperto_pronto = Some((pedido, resultado, liberacao));
                    obj.concluir_pendentes();
                });
            });
            return pedido;
        }
        std::thread::spawn(move || {
            let resposta = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                com_servico(&guardado, |s| s.chamar(&comando, &dados), rustinho_nucleo::api::resposta_de_erro)
            }))
            .unwrap_or_else(|_| rustinho_nucleo::api::resposta_de_erro(rustinho_nucleo::erro::TEXTO_PELA_METADE));
            // Libera `ocupado` na própria linha do Qt imediatamente antes de emitir `terminou`:
            // fecha tanto a janela entre o fim da thread e o enfileiramento quanto a corrida
            // em que `onTerminou` dispara um novo `chamar()` antes de `drop(liberacao)`.
            let _ = linha.queue(move |mut obj| {
                drop(liberacao);
                obj.as_mut().terminou(pedido, QString::from(&resposta));
                obj.concluir_pendentes();
            });
        });
        pedido
    }

    pub fn abrir_em_segundo_plano(self: Pin<&mut Self>) {
        if self.rust().aperto_em_curso.load(Ordering::SeqCst) {
            return;
        }
        let Some(liberacao) = comecar(&self.rust().ocupado) else {
            return;
        };
        // Antes de abrir o banco: o núcleo compara a identidade deste
        // computador com a que o banco guardou (cópia do banco). Lida aqui,
        // na linha da janela (vem do Qt).
        rustinho_nucleo::computador::definir(&qobject::rustinho_identidade_do_computador().to_string());
        let guardado = self.guardado();
        let linha = self.qt_thread();
        std::thread::spawn(move || {
            let erro = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut s = travar(&guardado);
                match s.get_or_insert_with(abrir_servico) {
                    Ok(_) => String::new(),
                    Err(m) => m.clone(),
                }
            }))
            .unwrap_or_else(|_| rustinho_nucleo::erro::TEXTO_FRASE_SEGURA.to_string());
            // Libera `ocupado` na própria linha do Qt imediatamente antes de emitir `aberto`.
            // Parecer 73, N-5: como no `terminou`, um aperto que ficou pronto durante a abertura sai agora.
            let _ = linha.queue(move |mut obj| {
                drop(liberacao);
                obj.as_mut().aberto(QString::from(&erro));
                obj.concluir_pendentes();
            });
        });
    }

    pub fn tentar_atualizacao_de_novo(self: Pin<&mut Self>) -> bool {
        if self.ocupado() || self.rust().aperto_em_curso.load(Ordering::SeqCst) {
            return false;
        }
        let caminho = rustinho_nucleo::caminho_padrao();
        let liberou = rustinho_nucleo::migracao::liberar_nova_tentativa(&caminho).unwrap_or(false);
        if liberou {
            // O erro guardado sai: a próxima abertura tenta de novo.
            *travar(&self.guardado()) = None;
        }
        liberou
    }

    pub fn loja_de_antes_da_beta(&self) -> bool {
        e_recusa_de_antes_da_beta(&travar(&self.guardado()))
    }

    pub fn atualizacao_falhou(&self) -> bool {
        e_atualizacao_falhou(&travar(&self.guardado()))
    }

    pub fn dados_de_versao_mais_nova(&self) -> bool {
        e_versao_mais_nova(&travar(&self.guardado()))
    }

    pub fn tentar_abrir_de_novo(self: Pin<&mut Self>) -> bool {
        let aperto = self.rust().aperto_em_curso.load(Ordering::SeqCst);
        pode_tentar(self.ocupado(), aperto) && zerar_para_tentar(&mut travar(&self.guardado()))
    }

    pub fn comecar_loja_nova(self: Pin<&mut Self>) -> bool {
        if self.rust().aperto_em_curso.load(Ordering::SeqCst) {
            return false;
        }
        // Só com a recusa de antes da Beta guardada (o banco não está aberto por este processo).
        if !self.loja_de_antes_da_beta() {
            return false;
        }
        let Some(liberacao) = comecar(&self.rust().ocupado) else {
            return false;
        };
        let guardado = self.guardado();
        let linha = self.qt_thread();
        std::thread::spawn(move || {
            let (erro, pasta) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // A recusa guardada sai antes (parecer 89, A1): a próxima abertura lê o banco de novo.
                *travar(&guardado) = None;
                let caminho = rustinho_nucleo::caminho_padrao();
                let r = rustinho_nucleo::loja_antiga::guardar_loja_de_antes_da_beta(&caminho);
                if r.is_err() {
                    let ainda = rustinho_nucleo::banco::e_de_antes_da_beta(&caminho).unwrap_or(false);
                    repor_a_recusa(&mut travar(&guardado), ainda);
                }
                resultado_da_loja_nova(r)
            }))
            .unwrap_or_else(|_| (rustinho_nucleo::erro::TEXTO_FRASE_SEGURA.to_string(), String::new()));
            let _ = linha.queue(move |mut obj| {
                drop(liberacao);
                obj.as_mut().guardou(QString::from(&erro), QString::from(&pasta));
                obj.concluir_pendentes();
            });
        });
        true
    }

    pub fn imprimir(mut self: Pin<&mut Self>, tipo: &QString, id: &QString) -> i32 {
        if self.ocupado() || ENCERRANDO.load(Ordering::SeqCst) {
            return 0;
        }
        let (envia, recebe) = std::sync::mpsc::channel();
        let guardado = self.guardado();
        let sessao = na_janela(
            &guardado,
            |s| {
                s.consultar_impressao(
                    &tipo.to_string(),
                    &id.to_string(),
                    Box::new(move |r| {
                        let _ = envia.send(r);
                    }),
                )
                .ok()
            },
            |_| None,
        );
        let Some(sessao) = sessao else { return 0 };
        let sessao = Arc::new(sessao);
        let pedido = {
            let mut r = self.as_mut().rust_mut();
            r.pedidos = r.pedidos.wrapping_add(1).max(1);
            r.pedidos
        };
        let linha = self.qt_thread();
        let andamento = crate::print::Andamento::comecar();
        let tarefa = move || {
            let _andamento = andamento;
            let resultado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // A saída ou a troca do banco pode cancelar a leitura antes da resposta.
                let resposta = recebe.recv().map_err(|_| String::new())?;
                #[cfg(feature = "build-de-teste")]
                if crate::teste_cartao::janela_de_teste() {
                    let caminho = std::env::var("RUSTINHO_TESTE_PRINT_PDF").unwrap();
                    let bytes = cxx_qt_lib::QByteArray::from(&b"%PDF-ficticio"[..]);
                    let impresso =
                        !crate::teste_cartao::etapa("entrega_pdf") && !crate::teste_cartao::etapa("fila_pdf");
                    return salvar_pdf(&caminho, &bytes)
                        .map(|pdf| (pdf, impresso, impresso))
                        .ok_or_else(erro_impressao);
                }
                let janela = linha.clone();
                let chave = sessao.clone();
                produzir_impresso(&resposta, move || !janela.is_destroyed() && vigente(&guardado, &chave))
            }))
            .unwrap_or_else(|_| Err(erro_impressao()));
            let _ = linha.queue(move |mut janela| {
                janela.as_mut().rust_mut().impressoes.push_back(ImpressaoPronta { pedido, sessao, resultado });
                janela.concluir_pendentes();
            });
        };
        if std::thread::Builder::new().name("impressao".into()).spawn(tarefa).is_err() {
            return 0;
        }
        pedido
    }

    fn concluir_pendentes(mut self: Pin<&mut Self>) {
        self.as_mut().concluir_aperto_pronto();
        while !self.ocupado() && !self.rust().aperto_em_curso.load(Ordering::SeqCst) {
            let Some(pronta) = self.as_mut().rust_mut().impressoes.pop_front() else { break };
            #[cfg(feature = "build-de-teste")]
            if crate::teste_cartao::etapa("limpeza") {
                drop(pronta.resultado);
                self.as_mut().terminou(pronta.pedido, QString::from(""));
                continue;
            }
            let Some(reserva) = comecar(&self.rust().ocupado) else {
                self.as_mut().rust_mut().impressoes.push_front(pronta);
                break;
            };
            let ImpressaoPronta { pedido, sessao, resultado } = pronta;
            let linha = self.qt_thread();
            let guardado = self.guardado();
            let andamento = crate::print::Andamento::comecar();
            let tarefa = move || {
                let _andamento = andamento;
                // A janela reserva a vez, mas não entra no disco. O processo
                // auxiliar pode levar tempo até para a última troca de nome.
                let entregue = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    if linha.is_destroyed() || !vigente(&guardado, &sessao) {
                        return Err(String::new());
                    }
                    let (pdf, direto, impresso) = resultado?;
                    let mut entrega = pdf.preparar_entrega().ok_or_else(|| erro_ao_guardar_pdf(impresso))?;
                    #[cfg(feature = "build-de-teste")]
                    crate::teste_cartao::pausa("entrega_pdf");
                    if !entrega.conferir_destino() {
                        return Err(erro_ao_guardar_pdf(impresso));
                    }
                    Ok((entrega, direto, impresso))
                }))
                .unwrap_or_else(|_| Err(erro_impressao()));
                // A janela já não poderá receber a entrega. A queda do canal
                // permite ao filho limpar o arquivo provisório nos dois nomes.
                if ENCERRANDO.load(Ordering::SeqCst) {
                    return;
                }
                #[cfg(feature = "build-de-teste")]
                crate::teste_cartao::pausa("fila_pdf");
                let _ = linha.queue(move |mut obj| {
                    let resposta = if vigente(&guardado, &sessao) {
                        match entregue {
                            Ok((mut entrega, direto, impresso)) => match entrega.confirmar() {
                                Some(caminho) => entregar_pdf(&caminho, direto, impresso, || {
                                    #[cfg(feature = "build-de-teste")]
                                    if crate::teste_cartao::janela_de_teste() {
                                        eprintln!("teste: abriria PDF");
                                        return true;
                                    }
                                    qobject::rustinho_abrir_arquivo(&QString::from(&caminho))
                                }),
                                None => erro_ao_guardar_pdf(impresso),
                            },
                            Err(erro) => erro,
                        }
                    } else {
                        String::new()
                    };
                    drop(reserva);
                    obj.as_mut().terminou(pedido, QString::from(&resposta));
                    obj.concluir_pendentes();
                });
            };
            if std::thread::Builder::new().name("entrega-pdf".into()).spawn(tarefa).is_ok() {
                break;
            }
            self.as_mut().terminou(pedido, QString::from(&erro_impressao()));
        }
    }
}

type Vinculo = rustinho_nucleo::api::SessaoDaImpressao;
type ResultadoImpressao = Result<(PdfPreparado, bool, bool), String>;

struct ImpressaoPronta {
    pedido: i32,
    sessao: Arc<Vinculo>,
    resultado: ResultadoImpressao,
}

static ENCERRANDO: AtomicBool = AtomicBool::new(false);

pub(crate) fn encerrar_impressoes() {
    ENCERRANDO.store(true, Ordering::SeqCst);
    #[cfg(feature = "build-de-teste")]
    if crate::teste_cartao::janela_de_teste() {
        eprintln!("teste: encerrou a fila do Qt");
    }
}

fn vigente(g: &Guardado, sessao: &Vinculo) -> bool {
    let mut servico = travar(g);
    !ENCERRANDO.load(Ordering::SeqCst)
        && servico.as_mut().and_then(|s| s.as_mut().ok()).is_some_and(|s| s.impressao_vigente(sessao))
}

fn erro_impressao() -> String {
    rustinho_nucleo::api::resposta_de_erro("Não consegui criar o PDF.")
}

// O filho escreve e cuida do temporário. Só o processo da janela pode dar
// ao PDF o nome final, em uma tarefa fora da fila do Qt. Se ele sair enquanto
// o disco está parado, o fim do canal libera apenas a limpeza pelo filho.
struct PdfPreparado {
    lugar: Arc<crate::print::Lugar>,
    gravador: Option<std::process::Child>,
    arquivo: Option<crate::print::ArquivoGerado>,
    confirmado: bool,
}

// O nome já existe, mas ainda pertence à tarefa até o Qt aceitar a entrega.
// Descartar a resposta, trocar de sessão ou fechar a janela cancela a entrega.
struct EntregaPdf {
    // Soltar o bloqueio de escrita antes da limpeza de uma entrega recusada.
    #[cfg(windows)]
    protegido: Option<std::fs::File>,
    pedido: PdfPreparado,
    caminho: String,
}

struct ArquivoPdf {
    _pasta: crate::print::Lugar,
    arquivo: crate::print::ArquivoGerado,
    destino: std::path::PathBuf,
    temporario: Option<std::path::PathBuf>,
}

fn temporario_pdf(destino: &std::path::Path) -> Option<std::path::PathBuf> {
    // O nome do PDF já inclui o identificador aleatório deste pedido.
    Some(destino.with_file_name(format!(".{}.part", destino.file_stem()?.to_str()?)))
}

#[cfg(feature = "build-de-teste")]
pub fn pdf_de_teste_aguardando(destino: &str) -> impl Send {
    salvar_pdf(destino, &cxx_qt_lib::QByteArray::from(&b"%PDF-ficticio"[..])).expect("PDF sintético pendente")
}

impl PdfPreparado {
    fn preparar_entrega(mut self) -> Option<EntregaPdf> {
        if ENCERRANDO.load(Ordering::SeqCst) {
            return None;
        }
        let caminho = std::path::PathBuf::from(self.lugar.para_gravar()?);
        let temporario = temporario_pdf(&caminho)?;
        let filho = self.gravador.as_mut()?;
        #[cfg(feature = "build-de-teste")]
        crate::teste_cartao::pausa("troca");
        if filho.try_wait().ok()?.is_some()
            || std::path::Path::new(&self.lugar.para_gravar()?) != caminho
            || ENCERRANDO.load(Ordering::SeqCst)
        {
            return None;
        }
        #[cfg(feature = "build-de-teste")]
        crate::teste_cartao::pausa("ultima_leitura");
        let arquivo = self.arquivo.as_ref()?;
        if !arquivo.corresponde(&temporario)
            || !qobject::rustinho_nomear_pdf(&QString::from(temporario.to_str()?), &QString::from(caminho.to_str()?))
            || !arquivo.corresponde(&caminho)
        {
            return None;
        }
        let caminho = self.lugar.real().to_string_lossy().into_owned();
        Some(EntregaPdf {
            #[cfg(windows)]
            protegido: None,
            pedido: self,
            caminho,
        })
    }
}

impl EntregaPdf {
    fn conferir_destino(&mut self) -> bool {
        let Some(arquivo) = &mut self.pedido.arquivo else { return false };
        let nome = std::path::Path::new(&self.caminho);
        #[cfg(windows)]
        {
            self.protegido = arquivo.proteger_leitura(nome);
            self.protegido.is_some()
        }
        #[cfg(unix)]
        arquivo.conferir_para_fila(nome)
    }

    // A fila Qt é a única que confirma. O filho já consumiu toda a entrada
    // e só aguarda este byte. Conferir a referência aberta até a entrega,
    // sem reabrir o documento nem esperar pela saída do gravador.
    fn confirmar(&mut self) -> Option<String> {
        use std::io::Write;
        if ENCERRANDO.load(Ordering::SeqCst) {
            return None;
        }
        #[cfg(windows)]
        self.protegido.as_ref()?;
        #[cfg(unix)]
        if !self.pedido.arquivo.as_ref()?.mesmo_pdf_na_fila(std::path::Path::new(&self.caminho)) {
            return None;
        }
        let filho = self.pedido.gravador.as_mut()?;
        if filho.try_wait().ok()?.is_some() {
            return None;
        }
        filho.stdin.take()?.write_all(b"!").ok()?;
        self.pedido.confirmado = true;
        #[cfg(feature = "build-de-teste")]
        if crate::teste_cartao::janela_de_teste() {
            eprintln!("teste: confirmou o PDF");
        }
        Some(self.caminho.clone())
    }
}

impl Drop for PdfPreparado {
    fn drop(&mut self) {
        if let Some(mut filho) = self.gravador.take() {
            drop(filho.stdin.take());
            // Normalmente o filho limpa ao perder o canal. Se ele mesmo
            // morrer, o pai confere os dois nomes depois que o filho sair.
            // Ambos retêm a referência ao arquivo, nunca só o nome dele.
            let pendente = if self.confirmado { None } else { self.arquivo.take() };
            let andamento = pendente.as_ref().map(|_| crate::print::Andamento::comecar());
            let pasta = self.lugar.clone();
            let _ = std::thread::Builder::new().name("fim-do-pdf".into()).spawn(move || {
                let _andamento = andamento;
                if !filho.wait().is_ok_and(|estado| estado.success()) {
                    if let Some(arquivo) = pendente {
                        let destino = pasta.para_limpeza();
                        if let Some(temporario) = temporario_pdf(&destino) {
                            retirar_pdf_provisorio(&arquivo, &temporario, &destino);
                        }
                    }
                }
            });
        }
    }
}

impl Drop for ArquivoPdf {
    fn drop(&mut self) {
        if let Some(temporario) = self.temporario.take() {
            #[cfg(feature = "build-de-teste")]
            crate::teste_cartao::pausa("limpeza");
            #[cfg(feature = "build-de-teste")]
            if std::env::var_os("RUSTINHO_TESTE_PDF_LIMPEZA_LENTA").is_some() {
                eprintln!("teste: limpeza lenta do PDF");
                std::thread::sleep(std::time::Duration::from_millis(4500));
            }
            retirar_pdf_provisorio(&self.arquivo, &temporario, &self.destino);
        }
    }
}

fn retirar_pdf_provisorio(
    arquivo: &crate::print::ArquivoGerado,
    temporario: &std::path::Path,
    destino: &std::path::Path,
) {
    // Somente o provisório ainda intacto deste pedido. Não tocar nos
    // nomes que receberam outro arquivo ou cujo conteúdo foi alterado.
    for nome in [temporario, destino] {
        if arquivo.corresponde(nome) {
            if std::fs::remove_file(nome).is_err() {
                eprintln!("Rustinho: falha ao retirar o PDF provisório.");
            }
            break;
        }
    }
}

fn salvar_pdf(destino: &str, bytes: &cxx_qt_lib::QByteArray) -> Option<PdfPreparado> {
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    let destino = std::path::Path::new(destino);
    let pasta = destino.parent()?;
    let nome = destino.file_stem()?.to_string_lossy();
    let arquivo = pasta.join(format!("{nome}-{}.pdf", rustinho_nucleo::tempo::novo_id()));
    std::fs::create_dir_all(pasta).ok()?;
    let lugar = crate::print::Lugar::segurar(&arquivo)?;
    #[cfg(unix)]
    let mut comando = Command::new("/proc/self/exe");
    #[cfg(windows)]
    let mut comando = Command::new(std::env::current_exe().ok()?);
    #[cfg(not(test))]
    comando.arg("--receber-pdf-do-rustinho");
    #[cfg(test)]
    comando
        .args(["--exact", "ponte::testes::ser05_pdf_so_ganha_nome_ao_entregar_na_sessao_vigente", "--nocapture"])
        .env("RUSTINHO_TESTE_FILHO_PDF", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        comando.creation_flags(CREATE_NO_WINDOW);
    }
    let filho = comando.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().ok()?;
    let mut pdf = PdfPreparado { lugar: Arc::new(lugar), gravador: Some(filho), arquivo: None, confirmado: false };
    let filho = pdf.gravador.as_mut()?;
    let entrada = filho.stdin.as_mut()?;
    let saida = filho.stdout.as_mut()?;
    let real = pdf.lugar.real();
    let nome = real.to_str()?.as_bytes();
    entrada.write_all(&u32::try_from(nome.len()).ok()?.to_le_bytes()).ok()?;
    entrada.write_all(nome).ok()?;
    let mut marca = [0; 1];
    // A bancada Rust escreve um cabeçalho antes do primeiro sinal.
    loop {
        saida.read_exact(&mut marca).ok()?;
        if !cfg!(test) || marca == [1] {
            break;
        }
    }
    if marca != [1] || ENCERRANDO.load(Ordering::SeqCst) {
        return None;
    }
    pdf.lugar.para_gravar()?;
    entrada.write_all(&(bytes.as_slice().len() as u64).to_le_bytes()).ok()?;
    entrada.write_all(bytes.as_slice()).ok()?;
    saida.read_exact(&mut marca).ok()?;
    if marca != [2] || ENCERRANDO.load(Ordering::SeqCst) {
        return None;
    }
    let temporario = temporario_pdf(std::path::Path::new(&pdf.lugar.para_gravar()?))?;
    pdf.arquivo = Some(crate::print::ArquivoGerado::segurar(&temporario, bytes.as_slice().to_vec())?);
    #[cfg(feature = "build-de-teste")]
    if let Some(sinal) = std::env::var_os("RUSTINHO_TESTE_PDF_EM_ANDAMENTO") {
        eprintln!("teste: PDF gravado antes da fila");
        std::fs::write(sinal, b"").ok()?;
        std::thread::sleep(std::time::Duration::from_secs(15));
    }
    Some(pdf)
}

pub(crate) fn receber_pdf() -> i32 {
    if qobject::rustinho_aceitar_pdf() && gravar_pdf_pelo_canal().is_some() {
        0
    } else {
        1
    }
}

// Os únicos dados trocados com a janela passam pelo canal do próprio
// Rustinho. Primeiro conferir a pasta, depois escrever, por último entregar.
fn gravar_pdf_pelo_canal() -> Option<()> {
    use std::io::{Read, Write};
    let mut entrada = std::io::stdin().lock();
    let mut saida = std::io::stdout().lock();
    let mut tamanho = [0; 4];
    entrada.read_exact(&mut tamanho).ok()?;
    let mut nome = vec![0; u32::from_le_bytes(tamanho) as usize];
    entrada.read_exact(&mut nome).ok()?;
    let nome = std::path::PathBuf::from(String::from_utf8(nome).ok()?);
    if !nome.is_absolute() || nome.extension()? != "pdf" || nome.try_exists().ok()? {
        return None;
    }
    let lugar = crate::print::Lugar::segurar(&nome)?;
    if lugar.real() != nome {
        return None;
    }
    saida.write_all(&[1]).ok()?;
    saida.flush().ok()?;
    let mut tamanho = [0; 8];
    entrada.read_exact(&mut tamanho).ok()?;
    let mut bytes = Vec::new();
    entrada.by_ref().take(u64::from_le_bytes(tamanho)).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 != u64::from_le_bytes(tamanho) || !bytes.starts_with(b"%PDF-") {
        return None;
    }
    let destino = std::path::PathBuf::from(lugar.para_gravar()?);
    let temporario = temporario_pdf(&destino)?;
    if !qobject::rustinho_salvar_pdf(
        &QString::from(temporario.to_str()?),
        &cxx_qt_lib::QByteArray::from(bytes.as_slice()),
    ) {
        return None;
    }
    let arquivo = crate::print::ArquivoGerado::segurar(&temporario, bytes)?;
    let mut pdf = ArquivoPdf { _pasta: lugar, arquivo, destino, temporario: Some(temporario) };
    saida.write_all(&[2]).ok()?;
    saida.flush().ok()?;
    #[cfg(feature = "build-de-teste")]
    if crate::teste_cartao::etapa("entrega_pdf") && std::env::var_os("RUSTINHO_TESTE_PDF_SEM_FILHO").is_some() {
        let limite = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !pdf.destino.exists() && std::time::Instant::now() < limite {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if pdf.destino.exists() {
            eprintln!("teste: gravador saiu depois da troca");
            std::process::exit(51);
        }
    }
    let mut marca = [0; 1];
    entrada.read_exact(&mut marca).ok()?;
    if marca != [b'!'] {
        return None;
    }
    pdf.temporario = None;
    Some(())
}

fn erro_ao_guardar_pdf(impresso: bool) -> String {
    if impresso {
        rustinho_nucleo::api::resposta_de_erro("Enviei para a impressora, mas não consegui guardar o PDF.")
    } else {
        erro_impressao()
    }
}

fn sem_confirmacao() -> String {
    rustinho_nucleo::api::resposta_de_erro(
        "A impressora não confirmou o pedido. Confira a fila antes de imprimir de novo.",
    )
}

#[cfg(any(windows, test))]
fn imprimir_no_windows(
    conteudo: String,
    atual: impl FnOnce() -> bool + Send + 'static,
    enviar: impl FnOnce(&QString) -> bool + Send + 'static,
    prazo: std::time::Duration,
) -> Result<bool, String> {
    let inicio = std::time::Instant::now();
    let (envia, recebe) = std::sync::mpsc::channel();
    let andamento = crate::print::Andamento::comecar();
    std::thread::Builder::new()
        .name("impressora".into())
        .spawn(move || {
            let _andamento = andamento;
            let conteudo = QString::from(&conteudo);
            if !atual() || ENCERRANDO.load(Ordering::SeqCst) || inicio.elapsed() >= prazo {
                return;
            }
            let impresso = enviar(&conteudo);
            let _ = envia.send(impresso);
        })
        .map_err(|_| erro_impressao())?;
    recebe.recv_timeout(prazo.saturating_sub(inicio.elapsed())).map_err(|_| sem_confirmacao())
}

#[cfg(not(windows))]
pub struct SessaoPdf(Option<Box<dyn FnOnce() -> bool + Send>>);

#[cfg(not(windows))]
fn rustinho_impressao_vigente(sessao: &mut SessaoPdf, restante_ms: i32) -> bool {
    let inicio = std::time::Instant::now();
    let Some(conferir) = sessao.0.take() else { return false };
    if restante_ms <= 0 {
        return false;
    }
    // Um comando demorado pode estar usando o serviço. A conferência não
    // recebe o PDF nem a fila. Uma resposta atrasada não pode imprimir.
    let prazo = std::time::Duration::from_millis(restante_ms as u64);
    let (enviar, receber) = std::sync::mpsc::channel();
    let andamento = crate::print::Andamento::comecar();
    let tarefa = std::thread::Builder::new().name("sessao-impressao".into()).spawn(move || {
        let _andamento = andamento;
        let _ = enviar.send(conferir());
    });
    tarefa.is_ok() && receber.recv_timeout(prazo.saturating_sub(inicio.elapsed())).unwrap_or(false)
}

fn produzir_impresso(resposta: &str, atual: impl Fn() -> bool + Clone + Send + 'static) -> ResultadoImpressao {
    let r: serde_json::Value = serde_json::from_str(resposta).map_err(|_| erro_impressao())?;
    if !r["ok"].as_bool().unwrap_or(false) {
        return Err(resposta.to_owned());
    }
    let dados = &r["dados"];
    let destino = dados["caminho"].as_str().ok_or_else(erro_impressao)?;
    let direto = dados["direto"].as_bool().unwrap_or(false);
    let etiquetas = dados["etiquetas"].is_object();
    let conteudo = if etiquetas {
        QString::from(&dados["etiquetas"].to_string())
    } else {
        QString::from(dados["html"].as_str().ok_or_else(erro_impressao)?)
    };
    if !atual() {
        return Err(String::new());
    }
    let pdf = if etiquetas {
        qobject::rustinho_pdf_de_etiquetas(&conteudo)
    } else {
        qobject::rustinho_gerar_pdf(&conteudo, &QString::from(destino))
    };
    if pdf.as_slice().is_empty() {
        return Err(erro_impressao());
    }
    if !atual() {
        return Err(String::new());
    }
    // Depois que o sistema recebeu o pedido não se pode prometer cancelamento.
    let impresso = if direto {
        #[cfg(windows)]
        {
            imprimir_no_windows(
                conteudo.to_string(),
                atual.clone(),
                move |texto| {
                    if etiquetas {
                        qobject::rustinho_imprimir_etiquetas(texto)
                    } else {
                        qobject::rustinho_imprimir_html(texto)
                    }
                },
                crate::print::ESPERA_AO_FECHAR,
            )?
        }
        #[cfg(not(windows))]
        {
            let prazo = crate::print::ESPERA_AO_FECHAR.as_millis() as i32;
            let mut sessao = SessaoPdf(Some(Box::new(atual.clone())));
            match qobject::rustinho_enviar_verificado(&pdf, prazo, &mut sessao) {
                1 => true,
                0 => false,
                -2 => return Err(String::new()),
                _ => return Err(sem_confirmacao()),
            }
        }
    } else {
        false
    };
    if !atual() {
        return Err(String::new());
    }
    let preparado = salvar_pdf(destino, &pdf).ok_or_else(|| erro_ao_guardar_pdf(impresso))?;
    Ok((preparado, direto, impresso))
}

/// O que fazer com o resultado de um aperto que chegou: mostrar na tela (o painel ainda espera por ele) ou
/// descartar (o painel foi fechado ou trocado), contando a senha errada no núcleo.
#[derive(Debug, PartialEq, Eq)]
enum DestinoDoAperto {
    Mostrar,
    Descartar,
}

fn destino_do_aperto(vigente: Option<i32>, chegou: i32) -> DestinoDoAperto {
    if vigente == Some(chegou) {
        DestinoDoAperto::Mostrar
    } else {
        DestinoDoAperto::Descartar
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn mor14_campo_e_vale_usam_as_contas_do_nucleo() {
        assert!(conferir_campo("gtin", "789-1234567895"));
        assert!(!conferir_campo("gtin", "00000000"));
        assert!(!conferir_campo("gtin", "7891234567894"));
        for tipo in ["documento", "cpf", "cnpj", "desconhecido"] {
            assert!(!conferir_campo(tipo, ""));
            assert!(!conferir_campo(tipo, "00000000000"));
        }
        assert!(conferir_campo("percentual_positivo", "2,5%"));
        assert!(!conferir_campo("dinheiro_positivo", "2,5%"));
        assert!(!conferir_campo("dinheiro_positivo", "0.001"));
        assert!(conferir_campo("dinheiro_positivo", "0,01"));
        for saldo in ["2,50", "2.50", "R$ 2,50"] {
            let valores = sugerir_vale(saldo, "10,00");
            assert_eq!(valores["vale"], "2,50");
            assert_eq!(valores["dinheiro"], "7,50");
        }
        let valores = sugerir_vale("1.500,00", "1234.56");
        assert_eq!(valores["vale"], "1234,56");
        assert_eq!(valores["dinheiro"], "");
        assert_eq!(sugerir_vale("50.00", "51,01")["dinheiro"], "1,01");
    }

    #[test]
    fn t019_m2_a_ponte_solta_as_vendas_e_protege_o_banco_da_leitura() {
        let sistema = SistemaRust::default();
        let aperto = comecar(&sistema.aperto_em_curso).unwrap();
        assert!(!sistema.aguardar_para("venda_gravar"));
        assert!(!sistema.aguardar_para("caixa_abrir"));
        assert!(sistema.aguardar_para("gerente_liberar"));
        for c in rustinho_nucleo::api::TROCAM_O_BANCO {
            assert!(sistema.aguardar_para(c), "{c}");
        }
        drop(aperto);
        assert!(!sistema.aguardar_para("gerente_liberar"));
        let _normal = comecar(&sistema.ocupado).unwrap();
        assert!(sistema.aguardar_para("venda_gravar"));
    }

    #[test]
    fn t024_r32_a4_trava_ocupada_recusa_e_envenenada_e_recuperada() {
        let m = Mutex::new(5);
        assert_eq!(ler_sem_esperar(&m, 3, |v| *v), Some(5), "livre: lê");
        let segura = m.lock().unwrap();
        assert_eq!(ler_sem_esperar(&m, 3, |v| *v), None, "ocupada: recusa, não segue sem saber");
        drop(segura);
        let envenenada = Arc::new(Mutex::new(1));
        let c = Arc::clone(&envenenada);
        let _ = std::thread::spawn(move || {
            let _g = c.lock().unwrap();
            panic!("envenena a trava (esperado no teste)");
        })
        .join();
        assert!(envenenada.is_poisoned());
        // Revisão 36, m3: a envenenada é recuperada (como no resto do app); senão o Print ficaria recusado para
        // sempre. A recusa "na dúvida" continua no `pastas_para_o_print` (T099), que não sabe a pasta → não grava.
        assert_eq!(ler_sem_esperar(&envenenada, 3, |v| *v), Some(1), "envenenada: recupera e lê");
        assert_eq!(ler_sem_esperar(&envenenada, 3, |v| *v), Some(1), "e continua lendo depois");
    }

    fn cartao_de_prova() -> (Guardado, String) {
        let mut s = Servico::em_memoria().unwrap();
        let r: serde_json::Value = serde_json::from_str(&s.chamar(
            "configurar_inicio",
            r#"{"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":"balcao-azul-2026","senha2":"balcao-azul-2026"}"#,
        )).unwrap();
        assert_eq!(r["ok"], true);
        let r: serde_json::Value = serde_json::from_str(&s.chamar("codigo_de_recuperacao_ver", "")).unwrap();
        assert!(r["dados"]["codigo"].is_string());
        // A janela recebe ainda o texto para o papel, mas envia ao Print
        // exatamente estes cinco campos (Main.qml, ação do botão Print).
        let dados = &r["dados"];
        let cartao = serde_json::json!({
            "codigo": dados["codigo"],
            "matriz": dados["matriz"],
            "loja": dados["loja"],
            "computador": dados["computador"],
            "geradoEm": dados["geradoEm"],
        });
        let g = Arc::new(Mutex::new(Some(Ok(s))));
        assert!(sessao_para_cartao(&g, &dados.to_string()).is_none(), "o gravador aceitou um campo extra");
        (g, cartao.to_string())
    }

    #[test]
    fn t012_cartao_recupera_a_trava_mas_recusa_quando_ocupada() {
        let (g, dados) = cartao_de_prova();
        let ocupado = travar(&g);
        assert!(sessao_para_cartao(&g, &dados).is_none());
        drop(ocupado);
        assert!(sessao_para_cartao(&g, &dados).is_some());
        let outra = g.clone();
        let queda = std::thread::spawn(move || {
            let _trava = travar(&outra);
            panic!("falha de teste");
        });
        assert!(queda.join().is_err());
        assert!(sessao_para_cartao(&g, &dados).is_some(), "o gerente não consegue tentar de novo");
    }

    #[test]
    fn t012_rejeita_cartao_diferente_do_entregue() {
        let (g, dados) = cartao_de_prova();
        assert!(sessao_para_cartao(&g, &dados).is_some());
        for campo in ["codigo", "matriz", "loja", "computador", "geradoEm"] {
            let mut adulterado: serde_json::Value = serde_json::from_str(&dados).unwrap();
            adulterado[campo] =
                if campo == "matriz" { serde_json::json!(["1"]) } else { serde_json::json!("outra versão") };
            assert!(sessao_para_cartao(&g, &adulterado.to_string()).is_none(), "aceitou outro {campo}");
        }
        assert!(sessao_para_cartao(&g, &dados).is_some(), "a tentativa não consome a entrega");
    }

    #[test]
    fn t012_decide_publicacao_ainda_com_a_sessao_travada() {
        let (g, dados) = cartao_de_prova();
        let sessao = sessao_para_cartao(&g, &dados).unwrap();
        let lugar = crate::print::Lugar::segurar(&std::env::temp_dir().join("cartao-de-prova.png")).unwrap();
        assert!(destino_e_sessao_do_cartao(&g, &sessao, &lugar, crate::print::Destino::Comum, || {
            assert!(
                matches!(g.try_lock(), Err(std::sync::TryLockError::WouldBlock)),
                "a saída pode entrar antes da decisão"
            );
            true
        }));
    }

    #[test]
    fn t012_cartao_sem_sessao_antes_de_publicar() {
        let (g, dados) = cartao_de_prova();
        let sessao = sessao_para_cartao(&g, &dados).unwrap();
        let lugar = crate::print::Lugar::segurar(&std::env::temp_dir().join("cartao-de-prova.png")).unwrap();
        let caminho = lugar.para_gravar().unwrap();
        let cartao = crate::print::Cartao::novo(27014);
        let outra = g.clone();
        let mut pedido = PedidoCartao {
            cartao: cartao.clone(),
            caminho,
            lugar: Some(lugar),
            conferir: Box::new(move |l, _, liberar| {
                destino_e_sessao_do_cartao(&outra, &sessao, l, crate::print::Destino::Comum, liberar)
            }),
        };
        assert!(rustinho_liberar_cartao(&mut pedido));
        let r = travar(&g).as_mut().unwrap().as_mut().unwrap().chamar("sair", "{}");
        assert_eq!(serde_json::from_str::<serde_json::Value>(&r).unwrap()["ok"], true);
        assert!(!decidir_cartao(&mut pedido, true, &|| panic!("entregou mesmo depois da saída")));
        assert!(cartao.desistiu());
    }

    #[test]
    fn t099_sem_saber_a_pasta_das_copias_o_print_nao_grava() {
        let aberto: Option<Result<Servico, String>> = Some(Ok(Servico::em_memoria().unwrap()));
        let pastas = pastas_para_o_print(&aberto).expect("com o serviço aberto, as pastas");
        assert!(!pastas.is_empty(), "ao menos a padrão");
        assert_eq!(pastas_para_o_print(&None), None, "sem serviço: não grava");
        assert_eq!(pastas_para_o_print(&Some(Err("não abriu".into()))), None, "serviço com erro: não grava");
    }

    // Revisão 32, achado 5: a gravação que falha pede outro lugar (o diálogo abre de novo); o desenho que não saiu acaba.
    #[test]
    fn r28_o_resultado_do_print_para_a_tela() {
        for codigo in [4, 5] {
            assert_eq!(resultado_do_print(codigo), ("outro_lugar", PRINT_ERRO_GRAVAR), "{codigo}");
        }
        assert_eq!(resultado_do_print(PRINT_CAMINHO_INVALIDO), ("outro_lugar", PRINT_ERRO_LUGAR));
        for codigo in [2, 3] {
            assert_eq!(resultado_do_print(codigo), ("erro", PRINT_ERRO_DESENHO), "{codigo}");
        }
    }

    // R2.8 (R7): o "Salvar aqui mesmo assim" vale para o lugar da pergunta. O mesmo endereço, com o atalho trocado para
    // outra nuvem entre a pergunta e a resposta, pergunta de novo.
    #[cfg(unix)]
    #[test]
    fn r28_o_aceite_da_nuvem_vale_para_o_lugar_perguntado() {
        use std::os::unix::fs::symlink;
        let raiz = std::env::temp_dir().join(format!("rustinho-print-aceite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        for p in ["OneDrive", "Dropbox"] {
            std::fs::create_dir_all(raiz.join(p)).unwrap();
        }
        let atalho = raiz.join("Imagens");
        symlink("OneDrive", &atalho).unwrap();
        let (guardado, dados) = cartao_de_prova();
        let sessao = Arc::new(sessao_para_cartao(&guardado, &dados).unwrap());
        let perguntado = Arc::new(Mutex::new(None));
        let pedir = |mesmo_assim| {
            let pedido = PedidoDoPrint {
                sessao: sessao.clone(),
                endereco: format!("file://{}", atalho.join("a.png").display()),
                dados: Segredo(b"{}".to_vec()),
                mesmo_assim,
                perguntado: perguntado.clone(),
                guardado: guardado.clone(),
            };
            pedido.conferir().map(|(lugar, _, _)| lugar.map(|l| l.real()))
        };
        let pergunta = resposta_do_print("nuvem", "");
        let direto = pedir(true);
        let primeira = pedir(false);
        std::fs::remove_file(&atalho).unwrap();
        symlink("Dropbox", &atalho).unwrap();
        let trocada = pedir(true);
        let aceita = pedir(true);
        let depois = pedir(true);
        let real = raiz.canonicalize().unwrap().join("Dropbox/a.png");
        let _ = std::fs::remove_dir_all(&raiz);
        assert_eq!(direto, Err(pergunta.clone()), "sem pergunta antes, pergunta");
        assert_eq!(primeira, Err(pergunta.clone()));
        assert_eq!(trocada, Err(pergunta.clone()), "o aceite era do outro lugar");
        assert_eq!(aceita, Ok(Some(real)), "agora a pergunta foi deste lugar");
        assert_eq!(depois, Err(pergunta), "o aceite vale uma vez");
    }

    #[test]
    fn t019_b1_aperto_desistido_vai_ao_descarte() {
        assert_eq!(destino_do_aperto(Some(7), 7), DestinoDoAperto::Mostrar);
        assert_eq!(destino_do_aperto(None, 7), DestinoDoAperto::Descartar, "Voltar ou Esc antes da resposta");
        assert_eq!(destino_do_aperto(Some(8), 7), DestinoDoAperto::Descartar, "outro painel no lugar");
    }

    #[test]
    fn t04_segunda_operacao_demorada_nao_comeca() {
        let ocupado = Arc::new(AtomicBool::new(false));
        let primeira = comecar(&ocupado).expect("a primeira começa");
        assert!(ocupado.load(Ordering::SeqCst));
        assert!(comecar(&ocupado).is_none(), "o segundo clique não começa outra");
        drop(primeira);
        assert!(!ocupado.load(Ordering::SeqCst));
        assert!(comecar(&ocupado).is_some(), "terminada a primeira, a próxima começa");
    }

    #[test]
    fn t04_duplo_clique_durante_a_tarefa() {
        // Como em chamar_demorado: a tarefa à parte leva a liberação e solta
        // a trava ao terminar; até lá, cliques novos não começam nada.
        let ocupado = Arc::new(AtomicBool::new(false));
        let liberacao = comecar(&ocupado).unwrap();
        let (termina, espera) = mpsc::channel::<()>();
        let tarefa = std::thread::spawn(move || {
            espera.recv().unwrap();
            drop(liberacao);
        });
        for _ in 0..5 {
            assert!(comecar(&ocupado).is_none());
        }
        termina.send(()).unwrap();
        tarefa.join().unwrap();
        assert!(!ocupado.load(Ordering::SeqCst));
    }

    #[test]
    fn ser05_nao_inicia_driver_fora_do_prazo() {
        let (inicio, chamado) = mpsc::channel();
        let r = imprimir_no_windows(
            "Teste".into(),
            || true,
            move |_| {
                inicio.send(()).unwrap();
                true
            },
            std::time::Duration::ZERO,
        );
        assert!(r.is_err());
        assert_eq!(chamado.recv_timeout(std::time::Duration::from_secs(2)), Err(mpsc::RecvTimeoutError::Disconnected));
    }

    #[test]
    fn ser05_revoga_antes_do_driver_mesmo_que_a_tarefa_tenha_comecado() {
        let (iniciou, preparando) = mpsc::channel();
        let (liberar, espera) = mpsc::channel();
        let (inicio, chamado) = mpsc::channel();
        let prazo = std::time::Duration::from_secs(5);
        let tarefa = std::thread::spawn(move || {
            imprimir_no_windows(
                "Teste".into(),
                move || {
                    iniciou.send(()).unwrap();
                    espera.recv_timeout(prazo).unwrap()
                },
                move |_| {
                    inicio.send(()).unwrap();
                    true
                },
                prazo,
            )
        });
        preparando.recv_timeout(prazo).unwrap();
        liberar.send(false).unwrap();
        assert!(tarefa.join().unwrap().is_err());
        assert!(chamado.recv().is_err());
        assert!(imprimir_no_windows("Vigente".into(), || true, |s| s.to_string() == "Vigente", prazo).unwrap());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn ser05_prazo_do_lp_inclui_a_espera_da_sessao() {
        use std::os::unix::fs::PermissionsExt;
        use std::time::{Duration, Instant};

        // Isolar o PATH no processo filho. Nenhum outro teste usa esta fila.
        if std::env::var_os("RUSTINHO_PROVA_FILA").is_none() {
            let pasta = std::env::temp_dir().join(format!("rustinho-fila-{}", rustinho_nucleo::tempo::novo_id()));
            std::fs::create_dir(&pasta).unwrap();
            let lp = pasta.join("lp");
            std::fs::write(&lp, "#!/bin/sh\nexec /bin/cat > recebido\n").unwrap();
            std::fs::set_permissions(&lp, std::fs::Permissions::from_mode(0o700)).unwrap();
            let r = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "ponte::testes::ser05_prazo_do_lp_inclui_a_espera_da_sessao", "--nocapture"])
                .env("PATH", &pasta)
                .env("RUSTINHO_PROVA_FILA", "1")
                .current_dir(&pasta)
                .status()
                .unwrap();
            assert!(r.success());
            assert_eq!(std::fs::metadata(pasta.join("recebido")).unwrap().len(), 0);
            return;
        }
        assert_eq!(std::env::var_os("PATH").unwrap(), std::env::current_dir().unwrap().as_os_str());
        let g: Guardado = Arc::new(Mutex::new(None));
        let outro = g.clone();
        let (pronto, pronto_rx) = mpsc::channel();
        let (soltar, liberar) = mpsc::channel();
        let tarefa = std::thread::spawn(move || {
            let _ocupada = travar(&outro);
            pronto.send(()).unwrap();
            let _ = liberar.recv_timeout(Duration::from_millis(1200));
        });
        pronto_rx.recv().unwrap();
        let mut sessao = SessaoPdf(Some(Box::new(move || travar(&g).is_none())));
        let pdf = cxx_qt_lib::QByteArray::from(&b"%PDF-ficticio"[..]);
        let inicio = Instant::now();
        let r = qobject::rustinho_enviar_verificado(&pdf, 250, &mut sessao);
        let levou = inicio.elapsed();
        let _ = soltar.send(());
        tarefa.join().unwrap();
        assert_eq!(r, -1);
        assert!(levou < Duration::from_millis(800), "esperou {levou:?} pela trava");
    }

    #[test]
    fn ser05_pdf_so_ganha_nome_ao_entregar_na_sessao_vigente() {
        if std::env::var_os("RUSTINHO_TESTE_FILHO_PDF").is_some() {
            std::process::exit(receber_pdf());
        }
        let raiz = std::env::temp_dir().join(format!("rustinho-pdf-{}", rustinho_nucleo::tempo::novo_id()));
        let destino = raiz.join("teste.pdf");
        let bytes = cxx_qt_lib::QByteArray::from(&b"%PDF-ficticio"[..]);
        let pronto = salvar_pdf(destino.to_str().unwrap(), &bytes).unwrap();
        let publicado =
            || std::fs::read_dir(&raiz).unwrap().flatten().any(|a| a.path().extension().is_some_and(|e| e == "pdf"));
        assert!(!publicado(), "a janela ainda não conferiu a sessão de quem pediu");
        // O Qt descartou o resultado porque o operador saiu.
        drop(pronto);
        let limite = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while std::fs::read_dir(&raiz).unwrap().count() > 0 && std::time::Instant::now() < limite {
            assert!(!publicado(), "entregou depois da saída");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(std::fs::read_dir(&raiz).unwrap().count(), 0);
        let outro = salvar_pdf(destino.to_str().unwrap(), &bytes).unwrap();
        let mut entrega = outro.preparar_entrega().unwrap();
        assert!(entrega.conferir_destino());
        let caminho = entrega.confirmar().unwrap();
        assert!(publicado());
        assert_eq!(std::fs::read(caminho).unwrap(), bytes.as_slice());
        assert_eq!(std::fs::read_dir(&raiz).unwrap().count(), 1);
    }

    /// J06. Abrir o PDF só merece aviso quando a pessoa esperava uma folha impressa.
    #[test]
    fn j06_impressao_direta_que_falha_avisa() {
        let r: serde_json::Value = serde_json::from_str(&resposta_da_impressao("/x/venda.pdf", true, false)).unwrap();
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["erro"], NAO_IMPRIMIU);
        assert_eq!(r["dados"]["caminho"], "/x/venda.pdf");
        let r: serde_json::Value = serde_json::from_str(&resposta_da_impressao("/x/venda.pdf", false, false)).unwrap();
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["dados"]["impresso"], false);
        assert!(r["erro"].is_null());
        let r: serde_json::Value = serde_json::from_str(&resposta_da_impressao("/x/venda.pdf", true, true)).unwrap();
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["dados"]["impresso"], true);
    }

    #[test]
    fn t04_trava_solta_mesmo_se_a_tarefa_parar_com_erro() {
        let ocupado = Arc::new(AtomicBool::new(false));
        let liberacao = comecar(&ocupado).unwrap();
        let tarefa = std::thread::spawn(move || {
            let _liberacao = liberacao;
            panic!("erro inesperado de propósito");
        });
        assert!(tarefa.join().is_err());
        assert!(!ocupado.load(Ordering::SeqCst), "a trava não pode ficar presa");
    }

    /// 010 (T009b): o botão da loja nova só existe com a recusa de antes da Beta (o texto exato), e não com outro
    /// erro ao abrir, nem com o banco aberto ou ainda não lido.
    #[test]
    fn t009b_so_a_recusa_de_antes_da_beta_libera_a_loja_nova() {
        let antes = Some(Err(rustinho_nucleo::banco::TEXTO_ANTES_DA_BETA.to_string()));
        assert!(e_recusa_de_antes_da_beta(&antes));
        assert!(!e_recusa_de_antes_da_beta(&Some(Err("Não consegui abrir o banco de dados em /x. y".into()))));
        assert!(!e_recusa_de_antes_da_beta(&None));
        let aberto = Some(Ok(Servico::em_memoria().unwrap()));
        assert!(!e_recusa_de_antes_da_beta(&aberto));
    }

    /// 010 (T009b): a tela recebe só o nome da pasta guardada (sem o caminho inteiro), ou o erro em texto simples.
    #[test]
    fn t009b_o_resultado_da_loja_nova_para_a_tela() {
        let pasta = std::path::PathBuf::from("/home/ana/.local/share/rustinho/lojas-guardadas/2026-12-06-031500");
        let (erro, nome) = resultado_da_loja_nova(Ok((pasta, Vec::new())));
        assert_eq!((erro.as_str(), nome.as_str()), ("", "lojas-guardadas/2026-12-06-031500"));
        let (erro, nome) = resultado_da_loja_nova(Err(rustinho_nucleo::Erro::validacao("Não deu.")));
        assert_eq!((erro.as_str(), nome.as_str()), ("Não deu.", ""));
    }

    /// 010 (T009b, parecer 95, B-7): a guarda que falha com a loja ainda de antes da Beta repõe a recusa (o botão
    /// fica); se a loja já não é de antes da Beta, a próxima abertura lê o banco de novo; o que já estava fica.
    #[test]
    fn t009b_b7_a_guarda_que_falha_mantem_a_recusa() {
        let mut g = None;
        repor_a_recusa(&mut g, true);
        assert!(e_recusa_de_antes_da_beta(&g), "o botão some depois da falha");
        let mut g = None;
        repor_a_recusa(&mut g, false);
        assert!(g.is_none());
        let mut g = Some(Err("outro".to_string()));
        repor_a_recusa(&mut g, true);
        assert!(matches!(&g, Some(Err(m)) if m == "outro"));
    }

    /// 010 (T024b, B5): a tela só esconde o "Tentar de novo" e mostra o botão próprio com a frase exata do núcleo
    /// (não com um texto parecido, nem com o banco aberto ou ainda não lido).
    #[test]
    fn t024b_b5_os_leitores_so_dizem_sim_com_a_frase_exata() {
        let falhou = Some(Err(rustinho_nucleo::migracao::TEXTO_ATUALIZACAO_FALHOU.to_string()));
        let mais_nova = Some(Err(rustinho_nucleo::banco::TEXTO_VERSAO_MAIS_NOVA.to_string()));
        let parecido = Some(Err(format!("{} ", rustinho_nucleo::migracao::TEXTO_ATUALIZACAO_FALHOU)));
        let outro = Some(Err(rustinho_nucleo::erro::TEXTO_FRASE_SEGURA.to_string()));
        assert!(e_atualizacao_falhou(&falhou));
        assert!(!e_versao_mais_nova(&falhou));
        assert!(e_versao_mais_nova(&mais_nova));
        assert!(!e_atualizacao_falhou(&mais_nova));
        for g in [&parecido, &outro, &None] {
            assert!(!e_atualizacao_falhou(g));
            assert!(!e_versao_mais_nova(g));
        }
        let aberto = Some(Ok(Servico::em_memoria().unwrap()));
        assert!(!e_atualizacao_falhou(&aberto));
        assert!(!e_versao_mais_nova(&aberto));
    }

    /// 010 (T024b, B5b): tentar abrir de novo esquece só o erro guardado comum; com o banco aberto ou com a recusa
    /// da loja de antes da Beta, nada muda; com outra operação rodando, não tenta.
    #[test]
    fn t024b_b5b_tentar_abrir_de_novo_esquece_so_o_erro_comum() {
        assert!(pode_tentar(false, false));
        assert!(!pode_tentar(true, false));
        assert!(!pode_tentar(false, true));
        assert!(!pode_tentar(true, true));

        let mut g: Option<Result<Servico, String>> = None;
        assert!(zerar_para_tentar(&mut g));
        assert!(g.is_none());

        let mut g = Some(Err(rustinho_nucleo::erro::TEXTO_FRASE_SEGURA.to_string()));
        assert!(zerar_para_tentar(&mut g), "o erro comum é esquecido");
        assert!(g.is_none(), "a próxima chamada abre de novo");

        let mut g = Some(Err(rustinho_nucleo::banco::TEXTO_ANTES_DA_BETA.to_string()));
        assert!(!zerar_para_tentar(&mut g));
        assert!(e_recusa_de_antes_da_beta(&g), "a recusa da loja de antes da Beta fica (o botão é outro)");

        let mut g = Some(Ok(Servico::em_memoria().unwrap()));
        assert!(!zerar_para_tentar(&mut g));
        assert!(matches!(g, Some(Ok(_))), "o banco aberto não sai");
    }
}
fn entregar_pdf(caminho: &str, direto: bool, impresso: bool, abrir: impl FnOnce() -> bool) -> String {
    if !impresso && !abrir() {
        let caminho = crate::print::sem_prefixo_estendido(caminho);
        let aviso = if direto { "Não consegui imprimir nem abrir o PDF." } else { "Não consegui abrir o PDF." };

        return serde_json::json!({
            "ok": false,
            "erro": format!("{aviso} Salvei o arquivo em {caminho}"),
            "campo": "impressora",
            "dados": {
                "caminho": caminho,
                "impresso": false
            }
        })
        .to_string();
    }

    resposta_da_impressao(caminho, direto, impresso)
}

#[cfg(test)]
#[test]
fn ser05_ao_falhar_mostra_o_caminho_do_pdf_sem_o_prefixo_do_windows() {
    for (interno, visivel) in [
        (r"\\?\C:\Teste\folha.pdf", r"C:\Teste\folha.pdf"),
        (r"\\?\UNC\rede\teste\folha.pdf", r"\\rede\teste\folha.pdf"),
    ] {
        let r: serde_json::Value = serde_json::from_str(&entregar_pdf(interno, false, false, || false)).unwrap();
        assert_eq!(r["dados"]["caminho"], visivel);
        assert!(r["erro"].as_str().unwrap().ends_with(visivel));
    }
}

#[cfg(test)]
#[test]
fn r15_abertura_recusada() {
    let p = "/Loja Sul/Impressões/teste.pdf";

    for direto in [false, true] {
        let mut n = 0;

        let s = entregar_pdf(p, direto, false, || {
            n += 1;
            false
        });

        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(n, 1);

        let msg = if direto { "Não consegui imprimir nem abrir o PDF." } else { "Não consegui abrir o PDF." };

        assert!(v["ok"] == false && v["erro"] == format!("{msg} Salvei o arquivo em {p}"), "R15_abertura_recusada");

        assert_eq!(v["dados"]["caminho"], p);
        assert_eq!(v["dados"]["impresso"], false);

        assert_eq!(entregar_pdf(p, direto, false, || true), resposta_da_impressao(p, direto, false));
    }

    assert_eq!(entregar_pdf(p, true, true, || panic!()), resposta_da_impressao(p, true, true));
}
