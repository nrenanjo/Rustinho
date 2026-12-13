//! T023 (016): o modo de teste do cartão do código de recuperação. Este módulo só existe no build de teste
//! (`--features build-de-teste`): o programa da loja não tem o argumento nem o código que grava o plano.
//!
//! `rustinho --teste-cartao-codigo <entrada.json> <saida.png> <plano.json>` desenha o cartão com os dados da entrada,
//! grava o PNG e o plano do desenho e sai, sem abrir janela nem o banco.
//!
//! T024: `rustinho --teste-salvar-cartao <entrada.json> <destino>` grava o cartão pela mesma função do "Print"
//! (`rustinho_salvar_cartao`) e sai com o resultado dela (`app/cpp/print.h`).

use std::ffi::{c_char, c_int, CString, OsString};

extern "C" {
    fn rustinho_teste_cartao(entrada: *const c_char, png: *const c_char, plano: *const c_char) -> c_int;
    fn rustinho_teste_salvar_cartao(entrada: *const c_char, destino: *const c_char) -> c_int;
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
        let (entrada, destino) = (texto(&args[2]), texto(&args[3]));
        // SAFETY: os dois ponteiros vêm de CString vivas até o fim da chamada; o C++ só os lê.
        let codigo = unsafe { rustinho_teste_salvar_cartao(entrada.as_ptr(), destino.as_ptr()) };
        std::process::exit(codigo);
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
