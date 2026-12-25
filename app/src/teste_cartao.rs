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

use std::ffi::{c_char, c_int, CString, OsString};

use cxx_qt_lib::QGuiApplication;

extern "C" {
    fn rustinho_teste_cartao(entrada: *const c_char, png: *const c_char, plano: *const c_char) -> c_int;
}

/// O argumento que liga o modo de teste.
const MARCA: &str = "--teste-cartao-codigo";
/// O argumento do modo de teste da gravação do "Print" (T024).
const MARCA_SALVAR: &str = "--teste-salvar-cartao";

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
        crate::ponte::gravar_o_cartao(lugar.as_ref(), &dados)
    });
    tarefa.join().expect("a gravação de teste")
}
