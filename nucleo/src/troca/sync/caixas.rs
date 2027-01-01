//! Os caixas conhecidos, retirar e readmitir, as pendências e o histórico da troca.
//!
//! Parte do `troca::sync` (passo 5.1: o texto veio do sync.rs sem mudança,
//! fora a visibilidade `pub(super)`, que tem o mesmo alcance de antes).

use super::*;

/// 017 (T009; desenho v2 §1.3.5): o computador que ainda não anuncia o [`RECURSO_SAIDAS`].
pub const TEXTO_SAIDAS_SEM_EFEITO: &str =
    "Este computador está numa versão antiga. Atualize-o para que as saídas de gerente valham nele também.";

/// Um caixa que esta loja conhece, com a situação da versão dele.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaixaConhecido {
    pub dispositivo: String,
    pub nome: String,
    /// Estrutura do banco que ele informou (None = não informou: versão
    /// antiga ou nunca conversou direto com este caixa).
    pub esquema: Option<i64>,
    pub compativel_em: String,
    /// A mesma data no horário daqui ("19/10/2026 10:32").
    pub compativel_em_texto: String,
    pub dias_sem_confirmar: Option<i64>,
    /// "compativel", "vencido" (passou o prazo), "antigo", "desconhecido" ou "retirado".
    pub situacao: String,
    pub texto: String,
    /// Impede rascunhos de OS novos.
    pub bloqueia: bool,
    /// Pendências recebidas dele (impedem a retirada) e não enviadas a ele.
    pub pendencias_recebidas: i64,
    pub nao_enviadas: i64,
    pub retirado_em: String,
    pub retirado_motivo: String,
    pub retirado_por: String,
    /// T012 (protocolo 4): tem chave autorizada no registro da loja (troca pelo canal autenticado).
    pub tem_chave: bool,
    /// T012: foi retirado pela chave (não volta pelo "Readmitir", só por convite novo).
    pub retirado_pela_chave: bool,
    /// 017 (T009; desenho v2 §1.3.5): o que dizer quando as saídas de gerente ainda não valem nele (vazio quando valem, ou
    /// quando ele nunca conversou direto com este).
    pub aviso_saidas: String,
    /// C2R2-5: as identidades autorizadas dele quando são mais de uma
    /// (`[{chave, codigo}]`; vazia no caso normal).
    pub identidades: Vec<Value>,
}

/// Todos os caixas que esta loja conhece: os que já conversaram com este
/// (`sync_par`), os que aparecem no log de alterações (algum caixa os
/// repassou) e os retirados. Este computador não entra.
pub fn caixas_conhecidos(conn: &Connection) -> Resultado<Vec<CaixaConhecido>> {
    let eu = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
    let beta = crate::troca::protocolo4::guardado::tem_linha_raiz(conn)?;
    let ids: Vec<String> = conn
        .prepare(&format!(
            "SELECT dispositivo FROM sync_par
             UNION SELECT DISTINCT dispositivo FROM alteracao WHERE dispositivo <> ''
             UNION SELECT substr(chave, {}) FROM config WHERE chave LIKE '{PREFIXO_RETIRADO}%'",
            PREFIXO_RETIRADO.len() + 1
        ))?
        .query_map([], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    let mut lista = Vec::new();
    // T012: o que o registro de caixas (protocolo 4) diz de cada um, só pelo banco.
    // C2R2-6: um registro estranho não derruba a lista (o motivo vai para o registro técnico).
    let chaves = super::p4::chaves_dos_caixas(conn).unwrap_or_else(|e| {
        super::p4::anotar_sem_repetir(&format!("troca de dados (protocolo 4): lista de caixas sem o registro: {e}"));
        HashMap::new()
    });
    // C2-9 (R1 da 2C): também os caixas que só existem no registro (aprovados e ainda
    // sem troca: um aparelho perdido antes da primeira troca precisa poder sair).
    let mut ids = ids;
    for (disp, c) in &chaves {
        if (c.tem_chave || c.retirado_pela_chave) && !ids.contains(disp) {
            ids.push(disp.clone());
        }
    }
    for id in ids.into_iter().filter(|d| !d.is_empty() && *d != eu) {
        let chave = chaves.get(&id).cloned().unwrap_or_default();
        #[allow(clippy::type_complexity)]
        let par: Option<(String, Option<i64>, Option<String>, Option<f64>, Option<String>, String)> = conn
            .query_row(
                "SELECT nome, esquema, compativel_em, julianday('now') - julianday(compativel_em),
                        strftime('%d/%m/%Y %H:%M', compativel_em, 'localtime'), coalesce(recursos, '')
                   FROM sync_par WHERE dispositivo = ?1",
                [&id],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?)),
            )
            .optional()?;
        let mut nome = par.as_ref().map(|p| p.0.clone()).unwrap_or_default();
        if nome.is_empty() {
            for sql in [
                "SELECT caixa_nome FROM caixa_sessao WHERE dispositivo = ?1 ORDER BY aberto_em DESC LIMIT 1",
                "SELECT caixa_nome FROM ordem_servico WHERE dispositivo = ?1 ORDER BY criado_em DESC LIMIT 1",
            ] {
                if let Some(n) = conn.query_row(sql, [&id], |l| l.get::<_, String>(0)).optional()? {
                    if !n.is_empty() {
                        nome = n;
                        break;
                    }
                }
            }
        }
        if nome.is_empty() {
            nome = chaves.get(&id).map(|c| c.nome.clone()).unwrap_or_default();
        }
        if nome.is_empty() {
            nome = format!(
                "Caixa sem nome ({})",
                id.chars().rev().take(6).collect::<String>().chars().rev().collect::<String>()
            );
        }
        // 010 (T006a, P5): numa loja da Beta, o bloqueio de antes não conta (só a retirada assinada).
        let retirada: Option<Value> = config::ler(conn, &format!("{PREFIXO_RETIRADO}{id}"))?
            .filter(|v| !beta && !v.trim().is_empty())
            .map(|v| serde_json::from_str(&v).unwrap_or(json!({})));
        let (esquema, compativel_em, dias, compativel_em_texto, recursos) = match &par {
            Some((_, e, c, d, t, r)) => (
                *e,
                c.clone().unwrap_or_default(),
                d.map(|d| d.floor() as i64),
                t.clone().unwrap_or_default(),
                r.as_str(),
            ),
            None => (None, String::new(), None, String::new(), ""),
        };
        let pendencias_recebidas: i64 = conn.query_row(
            &format!(
                "SELECT {UMA_POR_MUDANCA} FROM sync_pendencia
                  WHERE lado = 'recebida' AND origem = ?1 AND estado = 'pendente'"
            ),
            [&id],
            |l| l.get(0),
        )?;
        let nao_enviadas: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sync_pendencia WHERE lado = 'nao_enviada' AND par = ?1 AND estado = 'pendente'",
            [&id],
            |l| l.get(0),
        )?;
        let (situacao, texto) = if retirada.is_some() || chave.retirado_pela_chave {
            ("retirado", "Retirado da loja: não troca dados nem conta para a compatibilidade.".to_string())
        } else if par.is_none() {
            ("desconhecido", "Nunca conversou direto com este caixa: a versão dele não é conhecida.".to_string())
        } else if esquema.is_none_or(|e| e < ESQUEMA_RASCUNHO) {
            ("antigo", "Está com uma versão antiga do Rustinho (antes da 0.9.15).".to_string())
        } else if dias.is_none_or(|d| d >= PRAZO_COMPATIBILIDADE_DIAS) {
            (
                "vencido",
                format!(
                    "Não confirma a versão há {} dias (o prazo é de {PRAZO_COMPATIBILIDADE_DIAS}).",
                    dias.unwrap_or(0)
                ),
            )
        } else if esquema != Some(estrutura::versao_da_estrutura() as i64) {
            // Etapa B da 0.9.20: a troca espera os dois ficarem com a mesma versão. O rascunho de OS não depende disso.
            ("compativel", texto_da_estrutura(Some(estrutura::versao_da_estrutura() as i64), esquema).to_string())
        } else if !recursos_obrigatorios(recursos.split(',')) {
            ("compativel", PROTOCOLO_DIFERENTE.to_string())
        } else if let Some(texto) = texto_da_espera(conn, &id)? {
            ("compativel", texto.to_string())
        } else {
            ("compativel", "Versão compatível, confirmada na última troca de dados.".to_string())
        };
        let txt = |k: &str| retirada.as_ref().and_then(|r| r[k].as_str().map(str::to_string)).unwrap_or_default();
        let anuncia_saidas = recursos.split(',').any(|r| r == RECURSO_SAIDAS);
        let aviso_saidas = if beta && par.is_some() && !anuncia_saidas && situacao != "retirado" {
            TEXTO_SAIDAS_SEM_EFEITO.to_string()
        } else {
            String::new()
        };
        lista.push(CaixaConhecido {
            aviso_saidas,
            dispositivo: id,
            nome,
            esquema,
            compativel_em,
            compativel_em_texto,
            dias_sem_confirmar: dias,
            bloqueia: situacao != "compativel" && situacao != "retirado",
            situacao: situacao.into(),
            texto,
            pendencias_recebidas,
            nao_enviadas,
            retirado_em: txt("em"),
            retirado_motivo: txt("motivo"),
            retirado_por: txt("por"),
            tem_chave: chave.tem_chave,
            retirado_pela_chave: chave.retirado_pela_chave,
            identidades: chave.identidades.iter().map(|(k, c)| json!({ "chave": k, "codigo": c })).collect(),
        });
    }
    lista.sort_by(|a, b| a.nome.cmp(&b.nome));
    Ok(lista)
}

/// Os caixas que impedem rascunhos de OS novos agora (vazio = pode).
pub fn bloqueios_de_rascunho(conn: &Connection) -> Resultado<Vec<CaixaConhecido>> {
    Ok(caixas_conhecidos(conn)?.into_iter().filter(|c| c.bloqueia).collect())
}

/// Retira da loja um caixa que deixou de pertencer a ela (gerente, com
/// motivo). Não conclui com alterações recebidas dele ainda pendentes (elas
/// ficariam sem dono). As que não iam para ele (versão antiga) deixam de
/// valer: ele não recebe mais nada. Vai para todos os caixas.
///
/// Só nos testes (T023, parecer 109 B-3): na Beta a retirada é a assinada (`retirar_caixa_beta`).
#[cfg(test)]
pub fn retirar_caixa(conn: &Connection, dispositivo: &str, motivo: &str, quem: &str) -> Resultado<()> {
    let eu = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
    if dispositivo.is_empty() {
        return Err(Erro::validacao("Escolha o caixa."));
    }
    if dispositivo == eu {
        return Err(Erro::validacao("Este computador não pode retirar a si mesmo da loja."));
    }
    let motivo = crate::texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga por que o caixa está saindo da loja."));
    }
    let caixa = caixas_conhecidos(conn)?
        .into_iter()
        .find(|c| c.dispositivo == dispositivo)
        .ok_or_else(|| Erro::NaoEncontrado("Caixa".into()))?;
    if caixa.situacao == "retirado" {
        return Err(Erro::validacao("Este caixa já foi retirado da loja."));
    }
    if caixa.pendencias_recebidas > 0 {
        return Err(Erro::validacao(format!(
            "{} tem {} alteração(ões) recebida(s) e ainda pendente(s) neste caixa. Resolva ou arquive cada uma \
             (em Pendências da troca de dados) antes de retirá-lo.",
            caixa.nome, caixa.pendencias_recebidas
        )));
    }
    let agora = tempo::agora();
    let valor = json!({ "nome": caixa.nome, "motivo": motivo, "por": quem, "em": agora }).to_string();
    config::gravar(conn, &format!("{PREFIXO_RETIRADO}{dispositivo}"), &valor)?;
    conn.execute(
        "UPDATE sync_pendencia SET estado = 'resolvida', resolvido_em = ?2, atualizado_em = ?2,
                detalhe = detalhe || ' (caixa retirado da loja)'
          WHERE lado = 'nao_enviada' AND par = ?1 AND estado = 'pendente'",
        params![dispositivo, agora],
    )?;
    Ok(())
}

/// O gerente aceita de volta um caixa retirado. Só nos testes (T023, parecer 109 B-3).
#[cfg(test)]
pub fn readmitir_caixa(conn: &Connection, dispositivo: &str) -> Resultado<()> {
    if !retirado(conn, dispositivo)? {
        return Err(Erro::validacao("Este caixa não está retirado."));
    }
    conn.execute("DELETE FROM config WHERE chave = ?1", [format!("{PREFIXO_RETIRADO}{dispositivo}")])?;
    Ok(())
}

/// Uma pendência da troca de dados, para a tela.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pendencia {
    pub lado: String,
    pub par: String,
    pub alteracao_id: String,
    pub origem: String,
    pub caixa: String,
    pub tabela: String,
    pub o_que: String,
    pub motivo: String,
    pub texto_motivo: String,
    pub detalhe: String,
    pub estado: String,
    pub tentativas: i64,
    pub ultimo_erro: String,
    pub criado_em: String,
    pub pode_arquivar: bool,
    pub aviso_ao_arquivar: &'static str,
    pub arquivada_por: String,
    pub arquivada_motivo: String,
}

pub fn texto_do_motivo(motivo: &str) -> &'static str {
    match motivo {
        "incompativel_esquema" => "Versão incompatível",
        "invalida" => "Dados estragados",
        "erro_aplicacao" => "Recusada ao gravar",
        "dependencia_suspensa" => "Depende de outra pendente",
        "depende_de_arquivada" => "Depende de uma arquivada",
        "parou_no_meio" => "Parou no meio do caminho",
        _ => "Pendente",
    }
}

/// A mudança deste caixa que ainda não chegou inteira.
pub const TEXTO_MUDANCA_CHEGANDO: &str =
    "Uma mudança de preços, de peças, de compras ou de devoluções deste caixa está chegando aos poucos. Ela entra de uma \
     vez, quando chegar toda.";

/// A mudança deste caixa que parou de chegar no meio.
pub const TEXTO_MUDANCA_DESTE_PAROU: &str =
    "Uma mudança de preços, de peças, de compras ou de devoluções deste caixa parou de chegar no meio, e nada dela entrou \
     aqui. Veja o que fazer em Pendências da troca de dados.";

/// O que dizer, na linha do caixa, da mudança dele que ainda não entrou (`None`: nenhuma espera).
fn texto_da_espera(conn: &Connection, caixa: &str) -> Resultado<Option<&'static str>> {
    let dele: Vec<_> = espera::as_que_esperam(conn)?.into_iter().filter(|e| e.vem_de(caixa)).collect();
    Ok(if dele.is_empty() {
        None
    } else if espera::paradas(conn)?.iter().any(|p| p.caixa == caixa) {
        Some(TEXTO_MUDANCA_DESTE_PAROU)
    } else if dele.iter().any(|e| e.chegou) {
        Some(espera::TEXTO_MUDANCA_CHEGOU)
    } else {
        Some(TEXTO_MUDANCA_CHEGANDO)
    })
}

/// O que chegou antes de atualizar o Rustinho e não veio de novo, porque o caixa que mandou já não está na loja.
pub const TEXTO_NAO_VOLTA_SAIU_DA_LOJA: &str =
    "Chegou antes de o Rustinho ser atualizado neste computador, e o caixa que a mandou já saiu da loja. Se nenhum outro \
     caixa a tiver, ela não entra mais. O que chegou continua guardado, e você pode arquivar.";
/// O mesmo, quando só se sabe que está demorando.
pub const TEXTO_NAO_VOLTA_DEMORA: &str =
    "Chegou antes de o Rustinho ser atualizado neste computador e ainda não veio de novo. Se o caixa que a mandou está na \
     loja, ligue-o: ela vem sozinha. Se não está, você pode arquivar.";
/// Depois que o gerente a arquivou.
pub const TEXTO_NAO_VOLTA_ARQUIVADA: &str =
    "Chegou antes de o Rustinho ser atualizado neste computador, não veio de novo e foi arquivada. Nada dela entrou aqui.";

/// A pendência que espera ser recebida de novo (chegou em outra estrutura do banco) já devia ter vindo: o que dizer ao
/// gerente, que agora pode arquivá-la. `None`: ainda se espera, ou não é uma destas.
fn nao_volta(conn: &Connection, origem: &str, de_antes: bool, horas: f64) -> Resultado<Option<&'static str>> {
    Ok(if !de_antes {
        None
    } else if !origem.is_empty() && retirado(conn, origem)? {
        Some(TEXTO_NAO_VOLTA_SAIU_DA_LOJA)
    } else if horas >= ATRASO_AVISO_HORAS as f64 {
        Some(TEXTO_NAO_VOLTA_DEMORA)
    } else {
        None
    })
}

/// É de outra estrutura do banco (?1 = a de agora) e já foi pedida de novo (`receber_de_novo`); e há quantas horas.
fn de_antes() -> String {
    format!(
        "esquema <> ?1 AND lado = 'recebida' AND estado = 'pendente' AND detalhe = '{}',
                (julianday('now') - julianday(atualizado_em)) * 24",
        super::grupo::TEXTO_PENDENCIA_DE_ANTES
    )
}

/// As pendências nestes estados, com uma linha só para cada mudança inteira: a parte que tem o motivo (`n` = 1). A que só
/// espera pode ter 100 mil partes, e não é lida aqui: `mais` traz as que se quer (a que representa cada uma).
fn uma_linha_por_mudanca(estados: &str, mais: &str) -> String {
    format!(
        "(SELECT *, ROW_NUMBER() OVER (
                PARTITION BY lado, par, estado,
                             CASE WHEN grupo_total > 0 THEN COALESCE(operacao_id, alteracao_id) ELSE alteracao_id END
                ORDER BY motivo = 'dependencia_suspensa', ultimo_erro = '', grupo_posicao, criado_em) AS n
            FROM (SELECT * FROM sync_pendencia INDEXED BY sync_pendencia_estado WHERE estado IN ({estados}) {mais}))"
    )
}

/// O nome do que ficou guardado: o da tabela ou, numa mudança inteira (`partes` > 0), o do que ela traz.
fn o_que_ficou(conn: &Connection, tabela: &str, op: Option<&str>, partes: i64) -> Resultado<(String, bool)> {
    if let Some(op) = op.filter(|_| partes > 0) {
        let traz = espera::o_que_traz(conn, op, partes)?;
        return Ok((traz.nome().into(), matches!(traz, espera::Traz::Peca { ja_existe: false, .. })));
    }
    Ok((nome_da_tabela(tabela).into(), false))
}

/// O motivo, como a tela o diz. No banco, a parte que esperava as outras "depende de outra"; se o gerente a arquivou
/// porque a mudança parou no meio, é isto que a tela mostra. O mesmo com a que espera um cadastro arquivado.
fn motivo_na_tela(motivo: &str, detalhe: &str) -> String {
    if detalhe == espera::TEXTO_ARQUIVADA_NO_MEIO {
        PAROU_NO_MEIO
    } else if detalhe == espera::TEXTO_DEPENDE_DE_ARQUIVADA {
        DEPENDE_DE_ARQUIVADA
    } else {
        motivo
    }
    .to_string()
}

const PAROU_NO_MEIO: &str = "parou_no_meio";
const DEPENDE_DE_ARQUIVADA: &str = "depende_de_arquivada";

/// A alteração recebida que está pendente, quando é uma só (uma mudança de preços inteira conta como uma), para o aviso
/// abrir direto nela.
pub fn unica_pendente(conn: &Connection) -> Resultado<Option<String>> {
    let mut ids: Vec<String> = conn
        .prepare(&format!(
            "SELECT alteracao_id FROM {} WHERE n = 1 AND lado = 'recebida' LIMIT 2",
            uma_linha_por_mudanca("'pendente'", "")
        ))?
        .query_map([], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    ids.extend(espera::paradas(conn)?.into_iter().map(|p| p.alteracao_id));
    Ok(if let [id] = ids.as_slice() { Some(id.clone()) } else { None })
}

/// Quantas alterações recebidas o gerente precisa olhar, e de quantos caixas: as pendentes e as mudanças de preços que
/// pararam no meio (cada mudança conta uma vez).
pub fn pendencias_a_olhar(conn: &Connection) -> Resultado<(i64, i64)> {
    let mut n: i64 = conn.query_row(
        &format!("SELECT {UMA_POR_MUDANCA} FROM sync_pendencia WHERE lado = 'recebida' AND estado = 'pendente'"),
        [],
        |l| l.get(0),
    )?;
    let mut caixas: std::collections::HashSet<String> = conn
        .prepare("SELECT DISTINCT origem FROM sync_pendencia WHERE lado = 'recebida' AND estado = 'pendente'")?
        .query_map([], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    for p in espera::paradas(conn)? {
        n += 1;
        caixas.insert(p.caixa);
    }
    Ok((n, caixas.len() as i64))
}

/// Pendências (as pendentes, as mudanças de preços que pararam no meio e as arquivadas; até 300, as mais antigas
/// primeiro).
pub fn pendencias_da_troca(conn: &Connection) -> Resultado<Vec<Pendencia>> {
    let paradas = espera::paradas(conn)?;
    let das_paradas = serde_json::to_string(&paradas.iter().map(|p| &p.alteracao_id).collect::<Vec<_>>())?;
    let caixas: HashMap<String, String> =
        caixas_conhecidos(conn)?.into_iter().map(|c| (c.dispositivo, c.nome)).collect();
    let mut c = conn.prepare(&format!(
        "SELECT lado, par, alteracao_id, origem, tabela, motivo, detalhe, estado, tentativas, ultimo_erro, criado_em,
                COALESCE((SELECT nome FROM usuario WHERE id = arquivada_por), ''), arquivada_motivo, grupo_total,
                operacao_id, {}
           FROM {}
          WHERE n = 1 ORDER BY estado = 'arquivada_manual', criado_em LIMIT 300",
        de_antes(),
        uma_linha_por_mudanca(
            "'pendente', 'arquivada_manual'",
            "UNION ALL SELECT * FROM sync_pendencia
              WHERE lado = 'recebida' AND par = '' AND alteracao_id IN (SELECT value FROM json_each(?2))
                AND +estado = 'esperando'"
        )
    ))?;
    let lista: Vec<(Pendencia, i64, Option<String>, bool, f64)> = c
        .query_map(params![estrutura::versao_da_estrutura() as i64, das_paradas], |l| {
            let lado: String = l.get(0)?;
            let par: String = l.get(1)?;
            let origem: String = l.get(3)?;
            let tabela: String = l.get(4)?;
            let estado: String = l.get(7)?;
            let detalhe: String = l.get(6)?;
            let motivo = motivo_na_tela(&l.get::<_, String>(5)?, &detalhe);
            // 010 (T024b, B-1): o último erro igual ao detalhe não se repete na tela (vai vazio); o banco fica como está.
            let ultimo_erro: String = l.get(9)?;
            let ultimo_erro = if ultimo_erro == detalhe { String::new() } else { ultimo_erro };
            let quem = if lado == "nao_enviada" { &par } else { &origem };
            let pendencia = Pendencia {
                caixa: caixas.get(quem).cloned().unwrap_or_else(|| {
                    if quem.is_empty() {
                        "Este caixa".into()
                    } else {
                        quem.clone()
                    }
                }),
                o_que: String::new(),
                texto_motivo: texto_do_motivo(&motivo).into(),
                pode_arquivar: estado == "pendente" && lado == "recebida" && motivo != "incompativel_esquema",
                aviso_ao_arquivar: "",
                lado,
                par,
                alteracao_id: l.get(2)?,
                origem,
                tabela,
                motivo,
                detalhe,
                estado,
                tentativas: l.get(8)?,
                ultimo_erro,
                criado_em: l.get(10)?,
                arquivada_por: l.get(11)?,
                arquivada_motivo: l.get(12)?,
            };
            Ok((pendencia, l.get(13)?, l.get(14)?, l.get(15)?, l.get::<_, Option<f64>>(16)?.unwrap_or(0.0)))
        })?
        .collect::<Result<_, _>>()?;
    let mut pronta = Vec::with_capacity(lista.len());
    for (mut p, partes, op, de_antes, horas) in lista {
        let (nome, peca_ausente) = o_que_ficou(conn, &p.tabela, op.as_deref(), partes)?;
        p.o_que = nome;
        if p.estado == "pendente" {
            dizer_o_que_espera(&mut p);
        } else if p.estado == "arquivada_manual" && p.lado == "recebida" {
            let op = op.as_deref().filter(|_| partes > 0);
            match espera::da_peca_arquivada(conn, &p.alteracao_id, op)? {
                Some(espera::AvisoDaPeca::Guardada) => {
                    acrescentar(&mut p.detalhe, espera::TEXTO_PRECOS_COM_A_ARQUIVADA);
                }
                Some(espera::AvisoDaPeca::Voltou(texto)) => {
                    p.detalhe = texto.into();
                    p.ultimo_erro.clear();
                }
                None => {}
            }
            if vale_nos_outros(&p.o_que) {
                let parou = p.motivo == PAROU_NO_MEIO;
                acrescentar(
                    &mut p.detalhe,
                    if parou { espera::TEXTO_SE_O_RESTO_CHEGAR } else { espera::TEXTO_VALE_NOS_OUTROS },
                );
            }
        }
        if let Some(parada) = paradas.iter().find(|x| p.estado == "esperando" && Some(&x.op) == op.as_ref()) {
            p.caixa = match caixas.get(&parada.caixa) {
                Some(nome) => nome.clone(),
                None if config::ler(conn, "dispositivo_id")?.as_ref() == Some(&parada.caixa) => "Este caixa".into(),
                None => "Outro caixa".into(),
            };
            p.motivo = PAROU_NO_MEIO.into();
            p.texto_motivo = texto_do_motivo(&p.motivo).into();
            p.detalhe.clone_from(&parada.texto);
            p.pode_arquivar = true;
        } else if let Some(texto) = nao_volta(conn, &p.origem, de_antes, horas)? {
            p.detalhe = texto.into();
            p.ultimo_erro = String::new();
            p.pode_arquivar = true;
        }
        if p.pode_arquivar {
            p.aviso_ao_arquivar = match p.o_que.as_str() {
                espera::MUDANCA_DE_PRECOS => {
                    "Ficam de fora os novos preços de todas as peças desta mudança, em todas as tabelas que ela inclui."
                }
                espera::PECA_E_PRECOS if !peca_ausente => {
                    "A ficha continua como está. Os novos preços ficam de fora em todas as tabelas da mudança."
                }
                espera::PECA_E_PRECOS => {
                    "Ficam de fora os novos preços desta peça em todas as tabelas da mudança. Se alguém salvar a \
                     ficha em outro caixa, mesmo que só mude o preço, a peça pode voltar com os preços e o estoque."
                }
                "Cadastro de peça" if p.estado == "esperando" => {
                    "Todas as partes desta mudança ficam de fora. Isso inclui os preços que ainda chegarem para esta \
                     peça, em todas as tabelas da mudança."
                }
                _ if partes == 0 && p.tabela == "produto" => {
                    let ausente = conn
                        .prepare_cached(
                            "SELECT 1 FROM sync_pendencia WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1
                              AND operacao = 'gravar' AND CASE WHEN json_valid(chave) THEN
                                  json_type(chave, '$[0]') = 'text' AND NOT EXISTS (
                                      SELECT 1 FROM produto WHERE id = json_extract(chave, '$[0]')) END",
                        )?
                        .exists([&p.alteracao_id])?;
                    if ausente {
                        "Se alguém salvar a ficha em outro caixa, mesmo que só mude o preço, a peça pode voltar aqui."
                    } else {
                        "Esta mudança fica de fora. A ficha continua como está."
                    }
                }
                _ if partes == 0 && p.tabela == "produto_preco" => "O novo preço não entra nesta tabela.",
                _ => "",
            };
        }
        pronta.push(p);
    }
    Ok(pronta)
}

/// Numa mudança que só entra inteira, o que dizer da que espera. (O motivo de verdade está na outra pendência; aqui se diz
/// o que vai acontecer com a nota ou com os preços, e o que mais fica de fora se ela for arquivada.)
fn dizer_o_que_espera(p: &mut Pendencia) {
    let espera_outra = p.motivo == "dependencia_suspensa"
        && p.detalhe != super::grupo::TEXTO_PENDENCIA_DE_ANTES
        && p.detalhe != super::grupo::TEXTO_PENDENCIA_RENOVADA;
    let espera_arquivada = p.motivo == DEPENDE_DE_ARQUIVADA;
    if p.o_que == espera::NOTA_DE_COMPRA {
        if espera_arquivada {
            p.detalhe = espera::TEXTO_NOTA_ESPERA_ARQUIVADA.into();
        } else if espera_outra {
            p.detalhe = espera::TEXTO_NOTA_ESPERA_OUTRA.into();
        }
    } else if p.o_que == espera::MUDANCA_DE_PRECOS {
        if espera_outra {
            p.detalhe = espera::TEXTO_PRECOS_ESPERAM_OUTRA.into();
        }
        if espera_outra || espera_arquivada {
            acrescentar(&mut p.detalhe, espera::TEXTO_ARQUIVAR_PRECOS);
        }
    } else if p.o_que == espera::PECA_E_PRECOS && espera_arquivada {
        acrescentar(&mut p.detalhe, espera::TEXTO_ARQUIVAR_PECA);
    } else if vale_nos_outros(&p.o_que) {
        acrescentar(&mut p.detalhe, espera::TEXTO_VALE_NOS_OUTROS);
    }
}

/// A que chegou inteira e não pôde entrar já aconteceu na loja, mesmo que daqui não se veja.
fn vale_nos_outros(o_que: &str) -> bool {
    use espera::{CANCELAMENTO, DEVOLUCAO, DEVOLUCAO_DESFEITA, ESTORNO, LANCAMENTO};
    [DEVOLUCAO, LANCAMENTO, DEVOLUCAO_DESFEITA, CANCELAMENTO, ESTORNO].contains(&o_que)
}

/// Mais uma frase no fim do texto.
fn acrescentar(texto: &mut String, frase: &str) {
    if !texto.is_empty() {
        texto.push_str(if texto.ends_with('.') { " " } else { ". " });
    }
    texto.push_str(frase);
}

/// Histórico da troca de dados (Configurações › Simultaneidade › Histórico):
/// como foi a última troca com cada caixa e as pendências que já saíram da
/// lista (aplicadas depois ou arquivadas pelo gerente). Só leitura.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoricoDaTroca {
    pub caixas: Vec<TrocaComCaixa>,
    pub encerradas: Vec<PendenciaEncerrada>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrocaComCaixa {
    pub dispositivo: String,
    pub nome: String,
    /// "19/10/2026 10:32" no horário daqui; vazio = nunca.
    pub sincronizado_em: String,
    pub visto_em: String,
    pub erro: String,
    pub situacao: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendenciaEncerrada {
    pub alteracao_id: String,
    pub lado: String,
    pub caixa: String,
    pub o_que: String,
    pub texto_motivo: String,
    /// "resolvida" (aplicada ou não precisou mais) ou "arquivada_manual".
    pub estado: String,
    pub criado_em: String,
    pub encerrada_em: String,
    pub tentativas: i64,
    pub arquivada_por: String,
    pub arquivada_motivo: String,
}

pub fn historico_da_troca(conn: &Connection, limite: i64) -> Resultado<HistoricoDaTroca> {
    let conhecidos = caixas_conhecidos(conn)?;
    let nomes: HashMap<String, String> = conhecidos.iter().map(|c| (c.dispositivo.clone(), c.nome.clone())).collect();
    let relogio = super::ajustes::coluna_do_relogio(conn);
    let mut caixas = Vec::new();
    for c in &conhecidos {
        let linha: Option<(String, String, String, i64)> = conn
            .query_row(
                &format!(
                    "SELECT COALESCE(strftime('%d/%m/%Y %H:%M', sincronizado_em, 'localtime'), ''),
                            COALESCE(strftime('%d/%m/%Y %H:%M', visto_em, 'localtime'), ''),
                            erro, {relogio}
                       FROM sync_par WHERE dispositivo = ?1"
                ),
                [&c.dispositivo],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
            )
            .optional()?;
        let (sincronizado_em, visto_em, erro, diferenca) = linha.unwrap_or_default();
        let erro = super::ajustes::aviso_da_ultima_troca(&sincronizado_em, diferenca, erro);
        caixas.push(TrocaComCaixa {
            dispositivo: c.dispositivo.clone(),
            nome: c.nome.clone(),
            sincronizado_em,
            visto_em,
            erro,
            situacao: c.situacao.clone(),
        });
    }
    let mut consulta = conn.prepare(&format!(
        "SELECT alteracao_id, lado, par, origem, tabela, motivo, estado,
                COALESCE(strftime('%d/%m/%Y %H:%M', criado_em, 'localtime'), ''),
                COALESCE(strftime('%d/%m/%Y %H:%M', COALESCE(resolvido_em, atualizado_em), 'localtime'), ''),
                tentativas,
                COALESCE((SELECT nome FROM usuario WHERE id = arquivada_por), ''), arquivada_motivo, grupo_total,
                operacao_id, detalhe
           FROM {} WHERE n = 1 ORDER BY COALESCE(resolvido_em, atualizado_em) DESC LIMIT ?1",
        uma_linha_por_mudanca("'resolvida', 'arquivada_manual'", "")
    ))?;
    let lista: Vec<(PendenciaEncerrada, String, i64, Option<String>)> = consulta
        .query_map([limite], |l| {
            let lado: String = l.get(1)?;
            let par: String = l.get(2)?;
            let origem: String = l.get(3)?;
            let motivo = motivo_na_tela(&l.get::<_, String>(5)?, &l.get::<_, String>(14)?);
            let quem = if lado == "nao_enviada" { &par } else { &origem };
            let encerrada = PendenciaEncerrada {
                alteracao_id: l.get(0)?,
                caixa: nomes.get(quem).cloned().unwrap_or_else(|| {
                    if quem.is_empty() {
                        "Este caixa".into()
                    } else {
                        quem.clone()
                    }
                }),
                o_que: String::new(),
                texto_motivo: texto_do_motivo(&motivo).into(),
                lado,
                estado: l.get(6)?,
                criado_em: l.get(7)?,
                encerrada_em: l.get(8)?,
                tentativas: l.get(9)?,
                arquivada_por: l.get(10)?,
                arquivada_motivo: l.get(11)?,
            };
            Ok((encerrada, l.get(4)?, l.get(12)?, l.get(13)?))
        })?
        .collect::<Result<_, _>>()?;
    let mut encerradas = Vec::with_capacity(lista.len());
    for (mut e, tabela, partes, op) in lista {
        e.o_que = o_que_ficou(conn, &tabela, op.as_deref(), partes)?.0;
        if e.estado == "resolvida"
            && e.lado == "recebida"
            && !e.arquivada_motivo.is_empty()
            && (e.o_que == espera::PECA_E_PRECOS || tabela == "produto")
        {
            acrescentar(&mut e.texto_motivo, "A peça arquivada voltou. Confira os preços e o estoque em Peças.");
        }
        encerradas.push(e);
    }
    Ok(HistoricoDaTroca { caixas, encerradas })
}

/// O gerente arquiva uma pendência recebida que não tem como ser aplicada
/// (com motivo). A cópia inteira continua guardada; nunca aparece como
/// aplicada. Incompatibilidade de versão não se arquiva: só sai com a
/// atualização do caixa. (Menos a que chegou antes de atualizar o Rustinho
/// daqui e não veio de novo: veja [`nao_volta`].) Uma mudança de preços é
/// arquivada inteira, como entraria (0.9.20, etapa B), também a que parou
/// no meio.
pub fn arquivar_pendencia(conn: &Connection, alteracao_id: &str, motivo: &str, quem: &str) -> Resultado<()> {
    let motivo = crate::texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga por que esta pendência vai ser arquivada."));
    }
    #[allow(clippy::type_complexity)]
    let atual: Option<(String, String, String, Option<String>, bool, Option<f64>)> = conn
        .query_row(
            &format!(
                "SELECT motivo, estado, origem, operacao_id, {} FROM sync_pendencia
                  WHERE lado = 'recebida' AND alteracao_id = ?2",
                de_antes()
            ),
            params![estrutura::versao_da_estrutura() as i64, alteracao_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?)),
        )
        .optional()?;
    let Some((tipo, estado, origem, op, de_antes, horas)) = atual else {
        return Err(Erro::NaoEncontrado("Pendência".into()));
    };
    // De quem veio a que parou no meio (o histórico continua dizendo de quem era).
    let mut de_quem = None;
    // O que ela dizia enquanto se esperava alguma coisa deixa de valer: arquivada, nada mais dela vai acontecer sozinho.
    let mut fica_dizendo = None;
    if estado == "esperando" {
        let parada = espera::paradas(conn)?.into_iter().find(|p| Some(&p.op) == op.as_ref());
        let Some(parada) = parada else {
            let chegou = espera::as_que_esperam(conn)?.iter().any(|e| Some(&e.op) == op.as_ref() && e.chegou);
            return Err(Erro::validacao(if chegou { TEXTO_JA_CHEGOU } else { TEXTO_AINDA_CHEGA }));
        };
        de_quem = Some(parada.caixa);
        fica_dizendo = Some(espera::TEXTO_ARQUIVADA_NO_MEIO);
    } else if estado != "pendente" {
        return Err(Erro::validacao("Esta pendência não está mais pendente."));
    } else if tipo == "incompativel_esquema" && nao_volta(conn, &origem, de_antes, horas.unwrap_or(0.0))?.is_none() {
        return Err(Erro::validacao(
            "Incompatibilidade de versão não se arquiva: ela sai sozinha quando o caixa for atualizado.",
        ));
    } else if de_antes {
        fica_dizendo = Some(TEXTO_NAO_VOLTA_ARQUIVADA);
    }
    conn.execute(
        "UPDATE sync_pendencia SET estado = 'arquivada_manual', arquivada_por = ?2, arquivada_motivo = ?3, atualizado_em = ?4,
                origem = CASE WHEN origem = '' THEN COALESCE(?5, '') ELSE origem END,
                detalhe = COALESCE(?6, CASE WHEN estado = 'esperando' OR detalhe = ?7 THEN ?8 ELSE detalhe END)
          WHERE lado = 'recebida'
            AND (alteracao_id = ?1
                 OR (grupo_total > 0 AND estado IN ('pendente', 'esperando')
                     AND operacao_id = (SELECT operacao_id FROM sync_pendencia
                                         WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1 AND grupo_total > 0)))",
        params![
            alteracao_id,
            quem,
            motivo,
            tempo::agora(),
            de_quem,
            fica_dizendo,
            super::grupo::TEXTO_PENDENCIA_DE_ANTES,
            super::grupo::TEXTO_MUDANCA_GUARDADA
        ],
    )?;
    Ok(())
}

/// A mudança que ainda não pode ser arquivada, porque não parou: o resto está vindo.
pub const TEXTO_AINDA_CHEGA: &str = "Esta mudança ainda está chegando. Ela entra sozinha quando chegar toda.";
/// O mesmo, quando ela já chegou.
pub const TEXTO_JA_CHEGOU: &str =
    "Esta mudança já chegou inteira. Ela entra sozinha, assim que o balcão tiver uma folga.";

/// Geração deste banco: muda quando ele volta de um backup (veja
/// `depois_de_restaurar`). Fica só neste computador.
pub fn geracao(conn: &Connection) -> Resultado<String> {
    if let Some(g) = config::ler(conn, "sync_geracao")?.filter(|g| !g.is_empty()) {
        return Ok(g);
    }
    let g = tempo::novo_id();
    config::gravar(conn, "sync_geracao", &g)?;
    Ok(g)
}

/// O maior número de alteração deste banco.
pub(super) fn seq_maxima(conn: &Connection) -> Resultado<i64> {
    let sql = format!("SELECT COALESCE(MAX(seq), 0) FROM alteracao WHERE {PARA_ENVIAR}");
    Ok(conn.query_row(&sql, [], |l| l.get(0))?)
}

/// Depois de restaurar um backup neste caixa: a numeração das alterações
/// continua de onde estava (`seq_anterior`), este caixa recomeça do zero com
/// cada outro caixa (recebe de volta o que o backup não tinha) e o banco
/// ganha uma geração nova (os outros caixas também recomeçam com ele).
pub fn depois_de_restaurar(conn: &Connection, seq_anterior: i64) -> Resultado<()> {
    conn.execute("UPDATE sync_par SET cursor = 0, marca = NULL, geracao = NULL, completo_em = NULL", [])?;
    conn.execute("UPDATE sqlite_sequence SET seq = MAX(seq, ?1) WHERE name = 'alteracao'", [seq_anterior])?;
    conn.execute(
        "INSERT INTO sqlite_sequence (name, seq) SELECT 'alteracao', ?1
          WHERE NOT EXISTS (SELECT 1 FROM sqlite_sequence WHERE name = 'alteracao')",
        [seq_anterior],
    )?;
    config::gravar(conn, "sync_geracao", &tempo::novo_id())?;
    // Códigos das peças: geração nova (a faixa de antes não é mais usada).
    crate::faixas::depois_de_restaurar(conn)?;
    Ok(())
}

/// O gerente registra este banco como um caixa novo (é uma cópia, ou o
/// computador não pôde ser confirmado): identificador novo do caixa, geração
/// de códigos nova e troca de dados do zero com os outros caixas. As faixas
/// de antes (do caixa de onde veio a cópia) nunca são usadas por este caixa;
/// ele pede uma faixa nova ao distribuidor. Devolve o identificador novo.
pub fn registrar_caixa_novo(conn: &Connection, atual: Option<&str>, nome: Option<&str>) -> Resultado<String> {
    if crate::faixas::bloqueio(conn)?.is_none() {
        return Err(Erro::validacao("Este caixa não precisa ser registrado de novo."));
    }
    let Some(atual) = atual else {
        return Err(Erro::validacao(
            "Este computador não informa a própria identidade, então não dá para registrá-lo como caixa novo aqui.",
        ));
    };
    // Conferir o nome que será gravado antes de mudar a identidade e o prefixo.
    let nome = crate::texto::limpar(nome.unwrap_or_default());
    let nome = nome.as_str();
    let origem = crate::texto::limpar(&config::nome_caixa(conn)?);
    if nome.is_empty() || nome.to_lowercase() == origem.to_lowercase() {
        return Err(Erro::campo("nome", "Dê a este caixa um nome diferente do caixa de origem."));
    }
    config::validar_nome_caixa(nome)?;
    let velho = crate::faixas::dispositivo(conn)?;
    let novo = tempo::novo_id();
    // A troca de dados recomeça do zero com cada caixa (o banco continua
    // com tudo o que já tinha) e com um identificador de troca novo.
    let seq = seq_maxima(conn)?;
    config::gravar(conn, "dispositivo_id", &novo)?;
    config::gravar(conn, "caixa_nome", nome)?;
    depois_de_restaurar(conn, seq)?;
    crate::faixas::depois_de_registrar_caixa_novo(conn, &velho, atual)?;
    Ok(novo)
}
