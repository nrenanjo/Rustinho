//! Parcelas do crediário e situação do cliente. Este módulo grava `conta_receber`.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use time::Duration;

use crate::erro::{Erro, Resultado};
use crate::tempo::{ler_iso, mais_meses, parcelar};
use crate::{auditoria, fiscal, numeros, tempo, texto};

pub(crate) fn ligar_devolucao(conn: &Connection, conta: &str, id: &str) -> Resultado<()> {
    conn.execute("UPDATE conta_receber SET devolucao_id=?1 WHERE id=?2", params![id, conta])?;
    Ok(())
}

pub(crate) fn desfazer_diferenca(
    conn: &Connection,
    conta: &str,
    usuario_id: &str,
    motivo: &str,
    agora: &str,
) -> Resultado<()> {
    crate::sync::exigir_filhos_prontos(conn, "recebimento_parcela", "conta_id", conta)?;
    if conn.execute(
        "UPDATE conta_receber SET cancelado_em=?2, cancelado_por=?3, motivo_cancelamento=?4
        WHERE id=?1 AND cancelado_em IS NULL AND NOT EXISTS (
            SELECT 1 FROM recebimento_parcela p JOIN recebimento r ON r.id=p.recebimento_id
             WHERE p.conta_id=?1 AND r.estornado_em IS NULL)",
        params![conta, agora, usuario_id, motivo],
    )? != 1
    {
        return Err(Erro::validacao("A dívida da diferença já mudou. Confira os recebimentos antes de desfazer."));
    }
    Ok(())
}

/// Máximo de parcelas numa venda ou lançamento.
pub const MAX_PARCELAS: i64 = 24;

// ---------------------------------------------------------------------------
// Parcelas de uma venda.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParcelaPrevia {
    pub numero: i64,
    pub vencimento: String,
    pub valor: String,
    #[serde(skip)]
    pub v_vencimento: String,
    #[serde(skip)]
    pub v_valor: i64,
}

/// Divide o valor em parcelas mensais. O 1º vencimento: o digitado; senão o
/// dia do convênio do cliente; senão daqui a 30 dias.
pub fn previa(
    conn: &Connection,
    cliente_id: &str,
    valor: i64,
    parcelas: i64,
    primeiro: &str,
) -> Resultado<Vec<ParcelaPrevia>> {
    let n = if parcelas <= 0 { 1 } else { parcelas };
    if n > MAX_PARCELAS {
        return Err(Erro::campo("parcelas", format!("Use no máximo {MAX_PARCELAS} parcelas.")));
    }
    if valor <= 0 {
        return Ok(vec![]);
    }
    if valor < n {
        return Err(Erro::campo(
            "parcelas",
            "Diminua o número de parcelas. Cada uma precisa ter pelo menos um centavo.",
        ));
    }
    let hoje = ler_iso(&fiscal::hoje(conn)?)?;
    let dia_convenio: Option<i64> = if cliente_id.is_empty() {
        None
    } else {
        conn.query_row("SELECT dia_vencimento FROM pessoa WHERE id = ?1", [cliente_id], |l| l.get(0))
            .optional()?
            .flatten()
    };
    let digitado = fiscal::ler_data(primeiro).map_err(|m| Erro::campo("primeiroVencimento", m))?;
    let (inicio, dia) = match (digitado, dia_convenio) {
        (Some(d), _) => {
            let d = ler_iso(&d)?;
            if d < hoje {
                return Err(Erro::campo("primeiroVencimento", "O primeiro vencimento já passou."));
            }
            (d, d.day())
        }
        (None, Some(dia)) => {
            let dia = dia.clamp(1, 31) as u8;
            let este_mes = mais_meses(hoje, 0, dia);
            (if este_mes > hoje { este_mes } else { mais_meses(hoje, 1, dia) }, dia)
        }
        (None, None) => {
            let d = hoje + Duration::days(30);
            (d, d.day())
        }
    };
    Ok(parcelar(inicio, dia, valor, n)
        .into_iter()
        .enumerate()
        .map(|(i, (venc, v))| {
            let i = i as i64;
            ParcelaPrevia {
                numero: i + 1,
                vencimento: fiscal::data_br(&venc),
                valor: numeros::escrever_dinheiro(v),
                v_vencimento: venc,
                v_valor: v,
            }
        })
        .collect())
}

pub(super) fn conferir_vencimentos(antes: Option<&[String]>, parcelas: &[ParcelaPrevia]) -> Resultado<()> {
    if antes.is_some_and(|datas| datas.iter().ne(parcelas.iter().map(|p| &p.vencimento))) {
        return Err(Erro::campo("vencimentosConferidos", "Os vencimentos mudaram. Confira as parcelas."));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn gravar_parcelas(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    cliente_id: &str,
    venda_id: Option<&str>,
    descricao: &str,
    lista: &[ParcelaPrevia],
    id_fixo: Option<&str>,
) -> Resultado<Vec<String>> {
    let agora = tempo::agora();
    let mut ids = Vec::new();
    for p in lista {
        // M1 da revisão R6: com id fixo (pelo conteúdo), dois caixas sem rede gravam a mesma parcela: a troca de dados
        // fica com uma só (e mostra a diferença), em vez de duas dívidas.
        let id = match id_fixo {
            Some(f) => format!("{f}:{}", p.numero),
            None => tempo::novo_id(),
        };
        conn.execute(
            "INSERT INTO conta_receber (id, cliente_id, venda_id, parcela, parcelas, descricao, valor, vencimento,
                                        criado_em, criado_por, dispositivo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                id,
                cliente_id,
                venda_id,
                p.numero,
                lista.len() as i64,
                descricao,
                p.v_valor,
                p.v_vencimento,
                agora,
                usuario_id,
                dispositivo
            ],
        )?;
        ids.push(id);
    }
    Ok(ids)
}

pub(super) fn venda_com_recebimento(conn: &Connection, venda_id: &str) -> Resultado<bool> {
    // R2 liga o pagamento só de encargos à parcela com abatimento zero.
    let recebido: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM conta_receber c
           JOIN recebimento_parcela p ON p.conta_id = c.id
           JOIN recebimento r ON r.id = p.recebimento_id
          WHERE c.venda_id = ?1 AND c.cancelado_em IS NULL AND r.estornado_em IS NULL)",
        [venda_id],
        |l| l.get(0),
    )?;
    Ok(recebido)
}

/// Cancela as parcelas de uma venda que está sendo cancelada. Não deixa se
/// alguma já foi paga (estorne o recebimento antes).
pub fn cancelar_da_venda(conn: &Connection, usuario_id: &str, venda_id: &str, motivo: &str) -> Resultado<()> {
    if venda_com_recebimento(conn, venda_id)? {
        return Err(Erro::validacao(
            "Esta venda tem parcelas ou encargos já pagos. Estorne os recebimentos em Receber antes de cancelar.",
        ));
    }
    conn.execute(
        "UPDATE conta_receber SET cancelado_em = ?2, cancelado_por = ?3, motivo_cancelamento = ?4
          WHERE venda_id = ?1 AND cancelado_em IS NULL",
        params![venda_id, tempo::agora(), usuario_id, motivo],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Situação do cliente (limite, em aberto, vencido).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Situacao {
    pub limite: String,
    pub em_aberto: String,
    pub vencido: String,
    /// Quanto ainda pode comprar no crediário (vazio = sem limite).
    pub disponivel: String,
    pub vencido_desde: String,
    pub dia_vencimento: String,
    #[serde(skip)]
    pub v_limite: Option<i64>,
    #[serde(skip)]
    pub v_em_aberto: i64,
    #[serde(skip)]
    pub v_vencido: i64,
}

pub fn situacao(conn: &Connection, cliente_id: &str) -> Resultado<Situacao> {
    let hoje = fiscal::hoje(conn)?;
    let (limite, dia): (Option<i64>, Option<i64>) = conn
        .query_row("SELECT limite_credito, dia_vencimento FROM pessoa WHERE id = ?1", [cliente_id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Cliente".into()))?;
    let (aberto, vencido, desde): (i64, i64, Option<String>) = conn.query_row(
        "SELECT COALESCE(SUM(valor - pago), 0),
                COALESCE(SUM(CASE WHEN vencimento < ?2 THEN valor - pago ELSE 0 END), 0),
                MIN(CASE WHEN vencimento < ?2 THEN vencimento END)
           FROM conta_receber_saldo WHERE cliente_id = ?1 AND cancelado_em IS NULL AND valor > pago",
        params![cliente_id, hoje],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
    )?;
    Ok(Situacao {
        limite: limite.map(numeros::escrever_dinheiro).unwrap_or_default(),
        em_aberto: numeros::escrever_dinheiro(aberto),
        vencido: numeros::escrever_dinheiro(vencido),
        disponivel: limite.map(|l| numeros::escrever_dinheiro((l - aberto).max(0))).unwrap_or_default(),
        vencido_desde: desde.map(|d| fiscal::data_br(&d)).unwrap_or_default(),
        dia_vencimento: dia.map(|d| d.to_string()).unwrap_or_default(),
        v_limite: limite,
        v_em_aberto: aberto,
        v_vencido: vencido,
    })
}

/// Avisos ao vender no crediário.
pub fn avisos_venda(conn: &Connection, cliente_id: &str, valor: i64) -> Resultado<Vec<String>> {
    Ok(conferir_venda(conn, cliente_id, valor)?.0)
}

pub(super) fn conferir_venda(
    conn: &Connection,
    cliente_id: &str,
    valor: i64,
) -> Resultado<(Vec<String>, bool, Situacao)> {
    let s = situacao(conn, cliente_id)?;
    let mut avisos = Vec::new();
    if s.v_vencido > 0 {
        avisos.push(format!("Tem R$ {} vencido desde {}.", s.vencido, s.vencido_desde));
    }
    let excede = match s.v_limite {
        Some(limite) => numeros::soma([s.v_em_aberto, valor])? > limite,
        None => false,
    };
    if excede {
        avisos.push(format!(
            "Passa do limite de crédito (limite R$ {}, já deve R$ {}). Precisa da autorização de um gerente.",
            s.limite, s.em_aberto
        ));
    }
    Ok((avisos, excede, s))
}

// ---------------------------------------------------------------------------
// Lançamento à mão (dívida antiga, caderninho) e cancelamento.
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LancamentoEntrada {
    pub cliente_id: String,
    pub descricao: String,
    pub valor: String,
    pub parcelas: i64,
    pub primeiro_vencimento: String,
}

pub fn lancar(conn: &Connection, dispositivo: &str, usuario_id: &str, e: &LancamentoEntrada) -> Resultado<Vec<String>> {
    lancar_com_id(conn, dispositivo, usuario_id, e, None)
}

/// [`lancar`] com o id das parcelas fixo (`<id_fixo>:<número>`): a mesma dívida lançada em dois caixas sem rede é a
/// mesma linha (M1 da revisão R6: o acerto do vale-troca usado além do valor).
pub fn lancar_com_id(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    e: &LancamentoEntrada,
    id_fixo: Option<&str>,
) -> Resultado<Vec<String>> {
    lancar_conferido(conn, dispositivo, usuario_id, e, id_fixo, None)
}

pub(super) fn lancar_conferido(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    e: &LancamentoEntrada,
    id_fixo: Option<&str>,
    vencimentos: Option<&[String]>,
) -> Resultado<Vec<String>> {
    situacao(conn, &e.cliente_id)?;
    let descricao = texto::limpar(&e.descricao);
    if descricao.is_empty() {
        return Err(Erro::campo("descricao", "Diga do que é a dívida (ex.: caderno de setembro)."));
    }
    if texto::tamanho(&descricao) > 80 {
        return Err(Erro::campo("descricao", "Use no máximo 80 letras."));
    }
    let valor = numeros::ler_dinheiro(&e.valor)
        .map_err(|m| Erro::campo("valor", m))?
        .filter(|v| *v > 0)
        .ok_or_else(|| Erro::campo("valor", "Digite o valor."))?;
    let lista = previa(conn, &e.cliente_id, valor, e.parcelas, &e.primeiro_vencimento)?;
    conferir_vencimentos(vencimentos, &lista)?;
    let ids = gravar_parcelas(conn, dispositivo, usuario_id, &e.cliente_id, None, &descricao, &lista, id_fixo)?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "receber.lancar",
        "pessoa",
        &e.cliente_id,
        &[format!("{descricao}: R$ {} em {} parcela(s)", numeros::escrever_dinheiro(valor), lista.len())],
    )?;
    Ok(ids)
}

/// Cancela uma parcela lançada à mão (as de venda saem cancelando a venda).
pub fn cancelar_conta(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, motivo: &str) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "conta_receber", id)?;
    let (cliente_id, venda_id, pago, cancelada, descricao): (String, Option<String>, i64, Option<String>, String) =
        conn.query_row(
            "SELECT cliente_id, venda_id, pago, cancelado_em, descricao FROM conta_receber_saldo WHERE id = ?1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Parcela".into()))?;
    if cancelada.is_some() {
        return Err(Erro::validacao("Esta parcela já foi cancelada."));
    }
    if venda_id.is_some() {
        return Err(Erro::validacao("Parcela de venda: para tirar, cancele a venda."));
    }
    let diferenca: bool =
        conn.query_row("SELECT devolucao_id IS NOT NULL FROM conta_receber WHERE id = ?1", [id], |r| r.get(0))?;
    if diferenca {
        return Err(Erro::validacao("Esta parcela é a diferença de um cheque. Desfaça a devolução das peças."));
    }
    // Um recebimento só de juros ou multa mantém o vínculo, com abatimento zero.
    let recebimento_vigente: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM recebimento_parcela p JOIN recebimento r ON r.id=p.recebimento_id
                        WHERE p.conta_id=?1 AND r.estornado_em IS NULL)",
        [id],
        |r| r.get(0),
    )?;
    if pago > 0 || recebimento_vigente {
        return Err(Erro::validacao("Esta parcela já tem pagamento. Estorne o recebimento antes."));
    }
    let motivo = texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga o motivo."));
    }
    conn.execute(
        "UPDATE conta_receber SET cancelado_em = ?2, cancelado_por = ?3, motivo_cancelamento = ?4 WHERE id = ?1",
        params![id, tempo::agora(), usuario_id, motivo],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "receber.cancelar",
        "pessoa",
        &cliente_id,
        &[format!("{descricao} · {motivo}")],
    )?;
    Ok(())
}
