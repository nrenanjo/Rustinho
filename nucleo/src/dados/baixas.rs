//! Gravações compartilhadas de pagamentos e dos movimentos de cheque.
//! O serviço já abriu a transação. A troca recompõe nesta mesma camada
//! somente os valores afetados por decisões concorrentes.
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;

use crate::erro::{Erro, Resultado};
use crate::{fiscal, numeros, tempo};

#[derive(Serialize)]
pub(crate) struct Parte {
    pub(crate) pagamento: String,
    pub(crate) conta: String,
    pub(crate) descricao: String,
    pub(crate) valor: i64,
    pub(crate) credito: bool,
}

pub(crate) fn conferir_comissao(conn: &Connection, conta: &str, apenas: Option<&str>) -> Resultado<()> {
    if let Some(id) = apenas {
        let outra: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM comissao_fechamento
            WHERE conta_pagar_id=?1 AND usuario_id IS NOT ?2 AND usuario_id NOT IN (SELECT anterior FROM usuario_vinculo WHERE principal=?2))",
            params![conta, id],
            |l| l.get(0),
        )?;
        if outra {
            return Err(Erro::campo("gerente", "Peça ao gerente para liberar as outras comissões no Financeiro."));
        }
    }
    Ok(())
}

pub(crate) fn incompleto() -> Erro {
    Erro::campo("versao", "Ainda faltam dados do cheque. Confira a troca com os outros caixas.")
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn movimento(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    conta: &str,
    valor: i64,
    tipo: &str,
    descricao: &str,
    cheque_id: &str,
) -> Resultado<()> {
    conn.execute(
        "INSERT INTO movimento_conta (id, conta_id, data, valor, tipo, descricao, origem_id, usuario_id, criado_em, dispositivo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            tempo::novo_id(),
            conta,
            fiscal::hoje(conn)?,
            valor,
            tipo,
            descricao,
            cheque_id,
            usuario_id,
            tempo::agora(),
            dispositivo
        ],
    )?;
    Ok(())
}

pub(crate) fn escolhas_anuladas(c: &Connection, id: &str) -> Resultado<bool> {
    Ok(c.query_row(
        "SELECT COUNT(DISTINCT mantido)>1 FROM escolha_deposito
          WHERE cheque_id=?1 AND rodada=(SELECT MAX(rodada) FROM escolha_deposito WHERE cheque_id=?1)",
        [id],
        |l| l.get(0),
    )?)
}

/// Dentro da troca, reverter só os estornos da rodada com escolhas divergentes.
/// As escolhas continuam no histórico. O novo acerto tem outra rodada.
pub(crate) fn rever_depositos(c: &Connection) -> Resultado<()> {
    c.execute(
        "UPDATE movimento_conta AS m SET estornado_em=NULL,estornado_por=NULL,motivo_estorno='',
                escolha_deposito_id=NULL
          WHERE m.escolha_deposito_id IS NOT NULL AND m.tipo='deposito_cheque'
            AND m.motivo_estorno='Depósito em duplicidade'
            AND EXISTS(SELECT 1 FROM escolha_deposito a JOIN escolha_deposito b
                ON b.cheque_id=a.cheque_id AND b.rodada=a.rodada AND b.mantido<>a.mantido
                WHERE a.id=m.escolha_deposito_id AND a.cheque_id=m.origem_id AND a.mantido<>m.id)",
        [],
    )?;
    c.execute(
        "UPDATE repasse_cheque AS r SET estornado_em=NULL,estornado_por=NULL,creditos_reabertos='[]',escolha_deposito_id=NULL
          WHERE r.escolha_deposito_id IS NOT NULL AND EXISTS(
              SELECT 1 FROM escolha_deposito_anulada a WHERE a.id=r.escolha_deposito_id AND a.cheque_id=r.cheque_id)",
        [],
    )?;
    // Restaurar apenas o que o estorno da escolha mudou. Uma baixa já
    // desfeita separadamente não deve voltar junto com o crédito do cheque.
    c.execute(
        "UPDATE pagamento AS p SET valor=json_extract(antes_da_escolha,'$.valor'),
                credito=json_extract(antes_da_escolha,'$.credito'),
                origens_credito=json_extract(antes_da_escolha,'$.origens'),
                estornado_em=NULL,estornado_por=NULL,motivo_estorno='',
                escolha_deposito_id=NULL,antes_da_escolha=NULL
          WHERE p.escolha_deposito_id IS NOT NULL AND p.antes_da_escolha IS NOT NULL
            AND json_extract(antes_da_escolha,'$.credito')=0
            AND (p.estornado_em IS NULL OR p.motivo_estorno IN ('Repasse em duplicidade','Crédito de repasse desfeito'))
            AND EXISTS (SELECT 1 FROM escolha_deposito_anulada a WHERE a.id=p.escolha_deposito_id)",
        [],
    )?;
    rever_creditos(c)
}

// Duas escolhas podem ter atingido o mesmo pagamento em caixas desconectados.
// Recalcular a partir das fontes originais, retirando somente as partes que
// apareceram na conferência de cada gerente. Um uso posterior não foi autorizado.
fn rever_creditos(c: &Connection) -> Resultado<()> {
    let mut q = c.prepare(
        "SELECT id,json_extract(antes_da_escolha,'$.valor'),json_extract(antes_da_escolha,'$.credito'),
                json_extract(antes_da_escolha,'$.origens'),juros,desconto
           FROM pagamento WHERE antes_da_escolha IS NOT NULL AND json_extract(antes_da_escolha,'$.credito')>0
           AND (estornado_em IS NULL OR motivo_estorno='Crédito de repasse desfeito')",
    )?;
    let registros = q
        .query_map([], |l| {
            Ok((
                l.get::<_, String>(0)?,
                l.get::<_, i64>(1)?,
                l.get::<_, i64>(2)?,
                l.get::<_, String>(3)?,
                l.get::<_, i64>(4)?,
                l.get::<_, i64>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut retirada = c.prepare(
        "SELECT estornado_em,estornado_por FROM repasse_cheque r WHERE id=?1 AND estornado_em IS NOT NULL
           AND EXISTS(SELECT 1 FROM json_each(r.creditos_reabertos) j WHERE j.value=?2)",
    )?;
    for (id, valor, credito, origens, juros, desconto) in registros {
        let fontes: Vec<Value> = serde_json::from_str(&origens).map_err(|_| incompleto())?;
        let mut manter = Vec::new();
        let mut ultima = None;
        for fonte in fontes {
            let repasse = fonte["id"].as_str().ok_or_else(incompleto)?;
            let quem = retirada
                .query_row(params![repasse, id], |l| Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?)))
                .optional()?;
            if quem.is_some() {
                ultima = ultima.max(quem);
            } else {
                manter.push(fonte);
            }
        }
        let restante = numeros::soma(manter.iter().map(|o| o["valor"].as_i64().unwrap_or(-1)))?;
        if restante < 0 || restante > credito || credito > valor {
            return Err(incompleto());
        }
        let novo = valor - credito + restante;
        if novo == 0 && juros == 0 && desconto == 0 {
            let (quando, usuario) = ultima.ok_or_else(incompleto)?;
            c.execute(
                "UPDATE pagamento SET valor=?2,credito=?3,origens_credito=?4,estornado_em=?5,
                      estornado_por=?6,motivo_estorno='Crédito de repasse desfeito' WHERE id=?1
                      AND (valor<>?2 OR estornado_em IS NOT ?5 OR estornado_por IS NOT ?6)",
                params![id, valor, credito, origens, quando, usuario],
            )?;
        } else {
            c.execute(
                "UPDATE pagamento SET valor=?2,credito=?3,origens_credito=?4,estornado_em=NULL,
                      estornado_por=NULL,motivo_estorno='' WHERE id=?1
                      AND (valor<>?2 OR credito<>?3 OR origens_credito<>?4 OR estornado_em IS NOT NULL)",
                params![id, novo, restante, serde_json::to_string(&manter)?],
            )?;
        }
    }
    Ok(())
}

// Um pagamento pode combinar dinheiro, desconto e créditos de outros cheques.
// O valor abatido da conta e o crédito diminuem juntos. A parte que saiu da
// gaveta ou do banco continua no mesmo lançamento, sem mudar a data.
pub(crate) fn reabrir(
    c: &Connection,
    parte: &Parte,
    repasse: &str,
    usuario: &str,
    agora: &str,
    escolha: Option<&str>,
) -> Resultado<()> {
    if escolha.is_some() || parte.credito {
        c.execute(
            "UPDATE pagamento SET escolha_deposito_id=?2,
                antes_da_escolha=COALESCE(antes_da_escolha,json_object('valor',valor,'credito',credito,'origens',origens_credito))
              WHERE id=?1 AND estornado_em IS NULL AND (antes_da_escolha IS NULL OR escolha_deposito_id IS NOT ?2)",
            params![parte.pagamento, escolha],
        )?;
    }
    let retirado = parte.valor;
    let alteradas = if parte.credito {
        let (valor, credito, juros, desconto, origens): (i64, i64, i64, i64, String) = c.query_row(
            "SELECT valor,credito,juros,desconto,origens_credito FROM pagamento WHERE id=?1 AND estornado_em IS NULL",
            [&parte.pagamento],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
        )?;
        if retirado <= 0 || retirado > credito || credito > valor {
            return Err(incompleto());
        }
        let mut fontes: Vec<Value> = serde_json::from_str(&origens).map_err(|_| incompleto())?;
        let antes = fontes.len();
        fontes.retain(|o| o["id"] != repasse);
        if fontes.len() + 1 != antes
            || numeros::soma(fontes.iter().map(|f| f["valor"].as_i64().unwrap_or(-1)))? != credito - retirado
        {
            return Err(incompleto());
        }
        if valor == retirado && juros == 0 && desconto == 0 {
            c.execute(
                "UPDATE pagamento SET estornado_em=?2,estornado_por=?3,motivo_estorno='Crédito de repasse desfeito'
                WHERE id=?1 AND estornado_em IS NULL",
                params![parte.pagamento, agora, usuario],
            )?
        } else {
            c.execute("UPDATE pagamento SET valor=valor-?2,credito=credito-?2,origens_credito=?3 WHERE id=?1 AND estornado_em IS NULL",
                params![parte.pagamento,retirado,serde_json::to_string(&fontes)?])?
        }
    } else {
        c.execute(
            "UPDATE pagamento SET estornado_em=?2,estornado_por=?3,motivo_estorno='Repasse em duplicidade'
            WHERE id=?1 AND repasse_id=?4 AND forma='repasse' AND valor=?5 AND estornado_em IS NULL",
            params![parte.pagamento, agora, usuario, repasse, retirado],
        )?
    };
    if alteradas != 1 {
        return Err(incompleto());
    }
    Ok(())
}

pub(crate) fn estornar_deposito_repetido(
    c: &Connection,
    movimento: &str,
    id: &str,
    usuario: &str,
    agora: &str,
    decisao: Option<&str>,
) -> Resultado<()> {
    if c.execute(
        "UPDATE movimento_conta SET estornado_em=?2,estornado_por=?3,motivo_estorno='Depósito em duplicidade',
                        escolha_deposito_id=?5
                WHERE id=?1 AND origem_id=?4 AND tipo='deposito_cheque' AND estornado_em IS NULL",
        params![movimento, agora, usuario, id, decisao],
    )? != 1
    {
        return Err(incompleto());
    }
    Ok(())
}

pub(crate) fn estornar_repasse_repetido(
    c: &Connection,
    repasse: &str,
    id: &str,
    usuario: &str,
    agora: &str,
    decisao: Option<&str>,
    afetadas: &[Parte],
) -> Resultado<()> {
    let creditos = afetadas.iter().filter(|p| p.credito).map(|p| &p.pagamento).collect::<Vec<_>>();
    if c.execute(
        "UPDATE repasse_cheque SET estornado_em=?2,escolha_deposito_id=?3,estornado_por=?5,creditos_reabertos=?6
                  WHERE id=?1 AND cheque_id=?4 AND estornado_em IS NULL",
        params![repasse, agora, decisao, id, usuario, serde_json::to_string(&creditos)?],
    )? != 1
    {
        return Err(incompleto());
    }
    Ok(())
}

pub(crate) fn registrar_repasse(conn: &Connection, id: &str) -> Resultado<()> {
    conn.execute(
        "INSERT INTO repasse_cheque(id,cheque_id,dispositivo,usuario_id,quando,observacoes,sessao)
         SELECT uso_repasse,id,caixa_repasse,situacao_por,situacao_em,observacoes,sessao_repasse FROM cheque WHERE id=?1",
        [id],
    )?;
    Ok(())
}

pub(crate) fn estornar_deposito(conn: &Connection, id: &str, usuario_id: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE movimento_conta SET estornado_em = ?2, estornado_por = ?3, motivo_estorno = 'Depósito desfeito'
                  WHERE origem_id = ?1 AND tipo = 'deposito_cheque' AND estornado_em IS NULL",
        params![id, tempo::agora(), usuario_id],
    )?;
    Ok(())
}

/// Repassado antes da migração 0055, quando o repasse não tinha registro próprio: não há o que estornar além do cheque.
fn repasse_antigo(conn: &Connection, id: &str) -> Resultado<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cheque WHERE id=?1 AND situacao='repassado' AND uso_repasse IS NULL)
            AND NOT EXISTS(SELECT 1 FROM repasse_cheque WHERE cheque_id=?1 AND estornado_em IS NULL)",
        [id],
        |l| l.get(0),
    )?)
}

pub(crate) fn estornar_repasse(conn: &Connection, id: &str, agora: &str) -> Resultado<()> {
    if conn.execute(
        "UPDATE repasse_cheque SET estornado_em=?2 WHERE id=(SELECT uso_repasse FROM cheque WHERE id=?1)
                   AND cheque_id=?1 AND estornado_em IS NULL",
        params![id, agora],
    )? != 1
        && !repasse_antigo(conn, id)?
    {
        return Err(Erro::campo("versao", "O repasse mudou. Confira o cheque de novo."));
    }
    Ok(())
}

pub(crate) fn estornar_devolucao(conn: &Connection, id: &str, usuario_id: &str) -> Resultado<usize> {
    let estornados = conn.execute(
        "UPDATE movimento_conta SET estornado_em = ?2, estornado_por = ?3, motivo_estorno = 'Devolução desfeita'
          WHERE origem_id = ?1 AND tipo = 'cheque_devolvido' AND estornado_em IS NULL",
        params![id, tempo::agora(), usuario_id],
    )?;
    Ok(estornados)
}

pub(crate) fn vincular_fornecedor(tx: &Connection, repasse: &str, fornecedor: &str, aplicado: i64) -> Resultado<()> {
    tx.execute(
        "UPDATE repasse_cheque SET fornecedor=?2,aplicado=?3 WHERE id=?1",
        params![repasse, fornecedor, aplicado],
    )?;
    Ok(())
}

pub(crate) fn pagar_por_repasse(
    conn: &Connection,
    id: &str,
    pago: i64,
    numero: &str,
    usuario: &str,
    disp: &str,
    repasse: &str,
) -> Resultado<()> {
    conn.execute("INSERT INTO pagamento(id,conta_pagar_id,data,valor,forma,cheque_numero,usuario_id,criado_em,dispositivo,repasse_id)
              VALUES(?1,?2,?3,?4,'repasse',?5,?6,?7,?8,?9)",
              params![tempo::novo_id(),id,fiscal::hoje(conn)?,pago,numero,usuario,tempo::agora(),disp,repasse])?;
    Ok(())
}

pub(crate) fn estornar_parte_repasse(conn: &Connection, id: &str, usuario: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE pagamento SET estornado_em=?2,estornado_por=?3,motivo_estorno='Repasse desfeito' WHERE id=?1",
        params![id, tempo::agora(), usuario],
    )?;
    Ok(())
}

pub(crate) fn estornar_pagamento(conn: &Connection, id: &str, usuario_id: &str, motivo: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE pagamento SET estornado_em = ?2, estornado_por = ?3, motivo_estorno = ?4,
            antes_da_escolha=NULL,escolha_deposito_id=NULL WHERE id = ?1",
        params![id, tempo::agora(), usuario_id, motivo],
    )?;
    Ok(())
}

pub(crate) struct Pagamento<'a> {
    pub id: &'a str,
    pub conta_pagar: &'a str,
    pub data: &'a str,
    pub valor: i64,
    pub juros: i64,
    pub desconto: i64,
    pub forma: &'a str,
    pub conta_loja: Option<&'a str>,
    pub sessao: Option<&'a str>,
    pub movimento: Option<&'a str>,
    pub cheque_numero: &'a str,
    pub observacoes: &'a str,
    pub usuario: &'a str,
    pub dispositivo: &'a str,
    pub credito: i64,
    pub origens: &'a [Value],
}

pub(crate) fn registrar_pagamento(conn: &Connection, p: Pagamento<'_>) -> Resultado<()> {
    conn.execute(
        "INSERT INTO pagamento (id, conta_pagar_id, data, valor, juros, desconto, forma, conta_loja_id, sessao_id,
                                caixa_movimento_id, cheque_numero, observacoes, usuario_id, criado_em, dispositivo,credito,origens_credito)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,?16,?17)",
        params![p.id, p.conta_pagar, p.data, p.valor, p.juros, p.desconto, p.forma,
            p.conta_loja, p.sessao,p.movimento,p.cheque_numero,p.observacoes,p.usuario,tempo::agora(),
            p.dispositivo,p.credito,serde_json::to_string(p.origens)?],
    )?;
    Ok(())
}
