//! Leitura do saldo e das devoluções que a ordem e a conferência entre caixas exibem.
use crate::{erro::Resultado, numeros};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

/// A hora de atualização da ordem não identifica entregas feitas por
/// outros caixas. A versão inclui as vendas e as linhas que ainda faltam.
pub(crate) fn versao_saldo(conn: &Connection, id: &str) -> Resultado<String> {
    use sha2::{Digest, Sha256};
    let entregas: String = conn.query_row(
        "SELECT COALESCE(group_concat(id||':'||situacao,','),'') FROM
         (SELECT id,situacao FROM venda WHERE ordem_id=?1 ORDER BY id)",
        [id],
        |l| l.get(0),
    )?;
    if entregas.is_empty() {
        return Ok(String::new());
    }
    let linhas: String = conn.query_row(
        "SELECT COALESCE(group_concat(id||':'||falta||':'||desconto_restante,','),'') FROM
         (SELECT id,falta,desconto_restante FROM ordem_item_saldo WHERE ordem_id=?1 ORDER BY id)",
        [id],
        |l| l.get(0),
    )?;
    Ok(crate::troca::protocolo4::hex(&Sha256::digest(format!("{entregas}/{linhas}"))))
}

#[derive(Debug, Serialize)]
pub(crate) struct PreviaAcerto {
    pub(crate) numero: i64,
    pub(crate) valor: String,
    pub(crate) versao: String,
    #[serde(skip)]
    pub(crate) centavos: i64,
}

pub(crate) fn previa_acerto(conn: &Connection, aviso: i64, ordem: &str) -> Resultado<Option<PreviaAcerto>> {
    let Some((numero, centavos, cliente, nome)) = conn
        .query_row(
            "SELECT o.numero,e.diferenca,o.cliente_id,o.cliente_nome FROM ordem_entrega_a_mais e
          JOIN ordem_servico o ON o.id=e.ordem_id WHERE e.ordem_id=?1 AND e.diferenca>0
            AND NOT EXISTS (SELECT 1 FROM escolha_acerto_incompleta WHERE ordem_id=?1)
            AND NOT e.passou AND NOT e.outro_cliente",
            [ordem],
            |l| Ok((l.get::<_, i64>(0)?, l.get::<_, i64>(1)?, l.get::<_, Option<String>>(2)?, l.get::<_, String>(3)?)),
        )
        .optional()?
    else {
        return Ok(None);
    };
    let versao =
        crate::sync::versao_da_previa(&(aviso, ordem, numero, cliente, nome, centavos, versao_saldo(conn, ordem)?))?;
    Ok(Some(PreviaAcerto { numero, valor: numeros::escrever_dinheiro(centavos), versao, centavos }))
}

#[derive(Debug, Serialize)]
pub struct ConferenciaAcertos {
    pub(crate) aviso: i64,
    pub(crate) versao: String,
    pub(crate) valor: String,
    pub(crate) quantidade: usize,
    pub(crate) reconferir: bool,
    #[serde(skip)]
    pub(crate) rodada: i64,
    #[serde(skip)]
    pub(crate) entradas: Vec<(String, String, Option<String>, i64, String, String, String)>,
}

/// Só oferecer a escolha quando as devoluções repetidas, sozinhas, explicam o excesso.
pub(crate) fn conferencia_acertos(c: &Connection, ordem: &str) -> Resultado<Option<ConferenciaAcertos>> {
    let Some((aviso, valor)) = c
        .query_row(
            "SELECT MAX(k.id),-e.diferenca FROM ordem_entrega_a_mais e JOIN sync_conflito k ON k.chave=e.ordem_id
          WHERE e.ordem_id=?1 AND e.diferenca<0 AND NOT e.passou AND NOT e.outro_cliente
            AND NOT EXISTS (SELECT 1 FROM escolha_acerto_incompleta WHERE ordem_id=?1)
            AND k.tipo='ordem_a_mais' AND k.resolvido_em IS NULL GROUP BY e.ordem_id",
            [ordem],
            |l| Ok((l.get::<_, i64>(0)?, l.get::<_, i64>(1)?)),
        )
        .optional()?
    else {
        return Ok(None);
    };
    let entradas = c
        .prepare(
            "SELECT id,forma,vale_id,valor,quando,caixa_nome,usuario_id FROM ordem_acerto
         WHERE ordem_id=?1 AND situacao='devolvido' ORDER BY quando,id",
        )?
        .query_map([ordem], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get::<_, i64>(3)?, l.get(4)?, l.get(5)?, l.get(6)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let quantidade = entradas.len();
    if quantidade < 2
        || entradas.iter().any(|x| x.3 != entradas[0].3)
        || entradas[0].3.checked_mul(quantidade as i64 - 1) != Some(valor)
    {
        return Ok(None);
    }
    let (ultima, reconferir): (i64, bool) = c.query_row(
        "SELECT n, EXISTS (SELECT 1 FROM escolha_acerto_anulada WHERE ordem_id=?1 AND rodada=n)
         FROM (SELECT COALESCE(MAX(rodada),0) AS n FROM escolha_acerto WHERE ordem_id=?1)",
        [ordem],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?;
    let rodada = ultima + 1;
    // Um vale usado e depois liberado tem o mesmo saldo, mas o histórico visto mudou.
    let usos = c
        .prepare(
            "SELECT p.id,v.situacao FROM ordem_acerto a JOIN venda_pagamento p ON p.vale_id=a.vale_id
             JOIN venda v ON v.id=p.venda_id WHERE a.ordem_id=?1 AND a.situacao='devolvido' ORDER BY p.id",
        )?
        .query_map([ordem], |l| Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let anteriores = c
        .prepare("SELECT id FROM escolha_acerto WHERE ordem_id=?1 ORDER BY id")?
        .query_map([ordem], |l| l.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let versao =
        crate::sync::versao_da_previa(&(ordem, aviso, rodada, versao_saldo(c, ordem)?, &entradas, usos, anteriores))?;
    let valor = numeros::escrever_dinheiro(entradas[0].3);
    Ok(Some(ConferenciaAcertos { aviso, versao, entradas, valor, quantidade, rodada, reconferir }))
}
