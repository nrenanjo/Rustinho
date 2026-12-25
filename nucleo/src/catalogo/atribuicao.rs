//! Quem dá os códigos das faixas às peças, clientes e fornecedores que estão
//! com código a definir.
//!
//! Fica acima de `faixas` (que dá os números), de `produtos` e de `pessoas`
//! (que gravam o código no cadastro). Os cadastros chamam as faixas; as faixas
//! não chamam os cadastros; e nenhum dos três chama este módulo.

use rusqlite::{Connection, TransactionBehavior};

use crate::erro::{Erro, Resultado};
use crate::faixas::{
    bloqueio, conferir_arquivo, conferir_computador, dispositivo, gerar_para_peca, gerar_para_pessoa, manter_faixas,
    texto_sem_poder_dar,
};

/// Manutenção (a cada poucos segundos e depois de cada troca de dados): o
/// distribuidor cria a própria faixa quando falta, e as peças deste caixa
/// com código a definir recebem código. Devolve quantas receberam.
pub fn manter(conn: &mut Connection) -> Resultado<usize> {
    manter_faixas(conn)?;
    atribuir_pendentes(conn)
}

/// As peças, clientes e fornecedores deste caixa que estão com código a
/// definir recebem código da faixa (os dos outros caixas, eles mesmos dão).
/// Devolve quantos receberam.
pub fn atribuir_pendentes(conn: &mut Connection) -> Resultado<usize> {
    if bloqueio(conn)?.is_some() {
        return Ok(0);
    }
    let eu = dispositivo(conn)?;
    let ids: Vec<String> = conn
        .prepare_cached(
            "SELECT id FROM produto WHERE codigo = '' AND dispositivo = ?1 ORDER BY criado_em, id LIMIT 2000",
        )?
        .query_map([&eu], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    let pessoas: Vec<String> = conn
        .prepare_cached(
            "SELECT id FROM pessoa WHERE codigo = '' AND dispositivo = ?1 ORDER BY criado_em, id LIMIT 2000",
        )?
        .query_map([&eu], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    if ids.is_empty() && pessoas.is_empty() {
        return Ok(0);
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut n = 0;
    for id in ids {
        let Some(c) = gerar_para_peca(&tx)? else { break };
        if crate::produtos::definir_codigo(&tx, &eu, &id, &c)? {
            n += 1;
        }
    }
    for id in pessoas {
        let Some(c) = gerar_para_pessoa(&tx)? else { break };
        if crate::pessoas::definir_codigo(&tx, &eu, &id, &c)? {
            n += 1;
        }
    }
    tx.commit()?;
    Ok(n)
}

/// O gerente dá código a todas as peças com código a definir, de qualquer
/// caixa, pela faixa deste (quando o caixa que criou não volta mais).
pub fn definir_todos_pendentes(conn: &Connection) -> Resultado<usize> {
    let eu = dispositivo(conn)?;
    let ids: Vec<String> = conn
        .prepare_cached("SELECT id FROM produto WHERE codigo = '' ORDER BY criado_em, id")?
        .query_map([], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    let mut n = 0;
    for id in ids {
        let Some(c) = gerar_para_peca(conn)? else {
            return Err(Erro::validacao(texto_sem_poder_dar(conn)?));
        };
        if crate::produtos::definir_codigo(conn, &eu, &id, &c)? {
            n += 1;
        }
    }
    Ok(n)
}

/// O mesmo para clientes e fornecedores com código a definir.
pub fn definir_todas_pessoas_pendentes(conn: &Connection) -> Resultado<usize> {
    let eu = dispositivo(conn)?;
    let ids: Vec<String> = conn
        .prepare_cached("SELECT id FROM pessoa WHERE codigo = '' ORDER BY criado_em, id")?
        .query_map([], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    let mut n = 0;
    for id in ids {
        let Some(c) = gerar_para_pessoa(conn)? else {
            return Err(Erro::validacao(texto_sem_poder_dar(conn)?));
        };
        if crate::pessoas::definir_codigo(conn, &eu, &id, &c)? {
            n += 1;
        }
    }
    Ok(n)
}

/// Ao abrir o banco: confere o arquivo, escolhe o distribuidor (loja de
/// antes das faixas) e faz a manutenção.
pub fn preparar(conn: &mut Connection, computador: Option<&str>) -> Resultado<()> {
    // Nada disto impede o banco de abrir: o que falhar fica no registro e a
    // manutenção roda de novo a cada poucos segundos.
    if let Err(e) = conferir_computador(conn, computador) {
        crate::registro::anotar(&format!("códigos das peças: identidade do computador: {e}"));
    }
    if let Err(e) = conferir_arquivo(conn) {
        crate::registro::anotar(&format!("códigos das peças: arquivo ao lado do banco: {e}"));
    }
    if let Err(e) = manter(conn) {
        crate::registro::anotar(&format!("códigos das peças: {e}"));
    }
    Ok(())
}
