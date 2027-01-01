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
pub(super) const TIPOS_A_MAIS: &str =
    "'pago_a_mais', 'vale_a_mais', 'devolvido_a_mais', 'devolucao_de_novo', 'credito_fornecedor_a_mais', 'repasse_sem_cheque',
     'contagem_concorrente', 'deposito_repetido', 'comissao_sobreposta', 'estorno_pagamento_repetido', 'ordem_a_mais'";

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
        "repasse_sem_cheque" => "O repasse não tem mais pagamentos sem cheque.",
        "contagem_concorrente" => "A peça foi contada de novo depois da troca.",
        "deposito_repetido" => "O depósito do cheque já foi conferido.",
        "comissao_sobreposta" => "Os fechamentos da comissão já foram conferidos.",
        "estorno_pagamento_repetido" => "O dinheiro do estorno já foi conferido.",
        "ordem_a_mais" => "As vendas e a ordem já conferem.",
        "devolvido_a_mais" => TEXTO_DEVOLVIDO_CORRIGIDO,
        "devolucao_de_novo" => TEXTO_DE_NOVO_CORRIGIDO,
        _ => TEXTO_CORRIGIDO,
    }
}

/// (tabela, tipo do conflito, as que passam do valor, as operações de uma).
pub(super) const CONTAS_A_MAIS: &[(&str, &str, &str, &str)] = &[
    (
        "produto",
        "contagem_concorrente",
        "SELECT produto_id FROM contagem_atual GROUP BY produto_id HAVING COUNT(DISTINCT dispositivo)>1",
        "SELECT group_concat(id, ',') FROM (SELECT id FROM contagem_atual WHERE produto_id=?1 ORDER BY id)",
    ),
    (
        "cheque",
        "deposito_repetido",
        "SELECT cheque_id FROM deposito_a_conferir",
        "SELECT group_concat(id, ',') FROM (SELECT id FROM movimento_conta WHERE origem_id=?1
           AND tipo='deposito_cheque' AND estornado_em IS NULL
           UNION ALL SELECT situacao||':'||COALESCE(repasse_id,'') FROM cheque WHERE id=?1
           UNION ALL SELECT 'repassado:'||perdeu FROM repasse_simples_em_disputa WHERE cheque_id=?1 ORDER BY id)",
    ),
    (
        "pagamento",
        "estorno_pagamento_repetido",
        "SELECT pagamento_id FROM entrada_estorno_pagamento GROUP BY pagamento_id HAVING COUNT(*)>1",
        "SELECT group_concat(entrada_id, ',') FROM (SELECT entrada_id FROM entrada_estorno_pagamento
           WHERE pagamento_id=?1 ORDER BY entrada_id)",
    ),
    (
        "comissao_fechamento",
        "comissao_sobreposta",
        "SELECT DISTINCT primeiro FROM comissao_sobreposta",
        "SELECT group_concat(id, ',') FROM (SELECT primeiro AS id FROM comissao_sobreposta WHERE primeiro=?1
           UNION SELECT segundo FROM comissao_sobreposta WHERE primeiro=?1 ORDER BY id)",
    ),
    (
        "ordem_servico",
        "ordem_a_mais",
        "SELECT ordem_id FROM ordem_entrega_a_mais",
        "SELECT group_concat(id, ',') FROM (SELECT id FROM venda WHERE ordem_id=?1 AND situacao='concluida'
            UNION ALL SELECT 'conferir:'||passou||outro_cliente||desconto||':'||diferenca
            FROM ordem_entrega_a_mais WHERE ordem_id=?1 ORDER BY id)",
    ),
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
        "repasse_sem_cheque",
        "repasse_sem_cheque",
        "SELECT DISTINCT repasse_id FROM repasse_sem_cheque",
        "SELECT group_concat(id, ',') FROM (SELECT id FROM repasse_sem_cheque WHERE repasse_id=?1 ORDER BY id)",
    ),
    (
        "credito_fornecedor",
        "credito_fornecedor_a_mais",
        "SELECT repasse_id FROM conflito_credito_fornecedor",
        "SELECT group_concat(pagamento_id, ',') FROM (SELECT pagamento_id FROM uso_credito_fornecedor
          WHERE repasse_id=?1 AND estornado_em IS NULL ORDER BY criado_em,pagamento_id)",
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

/// A lista pode ser aberta entre a chegada de uma operação e a conferência
/// pós-troca. Ler as mesmas operações para o texto, a versão e a decisão.
fn operacoes_atuais(conn: &Connection, tabela: &str, tipo: &str, chave: &str, anteriores: String) -> Resultado<String> {
    if aviso_com_operacoes_atuais(tipo) {
        if let Some((_, _, _, sql)) = CONTAS_A_MAIS.iter().find(|(t, a, _, _)| *t == tabela && *a == tipo) {
            return Ok(conn.query_row(sql, [chave], |r| r.get::<_, Option<String>>(0))?.unwrap_or_default());
        }
    }
    Ok(anteriores)
}

fn aviso_com_operacoes_atuais(tipo: &str) -> bool {
    matches!(
        tipo,
        "contagem_concorrente"
            | "deposito_repetido"
            | "ordem_a_mais"
            | "comissao_sobreposta"
            | "estorno_pagamento_repetido"
    )
}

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
    destino: String,
}

impl Compensacao {
    pub(crate) fn versao(&self, conn: &Connection, aviso: i64) -> Resultado<String> {
        // O mesmo estorno pode continuar sugerido após trocar um pagamento
        // pelo mesmo valor. Tanto a ciência quanto o estorno conferem a lista.
        let operacoes: String =
            conn.query_row("SELECT perdeu FROM sync_conflito WHERE id=?1", [aviso], |l| l.get(0))?;
        versao_da_previa(&(aviso, operacoes, self.tabela, &self.id, &self.texto, &self.destino))
    }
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
                    destino: cliente_id,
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
                    destino: cliente_id,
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
                    destino: chave.into(),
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
            let achado = conn
                .query_row(
                    "SELECT p.id, p.dispositivo, p.juros, p.desconto, p.credito, p.sessao_id IS NOT NULL,
                            p.conta_loja_id, c.nome, p.repasse_id IS NOT NULL, p.data
                       FROM pagamento p LEFT JOIN conta_loja c ON c.id=p.conta_loja_id
                      WHERE p.conta_pagar_id=?1 AND p.valor=?2 AND p.estornado_em IS NULL
                      ORDER BY p.criado_em DESC, p.id DESC LIMIT 1",
                    params![chave, sobra],
                    |l| {
                        Ok((
                            l.get::<_, String>(0)?,
                            l.get::<_, String>(1)?,
                            l.get::<_, i64>(2)?,
                            l.get::<_, i64>(3)?,
                            l.get::<_, i64>(4)?,
                            l.get::<_, bool>(5)?,
                            l.get::<_, Option<String>>(6)?,
                            l.get::<_, Option<String>>(7)?,
                            l.get::<_, bool>(8)?,
                            l.get::<_, String>(9)?,
                        ))
                    },
                )
                .optional()?;
            // Um repasse pode quitar mais de uma conta. Ele só é desfeito por inteiro em Cheques.
            let Some((id, disp, juros, desconto, credito, gaveta, conta, nome, false, data)) = achado else {
                return Ok(None);
            };
            let liquido = crate::numeros::soma([sobra, juros, -desconto, -credito])?;
            let caixa = nome_do_caixa(conn, &disp)?;
            let onde = if caixa.is_empty() { "em outro caixa".to_string() } else { format!("no {caixa}") };
            let mut texto = format!("Estornar o pagamento de {} feito {onde}", dinheiro(sobra));
            // O destino integra a versão mesmo quando duas sessões têm o mesmo nome.
            let destino = if gaveta {
                let aqui = crate::config::ler(conn, "dispositivo_id")?.unwrap_or_default();
                if crate::config::outra_gaveta_obrigatoria(conn, &aqui)?.is_some() {
                    return Ok(None);
                }
                let aberta = conn
                    .query_row(
                        "SELECT id,caixa_nome FROM caixa_sessao WHERE dispositivo=?1 AND fechado_em IS NULL
                     ORDER BY aberto_em DESC LIMIT 1",
                        [aqui],
                        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                    )
                    .optional()?;
                if let Some((sessao, nome)) = aberta {
                    texto.push_str(&format!(". Voltam {} para a gaveta de {nome}", dinheiro(liquido)));
                    sessao
                } else {
                    texto.push_str(&format!(". Voltam {} para o Caixa geral", dinheiro(liquido)));
                    "caixa-geral".into()
                }
            } else if let (Some(conta), Some(nome)) = (conta, nome) {
                if data > crate::fiscal::hoje(conn)? {
                    texto.push_str(&format!(
                        ". A saída de {} prevista para {} na conta {nome} será retirada. O saldo de hoje continua igual",
                        dinheiro(liquido), crate::fiscal::data_br(&data)
                    ));
                } else {
                    texto.push_str(&format!(". Voltam {} para a conta {nome}", dinheiro(liquido)));
                }
                conta
            } else {
                texto.push_str(". Sem movimento de dinheiro");
                String::new()
            };
            if credito > 0 {
                texto.push_str(&format!(". O crédito com o fornecedor aumenta em {}", dinheiro(credito)));
            }
            Ok(Some(Compensacao { tabela: "pagamento", destino: format!("{chave}:{destino}"), id, texto }))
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
        ("contagem_concorrente", _) => "SELECT COUNT(DISTINCT dispositivo)>1 FROM contagem_atual WHERE produto_id=?1",
        ("deposito_repetido", _) => "SELECT EXISTS (SELECT 1 FROM deposito_a_conferir WHERE cheque_id=?1)",
        ("comissao_sobreposta", _) => "SELECT EXISTS (SELECT 1 FROM comissao_sobreposta WHERE primeiro=?1)",
        ("estorno_pagamento_repetido", _) => "SELECT COUNT(*)>1 FROM entrada_estorno_pagamento WHERE pagamento_id=?1",
        ("ordem_a_mais", _) => "SELECT EXISTS (SELECT 1 FROM ordem_entrega_a_mais WHERE ordem_id=?1)",
        ("pago_a_mais", "conta_receber") => {
            "SELECT EXISTS (SELECT 1 FROM conta_receber_saldo WHERE id = ?1 AND cancelado_em IS NULL AND pago > valor)"
        }
        ("pago_a_mais", "conta_pagar") => {
            "SELECT EXISTS (SELECT 1 FROM conta_pagar_saldo WHERE id = ?1 AND cancelado_em IS NULL AND pago > valor)"
        }
        ("vale_a_mais", _) => {
            "SELECT EXISTS (SELECT 1 FROM vale_saldo WHERE id = ?1 AND cancelado_em IS NULL AND saldo + acertado < 0)"
        }
        ("credito_fornecedor_a_mais", _) => {
            "SELECT EXISTS (SELECT 1 FROM conflito_credito_fornecedor WHERE repasse_id = ?1)"
        }
        ("repasse_sem_cheque", _) => "SELECT EXISTS (SELECT 1 FROM repasse_sem_cheque WHERE repasse_id=?1)",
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
        ("contagem_concorrente", _) => {
            let raiz = crate::estoque::raiz(conn, chave)?;
            let nome: String = conn
                .query_row("SELECT nome FROM produto WHERE id=?1", [raiz], |l| l.get(0))
                .optional()?
                .unwrap_or_else(|| "Peça".into());
            format!("{nome} teve contagens em caixas sem comunicação. O estoque somou os ajustes. Confira a peça e conte de novo antes de acertar o saldo em Peças.")
        }
        ("deposito_repetido", _) => {
            let numero: String = conn
                .query_row("SELECT numero FROM cheque WHERE id=?1", [chave], |l| l.get(0))
                .optional()?
                .unwrap_or_default();
            let mut conta = conn
                .prepare("SELECT c.nome FROM movimento_conta m JOIN conta_loja c ON c.id=m.conta_id WHERE m.id=?1")?;
            let mut nomes = Vec::<String>::new();
            for op in ops {
                if let Some(nome) = conta.query_row([op], |l| l.get(0)).optional()? {
                    nomes.push(nome);
                }
            }
            let contas = nomes.join(" e ");
            if crate::dados::baixas::escolhas_anuladas(conn, chave)? {
                format!("Foram escolhidos usos diferentes para o cheque nº {numero}. As escolhas foram anuladas. Confira o extrato e quem recebeu o cheque. Depois escolha de novo em Cheques.")
            } else if nomes.is_empty() && perdeu.split(',').any(|x| x.starts_with("repassado:")) {
                format!("O cheque nº {numero} foi repassado mais de uma vez. Em Cheques, o gerente escolhe o repasse correto e confirma o estorno dos demais.")
            } else if perdeu.split(',').any(|x| x.starts_with("repassado:")) {
                format!("O cheque nº {numero} tem um repasse e também um depósito em {contas}. Confira quem recebeu o cheque e o extrato antes de acertar as contas.")
            } else if perdeu.split(',').any(|x| x.starts_with("carteira:")) {
                format!("O cheque nº {numero} está na carteira, mas ainda há depósito em {contas}. Confira o extrato antes de usar o cheque.")
            } else {
                format!("O cheque nº {numero} entrou mais de uma vez no saldo. Confira os depósitos em {contas} com o extrato. Em Cheques, o gerente escolhe qual manter e confirma o estorno dos demais.")
            }
        }
        ("estorno_pagamento_repetido", _) => {
            let mut consulta = conn.prepare(
                "SELECT destino,valor FROM entrada_estorno_pagamento WHERE pagamento_id=?1 ORDER BY entrada_id",
            )?;
            let entradas = consulta
                .query_map([chave], |r| {
                    let onde: String = r.get(0)?;
                    Ok(format!("{} em {onde}", dinheiro(r.get(1)?)))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            if entradas.len() < 2 {
                texto_corrigido(tipo).into()
            } else {
                format!("A volta do dinheiro do mesmo pagamento foi registrada mais de uma vez. {}. Peça ao gerente para conferir onde o dinheiro entrou.", entradas.join(" e "))
            }
        }
        ("comissao_sobreposta", _) => {
            let mut busca = conn.prepare(
                "SELECT f.de,f.ate,f.valor,f.dispositivo,u.nome,COALESCE(c.pago,0)>0 FROM comissao_fechamento f
                 JOIN usuario u ON u.id=f.usuario_id JOIN comissao_fechamento base ON base.usuario_id=f.usuario_id
                 LEFT JOIN conta_pagar_saldo c ON c.id=f.conta_pagar_id
                 WHERE f.id=?1 AND base.id=?2",
            )?;
            let mut periodos = Vec::new();
            let mut tem_pagamento = false;
            for id in ops {
                let dados = busca
                    .query_row([id, chave], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, i64>(2)?,
                            r.get::<_, String>(3)?,
                            r.get::<_, String>(4)?,
                            r.get::<_, bool>(5)?,
                        ))
                    })
                    .optional()?;
                if let Some((de, ate, valor, disp, nome, pago)) = dados {
                    tem_pagamento |= pago;
                    let caixa = nome_do_caixa(conn, &disp)?;
                    let estado = if pago { ", com pagamento" } else { "" };
                    periodos.push(format!(
                        "{nome} de {} a {} em {caixa} ({}{estado})",
                        crate::fiscal::data_br(&de),
                        crate::fiscal::data_br(&ate),
                        dinheiro(valor)
                    ));
                }
            }
            if periodos.is_empty() {
                texto_corrigido(tipo).into()
            } else {
                let orientacao = if tem_pagamento {
                    "Se o fechamento incorreto já teve pagamento, confira e estorne esse pagamento em A pagar. Depois desfaça o fechamento em Comissões no Financeiro."
                } else {
                    "Em Comissões no Financeiro, confira os períodos e desfaça o fechamento incorreto antes de pagar."
                };
                format!("Os mesmos dias entraram em mais de um fechamento. {}. {orientacao}", periodos.join(" e "))
            }
        }
        ("ordem_a_mais", _) => {
            let numero: i64 = conn
                .query_row("SELECT numero FROM ordem_servico WHERE id=?1", [chave], |l| l.get(0))
                .optional()?
                .unwrap_or_default();
            let mut venda = conn.prepare("SELECT numero,caixa_nome FROM venda WHERE id=?1")?;
            let mut vendas = Vec::new();
            for op in ops {
                if let Some((n, caixa)) =
                    venda.query_row([op], |l| Ok((l.get::<_, i64>(0)?, l.get::<_, String>(1)?))).optional()?
                {
                    vendas.push(format!("nº {n} ({caixa})"));
                }
            }
            let causas: Option<(bool, bool, bool, i64)> = conn
                .query_row(
                    "SELECT passou,outro_cliente,desconto,diferenca FROM ordem_entrega_a_mais WHERE ordem_id=?1",
                    [chave],
                    |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
                )
                .optional()?;
            let vendas = vendas.join(" e ");
            let mut aviso = format!("Confira a ordem de serviço nº {numero} e as vendas {vendas}.");
            if let Some((passou, cliente, desconto, diferenca)) = causas {
                if passou {
                    aviso.push_str(" A quantidade vendida passa do combinado. Confira o que foi entregue antes de cancelar qualquer venda.");
                }
                if cliente {
                    aviso.push_str(
                        " O cliente da ordem é diferente do cliente da venda. Confira quem recebeu o serviço.",
                    );
                }
                if desconto && !passou && !cliente && diferenca > 0 {
                    aviso.push_str(&format!(
                        " Faltou parte do desconto combinado. O cliente foi cobrado em {} a mais.",
                        dinheiro(diferenca)
                    ));
                } else if let Some(p) = super::acertos_ordem::conferencia_acertos(conn, chave)?.filter(|_| desconto) {
                    let quantas = if p.quantidade == 2 { "duas".to_owned() } else { p.quantidade.to_string() };
                    aviso.push_str(&format!(" Há {quantas} devoluções da mesma diferença. Peça ao gerente para conferir na ordem quanto o cliente recebeu."));
                } else if desconto {
                    aviso.push_str(
                        " O desconto das vendas ficou diferente do combinado. Confira o valor com o cliente.",
                    );
                }
            }
            aviso
        }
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
        ("credito_fornecedor_a_mais" | "repasse_sem_cheque", _) => {
            let sem_cheque = tipo == "repasse_sem_cheque";
            let mut linhas = conn.prepare(if sem_cheque {
                "SELECT g.cheque_numero,COALESCE(f.nome,''),g.valor,g.dispositivo,g.estornado_em IS NOT NULL,c.vencimento
                   FROM pagamento g JOIN conta_pagar c ON c.id=g.conta_pagar_id
                   LEFT JOIN pessoa f ON f.id=c.fornecedor_id
                  WHERE g.repasse_id=?1 AND g.id=?2"
            } else {
                "SELECT u.numero, COALESCE(f.nome,''), u.valor, u.dispositivo, u.estornado_em IS NOT NULL, c.vencimento
                   FROM uso_credito_fornecedor u JOIN conta_pagar c ON c.id=u.conta_pagar_id
                   LEFT JOIN pessoa f ON f.id=c.fornecedor_id
                  WHERE u.repasse_id=?1 AND u.pagamento_id=?2"
            })?;
            let mut partes = Vec::new();
            for id in ops {
                let uso = linhas
                    .query_row(params![chave, id], |l| {
                        Ok((
                            l.get::<_, String>(0)?,
                            l.get::<_, String>(1)?,
                            l.get::<_, i64>(2)?,
                            l.get::<_, String>(3)?,
                            l.get::<_, bool>(4)?,
                            l.get::<_, String>(5)?,
                        ))
                    })
                    .optional()?;
                if let Some((numero, fornecedor, valor, disp, estornado, venc)) = uso {
                    let caixa = nome_do_caixa(conn, &disp)?;
                    partes.push(format!(
                        "Cheque nº {numero} · {fornecedor} · {} · vencimento {} · {}{}",
                        dinheiro(valor),
                        crate::fiscal::data_br(&venc),
                        if caixa.is_empty() { "outro caixa" } else { &caixa },
                        if estornado { " (estornado)" } else { "" }
                    ));
                }
            }
            if sem_cheque {
                format!("O pagamento ficou sem o repasse correspondente. {}. Confira a troca entre os caixas e quem recebeu o cheque antes de acertar a conta.",partes.join(". "))
            } else {
                format!("O crédito usado ultrapassa a sobra do cheque ou o repasse não está disponível. {}. Confira o repasse e os pagamentos em A pagar. Só estorne depois de conferir com o fornecedor.",partes.join(". "))
            }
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
            let (repasse, gaveta): (bool, bool) = conn.query_row(
                "SELECT COUNT(repasse_id)>0, COUNT(sessao_id)>0 FROM pagamento
                  WHERE conta_pagar_id=?1 AND estornado_em IS NULL",
                [chave],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let restricao = if gaveta {
                let aqui = crate::config::ler(conn, "dispositivo_id")?.unwrap_or_default();
                crate::config::outra_gaveta_obrigatoria(conn, &aqui)?
            } else {
                None
            };
            let orientacao = if repasse {
                "Confira os pagamentos com o fornecedor. Para desfazer um repasse, vá a Cheques e confira todas as contas do cheque."
            } else if restricao.is_some() {
                "Confira qual pagamento deve ser estornado."
            } else {
                "Confira com o fornecedor. Em Financeiro › A pagar, estorne o pagamento repetido. O estorno fica no histórico."
            };
            let onde = restricao
                .map(|nome| format!(" Para devolver dinheiro à gaveta, faça o estorno no caixa {nome}."))
                .unwrap_or_default();
            format!(
                "A conta de {fornecedor}{} ({}, vencimento {}) foi paga mais de uma vez em caixas sem rede: {}. Pago no \
                 total: {}. {orientacao}{onde} Nada foi apagado sozinho.",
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
        "repasse_desfeito" => "Lista de repasses de cheques desfeitos",
        "escolha_deposito" => "Lista de escolhas de depósitos de cheques",
        "escolha_estorno" => "Lista de conferências de estornos de pagamentos",
        "ordem_acerto" => "Lista de devoluções de diferenças nas ordens de serviço",
        "escolha_acerto" => "Lista de conferências de devoluções das ordens de serviço",
        "repasse_cheque" => "Lista de repasses de cheques",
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
        "repasse_desfeito" => "Repasse de cheque desfeito",
        "escolha_deposito" => "Escolha de depósito de cheque",
        "escolha_estorno" => "Conferência de estorno de pagamento",
        "ordem_acerto" => "Devolução de diferença na ordem de serviço",
        "escolha_acerto" => "Conferência de devoluções da ordem de serviço",
        "repasse_cheque" => "Repasse de cheque",
        "encomenda" => "Encomenda",
        "devolucao" | "devolucao_item" | "vale" => "Troca",
        "ordem_servico" | "ordem_servico_item" => "Ordem de serviço",
        "compra" | "compra_item" => "Compra",
        _ => "Registro",
    }
}

/// Um conflito para a lista do gerente.
#[derive(Debug, Serialize)]
pub(crate) struct OpcaoEstorno {
    id: String,
    destino: String,
    estornar: String,
    versao: String,
}

fn opcoes_estorno(conn: &Connection, aviso: i64, pagamento: &str) -> Resultado<Vec<OpcaoEstorno>> {
    let entradas = conn
        .prepare(
            "SELECT e.entrada_id,e.destino, e.valor,
            COALESCE((SELECT s.caixa_nome FROM caixa_sessao s WHERE s.dispositivo=mc.dispositivo
                     AND s.aberto_em<=mc.criado_em ORDER BY s.aberto_em DESC,s.id DESC LIMIT 1),
                     (SELECT p.nome FROM sync_par p WHERE p.dispositivo=mc.dispositivo),''),
            strftime('%d/%m/%Y %H:%M:%S',COALESCE(mc.criado_em,mg.criado_em),'localtime')
           FROM entrada_estorno_pagamento e LEFT JOIN movimento_conta mc ON mc.id=e.entrada_id
             LEFT JOIN caixa_movimento mg ON mg.id=e.entrada_id WHERE e.pagamento_id=?1 ORDER BY e.entrada_id",
        )?
        .query_map([pagamento], |l| {
            Ok((
                l.get::<_, String>(0)?,
                l.get::<_, String>(1)?,
                l.get::<_, i64>(2)?,
                l.get::<_, String>(3)?,
                l.get::<_, Option<String>>(4)?.unwrap_or_default(),
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    if entradas.len() < 2 {
        return Ok(Vec::new());
    }
    let rodada: i64 = conn.query_row(
        "SELECT COALESCE(MAX(rodada),0) FROM escolha_estorno WHERE pagamento_id=?1",
        [pagamento],
        |l| l.get(0),
    )?;
    let mut opcoes = Vec::new();
    let nomes = entradas
        .iter()
        .enumerate()
        .map(|(n, (id, d, _, origem, hora))| {
            if entradas.iter().any(|(outro, nome, ..)| nome == d && outro != id) {
                let caixa = if origem.is_empty() { String::new() } else { format!(" · {origem}") };
                format!("{d}{caixa} · {hora} (entrada {})", n + 1)
            } else {
                d.clone()
            }
        })
        .collect::<Vec<_>>();
    for (i, (id, ..)) in entradas.iter().enumerate() {
        let estornar = entradas
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(j, (_, _, v, ..))| format!("R$ {} em {}", crate::numeros::escrever_dinheiro(*v), nomes[j]))
            .collect::<Vec<_>>()
            .join(" e ");
        opcoes.push(OpcaoEstorno {
            id: id.clone(),
            destino: nomes[i].clone(),
            estornar,
            versao: versao_da_previa(&(aviso, pagamento, rodada, &entradas, id))?,
        });
    }
    Ok(opcoes)
}

pub(crate) fn conferir_entrada_estorno(
    conn: &Connection,
    aviso: i64,
    operacao: &str,
    versao: &str,
    confirmado: bool,
    gerente: &str,
    apenas: Option<&str>,
) -> Resultado<bool> {
    let Some((pagamento, conta)) = conn
        .query_row(
            "SELECT p.id,p.conta_pagar_id FROM sync_conflito c JOIN pagamento p ON p.id=c.chave
         WHERE c.id=?1 AND c.tipo='estorno_pagamento_repetido' AND c.resolvido_em IS NULL",
            [aviso],
            |l| Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?)),
        )
        .optional()?
    else {
        return Ok(false);
    };
    crate::dados::baixas::conferir_comissao(conn, &conta, apenas)?;
    if !confirmado {
        return Err(Erro::validacao("Confira e confirme qual entrada estornar."));
    }
    let entradas = opcoes_estorno(conn, aviso, &pagamento)?;
    let manter = entradas
        .iter()
        .find(|e| e.id == operacao && e.versao == versao)
        .ok_or_else(|| Erro::campo("versao", "As entradas mudaram. Confira onde o dinheiro entrou."))?;
    let outras = entradas.iter().filter(|e| e.id != operacao).map(|e| &e.id).collect::<Vec<_>>();
    let disp =
        crate::config::ler(conn, "dispositivo_id")?.ok_or_else(|| Erro::Interno("Caixa sem identificação".into()))?;
    conn.execute(
        "INSERT INTO escolha_estorno(id,pagamento_id,rodada,mantida,outras,usuario_id,dispositivo,data,quando)
         SELECT ?1,?2,COALESCE(MAX(rodada),0)+1,?3,?4,?5,?6,?7,?8 FROM escolha_estorno WHERE pagamento_id=?2",
        params![
            tempo::novo_id(),
            pagamento,
            operacao,
            serde_json::to_string(&outras)?,
            gerente,
            disp,
            crate::fiscal::hoje(conn)?,
            tempo::agora()
        ],
    )?;
    crate::auditoria::registrar(
        conn,
        &disp,
        Some(gerente),
        "pagar.conferir_estorno",
        "conta_pagar",
        &conta,
        &[format!("Entrada mantida em {}. Estorno de {}.", manter.destino, manter.estornar)],
    )?;
    Ok(true)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflito {
    pub id: i64,
    pub versao: String,
    pub desfazer: String,
    pub tipo: String,
    pub o_que: String,
    pub disputa_fornecedor: bool,
    pub pode_manter_em_lote: bool,
    pub(crate) pede_senha: bool,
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
    pub(crate) entradas_estorno: Vec<OpcaoEstorno>,
    pub(crate) acerto_ordem: Option<super::acertos_ordem::PreviaAcerto>,
    pub(crate) conferir_devolucoes_ordem: Option<String>,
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

const PRECO_SEM_PECA: &str =
    "A peça ainda não chegou a este caixa. Espere a ficha chegar para usar o preço do outro caixa.";
const PRECO_INVALIDO: &str = "O preço guardado não é válido. Confira o preço na ficha da peça.";

fn preco_invalido(chave: &str, dados: Option<&str>) -> bool {
    let Some(texto) = dados else { return false }; // A outra versão apagou a linha.
    let Some(d) = super::aplicacao::ler_preco(texto) else { return true };
    serde_json::from_str::<Value>(chave).ok() != Some(json!([d["produto_id"], d["tabela"]]))
}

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
        "oferta_preco" => "Preço da oferta",
        "oferta_ate" => "Fim da oferta",
        "comissao" => "Comissão",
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
    if matches!(campo, "lucro" | "lucro_padrao" | "lucro_servico" | "desconto_maximo" | "comissao") {
        if let Some(n) = v.and_then(|x| x.as_i64()) {
            return format!("{}%", crate::numeros::escrever_percentual(n));
        }
    }
    match v {
        None | Some(Value::Null) => "—".into(),
        Some(Value::String(t)) => t.clone(),
        Some(outro) => outro.to_string(),
    }
}

/// A escolha afeta todas as alterações abertas da mesma junção.
/// Uma troca posterior à prévia exige rever as opções antes de gravar.
pub(crate) struct DisputaJuncao {
    pub abertos: Vec<i64>,
    pub opcoes: Vec<String>,
    pub anteriores: Vec<String>,
    pub versao: String,
}

pub(crate) fn disputa_juncao(conn: &Connection, produto: &str) -> Resultado<DisputaJuncao> {
    let linhas: Vec<(i64, String, Option<String>)> = conn
        .prepare(
            "SELECT id,perdeu,dados_perdeu FROM sync_conflito WHERE tabela='produto_juncao'
          AND resolvido_em IS NULL AND chave=json_array(?1) ORDER BY id",
        )?
        .query_map([produto], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut opcoes: Vec<String> = conn
        .prepare("SELECT para_id FROM produto_juncao WHERE produto_id=?1")?
        .query_map([produto], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    for (_, _, dados) in &linhas {
        if let Some(o) = dados
            .as_deref()
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .and_then(|v| v["para_id"].as_str().map(str::to_owned))
        {
            if !opcoes.contains(&o) {
                opcoes.push(o);
            }
        }
    }
    let anteriores = opcoes;
    let mut opcoes = Vec::new();
    for id in &anteriores {
        let destino = crate::estoque::raiz(conn, id)?;
        if !opcoes.contains(&destino) {
            opcoes.push(destino);
        }
    }
    let mut retratos = Vec::new();
    for p in std::iter::once(produto).chain(anteriores.iter().chain(opcoes.iter()).map(String::as_str)) {
        let raiz = crate::estoque::raiz(conn, p)?;
        let registro: Option<(String, String, Option<i64>, String)> = conn
            .query_row("SELECT nome,codigo,comissao,atualizado_em FROM produto WHERE id=?1", [p], |l| {
                Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?))
            })
            .optional()?;
        retratos.push((p, raiz, registro));
    }
    let versao = versao_da_previa(&(&linhas, retratos))?;
    Ok(DisputaJuncao { abertos: linhas.into_iter().map(|l| l.0).collect(), opcoes, anteriores, versao })
}

/// Conflitos abertos (e os últimos resolvidos), mais novos primeiro.
pub fn conflitos(conn: &Connection) -> Resultado<Vec<Conflito>> {
    conflitos_para(conn, None)
}

/// A conferência da loja também respeita a consulta de comissões. A própria
/// diferença pode trazer o nome do vendedor, o período e o valor no seu texto.
pub(crate) fn conflitos_para(conn: &Connection, apenas: Option<&str>) -> Resultado<Vec<Conflito>> {
    let outras = crate::auditoria::comissoes_de_outros(conn, apenas)?;
    let mut consulta = conn.prepare(
        "SELECT id, tipo, tabela, chave, perdeu, quando, dados_perdeu, resolucao, dispositivo, certeza
               FROM sync_conflito k
              WHERE resolvido_em IS NULL OR id > (SELECT COALESCE(MAX(id), 0) - 30 FROM sync_conflito)
                 OR EXISTS (SELECT 1 FROM sync_resolucao r WHERE r.perdeu=k.perdeu AND r.tabela=k.tabela
                       AND r.chave=k.chave AND r.escolha='usar' AND r.decisoes IS NOT NULL)
              ORDER BY resolvido_em IS NOT NULL, id DESC",
    )?;
    let mut linhas = consulta.query([])?;
    let mut lista = Vec::new();
    while let Some(l) = linhas.next()? {
        let id: i64 = l.get(0)?;
        let tipo: String = l.get(1)?;
        let tabela: String = l.get(2)?;
        let chave: String = l.get(3)?;
        let perdeu: String = l.get(4)?;
        let quando: String = l.get(5)?;
        let dados_perdeu: Option<String> = l.get(6)?;
        let resolucao: Option<String> = l.get(7)?;
        let perdeu = if resolucao.is_none() { operacoes_atuais(conn, &tabela, &tipo, &chave, perdeu)? } else { perdeu };
        let dispositivo: String = l.get(8)?;
        let certeza: String = l.get(9)?;
        let mut k = Conflito {
            id,
            versao: String::new(),
            desfazer: String::new(),
            tipo: tipo.clone(),
            o_que: nome_da_tabela(&tabela).into(),
            disputa_fornecedor: false,
            pode_manter_em_lote: false,
            pede_senha: true,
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
            entradas_estorno: Vec::new(),
            acerto_ordem: None,
            conferir_devolucoes_ordem: None,
            juncao: Value::Null,
            mesma_peca: Value::Null,
        };
        if let Some(eu) = apenas {
            let registro = if k.registro_id.is_empty() { &chave } else { &k.registro_id };
            let ocultar: bool = match tabela.as_str() {
                "comissao_fechamento" => !conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM comissao_fechamento WHERE id=?1 AND
                       (usuario_id=?2 OR usuario_id IN (SELECT anterior FROM usuario_vinculo WHERE principal=?2)))",
                    rusqlite::params![registro, eu],
                    |l| l.get::<_, bool>(0),
                )?,
                "conta_pagar" => outras.contains_key(registro),
                "pagamento" | "caixa_movimento" | "movimento_conta" => conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM pagamento p
                       JOIN comissao_fechamento f ON f.conta_pagar_id=p.conta_pagar_id
                      WHERE f.usuario_id IS NOT ?2 AND f.usuario_id NOT IN
                       (SELECT anterior FROM usuario_vinculo WHERE principal=?2) AND
                       (p.id=?1 OR p.caixa_movimento_id=?1
                        OR EXISTS(SELECT 1 FROM caixa_movimento m WHERE m.id=?1 AND m.origem_id=p.id)
                        OR EXISTS(SELECT 1 FROM movimento_conta m WHERE m.id=?1 AND m.origem_id=p.id)))",
                    rusqlite::params![registro, eu],
                    |l| l.get(0),
                )?,
                _ => false,
            };
            if ocultar {
                continue;
            }
        }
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
            "trabalho_conclusao" if tabela == "meta" => {
                k.o_que = "Metas diferentes".into();
                k.texto = "Dois caixas salvaram metas diferentes a partir do mesmo rascunho. Confira as duas em Metas."
                    .into();
                k.pode_usar = false;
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
                k.texto = match tipo.as_str() {
                    "lancamento" | "estorno_repetido" => {
                        let operacoes: Vec<_> = perdeu.split(',').zip(&onde).collect();
                        texto_da_compra_de_novo(conn, &tipo, &chave, &vezes, &operacoes)?
                    }
                    _ => texto_feita_de_novo(conn, &tipo, &chave, &vezes)?,
                };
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
            "pago_a_mais"
            | "vale_a_mais"
            | "devolvido_a_mais"
            | "devolucao_de_novo"
            | "credito_fornecedor_a_mais"
            | "repasse_sem_cheque"
            | "contagem_concorrente"
            | "deposito_repetido"
            | "estorno_pagamento_repetido"
            | "comissao_sobreposta"
            | "ordem_a_mais" => {
                k.o_que = match tabela.as_str() {
                    "produto" => "Estoque a conferir",
                    "cheque" => "Depósito de cheque a conferir",
                    "comissao_fechamento" => "Fechamentos de comissão a conferir",
                    "pagamento" => "Estorno de pagamento a conferir",
                    "ordem_servico" => "Entrega da ordem a conferir",
                    "repasse_sem_cheque" => "Repasse de cheque a conferir",
                    "credito_fornecedor" => "Crédito com fornecedor a conferir",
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
                    if tipo == "estorno_pagamento_repetido" {
                        k.entradas_estorno = opcoes_estorno(conn, id, &chave)?;
                    } else if tipo == "ordem_a_mais" {
                        k.acerto_ordem = super::acertos_ordem::previa_acerto(conn, id, &chave)?;
                        if super::acertos_ordem::conferencia_acertos(conn, &chave)?.is_some() {
                            k.conferir_devolucoes_ordem = Some(chave.clone());
                        }
                    }
                    if let Some(c) = compensacao_de(conn, &tipo, &tabela, &chave)? {
                        k.versao = c.versao(conn, id)?;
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
                if k.resolvido.is_empty() {
                    let disputa = disputa_juncao(conn, &d)?;
                    if disputa.abertos.last() != Some(&id) {
                        continue;
                    }
                    let mut opcoes = Vec::new();
                    let destino = crate::estoque::raiz(conn, &vale)?;
                    for op in &disputa.opcoes {
                        opcoes.push(json!({"id":op,"nome":nome(op)?,"vale":op==&destino}));
                    }
                    k.versao = disputa.versao;
                    k.texto=format!("Os caixas juntaram “{}” a fichas diferentes. Hoje vale “{}”. Escolha em qual o estoque deve ficar.",nome(&d)?,nome(&destino)?);
                    k.juncao = json!({"produtoId":d,"opcoes":opcoes});
                }
            }
            _ => {
                let atual = versao_atual(conn, &tabela, &chave)?;
                let vigente = atual.as_ref().map(|v| v.id.as_str()).unwrap_or_default();
                k.versao = versao_da_previa(&(vigente, &perdeu, &chave, &tabela, &dados_perdeu))?;
                if tabela == "config" && !configuracao_comparavel(&chave) {
                    continue;
                }
                k.caixa_ficou = match &atual {
                    Some(v) => nome_do_caixa(conn, &v.dispositivo)?,
                    None => String::new(),
                };
                let memoria = if !k.resolvido.is_empty() && PODE_USAR.contains(&tabela.as_str()) {
                    memoria_da_escolha(conn, id, vigente)?
                } else {
                    None
                };
                // A comparação da decisão mostra o antes e o depois. A
                // indicação da versão em vigor usa a ficha real deste caixa.
                let igual_a_que_perdeu = !k.resolvido.is_empty()
                    && diferencas(atual.as_ref().and_then(|v| v.dados.as_deref()), dados_perdeu.as_deref()).is_empty();
                let (atual, dados_perdeu) = if let Some((decisao, m)) = &memoria {
                    if m.versao == vigente && m.desfaz.is_empty() && m.antes.is_some() && m.depois.is_some() {
                        k.desfazer = decisao.clone();
                    }
                    k.texto = if m.desfaz.is_empty() {
                        "Alteração confirmada. Confira o que mudou.".into()
                    } else {
                        "A alteração foi desfeita.".into()
                    };
                    (m.antes.clone(), m.depois.clone())
                } else {
                    (atual.and_then(|v| v.dados), dados_perdeu)
                };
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
                k.pode_usar = tipo == "registro"
                    && PODE_USAR.contains(&tabela.as_str())
                    && atual.is_some()
                    && dados_perdeu.is_some();
                if tabela == "produto_preco" {
                    k.o_que = "Preço da peça".into();
                    if preco_invalido(&chave, dados_perdeu.as_deref()) {
                        k.pode_usar = false;
                        k.texto = format!("{PRECO_INVALIDO} {}", k.texto);
                    }
                    if let Some(p) = peca_e_tabela(conn, &chave)? {
                        k.texto = format!("{p}. {}", k.texto);
                    } else if k.pode_usar {
                        k.pode_usar = false;
                        if k.resolvido.is_empty() {
                            k.texto = format!("{PRECO_SEM_PECA} {}", k.texto);
                        }
                    }
                }
                let mut campos = diferencas(atual.as_deref(), dados_perdeu.as_deref());
                if apenas.is_some() && tabela == "produto" {
                    let antes = campos.len();
                    campos.retain(|c| !c.contains("comissao"));
                    if campos.len() != antes {
                        k.campos.push(json!({"campo":"restrito","nome":"Taxa protegida","ficou":"—","perdeu":"—"}));
                    }
                }
                if apenas.is_some_and(|eu| tabela != "usuario" || k.registro_id != eu)
                    && matches!(tabela.as_str(), "usuario" | "venda_item" | "venda" | "devolucao_item")
                {
                    let antes = campos.len();
                    campos.retain(|c| !c.contains("comissao"));
                    if antes > 0 && campos.is_empty() {
                        continue;
                    }
                }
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
                            k.disputa_fornecedor = true;
                            k.texto = format!(
                                "{} Enquanto faltar a escolha, a compra com esse código não liga sozinha (vira \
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
                if !k.resolvido.is_empty() && (memoria.is_none() || igual_a_que_perdeu) {
                    k.resolvido.push_str(if igual_a_que_perdeu {
                        ". Vale agora: a versão que tinha perdido"
                    } else {
                        ". Vale agora: a versão que estava valendo; a outra continua guardada aqui"
                    });
                }
            }
        }
        // O lote não pode dispensar um pagamento, uma disputa ou um documento
        // em dobro, nem quando a pessoa que está conferindo é gerente.
        k.pode_manter_em_lote = k.resolvido.is_empty()
            && !k.disputa_fornecedor
            && tabela != "produto_juncao"
            && match regra_do_aviso(&tabela, &tipo) {
                RegraDoAviso::Resumo => true,
                RegraDoAviso::Cadastro => PODE_USAR.contains(&tabela.as_str()),
                _ => false,
            };
        if k.versao.is_empty() && k.resolvido.is_empty() {
            // Um pagamento novo pode ampliar o mesmo aviso sem mudar o id.
            k.versao = versao_da_previa(&(id, &tabela, &tipo, &chave, &perdeu, &k.texto))?;
        }
        lista.push(k);
    }
    Ok(lista)
}

/// O texto da compra lançada ou estornada mais de uma vez: `vezes` como em [`texto_feita_de_novo`], e as operações com o
/// lugar de cada uma ("no Caixa A"). O que há para acertar depende do que cada uma fez de verdade no estoque: a nota da
/// entrega futura lançada só com as parcelas não põe peça nenhuma, e acertar o estoque por ela o deixaria errado.
fn texto_da_compra_de_novo(
    conn: &Connection,
    tipo: &str,
    id: &str,
    vezes: &str,
    operacoes: &[(&str, &String)],
) -> Resultado<String> {
    let (numero, fornecedor, situacao): (String, String, String) = conn
        .query_row(
            "SELECT COALESCE(c.numero, ''), COALESCE(p.nome, ''), c.situacao FROM compra c
               LEFT JOIN pessoa p ON p.id = c.fornecedor_id WHERE c.id = ?1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?
        .unwrap_or_default();
    let fornecedor = if fornecedor.is_empty() { String::new() } else { format!(", de {fornecedor},") };
    let nota = format!("A compra da nota Nº {numero}{fornecedor}");
    // Esta operação mexeu no estoque?
    let mut mexeu = conn.prepare_cached(
        "SELECT 1 FROM alteracao a
          CROSS JOIN estoque_movimento m ON m.id = json_extract(a.chave, '$[0]') AND m.tipo IN ('compra', 'estorno_compra')
          WHERE a.operacao_id = ?1 AND a.tabela = 'estoque_movimento'",
    )?;
    let mut no_estoque = Vec::new();
    for (operacao, onde) in operacoes {
        if mexeu.exists([operacao])? {
            no_estoque.push(onde.as_str());
        }
    }
    let nenhuma = no_estoque.is_empty();
    if tipo == "estorno_repetido" {
        return Ok(if nenhuma {
            format!(
                "{nota} foi estornada {vezes}. Ela não tinha posto peças no estoque: não há o que acertar. Nada foi \
                 apagado sozinho."
            )
        } else {
            format!(
                "{nota} foi estornada {vezes}. Cada estorno tirou as peças dela do estoque. Confira as peças na prateleira \
                 e acerte o estoque delas. Nada foi apagado sozinho."
            )
        });
    }
    if situacao == "estornada" {
        return Ok(format!(
            "{nota} foi lançada {vezes}, e depois estornada. Confira em A pagar se sobrou conta dela{} Nada foi apagado \
             sozinho.",
            if nenhuma { ". O estoque não mudou." } else { " e, na prateleira, o estoque dessas peças." }
        ));
    }
    Ok(if nenhuma {
        format!(
            "{nota} foi lançada {vezes}. Nenhum lançamento pôs peças no estoque: não o acerte por causa dela. Se as contas \
             em A pagar ficaram repetidas, cancele as que sobraram. Nada foi apagado sozinho."
        )
    } else if no_estoque.len() < operacoes.len() {
        format!(
            "{nota} foi lançada {vezes}. Só o lançamento feito {} pôs as peças no estoque. Se elas já tinham entrado por outra \
             nota, acerte o estoque delas. Se as contas em A pagar ficaram repetidas, cancele as que sobraram. Nada foi \
             apagado sozinho.",
            no_estoque.join(" e ")
        )
    } else {
        format!(
            "{nota} foi lançada {vezes}. Cada lançamento pôs as peças no estoque e as contas em A pagar. Se a mercadoria \
             chegou uma vez só, cancele as contas repetidas em A pagar e acerte o estoque dessas peças. Nada foi apagado \
             sozinho."
        )
    })
}

/// O texto da operação feita mais de uma vez com o mesmo documento (veja [`FEITAS_DE_NOVO`]; o da compra é
/// [`texto_da_compra_de_novo`]): o que foi feito, `vezes` ("2 vezes, em caixas sem comunicação: no Caixa A e no Caixa B"),
/// o que ficou em dobro e como acertar.
fn texto_feita_de_novo(conn: &Connection, tipo: &str, id: &str, vezes: &str) -> Resultado<String> {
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

/// A decisão "usar" leva os dois retratos mesmo após compactar o log.
/// Na decisão "aplicada", o JSON continua sendo uma lista de decisões.
#[derive(serde::Serialize, serde::Deserialize)]
struct MemoriaDaEscolha {
    antes: Option<String>,
    depois: Option<String>,
    versao: String,
    autorizou: Option<String>,
    desfaz: String,
}

fn memoria_da_escolha(conn: &Connection, id: i64, vigente: &str) -> Resultado<Option<(String, MemoriaDaEscolha)>> {
    let r: Option<(String, String)> = conn
        .query_row(
            "SELECT r.id,r.decisoes FROM sync_conflito c JOIN sync_resolucao r
         ON r.tabela=c.tabela AND r.chave=c.chave AND r.perdeu=c.perdeu
         WHERE c.id=?1 AND r.escolha='usar' AND json_valid(r.decisoes)
         ORDER BY json_extract(r.decisoes,'$.versao')=?2 DESC,r.quando DESC,r.id DESC LIMIT 1",
            params![id, vigente],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )
        .optional()?;
    r.map(|(i, t)| Ok((i, serde_json::from_str(&t)?))).transpose()
}

/// A prévia só vale para os mesmos dados e no mesmo processo. A tela não
/// recebe as fichas completas nem pode usar o resumo como autorização.
pub(crate) fn versao_da_previa(dados: &impl serde::Serialize) -> Resultado<String> {
    use sha2::{Digest, Sha256};
    static SAL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let mut h = Sha256::new();
    h.update(SAL.get_or_init(tempo::novo_id).as_bytes());
    h.update(serde_json::to_vec(dados)?);
    Ok(crate::troca::protocolo4::hex(&h.finalize()))
}

fn configuracao_comparavel(chave: &str) -> bool {
    let Ok(v) = serde_json::from_str::<Vec<String>>(chave) else { return false };
    matches!(v.as_slice(),[c] if CONFIG_DA_LOJA.contains(&c.as_str()) && !matches!(c.as_str(),
        "gerente_livres"|"codigos_distribuidor"|"caixa_loja_gaveta"|"dre_classificacao_confirmada"))
}

/// A reversão usa o retrato do banco, nunca valores enviados pela tela.
/// A proposta reversa é criada na mesma transação da conferência e da decisão.
pub(crate) fn conferir_escolha(
    conn: &Connection,
    id: i64,
    versao: &str,
    desfaz: &str,
    confirmado: bool,
) -> Resultado<i64> {
    let mudou = || Erro::campo("versao", "O cadastro mudou. Confira os valores atualizados antes de decidir.");
    let (tabela, chave, perdeu, fechada, proposta): (String, String, String, bool, Option<String>) = conn
        .query_row(
            "SELECT tabela,chave,perdeu,resolvido_em IS NOT NULL,dados_perdeu
         FROM sync_conflito WHERE id=?1 AND tipo='registro'",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
        )
        .optional()?
        .ok_or_else(mudou)?;
    if !PODE_USAR.contains(&tabela.as_str()) || (tabela == "config" && !configuracao_comparavel(&chave)) {
        return Err(Erro::validacao("Confira este dado na tela de origem."));
    }
    let atual = versao_atual(conn, &tabela, &chave)?.ok_or_else(mudou)?;
    if proposta.is_none()
        || atual.dados.is_none()
        || versao != versao_da_previa(&(&atual.id, &perdeu, &chave, &tabela, &proposta))?
        || fechada != !desfaz.is_empty()
    {
        return Err(mudou());
    }
    if !confirmado {
        return Err(Erro::campo("confirmado", "Confira os campos e confirme a mudança."));
    }
    if desfaz.is_empty() {
        return Ok(id);
    }
    let (i, m) = memoria_da_escolha(conn, id, &atual.id)?.ok_or_else(mudou)?;
    if i != desfaz || !m.desfaz.is_empty() || m.versao != atual.id || m.depois != atual.dados || m.antes.is_none() {
        return Err(mudou());
    }
    conn.execute(
        "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo,dados_perdeu)
        VALUES(?1,?2,?3,?4,?5,?6,'registro',?7)",
        params![tabela, chave, atual.id, format!("reversao-{i}"), atual.dispositivo, tempo::agora(), m.antes],
    )?;
    Ok(conn.last_insert_rowid())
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
    resolver_com_historico(conn, id, usar, usuario_id, None, "")
}

pub(crate) fn resolver_com_historico(
    conn: &Connection,
    id: i64,
    usar: bool,
    usuario_id: &str,
    autorizou: Option<&str>,
    desfaz: &str,
) -> Resultado<()> {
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
    if tipo == "ordem_a_mais"
        && (super::acertos_ordem::previa_acerto(conn, id, &chave)?.is_some()
            || super::acertos_ordem::conferencia_acertos(conn, &chave)?.is_some())
    {
        return Err(Erro::validacao("Confira a diferença da ordem antes de devolver ao cliente."));
    }
    if tipo == "estorno_pagamento_repetido" && !opcoes_estorno(conn, id, &chave)?.is_empty() {
        return Err(Erro::validacao("Indique onde o dinheiro entrou antes de confirmar o estorno."));
    }
    // A API já conferiu a versão na mesma transação de escrita.
    let perdeu = operacoes_atuais(conn, &tabela, &tipo, &chave, perdeu)?;
    if aviso_com_operacoes_atuais(&tipo) {
        conn.execute("UPDATE sync_conflito SET perdeu=?2 WHERE id=?1 AND perdeu<>?2", params![id, perdeu])?;
    }
    let (valia, precedencia_atual, antes) =
        versao_atual(conn, &tabela, &chave)?.map(|v| (v.id, v.precedencia, v.dados)).unwrap_or_default();
    let mut memoria: Option<String> = None;
    if usar {
        if tipo != "registro" || !PODE_USAR.contains(&tabela.as_str()) {
            return Err(Erro::validacao("Aqui não dá para voltar a outra versão: corrija pela tela de cada coisa."));
        }
        let dados = if tabela == "produto_preco" {
            if preco_invalido(&chave, dados.as_deref()) {
                return Err(Erro::validacao(PRECO_INVALIDO));
            }
            if peca_e_tabela(conn, &chave)?.is_none() {
                return Err(Erro::validacao(PRECO_SEM_PECA));
            }
            dados.map(|d| com_a_geracao_que_vale(d, precedencia_atual)).transpose()?
        } else {
            dados
        };
        let (todas, pk) = colunas(conn, &tabela)?;
        let valores_chave: Vec<Value> = serde_json::from_str(&chave)?;
        if valores_chave.len() != pk.len() {
            return Err(Erro::Interno("chave do conflito inválida".into()));
        }
        let proposta = dados.as_deref().map(serde_json::from_str::<Value>).transpose()?;
        if let Some(v) = &proposta {
            if pk.iter().zip(&valores_chave).any(|(coluna, id)| v.get(coluna.as_str()) != Some(id)) {
                return Err(Erro::campo("versao", "A proposta se refere a outro cadastro. Atualize a lista."));
            }
        }
        if tabela == "produto" {
            if let (Some(produto), Some(novos)) = (valores_chave.first().and_then(Value::as_str), dados.as_deref()) {
                let novos: Value = serde_json::from_str(novos)?;
                let atual: Option<String> = conn
                    .query_row(
                        "SELECT codigo FROM produto WHERE id=?1 AND codigo_validado=1 AND codigo<>''",
                        [produto],
                        |l| l.get(0),
                    )
                    .optional()?;
                if let (Some(codigo), Some(proposto)) = (atual, novos["codigo"].as_str()) {
                    if codigo != proposto {
                        crate::catalogo::codigos::guardar_codigo_antigo(conn, &codigo, produto, &tempo::agora())?;
                    }
                }
            }
        }
        // D05 (passo 5.2): os derivados da linha que volta são refeitos
        // depois, a partir do que ficou gravado (a versão que perdeu pode
        // trazer um índice velho).
        let derivado = crate::dados::esquema::alimenta(&tabela);
        let mut refazer: Vec<(crate::dados::esquema::Derivado, String)> = Vec::new();
        match proposta {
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
            Some(Value::Object(m)) => {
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
            if tabela != "config" || configuracao_comparavel(&chave) {
                memoria = Some(serde_json::to_string(&MemoriaDaEscolha {
                    antes,
                    depois: nova.dados,
                    versao: nova.id.clone(),
                    autorizou: autorizou.map(str::to_string),
                    desfaz: desfaz.to_owned(),
                })?);
            }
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
        "INSERT INTO sync_resolucao (id, tabela, chave, ficou, perdeu, escolha, usuario_id, quando,decisoes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,?9)",
        params![
            tempo::novo_id(),
            tabela,
            chave,
            ficou,
            perdeu,
            if usar { "usar" } else { "manter" },
            usuario_id,
            tempo::agora(),
            memoria
        ],
    )?;
    fechar_decididos(conn)?;
    Ok(())
}

/// Mantém cadastros e resumos. As outras diferenças exigem decisão individual.
pub fn manter_todos(conn: &Connection, usuario_id: &str) -> Resultado<usize> {
    manter_visiveis(conn, usuario_id, None, None, |_| Ok(()))
}

/// A lista, a decisão individual e o lote usam a mesma classificação.
/// Um resumo compara tabelas inteiras. Só um registro propõe valores de campos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegraDoAviso {
    Pagamento,
    Cadastro,
    Acao(&'static str),
    Resumo,
    Desconhecido,
}

/// O cadastro em que o caixa mexe sem o gerente. (O campo que é do gerente, como o limite de crédito, é conferido à parte,
/// no `registro`.)
const SO_CADASTRO: &[&str] = &[
    "produto",
    "produto_aplicacao",
    "produto_equivalente",
    "produto_fornecedor",
    "produto_codigo_antigo",
    "produto_gtin",
    "faixa_codigo",
    "unidade",
    "pessoa",
    "pessoa_veiculo",
    "vocabulario_uso",
    "vocabulario_esquecido",
    "usuario_preferencia",
    "trabalho",
    "trabalho_linhagem",
];

pub(crate) fn regra_do_aviso(tabela: &str, tipo: &str) -> RegraDoAviso {
    use RegraDoAviso::*;
    match tipo {
        "contagem_concorrente" => Acao("ajustar_estoque"),
        "trabalho_conclusao" if tabela == "meta" => Acao("resultados"),
        // Também o recebimento e a dívida de um mesmo rascunho vêm como venda.
        "trabalho_conclusao"
        | "orcamento"
        | "nota"
        | "lancamento"
        | "estorno_repetido"
        | "desfazer_repetido"
        | "cancelamento_repetido"
        | "pago_a_mais"
        | "vale_a_mais"
        | "devolvido_a_mais"
        | "devolucao_de_novo"
        | "credito_fornecedor_a_mais"
        | "repasse_sem_cheque"
        | "deposito_repetido"
        | "estorno_pagamento_repetido"
        | "comissao_sobreposta"
        | "ordem_a_mais" => Pagamento,
        // Só o cadastro que o caixa também muda se encerra sem o gerente. A tabela que não está aqui é do gerente.
        "registro" if SO_CADASTRO.contains(&tabela) || PODE_USAR.contains(&tabela) => Cadastro,
        "resumo" if SO_CADASTRO.contains(&tabela) => Resumo,
        "registro" | "resumo" => match tabela {
            "produto_preco" | "tabela_preco" => Acao("precos"),
            "categoria" | "conta_loja" => Acao("financeiro"),
            "regra_st" | "config" => Acao("configuracoes"),
            "meta" => Acao("resultados"),
            _ => Pagamento,
        },
        _ => Desconhecido,
    }
}
pub(crate) fn manter_visiveis(
    conn: &Connection,
    usuario_id: &str,
    apenas: Option<&str>,
    exibidos: Option<&[i64]>,
    conferir: impl Fn(&Conflito) -> Resultado<()>,
) -> Resultado<usize> {
    // Recalcula a mesma lista da tela dentro da transação. A seleção só
    // restringe o lote. Uma diferença nova não entra no lugar da anterior.
    let selecao = exibidos.map(|lista| lista.iter().copied().collect::<std::collections::HashSet<_>>());
    let mut ids = Vec::new();
    for k in conflitos_para(conn, apenas)? {
        if !k.resolvido.is_empty() || selecao.as_ref().is_some_and(|s| !s.contains(&k.id)) {
            continue;
        }
        conferir(&k)?;
        if k.pode_manter_em_lote {
            ids.push(k.id);
        }
    }
    for id in &ids {
        resolver_conflito(conn, *id, false, usuario_id)?;
    }
    Ok(ids.len())
}

// ---------------------------------------------------------------------------
// Criptografia e mensagens.
// ---------------------------------------------------------------------------
