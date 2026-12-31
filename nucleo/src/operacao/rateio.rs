//! Base comum de vendas, DRE, devoluções e comissões.
use crate::erro::Resultado;
use crate::numeros;
use rusqlite::Connection;

pub(super) enum Momento {
    Devolucao,
    Estorno,
    Vigentes,
}

/// Custo reposto e perda por defeito. Duas metades não podem devolver duas vezes o mesmo centavo.
/// A DRE lança a diferença na data de cada movimento. O ranking considera só as devoluções vigentes.
pub(super) fn custo_devolvido(
    conn: &Connection,
    id: &str,
    custo: i64,
    quantidade: i64,
    reposta: i64,
    momento: Momento,
) -> Resultado<(i64, i64)> {
    let (antes, reposto) = if quantidade % 1000 == 0 && reposta % 1000 == 0 {
        (0, 0)
    } else {
        // No mesmo segundo, primeiro entram as devoluções e depois os estornos, por id.
        // Para desfazer, a referência é o saldo logo depois do estorno.
        let filtro = match momento {
            Momento::Devolucao => {
                "(d.criado_em,i.id)<(a.criado_em,x.id)
                AND (d.cancelado_em IS NULL OR d.cancelado_em>=a.criado_em)"
            }
            Momento::Estorno => {
                "d.criado_em<=a.cancelado_em
                AND (d.cancelado_em IS NULL OR (d.cancelado_em,i.id)>(a.cancelado_em,x.id))"
            }
            Momento::Vigentes => "d.cancelado_em IS NULL AND (d.criado_em,i.id)<(a.criado_em,x.id)",
        };
        conn.prepare_cached(&format!(
            "SELECT COALESCE(SUM(i.quantidade),0),
                    COALESCE(SUM(CASE WHEN i.volta_estoque THEN i.quantidade ELSE i.da_encomenda END),0)
               FROM devolucao_item x JOIN devolucao a ON a.id=x.devolucao_id
               JOIN devolucao_item i ON i.venda_item_id=x.venda_item_id JOIN devolucao d ON d.id=i.devolucao_id
              WHERE x.id=?1 AND {filtro}"
        ))?
        .query_row([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
    };
    let valor = |q: i64| (i128::from(custo) * i128::from(q) + 500) / 1000;
    let volta = valor(reposto + reposta) - valor(reposto);
    let perda = valor(antes + quantidade) - valor(antes) - volta;
    Ok((numeros::saturar(volta), numeros::saturar(perda)))
}

/// A parte da comissão que um item devolvido (`di`, da venda `v`) desfaz. A devolução feita antes da migração 0053 não guardou
/// `base_comissao`, inclusive a que chega depois pela troca de dados: vale a proporção do total da venda, como era abatida.
/// Se a parcela devolvida também vale zero, a base zero é válida mesmo com valor antes do desconto.
pub(crate) const BASE_DEVOLVIDA: &str = "CASE WHEN di.base_comissao <> 0 OR di.valor_item = 0 OR di.valor = 0
    THEN di.base_comissao
    ELSE CAST(ROUND(COALESCE(1.0 * di.valor_item * v.total /
         NULLIF((SELECT SUM(x.total) FROM venda_item x WHERE x.venda_id = v.id), 0), 0)) AS INTEGER) END";

/// A parcela de desconto por item, na ordem da venda. O desconto geral
/// distribui os centavos restantes pelas maiores frações, primeiro em caso de empate.
pub(crate) fn ratear_desconto(desconto: i64, totais: &[i64]) -> Vec<i64> {
    let soma: i128 = totais.iter().map(|&t| i128::from(t)).sum();
    if desconto <= 0 || soma <= 0 {
        return vec![0; totais.len()];
    }
    let desconto = i128::from(desconto).min(soma);
    let mut partes = Vec::with_capacity(totais.len());
    let mut fracoes = Vec::with_capacity(totais.len());
    let mut sobra = desconto;
    for (n, &total) in totais.iter().enumerate() {
        let produto = desconto * i128::from(total);
        let parte = produto / soma;
        partes.push(parte as i64);
        sobra -= parte;
        fracoes.push((std::cmp::Reverse(produto % soma), n));
    }
    if sobra > 0 {
        fracoes.sort_unstable();
        for (_, n) in fracoes.into_iter().take(sobra as usize) {
            partes[n] += 1;
        }
    }
    partes
}

/// Por id do item, o total antes e depois do desconto geral. A parte de
/// cada linha é a mesma na devolução e no acerto posterior da comissão.
pub(crate) fn valores_dos_itens(
    conn: &Connection,
    venda: &str,
) -> Resultado<std::collections::HashMap<String, (i64, i64)>> {
    let total: i64 = conn.query_row("SELECT total FROM venda WHERE id=?1", [venda], |l| l.get(0))?;
    let mut c = conn.prepare_cached("SELECT id, total FROM venda_item WHERE venda_id=?1 ORDER BY ordem, id")?;
    let itens =
        c.query_map([venda], |l| Ok((l.get::<_, String>(0)?, l.get::<_, i64>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    let totais: Vec<_> = itens.iter().map(|i| i.1).collect();
    // Se ainda faltarem itens de outro caixa, nunca aumentar o valor dos que chegaram.
    let desconto = (numeros::soma(totais.iter().copied())? - total).max(0);
    let partes = ratear_desconto(desconto, &totais);
    Ok(itens.into_iter().zip(partes).map(|((id, bruto), parte)| (id, (bruto, bruto - parte))).collect())
}
