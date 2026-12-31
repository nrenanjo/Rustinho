//! T023 (016): o modo de teste do cartão do código de recuperação. Este módulo só existe no build de teste
//! (`--features build-de-teste`): o programa da loja não tem o argumento nem o código que grava o plano.
//!
//! `rustinho --teste-cartao-codigo <entrada.json> <saida.png> <plano.json>` desenha o cartão com os dados da entrada,
//! grava o PNG e o plano do desenho e sai, sem abrir janela nem o banco.
//!
//! T024 (N-54): `rustinho --teste-salvar-cartao <entrada.json> <destino>` grava o cartão pelo mesmo caminho do "Print" (a
//! conferência do destino, `print.rs`, e a gravação, `ponte::gravar_o_cartao`), fora da linha principal como ele, e sai com
//! o resultado (0 a 4, `app/cpp/print.h`; 13 se não abriu a entrada). O roteiro `app/testes/t024_gravacao.py` confere a
//! permissão, a troca de uma vez, a falha no meio (`RUSTINHO_TESTE_PRINT_FALHA=meio`), o teto
//! (`RUSTINHO_TESTE_PRINT_TETO`) e o destino trocado no meio (`RUSTINHO_TESTE_PRINT_PAUSA`), que só o build de teste lê.
//!
//! 017 (T012): `rustinho --teste-fechar-gravando <entrada.json> <destino>` abre o programa, fecha-o e só grava o cartão
//! depois de o laço da janela acabar: o `main` tem de esperar por ele. Com `RUSTINHO_TESTE_PRINT_PARADO=1`, a gravação
//! nunca termina (o disco parado). O roteiro é o `app/testes/print_ao_fechar.py`.

use std::ffi::{c_char, c_int, CString, OsString};

use cxx_qt_lib::QGuiApplication;

extern "C" {
    fn rustinho_teste_cartao(entrada: *const c_char, png: *const c_char, plano: *const c_char) -> c_int;
    fn rustinho_teste_fechar_sozinho();
    fn rustinho_teste_laco_acabou() -> bool;
}

/// O argumento que liga o modo de teste.
const MARCA: &str = "--teste-cartao-codigo";
/// O argumento do modo de teste da gravação do "Print" (T024).
const MARCA_SALVAR: &str = "--teste-salvar-cartao";

/// O argumento do modo de teste do fechamento com o cartão sendo gravado (T012 da 017).
const MARCA_FECHAR: &str = "--teste-fechar-gravando";

// Provas de concorrência em uma janela Qt de verdade, com o serviço e
// os sinais normais do Rustinho. A loja e a pessoa são fictícias em memória.
pub fn janela_de_teste() -> bool {
    std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--teste-janela-cartao"))
}

pub fn etapa(etapa: &str) -> bool {
    std::env::var("RUSTINHO_TESTE_JANELA_CARTAO").as_deref() == Ok(etapa)
}

pub fn pausa(etapa_atual: &str) {
    if !etapa(etapa_atual) {
        return;
    }
    let Some(sinal) = std::env::var_os("RUSTINHO_TESTE_PRINT_TRAVA") else { return };
    // O processo da janela e o gravador compartilham a mesma saída.
    // Enviar a linha completa para não intercalar a fase com mensagens do Qt.
    let linha = format!("teste: pausa {etapa_atual}\n");
    let _ = std::io::Write::write_all(&mut std::io::stderr().lock(), linha.as_bytes());
    let fim = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !std::path::Path::new(&sinal).exists() && std::time::Instant::now() < fim {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

use std::sync::atomic::{AtomicBool, Ordering};
static EM_CHAMADA: AtomicBool = AtomicBool::new(false);
static EM_ENTREGA: AtomicBool = AtomicBool::new(false);

fn esperar_marca(marca: &AtomicBool) {
    let limite = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while !marca.load(Ordering::Acquire) && std::time::Instant::now() < limite {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

pub fn entre_consulta_e_trava(qual: &str) {
    if !etapa(qual) {
        return;
    }
    EM_CHAMADA.store(true, Ordering::Release);
    esperar_marca(&EM_ENTREGA);
    eprintln!("teste: consultou ocupado antes da entrega");
}

pub fn antes_da_reserva() {
    if etapa("chamar") || etapa("consultar") {
        esperar_marca(&EM_CHAMADA);
    }
}

pub fn sessao_em_entrega() {
    EM_ENTREGA.store(true, Ordering::Release);
}

pub fn janela() -> Option<String> {
    if !janela_de_teste() {
        return None;
    }
    let fase = std::env::var("RUSTINHO_TESTE_JANELA_CARTAO").ok()?;
    let endereco = std::env::var("RUSTINHO_TESTE_JANELA_ENDERECO").ok()?;
    let qml = r#"
import QtQuick
import QtQuick.Window
import rustinho
Window {
    id: janela
    visible: true
    width: 360
    height: 220
    property string fase: FASE_DA_PROVA
    property string endereco: ENDERECO_DA_PROVA
    property string dados: ""
    property int pulsos: 0
    Text { text: janela.pulsos }
    onFrameSwapped: if (pulsos > 0) console.log("teste: quadro", pulsos)
    Timer { interval: 60; running: true; repeat: true; onTriggered: janela.pulsos++ }
    Timer { interval: 24000; running: true; onTriggered: Qt.exit(3) }
    Timer { id: fim; interval: 1000; onTriggered: Qt.quit() }
    function conferir(resposta) {
        const r = JSON.parse(resposta)
        if (r.situacao === "salvando") return
        console.log("teste: cartão", r.situacao)
        if (r.situacao === "substituir" && (fase === "confirmar" || fase === "trocado")) {
            Qt.callLater(function() {
                janela.fase = "confirmado"
                janela.conferir(Sistema.salvar_cartao_do_codigo(endereco, dados, true))
            })
        } else fim.start()
    }
    Connections {
        target: Sistema
        function onSalvou(numero, resposta) { janela.conferir(resposta) }
        function onConsultado(canal, pedido, resposta) {
            if (resposta.indexOf("Aguarde") >= 0) console.log("teste: consulta recusada sem espera")
        }
        function onTerminou(pedido, resposta) {
            console.log("teste: PDF terminou")
            if (resposta) {
                const r = JSON.parse(resposta)
                console.log(r.ok ? "teste: PDF entregue" : "teste: PDF recusado")
            }
            fim.start()
        }
    }
    Timer {
        interval: 60
        running: true
        onTriggered: {
            const inicio = {loja:"Loja Teste", caixa:"Caixa 1", nome:"Ana", senha:"balcao-azul-2026", senha2:"balcao-azul-2026"}
            if (!JSON.parse(Sistema.chamar("configurar_inicio", JSON.stringify(inicio))).ok) { Qt.exit(4); return }
            console.log("teste: sessão ativa")
            if (fase === "escrita" || fase === "troca" || fase === "limpeza" ||
                fase === "ultima_leitura" || fase === "entrega_pdf" || fase === "fila_pdf") {
                if (!Sistema.imprimir("venda", "prova")) Qt.exit(5)
                if (FECHAR_COM_PDF) fim.start()
                return
            }
            const d = JSON.parse(Sistema.chamar("codigo_de_recuperacao_ver", "")).dados
            dados = JSON.stringify({codigo:d.codigo, matriz:d.matriz, loja:d.loja, computador:d.computador, geradoEm:d.geradoEm})
            janela.conferir(Sistema.salvar_cartao_do_codigo(endereco, dados, false))
            if (fase === "chamar") {
                if (Sistema.chamar("sair", "{}").indexOf("Aguarde") >= 0) console.log("teste: saída recusada sem espera")
            } else if (fase === "consultar") {
                Sistema.consultar("prova", "produtos_buscar", "{}")
            }
        }
    }
}
"#;
    Some(
        qml.replace("FASE_DA_PROVA", &serde_json::json!(fase).to_string())
            .replace(
                "FECHAR_COM_PDF",
                if std::env::var_os("RUSTINHO_TESTE_FECHAR_COM_PDF").is_some() { "true" } else { "false" },
            )
            .replace("ENDERECO_DA_PROVA", &serde_json::json!(endereco).to_string()),
    )
}

/// Com o argumento do modo de teste, desenha o cartão e encerra o programa com o resultado; sem ele, não faz nada.
pub fn talvez_rodar() {
    let args: Vec<OsString> = std::env::args_os().collect();
    let texto = |a: &OsString| CString::new(a.to_string_lossy().into_owned()).unwrap_or_default();
    if args.get(1).map(|a| a == MARCA_SALVAR) == Some(true) {
        if args.len() != 4 {
            eprintln!("uso: rustinho {MARCA_SALVAR} <entrada.json> <destino>");
            std::process::exit(2);
        }
        std::process::exit(salvar(&args[2], &args[3].to_string_lossy()));
    }
    if args.get(1).map(|a| a == MARCA) != Some(true) {
        return;
    }
    if args.len() != 5 {
        eprintln!("uso: rustinho {MARCA} <entrada.json> <saida.png> <plano.json>");
        std::process::exit(2);
    }
    let (entrada, png, plano) = (texto(&args[2]), texto(&args[3]), texto(&args[4]));
    // SAFETY: os três ponteiros vêm de CString vivas até o fim da chamada; o C++ só os lê.
    let codigo = unsafe { rustinho_teste_cartao(entrada.as_ptr(), png.as_ptr(), plano.as_ptr()) };
    std::process::exit(codigo);
}

/// Com o argumento do modo de teste do fechamento, começa uma gravação que só anda depois de o laço da janela acabar, e
/// pede para o programa fechar.
pub fn talvez_fechar_gravando() {
    let args: Vec<OsString> = std::env::args_os().collect();
    if args.get(1).map(|a| a == MARCA_FECHAR) != Some(true) {
        return;
    }
    let (Some(entrada), Some(destino)) = (args.get(2), args.get(3)) else {
        eprintln!("uso: rustinho {MARCA_FECHAR} <entrada.json> <destino>");
        std::process::exit(2);
    };
    let dados = std::fs::read(entrada).expect("a entrada do teste");
    let destino = std::path::PathBuf::from(destino);
    let parado = std::env::var_os("RUSTINHO_TESTE_PRINT_PARADO").is_some();
    let cartao = crate::print::Cartao::novo(1);
    let responder = crate::ponte::responder_print(cartao.clone(), |_| {});
    let pdf = std::env::var("RUSTINHO_TESTE_PRINT_PDF").ok().and_then(|c| {
        if let Some(sinal) = std::env::var_os("RUSTINHO_TESTE_PDF_EM_ANDAMENTO") {
            std::thread::spawn(move || {
                let _arquivo = crate::ponte::pdf_de_teste_aguardando(&c);
            });
            let limite = std::time::Instant::now() + std::time::Duration::from_secs(15);
            while !std::path::Path::new(&sinal).exists() {
                assert!(std::time::Instant::now() < limite, "PDF de teste não chegou ao ponto de pausa");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            None
        } else {
            Some(crate::ponte::pdf_de_teste_aguardando(&c))
        }
    });
    let gravar = move |()| {
        let _pdf_aguardando_a_janela = pdf;
        // SAFETY: só lê uma marca.
        while parado || !unsafe { rustinho_teste_laco_acabou() } {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let ambiente = |v: &str| std::env::var_os(v);
        let (_, lugar) = crate::print::conferir_destino(&destino, &[], &ambiente, None);
        let resultado = crate::ponte::gravar_o_cartao(lugar, &dados, cartao.clone(), |_, _, liberar| liberar());
        eprintln!("gravou: {resultado}");
        crate::ponte::resposta_da_gravacao(&cartao, resultado)
    };
    let na_hora = crate::print::fora_da_janela(Default::default(), String::new(), || Ok(()), gravar, responder);
    assert!(na_hora.is_none(), "a gravação de teste não começou");
    // SAFETY: o aplicativo Qt já existe, e estamos na linha dele.
    unsafe { rustinho_teste_fechar_sozinho() };
}

fn salvar(entrada: &OsString, destino: &str) -> i32 {
    if std::env::var_os("QT_QPA_PLATFORM").is_none_or(|v| v.is_empty()) {
        std::env::set_var("QT_QPA_PLATFORM", "offscreen");
    }
    let _app = QGuiApplication::new();
    let Ok(dados) = std::fs::read(entrada) else {
        eprintln!("teste do Print: não abri a entrada");
        return 13;
    };
    if !crate::print::caminho_aceito(destino) {
        return crate::ponte::PRINT_CAMINHO_INVALIDO;
    }
    let destino = std::path::PathBuf::from(destino);
    let tarefa = std::thread::spawn(move || {
        let montagens = std::fs::read_to_string("/proc/self/mountinfo").ok();
        let ambiente = |v: &str| std::env::var_os(v);
        let (_, lugar) = crate::print::conferir_destino(&destino, &[], &ambiente, montagens.as_deref());
        crate::ponte::gravar_o_cartao(lugar, &dados, crate::print::Cartao::novo(1), move |_, definitivo, liberar| {
            let liberou = liberar();
            if definitivo && std::env::var_os("RUSTINHO_TESTE_SESSAO_ATE_ENTREGA").is_some() {
                if destino.is_file() {
                    eprintln!("teste: sessão até entrega");
                } else {
                    eprintln!("teste: sessão liberada antes da entrega");
                }
            }
            liberou
        })
    });
    tarefa.join().expect("a gravação de teste")
}
