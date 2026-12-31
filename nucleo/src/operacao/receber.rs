//! Recebimentos, juros por atraso e consultas das contas a receber.
//!
//! Uma venda no crediário vira parcelas (`conta_receber`). Quando o cliente
//! paga, o caixa lança um recebimento, que abate uma ou mais parcelas (da
//! mais antiga para a mais nova). O que já foi pago nunca é gravado na
//! parcela: sai da soma dos recebimentos não estornados. Assim dois caixas
//! podem receber ao mesmo tempo sem um apagar o do outro.
//!
//! Atraso: multa (uma vez) e juros por mês, configuráveis; sugeridos na tela
//! e sempre editáveis por quem recebe.

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use time::Duration;

use crate::erro::{Erro, Resultado};
use crate::tempo::{dias_entre, iso, ler_iso};
use crate::{auditoria, caixa, config, fiscal, numeros, pessoas, tempo, texto};

/// Operações sobre as parcelas do crediário, disponíveis também pelo caminho de Receber.
pub use crate::crediario::{
    avisos_venda, cancelar_conta, cancelar_da_venda, lancar, lancar_com_id, previa, situacao, LancamentoEntrada,
    ParcelaPrevia, Situacao, MAX_PARCELAS,
};

// ---------------------------------------------------------------------------
// Juros por atraso.
// ---------------------------------------------------------------------------

/// Multa e juros por atraso.
#[derive(Debug, Clone, Copy, Default)]
pub struct Taxas {
    /// Multa (uma vez), em centésimos de percentual (200 = 2%).
    pub multa: i64,
    /// Juros ao mês, proporcionais aos dias, em centésimos de percentual.
    pub juros_mes: i64,
    /// Dias de atraso sem multa nem juros (tolerância).
    pub carencia: i64,
}

fn taxas(conn: &Connection) -> Resultado<Taxas> {
    let ler =
        |chave: &str| -> Resultado<i64> { Ok(config::ler(conn, chave)?.and_then(|v| v.parse().ok()).unwrap_or(0)) };
    Ok(Taxas {
        multa: ler("crediario_multa")?,
        juros_mes: ler("crediario_juros")?,
        carencia: ler("crediario_carencia")?,
    })
}

/// Multa e juros de um saldo com `dias` de atraso. Dentro da tolerância não
/// cobra nada; passou dela, conta desde o vencimento.
fn juros_de(saldo: i64, dias: i64, t: Taxas) -> i64 {
    if dias <= 0 || saldo <= 0 || dias <= t.carencia {
        return 0;
    }
    let m = saldo as i128 * t.multa as i128;
    let j = saldo as i128 * t.juros_mes as i128 * dias as i128 / 30;
    crate::numeros::saturar((m + j + 5_000) / 10_000)
}

/// R2 (D-AUD-4, decisão do proprietário de 25/11/2026): só os juros de `dias`
/// sobre o saldo, sem multa nem tolerância. Para a parcela cuja multa e juros
/// já foram acertados num pagamento feito em atraso: daí em diante, só os
/// juros dos dias seguintes, sobre o que falta.
fn juros_desde(saldo: i64, dias: i64, t: Taxas) -> i64 {
    if dias <= 0 || saldo <= 0 {
        return 0;
    }
    let j = saldo as i128 * t.juros_mes as i128 * dias as i128 / 30;
    crate::numeros::saturar((j + 5_000) / 10_000)
}

/// Taxas para a tela de configurações ("2,00" = 2%; tolerância em dias).
pub fn taxas_texto(conn: &Connection) -> Resultado<(String, String, String)> {
    let t = taxas(conn)?;
    let p = |v: i64| if v == 0 { String::new() } else { numeros::escrever_percentual(v) };
    Ok((p(t.multa), p(t.juros_mes), if t.carencia == 0 { String::new() } else { t.carencia.to_string() }))
}

/// Lê as taxas digitadas na tela (o mesmo para gravar e para o exemplo):
/// multa e juros de 0 a 20%, tolerância de 0 a 60 dias.
fn ler_taxas(multa: &str, juros: &str, carencia: &str) -> Resultado<Taxas> {
    let ler = |texto: &str, campo: &str, max: i64| -> Resultado<i64> {
        let v = numeros::ler_percentual(texto).map_err(|m| Erro::campo(campo, m))?.unwrap_or(0);
        if !(0..=max).contains(&v) {
            return Err(Erro::campo(campo, format!("Use de 0 a {}%.", max / 100)));
        }
        Ok(v)
    };
    let multa = ler(multa, "crediarioMulta", 2_000)?;
    let juros_mes = ler(juros, "crediarioJuros", 2_000)?;
    let carencia: i64 = if carencia.trim().is_empty() {
        0
    } else {
        carencia
            .trim()
            .parse()
            .ok()
            .filter(|v| (0..=60).contains(v))
            .ok_or_else(|| Erro::campo("crediarioCarencia", "Use de 0 a 60 dias."))?
    };
    Ok(Taxas { multa, juros_mes, carencia })
}

pub fn salvar_taxas(conn: &Connection, multa: &str, juros: &str, carencia: &str) -> Resultado<()> {
    let t = ler_taxas(multa, juros, carencia)?;
    config::gravar(conn, "crediario_multa", &t.multa.to_string())?;
    config::gravar(conn, "crediario_juros", &t.juros_mes.to_string())?;
    config::gravar(conn, "crediario_carencia", &t.carencia.to_string())?;
    Ok(())
}

/// O exemplo de atraso das Configurações (ARQ-09, dev.3.3 passo 2.2): uma
/// parcela de `valor` centavos com `dias` de atraso, com as taxas ainda não
/// gravadas, pela MESMA conta da cobrança (`juros_de`). Devolve (multa e
/// juros, total, dentro da tolerância). Antes a tela refazia a conta e lia os
/// números de outro jeito ("2.5" virava 25%).
pub fn exemplo_atraso(multa: &str, juros: &str, carencia: &str, valor: i64, dias: i64) -> Resultado<(i64, i64, bool)> {
    let t = ler_taxas(multa, juros, carencia)?;
    let extra = juros_de(valor, dias, t);
    Ok((extra, numeros::soma([valor, extra])?, dias <= t.carencia))
}

// ---------------------------------------------------------------------------
// Listas.
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Devedor {
    pub cliente_id: String,
    pub nome: String,
    pub telefone: String,
    pub em_aberto: String,
    pub vencido: String,
    pub parcelas: i64,
    pub proximo_vencimento: String,
    pub dias_atraso: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Painel {
    pub total: String,
    pub vencido: String,
    pub vence_hoje: String,
    pub vence_7_dias: String,
    pub clientes: Vec<Devedor>,
}

/// Quem deve, com quem está atrasado primeiro.
pub fn painel(conn: &Connection, busca: &str) -> Resultado<Painel> {
    let hoje = fiscal::hoje(conn)?;
    let semana = iso(ler_iso(&hoje)? + Duration::days(7));
    let (total, vencido, vence_hoje, vence_7): (i64, i64, i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(valor - pago), 0),
                COALESCE(SUM(CASE WHEN vencimento < ?1 THEN valor - pago END), 0),
                COALESCE(SUM(CASE WHEN vencimento = ?1 THEN valor - pago END), 0),
                COALESCE(SUM(CASE WHEN vencimento > ?1 AND vencimento <= ?2 THEN valor - pago END), 0)
           FROM conta_receber_saldo WHERE cancelado_em IS NULL AND valor > pago",
        params![hoje, semana],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
    )?;
    let mut valores = vec![Value::from(hoje.clone())];
    let condicoes = pessoas::condicoes_da_busca(busca, &mut valores);
    let mut c = conn.prepare(&format!(
        "SELECT p.id, p.nome, CASE WHEN p.celular <> '' THEN p.celular ELSE p.telefone END,
                SUM(c.valor - c.pago), COALESCE(SUM(CASE WHEN c.vencimento < ?1 THEN c.valor - c.pago END), 0),
                COUNT(*), MIN(c.vencimento)
           FROM conta_receber_saldo c JOIN pessoa p ON p.id = c.cliente_id
          WHERE c.cancelado_em IS NULL AND c.valor > c.pago{condicoes}
          GROUP BY p.id
          ORDER BY MIN(c.vencimento), p.nome
          LIMIT 500"
    ))?;
    let clientes = c
        .query_map(params_from_iter(valores), |l| {
            let primeiro: String = l.get(6)?;
            Ok(Devedor {
                cliente_id: l.get(0)?,
                nome: l.get(1)?,
                telefone: l.get(2)?,
                em_aberto: numeros::escrever_dinheiro(l.get(3)?),
                vencido: numeros::escrever_dinheiro(l.get(4)?),
                parcelas: l.get(5)?,
                proximo_vencimento: fiscal::data_br(&primeiro),
                dias_atraso: dias_entre(&primeiro, &hoje).max(0),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(Painel {
        total: numeros::escrever_dinheiro(total),
        vencido: numeros::escrever_dinheiro(vencido),
        vence_hoje: numeros::escrever_dinheiro(vence_hoje),
        vence_7_dias: numeros::escrever_dinheiro(vence_7),
        clientes,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parcela {
    pub id: String,
    pub venda_id: String,
    pub descricao: String,
    /// "2/3"
    pub parcela: String,
    pub vencimento: String,
    pub valor: String,
    pub pago: String,
    pub saldo: String,
    pub juros: String,
    pub dias_atraso: i64,
    /// aberta, hoje, vencida, paga, cancelada
    pub situacao: String,
    pub manual: bool,
    #[serde(skip)]
    pub v_saldo: i64,
    #[serde(skip)]
    pub v_juros: i64,
    #[serde(skip)]
    pub v_vencimento: String,
    #[serde(skip)]
    pub v_parcela: i64,
}

fn ler_parcelas(conn: &Connection, filtro: &str, valor: &str) -> Resultado<Vec<Parcela>> {
    let hoje = fiscal::hoje(conn)?;
    let taxas = taxas(conn)?;
    // R2: o último dia em que a parcela recebeu um pagamento já em atraso (passada a tolerância). Nesse dia a multa
    // e os juros foram acertados (cobrados ou dispensados no campo dos juros). O abatimento de uma devolução não
    // conta: não foi pagamento.
    let carencia = taxas.carencia.max(0);
    let sql = format!(
        "SELECT c.id, COALESCE(c.venda_id, ''), c.descricao, c.parcela, c.parcelas, c.vencimento, c.valor, c.pago,
                c.cancelado_em IS NOT NULL,
                (SELECT MAX(date(r.criado_em, 'localtime'))
                   FROM recebimento_parcela rp JOIN recebimento r ON r.id = rp.recebimento_id
                  WHERE rp.conta_id = c.id AND r.estornado_em IS NULL AND r.forma <> 'devolucao'
                    AND date(r.criado_em, 'localtime') > date(c.vencimento, '+{carencia} days'))
           FROM conta_receber_saldo c WHERE {filtro}
          ORDER BY c.vencimento, c.criado_em, c.parcela"
    );
    let mut c = conn.prepare(&sql)?;
    let linhas = c.query_map([valor], |l| {
        Ok((
            l.get::<_, String>(0)?,
            l.get::<_, String>(1)?,
            l.get::<_, String>(2)?,
            l.get::<_, i64>(3)?,
            l.get::<_, i64>(4)?,
            l.get::<_, String>(5)?,
            l.get::<_, i64>(6)?,
            l.get::<_, i64>(7)?,
            l.get::<_, bool>(8)?,
            l.get::<_, Option<String>>(9)?,
        ))
    })?;
    let mut lista = Vec::new();
    for linha in linhas {
        let (id, venda_id, descricao, parcela, parcelas, vencimento, valor, pago, cancelada, acertada_em) = linha?;
        let saldo = (valor - pago).max(0);
        let atraso = dias_entre(&vencimento, &hoje).max(0);
        let juros = match (&acertada_em, saldo > 0 && !cancelada) {
            (_, false) => 0,
            // R2: multa e juros já acertados naquele dia; agora só os juros dos dias seguintes.
            (Some(dia), true) => juros_desde(saldo, dias_entre(dia, &hoje).max(0), taxas),
            (None, true) => juros_de(saldo, atraso, taxas),
        };
        let situacao = if cancelada {
            "cancelada"
        } else if saldo == 0 {
            "paga"
        } else if vencimento < hoje {
            "vencida"
        } else if vencimento == hoje {
            "hoje"
        } else {
            "aberta"
        };
        lista.push(Parcela {
            id,
            manual: venda_id.is_empty(),
            venda_id,
            descricao,
            parcela: format!("{parcela}/{parcelas}"),
            vencimento: fiscal::data_br(&vencimento),
            valor: numeros::escrever_dinheiro(valor),
            pago: numeros::escrever_dinheiro(pago),
            saldo: numeros::escrever_dinheiro(saldo),
            juros: if juros > 0 { numeros::escrever_dinheiro(juros) } else { String::new() },
            dias_atraso: if saldo > 0 { atraso } else { 0 },
            situacao: situacao.into(),
            v_saldo: saldo,
            v_juros: juros,
            v_vencimento: vencimento,
            v_parcela: parcela,
        });
    }
    Ok(lista)
}

/// Parcelas de uma venda (para a ficha e o comprovante).
pub fn parcelas_da_venda(conn: &Connection, venda_id: &str) -> Resultado<Vec<Parcela>> {
    ler_parcelas(conn, "c.venda_id = ?1", venda_id)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecebimentoLinha {
    pub origem: String,
    pub id: String,
    pub numero: i64,
    pub caixa: String,
    pub quando: String,
    pub forma: String,
    pub valor: String,
    pub juros: String,
    pub desconto: String,
    pub usuario: String,
    pub estornado: bool,
    pub motivo_estorno: String,
    /// A tela só oferece estorno se não desfizer nem deixar sem cobertura uma devolução.
    pub estornavel: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClienteConta {
    pub cliente_id: String,
    pub nome: String,
    pub documento: String,
    pub telefone: String,
    pub situacao: Situacao,
    pub parcelas: Vec<Parcela>,
    pub recebimentos: Vec<RecebimentoLinha>,
    /// R2 (`REC-1`): assinatura determinística da conta do cliente (`pessoa` + `conta_receber` + `recebimento`)
    /// para detectar lançamentos/baixas/estornos concorrentes ao retomar um rascunho.
    pub revisao_base: String,
}

/// A conta de um cliente: parcelas em aberto (ou todas) e recebimentos.
pub fn cliente(conn: &Connection, cliente_id: &str, todas: bool) -> Resultado<ClienteConta> {
    let (nome, documento, telefone): (String, String, String) = conn
        .query_row(
            "SELECT nome, documento, CASE WHEN celular <> '' THEN celular ELSE telefone END FROM pessoa WHERE id = ?1",
            [cliente_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Cliente".into()))?;
    let filtro =
        if todas { "c.cliente_id = ?1" } else { "c.cliente_id = ?1 AND c.cancelado_em IS NULL AND c.valor > c.pago" };
    let mut parcelas = ler_parcelas(conn, filtro, cliente_id)?;
    // Nas "todas": em aberto primeiro, depois as pagas e canceladas (mais novas antes).
    if todas {
        parcelas.sort_by(|a, b| {
            let fechada = |p: &Parcela| p.situacao == "paga" || p.situacao == "cancelada";
            fechada(a).cmp(&fechada(b)).then_with(|| {
                if fechada(a) {
                    b.v_vencimento.cmp(&a.v_vencimento)
                } else {
                    a.v_vencimento.cmp(&b.v_vencimento)
                }
            })
        });
    }
    let mut c = conn.prepare(
        "SELECT r.id, r.numero, r.caixa_nome, r.criado_em, r.forma, r.valor, r.juros, r.desconto, COALESCE(u.nome, ''),
                r.estornado_em IS NOT NULL, r.motivo_estorno,
                (SELECT group_concat(origem, ', ') FROM (
                    SELECT CASE WHEN v.id IS NULL THEN 'Dívida lançada'
                                ELSE v.numero || ' · ' || v.caixa_nome END AS origem
                      FROM recebimento_parcela rp JOIN conta_receber cr ON cr.id = rp.conta_id
                      LEFT JOIN venda v ON v.id = cr.venda_id
                     WHERE rp.recebimento_id = r.id AND rp.valor <> 0
                     GROUP BY v.id ORDER BY v.numero, v.caixa_nome))
           FROM recebimento r LEFT JOIN usuario u ON u.id = r.usuario_id
          WHERE r.cliente_id = ?1 ORDER BY r.criado_em DESC LIMIT 100",
    )?;
    let recebimentos = c
        .query_map([cliente_id], |l| {
            let forma: String = l.get(4)?;
            let estornado: bool = l.get(9)?;
            Ok(RecebimentoLinha {
                origem: l.get::<_, Option<String>>(11)?.unwrap_or_default(),
                id: l.get(0)?,
                numero: l.get(1)?,
                caixa: l.get(2)?,
                quando: l.get(3)?,
                forma: caixa::nome_forma(&forma).to_string(),
                valor: numeros::escrever_dinheiro(l.get(5)?),
                juros: numeros::escrever_dinheiro(l.get(6)?),
                desconto: numeros::escrever_dinheiro(l.get(7)?),
                usuario: l.get(8)?,
                estornado,
                motivo_estorno: l.get(10)?,
                estornavel: !estornado && forma != "devolucao",
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut recebimentos = recebimentos;
    for r in &mut recebimentos {
        if r.estornavel && crate::devolucoes::estorno_descobre_devolucao(conn, &r.id)? {
            r.estornavel = false;
        }
        r.quando = conn
            .query_row("SELECT strftime('%d/%m/%Y %H:%M', ?1, 'localtime')", [&r.quando], |l| {
                l.get::<_, Option<String>>(0)
            })?
            .unwrap_or_default();
    }
    let revisao_base: String = conn
        .query_row(
            "SELECT COALESCE(p.atualizado_em, p.criado_em, '') || '|' ||
                    COALESCE((SELECT COUNT(*) || ':' || COALESCE(MAX(criado_em), '') || ':' ||
                                     COALESCE(MAX(COALESCE(cancelado_em, '')), '') || ':' ||
                                     COALESCE(SUM(CASE WHEN cancelado_em IS NULL THEN valor ELSE 0 END), 0)
                                FROM conta_receber WHERE cliente_id = p.id), '') || '|' ||
                    COALESCE((SELECT COUNT(*) || ':' || COALESCE(MAX(criado_em), '') || ':' ||
                                     COALESCE(MAX(COALESCE(estornado_em, '')), '') || ':' ||
                                     COALESCE(SUM(CASE WHEN estornado_em IS NULL THEN valor ELSE 0 END), 0)
                                FROM recebimento WHERE cliente_id = p.id), '')
               FROM pessoa p WHERE p.id = ?1",
            [cliente_id],
            |l| l.get(0),
        )
        .unwrap_or_default();
    Ok(ClienteConta {
        cliente_id: cliente_id.to_string(),
        nome,
        documento: crate::documento::escrever(&documento),
        telefone,
        situacao: situacao(conn, cliente_id)?,
        parcelas,
        recebimentos,
        revisao_base,
    })
}

// ---------------------------------------------------------------------------
// Receber.
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReceberEntrada {
    pub cliente_id: String,
    /// Parcelas escolhidas (vazio = todas em aberto).
    pub contas: Vec<String>,
    /// O que o cliente entregou (vazio = tudo).
    pub valor: String,
    /// Juros (vazio = o sugerido).
    pub juros: String,
    pub desconto: String,
    /// Em pagamento parcial com porcentagem, "saldo" ou "parte".
    pub base_desconto: String,
    pub total_conferido: Option<String>,
    pub desconto_conferido: Option<String>,
    pub abates_conferidos: Option<Vec<AbateConferido>>,
    pub juros_conferidos: Option<Vec<String>>,
    pub forma: String,
    pub observacoes: String,
    /// Forma "cheque": os dados dos cheques.
    pub cheques: crate::cheques::ChequesEntrada,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AbateConferido {
    pub conta_id: String,
    pub valor: String,
    pub resta: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Abate {
    pub conta_id: String,
    pub descricao: String,
    pub parcela: String,
    pub vencimento: String,
    pub valor: String,
    /// Quanto fica faltando nesta parcela depois do pagamento.
    pub resta: String,
    #[serde(skip)]
    pub v_valor: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceberCalculo {
    pub escolher_base: bool,
    pub saldo: String,
    pub juros_sugerido: String,
    pub juros: String,
    pub desconto: String,
    /// saldo + juros − desconto
    pub total: String,
    pub recebido: String,
    pub troco: String,
    /// Quanto continua devendo das parcelas escolhidas.
    pub continua_devendo: String,
    pub abates: Vec<Abate>,
    pub cheques: crate::cheques::ChequesCalculo,
    pub erro: String,
    pub campo: String,
    #[serde(skip)]
    pub v_recebido: i64,
    #[serde(skip)]
    pub v_juros: i64,
    #[serde(skip)]
    pub v_desconto: i64,
    #[serde(skip)]
    pub v_troco: i64,
    /// R2: as parcelas escolhidas com multa ou juros: este recebimento os acerta (cobrados ou dispensados no
    /// campo dos juros), também nas que o valor não chega a abater.
    pub acertadas: Vec<String>,
}

pub fn calcular(conn: &Connection, e: &ReceberEntrada) -> Resultado<ReceberCalculo> {
    let abertas =
        ler_parcelas(conn, "c.cliente_id = ?1 AND c.cancelado_em IS NULL AND c.valor > c.pago", &e.cliente_id)?;
    let escolhidas: Vec<&Parcela> = if e.contas.is_empty() {
        abertas.iter().collect()
    } else {
        abertas.iter().filter(|p| e.contas.contains(&p.id)).collect()
    };
    let saldo = numeros::somar(escolhidas.iter().map(|p| p.v_saldo)).ok_or_else(numeros::grande_demais)?;
    let sugerido = numeros::somar(escolhidas.iter().map(|p| p.v_juros)).ok_or_else(numeros::grande_demais)?;
    let mut falha: Option<(&str, String)> = None;
    fn falhou<'a>(f: &mut Option<(&'a str, String)>, c: &'a str, m: String) {
        if f.is_none() {
            *f = Some((c, m));
        }
    }
    let juros = match numeros::ler_dinheiro(&e.juros) {
        Ok(Some(v)) if v >= 0 => v,
        Ok(Some(_)) => {
            falhou(&mut falha, "juros", "Os juros não podem ser negativos.".into());
            0
        }
        Ok(None) => sugerido,
        Err(m) => {
            falhou(&mut falha, "juros", m);
            0
        }
    };
    let digitado = numeros::ler_dinheiro(&e.valor);
    let mut escolher_base = false;
    let desconto = match numeros::Desconto::ler(&e.desconto) {
        Ok(d) => {
            let integral = d.sobre(saldo);
            match (d, &digitado) {
                (numeros::Desconto::Percentual(p), Ok(Some(v)))
                    if p > 0 && p < 10_000 && *v > 0 && *v >= juros && *v - juros < saldo - integral =>
                {
                    escolher_base = true;
                    match e.base_desconto.as_str() {
                        "saldo" => integral,
                        "parte" => {
                            // O principal quitado inclui o próprio desconto. Os juros são pagos por fora.
                            let divisor = i128::from(10_000 - p);
                            let abatimento = (i128::from(*v - juros) * i128::from(p) + divisor / 2) / divisor;
                            numeros::saturar(abatimento).min(integral)
                        }
                        _ => {
                            falhou(&mut falha, "baseDesconto", "Escolha sobre qual valor dar o desconto.".into());
                            0
                        }
                    }
                }
                _ => integral,
            }
        }
        Err(m) => {
            falhou(&mut falha, "desconto", m);
            0
        }
    };
    if desconto > numeros::soma([saldo, juros])? {
        falhou(&mut falha, "desconto", "O desconto é maior que a dívida.".into());
    }
    let total = numeros::soma([saldo, juros, -desconto])?.max(0);
    let recebido = match digitado {
        Ok(Some(v)) if v > 0 => v,
        Ok(Some(_)) => {
            falhou(&mut falha, "valor", "Digite quanto o cliente pagou.".into());
            0
        }
        Ok(None) => total,
        Err(m) => {
            falhou(&mut falha, "valor", m);
            0
        }
    };
    // Paga primeiro os juros; o resto (mais o desconto) abate as parcelas.
    if recebido > 0 && recebido < juros && falha.is_none() {
        falhou(
            &mut falha,
            "valor",
            format!(
                "O valor não cobre os juros (R$ {}). Diminua os juros ou receba mais.",
                numeros::escrever_dinheiro(juros)
            ),
        );
    }
    let principal = numeros::soma([recebido, -juros, desconto])?.clamp(0, saldo);
    let troco = (recebido - total).max(0);
    let mut resta = principal;
    let mut abates = Vec::new();
    for p in &escolhidas {
        if resta <= 0 {
            break;
        }
        let v = resta.min(p.v_saldo);
        resta -= v;
        abates.push(Abate {
            conta_id: p.id.clone(),
            descricao: p.descricao.clone(),
            parcela: p.parcela.clone(),
            vencimento: p.vencimento.clone(),
            valor: numeros::escrever_dinheiro(v),
            resta: numeros::escrever_dinheiro(p.v_saldo - v),
            v_valor: v,
        });
    }
    if saldo == 0 && falha.is_none() {
        falhou(&mut falha, "contas", "Escolha pelo menos uma parcela em aberto.".into());
    }
    let cheques =
        crate::cheques::calcular_cheques(conn, if e.forma == "cheque" { recebido.min(total) } else { 0 }, &e.cheques)?;
    let (campo, erro) = falha.map(|(c, m)| (c.to_string(), m)).unwrap_or_default();
    Ok(ReceberCalculo {
        escolher_base,
        cheques,
        saldo: numeros::escrever_dinheiro(saldo),
        juros_sugerido: numeros::escrever_dinheiro(sugerido),
        juros: numeros::escrever_dinheiro(juros),
        desconto: numeros::escrever_dinheiro(desconto),
        total: numeros::escrever_dinheiro(total),
        recebido: numeros::escrever_dinheiro(recebido),
        troco: numeros::escrever_dinheiro(troco),
        continua_devendo: numeros::escrever_dinheiro(saldo - principal),
        abates,
        erro,
        campo,
        v_recebido: recebido,
        v_juros: juros,
        v_desconto: desconto,
        v_troco: troco,
        acertadas: escolhidas.iter().filter(|p| p.v_juros > 0).map(|p| p.id.clone()).collect(),
    })
}

/// A parcela de uma venda já cancelada em outro computador, que aqui ainda está em aberto.
const VENDA_CANCELADA: crate::sync::Desfeito = crate::sync::Desfeito {
    comando: crate::operacoes::CANCELAR_VENDA,
    fato: "A venda desta parcela foi cancelada",
    em_instantes: "Em instantes a parcela sai da conta do cliente.",
    por_la: "Nos outros computadores a parcela já saiu da conta do cliente: confira por lá antes de receber.",
    aqui_tambem: "Cancele a venda aqui também, e a parcela sai da conta do cliente.",
};

/// O que ainda não entrou aqui e muda o que o cliente deve desta venda: o cancelamento dela, e a devolução que abate o
/// crediário (ou que ainda não se sabe, porque a parte que diz não chegou). A que devolve em vale, dinheiro ou Pix não muda.
fn exigir_que_ainda_se_deve(conn: &Connection, venda_id: &str) -> Resultado<()> {
    use crate::sync::Chegada;
    VENDA_CANCELADA.exigir(conn, venda_id)?;
    for feita in crate::sync::chegadas(conn, venda_id)?.into_iter().filter(|f| f.comando == "devolucao_gravar") {
        let chegada = feita.chegada;
        if matches!(chegada, Chegada::Nada | Chegada::Arquivada | Chegada::Entrou) {
            continue;
        }
        let devolucoes = crate::sync::guardadas(conn, &feita.operacao, "devolucao")?;
        if !devolucoes.is_empty() && devolucoes.iter().all(|d| d["crediario"].as_i64() == Some(0)) {
            continue;
        }
        return Err(Erro::validacao(match chegada {
            Chegada::Chegando => {
                "Há uma devolução de uma compra deste cliente chegando do outro computador, e ela pode mudar o que ele \
                 deve. Tente de novo em instantes. Se demorar, veja se o outro computador está ligado."
            }
            Chegada::NaoEntrou => {
                "Uma devolução de uma compra deste cliente, feita em outro computador, não pôde entrar aqui, e ela muda o \
                 que ele deve. Nos outros computadores ela vale: receba esta parcela por lá."
            }
            _ => {
                "Uma devolução de uma compra deste cliente, feita em outro computador, ainda não entrou inteira aqui, e \
                 ela pode mudar o que ele deve. O gerente vê o que fazer em Configurações › Simultaneidade › Caixas, nas \
                 pendências da troca de dados."
            }
        }));
    }
    Ok(())
}

/// Soma os limites dos itens na proporção do principal quitado em cada venda.
/// Agrupar antes de dividir evita perder centavos entre parcelas da mesma venda.
fn desconto_permitido(conn: &Connection, c: &ReceberCalculo) -> Resultado<bool> {
    if c.v_recebido <= c.v_troco {
        return Ok(false);
    }
    let mut vendas = std::collections::BTreeMap::<String, i128>::new();
    let mut origem = conn.prepare_cached("SELECT venda_id FROM conta_receber WHERE id = ?1")?;
    for a in &c.abates {
        let Some(id) = origem.query_row([&a.conta_id], |l| l.get::<_, Option<String>>(0))? else {
            return Ok(false); // Lançamento manual.
        };
        *vendas.entry(id).or_default() += i128::from(a.v_valor);
    }
    let mut itens = conn.prepare_cached(
        "SELECT i.total - COALESCE((
                    SELECT SUM(di.valor_item) FROM devolucao_item di JOIN devolucao d ON d.id=di.devolucao_id
                     WHERE di.venda_item_id=i.id AND d.cancelado_em IS NULL
                ), 0), i.produto_id, p.tipo, p.desconto_maximo
           FROM venda_item i LEFT JOIN produto p ON p.id = i.produto_id WHERE i.venda_id = ?1",
    )?;
    let mut permitido = 0i128;
    for (venda, quitado) in vendas {
        let mut total = 0i128;
        let mut soma = 0i128;
        let mut linhas = itens.query([venda])?;
        while let Some(l) = linhas.next()? {
            let valor = i128::from(l.get::<_, i64>(0)?);
            if valor == 0 {
                continue;
            }
            let produto: Option<String> = l.get(1)?;
            let tipo: Option<String> = l.get(2)?;
            if valor < 0 || (produto.is_some() && tipo.is_none()) {
                return Ok(false);
            }
            let servico = produto.is_none() || tipo.as_deref() == Some("servico");
            let limite = config::desconto_do_item(conn, produto.as_deref().unwrap_or(""), servico, l.get(3)?)?;
            total += valor;
            soma += valor * i128::from(limite);
        }
        if total <= 0 || total > i128::from(i64::MAX) {
            return Ok(false);
        }
        // Quociente e resto evitam multiplicar dois valores grandes pelo percentual.
        permitido += (soma / total) * quitado + (soma % total) * quitado / total;
    }
    Ok(i128::from(c.v_desconto) * 10_000 <= permitido)
}

/// Lança o recebimento no caixa aberto deste computador.
pub fn receber(conn: &Connection, dispositivo: &str, usuario_id: &str, e: &ReceberEntrada) -> Resultado<String> {
    // 016 T076: com o caixa da loja toda, fora da gaveta, recebe no caixa aberto da gaveta (D-T076-P2), com o nome
    // deste computador (D-T076-P4).
    let sessao = caixa::exigir_sessao_para_receber(conn, dispositivo, "Abra o caixa antes de receber.")?;
    let caixa_nome = caixa::nome_de_quem_vende(conn, dispositivo, &sessao)?;
    match caixa::FORMAS.iter().find(|f| f.0 == e.forma) {
        None => return Err(Erro::campo("forma", "Escolha como o cliente pagou.")),
        Some((f, ..)) if *f == "crediario" => return Err(Erro::campo("forma", "Crediário não paga crediário.")),
        Some((f, ..)) if *f == "vale" => return Err(Erro::campo("forma", "Vale-troca é só para compras.")),
        Some((_, nome, false)) => return Err(Erro::campo("forma", format!("{nome} ainda não está disponível."))),
        _ => {}
    }
    let c = calcular(conn, e)?;
    if !c.erro.is_empty() {
        return Err(Erro::campo(&c.campo, c.erro));
    }
    if e.total_conferido.as_ref().is_some_and(|t| *t != c.total)
        || e.desconto_conferido.as_ref().is_some_and(|t| *t != c.desconto)
        || e.juros_conferidos.as_ref().is_some_and(|ids| *ids != c.acertadas)
        || e.abates_conferidos.as_ref().is_some_and(|antes| {
            antes.len() != c.abates.len()
                || antes
                    .iter()
                    .zip(&c.abates)
                    .any(|(a, b)| a.conta_id != b.conta_id || a.valor != b.valor || a.resta != b.resta)
        })
    {
        return Err(Erro::campo("totalConferido", "As parcelas ou os valores mudaram. Confira antes de confirmar."));
    }
    // R-05: só as parcelas que seriam baixadas contam; as outras seguem.
    for a in &c.abates {
        crate::sync::exigir_editavel(conn, "conta_receber", &a.conta_id)?;
        // BUG-20261224-D2VP: a devolução que ainda não entrou aqui pode já ter abatido esta parcela, e o cliente pagaria de
        // novo. Se ela parou no meio, o gerente a arquiva, e o recebimento segue; se chegou inteira e não pôde entrar, ela
        // vale nos outros computadores, e a parcela se recebe por lá.
        let venda: String =
            conn.query_row("SELECT COALESCE(venda_id, '') FROM conta_receber WHERE id = ?1", [&a.conta_id], |l| {
                l.get(0)
            })?;
        exigir_que_ainda_se_deve(conn, &venda)?;
    }
    if c.v_troco > 0 && e.forma != "dinheiro" {
        return Err(Erro::campo("valor", "Pagamento a mais só em dinheiro (para dar troco)."));
    }
    if !c.cheques.erro.is_empty() {
        return Err(Erro::campo(&c.cheques.campo, c.cheques.erro.clone()));
    }
    let id = tempo::novo_id();
    let numero: i64 = conn.query_row(
        "SELECT COALESCE(MAX(numero), 0) + 1 FROM recebimento WHERE dispositivo = ?1",
        [dispositivo],
        |l| l.get(0),
    )?;
    conn.execute(
        "INSERT INTO recebimento (id, cliente_id, numero, dispositivo, caixa_nome, sessao_id, forma, valor, juros, desconto,
                                  troco, observacoes, usuario_id, criado_em)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            id,
            e.cliente_id,
            numero,
            dispositivo,
            caixa_nome,
            sessao.id,
            e.forma,
            c.v_recebido - c.v_troco,
            c.v_juros,
            c.v_desconto,
            c.v_troco,
            texto::limpar(&e.observacoes).chars().take(300).collect::<String>(),
            usuario_id,
            tempo::agora()
        ],
    )?;
    for a in &c.abates {
        conn.execute(
            "INSERT INTO recebimento_parcela (id, recebimento_id, conta_id, valor) VALUES (?1, ?2, ?3, ?4)",
            params![tempo::novo_id(), id, a.conta_id, a.v_valor],
        )?;
    }
    // R2: a parcela atrasada que o valor não chegou a abater também teve a multa e os juros acertados hoje (o
    // recebimento os cobrou): fica ligada a ele com abatimento zero, para não cobrar de novo.
    for conta in c.acertadas.iter().filter(|k| !c.abates.iter().any(|a| &a.conta_id == *k)) {
        conn.execute(
            "INSERT INTO recebimento_parcela (id, recebimento_id, conta_id, valor) VALUES (?1, ?2, ?3, 0)",
            params![tempo::novo_id(), id, conta],
        )?;
    }
    if e.forma == "cheque" {
        crate::cheques::criar(
            conn,
            dispositivo,
            usuario_id,
            Some(&e.cliente_id),
            None,
            Some(&id),
            c.v_recebido,
            &e.cheques,
        )?;
    }
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "receber.receber",
        "pessoa",
        &e.cliente_id,
        &[format!(
            "Recebimento {numero} · {} · R$ {}",
            caixa_nome,
            numeros::escrever_dinheiro(c.v_recebido - c.v_troco)
        )],
    )?;
    Ok(id)
}

/// Desfaz um recebimento: as parcelas voltam a ficar em aberto.
pub fn estornar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, motivo: &str) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "recebimento", id)?;
    crate::sync::exigir_filhos_editaveis(conn, "recebimento_parcela", "recebimento_id", id)?;
    #[allow(clippy::type_complexity)]
    let (cliente_id, numero, caixa_nome, estornado, sessao_id, forma, valor): (
        String,
        i64,
        String,
        Option<String>,
        Option<String>,
        String,
        i64,
    ) = conn
        .query_row(
            "SELECT cliente_id, numero, caixa_nome, estornado_em, sessao_id, forma, valor FROM recebimento WHERE id = ?1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Recebimento".into()))?;
    if estornado.is_some() {
        return Err(Erro::validacao("Este recebimento já foi estornado."));
    }
    // T070 (OPUS-B-1): o abatimento feito por uma devolução só se desfaz com a devolução; estornar só ele
    // reabriria a dívida da peça que o cliente já devolveu.
    if forma == "devolucao" {
        return Err(Erro::validacao(
            "Este abatimento veio de uma devolução. Para desfazê-lo, desfaça a devolução em Trocas e devoluções.",
        ));
    }
    if crate::devolucoes::estorno_descobre_devolucao(conn, id)? {
        return Err(Erro::validacao(
            "Este recebimento já cobriu uma devolução. Confira e desfaça a devolução antes de estornar.",
        ));
    }
    let motivo = texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga o motivo do estorno."));
    }
    // 016 T076 (D-T076-P1): com o caixa da loja toda, o dinheiro só volta ao cliente na gaveta.
    if forma == "dinheiro" && valor > 0 {
        caixa::exigir_gaveta_para_dinheiro(conn, dispositivo, "estorne este recebimento por lá.")?;
    }
    // 0915-L (R14): o cheque do recebimento conferido antes de mudar qualquer coisa.
    crate::sync::exigir_filhos_prontos(conn, "cheque", "recebimento_id", id)?;
    crate::cheques::cancelar_de(conn, usuario_id, "recebimento_id", id)?;
    // D-14 e R14 (R-02): recebimento de um caixa já fechado ou aberto em outro computador. Aquela gaveta não muda;
    // o dinheiro sai da gaveta aberta deste computador (ou do Caixa geral).
    let de_fora = caixa::sessao_de_fora(conn, dispositivo, sessao_id.as_deref())?;
    conn.execute(
        "UPDATE recebimento SET estornado_em = ?2, estornado_por = ?3, motivo_estorno = ?4, estornado_apos_fechar = ?5
          WHERE id = ?1",
        params![id, tempo::agora(), usuario_id, motivo, de_fora.is_some()],
    )?;
    let mut detalhes = vec![format!("Estorno do recebimento {numero} · {caixa_nome} · {motivo}")];
    if let Some(fora) = &de_fora {
        let onde = caixa::compensar_caixa_fechado(
            conn,
            dispositivo,
            usuario_id,
            if forma == "dinheiro" { -valor.max(0) } else { 0 },
            "recebimento_estornado",
            id,
            &format!("Estorno do recebimento {numero} · {caixa_nome} ({}) · {motivo}", fora.na_descricao()),
        )?;
        detalhes.push(match onde {
            Some(o) => format!("{}: {o}", fora.no_registro("do recebimento")),
            None => format!("{}; não era dinheiro", fora.no_registro("do recebimento")),
        });
    }
    auditoria::registrar(conn, dispositivo, Some(usuario_id), "receber.estornar", "pessoa", &cliente_id, &detalhes)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Recibo.
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recibo {
    pub id: String,
    pub numero: i64,
    pub caixa: String,
    pub criado_em: String,
    pub cliente: String,
    pub cliente_documento: String,
    pub forma: String,
    pub valor: String,
    pub juros: String,
    pub desconto: String,
    pub troco: String,
    pub usuario: String,
    pub estornado: bool,
    pub partes: Vec<Abate>,
    /// Quanto o cliente continua devendo (tudo, não só estas parcelas).
    pub em_aberto: String,
}

pub fn recibo(conn: &Connection, id: &str) -> Resultado<Recibo> {
    // E17 (dev.3.3): o id da cliente vem à parte (antes ficava, por um
    // instante, no campo `em_aberto` do recibo).
    let (mut r, cliente_id) = conn
        .query_row(
            "SELECT r.numero, r.caixa_nome, r.criado_em, p.nome, p.documento, r.forma, r.valor, r.juros, r.desconto, r.troco,
                    COALESCE(u.nome, ''), r.estornado_em IS NOT NULL, r.cliente_id
               FROM recebimento r JOIN pessoa p ON p.id = r.cliente_id LEFT JOIN usuario u ON u.id = r.usuario_id
              WHERE r.id = ?1",
            [id],
            |l| {
                let recibo = Recibo {
                    id: id.to_string(),
                    numero: l.get(0)?,
                    caixa: l.get(1)?,
                    criado_em: l.get(2)?,
                    cliente: l.get(3)?,
                    cliente_documento: crate::documento::escrever(&l.get::<_, String>(4)?),
                    forma: caixa::nome_forma(&l.get::<_, String>(5)?).to_string(),
                    valor: numeros::escrever_dinheiro(l.get(6)?),
                    juros: numeros::escrever_dinheiro(l.get(7)?),
                    desconto: numeros::escrever_dinheiro(l.get(8)?),
                    troco: numeros::escrever_dinheiro(l.get(9)?),
                    usuario: l.get(10)?,
                    estornado: l.get(11)?,
                    partes: vec![],
                    em_aberto: String::new(),
                };
                Ok((recibo, l.get::<_, String>(12)?))
            },
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Recebimento".into()))?;
    let mut c = conn.prepare(
        "SELECT rp.conta_id, c.descricao, c.parcela, c.parcelas, c.vencimento, rp.valor, c.valor - c.pago
           FROM recebimento_parcela rp JOIN conta_receber_saldo c ON c.id = rp.conta_id
          WHERE rp.recebimento_id = ?1 AND rp.valor <> 0 ORDER BY c.vencimento, c.parcela",
    )?;
    r.partes = c
        .query_map([id], |l| {
            let v: i64 = l.get(5)?;
            Ok(Abate {
                conta_id: l.get(0)?,
                descricao: l.get(1)?,
                parcela: format!("{}/{}", l.get::<_, i64>(2)?, l.get::<_, i64>(3)?),
                vencimento: fiscal::data_br(&l.get::<_, String>(4)?),
                valor: numeros::escrever_dinheiro(v),
                resta: numeros::escrever_dinheiro(l.get::<_, i64>(6)?.max(0)),
                v_valor: v,
            })
        })?
        .collect::<Result<_, _>>()?;
    r.em_aberto = situacao(conn, &cliente_id)?.em_aberto;
    Ok(r)
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos do crediário e das contas a receber (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::despacho::{ler, marcar_feita, BuscaProdutos, Classe, Comando, Estorno, Id, Pedido};
    use crate::erro::{Erro, Resultado};
    use crate::{crediario, numeros, receber};

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "receber_painel", classe: Classe::Leitura, funcao: receber_painel },
        Comando { nome: "receber_cliente", classe: Classe::Leitura, funcao: receber_cliente },
        Comando { nome: "receber_calcular", classe: Classe::Leitura, funcao: receber_calcular },
        Comando { nome: "receber_baixar", classe: Classe::Caixa, funcao: receber_baixar },
        Comando { nome: "recebimento_estornar", classe: Classe::Gerente("estornar"), funcao: recebimento_estornar },
        Comando { nome: "receber_previa", classe: Classe::Leitura, funcao: receber_previa },
        Comando { nome: "receber_lancar", classe: Classe::Caixa, funcao: receber_lancar },
        Comando { nome: "conta_cancelar", classe: Classe::Gerente("estornar"), funcao: conta_cancelar },
        Comando { nome: "situacao_cliente", classe: Classe::Leitura, funcao: situacao_cliente },
    ];

    fn receber_painel(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: BuscaProdutos = ler(dados)?;
        Ok(json!(receber::painel(p.conn, &d.texto)?))
    }

    fn receber_cliente(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: ContaCliente = ler(dados)?;
        Ok(json!(receber::cliente(p.conn, &d.id, d.todas)?))
    }

    fn receber_calcular(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: receber::ReceberEntrada = ler(dados)?;
        let c = receber::calcular(p.conn, &d)?;
        let exige = c.erro.is_empty() && c.v_desconto > 0 && !p.gerente && !receber::desconto_permitido(p.conn, &c)?;
        let mut resposta = json!(c);
        resposta["exigeGerente"] = json!(exige);
        Ok(resposta)
    }

    fn receber_baixar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: receber::ReceberEntrada = ler(dados)?;
        // A confirmação vale só para este pedido. Liberar outras funções do gerente
        // para o caixa não permite perdoar uma dívida.
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let autorizado = p.acesso.gerente_autorizou(&tx, p.gerente)?;
        if !autorizado && !d.desconto.trim().is_empty() {
            let c = receber::calcular(&tx, &d)?;
            if c.erro.is_empty() && c.v_desconto > 0 && !receber::desconto_permitido(&tx, &c)? {
                return Err(crate::erro::Erro::campo("gerente", "Para dar este desconto, peça a senha de um gerente."));
            }
        }
        let mut operacao = p.operacao.clone();
        if let Some(op) = operacao.as_mut() {
            crate::operacoes::reservar_recebimento(&tx, op)?;
        }
        let id = receber::receber(&tx, p.disp, p.usuario_id, &d)?;
        let resposta = json!(receber::recibo(&tx, &id)?);
        marcar_feita(&tx, operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn recebimento_estornar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let tx = p.conn.transaction()?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "recebimento_estornar", &dados)?;
        let d: Estorno = ler(dados)?;
        receber::estornar(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn receber_previa(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: crediario::LancamentoEntrada = ler(dados)?;
        let valor = numeros::ler_dinheiro(&d.valor).map_err(|m| Erro::campo("valor", m))?.unwrap_or(0);
        Ok(json!(crediario::previa(p.conn, &d.cliente_id, valor, d.parcelas, &d.primeiro_vencimento)?))
    }

    fn receber_lancar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let vencimentos = dados.get("vencimentosConferidos").cloned().map(ler::<Vec<String>>).transpose()?;
        let d: crediario::LancamentoEntrada = ler(dados)?;
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut operacao = p.operacao.clone();
        if let Some(op) = operacao.as_mut() {
            crate::operacoes::reservar_recebimento(&tx, op)?;
        }
        let parcelas = crediario::lancar_conferido(&tx, p.disp, p.usuario_id, &d, None, vencimentos.as_deref())?;
        if let Some(op) = operacao.as_mut() {
            op.documento_id = parcelas.first().cloned();
        }
        let resposta = Value::Null;
        marcar_feita(&tx, operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn conta_cancelar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let tx = p.conn.transaction()?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "conta_cancelar", &dados)?;
        let d: Estorno = ler(dados)?;
        crediario::cancelar_conta(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn situacao_cliente(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        Ok(json!(crediario::situacao(p.conn, &d.id)?))
    }

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct ContaCliente {
        id: String,
        todas: bool,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use time::{Date, Month};

    use crate::banco::Banco;
    use crate::tempo::mais_meses;
    use crate::vendas::{self, ItemEntrada, PagamentoEntrada, VendaEntrada};
    use crate::{pessoas, produtos, usuarios};

    /// Uma loja com a cliente Zé, o caixa aberto e as taxas dadas (multa, juros ao mês, tolerância).
    fn loja_com_taxas(multa: &str, juros: &str, carencia: &str) -> (Banco, String, String) {
        let b = Banco::em_memoria().unwrap();
        let (c, d) = (&b.conn, &b.dispositivo);
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        let mut cli = pessoas::ficha_nova(c, "cliente").unwrap();
        cli.nome = "Oficina do Zé".into();
        let zé = pessoas::salvar(c, d, &u, &cli).unwrap();
        caixa::abrir(c, d, &u, "Caixa 1", "50").unwrap();
        salvar_taxas(c, multa, juros, carencia).unwrap();
        (b, u, zé)
    }

    /// Uma dívida de `valor` lançada à mão, vencida há `dias` dias. Devolve o id da parcela.
    fn divida_vencida(b: &Banco, u: &str, cliente: &str, valor: &str, dias: i64) -> String {
        let e = LancamentoEntrada {
            cliente_id: cliente.into(),
            descricao: "Caderno".into(),
            valor: valor.into(),
            parcelas: 1,
            primeiro_vencimento: String::new(),
        };
        let id = lancar(&b.conn, &b.dispositivo, u, &e).unwrap().remove(0);
        vencida_ha(b, &id, dias);
        id
    }

    fn vencida_ha(b: &Banco, conta: &str, dias: i64) {
        b.conn
            .execute(
                "UPDATE conta_receber SET vencimento = date('now', 'localtime', ?2) WHERE id = ?1",
                params![conta, format!("-{dias} days")],
            )
            .unwrap();
    }

    fn recebido_ha(b: &Banco, recebimento: &str, dias: i64) {
        b.conn
            .execute(
                "UPDATE recebimento SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', criado_em, ?2) WHERE id = ?1",
                params![recebimento, format!("-{dias} days")],
            )
            .unwrap();
    }

    /// Os juros sugeridos (multa + juros) de uma parcela.
    fn juros_da(b: &Banco, cliente: &str, conta: &str) -> String {
        cliente_conta(&b.conn, cliente).into_iter().find(|p| p.id == conta).unwrap().juros
    }

    fn cliente_conta(c: &Connection, cliente_id: &str) -> Vec<Parcela> {
        cliente(c, cliente_id, false).unwrap().parcelas
    }

    /// R2 (D-AUD-4, decisão do proprietário de 25/11/2026): a parcela atrasada paga em duas vezes cobra a multa e
    /// os juros uma vez. Antes, o segundo pagamento sugeria de novo a multa sobre o que faltava e os juros desde o
    /// vencimento (aqui: 4,00 + 2,00 no mesmo dia).
    #[test]
    fn r2_multa_e_juros_uma_vez_no_pagamento_parcial() {
        let (b, u, zé) = loja_com_taxas("2", "1", "");
        let (c, d) = (&b.conn, &b.dispositivo);
        let conta = divida_vencida(&b, &u, &zé, "300", 30);
        // 300,00 vencida há 30 dias: multa 6,00 + juros 3,00.
        assert_eq!(juros_da(&b, &zé, &conta), "9,00");
        let pagar = ReceberEntrada {
            cliente_id: zé.clone(),
            valor: "109".into(),
            forma: "dinheiro".into(),
            ..Default::default()
        };
        let calc = calcular(c, &pagar).unwrap();
        assert_eq!((calc.juros.as_str(), calc.continua_devendo.as_str()), ("9,00", "200,00"));
        let rec = receber(c, d, &u, &pagar).unwrap();
        // No mesmo dia, nada de multa nem juros de novo sobre os 200,00 que faltam.
        assert_eq!(juros_da(&b, &zé, &conta), "");
        // Dez dias depois do pagamento: só os juros desses dez dias sobre 200,00 (0,67), sem multa.
        recebido_ha(&b, &rec, 10);
        vencida_ha(&b, &conta, 40);
        assert_eq!(juros_da(&b, &zé, &conta), "0,67");
        // Estornado o pagamento, volta tudo desde o vencimento: 300,00 com 40 dias = 6,00 + 4,00.
        estornar(c, d, &u, &rec, "Lançado errado").unwrap();
        assert_eq!(juros_da(&b, &zé, &conta), "10,00");
    }

    /// R2: o pagamento que cobre só os juros (sem abater a parcela) também acerta a multa e os juros daquele dia (e o
    /// recibo não mostra abatimento de R$ 0,00); o pagamento feito dentro da tolerância não acerta nada.
    #[test]
    fn r2_pagamento_so_dos_juros_e_dentro_da_tolerancia() {
        let (b, u, zé) = loja_com_taxas("2", "1", "5");
        let (c, d) = (&b.conn, &b.dispositivo);
        let conta = divida_vencida(&b, &u, &zé, "300", 30);
        assert_eq!(juros_da(&b, &zé, &conta), "9,00");
        let so_juros = ReceberEntrada {
            cliente_id: zé.clone(),
            contas: vec![conta.clone()],
            valor: "9".into(),
            forma: "dinheiro".into(),
            ..Default::default()
        };
        let rec = receber(c, d, &u, &so_juros).unwrap();
        assert_eq!(juros_da(&b, &zé, &conta), "", "os juros foram pagos hoje");
        assert!(recibo(c, &rec).unwrap().partes.is_empty(), "o recibo não mostra abatimento de R$ 0,00");
        assert_eq!(situacao(c, &zé).unwrap().em_aberto, "300,00", "a parcela continua inteira");

        // Dentro da tolerância (3 dias), o pagamento de 100,00 não tem encargos e não acerta nada: passada a
        // tolerância, a multa e os juros contam desde o vencimento, sobre o que falta (200,00 com 10 dias = 4,67).
        let outra = divida_vencida(&b, &u, &zé, "300", 3);
        assert_eq!(juros_da(&b, &zé, &outra), "");
        let cem = ReceberEntrada {
            cliente_id: zé.clone(),
            contas: vec![outra.clone()],
            valor: "100".into(),
            forma: "dinheiro".into(),
            ..Default::default()
        };
        let rec2 = receber(c, d, &u, &cem).unwrap();
        recebido_ha(&b, &rec2, 7);
        vencida_ha(&b, &outra, 10);
        assert_eq!(juros_da(&b, &zé, &outra), "4,67");
    }

    /// A lista de quem deve acha o código do cliente com ou sem hífen, ponto e barra, como a busca de clientes.
    #[test]
    fn quem_deve_e_achado_pelo_codigo_sem_os_sinais() {
        let (b, u, zé) = loja_com_taxas("", "", "");
        divida_vencida(&b, &u, &zé, "300", 0);
        let mut outro = pessoas::ficha_nova(&b.conn, "cliente").unwrap();
        outro.nome = "Transportadora Sul".into();
        let outro = pessoas::salvar(&b.conn, &b.dispositivo, &u, &outro).unwrap();
        divida_vencida(&b, &u, &outro, "100", 0);
        let codigo = pessoas::ficha(&b.conn, &zé).unwrap().codigo;
        assert!(codigo.ends_with("-0001"), "{codigo}");
        let sem_hifen = codigo.replace('-', "");
        let com_outros_sinais = codigo.replace('-', "/");
        for termo in [&codigo, &sem_hifen, &sem_hifen.to_lowercase(), &com_outros_sinais, "zé oficina"] {
            let achados: Vec<String> =
                painel(&b.conn, termo).unwrap().clientes.into_iter().map(|x| x.cliente_id).collect();
            assert_eq!(achados, [zé.as_str()], "{termo}");
        }
        assert_eq!(painel(&b.conn, "").unwrap().clientes.len(), 2);
        assert!(painel(&b.conn, "C-9999").unwrap().clientes.is_empty());
    }

    #[test]
    fn recibo_mostra_todas_as_vendas_uma_vez_cada() {
        let (b, u, cliente_id) = loja_com_taxas("0", "0", "0");
        let (c, d) = (&b.conn, &b.dispositivo);
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Filtro".into();
        f.custo = "15".into();
        f.estoque_inicial = "2".into();
        let produto_id = produtos::salvar(c, d, &u, &f).unwrap();
        let e = VendaEntrada {
            cliente_id: cliente_id.clone(),
            itens: vec![ItemEntrada { produto_id, quantidade: "1".into(), ..Default::default() }],
            tabela: 1,
            pagamentos: vec![PagamentoEntrada { forma: "crediario".into(), valor: "30".into(), ..Default::default() }],
            parcelas: 2,
            ..Default::default()
        };
        for _ in 0..2 {
            vendas::concluir(c, d, &u, &e).unwrap();
        }
        divida_vencida(&b, &u, &cliente_id, "10", 1);
        let r = ReceberEntrada {
            cliente_id: cliente_id.clone(),
            valor: "70".into(),
            forma: "pix".into(),
            ..Default::default()
        };
        receber(c, d, &u, &r).unwrap();
        let conta = cliente(c, &cliente_id, false).unwrap();
        assert_eq!(conta.recebimentos[0].origem, "Dívida lançada, 1 · Caixa 1, 2 · Caixa 1");
    }

    #[test]
    fn crediario_do_comeco_ao_fim() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let d = &b.dispositivo;
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Bateria 60Ah".into();
        f.custo = "150".into();
        f.estoque_inicial = "3".into();
        let p = produtos::salvar(c, d, &u, &f).unwrap(); // preço 300,00
        let mut cli = pessoas::ficha_nova(c, "cliente").unwrap();
        cli.nome = "Oficina do Zé".into();
        cli.limite_credito = "400".into();
        let zé = pessoas::salvar(c, d, &u, &cli).unwrap();
        caixa::abrir(c, d, &u, "Caixa 1", "50").unwrap();

        // 300 = 100 entrada no Pix + 200 no crediário em 2 vezes
        let mut e = VendaEntrada {
            itens: vec![ItemEntrada { produto_id: p.clone(), quantidade: "1".into(), ..Default::default() }],
            tabela: 1,
            pagamentos: vec![
                PagamentoEntrada { forma: "pix".into(), valor: "100".into(), ..Default::default() },
                PagamentoEntrada { forma: "crediario".into(), valor: "200".into(), ..Default::default() },
            ],
            parcelas: 2,
            ..Default::default()
        };
        // sem cliente, não
        let calc = vendas::calcular(c, &e).unwrap();
        assert_eq!(calc.crediario.campo, "cliente");
        e.cliente_id = zé.clone();
        let calc = vendas::calcular(c, &e).unwrap();
        assert!(calc.crediario.erro.is_empty());
        assert_eq!(calc.crediario.parcelas.len(), 2);
        assert!(calc.crediario.avisos.is_empty());
        e.primeiro_vencimento = "01/01/2020".into();
        assert_eq!(vendas::concluir(c, d, &u, &e).unwrap_err().nome_do_campo(), Some("primeiroVencimento"));
        e.primeiro_vencimento = String::new();
        let v = vendas::concluir(c, d, &u, &e).unwrap();
        let ficha = vendas::ficha(c, &v).unwrap();
        assert_eq!(ficha.parcelas.len(), 2);
        assert_eq!(ficha.parcelas[0].valor, "100,00");
        assert_eq!(situacao(c, &zé).unwrap().em_aberto, "200,00");

        // Outra compra passa do limite. A prévia avisa e a conclusão exige autorização.
        e.pagamentos = vec![PagamentoEntrada { forma: "crediario".into(), valor: "300".into(), ..Default::default() }];
        e.parcelas = 3;
        let calc = vendas::calcular(c, &e).unwrap();
        assert_eq!(calc.crediario.avisos.len(), 1, "{:?}", calc.crediario.avisos);
        assert_eq!(calc.crediario.parcelas[0].valor, "100,00");

        // paga 150 em dinheiro: quita a 1ª e abate 50 da 2ª
        let r = ReceberEntrada {
            cliente_id: zé.clone(),
            valor: "150".into(),
            forma: "dinheiro".into(),
            ..Default::default()
        };
        let calc = calcular(c, &r).unwrap();
        assert_eq!((calc.abates.len(), calc.continua_devendo.as_str()), (2, "50,00"));
        let rec = receber(c, d, &u, &r).unwrap();
        assert_eq!(situacao(c, &zé).unwrap().em_aberto, "50,00");
        let conta = cliente(c, &zé, false).unwrap();
        assert_eq!(conta.parcelas.len(), 1);
        assert_eq!(conta.parcelas[0].saldo, "50,00");

        // cancelar a venda com parcela paga não deixa
        assert!(vendas::cancelar(c, d, &u, &v, "Desistiu").is_err());

        // caixa: 50 inicial + 150 recebido em dinheiro
        let s = caixa::sessao_aberta(c, d).unwrap().unwrap();
        let res = caixa::resumo(c, &s.id).unwrap();
        assert_eq!((res.esperado.as_str(), res.recebimentos), ("200,00", 1));

        // pago a mais em Pix não (troco só em dinheiro)
        let r2 =
            ReceberEntrada { cliente_id: zé.clone(), valor: "60".into(), forma: "pix".into(), ..Default::default() };
        assert!(receber(c, d, &u, &r2).is_err());
        // estorno: volta a dever 200
        assert!(estornar(c, d, &u, &rec, "").is_err());
        estornar(c, d, &u, &rec, "Lançado no cliente errado").unwrap();
        assert_eq!(situacao(c, &zé).unwrap().em_aberto, "200,00");
        assert_eq!(caixa::resumo(c, &s.id).unwrap().esperado, "50,00");
        // agora a venda pode ser cancelada e as parcelas somem
        vendas::cancelar(c, d, &u, &v, "Desistiu").unwrap();
        assert_eq!(situacao(c, &zé).unwrap().em_aberto, "0,00");

        // dívida antiga lançada à mão, vencida, com juros
        salvar_taxas(c, "2", "1", "").unwrap();
        let ids = lancar(
            c,
            d,
            &u,
            &LancamentoEntrada {
                cliente_id: zé.clone(),
                descricao: "Caderno de setembro".into(),
                valor: "100".into(),
                parcelas: 1,
                primeiro_vencimento: String::new(),
            },
        )
        .unwrap();
        c.execute(
            "UPDATE conta_receber SET vencimento = date('now', 'localtime', '-15 days') WHERE id = ?1",
            [&ids[0]],
        )
        .unwrap();
        let conta = cliente(c, &zé, false).unwrap();
        assert_eq!((conta.parcelas[0].situacao.as_str(), conta.parcelas[0].juros.as_str()), ("vencida", "2,50"));
        let p = painel(c, "").unwrap();
        assert_eq!((p.vencido.as_str(), p.clientes.len()), ("100,00", 1));
        assert_eq!(painel(c, "ze").unwrap().clientes.len(), 1);
        // recebe tudo com os juros sugeridos e 2,50 de desconto
        let r3 = ReceberEntrada {
            cliente_id: zé.clone(),
            desconto: "2,50".into(),
            forma: "debito".into(),
            ..Default::default()
        };
        let calc = calcular(c, &r3).unwrap();
        assert_eq!((calc.total.as_str(), calc.continua_devendo.as_str()), ("100,00", "0,00"));
        let rec3 = receber(c, d, &u, &r3).unwrap();
        assert!(crate::impressao::recibo(c, &rec3).unwrap().contains("quitada"));
        assert!(painel(c, "").unwrap().clientes.is_empty());
        // convênio: vence sempre no dia 10
        c.execute("UPDATE pessoa SET dia_vencimento = 10 WHERE id = ?1", [&zé]).unwrap();
        let pv = previa(c, &zé, 9_000, 3, "").unwrap();
        assert!(pv.iter().all(|x| x.vencimento.starts_with("10/")), "{pv:?}");
        assert_eq!(pv.iter().map(|x| x.v_valor).sum::<i64>(), 9_000);
        // parcela paga não se cancela
        assert!(cancelar_conta(c, d, &u, &ids[0], "erro").is_err());
    }

    #[test]
    fn meses_e_juros() {
        let d = Date::from_calendar_date(2026, Month::January, 31).unwrap();
        assert_eq!(iso(mais_meses(d, 1, 31)), "2026-02-28");
        assert_eq!(iso(mais_meses(d, 2, 31)), "2026-03-31");
        assert_eq!(iso(mais_meses(d, 12, 31)), "2027-01-31");
        assert_eq!(dias_entre("2026-10-01", "2026-10-14"), 13);
        // R$ 100 com 2% de multa e 1% ao mês, 15 dias de atraso: 2,00 + 0,50
        let t = Taxas { multa: 200, juros_mes: 100, carencia: 0 };
        assert_eq!(juros_de(10_000, 15, t), 250);
        assert_eq!(juros_de(10_000, 0, t), 0);
        // Com 3 dias de tolerância: até 3 dias não cobra; no 4º conta tudo.
        let t = Taxas { carencia: 3, ..t };
        assert_eq!(juros_de(10_000, 3, t), 0);
        assert_eq!(juros_de(10_000, 4, t), 213);
    }
}
