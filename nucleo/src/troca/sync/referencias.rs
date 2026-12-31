//! As referências entre caixas, a consistência (`exigir_editavel`) e `compactar`.
//!
//! Parte do `troca::sync` (passo 5.1: o texto veio do sync.rs sem mudança,
//! fora a visibilidade `pub(super)`, que tem o mesmo alcance de antes).

use super::*;
use crate::dados::vez::Balcao;

/// Quantos registros apontam para outro que ainda não chegou (ou foi
/// apagado). Normalmente é zero depois de trocar tudo com os outros caixas.
pub fn pendencias(conn: &Connection) -> Resultado<usize> {
    let mut c = conn.prepare("PRAGMA foreign_key_check")?;
    let n = c.query_map([], |_| Ok(()))?.count();
    Ok(n)
}

/// R-05: referências que não batem, separadas em dois tipos.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Referencias {
    /// Apontam para algo que ainda não chegou de outro caixa (normal no
    /// meio de uma troca; resolve sozinho quando o resto chegar).
    pub esperando: usize,
    /// Apontam para algo que foi apagado (aqui ou em outro caixa). Não
    /// resolve sozinho; nada é apagado para esconder: o gerente decide.
    pub quebradas: usize,
    /// Das que esperam, quantas esperam há 24 horas ou mais. É só um aviso:
    /// atraso não é inconsistência e não bloqueia nada.
    pub atrasadas: usize,
}

/// Uma referência que não bate, para a lista em Configurações › Simultaneidade › Caixas.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Referencia {
    /// Tabela e chave (JSON) do registro que aponta.
    pub tabela: String,
    pub chave: String,
    /// "Venda", "Peça"... (para a tela).
    pub o_que: String,
    /// Tabela e chave do registro que falta.
    pub pai: String,
    pub falta: String,
    pub o_que_falta: String,
    /// "esperando", "apagado", "inconsistente" (com prova) ou "aceito" (o
    /// gerente aceitou como está).
    pub estado: String,
    pub desde: String,
    /// Prova da inconsistência: "log" ou "pares" (vazio nos outros estados).
    pub motivo: String,
    /// Esperando há 24 horas ou mais (aviso, não erro).
    pub atrasada: bool,
    /// Dá para o gerente "aceitar como está".
    pub pode_aceitar: bool,
    pub aceita_por: String,
    pub aceita_em: String,
    pub aceite_motivo: String,
    /// O que fazer.
    pub acao: String,
}

/// Depois de quanto tempo esperando uma referência passa a ser mostrada como
/// "atrasada". É só um aviso para o gerente olhar: **o tempo sozinho nunca a
/// torna inconsistente** (o dado pode chegar quando o outro caixa ligar).
pub(super) const ATRASO_AVISO_HORAS: i64 = 24;

/// Confere cada referência quebrada: o registro que falta ainda não chegou
/// (espera), foi apagado em algum caixa (o log diz), ou é inconsistente (o
/// log diz que existe e a tabela não tem).
/// (tabela, chave, tabela que falta, chave que falta, estado).
pub(super) type ReferenciaAgora = (String, String, String, String, &'static str);

pub(super) fn referencias_agora(conn: &Connection) -> Resultado<Vec<ReferenciaAgora>> {
    let mut c = conn.prepare("PRAGMA foreign_key_check")?;
    let violacoes: Vec<(String, Option<i64>, String, i64)> =
        c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut lista = Vec::new();
    for (tabela, linha, pai, fk) in violacoes {
        let limpa = |t: &str| t.replace('"', "");
        let mut ligacao = Vec::new();
        {
            let mut q = conn.prepare(&format!("PRAGMA foreign_key_list(\"{}\")", limpa(&tabela)))?;
            let l = q.query_map([], |l| Ok((l.get::<_, i64>(0)?, l.get::<_, i64>(1)?, l.get::<_, String>(3)?)))?;
            for item in l {
                let (id, seq, de) = item?;
                if id == fk {
                    ligacao.push((seq, de));
                }
            }
        }
        ligacao.sort();
        let Some(linha) = linha else { continue };
        let (_, pk) = colunas(conn, &tabela)?;
        let juntar = |cols: &[String]| cols.iter().map(|c| format!("\"{}\"", limpa(c))).collect::<Vec<_>>().join(", ");
        let de: Vec<String> = ligacao.iter().map(|(_, c)| c.clone()).collect();
        if de.is_empty() || pk.is_empty() {
            continue;
        }
        let (chave, falta): (String, String) = conn.query_row(
            &format!(
                "SELECT json_array({}), json_array({}) FROM \"{}\" WHERE rowid = ?1",
                juntar(&pk),
                juntar(&de),
                limpa(&tabela)
            ),
            [linha],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )?;
        let ultima: Option<String> = conn
            .query_row(
                "SELECT operacao FROM alteracao WHERE tabela = ?1 AND chave = ?2 AND compactada = 0
                  ORDER BY ordem DESC, id DESC LIMIT 1",
                params![pai, falta],
                |l| l.get(0),
            )
            .optional()?;
        let estado = match ultima.as_deref() {
            Some("apagar") => "apagado",
            Some(_) => "inconsistente",
            None => "esperando",
        };
        lista.push((tabela, chave, pai, falta, estado));
    }
    Ok(lista)
}

/// Contagem das referências (veja `registrar_referencias`).
#[cfg(test)]
pub fn conferir_referencias(conn: &Connection) -> Resultado<Referencias> {
    let mut r = Referencias::default();
    for (.., estado) in referencias_agora(conn)? {
        if estado == "esperando" {
            r.esperando += 1;
        } else {
            r.quebradas += 1;
        }
    }
    Ok(r)
}

/// Confere de novo e guarda a lista (cada referência com a data em que
/// apareceu). Refeita a cada conferência, sem estado "grudado":
/// - **apagado**: o log diz que o registro foi apagado;
/// - **inconsistente (log)**: o log diz que o registro existe e a tabela não
///   tem (contradição entre dois registros locais, prova por si);
/// - **inconsistente (pares)**: o log nunca o mencionou, existe ao menos um
///   outro caixa conhecido e **todos** eles fizeram uma troca completa depois
///   de a referência aparecer, e o registro continua faltando;
/// - **esperando**: todo o resto. Sem prova não se bloqueia, e o tempo
///   sozinho não é prova (passadas 24 horas só ganha o marcador "atrasada").
///
/// O que o gerente aceitou (`aceito`) continua aceito enquanto o que falta for
/// o mesmo. A que deixou de faltar (o registro chegou) sai da lista sozinha.
/// Nenhum dado da loja é apagado.
pub fn registrar_referencias(conn: &Connection) -> Resultado<Referencias> {
    // Entre recalcular a espera e conferir os pares, o estado é provisório.
    // Se já há uma transação, a decisão de confirmar continua com quem chamou.
    let reserva = if conn.is_autocommit() {
        Some(rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Immediate)?)
    } else {
        None
    };
    let agora = referencias_agora(conn)?;
    let agora_txt = tempo::agora();
    conn.execute("CREATE TEMP TABLE IF NOT EXISTS ref_atual (tabela TEXT, chave TEXT, pai TEXT)", [])?;
    conn.execute("DELETE FROM temp.ref_atual", [])?;
    // O aceite do gerente vale para a mesma falta, desde que a prova continue
    // sendo de inconsistência (apagado volta a ser apagado).
    const MANTEM_ACEITE: &str =
        "(sync_referencia.estado = 'aceito' AND sync_referencia.falta = excluded.falta AND excluded.estado <> 'apagado')";
    let upsert = format!(
        "INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde, motivo) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (tabela, chave, pai) DO UPDATE SET
             -- A espera recomeça só se o registro que falta mudou; a mesma
             -- referência, conferida de novo, guarda a data do começo.
             desde = CASE WHEN sync_referencia.falta <> excluded.falta THEN excluded.desde ELSE sync_referencia.desde END,
             estado = CASE WHEN {MANTEM_ACEITE} THEN 'aceito' ELSE excluded.estado END,
             motivo = CASE WHEN {MANTEM_ACEITE} THEN sync_referencia.motivo ELSE excluded.motivo END,
             aceita_por = CASE WHEN {MANTEM_ACEITE} THEN sync_referencia.aceita_por END,
             aceita_em = CASE WHEN {MANTEM_ACEITE} THEN sync_referencia.aceita_em END,
             aceite_motivo = CASE WHEN {MANTEM_ACEITE} THEN sync_referencia.aceite_motivo END,
             falta = excluded.falta"
    );
    for (tabela, chave, pai, falta, estado) in &agora {
        conn.execute("INSERT INTO temp.ref_atual VALUES (?1, ?2, ?3)", params![tabela, chave, pai])?;
        let motivo = if *estado == "inconsistente" { "log" } else { "" };
        conn.execute(&upsert, params![tabela, chave, pai, falta, estado, agora_txt, motivo])?;
    }
    conn.execute(
        "DELETE FROM sync_referencia WHERE NOT EXISTS
            (SELECT 1 FROM temp.ref_atual a WHERE a.tabela = sync_referencia.tabela
                AND a.chave = sync_referencia.chave AND a.pai = sync_referencia.pai)",
        [],
    )?;
    // Prova dos pares: todos os caixas conhecidos já entregaram tudo (troca
    // completa) DEPOIS de a referência aparecer, e o registro não veio.
    // FALHA-03: não vale enquanto o registro que falta estiver guardado aqui,
    // numa pendência recebida ainda não resolvida (ele chegou, só não pôde
    // ser aplicado): a referência continua esperando. Resolvida a pendência,
    // a referência é conferida de novo (some, ou a prova volta a valer).
    conn.execute(
        "UPDATE sync_referencia SET estado = 'inconsistente', motivo = 'pares'
          WHERE estado = 'esperando'
            AND EXISTS (SELECT 1 FROM sync_par)
            AND NOT EXISTS (SELECT 1 FROM sync_par p
                             WHERE p.completo_em IS NULL OR p.completo_em <= sync_referencia.desde)
            AND NOT EXISTS (SELECT 1 FROM sync_pendencia g
                             WHERE g.lado = 'recebida' AND g.estado IN ('pendente', 'esperando')
                               AND g.tabela = sync_referencia.pai
                               AND json_valid(g.chave) AND json_valid(sync_referencia.falta)
                               AND json(g.chave) = json(sync_referencia.falta))",
        [],
    )?;
    let (esperando, atrasadas, quebradas): (i64, i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(estado = 'esperando'), 0),
                COALESCE(SUM(estado = 'esperando' AND (julianday('now') - julianday(desde)) * 24 >= ?1), 0),
                COALESCE(SUM(estado IN ('apagado', 'inconsistente')), 0)
           FROM sync_referencia",
        [ATRASO_AVISO_HORAS],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
    )?;
    config::gravar(conn, "sync_pendencias", &esperando.to_string())?;
    config::gravar(conn, "sync_atrasadas", &atrasadas.to_string())?;
    config::gravar(conn, "sync_quebradas", &quebradas.to_string())?;
    if let Some(tx) = reserva {
        tx.commit()?;
    }
    Ok(Referencias { esperando: esperando as usize, quebradas: quebradas as usize, atrasadas: atrasadas as usize })
}

/// A lista para a tela (as mais antigas primeiro, até 100).
pub fn referencias(conn: &Connection) -> Resultado<Vec<Referencia>> {
    #[allow(clippy::type_complexity)]
    let linhas: Vec<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        bool,
        Option<String>,
        Option<String>,
        Option<String>,
    )> = conn
        .prepare(
            "SELECT r.tabela, r.chave, r.pai, r.falta, r.estado, r.desde, r.motivo,
                    r.estado = 'esperando' AND (julianday('now') - julianday(r.desde)) * 24 >= ?1,
                    (SELECT nome FROM usuario WHERE id = r.aceita_por), r.aceita_em, r.aceite_motivo
               FROM sync_referencia r
              ORDER BY r.estado = 'esperando', r.desde LIMIT 100",
        )?
        .query_map([ATRASO_AVISO_HORAS], |l| {
            Ok((
                l.get(0)?,
                l.get(1)?,
                l.get(2)?,
                l.get(3)?,
                l.get(4)?,
                l.get(5)?,
                l.get(6)?,
                l.get(7)?,
                l.get(8)?,
                l.get(9)?,
                l.get(10)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut lista = Vec::new();
    for (tabela, chave, pai, falta, estado, desde, motivo, atrasada, aceita_por, aceita_em, aceite_motivo) in linhas {
        let o_que_falta = nome_da_tabela(&pai).to_string();
        let acao = match (estado.as_str(), motivo.as_str()) {
            ("esperando", _) if atrasada => "Está esperando há mais de 24 horas. Isso não é erro e não bloqueia nada: o dado pode \
                  chegar quando o outro caixa ligar. Confira se os outros caixas estão ligados, na mesma rede e na mesma \
                  versão, e se algum aparece acima com erro."
                .to_string(),
            ("esperando", _) => {
                "Ainda não chegou de outro caixa. Deixe os caixas ligados na mesma rede: resolve sozinho.".to_string()
            }
            ("apagado", _) => format!(
                "{o_que_falta} foi apagado em um caixa, mas este registro ainda aponta para ele. Abra o registro e \
                 corrija (escolha outro), ou cadastre de novo o que foi apagado. Nada foi apagado por isso."
            ),
            ("aceito", _) => "O gerente aceitou este registro como está. As operações estão liberadas.".to_string(),
            (_, "pares") => "Todos os caixas conhecidos já entregaram tudo o que têm e nenhum tem o que falta (o caixa que \
                  criou isto pode ter se perdido). Restaure o backup desse caixa, ou o gerente pode aceitar como está."
                .to_string(),
            _ => "O registro de alterações diz que o que falta existe, mas o banco não tem. Faça um backup e deixe os \
                  caixas trocarem dados de novo; se continuar, o gerente pode aceitar como está."
                .to_string(),
        };
        lista.push(Referencia {
            o_que: nome_da_tabela(&tabela).into(),
            tabela,
            chave,
            pai,
            falta,
            o_que_falta,
            pode_aceitar: estado == "inconsistente",
            estado,
            desde: crate::fiscal::data_local_br(conn, &desde).unwrap_or(desde),
            motivo,
            atrasada,
            aceita_por: aceita_por.unwrap_or_default(),
            aceita_em: aceita_em.map(|q| crate::fiscal::data_local_br(conn, &q).unwrap_or(q)).unwrap_or_default(),
            aceite_motivo: aceite_motivo.unwrap_or_default(),
            acao,
        });
    }
    Ok(lista)
}

/// O gerente aceita um registro **comprovadamente inconsistente** como está
/// (R-05). Exige o motivo; só vale para o que está `inconsistente`; não
/// inventa o registro que falta, só libera as operações. Quem chama grava a
/// auditoria. Devolve quantas referências foram aceitas.
pub fn aceitar_inconsistencia(
    conn: &Connection,
    usuario_id: &str,
    tabela: &str,
    chave: &str,
    motivo: &str,
) -> Resultado<usize> {
    let motivo = crate::texto::limpar(motivo);
    if motivo.chars().count() < 5 {
        return Err(Erro::campo("motivo", "Escreva o motivo (pelo menos 5 letras): fica no histórico."));
    }
    let n = conn.execute(
        "UPDATE sync_referencia SET estado = 'aceito', aceita_por = ?3, aceita_em = ?4, aceite_motivo = ?5
          WHERE tabela = ?1 AND chave = ?2 AND estado = 'inconsistente'",
        params![tabela, chave, usuario_id, tempo::agora(), motivo],
    )?;
    if n == 0 {
        return Err(Erro::validacao(
            "Este registro não está inconsistente (pode já ter sido resolvido). Atualize a lista.",
        ));
    }
    Ok(n)
}

/// Caso 7 da navegação contextual (C8, dev3.3): o `campo` da recusa por
/// registro inconsistente. Leva o registro exato (`<tabela>|<chave JSON>`),
/// para a tela levar a Simultaneidade › Caixas com ele destacado e para
/// `requisitos::conferir` dizer, pelo banco, quando ele deixou de bloquear.
pub const CAMPO_REFERENCIA: &str = "requisito:caixas.referencia";

/// O registro (`tabela` + `chave` JSON, como em `sync_referencia`) ainda está
/// comprovadamente inconsistente (e não aceito pelo gerente)?
pub fn referencia_inconsistente(conn: &Connection, tabela: &str, chave: &str) -> Resultado<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM sync_referencia WHERE tabela = ?1 AND chave = ?2 AND estado = 'inconsistente' LIMIT 1",
            params![tabela, chave],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// R-05: recusa mexer no dinheiro de um registro **comprovadamente
/// inconsistente** (`sync_referencia.estado = 'inconsistente'`). Registro
/// esperando, apagado ou aceito pelo gerente passa; ver e imprimir nunca
/// passam por aqui. `id` é a chave do registro em `tabela`.
pub fn exigir_editavel(conn: &Connection, tabela: &str, id: &str) -> Resultado<()> {
    exigir_sem_inconsistencia(
        conn,
        "r.tabela = ?1 AND EXISTS (SELECT 1 FROM json_each(r.chave) WHERE value = ?2)",
        params![tabela, id],
    )
}

/// O mesmo para os registros "filhos" de um registro (os itens de uma compra,
/// os itens de uma devolução...): `filha.coluna = id`.
pub fn exigir_filhos_editaveis(conn: &Connection, filha: &str, coluna: &str, id: &str) -> Resultado<()> {
    let nome_ok = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    if !nome_ok(filha) || !nome_ok(coluna) {
        return Err(Erro::Interno("exigir_filhos_editaveis: nome de tabela ou coluna inválido".into()));
    }
    exigir_sem_inconsistencia(
        conn,
        &format!("r.tabela = ?1 AND r.chave IN (SELECT json_array(f.id) FROM \"{filha}\" f WHERE f.\"{coluna}\" = ?2)"),
        params![filha, id],
    )
}

/// 0915-L (R14, DP-16, decisão do proprietário de 25/11/2026): nas cascatas (cancelar a venda cancela os cheques e
/// as parcelas dela; estornar o recebimento cancela o cheque dele; a devolução abate parcelas; o estorno da compra
/// cancela as contas dela), os filhos são conferidos ANTES de mudar qualquer coisa. Inconsistente: a mesma recusa
/// do caminho direto (`exigir_filhos_editaveis`, que leva a tela até o registro). Esperando a troca de dados (o pai
/// ainda vai chegar de outro caixa): também recusa, dizendo qual registro espera.
pub fn exigir_filhos_prontos(conn: &Connection, filha: &str, coluna: &str, id: &str) -> Resultado<()> {
    exigir_filhos_editaveis(conn, filha, coluna, id)?;
    let achada: Option<(String, String, String)> = conn
        .query_row(
            &format!(
                "SELECT r.tabela, r.pai, COALESCE(json_extract(r.chave, '$[0]'), '') FROM sync_referencia r
                  WHERE r.estado = 'esperando' AND r.tabela = ?1
                    AND r.chave IN (SELECT json_array(f.id) FROM \"{filha}\" f WHERE f.\"{coluna}\" = ?2) LIMIT 1"
            ),
            params![filha, id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?;
    match achada {
        None => Ok(()),
        Some((tabela, pai, filho)) => Err(Erro::validacao(format!(
            "{} ainda espera a troca de dados: falta chegar {} de outro caixa. Nada foi feito. Faça de novo quando \
             a troca de dados terminar.",
            qual_registro(conn, &tabela, &filho)?,
            nome_da_tabela(&pai).to_lowercase(),
        ))),
    }
}

/// A venda `v` ainda está pela metade neste computador. Uma venda com mais mudanças do que cabem numa resposta da troca vem
/// em partes (D54-2), na ordem em que foi gravada: a venda, os itens, o estoque e, no fim, os pagamentos. Toda venda gravada
/// fecha a conta (os pagamentos somam o total mais o troco); enquanto não fecha, falta chegar alguma parte.
pub const VENDA_PELA_METADE: &str = "v.total + v.troco <> (SELECT COALESCE(SUM(chegou.valor), 0)
                                         FROM venda_pagamento chegou WHERE chegou.venda_id = v.id)";

/// As devoluções (os ids) que ainda estão pela metade neste computador: a devolução vem antes dos itens, e toda devolução
/// gravada vale a soma deles. Enquanto não vale, falta chegar algum. (Somadas de uma vez só: os itens não têm índice pela
/// devolução.)
pub const DEVOLUCOES_PELA_METADE: &str = "SELECT e.id FROM devolucao e
      LEFT JOIN (SELECT devolucao_id, SUM(valor) AS valor FROM devolucao_item GROUP BY devolucao_id) chegou
        ON chegou.devolucao_id = e.id
     WHERE e.valor <> COALESCE(chegou.valor, 0)";

/// A venda de outro computador que ainda não está toda aqui, para quem a cancela ou devolve peças dela.
pub const TEXTO_VENDA_CHEGANDO: &str =
    "Esta venda ainda está chegando do outro computador. Nada do que você preencheu se perdeu: tente de novo em \
     instantes. Se demorar, veja se o outro computador está ligado.";
/// A que tem uma parte que não pôde entrar aqui.
pub const TEXTO_VENDA_FALTA_PARTE: &str =
    "Uma parte desta venda, feita em outro computador, não pôde entrar aqui. O gerente vê o que fazer em Configurações › Simultaneidade › \
     Caixas, nas pendências da troca de dados. Nos outros computadores ela está inteira: se não puder esperar, \
     faça por lá.";

/// O que viaja com a venda e não mexe nela: o rascunho de onde ela saiu, a reserva, as contas de quem usa.
const NAO_MEXEM_NA_VENDA: &str = "'config', 'usuario', 'trabalho', 'trabalho_linhagem', 'trabalho_conclusao'";

/// O que dizer a quem cancela a venda, ou devolve peças dela, antes de ela estar inteira neste computador
/// (BUG-20261225-CNVP): as peças que faltam não voltariam ao estoque, o que o cliente pagou contaria como nada, e a parcela
/// ou o cheque que chegasse depois ficaria valendo numa venda cancelada. `None`: ela está inteira.
///
/// Toda venda começa por uma reserva, que a última parte dela completa: enquanto não se completa, falta alguma parte, mesmo
/// com os pagamentos já aqui (as parcelas, os cheques, as encomendas e a OS vêm depois deles). A venda que não tem a
/// reserva está inteira quando os pagamentos fecham a conta.
pub fn venda_que_falta(conn: &Connection, venda_id: &str) -> Resultado<Option<&'static str>> {
    // (`CROSS JOIN`: primeiro as poucas alterações desta venda, e delas a operação que a fez.)
    let sem_fim: Option<String> = conn
        .prepare_cached(
            "SELECT a.operacao_id
               FROM alteracao a CROSS JOIN alteracao r CROSS JOIN trabalho_conclusao c
              WHERE a.tabela = 'venda' AND a.chave = json_array(?1) AND r.operacao_id = a.operacao_id
                AND r.tabela = 'trabalho_conclusao' AND c.id = json_extract(r.chave, '$[0]') AND c.documento_id = ''
              LIMIT 1",
        )?
        .query_row([venda_id], |l| l.get(0))
        .optional()?;
    if let Some(operacao) = sem_fim {
        // Uma parte que não pode entrar segura as que vêm depois dela, até o fim. O rascunho e a própria reserva não mexem
        // na venda: se só eles ficaram de fora, e o fim já veio, ela está inteira.
        let (parou, o_fim_veio): (bool, bool) = conn
            .prepare_cached(&format!(
                "SELECT COALESCE(MAX(tabela NOT IN ({NAO_MEXEM_NA_VENDA})), 0),
                        COALESCE(MAX(tabela = 'trabalho_conclusao'), 0)
                   FROM sync_pendencia
                  WHERE lado = 'recebida' AND operacao_id = ?1 AND estado <> 'resolvida'"
            ))?
            .query_row([operacao], |l| Ok((l.get(0)?, l.get(1)?)))?;
        if parou {
            return Ok(Some(TEXTO_VENDA_FALTA_PARTE));
        }
        if !o_fim_veio {
            return Ok(Some(TEXTO_VENDA_CHEGANDO));
        }
    }
    // Uma parte dela que mudou depois (o cheque depositado, a encomenda que chegou) vem só na versão que vale, mais adiante.
    let falta_a_versao_que_vale = conn
        .prepare_cached(&format!(
            "SELECT 1 FROM alteracao a CROSS JOIN alteracao r
              WHERE a.tabela = 'venda' AND a.chave = json_array(?1) AND r.operacao_id = a.operacao_id
                AND r.compactada = 1 AND r.tabela NOT IN ({NAO_MEXEM_NA_VENDA})
                AND NOT EXISTS (SELECT 1 FROM alteracao n
                                 WHERE n.tabela = r.tabela AND n.chave = r.chave AND n.compactada = 0)
              LIMIT 1"
        ))?
        .exists([venda_id])?;
    let pela_metade = conn
        .prepare_cached(&format!(
            "SELECT 1 FROM venda v
              WHERE v.id = ?1 AND v.dispositivo IS NOT (SELECT valor FROM config WHERE chave = 'dispositivo_id')
                AND {VENDA_PELA_METADE}"
        ))?
        .exists([venda_id])?;
    Ok((falta_a_versao_que_vale || pela_metade).then_some(TEXTO_VENDA_CHEGANDO))
}

/// Antes de fechar a comissão: as vendas do vendedor no período, feitas em outro computador, chegaram inteiras. Com uma
/// pela metade, a comissão sairia da parte que chegou e ficaria gravada numa conta a pagar.
pub fn exigir_vendas_inteiras(
    conn: &Connection,
    dispositivo: &str,
    vendedor_id: &str,
    de: &str,
    ate: &str,
    reabrindo: bool,
) -> Resultado<()> {
    let achada: Option<(i64, String, String)> = conn
        .query_row(
            &format!(
                "SELECT v.numero, date(v.criado_em, 'localtime'), v.caixa_nome FROM venda v
                  WHERE v.tipo = 'venda' AND v.situacao = 'concluida' AND v.vendedor_id = ?2 AND v.dispositivo <> ?1
                    AND date(v.criado_em, 'localtime') BETWEEN ?3 AND ?4 AND {VENDA_PELA_METADE}
                  ORDER BY v.criado_em LIMIT 1"
            ),
            params![dispositivo, vendedor_id, de, ate],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?;
    let Some((numero, dia, caixa)) = achada else { return Ok(()) };
    if reabrindo {
        return Err(Erro::validacao(format!(
            "Faltam dados da venda {numero}, de {} ({caixa}). O fechamento continua ativo. \
             Confira a venda antes de desfazer a comissão.",
            crate::fiscal::data_br(&dia)
        )));
    }
    Err(Erro::validacao(format!(
        "A venda {numero}, de {} ({caixa}), ainda está chegando de outro computador, e a comissão sairia errada. Nada foi \
         fechado. Deixe os computadores ligados na mesma rede e tente de novo daqui a pouco, ou feche um período sem \
         esse dia.",
        crate::fiscal::data_br(&dia)
    )))
}

/// B6 da revisão R2: o registro da cascata dito do jeito que a pessoa reconhece ("O cheque nº 000301", "A parcela 1/3
/// de caderno", "A conta Frete").
fn qual_registro(conn: &Connection, tabela: &str, id: &str) -> Resultado<String> {
    let achado: Option<String> = match tabela {
        "cheque" => conn
            .query_row("SELECT 'O cheque nº ' || numero FROM cheque WHERE id = ?1", [id], |l| l.get(0))
            .optional()?,
        "conta_receber" => conn
            .query_row(
                "SELECT 'A parcela ' || parcela || '/' || parcelas || ' de ' || descricao FROM conta_receber WHERE id = ?1",
                [id],
                |l| l.get(0),
            )
            .optional()?,
        "conta_pagar" => conn
            .query_row("SELECT 'A conta a pagar ' || descricao FROM conta_pagar WHERE id = ?1", [id], |l| l.get(0))
            .optional()?,
        _ => None,
    };
    Ok(achado
        .unwrap_or_else(|| format!("Um registro ligado a esta operação ({})", nome_da_tabela(tabela).to_lowercase())))
}

pub(super) fn exigir_sem_inconsistencia(
    conn: &Connection,
    onde: &str,
    valores: impl rusqlite::Params,
) -> Resultado<()> {
    let achada: Option<(String, String, String, String)> = conn
        .query_row(
            &format!(
                "SELECT r.tabela, r.chave, r.pai, r.motivo FROM sync_referencia r
                  WHERE r.estado = 'inconsistente' AND {onde} LIMIT 1"
            ),
            valores,
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
        )
        .optional()?;
    let Some((tabela, chave, pai, motivo)) = achada else { return Ok(()) };
    let prova = if motivo == "pares" {
        "todos os outros caixas já entregaram tudo e nenhum tem esse dado"
    } else {
        "o registro de alterações diz que ele existe e o banco não tem"
    };
    // Caso 7 (C8): a recusa diz qual é o registro, para a tela levar até ele (a decisão continua do gerente).
    Err(Erro::campo(
        &format!("{CAMPO_REFERENCIA}|{tabela}|{chave}"),
        format!(
            "Este registro ({}) ficou inconsistente: falta {} ({prova}). Por segurança o Rustinho não deixa mexer no \
             dinheiro dele até o gerente resolver. Configurações › Simultaneidade › Caixas mostra o que fazer: restaurar o backup \
             do caixa de origem, ou o gerente aceitar como está.",
            nome_da_tabela(&tabela).to_lowercase(),
            nome_da_tabela(&pai).to_lowercase(),
        ),
    ))
}

/// Tira os dados das versões velhas de cada registro (fica a que vale).
/// A versão velha continua no log, sem dados: id, base e ordem bastam para
/// os caixas seguirem a cadeia de versões (R-08). Devolve quantas apagou. Pode rodar a qualquer hora: quem
/// pedir depois recebe só a versão que vale.
///
/// O registro tem centenas de milhares de linhas, e procurar as velhas demora: a procura não segura a gravação de ninguém
/// (o balcão não espera por ela). Só as achadas, aos poucos, são conferidas de novo e limpas.
pub fn compactar(conn: &Connection) -> Resultado<usize> {
    const DE_CADA_VEZ: usize = 5000;
    // Fica a versão que vale (a do `Versao::vale_mais_que`) e as que
    // perderam um conflito ainda aberto (para irem aos outros caixas).
    // Etapa B da 0.9.20: as de uma mudança numerada (de preços, ou uma nota de compra) também ficam. Sem o conteúdo de
    // uma delas, o caixa que ainda vai recebê-la mostraria parte dos preços novos e parte dos de antes.
    const VELHA: &str = "a.compactada = 0 AND a.grupo_total = 0
               -- 016 (B1): a reserva da conclusão precisa chegar com dados, antes dos efeitos da venda grande.
               AND a.tabela <> 'trabalho_conclusao'
               -- Uma mudança de caixa sem conhecimento de uma promoção ainda precisa de decisão.
               AND (a.tabela <> 'usuario' OR a.id IS NOT (
                   SELECT b.id FROM alteracao b WHERE b.tabela='usuario' AND b.chave=a.chave
                    AND b.compactada=0 AND json_valid(b.dados)
                    AND json_type(b.dados,'$.senha_em')='integer' AND json_extract(b.dados,'$.senha_em')>0
                    AND json_extract(b.dados,'$.senha_hash') LIKE '$argon2id$%'
                   ORDER BY json_extract(b.dados,'$.senha_em') DESC,b.ordem DESC,b.id DESC LIMIT 1))
               -- A senha mais recente pode estar em uma linha que perdeu para outra edição de nome.
               AND (a.tabela <> 'usuario' OR a.id IS NOT (
                   SELECT b.id FROM alteracao b WHERE b.tabela='usuario' AND b.chave=a.chave
                     AND b.compactada=0 AND json_valid(b.dados)
                     AND json_type(b.dados,'$.senha_em')='integer' AND json_extract(b.dados,'$.senha_em')>0
                   ORDER BY json_extract(b.dados,'$.senha_em') DESC, b.ordem DESC, b.id DESC LIMIT 1))
               -- 016 (rev. 11, 3.5): o `trabalho` volta a ser compactado. A edição feita sem comunicação sobre
               -- uma versão antiga vira outra versão do autor na hora em que a troca a recebe (`preservar_versao_do_autor`),
               -- comparando só a versão que vale aqui com a que chegou; nenhuma versão velha do log é lida.
               AND EXISTS (SELECT 1 FROM alteracao b
                            WHERE b.tabela = a.tabela AND b.chave = a.chave AND b.compactada = 0
                              AND (b.precedencia, b.ordem, b.id) > (a.precedencia, a.ordem, a.id))
               AND a.id NOT IN (SELECT perdeu FROM sync_conflito WHERE resolvido_em IS NULL)";
    let mut procurar =
        conn.prepare(&format!("SELECT a.seq FROM alteracao a WHERE a.seq > ?1 AND {VELHA} ORDER BY a.seq LIMIT ?2"))?;
    let mut limpar = conn.prepare(&format!(
        "UPDATE alteracao SET
            dados = CASE WHEN tabela = 'trabalho' AND json_valid(dados) THEN
                CASE WHEN json_extract(dados, '$.tipo', '$.alvo_id') = json_array('importacao', 'compras')
                     THEN json_object('tipo', 'importacao', 'alvo_id', 'compras') END
            END, historia = NULL, compactada = 1 WHERE seq IN (
            SELECT a.seq FROM json_each(?1) j CROSS JOIN alteracao a ON a.seq = j.value WHERE {VELHA})"
    ))?;
    let (mut total, mut depois_de) = (0, 0);
    loop {
        let achadas: Vec<i64> =
            procurar.query_map(params![depois_de, DE_CADA_VEZ as i64], |l| l.get(0))?.collect::<Result<_, _>>()?;
        let Some(ultima) = achadas.last() else { return Ok(total) };
        depois_de = *ultima;
        if let Some(balcao) = Balcao::de(conn).filter(|_| conn.is_autocommit()) {
            balcao.deixar_passar();
        }
        total += limpar.execute([serde_json::to_string(&achadas)?])?;
        if achadas.len() < DE_CADA_VEZ {
            return Ok(total);
        }
    }
}
