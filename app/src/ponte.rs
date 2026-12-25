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
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("rustinho/cpp/pdf.h");
        fn rustinho_gerar_pdf(html: &QString, caminho: &QString) -> bool;
        fn rustinho_abrir_arquivo(caminho: &QString) -> bool;
        fn rustinho_gerar_etiquetas(json: &QString, caminho: &QString) -> bool;
        fn rustinho_imprimir_html(html: &QString) -> bool;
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
        fn rustinho_salvar_cartao(caminho: &QString, dados: &[u8]) -> i32;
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
        /// Devolve JSON: {ok, caminho, impresso} ou {ok: false, erro}.
        #[qinvokable]
        fn imprimir(self: Pin<&mut Self>, tipo: &QString, id: &QString) -> QString;

        /// Arquivo escolhido na tela → caminho que o núcleo consegue abrir.
        /// No Android, o "content://" vira uma cópia na pasta do app.
        #[qinvokable]
        fn arquivo_local(self: &Self, endereco: &QString) -> QString;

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
    aperto_pronto: Option<(i32, Result<rustinho_nucleo::api::ConclusaoDeAperto, String>, Liberacao)>,
    pedidos: i32,
    /// R2.8 (R7): o lugar da última pergunta da nuvem ou da rede. O "Salvar aqui mesmo assim" só vale para ele.
    print_perguntado: Arc<Mutex<Option<std::path::PathBuf>>>,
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
struct PedidoDoPrint {
    endereco: String,
    dados: Segredo,
    mesmo_assim: bool,
    perguntado: Arc<Mutex<Option<std::path::PathBuf>>>,
    guardado: Guardado,
}

impl PedidoDoPrint {
    /// D31 e R7: o destino, resolvido uma vez. Devolve o lugar conferido (None se a pasta não abre) e os dados, ou a
    /// resposta para a tela quando não é para gravar.
    fn conferir(self) -> Result<(Option<crate::print::Lugar>, Segredo), String> {
        use crate::print::Destino;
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
        let (destino, lugar) = crate::print::conferir_destino(&caminho, &copias, &ambiente, montagens.as_deref());
        // A pessoa aceitou o lugar da pergunta: se o endereço agora leva a outro, pergunta de novo.
        let real = lugar.as_ref().map_or(caminho, |l| l.real());
        let mut perguntado = self.perguntado.lock().unwrap_or_else(|e| e.into_inner());
        let mesmo_assim = self.mesmo_assim && perguntado.as_ref() == Some(&real);
        match destino {
            Destino::DasCopias => Err(resposta_do_print("copias", "")),
            Destino::NuvemOuRede if !mesmo_assim => {
                *perguntado = Some(real);
                Err(resposta_do_print("nuvem", ""))
            }
            _ => {
                *perguntado = None;
                Ok((lugar, self.dados))
            }
        }
    }
}

/// Desenha e grava o cartão no lugar conferido (sem lugar, a pasta não abre e nada é gravado). Devolve o resultado do
/// `rustinho_salvar_cartao` (print.h).
pub fn gravar_o_cartao(lugar: Option<&crate::print::Lugar>, dados: &[u8]) -> i32 {
    #[cfg(feature = "build-de-teste")]
    crate::print::pausa_de_teste();
    if cfg!(feature = "build-de-teste") {
        DESENHOS_DO_PRINT.fetch_add(1, Ordering::SeqCst);
    }
    let caminho = lugar.and_then(crate::print::Lugar::para_gravar).unwrap_or_default();
    qobject::rustinho_salvar_cartao(&QString::from(&caminho), dados)
}

/// 016 T024: o resultado do Print para a tela.
fn resposta_do_print(situacao: &str, erro: &str) -> String {
    serde_json::json!({ "situacao": situacao, "erro": erro }).to_string()
}

/// 016 T024: a situação e a frase de cada resultado do `rustinho_salvar_cartao` (print.h). Revisão 32, achado 5
/// (contrato §9 "Depois"): o lugar que não serve e a gravação que falhou são "outro_lugar", e o diálogo abre de novo;
/// o desenho que não saiu (e o teto) é "erro": o código continua na tela, para anotar no papel.
fn resultado_do_print(codigo: i32) -> (&'static str, &'static str) {
    match codigo {
        PRINT_CAMINHO_INVALIDO => ("outro_lugar", PRINT_ERRO_LUGAR),
        2 | 3 => ("erro", PRINT_ERRO_DESENHO),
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

/// Abre o serviço do núcleo (só uma vez).
fn abrir_servico() -> Result<Servico, String> {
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

/// Antes de abrir o banco (na linha da janela): o núcleo compara a
/// identidade deste computador com a que o banco guardou (cópia do banco).
fn definir_computador_se_preciso(g: &Guardado) {
    if travar(g).is_none() {
        rustinho_nucleo::computador::definir(&qobject::rustinho_identidade_do_computador().to_string());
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

impl qobject::Sistema {
    fn guardado(&self) -> Guardado {
        self.rust().servico.clone()
    }

    pub fn arquivo_local(&self, endereco: &QString) -> QString {
        qobject::rustinho_arquivo_local(endereco)
    }

    pub fn movimento_reduzido_sistema(&self) -> bool {
        qobject::rustinho_movimento_reduzido_sistema()
    }

    pub fn anotar_desenho(&self, api: i32) {
        rustinho_nucleo::registro::anotar_desenho(api);
    }

    pub fn nome_do_print(&self, gerado_em: &QString) -> QString {
        QString::from(&crate::print::nome_sugerido(&gerado_em.to_string()))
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
        let dados = PedidoDoPrint {
            endereco: endereco.to_string(),
            dados: Segredo(String::from(dados).into_bytes()),
            mesmo_assim,
            perguntado: self.rust().print_perguntado.clone(),
            guardado: self.guardado(),
        };
        let gravar = |(lugar, dados): (Option<crate::print::Lugar>, Segredo)| {
            let codigo = gravar_o_cartao(lugar.as_ref(), &dados.0);
            if codigo == 0 {
                return resposta_do_print("salvo", "");
            }
            rustinho_nucleo::registro::anotar(&format!("Print do código: não gravou (resultado {codigo})."));
            let (situacao, frase) = resultado_do_print(codigo);
            resposta_do_print(situacao, frase)
        };
        let linha = self.qt_thread();
        let responder = move |resposta: String| {
            let _ = linha.queue(move |obj| obj.salvou(pedido, QString::from(&resposta)));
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
        definir_computador_se_preciso(&self.guardado());
        let resposta =
            com_servico(&self.guardado(), |s| s.chamar(&comando, &dados), rustinho_nucleo::api::resposta_de_erro);
        QString::from(&resposta)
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
        let guardado = self.guardado();
        definir_computador_se_preciso(&guardado);
        let mut s = travar(&guardado);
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
            self.concluir_aperto_pronto();
        }
    }

    /// Sempre na fila do Qt. Fechar ou substituir o painel antes desta chamada invalida o pedido: o resultado
    /// desistido não chega à tela, mas a senha errada conta como tentativa (parecer 71, B-1). Com uma operação
    /// normal em curso (que segura o serviço), o resultado espera o fim dela; a linha do Qt nunca espera a trava.
    fn concluir_aperto_pronto(mut self: Pin<&mut Self>) {
        if self.ocupado() {
            return;
        }
        let pronto = self.as_mut().rust_mut().aperto_pronto.take();
        if let Some((pedido, resultado, liberacao)) = pronto {
            if destino_do_aperto(self.rust().pedido_aperto, pedido) == DestinoDoAperto::Descartar {
                if let Ok(prova) = resultado {
                    com_servico(&self.guardado(), |s| s.descartar_aperto(prova), |_| ());
                }
                drop(liberacao);
                return;
            }
            self.as_mut().rust_mut().pedido_aperto = None;
            let resposta = match resultado {
                Ok(prova) => {
                    com_servico(&self.guardado(), |s| s.concluir_aperto(prova), rustinho_nucleo::api::resposta_de_erro)
                }
                Err(erro) => erro,
            };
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
            let preparado = com_servico(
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
                    obj.concluir_aperto_pronto();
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
                obj.concluir_aperto_pronto();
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
                obj.concluir_aperto_pronto();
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
                obj.concluir_aperto_pronto();
            });
        });
        true
    }

    pub fn imprimir(self: Pin<&mut Self>, tipo: &QString, id: &QString) -> QString {
        if self.ocupado() {
            return QString::from(&rustinho_nucleo::api::resposta_de_erro(AGUARDE));
        }
        let guardado = self.guardado();
        definir_computador_se_preciso(&guardado);
        let mut guarda = travar(&guardado);
        let servico = match guarda.get_or_insert_with(abrir_servico) {
            Ok(s) => s,
            Err(m) => return QString::from(&rustinho_nucleo::api::resposta_de_erro(m)),
        };
        let pedido = serde_json::json!({ "tipo": tipo.to_string(), "id": id.to_string() }).to_string();
        let resposta: serde_json::Value =
            serde_json::from_str(&servico.chamar("impressao", &pedido)).unwrap_or_default();
        if resposta["ok"] != serde_json::Value::Bool(true) {
            return QString::from(&resposta.to_string());
        }
        let dados = &resposta["dados"];
        let caminho = dados["caminho"].as_str().unwrap_or_default();
        let direto = dados["direto"].as_bool().unwrap_or(false);
        let gerou = if dados["etiquetas"].is_object() {
            // Etiquetas: desenhadas direto no PDF (medidas da folha de etiquetas).
            qobject::rustinho_gerar_etiquetas(&QString::from(&dados["etiquetas"].to_string()), &QString::from(caminho))
        } else {
            let html = dados["html"].as_str().unwrap_or_default();
            qobject::rustinho_gerar_pdf(&QString::from(html), &QString::from(caminho))
        };
        if !gerou {
            return QString::from(&rustinho_nucleo::api::resposta_de_erro("Não consegui criar o PDF."));
        }
        // Impressão direta pela impressora padrão, se configurada: no Windows
        // pelo Qt; no Linux pelo CUPS ("lp").
        let impresso = direto && {
            if cfg!(windows) {
                if dados["etiquetas"].is_object() {
                    qobject::rustinho_imprimir_etiquetas(&QString::from(&dados["etiquetas"].to_string()))
                } else {
                    qobject::rustinho_imprimir_html(&QString::from(dados["html"].as_str().unwrap_or_default()))
                }
            } else {
                std::process::Command::new("lp").arg(caminho).output().map(|s| s.status.success()).unwrap_or(false)
            }
        };
        QString::from(&entregar_pdf(caminho, direto, impresso, || {
            qobject::rustinho_abrir_arquivo(&QString::from(caminho))
        }))
    }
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
        let guardado: Guardado = Arc::new(Mutex::new(Some(Ok(Servico::em_memoria().unwrap()))));
        let perguntado = Arc::new(Mutex::new(None));
        let pedir = |mesmo_assim| {
            let pedido = PedidoDoPrint {
                endereco: format!("file://{}", atalho.join("a.png").display()),
                dados: Segredo(b"{}".to_vec()),
                mesmo_assim,
                perguntado: perguntado.clone(),
                guardado: guardado.clone(),
            };
            pedido.conferir().map(|(lugar, _)| lugar.map(|l| l.real()))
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

    /// J06: impressão direta que falha (impressora ausente) avisa que não
    /// imprimiu e que o PDF abriu; com a impressão direta desligada, o PDF é o
    /// esperado e não há aviso; impressa, "ok" como sempre.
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
