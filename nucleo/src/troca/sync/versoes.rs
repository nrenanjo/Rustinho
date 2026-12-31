//! Versões, linhagem e descendência; anotar e fechar conflitos.
//!
//! Parte do `troca::sync` (passo 5.1: o texto veio do sync.rs sem mudança,
//! fora a visibilidade `pub(super)`, que tem o mesmo alcance de antes).

use super::*;

/// Uma versão de um registro no log de alterações.
#[derive(Debug, Clone)]
pub(super) struct Versao {
    pub(super) id: String,
    pub(super) dispositivo: String,
    pub(super) base: Option<String>,
    pub(super) dados: Option<String>,
    pub(super) ordem: i64,
    pub(super) historia: Option<String>,
    /// Preços e cancelamentos de contas de comissão. Veja [`precedencia`].
    pub(super) precedencia: i64,
}

impl Versao {
    /// Vale mais que `outra`? Maior precedência,
    /// empate, maior ordem; empate, maior id. Não depende da ordem de chegada:
    /// todos os caixas escolhem a mesma.
    pub(super) fn vale_mais_que(&self, outra: &Versao) -> bool {
        (self.precedencia, self.ordem, self.id.as_str()) > (outra.precedencia, outra.ordem, outra.id.as_str())
    }
}

/// 0.9.20 (projeto de peças e preços, §2): a conta, em SQL, da precedência de uma linha do preço da peça (`prefixo` =
/// `NEW`, `OLD` ou o nome da tabela na consulta). O preço mudado à mão vale mais do que o que a tabela calculou, e a
/// peça que voltou a acompanhar (geração maior) vale mais do que a proteção de antes.
/// Uma edição simultânea de vencimento não pode reativar a conta de uma
/// comissão desfeita. O vínculo com o fechamento identifica essas contas.
/// A ordem local volta ao passado ao restaurar uma cópia. A quantidade de
/// transferências da série fiscal continua valendo mesmo com essa ordem menor.
pub(super) fn precedencia(tabela: &str, prefixo: &str) -> Option<String> {
    match tabela {
        "config" => Some(format!(
            "CASE WHEN {prefixo}.chave GLOB '{PREFIXO_ESTACAO_FISCAL}*' AND json_valid({prefixo}.valor)
             THEN COALESCE(CAST(json_extract({prefixo}.valor,'$.transferencias') AS INTEGER),0) ELSE 0 END"
        )),
        "produto_preco" => Some(format!("{prefixo}.geracao * 2 + {prefixo}.protegido")),
        "conta_pagar" => Some(format!(
            "CASE WHEN {prefixo}.cancelado_em IS NOT NULL AND EXISTS
             (SELECT 1 FROM comissao_fechamento f WHERE f.conta_pagar_id={prefixo}.id)
             THEN 1 ELSE 0 END"
        )),
        _ => None,
    }
}

/// O `ORDER BY` em que a primeira é a versão que vale: a mesma conta do [`Versao::vale_mais_que`], usada na chegada, na
/// base de uma alteração nova, na consulta da que vale e na limpeza do registro. (Nas tabelas sem precedência, a de
/// sempre, que usa o índice da ordem.)
pub(super) fn ordem_das_versoes(tabela: &str, prefixo: &str) -> String {
    let resto = format!("{prefixo}ordem DESC, {prefixo}id DESC");
    match precedencia(tabela, "") {
        Some(_) => format!("{prefixo}precedencia DESC, {resto}"),
        None => resto,
    }
}

/// Colunas que mudam sozinhas (hora da última entrada, carimbo de
/// alteração, cadeado do backup) e não contam como conflito.
/// (`dispositivo` diz só quem mexeu por último; `busca` sai do nome.)
/// (`geracao`, do preço da peça, conta quantas vezes ela voltou a acompanhar as tabelas.)
pub(super) const SEM_CONFLITO: &[&str] = &[
    "atualizado_em",
    "ultimo_acesso",
    "backup_acesso",
    "dispositivo",
    "busca",
    "geracao",
    "senha_em",
    "nome_origem",
    "comissao_em",
];

/// Colunas que diferem entre duas versões (sem as que mudam sozinhas e sem
/// as que não viajam: derivadas e locais do `dados::esquema`, passo 5.2).
pub fn diferencas(a: Option<&str>, b: Option<&str>) -> Vec<String> {
    let ler = |t: Option<&str>| -> Option<serde_json::Map<String, Value>> {
        t.and_then(|t| serde_json::from_str::<Value>(t).ok()).and_then(|v| v.as_object().cloned())
    };
    match (ler(a), ler(b)) {
        (Some(x), Some(y)) => {
            let mut cols: Vec<String> = x
                .keys()
                .chain(y.keys())
                .filter(|k| {
                    !SEM_CONFLITO.contains(&k.as_str())
                        && !crate::dados::esquema::nome_que_nao_viaja(k)
                        && x.get(*k) != y.get(*k)
                })
                .cloned()
                .collect();
            cols.sort();
            cols.dedup();
            cols
        }
        // Um apagou e o outro mexeu (ou os dois apagaram).
        (None, None) => Vec::new(),
        _ => vec!["(apagado)".into()],
    }
}

/// Como uma versão está para outra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Relacao {
    /// Foi feita depois (a outra está no caminho de versões dela).
    Depois,
    /// Foi feita antes (está no caminho da outra).
    Antes,
    /// Com certeza nenhuma está no caminho da outra: feitas sem uma ver a
    /// outra.
    Concorrente,
    /// O caminho de versões está incompleto neste caixa (alteração de antes
    /// do protocolo 3, por exemplo): não dá para saber. Conta como conflito
    /// (R-08: nada decidido em silêncio).
    Incerta,
}

/// `x` foi feita em cima de `alvo` (direto ou depois de outras)?
/// `Some(true)`: sim; `Some(false)`: com certeza não; `None`: não dá para
/// saber (falta uma versão no caminho).
///
/// Primeiro olha a história que vem na própria alteração; senão segue as
/// bases no log (as versões compactadas continuam lá, sem dados). A ordem
/// para a busca cedo: uma versão anterior sempre tem ordem menor.
pub(super) fn descende(conn: &Connection, x: &Versao, alvo: &Versao) -> Resultado<Option<bool>> {
    if linhagem(x.base.as_deref(), x.historia.as_deref()).ids.contains(&alvo.id) {
        return Ok(Some(true));
    }
    // Ordem 0 = versão de antes do protocolo 3 (sem contador): não serve.
    let ordem_vale = |o: i64| o > 0 && alvo.ordem > 0;
    if ordem_vale(x.ordem) && x.ordem <= alvo.ordem {
        return Ok(Some(false));
    }
    let mut c = conn.prepare_cached("SELECT base, ordem FROM alteracao WHERE id = ?1")?;
    let mut atual = x.base.clone();
    let mut passos = 0u32;
    while let Some(id) = atual {
        if id == alvo.id {
            return Ok(Some(true));
        }
        let Some((base, ordem)) =
            c.query_row([&id], |l| Ok((l.get::<_, Option<String>>(0)?, l.get::<_, i64>(1)?))).optional()?
        else {
            return Ok(None);
        };
        if ordem_vale(ordem) && ordem <= alvo.ordem {
            return Ok(Some(false));
        }
        passos += 1;
        if passos > 1_000_000 {
            return Ok(None);
        }
        atual = base;
    }
    // Chegou ao começo do registro sem passar por `alvo`.
    Ok(Some(false))
}

pub(super) fn relacao(conn: &Connection, x: &Versao, y: &Versao) -> Resultado<Relacao> {
    let depois = descende(conn, x, y)?;
    if depois == Some(true) {
        return Ok(Relacao::Depois);
    }
    let antes = descende(conn, y, x)?;
    if antes == Some(true) {
        return Ok(Relacao::Antes);
    }
    Ok(if depois == Some(false) && antes == Some(false) { Relacao::Concorrente } else { Relacao::Incerta })
}

/// A versão que vale agora de um registro, neste caixa.
pub(super) fn versao_atual(conn: &Connection, tabela: &str, chave: &str) -> Resultado<Option<Versao>> {
    // O nome da tabela vai escrito (é um dos nossos): só assim o índice do preço serve.
    if !TABELAS.contains(&tabela) {
        return Ok(None);
    }
    let sql = format!(
        "SELECT id, dispositivo, base, dados, ordem, historia, precedencia FROM alteracao
          WHERE tabela = '{tabela}' AND chave = ?1 AND compactada = 0 ORDER BY {} LIMIT 1",
        ordem_das_versoes(tabela, "")
    );
    Ok(conn
        .prepare_cached(&sql)?
        .query_row(params![chave], |l| {
            Ok(Versao {
                id: l.get(0)?,
                dispositivo: l.get(1)?,
                base: l.get(2)?,
                dados: l.get(3)?,
                ordem: l.get(4)?,
                historia: l.get(5)?,
                precedencia: l.get(6)?,
            })
        })
        .optional()?)
}

/// Alguma versão deste registro que está no log foi feita em cima de
/// `id` (ele está na base ou na história dela)? Então `id` não se perdeu: o
/// caixa que a fez (ou outro) mexeu de novo depois.
pub(super) fn alguem_partiu_de(conn: &Connection, tabela: &str, chave: &str, id: &str) -> Resultado<bool> {
    let mut c = conn.prepare_cached(
        "SELECT base, historia FROM alteracao WHERE tabela = ?1 AND chave = ?2 AND id <> ?3
            AND (base = ?3 OR instr(historia, ?4) > 0)",
    )?;
    let l = c.query_map(params![tabela, chave, id, format!("\"{id}\"")], |l| {
        Ok((l.get::<_, Option<String>>(0)?, l.get::<_, Option<String>>(1)?))
    })?;
    for v in l {
        let (base, historia) = v?;
        if linhagem(base.as_deref(), historia.as_deref()).ids.iter().any(|i| i == id) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Anota o conflito (uma vez por versão que perdeu: reenvio não repete).
/// Só a última versão de cada caminho conta: se outra versão já foi feita
/// em cima da que perdeu, não é conflito (veja `alguem_partiu_de`).
/// Se o gerente já decidiu em outro caixa, já entra resolvido.
pub(super) fn anotar_conflito(
    conn: &Connection,
    tabela: &str,
    chave: &str,
    ficou: &Versao,
    perdeu: &Versao,
    certeza: Relacao,
) -> Resultado<()> {
    let ja: bool = conn
        .query_row("SELECT 1 FROM sync_conflito WHERE perdeu = ?1", [&perdeu.id], |_| Ok(true))
        .optional()?
        .unwrap_or(false);
    if ja || alguem_partiu_de(conn, tabela, chave, &perdeu.id)? {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo, dados_perdeu, dispositivo_ficou,
                                    base_perdeu, historia_perdeu, certeza)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'registro', ?7, ?8, ?9, ?10, ?11)",
        params![
            tabela,
            chave,
            ficou.id,
            perdeu.id,
            perdeu.dispositivo,
            tempo::agora(),
            perdeu.dados,
            ficou.dispositivo,
            perdeu.base,
            perdeu.historia,
            if certeza == Relacao::Incerta { "incerta" } else { "concorrente" }
        ],
    )?;
    // (O que já foi decidido em outro caixa é fechado uma vez só, no fim do lote: veja `limpar_conflitos`.)
    Ok(())
}

/// Fecha os conflitos que um gerente já decidiu (aqui ou em outro caixa) e
/// escreve no conflito o que cada gerente decidiu.
///
/// Dois gerentes podem decidir diferente sobre o mesmo conflito, com os
/// caixas sem rede. A regra (igual em todos os caixas, sem relógio): **vale
/// "usar a que perdeu"**. Essa escolha gravou uma alteração nova feita em
/// cima da versão que valia, e uma alteração feita depois sempre vale (pela
/// ordem). "Manter" não grava nada no registro, então não tem como valer
/// contra ela. A divergência fica registrada num evento "aplicada", com o
/// mesmo id em todos os caixas (feito a partir das decisões), e a tela diz
/// quem decidiu o quê e qual versão vale agora.
///
/// Dois avisos podem falar das mesmas operações (as mesmas duas devoluções foram feitas de novo e passam das vendidas): a
/// decisão diz de qual aviso ela é (`marca_do_aviso`) e só fecha esse. A de antes desta marca fecha todos, como sempre fez.
pub(super) fn fechar_decididos(conn: &Connection) -> Resultado<()> {
    #[allow(clippy::type_complexity)]
    let decisoes: Vec<(String, String, String, String, String, Option<String>, String, String)> = {
        let mut c = conn.prepare(
            "SELECT r.id, r.tabela, r.chave, r.perdeu, r.escolha, u.nome, r.quando,
                    CASE WHEN substr(r.ficou, 1, 6) = 'aviso:' THEN substr(r.ficou, 7) ELSE '' END AS aviso
               FROM sync_resolucao r LEFT JOIN usuario u ON u.id = r.usuario_id
              WHERE r.escolha IN ('usar', 'manter') ORDER BY r.tabela, r.chave, r.perdeu, aviso, r.id",
        )?;
        let l = c.query_map([], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?, l.get(7)?))
        })?;
        l.collect::<Result<_, _>>()?
    };
    // (tabela, chave, versão que perdeu, aviso) → decisões (id, escolha, quem, quando).
    type Decisao = (String, String, String, String);
    let mut grupos: Vec<([String; 4], Vec<Decisao>)> = Vec::new();
    for (id, tabela, chave, perdeu, escolha, nome, quando, aviso) in decisoes {
        let k = [tabela, chave, perdeu, aviso];
        let d = (id, escolha, nome.unwrap_or_else(|| "um gerente".into()), quando);
        match grupos.last_mut() {
            Some((g, lista)) if *g == k => lista.push(d),
            _ => grupos.push((k, vec![d])),
        }
    }
    for ([tabela, chave, perdeu, aviso], lista) in grupos {
        let usou = lista.iter().any(|d| d.1 == "usar");
        let manteve = lista.iter().any(|d| d.1 == "manter");
        let quem = |e: &str| lista.iter().filter(|d| d.1 == e).map(|d| d.2.clone()).collect::<Vec<_>>().join(", ");
        let texto = if usou && manteve {
            // Evento da divergência: mesmo id e mesmo conteúdo em todos os caixas.
            let ids: Vec<&str> = lista.iter().map(|d| d.0.as_str()).collect();
            let resumo: [u8; 32] =
                Sha256::digest(format!("{tabela}|{chave}|{perdeu}|{}", ids.join(",")).as_bytes()).into();
            let id_evento =
                format!("aplicada-{}", resumo.iter().take(16).map(|b| format!("{b:02x}")).collect::<String>());
            let quando = lista.iter().map(|d| d.3.as_str()).max().unwrap_or_default().to_string();
            conn.execute(
                "INSERT OR IGNORE INTO sync_resolucao (id, tabela, chave, ficou, perdeu, escolha, usuario_id, quando, decisoes)
                 VALUES (?1, ?2, ?3, '', ?4, 'aplicada', NULL, ?5, ?6)",
                params![id_evento, tabela, chave, perdeu, quando, serde_json::to_string(&ids)?],
            )?;
            format!(
                "decisões diferentes: {} manteve, {} usou a que tinha perdido. Valeu a de usar a que tinha perdido \
                 (ela gravou uma alteração nova); a decisão de manter ficou registrada",
                quem("manter"),
                quem("usar")
            )
        } else if usou {
            format!("voltou a versão que tinha perdido ({})", quem("usar"))
        } else {
            format!("ficou como está ({})", quem("manter"))
        };
        let primeiro = conn
            .query_row("SELECT usuario_id FROM sync_resolucao WHERE id = ?1", [&lista[0].0], |l| {
                l.get::<_, Option<String>>(0)
            })
            .optional()?
            .flatten();
        // Um caixa que só recebeu a decisão pronta também precisa da linha
        // local para consultar e desfazer. Nunca reabra a disputa.
        if usou && aviso.is_empty() && PODE_USAR.contains(&tabela.as_str()) {
            conn.execute(
                "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo,dados_perdeu,resolvido_em,resolvido_por,resolucao)
                 SELECT r.tabela,r.chave,r.ficou,r.perdeu,'',r.quando,'registro',json_extract(r.decisoes,'$.depois'),r.quando,r.usuario_id,?4
                   FROM sync_resolucao r WHERE r.tabela=?1 AND r.chave=?2 AND r.perdeu=?3 AND r.escolha='usar'
                    AND json_valid(r.decisoes) AND json_type(r.decisoes,'$.depois')='text'
                    AND NOT EXISTS(SELECT 1 FROM sync_conflito c WHERE c.tabela=r.tabela AND c.chave=r.chave AND c.perdeu=r.perdeu)
                  ORDER BY r.quando DESC,r.id DESC LIMIT 1",params![tabela,chave,perdeu,texto])?;
        }
        conn.execute(
            "UPDATE sync_conflito SET resolvido_em = COALESCE(resolvido_em, ?4), resolvido_por = COALESCE(resolvido_por, ?5),
                    resolucao = ?6
              WHERE tabela = ?1 AND chave = ?2 AND perdeu = ?3 AND (resolucao IS NULL OR resolucao <> ?6)
                AND (?7 = '' OR tipo = ?7)",
            params![tabela, chave, perdeu, tempo::agora(), primeiro, texto, aviso],
        )?;
    }
    Ok(())
}

/// Conflitos abertos que deixaram de ser conflito (o resultado é o mesmo
/// em qualquer ordem de chegada):
/// - a versão que vale (ou outra que perdeu) foi feita em cima da que
///   perdeu: ela não se perdeu, alguém a viu e mexeu depois;
/// - no fim, a versão que vale ficou igual à que perdeu.
///
/// Esses saem da lista; os decididos pelo gerente ficam como resolvidos.
pub(super) fn limpar_conflitos(conn: &Connection) -> Resultado<()> {
    fechar_decididos(conn)?;
    #[allow(clippy::type_complexity)]
    let abertos: Vec<(i64, String, String, String, Option<String>, Option<String>, Option<String>)> = {
        let mut c = conn.prepare(
            "SELECT id, tabela, chave, perdeu, dados_perdeu, base_perdeu, historia_perdeu FROM sync_conflito
              WHERE tipo = 'registro' AND resolvido_em IS NULL",
        )?;
        let l =
            c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?)))?;
        l.collect::<Result<_, _>>()?
    };
    // Por registro: uma tabela de preço aplicada em dois caixas pode deixar uma diferença em cada peça.
    let mut do_registro: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
    for (i, o) in abertos.iter().enumerate() {
        do_registro.entry((&o.1, &o.2)).or_default().push(i);
    }
    for (id, tabela, chave, perdeu, dados, _, _) in &abertos {
        let Some(atual) = versao_atual(conn, tabela, chave)? else { continue };
        let partiu =
            |base: Option<&str>, historia: Option<&str>| linhagem(base, historia).ids.iter().any(|i| i == perdeu);
        // Outra que perdeu foi feita em cima desta (vale mesmo se o log já
        // não tem mais a versão: a história fica no conflito).
        let outra_partiu = do_registro[&(tabela.as_str(), chave.as_str())]
            .iter()
            .map(|&i| &abertos[i])
            .any(|o| o.0 != *id && partiu(o.5.as_deref(), o.6.as_deref()));
        let sem_diferenca = atual.id != *perdeu && diferencas(atual.dados.as_deref(), dados.as_deref()).is_empty();
        if outra_partiu || sem_diferenca || alguem_partiu_de(conn, tabela, chave, perdeu)? {
            conn.execute("DELETE FROM sync_conflito WHERE id = ?1", [id])?;
        }
    }
    // Preserva também as decisões com retratos para consulta e reversão.
    conn.execute(
        "DELETE FROM sync_conflito WHERE resolvido_em IS NOT NULL
            AND id <= (SELECT MAX(id) - 5000 FROM sync_conflito)
            AND NOT EXISTS (SELECT 1 FROM repasse_simples_em_disputa p
                 JOIN deposito_a_conferir d ON d.cheque_id=p.cheque_id
                 WHERE tabela='cheque' AND p.perdeu=json_extract(sync_conflito.dados_perdeu,'$.uso_repasse'))
            AND NOT (tabela='cheque' AND EXISTS (SELECT 1 FROM repasse_sem_cheque r
                 WHERE r.repasse_id=json_extract(sync_conflito.dados_perdeu,'$.repasse_id')))
            AND NOT EXISTS (SELECT 1 FROM sync_resolucao r WHERE r.tabela=sync_conflito.tabela
                AND r.chave=sync_conflito.chave AND r.perdeu=sync_conflito.perdeu
                AND r.escolha='usar' AND r.decisoes IS NOT NULL)",
        [],
    )?;
    Ok(())
}
