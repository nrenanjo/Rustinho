//! 0.9.19 Beta, fase B (010; T005 F11 e B6 da revisão intermediária, T006a): a marca da exceção do registro da loja.
//!
//! Os gatilhos das 5 tabelas da 0035 e da `loja_livres` da 0036 (6 tabelas) barram `UPDATE` e `DELETE` fora da exceção
//! ([`com_excecao`]). A marca é **da
//! conexão**: o número dela (`rustinho_conexao()`) fica guardado nesta linha de execução enquanto `f` roda, e a função
//! SQL `rustinho_excecao_do_registro()` (registrada pelo `banco`) só a vê ligada naquela conexão.
//!
//! Mora num módulo próprio, sem dependências, para o `banco` (que registra a função) e a troca (que usa a exceção) não
//! dependerem um do outro (T006a: o teste de dependências acusou o ciclo `protocolo4 → banco → backup → protocolo4`).

use std::cell::Cell;

use rusqlite::Connection;

use crate::erro::Resultado;

thread_local!(static MARCA: Cell<Option<i64>> = const { Cell::new(None) });

/// A marca está ligada para a conexão de número `conexao`?
pub(crate) fn ligada_para(conexao: i64) -> bool {
    MARCA.with(|c| c.get() == Some(conexao))
}

/// Há uma marca ligada nesta linha de execução (de alguma conexão)? Só para os testes.
#[cfg(test)]
pub(crate) fn excecao_ligada() -> bool {
    MARCA.with(|c| c.get().is_some())
}

/// Roda `f` com a marca da exceção ligada **para a conexão `conn`** (pelo número dela, `rustinho_conexao()`): só nela,
/// e só dentro de `f`, um `UPDATE` ou `DELETE` nas 6 tabelas passa: a saída da retirada que deixou de ser canônica, a
/// da aprovação com a mesma identidade e resumo maior, a da saída de conta fora das 3 menores (T016), a do item
/// `livres` que não é o escolhido (T020), e a limpeza da desistência e da restauração. Outra
/// conexão, mesmo na mesma linha de execução, continua barrada. A marca volta ao valor de antes ao sair, mesmo num erro
/// ou num pânico. Uma conexão sem as funções do programa falha aqui.
pub(crate) fn com_excecao<T>(conn: &Connection, f: impl FnOnce() -> Resultado<T>) -> Resultado<T> {
    struct Volta(Option<i64>);
    impl Drop for Volta {
        fn drop(&mut self) {
            MARCA.with(|c| c.set(self.0));
        }
    }
    let numero: i64 = conn.query_row("SELECT rustinho_conexao()", [], |l| l.get(0))?;
    let _volta = Volta(MARCA.with(|c| c.replace(Some(numero))));
    f()
}
