//! Trocas e devoluções.
//!
//! O cliente devolve uma ou mais peças de uma venda. A peça volta para a
//! prateleira (ou não, se veio com defeito) e o valor volta ao cliente de um
//! destes jeitos:
//! - **vale-troca**: crédito para usar em outra compra (é assim a troca);
//! - **dinheiro**: sai da gaveta do caixa aberto;
//! - **Pix ou cartão**: devolvido fora do caixa (Pix ou estorno na maquininha);
//! - **crediário**: abate o que o cliente ainda deve desta venda.
//!
//! O valor de cada peça é o que o cliente pagou por ela, já com a parte do
//! desconto da venda. Tudo pode ser desfeito (com motivo) enquanto o vale
//! não tiver sido usado.

use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::erro::{Erro, Resultado};
use crate::sync::Desfeito;
use crate::{auditoria, caixa, estoque, numeros, operacoes, tempo, texto};

use super::rateio::BASE_DEVOLVIDA;

/// A devolução que o outro computador mandou e ainda não está toda aqui: até lá, a venda parece sem ela.
const TEXTO_CHEGANDO: &str =
    "Há uma devolução desta venda chegando do outro computador. Nada do que você preencheu se perdeu: tente de novo em \
     instantes. Se demorar, veja se o outro computador está ligado.";
/// A que parou no meio, ou não pôde entrar: a saída está nas pendências (`sync::espera`).
const TEXTO_COM_O_GERENTE: &str =
    "Uma devolução desta venda, feita em outro computador, ainda não entrou inteira aqui. O gerente vê o que fazer em \
     Configurações › Simultaneidade › Caixas, nas pendências da troca de dados.";
/// A que chegou inteira e não pôde entrar, e o gerente arquivou: nos outros computadores ela vale.
const TEXTO_NAO_ENTROU: &str =
    "Uma devolução desta venda, feita em outro computador, não pôde entrar aqui. Nos outros computadores ela vale: o que \
     mais for preciso nesta venda, faça por lá.";

/// A devolução já desfeita em outro computador, para quem a desfaz de novo aqui.
const JA_DESFEITA: Desfeito = Desfeito {
    comando: operacoes::DESFAZER_DEVOLUCAO,
    fato: "Esta devolução já foi desfeita",
    em_instantes: "Em instantes ela aparece desfeita aqui.",
    por_la: "Nos outros computadores ela já está desfeita: o que mais for preciso, faça por lá.",
    aqui_tambem: "",
};
/// A mesma, para quem mexe na venda dela, que aqui ainda parece devolvida.
pub(crate) const DESFEITA_DA_VENDA: Desfeito = Desfeito {
    fato: "Uma devolução desta venda foi desfeita",
    em_instantes: "Tente de novo em instantes.",
    por_la: "Nos outros computadores a venda já está sem ela: o que mais for preciso, faça por lá.",
    aqui_tambem: "Desfaça-a aqui também, em Trocas e devoluções.",
    ..JA_DESFEITA
};
/// A venda já cancelada em outro computador, para quem a cancela de novo aqui.
pub const JA_CANCELADA: Desfeito = Desfeito {
    comando: operacoes::CANCELAR_VENDA,
    fato: "Esta venda já foi cancelada",
    em_instantes: "Em instantes ela aparece cancelada aqui.",
    por_la: "Nos outros computadores ela já está cancelada: o que mais for preciso, faça por lá.",
    aqui_tambem: "",
};
/// O vale-troca de uma devolução desfeita em outro computador não vale mais em nenhum, ainda que aqui pareça valer.
const TEXTO_VALE_DESFEITO: &str =
    "A devolução que deu este vale-troca foi desfeita em outro computador, e ele não pode mais ser usado. Escolha outra \
     forma de pagamento. Nada do que você preencheu se perdeu.";

pub const DESTINOS: &[(&str, &str)] =
    &[("vale", "Vale-troca"), ("dinheiro", "Dinheiro"), ("pix", "Pix ou cartão"), ("crediario", "Abater do crediário")];

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemEntrada {
    pub venda_item_id: String,
    pub quantidade: String,
    pub da_encomenda: String,
    /// Com defeito: não volta para a prateleira.
    pub defeito: bool,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Entrada {
    pub venda_id: String,
    pub itens: Vec<ItemEntrada>,
    /// vale, dinheiro, pix ou crediario
    pub destino: String,
    /// Crediário: o que passar do que o cliente deve vai para cá.
    pub resto: String,
    pub motivo: String,
}

/// Um item da venda, para escolher o que volta.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemVenda {
    pub venda_item_id: String,
    pub produto_id: String,
    pub codigo: String,
    pub descricao: String,
    pub unidade: String,
    pub vendido: String,
    pub devolvido: String,
    /// Quanto ainda pode voltar.
    pub pode: String,
    pub encomendado: String,
    pub entregue: String,
    #[serde(skip)]
    v_encomendado: i64,
    /// O que o cliente pagou por unidade (com o desconto da venda).
    pub valor_unitario: String,
    #[serde(skip)]
    v_quantidade: i64,
    #[serde(skip)]
    v_total: i64,
    #[serde(skip)]
    v_liquido: i64,
    #[serde(skip)]
    v_saldo_comissao: i64,
    #[serde(skip)]
    v_devolvido_q: i64,
    #[serde(skip)]
    v_devolvido_valor: i64,
    #[serde(skip)]
    v_devolvido_item: i64,
    #[serde(skip)]
    v_custo: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevolucaoResumo {
    pub id: String,
    pub numero: i64,
    pub caixa: String,
    pub venda_id: String,
    pub venda_numero: i64,
    pub venda_caixa: String,
    pub cliente: String,
    pub valor: String,
    /// "Vale-troca nº 3", "Dinheiro"...
    pub como: String,
    pub itens: String,
    pub motivo: String,
    pub usuario: String,
    pub criado_em: String,
    pub quando: String,
    pub cancelada: bool,
    pub vale_id: String,
    /// O vale já foi usado (não dá para desfazer).
    pub vale_usado: bool,
    pub vale_numero: i64,
    pub vale_venda_id: String,
    pub saldo_vale: String,
    pub em_dinheiro: String,
    pub em_pix: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParaDevolver {
    pub venda_id: String,
    pub numero: i64,
    pub caixa: String,
    pub quando: String,
    pub cliente_id: String,
    pub cliente: String,
    pub total: String,
    pub situacao: String,
    pub itens: Vec<ItemVenda>,
    /// O que o cliente ainda deve desta venda no crediário.
    pub crediario_aberto: String,
    pub devolucoes: Vec<DevolucaoResumo>,
}

fn dinheiro(v: i64) -> String {
    numeros::escrever_dinheiro(v)
}

struct ParcelaQuitada {
    pago: i64,
    desconto: i64,
    antes: i128,
    total: i128,
}

/// Um recebimento pode quitar várias vendas. Separa o principal efetivamente
/// pago para cada uma, sem transferir juros ou desconto entre elas.
fn recebimentos_da_venda(conn: &Connection, venda: &str) -> Resultado<BTreeMap<String, ParcelaQuitada>> {
    let mut consulta = conn.prepare(
        "SELECT r.id, r.desconto, c.venda_id, p.valor
           FROM recebimento r JOIN recebimento_parcela p ON p.recebimento_id=r.id
           JOIN conta_receber c ON c.id=p.conta_id
          WHERE r.estornado_em IS NULL AND r.forma != 'devolucao' AND p.valor > 0 AND r.id IN (
            SELECT rp.recebimento_id FROM recebimento_parcela rp JOIN conta_receber cr ON cr.id=rp.conta_id
             WHERE cr.venda_id=?1)
          ORDER BY r.id, c.venda_id, p.conta_id, p.id",
    )?;
    let mut linhas = consulta.query([venda])?;
    let mut por_recebimento = std::collections::BTreeMap::new();
    while let Some(l) = linhas.next()? {
        let desconto = l.get::<_, i64>(1)?;
        let valor = i128::from(l.get::<_, i64>(3)?);
        let venda_parcela = l.get::<_, Option<String>>(2)?;
        let (_, antes, nesta, total) =
            por_recebimento.entry(l.get::<_, String>(0)?).or_insert((desconto, 0i128, 0i128, 0i128));
        if venda_parcela.as_deref() == Some(venda) {
            *nesta += valor;
        } else if *nesta == 0 {
            *antes += valor;
        }
        *total += valor;
    }
    let mut resultado = BTreeMap::new();
    for (id, (desconto, antes, nesta, total)) in por_recebimento {
        let total_pago = total - i128::from(desconto).min(total);
        let dividir = |v| (v * i128::from(desconto).min(total) + total / 2) / total;
        let desconto = dividir(antes + nesta) - dividir(antes);
        let pago = i64::try_from(nesta - desconto).map_err(|_| numeros::grande_demais())?;
        resultado.insert(
            id,
            ParcelaQuitada { pago, desconto: desconto as i64, antes: antes - dividir(antes), total: total_pago },
        );
    }
    Ok(resultado)
}

fn desconto_recebido(conn: &Connection, venda: &str) -> Resultado<i64> {
    numeros::soma(recebimentos_da_venda(conn, venda)?.values().map(|r| r.desconto))
}

/// Itens da venda com o que já foi devolvido.
fn itens_da_venda(conn: &Connection, venda_id: &str) -> Resultado<Vec<ItemVenda>> {
    let total_venda: i64 = conn.query_row("SELECT total FROM venda WHERE id = ?1", [venda_id], |l| l.get(0))?;
    let valores = super::rateio::valores_dos_itens(conn, venda_id)?;
    let mut c = conn.prepare(&format!(
        "SELECT i.id, COALESCE(i.produto_id, ''), i.codigo, i.descricao, i.unidade, i.quantidade, i.total, i.custo,
                COALESCE((SELECT SUM(di.quantidade) FROM devolucao_item di JOIN devolucao d ON d.id = di.devolucao_id
                           WHERE di.venda_item_id = i.id AND d.cancelado_em IS NULL), 0),
                COALESCE((SELECT SUM(di.valor) FROM devolucao_item di JOIN devolucao d ON d.id = di.devolucao_id
                           WHERE di.venda_item_id = i.id AND d.cancelado_em IS NULL), 0),
                COALESCE((SELECT SUM(di.valor_item) FROM devolucao_item di JOIN devolucao d ON d.id = di.devolucao_id
                           WHERE di.venda_item_id = i.id AND d.cancelado_em IS NULL), 0),
                COALESCE((SELECT falta FROM encomenda_saldo e WHERE e.venda_item_id=i.id
                           AND e.situacao IN ('aberta','pedida','chegou')),0),
                COALESCE((SELECT SUM({BASE_DEVOLVIDA}) FROM devolucao_item di JOIN devolucao d ON d.id=di.devolucao_id
                           WHERE di.venda_item_id=i.id AND d.cancelado_em IS NULL),0)
           FROM venda_item i JOIN venda v ON v.id = i.venda_id WHERE i.venda_id = ?1 ORDER BY i.ordem, i.id",
    ))?;
    let linhas = c.query_map([venda_id], |l| {
        let q: i64 = l.get(5)?;
        let total: i64 = l.get(6)?;
        let dq: i64 = l.get(8)?;
        let pendente: i64 = l.get(11)?;
        let id: String = l.get(0)?;
        let (_, liquido) = valores.get(&id).copied().ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let unidade: String = l.get(4)?;
        Ok(ItemVenda {
            venda_item_id: id,
            produto_id: l.get(1)?,
            codigo: l.get(2)?,
            descricao: l.get(3)?,
            vendido: numeros::escrever_quantidade(q),
            devolvido: if dq > 0 { numeros::escrever_quantidade(dq) } else { String::new() },
            pode: numeros::escrever_quantidade((q - dq).max(0)),
            encomendado: numeros::escrever_quantidade(pendente),
            entregue: numeros::escrever_quantidade((q - dq - pendente).max(0)),
            v_encomendado: pendente,
            valor_unitario: dinheiro(if q > 0 {
                crate::numeros::saturar((liquido as i128 * 1000 + q as i128 / 2) / q as i128)
            } else {
                0
            }),
            unidade,
            v_quantidade: q,
            v_total: total,
            v_liquido: liquido,
            v_saldo_comissao: liquido - l.get::<_, i64>(12)?,
            v_devolvido_q: dq,
            v_devolvido_valor: l.get(9)?,
            v_devolvido_item: l.get(10)?,
            v_custo: l.get(7)?,
        })
    })?;
    let mut itens = linhas.collect::<Result<Vec<_>, _>>()?;
    let desconto = desconto_recebido(conn, venda_id)?;
    if desconto > 0 {
        let devolvido = numeros::somar(itens.iter().map(|i| i.v_devolvido_valor)).ok_or_else(numeros::grande_demais)?;
        let saldo = numeros::soma([total_venda, -desconto, -devolvido])?.max(0);
        // O desconto do Receber incide no que sobrou da venda já rateada.
        // Uma linha inteiramente devolvida nunca participa da divisão seguinte.
        let bases: Vec<_> = itens
            .iter()
            .map(|i| if i.v_devolvido_q == i.v_quantidade { 0 } else { (i.v_liquido - i.v_devolvido_valor).max(0) })
            .collect();
        let faltante = (numeros::soma(bases.iter().copied())? - saldo).max(0);
        let partes = super::rateio::ratear_desconto(faltante, &bases);
        for ((i, base), parte) in itens.iter_mut().zip(bases).zip(partes) {
            let liquido = base - parte;
            i.v_liquido = i.v_devolvido_valor + liquido;
            let q = i.v_quantidade - i.v_devolvido_q;
            if q > 0 {
                i.valor_unitario =
                    dinheiro(numeros::saturar((i128::from(liquido) * 1000 + i128::from(q / 2)) / i128::from(q)));
            }
        }
    }
    Ok(itens)
}

/// O que o cliente ainda deve desta venda no crediário.
fn crediario_aberto(conn: &Connection, venda_id: &str) -> Resultado<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(valor - pago), 0) FROM conta_receber_saldo
          WHERE venda_id = ?1 AND cancelado_em IS NULL AND valor > pago",
        [venda_id],
        |l| l.get(0),
    )?)
}

pub fn da_venda(conn: &Connection, venda_id: &str) -> Resultado<ParaDevolver> {
    let v: (String, i64, String, Option<String>, String, i64, String, String) = conn
        .query_row(
            "SELECT tipo, numero, caixa_nome, cliente_id, cliente_nome, total, situacao, criado_em FROM venda WHERE id = ?1",
            [venda_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?, l.get(7)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Venda".into()))?;
    if v.0 != "venda" {
        return Err(Erro::validacao("Orçamento não tem devolução."));
    }
    Ok(ParaDevolver {
        venda_id: venda_id.to_string(),
        numero: v.1,
        caixa: v.2,
        quando: quando(conn, &v.7)?,
        cliente_id: v.3.unwrap_or_default(),
        cliente: v.4,
        total: dinheiro(v.5),
        situacao: v.6,
        itens: itens_da_venda(conn, venda_id)?,
        crediario_aberto: dinheiro(crediario_aberto(conn, venda_id)?),
        devolucoes: listar_onde(conn, "d.venda_id = ?1", venda_id, 50)?,
    })
}

fn quando(conn: &Connection, iso: &str) -> Resultado<String> {
    Ok(conn
        .query_row("SELECT strftime('%d/%m/%Y %H:%M', ?1, 'localtime')", [iso], |l| l.get::<_, Option<String>>(0))?
        .unwrap_or_default())
}

// ---------------------------------------------------------------------------
// Calcular (prévia) e devolver
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Linha {
    venda_item_id: String,
    produto_id: String,
    descricao: String,
    unidade: String,
    quantidade: i64,
    da_encomenda: i64,
    valor_item: i64,
    base_comissao: i64,
    valor: i64,
    custo: i64,
    defeito: bool,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct ItemConferido {
    id: String,
    fisica: i64,
    defeito: bool,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Calculo {
    pub valor: String,
    pub carteira: Vec<ChequeDisponivel>,
    pub cheques_devolvidos: Vec<String>,
    pub diferenca: String,
    pub precisa_cliente: bool,
    #[serde(skip)]
    v_cheque: i64,
    #[serde(skip)]
    v_diferenca: i64,
    pub itens: i64,
    /// Quantidade física por unidade, descontando o que ainda estava encomendado.
    pub com_defeito: String,
    /// Prévia para a lista de peças. A última parte inclui o ajuste de centavos.
    pub valores_dos_itens: BTreeMap<String, String>,
    itens_conferidos: Vec<ItemConferido>,
    /// Como o valor volta: [{ destino, nome, valor }]
    pub partes: Vec<Parte>,
    pub crediario_aberto: String,
    /// O valor passa do que o cliente deve: escolher para onde vai o resto.
    pub precisa_resto: bool,
    pub erro: String,
    pub campo: String,
    #[serde(skip)]
    v_valor: i64,
    #[serde(skip)]
    linhas: Vec<Linha>,
    #[serde(skip)]
    v_partes: (i64, i64, i64, i64),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Parte {
    pub destino: String,
    pub nome: String,
    pub valor: String,
}

fn nome_destino(d: &str) -> &'static str {
    DESTINOS.iter().find(|x| x.0 == d).map(|x| x.1).unwrap_or("")
}

/// O que dizer a quem devolve uma venda que ainda não chegou inteira de outro computador, que já foi cancelada em outro ou
/// que tem uma devolução que ainda não entrou aqui.
fn venda_mexida_em_outro(conn: &Connection, venda_id: &str) -> Resultado<Option<String>> {
    if let Some(aviso) = crate::sync::venda_que_falta(conn, venda_id)? {
        return Ok(Some(aviso.into()));
    }
    let cancelada =
        Desfeito { aqui_tambem: "Cancele a venda aqui também: as peças voltam ao estoque.", ..JA_CANCELADA };
    match cancelada.aviso(conn, venda_id)? {
        None => Ok(em_outro_computador(conn, venda_id)?.map(str::to_string)),
        aviso => Ok(aviso),
    }
}

/// O que dizer a quem mexe numa venda com uma devolução já desfeita em outro computador, que aqui ainda aparece.
pub fn desfeita_em_outro(conn: &Connection, venda_id: &str) -> Resultado<Option<String>> {
    let ativas: Vec<String> = conn
        .prepare_cached("SELECT id FROM devolucao WHERE venda_id = ?1 AND cancelado_em IS NULL ORDER BY criado_em, id")?
        .query_map([venda_id], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    for id in ativas {
        if let Some(aviso) = DESFEITA_DA_VENDA.aviso(conn, &id)? {
            return Ok(Some(aviso));
        }
    }
    Ok(None)
}

/// Por que este vale-troca não pode ser usado, se a devolução que o deu já foi desfeita em outro computador e isso ainda
/// não entrou aqui: usado agora, a loja daria duas vezes o mesmo valor. (Também depois que o gerente arquiva a notícia que
/// parou no meio: aqui a devolução se desfaz, e o vale sai com ela.)
pub fn vale_desfeito_em_outro(conn: &Connection, vale_id: &str) -> Resultado<Option<&'static str>> {
    use crate::sync::Chegada;
    let Some(id): Option<String> =
        conn.query_row("SELECT id FROM devolucao WHERE vale_id = ?1", [vale_id], |l| l.get(0)).optional()?
    else {
        return Ok(None);
    };
    Ok(match crate::sync::chegada(conn, &id, operacoes::DESFAZER_DEVOLUCAO)? {
        Chegada::Nada | Chegada::Entrou => None,
        _ => Some(TEXTO_VALE_DESFEITO),
    })
}

/// O que dizer a quem mexe numa venda com uma devolução que ainda não entrou aqui (BUG-20261224-D2VP): devolvida ou
/// cancelada agora, o cliente receberia duas vezes.
pub fn em_outro_computador(conn: &Connection, venda_id: &str) -> Resultado<Option<&'static str>> {
    use crate::sync::Chegada;
    Ok(match crate::sync::chegada(conn, venda_id, "devolucao_gravar")? {
        // (A arquivada no meio solta a venda. A devolução feita aqui anota no Histórico por cima de qual foi, e, se a
        // arquivada voltar depois, o gerente é avisado: `anotar_por_cima`.)
        Chegada::Nada | Chegada::Arquivada | Chegada::Entrou => None,
        Chegada::Chegando => Some(TEXTO_CHEGANDO),
        Chegada::ComOGerente => Some(TEXTO_COM_O_GERENTE),
        Chegada::NaoEntrou => Some(TEXTO_NAO_ENTROU),
    })
}

/// As devoluções desta venda que pararam no meio e o gerente arquivou aqui: a que se faz agora pode ser a mesma, feita de
/// novo (BUG-20261224-D2VP).
pub fn arquivadas_no_meio(conn: &Connection, venda_id: &str) -> Resultado<Vec<String>> {
    Ok(crate::sync::chegadas(conn, venda_id)?
        .into_iter()
        .filter(|f| f.comando == "devolucao_gravar" && f.chegada == crate::sync::Chegada::Arquivada)
        .map(|f| f.operacao)
        .collect())
}

/// Anota no Histórico, dentro da mesma operação da devolução `id`, cada devolução da venda que estava arquivada no meio:
/// a entidade é a operação arquivada, e a devolução nova é a da mesma operação que a linha. A linha viaja junto com a
/// devolução, e quem tem as duas avisa o gerente (`sync::aplicacao`, o aviso `devolucao_de_novo`).
pub fn anotar_por_cima(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    venda_id: &str,
    id: &str,
) -> Resultado<()> {
    let arquivadas = arquivadas_no_meio(conn, venda_id)?;
    if arquivadas.is_empty() {
        return Ok(());
    }
    let (numero, venda): (i64, i64) = conn.query_row(
        "SELECT d.numero, v.numero FROM devolucao d JOIN venda v ON v.id = d.venda_id WHERE d.id = ?1",
        [id],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?;
    let frase = format!(
        "Devolução nº {numero} da venda Nº {venda}, feita enquanto outra devolução da mesma venda tinha parado no meio \
         do caminho e estava arquivada"
    );
    for operacao in arquivadas {
        auditoria::registrar(
            conn,
            dispositivo,
            Some(usuario_id),
            "venda.devolucao_por_cima",
            "operacao",
            &operacao,
            std::slice::from_ref(&frase),
        )?;
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChequeDisponivel {
    id: String,
    numero: String,
    bom_para: String,
    valor: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Acerto {
    itens_conferidos: Option<Vec<ItemConferido>>,
    partes_conferidas: Option<Vec<Parte>>,
    cheques_devolvidos: Option<Vec<String>>,
    diferenca: String,
    cliente_id: String,
    vencimento: String,
}

// A venda sem cadastro pode ter ganhado um cliente ao devolver um cheque.
// As devoluções seguintes abatem a dívida da mesma pessoa.
fn cliente_da_venda(conn: &Connection, venda: &str) -> Resultado<Option<String>> {
    Ok(conn.query_row(
        "SELECT COALESCE(v.cliente_id, (SELECT c.cliente_id FROM conta_receber c
            WHERE c.venda_id = v.id AND c.cancelado_em IS NULL ORDER BY c.criado_em, c.id LIMIT 1))
           FROM venda v WHERE v.id = ?1",
        [venda],
        |l| l.get(0),
    )?)
}

/// O dinheiro já depositado é repartido entre as parcelas que continuam
/// cobertas pela baixa. Os cheques entregues ao cliente saem dessa base,
/// inclusive a diferença que voltou a ser dívida de outra venda.
fn base_dos_cheques(
    conn: &Connection,
    recebimento: &str,
    venda: &str,
    parte: &ParcelaQuitada,
) -> Resultado<(i128, i128, i128)> {
    let mut antes = parte.antes;
    let mut nesta = i128::from(parte.pago);
    let mut total = parte.total;
    let mut entregues = conn.prepare_cached(
        "SELECT d.id, d.venda_id, SUM(ch.valor)
           FROM cheque ch JOIN devolucao d ON d.id=ch.devolucao_id
          WHERE ch.recebimento_id=?1 AND ch.situacao='entregue' AND d.cancelado_em IS NULL
          GROUP BY d.id, d.venda_id ORDER BY d.criado_em, d.id",
    )?;
    let mut diferencas = conn.prepare_cached(
        "SELECT c.venda_id, SUM(c.valor) FROM conta_receber c
          WHERE c.devolucao_id=?1 AND c.venda_id IS NOT ?2 AND c.cancelado_em IS NULL
            AND EXISTS (SELECT 1 FROM recebimento_parcela p JOIN conta_receber cr ON cr.id=p.conta_id
                         WHERE p.recebimento_id=?3 AND p.valor>0 AND cr.venda_id IS c.venda_id)
          GROUP BY c.venda_id ORDER BY c.venda_id",
    )?;
    let mut linhas = entregues.query([recebimento])?;
    while let Some(l) = linhas.next()? {
        let id: String = l.get(0)?;
        let origem: String = l.get(1)?;
        let face = i128::from(l.get::<_, i64>(2)?);
        let mut retirar = |destino: Option<&str>, valor: i128| {
            if destino == Some(venda) {
                nesta -= valor;
            } else if destino < Some(venda) {
                antes -= valor;
            }
            total -= valor;
        };
        let dividas = diferencas
            .query_map(params![id, origem, recebimento], |l| Ok((l.get::<_, Option<String>>(0)?, l.get::<_, i64>(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        let soma = i128::from(numeros::soma(dividas.iter().map(|d| d.1))?);
        let mut acumulado = 0;
        let mut atribuido = 0;
        for (destino, valor) in dividas {
            acumulado += i128::from(valor);
            let ate = (acumulado * face.min(soma) + soma / 2) / soma.max(1);
            retirar(destino.as_deref(), ate - atribuido);
            atribuido = ate;
        }
        retirar(Some(&origem), face - atribuido);
    }
    let total = total.max(0);
    let antes = antes.clamp(0, total);
    Ok((antes, nesta.clamp(0, total - antes), total))
}

/// O valor de face continua inteiro na entrega do cheque. Só a parte da
/// venda neste recebimento pode ficar retida por cheques ainda em carteira.
fn saldo_pago(
    conn: &Connection,
    venda: &str,
    aberto: i64,
    pendentes: impl Iterator<Item = (Option<String>, i64)>,
    estornar: Option<&str>,
) -> Resultado<i64> {
    let restante: i64 = conn.query_row(
        "SELECT v.total - COALESCE((SELECT SUM(d.valor) FROM devolucao d WHERE d.venda_id=v.id AND d.cancelado_em IS NULL),0)
           FROM venda v WHERE v.id=?1", [venda], |l| l.get(0))?;
    let mut retido = BTreeMap::<String, i64>::new();
    let mut saldo = numeros::soma([restante, -aberto])?;
    for (origem, valor) in pendentes {
        if let Some(id) = origem {
            let parte = retido.entry(id).or_default();
            *parte = numeros::soma([*parte, valor])?;
        } else {
            saldo = numeros::soma([saldo, -valor])?;
        }
    }
    for (id, r) in recebimentos_da_venda(conn, venda)? {
        // O cheque da própria baixa sai junto com ela. Não o desconte duas vezes.
        let pendente = retido.remove(&id).unwrap_or(0);
        let indisponivel = if Some(id.as_str()) == estornar {
            r.pago
        } else if pendente == 0 || r.total == 0 {
            0
        } else {
            // Um cheque entregue ao cliente em outra devolução não libera dinheiro.
            let liquidado: i64 = conn.query_row(
                &format!(
                    "SELECT MAX(0, COALESCE(SUM(ch.valor),0) - r.juros - r.troco)
                   FROM recebimento r LEFT JOIN cheque ch ON ch.recebimento_id=r.id
                    AND (ch.situacao IN ('depositado','repassado') OR (ch.situacao='devolvido' AND {}))
                  WHERE r.id=?1",
                    quitado()
                ),
                params![id, estornar],
                |l| l.get(0),
            )?;
            let (antes, nesta, total) = base_dos_cheques(conn, &id, venda, &r)?;
            let dividir = |v: i128| (v * i128::from(liquidado).min(total) + total / 2) / total.max(1);
            let liberado = dividir(antes + nesta) - dividir(antes);
            ((nesta - liberado) as i64).min(pendente)
        };
        saldo = numeros::soma([saldo, -r.desconto, -indisponivel])?;
    }
    // Uma origem ainda incompleta na troca entre caixas não libera dinheiro.
    numeros::soma(std::iter::once(saldo).chain(retido.into_values().map(|v| -v)))
}

// Na dev.3 a dívida tinha id próprio. A gravação que devolveu este cheque
// precisa mostrar uma única dívida nova e nenhum outro cheque. Uma descrição
// parecida, mesmo no mesmo segundo, não basta.
const DIVIDA_DO_CHEQUE: &str = "CASE WHEN ch.retorno_carteira<>'' THEN
    'cheque:'||ch.id||':'||ch.retorno_carteira||':1'
    ELSE (SELECT MIN(json_extract(d.dados,'$.id'))
        FROM alteracao a JOIN alteracao d ON d.operacao_id=a.operacao_id AND d.tabela='conta_receber'
       WHERE a.tabela='cheque' AND a.chave=json_array(ch.id) AND a.operacao_id<>''
         AND a.id=(SELECT id FROM alteracao WHERE tabela='cheque' AND chave=a.chave
                    ORDER BY ordem DESC,id DESC LIMIT 1)
         AND a.operacao='gravar' AND a.compactada=0 AND json_valid(a.dados)
         AND json_extract(a.dados,'$.situacao')='devolvido'
         AND json_extract(a.dados,'$.situacao_em')=ch.situacao_em
         AND json_extract(a.dados,'$.cliente_id')=ch.cliente_id
         AND json_extract(a.dados,'$.numero')=ch.numero AND json_extract(a.dados,'$.valor')=ch.valor
         AND d.dispositivo=a.dispositivo AND d.base IS NULL AND d.operacao='gravar' AND json_valid(d.dados)
         AND d.chave=json_array(json_extract(d.dados,'$.id'))
         AND json_extract(d.dados,'$.cliente_id')=ch.cliente_id AND json_extract(d.dados,'$.valor')=ch.valor
         AND json_extract(d.dados,'$.descricao')='Cheque nº '||ch.numero||' devolvido'
         AND json_extract(d.dados,'$.venda_id') IS NULL
         AND (SELECT COUNT(*) FROM alteracao x WHERE x.operacao_id=a.operacao_id
               AND x.tabela IN ('cheque','conta_receber'))=2
       HAVING COUNT(*)=1) END";

// Só libera o cheque recusado com o valor inteiro recebido. Outro cheque ou desconto
// não comprova a entrada desse dinheiro. ?2 é a baixa que se pretende estornar.
fn quitado() -> String {
    format!(
        "EXISTS (
    SELECT 1 FROM conta_receber_saldo s
     WHERE s.id={DIVIDA_DO_CHEQUE} AND s.cliente_id=ch.cliente_id
       AND s.cancelado_em IS NULL AND s.valor=ch.valor AND s.pago=s.valor
       AND NOT EXISTS (SELECT 1 FROM recebimento_parcela p JOIN recebimento b ON b.id=p.recebimento_id
                        WHERE p.conta_id=s.id AND p.valor>0 AND b.estornado_em IS NULL
                          AND (b.id=?2 OR b.forma IN ('cheque','devolucao') OR b.desconto>0
                            OR (ch.retorno_carteira='' AND (b.cliente_id<>s.cliente_id OR b.valor-b.juros<>
                               (SELECT SUM(rp.valor) FROM recebimento_parcela rp WHERE rp.recebimento_id=b.id))))))"
    )
}

fn cheques_pendentes(conn: &Connection) -> Resultado<rusqlite::CachedStatement<'_>> {
    Ok(conn.prepare_cached(&format!(
        "SELECT ch.id, ch.numero, ch.valor, ch.situacao, ch.bom_para, ch.recebimento_id FROM cheque ch
      WHERE (ch.situacao='carteira' OR (ch.situacao='devolvido' AND NOT {})) AND
        (ch.venda_id = ?1 OR ch.recebimento_id IN (
            SELECT rp.recebimento_id FROM recebimento_parcela rp JOIN conta_receber cr ON cr.id=rp.conta_id
             WHERE cr.venda_id = ?1 AND rp.valor > 0))
      ORDER BY ch.bom_para DESC, ch.numero, ch.id",
        quitado()
    ))?)
}

/// Simula a retirada da baixa. Uma parcela só pode voltar a ficar em aberto
/// se o que já foi entregue ao cliente continuar coberto pelos demais pagamentos.
pub(crate) fn estorno_descobre_devolucao(conn: &Connection, recebimento: &str) -> Resultado<bool> {
    let mut vendas = conn.prepare_cached(&format!(
        "WITH parcelas AS (SELECT conta_id FROM recebimento_parcela WHERE recebimento_id=?1 AND valor>0),
         cheques AS (SELECT ch.venda_id,ch.recebimento_id FROM parcelas p CROSS JOIN cheque ch
            WHERE (p.conta_id LIKE 'cheque:%' OR EXISTS (
                    SELECT 1 FROM alteracao d JOIN alteracao a ON a.operacao_id=d.operacao_id
                     WHERE d.tabela='conta_receber' AND d.chave=json_array(p.conta_id) AND a.tabela='cheque'))
              AND ch.situacao='devolvido' AND p.conta_id={DIVIDA_DO_CHEQUE}),
         origens AS (
            SELECT c.venda_id FROM parcelas p JOIN conta_receber c ON c.id=p.conta_id
            UNION SELECT venda_id FROM cheques
            UNION SELECT c.venda_id FROM cheques ch JOIN recebimento_parcela p ON p.recebimento_id=ch.recebimento_id
                   JOIN conta_receber c ON c.id=p.conta_id WHERE p.valor>0)
         SELECT venda_id FROM origens o WHERE EXISTS (
             SELECT 1 FROM devolucao d WHERE d.venda_id=o.venda_id AND d.cancelado_em IS NULL AND d.valor>d.crediario)",
    ))?;
    let mut cheques = cheques_pendentes(conn)?;
    for id in vendas.query_map([recebimento], |l| l.get::<_, String>(0))? {
        let id = id?;
        let pendentes = cheques
            .query_map(params![id, recebimento], |l| Ok((l.get(5)?, l.get(2)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        if saldo_pago(conn, &id, crediario_aberto(conn, &id)?, pendentes.into_iter(), Some(recebimento))? < 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

// Só explica a recusa de quitado. Uma baixa pode cobrir outras dívidas, e o
// próprio cheque pode ter pago só parte da venda ou mais de uma venda.
fn aviso_dos_recusados(conn: &Connection, recusados: &[String]) -> Resultado<String> {
    let mut baixas = conn.prepare_cached(&format!(
        "SELECT s.pago < s.valor, b.forma, b.desconto, b.valor,
                ch.valor = v.total, NOT EXISTS (
                    SELECT 1 FROM recebimento_parcela outra
                     WHERE outra.recebimento_id=b.id AND outra.conta_id<>s.id AND outra.valor>0)
           FROM cheque ch LEFT JOIN venda v ON v.id=ch.venda_id
           JOIN conta_receber_saldo s ON s.id={DIVIDA_DO_CHEQUE}
           JOIN recebimento_parcela p ON p.conta_id=s.id AND p.valor>0
           JOIN recebimento b ON b.id=p.recebimento_id AND b.estornado_em IS NULL
          WHERE ch.id=?1 AND s.cliente_id=ch.cliente_id AND s.cancelado_em IS NULL AND s.valor=ch.valor",
    ))?;
    let (mut aberto, mut parcial, mut desconto, mut outro, mut abatido) = (false, false, false, false, false);
    let mut venda_inteira = false;
    let mut recebido = (recusados.len() == 1).then_some(0i64);
    for id in recusados {
        let mut linhas = baixas.query([id])?;
        let mut pagou = false;
        while let Some(l) = linhas.next()? {
            pagou = true;
            parcial |= l.get::<_, bool>(0)?;
            let forma = l.get::<_, String>(1)?;
            outro |= forma == "cheque";
            abatido |= forma == "devolucao";
            desconto |= l.get::<_, i64>(2)? > 0;
            // O recebimento já descontou o troco. A parcela inclui o desconto.
            let valor = l.get::<_, i64>(3)?;
            venda_inteira = l.get::<_, Option<bool>>(4)?.unwrap_or(false);
            recebido = if l.get::<_, bool>(5)? { recebido.and_then(|r| r.checked_add(valor)) } else { None };
        }
        aberto |= !pagou;
    }
    if !desconto && !outro && !abatido && !parcial {
        return Ok("Há cheque devolvido pelo banco. Confira o acerto em Cheques antes de devolver as peças.".into());
    }
    const LIMITE: &str = "A devolução com acerto ainda não está disponível.";
    if !parcial && !aberto && recusados.len() == 1 {
        match (desconto, outro, abatido) {
            (true, false, false) => {
                if let Some(v) = recebido {
                    let o_que =
                        if venda_inteira { "Esta venda foi encerrada" } else { "O cheque recusado foi encerrado" };
                    return Ok(format!("{o_que} com acerto de R$ {} e desconto. {LIMITE}", dinheiro(v)));
                }
            }
            (false, true, false) => return Ok(format!("O cheque recusado foi pago com outro cheque. {LIMITE}")),
            (false, false, true) => return Ok(format!("O cheque recusado foi abatido por devolução. {LIMITE}")),
            _ => {}
        }
    }
    let mut motivos = Vec::new();
    if desconto {
        motivos.push("desconto");
    }
    if outro {
        motivos.push("pagamento com outro cheque");
    }
    if abatido {
        motivos.push("abatimento por devolução");
    }
    let mut frases = Vec::new();
    if let Some(ultimo) = motivos.pop() {
        let quais = if motivos.is_empty() { ultimo.into() } else { format!("{} e {ultimo}", motivos.join(", ")) };
        frases.push(format!("Houve {quais} no acerto de cheque desta venda. {LIMITE}"));
    }
    if parcial {
        frases.push("Há cheque recusado pago só em parte.".into());
    }
    if aberto {
        frases.push("Há cheque recusado sem pagamento.".into());
    }
    if parcial || aberto {
        frases.push("Confira o saldo em Receber.".into());
    }
    Ok(frases.join(" "))
}

fn separar_cheques(
    conn: &Connection,
    venda: &str,
    aberto: i64,
    devolver: i64,
    c: &mut Calculo,
    escolhidos: Option<&[String]>,
) -> Resultado<i64> {
    if devolver <= 0 {
        return Ok(0);
    }
    let cheques = cheques_pendentes(conn)?
        .query_map(params![venda, Option::<&str>::None], |l| {
            Ok((
                l.get::<_, String>(0)?,
                l.get::<_, String>(1)?,
                l.get::<_, i64>(2)?,
                l.get::<_, String>(3)?,
                l.get::<_, String>(4)?,
                l.get::<_, Option<String>>(5)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    if cheques.is_empty() {
        return Ok(devolver);
    }
    let disponivel = saldo_pago(conn, venda, aberto, cheques.iter().map(|ch| (ch.5.clone(), ch.2)), None)?.max(0);
    if devolver <= disponivel {
        return Ok(devolver);
    }
    let mut recusados = Vec::new();
    let mut em_carteira = 0i128;
    for (id, numero, valor, situacao, data, _) in cheques {
        if situacao != "carteira" {
            recusados.push(id);
            continue;
        }
        em_carteira += i128::from(valor);
        c.carteira.push(ChequeDisponivel {
            id: id.clone(),
            numero: numero.clone(),
            valor: dinheiro(valor),
            bom_para: crate::fiscal::data_br(&data),
        });
        if !escolhidos.map_or(devolver - c.v_cheque > disponivel, |ids| ids.contains(&id)) {
            continue;
        }
        c.cheques_devolvidos.push(id);
        c.v_cheque = numeros::soma([c.v_cheque, valor])?;
        c.partes.push(Parte { destino: "cheque".into(), nome: format!("Cheque nº {numero}"), valor: dinheiro(valor) });
    }
    if devolver - c.v_cheque > disponivel {
        c.campo = "chequesDevolvidos".into();
        c.erro = if escolhidos.is_some() && (recusados.is_empty() || i128::from(devolver - disponivel) <= em_carteira) {
            "Escolha cheques suficientes para cobrir a devolução.".into()
        } else {
            aviso_dos_recusados(conn, &recusados)?
        };
        return Ok(0);
    }
    if c.v_cheque > devolver {
        c.v_diferenca = c.v_cheque - devolver;
        c.diferenca = dinheiro(c.v_diferenca);
        c.precisa_cliente = cliente_da_venda(conn, venda)?.is_none();
    }
    Ok((devolver - c.v_cheque).max(0))
}

pub fn calcular(conn: &Connection, e: &Entrada) -> Resultado<Calculo> {
    calcular_com_cheques(conn, e, None)
}

fn calcular_com_cheques(conn: &Connection, e: &Entrada, escolhidos: Option<&[String]>) -> Resultado<Calculo> {
    let mut c = Calculo::default();
    let situacao: Option<(String, String)> = conn
        .query_row("SELECT tipo, situacao FROM venda WHERE id = ?1", [&e.venda_id], |l| Ok((l.get(0)?, l.get(1)?)))
        .optional()?;
    match situacao {
        None => return Err(Erro::NaoEncontrado("Venda".into())),
        Some((t, _)) if t != "venda" => return Err(Erro::validacao("Orçamento não tem devolução.")),
        Some((_, s)) if s != "concluida" => {
            c.erro = "Esta venda foi cancelada: as peças já voltaram ao estoque.".into();
            return Ok(c);
        }
        _ => {}
    }
    let itens = itens_da_venda(conn, &e.venda_id)?;
    for (n, it) in e.itens.iter().enumerate() {
        let q = match numeros::ler_quantidade(&it.quantidade) {
            Ok(Some(q)) if q > 0 => q,
            Ok(_) => continue,
            Err(m) => {
                c.erro = m;
                c.campo = format!("itens.{n}");
                return Ok(c);
            }
        };
        let Some(v) = itens.iter().find(|x| x.venda_item_id == it.venda_item_id) else {
            return Err(Erro::Interno("item não é desta venda".into()));
        };
        if c.linhas.iter().any(|l| l.venda_item_id == it.venda_item_id) {
            c.campo = format!("itens.{n}");
            c.erro = "Esta linha da venda já está na devolução. Confira a quantidade.".into();
            return Ok(c);
        }
        let pode = v.v_quantidade - v.v_devolvido_q;
        if q > pode {
            c.erro = if let Some(aviso) = desfeita_em_outro(conn, &e.venda_id)? {
                aviso
            } else if pode <= 0 {
                format!("{}: já foi devolvido todo.", v.descricao)
            } else {
                format!(
                    "{}: dá para devolver no máximo {} {}.",
                    v.descricao,
                    numeros::escrever_quantidade(pode),
                    v.unidade
                )
            };
            c.campo = format!("itens.{n}");
            return Ok(c);
        }
        // Se a devolução admite mais de uma divisão, só o caixa sabe
        // quantas unidades voltaram fisicamente e quantas ainda não saíram.
        let minimo = (q - (pode - v.v_encomendado)).max(0);
        let maximo = q.min(v.v_encomendado);
        let da_encomenda = numeros::ler_quantidade(&it.da_encomenda);
        // Uma venda antiga em frações ainda pode ser devolvida pelo saldo inteiro.
        let quebrada = q % 1000 != 0 && (v.v_encomendado > 0 || (!v.produto_id.is_empty() && q != pode));
        let encomenda_quebrada = v.v_encomendado > 0 && matches!(da_encomenda, Ok(Some(parte)) if parte % 1000 != 0);
        if (quebrada || encomenda_quebrada) && !crate::unidades::fracionada(conn, &v.unidade)? {
            if v.v_encomendado > 0 {
                c.campo = format!("itens.{n}.daEncomenda");
                c.erro =
                    format!("{} é vendido inteiro. Confira as quantidades da devolução e da encomenda.", v.unidade);
            } else {
                c.campo = format!("itens.{n}");
                c.erro = format!("{} é vendido inteiro. Confira a quantidade a devolver.", v.unidade);
            }
            return Ok(c);
        }
        let da_encomenda = match da_encomenda {
            Ok(None) if minimo == maximo => minimo,
            Ok(Some(parte)) if (minimo..=maximo).contains(&parte) => parte,
            _ => {
                c.campo = format!("itens.{n}.daEncomenda");
                c.erro = format!(
                    "{} · Quanto sai da encomenda? Informe de {} a {} {}. Confira o que já foi entregue.",
                    v.descricao,
                    numeros::escrever_quantidade(minimo),
                    numeros::escrever_quantidade(maximo),
                    v.unidade
                );
                // A conferência da sincronização vem antes de pedir a divisão.
                // Este valor provisório não é gravado se houver erro.
                0
            }
        };
        // Cada parte sai do saldo, inclusive antes do desconto geral. A última leva o que sobrou.
        let parte = |saldo: i64| {
            numeros::saturar((i128::from(saldo) * i128::from(q) + i128::from(pode / 2)) / i128::from(pode))
        };
        let valor = parte(v.v_liquido - v.v_devolvido_valor);
        let valor_item = parte(v.v_total - v.v_devolvido_item);
        // Guarda a parcela exata no ato. Desfazer outra devolução, até no
        // mesmo segundo, não pode deslocar o centavo entre fechamentos.
        let base_comissao = parte(v.v_saldo_comissao);
        c.linhas.push(Linha {
            venda_item_id: v.venda_item_id.clone(),
            produto_id: v.produto_id.clone(),
            descricao: v.descricao.clone(),
            unidade: v.unidade.clone(),
            quantidade: q,
            da_encomenda,
            valor_item,
            base_comissao,
            valor,
            custo: v.v_custo,
            defeito: it.defeito,
        });
    }
    let total = numeros::somar(c.linhas.iter().map(|l| l.valor)).ok_or_else(numeros::grande_demais)?;
    c.v_valor = total;
    c.valor = dinheiro(total);
    c.itens = c.linhas.len() as i64;
    let mut por_unidade = BTreeMap::new();
    for linha in &c.linhas {
        c.valores_dos_itens.insert(linha.venda_item_id.clone(), dinheiro(linha.valor));
        c.itens_conferidos.push(ItemConferido {
            id: linha.venda_item_id.clone(),
            fisica: linha.quantidade - linha.da_encomenda,
            defeito: linha.defeito,
        });
        if !linha.produto_id.is_empty() && linha.defeito && linha.quantidade > linha.da_encomenda {
            let qtd = por_unidade.entry(linha.unidade.as_str()).or_insert(0_i64);
            *qtd = qtd.checked_add(linha.quantidade - linha.da_encomenda).ok_or_else(numeros::grande_demais)?;
        }
    }
    c.com_defeito = por_unidade
        .into_iter()
        .map(|(un, qtd)| format!("{} {un}", numeros::escrever_quantidade(qtd)))
        .collect::<Vec<_>>()
        .join(" · ");
    // Depois da conta: com os itens escolhidos à vista, o botão Devolver continua ali para a pessoa tentar de novo.
    if let Some(aviso) = venda_mexida_em_outro(conn, &e.venda_id)? {
        c.campo.clear();
        c.erro = aviso;
        return Ok(c);
    }
    if !c.erro.is_empty() {
        return Ok(c);
    }
    let aberto = crediario_aberto(conn, &e.venda_id)?;
    c.crediario_aberto = dinheiro(aberto);
    if c.linhas.is_empty() {
        return Ok(c);
    }
    // A forma escolhida pelo caixa só se aplica ao que sobrar depois de abater esta venda.
    let cred = total.min(aberto);
    let restante = separar_cheques(conn, &e.venda_id, aberto, total - cred, &mut c, escolhidos)?;
    let (mut din, mut pix, mut vale) = (0, 0, 0);
    let mut por = |d: &str, v: i64| -> Result<(), String> {
        match d {
            "dinheiro" => din += v,
            "pix" => pix += v,
            "vale" => vale += v,
            _ => return Err("Escolha como devolver o valor.".into()),
        }
        Ok(())
    };
    match e.destino.as_str() {
        "crediario" => {
            if aberto <= 0 {
                c.erro = "O cliente não deve nada desta venda no crediário.".into();
                c.campo = "destino".into();
                return Ok(c);
            }
            if restante > 0 {
                c.precisa_resto = true;
                if let Err(m) = por(&e.resto, restante) {
                    c.erro = format!("O cliente devia só R$ {} desta venda. {m}", dinheiro(aberto));
                    c.campo = "resto".into();
                }
            }
        }
        "" => {}
        d => {
            if let Err(m) = por(d, restante) {
                c.erro = m;
                c.campo = "destino".into();
            }
        }
    }
    let mut partes = Vec::new();
    for (d, v) in [("crediario", cred), ("vale", vale), ("dinheiro", din), ("pix", pix)] {
        if v > 0 {
            partes.push(Parte { destino: d.into(), nome: nome_destino(d).into(), valor: dinheiro(v) });
        }
    }
    partes.append(&mut c.partes);
    c.partes = partes;
    c.v_partes = (din, pix, vale, cred);
    Ok(c)
}

fn proximo(conn: &Connection, tabela: &str, dispositivo: &str) -> Resultado<i64> {
    Ok(conn.query_row(
        &format!("SELECT COALESCE(MAX(numero), 0) + 1 FROM {tabela} WHERE dispositivo = ?1"),
        [dispositivo],
        |l| l.get(0),
    )?)
}

/// Um cheque recebido pode ter quitado mais de uma venda. A parte que
/// deixou de pagar as demais volta a elas antes de gerar saldo nesta.
fn dividas_da_diferenca(conn: &Connection, venda: &str, c: &Calculo) -> Resultado<Vec<(Option<String>, i64)>> {
    // None conserva a origem de uma conta lançada à mão, mesmo quando o
    // cheque também quitou vendas. Ordenar mantém o rateio de centavos estável.
    let mut por_venda = BTreeMap::<Option<String>, i64>::new();
    let mut recebimentos = BTreeMap::<String, i64>::new();
    for cheque in &c.cheques_devolvidos {
        let (origem, valor): (Option<String>, i64) =
            conn.query_row("SELECT recebimento_id, valor FROM cheque WHERE id=?1", [cheque], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })?;
        if let Some(r) = origem {
            let selecionado = recebimentos.entry(r).or_default();
            *selecionado = numeros::soma([*selecionado, valor])?;
        }
    }
    let mut parcelas = conn.prepare(
        "SELECT cr.venda_id, SUM(rp.valor) FROM recebimento_parcela rp
           JOIN conta_receber cr ON cr.id=rp.conta_id
          WHERE rp.recebimento_id=?1 AND cr.venda_id IS NOT ?2 AND cr.cancelado_em IS NULL AND rp.valor>0
          GROUP BY cr.venda_id ORDER BY cr.venda_id",
    )?;
    for (r, selecionado) in recebimentos {
        // Cheques diretos ou de outra baixa não podem reabrir parcelas desta baixa.
        let linhas = parcelas
            .query_map(params![r, venda], |l| Ok((l.get::<_, Option<String>>(0)?, l.get::<_, i64>(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        let total = numeros::soma(linhas.iter().map(|l| l.1))?;
        let mut acumulado = 0i128;
        let mut atribuido = 0;
        for (origem, pago) in linhas {
            acumulado += i128::from(pago);
            let ate_aqui = numeros::saturar(
                (acumulado * i128::from(selecionado.min(total)) + i128::from(total / 2)) / i128::from(total.max(1)),
            );
            let valor = por_venda.entry(origem).or_default();
            *valor = numeros::soma([*valor, ate_aqui - atribuido])?;
            atribuido = ate_aqui;
        }
    }
    for (origem, pago) in &mut por_venda {
        let Some(outra) = origem else { continue };
        let saldo: i64 = conn.query_row(
            "SELECT total - COALESCE((SELECT SUM(valor) FROM devolucao WHERE venda_id=?1 AND cancelado_em IS NULL),0)
               FROM venda WHERE id=?1 AND situacao='concluida'",
            [outra],
            |l| l.get(0),
        )?;
        let limite = numeros::soma([saldo, -crediario_aberto(conn, outra)?, -desconto_recebido(conn, outra)?])?;
        *pago = (*pago).min(limite.max(0));
    }
    let peso = numeros::somar(por_venda.values().copied()).ok_or_else(numeros::grande_demais)?;
    let repartir = c.v_diferenca.min(peso);
    let mut acumulado = 0i128;
    let mut atribuido = 0;
    let mut dividas = vec![];
    for (origem, pago) in por_venda {
        acumulado += i128::from(pago);
        let ate_aqui =
            numeros::saturar((acumulado * i128::from(repartir) + i128::from(peso / 2)) / i128::from(peso.max(1)));
        let valor = ate_aqui - atribuido;
        atribuido = ate_aqui;
        if valor > 0 {
            if let Some(outra) = &origem {
                crate::sync::exigir_filhos_prontos(conn, "conta_receber", "venda_id", outra)?;
            }
            dividas.push((origem, valor));
        }
    }
    if c.v_diferenca > atribuido {
        dividas.push((Some(venda.to_owned()), c.v_diferenca - atribuido));
    }
    Ok(dividas)
}

/// A autorização vem da sessão e nunca da entrada enviada pela tela.
#[derive(Deserialize)]
pub struct Solicitacao {
    #[serde(flatten)]
    entrada: Entrada,
    #[serde(flatten)]
    acerto: Acerto,
    #[serde(skip)]
    autorizado: bool,
}

impl From<&Entrada> for Solicitacao {
    fn from(entrada: &Entrada) -> Self {
        Self { entrada: entrada.clone(), acerto: Acerto::default(), autorizado: false }
    }
}

/// Grava a devolução. Devolve o id.
pub fn devolver(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    pedido: impl Into<Solicitacao>,
) -> Resultado<String> {
    let Solicitacao { entrada, acerto, autorizado } = pedido.into();
    let e = &entrada;
    let c = calcular_com_cheques(conn, e, acerto.cheques_devolvidos.as_deref())?;
    if !c.erro.is_empty() {
        return Err(if c.campo.is_empty() { Erro::validacao(c.erro) } else { Erro::campo(&c.campo, c.erro) });
    }
    if c.linhas.is_empty() {
        return Err(Erro::campo("itens", "Diga quantas peças o cliente está devolvendo."));
    }
    if e.destino.is_empty() {
        return Err(Erro::campo("destino", "Escolha como devolver o valor."));
    }
    let motivo = texto::limpar(&e.motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga o motivo (ex.: peça errada, não serviu, defeito)."));
    }
    let motivo: String = motivo.chars().take(200).collect();
    let (din, pix, vale, cred) = c.v_partes;
    if acerto.itens_conferidos.as_ref().is_some_and(|itens| itens != &c.itens_conferidos) {
        return Err(Erro::campo(
            "itensConferidos",
            "As quantidades entregues mudaram. Confira as peças e as marcações de defeito antes de confirmar de novo.",
        ));
    }
    if acerto.partes_conferidas.as_ref().is_some_and(|partes| partes != &c.partes) {
        return Err(Erro::campo(
            "partesConferidas",
            "Os valores da devolução mudaram. Confira quanto vai para cada destino e confirme de novo.",
        ));
    }
    if acerto.cheques_devolvidos.as_deref().unwrap_or_default() != c.cheques_devolvidos
        || acerto.diferenca != c.diferenca
    {
        return Err(Erro::campo("chequesDevolvidos", "Confira os cheques e a diferença antes de confirmar."));
    }
    if c.v_cheque > 0 && !autorizado {
        return Err(Erro::campo("gerente", "Para devolver o próprio cheque, peça a senha de um gerente."));
    }
    // 016 T076: com o caixa da loja toda, fora da gaveta, a devolução fica no caixa aberto da gaveta; em dinheiro,
    // só na gaveta (D-T076-P1).
    if din > 0 {
        caixa::exigir_gaveta_para_dinheiro(conn, dispositivo, "devolva em dinheiro por lá, ou escolha outra forma.")?;
    }
    let sessao = caixa::sessao_para_receber(conn, dispositivo)?;
    if din > 0 {
        let Some(s) = &sessao else {
            return Err(Erro::campo("destino", "Abra o caixa para devolver em dinheiro (sai da gaveta)."));
        };
        let r = caixa::resumo(conn, &s.id)?;
        if din > r.esperado_dinheiro {
            return Err(Erro::campo(
                "destino",
                format!("Pelo sistema, só há R$ {} em dinheiro na gaveta.", dinheiro(r.esperado_dinheiro)),
            ));
        }
    }
    // 0915-L (R14) e E04 (R-05 §4): as parcelas que o abatimento paga conferidas antes de gravar qualquer coisa.
    if cred > 0 {
        crate::sync::exigir_filhos_prontos(conn, "conta_receber", "venda_id", &e.venda_id)?;
    }
    let (venda_numero, venda_caixa, mut cliente_nome): (i64, String, String) =
        conn.query_row("SELECT numero, caixa_nome, cliente_nome FROM venda WHERE id = ?1", [&e.venda_id], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?))
        })?;
    let mut cliente_id = cliente_da_venda(conn, &e.venda_id)?;
    let caixa_nome = crate::config::nome_caixa(conn)?;
    let id = tempo::novo_id();
    let numero = proximo(conn, "devolucao", dispositivo)?;
    let agora = tempo::agora();
    if c.v_diferenca > 0 {
        let cid = cliente_id.get_or_insert_with(|| acerto.cliente_id.clone());
        crate::sync::exigir_editavel(conn, "pessoa", cid)?;
        cliente_nome = conn
            .query_row("SELECT nome FROM pessoa WHERE id=?1 AND ativo=1 AND cliente=1", [&*cid], |l| l.get(0))
            .optional()?
            .ok_or_else(|| Erro::campo("cliente", "Escolha ou cadastre um cliente para a diferença."))?;
        if acerto.vencimento.trim().is_empty() {
            return Err(Erro::campo("vencimento", "O gerente precisa escolher o vencimento da diferença."));
        }
        for (origem, valor) in dividas_da_diferenca(conn, &e.venda_id, &c)? {
            let parcela = crate::crediario::previa(conn, cid, valor, 1, &acerto.vencimento)?;
            let ids = crate::crediario::gravar_parcelas(
                conn,
                dispositivo,
                usuario_id,
                cid,
                origem.as_deref(),
                &format!("Diferença do cheque · devolução nº {numero} da venda {venda_numero}"),
                &parcela,
                None,
            )?;
            for conta in ids {
                crate::crediario::ligar_devolucao(conn, &conta, &id)?;
            }
        }
    }
    for cheque in &c.cheques_devolvidos {
        crate::cheques::entregar_na_devolucao(conn, cheque, &id, usuario_id, &agora)?;
    }

    // Vale-troca
    let vale_id = if vale > 0 {
        Some(crate::dados::vales::emitir(
            conn,
            crate::dados::vales::Emissao {
                dispositivo,
                caixa_nome: &caixa_nome,
                cliente_id: cliente_id.as_deref(),
                cliente_nome: &cliente_nome,
                valor: vale,
                devolucao: &id,
                usuario_id,
                agora: &agora,
            },
        )?)
    } else {
        None
    };

    // Abatimento no crediário: um "recebimento" sem dinheiro, que paga as
    // parcelas desta venda (da mais antiga para a mais nova).
    let recebimento_id = if cred > 0 {
        let cid = cliente_id.clone().ok_or_else(|| Erro::Interno("crediário sem cliente".into()))?;
        let rid = tempo::novo_id();
        let rnum: i64 = proximo(conn, "recebimento", dispositivo)?;
        conn.execute(
            "INSERT INTO recebimento (id, cliente_id, numero, dispositivo, caixa_nome, sessao_id, forma, valor, juros, desconto,
                                      troco, observacoes, usuario_id, criado_em)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL, 'devolucao', 0, 0, 0, 0, ?6, ?7, ?8)",
            params![rid, cid, rnum, dispositivo, caixa_nome, format!("Devolução nº {numero} da venda {venda_numero}"), usuario_id, agora],
        )?;
        let mut parcelas: Vec<(String, i64)> = conn
            .prepare(
                "SELECT id, valor - pago FROM conta_receber_saldo
                  WHERE venda_id = ?1 AND cancelado_em IS NULL AND valor > pago ORDER BY vencimento, parcela",
            )?
            .query_map([&e.venda_id], |l| Ok((l.get(0)?, l.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let mut resta = cred;
        for (conta, saldo) in parcelas.drain(..) {
            if resta <= 0 {
                break;
            }
            let v = resta.min(saldo);
            resta -= v;
            conn.execute(
                "INSERT INTO recebimento_parcela (id, recebimento_id, conta_id, valor) VALUES (?1, ?2, ?3, ?4)",
                params![tempo::novo_id(), rid, conta, v],
            )?;
        }
        Some(rid)
    } else {
        None
    };

    conn.execute(
        "INSERT INTO devolucao (id, numero, dispositivo, caixa_nome, sessao_id, venda_id, cliente_id, cliente_nome, motivo,
                                valor, dinheiro, pix, vale, crediario, vale_id, recebimento_id, usuario_id, criado_em, cheque, diferenca)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
        params![
            id,
            numero,
            dispositivo,
            caixa_nome,
            if din > 0 { sessao.as_ref().map(|s| s.id.clone()) } else { None },
            e.venda_id,
            cliente_id,
            cliente_nome,
            motivo,
            c.v_valor,
            din,
            pix,
            vale,
            cred,
            vale_id,
            recebimento_id,
            usuario_id,
            agora,
            c.v_cheque,
            c.v_diferenca
        ],
    )?;
    let referencia = format!("Devolução nº {numero} · venda {venda_numero} · {venda_caixa} · {motivo}");
    for l in &c.linhas {
        conn.execute(
            "INSERT INTO devolucao_item (id, devolucao_id, venda_item_id, produto_id, descricao, unidade, quantidade,
                                         valor_item, valor, custo, volta_estoque,da_encomenda,base_comissao)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11,?12,?13)",
            params![
                tempo::novo_id(),
                id,
                l.venda_item_id,
                if l.produto_id.is_empty() { None } else { Some(&l.produto_id) },
                l.descricao,
                l.unidade,
                l.quantidade,
                l.valor_item,
                l.valor,
                l.custo,
                !l.defeito,
                l.da_encomenda,
                l.base_comissao
            ],
        )?;
        if !l.produto_id.is_empty() {
            if l.defeito && l.quantidade > l.da_encomenda {
                auditoria::registrar(
                    conn,
                    dispositivo,
                    Some(usuario_id),
                    "produto.defeito",
                    "produto",
                    &l.produto_id,
                    &[format!(
                        "Voltou com defeito ({} {}), não entrou no estoque · {referencia}",
                        numeros::escrever_quantidade(l.quantidade - l.da_encomenda),
                        l.unidade
                    )],
                )?;
            }
            // A venda baixou inclusive o que ficou em falta. Desistir da parte
            // não entregue desfaz essa baixa mesmo se a parte entregue veio com defeito.
            let repor = if l.defeito { l.da_encomenda } else { l.quantidade };
            if repor > 0 {
                estoque::lancar(conn, dispositivo, Some(usuario_id), &l.produto_id, repor, "devolucao", &referencia)?;
            }
        }
    }
    let como: Vec<String> = c.partes.iter().map(|p| format!("{} R$ {}", p.nome, p.valor)).collect();
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "venda.devolucao",
        "venda",
        &e.venda_id,
        &[format!("Devolução nº {numero}: R$ {} · {} · {motivo}", c.valor, como.join(" + "))],
    )?;
    Ok(id)
}

/// Desfaz a devolução: as peças saem de novo do estoque, o vale é
/// cancelado e o abatimento no crediário é estornado.
pub fn desfazer(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, motivo: &str) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "devolucao", id)?;
    crate::sync::exigir_filhos_editaveis(conn, "devolucao_item", "devolucao_id", id)?;
    #[allow(clippy::type_complexity)]
    let d: (Option<String>, Option<String>, Option<String>, String, i64, i64, Option<String>, String) = conn
        .query_row(
            "SELECT cancelado_em, vale_id, recebimento_id, venda_id, numero, dinheiro, sessao_id, caixa_nome
               FROM devolucao WHERE id = ?1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?, l.get(7)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Devolução".into()))?;
    if d.0.is_some() {
        return Err(Erro::validacao("Esta devolução já foi desfeita."));
    }
    JA_DESFEITA.exigir(conn, id)?;
    if d.5 > 0 {
        caixa::exigir_gaveta_para_dinheiro(conn, dispositivo, "desfaça a devolução por lá.")?;
    }
    let motivo = texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga por que está desfazendo."));
    }
    let agora = tempo::agora();
    let (cheque, diferenca): (i64, i64) =
        conn.query_row("SELECT cheque, diferenca FROM devolucao WHERE id=?1", [id], |l| Ok((l.get(0)?, l.get(1)?)))?;
    if cheque > 0 {
        crate::sync::exigir_filhos_prontos(conn, "cheque", "devolucao_id", id)?;
        let entregue: i64 = conn.query_row(
            "SELECT COALESCE(SUM(valor),0) FROM cheque WHERE devolucao_id=?1 AND situacao='entregue'",
            [id],
            |l| l.get(0),
        )?;
        if entregue != cheque {
            return Err(Erro::validacao("Os cheques desta devolução mudaram. Confira a carteira antes de desfazer."));
        }
        crate::sync::exigir_filhos_prontos(conn, "conta_receber", "devolucao_id", id)?;
        let contas = conn
            .prepare("SELECT id, valor FROM conta_receber WHERE devolucao_id=?1")?
            .query_map([id], |l| Ok((l.get::<_, String>(0)?, l.get::<_, i64>(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        if numeros::somar(contas.iter().map(|c| c.1)) != Some(diferenca) {
            return Err(Erro::validacao("Confira as parcelas da diferença antes de desfazer."));
        }
        for (conta, _) in contas {
            crate::crediario::desfazer_diferenca(conn, &conta, usuario_id, &motivo, &agora)?;
        }
        crate::cheques::recolher_da_devolucao(conn, id, usuario_id, &agora)?;
    }
    if let Some(vale) = &d.1 {
        let (valor, saldo): (i64, i64) =
            conn.query_row("SELECT valor, saldo FROM vale_saldo WHERE id = ?1", [vale], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })?;
        if saldo < valor {
            return Err(Erro::validacao(
                "O vale-troca desta devolução já foi usado numa compra. Cancele aquela venda antes.",
            ));
        }
        crate::dados::vales::cancelar(conn, vale, &agora, usuario_id, &motivo)?;
    }
    if let Some(r) = &d.2 {
        conn.execute(
            "UPDATE recebimento SET estornado_em = ?2, estornado_por = ?3, motivo_estorno = ?4 WHERE id = ?1 AND estornado_em IS NULL",
            params![r, agora, usuario_id, format!("Devolução desfeita · {motivo}")],
        )?;
    }
    let (venda_numero, venda_caixa): (i64, String) =
        conn.query_row("SELECT numero, caixa_nome FROM venda WHERE id = ?1", [&d.3], |l| Ok((l.get(0)?, l.get(1)?)))?;
    let itens: Vec<(String, i64)> = conn
        .prepare("SELECT produto_id, CASE WHEN volta_estoque=1 THEN quantidade ELSE da_encomenda END
                  FROM devolucao_item WHERE devolucao_id = ?1 AND produto_id IS NOT NULL AND (volta_estoque=1 OR da_encomenda>0)")?
        .query_map([id], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (pid, q) in itens {
        estoque::lancar(
            conn,
            dispositivo,
            Some(usuario_id),
            &pid,
            -q,
            "devolucao_desfeita",
            &format!("Devolução nº {} desfeita · venda {venda_numero} · {venda_caixa} · {motivo}", d.4),
        )?;
    }
    // D-14 e R14 (R-02): devolução em dinheiro de um caixa já fechado ou aberto em outro computador. Aquela gaveta
    // não muda; o dinheiro que o cliente devolve entra na gaveta aberta deste computador (ou no Caixa geral).
    let de_fora = caixa::sessao_de_fora(conn, dispositivo, d.6.as_deref())?;
    conn.execute(
        "UPDATE devolucao SET cancelado_em = ?2, cancelado_por = ?3, motivo_cancelamento = ?4, desfeita_apos_fechar = ?5
          WHERE id = ?1",
        params![id, agora, usuario_id, motivo, de_fora.is_some()],
    )?;
    crate::oficina::reabrir_encomenda_paga(conn, dispositivo, usuario_id, &d.3)?;
    let mut detalhes = vec![format!(
        "Devolução nº {} desfeita · {motivo}{}",
        d.4,
        if d.5 > 0 && de_fora.is_none() { " (o dinheiro volta a contar na gaveta)" } else { "" }
    )];
    if let Some(fora) = &de_fora {
        let onde = caixa::compensar_caixa_fechado(
            conn,
            dispositivo,
            usuario_id,
            d.5.max(0),
            "devolucao_desfeita",
            id,
            &format!("Devolução nº {} · {} desfeita ({}) · {motivo}", d.4, d.7, fora.na_descricao()),
        )?;
        if let Some(o) = onde {
            detalhes.push(format!("{}: {o}", fora.no_registro("da devolução")));
        }
    }
    auditoria::registrar(conn, dispositivo, Some(usuario_id), "venda.devolucao_desfeita", "venda", &d.3, &detalhes)?;
    Ok(())
}

/// Decisão 6 do proprietário (25/11/2026, R15): o vale-troca usado além do valor em caixas sem rede. O que passou
/// fica acertado no vale (`acertado`): ou virou dívida do cliente no crediário (`divida`), ou a loja assumiu.
/// Devolve a diferença acertada. Recusa se o vale não passa mais do valor.
pub fn acertar_vale(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    vale_id: &str,
    divida: bool,
) -> Resultado<i64> {
    crate::sync::exigir_editavel(conn, "vale", vale_id)?;
    let (numero, sobra, cliente_id): (i64, i64, Option<String>) = conn
        .query_row(
            "SELECT numero, -(saldo + acertado), cliente_id FROM vale_saldo WHERE id = ?1 AND cancelado_em IS NULL",
            [vale_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Vale-troca".into()))?;
    if sobra <= 0 {
        return Err(Erro::validacao("Este vale-troca não passa mais do valor: nada a acertar."));
    }
    let detalhe = if divida {
        let cliente = cliente_id.ok_or_else(|| Erro::validacao("Este vale-troca não tem cliente cadastrado."))?;
        // M1 da revisão R6: o id da dívida é o do vale e do quanto já estava acertado: dois gerentes sem rede lançam a
        // mesma linha (a troca fica com uma só).
        let acertado: i64 = conn.query_row("SELECT acertado FROM vale WHERE id = ?1", [vale_id], |l| l.get(0))?;
        crate::crediario::lancar_com_id(
            conn,
            dispositivo,
            usuario_id,
            &crate::crediario::LancamentoEntrada {
                cliente_id: cliente,
                descricao: format!("Vale-troca nº {numero} usado além do valor"),
                valor: dinheiro(sobra),
                parcelas: 1,
                primeiro_vencimento: String::new(),
            },
            Some(&format!("vale:{vale_id}:{acertado}")),
        )?;
        format!("R$ {} lançados como dívida do cliente no crediário", dinheiro(sobra))
    } else {
        format!("A loja assumiu R$ {}", dinheiro(sobra))
    };
    crate::dados::vales::acertar(conn, vale_id, sobra)?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "vale.acertar",
        "vale",
        vale_id,
        &[format!("Vale-troca nº {numero} usado além do valor (caixas sem rede)"), detalhe],
    )?;
    Ok(sobra)
}

// ---------------------------------------------------------------------------
// Listas
// ---------------------------------------------------------------------------

fn listar_onde(conn: &Connection, filtro: &str, valor: &str, limite: i64) -> Resultado<Vec<DevolucaoResumo>> {
    let sql = format!(
        "SELECT d.id, d.numero, d.caixa_nome, d.venda_id, v.numero, v.caixa_nome, d.cliente_nome, d.valor,
                d.dinheiro, d.pix, d.vale, d.crediario, COALESCE(d.vale_id, ''), d.motivo, COALESCE(u.nome, ''), d.criado_em,
                d.cancelado_em IS NOT NULL,
                (SELECT group_concat(trim(replace(printf('%.3f', di.quantidade / 1000.0), '.000', '')) || ' ' || di.descricao, ', ')
                   FROM devolucao_item di WHERE di.devolucao_id = d.id),
                COALESCE((SELECT numero FROM vale WHERE id = d.vale_id), 0),
                COALESCE((SELECT saldo < valor FROM vale_saldo WHERE id = d.vale_id), 0), d.cheque, d.diferenca > 0,
                COALESCE((SELECT x.id FROM venda_pagamento p JOIN venda x ON x.id = p.venda_id
                           WHERE p.vale_id = d.vale_id AND x.situacao = 'concluida'
                           ORDER BY x.criado_em DESC, x.id LIMIT 1), ''),
                (SELECT saldo FROM vale_saldo WHERE id = d.vale_id AND cancelado_em IS NULL)
           FROM devolucao d JOIN venda v ON v.id = d.venda_id LEFT JOIN usuario u ON u.id = d.usuario_id
          WHERE {filtro}
          ORDER BY d.criado_em DESC LIMIT {limite}"
    );
    let mut c = conn.prepare(&sql)?;
    let linhas: Vec<_> = c
        .query_map([valor], |l| {
            Ok((
                (
                    l.get::<_, String>(0)?,
                    l.get::<_, i64>(1)?,
                    l.get::<_, String>(2)?,
                    l.get::<_, String>(3)?,
                    l.get::<_, i64>(4)?,
                    l.get::<_, String>(5)?,
                ),
                (
                    l.get::<_, String>(6)?,
                    l.get::<_, i64>(7)?,
                    l.get::<_, i64>(8)?,
                    l.get::<_, i64>(9)?,
                    l.get::<_, i64>(10)?,
                    l.get::<_, i64>(11)?,
                ),
                (
                    l.get::<_, String>(12)?,
                    l.get::<_, String>(13)?,
                    l.get::<_, String>(14)?,
                    l.get::<_, String>(15)?,
                    l.get::<_, bool>(16)?,
                ),
                (
                    l.get::<_, Option<String>>(17)?,
                    l.get::<_, i64>(18)?,
                    l.get::<_, bool>(19)?,
                    l.get::<_, i64>(20)?,
                    l.get::<_, bool>(21)?,
                    l.get::<_, String>(22)?,
                    l.get::<_, Option<i64>>(23)?,
                ),
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut lista = Vec::new();
    for (a, b, cc, dd) in linhas {
        let mut como = Vec::new();
        if dd.3 > 0 {
            como.push(format!("cheque devolvido ao cliente R$ {}", dinheiro(dd.3)));
        }
        if dd.4 {
            como.push("diferença no crediário".to_string());
        }
        if b.5 > 0 {
            como.push("abateu do crediário".to_string());
        }
        if b.4 > 0 {
            como.push(format!("vale-troca nº {}", dd.1));
        }
        if b.2 > 0 {
            como.push("dinheiro".to_string());
        }
        if b.3 > 0 {
            como.push("Pix ou cartão".to_string());
        }
        lista.push(DevolucaoResumo {
            id: a.0,
            numero: a.1,
            caixa: a.2,
            venda_id: a.3,
            venda_numero: a.4,
            venda_caixa: a.5,
            cliente: b.0,
            valor: dinheiro(b.1),
            como: como.join(" + "),
            vale_id: cc.0,
            motivo: cc.1,
            usuario: cc.2,
            quando: quando(conn, &cc.3)?,
            criado_em: cc.3,
            cancelada: cc.4,
            itens: dd.0.unwrap_or_default(),
            vale_usado: dd.2,
            vale_numero: dd.1,
            vale_venda_id: dd.5,
            saldo_vale: dd.6.map(dinheiro).unwrap_or_default(),
            em_dinheiro: if b.2 > 0 { dinheiro(b.2) } else { String::new() },
            em_pix: if b.3 > 0 { dinheiro(b.3) } else { String::new() },
        });
    }
    Ok(lista)
}

/// Trocas busca no cliente, no número da devolução ou da venda e na peça.
pub fn listar(conn: &Connection, busca: &str) -> Resultado<Vec<DevolucaoResumo>> {
    if busca.trim().is_empty() {
        return listar_onde(conn, "?1 = ''", "", -1);
    }
    listar_onde(
        conn,
        "NOT EXISTS (SELECT 1 FROM json_each(?1) AS t
             WHERE instr(normalizar(d.cliente_nome),t.value)=0
               AND CAST(v.numero AS TEXT)<>t.value AND CAST(d.numero AS TEXT)<>t.value
               AND NOT EXISTS (SELECT 1 FROM devolucao_item di WHERE di.devolucao_id=d.id
                               AND instr(normalizar(di.descricao),t.value)>0))",
        &texto::palavras_json(busca),
        -1,
    )
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Vale {
    pub id: String,
    pub numero: i64,
    pub caixa: String,
    pub cliente_id: String,
    pub cliente: String,
    pub valor: String,
    pub saldo: String,
    pub quando: String,
    pub devolucao_numero: i64,
    pub venda_numero: i64,
    /// "nº 3 · Maria · R$ 50,00" (para a lista de escolher no Receber).
    pub rotulo: String,
    #[serde(skip)]
    pub v_saldo: i64,
}

/// Vales com saldo. Os do cliente escolhido vêm primeiro.
pub fn vales_abertos(conn: &Connection, cliente_id: &str) -> Resultado<Vec<Vale>> {
    let mut c = conn.prepare(
        "SELECT s.id, s.numero, s.caixa_nome, COALESCE(s.cliente_id, ''), s.cliente_nome, s.valor, s.saldo, s.criado_em,
                COALESCE(d.numero, 0), COALESCE(v.numero, 0)
           FROM vale_saldo s LEFT JOIN devolucao d ON d.id = s.devolucao_id LEFT JOIN venda v ON v.id = d.venda_id
          WHERE s.cancelado_em IS NULL AND s.saldo > 0
          ORDER BY (COALESCE(s.cliente_id, '') = ?1 AND ?1 <> '') DESC, s.criado_em DESC",
    )?;
    #[allow(clippy::type_complexity)]
    let linhas: Vec<(String, i64, String, String, String, i64, i64, String, i64, i64)> = c
        .query_map([cliente_id], |l| {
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
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut lista = Vec::new();
    for l in linhas {
        lista.push(Vale {
            rotulo: format!(
                "nº {}{} · R$ {}",
                l.1,
                if l.4.is_empty() { String::new() } else { format!(" · {}", l.4) },
                dinheiro(l.6)
            ),
            id: l.0,
            numero: l.1,
            caixa: l.2,
            cliente_id: l.3,
            cliente: l.4,
            valor: dinheiro(l.5),
            saldo: dinheiro(l.6),
            quando: quando(conn, &l.7)?,
            devolucao_numero: l.8,
            venda_numero: l.9,
            v_saldo: l.6,
        });
    }
    Ok(lista)
}

/// Saldo de um vale (0 se cancelado ou não existir).
pub fn saldo_vale(conn: &Connection, vale_id: &str) -> Resultado<i64> {
    Ok(conn
        .query_row("SELECT saldo FROM vale_saldo WHERE id = ?1 AND cancelado_em IS NULL", [vale_id], |l| l.get(0))
        .optional()?
        .unwrap_or(0))
}

/// Devoluções (em valor) entre duas datas locais: (valor, custo das peças
/// que voltaram) — para tirar do faturamento e do lucro.
pub fn no_periodo(conn: &Connection, de: &str, ate: &str) -> Resultado<(i64, i64)> {
    use super::rateio::{custo_devolvido, Momento};
    let mut consulta = conn.prepare(
        "SELECT di.id, di.valor, di.custo, di.quantidade,
                CASE WHEN di.volta_estoque THEN di.quantidade ELSE di.da_encomenda END
           FROM devolucao_item di JOIN devolucao d ON d.id = di.devolucao_id
          WHERE d.cancelado_em IS NULL AND date(d.criado_em, 'localtime') BETWEEN ?1 AND ?2",
    )?;
    let mut linhas = consulta.query(params![de, ate])?;
    let (mut valor, mut reposto) = (0_i64, 0_i64);
    while let Some(l) = linhas.next()? {
        let id: String = l.get(0)?;
        valor = valor.checked_add(l.get(1)?).ok_or_else(numeros::grande_demais)?;
        let (custo, _) = custo_devolvido(conn, &id, l.get(2)?, l.get(3)?, l.get(4)?, Momento::Vigentes)?;
        reposto = reposto.checked_add(custo).ok_or_else(numeros::grande_demais)?;
    }
    Ok((valor, reposto))
}

/// A venda tem devolução que vale (não desfeita)?
pub fn tem_devolucao(conn: &Connection, venda_id: &str) -> Resultado<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM devolucao WHERE venda_id = ?1 AND cancelado_em IS NULL LIMIT 1", [venda_id], |_| {
            Ok(())
        })
        .optional()?
        .is_some())
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos das trocas e devoluções (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde_json::{json, Value};

    use crate::despacho::{ler, marcar_feita, Classe, Comando, Estorno, Filtro, Id, Pedido};
    use crate::devolucoes;
    use crate::erro::Resultado;

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "devolucao_venda", classe: Classe::Leitura, funcao: devolucao_venda },
        Comando { nome: "devolucao_calcular", classe: Classe::Leitura, funcao: devolucao_calcular },
        Comando { nome: "devolucao_gravar", classe: Classe::Caixa, funcao: devolucao_gravar },
        Comando { nome: "devolucao_desfazer", classe: Classe::Gerente("estornar"), funcao: devolucao_desfazer },
        Comando { nome: "devolucoes_listar", classe: Classe::Leitura, funcao: devolucoes_listar },
        Comando { nome: "vales_abertos", classe: Classe::Leitura, funcao: vales_abertos },
    ];

    fn devolucao_venda(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        Ok(json!(devolucoes::da_venda(p.conn, &d.id)?))
    }

    fn devolucao_calcular(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: devolucoes::Solicitacao = ler(dados)?;
        Ok(json!(devolucoes::calcular_com_cheques(p.conn, &d.entrada, d.acerto.cheques_devolvidos.as_deref())?))
    }

    fn devolucao_gravar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let mut d: devolucoes::Solicitacao = ler(dados)?;
        let venda_id = d.entrada.venda_id.clone();
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        d.autorizado = p.acesso.gerente_autorizou(&tx, p.gerente)?;
        crate::operacoes::reservar_sobre(&tx, p.operacao.as_mut(), &venda_id)?;
        let id = devolucoes::devolver(&tx, p.disp, p.usuario_id, d)?;
        let vale: Option<String> = tx.query_row("SELECT vale_id FROM devolucao WHERE id = ?1", [&id], |l| l.get(0))?;
        devolucoes::anotar_por_cima(&tx, p.disp, p.usuario_id, &venda_id, &id)?;
        let resposta = json!({ "id": id, "valeId": vale, "venda": devolucoes::da_venda(&tx, &venda_id)? });
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        crate::dados::operacao_inteira::numerar_com_a_reserva(&tx)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn devolucao_desfazer(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "devolucao_desfazer", &dados)?;
        let d: Estorno = ler(dados)?;
        crate::operacoes::reservar_desfazer(&tx, p.operacao.as_ref(), &d.id)?;
        devolucoes::desfazer(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        crate::dados::operacao_inteira::numerar_com_a_reserva(&tx)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn devolucoes_listar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Filtro = ler(dados)?;
        Ok(json!(devolucoes::listar(p.conn, &d.texto)?))
    }

    fn vales_abertos(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        Ok(json!(devolucoes::vales_abertos(p.conn, &d.id)?))
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::vendas::{self, PagamentoEntrada, VendaEntrada};
    use crate::{caixa, painel, pessoas, produtos, usuarios};

    fn peca(b: &Banco, u: &str, nome: &str, custo: &str) -> String {
        let mut f = produtos::ficha_nova(&b.conn).unwrap();
        f.nome = nome.into();
        f.custo = custo.into();
        f.estoque_inicial = "10".into();
        produtos::salvar(&b.conn, &b.dispositivo, u, &f).unwrap()
    }

    fn item(p: &str, q: &str) -> vendas::ItemEntrada {
        vendas::ItemEntrada { produto_id: p.into(), quantidade: q.into(), ..Default::default() }
    }

    fn pg(forma: &str, valor: &str) -> PagamentoEntrada {
        PagamentoEntrada { forma: forma.into(), valor: valor.into(), ..Default::default() }
    }

    fn entrada(venda: &str, itens: Vec<(&str, &str, bool)>, destino: &str, resto: &str) -> Entrada {
        Entrada {
            venda_id: venda.into(),
            itens: itens
                .into_iter()
                .map(|(id, q, defeito)| ItemEntrada {
                    venda_item_id: id.into(),
                    quantidade: q.into(),
                    defeito,
                    ..Default::default()
                })
                .collect(),
            destino: destino.into(),
            resto: resto.into(),
            motivo: "Não serviu".into(),
        }
    }

    #[test]
    fn com07_reimpressao_do_vale_cancelado() {
        let b = Banco::em_memoria().unwrap();
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let u = usuarios::criar(c, d, "Caixa teste", "1234", true).unwrap().id;
        caixa::abrir(c, d, &u, "Teste", "0").unwrap();
        let filtro = peca(&b, &u, "Filtro", "10");
        let e = VendaEntrada {
            itens: vec![item(&filtro, "1")],
            tabela: 1,
            pagamentos: vec![pg("dinheiro", "20")],
            ..Default::default()
        };
        let venda = vendas::concluir(c, d, &u, &e).unwrap();
        let i = da_venda(c, &venda).unwrap().itens[0].venda_item_id.clone();
        let dev = devolver(c, d, &u, &entrada(&venda, vec![(&i, "1", false)], "vale", "")).unwrap();
        let vale = vales_abertos(c, "").unwrap().remove(0).id;
        let imprimir = || [crate::impressao::devolucao(c, &dev).unwrap(), crate::impressao::vale(c, &vale).unwrap()];
        for papel in imprimir() {
            assert!(papel.contains("Vale para qualquer compra"));
        }
        desfazer(c, d, &u, &dev, "engano").unwrap();
        for papel in imprimir() {
            assert!(papel.contains("CANCELADO"));
            assert!(!papel.contains("Vale para qualquer compra"));
        }
    }

    #[test]
    fn credito_por_peca_inclui_o_centavo_da_ultima_unidade() {
        let b = Banco::em_memoria().unwrap();
        crate::config::gravar(&b.conn, "desconto_peca", "1000").unwrap();
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let u = usuarios::criar(c, d, "Caixa teste", "1234", true).unwrap().id;
        caixa::abrir(c, d, &u, "Teste", "0").unwrap();
        let p = peca(&b, &u, "Filtro", "10");
        let e = VendaEntrada {
            itens: vec![item(&p, "3")],
            tabela: 1,
            desconto: "0,01".into(),
            pagamentos: vec![pg("dinheiro", "59,99")],
            ..Default::default()
        };
        let venda = vendas::concluir(c, d, &u, &e).unwrap();
        let i = da_venda(c, &venda).unwrap().itens[0].venda_item_id.clone();
        let devolver_qtd = |q| entrada(&venda, vec![(&i, q, false)], "pix", "");
        let inteira = calcular(c, &devolver_qtd("3")).unwrap();
        assert_eq!(inteira.valores_dos_itens[&i], "59,99");
        let primeira = calcular(c, &devolver_qtd("2")).unwrap();
        let id = devolver(c, d, &u, &devolver_qtd("2")).unwrap();
        let ultima = calcular(c, &devolver_qtd("1")).unwrap();
        assert_eq!(primeira.valores_dos_itens[&i], primeira.valor);
        assert_eq!(ultima.valores_dos_itens[&i], ultima.valor);
        assert_eq!(primeira.v_valor + ultima.v_valor, inteira.v_valor);
        let feitas = listar(c, "").unwrap();
        assert_eq!(feitas.iter().find(|x| x.id == id).unwrap().em_pix, primeira.valor);
    }

    #[test]
    fn devolve_com_vale_dinheiro_e_crediario() {
        let b = Banco::em_memoria().unwrap();
        crate::config::gravar(&b.conn, "desconto_peca", "1000").unwrap();
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        caixa::abrir(c, d, &u, "Caixa 1", "100").unwrap();
        let filtro = peca(&b, &u, "Filtro", "10"); // preço 20
        let vela = peca(&b, &u, "Vela", "5"); // preço 10
                                              // 2 filtros + 4 velas = 80, com 10% de desconto na venda = 72, em dinheiro.
        let e = VendaEntrada {
            itens: vec![item(&filtro, "2"), item(&vela, "4")],
            tabela: 1,
            desconto: "10%".into(),
            pagamentos: vec![pg("dinheiro", "72")],
            ..Default::default()
        };
        let venda = vendas::concluir(c, d, &u, &e).unwrap();
        let p = da_venda(c, &venda).unwrap();
        assert_eq!(p.itens.len(), 2);
        assert_eq!(p.itens[0].valor_unitario, "18,00"); // 20 com 10% de desconto
        let (i_filtro, i_vela) = (p.itens[0].venda_item_id.clone(), p.itens[1].venda_item_id.clone());

        // Mais do que vendeu: não deixa.
        let x = calcular(c, &entrada(&venda, vec![(&i_filtro, "3", false)], "vale", "")).unwrap();
        assert!(x.erro.contains("no máximo 2"), "{}", x.erro);

        // 1 filtro volta em vale-troca (18,00); 1 vela com defeito em dinheiro (9,00).
        let prever = |f, v| {
            let itens = vec![(&*i_filtro, "2", f), (&*i_vela, "4", v)];
            let calculo = calcular(c, &entrada(&venda, itens, "vale", "")).unwrap();
            assert_eq!(calculo.valores_dos_itens[&i_filtro], "36,00");
            assert_eq!(calculo.valores_dos_itens[&i_vela], "36,00");
            serde_json::to_value(calculo).unwrap()["comDefeito"].clone()
        };
        assert_eq!(prever(true, true), "6 UN");
        assert_eq!(prever(true, false), "2 UN");
        assert_eq!(prever(false, false), "");
        let id = devolver(c, d, &u, &entrada(&venda, vec![(&i_filtro, "1", false)], "vale", "")).unwrap();
        devolver(c, d, &u, &entrada(&venda, vec![(&i_vela, "1", true)], "dinheiro", "")).unwrap();
        assert_eq!(estoque::saldo(c, &filtro).unwrap(), 9_000); // 10 - 2 + 1
        assert_eq!(estoque::saldo(c, &vela).unwrap(), 6_000); // a com defeito não volta
        let s = caixa::sessao_aberta(c, d).unwrap().unwrap();
        let r = caixa::resumo(c, &s.id).unwrap();
        assert_eq!((r.devolvido.as_str(), r.esperado.as_str()), ("9,00", "163,00")); // 100 + 72 - 9

        // O vale aparece e paga parte de uma compra nova.
        let vales = vales_abertos(c, "").unwrap();
        assert_eq!((vales.len(), vales[0].saldo.as_str()), (1, "18,00"));
        let vale = vales[0].id.clone();
        let mais = |valor: &str| VendaEntrada {
            itens: vec![item(&vela, "1")],
            tabela: 1,
            pagamentos: vec![PagamentoEntrada { forma: "vale".into(), valor: valor.into(), vale_id: vale.clone() }],
            ..Default::default()
        };
        assert!(vendas::concluir(c, d, &u, &mais("12")).is_err()); // pagou a mais com vale
        let nova = vendas::concluir(c, d, &u, &mais("10")).unwrap();
        assert_eq!(saldo_vale(c, &vale).unwrap(), 800);
        let historico = listar(c, "").unwrap();
        let usada = historico.iter().find(|x| x.id == id).unwrap();
        assert_eq!(usada.vale_numero, vales[0].numero);
        assert!(historico.iter().any(|x| x.em_dinheiro == "9,00"));
        assert_eq!(usada.saldo_vale, "8,00");
        assert_eq!(usada.vale_venda_id, nova);
        assert!(listar(c, &usada.numero.to_string()).unwrap().iter().any(|x| x.id == id));
        // Vale usado: não dá para desfazer a devolução...
        assert!(desfazer(c, d, &u, &id, "engano").is_err());
        // ... até cancelar a venda que usou o vale.
        vendas::cancelar(c, d, &u, &nova, "teste").unwrap();
        assert_eq!(saldo_vale(c, &vale).unwrap(), 1_800);
        // Venda com devolução não se cancela.
        assert!(vendas::cancelar(c, d, &u, &venda, "teste").is_err());
        desfazer(c, d, &u, &id, "engano").unwrap();
        assert_eq!(estoque::saldo(c, &filtro).unwrap(), 8_000);
        assert_eq!(saldo_vale(c, &vale).unwrap(), 0);

        // No painel, a venda conta inteira (vendas líquidas) e a devolução à parte.
        let p = painel::resumo(c).unwrap();
        assert_eq!(p.hoje.total, "72,00");
        assert_eq!(p.devolvido_mes, "9,00");

        // Resto da venda: o último filtro e as 3 velas (com o arredondamento certo).
        let x = calcular(c, &entrada(&venda, vec![(&i_filtro, "2", false), (&i_vela, "3", false)], "pix", "")).unwrap();
        assert_eq!(x.valor, "63,00");
        assert_eq!(x.partes[0].nome, "Pix ou cartão");
    }

    #[test]
    fn din01_so_devolve_o_que_foi_pago_e_abate_primeiro_a_venda_certa() {
        let b = Banco::em_memoria().unwrap();
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        caixa::abrir(c, d, &u, "Caixa 1", "100").unwrap();
        let mut f = pessoas::ficha_nova(c, "cliente").unwrap();
        f.nome = "Cliente teste".into();
        let cliente = pessoas::salvar(c, d, &u, &f).unwrap();
        let p = peca(&b, &u, "Filtro", "10");
        let vender = |pagamentos| {
            vendas::concluir(
                c,
                d,
                &u,
                &VendaEntrada {
                    itens: vec![item(&p, "2")],
                    tabela: 1,
                    cliente_id: cliente.clone(),
                    pagamentos,
                    ..Default::default()
                },
            )
            .unwrap()
        };
        let outra = vender(vec![pg("crediario", "40")]);
        for destino in ["dinheiro", "pix", "vale"] {
            let venda = vender(vec![pg("dinheiro", "10"), pg("crediario", "30")]);
            let i = da_venda(c, &venda).unwrap().itens[0].venda_item_id.clone();
            let e = entrada(&venda, vec![(&i, "1", false)], destino, "");
            assert_eq!(calcular(c, &e).unwrap().v_partes, (0, 0, 0, 2000));
            devolver(c, d, &u, &e).unwrap();
            assert_eq!(crediario_aberto(c, &venda).unwrap(), 1000);
            let x = calcular(c, &e).unwrap();
            assert_eq!(x.v_partes.3, 1000);
            assert_eq!(x.partes[1].destino, destino);
            assert_eq!(x.partes[1].valor, "10,00");
            let id = devolver(c, d, &u, &e).unwrap();
            assert_eq!(crediario_aberto(c, &venda).unwrap(), 0);
            assert_eq!(crediario_aberto(c, &outra).unwrap(), 4000);
            desfazer(c, d, &u, &id, "Conferência").unwrap();
            assert_eq!(crediario_aberto(c, &venda).unwrap(), 1000);
        }
    }

    #[test]
    fn abate_do_crediario_e_o_resto_vira_vale() {
        let b = Banco::em_memoria().unwrap();
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        caixa::abrir(c, d, &u, "Caixa 1", "0").unwrap();
        let mut f = pessoas::ficha_nova(c, "cliente").unwrap();
        f.nome = "Maria".into();
        let cliente = pessoas::salvar(c, d, &u, &f).unwrap();
        let filtro = peca(&b, &u, "Filtro", "10"); // 20
                                                   // 3 filtros = 60: 20 de entrada e 40 no crediário.
        let e = VendaEntrada {
            itens: vec![item(&filtro, "3")],
            tabela: 1,
            cliente_id: cliente.clone(),
            pagamentos: vec![pg("dinheiro", "20"), pg("crediario", "40")],
            ..Default::default()
        };
        let venda = vendas::concluir(c, d, &u, &e).unwrap();
        let i = da_venda(c, &venda).unwrap().itens[0].venda_item_id.clone();
        assert_eq!(da_venda(c, &venda).unwrap().crediario_aberto, "40,00");
        // Devolve os 3 (60): 40 abatem o crediário e os outros 20 precisam de destino.
        let x = calcular(c, &entrada(&venda, vec![(&i, "3", false)], "crediario", "")).unwrap();
        assert!(x.precisa_resto && !x.erro.is_empty());
        devolver(c, d, &u, &entrada(&venda, vec![(&i, "3", false)], "crediario", "vale")).unwrap();
        assert_eq!(da_venda(c, &venda).unwrap().crediario_aberto, "0,00");
        let vales = vales_abertos(c, &cliente).unwrap();
        assert_eq!((vales[0].saldo.as_str(), vales[0].cliente.as_str()), ("20,00", "Maria"));
        let l = listar(c, "maria").unwrap();
        assert_eq!(l.len(), 1);
        assert!(l[0].como.contains("crediário") && l[0].como.contains("vale-troca"));
        assert!(crate::impressao::devolucao(c, &l[0].id).unwrap().contains("Vale-troca nº 1"));
    }

    /// R2 (D-AUD-4, decisão do proprietário de 25/11/2026): o abatimento de uma devolução não é pagamento, então não
    /// acerta a multa e os juros da parcela atrasada: eles continuam contando desde o vencimento, sobre o que falta.
    #[test]
    fn r2_abatimento_da_devolucao_nao_acerta_multa_e_juros() {
        let b = Banco::em_memoria().unwrap();
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        caixa::abrir(c, d, &u, "Caixa 1", "0").unwrap();
        let mut f = pessoas::ficha_nova(c, "cliente").unwrap();
        f.nome = "Maria".into();
        let cliente = pessoas::salvar(c, d, &u, &f).unwrap();
        let filtro = peca(&b, &u, "Filtro", "10"); // 20
        let e = VendaEntrada {
            itens: vec![item(&filtro, "3")],
            tabela: 1,
            cliente_id: cliente.clone(),
            pagamentos: vec![pg("dinheiro", "20"), pg("crediario", "40")],
            ..Default::default()
        };
        let venda = vendas::concluir(c, d, &u, &e).unwrap();
        crate::receber::salvar_taxas(c, "2", "1", "").unwrap();
        c.execute("UPDATE conta_receber SET vencimento = date('now', 'localtime', '-30 days')", []).unwrap();
        let i = da_venda(c, &venda).unwrap().itens[0].venda_item_id.clone();
        devolver(c, d, &u, &entrada(&venda, vec![(&i, "1", false)], "crediario", "")).unwrap();
        let parcelas = crate::receber::cliente(c, &cliente, false).unwrap().parcelas;
        // 20,00 com 30 dias de atraso: multa 0,40 + juros 0,20, desde o vencimento.
        assert_eq!((parcelas[0].saldo.as_str(), parcelas[0].juros.as_str()), ("20,00", "0,60"));
    }

    /// T070 (OPUS-B-1 = AUD-B-3 da auditoria da 0.9.18-dev.3.3.3): o abatimento do crediário por uma devolução
    /// não se estorna em Receber (as parcelas voltariam a ficar em aberto com a devolução valendo); desfaz-se a
    /// devolução em Trocas e devoluções.
    #[test]
    fn abatimento_da_devolucao_nao_se_estorna_no_receber() {
        let b = Banco::em_memoria().unwrap();
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        caixa::abrir(c, d, &u, "Caixa 1", "0").unwrap();
        let mut f = pessoas::ficha_nova(c, "cliente").unwrap();
        f.nome = "Maria".into();
        let cliente = pessoas::salvar(c, d, &u, &f).unwrap();
        let filtro = peca(&b, &u, "Filtro", "10"); // 20
        let e = VendaEntrada {
            itens: vec![item(&filtro, "3")],
            tabela: 1,
            cliente_id: cliente.clone(),
            pagamentos: vec![pg("dinheiro", "20"), pg("crediario", "40")],
            ..Default::default()
        };
        let venda = vendas::concluir(c, d, &u, &e).unwrap();
        let i = da_venda(c, &venda).unwrap().itens[0].venda_item_id.clone();
        // devolve 1 filtro (20), abatido do crediário: fica devendo 20
        let dev = devolver(c, d, &u, &entrada(&venda, vec![(&i, "1", false)], "crediario", "")).unwrap();
        assert_eq!(da_venda(c, &venda).unwrap().crediario_aberto, "20,00");
        let rec: String =
            c.query_row("SELECT recebimento_id FROM devolucao WHERE id = ?1", [&dev], |l| l.get(0)).unwrap();
        // o núcleo recusa, sem mudar nada
        let erro = crate::receber::estornar(c, d, &u, &rec, "errado").unwrap_err().to_string();
        assert!(erro.contains("Trocas e devoluções"), "{erro}");
        assert_eq!(da_venda(c, &venda).unwrap().crediario_aberto, "20,00");
        // e a tela não oferece o estorno dessa linha
        let conta = crate::receber::cliente(c, &cliente, true).unwrap();
        let linha = conta.recebimentos.iter().find(|r| r.id == rec).expect("a linha do abatimento");
        let na_tela = serde_json::to_value(linha).unwrap();
        assert_eq!(
            na_tela.get("estornavel"),
            Some(&serde_json::json!(false)),
            "o Receber oferece estornar o abatimento"
        );
        // o caminho certo continua: desfazer a devolução devolve a dívida inteira
        desfazer(c, d, &u, &dev, "engano").unwrap();
        assert_eq!(da_venda(c, &venda).unwrap().crediario_aberto, "40,00");
    }
}
