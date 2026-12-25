//! Os textos e as telas de conflito; resolver e manter todos; pago a mais.
//!
//! Parte do `troca::sync` (passo 5.1: o texto veio do sync.rs sem mudança,
//! fora a visibilidade `pub(super)`, que tem o mesmo alcance de antes).

use super::*;
use crate::caminhos::nome_do_caixa;

pub(super) const TEXTO_CORRIGIDO: &str = "Corrigido: o que foi pago (ou usado) não passa mais do valor";
const TEXTO_DEVOLVIDO_CORRIGIDO: &str = "Corrigido: as peças devolvidas não passam mais das vendidas";
const TEXTO_DE_NOVO_CORRIGIDO: &str = "Corrigido: uma das duas devoluções foi desfeita";

/// Os tipos de conflito que se corrigem sozinhos quando a conta deixa de passar (para o `IN` das consultas).
pub(super) const TIPOS_A_MAIS: &str = "'pago_a_mais', 'vale_a_mais', 'devolvido_a_mais', 'devolucao_de_novo'";

/// O que a decisão do gerente guarda para dizer de qual aviso ela é (veja `versoes::fechar_decididos`).
fn marca_do_aviso(tipo: &str) -> String {
    format!("aviso:{tipo}")
}

/// A mesma operação feita mais de uma vez com o mesmo documento, em caixas sem comunicação (ou porque voltou o caixa cuja
/// operação tinha parado no meio): (o comando, a tabela do documento, o tipo do aviso, o nome dele).
pub(super) const FEITAS_DE_NOVO: &[(&str, &str, &str, &str)] = &[
    ("compra_lancar", "compra", "lancamento", "Compra lançada mais de uma vez"),
    (crate::operacoes::ESTORNAR_COMPRA, "compra", "estorno_repetido", "Compra estornada mais de uma vez"),
    (crate::operacoes::DESFAZER_DEVOLUCAO, "devolucao", "desfazer_repetido", "Devolução desfeita mais de uma vez"),
    (crate::operacoes::CANCELAR_VENDA, "venda", "cancelamento_repetido", "Venda cancelada mais de uma vez"),
];

/// Como um deles se encerra.
pub(super) fn texto_corrigido(tipo: &str) -> &'static str {
    match tipo {
        "devolvido_a_mais" => TEXTO_DEVOLVIDO_CORRIGIDO,
        "devolucao_de_novo" => TEXTO_DE_NOVO_CORRIGIDO,
        _ => TEXTO_CORRIGIDO,
    }
}

/// (tabela, tipo do conflito, as que passam do valor, as operações de uma).
pub(super) const CONTAS_A_MAIS: &[(&str, &str, &str, &str)] = &[
    (
        "conta_receber",
        "pago_a_mais",
        "SELECT id FROM conta_receber_saldo WHERE cancelado_em IS NULL AND pago > valor",
        "SELECT group_concat(id, ',') FROM (SELECT r.id FROM recebimento_parcela rp JOIN recebimento r ON r.id = rp.recebimento_id
          WHERE rp.conta_id = ?1 AND r.estornado_em IS NULL AND rp.valor <> 0 ORDER BY r.criado_em, r.id)",
    ),
    (
        "conta_pagar",
        "pago_a_mais",
        "SELECT id FROM conta_pagar_saldo WHERE cancelado_em IS NULL AND pago > valor",
        "SELECT group_concat(id, ',') FROM (SELECT id FROM pagamento WHERE conta_pagar_id = ?1 AND estornado_em IS NULL
          ORDER BY criado_em, id)",
    ),
    (
        "vale",
        "vale_a_mais",
        // Decisão 6 (25/11/2026): o que o gerente já acertou (`acertado`) não conta mais como usado a mais.
        "SELECT id FROM vale_saldo WHERE cancelado_em IS NULL AND saldo + acertado < 0",
        "SELECT group_concat(id, ',') FROM (SELECT DISTINCT x.id FROM venda_pagamento p JOIN venda x ON x.id = p.venda_id
          WHERE p.vale_id = ?1 AND x.situacao = 'concluida' ORDER BY x.criado_em, x.id)",
    ),
    (
        "venda",
        "devolvido_a_mais",
        // BUG-20261224-D2VP: sem rede, dois caixas devolvem o mesmo item, ou um devolve e o outro cancela a venda.
        "SELECT DISTINCT venda_id FROM (
             SELECT i.venda_id FROM devolucao_item di
               JOIN devolucao d ON d.id = di.devolucao_id AND d.cancelado_em IS NULL
               JOIN venda_item i ON i.id = di.venda_item_id JOIN venda v ON v.id = i.venda_id
              GROUP BY i.id HAVING SUM(di.quantidade) > CASE v.situacao WHEN 'concluida' THEN i.quantidade ELSE 0 END)",
        "SELECT group_concat(id, ',') FROM (SELECT id FROM devolucao WHERE venda_id = ?1 AND cancelado_em IS NULL
          ORDER BY criado_em, id)",
    ),
];

/// R15 (R-03, decisão do proprietário de 25/11/2026, regra 15): a compensação pronta de uma conta paga a mais: o
/// estorno da operação que sobrou, com o dinheiro acertado pela regra do R14 (a gaveta aberta deste computador ou o
/// Caixa geral). Só existe quando é exata: a operação mais nova que tem exatamente o valor que passou e que é só desta
/// conta (o recebimento de várias parcelas reabriria as outras). O vale usado a mais (decisão 6 do proprietário):
/// a diferença vira dívida do cliente cadastrado, ou a loja assume (vale sem cadastro), com o registro.
pub struct Compensacao {
    /// "recebimento", "pagamento", "vale_divida" ou "vale_loja" (decisão 6).
    pub tabela: &'static str,
    pub id: String,
    pub texto: String,
}

pub(super) fn compensacao_de(
    conn: &Connection,
    tipo: &str,
    tabela: &str,
    chave: &str,
) -> Resultado<Option<Compensacao>> {
    let dinheiro = |v: i64| format!("R$ {}", crate::numeros::escrever_dinheiro(v));
    if tipo == "vale_a_mais" {
        // Decisão 6 do proprietário (25/11/2026): cliente cadastrado, a diferença vira dívida dele no crediário;
        // sem cadastro, a loja assume. Os dois com o registro, e o vale fica com a diferença acertada.
        let achado: Option<(i64, i64, String, String)> = conn
            .query_row(
                "SELECT numero, -(saldo + acertado), COALESCE(cliente_id, ''), cliente_nome FROM vale_saldo
                  WHERE id = ?1 AND cancelado_em IS NULL AND saldo + acertado < 0",
                [chave],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
            )
            .optional()?;
        return Ok(achado.map(|(numero, sobra, cliente_id, cliente)| {
            if cliente_id.is_empty() {
                Compensacao {
                    tabela: "vale_loja",
                    id: chave.to_string(),
                    texto: format!(
                        "A loja assume os {} que o vale-troca nº {numero} passou do valor (sem cliente cadastrado); \
                         fica o registro",
                        dinheiro(sobra)
                    ),
                }
            } else {
                Compensacao {
                    tabela: "vale_divida",
                    id: chave.to_string(),
                    texto: format!(
                        "Lançar os {} que o vale-troca nº {numero} passou do valor como dívida de {cliente} no \
                         crediário",
                        dinheiro(sobra)
                    ),
                }
            }
        }));
    }
    if tipo != "pago_a_mais" {
        return Ok(None);
    }
    match tabela {
        "conta_receber" => {
            let sobra: Option<i64> = conn
                .query_row(
                    "SELECT pago - valor FROM conta_receber_saldo WHERE id = ?1 AND cancelado_em IS NULL AND pago > valor",
                    [chave],
                    |l| l.get(0),
                )
                .optional()?;
            let Some(sobra) = sobra else { return Ok(None) };
            let achado: Option<(String, i64, String, String)> = conn
                .query_row(
                    "SELECT r.id, r.numero, r.dispositivo, r.forma FROM recebimento r JOIN recebimento_parcela rp ON rp.recebimento_id = r.id
                      WHERE rp.conta_id = ?1 AND rp.valor = ?2 AND r.estornado_em IS NULL AND r.forma <> 'devolucao'
                        AND NOT EXISTS (SELECT 1 FROM recebimento_parcela o
                                         WHERE o.recebimento_id = r.id AND o.conta_id <> ?1 AND o.valor <> 0)
                      ORDER BY r.criado_em DESC, r.id DESC LIMIT 1",
                    params![chave, sobra],
                    |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
                )
                .optional()?;
            Ok(achado.map(|(id, numero, disp, forma)| {
                let caixa = nome_do_caixa(conn, &disp).unwrap_or_default();
                let onde = if caixa.is_empty() { "de outro caixa".to_string() } else { format!("do {caixa}") };
                Compensacao {
                    tabela: "recebimento",
                    id,
                    texto: format!(
                        "Estornar o recebimento Nº {numero} {onde}, de {}{}",
                        dinheiro(sobra),
                        if forma == "dinheiro" {
                            ": o dinheiro é devolvido ao cliente pela gaveta aberta deste computador (sem caixa \
                             aberto, pelo Caixa geral)"
                        } else {
                            ""
                        }
                    ),
                }
            }))
        }
        "conta_pagar" => {
            let sobra: Option<i64> = conn
                .query_row(
                    "SELECT pago - valor FROM conta_pagar_saldo WHERE id = ?1 AND cancelado_em IS NULL AND pago > valor",
                    [chave],
                    |l| l.get(0),
                )
                .optional()?;
            let Some(sobra) = sobra else { return Ok(None) };
            let achado: Option<(String, String)> = conn
                .query_row(
                    "SELECT id, dispositivo FROM pagamento WHERE conta_pagar_id = ?1 AND valor = ?2 AND estornado_em IS NULL
                      ORDER BY criado_em DESC, id DESC LIMIT 1",
                    params![chave, sobra],
                    |l| Ok((l.get(0)?, l.get(1)?)),
                )
                .optional()?;
            Ok(achado.map(|(id, disp)| {
                let caixa = nome_do_caixa(conn, &disp).unwrap_or_default();
                let onde = if caixa.is_empty() { "em outro caixa".to_string() } else { format!("no {caixa}") };
                Compensacao {
                    tabela: "pagamento",
                    id,
                    texto: format!(
                        "Estornar o pagamento de {} feito {onde}: o valor volta como no estorno pela tela do A pagar",
                        dinheiro(sobra)
                    ),
                }
            }))
        }
        _ => Ok(None),
    }
}

/// R15: a compensação pronta do conflito `conflito_id`, se ainda há uma (o conflito aberto e a conta ainda passando
/// do valor). Só lê: quem faz o estorno é o comando `conflito_compensar` (no serviço, para o `sync` não depender do
/// Receber nem do Pagar).
pub fn compensacao_do_conflito(conn: &Connection, conflito_id: i64) -> Resultado<Option<Compensacao>> {
    let k: Option<(String, String, String, String, Option<String>)> = conn
        .query_row(
            "SELECT tipo, tabela, chave, perdeu, resolvido_em FROM sync_conflito WHERE id = ?1",
            [conflito_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
        )
        .optional()?;
    let Some((tipo, tabela, chave, perdeu, resolvido)) = k else {
        return Err(Erro::NaoEncontrado("Conflito".into()));
    };
    if resolvido.is_some() || !ainda_a_mais(conn, &tipo, &tabela, &chave, &perdeu)? {
        return Ok(None);
    }
    compensacao_de(conn, &tipo, &tabela, &chave)
}

/// R-03: a conta (ou o vale) continua passando do valor? A devolução feita de novo: as duas continuam valendo? (Só lê.)
pub(super) fn ainda_a_mais(conn: &Connection, tipo: &str, tabela: &str, chave: &str, perdeu: &str) -> Resultado<bool> {
    if tipo == "devolucao_de_novo" {
        let ativas: i64 = conn.query_row(
            "SELECT COUNT(*) FROM devolucao WHERE cancelado_em IS NULL
                AND id IN (SELECT value FROM json_each('[\"' || replace(?1, ',', '\",\"') || '\"]'))",
            [perdeu],
            |l| l.get(0),
        )?;
        return Ok(ativas > 1);
    }
    let sql = match (tipo, tabela) {
        ("pago_a_mais", "conta_receber") => {
            "SELECT EXISTS (SELECT 1 FROM conta_receber_saldo WHERE id = ?1 AND cancelado_em IS NULL AND pago > valor)"
        }
        ("pago_a_mais", "conta_pagar") => {
            "SELECT EXISTS (SELECT 1 FROM conta_pagar_saldo WHERE id = ?1 AND cancelado_em IS NULL AND pago > valor)"
        }
        ("vale_a_mais", _) => {
            "SELECT EXISTS (SELECT 1 FROM vale_saldo WHERE id = ?1 AND cancelado_em IS NULL AND saldo + acertado < 0)"
        }
        ("devolvido_a_mais", _) => {
            "SELECT EXISTS (SELECT 1 FROM devolucao d JOIN devolucao_item di ON di.devolucao_id = d.id
                              JOIN venda_item i ON i.id = di.venda_item_id JOIN venda v ON v.id = d.venda_id
                             WHERE d.venda_id = ?1 AND d.cancelado_em IS NULL
                             GROUP BY i.id
                            HAVING SUM(di.quantidade) > CASE v.situacao WHEN 'concluida' THEN i.quantidade ELSE 0 END)"
        }
        _ => return Ok(true),
    };
    Ok(conn.query_row(sql, [chave], |l| l.get(0))?)
}

/// R-03: o texto do conflito, com o que o gerente precisa para achar as
/// operações (quem, quanto, em que caixas).
pub(super) fn texto_a_mais(
    conn: &Connection,
    tipo: &str,
    tabela: &str,
    chave: &str,
    perdeu: &str,
) -> Resultado<String> {
    let ops: Vec<&str> = perdeu.split(',').filter(|x| !x.is_empty()).collect();
    let dinheiro = |v: i64| format!("R$ {}", crate::numeros::escrever_dinheiro(v));
    let lista = |sql: &str| -> Resultado<Vec<String>> {
        let mut v = Vec::new();
        for id in &ops {
            if let Some((numero, valor, disp, estornado)) = conn
                .query_row(sql, [id], |l| {
                    Ok((l.get::<_, i64>(0)?, l.get::<_, i64>(1)?, l.get::<_, String>(2)?, l.get::<_, bool>(3)?))
                })
                .optional()?
            {
                let caixa = nome_do_caixa(conn, &disp)?;
                let quem = if caixa.is_empty() { "outro caixa".to_string() } else { caixa };
                let n = if numero > 0 { format!("Nº {numero} ") } else { String::new() };
                let fim = match (estornado, tipo) {
                    (false, _) => "",
                    (true, "devolvido_a_mais" | "devolucao_de_novo") => " (já desfeita)",
                    (true, _) => " (já estornado)",
                };
                v.push(format!("{n}no {quem}: {}{fim}", dinheiro(valor)));
            }
        }
        Ok(v)
    };
    Ok(match (tipo, tabela) {
        ("devolucao_de_novo", _) => {
            let (numero, caixa): (i64, String) =
                conn.query_row("SELECT numero, caixa_nome FROM venda WHERE id = ?1", [chave], |l| {
                    Ok((l.get(0)?, l.get(1)?))
                })?;
            let devolucoes =
                lista("SELECT numero, valor, dispositivo, cancelado_em IS NOT NULL FROM devolucao WHERE id = ?1")?;
            let quais = match devolucoes.as_slice() {
                [primeira, depois] => {
                    format!("devolução {primeira}, a que tinha sido arquivada, e devolução {depois}, feita depois")
                }
                _ => format!("devolução {}", devolucoes.join(" e ")),
            };
            let houve = format!(
                "Uma devolução da venda Nº {numero} ({caixa}) parou no meio do caminho para outro computador e foi \
                 arquivada lá, e ali a venda teve outra devolução. Agora as duas chegaram"
            );
            if ainda_a_mais(conn, tipo, tabela, chave, perdeu)? {
                format!(
                    "{houve}, e as duas valem: {quais}. Confira com o cliente quanto ele recebeu, e as peças na \
                     prateleira. Se foi a mesma devolução, desfaça a que sobrou em Trocas e devoluções: o estoque e o \
                     valor se acertam. Se foram peças diferentes, toque em Entendi. Nada foi apagado sozinho.",
                )
            } else {
                format!("{houve}: {quais}. O estoque e o valor já estão certos com o que foi desfeito.")
            }
        }
        ("devolvido_a_mais", _) => {
            let (numero, caixa, cancelada): (i64, String, bool) = conn.query_row(
                "SELECT numero, caixa_nome, situacao <> 'concluida' FROM venda WHERE id = ?1",
                [chave],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
            )?;
            let devolucoes =
                lista("SELECT numero, valor, dispositivo, cancelado_em IS NOT NULL FROM devolucao WHERE id = ?1")?;
            format!(
                "As mesmas peças da venda Nº {numero} ({caixa}) voltaram mais de uma vez, em caixas sem rede: \
                 devolução {}{}. Confira com o cliente quanto ele recebeu, e as peças na prateleira. Se foi uma \
                 devolução só, desfaça a que sobrou em Trocas e devoluções: o estoque e o valor se acertam. Nada foi \
                 apagado sozinho.",
                devolucoes.join(" e "),
                if cancelada { ", e a venda foi cancelada" } else { "" },
            )
        }
        ("pago_a_mais", "conta_receber") => {
            let (cliente, valor, pago, venc, parcela, parcelas): (String, i64, i64, String, i64, i64) = conn
                .query_row(
                    "SELECT COALESCE(p.nome, ''), s.valor, s.pago, s.vencimento, s.parcela, s.parcelas
                   FROM conta_receber_saldo s LEFT JOIN pessoa p ON p.id = s.cliente_id WHERE s.id = ?1",
                    [chave],
                    |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?)),
                )?;
            let recebimentos = lista(
                "SELECT r.numero, rp.valor, r.dispositivo, r.estornado_em IS NOT NULL
                   FROM recebimento r JOIN recebimento_parcela rp ON rp.recebimento_id = r.id
                  WHERE r.id = ?1 AND rp.valor <> 0",
            )?;
            format!(
                "A parcela {parcela}/{parcelas} de {cliente} ({}, vencimento {}) foi recebida mais de uma vez em caixas \
                 sem rede: {}. Recebido no total: {}. Confira com o cliente e estorne o recebimento que sobrou em \
                 Receber (o estorno fica no histórico). Nada foi apagado sozinho.",
                dinheiro(valor),
                crate::fiscal::data_br(&venc),
                recebimentos.join(" e "),
                dinheiro(pago)
            )
        }
        ("pago_a_mais", "conta_pagar") => {
            let (fornecedor, descricao, valor, pago, venc): (String, String, i64, i64, String) = conn.query_row(
                "SELECT COALESCE(p.nome, ''), s.descricao, s.valor, s.pago, s.vencimento
                   FROM conta_pagar_saldo s LEFT JOIN pessoa p ON p.id = s.fornecedor_id WHERE s.id = ?1",
                [chave],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
            )?;
            let pagamentos =
                lista("SELECT 0, valor, dispositivo, estornado_em IS NOT NULL FROM pagamento WHERE id = ?1")?;
            format!(
                "A conta de {fornecedor}{} ({}, vencimento {}) foi paga mais de uma vez em caixas sem rede: {}. Pago no \
                 total: {}. Confira com o fornecedor e estorne o pagamento que sobrou em Pagar (o estorno fica no \
                 histórico). Nada foi apagado sozinho.",
                if descricao.is_empty() { String::new() } else { format!(" — {descricao}") },
                dinheiro(valor),
                crate::fiscal::data_br(&venc),
                pagamentos.join(" e "),
                dinheiro(pago)
            )
        }
        _ => {
            let (numero, cliente, valor, saldo): (i64, String, i64, i64) = conn.query_row(
                "SELECT numero, cliente_nome, valor, saldo FROM vale_saldo WHERE id = ?1",
                [chave],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
            )?;
            let vendas = lista(
                "SELECT x.numero, COALESCE((SELECT SUM(valor) FROM venda_pagamento WHERE venda_id = x.id AND vale_id IS NOT NULL), 0),
                        x.dispositivo, x.situacao <> 'concluida'
                   FROM venda x WHERE x.id = ?1",
            )?;
            format!(
                "O vale-troca Nº {numero}{} ({}) foi usado além do valor em caixas sem rede: vendas {}. Usado no total: \
                 {}. Confira com o cliente: a compensação pronta acerta a diferença (dívida no crediário do cliente \
                 cadastrado, ou a loja assume), ou cancele a venda que sobrou. Nada foi apagado sozinho.",
                if cliente.is_empty() { String::new() } else { format!(" de {cliente}") },
                dinheiro(valor),
                vendas.join(" e "),
                dinheiro(valor - saldo)
            )
        }
    })
}

/// Tabelas em que o gerente pode escolher "usar a versão que perdeu"
/// (cadastros). Nas de dinheiro e movimento (vendas, caixa, contas), mexer
/// assim poderia desequilibrar as contas: lá o gerente só fica ciente e
/// corrige pela tela de cada coisa.
pub(super) const PODE_USAR: &[&str] = &[
    "produto",
    "produto_preco",
    "produto_aplicacao",
    "produto_equivalente",
    "produto_fornecedor",
    "pessoa",
    "pessoa_veiculo",
    "tabela_preco",
    "regra_st",
    "unidade",
    "categoria",
    "conta_loja",
    "config",
];

/// O nome de cada tabela no item "Conferência entre caixas" (passo 5.4; RC2-1).
/// O resumo é por tabela, então o item diz a tabela de verdade (o
/// [`nome_da_tabela`] junta várias tabelas num nome só, como "Peça" para a
/// peça, os preços, os GTINs etc., e é o que as pendências, as referências e
/// os conflitos de registro mostram; esses não mudam).
pub(super) fn nome_no_resumo(t: &str) -> &'static str {
    match t {
        "config" => "Lista de configurações da loja",
        "usuario" => "Lista de usuários",
        "tabela_preco" => "Lista de tabelas de preço",
        "regra_st" => "Lista de regras de substituição tributária",
        "unidade" => "Lista de unidades",
        "produto" => "Lista de peças",
        "produto_preco" => "Lista de preços das peças",
        "produto_aplicacao" => "Lista de aplicações das peças",
        "produto_equivalente" => "Lista de equivalências das peças",
        "produto_fornecedor" => "Lista de códigos dos fornecedores das peças",
        "produto_codigo_antigo" => "Lista de códigos antigos das peças",
        "produto_gtin" => "Lista de códigos de barras (GTIN) das peças",
        "produto_juncao" => "Lista de peças juntadas",
        "produto_apagado" => "Lista de peças apagadas",
        "faixa_codigo" => "Lista de faixas de códigos das peças",
        "estoque_movimento" => "Lista de movimentos de estoque",
        "pessoa" => "Lista de clientes e fornecedores",
        "pessoa_veiculo" => "Lista de veículos dos clientes",
        "compra" => "Lista de compras",
        "compra_item" => "Lista de itens das compras",
        "caixa_sessao" => "Lista de aberturas e fechamentos de caixa",
        "caixa_movimento" => "Lista de sangrias e suprimentos",
        "venda" => "Lista de vendas",
        "venda_item" => "Lista de itens das vendas",
        "venda_pagamento" => "Lista de pagamentos das vendas",
        "conta_receber" => "Lista de contas a receber",
        "recebimento" => "Lista de recebimentos",
        "recebimento_parcela" => "Lista de parcelas recebidas",
        "conta_loja" => "Lista de contas da loja",
        "categoria" => "Lista de categorias",
        "conta_pagar" => "Lista de contas a pagar",
        "pagamento" => "Lista de pagamentos de contas",
        "movimento_conta" => "Lista de movimentos das contas",
        "cheque" => "Lista de cheques",
        "comissao_fechamento" => "Lista de fechamentos de comissão",
        "meta" => "Lista de metas",
        "encomenda" => "Lista de encomendas",
        "devolucao" => "Lista de trocas e devoluções",
        "devolucao_item" => "Lista de itens das trocas e devoluções",
        "vale" => "Lista de vales-troca",
        "ordem_servico" => "Lista de ordens de serviço",
        "ordem_servico_item" => "Lista de itens das ordens de serviço",
        "auditoria" => "Histórico",
        "sync_resolucao" => "Lista de decisões do gerente sobre diferenças entre caixas",
        "trabalho" => "Lista de rascunhos",
        "trabalho_conclusao" => "Lista de rascunhos concluídos",
        "trabalho_linhagem" => "Lista de vínculos entre rascunhos",
        "vocabulario_uso" => "Lista de palavras aprendidas pelo corretor",
        "vocabulario_esquecido" => "Lista de palavras esquecidas pelo corretor",
        "usuario_preferencia" => "Lista de preferências dos usuários",
        "conta_uso" => "Lista de uso das contas",
        outra => nome_da_tabela(outra),
    }
}

pub(super) fn nome_da_tabela(t: &str) -> &'static str {
    match t {
        "produto"
        | "produto_preco"
        | "produto_aplicacao"
        | "produto_equivalente"
        | "produto_fornecedor"
        | "produto_codigo_antigo"
        | "produto_gtin"
        | "produto_juncao"
        | "produto_apagado" => "Peça",
        "faixa_codigo" => "Faixa de códigos das peças",
        "trabalho" | "trabalho_conclusao" => "Rascunho",
        "vocabulario_uso" | "vocabulario_esquecido" => "Palavra aprendida pelo corretor",
        "usuario_preferencia" => "Preferência do usuário",
        "conta_uso" => "Uso da conta",
        "pessoa" | "pessoa_veiculo" => "Cliente ou fornecedor",
        "usuario" => "Usuário",
        "config" => "Configuração da loja",
        "tabela_preco" => "Tabela de preço",
        "venda" | "venda_item" | "venda_pagamento" => "Venda",
        "caixa_sessao" | "caixa_movimento" => "Caixa",
        "conta_receber" | "recebimento" | "recebimento_parcela" => "Contas a receber",
        "conta_pagar" | "pagamento" => "Contas a pagar",
        "conta_loja" | "movimento_conta" | "categoria" => "Financeiro",
        "cheque" => "Cheque",
        "encomenda" => "Encomenda",
        "devolucao" | "devolucao_item" | "vale" => "Troca",
        "ordem_servico" | "ordem_servico_item" => "Ordem de serviço",
        "compra" | "compra_item" => "Compra",
        _ => "Registro",
    }
}

/// Um conflito para a lista do gerente.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflito {
    pub id: i64,
    pub tipo: String,
    pub o_que: String,
    pub texto: String,
    pub quando: String,
    /// Caixa da versão que perdeu.
    pub caixa: String,
    /// Caixa da versão que vale agora.
    pub caixa_ficou: String,
    /// "concorrente" (feitas sem uma ver a outra) ou "incerta" (não deu
    /// para saber a ordem, por exemplo depois de restaurar um backup).
    pub certeza: String,
    /// O que mudou: campo, valor que ficou, valor que perdeu.
    pub campos: Vec<Value>,
    pub pode_usar: bool,
    pub resolvido: String,
    /// 9b (C8, dev3.3): a tabela e o id do registro, quando a chave é de um id só (senão, vazio): o
    /// Histórico filtra por eles quando a ligação é inequívoca.
    pub tabela: String,
    pub registro_id: String,
    /// R15 (R-03): a compensação pronta (o texto do botão), ou vazio quando não há uma exata.
    pub compensacao: String,
    /// B2 da revisão R3: a operação que a proposta estorna (o comando confere que é a mesma que o gerente viu).
    pub compensacao_operacao: String,
    /// R13 (definição final 4): na junção em disputa, a peça juntada e as duas peças onde cada caixa a juntou
    /// (`{produtoId, opcoes: [{id, nome, vale}]}`); senão, nulo.
    pub juncao: Value,
    /// R12 (DP-41): no código do fornecedor em disputa, as duas peças (`[{id, nome}]`, a que vale primeiro), para o
    /// "São a mesma peça: juntar"; senão, nulo.
    pub mesma_peca: Value,
}

/// R12: a chave `(fornecedor, código)` de um conflito de `produto_fornecedor`.
fn chave_do_fornecedor(chave: &str) -> Option<(String, String)> {
    match serde_json::from_str::<Vec<Value>>(chave).ok().as_deref() {
        Some([Value::String(f), Value::String(c)]) => Some((f.clone(), c.clone())),
        _ => None,
    }
}

/// Nome do campo para a tela.
/// O que falta fazer depois de escolher um lucro sugerido.
pub const TEXTO_REAPLICAR_DEPOIS: &str = "Os preços das peças não mudam sozinhos: depois de escolher, use Reaplicar a \
     tabela, em Configurações › Tabelas de preço.";

/// "123 · FILTRO DE ÓLEO, na tabela REVENDA": de que preço é a linha. `None` se a peça ainda não chegou.
fn peca_e_tabela(conn: &Connection, chave: &str) -> Resultado<Option<String>> {
    let Ok((peca, tabela)) = serde_json::from_str::<(String, i64)>(chave) else { return Ok(None) };
    Ok(conn
        .query_row(
            "SELECT p.codigo || ' · ' || p.nome || ', na tabela ' || t.nome FROM produto p, tabela_preco t
              WHERE p.id = ?1 AND t.numero = ?2",
            params![peca, tabela],
            |l| l.get(0),
        )
        .optional()?)
}

/// Etapa B da 0.9.20: a versão do preço que o gerente escolheu entra como uma nova, feita em cima da que vale. Se a que
/// vale é a protegida e a escolhida não, a contagem da linha avança: a proteção de antes, que ainda pode chegar de outro
/// caixa, não vence a escolha.
fn com_a_geracao_que_vale(dados: String, atual: i64) -> Resultado<String> {
    let mut v: Value = serde_json::from_str(&dados)?;
    let protegido = v["protegido"].as_i64().unwrap_or(0);
    let minima = (atual - protegido + 1).max(0) / 2;
    if let Some(m) = v.as_object_mut() {
        let dela = m.get("geracao").and_then(Value::as_i64).unwrap_or(0);
        m.insert("geracao".into(), json!(dela.max(minima)));
    }
    Ok(v.to_string())
}

pub(super) fn nome_do_campo(campo: &str) -> String {
    let n = match campo {
        "nome" => "Nome",
        "preco" => "Preço",
        "custo" => "Custo",
        "lucro" => "Lucro",
        // 0.9.20 (peças e preços): a peça que segue as tabelas e os dois lucros sugeridos de cada tabela.
        "protegido" => "Acompanhar tabela principal",
        "lucro_padrao" => "Lucro peça",
        "lucro_servico" => "Lucro serviço",
        "codigo" => "Código",
        "codigo_barras" => "Código de barras",
        "codigo_original" => "Código original",
        "marca" => "Marca",
        "unidade" => "Unidade",
        "local" => "Local",
        "ativo" => "Ativo",
        "estoque_minimo" => "Estoque mínimo",
        "desconto_maximo" => "Desconto máximo",
        "observacoes" => "Observações",
        "telefone" => "Telefone",
        "email" => "E-mail",
        "documento" => "CPF/CNPJ",
        "limite_credito" => "Limite de crédito",
        "gerente" => "Gerente",
        "senha_hash" => "Senha",
        "valor" => "Valor",
        "situacao" => "Situação",
        "(apagado)" => "Apagado",
        outro => return outro.replace('_', " "),
    };
    n.into()
}

/// Colunas em centavos.
pub(super) const DINHEIRO: &[&str] =
    &["preco", "custo", "valor", "total", "subtotal", "desconto", "limite_credito", "saldo_inicial", "oferta_preco"];

pub(super) fn valor_curto(v: Option<&Value>, campo: &str) -> String {
    if campo == "senha_hash" {
        return "(senha)".into();
    }
    if let (true, Some(n)) = (DINHEIRO.contains(&campo), v.and_then(|x| x.as_i64())) {
        return format!("R$ {}", crate::numeros::escrever_dinheiro(n));
    }
    if campo == "protegido" {
        // Guardado ao contrário do que a ficha mostra: preço mudado à mão = não acompanha.
        return match v.and_then(|x| x.as_i64()) {
            Some(0) => "sim".into(),
            Some(_) => "não".into(),
            None => "—".into(),
        };
    }
    if matches!(campo, "lucro" | "lucro_padrao" | "lucro_servico" | "desconto_maximo") {
        if let Some(n) = v.and_then(|x| x.as_i64()) {
            return format!("{}%", crate::numeros::escrever_percentual(n));
        }
    }
    match v {
        None | Some(Value::Null) => "—".into(),
        Some(Value::String(t)) => t.chars().take(80).collect(),
        Some(outro) => outro.to_string().chars().take(80).collect(),
    }
}

/// Conflitos abertos (e os últimos resolvidos), mais novos primeiro.
pub fn conflitos(conn: &Connection) -> Resultado<Vec<Conflito>> {
    #[allow(clippy::type_complexity)]
    let linhas: Vec<(i64, String, String, String, String, String, Option<String>, Option<String>, String, String)> = {
        let mut c = conn.prepare(
            "SELECT id, tipo, tabela, chave, perdeu, quando, dados_perdeu, resolucao, dispositivo, certeza
               FROM sync_conflito k
              WHERE resolvido_em IS NULL OR id > (SELECT COALESCE(MAX(id), 0) - 30 FROM sync_conflito)
              ORDER BY resolvido_em IS NOT NULL, id DESC LIMIT 200",
        )?;
        let l = c.query_map([], |l| {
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
        })?;
        l.collect::<Result<_, _>>()?
    };
    let mut lista = Vec::new();
    for (id, tipo, tabela, chave, perdeu, quando, dados_perdeu, resolucao, dispositivo, certeza) in linhas {
        let mut k = Conflito {
            id,
            tipo: tipo.clone(),
            o_que: nome_da_tabela(&tabela).into(),
            texto: String::new(),
            quando: crate::fiscal::data_local_br(conn, &quando).unwrap_or(quando.clone()),
            caixa: nome_do_caixa(conn, &dispositivo)?,
            caixa_ficou: String::new(),
            certeza: certeza.clone(),
            campos: Vec::new(),
            pode_usar: false,
            resolvido: resolucao.unwrap_or_default(),
            tabela: tabela.clone(),
            registro_id: match serde_json::from_str::<Vec<Value>>(&chave).ok().as_deref() {
                Some([Value::String(id)]) => id.clone(),
                _ => String::new(),
            },
            compensacao: String::new(),
            compensacao_operacao: String::new(),
            juncao: Value::Null,
            mesma_peca: Value::Null,
        };
        match tipo.as_str() {
            "orcamento" => {
                let mut c = conn.prepare(
                    "SELECT numero, caixa_nome FROM venda WHERE id IN (SELECT value FROM json_each('[\"' || replace(?1, ',', '\",\"') || '\"]')) ORDER BY id",
                )?;
                let vendas: Vec<String> = c
                    .query_map([&perdeu], |l| Ok(format!("Nº {} ({})", l.get::<_, i64>(0)?, l.get::<_, String>(1)?)))?
                    .collect::<Result<_, _>>()?;
                let numero: Option<i64> =
                    conn.query_row("SELECT numero FROM venda WHERE id = ?1", [&chave], |l| l.get(0)).optional()?;
                k.o_que = "Orçamento".into();
                k.texto = format!(
                    "O orçamento Nº {} virou mais de uma venda em caixas sem rede: {}. Cancele a venda que sobrou (se o cliente pagou uma vez só).",
                    numero.map(|n| n.to_string()).unwrap_or_else(|| "?".into()),
                    vendas.join(" e ")
                );
            }
            "trabalho_conclusao" => {
                let mut c = conn.prepare(
                    "SELECT tipo, numero, caixa_nome FROM venda
                      WHERE id IN (SELECT value FROM json_each('[\"' || replace(?1, ',', '\",\"') || '\"]'))
                      ORDER BY id",
                )?;
                let documentos: Vec<String> = c
                    .query_map([&perdeu], |l| {
                        Ok(format!(
                            "{} nº {} ({})",
                            l.get::<_, String>(0)?,
                            l.get::<_, i64>(1)?,
                            l.get::<_, String>(2)?
                        ))
                    })?
                    .collect::<Result<_, _>>()?;
                if documentos.len() != perdeu.split(',').count() {
                    let mut referencias = Vec::new();
                    let mut consulta = conn.prepare_cached(
                        "SELECT c.comando,
                                CASE c.comando
                                  WHEN 'receber_baixar' THEN
                                    (SELECT 'Recebimento nº ' || numero || ' (' || caixa_nome || ')'
                                       FROM recebimento WHERE id = c.documento_id)
                                  WHEN 'receber_lancar' THEN
                                    (SELECT 'Dívida de ' || p.nome || ' · ' || cr.descricao ||
                                            ' · ' || cr.parcelas || ' parcela(s)'
                                       FROM conta_receber cr JOIN pessoa p ON p.id = cr.cliente_id
                                      WHERE cr.id = c.documento_id)
                                  WHEN 'devolucao_gravar' THEN
                                    (SELECT 'Devolução nº ' || numero || ' (' || caixa_nome || ')'
                                       FROM devolucao WHERE id = c.documento_id)
                                  WHEN 'caixa_fechar' THEN
                                    (SELECT 'Fechamento do ' || caixa_nome
                                       FROM caixa_sessao WHERE id = c.documento_id)
                                  WHEN 'compra_lancar' THEN
                                    (SELECT 'Compra nº ' || COALESCE(NULLIF(numero, ''), 'sem número')
                                       FROM compra WHERE id = c.documento_id)
                                  WHEN 'produto_salvar' THEN
                                    (SELECT 'Peça ' || codigo || ' · ' || nome
                                       FROM produto WHERE id = c.documento_id)
                                  WHEN 'pessoa_salvar' THEN
                                    (SELECT 'Cadastro ' || codigo || ' · ' || nome
                                       FROM pessoa WHERE id = c.documento_id)
                                  WHEN 'os_salvar' THEN
                                    (SELECT 'Ordem de serviço nº ' || numero || ' (' || caixa_nome || ')'
                                       FROM ordem_servico WHERE id = c.documento_id)
                                  WHEN 'os_rascunho_salvar' THEN
                                    (SELECT 'Rascunho de ordem de serviço (' || caixa_nome || ')'
                                       FROM ordem_servico WHERE id = c.documento_id)
                                  WHEN 'venda_concluir' THEN
                                    (SELECT 'Venda nº ' || numero || ' (' || caixa_nome || ')'
                                       FROM venda WHERE id = c.documento_id)
                                  WHEN 'orcamento_salvar' THEN
                                    (SELECT 'Orçamento nº ' || numero || ' (' || caixa_nome || ')'
                                       FROM venda WHERE id = c.documento_id)
                                END,
                                COALESCE(u.nome, ''),
                                COALESCE(strftime('%d/%m/%Y às %H:%M', c.feita_em, 'localtime'), '')
                           FROM trabalho_conclusao c
                           LEFT JOIN usuario u ON u.id = c.operador_id
                          WHERE c.documento_id = ?1
                            AND c.comando NOT IN ('devolucao_desfazer', 'venda_cancelar', 'compra_estornar')
                          ORDER BY c.feita_em, c.id LIMIT 1",
                    )?;
                    for documento in perdeu.split(',') {
                        let linha: Option<(String, Option<String>, String, String)> = consulta
                            .query_row([documento], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))
                            .optional()?;
                        if let Some((comando, referencia, operador, quando)) = linha {
                            let tipo = match comando.as_str() {
                                "receber_baixar" => "Recebimento",
                                "receber_lancar" => "Lançamento de dívida",
                                "devolucao_gravar" => "Devolução",
                                "caixa_fechar" => "Fechamento de caixa",
                                "compra_lancar" => "Compra",
                                "produto_salvar" => "Ficha de peça",
                                "pessoa_salvar" => "Cadastro",
                                "os_salvar" | "os_rascunho_salvar" => "Ordem de serviço",
                                "venda_concluir" => "Venda",
                                "orcamento_salvar" => "Orçamento",
                                _ => "Registro",
                            };
                            let mut texto = referencia.unwrap_or_else(|| tipo.to_string());
                            if !operador.is_empty() {
                                texto.push_str(&format!(" · {operador}"));
                            }
                            if !quando.is_empty() {
                                texto.push_str(&format!(" · {quando}"));
                            }
                            referencias.push(texto);
                        } else {
                            referencias.push("Registro ainda não identificado".into());
                        }
                    }
                    k.o_que = "Trabalho concluído mais de uma vez".into();
                    k.texto = format!(
                        "O mesmo trabalho foi concluído em caixas sem comunicação. Confira os registros antes de corrigir.\n{}",
                        referencias.join("\n")
                    );
                } else {
                    k.o_que = "Carrinho concluído duas vezes".into();
                    k.texto = format!(
                        "O mesmo carrinho foi concluído mais de uma vez em caixas sem rede: {}. Confira os pagamentos e o estoque antes de corrigir.",
                        documentos.join(" e ")
                    );
                }
            }
            "nota" => {
                // G05 (passo 5.4): a mesma nota em mais de um caixa.
                let mut c = conn.prepare(
                    "SELECT c.numero, c.situacao, c.dispositivo, COALESCE(p.nome, '') FROM compra c
                       LEFT JOIN pessoa p ON p.id = c.fornecedor_id
                      WHERE c.id IN (SELECT value FROM json_each('[\"' || replace(?1, ',', '\",\"') || '\"]')) ORDER BY c.id",
                )?;
                let compras: Vec<(String, String, String, String)> = c
                    .query_map([&perdeu], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?
                    .collect::<Result<_, _>>()?;
                let mut onde = Vec::new();
                for (_, situacao, dispositivo, _) in &compras {
                    let como = match situacao.as_str() {
                        "lancada" => "lançada",
                        "rascunho" => "em rascunho",
                        _ => "estornada",
                    };
                    let caixa = nome_do_caixa(conn, dispositivo)?;
                    onde.push(format!("{como} no {}", if caixa.is_empty() { "outro caixa".into() } else { caixa }));
                }
                let (numero, fornecedor) = compras.first().map(|x| (x.0.clone(), x.3.clone())).unwrap_or_default();
                k.o_que = "Nota de compra".into();
                k.texto = format!(
                    "A nota Nº {numero}{} (chave {chave}) entrou em mais de um caixa sem rede: {}. Se é a mesma compra, \
                     estorne a que sobrou (ou descarte, se estiver em rascunho) em Compras.",
                    if fornecedor.is_empty() { String::new() } else { format!(" de {fornecedor}") },
                    onde.join(" e ")
                );
            }
            _ if FEITAS_DE_NOVO.iter().any(|f| f.2 == tipo) => {
                let mut onde = Vec::new();
                for op in perdeu.split(',') {
                    let caixa: String = conn
                        .query_row("SELECT dispositivo FROM alteracao WHERE operacao_id = ?1 LIMIT 1", [op], |l| {
                            l.get(0)
                        })
                        .optional()?
                        .unwrap_or_default();
                    let nome = nome_do_caixa(conn, &caixa)?;
                    onde.push(format!("no {}", if nome.is_empty() { "outro caixa".into() } else { nome }));
                }
                if let Some((.., nome)) = FEITAS_DE_NOVO.iter().find(|f| f.2 == tipo) {
                    k.o_que = (*nome).into();
                }
                let vezes = format!("{} vezes, em caixas sem comunicação: {}", onde.len(), onde.join(" e "));
                k.texto = texto_feita_de_novo(conn, &tipo, &chave, &vezes)?;
            }
            "resumo" => {
                // Passo 5.4: o resumo das tabelas diferente entre dois caixas em dia.
                let partes: Vec<&str> = perdeu.split('|').collect();
                let caixa = if k.caixa.is_empty() { "outro caixa".to_string() } else { k.caixa.clone() };
                k.o_que = "Conferência entre caixas".into();
                k.texto = format!(
                    "{} está diferente neste caixa e no {caixa}: {} registro(s) aqui e {} lá, com os dois em dia (cada um \
                     já tinha recebido tudo do outro). Nada foi mudado. Pode ser um registro mexido por fora do Rustinho; \
                     se ninguém souber o motivo, avise o suporte.",
                    nome_no_resumo(&tabela),
                    partes.first().unwrap_or(&"?"),
                    partes.get(2).unwrap_or(&"?")
                );
            }
            "pago_a_mais" | "vale_a_mais" | "devolvido_a_mais" | "devolucao_de_novo" => {
                k.o_que = match tabela.as_str() {
                    _ if tipo == "devolucao_de_novo" => "Devolução que pode ter sido feita duas vezes",
                    "venda" => "Peças devolvidas a mais",
                    "conta_receber" => "Parcela recebida a mais",
                    "conta_pagar" => "Conta paga a mais",
                    _ => "Vale-troca usado a mais",
                }
                .into();
                k.texto = texto_a_mais(conn, &tipo, &tabela, &chave, &perdeu)?;
                // Já corrigido pelo gerente (estorno, cancelamento): sai da lista
                // de abertos na hora, sem esperar a próxima troca de dados.
                if k.resolvido.is_empty() && !ainda_a_mais(conn, &tipo, &tabela, &chave, &perdeu)? {
                    k.resolvido = texto_corrigido(&tipo).into();
                }
                if k.resolvido.is_empty() {
                    if let Some(c) = compensacao_de(conn, &tipo, &tabela, &chave)? {
                        k.compensacao = c.texto;
                        k.compensacao_operacao = c.id;
                    }
                }
            }
            "gerente" => {
                let nome: String = conn
                    .query_row("SELECT nome FROM usuario WHERE id = ?1", [&chave], |l| l.get(0))
                    .optional()?
                    .unwrap_or_default();
                k.o_que = "Gerente".into();
                k.texto = format!(
                    "Depois da troca de dados a loja ficou sem gerente (cada caixa tirou um). {nome} voltou a ser gerente. Confira na lista acima quem deve ser gerente."
                );
            }
            // R13 (definição final 4): D juntada em duas peças diferentes por dois caixas sem rede. Sem "Usar a do
            // outro": o gerente escolhe qual vale (comando próprio), e o estoque segue a escolha.
            _ if tabela == "produto_juncao" => {
                let atual = versao_atual(conn, &tabela, &chave)?;
                k.caixa_ficou = match &atual {
                    Some(v) => nome_do_caixa(conn, &v.dispositivo)?,
                    None => String::new(),
                };
                let para = |t: Option<&str>| -> String {
                    t.and_then(|t| serde_json::from_str::<Value>(t).ok())
                        .and_then(|v| v.get("para_id").and_then(|x| x.as_str()).map(str::to_string))
                        .unwrap_or_default()
                };
                let nome = |id: &str| -> Resultado<String> {
                    Ok(conn
                        .query_row("SELECT codigo || ' · ' || nome FROM produto WHERE id = ?1", [id], |l| l.get(0))
                        .optional()?
                        .unwrap_or_else(|| "peça que ainda não chegou".into()))
                };
                let vale = para(atual.as_ref().and_then(|v| v.dados.as_deref()));
                let outra = para(dados_perdeu.as_deref());
                let d = k.registro_id.clone();
                k.o_que = "Junção em disputa".into();
                k.texto = format!(
                    "Dois caixas juntaram \"{}\" em peças diferentes sem rede: em \"{}\" (vale agora) e em \"{}\". \
                     Escolha qual vale: o estoque que foi para a outra volta e vai para a escolhida, sozinho.",
                    nome(&d)?,
                    nome(&vale)?,
                    nome(&outra)?
                );
                k.juncao = json!({
                    "produtoId": d,
                    "opcoes": [
                        { "id": vale, "nome": nome(&vale)?, "vale": true },
                        { "id": outra, "nome": nome(&outra)?, "vale": false },
                    ],
                });
            }
            _ => {
                let atual = versao_atual(conn, &tabela, &chave)?;
                k.caixa_ficou = match &atual {
                    Some(v) => nome_do_caixa(conn, &v.dispositivo)?,
                    None => String::new(),
                };
                let atual = atual.and_then(|v| v.dados);
                let ler = |t: &Option<String>| -> Value {
                    t.as_deref().and_then(|t| serde_json::from_str(t).ok()).unwrap_or(Value::Null)
                };
                let (a, p) = (ler(&atual), ler(&dados_perdeu));
                let nome = a.get("nome").or_else(|| p.get("nome")).and_then(|v| v.as_str()).unwrap_or_default();
                let oque = if nome.is_empty() { "no mesmo registro".to_string() } else { format!("em \"{nome}\"") };
                let quem = |c: &str| if c.is_empty() { "outro caixa".to_string() } else { c.to_string() };
                k.texto = if certeza == "incerta" {
                    format!(
                        "Não deu para saber qual alteração {oque} veio depois (um caixa ficou muito tempo sem rede ou voltou de um backup). \
                         Ficou a de {}; a de {} está guardada.",
                        quem(&k.caixa_ficou),
                        quem(&k.caixa)
                    )
                } else {
                    format!(
                        "Dois caixas mexeram {oque} sem ver o do outro. Ficou a de {}; a de {} está guardada.",
                        quem(&k.caixa_ficou),
                        quem(&k.caixa)
                    )
                };
                // De qual peça e de qual tabela é o preço (a linha do preço não tem nome).
                if tabela == "produto_preco" {
                    if let Some(p) = peca_e_tabela(conn, &chave)? {
                        k.o_que = "Preço da peça".into();
                        k.texto = format!("{p}. {}", k.texto);
                    }
                }
                let mut campos = diferencas(atual.as_deref(), dados_perdeu.as_deref());
                // Etapa B da 0.9.20: os dois lucros da tabela aparecem juntos, também o que está igual (vale o cadastro
                // inteiro de um dos caixas), e a escolha não mexe nos preços sozinha.
                if tabela == "tabela_preco" && atual.is_some() && dados_perdeu.is_some() {
                    for c in ["lucro_padrao", "lucro_servico"] {
                        if !campos.iter().any(|x| x == c) {
                            campos.push(c.into());
                        }
                    }
                    campos.sort();
                    if k.resolvido.is_empty() {
                        k.texto = format!("{} {TEXTO_REAPLICAR_DEPOIS}", k.texto);
                    }
                }
                for campo in campos {
                    k.campos.push(json!({
                        "campo": campo,
                        "nome": nome_do_campo(&campo),
                        "ficou": if atual.is_none() { "(apagado)".into() } else { valor_curto(a.get(&campo), &campo) },
                        "perdeu": if dados_perdeu.is_none() { "(apagado)".into() } else { valor_curto(p.get(&campo), &campo) },
                    }));
                }
                k.pode_usar = PODE_USAR.contains(&tabela.as_str());
                // R12 (DP-41): o código do fornecedor ligado a peças diferentes por dois caixas sem rede.
                if tabela == "produto_fornecedor" && k.resolvido.is_empty() {
                    use crate::catalogo::codigos::{situacao_do_fornecedor, SituacaoFornecedor};
                    let situacao = match chave_do_fornecedor(&chave) {
                        Some((f, c)) => situacao_do_fornecedor(conn, &f, &c)?,
                        None => SituacaoFornecedor::Comum,
                    };
                    match situacao {
                        SituacaoFornecedor::Disputa(pecas) => {
                            let nome = |id: &str| -> Resultado<String> {
                                Ok(conn
                                    .query_row(
                                        "SELECT codigo || ' · ' || nome FROM produto WHERE id = ?1",
                                        [id],
                                        |l| l.get(0),
                                    )
                                    .optional()?
                                    .unwrap_or_else(|| "peça que ainda não chegou".into()))
                            };
                            let mut lista = Vec::new();
                            for p in &pecas {
                                lista.push(json!({ "id": p, "nome": nome(p)? }));
                            }
                            k.o_que = "Código do fornecedor em disputa".into();
                            k.texto = format!(
                                "{} Enquanto o gerente não escolher, a compra com esse código não liga sozinha (vira \
                                 pendência) e a ficha não muda esse código. Se for a mesma peça cadastrada duas vezes, \
                                 junte as peças.",
                                k.texto
                            );
                            if pecas.len() == 2 {
                                k.mesma_peca = json!(lista);
                            }
                        }
                        // Deixou de ser disputa: juntaram as peças (a mesma raiz e o mesmo fator).
                        SituacaoFornecedor::Corrigida => {
                            k.resolvido =
                                "Corrigido: as duas ligações levam agora à mesma peça (ou ao mesmo fator)".into()
                        }
                        // O conflito comum da ligação (como antes do R12): o gerente decide.
                        SituacaoFornecedor::Comum | SituacaoFornecedor::SemConflito => {}
                    }
                }
                // Depois de resolvido, o que vale agora de fato (pelos dados,
                // não pela decisão anotada).
                if !k.resolvido.is_empty() {
                    let igual_a_que_perdeu = diferencas(atual.as_deref(), dados_perdeu.as_deref()).is_empty();
                    k.resolvido.push_str(if igual_a_que_perdeu {
                        ". Vale agora: a versão que tinha perdido"
                    } else {
                        ". Vale agora: a versão que estava valendo; a outra continua guardada aqui"
                    });
                }
            }
        }
        lista.push(k);
    }
    Ok(lista)
}

/// O texto da operação feita mais de uma vez com o mesmo documento (veja [`FEITAS_DE_NOVO`]): o que foi feito, `vezes`
/// ("2 vezes, em caixas sem comunicação: no Caixa A e no Caixa B"), o que ficou em dobro e como acertar.
fn texto_feita_de_novo(conn: &Connection, tipo: &str, id: &str, vezes: &str) -> Resultado<String> {
    if matches!(tipo, "lancamento" | "estorno_repetido") {
        let (numero, fornecedor): (String, String) = conn
            .query_row(
                "SELECT COALESCE(c.numero, ''), COALESCE(p.nome, '') FROM compra c
                   LEFT JOIN pessoa p ON p.id = c.fornecedor_id WHERE c.id = ?1",
                [id],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .optional()?
            .unwrap_or_default();
        let fornecedor = if fornecedor.is_empty() { String::new() } else { format!(", de {fornecedor},") };
        let nota = format!("A compra da nota Nº {numero}{fornecedor}");
        return Ok(if tipo == "lancamento" {
            format!(
                "{nota} foi lançada {vezes}. Cada lançamento pôs as peças no estoque e as contas em A pagar. Se a \
                 mercadoria chegou uma vez só, cancele as contas repetidas em A pagar e acerte o estoque dessas peças. \
                 Nada foi apagado sozinho."
            )
        } else {
            format!(
                "{nota} foi estornada {vezes}. Cada estorno tirou as peças dela do estoque. Confira as peças na prateleira \
                 e acerte o estoque delas. Nada foi apagado sozinho."
            )
        });
    }
    let devolucao = tipo == "desfazer_repetido";
    let (numero, caixa, da_devolucao, em_dinheiro): (i64, String, i64, bool) = conn
        .query_row(
            if devolucao {
                "SELECT v.numero, v.caixa_nome, d.numero, d.dinheiro > 0
                   FROM devolucao d JOIN venda v ON v.id = d.venda_id WHERE d.id = ?1"
            } else {
                "SELECT v.numero, v.caixa_nome, 0, EXISTS (SELECT 1 FROM venda_pagamento p
                                                            WHERE p.venda_id = v.id AND p.forma = 'dinheiro')
                   FROM venda v WHERE v.id = ?1"
            },
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
        )
        .optional()?
        .unwrap_or_default();
    let (o_que, cada_vez, gaveta) = if devolucao {
        (
            format!("A devolução nº {da_devolucao} da venda Nº {numero} ({caixa}) foi desfeita"),
            "Cada vez tirou de novo as peças dela do estoque",
            " Confira também a gaveta: o dinheiro que o cliente devolveu pode ter sido contado duas vezes.",
        )
    } else {
        (
            format!("A venda Nº {numero} ({caixa}) foi cancelada"),
            "Cada cancelamento pôs as peças dela no estoque",
            " Confira também a gaveta: o dinheiro do cliente pode ter saído duas vezes.",
        )
    };
    Ok(format!(
        "{o_que} {vezes}. {cada_vez}. Confira as peças na prateleira e acerte o estoque delas.{} Nada foi apagado sozinho.",
        if em_dinheiro { gaveta } else { "" }
    ))
}

/// Quantos conflitos estão esperando o gerente.
pub fn conflitos_abertos(conn: &Connection) -> Resultado<i64> {
    let outros: i64 = conn.query_row(
        &format!(
            "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL AND tipo NOT IN ({TIPOS_A_MAIS})
                AND tabela <> 'produto_fornecedor'"
        ),
        [],
        |l| l.get(0),
    )?;
    // R-03: os de valor pago a mais que o gerente já corrigiu não contam.
    let a_mais: Vec<(String, String, String, String)> = conn
        .prepare(&format!(
            "SELECT tipo, tabela, chave, perdeu FROM sync_conflito WHERE resolvido_em IS NULL AND tipo IN ({TIPOS_A_MAIS})"
        ))?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let mut abertos = outros;
    // R12: o código do fornecedor conta, salvo quando juntaram as peças (corrigido).
    let fornecedor: Vec<String> = conn
        .prepare(&format!(
            "SELECT chave FROM sync_conflito WHERE resolvido_em IS NULL AND tabela = 'produto_fornecedor'
               AND tipo NOT IN ({TIPOS_A_MAIS})"
        ))?
        .query_map([], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    for chave in fornecedor {
        // Só o corrigido (juntaram as peças) deixa de contar; a disputa e o conflito comum contam.
        let corrigida = match chave_do_fornecedor(&chave) {
            Some((f, c)) => {
                crate::catalogo::codigos::situacao_do_fornecedor(conn, &f, &c)?
                    == crate::catalogo::codigos::SituacaoFornecedor::Corrigida
            }
            None => false,
        };
        if !corrigida {
            abertos += 1;
        }
    }
    for (tipo, tabela, chave, perdeu) in a_mais {
        if ainda_a_mais(conn, &tipo, &tabela, &chave, &perdeu)? {
            abertos += 1;
        }
    }
    Ok(abertos)
}

/// O gerente decidiu: `usar` = volta a versão que tinha perdido (vira uma
/// alteração nova, que vai para os outros caixas); senão fica como está.
///
/// A decisão vira um registro em `sync_resolucao`, que vai para os outros
/// caixas: lá o mesmo conflito fecha sozinho (só ele: outro aviso sobre as
/// mesmas operações continua lá), e a versão que perdeu não volta
/// a valer por engano. Quando volta a que tinha perdido, a alteração nova
/// leva na história as duas versões (a que valia e a que perdeu).
pub fn resolver_conflito(conn: &Connection, id: i64, usar: bool, usuario_id: &str) -> Resultado<()> {
    #[allow(clippy::type_complexity)]
    let (tipo, tabela, chave, perdeu, dados, resolvido): (
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
    ) = conn
        .query_row(
            "SELECT tipo, tabela, chave, perdeu, dados_perdeu, resolvido_em FROM sync_conflito WHERE id = ?1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Conflito".into()))?;
    if resolvido.is_some() {
        return Err(Erro::validacao("Este conflito já foi resolvido."));
    }
    let (valia, precedencia_atual) =
        versao_atual(conn, &tabela, &chave)?.map(|v| (v.id, v.precedencia)).unwrap_or_default();
    if usar {
        if tipo != "registro" || !PODE_USAR.contains(&tabela.as_str()) {
            return Err(Erro::validacao("Aqui não dá para voltar a outra versão: corrija pela tela de cada coisa."));
        }
        let dados = if tabela == "produto_preco" {
            dados.map(|d| com_a_geracao_que_vale(d, precedencia_atual)).transpose()?
        } else {
            dados
        };
        let (todas, pk) = colunas(conn, &tabela)?;
        let valores_chave: Vec<Value> = serde_json::from_str(&chave)?;
        if valores_chave.len() != pk.len() {
            return Err(Erro::Interno("chave do conflito inválida".into()));
        }
        // D05 (passo 5.2): os derivados da linha que volta são refeitos
        // depois, a partir do que ficou gravado (a versão que perdeu pode
        // trazer um índice velho).
        let derivado = crate::dados::esquema::alimenta(&tabela);
        let mut refazer: Vec<(crate::dados::esquema::Derivado, String)> = Vec::new();
        match dados.as_deref().map(serde_json::from_str::<Value>) {
            None => {
                if let Some((coluna, d)) = derivado {
                    for id in donos_do_derivado(conn, &tabela, &pk, &valores_chave, coluna, None)? {
                        refazer.push((d, id));
                    }
                }
                let onde = pk
                    .iter()
                    .enumerate()
                    .map(|(i, c)| format!("\"{c}\" = ?{}", i + 1))
                    .collect::<Vec<_>>()
                    .join(" AND ");
                conn.execute(
                    &format!("DELETE FROM \"{tabela}\" WHERE {onde}"),
                    params_from_iter(valores_chave.iter().map(para_sql)),
                )?;
            }
            Some(Ok(Value::Object(m))) => {
                if let Some((coluna, d)) = derivado {
                    for id in donos_do_derivado(conn, &tabela, &pk, &valores_chave, coluna, Some(&m))? {
                        refazer.push((d, id));
                    }
                }
                // Só as colunas que viajam (a derivada e a local da versão
                // guardada ficam como estão aqui).
                let cols: Vec<&String> = todas
                    .iter()
                    .filter(|c| {
                        m.contains_key(c.as_str())
                            && c.as_str() != "atualizado_em"
                            && crate::dados::esquema::coluna_viaja(&tabela, c)
                    })
                    .collect();
                let mut nomes: Vec<String> = cols.iter().map(|c| format!("\"{c}\"")).collect();
                let mut valores: Vec<SqlValor> = cols.iter().map(|c| para_sql(&m[c.as_str()])).collect();
                if todas.iter().any(|c| c == "atualizado_em") {
                    nomes.push("\"atualizado_em\"".into());
                    // F-3 (decisão do proprietário, 16/11/2026): na ligação do código do fornecedor, a data é a da
                    // ligação (a ficha e o "O que comprar" mostram a mais recente), e a versão que volta mantém a dela.
                    // Nas outras tabelas, a data de agora, como sempre.
                    let guardada = if tabela == "produto_fornecedor" {
                        m.get("atualizado_em").and_then(|v| v.as_str()).filter(|s| !s.is_empty())
                    } else {
                        None
                    };
                    valores.push(SqlValor::Text(guardada.map(str::to_string).unwrap_or_else(tempo::agora)));
                }
                let marcas = (1..=nomes.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ");
                let atualizar: Vec<String> = nomes
                    .iter()
                    .filter(|n| !pk.iter().any(|k| format!("\"{k}\"") == **n))
                    .map(|n| format!("{n} = excluded.{n}"))
                    .collect();
                let conflito = if atualizar.is_empty() {
                    "DO NOTHING".to_string()
                } else {
                    format!("DO UPDATE SET {}", atualizar.join(", "))
                };
                conn.execute(
                    &format!(
                        "INSERT INTO \"{tabela}\" ({}) VALUES ({marcas}) ON CONFLICT ({}) {conflito}",
                        nomes.join(", "),
                        pk.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")
                    ),
                    params_from_iter(valores),
                )
                .map_err(|e| match e {
                    rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::ConstraintViolation => {
                        Erro::validacao("A versão que perdeu aponta para algo que não existe mais (ou repete outro registro). Corrija pela tela.")
                    }
                    outro => outro.into(),
                })?;
            }
            _ => return Err(Erro::Interno("versão do conflito inválida".into())),
        }
        for (d, id) in &refazer {
            refazer_derivado(conn, *d, id)?;
        }
        // A alteração que o gerente acabou de fazer conhece as duas versões.
        if let Some(nova) = versao_atual(conn, &tabela, &chave)?.filter(|v| v.id != valia) {
            let l = linhagem(nova.base.as_deref(), nova.historia.as_deref());
            let mut ids = l.ids;
            if !ids.contains(&perdeu) {
                ids.insert(ids.len().min(1), perdeu.clone());
            }
            let mut completa = l.completa;
            if ids.len() > HISTORIA_MAXIMA {
                ids.truncate(HISTORIA_MAXIMA);
                completa = false;
            }
            if !completa {
                ids.push(INCOMPLETA.into());
            }
            conn.execute(
                "UPDATE alteracao SET historia = ?2 WHERE id = ?1",
                params![nova.id, serde_json::to_string(&ids)?],
            )?;
        }
    }
    // A decisão vai para os outros caixas (o gatilho anota a alteração).
    let ficou = if tipo == "registro" { valia } else { marca_do_aviso(&tipo) };
    conn.execute(
        "INSERT INTO sync_resolucao (id, tabela, chave, ficou, perdeu, escolha, usuario_id, quando)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            tempo::novo_id(),
            tabela,
            chave,
            ficou,
            perdeu,
            if usar { "usar" } else { "manter" },
            usuario_id,
            tempo::agora()
        ],
    )?;
    fechar_decididos(conn)?;
    Ok(())
}

/// "Deixar todas como estão": fecha de uma vez os conflitos abertos (por
/// exemplo, muitos de "ordem incerta" depois de restaurar um backup). As
/// versões que perderam continuam guardadas na lista dos resolvidos.
pub fn manter_todos(conn: &Connection, usuario_id: &str) -> Resultado<usize> {
    let ids: Vec<i64> = {
        // R13: a junção em disputa fica de fora (o gerente escolhe qual vale).
        let mut c = conn.prepare(
            "SELECT id, tabela, chave FROM sync_conflito WHERE resolvido_em IS NULL AND tabela <> 'produto_juncao'
              ORDER BY id",
        )?;
        let l = c.query_map([], |l| Ok((l.get::<_, i64>(0)?, l.get::<_, String>(1)?, l.get::<_, String>(2)?)))?;
        let mut ids = Vec::new();
        for linha in l {
            let (id, tabela, chave) = linha?;
            // R12: o código do fornecedor em disputa efetiva também (a ligação muda a compra: o gerente escolhe).
            if tabela == "produto_fornecedor" {
                if let Some((f, c)) = chave_do_fornecedor(&chave) {
                    if crate::catalogo::codigos::fornecedor_em_disputa(conn, &f, &c)?.is_some() {
                        continue;
                    }
                }
            }
            ids.push(id);
        }
        ids
    };
    for id in &ids {
        resolver_conflito(conn, *id, false, usuario_id)?;
    }
    Ok(ids.len())
}

// ---------------------------------------------------------------------------
// Criptografia e mensagens.
// ---------------------------------------------------------------------------
