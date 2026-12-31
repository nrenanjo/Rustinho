//! A empresa da loja não pode ser a fornecedora do próprio cadastro.
//! Esta conferência é comum à ficha, aos códigos e aos lançamentos.

use crate::erro::{Erro, Resultado};
use rusqlite::{params, Connection};

pub(crate) fn conferir_documento_fornecedor(conn: &Connection, documento: &str, campo: &str) -> Resultado<()> {
    if crate::config::cnpj_configurado(conn)?.as_deref() == Some(documento) {
        return Err(Erro::campo(campo, "A própria loja não pode ser fornecedora. Confira o documento."));
    }
    Ok(())
}

/// Uma seleção antiga pode ter sido feita antes da troca do CNPJ da loja.
pub(crate) fn conferir_selecao_fornecedor(conn: &Connection, id: &str, campo: &str) -> Resultado<()> {
    if let Some(loja) = crate::config::cnpj_configurado(conn)? {
        let propria: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM pessoa WHERE id=?1 AND documento=?2)",
            params![id, loja],
            |r| r.get(0),
        )?;
        if propria {
            return Err(Erro::campo(campo, "A própria loja não pode ser fornecedora. Confira o cadastro."));
        }
    }
    Ok(())
}
