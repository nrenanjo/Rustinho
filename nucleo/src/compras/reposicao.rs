//! Estoque que orienta: o que comprar (e quanto), o que mais vende e o que
//! está parado.
//!
//! A sugestão olha o ritmo de venda dos últimos 90 dias de cada peça e quer
//! estoque para os próximos N dias (N escolhido pela loja, conforme a
//! demanda). As encomendas de clientes ficam à parte: não entram no ritmo de
//! venda, nem na conta da reposição.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::erro::{Erro, Resultado};
use crate::{auditoria, config, encomendas, fiscal, numeros, tempo, texto};

/// Quantos dias de venda a sugestão olha para trás.
pub const JANELA: i64 = 90;
pub const DIAS_COMPRA_PADRAO: i64 = 30;
pub const DIAS_PARADO_PADRAO: i64 = 180;

fn ler_dias(conn: &Connection, chave: &str, padrao: i64) -> Resultado<i64> {
    Ok(config::ler(conn, chave)?.and_then(|v| v.parse().ok()).unwrap_or(padrao))
}

/// Para quantos dias de venda comprar.
pub fn dias_compra(conn: &Connection) -> Resultado<i64> {
    ler_dias(conn, "estoque_dias_compra", DIAS_COMPRA_PADRAO)
}

/// A partir de quantos dias sem vender a peça conta como parada.
pub fn dias_parado(conn: &Connection) -> Resultado<i64> {
    ler_dias(conn, "estoque_dias_parado", DIAS_PARADO_PADRAO)
}

/// Guarda os dias (compra: 7 a 180; parado: 30 a 730).
pub fn salvar_dias(conn: &Connection, dispositivo: &str, usuario_id: &str, qual: &str, dias: &str) -> Resultado<i64> {
    let (chave, min, max, campo) = match qual {
        "compra" => ("estoque_dias_compra", 7, 180, "diasCompra"),
        "parado" => ("estoque_dias_parado", 30, 730, "diasParado"),
        _ => return Err(Erro::Interno(format!("dias desconhecidos: {qual}"))),
    };
    let n: i64 = dias.trim().parse().map_err(|_| Erro::campo(campo, "Digite o número de dias."))?;
    if !(min..=max).contains(&n) {
        return Err(Erro::campo(campo, format!("Use de {min} a {max} dias.")));
    }
    let antes = ler_dias(conn, chave, if qual == "compra" { DIAS_COMPRA_PADRAO } else { DIAS_PARADO_PADRAO })?;
    if antes != n {
        config::gravar(conn, chave, &n.to_string())?;
        auditoria::registrar(
            conn,
            dispositivo,
            Some(usuario_id),
            "estoque.dias",
            "config",
            chave,
            &[format!("{}: {antes} → {n} dias", if qual == "compra" { "Comprar para" } else { "Parada depois de" })],
        )?;
    }
    Ok(n)
}

/// Arredonda a quantidade (milésimos) para cima, em unidades inteiras.
fn inteiro_acima(q: f64) -> i64 {
    ((q / 1000.0 - 1e-9).ceil() as i64).max(0) * 1000
}

/// A última compra tem preferência. Só sem compra vale qualquer ligação.
/// Em ambos os casos fica o código mais recente e, no empate, o menor.
fn fornecedores(conn: &Connection) -> Resultado<HashMap<String, (String, String, String)>> {
    let loja = crate::config::cnpj_configurado(conn)?;
    // Se todas as ligações de cada peça coincidem com todas as compras dela,
    // descobrir a última compra não muda o resultado. A primeira divergência,
    // compra antiga sem ligação ou peça juntada já pede a consulta completa.
    let conferir_vendas: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM produto_juncao) OR EXISTS(
            SELECT 1 FROM compra c CROSS JOIN compra_item ci ON ci.compra_id=c.id
              LEFT JOIN produto_fornecedor pf ON pf.produto_id=ci.produto_id
             WHERE c.situacao='lancada' AND ci.produto_id IS NOT NULL
               AND (pf.produto_id IS NULL OR pf.fornecedor_id IS NOT c.fornecedor_id))",
        [],
        |l| l.get(0),
    )?;
    let n: i64 = conn.query_row("SELECT count(*) FROM produto", [], |r| r.get(0))?;
    let mut mapa = HashMap::with_capacity(n as usize);
    if conferir_vendas {
        // As compras vêm da mais antiga para a mais nova. A ordem da ligação
        // deixa por último o menor código em caso de empate.
        let mut compras = conn.prepare(
            "WITH rz AS MATERIALIZED (SELECT produto_id, raiz FROM peca_raiz WHERE produto_id IS NOT NULL)
             SELECT COALESCE(rz.raiz,ci.produto_id), COALESCE(c.fornecedor_id,''), COALESCE(NULLIF(f.fantasia,''),f.nome,''),
                    COALESCE(pf.codigo, CASE WHEN EXISTS (
                        SELECT 1 FROM auditoria a WHERE a.entidade='produto_fornecedor'
                          AND a.entidade_id=json_array(COALESCE(rz.raiz,ci.produto_id),c.fornecedor_id)
                          AND a.acao='produto.retirar_fornecedor'
                    ) OR (ci.produto_id,c.fornecedor_id) IN (
                        SELECT json_extract(b.dados,'$.produto_id'),json_extract(a.chave,'$[0]')
                          FROM alteracao a JOIN alteracao b ON b.id=a.base
                         WHERE a.tabela='produto_fornecedor' AND a.operacao='apagar' AND b.dados IS NOT NULL
                    ) THEN '' ELSE ci.codigo_fornecedor END)
               FROM compra c LEFT JOIN pessoa f ON f.id=c.fornecedor_id
               CROSS JOIN compra_item ci INDEXED BY compra_item_compra ON ci.compra_id=c.id
               LEFT JOIN rz ON rz.produto_id=ci.produto_id
               LEFT JOIN produto_fornecedor pf INDEXED BY produto_fornecedor_produto ON pf.produto_id=COALESCE(rz.raiz,ci.produto_id)
                                                AND pf.fornecedor_id=c.fornecedor_id
              WHERE c.situacao='lancada' AND ci.produto_id IS NOT NULL
                AND (?1 IS NULL OR (COALESCE(f.documento,'')<>?1
                     AND (length(c.chave)<>44 OR upper(substr(c.chave,7,14))<>?1)))
              ORDER BY c.lancada_em,c.id,ci.ordem,ci.id,pf.atualizado_em,pf.codigo_compacto DESC",
        )?;
        let mut linhas = compras.query([&loja])?;
        while let Some(l) = linhas.next()? {
            mapa.insert(l.get::<_, String>(0)?, (l.get(1)?, l.get(2)?, l.get(3)?));
        }
    }
    let mut manuais = conn.prepare(
        "SELECT pf.produto_id,pf.fornecedor_id,COALESCE(NULLIF(f.fantasia,''),f.nome),pf.codigo
           FROM produto_fornecedor pf NOT INDEXED JOIN pessoa f ON f.id=pf.fornecedor_id
          WHERE f.documento IS NOT ?1
          ORDER BY pf.atualizado_em DESC,pf.codigo_compacto,pf.fornecedor_id",
    )?;
    let mut linhas = manuais.query([loja])?;
    while let Some(l) = linhas.next()? {
        if let std::collections::hash_map::Entry::Vacant(v) = mapa.entry(l.get(0)?) {
            v.insert((l.get(1)?, l.get(2)?, l.get(3)?));
        }
    }
    Ok(mapa)
}

// ---------------------------------------------------------------------------
// O que comprar
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemCompra {
    pub produto_id: String,
    pub codigo: String,
    pub nome: String,
    pub marca: String,
    pub unidade: String,
    pub local: String,
    pub estoque: String,
    pub minimo: String,
    /// "tem 3 UN" ou "sem estoque".
    pub tem: String,
    /// "12 vendidas em 90 dias".
    pub vendido: String,
    /// "≈ 4 por mês".
    pub ritmo: String,
    pub sugerido: String,
    pub custo: String,
    pub custo_total: String,
    pub fornecedor: String,
    pub codigo_fornecedor: String,
    /// "acabou", "acabando" ou "minimo".
    pub prioridade: String,
    /// "Acabou", "Acaba em 5 dias", "Abaixo do mínimo".
    pub nome_prioridade: String,
    /// "1 guardada para encomenda" etc.
    pub observacao: String,
    #[serde(skip)]
    pub v_sugerido: i64,
    #[serde(skip)]
    pub v_custo_total: i64,
    /// E13 (revisão da fase 6): quem é o fornecedor (o nome pode repetir).
    #[serde(skip)]
    pub v_fornecedor_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EncomendaPedir {
    pub id: String,
    pub numero: i64,
    /// 0915-M: o caixa que fez a encomenda.
    pub caixa: String,
    pub cliente: String,
    pub produto_id: String,
    pub codigo: String,
    pub descricao: String,
    pub quantidade: String,
    pub unidade: String,
    pub desde: String,
    pub fornecedor: String,
    pub codigo_fornecedor: String,
    /// E13 (revisão da fase 6): quem é o fornecedor (o nome pode repetir).
    #[serde(skip)]
    pub v_fornecedor_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sugestao {
    pub dias_compra: i64,
    pub dias_de_venda: i64,
    pub acabou: i64,
    pub acabando: i64,
    pub abaixo_minimo: i64,
    pub custo_total: String,
    pub encomendas: Vec<EncomendaPedir>,
    pub itens: Vec<ItemCompra>,
}

pub fn sugestao(conn: &Connection, busca: &str) -> Resultado<Sugestao> {
    let dias = dias_compra(conn)?;
    let desde = tempo::dias_atras(JANELA);
    let reservas: HashMap<String, (i64, i64)> =
        encomendas::reservas(conn)?.into_iter().map(|(p, a, b)| (p, (a, b))).collect();
    let forn = fornecedores(conn)?;
    let filtro = texto::normalizar(busca);
    let mut c = conn.prepare(
        "WITH rz AS MATERIALIZED (SELECT produto_id, raiz FROM peca_raiz WHERE produto_id IS NOT NULL),
              vend_peca AS (
              SELECT vi.produto_id AS produto_id,
                     SUM(vi.quantidade - COALESCE((SELECT SUM(di.quantidade) FROM devolucao_item di JOIN devolucao d ON d.id = di.devolucao_id
                                                    WHERE di.venda_item_id = vi.id AND d.cancelado_em IS NULL), 0)) AS q
                FROM venda_item vi JOIN venda v ON v.id = vi.venda_id
               WHERE v.tipo = 'venda' AND v.situacao = 'concluida' AND v.criado_em >= ?1 AND vi.produto_id IS NOT NULL
               GROUP BY vi.produto_id),
              enc_peca AS (
              SELECT produto_id, SUM(falta + entregue_paga) AS q FROM encomenda_saldo
               WHERE venda_id IS NOT NULL AND situacao <> 'cancelada' AND criado_em >= ?1 AND produto_id IS NOT NULL
               GROUP BY produto_id),
              vend AS (SELECT produto_id, SUM(q) AS q FROM (
                SELECT x.produto_id, x.q FROM vend_peca x WHERE x.produto_id NOT IN (SELECT produto_id FROM rz)
                UNION ALL SELECT rz.raiz, x.q FROM vend_peca x JOIN rz ON rz.produto_id = x.produto_id) GROUP BY produto_id),
              enc AS (SELECT produto_id, SUM(q) AS q FROM (
                SELECT x.produto_id, x.q FROM enc_peca x WHERE x.produto_id NOT IN (SELECT produto_id FROM rz)
                UNION ALL SELECT rz.raiz, x.q FROM enc_peca x JOIN rz ON rz.produto_id = x.produto_id) GROUP BY produto_id),
              est AS (SELECT produto_id, SUM(quantidade) AS q FROM estoque_movimento GROUP BY produto_id)
         SELECT p.id, p.codigo, p.nome, p.marca, p.unidade, p.local, p.custo, p.estoque_minimo, COALESCE(est.q, 0),
                MAX(COALESCE(vend.q, 0) - COALESCE(enc.q, 0), 0),
                CAST(julianday('now') - julianday(p.criado_em) AS INTEGER)
           FROM produto p
           LEFT JOIN vend ON vend.produto_id = p.id
           LEFT JOIN enc ON enc.produto_id = p.id
           LEFT JOIN est ON est.produto_id = p.id
          WHERE p.ativo = 1 AND p.tipo <> 'servico' AND (COALESCE(vend.q, 0) > 0 OR p.estoque_minimo > 0)",
    )?;
    struct Bruto {
        id: String,
        codigo: String,
        nome: String,
        marca: String,
        unidade: String,
        local: String,
        custo: i64,
        minimo: i64,
        estoque: i64,
        vendido: i64,
        idade: i64,
    }
    let brutos: Vec<Bruto> = c
        .query_map([&desde], |l| {
            Ok(Bruto {
                id: l.get(0)?,
                codigo: l.get(1)?,
                nome: l.get(2)?,
                marca: l.get(3)?,
                unidade: l.get(4)?,
                local: l.get(5)?,
                custo: l.get(6)?,
                minimo: l.get(7)?,
                estoque: l.get(8)?,
                vendido: l.get(9)?,
                idade: l.get(10)?,
            })
        })?
        .collect::<Result<_, _>>()?;

    let mut itens: Vec<(i64, f64, ItemCompra)> = Vec::new();
    for b in brutos {
        let (pendente, guardada) = reservas.get(&b.id).copied().unwrap_or((0, 0));
        // O que está livre para vender: as encomendas pagas já saíram do
        // estoque (e vão chegar); as que chegaram sem pagar estão guardadas.
        // Estoque negativo (vendeu sem dar entrada) conta como zero.
        let disponivel = (b.estoque + pendente).max(0) - guardada;
        // Peça nova: o ritmo conta só desde o cadastro (no mínimo 30 dias).
        let base = b.idade.clamp(30, JANELA) as f64;
        let por_dia = b.vendido as f64 / base;
        let alvo = inteiro_acima(por_dia * dias as f64).max(b.minimo);
        let falta = alvo - disponivel;
        if falta <= 0 {
            continue;
        }
        let sugerido = inteiro_acima(falta as f64);
        let restam = if por_dia > 0.0 { disponivel as f64 / por_dia } else { f64::INFINITY };
        let (rank, prioridade, nome_prioridade) = if disponivel <= 0 {
            (0, "acabou", "Acabou".to_string())
        } else if restam < dias as f64 {
            let n = restam.floor() as i64;
            let t = match n {
                0 => "Acaba hoje".to_string(),
                1 => "Acaba amanhã".to_string(),
                n => format!("Acaba em {n} dias"),
            };
            (1, "acabando", t)
        } else if disponivel < b.minimo {
            (2, "minimo", "Abaixo do mínimo".to_string())
        } else {
            // Só arredondamento: não vale a pena.
            continue;
        };
        if !filtro.is_empty() {
            let f = forn.get(&b.id).map(|x| x.1.as_str()).unwrap_or("");
            let alvo_busca = texto::normalizar(&format!("{} {} {} {}", b.codigo, b.nome, b.marca, f));
            if !alvo_busca.contains(&filtro) {
                continue;
            }
        }
        let custo_total = numeros::saturar((b.custo as i128 * sugerido as i128 + 500) / 1000);
        let por_mes = por_dia * 30.0 / 1000.0;
        let ritmo = if b.vendido == 0 {
            "sem vendas".to_string()
        } else if por_mes < 1.0 {
            "menos de 1 por mês".to_string()
        } else {
            format!("≈ {} por mês", por_mes.round() as i64)
        };
        let mut obs = Vec::new();
        if guardada > 0 {
            obs.push(format!("{} guardada para encomenda", numeros::escrever_quantidade(guardada)));
        }
        if b.minimo > 0 {
            obs.push(format!("mínimo {}", numeros::escrever_quantidade(b.minimo)));
        }
        let (fornecedor_id, fornecedor, codigo_fornecedor) = forn.get(&b.id).cloned().unwrap_or_default();
        let tem = if b.estoque <= 0 {
            "sem estoque".to_string()
        } else {
            format!("tem {} {}", numeros::escrever_quantidade(b.estoque), b.unidade)
        };
        itens.push((
            rank,
            if rank == 0 {
                -(b.vendido as f64)
            } else if rank == 1 {
                restam
            } else {
                0.0
            },
            ItemCompra {
                produto_id: b.id,
                codigo: b.codigo,
                nome: b.nome,
                marca: b.marca,
                unidade: b.unidade,
                local: b.local,
                estoque: numeros::escrever_quantidade(b.estoque),
                minimo: numeros::escrever_quantidade(b.minimo),
                tem,
                vendido: format!("{} em {JANELA} dias", numeros::escrever_quantidade(b.vendido)),
                ritmo,
                sugerido: numeros::escrever_quantidade(sugerido),
                custo: numeros::escrever_dinheiro(b.custo),
                custo_total: numeros::escrever_dinheiro(custo_total),
                fornecedor,
                codigo_fornecedor,
                prioridade: prioridade.into(),
                nome_prioridade,
                observacao: obs.join(" · "),
                v_sugerido: sugerido,
                v_custo_total: custo_total,
                v_fornecedor_id: fornecedor_id,
            },
        ));
    }
    itens.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.2.nome.cmp(&b.2.nome))
    });
    let acabou = itens.iter().filter(|i| i.0 == 0).count() as i64;
    let acabando = itens.iter().filter(|i| i.0 == 1).count() as i64;
    let abaixo_minimo = itens.iter().filter(|i| i.0 == 2).count() as i64;
    let total = numeros::soma(itens.iter().map(|i| i.2.v_custo_total))?;

    // Encomendas que falta pedir
    let mut c = conn.prepare(
        "WITH rz AS MATERIALIZED (SELECT produto_id, raiz FROM peca_raiz WHERE produto_id IS NOT NULL)
         SELECT e.id, e.numero, e.cliente_nome, COALESCE(rz.raiz, e.produto_id, ''), COALESCE(p.codigo, ''), e.descricao,
                e.falta, COALESCE(p.unidade, 'UN'), date(e.criado_em, 'localtime'), e.dispositivo
           FROM encomenda_saldo e
           LEFT JOIN rz ON rz.produto_id = e.produto_id
           LEFT JOIN produto p ON p.id = COALESCE(rz.raiz, e.produto_id)
          WHERE e.situacao = 'aberta' ORDER BY e.criado_em",
    )?;
    let hoje = fiscal::hoje(conn)?;
    let mut lista_enc = Vec::new();
    let linhas = c.query_map([], |l| {
        Ok((
            l.get::<_, String>(0)?,
            l.get::<_, i64>(1)?,
            l.get::<_, String>(2)?,
            l.get::<_, String>(3)?,
            l.get::<_, String>(4)?,
            l.get::<_, String>(5)?,
            l.get::<_, i64>(6)?,
            l.get::<_, String>(7)?,
            l.get::<_, String>(8)?,
            l.get::<_, String>(9)?,
        ))
    })?;
    let mut nomes = encomendas::NomesDosCaixas::default();
    for linha in linhas {
        let (id, numero, cliente, pid, codigo, descricao, q, unidade, criado, dispositivo) = linha?;
        let (fornecedor_id, fornecedor, codigo_fornecedor) = forn.get(&pid).cloned().unwrap_or_default();
        if !filtro.is_empty()
            && !texto::normalizar(&format!("{codigo} {descricao} {cliente} {fornecedor}")).contains(&filtro)
        {
            continue;
        }
        let d = crate::tempo::dias_entre(&criado, &hoje);
        lista_enc.push(EncomendaPedir {
            id,
            numero,
            caixa: nomes.nome(conn, &dispositivo)?,
            cliente,
            produto_id: pid,
            codigo,
            descricao,
            quantidade: numeros::escrever_quantidade(q),
            unidade,
            desde: match d {
                d if d <= 0 => "hoje".into(),
                1 => "ontem".into(),
                d => format!("há {d} dias"),
            },
            fornecedor,
            codigo_fornecedor,
            v_fornecedor_id: fornecedor_id,
        });
    }

    Ok(Sugestao {
        dias_compra: dias,
        dias_de_venda: JANELA,
        acabou,
        acabando,
        abaixo_minimo,
        custo_total: numeros::escrever_dinheiro(total),
        encomendas: lista_enc,
        itens: itens.into_iter().map(|i| i.2).collect(),
    })
}

// ---------------------------------------------------------------------------
// Mais vendidos (com curva ABC)
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Vendido {
    pub posicao: i64,
    pub produto_id: String,
    pub codigo: String,
    pub nome: String,
    pub marca: String,
    pub unidade: String,
    pub quantidade: String,
    pub vendas: i64,
    pub total: String,
    pub lucro: String,
    pub margem: String,
    /// "A", "B" ou "C".
    pub curva: String,
    pub estoque: String,
    pub estoque_baixo: bool,
    /// Parte do faturamento, de 0 a 1 (para a barrinha).
    pub parte: f64,
    #[serde(skip)]
    pub v_quantidade: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaisVendidos {
    pub dias: i64,
    pub total: String,
    pub lucro: String,
    pub pecas: i64,
    pub curva_a: i64,
    pub curva_b: i64,
    pub curva_c: i64,
    pub itens: Vec<Vendido>,
}

/// `ordem`: "valor" (faturamento) ou "quantidade".
pub fn mais_vendidos(conn: &Connection, dias: i64, ordem: &str, busca: &str) -> Resultado<MaisVendidos> {
    let dias = dias.clamp(1, 3650);
    let desde = tempo::dias_atras(dias);
    let mut c = conn.prepare(
        "WITH est AS (SELECT produto_id, SUM(quantidade) AS q FROM estoque_movimento GROUP BY produto_id)
         SELECT p.id, p.codigo, p.nome, p.marca, p.unidade, SUM(vi.quantidade - COALESCE(dv.q, 0)), COUNT(DISTINCT v.id),
                SUM(vi.total - COALESCE(dv.v, 0)),
                SUM((vi.custo * (vi.quantidade - COALESCE(dv.q, 0)) + 500) / 1000), COALESCE(MAX(est.q), 0), p.estoque_minimo
           FROM venda_item vi
           JOIN venda v ON v.id = vi.venda_id
           JOIN produto p ON p.id = COALESCE((SELECT r.raiz FROM peca_raiz r WHERE r.produto_id = vi.produto_id), vi.produto_id)
           LEFT JOIN est ON est.produto_id = p.id
           LEFT JOIN (SELECT di.venda_item_id, SUM(di.quantidade) AS q, SUM(di.valor_item) AS v
                        FROM devolucao_item di JOIN devolucao d ON d.id = di.devolucao_id
                       WHERE d.cancelado_em IS NULL GROUP BY di.venda_item_id) dv ON dv.venda_item_id = vi.id
          WHERE v.tipo = 'venda' AND v.situacao = 'concluida' AND v.criado_em >= ?1
          GROUP BY p.id
         HAVING SUM(vi.quantidade - COALESCE(dv.q, 0)) > 0
          ORDER BY SUM(vi.total - COALESCE(dv.v, 0)) DESC",
    )?;
    struct Linha {
        id: String,
        codigo: String,
        nome: String,
        marca: String,
        unidade: String,
        q: i64,
        vendas: i64,
        total: i64,
        custo: i64,
        estoque: i64,
        minimo: i64,
    }
    let linhas: Vec<Linha> = c
        .query_map([&desde], |l| {
            Ok(Linha {
                id: l.get(0)?,
                codigo: l.get(1)?,
                nome: l.get(2)?,
                marca: l.get(3)?,
                unidade: l.get(4)?,
                q: l.get(5)?,
                vendas: l.get(6)?,
                total: l.get(7)?,
                custo: l.get(8)?,
                estoque: l.get(9)?,
                minimo: l.get(10)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let soma = numeros::soma(linhas.iter().map(|l| l.total))?;
    let lucro_total = numeros::soma(linhas.iter().map(|l| l.total - l.custo))?;
    let maior = linhas.iter().map(|l| l.total).max().unwrap_or(0).max(1);
    let mut acumulado = 0i64;
    let mut curvas = (0, 0, 0);
    let mut itens = Vec::new();
    for l in linhas {
        // A curva é pelo faturamento, na ordem do maior para o menor: a peça
        // é "A" se o que vem antes dela ainda não chegou a 80%.
        let antes = acumulado;
        acumulado += l.total;
        let curva = if soma == 0 || antes * 100 < soma * 80 {
            curvas.0 += 1;
            "A"
        } else if antes * 100 < soma * 95 {
            curvas.1 += 1;
            "B"
        } else {
            curvas.2 += 1;
            "C"
        };
        let lucro = l.total - l.custo;
        itens.push(Vendido {
            posicao: 0,
            produto_id: l.id,
            codigo: l.codigo,
            nome: l.nome,
            marca: l.marca,
            unidade: l.unidade,
            quantidade: numeros::escrever_quantidade(l.q),
            vendas: l.vendas,
            total: numeros::escrever_dinheiro(l.total),
            lucro: numeros::escrever_dinheiro(lucro),
            margem: if l.total > 0 && l.custo > 0 {
                format!(
                    "{}%",
                    numeros::escrever_percentual(numeros::saturar((lucro as i128 * 10_000) / l.total as i128))
                )
            } else {
                String::new()
            },
            curva: curva.into(),
            estoque: numeros::escrever_quantidade(l.estoque),
            estoque_baixo: l.estoque <= 0 || l.estoque <= l.minimo,
            parte: l.total as f64 / maior as f64,
            v_quantidade: l.q,
        });
    }
    let pecas = itens.len() as i64;
    if ordem == "quantidade" {
        itens.sort_by_key(|i| std::cmp::Reverse(i.v_quantidade));
        let maior_q = itens.first().map(|i| i.v_quantidade).unwrap_or(1).max(1);
        for i in &mut itens {
            i.parte = i.v_quantidade as f64 / maior_q as f64;
        }
    }
    let filtro = texto::normalizar(busca);
    let mut saida: Vec<Vendido> = Vec::new();
    for (n, mut i) in itens.into_iter().enumerate() {
        i.posicao = n as i64 + 1;
        if !filtro.is_empty() && !texto::normalizar(&format!("{} {} {}", i.codigo, i.nome, i.marca)).contains(&filtro) {
            continue;
        }
        saida.push(i);
        if saida.len() >= 300 {
            break;
        }
    }
    Ok(MaisVendidos {
        dias,
        total: numeros::escrever_dinheiro(soma),
        lucro: numeros::escrever_dinheiro(lucro_total),
        pecas,
        curva_a: curvas.0,
        curva_b: curvas.1,
        curva_c: curvas.2,
        itens: saida,
    })
}

// ---------------------------------------------------------------------------
// Parados
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parado {
    pub produto_id: String,
    pub codigo: String,
    pub nome: String,
    pub marca: String,
    pub unidade: String,
    pub local: String,
    pub estoque: String,
    pub valor: String,
    pub custo_unitario: String,
    pub data_ultima_venda: String,
    /// "Última venda em 12/03/2026" ou "Nunca vendeu".
    pub ultima_venda: String,
    /// "há 214 dias".
    pub ha: String,
    pub ultima_compra: String,
    #[serde(skip)]
    pub v_valor: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parados {
    pub dias: i64,
    pub quantidade: i64,
    pub valor: String,
    pub nunca_venderam: i64,
    pub itens: Vec<Parado>,
}

pub fn parados(conn: &Connection, busca: &str) -> Resultado<Parados> {
    let dias = dias_parado(conn)?;
    let limite = tempo::dias_atras(dias);
    let hoje = fiscal::hoje(conn)?;
    let mut c = conn.prepare(
        "WITH est AS (SELECT produto_id, SUM(quantidade) AS q FROM estoque_movimento GROUP BY produto_id),
              rz AS MATERIALIZED (SELECT produto_id, raiz FROM peca_raiz WHERE produto_id IS NOT NULL),
              uv_peca AS (SELECT vi.produto_id AS produto_id, MAX(v.criado_em) AS u FROM venda_item vi JOIN venda v ON v.id = vi.venda_id
                      WHERE v.tipo = 'venda' AND v.situacao = 'concluida' AND vi.produto_id IS NOT NULL
                      GROUP BY vi.produto_id),
              ue_peca AS (SELECT produto_id, MAX(criado_em) AS u FROM estoque_movimento
                      WHERE tipo IN ('compra', 'inicial') GROUP BY produto_id),
              uv AS (SELECT produto_id, MAX(u) AS u FROM (
                SELECT x.produto_id, x.u FROM uv_peca x WHERE x.produto_id NOT IN (SELECT produto_id FROM rz)
                UNION ALL SELECT rz.raiz, x.u FROM uv_peca x JOIN rz ON rz.produto_id = x.produto_id) GROUP BY produto_id),
              ue AS (SELECT produto_id, MAX(u) AS u FROM (
                SELECT x.produto_id, x.u FROM ue_peca x WHERE x.produto_id NOT IN (SELECT produto_id FROM rz)
                UNION ALL SELECT rz.raiz, x.u FROM ue_peca x JOIN rz ON rz.produto_id = x.produto_id) GROUP BY produto_id)
         SELECT p.id, p.codigo, p.nome, p.marca, p.unidade, p.local, est.q, p.custo,
                COALESCE(date(uv.u, 'localtime'), ''), COALESCE(date(ue.u, 'localtime'), ''),
                date(MAX(COALESCE(uv.u, ''), COALESCE(ue.u, ''), p.criado_em), 'localtime')
           FROM produto p
           JOIN est ON est.produto_id = p.id AND est.q > 0
           LEFT JOIN uv ON uv.produto_id = p.id
           LEFT JOIN ue ON ue.produto_id = p.id
          WHERE p.ativo = 1 AND p.tipo <> 'servico' AND MAX(COALESCE(uv.u, ''), COALESCE(ue.u, ''), p.criado_em) < ?1",
    )?;
    let filtro = texto::normalizar(busca);
    let mut itens = Vec::new();
    let mut nunca = 0;
    let linhas = c.query_map([&limite], |l| {
        Ok((
            l.get::<_, String>(0)?,
            l.get::<_, String>(1)?,
            l.get::<_, String>(2)?,
            l.get::<_, String>(3)?,
            l.get::<_, String>(4)?,
            l.get::<_, String>(5)?,
            l.get::<_, i64>(6)?,
            l.get::<_, i64>(7)?,
            l.get::<_, String>(8)?,
            l.get::<_, String>(9)?,
            l.get::<_, String>(10)?,
        ))
    })?;
    for linha in linhas {
        let (id, codigo, nome, marca, unidade, local, q, custo, uv, ue, referencia) = linha?;
        if uv.is_empty() {
            nunca += 1;
        }
        if !filtro.is_empty() && !texto::normalizar(&format!("{codigo} {nome} {marca} {local}")).contains(&filtro) {
            continue;
        }
        let valor = numeros::saturar((custo as i128 * q as i128 + 500) / 1000);
        let ha = crate::tempo::dias_entre(&referencia, &hoje);
        itens.push(Parado {
            produto_id: id,
            codigo,
            nome,
            marca,
            unidade,
            local,
            estoque: numeros::escrever_quantidade(q),
            valor: numeros::escrever_dinheiro(valor),
            custo_unitario: numeros::escrever_dinheiro(custo),
            data_ultima_venda: if uv.is_empty() { String::new() } else { fiscal::data_br(&uv) },
            ultima_venda: if uv.is_empty() {
                "Nunca vendeu".into()
            } else {
                format!("Última venda em {}", fiscal::data_br(&uv))
            },
            ha: format!("parada há {ha} dias"),
            ultima_compra: if ue.is_empty() { String::new() } else { format!("entrou em {}", fiscal::data_br(&ue)) },
            v_valor: valor,
        });
    }
    itens.sort_by(|a, b| b.v_valor.cmp(&a.v_valor).then_with(|| a.nome.cmp(&b.nome)));
    let total = numeros::soma(itens.iter().map(|i| i.v_valor))?;
    Ok(Parados {
        dias,
        quantidade: itens.len() as i64,
        valor: numeros::escrever_dinheiro(total),
        nunca_venderam: nunca,
        itens,
    })
}

/// Lista de compra para imprimir, por fornecedor.
#[cfg(test)]
pub fn lista_compra_html(conn: &Connection) -> Resultado<String> {
    lista_compra_html_com(conn, true)
}

/// A lista de compra para imprimir. R20 / DP-19 (decisão do proprietário, 25/11/2026): sem
/// `ve_custos`, sai sem o custo estimado e sem o custo de cada linha (D-09).
pub fn lista_compra_html_com(conn: &Connection, ve_custos: bool) -> Resultado<String> {
    use crate::impressao::escapar;
    let s = sugestao(conn, "")?;
    // E13 (revisão da fase 6): um grupo por fornecedor (pelo identificador,
    // não pelo nome: dois fornecedores com o mesmo nome saem separados).
    let mut grupos: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut add = |id: &str, forn: &str, linha: String| {
        let nome = if forn.is_empty() { "Sem fornecedor anterior".to_string() } else { forn.to_string() };
        match grupos.iter_mut().find(|g| g.0 == id) {
            Some(g) => g.2.push(linha),
            None => grupos.push((id.to_string(), nome, vec![linha])),
        }
    };
    for e in &s.encomendas {
        add(
            &e.v_fornecedor_id,
            &e.fornecedor,
            format!(
                "<tr><td>{}</td><td>{}</td><td><b>{}</b><br/><span class=\"nota\">Encomenda nº {} ({}) · {}</span></td><td class=\"num\"><b>{} {}</b></td><td class=\"num\">—</td></tr>",
                escapar(&e.codigo),
                escapar(&e.codigo_fornecedor),
                escapar(&e.descricao),
                e.numero,
                escapar(&e.caixa),
                escapar(&e.cliente),
                e.quantidade,
                escapar(&e.unidade)
            ),
        );
    }
    for i in &s.itens {
        add(
            &i.v_fornecedor_id,
            &i.fornecedor,
            format!(
                "<tr><td>{}</td><td>{}</td><td>{}{}<br/><span class=\"nota\">{} · {} · {}</span></td><td class=\"num\"><b>{} {}</b></td><td class=\"num\">{}</td></tr>",
                escapar(&i.codigo),
                escapar(&i.codigo_fornecedor),
                escapar(&i.nome),
                if i.marca.is_empty() { String::new() } else { format!(" · {}", escapar(&i.marca)) },
                escapar(&i.nome_prioridade),
                escapar(&i.tem),
                escapar(&i.ritmo),
                i.sugerido,
                escapar(&i.unidade),
                if ve_custos { i.custo_total.as_str() } else { "" }
            ),
        );
    }
    let mut h = String::new();
    let custo =
        if ve_custos { format!(" · custo estimado R$ {} (sem as encomendas)", s.custo_total) } else { String::new() };
    h.push_str(&format!(
        "<h1>Lista de compra</h1><p class=\"nota\">Para {} dias de venda · {} itens{}</p>",
        s.dias_compra,
        s.itens.len() + s.encomendas.len(),
        custo
    ));
    if grupos.is_empty() {
        h.push_str("<p>Nada a comprar agora.</p>");
    }
    for (_, forn, linhas) in grupos {
        h.push_str(&format!(
            "<p style=\"font-family:'Cormorant Garamond Ajustada'; font-size:15pt; font-weight:600; margin:12pt 0 2pt 0\">{}</p>",
            escapar(&forn)
        ));
        h.push_str(
            "<table class=\"itens\" width=\"100%\" cellspacing=\"0\"><tr><th width=\"9%\">CÓDIGO</th><th width=\"14%\">CÓD. FORNEC.</th>\
             <th width=\"55%\">PEÇA</th><th class=\"num\" width=\"11%\">COMPRAR</th><th class=\"num\" width=\"11%\">CUSTO</th></tr>",
        );
        for l in linhas {
            h.push_str(&l);
        }
        h.push_str("</table>");
    }
    Ok(h)
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos da reposição: o que comprar, mais vendidos e parados (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::despacho::{ler, Classe, Comando, Filtro, Pedido};
    use crate::erro::Resultado;
    use crate::reposicao;

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "estoque_sugestao", classe: Classe::Leitura, funcao: estoque_sugestao },
        // R-04: grava os dias escolhidos na tela de reposição.
        Comando { nome: "estoque_dias", classe: Classe::Caixa, funcao: estoque_dias },
        Comando { nome: "estoque_mais_vendidos", classe: Classe::Leitura, funcao: estoque_mais_vendidos },
        Comando { nome: "estoque_parados", classe: Classe::Leitura, funcao: estoque_parados },
    ];

    fn estoque_sugestao(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Filtro = ler(dados)?;
        let ve = p.ve_custos()?;
        let mut s = reposicao::sugestao(p.conn, &d.texto)?;
        // R20 / DP-19 (decisão do proprietário, 25/11/2026): o custo só para quem vê os
        // custos (D-09), também na lista do que comprar.
        if !ve {
            s.custo_total.clear();
            for i in &mut s.itens {
                i.custo.clear();
                i.custo_total.clear();
            }
        }
        // M3 da revisão: a tela mostra "—" e "só o gerente" (o padrão D-09), não um "R$" vazio.
        let mut v = json!(s);
        v["resultados"] = json!(ve);
        Ok(v)
    }

    fn estoque_dias(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Dias = ler(dados)?;
        // C8: os dias e o histórico, numa transação só.
        let tx = p.conn.transaction()?;
        let n = reposicao::salvar_dias(&tx, p.disp, p.usuario_id, &d.qual, &d.dias)?;
        tx.commit()?;
        Ok(json!(n))
    }

    fn estoque_mais_vendidos(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: MaisVendidos = ler(dados)?;
        let pode = p.pode_sem_senha("resultados")?;
        let mut v = json!(reposicao::mais_vendidos(p.conn, d.dias, &d.ordem, &d.texto)?);
        // D-01: lucro e margem só para quem pode ver os resultados.
        if !pode {
            v["lucro"] = json!("");
            if let Some(itens) = v["itens"].as_array_mut() {
                for it in itens {
                    it["lucro"] = json!("");
                    it["margem"] = json!("");
                }
            }
        }
        v["resultados"] = json!(pode);
        Ok(v)
    }

    fn estoque_parados(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Filtro = ler(dados)?;
        let pode = p.pode_sem_senha("resultados")?;
        Ok(parados_para_tela(&reposicao::parados(p.conn, &d.texto)?, pode))
    }

    pub(super) fn parados_para_tela(lista: &reposicao::Parados, pode: bool) -> Value {
        let mut v = json!(lista);
        // D-09: o valor parado é pelo custo (estoque × custo de cada peça).
        if !pode {
            v["valor"] = json!("");
            if let Some(itens) = v["itens"].as_array_mut() {
                for it in itens {
                    it["valor"] = json!("");
                    it["custoUnitario"] = json!("");
                }
            }
        }
        v["resultados"] = json!(pode);
        v
    }

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Dias {
        qual: String,
        dias: String,
    }

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct MaisVendidos {
        dias: i64,
        ordem: String,
        texto: String,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::vendas::{self, ItemEntrada, PagamentoEntrada, VendaEntrada};
    use crate::{caixa, produtos, usuarios};

    fn peca(b: &Banco, u: &str, nome: &str, custo: &str, estoque: &str) -> String {
        let mut f = produtos::ficha_nova(&b.conn).unwrap();
        f.nome = nome.into();
        f.custo = custo.into();
        f.estoque_inicial = estoque.into();
        produtos::salvar(&b.conn, &b.dispositivo, u, &f).unwrap()
    }

    fn vender(b: &Banco, u: &str, p: &str, q: &str, valor: &str) {
        let e = VendaEntrada {
            itens: vec![ItemEntrada { produto_id: p.into(), quantidade: q.into(), ..Default::default() }],
            tabela: 1,
            pagamentos: vec![PagamentoEntrada { forma: "pix".into(), valor: valor.into(), ..Default::default() }],
            ..Default::default()
        };
        vendas::concluir(&b.conn, &b.dispositivo, u, &e).unwrap();
    }

    #[test]
    fn r13_reposicao_ignora_a_propria_loja_sem_apagar_compras() {
        let b = Banco::em_memoria().unwrap();
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        let p = peca(&b, &u, "Filtro de teste", "10", "0");
        let q = peca(&b, &u, "Vela de teste", "5", "0");
        c.execute("UPDATE produto SET estoque_minimo=1000", []).unwrap();
        let mut ids = Vec::new();
        for (id, nome, doc, data) in [
            ("c1", "Fornecedor anterior", "11222333000181", "2026-11-01"),
            ("c2", "Loja de teste", "11444777000161", "2026-11-02"),
        ] {
            let mut f = crate::pessoas::ficha_nova(c, "fornecedor").unwrap();
            f.nome = nome.into();
            f.documento = doc.into();
            let fid = crate::pessoas::salvar(c, d, &u, &f).unwrap();
            c.execute(
                "INSERT INTO compra (id, fornecedor_id, situacao, lancada_em, criado_em, dispositivo)
                 VALUES (?1, ?2, 'lancada', ?3, ?3, ?4)",
                rusqlite::params![id, fid, data, d],
            )
            .unwrap();
            c.execute(
                "INSERT INTO compra_item (id, compra_id, ordem, quantidade, valor_produtos, produto_id, codigo_fornecedor)
                 VALUES (?1, ?1, 0, 1000, 1000, ?2, ?3)",
                rusqlite::params![id, p, nome],
            ).unwrap();
            ids.push(fid);
        }
        c.execute(
            "INSERT INTO compra_item (id, compra_id, ordem, quantidade, valor_produtos, produto_id)
             VALUES ('i3', 'c2', 1, 1000, 1000, ?1)",
            [&q],
        )
        .unwrap();
        assert_eq!(fornecedores(c).unwrap()[&p].0, ids[1]);
        config::gravar(c, "loja_cnpj", "11.444.777/0001-61").unwrap();
        let mapa = fornecedores(c).unwrap();
        assert_eq!(mapa[&p].0, ids[0]);
        assert_eq!(mapa[&p].2, "Fornecedor anterior");
        assert!(!mapa.contains_key(&q));
        assert_eq!(sugestao(c, "").unwrap().itens.len(), 2);
        assert_eq!(sugestao(c, "").unwrap().itens[0].minimo, "1");
        let html = lista_compra_html(c).unwrap();
        assert!(html.contains("Fornecedor anterior") && html.contains("Sem fornecedor anterior"));
        assert!(!html.contains("Loja de teste"));
        // A ficha pode ter sido corrigida. A chave conserva quem emitiu a nota.
        let chave = crate::nfe_xml::ler(crate::nfe_xml::EXEMPLO).unwrap().chave;
        c.execute("UPDATE compra SET chave=?1 WHERE id='c2'", [chave]).unwrap();
        config::gravar(c, "loja_cnpj", "11222333000181").unwrap();
        assert!(fornecedores(c).unwrap().is_empty(), "c1 pela ficha e c2 pela chave");
        assert_eq!(c.query_row("SELECT count(*) FROM compra", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
        assert_eq!(c.query_row("SELECT count(*) FROM compra_item", [], |r| r.get::<_, i64>(0)).unwrap(), 3);
    }

    #[test]
    fn sugere_compra_mostra_mais_vendidos_e_parados() {
        let b = Banco::em_memoria().unwrap();
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        caixa::abrir(c, d, &u, "Caixa 1", "0").unwrap();
        let filtro = peca(&b, &u, "Filtro de óleo", "10", "12"); // preço 20
        let vela = peca(&b, &u, "Vela", "5", "4"); // preço 10
        let farol = peca(&b, &u, "Farol Gol G3", "200", "2");

        // 9 filtros vendidos (peça nova: o ritmo conta 30 dias → 0,3 por dia).
        vender(&b, &u, &filtro, "9", "180");
        vender(&b, &u, &vela, "4", "40");
        let s = sugestao(c, "").unwrap();
        assert_eq!(s.dias_compra, 30);
        assert_eq!(s.itens.len(), 2);
        assert_eq!((s.itens[0].nome.as_str(), s.itens[0].nome_prioridade.as_str()), ("Vela", "Acabou"));
        assert_eq!(s.itens[0].sugerido, "4");
        assert_eq!(s.itens[1].nome_prioridade, "Acaba em 10 dias");
        // quer 9 para 30 dias, tem 3: comprar 6 × 10,00
        assert_eq!((s.itens[1].sugerido.as_str(), s.itens[1].custo_total.as_str()), ("6", "60,00"));
        assert_eq!(s.custo_total, "80,00");
        assert_eq!(sugestao(c, "vela").unwrap().itens.len(), 1);

        // Para 15 dias, o filtro (3 para 10 dias) pede só 2.
        assert!(salvar_dias(c, d, &u, "compra", "3").is_err());
        salvar_dias(c, d, &u, "compra", "15").unwrap();
        let s = sugestao(c, "filtro").unwrap();
        assert_eq!(s.itens[0].sugerido, "2");

        let m = mais_vendidos(c, 30, "valor", "").unwrap();
        assert_eq!((m.total.as_str(), m.pecas), ("220,00", 2));
        assert_eq!((m.itens[0].nome.as_str(), m.itens[0].curva.as_str()), ("Filtro de óleo", "A"));
        assert_eq!(m.itens[1].curva, "B");
        assert_eq!(m.itens[0].lucro, "90,00");
        let m = mais_vendidos(c, 30, "quantidade", "").unwrap();
        assert_eq!(m.itens[0].nome, "Filtro de óleo");

        // Farol sem vender: só fica "parado" depois de 180 dias.
        assert!(parados(c, "").unwrap().itens.is_empty());
        c.execute("UPDATE produto SET criado_em = '2025-01-10T12:00:00Z' WHERE id = ?1", [&farol]).unwrap();
        c.execute("UPDATE estoque_movimento SET criado_em = '2025-01-10T12:00:00Z' WHERE produto_id = ?1", [&farol])
            .unwrap();
        let p = parados(c, "").unwrap();
        assert_eq!(p.itens.len(), 1);
        assert_eq!((p.valor.as_str(), p.itens[0].ultima_venda.as_str()), ("400,00", "Nunca vendeu"));
        assert!(p.itens[0].data_ultima_venda.is_empty());
        assert_eq!(comandos::parados_para_tela(&p, true)["itens"][0]["custoUnitario"], "200,00");
        let restrito = comandos::parados_para_tela(&p, false);
        assert_eq!(restrito["itens"][0]["custoUnitario"], "");
        assert_eq!(restrito["itens"][0]["valor"], "");
        assert_eq!(restrito["valor"], "");
        assert!(lista_compra_html(c).unwrap().contains("Filtro de óleo"));
    }

    #[test]
    fn com09_reposicao_conserva_fornecedor_e_codigo_apos_juntar() {
        use crate::catalogo::codigos::{vincular_fornecedor, JaLigado};
        for com_ligacao in [false, true] {
            let mut b = Banco::em_memoria().unwrap();
            let (c, d) = (&b.conn, b.dispositivo.as_str());
            let u = usuarios::criar(c, d, "Teste", "1234", true).unwrap().id;
            caixa::abrir(c, d, &u, "Caixa 1", "0").unwrap();
            let antiga = peca(&b, &u, "Peça inicial", "10", "1");
            let outra = peca(&b, &u, "Peça intermediária", "10", "0");
            let raiz = peca(&b, &u, "Peça atual", "10", "0");
            let mut fp = crate::pessoas::ficha_nova(c, "fornecedor").unwrap();
            fp.nome = "Fornecedor teste".into();
            let f = crate::pessoas::salvar(c, d, &u, &fp).unwrap();
            c.execute(
                "INSERT INTO compra(id,fornecedor_id,situacao,lancada_em,criado_em,dispositivo)
                 VALUES ('c1',?1,'lancada','2026-01-02T03:04:05Z','2026-01-02T03:04:05Z',?2)",
                rusqlite::params![f, d],
            )
            .unwrap();
            c.execute(
                "INSERT INTO compra_item(id,compra_id,ordem,quantidade,valor_produtos,produto_id,codigo_fornecedor)
                 VALUES ('i1','c1',1,1000,1000,?1,'Original')",
                [&antiga],
            )
            .unwrap();
            if com_ligacao {
                assert!(vincular_fornecedor(c, &f, "Atual", &antiga, 1000, JaLigado::Manter).unwrap());
            }
            vender(&b, &u, &antiga, "1", "20");
            let tx = b.conn.transaction().unwrap();
            crate::api::juntar_pecas(&tx, d, &u, &antiga, &outra, false).unwrap();
            crate::api::juntar_pecas(&tx, d, &u, &outra, &raiz, false).unwrap();
            tx.commit().unwrap();
            let s = sugestao(&b.conn, "").unwrap();
            assert_eq!(s.itens.len(), 1);
            assert_eq!(s.itens[0].produto_id, raiz);
            assert_eq!(s.itens[0].fornecedor, "Fornecedor teste");
            assert_eq!(s.itens[0].codigo_fornecedor, if com_ligacao { "Atual" } else { "Original" });
            let original: String =
                b.conn.query_row("SELECT produto_id FROM compra_item WHERE id='i1'", [], |r| r.get(0)).unwrap();
            assert_eq!(original, antiga);
        }
    }

    /// F-2 (decisão do proprietário, 16/11/2026): duas ligações do mesmo fornecedor gravadas no mesmo segundo. O
    /// código do "O que comprar" sai de um desempate fixo (o menor código compacto), e não da ordem em que as linhas
    /// estão no banco, que muda de um caixa para outro (aqui, as duas ordens de gravação) e quando um código é
    /// corrigido (a ligação corrigida é regravada no fim da tabela).
    #[test]
    fn empate_de_data_no_codigo_do_fornecedor_e_fixo() {
        use crate::catalogo::codigos::{vincular_fornecedor, JaLigado, LinhaCodigoFornecedor};
        for ordem in [["00008373", "ZZ-2"], ["ZZ-2", "00008373"]] {
            let b = Banco::em_memoria().unwrap();
            let (c, d) = (&b.conn, b.dispositivo.as_str());
            let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
            let p = peca(&b, &u, "Filtro de óleo", "10", "0");
            let mut fp = crate::pessoas::ficha_nova(c, "fornecedor").unwrap();
            fp.nome = "Patral Peças".into();
            let f = crate::pessoas::salvar(c, d, &u, &fp).unwrap();
            for codigo in ordem {
                assert!(vincular_fornecedor(c, &f, codigo, &p, 1000, JaLigado::Manter).unwrap());
            }
            c.execute("UPDATE produto_fornecedor SET atualizado_em = '2026-01-02T03:04:05Z'", []).unwrap();
            c.execute(
                "INSERT INTO compra (id, fornecedor_id, situacao, lancada_em, criado_em, dispositivo)
                 VALUES ('c1', ?1, 'lancada', '2026-01-02T03:04:05Z', '2026-01-02T03:04:05Z', ?2)",
                rusqlite::params![f, d],
            )
            .unwrap();
            c.execute(
                "INSERT INTO compra_item (id, compra_id, ordem, quantidade, valor_produtos, produto_id)
                 VALUES ('i1', 'c1', 1, 1000, 1000, ?1)",
                [&p],
            )
            .unwrap();
            assert_eq!(fornecedores(c).unwrap()[&p].2, "00008373", "gravadas na ordem {ordem:?}");
            // Corrigir o 00008373 (outra forma compacta): a ligação é regravada no fim, e a escolha não muda.
            let mut ficha = produtos::ficha(c, &p).unwrap();
            ficha.codigos_fornecedor = ficha
                .fornecedores
                .iter()
                .map(|x| LinhaCodigoFornecedor {
                    fornecedor_id: x.fornecedor_id.clone(),
                    antes: x.codigo.clone(),
                    codigo: if x.codigo == "00008373" { "00008374".into() } else { x.codigo.clone() },
                })
                .collect();
            produtos::salvar(c, d, &u, &ficha).unwrap();
            assert_eq!(fornecedores(c).unwrap()[&p].2, "00008374", "depois da correção, gravadas na ordem {ordem:?}");
        }
    }
}

#[cfg(test)]
#[path = "../testes_primeiro_xml.rs"]
mod testes_primeiro_xml;
