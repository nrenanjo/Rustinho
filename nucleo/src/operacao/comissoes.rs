//! Comissão dos vendedores.
//!
//! Cada item vendido paga a comissão da peça (se a peça tiver %) ou a do
//! vendedor. O desconto da venda inteira é dividido entre os itens. Venda
//! cancelada antes de fechar não conta. Depois, a diferença entra no dia
//! do cancelamento. "Fechar" o período vira uma conta a pagar.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::erro::{Erro, Resultado};
use crate::troca::protocolo4::substituta;
use crate::{auditoria, fiscal, numeros, pagar, tempo};

use super::rateio::BASE_DEVOLVIDA;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Vendedor {
    pub usuario_id: String,
    pub nome: String,
    /// % padrão do vendedor ("" = sem).
    pub percentual: String,
    pub vendas: i64,
    pub vendido: String,
    pub comissao: String,
    pub tem_movimento: bool,
    pub gera_conta: bool,
    pub saldo_anterior: String,
    /// Período já fechado que cruza com o escolhido ("01/10 a 15/10").
    pub ja_fechado: String,
    #[serde(skip)]
    pub v_vendido: i64,
    #[serde(skip)]
    pub v_comissao: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fechamento {
    pub id: String,
    pub nome: String,
    pub periodo: String,
    pub vendas: i64,
    pub vendido: String,
    pub valor: String,
    pub criado_em: String,
    pub pago: bool,
    pub cancelado: bool,
    /// 10b (C8, dev3.3): a conta a pagar do fechamento ("Ver no A pagar").
    pub conta_pagar_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relatorio {
    pub de: String,
    pub ate: String,
    pub vendedores: Vec<Vendedor>,
    pub total: String,
    pub fechamentos: Vec<Fechamento>,
    /// R3: o período mostrado termina até ontem (só assim dá para fechar).
    pub pode_fechar: bool,
    /// R3: o período "até ontem" que a tela oferece quando este não pode ser fechado.
    pub de_ate_ontem: String,
    pub ontem: String,
}

/// Ontem no fuso do computador, "AAAA-MM-DD".
fn ontem(conn: &Connection) -> Resultado<String> {
    Ok(conn.query_row("SELECT date('now', 'localtime', '-1 day')", [], |l| l.get(0))?)
}

/// R3 (D-AUD-4, decisão do proprietário de 25/11/2026): a comissão fecha só
/// até ontem. Fechando até hoje, uma venda feita depois do fechamento, no
/// mesmo dia, ficava sem comissão para sempre (o dia já estava fechado). Sem
/// data final, vai até ontem; sem data inicial, começa no dia 1º do mês da
/// data final.
fn periodo_para_fechar(conn: &Connection, de: &str, ate: &str) -> Resultado<(String, String)> {
    let ontem = ontem(conn)?;
    let de = fiscal::ler_data(de).map_err(|m| Erro::campo("de", m))?;
    let ate = fiscal::ler_data(ate).map_err(|m| Erro::campo("ate", m))?.unwrap_or_else(|| ontem.clone());
    if ate > ontem {
        return Err(Erro::campo(
            "ate",
            format!(
                "A comissão fecha só até ontem ({}): as vendas de hoje ainda podem entrar. Termine o período ontem \
                 ou antes.",
                fiscal::data_br(&ontem)
            ),
        ));
    }
    let de = de.unwrap_or_else(|| format!("{}-01", &ate[..7]));
    if ate < de {
        return Err(Erro::campo("ate", "A data final é antes da inicial."));
    }
    Ok((de, ate))
}

fn periodo(conn: &Connection, de: &str, ate: &str) -> Resultado<(String, String)> {
    let hoje = fiscal::hoje(conn)?;
    let de = fiscal::ler_data(de).map_err(|m| Erro::campo("de", m))?.unwrap_or_else(|| format!("{}-01", &hoje[..7]));
    let ate = fiscal::ler_data(ate).map_err(|m| Erro::campo("ate", m))?.unwrap_or(hoje);
    if ate < de {
        return Err(Erro::campo("ate", "A data final é antes da inicial."));
    }
    Ok((de, ate))
}

/// R23 (DP-22, decisão do proprietário de 25/11/2026): a devolução `d` feita depois de fechada a comissão da venda `v`
/// (um fechamento ativo que cobre o dia da venda, feito antes da devolução) não muda o período fechado: ela desconta no
/// período em que foi feita. As outras devoluções descontam no período da venda, como sempre. Desfeito o fechamento, a
/// devolução volta ao período da venda.
const DEPOIS_DO_FECHAMENTO: &str = "EXISTS (SELECT 1 FROM comissao_fechamento f
          WHERE f.usuario_id = v.vendedor_id AND f.cancelado_em IS NULL
            AND date(v.criado_em, 'localtime') BETWEEN f.de AND f.ate AND f.criado_em <= d.criado_em)";

// DIN-04 e DIN-12. A operação só gera acerto se entrou num fechamento
// ainda ativo. Para a devolução, importa o dia em que ela foi descontada
// pela R23, que nem sempre é o dia da venda.
const VENDA_FECHADA: &str = "EXISTS (SELECT 1 FROM comissao_fechamento fv
    WHERE fv.usuario_id = v.vendedor_id AND fv.cancelado_em IS NULL
      AND date(v.criado_em, 'localtime') BETWEEN fv.de AND fv.ate
      AND fv.criado_em BETWEEN v.criado_em AND v.cancelado_em)";

fn devolucao_fechada() -> String {
    format!(
        "EXISTS (SELECT 1 FROM comissao_fechamento fd
            WHERE fd.usuario_id = v.vendedor_id AND fd.cancelado_em IS NULL
              AND fd.criado_em BETWEEN d.criado_em AND d.cancelado_em
              AND date(CASE WHEN {DEPOIS_DO_FECHAMENTO} THEN d.criado_em ELSE v.criado_em END,
                       'localtime') BETWEEN fd.de AND fd.ate)"
    )
}

struct Apuracao {
    vendas: i64,
    vendido: i64,
    comissao: i64,
    movimento: bool,
    anterior: i64,
}

/// O saldo do fechamento negativo já inclui os anteriores. Transportá-lo
/// uma única vez, só no período que começa no dia imediatamente seguinte.
fn calcular(conn: &Connection, usuario_id: &str, padrao: Option<i64>, de: &str, ate: &str) -> Resultado<Apuracao> {
    calcular_com_itens(conn, usuario_id, padrao, de, ate, None)
}

fn arredondar(valor: i128) -> i64 {
    numeros::saturar(if valor < 0 { -((-valor + 5000) / 10000) } else { (valor + 5000) / 10000 })
}

const POR_PAGINA: usize = 8;
struct Pagina {
    inicio: usize,
    continua: bool,
    total: usize,
    itens: Vec<serde_json::Value>,
}
impl Pagina {
    fn incluir(&mut self) -> bool {
        let atual = self.total;
        self.total += 1;
        self.continua || (self.inicio..self.inicio.saturating_add(POR_PAGINA)).contains(&atual)
    }
}

struct Referencia {
    data_venda: String,
    ultima_data: String,
    venda: i64,
    data: String,
    descricao: String,
    caixa: String,
    tipo: String,
}

impl Referencia {
    fn ler(l: &rusqlite::Row<'_>, i: usize) -> rusqlite::Result<Self> {
        Ok(Self {
            venda: l.get(i)?,
            data: l.get(i + 1)?,
            descricao: l.get(i + 2)?,
            caixa: l.get(i + 3)?,
            tipo: l.get(i + 4)?,
            data_venda: l.get(i + 5)?,
            ultima_data: l.get(i + 6)?,
        })
    }

    fn detalhe(&self, base: i128, pct: i128, centavos: i64) -> serde_json::Value {
        let mut data = fiscal::data_br(&self.data);
        if self.data != self.ultima_data {
            data.push_str(&format!(" a {}", fiscal::data_br(&self.ultima_data)));
        }
        serde_json::json!({"venda":self.venda,"data":data,"dataVenda":fiscal::data_br(&self.data_venda),"descricao":self.descricao,
            "caixa":self.caixa,"tipo":self.tipo,"base":numeros::escrever_dinheiro(numeros::saturar(base)),
            "percentual":numeros::escrever_percentual(numeros::saturar(pct)),
            "comissao":numeros::escrever_dinheiro(centavos)})
    }
}

/// Cada caixa guardou a parcela que conhecia. Na troca, dois caixas podem
/// ter arredondado para o mesmo lado. Só ao completar a quantidade vendida
/// cabe a diferença entre as parcelas e a base exata. Ao desfazer depois
/// do fechamento, repõe-se também o ajuste, no dia do desfazimento.
fn base_devolvida(
    conn: &Connection,
    item: &str,
    liquido: i64,
    ids: &str,
    estorno: bool,
    origem: Option<&Parcela>,
) -> Resultado<(i64, i64)> {
    if ids == "[]" {
        return Ok((0, 0));
    }
    let selecionadas: std::collections::HashSet<String> = serde_json::from_str(ids)?;
    let fechada = devolucao_fechada();
    let mut consulta = conn.prepare_cached(&format!(
        "WITH linhas AS (
            SELECT di.id,di.quantidade,{BASE_DEVOLVIDA} AS base_comissao,i.quantidade AS vendida,d.criado_em,d.cancelado_em
              FROM devolucao_item di JOIN devolucao d ON d.id=di.devolucao_id
              JOIN venda_item i ON i.id=di.venda_item_id JOIN venda v ON v.id=i.venda_id
             WHERE i.id=?1 AND (d.cancelado_em IS NULL OR {fechada})
         )
         SELECT id,quantidade,base_comissao,vendida,criado_em AS instante,0 AS desfaz FROM linhas
         UNION ALL
         SELECT id,-quantidade,-base_comissao,vendida,cancelado_em,1 FROM linhas WHERE cancelado_em IS NOT NULL
         ORDER BY instante,desfaz,id"
    ))?;
    let mut eventos = consulta.query([item])?;
    let (mut quantidade, mut parcelas, mut ajuste, mut base) = (0, 0, 0, 0);
    let mut acerto = 0;
    while let Some(l) = eventos.next()? {
        let anterior = parcelas + ajuste;
        let valor = l.get::<_, i64>(2)?;
        quantidade = numeros::soma([quantidade, l.get(1)?])?;
        parcelas = numeros::soma([parcelas, valor])?;
        let antes = ajuste;
        ajuste = if quantidade == l.get::<_, i64>(3)? { liquido - parcelas } else { 0 };
        if estorno == l.get::<_, bool>(5)? && selecionadas.contains(&l.get::<_, String>(0)?) {
            base = numeros::soma([base, valor, ajuste, -antes])?;
            if let Some(p) = origem {
                acerto = numeros::soma([acerto, p.restante(anterior), -p.restante(parcelas + ajuste)])?;
            }
        }
    }
    Ok((base, acerto))
}

// A comissão é arredondada uma vez no período. Cada acerto posterior precisa
// devolver exatamente a parcela do item, mesmo se ocorrer em outro mês.
struct Parcela {
    id: String,
    venda: String,
    criada: String,
    fechamento: Option<String>,
    no_filtro: bool,
    total: i64,
    devolvido: i64,
    liquido: i64,
    base: i64,
    pct: i128,
    referencia: Option<Referencia>,
    cheia: i64,
    centavos: i64,
}

impl Parcela {
    fn restante(&self, devolvido: i64) -> i64 {
        let restante = (self.liquido - devolvido).max(0);
        if restante == 0 {
            0
        } else if restante == self.base {
            self.centavos
        } else if restante >= self.liquido {
            self.cheia
        } else {
            // Acertar pela diferença acumulada, sem arredondar cada entrega.
            arredondar(i128::from(restante) * self.pct).min(self.cheia)
        }
    }
}

fn repartir_centavos(linhas: &mut [Parcela], devolucoes: bool) {
    let mut fracoes = Vec::new();
    let mut soma = 0_i128;
    let mut inteiros = 0;
    let mut liquido = 0_i128;
    for (n, p) in linhas.iter_mut().enumerate() {
        let exato = i128::from(if devolucoes { p.liquido - p.base } else { p.base }) * p.pct;
        if devolucoes {
            liquido += i128::from(p.base) * p.pct;
        }
        let parte = numeros::saturar(exato / 10_000);
        soma += exato;
        inteiros += i128::from(parte);
        if devolucoes {
            p.cheia = p.centavos + parte
        } else {
            p.centavos = parte
        }
        if exato % 10_000 != 0 {
            fracoes.push((exato % 10_000, n));
        }
    }
    // No segundo rateio só as linhas que foram devolvidas participam.
    // Restaurar todas elas recompõe a diferença entre os dois totais,
    // sem tirar um centavo de outra linha que não participou do acerto.
    let sobra = i128::from(arredondar(liquido + soma)) - i128::from(arredondar(liquido)) - inteiros;
    if sobra == 0 {
        return;
    }
    // Em empate vale a primeira venda e dentro dela a ordem da linha.
    fracoes.sort_unstable_by_key(|&(r, n)| (std::cmp::Reverse(r * sobra.signum()), &linhas[n].criada, n));
    for (_, n) in fracoes.into_iter().take(sobra.unsigned_abs() as usize) {
        let p = &mut linhas[n];
        let parcela = if devolucoes { &mut p.cheia } else { &mut p.centavos };
        *parcela += sobra.signum() as i64;
    }
}

fn parcelas_vendidas(
    conn: &Connection,
    usuario_id: &str,
    padrao: Option<i64>,
    de: &str,
    ate: &str,
    mut itens: Option<&mut Pagina>,
) -> Resultado<Vec<Parcela>> {
    let conta_venda = format!("(v.situacao = 'concluida' OR (v.situacao = 'cancelada' AND {VENDA_FECHADA}))");
    let fechada = devolucao_fechada();
    let conta_devolucao = format!("(d.cancelado_em IS NULL OR {fechada})");
    let mut c = conn.prepare_cached(&format!(
        "SELECT v.id, i.id,
                v.total, i.total, COALESCE(i.comissao,f.taxa_padrao),
                (SELECT json_group_array(di.id) FROM devolucao_item di JOIN devolucao d ON d.id = di.devolucao_id
                           WHERE di.venda_item_id = i.id AND {conta_devolucao} AND NOT {DEPOIS_DO_FECHAMENTO}),
                COALESCE((SELECT SUM(di.valor) FROM devolucao_item di JOIN devolucao d ON d.id = di.devolucao_id
                           WHERE di.venda_item_id = i.id AND {conta_devolucao} AND NOT {DEPOIS_DO_FECHAMENTO}), 0),
                v.numero, date(v.criado_em,'localtime'), i.descricao, v.caixa_nome, 'Venda', date(v.criado_em,'localtime'), date(v.criado_em,'localtime'), v.desconto>0, v.criado_em,
                f.id, date(v.criado_em, 'localtime') BETWEEN ?2 AND ?3
           FROM venda v JOIN venda_item i ON i.venda_id = v.id
           LEFT JOIN comissao_fechamento f ON f.id=(
               SELECT x.id FROM comissao_fechamento x WHERE x.usuario_id=v.vendedor_id AND x.cancelado_em IS NULL
                 AND x.de<=?3 AND x.ate>=?2 AND date(v.criado_em,'localtime') BETWEEN x.de AND x.ate
               ORDER BY x.criado_em,x.id LIMIT 1)
          WHERE v.tipo = 'venda' AND {conta_venda} AND v.vendedor_id = ?1
            AND (date(v.criado_em, 'localtime') BETWEEN ?2 AND ?3 OR f.id IS NOT NULL)
          ORDER BY v.criado_em DESC, v.id, i.ordem, i.id"
    ))?;
    #[allow(clippy::type_complexity)]
    let linhas: Vec<(
        String,
        String,
        i64,
        i64,
        Option<i64>,
        String,
        i64,
        Option<Referencia>,
        bool,
        String,
        Option<String>,
        bool,
    )> = c
        .query_map(params![usuario_id, de, ate], |l| {
            Ok((
                l.get(0)?,
                l.get(1)?,
                l.get(2)?,
                l.get(3)?,
                l.get(4)?,
                l.get(5)?,
                l.get(6)?,
                (l.get::<_, bool>(17)? && itens.as_deref_mut().is_some_and(Pagina::incluir))
                    .then(|| Referencia::ler(l, 7))
                    .transpose()?,
                l.get(14)?,
                l.get(15)?,
                l.get(16)?,
                l.get(17)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    // Cada venda com desconto é repartida uma única vez, mesmo se apenas
    // uma das suas linhas aparecer nos acertos deste período.
    let mut valores = std::collections::HashMap::new();
    let mut valor_item = |venda: &str, id: &str| -> Resultado<i64> {
        if !valores.contains_key(id) {
            valores.extend(super::rateio::valores_dos_itens(conn, venda)?);
        }
        let &(_, liquido) = valores.get(id).ok_or_else(|| Erro::NaoEncontrado("Item da venda".into()))?;
        Ok(liquido)
    };
    let mut partes = Vec::with_capacity(linhas.len());
    for (venda, id, total, item, pct, ids, devolvido, referencia, desconto, criada, fechamento, no_filtro) in linhas {
        let liquido = if desconto { valor_item(&venda, &id)? } else { item };
        let base = liquido - base_devolvida(conn, &id, liquido, &ids, false, None)?.0;
        partes.push(Parcela {
            id,
            venda,
            criada,
            fechamento,
            no_filtro,
            total,
            devolvido,
            liquido,
            base,
            pct: pct.or(padrao).unwrap_or(0) as i128,
            referencia,
            cheia: 0,
            centavos: 0,
        });
    }
    // Uma consulta de um dia também precisa da fração das outras
    // linhas do mesmo fechamento. Só paginar e exibir o intervalo pedido.
    for grupo in partes.chunk_by_mut(|a, b| a.fechamento == b.fechamento) {
        repartir_centavos(grupo, false);
        if grupo.iter().any(|p| p.base != p.liquido) {
            repartir_centavos(grupo, true);
        } else {
            for p in grupo {
                p.cheia = p.centavos;
            }
        }
    }
    partes.retain(|p| p.no_filtro);
    Ok(partes)
}

// O detalhamento acompanha as mesmas parcelas do cálculo. O Financeiro
// continua somando sem precisar montar nem guardar os cartões da consulta.
fn calcular_com_itens(
    conn: &Connection,
    usuario_id: &str,
    padrao: Option<i64>,
    de: &str,
    ate: &str,
    mut itens: Option<&mut Pagina>,
) -> Resultado<Apuracao> {
    let conta_venda = format!("(v.situacao = 'concluida' OR (v.situacao = 'cancelada' AND {VENDA_FECHADA}))");
    let fechada = devolucao_fechada();
    let conta_devolucao = format!("(d.cancelado_em IS NULL OR {fechada})");
    let linhas = parcelas_vendidas(conn, usuario_id, padrao, de, ate, itens.as_deref_mut())?;
    let mut vendas = std::collections::BTreeSet::new();
    let (mut vendido, mut comissao) = (0_i64, 0_i64);
    for p in &linhas {
        if vendas.insert(p.venda.as_str()) {
            vendido += p.total;
        }
        vendido -= p.devolvido;
        comissao = numeros::soma([comissao, p.centavos])?;
        if let (Some(refe), Some(lista)) = (&p.referencia, itens.as_mut()) {
            lista.itens.push(refe.detalhe(i128::from(p.base), p.pct, p.centavos));
        }
    }
    // R23: as devoluções feitas neste período de vendas cuja comissão já estava fechada: descontam aqui.
    let mut d = conn.prepare_cached(&format!(
        "SELECT v.id, i.id, i.comissao,
                json_group_array(di.id), SUM(di.valor), v.numero, MIN(date(d.criado_em,'localtime')), i.descricao, v.caixa_nome, 'Devolução', date(v.criado_em,'localtime'), MAX(date(d.criado_em,'localtime')),0
           FROM devolucao_item di JOIN devolucao d ON d.id = di.devolucao_id
           JOIN venda_item i ON i.id = di.venda_item_id JOIN venda v ON v.id = i.venda_id
          WHERE {conta_devolucao} AND v.tipo = 'venda' AND {conta_venda} AND v.vendedor_id = ?1
            AND date(d.criado_em, 'localtime') BETWEEN ?2 AND ?3 AND {DEPOIS_DO_FECHAMENTO}
          GROUP BY i.id
          UNION ALL
         SELECT v.id, i.id, i.comissao,
                json_group_array(di.id), -SUM(di.valor), v.numero, MIN(date(d.cancelado_em,'localtime')), i.descricao, v.caixa_nome, 'Devolução desfeita', date(v.criado_em,'localtime'), MAX(date(d.cancelado_em,'localtime')),1
           FROM devolucao_item di JOIN devolucao d ON d.id = di.devolucao_id
           JOIN venda_item i ON i.id = di.venda_item_id JOIN venda v ON v.id = i.venda_id
          WHERE v.tipo = 'venda' AND v.vendedor_id = ?1 AND {conta_venda}
            AND date(d.cancelado_em, 'localtime') BETWEEN ?2 AND ?3 AND {fechada}
          GROUP BY i.id
          UNION ALL
         SELECT v.id, i.id, i.comissao,
                NULL, CASE WHEN i.ordem = (SELECT MIN(ii.ordem) FROM venda_item ii WHERE ii.venda_id = v.id)
                              THEN v.total ELSE 0 END, v.numero, date(v.cancelado_em,'localtime'), i.descricao, v.caixa_nome, 'Cancelamento', date(v.criado_em,'localtime'), date(v.cancelado_em,'localtime'),0
           FROM venda v JOIN venda_item i ON i.venda_id = v.id
          WHERE v.tipo = 'venda' AND v.situacao = 'cancelada' AND v.vendedor_id = ?1
            AND date(v.cancelado_em, 'localtime') BETWEEN ?2 AND ?3 AND {VENDA_FECHADA}
          GROUP BY i.id"
    ))?;
    #[allow(clippy::type_complexity)]
    let devolvidas: Vec<(String, String, Option<i64>, Option<String>, i64, Option<Referencia>, bool)> = d
        .query_map(params![usuario_id, de, ate], |l| {
            Ok((
                l.get(0)?,
                l.get(1)?,
                l.get(2)?,
                l.get(3)?,
                l.get(4)?,
                itens.as_deref_mut().is_some_and(Pagina::incluir).then(|| Referencia::ler(l, 5)).transpose()?,
                l.get(12)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let movimento = !vendas.is_empty() || !devolvidas.is_empty();
    // Só recarregar fechamentos de origem tocados pelos acertos. Cada
    // período entra no mapa uma vez, sem alterar o registro fechado.
    let mut origens = std::collections::HashMap::new();
    for (venda, id, _, ids, devolvido, referencia, estorno) in &devolvidas {
        vendido -= devolvido;
        if !origens.contains_key(id) {
            let (inicio, fim): (String, String) = conn.query_row(
                "SELECT f.de, f.ate FROM comissao_fechamento f JOIN venda v ON v.vendedor_id=f.usuario_id
                 WHERE v.id=?1 AND f.cancelado_em IS NULL
                   AND date(v.criado_em,'localtime') BETWEEN f.de AND f.ate
                 ORDER BY f.criado_em, f.id LIMIT 1",
                [venda],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )?;
            for p in parcelas_vendidas(conn, usuario_id, padrao, &inicio, &fim, None)? {
                origens.insert(p.id.clone(), p);
            }
        }
        let p = origens.get(id).ok_or_else(|| Erro::NaoEncontrado("Item do fechamento".into()))?;
        let (base, acerto) = match ids {
            Some(ids) => base_devolvida(conn, id, p.liquido, ids, *estorno, Some(p))?,
            None => (p.liquido, p.cheia),
        };
        comissao = numeros::soma([comissao, -acerto])?;
        if let (Some(refe), Some(lista)) = (referencia, itens.as_mut()) {
            lista.itens.push(refe.detalhe(-i128::from(base), p.pct, -acerto));
        }
    }
    let anterior: i64 = conn
        .query_row(
            "SELECT valor FROM comissao_fechamento WHERE usuario_id = ?1 AND cancelado_em IS NULL
              AND ate = date(?2, '-1 day') AND valor < 0",
            params![usuario_id, de],
            |l| l.get(0),
        )
        .optional()?
        .unwrap_or(0);
    Ok(Apuracao {
        vendas: vendas.len() as i64,
        vendido,
        comissao: numeros::soma([comissao, anterior])?,
        movimento: movimento || anterior != 0,
        anterior,
    })
}

/// Antes de fechar: as devoluções que descontam neste período (as mesmas de [`calcular`]) chegaram inteiras. A troca de
/// dados traz a devolução antes dos itens; com uma pela metade, a comissão sairia sem o desconto, ficaria gravada assim
/// numa conta a pagar, e o desconto não voltaria em período nenhum (a devolução é de antes do fechamento).
fn exigir_devolucoes_inteiras(
    conn: &Connection,
    vendedor_id: &str,
    de: &str,
    ate: &str,
    reabrindo: bool,
) -> Resultado<()> {
    let achada: Option<(i64, String, String, String, String)> = conn
        .query_row(
            &format!(
                "SELECT numero, caixa_nome, venda, dia_venda, dia FROM (
                    SELECT d.numero, d.caixa_nome, v.numero || ' · ' || v.caixa_nome AS venda,
                           date(v.criado_em, 'localtime') AS dia_venda,
                           CASE WHEN {DEPOIS_DO_FECHAMENTO} THEN date(d.criado_em, 'localtime')
                                ELSE date(v.criado_em, 'localtime') END AS dia
                      FROM devolucao d JOIN venda v ON v.id = d.venda_id
                     WHERE d.cancelado_em IS NULL AND v.tipo = 'venda' AND v.situacao = 'concluida'
                       AND v.vendedor_id = ?1 AND d.id IN ({}))
                  WHERE dia BETWEEN ?2 AND ?3 OR (?4 AND dia_venda BETWEEN ?2 AND ?3) ORDER BY dia LIMIT 1",
                crate::sync::DEVOLUCOES_PELA_METADE
            ),
            params![vendedor_id, de, ate, reabrindo],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
        )
        .optional()?;
    let Some((numero, caixa, venda, dia_venda, dia)) = achada else { return Ok(()) };
    if reabrindo {
        return Err(Erro::validacao(format!(
            "A devolução {numero} ({caixa}), da venda {venda}, de {}, ainda está chegando. \
             O fechamento continua ativo. Aguarde a troca de dados e tente de novo.",
            fiscal::data_br(&dia_venda)
        )));
    }
    Err(Erro::validacao(format!(
        "A devolução {numero} ({caixa}), da venda {venda}, de {}, ainda está chegando de outro computador, e a comissão \
         sairia errada. Nada foi fechado. Deixe os computadores ligados na mesma rede e tente de novo daqui a pouco, ou \
         feche um período sem o dia {}.",
        fiscal::data_br(&dia_venda),
        fiscal::data_br(&dia)
    )))
}

/// O mesmo com as devoluções que a troca de dados ainda guarda sem mostrar, porque não chegaram inteiras ou não puderam
/// entrar (`sync::chegadas`): a comissão sairia sem o desconto delas. As das vendas do período, e as que foram feitas nele
/// de uma venda cuja comissão já fechou (na dúvida de quando, contam).
fn exigir_devolucoes_que_chegam(
    conn: &Connection,
    vendedor_id: &str,
    de: &str,
    ate: &str,
    reabrindo: bool,
) -> Resultado<()> {
    use crate::sync::Chegada;
    let resultado = if reabrindo { "O fechamento continua ativo." } else { "Nada foi fechado." };
    // A reserva do desfazimento está no id da devolução, não no da venda.
    // Depois de fechar a venda, o desconto cai no período em que houve a devolução.
    let mut devolvidas = conn.prepare_cached(&format!(
        "SELECT d.id, v.numero || ' · ' || v.caixa_nome, date(v.criado_em, 'localtime')
           FROM devolucao d JOIN venda v ON v.id=d.venda_id
          WHERE v.vendedor_id=?1 AND v.tipo='venda' AND v.situacao='concluida' AND d.cancelado_em IS NULL
            AND date(d.criado_em, 'localtime') BETWEEN ?2 AND ?3 AND {DEPOIS_DO_FECHAMENTO}
            AND EXISTS (SELECT 1 FROM trabalho_conclusao c
                         WHERE c.id >= 'doc-' || d.id || '-' AND c.id < 'doc-' || d.id || '-~')
          ORDER BY d.criado_em, d.id"
    ))?;
    let mut linhas = devolvidas.query(params![vendedor_id, de, ate])?;
    while let Some(l) = linhas.next()? {
        if let Some(aviso) = crate::devolucoes::DESFEITA_DA_VENDA.aviso(conn, &l.get::<_, String>(0)?)? {
            let numero: String = l.get(1)?;
            return Err(Erro::validacao(format!(
                "Por causa da venda {numero}, de {}, a comissão sairia errada. {resultado} {aviso}",
                fiscal::data_br(&l.get::<_, String>(2)?)
            )));
        }
    }
    let vendas: Vec<(String, String, String)> = conn
        .prepare(
            "SELECT id, numero, dia FROM (
                SELECT v.id, v.numero || ' · ' || v.caixa_nome AS numero, v.vendedor_id,
                       date(v.criado_em, 'localtime') AS dia FROM venda v
                 WHERE v.tipo = 'venda' AND v.situacao = 'concluida' AND v.vendedor_id = ?1) x
              WHERE (dia BETWEEN ?2 AND ?3
                     OR EXISTS (SELECT 1 FROM comissao_fechamento f WHERE f.usuario_id = x.vendedor_id
                                 AND f.cancelado_em IS NULL AND x.dia BETWEEN f.de AND f.ate))
                AND EXISTS (SELECT 1 FROM trabalho_conclusao c
                             WHERE c.id >= 'doc-' || x.id || '-' AND c.id < 'doc-' || x.id || '-~')
              ORDER BY dia",
        )?
        .query_map(params![vendedor_id, de, ate], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (venda, numero, dia) in vendas {
        // A venda que está sendo cancelada, ou com uma devolução que está sendo desfeita, também muda a comissão do período.
        if (de..=ate).contains(&dia.as_str()) {
            let cancelada = crate::devolucoes::JA_CANCELADA.aviso(conn, &venda)?;
            let aviso =
                cancelada.map_or_else(|| crate::devolucoes::desfeita_em_outro(conn, &venda), |a| Ok(Some(a)))?;
            if let Some(aviso) = aviso {
                return Err(Erro::validacao(format!(
                    "Por causa da venda {numero}, de {}, a comissão sairia errada. {resultado} {aviso}",
                    fiscal::data_br(&dia)
                )));
            }
        }
        for crate::sync::Feita { operacao: op, comando, chegada } in crate::sync::chegadas(conn, &venda)? {
            if comando != "devolucao_gravar" || matches!(chegada, Chegada::Nada | Chegada::Arquivada | Chegada::Entrou)
            {
                continue;
            }
            if !(de..=ate).contains(&dia.as_str()) {
                let feitas = crate::sync::guardadas(conn, &op, "devolucao")?;
                let fora = |d: &serde_json::Value| -> Resultado<bool> {
                    Ok(conn
                        .query_row(
                            "SELECT date(?1, 'localtime') NOT BETWEEN ?2 AND ?3",
                            params![d["criado_em"].as_str(), de, ate],
                            |l| l.get::<_, Option<bool>>(0),
                        )?
                        .unwrap_or(false))
                };
                if !feitas.is_empty() && feitas.iter().map(fora).collect::<Resultado<Vec<_>>>()?.into_iter().all(|x| x)
                {
                    continue;
                }
            }
            let onde =
                format!("Uma devolução da venda {numero}, de {}, feita em outro computador,", fiscal::data_br(&dia));
            return Err(Erro::validacao(match chegada {
                Chegada::Chegando => format!(
                    "{onde} ainda está chegando, e a comissão sairia errada. {resultado} Deixe os computadores \
                     ligados na mesma rede e tente de novo daqui a pouco."
                ),
                Chegada::NaoEntrou if reabrindo => format!(
                    "{onde} não pôde entrar aqui. {resultado} O gerente pode conferir em Configurações › \
                     Simultaneidade › Caixas, em Pendências da troca de dados."
                ),
                Chegada::NaoEntrou => format!(
                    "{onde} não pôde entrar aqui, e a comissão sairia errada. Nada foi fechado. Nos outros computadores \
                     ela vale: feche esta comissão por lá."
                ),
                _ => format!(
                    "{onde} ainda não entrou inteira aqui, e a comissão sairia errada. {resultado} O gerente vê o \
                     que fazer em Configurações › Simultaneidade › Caixas, em Pendências da troca de dados."
                ),
            }));
        }
    }
    Ok(())
}

/// O fechamento que já cobre o período: (id, de, até).
fn ja_fechado(conn: &Connection, usuario_id: &str, de: &str, ate: &str) -> Resultado<Option<(String, String, String)>> {
    Ok(conn
        .query_row(
            "SELECT id, de, ate FROM comissao_fechamento
              WHERE usuario_id = ?1 AND cancelado_em IS NULL AND de <= ?3 AND ate >= ?2 LIMIT 1",
            params![usuario_id, de, ate],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?)
}

fn curto(d: &str) -> String {
    let b = fiscal::data_br(d);
    b.get(..5).unwrap_or(&b).to_string()
}

pub fn relatorio(conn: &Connection, de: &str, ate: &str) -> Resultado<Relatorio> {
    relatorio_de(conn, de, ate, None)
}

fn relatorio_de(conn: &Connection, de: &str, ate: &str, apenas: Option<&str>) -> Resultado<Relatorio> {
    let (de, ate) = periodo(conn, de, ate)?;
    let mut c = conn.prepare(
        // B3 da revisão (R23): também quem só tem, no período, devolução a descontar (de venda de outro período).
        &format!(
            "SELECT u.id, u.nome, u.comissao FROM usuario u
          WHERE (?3 IS NULL OR u.id = ?3 OR u.id IN (SELECT anterior FROM usuario_vinculo WHERE principal=?3))
            AND (u.ativo = 1 OR EXISTS (SELECT 1 FROM venda v WHERE v.vendedor_id = u.id
                                        AND date(v.criado_em, 'localtime') BETWEEN ?1 AND ?2)
             OR EXISTS (SELECT 1 FROM comissao_fechamento f WHERE f.usuario_id = u.id AND f.cancelado_em IS NULL
                          AND f.valor < 0 AND f.ate = date(?1, '-1 day'))
             OR EXISTS (SELECT 1 FROM venda v WHERE v.vendedor_id = u.id AND v.situacao = 'cancelada'
                          AND date(v.cancelado_em, 'localtime') BETWEEN ?1 AND ?2 AND {VENDA_FECHADA})
             OR EXISTS (SELECT 1 FROM devolucao d JOIN devolucao_item di ON di.devolucao_id = d.id
                          JOIN venda_item i ON i.id = di.venda_item_id JOIN venda v ON v.id = i.venda_id
                         WHERE v.vendedor_id = u.id AND (d.cancelado_em IS NULL OR {})
                           AND (date(d.criado_em, 'localtime') BETWEEN ?1 AND ?2
                             OR date(d.cancelado_em, 'localtime') BETWEEN ?1 AND ?2)))
          ORDER BY u.nome COLLATE NOCASE",
            devolucao_fechada()
        ),
    )?;
    let usuarios: Vec<(String, String, Option<i64>)> =
        c.query_map(params![de, ate, apenas], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?.collect::<Result<_, _>>()?;
    // 017 (T008; v2.1, N-7): o nome de quem saiu pode estar com outro cadastro: a lista diz qual é qual.
    let sairam = substituta::quem_saiu(conn);
    let mut vendedores = Vec::new();
    let mut total = 0;
    for (id, nome, padrao) in usuarios {
        let Apuracao { vendas, vendido, comissao, movimento, anterior } = calcular(conn, &id, padrao, &de, &ate)?;
        let fechado = ja_fechado(conn, &id, &de, &ate)?
            .map(|(_, a, b)| format!("{} a {}", curto(&a), curto(&b)))
            .unwrap_or_default();
        total += comissao;
        vendedores.push(Vendedor {
            nome: substituta::nome_na_lista(&nome, sairam.contains(&id)),
            usuario_id: id,
            percentual: padrao.map(numeros::escrever_percentual).unwrap_or_default(),
            vendas,
            vendido: numeros::escrever_dinheiro(vendido),
            comissao: numeros::escrever_dinheiro(comissao),
            tem_movimento: movimento,
            gera_conta: comissao > 0,
            saldo_anterior: if anterior < 0 { numeros::escrever_dinheiro(anterior) } else { String::new() },
            ja_fechado: fechado,
            v_vendido: vendido,
            v_comissao: comissao,
        });
    }
    let mut c = conn.prepare(
        "SELECT f.id, u.nome, f.de, f.ate, f.vendas, f.total_vendido, f.valor, f.criado_em,
                COALESCE((SELECT pago > 0 FROM conta_pagar_saldo WHERE id = f.conta_pagar_id), 0),
                f.cancelado_em IS NOT NULL, COALESCE(f.conta_pagar_id, ''), f.usuario_id
           FROM comissao_fechamento f JOIN usuario u ON u.id = f.usuario_id
          WHERE (?1 IS NULL OR f.usuario_id = ?1 OR f.usuario_id IN (SELECT anterior FROM usuario_vinculo WHERE principal=?1))
          ORDER BY f.criado_em DESC LIMIT 30",
    )?;
    let fechamentos: Vec<Fechamento> = c
        .query_map([apenas], |l| {
            let de: String = l.get(2)?;
            let ate: String = l.get(3)?;
            Ok(Fechamento {
                id: l.get(0)?,
                nome: substituta::nome_na_lista(&l.get::<_, String>(1)?, sairam.contains(&l.get::<_, String>(11)?)),
                periodo: format!("{} a {}", fiscal::data_br(&de), fiscal::data_br(&ate)),
                vendas: l.get(4)?,
                vendido: numeros::escrever_dinheiro(l.get(5)?),
                valor: numeros::escrever_dinheiro(l.get(6)?),
                criado_em: l.get(7)?,
                pago: l.get(8)?,
                cancelado: l.get(9)?,
                conta_pagar_id: l.get(10)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut fechamentos = fechamentos;
    for f in &mut fechamentos {
        f.criado_em = fiscal::data_local_br(conn, &f.criado_em)?;
    }
    let ontem = ontem(conn)?;
    let de_ate_ontem = if de <= ontem { de.clone() } else { format!("{}-01", &ontem[..7]) };
    Ok(Relatorio {
        de: fiscal::data_br(&de),
        ate: fiscal::data_br(&ate),
        vendedores,
        total: numeros::escrever_dinheiro(total),
        fechamentos,
        pode_fechar: ate <= ontem,
        de_ate_ontem: fiscal::data_br(&de_ate_ontem),
        ontem: fiscal::data_br(&ontem),
    })
}

/// Fecha a comissão. Devolve o id da conta a pagar ou vazio se não há valor a pagar.
pub fn fechar(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    vendedor_id: &str,
    de: &str,
    ate: &str,
    vencimento: &str,
) -> Resultado<String> {
    let (de, ate) = periodo_para_fechar(conn, de, ate)?;
    let (nome, padrao): (String, Option<i64>) = conn
        .query_row("SELECT nome, comissao FROM usuario WHERE id = ?1", [vendedor_id], |l| Ok((l.get(0)?, l.get(1)?)))
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Vendedor".into()))?;
    if let Some((id, a, b)) = ja_fechado(conn, vendedor_id, &de, &ate)? {
        // 10b (C8): a recusa diz qual fechamento já cobre o período (a tela o mostra destacado).
        return Err(Erro::campo(
            &format!("fechamento:{id}"),
            format!(
                "A comissão de {nome} já foi fechada de {} a {}. Escolha outro período.",
                fiscal::data_br(&a),
                fiscal::data_br(&b)
            ),
        ));
    }
    crate::sync::exigir_vendas_inteiras(conn, dispositivo, vendedor_id, &de, &ate, false)?;
    exigir_devolucoes_inteiras(conn, vendedor_id, &de, &ate, false)?;
    exigir_devolucoes_que_chegam(conn, vendedor_id, &de, &ate, false)?;
    let inicio_pendente: Option<String> = conn
        .query_row(
            "SELECT date(f.ate, '+1 day') FROM comissao_fechamento f
              WHERE f.usuario_id = ?1 AND f.cancelado_em IS NULL AND f.valor < 0 AND f.ate < ?2
                AND NOT EXISTS (SELECT 1 FROM comissao_fechamento g WHERE g.usuario_id = f.usuario_id
                                 AND g.cancelado_em IS NULL AND g.de = date(f.ate, '+1 day'))
              ORDER BY f.ate LIMIT 1",
            params![vendedor_id, de],
            |l| l.get(0),
        )
        .optional()?;
    if let Some(inicio) = inicio_pendente.filter(|inicio| inicio != &de) {
        return Err(Erro::campo(
            "de",
            format!("Há saldo negativo de comissão. Comece o período em {}.", fiscal::data_br(&inicio)),
        ));
    }
    // Uma devolução de fevereiro pode dividir um centavo com a de março.
    // Fechar só a segunda deixaria o acerto da primeira sem período.
    let (inicio, fim): (Option<String>, String) = conn.query_row(
        "SELECT date(MAX(ate),'+1 day'),date(?2,'-1 day') FROM comissao_fechamento
         WHERE usuario_id=?1 AND cancelado_em IS NULL AND ate<?2",
        params![vendedor_id, de],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?;
    if let Some(inicio) = inicio.filter(|s| s <= &fim) {
        if calcular(conn, vendedor_id, padrao, &inicio, &fim)?.movimento {
            return Err(Erro::campo(
                "de",
                format!("Há comissão em aberto. Comece o período em {}.", fiscal::data_br(&inicio)),
            ));
        }
    }
    let Apuracao { vendas, vendido, comissao, movimento, .. } = calcular(conn, vendedor_id, padrao, &de, &ate)?;
    if comissao < 0 {
        exigir_sem_posterior(conn, vendedor_id, &ate)?;
    }
    if !movimento {
        return Err(Erro::validacao(format!("{nome} não tem comissão neste período.")));
    }
    let conta = if comissao > 0 {
        Some(
            pagar::lancar(
                conn,
                dispositivo,
                usuario_id,
                &pagar::LancamentoEntrada {
                    categoria_id: "cat-comissoes".into(),
                    descricao: format!("Comissão de {nome} · {} a {}", curto(&de), curto(&ate)),
                    valor: numeros::escrever_dinheiro(comissao),
                    parcelas: 1,
                    primeiro_vencimento: vencimento.to_string(),
                    // A comissão é despesa do mês em que o período fecha (DRE).
                    competencia: ate.chars().take(7).collect(),
                    ..Default::default()
                },
            )?
            .remove(0),
        )
    } else {
        None
    };
    conn.execute(
        "INSERT INTO comissao_fechamento (id, usuario_id, de, ate, vendas, total_vendido, valor, conta_pagar_id, criado_em, criado_por, dispositivo, taxa_padrao)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![tempo::novo_id(), vendedor_id, de, ate, vendas, vendido, comissao, conta, tempo::agora(), usuario_id, dispositivo, padrao.unwrap_or(0)],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "comissao.fechar",
        "usuario",
        vendedor_id,
        &[format!(
            "{} a {}: {vendas} vendas, R$ {} vendido, comissão R$ {}",
            fiscal::data_br(&de),
            fiscal::data_br(&ate),
            numeros::escrever_dinheiro(vendido),
            numeros::escrever_dinheiro(comissao)
        )],
    )?;
    Ok(conta.unwrap_or_default())
}

fn exigir_sem_posterior(conn: &Connection, vendedor: &str, ate: &str) -> Resultado<()> {
    let posterior: Option<(String, String)> = conn
        .query_row(
            "SELECT de, ate FROM comissao_fechamento WHERE usuario_id = ?1 AND cancelado_em IS NULL
              AND de > ?2 ORDER BY ate DESC LIMIT 1",
            params![vendedor, ate],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )
        .optional()?;
    if let Some((a, b)) = posterior {
        return Err(Erro::validacao(format!(
            "Há uma comissão fechada depois desta. Desfaça antes o fechamento de {} a {}.",
            fiscal::data_br(&a),
            fiscal::data_br(&b)
        )));
    }
    Ok(())
}

/// Desfaz um fechamento (a conta a pagar sai, se não foi paga).
pub fn reabrir(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str) -> Resultado<()> {
    #[allow(clippy::type_complexity)]
    let (conta, cancelado, vendedor_id, de, ate, valor): (
        Option<String>,
        Option<String>,
        String,
        String,
        String,
        i64,
    ) = conn
        .query_row(
            "SELECT conta_pagar_id, cancelado_em, usuario_id, de, ate, valor FROM comissao_fechamento WHERE id = ?1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Fechamento".into()))?;
    if cancelado.is_some() {
        return Err(Erro::validacao("Este fechamento já foi desfeito."));
    }
    // A ordem de reabertura vale também para um período positivo ou zerado.
    // Dois períodos podem dividir o acerto da mesma venda.
    exigir_sem_posterior(conn, &vendedor_id, &ate)?;
    // Ao reabrir, as devoluções posteriores voltam ao período original. Conferir também
    // as que ainda não entraram inteiras, antes de desfazer a conta a pagar.
    crate::sync::exigir_vendas_inteiras(conn, dispositivo, &vendedor_id, &de, &ate, true)?;
    exigir_devolucoes_inteiras(conn, &vendedor_id, &de, &ate, true)?;
    exigir_devolucoes_que_chegam(conn, &vendedor_id, &de, &ate, true)?;
    // N7. A disputa pode atingir a venda original ou o acerto de um período já fechado.
    // O registro guarda a chave como lista. O aviso da operação repetida guarda o id direto.
    let cancelamento_em_disputa: bool = conn.query_row(
        &format!(
            "SELECT EXISTS (
                SELECT 1 FROM sync_conflito c
                JOIN venda v ON v.id = CASE c.tipo
                    WHEN 'registro' THEN json_extract(c.chave, '$[0]')
                    ELSE c.chave END
                WHERE c.tabela = 'venda' AND c.resolvido_em IS NULL
                  AND (c.tipo = 'cancelamento_repetido' OR
                       (c.tipo = 'registro' AND json_extract(c.dados_perdeu, '$.situacao') = 'cancelada'))
                  AND v.tipo = 'venda' AND v.situacao = 'cancelada' AND v.vendedor_id = ?1
                  AND (date(v.criado_em, 'localtime') BETWEEN ?2 AND ?3
                    OR ({VENDA_FECHADA} AND (date(v.cancelado_em, 'localtime') BETWEEN ?2 AND ?3
                       OR date(json_extract(c.dados_perdeu, '$.cancelado_em'), 'localtime') BETWEEN ?2 AND ?3))))"
        ),
        params![vendedor_id, de, ate],
        |l| l.get(0),
    )?;
    if cancelamento_em_disputa {
        return Err(Erro::validacao(
            "Há um cancelamento de venda para conferir em Assistente de XML › Duplicatas. \
             Confira antes de desfazer a comissão. O fechamento continua ativo.",
        ));
    }
    // B3 da revisão (R23): uma devolução de venda deste período, feita depois deste fechamento, já foi descontada
    // por um fechamento mais novo, ainda ativo. Desfazer este a faria voltar para cá e descontar duas vezes: primeiro
    // desfaz-se o mais novo.
    let mais_novo: Option<(String, String)> = conn
        .query_row(
            &format!(
                "SELECT f2.de, f2.ate FROM comissao_fechamento f
               JOIN venda v ON v.vendedor_id = f.usuario_id AND v.tipo = 'venda'
                AND date(v.criado_em, 'localtime') BETWEEN f.de AND f.ate
               JOIN venda_item i ON i.venda_id = v.id
               JOIN devolucao_item di ON di.venda_item_id = i.id
               JOIN devolucao d ON d.id = di.devolucao_id AND f.criado_em <= d.criado_em
               JOIN comissao_fechamento f2 ON f2.usuario_id = f.usuario_id AND f2.id <> f.id AND f2.cancelado_em IS NULL
                AND date(d.criado_em, 'localtime') BETWEEN f2.de AND f2.ate AND d.criado_em <= f2.criado_em
              WHERE f.id = ?1 AND (d.cancelado_em IS NULL OR d.cancelado_em >= f2.criado_em)
              UNION ALL
             SELECT f2.de, f2.ate FROM comissao_fechamento f
               JOIN venda v ON v.vendedor_id = f.usuario_id AND v.tipo = 'venda' AND v.situacao = 'cancelada'
                AND date(v.criado_em, 'localtime') BETWEEN f.de AND f.ate
               JOIN comissao_fechamento f2 ON f2.usuario_id = f.usuario_id AND f2.id <> f.id AND f2.cancelado_em IS NULL
                AND date(v.cancelado_em, 'localtime') BETWEEN f2.de AND f2.ate
              WHERE f.id = ?1 AND v.cancelado_em BETWEEN f.criado_em AND f2.criado_em
              UNION ALL
             SELECT f2.de, f2.ate FROM comissao_fechamento f
               JOIN venda v ON v.vendedor_id = f.usuario_id AND v.tipo = 'venda'
               JOIN devolucao d ON d.venda_id = v.id AND d.criado_em <= f.criado_em
               JOIN comissao_fechamento f2 ON f2.usuario_id = f.usuario_id AND f2.id <> f.id AND f2.cancelado_em IS NULL
                AND date(d.cancelado_em, 'localtime') BETWEEN f2.de AND f2.ate
              WHERE f.id = ?1 AND d.cancelado_em BETWEEN f.criado_em AND f2.criado_em
                AND date(CASE WHEN {DEPOIS_DO_FECHAMENTO} THEN d.criado_em ELSE v.criado_em END,
                         'localtime') BETWEEN f.de AND f.ate
              ORDER BY 2 LIMIT 1"
            ),
            [id],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )
        .optional()?;
    if let Some((a, b)) = mais_novo {
        return Err(Erro::validacao(format!(
            "O fechamento de {} a {} já inclui um acerto deste período. Desfaça antes o fechamento de \
             {} a {}.",
            fiscal::data_br(&a),
            fiscal::data_br(&b),
            fiscal::data_br(&a),
            fiscal::data_br(&b)
        )));
    }
    if let Some(c) = conta {
        let cancelada: Option<String> = conn
            .query_row("SELECT cancelado_em FROM conta_pagar WHERE id = ?1", [&c], |l| l.get(0))
            .optional()?
            .ok_or_else(|| {
                Erro::validacao(
                    "A conta a pagar desta comissão ainda está chegando de outro computador. Nada foi mudado. Deixe os \
                     computadores ligados na mesma rede e tente de novo daqui a pouco.",
                )
            })?;
        if cancelada.is_none() {
            pagar::cancelar(conn, dispositivo, usuario_id, &c, "Fechamento de comissão desfeito").map_err(
                |e| match e {
                    // M-1 da revisão (C8): a recusa do registro inconsistente (caso 7) passa como está; só a de "conta
                    // com pagamento" vira "já foi paga".
                    Erro::Validacao { campo: Some(ref campo), .. }
                        if campo.starts_with(crate::sync::CAMPO_REFERENCIA) =>
                    {
                        e
                    }
                    Erro::Validacao { .. } => {
                        // 10b (C8): a recusa diz qual é a conta paga (a tela oferece "Ver no A pagar").
                        Erro::campo(
                            &format!("conta_paga:{c}"),
                            "A comissão já foi paga. Estorne o pagamento no A pagar antes.",
                        )
                    }
                    outro => outro,
                },
            )?;
        }
    }
    conn.execute("UPDATE comissao_fechamento SET cancelado_em = ?2 WHERE id = ?1", params![id, tempo::agora()])?;
    // E10: desfazer o fechamento fica no histórico do vendedor (antes, só a
    // conta cancelada aparecia, sem dizer de qual fechamento).
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "comissao.reabrir",
        "usuario",
        &vendedor_id,
        &[format!(
            "Fechamento de {} a {} desfeito (comissão R$ {})",
            fiscal::data_br(&de),
            fiscal::data_br(&ate),
            numeros::escrever_dinheiro(valor)
        )],
    )?;
    Ok(())
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

#[cfg(test)]
thread_local! {
    pub(crate) static ANTES_DE_GRAVAR_TAXA: std::cell::Cell<Option<fn(&rusqlite::Connection)>> = const { std::cell::Cell::new(None) };
}

/// Os comandos das comissões (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde_json::{json, Value};

    use crate::comissoes;
    use crate::despacho::{ler, marcar_feita, Classe, Comando, Id, Pedido, Periodo};
    use crate::erro::Resultado;

    pub const COMANDOS: &[Comando] = &[
        Comando {
            nome: "config_comissao_ler",
            classe: Classe::ConsultaDoGerente("comissao"),
            funcao: config_comissao_ler,
        },
        Comando { nome: "config_comissao_salvar", classe: Classe::Gerente("comissao_alterar"), funcao: salvar_taxa },
        Comando { nome: "comissoes", classe: Classe::ConsultaDoGerente("financeiro"), funcao: comissoes },
        Comando { nome: "comissao_fechar", classe: Classe::Gerente("financeiro"), funcao: comissao_fechar },
        Comando { nome: "comissao_reabrir", classe: Classe::Gerente("financeiro"), funcao: comissao_reabrir },
    ];

    fn conferir_acesso(p: &mut Pedido, id: &str) -> Resultado<()> {
        if !p.pode_ler("comissao")? {
            return Err(crate::erro::Erro::campo(
                "gerente",
                "Só o gerente pode acessar Comissão nas configurações da loja.",
            ));
        }
        if !id.is_empty() && id != p.usuario_id && !p.pode_ler("comissao_outros")? {
            return Err(crate::erro::Erro::campo(
                "gerente",
                "Peça ao gerente para consultar a comissão de outra pessoa.",
            ));
        }
        Ok(())
    }

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Percentual {
        #[serde(default)]
        usuario_id: String,
        #[serde(default)]
        produto_id: String,
        anterior: String,
        percentual: String,
    }

    fn salvar_taxa(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        use crate::{erro::Erro, numeros, produtos, usuarios};
        let d: Percentual = ler(dados)?;
        conferir_acesso(p, &d.usuario_id)?;
        if d.usuario_id.is_empty() == d.produto_id.is_empty() {
            return Err(Erro::campo("comissao", "Escolha uma pessoa ou um item por vez."));
        }
        let pct = numeros::ler_percentual(&d.percentual).map_err(|m| Erro::campo("comissao", m))?;
        if pct.is_some_and(|v| !(0..=10000).contains(&v)) {
            return Err(Erro::campo("comissao", "Use de 0 a 100%."));
        }
        #[cfg(test)]
        super::ANTES_DE_GRAVAR_TAXA.with(|f| {
            if let Some(mudar) = f.take() {
                mudar(p.conn);
            }
        });
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        p.acesso.exigir_senha(&tx, "comissao_alterar")?;
        let (tabela, id, atual) = if d.produto_id.is_empty() {
            ("usuario", &d.usuario_id, usuarios::buscar(&tx, &d.usuario_id)?.comissao)
        } else {
            produtos::exigir_nao_apagada(&tx, &d.produto_id)?;
            let atual: Option<i64> =
                tx.query_row("SELECT comissao FROM produto WHERE id=?1", [&d.produto_id], |r| r.get(0))?;
            ("produto", &d.produto_id, atual.map(numeros::escrever_percentual).unwrap_or_default())
        };
        if atual != d.anterior {
            return Err(Erro::campo(
                "anterior",
                "O percentual mudou em outro lugar. Consulte novamente antes de salvar.",
            ));
        }
        let novo = pct.map(numeros::escrever_percentual).unwrap_or_default();
        if atual != novo {
            if d.produto_id.is_empty() {
                usuarios::definir_comissao(&tx, id, &novo)?;
            } else {
                produtos::definir_comissao(&tx, id, pct, p.usuario_id, p.disp)?;
            }
            let taxa = |v: &str| if v.is_empty() { "sem percentual".to_owned() } else { format!("{v}%") };
            crate::auditoria::registrar(
                &tx,
                p.disp,
                Some(p.usuario_id),
                "comissao.alterar",
                tabela,
                id,
                &[format!("Comissão de {} para {}", taxa(&atual), taxa(&novo))],
            )?;
        }
        let resposta = json!({"salvo":true});
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn config_comissao_ler(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        // A tela contínua lê o extrato da mesma apuração. Repetir a consulta
        // por página poderia misturar vendas de instantes diferentes.
        let continua = dados["listaContinua"].as_bool().unwrap_or(false);
        let pagina = dados["pagina"].as_u64().unwrap_or(0);
        let d: Periodo = ler(dados)?;
        conferir_acesso(p, &d.usuario_id)?;
        let id = if d.usuario_id.is_empty() { p.usuario_id } else { &d.usuario_id };
        // A consulta é de uma pessoa desde a primeira leitura. O relatório do
        // Financeiro também inclui outros vendedores e as contas a pagar.
        let (de, ate) = comissoes::periodo(p.conn, &d.de, &d.ate)?;
        let usuario = crate::usuarios::buscar(p.conn, id)?;
        let padrao =
            crate::numeros::ler_percentual(&usuario.comissao).map_err(|m| crate::erro::Erro::campo("comissao", m))?;
        let mut itens = comissoes::Pagina {
            inicio: (pagina as usize).saturating_mul(comissoes::POR_PAGINA),
            continua,
            total: 0,
            itens: Vec::new(),
        };
        let mut valor = comissoes::calcular_com_itens(p.conn, id, padrao, &de, &ate, Some(&mut itens))?;
        // Os IDs de origem mantêm os valores e arredondamentos de cada fechamento.
        // A pessoa vê seus dois históricos sem reescrever as vendas anteriores.
        let mut antigos = p.conn.prepare(
            "SELECT u.id,u.comissao FROM usuario_vinculo j
            JOIN usuario u ON u.id=j.anterior WHERE j.principal=?1 ORDER BY u.id",
        )?;
        for r in antigos.query_map([id], |l| Ok((l.get::<_, String>(0)?, l.get::<_, Option<i64>>(1)?)))? {
            let (antigo, taxa) = r?;
            let parte = comissoes::calcular_com_itens(p.conn, &antigo, taxa, &de, &ate, Some(&mut itens))?;
            valor.vendas += parte.vendas;
            valor.vendido = crate::numeros::soma([valor.vendido, parte.vendido])?;
            valor.comissao = crate::numeros::soma([valor.comissao, parte.comissao])?;
            valor.anterior = crate::numeros::soma([valor.anterior, parte.anterior])?;
        }
        let fechamentos = p.conn.prepare("SELECT de,ate,valor, cancelado_em IS NOT NULL
            FROM comissao_fechamento WHERE usuario_id=?1 OR usuario_id IN (SELECT anterior FROM usuario_vinculo WHERE principal=?1)
            ORDER BY criado_em DESC LIMIT 30")?
            .query_map([id],|l|Ok(json!({"de":crate::fiscal::data_br(&l.get::<_,String>(0)?),
                "ate":crate::fiscal::data_br(&l.get::<_,String>(1)?),"valor":crate::numeros::escrever_dinheiro(l.get(2)?),
                "cancelado": l.get::<_,bool>(3)?})))?.collect::<Result<Vec<_>,_>>()?;
        Ok(json!({
            "usuarioId": usuario.id, "nome": usuario.nome, "percentual":usuario.comissao,
            "de":crate::fiscal::data_br(&de), "ate":crate::fiscal::data_br(&ate),
            "comissao":crate::numeros::escrever_dinheiro(valor.comissao), "vendas":valor.vendas,
            "vendido":crate::numeros::escrever_dinheiro(valor.vendido),
            "saldoAnterior": if valor.anterior < 0 {crate::numeros::escrever_dinheiro(valor.anterior)} else {String::new()},
            "itens":itens.itens,"totalItens":itens.total,"porPagina":comissoes::POR_PAGINA,"fechamentos":fechamentos
        }))
    }

    fn comissoes(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Periodo = ler(dados)?;
        let apenas = (!p.pode_ler("financeiro_comissoes")?).then_some(p.usuario_id);
        Ok(json!(comissoes::relatorio_de(p.conn, &d.de, &d.ate, apenas)?))
    }

    fn comissao_fechar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let conferido = dados.get("conferido").cloned();
        let d: Periodo = ler(dados)?;
        let apenas = (!p.pode_ler("financeiro_comissoes")?).then_some(p.usuario_id);
        if apenas.is_some()
            && p.usuario_id != d.usuario_id
            && !p.conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM usuario_vinculo WHERE anterior=?1 AND principal=?2)",
                rusqlite::params![d.usuario_id, p.usuario_id],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(crate::erro::Erro::campo(
                "gerente",
                "Peça ao gerente para liberar as outras comissões no Financeiro.",
            ));
        }
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if let Some(visto) = conferido {
            // A conferência e o fechamento leem o mesmo estado, inclusive se o
            // gerente demorou a confirmar e chegou uma devolução de outro caixa.
            let r = comissoes::relatorio_de(&tx, &d.de, &d.ate, Some(&d.usuario_id))?;
            let igual = r.vendedores.iter().any(|v| {
                v.usuario_id == d.usuario_id && visto == json!({
                    "vendas":v.vendas, "vendido":v.vendido, "comissao":v.comissao, "saldoAnterior":v.saldo_anterior
                })
            });
            if !igual {
                return Err(crate::erro::Erro::campo(
                    "conferido",
                    "A comissão mudou. Confira os novos valores antes de fechar.",
                ));
            }
        }
        comissoes::fechar(&tx, p.disp, p.usuario_id, &d.usuario_id, &d.de, &d.ate, &d.vencimento)?;
        // A repetição devolve só a confirmação. Uma nova consulta aplica a
        // permissão atual, inclusive se o gerente já encerrou a autorização.
        let resposta = json!(comissoes::relatorio_de(&tx, &d.de, &d.ate, apenas)?);
        marcar_feita(&tx, p.operacao.as_ref(), &json!({"fechado":true}))?;
        tx.commit()?;
        Ok(resposta)
    }

    fn comissao_reabrir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        let equipe = p.pode_ler("financeiro_comissoes")?;
        let tx = p.conn.transaction()?;
        if !equipe
            && tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM comissao_fechamento WHERE id=?1 AND usuario_id IS NOT ?2
                  AND usuario_id NOT IN (SELECT anterior FROM usuario_vinculo WHERE principal=?2))",
                [d.id.as_str(), p.usuario_id],
                |l| l.get::<_, bool>(0),
            )?
        {
            return Err(crate::erro::Erro::campo(
                "gerente",
                "Peça ao gerente para liberar as outras comissões no Financeiro.",
            ));
        }
        comissoes::reabrir(&tx, p.disp, p.usuario_id, &d.id)?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }
}
