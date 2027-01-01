//! Vendas e orçamentos.
//!
//! O carrinho fica na tela. A cada mudança a tela pede `calcular` (preços,
//! descontos, estoque, total e troco); ao receber, `concluir` grava tudo de
//! uma vez: venda, itens, pagamentos e a saída do estoque.
//!
//! Um orçamento é a mesma coisa sem pagamento e sem mexer no estoque; depois
//! ele pode virar venda.

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::caixa::{self, FORMAS};
use crate::cheques::{calcular_cheques, ChequesCalculo};
use crate::erro::{Erro, Resultado};
use crate::{
    auditoria, cheques, config, crediario, documento, encomendas, estoque, numeros, receber, tempo, texto, unidades,
};

const MAX_ITENS: usize = 500;

// ---------------------------------------------------------------------------
// O que vem da tela.
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemEntrada {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub linha_os: String,
    /// Vazio = serviço (mão de obra), com a descrição e o preço digitados.
    pub produto_id: String,
    /// Serviço: o que foi feito (ex.: "Troca de pastilhas").
    pub descricao: String,
    pub quantidade: String,
    /// Preço de cada unidade; vazio = preço da tabela.
    pub preco: String,
    /// Desconto do item: "5,00" (reais) ou "10%".
    pub desconto: String,
    /// Falta no estoque e o cliente quer encomendar.
    pub encomendar: bool,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PagamentoEntrada {
    pub forma: String,
    pub valor: String,
    /// Vale-troca usado (forma "vale").
    pub vale_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemConferido {
    produto_id: String,
    quantidade: String,
    preco: String,
    desconto: String,
    total: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VendaEntrada {
    pub itens: Vec<ItemEntrada>,
    pub tabela: i64,
    pub cliente_id: String,
    /// Nome digitado sem cadastro (ex.: "João mecânico").
    pub cliente_nome: String,
    /// Desconto no total: "5,00" ou "10%".
    pub desconto: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_conferido: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desconto_conferido: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub itens_conferidos: Option<Vec<ItemConferido>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vencimentos_conferidos: Option<Vec<String>>,
    pub pagamentos: Vec<PagamentoEntrada>,
    pub observacoes: String,
    /// Orçamento que está virando venda.
    pub orcamento_id: String,
    /// Orçamento: validade em dias.
    pub validade_dias: i64,
    /// Crediário: em quantas parcelas (0 ou 1 = uma só).
    pub parcelas: i64,
    /// Crediário: 1º vencimento "dd/mm/aaaa" (vazio = automático).
    pub primeiro_vencimento: String,
    /// Cheque: quantos, bom para, banco e número.
    pub cheques: cheques::ChequesEntrada,
    /// Encomenda que está sendo entregue (e paga) nesta venda.
    pub encomenda_id: String,
    /// Sem produto no cadastro, a pessoa escolhe a linha ou -1 para só vender.
    pub linha_encomenda: Option<i64>,
    pub pedido_primeiro: String,
    pub entrega_confirmada: String,
    /// Ordem de serviço que está sendo entregue (e paga) nesta venda.
    pub os_id: String,
}

// ---------------------------------------------------------------------------
// O que volta para a tela.
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemCalculado {
    pub produto_id: String,
    pub codigo: String,
    pub descricao: String,
    pub marca: String,
    pub unidade: String,
    pub quantidade: String,
    pub preco: String,
    pub preco_tabela: String,
    pub desconto: String,
    pub desconto_rateado: bool,
    pub total: String,
    pub estoque: String,
    /// Vende mais do que o sistema diz que tem.
    pub falta_estoque: bool,
    /// Quanto falta no estoque (o que seria encomendado).
    pub falta: String,
    pub encomendar: bool,
    pub local: String,
    /// Serviço (mão de obra): não tem estoque.
    pub servico: bool,
    /// A unidade vende quebrado (KG, LT, MT...).
    pub fracionada: bool,
    /// Problema neste item (desconto acima do máximo, quantidade inválida...).
    pub erro: String,
    /// 016 T094 (análise 37, achado 3; D-T094 do dono, 13/12): a peça foi apagada depois de entrar no carrinho
    /// (carrinho guardado nos Rascunhos). A tela avisa e tira o item; a venda nunca a grava. Vale também para a peça
    /// que saiu do banco de vez (veja [`item_sem_peca`]).
    pub apagada: bool,
    #[serde(skip)]
    pub v_quantidade: i64,
    #[serde(skip)]
    pub v_preco: i64,
    #[serde(skip)]
    pub v_desconto: i64,
    #[serde(skip)]
    pub v_total: i64,
    #[serde(skip)]
    pub v_custo: i64,
    #[serde(skip)]
    pub v_comissao: Option<i64>,
    #[serde(skip)]
    pub v_falta: i64,
    /// R4: o desconto máximo da peça e o valor cheio do item (quantidade × preço da tabela).
    #[serde(skip)]
    pub v_desconto_maximo: Option<i64>,
    #[serde(skip)]
    pub v_cheio: i64,
    /// R18: o valor líquido desta peça no orçamento de onde a venda saiu.
    #[serde(skip)]
    pub v_orcamento: Option<NoOrcamento>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Calculo {
    pub exige_gerente: bool,
    /// A ficha e o orçamento registram a mesma tabela consultada na precificação.
    #[serde(skip)]
    tabela_aplicada: i64,
    pub itens: Vec<ItemCalculado>,
    pub quantidade_itens: String,
    pub subtotal: String,
    pub desconto_itens: String,
    pub desconto: String,
    pub total: String,
    pub pago: String,
    pub falta: String,
    pub troco: String,
    pub erro_desconto: String,
    pub cliente: String,
    /// Itens marcados para encomendar.
    pub encomendas: i64,
    pub erro_encomenda: String,
    pub escolha_entrega: String,
    pub escolher_pedido: bool,
    pub confirmar_entrega: String,
    pub outros_pedidos: Vec<serde_json::Value>,
    pub aviso_entrega: String,
    #[serde(skip)]
    entrega_encomenda: i64,
    #[serde(skip)]
    entrega_os: EntregaOs,
    pub crediario: Crediario,
    pub cheques: ChequesCalculo,
    #[serde(skip)]
    pub v_subtotal: i64,
    #[serde(skip)]
    pub v_desconto: i64,
    #[serde(skip)]
    pub v_total: i64,
    #[serde(skip)]
    pub v_pago: i64,
    #[serde(skip)]
    pub v_troco: i64,
}

/// O que vai para o crediário nesta venda.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Crediario {
    #[serde(skip)]
    acima_do_limite: bool,
    pub valor: String,
    pub parcelas: Vec<crediario::ParcelaPrevia>,
    pub disponivel: Option<String>,
    pub excesso: String,
    pub avisos: Vec<String>,
    pub erro: String,
    pub campo: String,
    #[serde(skip)]
    pub v_valor: i64,
}

fn calcular_crediario(conn: &Connection, e: &VendaEntrada) -> Resultado<Crediario> {
    let valor = numeros::somar(e.pagamentos.iter().filter(|p| p.forma == "crediario").map(valor_para_conta))
        .ok_or_else(|| Erro::validacao("O crediário ficou grande demais."))?;
    let mut c = Crediario { valor: numeros::escrever_dinheiro(valor), v_valor: valor, ..Default::default() };
    if valor == 0 {
        return Ok(c);
    }
    if e.cliente_id.is_empty() {
        c.erro = "Crediário só para cliente cadastrado. Escolha o cliente.".into();
        c.campo = "cliente".into();
        return Ok(c);
    }
    match crediario::previa(conn, &e.cliente_id, valor, e.parcelas, &e.primeiro_vencimento) {
        Ok(p) => c.parcelas = p,
        Err(Erro::Validacao { campo, mensagem }) => {
            c.erro = mensagem;
            c.campo = campo.unwrap_or_default();
        }
        Err(outro) => return Err(outro),
    }
    // O selo usa a mesma leitura do aviso, inclusive quando outro caixa está recebendo.
    let situacao;
    (c.avisos, c.acima_do_limite, situacao) = crediario::conferir_venda(conn, &e.cliente_id, valor)?;
    c.disponivel = Some(situacao.disponivel);
    if let Some(limite) = situacao.v_limite.filter(|_| c.acima_do_limite) {
        c.excesso = numeros::escrever_dinheiro(situacao.v_em_aberto + valor - limite);
    }
    Ok(c)
}

use crate::numeros::ler_desconto;

use super::rateio::ratear_desconto;

/// Limites de uma venda de balcão (bem acima de qualquer venda real; evitam
/// contas que passariam do tamanho dos números).
const QUANTIDADE_MAXIMA: i64 = 1_000_000_000; // 1 milhão de unidades (em milésimos)
const PRECO_MAXIMO: i64 = 100_000_000_000; // R$ 1 bilhão (em centavos)
const TOTAL_MAXIMO: i64 = 10_000_000_000_000; // R$ 100 bilhões

/// O valor de um pagamento nas contas da prévia (pago, cheques, crediário;
/// M-03: uma leitura só): o que não é dinheiro válido conta 0, e o valor
/// fica entre 0 e o máximo de uma venda. A gravação (`gravar`) é mais
/// rígida: lá, valor inválido é erro do campo.
fn valor_para_conta(p: &PagamentoEntrada) -> i64 {
    numeros::ler_dinheiro(&p.valor).ok().flatten().unwrap_or(0).clamp(0, TOTAL_MAXIMO)
}
/// Formas de pagamento numa venda só.
const PAGAMENTOS_MAXIMOS: usize = 50;

/// quantidade (milésimos) × preço (centavos) → centavos.
fn multiplicar(quantidade: i64, preco: i64) -> i64 {
    numeros::saturar((quantidade as i128 * preco as i128 + 500) / 1000)
}

struct Peca {
    codigo: String,
    nome: String,
    marca: String,
    unidade: String,
    custo: i64,
    local: String,
    desconto_maximo: Option<i64>,
    comissao: Option<i64>,
    preco: Option<i64>,
    estoque: i64,
    servico: bool,
    preco_aberto: bool,
    fracionada: bool,
}

fn peca(conn: &Connection, id: &str, tabela: i64) -> Resultado<Option<Peca>> {
    let sql = format!(
        "SELECT codigo, nome, marca, unidade, custo, local, desconto_maximo, comissao,
                CASE WHEN ?2 = 1 THEN {p1}
                     ELSE COALESCE((SELECT preco FROM produto_preco WHERE produto_id = p.id AND tabela = ?2), {p1}) END,
                tipo = 'servico', preco_aberto,
                COALESCE((SELECT fracionada FROM unidade WHERE sigla = p.unidade), 0)
           FROM produto p WHERE id = ?1",
        p1 = crate::produtos::SQL_PRECO_1
    );
    let p = conn
        .query_row(&sql, params![id, tabela], |l| {
            Ok(Peca {
                codigo: l.get(0)?,
                nome: l.get(1)?,
                marca: l.get(2)?,
                unidade: l.get(3)?,
                custo: l.get(4)?,
                local: l.get(5)?,
                desconto_maximo: l.get(6)?,
                comissao: l.get(7)?,
                preco: l.get(8)?,
                estoque: 0,
                servico: l.get(9)?,
                preco_aberto: l.get(10)?,
                fracionada: l.get(11)?,
            })
        })
        .optional()?;
    Ok(match p {
        Some(mut p) => {
            p.estoque = if p.servico { i64::MAX / 4 } else { estoque::saldo(conn, id)? };
            Some(p)
        }
        None => None,
    })
}

/// 016 T094: o que o item com a peça apagada diz (o mesmo aviso para a que ficou marcada e para a que saiu do banco).
const PECA_APAGADA: &str = "Esta peça foi apagada. Tire-a do carrinho.";

/// 016 T094 (ressalva R2 da revisão do código): o item do carrinho cuja peça não está no banco. O cálculo dos outros
/// itens continua; este não conta em nada (quantidade, total, desconto) e o erro trava o concluir.
/// - A peça que saiu do cadastro (a provisória da nota de compra descartada, ou a nunca usada, apagada de vez) vem
///   marcada como a apagada: a tela tira o item e avisa.
/// - A que ainda não chegou de outro computador (o carrinho viaja pela troca e pode chegar antes dela) não vem
///   marcada: o item fica no carrinho até ela chegar ou a pessoa tirá-lo. Quem diz é o registro de alterações, como nas
///   referências da troca (`troca/sync/referencias.rs`): sem a prova de que foi apagada, nada sai do carrinho sozinho.
///
/// O que a pessoa digitou volta como estava. O nome é o que o carrinho guardou; sem ele, um texto simples.
fn item_sem_peca(conn: &Connection, it: &ItemEntrada) -> Resultado<ItemCalculado> {
    let ultima: Option<String> = conn
        .query_row(
            "SELECT operacao FROM alteracao WHERE tabela = 'produto' AND chave = json_array(?1) AND compactada = 0
              ORDER BY ordem DESC, id DESC LIMIT 1",
            [&it.produto_id],
            |l| l.get(0),
        )
        .optional()?;
    let apagada = ultima.as_deref() == Some("apagar");
    let nome: String = texto::limpar(&it.descricao).chars().take(120).collect();
    Ok(ItemCalculado {
        produto_id: it.produto_id.clone(),
        descricao: if nome.is_empty() { "Peça fora do cadastro".into() } else { nome },
        quantidade: it.quantidade.clone(),
        preco: it.preco.clone(),
        preco_tabela: numeros::escrever_dinheiro(0),
        desconto: it.desconto.clone(),
        total: numeros::escrever_dinheiro(0),
        estoque: numeros::escrever_quantidade(0),
        falta: numeros::escrever_quantidade(0),
        erro: if apagada {
            PECA_APAGADA.into()
        } else {
            "Esta peça ainda não chegou a este computador. Espere um pouco ou tire-a do carrinho.".into()
        },
        apagada,
        ..Default::default()
    })
}

/// R4: conferir os centavos que de fato couberam à linha, inclusive a sobra.
fn passa_do_maximo(i: &ItemCalculado, parte: i64, desconto_venda: i64, soma: i64) -> bool {
    excede_com_a_venda(i, parte)
        // R18: com a parte do desconto da venda, o item ainda não fica abaixo do valor líquido do orçamento.
        && !i.v_orcamento.is_some_and(|o| o.cobre_com_a_venda(i.v_total, i.v_quantidade, parte, desconto_venda, soma))
}

/// R4: a conta de [`passa_do_maximo`] sem a garantia do orçamento.
fn excede_com_a_venda(i: &ItemCalculado, parte: i64) -> bool {
    let Some(max) = i.v_desconto_maximo else { return false };
    if parte <= 0 || i.v_cheio <= 0 {
        return false;
    }
    let dado = i128::from(i.v_cheio) - i128::from(i.v_total) + i128::from(parte);
    dado * 10_000 > i128::from(i.v_cheio) * i128::from(max)
}

/// R18 (DP-17, decisão do proprietário de 25/11/2026, regra 18: o orçamento vencido vira venda pelos preços originais
/// dele): o valor líquido de uma peça no orçamento. Na venda que sai dele, vender por esse valor (ou acima) não esbarra
/// no desconto máximo, mesmo que o preço de hoje tenha subido; abaixo dele, vale o desconto máximo de sempre, medido
/// do preço de hoje (A1 da revisão: o desconto não se empilha sobre o do orçamento). As contas são exatas (frações em
/// i128); se passarem do limite do i128, a peça fica sem a garantia do orçamento (vale a regra de sempre).
#[derive(Debug, Clone, Copy)]
pub struct NoOrcamento {
    preco: i64,
    desconto_linha: i64,
    /// Total do item no orçamento, depois do desconto do item.
    item: i64,
    quantidade: i64,
    /// O orçamento garante o preço líquido de cada linha na ordem original.
    liquido_orcado: Option<i64>,
    /// A ordem de serviço admite entregas parciais com desconto proporcional.
    fica_num: i64,
    fica_den: i64,
    /// Decisão 7 do proprietário (25/11/2026): a quantidade orçada da peça (somadas as linhas dela). A garantia vale
    /// só para o cliente do orçamento e até essa quantidade.
    orcada: i64,
}

/// O orçamento de onde a venda sai: o cliente dele e as peças (R18 e decisão 7).
#[derive(Debug, Default)]
struct DoOrcamento {
    linhas: std::collections::HashMap<String, (String, NoOrcamento)>,
    por_posicao: std::collections::HashMap<usize, (String, NoOrcamento)>,
    cliente_id: String,
    cliente: String,
    pecas: std::collections::HashMap<String, NoOrcamento>,
    precos_da_ordem: std::collections::HashMap<String, Vec<NoOrcamento>>,
}

impl DoOrcamento {
    fn mesmo_cliente(&self, e: &VendaEntrada) -> bool {
        if self.cliente_id.is_empty() && e.cliente_id.is_empty() {
            texto::limpar(&self.cliente).to_lowercase() == texto::limpar(&e.cliente_nome).to_lowercase()
        } else {
            self.cliente_id == e.cliente_id
        }
    }

    /// Cada linha da ordem só cobre as unidades negociadas naquele preço.
    /// Gastar primeiro o preço mais alto que cabe preserva os menores para as demais linhas.
    fn reservar_da_ordem(&mut self, chave: &str, i: &ItemCalculado, desconto: i64, soma: i64) -> bool {
        let Some(linhas) = self.precos_da_ordem.get_mut(chave) else { return false };
        let mut falta = i.v_quantidade;
        for linha in linhas.iter_mut() {
            if linha.orcada == 0
                || !linha.cobre_o_item(i.v_total, i.v_quantidade)
                || (desconto > 0 && !linha.cobre_com_a_venda(i.v_total, i.v_quantidade, 0, desconto, soma))
            {
                continue;
            }
            let usar = falta.min(linha.orcada);
            falta -= usar;
            linha.orcada -= usar;
            if falta == 0 {
                return true;
            }
        }
        false
    }
}

impl ItemCalculado {
    /// Uma quantidade escrita como na tela.
    fn quantidade_de(&self, q: i64) -> String {
        numeros::escrever_quantidade(q)
    }

    /// A peça tem preço de tabela (não é avulso nem de preço aberto).
    fn v_preco_tabela_conhecido(&self) -> bool {
        self.preco_tabela != "0,00" && !self.preco_tabela.is_empty()
    }
}

impl NoOrcamento {
    /// `total` de `quantidade` (depois do desconto do item) não fica abaixo do valor líquido do orçamento, por unidade?
    fn cobre_o_item(&self, total: i64, quantidade: i64) -> bool {
        let (a, b) =
            ((total as i128).checked_mul(self.quantidade as i128), (self.item as i128).checked_mul(quantidade as i128));
        quantidade > 0 && matches!((a, b), (Some(a), Some(b)) if a >= b)
    }

    /// O mesmo depois da parte do desconto da venda: `total × (soma − desconto_venda) / soma` contra o líquido final
    /// do orçamento (`item × fica_num / fica_den`), por unidade.
    fn cobre_com_a_venda(&self, total: i64, quantidade: i64, parte: i64, desconto_venda: i64, soma: i64) -> bool {
        if quantidade <= 0 || soma <= 0 || self.fica_den <= 0 {
            return false;
        }
        if let Some(liquido) = self.liquido_orcado {
            return i128::from(total - parte) * i128::from(self.quantidade)
                >= i128::from(liquido) * i128::from(quantidade);
        }
        let agora = (total as i128)
            .checked_mul((soma - desconto_venda) as i128)
            .and_then(|x| x.checked_mul(self.fica_den as i128))
            .and_then(|x| x.checked_mul(self.quantidade as i128));
        let orcamento = (self.item as i128)
            .checked_mul(self.fica_num as i128)
            .and_then(|x| x.checked_mul(soma as i128))
            .and_then(|x| x.checked_mul(quantidade as i128));
        matches!((agora, orcamento), (Some(a), Some(o)) if a >= o)
    }
}

/// R18: o valor líquido de cada peça no orçamento ainda aberto (a venda o fecha; vendido ou cancelado não serve de
/// referência). Peça repetida no orçamento: vale a linha de maior valor por unidade (a mais exigente).
fn liquidos_do_orcamento(conn: &Connection, orcamento_id: &str, os_id: &str) -> Resultado<DoOrcamento> {
    let mut o = DoOrcamento::default();
    let ordem = !os_id.is_empty();
    if !ordem && orcamento_id.is_empty() {
        return Ok(o);
    }
    let origem = if ordem { os_id } else { orcamento_id };
    let consulta = if ordem {
        "SELECT desconto_restante,COALESCE(cliente_id,''),cliente_nome FROM ordem_saldo
         WHERE id=?1 AND situacao IN ('orcamento','aprovada','pronta')"
    } else {
        "SELECT desconto, COALESCE(cliente_id, ''), cliente_nome FROM venda
         WHERE id = ?1 AND tipo = 'orcamento' AND situacao = 'aberto'"
    };
    let cabeca: Option<(i64, String, String)> =
        conn.query_row(consulta, [origem], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?))).optional()?;
    let Some((desconto_total, cliente_id, cliente)) = cabeca else { return Ok(o) };
    o.cliente_id = cliente_id;
    o.cliente = cliente;
    let mapa = &mut o.pecas;
    let itens = if ordem {
        "SELECT COALESCE(produto_id, ''), falta, preco, desconto_restante,descricao,id FROM ordem_item_saldo WHERE ordem_id=?1 AND falta>0"
    } else {
        "SELECT COALESCE(produto_id, ''), quantidade, preco, desconto,descricao,id FROM venda_item WHERE venda_id=?1 ORDER BY ordem,id"
    };
    let linhas: Vec<(String, i64, i64, i64, String, String)> = conn
        .prepare(itens)?
        .query_map([origem], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?)))?
        .collect::<Result<_, _>>()?;
    let totais: Vec<i64> = linhas.iter().map(|(_, q, p, d, ..)| multiplicar(*q, *p) - d).collect();
    let soma = numeros::soma(totais.iter().copied())?;
    // Na OS, o desconto dos itens já está fora do desconto geral.
    let desconto_itens = if ordem { 0 } else { numeros::soma(linhas.iter().map(|l| l.3))? };
    let desconto_venda = (desconto_total - desconto_itens).clamp(0, soma.max(0));
    let partes = ratear_desconto(desconto_venda, &totais);
    for (posicao, (((produto_id, quantidade, preco, desconto_linha, descricao, linha_id), item), parte)) in
        linhas.into_iter().zip(totais).zip(partes).enumerate()
    {
        if quantidade <= 0 {
            continue;
        }
        let avulso = produto_id.is_empty();
        // R13: a peça do orçamento pela raiz (o carrinho também está pela raiz).
        let produto_id = if produto_id.is_empty() {
            format!("avulso:{}", texto::limpar(&descricao))
        } else {
            estoque::raiz(conn, &produto_id)?
        };
        let orcada = mapa.get(&produto_id).map_or(0, |v| v.orcada) + quantidade;
        let novo = NoOrcamento {
            preco,
            desconto_linha,
            item,
            quantidade,
            liquido_orcado: (!ordem).then_some(item - parte),
            fica_num: soma - desconto_venda,
            fica_den: soma,
            orcada,
        };
        // O orçamento continua usando a linha mais exigente. Na ordem, a primeira
        // conferência é pelo menor valor e a reserva a seguir distribui os preços.
        if ordem {
            o.linhas.insert(linha_id, (produto_id.clone(), novo));
            o.precos_da_ordem.entry(produto_id.clone()).or_default().push(NoOrcamento { orcada: quantidade, ..novo });
        } else {
            o.por_posicao.insert(posicao, (produto_id.clone(), novo));
            // Sem ficha, só a própria linha pode usar o desconto combinado.
            if avulso {
                continue;
            }
        }
        let fica = match mapa.get(&produto_id) {
            Some(velho)
                if !ordem
                    && velho.cobre_o_item(novo.item, novo.quantidade)
                    && novo.cobre_o_item(velho.item, velho.quantidade)
                    && i128::from(velho.liquido_orcado.unwrap_or(0)) * i128::from(novo.quantidade)
                        > i128::from(novo.liquido_orcado.unwrap_or(0)) * i128::from(velho.quantidade) =>
            {
                NoOrcamento { orcada, ..*velho }
            }
            Some(velho) if velho.cobre_o_item(novo.item, novo.quantidade) == ordem => NoOrcamento { orcada, ..*velho },
            _ => novo,
        };
        mapa.insert(produto_id, fica);
    }
    for linhas in o.precos_da_ordem.values_mut() {
        linhas.sort_by(|a, b| {
            (i128::from(b.item) * i128::from(a.quantidade)).cmp(&(i128::from(a.item) * i128::from(b.quantidade)))
        });
    }
    Ok(o)
}

#[derive(Debug, Default)]
struct EntregaOs {
    linhas: Vec<serde_json::Value>,
    por_item: Vec<i64>,
    sob_encomenda: Vec<i64>,
    combinado: i64,
    desconto: i64,
    parcial: bool,
}

/// Cada linha só pode consumir o saldo da peça ou da mão de obra correspondente.
/// Quando a mesma peça tem dois preços, o preço combinado identifica a linha primeiro.
fn conferir_entrega_os(
    conn: &Connection,
    e: &VendaEntrada,
    itens: &[ItemCalculado],
    reservada: &[i64],
) -> Resultado<EntregaOs> {
    if e.os_id.is_empty() {
        return Ok(EntregaOs::default());
    }
    let combinado = conn
        .query_row("SELECT desconto_restante FROM ordem_saldo WHERE id=?1", [&e.os_id], |l| l.get::<_, i64>(0))
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Ordem de serviço".into()))?;
    let mut entrega = EntregaOs { combinado, ..Default::default() };
    let mut disponivel: Vec<_> =
        itens.iter().enumerate().map(|(n, i)| i.v_quantidade - reservada.get(n).copied().unwrap_or_default()).collect();
    let iniciais = disponivel.clone();
    let mut consulta = conn.prepare(
        "SELECT id,COALESCE(produto_id,''),descricao,falta,preco,desconto_restante
        FROM ordem_item_saldo WHERE ordem_id=?1 AND falta>0 ORDER BY ordem",
    )?;
    let mut linhas = consulta.query([&e.os_id])?;
    let (mut total, mut levou) = (0i128, 0i128);
    struct Pendente {
        id: String,
        raiz: String,
        descricao: String,
        falta: i64,
        preco: i64,
        desconto: i64,
        q: i64,
        abatido: i64,
    }
    let mut pendentes = Vec::new();
    while let Some(l) = linhas.next()? {
        let id: String = l.get(0)?;
        let produto: String = l.get(1)?;
        let descricao: String = l.get(2)?;
        let falta: i64 = l.get(3)?;
        let preco: i64 = l.get(4)?;
        let desconto: i64 = l.get(5)?;
        let raiz = if produto.is_empty() { produto } else { estoque::raiz(conn, &produto)? };
        pendentes.push(Pendente {
            id,
            raiz,
            descricao: texto::limpar(&descricao),
            falta,
            preco,
            desconto,
            q: 0,
            abatido: 0,
        });
    }
    if pendentes.is_empty() && tem_encomenda_paga(conn, &e.os_id)? {
        return Err(Erro::campo("osId", "A peça já está paga. Faça a entrega em Estoque › Encomendas."));
    }
    // Primeiro reserve todas as correspondências exatas. Só depois distribua
    // itens cujo preço foi alterado, sem tomar o lugar de uma linha posterior.
    for prioridade in 0..3 {
        for p in &mut pendentes {
            for ((i, resta), entrada) in itens.iter().zip(&mut disponivel).zip(&e.itens) {
                if p.q == p.falta {
                    break;
                }
                if *resta == 0
                    || (!entrada.linha_os.is_empty() && entrada.linha_os != p.id)
                    || i.produto_id != p.raiz
                    || (p.raiz.is_empty() && p.descricao != texto::limpar(&i.descricao))
                {
                    continue;
                }
                let usar = (*resta).min(p.falta - p.q);
                let nivel = if p.preco != i.v_preco {
                    2
                } else if i128::from(p.desconto) * i128::from(i.v_quantidade)
                    == i128::from(i.v_desconto) * i128::from(p.falta)
                {
                    0
                } else {
                    1
                };
                if prioridade != nivel {
                    continue;
                }
                // A linha editada pode ter recebido menos desconto que o
                // combinado. A diferença entre cotas acumuladas evita contar
                // os mesmos centavos duas vezes ao dividir o item.
                let consumido = i.v_quantidade - *resta;
                let cota = |q| i128::from(i.v_desconto) * i128::from(q) / i128::from(i.v_quantidade);
                p.abatido += (cota(consumido + usar) - cota(consumido)) as i64;
                *resta -= usar;
                p.q += usar;
            }
        }
    }
    for Pendente { id, falta, preco, desconto, q, abatido, .. } in pendentes {
        let base = (multiplicar(falta, preco) - desconto).max(0);
        total += i128::from(base);
        entrega.parcial |= q < falta;
        if q > 0 {
            entrega.linhas.push(serde_json::json!({"id":id,"q":q,"d":abatido}));
            levou += i128::from(base) * i128::from(q) / i128::from(falta);
        }
    }
    // Trabalhar em centavos. Uma parcela parcial não consome o centavo da última.
    if total > 0 && levou > 0 {
        entrega.desconto = (i128::from(combinado) * levou / total) as i64;
    }
    for ((i, inicio), resto) in itens.iter().zip(iniciais).zip(disponivel) {
        entrega.por_item.push(inicio - resto);
        entrega.sob_encomenda.push(if i.encomendar { (i.v_falta - resto).max(0) } else { 0 });
    }
    Ok(entrega)
}

fn tem_encomenda_paga(conn: &Connection, ordem: &str) -> Resultado<bool> {
    Ok(conn.query_row("SELECT EXISTS(SELECT 1 FROM ordem_encomenda WHERE ordem_id=?1)", [ordem], |l| l.get(0))?)
}

fn quantidade_entregue(i: &ItemCalculado) -> i64 {
    (i.v_quantidade - if i.encomendar { i.v_falta } else { 0 }).max(0)
}

/// Calculada também na reserva da venda. Não aceita a quantidade pronta da tela.
fn conferir_encomenda(
    conn: &Connection,
    e: &VendaEntrada,
    itens: &[ItemCalculado],
    usadas: &[i64],
) -> Resultado<(String, String, i64, Vec<i64>)> {
    if e.encomenda_id.is_empty() {
        return Ok(Default::default());
    }
    let (produto, descricao, falta,cliente,nome): (Option<String>, String, i64, String, String) = conn
        .query_row(
            "SELECT produto_id,descricao,falta,COALESCE(cliente_id,''),cliente_nome FROM encomenda_saldo WHERE id=?1 AND venda_id IS NULL
         AND situacao IN ('aberta','pedida','chegou') AND falta>0",
            [&e.encomenda_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?,l.get(3)?,l.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::campo("encomenda", "A encomenda foi encerrada ou já foi paga. Confira em Encomendas."))?;
    if cliente != e.cliente_id
        || cliente.is_empty() && texto::limpar(&nome).to_lowercase() != texto::limpar(&e.cliente_nome).to_lowercase()
    {
        return Ok((
            String::new(),
            "O cliente mudou. A venda pode continuar e a encomenda ficará aberta.".into(),
            0,
            vec![],
        ));
    }
    let raiz = produto.map(|p| estoque::raiz(conn, &p)).transpose()?;
    let pergunta = if raiz.is_none() { descricao.clone() } else { String::new() };
    if raiz.is_none()
        && e.linha_encomenda
            .is_some_and(|n| n != -1 && !itens.get(n as usize).is_some_and(|i| !i.servico && !i.produto_id.is_empty()))
    {
        return Err(Erro::campo("linhaEncomenda", "Selecione a peça da encomenda no carrinho."));
    }
    let mut q = 0;
    let mut reservada = vec![0; itens.len()];
    for (n, i) in itens.iter().enumerate() {
        if raiz.as_ref().map_or(e.linha_encomenda == Some(n as i64), |p| *p == i.produto_id) {
            reservada[n] = (quantidade_entregue(i) - usadas.get(n).copied().unwrap_or_default()).clamp(0, falta - q);
            q += reservada[n];
        }
    }
    let aviso = if q < falta {
        format!(
            "A encomenda continuará aberta. Falta entregar {} de “{}”.",
            numeros::escrever_quantidade(falta - q),
            descricao
        )
    } else {
        String::new()
    };
    Ok((pergunta, aviso, q, reservada))
}

/// A ficha abre uma origem por vez. Procura a outra só quando a quantidade
/// da mesma peça não basta para os dois pedidos do mesmo cliente.
fn outros_pedidos(
    conn: &Connection,
    e: &VendaEntrada,
    itens: &[ItemCalculado],
    os: &EntregaOs,
    enc: &[i64],
) -> Resultado<Vec<serde_json::Value>> {
    if e.os_id.is_empty() == e.encomenda_id.is_empty() {
        return Ok(Vec::new());
    }
    let pela_os = !e.os_id.is_empty();
    let mut soma = std::collections::BTreeMap::<&str, (i64, i64)>::new();
    for (n, i) in itens.iter().enumerate().filter(|(_, i)| !i.servico) {
        let disponivel = quantidade_entregue(i);
        let usadas = if pela_os { os.por_item[n].min(disponivel) } else { enc.get(n).copied().unwrap_or_default() };
        let entrada = soma.entry(&i.produto_id).or_default();
        entrada.0 += usadas;
        entrada.1 += disponivel - usadas;
    }
    let sql = if pela_os {
        "SELECT id,numero,falta FROM encomenda_saldo WHERE produto_id=?1 AND venda_id IS NULL
        AND situacao IN ('aberta','pedida','chegou') AND COALESCE(cliente_id,'')=?2
        AND (?2<>'' OR normalizar(cliente_nome)=normalizar(?3)) ORDER BY numero,id"
    } else {
        "SELECT o.id,o.numero,SUM(i.falta) FROM ordem_item_saldo i JOIN ordem_servico o ON o.id=i.ordem_id
        WHERE i.produto_id=?1 AND o.situacao IN ('orcamento','aprovada','pronta')
        AND COALESCE(o.cliente_id,'')=?2 AND (?2<>'' OR normalizar(o.cliente_nome)=normalizar(?3))
        GROUP BY o.id ORDER BY o.numero,o.id"
    };
    let mut consulta = conn.prepare(sql)?;
    let mut outros = Vec::new();
    for (p, (usadas, livres)) in soma {
        if usadas == 0 {
            continue;
        }
        let mut linhas = consulta.query(params![p, e.cliente_id, e.cliente_nome])?;
        while let Some(l) = linhas.next()? {
            let id: String = l.get(0)?;
            if l.get::<_, i64>(2)? > livres && !outros.iter().any(|v: &serde_json::Value| v["id"] == id) {
                outros.push(
                    serde_json::json!({"tipo":if pela_os{"encomenda"}else{"os"},"id":id,"numero":l.get::<_,i64>(1)?}),
                );
            }
        }
    }
    Ok(outros)
}

/// Calcula o carrinho. Não grava nada.
pub fn calcular(conn: &Connection, e: &VendaEntrada) -> Resultado<Calculo> {
    calcular_com_desconto(conn, e, Desconto::Conferir)
}

#[derive(Clone, Copy, PartialEq)]
enum Desconto {
    // Quem consulta o cálculo diretamente vê qual item excede o limite.
    Conferir,
    Operador,
    // Avisa enquanto digita. A gravação confere a autorização na transação.
    Previa,
    PreviaOuAutorizado,
}

fn calcular_com_desconto(conn: &Connection, e: &VendaEntrada, regra: Desconto) -> Resultado<Calculo> {
    let mut exige_gerente = false;
    if e.itens.len() > MAX_ITENS {
        return Err(Erro::validacao(format!("Use no máximo {MAX_ITENS} itens por venda.")));
    }
    // R13 (DP-42): cada peça do carrinho pela raiz (a peça juntada vende como a que ficou: preço, estoque e o item
    // gravado são da raiz).
    let pela_raiz: VendaEntrada;
    let e = if e.itens.iter().any(|it| !it.produto_id.is_empty()) {
        let mut copia = e.clone();
        for it in &mut copia.itens {
            if !it.produto_id.is_empty() {
                it.produto_id = estoque::raiz(conn, &it.produto_id)?;
            }
        }
        pela_raiz = copia;
        &pela_raiz
    } else {
        e
    };
    let tabela = if (1..=5).contains(&e.tabela) { e.tabela } else { 1 };
    let orcamento = liquidos_do_orcamento(conn, &e.orcamento_id, "")?;
    let mut ordem = liquidos_do_orcamento(conn, "", &e.os_id)?;
    // Decisão 7 (25/11/2026): a garantia do orçamento vale para o mesmo cliente e até a quantidade orçada. O mesmo
    // cliente: o mesmo cadastro; sem cadastro dos dois lados, o mesmo nome digitado (B5 da revisão R6). A cota conta
    // as linhas que só passam do desconto máximo por causa da garantia (A2 da R6), seja qual for o preço digitado.
    let cliente_orcamento = orcamento.mesmo_cliente(e);
    let cliente = if !e.cliente_id.is_empty() {
        conn.query_row("SELECT nome FROM pessoa WHERE id = ?1", [&e.cliente_id], |l| l.get(0))
            .optional()?
            .unwrap_or_default()
    } else {
        texto::limpar(&e.cliente_nome)
    };
    let cliente_ordem = !e.os_id.is_empty()
        && crate::oficina::mesmo_cliente(&ordem.cliente_id, &ordem.cliente, &e.cliente_id, &cliente);
    // A linha que passa do máximo e que a garantia cobre: conta na cota (decidido depois de todas as linhas).
    let mut depende_da_garantia: Vec<bool> = Vec::new();
    let mut itens = Vec::new();
    // Quanto de cada peça já está no carrinho (a mesma peça pode aparecer 2 vezes).
    let mut usado: Vec<(String, i64)> = Vec::new();
    for it in &e.itens {
        let avulso = it.produto_id.is_empty();
        let mut p = if avulso {
            // Serviço: sem estoque nem custo; o preço é o digitado.
            Peca {
                codigo: String::new(),
                nome: texto::limpar(&it.descricao).chars().take(120).collect(),
                marca: String::new(),
                unidade: "SV".into(),
                custo: 0,
                local: String::new(),
                desconto_maximo: None,
                comissao: None,
                preco: None,
                estoque: i64::MAX / 4,
                servico: true,
                preco_aberto: true,
                fracionada: true,
            }
        } else if let Some(p) = peca(conn, &it.produto_id, tabela)? {
            p
        } else {
            // 016 T094 (R2): uma peça que não está no banco não para a conta do carrinho inteiro.
            itens.push(item_sem_peca(conn, it)?);
            // Uma posição por linha, para a cota do orçamento logo abaixo continuar casada com os itens.
            depende_da_garantia.push(false);
            continue;
        };
        let servico = p.servico;
        p.desconto_maximo = if regra == Desconto::PreviaOuAutorizado {
            None
        } else if avulso && !e.os_id.is_empty() {
            Some(0)
        } else {
            Some(config::desconto_do_item(conn, &it.produto_id, servico, p.desconto_maximo)?)
        };
        let mut erro = String::new();
        if avulso && p.nome.is_empty() {
            erro = "Diga qual foi o serviço.".into();
        }
        let quantidade = match numeros::ler_quantidade(&it.quantidade) {
            Ok(Some(q)) if q > QUANTIDADE_MAXIMA => {
                erro = "Quantidade grande demais.".into();
                0
            }
            Ok(Some(q)) if q > 0 => q,
            Ok(_) => {
                erro = "Quantidade precisa ser maior que zero.".into();
                0
            }
            Err(m) => {
                erro = m;
                0
            }
        };
        if erro.is_empty() {
            erro = unidades::recusa_quebrada(&p.unidade, p.fracionada, quantidade).unwrap_or_default();
        }
        let preco_tabela = if p.preco_aberto { 0 } else { p.preco.unwrap_or(0) };
        let preco = match numeros::ler_dinheiro(&it.preco) {
            Ok(Some(v)) if v > PRECO_MAXIMO => {
                erro = "Preço grande demais.".into();
                0
            }
            Ok(Some(v)) if v > 0 => v,
            Ok(Some(_)) => {
                erro = "O preço precisa ser maior que zero.".into();
                preco_tabela
            }
            Ok(None) => preco_tabela,
            Err(m) => {
                erro = m;
                preco_tabela
            }
        };
        if preco <= 0 && erro.is_empty() {
            erro = if servico {
                "Digite o valor do serviço.".into()
            } else if p.preco_aberto {
                "Digite o preço desta peça.".into()
            } else {
                "Esta peça não tem preço. Digite o preço.".into()
            };
        }
        let bruto = multiplicar(quantidade, preco);
        // Item que sozinho passa do total de uma venda: fica com erro e não conta.
        let (quantidade, preco, bruto) = if bruto > TOTAL_MAXIMO {
            if erro.is_empty() {
                erro = "O valor deste item ficou grande demais. Confira a quantidade e o preço.".into();
            }
            (0, 0, 0)
        } else {
            (quantidade, preco, bruto)
        };
        let chave = if avulso { format!("avulso:{}", p.nome) } else { it.produto_id.clone() };
        let identificada = ordem.linhas.get(&it.linha_os).filter(|(k, _)| k == &chave).map(|(_, l)| l);
        if !it.linha_os.is_empty() && identificada.is_none() && !e.os_id.is_empty() {
            return Err(Erro::campo(
                "saldo",
                "O item da ordem mudou ou já foi entregue. Reabra a ordem para conferir o saldo.",
            ));
        }
        let mut desconto_rateado = false;
        let desconto = match ler_desconto(&it.desconto, bruto) {
            Ok(d)
                if d > 0
                    && cliente_ordem
                    && !it.desconto.trim().ends_with('%')
                    && ordem.precos_da_ordem.contains_key(&chave) =>
            {
                let linha = identificada
                    .or_else(|| {
                        ordem.precos_da_ordem[&chave]
                            .iter()
                            .filter(|l| l.preco == preco && l.desconto_linha == d && quantidade <= l.quantidade)
                            .min_by_key(|l| l.quantidade)
                    })
                    .filter(|l| l.preco == preco && l.desconto_linha == d && quantidade < l.quantidade);
                if let Some(l) = linha {
                    desconto_rateado = true;
                    (i128::from(d) * i128::from(quantidade) / i128::from(l.quantidade)) as i64
                } else if d > bruto {
                    erro = "O desconto é maior que o valor do item.".into();
                    0
                } else {
                    d
                }
            }
            Ok(d) if d > bruto => {
                erro = "O desconto é maior que o valor do item.".into();
                0
            }
            Ok(d) => d,
            Err(m) => {
                erro = m;
                0
            }
        };
        // Desconto máximo da peça: conta também o preço digitado abaixo da tabela. R18: na venda de um orçamento,
        // vender pelo valor líquido dele não esbarra no máximo (veja `NoOrcamento`).
        let cheio = if preco_tabela > 0 { multiplicar(quantidade, preco_tabela) } else { bruto };
        // Um item da ordem conserva seu acordo. O orçamento pode cobrir os demais,
        // sem duplicar a quantidade garantida quando as duas origens têm a mesma peça.
        let (origem, mesmo_cliente) =
            if ordem.pecas.contains_key(&chave) { (&ordem, cliente_ordem) } else { (&orcamento, cliente_orcamento) };
        let candidato = if avulso && !ordem.pecas.contains_key(&chave) {
            orcamento
                .por_posicao
                .get(&itens.len())
                .filter(|(nome, linha)| {
                    nome == &chave
                        && linha.preco == preco
                        && linha.quantidade == quantidade
                        && desconto <= linha.desconto_linha
                })
                .map(|(_, linha)| *linha)
        } else {
            identificada.or_else(|| origem.pecas.get(&chave)).copied()
        };
        let mut no_orcamento = candidato.filter(|_| mesmo_cliente);
        // Linhas de mesmo valor unitário podem receber centavos diferentes.
        // Só a posição original conserva essa parcela, sem multiplicar a cota.
        if let (Some(o), Some((peca, linha))) = (&mut no_orcamento, origem.por_posicao.get(&itens.len())) {
            if peca == &chave
                && linha.quantidade == quantidade
                && linha.item == bruto - desconto
                && o.cobre_o_item(linha.item, quantidade)
                && linha.cobre_o_item(o.item, o.quantidade)
            {
                *o = NoOrcamento { orcada: o.orcada, ..*linha };
            }
        }
        let mut depende = false;
        if let Some(max) = p.desconto_maximo {
            let dado = cheio - (bruto - desconto);
            let excede = cheio > 0 && dado > 0 && dado as i128 * 10_000 > cheio as i128 * max as i128;
            let cobre = |o: &NoOrcamento| o.cobre_o_item(bruto - desconto, quantidade);
            if excede && erro.is_empty() {
                if no_orcamento.as_ref().is_some_and(cobre) {
                    depende = true;
                } else if regra == Desconto::Previa {
                    exige_gerente = true;
                } else if regra == Desconto::Operador {
                    return Err(Erro::campo(
                        "gerente",
                        format!(
                            "O desconto de {} passa de {}%. Peça a senha de um gerente.",
                            p.nome,
                            numeros::escrever_percentual(max)
                        ),
                    ));
                } else if candidato.as_ref().is_some_and(cobre) {
                    // Decisão 7: o orçamento é de outro cliente (ou sem cliente): a garantia não vale aqui.
                    erro = format!(
                        "O preço do orçamento vale só para {}. Use o preço de hoje (R$ {}); o desconto máximo desta \
                         peça é {}%.",
                        if origem.cliente.is_empty() {
                            "a venda sem cliente (o orçamento não tem cliente)".to_string()
                        } else {
                            origem.cliente.clone()
                        },
                        numeros::escrever_dinheiro(preco_tabela),
                        numeros::escrever_percentual(max)
                    );
                } else {
                    erro = format!("Desconto acima do máximo desta peça ({}%).", numeros::escrever_percentual(max));
                }
            }
        }
        depende_da_garantia.push(depende);
        let total = bruto - desconto;
        let ja = if servico { 0 } else { usado.iter().find(|u| u.0 == it.produto_id).map(|u| u.1).unwrap_or(0) };
        let pedido = ja + quantidade;
        if !servico {
            match usado.iter_mut().find(|u| u.0 == it.produto_id) {
                Some(u) => u.1 = pedido,
                None => usado.push((it.produto_id.clone(), pedido)),
            }
        }
        let falta = if !servico && pedido > p.estoque { quantidade.min(pedido - p.estoque.max(0)) } else { 0 };
        // 016 T094: a peça apagada não sai do estoque nem entra na venda (o erro trava o concluir).
        let apagada = !avulso && crate::produtos::apagada(conn, &it.produto_id)?;
        if apagada {
            erro = PECA_APAGADA.into();
        }
        itens.push(ItemCalculado {
            produto_id: it.produto_id.clone(),
            codigo: p.codigo,
            descricao: p.nome,
            marca: p.marca,
            unidade: p.unidade,
            quantidade: numeros::escrever_quantidade(quantidade),
            preco: numeros::escrever_dinheiro(preco),
            preco_tabela: numeros::escrever_dinheiro(preco_tabela),
            desconto: if desconto > 0 { numeros::escrever_dinheiro(desconto) } else { String::new() },
            desconto_rateado,
            total: numeros::escrever_dinheiro(total),
            estoque: if servico { String::new() } else { numeros::escrever_quantidade(p.estoque) },
            falta_estoque: !servico && pedido > p.estoque,
            falta: numeros::escrever_quantidade(falta),
            encomendar: !servico && it.encomendar && falta > 0,
            local: p.local,
            servico,
            fracionada: p.fracionada,
            erro,
            apagada,
            v_quantidade: quantidade,
            v_preco: preco,
            v_desconto: desconto,
            v_total: total,
            v_custo: p.custo,
            v_comissao: p.comissao,
            v_falta: falta,
            v_desconto_maximo: p.desconto_maximo,
            v_cheio: cheio,
            v_orcamento: no_orcamento,
        });
    }
    if e.pagamentos.len() > PAGAMENTOS_MAXIMOS {
        return Err(Erro::validacao(format!("Use no máximo {PAGAMENTOS_MAXIMOS} formas de pagamento.")));
    }
    // As somas são feitas num número maior (i128) e conferidas antes de
    // voltar: nenhuma conta "dá a volta" nem vira pânico.
    let grande = || Erro::validacao("O total da venda ficou grande demais. Confira as quantidades e os preços.");
    let subtotal = numeros::somar(itens.iter().map(|i| multiplicar(i.v_quantidade, i.v_preco))).ok_or_else(grande)?;
    let desconto_itens = numeros::somar(itens.iter().map(|i| i.v_desconto)).ok_or_else(grande)?;
    let depois_itens = subtotal - desconto_itens;
    let mut entrega_os = conferir_entrega_os(conn, e, &itens, &[])?;
    let (escolha_entrega, mut aviso_entrega, mut entrega_encomenda, reservada) =
        conferir_encomenda(conn, e, &itens, &[])?;
    let outros_pedidos = outros_pedidos(conn, e, &itens, &entrega_os, &reservada)?;
    let mut escolher_pedido = !outros_pedidos.is_empty();
    if entrega_encomenda > 0 && !e.os_id.is_empty() {
        let (_, aviso, livres, _) = conferir_encomenda(conn, e, &itens, &entrega_os.por_item)?;
        escolher_pedido = livres < entrega_encomenda;
        if escolher_pedido && e.pedido_primeiro == "encomenda" {
            entrega_os = conferir_entrega_os(conn, e, &itens, &reservada)?;
        } else {
            entrega_encomenda = livres;
            aviso_entrega = aviso;
        }
    }
    let (desconto, erro_desconto) = match ler_desconto(&e.desconto, depois_itens) {
        Ok(d) if entrega_os.combinado > 0 && d == entrega_os.combinado && entrega_os.desconto <= depois_itens => {
            (entrega_os.desconto, String::new())
        }
        Ok(d) if d > depois_itens => (0, "O desconto é maior que o total.".to_string()),
        Ok(d) => (d, String::new()),
        Err(m) => (0, m),
    };
    // Decisão 7 (A2 da revisão R6): a cota da quantidade orçada. Contam as linhas que só passam do desconto máximo
    // pela garantia do orçamento (pelo desconto do item ou pela parte do desconto da venda), na ordem do carrinho; a
    // linha que estoura a cota perde a garantia e diz o que fazer.
    let partes = ratear_desconto(desconto, &itens.iter().map(|i| i.v_total).collect::<Vec<_>>());
    let mut na_cota: Vec<(String, i64)> = Vec::new();
    for (i, item) in itens.iter_mut().enumerate() {
        let Some(o) = item.v_orcamento else { continue };
        // Cada serviço digitado já corresponde a uma única posição. O valor
        // líquido com a parte do desconto ainda é conferido em passa_do_maximo.
        let avulso_orcado = item.produto_id.is_empty() && o.liquido_orcado.is_some();
        if avulso_orcado && desconto <= o.fica_den - o.fica_num {
            continue;
        }
        let pela_venda = erro_desconto.is_empty()
            && excede_com_a_venda(item, partes[i])
            && o.cobre_com_a_venda(item.v_total, item.v_quantidade, partes[i], desconto, depois_itens);
        if !item.erro.is_empty() || !(depende_da_garantia[i] || pela_venda) {
            continue;
        }
        let chave =
            if item.produto_id.is_empty() { format!("avulso:{}", item.descricao) } else { item.produto_id.clone() };
        let ja = match na_cota.iter_mut().find(|c| c.0 == chave) {
            Some(c) => {
                c.1 += item.v_quantidade;
                c.1
            }
            None => {
                na_cota.push((chave.clone(), item.v_quantidade));
                item.v_quantidade
            }
        };
        let da_ordem = ordem.pecas.contains_key(&chave);
        if avulso_orcado
            || ja > ordem.pecas.get(&chave).unwrap_or(&o).orcada
            || (da_ordem
                && (entrega_os.por_item[i] < item.v_quantidade
                    || !ordem.reservar_da_ordem(&chave, item, desconto, depois_itens)))
        {
            item.v_orcamento = None;
            // A própria linha pode estar dentro do limite e só ultrapassá-lo no desconto geral.
            // Nesse caso o caixa também precisa saber que passou do valor combinado no orçamento.
            if depende_da_garantia[i] || (avulso_orcado && pela_venda && regra == Desconto::Operador) {
                if regra == Desconto::Previa {
                    exige_gerente = true;
                    continue;
                }
                if regra == Desconto::Operador {
                    return Err(Erro::campo(
                        "gerente",
                        if avulso_orcado {
                            "O desconto passa do combinado no orçamento. Peça a senha de um gerente para mantê-lo."
                        } else if da_ordem {
                            "Confira o preço e a quantidade combinados na ordem ou peça a senha de um gerente."
                        } else {
                            "A quantidade passa da orçada. Peça a senha de um gerente para manter o desconto."
                        },
                    ));
                }
                item.erro = format!(
                    "O orçamento tem {} {} pelo preço dele. Deixe essa quantidade nesta linha e ponha o resto em \
                     outra, pelo preço de hoje (R$ {}; desconto máximo {}%).",
                    item.quantidade_de(o.orcada),
                    item.unidade,
                    item.preco_tabela,
                    numeros::escrever_percentual(item.v_desconto_maximo.unwrap_or(0))
                );
            }
        }
    }
    // R4 (D-AUD-4, decisão do proprietário de 25/11/2026): o desconto da venda inteira respeita o desconto máximo de
    // cada peça. A parte de cada item é proporcional ao total dele (como na comissão, no DRE e na devolução); somada
    // ao desconto do item e ao preço abaixo da tabela, não passa do máximo.
    let erro_desconto = match itens.iter().zip(partes).find_map(|(i, parte)| {
        (erro_desconto.is_empty() && passa_do_maximo(i, parte, desconto, depois_itens)).then_some(i)
    }) {
        Some(_) if regra == Desconto::Previa => {
            exige_gerente = true;
            String::new()
        }
        Some(i) if regra == Desconto::Operador => {
            return Err(Erro::campo(
                "gerente",
                format!("O desconto da venda passa do máximo de {}. Peça a senha de um gerente.", i.descricao),
            ))
        }
        Some(i) => format!(
            "O desconto da venda passa do máximo de {} ({}%). Diminua o desconto.",
            i.descricao,
            numeros::escrever_percentual(i.v_desconto_maximo.unwrap_or(0))
        ),
        None => erro_desconto,
    };
    let total = depois_itens - desconto;
    let pago = numeros::somar(e.pagamentos.iter().map(valor_para_conta))
        .ok_or_else(|| Erro::validacao("Os pagamentos somam mais do que uma venda pode ter."))?;
    let troco = (pago - total).max(0);
    let quantidade_itens = numeros::soma(itens.iter().filter(|i| !i.servico).map(|i| i.v_quantidade))?;
    let em_cheque = numeros::soma(e.pagamentos.iter().filter(|p| p.forma == "cheque").map(valor_para_conta))?;
    let v_desconto = numeros::soma([desconto, desconto_itens])?;
    let encomendas = itens.iter().filter(|i| i.encomendar).count() as i64;
    let erro_encomenda = if encomendas > 0 && e.cliente_id.is_empty() {
        "Para encomendar, escolha o cliente (cadastrado), para avisar quando a peça chegar.".to_string()
    } else {
        String::new()
    };
    entrega_os.desconto = entrega_os.desconto.min(desconto);
    if entrega_os.parcial {
        if !aviso_entrega.is_empty() {
            aviso_entrega.push(' ');
        }
        aviso_entrega.push_str("A ordem continuará aberta com os itens que faltarem.");
    }
    let confirmar_entrega = itens
        .iter()
        .enumerate()
        .filter(|(n, i)| {
            i.v_falta > 0
                && !i.encomendar
                && (entrega_os.por_item.get(*n).copied().unwrap_or_default() > 0
                    || (entrega_encomenda > 0 && reservada.get(*n).copied().unwrap_or_default() > 0))
        })
        .map(|(_, i)| format!("{} · {} {}. Faltam {} no estoque.", i.descricao, i.quantidade, i.unidade, i.falta))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Calculo {
        exige_gerente,
        tabela_aplicada: tabela,
        confirmar_entrega,
        entrega_os,
        escolha_entrega,
        escolher_pedido,
        outros_pedidos,
        aviso_entrega,
        entrega_encomenda,
        encomendas,
        erro_encomenda,
        itens,
        quantidade_itens: numeros::escrever_quantidade(quantidade_itens),
        subtotal: numeros::escrever_dinheiro(subtotal),
        desconto_itens: numeros::escrever_dinheiro(desconto_itens),
        desconto: numeros::escrever_dinheiro(desconto),
        total: numeros::escrever_dinheiro(total),
        pago: numeros::escrever_dinheiro(pago),
        falta: numeros::escrever_dinheiro((total - pago).max(0)),
        troco: numeros::escrever_dinheiro(troco),
        erro_desconto,
        cliente,
        crediario: calcular_crediario(conn, e)?,
        cheques: calcular_cheques(conn, em_cheque, &e.cheques)?,
        v_subtotal: subtotal,
        v_desconto,
        v_total: total,
        v_pago: pago,
        v_troco: troco,
    })
}

fn proximo_numero(conn: &Connection, dispositivo: &str, tipo: &str) -> Resultado<i64> {
    let n: i64 = conn.query_row(
        "SELECT COALESCE(MAX(numero), 0) + 1 FROM venda WHERE dispositivo = ?1 AND tipo = ?2",
        params![dispositivo, tipo],
        |l| l.get(0),
    )?;
    Ok(n)
}

fn conferir_previa(e: &VendaEntrada, c: &Calculo) -> Resultado<()> {
    if e.total_conferido.as_ref().is_some_and(|t| *t != c.total)
        || e.desconto_conferido.as_ref().is_some_and(|t| *t != c.desconto)
        || e.itens_conferidos.as_ref().is_some_and(|antes| {
            antes.len() != c.itens.len()
                || antes.iter().zip(&c.itens).any(|(a, b)| {
                    a.produto_id != b.produto_id
                        || a.quantidade != b.quantidade
                        || a.preco != b.preco
                        || a.desconto != b.desconto
                        || a.total != b.total
                })
        })
    {
        return Err(Erro::campo("totalConferido", "O preço ou o desconto mudou. Confira os itens e o pagamento."));
    }
    Ok(())
}

fn conferir_itens(c: &Calculo) -> Resultado<()> {
    if c.itens.is_empty() {
        return Err(Erro::validacao("Passe ou busque pelo menos uma peça."));
    }
    if let Some((i, it)) = c.itens.iter().enumerate().find(|(_, it)| !it.erro.is_empty()) {
        return Err(Erro::campo(&format!("itens.{i}"), format!("{}: {}", it.descricao, it.erro)));
    }
    if !c.erro_desconto.is_empty() {
        return Err(Erro::campo("desconto", c.erro_desconto.clone()));
    }
    Ok(())
}

/// Grava a venda (e o que foi pago) e tira as peças do estoque.
pub fn concluir(conn: &Connection, dispositivo: &str, usuario_id: &str, e: &VendaEntrada) -> Resultado<String> {
    concluir_com_desconto(conn, dispositivo, usuario_id, e, Desconto::Conferir)
}

fn concluir_com_desconto(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    e: &VendaEntrada,
    regra: Desconto,
) -> Resultado<String> {
    // 016 T076: com o caixa da loja toda, fora da gaveta, a venda entra no caixa aberto da gaveta (D-T076-P2: sem a
    // abertura dele aqui, não vende) e leva o nome do computador de quem vendeu (D-T076-P4).
    let sessao = caixa::exigir_sessao_para_receber(conn, dispositivo, "Abra o caixa antes de vender.")?;
    let caixa_nome = caixa::nome_de_quem_vende(conn, dispositivo, &sessao)?;
    let c = calcular_com_desconto(conn, e, regra)?;
    conferir_itens(&c)?;
    conferir_previa(e, &c)?;
    if !c.confirmar_entrega.is_empty() && c.confirmar_entrega != e.entrega_confirmada {
        return Err(Erro::campo("entregaConfirmada", "Confira a quantidade entregue. O estoque indica falta."));
    }
    if c.escolher_pedido
        && (!matches!(e.pedido_primeiro.as_str(), "os" | "encomenda")
            || (e.pedido_primeiro == "os" && e.os_id.is_empty())
            || (e.pedido_primeiro == "encomenda" && e.encomenda_id.is_empty()))
    {
        return Err(Erro::campo("pedidoPrimeiro", "Escolha qual pedido recebe a peça."));
    }
    if !c.escolha_entrega.is_empty() && e.linha_encomenda.is_none() {
        return Err(Erro::campo(
            "linhaEncomenda",
            "Escolha o item do carrinho para esta encomenda ou toque em “Vender sem entregar”.",
        ));
    }
    // Pagamentos
    let mut pagamentos: Vec<(String, i64, Option<String>)> = Vec::new();
    for (i, p) in e.pagamentos.iter().enumerate() {
        let valor =
            numeros::ler_dinheiro(&p.valor).map_err(|m| Erro::campo(&format!("pagamentos.{i}"), m))?.unwrap_or(0);
        if valor == 0 {
            continue;
        }
        if valor < 0 {
            return Err(Erro::campo(&format!("pagamentos.{i}"), "O valor não pode ser negativo."));
        }
        match FORMAS.iter().find(|f| f.0 == p.forma) {
            None => return Err(Erro::Interno(format!("forma de pagamento desconhecida: {}", p.forma))),
            Some((_, nome, false)) => return Err(Erro::validacao(format!("{nome} chega na próxima etapa."))),
            _ => {}
        }
        let vale = if p.forma == "vale" {
            if p.vale_id.is_empty() {
                return Err(Erro::campo(&format!("pagamentos.{i}"), "Escolha qual vale-troca o cliente está usando."));
            }
            let usado =
                numeros::soma(pagamentos.iter().filter(|x| x.2.as_deref() == Some(p.vale_id.as_str())).map(|x| x.1))?;
            if let Some(aviso) = crate::devolucoes::vale_desfeito_em_outro(conn, &p.vale_id)? {
                return Err(Erro::campo(&format!("pagamentos.{i}"), aviso));
            }
            let saldo = crate::devolucoes::saldo_vale(conn, &p.vale_id)?;
            if numeros::soma([usado, valor])? > saldo {
                return Err(Erro::campo(
                    &format!("pagamentos.{i}"),
                    format!("Este vale-troca só tem R$ {}.", numeros::escrever_dinheiro((saldo - usado).max(0))),
                ));
            }
            Some(p.vale_id.clone())
        } else {
            None
        };
        pagamentos.push((p.forma.clone(), valor, vale));
    }
    if c.v_total > 0 && pagamentos.is_empty() {
        return Err(Erro::campo("pagamentos", "Informe como o cliente pagou."));
    }
    if c.v_pago < c.v_total {
        return Err(Erro::campo(
            "pagamentos",
            format!("Faltam {} para fechar a venda.", numeros::escrever_dinheiro(c.v_total - c.v_pago)),
        ));
    }
    let dinheiro = numeros::soma(pagamentos.iter().filter(|p| p.0 == "dinheiro").map(|p| p.1))?;
    if c.v_troco > dinheiro {
        return Err(Erro::campo("pagamentos", "Pagamento a mais só em dinheiro (para dar troco)."));
    }
    if !c.crediario.erro.is_empty() {
        let campo = if c.crediario.campo.is_empty() { "pagamentos" } else { &c.crediario.campo };
        return Err(Erro::campo(campo, c.crediario.erro.clone()));
    }
    crediario::conferir_vencimentos(e.vencimentos_conferidos.as_deref(), &c.crediario.parcelas)?;
    if c.crediario.acima_do_limite && regra != Desconto::PreviaOuAutorizado {
        return Err(Erro::campo("gerente", "A venda passa do limite de crédito. Peça a senha de um gerente."));
    }
    if !c.cheques.erro.is_empty() {
        let campo = if c.cheques.campo.is_empty() { "pagamentos" } else { &c.cheques.campo };
        return Err(Erro::campo(campo, c.cheques.erro.clone()));
    }
    if !c.erro_encomenda.is_empty() {
        return Err(Erro::campo("cliente", c.erro_encomenda.clone()));
    }
    let cliente_id = if e.cliente_id.is_empty() { None } else { Some(e.cliente_id.clone()) };
    conferir_cliente(conn, &cliente_id)?;
    let cliente_documento = match &cliente_id {
        Some(id) => conn
            .query_row("SELECT documento FROM pessoa WHERE id = ?1", [id], |l| l.get::<_, String>(0))
            .optional()?
            .unwrap_or_default(),
        None => String::new(),
    };
    let id = tempo::novo_id();
    let numero = proximo_numero(conn, dispositivo, "venda")?;
    let agora = tempo::agora();
    conn.execute(
        "INSERT INTO venda (id, tipo, numero, dispositivo, caixa_nome, situacao, sessao_id, cliente_id, cliente_nome,
                            cliente_documento, vendedor_id, tabela, subtotal, desconto, total, troco, observacoes,
                            orcamento_id, criado_em,encomenda_id,encomenda_quantidade,ordem_id,ordem_entrega,ordem_desconto)
         VALUES (?1, 'venda', ?2, ?3, ?4, 'concluida', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,?18,?19,?20,?21,?22)",
        params![
            id,
            numero,
            dispositivo,
            caixa_nome,
            sessao.id,
            cliente_id,
            c.cliente,
            cliente_documento,
            usuario_id,
            c.tabela_aplicada,
            c.v_subtotal,
            c.v_desconto,
            c.v_total,
            c.v_troco,
            e.observacoes.trim(),
            if e.orcamento_id.is_empty() { None } else { Some(e.orcamento_id.clone()) },
            agora,
            (c.entrega_encomenda>0).then_some(&e.encomenda_id),c.entrega_encomenda,
            (!c.entrega_os.linhas.is_empty()).then_some(&e.os_id),
            if c.entrega_os.linhas.is_empty(){None}else{Some(serde_json::to_string(&c.entrega_os.linhas)?)},
            c.entrega_os.desconto
        ],
    )?;
    let motivo = format!("Venda {numero} · {caixa_nome}");
    // DIN-16. Só as vendas antigas sem taxa gravada acompanham o cadastro.
    let padrao =
        conn.query_row("SELECT COALESCE(comissao, 0) FROM usuario WHERE id = ?1", [usuario_id], |l| l.get(0))?;
    let ids_itens = gravar_itens(conn, &id, &c, Some(padrao))?;
    for it in c.itens.iter().filter(|i| !i.servico) {
        estoque::lancar(conn, dispositivo, Some(usuario_id), &it.produto_id, -it.v_quantidade, "venda", &motivo)?;
    }
    for (forma, valor, vale) in &pagamentos {
        conn.execute(
            "INSERT INTO venda_pagamento (id, venda_id, forma, valor, vale_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![tempo::novo_id(), id, forma, valor, vale],
        )?;
    }
    if c.crediario.v_valor > 0 {
        // Use as parcelas conferidas, mesmo se virar o dia durante a gravação.
        crediario::gravar_parcelas(
            conn,
            dispositivo,
            usuario_id,
            &e.cliente_id,
            Some(&id),
            &format!("Venda {numero} · {caixa_nome}"),
            &c.crediario.parcelas,
            None,
        )?;
    }
    if c.cheques.v_valor > 0 {
        let cliente = if e.cliente_id.is_empty() { None } else { Some(e.cliente_id.as_str()) };
        cheques::criar(conn, dispositivo, usuario_id, cliente, Some(&id), None, c.cheques.v_valor, &e.cheques)?;
    }
    if !e.orcamento_id.is_empty() {
        let n = conn.execute(
            "UPDATE venda SET situacao = 'vendido' WHERE id = ?1 AND tipo = 'orcamento' AND situacao = 'aberto'",
            [&e.orcamento_id],
        )?;
        // Já vendido (aqui ou em outro caixa) ou cancelado: a venda não entra.
        if n != 1 {
            return Err(Erro::validacao(
                "Este orçamento já foi vendido ou não está mais aberto. Abra o orçamento de novo.",
            ));
        }
    }
    let pedir: Vec<_> = c
        .itens
        .iter()
        .zip(ids_itens)
        .enumerate()
        .filter(|(_, (i, _))| i.encomendar)
        .map(|(n, (i, item_id))| {
            let d = if i.marca.is_empty() { i.descricao.clone() } else { format!("{} · {}", i.descricao, i.marca) };
            (
                i.produto_id.clone(),
                d,
                i.v_falta,
                item_id,
                c.entrega_os.sob_encomenda.get(n).copied().unwrap_or_default(),
            )
        })
        .collect();
    encomendas::criar_da_venda(conn, dispositivo, usuario_id, &id, &e.cliente_id, &pedir)?;
    if c.entrega_encomenda > 0 {
        encomendas::entregue_na_venda(conn, dispositivo, usuario_id, &e.encomenda_id, &id)?;
    }
    if !e.os_id.is_empty() {
        crate::oficina::entregue_na_venda(conn, dispositivo, usuario_id, &e.os_id, &id)?;
    }
    Ok(id)
}

fn gravar_itens(conn: &Connection, venda_id: &str, c: &Calculo, padrao: Option<i64>) -> Resultado<Vec<String>> {
    let mut ids = Vec::with_capacity(c.itens.len());
    for (ordem, it) in c.itens.iter().enumerate() {
        let item_id = tempo::novo_id();
        conn.execute(
            "INSERT INTO venda_item (id, venda_id, ordem, produto_id, codigo, descricao, unidade, quantidade, preco,
                                     desconto, total, custo, comissao)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                item_id,
                venda_id,
                ordem as i64,
                if it.produto_id.is_empty() { None } else { Some(&it.produto_id) },
                it.codigo,
                it.descricao,
                it.unidade,
                it.v_quantidade,
                it.v_preco,
                it.v_desconto,
                it.v_total,
                it.v_custo,
                it.v_comissao.or(padrao)
            ],
        )?;
        ids.push(item_id);
    }
    Ok(ids)
}

/// Grava um orçamento (não mexe no estoque).
/// O cliente escolhido ainda existe? (Pode ter sido apagado em outro caixa.)
fn conferir_cliente(conn: &Connection, cliente_id: &Option<String>) -> Resultado<()> {
    if let Some(id) = cliente_id {
        let existe: bool =
            conn.query_row("SELECT 1 FROM pessoa WHERE id = ?1", [id], |_| Ok(true)).optional()?.unwrap_or(false);
        if !existe {
            return Err(Erro::campo("cliente", "Esse cliente não existe mais. Escolha o cliente de novo."));
        }
    }
    Ok(())
}

pub fn salvar_orcamento(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    caixa_nome: &str,
    e: &VendaEntrada,
) -> Resultado<String> {
    orcar_com_desconto(conn, dispositivo, usuario_id, caixa_nome, e, Desconto::Conferir)
}

fn orcar_com_desconto(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    caixa_nome: &str,
    e: &VendaEntrada,
    regra: Desconto,
) -> Resultado<String> {
    // A1 da revisão do R18: um orçamento novo nunca parte do valor de outro (a garantia do orçamento só vale na venda
    // que sai dele); sem isso, orçamentos encadeados baixariam o preço sem limite.
    let c = calcular_com_desconto(conn, &VendaEntrada { orcamento_id: String::new(), ..e.clone() }, regra)?;
    conferir_previa(e, &c)?;
    conferir_itens(&c).map_err(|erro| match erro {
        // B2 da revisão R2: quem não deu desconto precisa saber por que o orçamento novo esbarra no máximo.
        // B4 da revisão R3: também o desconto da venda inteira ("O desconto da venda passa do máximo …").
        // B2 da revisão R4: a explicação só quando algum preço do carrinho difere do de hoje.
        Erro::Validacao { campo, mensagem }
            if !e.orcamento_id.is_empty()
                // B1 da revisão R5: só as peças com preço de tabela (o avulso e o preço aberto têm tabela zero).
                && c.itens.iter().any(|i| !i.produto_id.is_empty() && i.v_preco_tabela_conhecido() && i.preco != i.preco_tabela)
                && (mensagem.contains("Desconto acima do máximo") || mensagem.contains("passa do máximo")) =>
        {
            Erro::Validacao {
                campo,
                mensagem: format!(
                    "{mensagem} Um orçamento novo usa o preço de hoje; o preço do orçamento antigo só vale na venda \
                     que sai dele."
                ),
            }
        }
        outro => outro,
    })?;
    let dias = if e.validade_dias <= 0 { config::validade_orcamento(conn)? } else { e.validade_dias.min(365) };
    let validade: String =
        conn.query_row("SELECT date('now', 'localtime', ?1)", [format!("+{dias} days")], |l| l.get(0))?;
    let id = tempo::novo_id();
    let numero = proximo_numero(conn, dispositivo, "orcamento")?;
    let cliente_id = if e.cliente_id.is_empty() { None } else { Some(e.cliente_id.clone()) };
    conferir_cliente(conn, &cliente_id)?;
    conn.execute(
        "INSERT INTO venda (id, tipo, numero, dispositivo, caixa_nome, situacao, cliente_id, cliente_nome, vendedor_id,
                            tabela, subtotal, desconto, total, validade, observacoes, criado_em)
         VALUES (?1, 'orcamento', ?2, ?3, ?4, 'aberto', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            id,
            numero,
            dispositivo,
            caixa_nome,
            cliente_id,
            c.cliente,
            usuario_id,
            c.tabela_aplicada,
            c.v_subtotal,
            c.v_desconto,
            c.v_total,
            validade,
            e.observacoes.trim(),
            tempo::agora()
        ],
    )?;
    gravar_itens(conn, &id, &c, None)?;
    Ok(id)
}

/// R13 (DP-42): os itens dos orçamentos ainda abertos que são da peça juntada (D) passam para a raiz (K).
pub fn passar_para_juncao(conn: &Connection, d: &str, k: &str) -> Resultado<usize> {
    Ok(conn.execute(
        "UPDATE venda_item SET produto_id = ?2 WHERE produto_id = ?1
           AND venda_id IN (SELECT id FROM venda WHERE tipo = 'orcamento' AND situacao = 'aberto')",
        params![d, k],
    )?)
}

/// Cancela uma venda (as peças voltam ao estoque) ou um orçamento.
pub fn cancelar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, motivo: &str) -> Resultado<()> {
    let (tipo, situacao, numero, caixa_nome, sessao_id): (String, String, i64, String, Option<String>) = conn
        .query_row("SELECT tipo, situacao, numero, caixa_nome, sessao_id FROM venda WHERE id = ?1", [id], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?))
        })
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Venda".into()))?;
    let motivo = texto::limpar(motivo);
    if tipo == "venda" {
        if situacao != "concluida" {
            return Err(Erro::validacao("Esta venda já foi cancelada."));
        }
        // Só a venda inteira se cancela: a que ainda chega de outro computador espera (BUG-20261225-CNVP).
        if let Some(aviso) = crate::sync::venda_que_falta(conn, id)? {
            return Err(Erro::validacao(aviso));
        }
        if motivo.is_empty() {
            return Err(Erro::campo("motivo", "Diga o motivo do cancelamento."));
        }
        crate::devolucoes::JA_CANCELADA.exigir(conn, id)?;
        if let Some(aviso) = crate::devolucoes::em_outro_computador(conn, id)? {
            return Err(Erro::validacao(aviso));
        }
        if let Some(aviso) = crate::devolucoes::desfeita_em_outro(conn, id)? {
            return Err(Erro::validacao(aviso));
        }
        if crate::devolucoes::tem_devolucao(conn, id)? {
            return Err(Erro::validacao(
                "Esta venda tem devolução. Desfaça a devolução (em Trocas e devoluções) antes de cancelar a venda.",
            ));
        }
        // 016 T076 (D-T076-P1): com o caixa da loja toda, o dinheiro da venda só volta ao cliente na gaveta.
        let dinheiro_da_venda: i64 = conn.query_row(
            "SELECT COALESCE((SELECT SUM(valor) FROM venda_pagamento WHERE venda_id = ?1 AND forma = 'dinheiro'), 0)
                    - troco FROM venda WHERE id = ?1",
            [id],
            |l| l.get(0),
        )?;
        if dinheiro_da_venda > 0 {
            caixa::exigir_gaveta_para_dinheiro(conn, dispositivo, "cancele esta venda por lá.")?;
        }
        // 0915-L (R14): os cheques e as parcelas da venda conferidos antes de mudar qualquer coisa.
        crate::sync::exigir_filhos_prontos(conn, "cheque", "venda_id", id)?;
        crate::sync::exigir_filhos_prontos(conn, "conta_receber", "venda_id", id)?;
        cheques::cancelar_de(conn, usuario_id, "venda_id", id)?;
        encomendas::cancelar_da_venda(conn, dispositivo, usuario_id, id)?;
        crediario::cancelar_da_venda(conn, usuario_id, id, &motivo)?;
        let itens: Vec<(String, i64)> = conn
            .prepare("SELECT produto_id, quantidade FROM venda_item WHERE venda_id = ?1 AND produto_id IS NOT NULL")?
            .query_map([id], |l| Ok((l.get(0)?, l.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (pid, q) in itens {
            estoque::lancar(
                conn,
                dispositivo,
                Some(usuario_id),
                &pid,
                q,
                "cancelamento",
                &format!("Cancelamento da venda {numero} · {caixa_nome} · {motivo}"),
            )?;
        }
        // D-14 e R14 (R-02): venda de um caixa já fechado ou aberto em outro computador. Aquela gaveta não muda (a
        // marca a mantém no resumo de lá, também quando a linha chega pela troca de dados); o dinheiro devolvido sai
        // da gaveta aberta deste computador (ou do Caixa geral).
        let de_fora = caixa::sessao_de_fora(conn, dispositivo, sessao_id.as_deref())?;
        conn.execute(
            "UPDATE venda SET situacao = 'cancelada', cancelado_em = ?2, cancelado_por = ?3, motivo_cancelamento = ?4,
                              cancelado_apos_fechar = ?5 WHERE id = ?1",
            params![id, tempo::agora(), usuario_id, motivo, de_fora.is_some()],
        )?;
        // Conferir a parte que falta já sem a venda que saiu.
        crate::oficina::cancelar_da_venda(conn, dispositivo, usuario_id, id)?;
        // O estorno já confirmado em outro caixa pode estar esperando o saldo
        // deste vale. Recompô-lo antes que outra venda possa usar o crédito.
        if conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM venda_pagamento p JOIN ordem_acerto a ON a.vale_id=p.vale_id
              JOIN escolha_acerto e ON e.acerto_id=a.id WHERE p.venda_id=?1)",
            [id],
            |l| l.get::<_, bool>(0),
        )? {
            crate::troca::protocolo4::guardado::sem_registrar_mantendo(
                conn,
                crate::dados::vales::rever_escolhas_acerto,
            )?;
        }
        let mut detalhes = vec![format!("Motivo: {motivo}")];
        // Duas vendas do mesmo orçamento podem chegar após trabalho sem rede.
        // Só a última a ser cancelada libera a ficha original, mesmo vencida.
        let reabriu = conn.execute(
            "UPDATE venda AS o SET situacao='aberto'
              WHERE o.id=(SELECT orcamento_id FROM venda WHERE id=?1)
                AND o.tipo='orcamento' AND o.situacao='vendido'
                AND NOT EXISTS (SELECT 1 FROM venda v WHERE v.orcamento_id=o.id
                                 AND v.tipo='venda' AND v.situacao='concluida')",
            [id],
        )?;
        if reabriu != 0 {
            detalhes.push("Orçamento reaberto com os preços e a validade originais.".into());
        }
        if let Some(fora) = &de_fora {
            let onde = caixa::compensar_caixa_fechado(
                conn,
                dispositivo,
                usuario_id,
                -dinheiro_da_venda.max(0),
                "venda_cancelada",
                id,
                &format!("Cancelamento da venda {numero} · {caixa_nome} ({}) · {motivo}", fora.na_descricao()),
            )?;
            detalhes.push(match onde {
                Some(o) => format!("{}: {o}", fora.no_registro("da venda")),
                None => format!("{}; não havia dinheiro a devolver", fora.no_registro("da venda")),
            });
        }
        auditoria::registrar(conn, dispositivo, Some(usuario_id), "venda.cancelar", "venda", id, &detalhes)?;
    } else {
        if situacao != "aberto" {
            return Err(Erro::validacao("Só dá para cancelar um orçamento em aberto."));
        }
        conn.execute(
            "UPDATE venda SET situacao = 'cancelado', cancelado_em = ?2, cancelado_por = ?3, motivo_cancelamento = ?4 WHERE id = ?1",
            params![id, tempo::agora(), usuario_id, motivo],
        )?;
        // E10 (revisão da fase 6): o orçamento cancelado fica no histórico.
        let mut detalhes = vec![format!("Orçamento {numero} · {caixa_nome}")];
        if !motivo.is_empty() {
            detalhes.push(format!("Motivo: {motivo}"));
        }
        auditoria::registrar(conn, dispositivo, Some(usuario_id), "orcamento.cancelar", "venda", id, &detalhes)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Ler.
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VendaFicha {
    pub id: String,
    pub tipo: String,
    pub numero: i64,
    pub caixa: String,
    pub situacao: String,
    pub cliente_id: String,
    pub cliente: String,
    pub cliente_documento: String,
    pub vendedor: String,
    pub tabela: i64,
    pub subtotal: String,
    pub desconto: String,
    pub total: String,
    pub troco: String,
    pub validade: String,
    pub vencido: bool,
    pub observacoes: String,
    pub criado_em: String,
    pub cancelado_em: String,
    pub motivo_cancelamento: String,
    pub itens: Vec<ItemFicha>,
    pub pagamentos: Vec<PagamentoFicha>,
    /// Parcelas do crediário (se houver).
    pub parcelas: Vec<receber::Parcela>,
    /// Cheques: "nº 000123 · Itaú · bom para 15/11/2026 · R$ 100,00 · Em carteira".
    pub cheques: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemFicha {
    pub produto_id: String,
    pub codigo: String,
    pub descricao: String,
    pub unidade: String,
    pub quantidade: String,
    pub preco: String,
    pub desconto: String,
    pub total: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PagamentoFicha {
    pub forma: String,
    pub nome: String,
    pub valor: String,
}

pub fn ficha(conn: &Connection, id: &str) -> Resultado<VendaFicha> {
    #[allow(clippy::type_complexity)]
    let v: (
        String,
        i64,
        String,
        String,
        Option<String>,
        String,
        String,
        String,
        i64,
        i64,
        i64,
        i64,
        i64,
        Option<String>,
        String,
        String,
        Option<String>,
        String,
    ) = conn
        .query_row(
            "SELECT v.tipo, v.numero, v.caixa_nome, v.situacao, v.cliente_id, v.cliente_nome, v.cliente_documento,
                    COALESCE(u.nome, ''), v.tabela, v.subtotal, v.desconto, v.total, v.troco, v.validade,
                    v.observacoes, v.criado_em, v.cancelado_em, v.motivo_cancelamento
               FROM venda v LEFT JOIN usuario u ON u.id = v.vendedor_id WHERE v.id = ?1",
            [id],
            |l| {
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
                    l.get(11)?,
                    l.get(12)?,
                    l.get(13)?,
                    l.get(14)?,
                    l.get(15)?,
                    l.get(16)?,
                    l.get(17)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Venda".into()))?;
    let hoje: String = conn.query_row("SELECT date('now', 'localtime')", [], |l| l.get(0))?;
    let itens = conn
        .prepare_cached(
            "SELECT COALESCE(produto_id, ''), codigo, descricao, unidade, quantidade, preco, desconto, total
               FROM venda_item WHERE venda_id = ?1 ORDER BY ordem",
        )?
        .query_map([id], |l| {
            let desconto: i64 = l.get(6)?;
            Ok(ItemFicha {
                produto_id: l.get(0)?,
                codigo: l.get(1)?,
                descricao: l.get(2)?,
                unidade: l.get(3)?,
                quantidade: numeros::escrever_quantidade(l.get(4)?),
                preco: numeros::escrever_dinheiro(l.get(5)?),
                desconto: if desconto > 0 { numeros::escrever_dinheiro(desconto) } else { String::new() },
                total: numeros::escrever_dinheiro(l.get(7)?),
            })
        })?
        .collect::<Result<_, _>>()?;
    let pagamentos = conn
        .prepare_cached("SELECT forma, valor FROM venda_pagamento WHERE venda_id = ?1")?
        .query_map([id], |l| {
            let forma: String = l.get(0)?;
            Ok(PagamentoFicha {
                nome: caixa::nome_forma(&forma).to_string(),
                forma,
                valor: numeros::escrever_dinheiro(l.get(1)?),
            })
        })?
        .collect::<Result<_, _>>()?;
    let validade = v.13.clone().unwrap_or_default();
    Ok(VendaFicha {
        id: id.to_string(),
        tipo: v.0,
        numero: v.1,
        caixa: v.2,
        situacao: v.3.clone(),
        cliente_id: v.4.unwrap_or_default(),
        cliente: v.5,
        cliente_documento: documento::escrever(&v.6),
        vendedor: v.7,
        tabela: v.8,
        subtotal: numeros::escrever_dinheiro(v.9),
        desconto: numeros::escrever_dinheiro(v.10),
        total: numeros::escrever_dinheiro(v.11),
        troco: numeros::escrever_dinheiro(v.12),
        vencido: !validade.is_empty() && validade < hoje && v.3 == "aberto",
        validade: crate::fiscal::data_br(&validade),
        observacoes: v.14,
        criado_em: v.15,
        cancelado_em: v.16.unwrap_or_default(),
        motivo_cancelamento: v.17,
        itens,
        pagamentos,
        parcelas: receber::parcelas_da_venda(conn, id)?,
        cheques: cheques_da(conn, "venda_id", id)?,
    })
}

/// Cheques de uma venda ou recebimento, em uma linha cada.
pub fn cheques_da(conn: &Connection, coluna: &str, id: &str) -> Resultado<Vec<String>> {
    let mut c = conn.prepare(&format!(
        "SELECT numero, banco, bom_para, valor, situacao FROM cheque WHERE {coluna} = ?1 ORDER BY bom_para, numero"
    ))?;
    let linhas = c.query_map([id], |l| {
        let banco: String = l.get(1)?;
        Ok([
            format!("nº {}", l.get::<_, String>(0)?),
            banco,
            format!("bom para {}", crate::fiscal::data_br(&l.get::<_, String>(2)?)),
            format!("R$ {}", numeros::escrever_dinheiro(l.get(3)?)),
            cheques::nome_situacao(&l.get::<_, String>(4)?).to_string(),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · "))
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// A OS pronta vira venda: a venda monta a entrada dela a partir da ficha da
/// OS (`oficina::ficha`), como faz com o orçamento. Veio da oficina na etapa 4
/// da modularização (era `oficina::para_venda`): assim a oficina não depende
/// da venda.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OsParaVenda {
    pub numero: i64,
    /// O caixa da OS (FALHA-02: o número é por caixa).
    pub caixa: String,
    pub os_id: String,
    pub cliente_id: String,
    pub cliente_nome: String,
    pub desconto: String,
    pub itens: Vec<ItemEntrada>,
}

pub fn os_para_venda(conn: &Connection, id: &str) -> Resultado<OsParaVenda> {
    let f = crate::oficina::ficha(conn, id)?;
    if f.situacao == "rascunho" {
        return Err(Erro::validacao("É um rascunho: salve a OS antes de entregar."));
    }
    if f.situacao == "entregue" {
        return Err(Erro::validacao("Esta OS já foi entregue."));
    }
    if f.situacao == "cancelada" {
        return Err(Erro::validacao("Esta OS foi cancelada."));
    }
    if f.calculo.itens.is_empty() {
        if !f.encomendas_pagas.is_empty() {
            return Err(Erro::campo("osId", "A peça já está paga. Faça a entrega em Estoque › Encomendas."));
        }
        return Err(Erro::validacao("A OS não tem peças nem serviços."));
    }
    let ids = conn
        .prepare("SELECT id FROM ordem_item_saldo WHERE ordem_id=?1 AND falta>0 ORDER BY ordem")?
        .query_map([id], |l| l.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    let itens = f
        .calculo
        .itens
        .iter()
        .zip(ids)
        .map(|(i, linha_os)| ItemEntrada {
            linha_os,
            produto_id: i.produto_id.clone(),
            descricao: if i.tipo == "servico" { i.descricao.clone() } else { String::new() },
            quantidade: i.quantidade.clone(),
            preco: i.preco.clone(),
            desconto: i.desconto.clone(),
            encomendar: false,
        })
        .collect();
    Ok(OsParaVenda {
        numero: f.numero,
        caixa: f.caixa,
        os_id: id.to_string(),
        cliente_id: f.cliente_id,
        cliente_nome: f.cliente,
        desconto: f.desconto_texto,
        itens,
    })
}

/// O orçamento no formato do carrinho, para virar venda.
pub fn orcamento_para_venda(conn: &Connection, id: &str) -> Resultado<VendaEntrada> {
    let (tipo, situacao, cliente_id, cliente_nome, tabela, desconto, observacoes): (
        String,
        String,
        Option<String>,
        String,
        i64,
        i64,
        String,
    ) = conn
        .query_row(
            "SELECT tipo, situacao, cliente_id, cliente_nome, tabela,
                    desconto - (SELECT COALESCE(SUM(desconto), 0) FROM venda_item WHERE venda_id = v.id), observacoes
               FROM venda v WHERE id = ?1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Orçamento".into()))?;
    if tipo != "orcamento" {
        return Err(Erro::Interno("não é orçamento".into()));
    }
    if situacao != "aberto" {
        return Err(Erro::validacao("Este orçamento não está mais em aberto."));
    }
    let itens = conn
        .prepare("SELECT COALESCE(produto_id, ''), quantidade, preco, desconto, descricao FROM venda_item WHERE venda_id = ?1 ORDER BY ordem")?
        .query_map([id], |l| {
            let desconto: i64 = l.get(3)?;
            let produto_id: String = l.get(0)?;
            Ok(ItemEntrada {
                linha_os:String::new(),
                descricao: if produto_id.is_empty() { l.get(4)? } else { String::new() },
                produto_id,
                quantidade: numeros::escrever_quantidade(l.get(1)?),
                preco: numeros::escrever_dinheiro(l.get(2)?),
                desconto: if desconto > 0 { numeros::escrever_dinheiro(desconto) } else { String::new() },
                encomendar: false,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(VendaEntrada {
        itens,
        tabela,
        cliente_id: cliente_id.unwrap_or_default(),
        cliente_nome,
        desconto: if desconto > 0 { numeros::escrever_dinheiro(desconto) } else { String::new() },
        pagamentos: vec![],
        observacoes,
        orcamento_id: id.to_string(),
        ..Default::default()
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VendaResumo {
    pub id: String,
    pub tipo: String,
    pub numero: i64,
    pub caixa: String,
    pub situacao: String,
    pub cliente: String,
    pub vendedor: String,
    pub total: String,
    pub itens: i64,
    pub criado_em: String,
    pub validade: String,
    pub vencido: bool,
    pub vence_hoje: bool,
    pub formas: String,
}

/// A mesma venda deve atender a todos os termos. O número só casa por inteiro.
pub(crate) fn filtro_por_termos(n: usize) -> String {
    format!(
        "NOT EXISTS (SELECT 1 FROM json_each(?{n}) AS t
        WHERE instr(normalizar(v.cliente_nome),t.value)=0 AND CAST(v.numero AS TEXT)<>t.value
          AND (instr(t.value,'/')=0 OR t.value NOT IN (
                COALESCE(strftime('%d/%m',v.criado_em,'localtime'),''),
                COALESCE(strftime('%m/%Y',v.criado_em,'localtime'),''),
                COALESCE(strftime('%d/%m/%Y',v.criado_em,'localtime'),'')))
          AND NOT EXISTS (SELECT 1 FROM venda_item i WHERE i.venda_id=v.id
                          AND instr(normalizar(i.descricao),t.value)>0))"
    )
}

/// Lista vendas ou orçamentos. `sessao` filtra um caixa.
pub fn listar(conn: &Connection, tipo: &str, busca: &str, sessao: &str, limite: i64) -> Resultado<Vec<VendaResumo>> {
    listar_com_limite(conn, tipo, busca, sessao, Some(limite.clamp(1, 1000)))
}

fn listar_com_limite(
    conn: &Connection,
    tipo: &str,
    busca: &str,
    sessao: &str,
    limite: Option<i64>,
) -> Resultado<Vec<VendaResumo>> {
    let hoje: String = conn.query_row("SELECT date('now', 'localtime')", [], |l| l.get(0))?;
    let mut sql = String::from(
        "SELECT v.id, v.tipo, v.numero, v.caixa_nome, v.situacao, v.cliente_nome, COALESCE(u.nome, ''), v.total,
                (SELECT COUNT(*) FROM venda_item i WHERE i.venda_id = v.id), v.criado_em, COALESCE(v.validade, ''),
                (SELECT group_concat(forma, ',') FROM venda_pagamento p WHERE p.venda_id = v.id)
           FROM venda v LEFT JOIN usuario u ON u.id = v.vendedor_id
          WHERE v.tipo = ?1",
    );
    let mut valores: Vec<Value> = vec![Value::Text(tipo.to_string())];
    if !sessao.is_empty() {
        valores.push(Value::Text(sessao.to_string()));
        sql.push_str(&format!(" AND v.sessao_id = ?{}", valores.len()));
    }
    if !busca.trim().is_empty() {
        valores.push(Value::Text(texto::palavras_json(busca)));
        sql.push_str(" AND ");
        sql.push_str(&filtro_por_termos(valores.len()));
    }
    sql.push_str(" ORDER BY v.criado_em DESC");
    if let Some(n) = limite {
        sql.push_str(&format!(" LIMIT {n}"));
    }
    let mut c = conn.prepare(&sql)?;
    let linhas = c.query_map(params_from_iter(valores), |l| {
        let validade: String = l.get(10)?;
        let situacao: String = l.get(4)?;
        let formas: Option<String> = l.get(11)?;
        Ok(VendaResumo {
            id: l.get(0)?,
            tipo: l.get(1)?,
            numero: l.get(2)?,
            caixa: l.get(3)?,
            vencido: !validade.is_empty() && validade < hoje && situacao == "aberto",
            vence_hoje: validade == hoje && situacao == "aberto",
            situacao,
            cliente: l.get(5)?,
            vendedor: l.get(6)?,
            total: numeros::escrever_dinheiro(l.get(7)?),
            itens: l.get(8)?,
            criado_em: l.get(9)?,
            validade: crate::fiscal::data_br(&validade),
            formas: formas
                .unwrap_or_default()
                .split(',')
                .filter(|f| !f.is_empty())
                .map(caixa::nome_forma)
                .collect::<Vec<_>>()
                .join(" + "),
        })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Nome do caixa (para o orçamento feito fora de um caixa aberto).
pub fn nome_caixa(conn: &Connection) -> Resultado<String> {
    config::nome_caixa(conn)
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos das vendas e orçamentos (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::despacho::{ler, marcar_feita, Classe, Comando, Estorno, Id, Pedido};
    use crate::erro::Resultado;
    use crate::{config, operacoes, recuperacao, vendas};

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "venda_calcular", classe: Classe::Leitura, funcao: venda_calcular },
        Comando { nome: "venda_concluir", classe: Classe::Caixa, funcao: venda_concluir },
        Comando { nome: "orcamento_salvar", classe: Classe::Caixa, funcao: orcamento_salvar },
        Comando { nome: "orcamento_carregar", classe: Classe::Leitura, funcao: orcamento_carregar },
        Comando { nome: "venda_abrir", classe: Classe::Leitura, funcao: venda_abrir },
        Comando { nome: "vendas_listar", classe: Classe::Leitura, funcao: vendas_listar },
        Comando { nome: "venda_cancelar", classe: Classe::Gerente("cancelar_venda"), funcao: venda_cancelar },
        // A OS pronta vira venda (era da tabela da oficina; veja `os_para_venda`).
        Comando { nome: "os_para_venda", classe: Classe::Leitura, funcao: os_para_venda },
    ];

    fn venda_calcular(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: vendas::VendaEntrada = ler(dados)?;
        let regra = if p.gerente { vendas::Desconto::PreviaOuAutorizado } else { vendas::Desconto::Previa };
        Ok(json!(vendas::calcular_com_desconto(p.conn, &d, regra)?))
    }

    fn desconto(autorizado: bool) -> vendas::Desconto {
        if autorizado {
            vendas::Desconto::PreviaOuAutorizado
        } else {
            vendas::Desconto::Operador
        }
    }

    fn venda_concluir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let trabalho_id = dados["trabalhoId"].as_str().unwrap_or("").to_string();
        let resumo_esperado = dados["resumoEsperado"].as_str().map(str::to_owned);
        let conferido = dados["conferido"].as_bool() == Some(true);
        let d: vendas::VendaEntrada = ler(dados)?;
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let regra = desconto(p.acesso.gerente_autorizou(&tx, p.gerente)?);
        if let Some(esperado) = resumo_esperado.as_deref() {
            recuperacao::conferir_resumo(&tx, &trabalho_id, esperado)?;
        }
        operacoes::exigir_conferencia(&tx, &trabalho_id, conferido)?;
        let gerente = p.gerente && p.acesso.gerente_atual(&tx)?;
        operacoes::exigir_trabalho_livre(&tx, &trabalho_id, p.usuario_id, gerente, p.operacao.as_ref())?;
        let reservas = operacoes::reservar_conclusao(&tx, &trabalho_id, p.operacao.as_ref())?;
        let id = vendas::concluir_com_desconto(&tx, p.disp, p.usuario_id, &d, regra)?;
        let resposta = json!(vendas::ficha(&tx, &id)?);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        operacoes::completar_conclusao(&tx, &reservas, &id, &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn orcamento_salvar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let trabalho_id = dados["trabalhoId"].as_str().unwrap_or("").to_string();
        let resumo_esperado = dados["resumoEsperado"].as_str().map(str::to_owned);
        let conferido = dados["conferido"].as_bool() == Some(true);
        let d: vendas::VendaEntrada = ler(dados)?;
        let caixa_nome = config::nome_caixa(p.conn)?;
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let regra = desconto(p.acesso.gerente_autorizou(&tx, p.gerente)?);
        if let Some(esperado) = resumo_esperado.as_deref() {
            recuperacao::conferir_resumo(&tx, &trabalho_id, esperado)?;
        }
        operacoes::exigir_conferencia(&tx, &trabalho_id, conferido)?;
        let gerente = p.gerente && p.acesso.gerente_atual(&tx)?;
        operacoes::exigir_trabalho_livre(&tx, &trabalho_id, p.usuario_id, gerente, p.operacao.as_ref())?;
        let reservas = operacoes::reservar_conclusao(&tx, &trabalho_id, p.operacao.as_ref())?;
        let id = vendas::orcar_com_desconto(&tx, p.disp, p.usuario_id, &caixa_nome, &d, regra)?;
        let resposta = json!(vendas::ficha(&tx, &id)?);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        operacoes::completar_conclusao(&tx, &reservas, &id, &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn orcamento_carregar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        Ok(json!(vendas::orcamento_para_venda(p.conn, &d.id)?))
    }

    // Só na consulta da tela: a ficha gravada na resposta da operação e a impressão não mudam.
    pub(super) fn ficha_da_tela(conn: &rusqlite::Connection, disp: &str, id: &str) -> Resultado<Value> {
        use rusqlite::OptionalExtension;
        let v = vendas::ficha(conn, id)?;
        let mut dados = json!(v);
        let mut peca = conn.prepare_cached("SELECT marca FROM produto WHERE id=?1")?;
        for (i, item) in v.itens.iter().enumerate() {
            if !item.produto_id.is_empty() {
                let marca = peca.query_row([&item.produto_id], |l| l.get::<_, String>(0)).optional()?;
                dados["itens"][i]["pecaDisponivel"] = json!(marca.is_some());
                dados["itens"][i]["marca"] = json!(marca.unwrap_or_default());
            }
        }
        if v.tipo == "orcamento" {
            let (nome, hoje, venda): (Option<String>, bool, Option<String>) = conn.query_row(
                "SELECT (SELECT nome FROM tabela_preco WHERE numero=v.tabela),
                        COALESCE(v.validade=date('now','localtime'),0),
                        (SELECT CASE WHEN COUNT(*)=1 THEN MIN(id) END FROM venda
                          WHERE orcamento_id=v.id AND tipo='venda' AND situacao='concluida')
                   FROM venda v WHERE v.id=?1",
                [id],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
            )?;
            dados["nomeTabela"] = json!(nome);
            dados["venceHoje"] = json!(hoje && v.situacao == "aberto");
            dados["vendaGerada"] = json!(venda);
        } else if v.situacao == "concluida" {
            let (sessao, dinheiro, paga, entrega): (Option<String>, i64, bool, bool) = conn.query_row(
                "SELECT sessao_id,
                        COALESCE((SELECT SUM(valor) FROM venda_pagamento WHERE venda_id=?1 AND forma='dinheiro'),0)-troco,
                        EXISTS(SELECT 1 FROM encomenda WHERE venda_id=?1 AND situacao NOT IN ('entregue','cancelada')),
                        EXISTS(SELECT 1 FROM encomenda WHERE (venda_entrega_id=?1 OR id=v.encomenda_id) AND situacao='entregue')
                   FROM venda v WHERE v.id=?1",
                [id],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
            )?;
            dados["encomendaPaga"] = json!(paga);
            dados["encomendaEntregue"] = json!(entrega);
            dados["comRecebimento"] = json!(crate::crediario::venda_com_recebimento(conn, id)?);
            dados["chequeFora"] = conn
                .query_row(
                    "SELECT numero,situacao FROM cheque WHERE venda_id=?1 AND situacao NOT IN ('carteira','cancelado') LIMIT 1",
                    [id],
                    |l| {
                        let numero: String = l.get(0)?;
                        let situacao: String = l.get(1)?;
                        Ok(json!({"numero": numero, "situacao": crate::cheques::nome_situacao(&situacao).to_lowercase()}))
                    },
                )
                .optional()?
                .unwrap_or(Value::Null);
            // Outra venda pode manter a entrega depois de uma duplicidade entre caixas.
            dados["ordemEntregue"] = json!(conn
                .query_row(
                    "SELECT numero FROM ordem_servico o WHERE (venda_id=?1 OR id=(SELECT ordem_id FROM venda WHERE id=?1))
                     AND situacao='entregue' AND NOT EXISTS
                     (SELECT 1 FROM venda WHERE ordem_id=o.id AND id<>?1 AND situacao='concluida')",
                    [id],
                    |l| l.get::<_, i64>(0),
                )
                .optional()?);
            let fora = crate::caixa::sessao_de_fora(conn, disp, sessao.as_deref())?;
            dados["caixaFechado"] = json!(matches!(fora, Some(crate::caixa::DeFora::Fechada)));
            if dinheiro > 0 {
                dados["dinheiroLiquido"] = json!(crate::numeros::escrever_dinheiro(dinheiro));
                dados["outraGaveta"] = json!(crate::config::outra_gaveta_obrigatoria(conn, disp)?);
                dados["origemDinheiro"] = json!(if fora.is_none() {
                    "aqui"
                } else if crate::caixa::sessao_aberta(conn, disp)?.is_some() {
                    "gaveta"
                } else {
                    "geral"
                });
            }
            dados["devolucao"] = conn
                .query_row(
                    "SELECT id,numero FROM devolucao WHERE venda_id=?1 AND cancelado_em IS NULL ORDER BY criado_em,id LIMIT 1",
                    [id],
                    |l| Ok(json!({"id":l.get::<_,String>(0)?, "numero":l.get::<_,i64>(1)?})),
                )
                .optional()?
                .unwrap_or(Value::Null);
        }
        Ok(dados)
    }

    fn venda_abrir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        ficha_da_tela(p.conn, p.disp, &d.id)
    }

    fn vendas_listar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: ListaVendas = ler(dados)?;
        if d.todas && d.tipo == "venda" {
            return Ok(json!(vendas::listar_com_limite(p.conn, &d.tipo, &d.texto, &d.sessao, None)?));
        }
        Ok(json!(vendas::listar(p.conn, &d.tipo, &d.texto, &d.sessao, d.limite.unwrap_or(300))?))
    }

    fn venda_cancelar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "venda_cancelar", &dados)?;
        let d: Estorno = ler(dados)?;
        // (O orçamento não tem peças nem dinheiro a acertar: cancelado, ele viaja como sempre.)
        let venda = tx.prepare("SELECT 1 FROM venda WHERE id = ?1 AND tipo = 'venda'")?.exists([&d.id])?;
        if venda {
            crate::operacoes::reservar_desfazer(&tx, p.operacao.as_ref(), &d.id)?;
        }
        vendas::cancelar(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        let resposta = json!(vendas::ficha(&tx, &d.id)?);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        if venda {
            crate::dados::operacao_inteira::numerar_com_a_reserva(&tx)?;
        }
        tx.commit()?;
        Ok(resposta)
    }

    fn os_para_venda(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        Ok(json!(vendas::os_para_venda(p.conn, &d.id)?))
    }

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct ListaVendas {
        todas: bool,
        tipo: String,
        texto: String,
        sessao: String,
        limite: Option<i64>,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::{produtos, usuarios};

    fn base() -> (Banco, String, String, String) {
        let b = Banco::em_memoria().unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap();
        let mut f = produtos::ficha_nova(&b.conn).unwrap();
        f.nome = "Pastilha".into();
        f.custo = "40".into();
        f.estoque_inicial = "5".into();
        f.acompanha = Some(false);
        f.desconto_maximo = "10".into();
        let p1 = produtos::salvar(&b.conn, &b.dispositivo, &u.id, &f).unwrap(); // preço 80,00
        let mut f = produtos::ficha_nova(&b.conn).unwrap();
        f.nome = "Óleo 1 L".into();
        f.acompanha = Some(false);
        f.desconto_maximo = "100".into();
        f.custo = "21,50".into();
        f.estoque_inicial = "2".into();
        let p2 = produtos::salvar(&b.conn, &b.dispositivo, &u.id, &f).unwrap(); // preço 43,00
        (b, u.id, p1, p2)
    }

    fn item(id: &str, q: &str) -> ItemEntrada {
        ItemEntrada { produto_id: id.into(), quantidade: q.into(), ..Default::default() }
    }

    #[test]
    fn caixa_lista_todas_as_vendas_da_sessao() {
        let (b, u, p, _) = base();
        let (c, d) = (&b.conn, &b.dispositivo);
        let sessao = caixa::abrir(c, d, &u, "Caixa 1", "0").unwrap();
        for _ in 0..2 {
            let e = VendaEntrada {
                itens: vec![item(&p, "1")],
                pagamentos: vec![PagamentoEntrada { forma: "pix".into(), valor: "80".into(), ..Default::default() }],
                tabela: 1,
                ..Default::default()
            };
            concluir(c, d, &u, &e).unwrap();
        }
        assert_eq!(listar(c, "venda", "", &sessao, 1).unwrap().len(), 1);
        assert_eq!(listar_com_limite(c, "venda", "", &sessao, None).unwrap().len(), 2);
        assert!(listar_com_limite(c, "venda", "", "outra", None).unwrap().is_empty());
    }

    #[test]
    fn balcao_dev4_ficha_localiza_a_venda_e_separa_o_troco() {
        let (b, u, p, _) = base();
        let c = &b.conn;
        c.execute("UPDATE produto SET marca='Fras-le' WHERE id=?1", [&p]).unwrap();
        let e = VendaEntrada { itens: vec![item(&p, "1")], tabela: 1, validade_dias: 7, ..Default::default() };
        let o = salvar_orcamento(c, &b.dispositivo, &u, "Caixa 1", &e).unwrap();
        let abrir = |id: &str| comandos::ficha_da_tela(c, &b.dispositivo, id).unwrap();
        let f = abrir(&o);
        assert_eq!(f["itens"][0]["marca"], "Fras-le");
        assert_eq!(f["itens"][0]["pecaDisponivel"], true);
        assert!(f["nomeTabela"].is_string() && f["vendaGerada"].is_null());
        let mut venda = orcamento_para_venda(c, &o).unwrap();
        caixa::abrir(c, &b.dispositivo, &u, "Caixa 1", "0").unwrap();
        venda.pagamentos =
            vec![PagamentoEntrada { forma: "dinheiro".into(), valor: "100".into(), ..Default::default() }];
        let id = concluir(c, &b.dispositivo, &u, &venda).unwrap();
        assert_eq!(abrir(&o)["vendaGerada"], id);
        let f = abrir(&id);
        assert_eq!(f["troco"], "20,00");
        assert_eq!(f["dinheiroLiquido"], "80,00");
        assert_eq!(f["origemDinheiro"], "aqui");
        assert_eq!(f["comRecebimento"], false);
        assert_eq!(f["caixaFechado"], false);
        assert!(f["chequeFora"].is_null() && f["ordemEntregue"].is_null());
        cancelar(c, &b.dispositivo, &u, &id, "Em dobro").unwrap();
        assert!(abrir(&o)["vendaGerada"].is_null());
    }

    #[test]
    fn balcao_dev4_lista_completa_e_validade_local() {
        let (b, u, _, _) = base();
        b.conn
            .execute(
                "WITH RECURSIVE numeros(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM numeros WHERE i<1001)
                 INSERT INTO venda (id,tipo,numero,dispositivo,caixa_nome,situacao,cliente_nome,vendedor_id,
                                    tabela,subtotal,desconto,total,validade,criado_em)
                 SELECT 'o'||i,'orcamento',i,?1,'Caixa 1',CASE WHEN i=2 THEN 'vendido' ELSE 'aberto' END,
                        'Marina',?2,1,1200,0,1200,date('now','localtime'),datetime('now') FROM numeros",
                params![b.dispositivo, u],
            )
            .unwrap();
        let todos = listar_com_limite(&b.conn, "orcamento", "", "", None).unwrap();
        assert_eq!(todos.len(), 1001);
        assert!(todos.iter().all(|o| !o.vencido && o.vence_hoje == (o.numero != 2)));
        assert_eq!(listar(&b.conn, "orcamento", "Marina", "", 300).unwrap().len(), 300);
        assert_eq!(listar_com_limite(&b.conn, "orcamento", "1001", "", None).unwrap()[0].id, "o1001");
    }

    #[test]
    fn balcao_dev4_selo_de_credito_acompanha_a_conferencia() {
        let (b, _, p, _) = base();
        b.conn
            .execute(
                "INSERT INTO pessoa(id,codigo,nome,cliente,limite_credito,criado_em,atualizado_em,dispositivo)
             VALUES ('c',1,'Marina',1,5000,'','',?1)",
                [&b.dispositivo],
            )
            .unwrap();
        let mut e = VendaEntrada {
            cliente_id: "c".into(),
            itens: vec![item(&p, "1")],
            parcelas: 1,
            pagamentos: vec![PagamentoEntrada { forma: "crediario".into(), valor: "80".into(), ..Default::default() }],
            ..Default::default()
        };
        let c = calcular_crediario(&b.conn, &e).unwrap();
        assert!(c.acima_do_limite && !c.avisos.is_empty());
        assert_eq!(c.excesso, "30,00");
        e.pagamentos[0].valor = "50".into();
        let c = calcular_crediario(&b.conn, &e).unwrap();
        assert!(!c.acima_do_limite && c.excesso.is_empty());
        assert_eq!(c.disponivel.as_deref(), Some("50,00"));
        b.conn.execute("UPDATE pessoa SET limite_credito=NULL WHERE id='c'", []).unwrap();
        assert_eq!(calcular_crediario(&b.conn, &e).unwrap().disponivel.as_deref(), Some(""));
        e.cliente_id.clear();
        assert!(calcular_crediario(&b.conn, &e).unwrap().disponivel.is_none());
    }

    /// R4 (D-AUD-4, decisão do proprietário de 25/11/2026): o desconto da venda inteira respeita o desconto máximo
    /// de cada peça. A Pastilha (80,00, máximo 10%) e o Óleo (43,00, máximo 100%): 123,00. Antes, qualquer desconto
    /// da venda passava.
    #[test]
    fn r4_desconto_da_venda_respeita_o_maximo_de_cada_peca() {
        let (b, u, p1, p2) = base();
        let venda = |desconto: &str, itens: Vec<ItemEntrada>| VendaEntrada {
            itens,
            tabela: 1,
            desconto: desconto.into(),
            ..Default::default()
        };
        // 10% da venda: a Pastilha fica com 10% (o máximo): passa.
        let c = calcular(&b.conn, &venda("10%", vec![item(&p1, "1"), item(&p2, "1")])).unwrap();
        assert_eq!((c.erro_desconto.as_str(), c.total.as_str()), ("", "110,70"));
        // 12,31 = um centavo acima de 10% de 123,00 na parte da Pastilha: recusado, com o nome da peça.
        let c = calcular(&b.conn, &venda("12,31", vec![item(&p1, "1"), item(&p2, "1")])).unwrap();
        assert_eq!(c.erro_desconto, "O desconto da venda passa do máximo de Pastilha (10%). Diminua o desconto.");
        // 12,30: no limite, passa.
        assert_eq!(calcular(&b.conn, &venda("12,30", vec![item(&p1, "1"), item(&p2, "1")])).unwrap().erro_desconto, "");
        // O desconto do item conta junto: 5% no item e 6% na venda passam de 10%.
        let mut it = item(&p1, "1");
        it.desconto = "5%".into();
        let c = calcular(&b.conn, &venda("6%", vec![it])).unwrap();
        assert!(c.erro_desconto.contains("máximo de Pastilha"), "{}", c.erro_desconto);
        // O máximo de 100% permite qualquer desconto da venda.
        assert_eq!(calcular(&b.conn, &venda("50%", vec![item(&p2, "1")])).unwrap().erro_desconto, "");
        // E concluir recusa pelo campo do desconto.
        let mut e = venda("20%", vec![item(&p1, "1")]);
        e.pagamentos = vec![PagamentoEntrada { forma: "pix".into(), valor: "64".into(), ..Default::default() }];
        crate::caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 1", "0").unwrap();
        let erro = concluir(&b.conn, &b.dispositivo, &u, &e).unwrap_err();
        assert_eq!(erro.nome_do_campo(), Some("desconto"), "{erro}");
    }

    /// M-03: a prévia da venda soma os pagamentos (pago), os cheques e o
    /// crediário com a mesma leitura do valor: o que não é dinheiro válido
    /// conta 0 e nada fica abaixo de 0. Fixa o comportamento de antes.
    #[test]
    fn m03_previa_com_pagamentos_estranhos() {
        let (b, _, p1, _) = base();
        let pg = |forma: &str, valor: &str| PagamentoEntrada {
            forma: forma.into(),
            valor: valor.into(),
            ..Default::default()
        };
        let e = VendaEntrada {
            itens: vec![item(&p1, "1")],
            tabela: 1,
            pagamentos: vec![
                pg("dinheiro", "abc"),
                pg("dinheiro", "-50"),
                pg("cheque", "30,00"),
                pg("cheque", "lixo"),
                pg("crediario", "20"),
                pg("crediario", ""),
                pg("pix", "40,00"),
            ],
            ..Default::default()
        };
        let c = calcular(&b.conn, &e).unwrap();
        assert_eq!(c.v_pago, 9000, "30 + 20 + 40; inválido e negativo contam 0");
        assert_eq!(c.troco, "10,00");
        assert_eq!(c.cheques.v_valor, 3000);
        assert_eq!(c.crediario.v_valor, 2000);
    }

    /// M-03: a função única dá, para cada texto, exatamente o que a expressão
    /// repetida dava (copiada aqui como era).
    #[test]
    fn m03_valor_para_conta_igual_a_expressao_de_antes() {
        let antes =
            |p: &PagamentoEntrada| numeros::ler_dinheiro(&p.valor).ok().flatten().unwrap_or(0).clamp(0, TOTAL_MAXIMO);
        let valores = [
            "",
            "abc",
            "0",
            "10",
            "10,50",
            "1.234,56",
            "-50",
            "-0,01",
            " 7 ",
            "12,345",
            "99999999999999,99",
            "999999999999999999999",
        ];
        for v in valores {
            let p = PagamentoEntrada { forma: "dinheiro".into(), valor: v.into(), ..Default::default() };
            assert_eq!(valor_para_conta(&p), antes(&p), "valor {v:?}");
        }
        let maximo = PagamentoEntrada { valor: "99999999999999,99".into(), ..Default::default() };
        assert!(valor_para_conta(&maximo) <= TOTAL_MAXIMO);
    }

    #[test]
    fn calcula_descontos_estoque_e_troco() {
        let (b, _, p1, p2) = base();
        let mut e = VendaEntrada { itens: vec![item(&p1, "2"), item(&p2, "3")], tabela: 1, ..Default::default() };
        let c = calcular(&b.conn, &e).unwrap();
        assert_eq!(c.subtotal, "289,00");
        assert!(c.itens[1].falta_estoque, "3 óleos, só tem 2");
        assert!(!c.itens[0].falta_estoque);

        e.itens[0].desconto = "10%".into();
        e.desconto = "5,00".into();
        e.pagamentos = vec![PagamentoEntrada { forma: "dinheiro".into(), valor: "300".into(), ..Default::default() }];
        let c = calcular(&b.conn, &e).unwrap();
        // 160 - 16 + 129 - 5 = 268
        assert_eq!(c.total, "268,00");
        assert_eq!(c.troco, "32,00");

        // desconto acima do máximo da peça (10%)
        e.itens[0].desconto = "11%".into();
        assert!(!calcular(&b.conn, &e).unwrap().itens[0].erro.is_empty());
        // preço digitado abaixo da tabela também conta como desconto
        e.itens[0].desconto = String::new();
        e.itens[0].preco = "70".into();
        assert!(!calcular(&b.conn, &e).unwrap().itens[0].erro.is_empty());
        e.itens[0].preco = "75".into();
        assert!(calcular(&b.conn, &e).unwrap().itens[0].erro.is_empty());
    }

    /// C-05: valores na fronteira e além. Nada "dá a volta", nada é gravado.
    #[test]
    fn valores_extremos_sao_recusados_sem_gravar() {
        let (b, u, p1, _) = base();
        let c = &b.conn;
        caixa::abrir(c, &b.dispositivo, &u, "Caixa 1", "0").unwrap();
        let contar = |t: &str| -> i64 { c.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |l| l.get(0)).unwrap() };
        let antes = (contar("venda"), contar("venda_item"), contar("estoque_movimento"), contar("caixa_movimento"));
        let avulso = |q: &str, p: &str| ItemEntrada {
            produto_id: String::new(),
            descricao: "Serviço".into(),
            quantidade: q.into(),
            preco: p.into(),
            ..Default::default()
        };
        // Número com mais de 11 dígitos inteiros: recusado na leitura.
        assert!(numeros::ler_dinheiro("999999999999").is_err());
        assert_eq!(numeros::ler_dinheiro("99999999999,99"), Ok(Some(9_999_999_999_999)));
        // Quantidade e preço no máximo: o item sozinho já passa do total da venda.
        let e = VendaEntrada { itens: vec![avulso("1000000", "1000000000")], tabela: 1, ..Default::default() };
        let r = calcular(c, &e).unwrap();
        assert!(r.itens[0].erro.contains("grande"), "{}", r.itens[0].erro);
        // Muitos itens grandes: a soma é conferida e recusada, sem pânico.
        let e = VendaEntrada { itens: vec![avulso("1", "1000000000"); 200], tabela: 1, ..Default::default() };
        assert!(calcular(c, &e).unwrap_err().to_string().contains("grande"));
        // Pagamentos enormes: recusados.
        let e = VendaEntrada {
            itens: vec![item(&p1, "1")],
            tabela: 1,
            pagamentos: vec![
                PagamentoEntrada {
                    forma: "dinheiro".into(),
                    valor: "99999999999".into(),
                    ..Default::default()
                };
                20
            ],
            ..Default::default()
        };
        assert!(concluir(c, &b.dispositivo, &u, &e).is_err());
        // Formas de pagamento demais.
        let e = VendaEntrada {
            itens: vec![item(&p1, "1")],
            tabela: 1,
            pagamentos: vec![PagamentoEntrada { forma: "pix".into(), valor: "1".into(), ..Default::default() }; 51],
            ..Default::default()
        };
        assert!(concluir(c, &b.dispositivo, &u, &e).is_err());
        // Desconto negativo e acima de 100%.
        let mut e = VendaEntrada { itens: vec![item(&p1, "1")], tabela: 1, ..Default::default() };
        e.desconto = "-5".into();
        assert!(!calcular(c, &e).unwrap().erro_desconto.is_empty());
        e.desconto = "101%".into();
        assert!(!calcular(c, &e).unwrap().erro_desconto.is_empty());
        // Nenhuma das tentativas gravou nada.
        let depois = (contar("venda"), contar("venda_item"), contar("estoque_movimento"), contar("caixa_movimento"));
        assert_eq!(antes, depois);
        assert_eq!(estoque::saldo(c, &p1).unwrap(), 5000);
    }

    #[test]
    fn vende_cancela_e_fecha_o_caixa() {
        let (b, u, p1, p2) = base();
        let c = &b.conn;
        let mut e = VendaEntrada {
            itens: vec![item(&p1, "1"), item(&p2, "1")],
            tabela: 1,
            pagamentos: vec![PagamentoEntrada { forma: "dinheiro".into(), valor: "150".into(), ..Default::default() }],
            ..Default::default()
        };
        // sem caixa aberto não vende
        assert!(concluir(c, &b.dispositivo, &u, &e).is_err());
        caixa::abrir(c, &b.dispositivo, &u, "Caixa 1", "100").unwrap();
        assert!(caixa::abrir(c, &b.dispositivo, &u, "Caixa 1", "0").is_err());

        let v1 = concluir(c, &b.dispositivo, &u, &e).unwrap();
        assert_eq!(estoque::saldo(c, &p1).unwrap(), 4000);
        let f = ficha(c, &v1).unwrap();
        assert_eq!((f.numero, f.total.as_str(), f.troco.as_str()), (1, "123,00", "27,00"));

        // pago a menos
        e.pagamentos = vec![PagamentoEntrada { forma: "pix".into(), valor: "100".into(), ..Default::default() }];
        assert_eq!(concluir(c, &b.dispositivo, &u, &e).unwrap_err().nome_do_campo(), Some("pagamentos"));
        // troco só em dinheiro
        e.pagamentos = vec![PagamentoEntrada { forma: "pix".into(), valor: "130".into(), ..Default::default() }];
        assert!(concluir(c, &b.dispositivo, &u, &e).is_err());
        // dividido em Pix e cartão
        e.pagamentos = vec![
            PagamentoEntrada { forma: "pix".into(), valor: "100".into(), ..Default::default() },
            PagamentoEntrada { forma: "debito".into(), valor: "23".into(), ..Default::default() },
        ];
        let v2 = concluir(c, &b.dispositivo, &u, &e).unwrap();
        assert_eq!(ficha(c, &v2).unwrap().numero, 2);
        // crediário só com cliente cadastrado
        e.pagamentos = vec![PagamentoEntrada { forma: "crediario".into(), valor: "123".into(), ..Default::default() }];
        assert_eq!(concluir(c, &b.dispositivo, &u, &e).unwrap_err().nome_do_campo(), Some("cliente"));

        // cancelar devolve ao estoque
        assert!(cancelar(c, &b.dispositivo, &u, &v2, "").is_err());
        cancelar(c, &b.dispositivo, &u, &v2, "Cliente desistiu").unwrap();
        assert_eq!(estoque::saldo(c, &p1).unwrap(), 4000);

        caixa::movimentar(c, &b.dispositivo, &u, "sangria", "50", "Cofre").unwrap();
        caixa::movimentar(c, &b.dispositivo, &u, "suprimento", "10", "Troco").unwrap();
        assert!(caixa::movimentar(c, &b.dispositivo, &u, "sangria", "1000", "Demais").is_err());
        let s = caixa::sessao_aberta(c, &b.dispositivo).unwrap().unwrap();
        let r = caixa::resumo(c, &s.id).unwrap();
        // 100 inicial + 150 recebido − 27 troco − 50 + 10 = 183
        assert_eq!(r.esperado, "183,00");
        assert_eq!(r.vendas, 1);
        assert_eq!(r.canceladas, 1);
        assert_eq!(r.por_forma[0].valor, "123,00");
        caixa::fechar(c, &b.dispositivo, &u, "180", "").unwrap();
        let r = caixa::resumo(c, &s.id).unwrap();
        assert_eq!(r.diferenca, "-3,00");
        assert!(caixa::sessao_aberta(c, &b.dispositivo).unwrap().is_none());

        assert_eq!(listar(c, "venda", "", "", 50).unwrap().len(), 2);
        assert_eq!(listar(c, "venda", "óleo", "", 50).unwrap().len(), 2);
    }

    #[test]
    fn din19_venda_e_orcamento_gravam_a_tabela_usada_no_calculo() {
        let (b, u, p, _) = base();
        let (c, d) = (&b.conn, &b.dispositivo);
        caixa::abrir(c, d, &u, "Um", "0").unwrap();
        for (pedida, esperada) in [(1, 1), (5, 5), (0, 1), (-1, 1), (9, 1)] {
            let mut e = VendaEntrada {
                itens: vec![item(&p, "1")],
                tabela: pedida,
                cliente_nome: "Cliente".into(),
                ..Default::default()
            };
            let calculado = calcular(c, &e).unwrap();
            let o = salvar_orcamento(c, d, &u, "Um", &e).unwrap();
            e.pagamentos =
                vec![PagamentoEntrada { forma: "pix".into(), valor: calculado.total.clone(), ..Default::default() }];
            let v = concluir(c, d, &u, &e).unwrap();
            let par = |id: &str| {
                let f = ficha(c, id).unwrap();
                assert_eq!(f.total, calculado.total);
                f.tabela
            };
            assert_eq!((par(&o), par(&v)), (esperada, esperada), "tabela recebida {pedida}");
        }
    }

    #[test]
    fn orcamento_vira_venda() {
        let (b, u, p1, _) = base();
        let c = &b.conn;
        let e = VendaEntrada {
            itens: vec![ItemEntrada {
                descricao: String::new(),
                produto_id: p1.clone(),
                quantidade: "2".into(),
                preco: "78".into(),
                desconto: String::new(),
                encomendar: false,
                linha_os: String::new(),
            }],
            tabela: 1,
            cliente_nome: "Oficina do Zé".into(),
            desconto: "6".into(),
            validade_dias: 10,
            ..Default::default()
        };
        let o = salvar_orcamento(c, &b.dispositivo, &u, "Caixa 1", &e).unwrap();
        assert_eq!(estoque::saldo(c, &p1).unwrap(), 5000, "orçamento não mexe no estoque");
        let f = ficha(c, &o).unwrap();
        assert_eq!((f.tipo.as_str(), f.situacao.as_str(), f.total.as_str()), ("orcamento", "aberto", "150,00"));

        let mut venda = orcamento_para_venda(c, &o).unwrap();
        assert_eq!(venda.desconto, "6,00");
        caixa::abrir(c, &b.dispositivo, &u, "Caixa 1", "0").unwrap();
        venda.pagamentos =
            vec![PagamentoEntrada { forma: "credito".into(), valor: "150".into(), ..Default::default() }];
        concluir(c, &b.dispositivo, &u, &venda).unwrap();
        assert_eq!(ficha(c, &o).unwrap().situacao, "vendido");
        assert!(orcamento_para_venda(c, &o).is_err());
        assert_eq!(listar(c, "orcamento", "zé", "", 10).unwrap().len(), 1);
    }

    #[test]
    fn servico_oferta_preco_aberto_e_unidade_inteira() {
        let (b, u, p1, _) = base();
        let c = &b.conn;
        // Oferta vale para a primeira tabela; vencida, volta o preço normal.
        let mut f = produtos::ficha(c, &p1).unwrap();
        f.oferta_preco = "70".into();
        produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
        let e = VendaEntrada { itens: vec![item(&p1, "1")], tabela: 1, ..Default::default() };
        assert_eq!(calcular(c, &e).unwrap().total, "70,00");
        f.oferta_ate = "01/01/2020".into();
        produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
        assert_eq!(calcular(c, &e).unwrap().total, "80,00");
        // UN não vende quebrado; KG vende.
        let e = VendaEntrada { itens: vec![item(&p1, "1,5")], tabela: 1, ..Default::default() };
        assert!(!calcular(c, &e).unwrap().itens[0].erro.is_empty());
        let mut f = produtos::ficha(c, &p1).unwrap();
        f.unidade = "KG".into();
        produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
        assert!(calcular(c, &e).unwrap().itens[0].erro.is_empty());

        // Serviço cadastrado: sem estoque, preço digitado na hora.
        let mut s = produtos::ficha_nova(c).unwrap();
        s.nome = "Instalação".into();
        s.tipo = "servico".into();
        s.preco_aberto = true;
        s.estoque_inicial = "3".into();
        s.precos.iter_mut().for_each(|p| p.lucro = String::new());
        let sid = produtos::salvar(c, &b.dispositivo, &u, &s).unwrap();
        assert_eq!(estoque::saldo(c, &sid).unwrap(), 0);
        let mut e = VendaEntrada { itens: vec![item(&sid, "1")], tabela: 1, ..Default::default() };
        let r = calcular(c, &e).unwrap();
        assert!(r.itens[0].servico && !r.itens[0].falta_estoque);
        assert!(!r.itens[0].erro.is_empty(), "precisa digitar o preço");
        e.itens[0].preco = "50".into();
        assert!(calcular(c, &e).unwrap().itens[0].erro.is_empty());
        estoque::lancar(c, &b.dispositivo, Some(&u), &sid, -1000, "venda", "x").unwrap();
        assert_eq!(estoque::saldo(c, &sid).unwrap(), 0);
        assert!(estoque::ajustar(c, &b.dispositivo, &u, &sid, "2", "contagem").is_err());
        // Produto com estoque não vira serviço.
        let mut f = produtos::ficha(c, &p1).unwrap();
        f.tipo = "servico".into();
        assert!(produtos::salvar(c, &b.dispositivo, &u, &f).is_err());
    }

    #[test]
    fn tamanhos_e_cores() {
        let (b, u, p1, _) = base();
        let c = &b.conn;
        assert!(produtos::criar_variacao(c, &b.dispositivo, &u, &p1, "", "M").is_err(), "falta o deste");
        let m = produtos::criar_variacao(c, &b.dispositivo, &u, &p1, "P", "M").unwrap();
        let g = produtos::criar_variacao(c, &b.dispositivo, &u, &m, "", "G").unwrap();
        assert!(produtos::criar_variacao(c, &b.dispositivo, &u, &g, "", "m").is_err(), "repetido");
        let fp = produtos::ficha(c, &p1).unwrap();
        let fg = produtos::ficha(c, &g).unwrap();
        assert_eq!(fp.nome, "Pastilha P");
        assert_eq!(fg.nome, "Pastilha G");
        assert_eq!(fg.precos[0].preco, fp.precos[0].preco);
        assert_eq!(fg.estoque, "0");
        assert_eq!(fp.estoque, "5");
        let nomes: Vec<String> = fg.grade_itens.iter().map(|i| i.variacao.clone()).collect();
        assert_eq!(nomes, ["P", "M", "G"]);
        // Na grade, o tamanho/cor não pode ficar vazio.
        let mut f = produtos::ficha(c, &m).unwrap();
        f.variacao = String::new();
        assert!(produtos::salvar(c, &b.dispositivo, &u, &f).is_err());
    }
}
