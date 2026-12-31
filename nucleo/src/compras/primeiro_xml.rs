//! A nota pode ficar em conferência sem uma ficha para o emitente: aqui se acham as fichas que podem ser dele.
//! Quem responde e quem grava a compra é o `compras` (`responder_fornecedor` e `atribuir_fornecedor`).
use rusqlite::Connection;
use serde::Serialize;

use crate::erro::{Erro, Resultado};
use crate::nfe_xml::{self, NotaXml};
use crate::pessoas::Emitente;
use crate::{config, documento, texto};

#[derive(Debug, Serialize)]
pub struct Possivel {
    pub(super) id: String,
    nome: String,
    cidade: String,
    telefone: String,
    pecas: i64,
}

pub(super) fn ja_tem_ficha(conn: &Connection, doc: &str) -> Resultado<bool> {
    Ok(conn
        .query_row("SELECT EXISTS(SELECT 1 FROM pessoa WHERE documento=?1 AND documento<>'')", [doc], |r| r.get(0))?)
}

pub(super) fn possiveis(conn: &Connection, emitente: &Emitente) -> Resultado<Vec<Possivel>> {
    let doc = documento::limpar(&emitente.documento);
    if doc.len() == 11 || config::cnpj_configurado(conn)?.as_deref() == Some(&doc) || ja_tem_ficha(conn, &doc)? {
        return Ok(Vec::new());
    }
    let nome = texto::compactar(&emitente.nome);
    let fantasia = texto::compactar(&emitente.fantasia);
    let mut stmt = conn.prepare_cached(
        "SELECT p.id,p.nome,p.municipio,p.uf,coalesce(nullif(p.telefone,''),p.celular),
                (SELECT count(DISTINCT produto_id) FROM produto_fornecedor WHERE fornecedor_id=p.id)
           FROM pessoa p
          WHERE p.fornecedor=1 AND p.ativo=1 AND p.documento=''
            AND (rustinho_compactar(p.nome) IN (nullif(?1,''),nullif(?2,''))
              OR (p.fantasia<>'' AND rustinho_compactar(p.fantasia) IN (nullif(?1,''),nullif(?2,''))))
          ORDER BY p.nome,p.codigo,p.id",
    )?;
    let fichas = stmt.query_map([nome, fantasia], |r| {
        let cidade: String = r.get(2)?;
        let uf: String = r.get(3)?;
        Ok(Possivel {
            id: r.get(0)?,
            nome: r.get(1)?,
            cidade: [cidade, uf].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
            telefone: r.get(4)?,
            pecas: r.get(5)?,
        })
    })?;
    let fichas = fichas.collect::<rusqlite::Result<Vec<_>>>()?;
    if !fichas.is_empty() && !documento::cnpj_valido(&doc) {
        return Err(Erro::validacao("O CNPJ da nota é inválido."));
    }
    Ok(fichas)
}

pub(super) fn nota(conn: &Connection, id: &str) -> Resultado<NotaXml> {
    let xml: String = conn.query_row("SELECT xml FROM compra WHERE id=?1", [id], |r| r.get(0))?;
    nfe_xml::ler(&xml).map_err(Erro::validacao)
}
