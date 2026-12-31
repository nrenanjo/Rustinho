//! 016 T102. O maior instante observado e a pausa são locais a cada caixa.
//! Só os fatos de uso e a auditoria viajam. Ler o aviso não grava nada.
use super::{hoje, DIA_MS};
use crate::{
    auditoria, config,
    erro::{Erro, Resultado},
    tempo,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, Weak};

pub(crate) const CHAVE: &str = "contas_relogio_local";

#[derive(Clone, Serialize, Deserialize)]
struct Leitura {
    ms: i64,
    local: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Recuo {
    id: String,
    observado: Leitura,
}

// Entre a consulta estrita e a próxima gravação a troca pode usar outra
// conexão do mesmo arquivo. O serviço mantém a observação viva até o commit.
// Nunca se mantém a trava durante uma consulta ao banco.
pub(crate) type Observacao = Arc<Recuo>;
static LEITURAS: Mutex<BTreeMap<std::path::PathBuf, Weak<Recuo>>> = Mutex::new(BTreeMap::new());

fn compartilhar(conn: &Connection, recuo: &Observacao) -> Resultado<()> {
    let Some(banco) = crate::protecao::arquivo_da_conexao(conn)? else { return Ok(()) };
    let mut leituras = LEITURAS.lock().unwrap_or_else(|e| e.into_inner());
    leituras.retain(|_, l| l.strong_count() > 0);
    leituras.insert(banco.into_owned(), Arc::downgrade(recuo));
    Ok(())
}

fn conferida(conn: &Connection, recuo: &Recuo) -> Resultado<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM auditoria WHERE acao='relogio.confirmar' AND entidade_id=?1)",
        [&recuo.id],
        |r| r.get(0),
    )?)
}

fn pendente(conn: &Connection) -> Resultado<Option<Observacao>> {
    let Some(banco) = crate::protecao::arquivo_da_conexao(conn)? else { return Ok(None) };
    let leitura = LEITURAS.lock().unwrap_or_else(|e| e.into_inner()).get(banco.as_ref()).and_then(Weak::upgrade);
    if let Some(l) = &leitura {
        if conferida(conn, l)? {
            return Ok(None);
        }
    }
    Ok(leitura)
}

#[derive(Serialize, Deserialize)]
struct Estado {
    maior: Leitura,
    pausa: Option<Recuo>,
    // Uma cópia anterior à saída pode não trazer nenhum registro dela.
    // Último uso conhecido na confirmação para cada conta que já estava fora.
    fora: BTreeMap<String, (String, String)>,
    // O aviso de hoje ou de amanhã pode já existir quando o gerente acerta a hora.
    avisos_anteriores: BTreeSet<(String, String, String)>,
}

#[cfg(test)]
thread_local! {
    pub(crate) static AJUSTE_MS: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
    pub(crate) static PROXIMA_LEITURA_MS: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}

fn ler_agora(conn: &Connection) -> Resultado<Leitura> {
    #[cfg(test)]
    if let Some(dia) = super::HOJE_DE_TESTE.with(|h| h.borrow().clone()) {
        let ms = tempo::ler_iso(&dia)?.with_hms(14, 23, 0).unwrap().assume_utc().unix_timestamp() * 1000
            + PROXIMA_LEITURA_MS.with(|d| d.take()).unwrap_or_else(|| AJUSTE_MS.with(|d| d.get()));
        return Ok(Leitura { ms, local: format!("{dia} 14:23") });
    }
    // Uma consulta para o instante UTC e o minuto que o gerente vê na tela.
    Ok(conn.query_row(
        "SELECT CAST(strftime('%s','now') AS INTEGER)*1000 +
        CAST(substr(strftime('%f','now'),4,3) AS INTEGER), strftime('%Y-%m-%d %H:%M','now','localtime')",
        [],
        |r| Ok(Leitura { ms: r.get(0)?, local: r.get(1)? }),
    )?)
}

fn ler(conn: &Connection) -> Resultado<Option<Estado>> {
    config::ler(conn, CHAVE)?.map(|s| Ok(serde_json::from_str(&s)?)).transpose()
}

fn guardar(conn: &Connection, estado: &Estado) -> Resultado<()> {
    config::gravar(conn, CHAVE, &serde_json::to_string(estado)?)
}

fn estado_atual(conn: &Connection, agora: &Leitura) -> Resultado<Estado> {
    estado_com_observacao(conn, agora, None)
}

fn estado_com_observacao(conn: &Connection, agora: &Leitura, observada: Option<&Recuo>) -> Resultado<Estado> {
    let mut estado = ler(conn)?.unwrap_or_else(|| Estado {
        maior: agora.clone(),
        pausa: None,
        fora: BTreeMap::new(),
        avisos_anteriores: BTreeSet::new(),
    });
    if estado.pausa.is_some() {
        return Ok(estado);
    }
    let outra = pendente(conn)?;
    let anterior = observada.or(outra.as_deref());
    if anterior.is_some() || estado.maior.ms.saturating_sub(agora.ms) > DIA_MS {
        // Uma conta que já voltou por uso novo não pode sair no recuo seguinte.
        let mut atuais = conn.prepare("SELECT id FROM usuario WHERE ativo=1 OR gerente=1")?;
        for id in atuais.query_map([], |r| r.get::<_, String>(0))? {
            estado.fora.remove(&id?);
        }
        // A ficha manualmente desativada continua obedecendo à decisão sobre a ficha.
        let mut st = conn.prepare(
            "SELECT u.id FROM usuario u WHERE u.ativo=0 AND u.gerente=0
               AND EXISTS (SELECT 1 FROM conta_uso c WHERE c.usuario_id=u.id AND c.tipo='saida')
               AND COALESCE((SELECT CASE WHEN json_valid(a.dados) THEN json_extract(a.dados,'$.ativo') END
                 FROM alteracao a WHERE a.tabela='usuario' AND a.chave=json_array(u.id) AND a.compactada=0
                 ORDER BY a.ordem DESC,a.id DESC LIMIT 1),1)=1",
        )?;
        let ids = st.query_map([], |r| r.get::<_, String>(0))?;
        for id in ids {
            estado.fora.entry(id?).or_default();
        }
        estado.pausa =
            Some(anterior.cloned().unwrap_or_else(|| Recuo { id: tempo::novo_id(), observado: agora.clone() }));
    }
    if estado.pausa.is_none() && agora.ms > estado.maior.ms {
        estado.maior = agora.clone();
    }
    Ok(estado)
}

pub(crate) fn preparar_restauracao(conn: &Connection, locais: &mut Vec<(String, String)>) -> Resultado<()> {
    // O banco de origem permanece intacto, inclusive se a restauração for recusada.
    if !locais.iter().any(|(k, _)| k == CHAVE) {
        return Ok(());
    }
    let estado = estado_atual(conn, &ler_agora(conn)?)?;
    if let Some((_, valor)) = locais.iter_mut().find(|(k, _)| k == CHAVE) {
        *valor = serde_json::to_string(&estado)?;
    }
    Ok(())
}

pub(crate) fn anotar(conn: &Connection) -> Resultado<bool> {
    registrar(conn, estado_atual(conn, &ler_agora(conn)?)?)
}

pub(crate) fn guardar_observacao(conn: &Connection, recuo: &Recuo) -> Resultado<()> {
    if !conferida(conn, recuo)? {
        registrar(conn, estado_com_observacao(conn, &recuo.observado, Some(recuo))?)?;
    }
    Ok(())
}

fn registrar(conn: &Connection, estado: Estado) -> Resultado<bool> {
    let texto = serde_json::to_string(&estado)?;
    if config::ler(conn, CHAVE)?.as_deref() != Some(&texto) {
        config::gravar(conn, CHAVE, &texto)?;
    }
    let Some(p) = estado.pausa else { return Ok(false) };
    let registrado: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM auditoria WHERE acao='relogio.recuo' AND entidade_id=?1)",
        [&p.id],
        |r| r.get(0),
    )?;
    if !registrado {
        let detalhe = format!(
            "O relógio voltou de {} ({} ms) para {} ({} ms). A contagem de dias sem uso foi pausada.",
            estado.maior.local, estado.maior.ms, p.observado.local, p.observado.ms
        );
        let disp = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
        auditoria::registrar(conn, &disp, None, "relogio.recuo", "relogio", &p.id, &[detalhe])?;
    }
    Ok(true)
}

pub(crate) fn proteger_recuo(conn: &Connection) -> Resultado<()> {
    let estado = estado_atual(conn, &ler_agora(conn)?)?;
    if estado.pausa.is_some() {
        registrar(conn, estado)?;
    }
    Ok(())
}

pub(crate) fn em_pausa(conn: &Connection) -> Resultado<bool> {
    let Some(e) = ler(conn)? else { return Ok(false) };
    Ok(e.pausa.is_some() || pendente(conn)?.is_some() || e.maior.ms.saturating_sub(ler_agora(conn)?.ms) > DIA_MS)
}

// Uma decisão de manter é independente do uso, inclusive no mesmo dia.
fn ultimos_fatos(conn: &Connection, id: &str) -> Resultado<(String, String)> {
    Ok(conn.query_row(
        "SELECT COALESCE(MAX(dia) FILTER (WHERE tipo='uso'),''),
                COALESCE(MAX(dia) FILTER (WHERE tipo='manter'),'')
         FROM conta_uso WHERE usuario_id=?1 AND tipo IN ('uso','manter')",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

pub(super) fn avisos_anteriores(conn: &Connection) -> Resultado<BTreeSet<(String, String, String)>> {
    Ok(ler(conn)?.map(|e| e.avisos_anteriores).unwrap_or_default())
}

pub(super) fn situacao(conn: &Connection) -> Resultado<(bool, BTreeMap<String, bool>)> {
    let e = estado_atual(conn, &ler_agora(conn)?)?;
    let pausa = e.pausa.is_some();
    let mut retidas = BTreeMap::new();
    for (id, conhecido) in e.fora {
        // Nem o tempo sozinho nem um uso que já conhecíamos na confirmação concedem acesso.
        // Uma notícia posterior à conferência volta a participar da apuração comum.
        let retida = pausa || {
            let (uso, manter) = ultimos_fatos(conn, &id)?;
            uso <= conhecido.0 && manter <= conhecido.1
        };
        retidas.insert(id, retida);
    }
    Ok((pausa, retidas))
}

pub(crate) fn manter(conn: &Connection, id: &str) -> Resultado<bool> {
    let Some(mut e) = ler(conn)? else { return Ok(false) };
    if e.fora.remove(id).is_none() {
        return Ok(false);
    }
    guardar(conn, &e)?;
    Ok(true)
}

pub(crate) fn aviso(conn: &Connection, recuo: &mut Option<Observacao>) -> Resultado<Option<(String, String)>> {
    let Some(e) = ler(conn)? else { return Ok(None) };
    let agora = ler_agora(conn)?;
    if let Some(p) = e.pausa {
        return Ok(Some((format!("{}/{}", p.id, agora.local), agora.local)));
    }
    if let Some(anterior) = pendente(conn)? {
        *recuo = Some(anterior);
        return Ok(Some((String::new(), agora.local)));
    }
    if e.maior.ms.saturating_sub(agora.ms) > DIA_MS {
        // A leitura estrita não grava. O serviço leva a própria observação
        // até a transação seguinte sem depender de uma nova consulta à hora.
        let leitura = Arc::new(Recuo { id: tempo::novo_id(), observado: agora.clone() });
        compartilhar(conn, &leitura)?;
        *recuo = Some(leitura);
        return Ok(Some((String::new(), agora.local)));
    }
    Ok(None)
}

pub(crate) fn confirmar(conn: &Connection, disp: &str, gerente: &str, alvo: &str) -> Resultado<()> {
    let mudou = || Erro::validacao("Confira novamente a data e a hora no aviso.");
    let agora = ler_agora(conn)?;
    let mut e = ler(conn)?.ok_or_else(mudou)?;
    let p = e.pausa.take().ok_or_else(mudou)?;
    if alvo != format!("{}/{}", p.id, agora.local) {
        return Err(mudou());
    }
    let futuro: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM conta_uso WHERE dia>date(?1,'+1 day'))", [hoje(conn)?], |r| {
            r.get(0)
        })?;
    if e.maior.ms.saturating_sub(agora.ms) > DIA_MS || futuro {
        return Err(Erro::validacao("A data ainda está atrasada. Confira o relógio e os registros de uso dos caixas."));
    }
    if agora.ms > e.maior.ms {
        e.maior = agora.clone();
    }
    // Os avisos anteriores ao acerto continuam no histórico, mas não servem de
    // carência neste computador. Um aviso que veio de outro caixa fica intacto lá.
    let dia = hoje(conn)?;
    config::gravar(conn, "contas_avisos_desde", &dia)?;
    let mut st = conn.prepare("SELECT usuario_id, dia, conhecido FROM conta_uso WHERE tipo='aviso' AND dia>=?1")?;
    e.avisos_anteriores = st.query_map([dia], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    for (id, conhecido) in &mut e.fora {
        *conhecido = ultimos_fatos(conn, id)?;
    }
    // Confirmar a hora não recompõe fichas nem libera contas.
    guardar(conn, &e)?;
    let detalhe=format!("Data e hora conferidas em {}. Troca em dia e sem registros adiantados. A contagem pode continuar. Nenhum acesso foi concedido.",agora.local);
    auditoria::registrar(conn, disp, Some(gerente), "relogio.confirmar", "relogio", &p.id, &[detalhe])
}
