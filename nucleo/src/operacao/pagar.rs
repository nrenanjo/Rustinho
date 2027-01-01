//! Contas a pagar: o que a loja deve (duplicatas das compras, aluguel,
//! energia, comissões...) e os pagamentos.
//!
//! Como no crediário, o que já foi pago nunca fica gravado na parcela: sai
//! da soma dos pagamentos não estornados (vista `conta_pagar_saldo`).
//! O dinheiro sai de uma conta da loja (Caixa geral, banco) ou da gaveta do
//! caixa aberto (vira uma sangria).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use time::Duration;

use crate::crediario::MAX_PARCELAS;
use crate::dados::baixas;
use crate::erro::{Erro, Resultado};
use crate::tempo::{dias_entre, iso, ler_iso, parcelar};
use crate::{auditoria, caixa, fiscal, nfe_xml, numeros, tempo, texto};

/// Formas de pagar uma conta: (código, nome).
pub const FORMAS: &[(&str, &str)] = &[
    ("dinheiro", "Dinheiro"),
    ("pix", "Pix"),
    ("boleto", "Boleto"),
    ("transferencia", "Transferência"),
    ("cartao", "Cartão"),
    ("cheque", "Cheque"),
    ("debito_automatico", "Débito automático"),
];

pub fn nome_forma(forma: &str) -> &'static str {
    match forma {
        "repasse" => return "Cheque de cliente",
        "credito_fornecedor" => return "Crédito com fornecedor",
        "desconto" => return "Desconto integral",
        _ => {}
    }
    FORMAS.iter().find(|f| f.0 == forma).map(|f| f.1).unwrap_or("Outro")
}

fn ler_valor(texto: &str, campo: &str, obrigatorio: bool) -> Resultado<i64> {
    match numeros::ler_dinheiro(texto).map_err(|m| Erro::campo(campo, m))? {
        Some(v) if v > 0 => Ok(v),
        Some(v) if v < 0 => Err(Erro::campo(campo, "O valor não pode ser negativo.")),
        _ if obrigatorio => Err(Erro::campo(campo, "Digite o valor.")),
        _ => Ok(0),
    }
}

fn ler_data_ou(conn: &Connection, texto: &str, campo: &str, padrao: Option<String>) -> Resultado<String> {
    match fiscal::ler_data(texto).map_err(|m| Erro::campo(campo, m))? {
        Some(d) => Ok(d),
        None => match padrao {
            Some(p) => Ok(p),
            None => fiscal::hoje(conn),
        },
    }
}

// ---------------------------------------------------------------------------
// Lançar.
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LancamentoEntrada {
    pub fornecedor_id: String,
    pub categoria_id: String,
    pub descricao: String,
    pub documento: String,
    pub valor: String,
    pub parcelas: i64,
    /// Vazio = hoje.
    pub primeiro_vencimento: String,
    pub observacoes: String,
    /// Mês a que a conta se refere ("10/2026"), para a DRE. Vazio = o mês
    /// do vencimento de cada parcela.
    pub competencia: String,
}

/// "10/2026", "10/26", "2026-10" → "2026-10". Vazio = sem competência.
pub fn ler_competencia(texto: &str) -> Resultado<Option<String>> {
    let t = texto.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let erro = || Erro::campo("competencia", "Competência inválida (use mês/ano, ex.: 10/2026).");
    let partes: Vec<&str> = t.split(['/', '-', '.']).collect();
    let (m, a) = match partes.as_slice() {
        [a, m] if a.len() == 4 => (*m, *a),
        [m, a] => (*m, *a),
        _ => return Err(erro()),
    };
    let (Ok(m), Ok(mut a)) = (m.parse::<u32>(), a.parse::<i32>()) else { return Err(erro()) };
    if a < 100 {
        a += 2000;
    }
    if !(1..=12).contains(&m) || !(2000..=2100).contains(&a) {
        return Err(erro());
    }
    Ok(Some(format!("{a:04}-{m:02}")))
}

/// "2026-10" → "10/2026".
pub fn escrever_competencia(c: &str) -> String {
    if c.len() == 7 {
        format!("{}/{}", &c[5..7], &c[..4])
    } else {
        c.to_string()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParcelaPrevia {
    pub numero: i64,
    pub vencimento: String,
    pub valor: String,
}

/// Parcelas mensais a partir do 1º vencimento (vazio = hoje).
pub fn previa(conn: &Connection, valor: i64, parcelas: i64, primeiro: &str) -> Resultado<Vec<(String, i64)>> {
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
    let inicio = ler_iso(&ler_data_ou(conn, primeiro, "primeiroVencimento", None)?)?;
    Ok(parcelar(inicio, inicio.day(), valor, n))
}

pub fn previa_texto(conn: &Connection, e: &LancamentoEntrada) -> Resultado<Vec<ParcelaPrevia>> {
    let valor = numeros::ler_dinheiro(&e.valor).map_err(|m| Erro::campo("valor", m))?.unwrap_or(0);
    Ok(previa(conn, valor, e.parcelas, &e.primeiro_vencimento)?
        .into_iter()
        .enumerate()
        .map(|(i, (v, x))| ParcelaPrevia {
            numero: i as i64 + 1,
            vencimento: fiscal::data_br(&v),
            valor: numeros::escrever_dinheiro(x),
        })
        .collect())
}

fn categoria_valida(conn: &Connection, id: &str) -> Resultado<Option<String>> {
    if id.is_empty() {
        return Ok(None);
    }
    let existe = conn.query_row("SELECT 1 FROM categoria WHERE id = ?1", [id], |_| Ok(())).optional()?.is_some();
    if !existe {
        return Err(Erro::campo("categoriaId", "Categoria não encontrada."));
    }
    Ok(Some(id.to_string()))
}

fn fornecedor_valido(conn: &Connection, id: &str) -> Resultado<Option<String>> {
    if id.is_empty() {
        return Ok(None);
    }
    crate::cadastros::fornecedor::conferir_selecao_fornecedor(conn, id, "fornecedorId")?;
    let existe = conn.query_row("SELECT 1 FROM pessoa WHERE id = ?1", [id], |_| Ok(())).optional()?.is_some();
    if !existe {
        return Err(Erro::campo("fornecedorId", "Fornecedor não encontrado."));
    }
    Ok(Some(id.to_string()))
}

#[allow(clippy::too_many_arguments)]
fn gravar(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    fornecedor_id: Option<&str>,
    compra_id: Option<&str>,
    categoria_id: Option<&str>,
    descricao: &str,
    documento: &str,
    observacoes: &str,
    competencia: Option<&str>,
    lista: &[(String, i64)],
) -> Resultado<Vec<String>> {
    let agora = tempo::agora();
    let mut ids = Vec::new();
    for (i, (venc, valor)) in lista.iter().enumerate() {
        let id = tempo::novo_id();
        conn.execute(
            "INSERT INTO conta_pagar (id, fornecedor_id, compra_id, categoria_id, descricao, documento, parcela, parcelas,
                                      valor, vencimento, observacoes, criado_em, criado_por, dispositivo, competencia)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                id,
                fornecedor_id,
                compra_id,
                categoria_id,
                descricao,
                documento,
                i as i64 + 1,
                lista.len() as i64,
                valor,
                venc,
                observacoes,
                agora,
                usuario_id,
                dispositivo,
                competencia
            ],
        )?;
        ids.push(id);
    }
    Ok(ids)
}

/// Lança uma conta a pagar (em uma ou mais parcelas).
pub fn lancar(conn: &Connection, dispositivo: &str, usuario_id: &str, e: &LancamentoEntrada) -> Resultado<Vec<String>> {
    let fornecedor = fornecedor_valido(conn, &e.fornecedor_id)?;
    let categoria = categoria_valida(conn, &e.categoria_id)?;
    let mut descricao = texto::limpar(&e.descricao);
    if descricao.is_empty() {
        if let Some(f) = &fornecedor {
            descricao = conn.query_row("SELECT nome FROM pessoa WHERE id = ?1", [f], |l| l.get(0))?;
        }
    }
    if descricao.is_empty() {
        return Err(Erro::campo("descricao", "Diga do que é a conta (ex.: aluguel de outubro)."));
    }
    if texto::tamanho(&descricao) > 80 {
        return Err(Erro::campo("descricao", "Use no máximo 80 letras."));
    }
    let documento: String = texto::limpar(&e.documento).chars().take(40).collect();
    let valor = ler_valor(&e.valor, "valor", true)?;
    let lista = previa(conn, valor, e.parcelas, &e.primeiro_vencimento)?;
    let observacoes: String = texto::limpar(&e.observacoes).chars().take(300).collect();
    let competencia = ler_competencia(&e.competencia)?;
    let ids = gravar(
        conn,
        dispositivo,
        usuario_id,
        fornecedor.as_deref(),
        None,
        categoria.as_deref(),
        &descricao,
        &documento,
        &observacoes,
        competencia.as_deref(),
        &lista,
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "pagar.lancar",
        "conta_pagar",
        &ids[0],
        &[format!("{descricao}: R$ {} em {} parcela(s)", numeros::escrever_dinheiro(valor), lista.len())],
    )?;
    Ok(ids)
}

/// Duplicatas de uma nota de compra (ou nada, se a nota não traz parcelas).
pub fn duplicatas_da_compra(conn: &Connection, compra_id: &str) -> Resultado<Vec<nfe_xml::Duplicata>> {
    let xml: String = conn
        .query_row("SELECT xml FROM compra WHERE id = ?1", [compra_id], |l| l.get(0))
        .optional()?
        .unwrap_or_default();
    if xml.is_empty() {
        return Ok(vec![]);
    }
    Ok(nfe_xml::ler(&xml).map(|n| n.duplicatas).unwrap_or_default())
}

/// Ao lançar a compra: as duplicatas da nota viram contas a pagar.
/// Devolve quantas parcelas foram lançadas.
pub(crate) fn criar_da_compra(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    compra_id: &str,
    dups: &[nfe_xml::Duplicata],
) -> Resultado<usize> {
    let (fornecedor_id, numero, gerar): (Option<String>, String, bool) =
        conn.query_row("SELECT fornecedor_id, numero, gerar_pagar FROM compra WHERE id = ?1", [compra_id], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?))
        })?;
    if !gerar {
        return Ok(0);
    }
    let ja: i64 = conn.query_row(
        "SELECT COUNT(*) FROM conta_pagar WHERE compra_id = ?1 AND cancelado_em IS NULL",
        [compra_id],
        |l| l.get(0),
    )?;
    if ja > 0 {
        return Ok(0);
    }
    if dups.is_empty() {
        return Ok(0);
    }
    let nome: String = match &fornecedor_id {
        Some(f) => {
            conn.query_row("SELECT nome FROM pessoa WHERE id = ?1", [f], |l| l.get(0)).optional()?.unwrap_or_default()
        }
        None => String::new(),
    };
    let descricao: String = format!("NF {numero} · {nome}").chars().take(80).collect();
    let lista: Vec<(String, i64)> = dups.iter().map(|d| (d.vencimento.clone(), d.valor)).collect();
    let ids = gravar(
        conn,
        dispositivo,
        usuario_id,
        fornecedor_id.as_deref(),
        Some(compra_id),
        Some("cat-fornecedores"),
        &descricao,
        &numero,
        "",
        None,
        &lista,
    )?;
    // Os números das duplicatas vão no documento ("12345/001").
    for (id, d) in ids.iter().zip(dups) {
        if !d.numero.is_empty() {
            conn.execute(
                "UPDATE conta_pagar SET documento = ?2 WHERE id = ?1",
                params![id, format!("{numero}/{}", d.numero)],
            )?;
        }
    }
    Ok(ids.len())
}

/// Ao estornar a compra: as parcelas dela saem (se nenhuma foi paga).
pub fn cancelar_da_compra(conn: &Connection, usuario_id: &str, compra_id: &str) -> Resultado<()> {
    let pagas: i64 = conn.query_row(
        "SELECT COUNT(*) FROM conta_pagar_saldo WHERE compra_id = ?1 AND cancelado_em IS NULL AND pago > 0",
        [compra_id],
        |l| l.get(0),
    )?;
    if pagas > 0 {
        return Err(Erro::validacao(
            "Esta compra tem parcela paga no Financeiro. Estorne o pagamento antes de estornar a compra.",
        ));
    }
    conn.execute(
        "UPDATE conta_pagar SET cancelado_em = ?2, cancelado_por = ?3, motivo_cancelamento = 'Compra estornada'
          WHERE compra_id = ?1 AND cancelado_em IS NULL",
        params![compra_id, tempo::agora(), usuario_id],
    )?;
    Ok(())
}

/// A conta de uma compra já estornada em outro computador, que aqui ainda está em aberto: paga agora, o dinheiro sairia por
/// uma compra que não vale mais; mudada ou tirada, os computadores ficariam com duas versões da mesma conta.
const COMPRA_ESTORNADA: crate::sync::Desfeito = crate::sync::Desfeito {
    comando: crate::operacoes::ESTORNAR_COMPRA,
    fato: "A compra desta conta foi estornada",
    em_instantes: "Em instantes a conta sai daqui.",
    por_la: "Nos outros computadores a conta já saiu: confira por lá.",
    aqui_tambem: "Estorne a compra aqui também, em Compras, e a conta sai daqui.",
};

fn exigir_compra_valendo(conn: &Connection, conta_id: &str) -> Resultado<()> {
    let compra: Option<String> =
        conn.query_row("SELECT compra_id FROM conta_pagar WHERE id = ?1", [conta_id], |l| l.get(0))?;
    compra.map_or(Ok(()), |compra| COMPRA_ESTORNADA.exigir(conn, &compra))
}

/// Tira uma parcela (lançada errada, paga por fora...). Sem pagamento.
pub fn cancelar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, motivo: &str) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "conta_pagar", id)?;
    let (pago, cancelada, descricao): (i64, Option<String>, String) = conn
        .query_row("SELECT pago, cancelado_em, descricao FROM conta_pagar_saldo WHERE id = ?1", [id], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?))
        })
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Conta".into()))?;
    if cancelada.is_some() {
        return Err(Erro::validacao("Esta conta já foi tirada."));
    }
    exigir_compra_valendo(conn, id)?;
    if pago > 0 {
        return Err(Erro::validacao("Esta conta já tem pagamento. Estorne o pagamento antes."));
    }
    let motivo = texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga o motivo."));
    }
    conn.execute(
        "UPDATE conta_pagar SET cancelado_em = ?2, cancelado_por = ?3, motivo_cancelamento = ?4 WHERE id = ?1",
        params![id, tempo::agora(), usuario_id, motivo],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "pagar.cancelar",
        "conta_pagar",
        id,
        &[format!("{descricao} · {motivo}")],
    )?;
    Ok(())
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AlteracaoEntrada {
    pub id: String,
    pub descricao: String,
    pub categoria_id: String,
    pub documento: String,
    pub valor: String,
    pub vencimento: String,
    pub observacoes: String,
    /// Mês de competência ("10/2026"). Ausente = não muda; vazio = tira.
    pub competencia: Option<String>,
}

/// Corrige uma parcela (vencimento, valor, descrição, categoria).
pub fn alterar(conn: &Connection, dispositivo: &str, usuario_id: &str, e: &AlteracaoEntrada) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "conta_pagar", &e.id)?;
    #[allow(clippy::type_complexity)]
    let (pago, cancelada, antes_valor, antes_venc, antes_desc, antes_comp, antes_cat, antes_doc, antes_obs): (
        i64,
        Option<String>,
        i64,
        String,
        String,
        Option<String>,
        Option<String>,
        String,
        String,
    ) = conn
        .query_row(
            "SELECT pago, cancelado_em, valor, vencimento, descricao, competencia, categoria_id, documento, observacoes
               FROM conta_pagar_saldo WHERE id = ?1",
            [&e.id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?, l.get(7)?, l.get(8)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Conta".into()))?;
    if cancelada.is_some() {
        return Err(Erro::validacao("Esta conta foi tirada."));
    }
    exigir_compra_valendo(conn, &e.id)?;
    let descricao = texto::limpar(&e.descricao);
    if descricao.is_empty() {
        return Err(Erro::campo("descricao", "Diga do que é a conta."));
    }
    if texto::tamanho(&descricao) > 80 {
        return Err(Erro::campo("descricao", "Use no máximo 80 letras."));
    }
    let categoria = categoria_valida(conn, &e.categoria_id)?;
    let valor = ler_valor(&e.valor, "valor", true)?;
    if valor < pago {
        return Err(Erro::campo(
            "valor",
            format!("Já foram pagos R$ {}. O valor não pode ser menor.", numeros::escrever_dinheiro(pago)),
        ));
    }
    let vencimento = fiscal::ler_data(&e.vencimento)
        .map_err(|m| Erro::campo("vencimento", m))?
        .ok_or_else(|| Erro::campo("vencimento", "Digite o vencimento."))?;
    let competencia = match &e.competencia {
        Some(t) => ler_competencia(t)?,
        None => antes_comp.clone(),
    };
    let documento: String = texto::limpar(&e.documento).chars().take(40).collect();
    let observacoes: String = texto::limpar(&e.observacoes).chars().take(300).collect();
    conn.execute("UPDATE conta_pagar SET competencia = ?2 WHERE id = ?1", params![e.id, competencia])?;
    conn.execute(
        "UPDATE conta_pagar SET descricao = ?2, categoria_id = ?3, documento = ?4, valor = ?5, vencimento = ?6, observacoes = ?7
          WHERE id = ?1",
        params![e.id, descricao, categoria, documento, valor, vencimento, observacoes],
    )?;
    let mut detalhes = Vec::new();
    if antes_desc != descricao {
        detalhes.push(format!("Descrição: {antes_desc} → {descricao}"));
    }
    // A categoria decide em que linha da DRE o gasto entra.
    if antes_cat != categoria {
        let nome = |id: &Option<String>| -> Resultado<String> {
            let n: Option<String> =
                conn.query_row("SELECT nome FROM categoria WHERE id = ?1", [id], |l| l.get(0)).optional()?;
            Ok(n.unwrap_or_else(|| "sem categoria".into()))
        };
        detalhes.push(format!("Categoria: {} → {}", nome(&antes_cat)?, nome(&categoria)?));
    }
    if antes_valor != valor {
        detalhes.push(format!(
            "Valor: {} → {}",
            numeros::escrever_dinheiro(antes_valor),
            numeros::escrever_dinheiro(valor)
        ));
    }
    if antes_venc != vencimento {
        detalhes.push(format!("Vencimento: {} → {}", fiscal::data_br(&antes_venc), fiscal::data_br(&vencimento)));
    }
    if antes_comp != competencia {
        let t = |c: &Option<String>| c.as_deref().map(escrever_competencia).unwrap_or_else(|| "pelo vencimento".into());
        detalhes.push(format!("Competência: {} → {}", t(&antes_comp), t(&competencia)));
    }
    let ou_vazio = |t: &str| if t.is_empty() { "em branco".to_string() } else { t.to_string() };
    for (campo, antes, agora) in [("Documento", &antes_doc, &documento), ("Observações", &antes_obs, &observacoes)] {
        if antes != agora {
            detalhes.push(format!("{campo}: {} → {}", ou_vazio(antes), ou_vazio(agora)));
        }
    }
    if !detalhes.is_empty() {
        auditoria::registrar(conn, dispositivo, Some(usuario_id), "pagar.alterar", "conta_pagar", &e.id, &detalhes)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Listas.
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parcela {
    pub id: String,
    pub descricao: String,
    pub fornecedor: String,
    pub fornecedor_id: String,
    pub categoria: String,
    pub categoria_id: String,
    pub documento: String,
    pub compra_id: String,
    /// "2/3"
    pub parcela: String,
    pub vencimento: String,
    pub valor: String,
    pub pago: String,
    pub saldo: String,
    pub dias_atraso: i64,
    /// aberta, hoje, vencida, paga, cancelada
    pub situacao: String,
    pub observacoes: String,
    /// Mês de competência ("10/2026"); vazio = pelo vencimento.
    pub competencia: String,
    #[serde(skip)]
    pub v_saldo: i64,
}

const SELECAO: &str = "SELECT c.id, c.descricao, COALESCE(p.nome, ''), COALESCE(c.fornecedor_id, ''), COALESCE(g.nome, ''),
                              COALESCE(c.categoria_id, ''), c.documento, COALESCE(c.compra_id, ''), c.parcela, c.parcelas,
                              c.vencimento, c.valor, c.pago, c.cancelado_em IS NOT NULL, c.observacoes,
                              COALESCE(c.competencia, '')
                         FROM conta_pagar_saldo c
                         LEFT JOIN pessoa p ON p.id = c.fornecedor_id
                         LEFT JOIN categoria g ON g.id = c.categoria_id";

fn ler_linhas(conn: &Connection, sql: &str, valores: &[&dyn rusqlite::ToSql]) -> Resultado<Vec<Parcela>> {
    let hoje = fiscal::hoje(conn)?;
    let mut c = conn.prepare(sql)?;
    let linhas = c.query_map(valores, |l| {
        let vencimento: String = l.get(10)?;
        let valor: i64 = l.get(11)?;
        let pago: i64 = l.get(12)?;
        let cancelada: bool = l.get(13)?;
        Ok((
            l.get::<_, String>(0)?,
            l.get::<_, String>(1)?,
            l.get::<_, String>(2)?,
            l.get::<_, String>(3)?,
            l.get::<_, String>(4)?,
            l.get::<_, String>(5)?,
            l.get::<_, String>(6)?,
            l.get::<_, String>(7)?,
            format!("{}/{}", l.get::<_, i64>(8)?, l.get::<_, i64>(9)?),
            vencimento,
            valor,
            pago,
            cancelada,
            l.get::<_, String>(14)?,
            l.get::<_, String>(15)?,
        ))
    })?;
    let mut lista = Vec::new();
    for linha in linhas {
        let (
            id,
            descricao,
            fornecedor,
            fornecedor_id,
            categoria,
            categoria_id,
            documento,
            compra_id,
            parcela,
            vencimento,
            valor,
            pago,
            cancelada,
            observacoes,
            competencia,
        ) = linha?;
        let saldo = (valor - pago).max(0);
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
            descricao,
            fornecedor,
            fornecedor_id,
            categoria,
            categoria_id,
            documento,
            compra_id,
            parcela,
            dias_atraso: if saldo > 0 && !cancelada { dias_entre(&vencimento, &hoje).max(0) } else { 0 },
            vencimento: fiscal::data_br(&vencimento),
            valor: numeros::escrever_dinheiro(valor),
            pago: numeros::escrever_dinheiro(pago),
            saldo: numeros::escrever_dinheiro(saldo),
            situacao: situacao.into(),
            observacoes,
            competencia: escrever_competencia(&competencia),
            v_saldo: saldo,
        });
    }
    Ok(lista)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Painel {
    pub creditos: Vec<CreditoFornecedor>,
    pub total: String,
    pub vencido: String,
    pub vence_hoje: String,
    pub vence_7_dias: String,
    pub parcelas: Vec<Parcela>,
}

/// Contas: "abertas" (em aberto, vencidas primeiro), "pagas" (as últimas
/// pagas) ou "todas". O texto procura na descrição, fornecedor, documento
/// ou categoria.
pub fn painel(conn: &Connection, busca: &str, quais: &str) -> Resultado<Painel> {
    painel_de(conn, busca, quais, None)
}

pub(crate) fn painel_de(conn: &Connection, busca: &str, quais: &str, apenas: Option<&str>) -> Resultado<Painel> {
    painel_visivel(conn, busca, quais, apenas, true)
}

fn painel_visivel(
    conn: &Connection,
    busca: &str,
    quais: &str,
    apenas: Option<&str>,
    ver_documentos: bool,
) -> Resultado<Painel> {
    let hoje = fiscal::hoje(conn)?;
    let semana = iso(ler_iso(&hoje)? + Duration::days(7));
    let (total, vencido, vence_hoje, vence_7): (i64, i64, i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(valor - pago), 0),
                COALESCE(SUM(CASE WHEN vencimento < ?1 THEN valor - pago END), 0),
                COALESCE(SUM(CASE WHEN vencimento = ?1 THEN valor - pago END), 0),
                COALESCE(SUM(CASE WHEN vencimento > ?1 AND vencimento <= ?2 THEN valor - pago END), 0)
           FROM conta_pagar_saldo WHERE cancelado_em IS NULL AND valor > pago",
        params![hoje, semana],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
    )?;
    let filtro = texto::palavras_json(busca);
    let (onde, ordem) = match quais {
        "pagas" => ("c.cancelado_em IS NULL AND c.valor <= c.pago", "c.vencimento DESC"),
        "todas" => ("1 = 1", "c.vencimento DESC"),
        "nenhuma" => ("0 = 1", "c.vencimento"),
        _ => ("c.cancelado_em IS NULL AND c.valor > c.pago", "c.vencimento, c.descricao"),
    };
    let sql = format!(
        "{SELECAO} WHERE {onde}
            AND (?2 IS NULL OR NOT EXISTS (SELECT 1 FROM comissao_fechamento f
                    WHERE f.conta_pagar_id = c.id AND f.usuario_id IS NOT ?2 AND f.usuario_id NOT IN (SELECT anterior FROM usuario_vinculo WHERE principal=?2)))
            AND NOT EXISTS (SELECT 1 FROM json_each(?1) AS t WHERE instr(normalizar(
                  CASE WHEN ?3 THEN c.descricao || ' ' || c.documento
                       WHEN upper(c.descricao) GLOB 'NF [0-9]*' THEN
                          CASE WHEN instr(c.descricao,' · ') > 0 THEN substr(c.descricao,instr(c.descricao,' · ')+3) ELSE '' END
                       ELSE c.descricao END
                  || ' ' || COALESCE(p.nome, '') || ' ' || COALESCE(g.nome, '')),t.value)=0)
          ORDER BY {ordem} LIMIT 500"
    );
    let parcelas = ler_linhas(conn, &sql, &[&filtro, &apenas, &ver_documentos])?;
    Ok(Painel {
        creditos: creditos(conn, None)?,
        total: numeros::escrever_dinheiro(total),
        vencido: numeros::escrever_dinheiro(vencido),
        vence_hoje: numeros::escrever_dinheiro(vence_hoje),
        vence_7_dias: numeros::escrever_dinheiro(vence_7),
        parcelas,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PagamentoLinha {
    pub id: String,
    pub credito: String,
    pub data: String,
    pub forma: String,
    pub origem: String,
    pub valor: String,
    pub juros: String,
    pub desconto: String,
    pub total: String,
    pub cheque_numero: String,
    pub usuario: String,
    pub estornado: bool,
    pub motivo_estorno: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ficha {
    pub parcela: Parcela,
    pub credito_fornecedor: String,
    pub pagamentos: Vec<PagamentoLinha>,
    pub motivo_cancelamento: String,
}

// O nome e a categoria da conta podem ter sido corrigidos depois do fechamento.
pub(crate) fn veio_de_comissao(conn: &Connection, conta_id: &str) -> Resultado<bool> {
    Ok(conn.query_row("SELECT EXISTS(SELECT 1 FROM comissao_fechamento WHERE conta_pagar_id=?1)", [conta_id], |l| {
        l.get(0)
    })?)
}

pub fn ficha(conn: &Connection, id: &str) -> Resultado<Ficha> {
    let parcela = ler_linhas(conn, &format!("{SELECAO} WHERE c.id = ?1"), &[&id])?
        .into_iter()
        .next()
        .ok_or_else(|| Erro::NaoEncontrado("Conta".into()))?;
    let motivo_cancelamento: String =
        conn.query_row("SELECT motivo_cancelamento FROM conta_pagar WHERE id = ?1", [id], |l| l.get(0))?;
    let mut c = conn.prepare(
        "SELECT g.id, g.data, g.forma, COALESCE(l.nome, CASE WHEN g.sessao_id IS NOT NULL THEN 'Gaveta do caixa' ELSE '' END),
                g.valor, g.juros, g.desconto, g.cheque_numero, COALESCE(u.nome, ''), g.estornado_em IS NOT NULL, g.motivo_estorno,g.credito
           FROM pagamento g
           LEFT JOIN conta_loja l ON l.id = g.conta_loja_id
           LEFT JOIN usuario u ON u.id = g.usuario_id
          WHERE g.conta_pagar_id = ?1 ORDER BY g.criado_em DESC",
    )?;
    let pagamentos = c
        .query_map([id], |l| {
            let valor: i64 = l.get(4)?;
            let juros: i64 = l.get(5)?;
            let desconto: i64 = l.get(6)?;
            Ok(PagamentoLinha {
                credito: numeros::escrever_dinheiro(l.get(11)?),
                id: l.get(0)?,
                data: fiscal::data_br(&l.get::<_, String>(1)?),
                forma: nome_forma(&l.get::<_, String>(2)?).to_string(),
                origem: l.get(3)?,
                valor: numeros::escrever_dinheiro(valor),
                juros: numeros::escrever_dinheiro(juros),
                desconto: numeros::escrever_dinheiro(desconto),
                total: numeros::escrever_dinheiro(numeros::somar([valor, juros, -desconto]).unwrap_or(0)),
                cheque_numero: l.get(7)?,
                usuario: l.get(8)?,
                estornado: l.get(9)?,
                motivo_estorno: l.get(10)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let credito_fornecedor = numeros::escrever_dinheiro(numeros::soma(
        creditos(conn, Some(&parcela.fornecedor_id))?.into_iter().map(|c| c.saldo),
    )?);
    Ok(Ficha { parcela, pagamentos, motivo_cancelamento, credito_fornecedor })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditoFornecedor {
    pub fornecedor_id: String,
    pub fornecedor: String,
    pub numero: String,
    pub valor: String,
    #[serde(skip)]
    repasse: String,
    #[serde(skip)]
    cheque: String,
    #[serde(skip)]
    saldo: i64,
}

fn creditos(conn: &Connection, fornecedor: Option<&str>) -> Resultado<Vec<CreditoFornecedor>> {
    let mut consulta = conn.prepare(
        "SELECT c.fornecedor_id,p.nome,c.numero,c.saldo,c.repasse_id,c.cheque_id
        FROM credito_fornecedor c JOIN pessoa p ON p.id=c.fornecedor_id WHERE c.saldo>0
        AND (?1 IS NULL OR c.fornecedor_id=?1) ORDER BY p.nome,c.situacao_em,c.repasse_id",
    )?;
    let linhas = consulta.query_map([fornecedor], |l| {
        let saldo = l.get(3)?;
        Ok(CreditoFornecedor {
            fornecedor_id: l.get(0)?,
            fornecedor: l.get(1)?,
            numero: l.get(2)?,
            valor: numeros::escrever_dinheiro(saldo),
            saldo,
            repasse: l.get(4)?,
            cheque: l.get(5)?,
        })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ContaRepasse {
    conta_id: String,
    valor: String,
}

/// Todas as parcelas são conferidas antes da primeira baixa. O valor
/// enviado pela tela é o saldo que ela mostrou, nunca a ordem do rateio.
pub(crate) fn aplicar_repasse(
    conn: &Connection,
    disp: &str,
    usuario: &str,
    repasse: &str,
    fornecedor: &str,
    cheque: (&str, i64),
    contas: &[ContaRepasse],
) -> Resultado<i64> {
    let mut vistas = std::collections::HashSet::new();
    let mut partes = Vec::new();
    for conta in contas {
        let id = &conta.conta_id;
        if !vistas.insert(id) {
            return Err(Erro::campo("contas", "A mesma conta foi marcada duas vezes."));
        }
        crate::sync::exigir_editavel(conn, "conta_pagar", id)?;
        let (vence,saldo):(String,i64)=conn.query_row(
            "SELECT vencimento,valor-pago FROM conta_pagar_saldo WHERE id=?1 AND fornecedor_id=?2 AND cancelado_em IS NULL
             AND NOT EXISTS(SELECT 1 FROM comissao_fechamento WHERE conta_pagar_id=?1)",
            params![id,fornecedor],|l|Ok((l.get(0)?,l.get(1)?))).optional()?
            .ok_or_else(||Erro::campo("contas","Confira as contas do mesmo fornecedor."))?;
        exigir_compra_valendo(conn, id)?;
        if saldo <= 0 || ler_valor(&conta.valor, "contas", true)? != saldo {
            return Err(Erro::campo("contas", "O saldo de uma conta mudou. Confira de novo."));
        }
        partes.push((vence, id, saldo));
    }
    partes.sort();
    let (numero, valor) = cheque;
    let mut sobra = valor;
    for (_, id, saldo) in partes {
        if sobra == 0 {
            break;
        }
        let pago = sobra.min(saldo);
        baixas::pagar_por_repasse(conn, id, pago, numero, usuario, disp, repasse)?;
        auditoria::registrar(
            conn,
            disp,
            Some(usuario),
            "pagar.pagar",
            "conta_pagar",
            id,
            &[format!("Cheque de cliente nº {numero} · abateu R$ {}", numeros::escrever_dinheiro(pago))],
        )?;
        sobra -= pago;
    }
    Ok(valor - sobra)
}

pub(crate) fn desfazer_repasse(conn: &Connection, disp: &str, usuario: &str, cheque: &str) -> Resultado<()> {
    let Some((repasse, valor)) = conn
        .query_row(
            "SELECT repasse_id,valor_aplicado FROM cheque WHERE id=?1 AND repasse_id IS NOT NULL",
            [cheque],
            |l| Ok((l.get::<_, String>(0)?, l.get::<_, i64>(1)?)),
        )
        .optional()?
    else {
        return Ok(());
    };
    let gasto: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pagamento p,json_each(p.origens_credito) i
       WHERE p.credito>0 AND p.estornado_em IS NULL AND json_extract(i.value,'$.id')=?1)",
        [&repasse],
        |l| l.get(0),
    )?;
    if gasto {
        return Err(Erro::validacao(
            "O crédito deste cheque já foi usado. Estorne esse pagamento em A pagar antes de desfazer o repasse.",
        ));
    }
    let partes = conn
        .prepare("SELECT id,conta_pagar_id,valor FROM pagamento WHERE repasse_id=?1 AND estornado_em IS NULL")?
        .query_map([&repasse], |l| Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?, l.get::<_, i64>(2)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    if numeros::soma(partes.iter().map(|p| p.2))? != valor {
        return Err(Erro::validacao("O repasse ainda está incompleto. Aguarde os outros caixas."));
    }
    for (id, conta, _) in partes {
        crate::sync::exigir_editavel(conn, "pagamento", &id)?;
        baixas::estornar_parte_repasse(conn, &id, usuario)?;
        auditoria::registrar(
            conn,
            disp,
            Some(usuario),
            "pagar.estornar",
            "conta_pagar",
            &conta,
            &["Repasse do cheque desfeito.".to_owned()],
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Pagar.
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PagamentoEntrada {
    pub conta_id: String,
    pub total_conferido: Option<String>,
    pub desconto_conferido: Option<String>,
    pub credito: String,
    /// Quanto abate da parcela (vazio = tudo o que falta).
    pub valor: String,
    pub juros: String,
    pub desconto: String,
    /// Vazio = hoje. No cheque, o "bom para".
    pub data: String,
    pub forma: String,
    /// Id da conta da loja, ou "gaveta" (o caixa aberto deste computador).
    pub origem: String,
    pub cheque_numero: String,
    pub observacoes: String,
}

struct ValoresPagamento {
    descricao: String,
    valor: i64,
    juros: i64,
    desconto: i64,
    credito: i64,
    total: i64,
}

fn calcular_pagamento(conn: &Connection, e: &PagamentoEntrada) -> Resultado<ValoresPagamento> {
    let (descricao, valor_conta, pago, cancelada): (String, i64, i64, Option<String>) = conn
        .query_row(
            "SELECT descricao, valor, pago, cancelado_em FROM conta_pagar_saldo WHERE id = ?1",
            [&e.conta_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Conta".into()))?;
    if cancelada.is_some() {
        return Err(Erro::validacao("Esta conta foi tirada."));
    }
    if conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM comissao_fechamento WHERE conta_pagar_id=?1 AND cancelado_em IS NOT NULL)",
        [&e.conta_id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(Erro::validacao("O fechamento desta comissão foi desfeito. Confira a lista de comissões."));
    }
    if conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM comissao_fechamento f
           JOIN comissao_sobreposta s ON f.id IN (s.primeiro,s.segundo)
          WHERE f.conta_pagar_id=?1)",
        [&e.conta_id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(Erro::validacao(
            "Há dois fechamentos de comissão para os mesmos dias. Confira os dois no Financeiro antes de pagar.",
        ));
    }
    exigir_compra_valendo(conn, &e.conta_id)?;
    let saldo = valor_conta - pago;
    if saldo <= 0 {
        return Err(Erro::validacao("Esta conta já está paga."));
    }
    // T085 (AUD-B-4): vazio = tudo o que falta; um 0 digitado é recusado (antes, pagava o saldo inteiro).
    let valor = match ler_valor(&e.valor, "valor", false)? {
        0 if e.valor.trim().is_empty() => saldo,
        0 => return Err(Erro::campo("valor", "Digite quanto pagar, ou deixe em branco para pagar tudo o que falta.")),
        v => v,
    };
    if valor > saldo {
        return Err(Erro::campo(
            "valor",
            format!("Falta pagar só R$ {}. Juros vão no campo de juros.", numeros::escrever_dinheiro(saldo)),
        ));
    }
    let juros = ler_valor(&e.juros, "juros", false)?;
    let desconto = numeros::ler_desconto(&e.desconto, valor).map_err(|m| Erro::campo("desconto", m))?;
    if desconto > numeros::soma([valor, juros])? {
        return Err(Erro::campo("desconto", "O desconto é maior que o pagamento."));
    }
    let credito = ler_valor(&e.credito, "credito", false)?;
    let total = numeros::soma([valor, juros, -desconto, -credito])?;
    if total < 0 || credito > valor {
        return Err(Erro::campo("credito", "Confira o crédito. Ele não pode passar do valor a pagar."));
    }
    Ok(ValoresPagamento { descricao, valor, juros, desconto, credito, total })
}

/// Paga uma parcela (inteira ou em parte). Devolve o id do pagamento.
pub fn pagar(conn: &Connection, dispositivo: &str, usuario_id: &str, e: &PagamentoEntrada) -> Resultado<String> {
    crate::sync::exigir_editavel(conn, "conta_pagar", &e.conta_id)?;
    let ValoresPagamento { descricao, valor, juros, desconto, credito, total } = calcular_pagamento(conn, e)?;
    if e.total_conferido.as_ref().is_some_and(|t| *t != numeros::escrever_dinheiro(total))
        || e.desconto_conferido.as_ref().is_some_and(|t| *t != numeros::escrever_dinheiro(desconto))
    {
        return Err(Erro::campo("totalConferido", "O total ou o desconto mudou. Confira a conta e confirme de novo."));
    }
    if !FORMAS.iter().any(|f| f.0 == e.forma) {
        return Err(Erro::campo("forma", "Escolha como foi pago."));
    }
    let so_credito = credito > 0 && total == 0;
    let em_cheque = e.forma == "cheque" && total > 0;
    let hoje = fiscal::hoje(conn)?;
    let data = ler_data_ou(conn, &e.data, "data", None)?;
    if !em_cheque && data > hoje {
        return Err(Erro::campo(
            "data",
            "A data do pagamento não pode ser depois de hoje (só no cheque, o “bom para”).",
        ));
    }
    let cheque_numero: String =
        if em_cheque { texto::limpar(&e.cheque_numero).chars().take(20).collect() } else { String::new() };
    if em_cheque && cheque_numero.is_empty() {
        return Err(Erro::campo("chequeNumero", "Digite o número do cheque."));
    }
    let mut origens = Vec::new();
    if credito > 0 {
        let fornecedor: String =
            conn.query_row("SELECT COALESCE(fornecedor_id,'') FROM conta_pagar WHERE id=?1", [&e.conta_id], |l| {
                l.get(0)
            })?;
        let mut falta = credito;
        for c in creditos(conn, Some(&fornecedor))? {
            crate::sync::exigir_editavel(conn, "cheque", &c.cheque)?;
            let usar = falta.min(c.saldo);
            origens.push(serde_json::json!({"id":c.repasse,"valor":usar,"numero":c.numero}));
            falta -= usar;
            if falta == 0 {
                break;
            }
        }
        if falta > 0 {
            return Err(Erro::campo("credito", "O crédito do fornecedor mudou. Confira o saldo e tente de novo."));
        }
    }
    let id = tempo::novo_id();
    let (conta_loja, sessao, movimento): (Option<String>, Option<String>, Option<String>) = if total == 0 {
        (None, None, None)
    } else if e.origem == "gaveta" {
        if e.forma != "dinheiro" {
            return Err(Erro::campo("origem", "Da gaveta, só em dinheiro."));
        }
        if data != hoje {
            return Err(Erro::campo("data", "Da gaveta, o pagamento é hoje."));
        }
        // 016 T076 (D-T076-P1): com o caixa da loja toda, só se paga da gaveta no computador dela.
        caixa::exigir_gaveta_para_dinheiro(conn, dispositivo, "pague por lá, ou escolha outra conta.").map_err(
            |e| match e {
                Erro::Validacao { mensagem, .. } => Erro::campo("origem", mensagem),
                outro => outro,
            },
        )?;
        let s = caixa::sessao_aberta(conn, dispositivo)?
            .ok_or_else(|| Erro::campo("origem", "O caixa deste computador está fechado."))?;
        let mov = caixa::movimentar_com_conta(
            conn,
            dispositivo,
            usuario_id,
            "sangria",
            &numeros::escrever_dinheiro(total),
            &format!("Pagamento: {descricao}"),
            None,
        )
        .map_err(|e| match e {
            Erro::Validacao { mensagem, .. } => Erro::campo("valor", mensagem),
            outro => outro,
        })?;
        (None, Some(s.id), Some(mov))
    } else {
        let ativa: Option<bool> =
            conn.query_row("SELECT ativo FROM conta_loja WHERE id = ?1", [&e.origem], |l| l.get(0)).optional()?;
        match ativa {
            Some(true) => (Some(e.origem.clone()), None, None),
            Some(false) => return Err(Erro::campo("origem", "Esta conta da loja está desativada.")),
            None => return Err(Erro::campo("origem", "Escolha de onde saiu o dinheiro.")),
        }
    };
    baixas::registrar_pagamento(
        conn,
        baixas::Pagamento {
            id: &id,
            conta_pagar: &e.conta_id,
            data: &data,
            valor,
            juros,
            desconto,
            forma: if so_credito {
                "credito_fornecedor"
            } else if total == 0 {
                "desconto"
            } else {
                &e.forma
            },
            conta_loja: conta_loja.as_deref(),
            sessao: sessao.as_deref(),
            movimento: movimento.as_deref(),
            cheque_numero: &cheque_numero,
            observacoes: &texto::limpar(&e.observacoes).chars().take(300).collect::<String>(),
            usuario: usuario_id,
            dispositivo,
            credito,
            origens: &origens,
        },
    )?;
    let mut detalhes = if so_credito {
        vec![format!("{descricao} · usou R$ {} de crédito com o fornecedor", numeros::escrever_dinheiro(credito))]
    } else if total == 0 {
        vec![format!("{descricao} · desconto integral de R$ {}", numeros::escrever_dinheiro(desconto))]
    } else {
        vec![format!("{descricao}: pagou R$ {} ({})", numeros::escrever_dinheiro(total), nome_forma(&e.forma))]
    };
    if credito > 0 && !so_credito {
        detalhes.push(format!("Crédito com o fornecedor · R$ {}", numeros::escrever_dinheiro(credito)));
    }
    auditoria::registrar(conn, dispositivo, Some(usuario_id), "pagar.pagar", "conta_pagar", &e.conta_id, &detalhes)?;
    Ok(id)
}

/// Desfaz um pagamento: a parcela volta a ficar em aberto. Se saiu da
/// gaveta, o dinheiro volta para ela (caixa ainda aberto) ou para o Caixa
/// geral (caixa já fechado).
pub fn estornar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, motivo: &str) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "pagamento", id)?;
    let (conta_id, valor, juros, desconto, sessao, estornado, descricao): (
        String,
        i64,
        i64,
        i64,
        Option<String>,
        Option<String>,
        String,
    ) = conn
        .query_row(
            "SELECT g.conta_pagar_id, g.valor, g.juros, g.desconto, g.sessao_id, g.estornado_em, c.descricao
               FROM pagamento g JOIN conta_pagar c ON c.id = g.conta_pagar_id WHERE g.id = ?1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Pagamento".into()))?;
    if estornado.is_some() {
        return Err(Erro::validacao("Este pagamento já foi estornado."));
    }
    let (repasse, credito, inativa): (bool, i64, Option<String>) = conn.query_row(
        "SELECT g.repasse_id IS NOT NULL,g.credito,c.nome FROM pagamento g
         LEFT JOIN conta_loja c ON c.id=g.conta_loja_id AND c.ativo=0 WHERE g.id=?1",
        [id],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
    )?;
    if repasse {
        return Err(Erro::validacao("Em Cheques, desfaça o repasse para reabrir todas as contas dele."));
    }
    if let Some(nome) = inativa {
        return Err(Erro::validacao(format!("Reative a conta {nome} antes de estornar o pagamento.")));
    }
    let motivo = texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga o motivo do estorno."));
    }
    let total = numeros::soma([valor, juros, -desconto, -credito])?;
    let mut onde = None;
    if let Some(sessao_id) = sessao {
        caixa::exigir_gaveta_para_dinheiro(conn, dispositivo, "estorne o pagamento por lá.")?;
        let aberta = caixa::sessao_aberta(conn, dispositivo)?.filter(|s| s.id == sessao_id);
        if aberta.is_some() {
            caixa::movimentar_de(
                conn,
                dispositivo,
                usuario_id,
                "suprimento",
                &numeros::escrever_dinheiro(total),
                &format!("Estorno do pagamento: {descricao}"),
                None,
                Some(("pagamento_estornado", id)),
            )?;
        } else {
            // R14 (R-02, proposta §6 item 2, decisão do proprietário de 25/11/2026): o pagamento saiu de uma gaveta
            // que não é a aberta deste computador (já fechada, ou aberta em outro computador). Aquela gaveta não muda;
            // o dinheiro volta na gaveta aberta deste computador (suprimento ligado ao pagamento) ou, sem ela, no
            // Caixa geral, como a D-14.
            let fora = caixa::sessao_de_fora(conn, dispositivo, Some(&sessao_id))?
                .map(|f| f.na_descricao())
                .unwrap_or_else(|| "caixa de outro computador".into());
            onde = caixa::compensar_caixa_fechado(
                conn,
                dispositivo,
                usuario_id,
                total,
                "pagamento_estornado",
                id,
                &format!("Estorno do pagamento (saiu da gaveta: {fora}): {descricao}"),
            )?;
        }
    }
    baixas::estornar_pagamento(conn, id, usuario_id, &motivo)?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "pagar.estornar",
        "conta_pagar",
        &conta_id,
        &[format!(
            "{descricao}: estorno de R$ {} · {motivo}{}",
            numeros::escrever_dinheiro(total),
            onde.map(|o| format!(" · {o}")).unwrap_or_default()
        )],
    )?;
    Ok(())
}

/// Contas que vencem hoje e vencidas: (quantas hoje, valor hoje, valor vencido, quantas vencidas).
pub fn do_dia(conn: &Connection) -> Resultado<(i64, i64, i64, i64)> {
    let hoje = fiscal::hoje(conn)?;
    Ok(conn.query_row(
        "SELECT COUNT(CASE WHEN vencimento = ?1 THEN 1 END),
                COALESCE(SUM(CASE WHEN vencimento = ?1 THEN valor - pago END), 0),
                COALESCE(SUM(CASE WHEN vencimento < ?1 THEN valor - pago END), 0),
                COUNT(CASE WHEN vencimento < ?1 THEN 1 END)
           FROM conta_pagar_saldo WHERE cancelado_em IS NULL AND valor > pago",
        [hoje],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
    )?)
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

pub(crate) use crate::auditoria::comissoes_de_outros;

pub(crate) use crate::dados::baixas::conferir_comissao;

/// Os comandos das contas a pagar (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde_json::{json, Value};

    use crate::despacho::{ler, marcar_feita, Classe, Comando, Estorno, Filtro, Id, Pedido};
    use crate::erro::Resultado;
    use crate::pagar;

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "pagar_painel", classe: Classe::ConsultaDoGerente("financeiro"), funcao: pagar_painel },
        Comando { nome: "pagar_ficha", classe: Classe::ConsultaDoGerente("financeiro"), funcao: pagar_ficha },
        Comando { nome: "pagar_previa", classe: Classe::ConsultaDoGerente("financeiro"), funcao: pagar_previa },
        Comando { nome: "pagar_lancar", classe: Classe::Gerente("financeiro"), funcao: pagar_lancar },
        Comando { nome: "pagar_alterar", classe: Classe::Gerente("financeiro"), funcao: pagar_alterar },
        Comando { nome: "pagar_cancelar", classe: Classe::Gerente("financeiro"), funcao: pagar_cancelar },
        Comando { nome: "pagar_calcular", classe: Classe::ConsultaDoGerente("financeiro"), funcao: pagar_calcular },
        Comando { nome: "pagar_pagar", classe: Classe::Gerente("financeiro"), funcao: pagar_pagar },
        Comando { nome: "pagamento_estornar", classe: Classe::Gerente("estornar"), funcao: pagamento_estornar },
    ];

    fn pagar_painel(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Filtro = ler(dados)?;
        let apenas = (!p.pode_ler("financeiro_comissoes")?).then_some(p.usuario_id);
        Ok(json!(pagar::painel_visivel(p.conn, &d.texto, &d.quais, apenas, p.financeiro_visivel)?))
    }

    fn pagar_ficha(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        let apenas = (!p.pode_ler("financeiro_comissoes")?).then_some(p.usuario_id);
        let ficha = pagar::ficha(p.conn, &d.id)?;
        pagar::conferir_comissao(p.conn, &d.id, apenas)?;
        let mut dados = json!(ficha);
        dados["veioDeComissao"] = json!(pagar::veio_de_comissao(p.conn, &d.id)?);
        Ok(dados)
    }

    fn pagar_previa(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: pagar::LancamentoEntrada = ler(dados)?;
        Ok(json!(pagar::previa_texto(p.conn, &d)?))
    }

    fn pagar_lancar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let tx = p.conn.transaction()?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "pagar_lancar", &dados)?;
        let d: pagar::LancamentoEntrada = ler(dados)?;
        let ids = pagar::lancar(&tx, p.disp, p.usuario_id, &d)?;
        let resposta = json!(ids);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn pagar_alterar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let apenas = (!p.pode_ler("financeiro_comissoes")?).then_some(p.usuario_id);
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "pagar_alterar", &dados)?;
        let d: pagar::AlteracaoEntrada = ler(dados)?;
        pagar::conferir_comissao(&tx, &d.id, apenas)?;
        let muda: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM conta_pagar c
            JOIN comissao_fechamento f ON f.conta_pagar_id=c.id
            WHERE c.id=?1 AND c.valor<>?2)",
            rusqlite::params![d.id, pagar::ler_valor(&d.valor, "valor", true)?],
            |l| l.get(0),
        )?;
        if muda {
            p.acesso.exigir_senha(&tx, "comissao_alterar")?;
        }
        pagar::alterar(&tx, p.disp, p.usuario_id, &d)?;
        let resposta = json!(pagar::ficha(&tx, &d.id)?);
        tx.commit()?;
        Ok(resposta)
    }

    fn pagar_cancelar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let apenas = (!p.pode_ler("financeiro_comissoes")?).then_some(p.usuario_id);
        let tx = p.conn.transaction()?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "pagar_cancelar", &dados)?;
        let d: Estorno = ler(dados)?;
        pagar::conferir_comissao(&tx, &d.id, apenas)?;
        pagar::cancelar(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn pagar_calcular(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: pagar::PagamentoEntrada = ler(dados)?;
        let apenas = (!p.pode_ler("financeiro_comissoes")?).then_some(p.usuario_id);
        pagar::conferir_comissao(p.conn, &d.conta_id, apenas)?;
        let v = pagar::calcular_pagamento(p.conn, &d)?;
        Ok(json!({
            "desconto": crate::numeros::escrever_dinheiro(v.desconto),
            "total": crate::numeros::escrever_dinheiro(v.total),
        }))
    }

    fn pagar_pagar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: pagar::PagamentoEntrada = ler(dados)?;
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        p.acesso.exigir(&tx, "financeiro")?;
        let apenas = (!p.acesso.pode_ler(&tx, "financeiro_comissoes")?).then_some(p.usuario_id);
        pagar::conferir_comissao(&tx, &d.conta_id, apenas)?;
        pagar::pagar(&tx, p.disp, p.usuario_id, &d)?;
        let resposta = json!(pagar::ficha(&tx, &d.conta_id)?);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn pagamento_estornar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "pagamento_estornar", &dados)?;
        let d: Estorno = ler(dados)?;
        p.acesso.exigir(&tx, "estornar")?;
        let apenas = (!p.acesso.pode_ler(&tx, "financeiro_comissoes")?).then_some(p.usuario_id);
        if apenas.is_some() {
            let conta: String =
                tx.query_row("SELECT COALESCE((SELECT conta_pagar_id FROM pagamento WHERE id=?1),'')", [&d.id], |l| {
                    l.get(0)
                })?;
            pagar::conferir_comissao(&tx, &conta, apenas)?;
        }
        pagar::estornar(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }
}
