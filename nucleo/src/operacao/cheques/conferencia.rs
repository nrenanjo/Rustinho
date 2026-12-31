//! Conferência de usos concorrentes do mesmo cheque (TRO-03 e DIN-09).
//! A decisão se refere aos lançamentos identificados na prévia. Um novo
//! pagamento, depósito ou uso de crédito invalida a confirmação anterior.

use super::*;
use crate::dados::baixas::{escolhas_anuladas, incompleto, Parte};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Serialize)]
struct Uso {
    id: String,
    conta: Option<String>,
    destino: String,
    quando: String,
    usuario: Option<String>,
    caixa: String,
    origem_repasse: Option<String>,
    nome: String,
    observacoes: String,
    repasse: Option<String>,
    fornecedor: Option<String>,
    aplicado: i64,
    sessao: Option<String>,
    afetadas: Vec<Parte>,
}

impl Uso {
    fn situacao(&self) -> &'static str {
        if self.conta.is_some() {
            "depositado"
        } else if self.origem_repasse.is_some() {
            "repassado"
        } else {
            "carteira"
        }
    }

    fn resumo(&self, c: &Connection) -> Resultado<Value> {
        let tipo = match self.situacao() {
            "depositado" => "deposito",
            "repassado" => "repasse",
            _ => "carteira",
        };
        let afetadas = self
            .afetadas
            .iter()
            .map(|p| {
                let origem = if p.credito { "crédito" } else { "cheque" };
                format!("{} · R$ {} ({origem})", p.descricao, numeros::escrever_dinheiro(p.valor))
            })
            .collect::<Vec<_>>();
        let quando: String =
            c.query_row("SELECT COALESCE(strftime('%d/%m/%Y às %H:%M:%S',?1,'localtime'),?1)", [&self.quando], |l| {
                l.get(0)
            })?;
        Ok(json!({"id":self.id, "tipo":tipo, "destino":self.destino, "quando":quando, "pessoa":self.nome,
               "caixa":self.caixa,"afetadas":afetadas}))
    }
}

fn parcelas(c: &Connection, repasse: &str, aplicado: i64) -> Resultado<Vec<Parte>> {
    let mut q = c.prepare(
        "SELECT p.id,p.conta_pagar_id,p.valor,0 FROM pagamento p
           WHERE p.repasse_id=?1 AND p.estornado_em IS NULL
         UNION ALL
         SELECT pagamento_id,conta_pagar_id,valor,1 FROM uso_credito_fornecedor
           WHERE repasse_id=?1 AND estornado_em IS NULL ORDER BY 1",
    )?;
    let mut partes = Vec::new();
    let mut linhas = q.query([repasse])?;
    while let Some(l) = linhas.next()? {
        let conta: String = l.get(1)?;
        let descricao = c
            .query_row(
                "SELECT descricao || ' · ' || parcela || '/' || parcelas FROM conta_pagar
               WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM comissao_fechamento WHERE conta_pagar_id=?1)",
                [&conta],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(incompleto)?;
        partes.push(Parte { pagamento: l.get(0)?, conta, descricao, valor: l.get(2)?, credito: l.get(3)? });
    }
    if aplicado <= 0 || numeros::soma(partes.iter().filter(|p| !p.credito).map(|p| p.valor))? != aplicado {
        return Err(incompleto());
    }
    Ok(partes)
}

fn usos(c: &Connection, id: &str) -> Resultado<Vec<Uso>> {
    let mut todos = BTreeMap::new();
    let mut q = c.prepare(
        "SELECT m.id,m.conta_id,l.nome,m.criado_em,m.usuario_id,m.dispositivo,COALESCE(u.nome,'')
           FROM movimento_conta m JOIN conta_loja l ON l.id=m.conta_id LEFT JOIN usuario u ON u.id=m.usuario_id
          WHERE m.origem_id=?1 AND m.tipo='deposito_cheque' AND m.estornado_em IS NULL",
    )?;
    let mut linhas = q.query([id])?;
    while let Some(l) = linhas.next()? {
        let chave: String = l.get(0)?;
        let caixa = crate::troca::caminhos::nome_do_caixa(c, &l.get::<_, String>(5)?)?;
        todos.insert(
            chave.clone(),
            Uso {
                id: chave,
                conta: l.get(1)?,
                destino: l.get(2)?,
                quando: l.get(3)?,
                usuario: l.get(4)?,
                caixa,
                origem_repasse: None,
                nome: l.get(6)?,
                observacoes: String::new(),
                repasse: None,
                fornecedor: None,
                aplicado: 0,
                sessao: None,
                afetadas: Vec::new(),
            },
        );
    }
    // Os usos viajam separadamente. A ficha atual não contém os repasses dos
    // demais caixas, e o histórico de versões sozinho pode ser compactado.
    let mut q = c.prepare(
        "SELECT CASE WHEN fornecedor IS NOT NULL THEN id END,fornecedor,aplicado,sessao,quando,
                usuario_id,observacoes,dispositivo,id FROM repasse_cheque
         WHERE cheque_id=?1 AND estornado_em IS NULL",
    )?;
    let mut linhas = q.query([id])?;
    while let Some(l) = linhas.next()? {
        let repasse: Option<String> = l.get(0)?;
        let aplicado = l.get(2)?;
        let quando: String = l.get(4)?;
        let usuario: Option<String> = l.get(5)?;
        let observacoes: String = l.get(6)?;
        let nome = c
            .query_row("SELECT nome FROM usuario WHERE id=?1", [&usuario], |r| r.get(0))
            .optional()?
            .unwrap_or_default();
        let origem: String = l.get::<_, Option<String>>(7)?.ok_or_else(incompleto)?;
        let caixa = crate::troca::caminhos::nome_do_caixa(c, &origem)?;
        let (chave, afetadas) = if let Some(r) = repasse.as_ref() {
            (r.clone(), parcelas(c, r, aplicado)?)
        } else {
            (l.get(8)?, Vec::new())
        };
        todos.insert(
            chave.clone(),
            Uso {
                id: chave,
                conta: None,
                destino: observacoes.clone(),
                quando,
                usuario,
                caixa,
                origem_repasse: Some(origem),
                nome,
                observacoes,
                repasse,
                fornecedor: l.get(1)?,
                aplicado,
                sessao: l.get(3)?,
                afetadas,
            },
        );
    }
    // Outro caixa pode ter desfeito só o depósito que conhecia. O gerente
    // confere se o cheque está em mãos ou se o uso que chegou depois vale.
    if !todos.is_empty() {
        let volta = c
            .query_row(
                "SELECT COALESCE(ch.situacao_em,''),ch.situacao_por,COALESCE(u.nome,'')
             FROM cheque ch LEFT JOIN usuario u ON u.id=ch.situacao_por
             WHERE ch.id=?1 AND ch.situacao='carteira'",
                [id],
                |l| {
                    Ok(Uso {
                        id: "carteira".into(),
                        conta: None,
                        destino: "Em carteira".into(),
                        quando: l.get(0)?,
                        usuario: l.get(1)?,
                        caixa: String::new(),
                        origem_repasse: None,
                        nome: l.get(2)?,
                        observacoes: String::new(),
                        repasse: None,
                        fornecedor: None,
                        aplicado: 0,
                        sessao: None,
                        afetadas: Vec::new(),
                    })
                },
            )
            .optional()?;
        if let Some(volta) = volta {
            todos.insert(volta.id.clone(), volta);
        }
    }
    Ok(todos.into_values().collect())
}

fn versao(c: &Connection, id: &str, lista: &[Uso]) -> Resultado<String> {
    let atual: (String, String, i64, String) =
        c.query_row("SELECT situacao,retorno_carteira,valor,numero FROM cheque WHERE id=?1", [id], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?))
        })?;
    let escolhas: i64 = c.query_row("SELECT COUNT(*) FROM escolha_deposito WHERE cheque_id=?1", [id], |l| l.get(0))?;
    crate::sync::versao_da_previa(&(id, atual, lista, escolhas))
}

pub(super) fn previa(c: &Connection, id: &str) -> Resultado<Value> {
    let ch = dados(c, id)?;
    let lista = usos(c, id)?;
    let resumo = lista.iter().map(|u| u.resumo(c)).collect::<Resultado<Vec<_>>>()?;
    Ok(json!({"usos":resumo,"versao":versao(c,id,&lista)?,"situacao":ch.situacao,
        "novaConferencia":escolhas_anuladas(c,id)?}))
}

pub(super) fn acertar(
    c: &Connection,
    disp: &str,
    usuario: &str,
    id: &str,
    manter: &str,
    previa: &str,
    confirmado: bool,
) -> Resultado<()> {
    crate::sync::exigir_editavel(c, "cheque", id)?;
    let ch = dados(c, id)?;
    let lista = usos(c, id)?;
    if !matches!(ch.situacao.as_str(), "depositado" | "repassado" | "carteira")
        || lista.len() < 2
        || versao(c, id, &lista)? != previa
    {
        return Err(Erro::campo("versao", "Os usos do cheque mudaram. Confira de novo."));
    }
    let certo = lista
        .iter()
        .find(|u| u.id == manter)
        .filter(|_| confirmado)
        .ok_or_else(|| Erro::campo("manterUso", "Escolha o uso correto e confirme o estorno dos demais."))?;
    let agora = tempo::agora();
    let escolha = tempo::novo_id();
    // Toda escolha fica registrada, também a do repasse e a da carteira: noutro caixa, outro gerente
    // pode ter mantido outro uso, e sem as duas escolhas os dois usos ficariam estornados.
    // A ficha do cheque pode chegar depois das escolhas. A rodada avança
    // pelas escolhas já vistas, independentemente da ficha que prevaleceu.
    c.execute(
        "INSERT INTO escolha_deposito(id,cheque_id,rodada,mantido,usuario_id,dispositivo,quando)
         SELECT ?1,?2,COALESCE(MAX(rodada),0)+1,?3,?4,?5,?6 FROM escolha_deposito WHERE cheque_id=?2",
        params![escolha, id, manter, usuario, disp, agora],
    )?;
    let decisao = Some(escolha.as_str());
    for outro in lista.iter().filter(|u| u.id != manter) {
        if outro.conta.is_some() {
            crate::sync::exigir_editavel(c, "movimento_conta", &outro.id)?;
            baixas::estornar_deposito_repetido(c, &outro.id, id, usuario, &agora, decisao)?;
        }
        if let Some(origem) = outro.origem_repasse.as_deref() {
            crate::sync::exigir_editavel(c, "repasse_cheque", &outro.id)?;
            baixas::estornar_repasse_repetido(c, &outro.id, id, usuario, &agora, decisao, &outro.afetadas)?;
            if outro.repasse.is_none() {
                registrar_estorno_simples(c, id, origem, &outro.quando, outro.sessao.as_deref(), &agora, decisao)?;
            }
        }
        for parte in &outro.afetadas {
            crate::sync::exigir_editavel(c, "pagamento", &parte.pagamento)?;
            crate::sync::exigir_editavel(c, "conta_pagar", &parte.conta)?;
            baixas::reabrir(c, parte, &outro.id, usuario, &agora, decisao)?;
            auditoria::registrar(
                c,
                disp,
                Some(usuario),
                "pagar.estornar",
                "conta_pagar",
                &parte.conta,
                &[format!(
                    "Cheque nº {} · reabertos R$ {} pelo estorno do repasse.",
                    ch.numero,
                    numeros::escrever_dinheiro(parte.valor)
                )],
            )?;
        }
    }
    let situacao = certo.situacao();
    c.execute(
        "UPDATE cheque SET situacao=?2,situacao_em=?3,situacao_por=?4,conta_loja_id=?5,observacoes=?6,
            repasse_id=?7,fornecedor_repasse=?8,valor_aplicado=?9,sessao_repasse=?10,retorno_carteira=?11,
            caixa_repasse=?12,uso_repasse=?13 WHERE id=?1",
        params![
            id,
            situacao,
            certo.quando,
            certo.usuario,
            certo.conta,
            certo.observacoes,
            certo.repasse,
            certo.fornecedor,
            certo.aplicado,
            certo.sessao,
            escolha,
            certo.origem_repasse,
            certo.origem_repasse.as_ref().map(|_| &certo.id)
        ],
    )?;
    auditoria::registrar(
        c,
        disp,
        Some(usuario),
        "cheque.desfazer",
        "cheque",
        id,
        &[format!(
            "Cheque nº {} · mantido em {}. Outros usos estornados: {}.",
            ch.numero,
            certo.destino,
            lista.len() - 1
        )],
    )?;
    Ok(())
}

pub(super) fn exigir_escolha(c: &Connection, id: &str) -> Resultado<()> {
    let ch = dados(c, id)?;
    if matches!(ch.situacao.as_str(), "depositado" | "repassado" | "carteira") && usos(c, id)?.len() > 1 {
        return Err(Erro::campo(
            "manterUso",
            "Há registros diferentes para este cheque. Escolha o que manter em Cheques.",
        ));
    }
    Ok(())
}
