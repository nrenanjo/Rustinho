//! Estoque: o saldo de cada peça é a soma dos seus movimentos.
//!
//! Nunca se "troca o número" do estoque. Cada entrada ou saída vira um
//! movimento (estoque inicial, ajuste, venda, compra...). Assim dá para saber
//! sempre de onde veio cada unidade, e os caixas poderão juntar seus
//! movimentos sem perder nada.

use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension};

use crate::erro::{Erro, Resultado};
use crate::{auditoria, numeros, tempo, texto};

/// Saldo atual da peça, em milésimos.
pub fn saldo(conn: &Connection, produto_id: &str) -> Resultado<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(quantidade), 0) FROM estoque_movimento WHERE produto_id = ?1",
        [produto_id],
        |l| l.get(0),
    )?)
}

/// Só na vista Histórico. O saldo é o desta ficha, inclusive as transferências
/// de junção. O motivo livre pode conter valores e não faz parte desta leitura.
pub(crate) fn movimentos_da_ficha(conn: &Connection, id: &str) -> Resultado<Vec<serde_json::Value>> {
    let mut consulta = conn.prepare(
        "SELECT m.criado_em, COALESCE(u.nome, ''), m.tipo, m.motivo, m.quantidade,
                SUM(m.quantidade) OVER (ORDER BY m.criado_em, m.id ROWS UNBOUNDED PRECEDING)
           FROM estoque_movimento m LEFT JOIN usuario u ON u.id = m.usuario_id
          WHERE m.produto_id = ?1 ORDER BY m.criado_em DESC, m.id DESC",
    )?;
    let movimentos = consulta.query_map([id], |l| {
        let tipo: String = l.get(2)?;
        let nome = match tipo.as_str() {
            "inicial" => "Estoque inicial",
            "ajuste" => "Ajuste",
            "venda" => "Venda",
            "cancelamento" => "Cancelamento da venda",
            "devolucao" => "Devolução",
            "devolucao_desfeita" => "Devolução desfeita",
            "compra" => "Compra",
            "estorno_compra" => "Estorno de compra",
            "juncao" => "Peças juntadas",
            _ => "Movimento",
        };
        let motivo: String = l.get(3)?;
        let venda = motivo.strip_prefix("Venda ").and_then(|s| s.split_whitespace().next());
        let descricao = match venda {
            Some(n) if tipo == "venda" && n.bytes().all(|b| b.is_ascii_digit()) => format!("{nome} {n}"),
            _ => nome.to_owned(),
        };
        let quantidade: i64 = l.get(4)?;
        Ok(serde_json::json!({
            "quando": l.get::<_, String>(0)?, "usuario": l.get::<_, String>(1)?,
            "descricao": descricao, "quantidade": numeros::escrever_quantidade(quantidade),
            "saldo": numeros::escrever_quantidade(l.get(5)?)
        }))
    })?;
    Ok(movimentos.collect::<Result<_, _>>()?)
}

/// R13 (DP-42): a raiz de uma peça: segue as junções (`produto_juncao`, peça juntada em outra) até a peça que não
/// foi juntada. No máximo 64 passos (B7 da R7); num ciclo (duas peças juntadas uma na outra em caixas sem rede), a raiz é o
/// menor id do ciclo (a Duplicatas mostra o ciclo para o gerente reativar uma). Só lê.
pub fn raiz(conn: &Connection, produto_id: &str) -> Resultado<String> {
    let mut vistos = vec![produto_id.to_string()];
    for _ in 0..64 {
        let atual = vistos.last().cloned().unwrap_or_default();
        let para: Option<String> = conn
            .query_row("SELECT para_id FROM produto_juncao WHERE produto_id = ?1", [&atual], |l| l.get(0))
            .optional()?;
        match para {
            None => return Ok(atual),
            Some(p) => {
                if let Some(i) = vistos.iter().position(|v| *v == p) {
                    return Ok(vistos[i..].iter().min().cloned().unwrap_or(p));
                }
                vistos.push(p);
            }
        }
    }
    Ok(vistos.last().cloned().unwrap_or_default())
}

/// O que cada lançamento desta compra pôs no estoque: pela operação que o gravou, a peça (a que ficou, se foi juntada) e
/// quanto entrou. Dois caixas sem rede podem lançar a mesma compra, cada um com a sua escolha em cada item, e a marca que
/// fica no item é a de um só. `None`: não há registro do lançamento (a compra é de antes dele), e só resta a marca.
pub fn entradas_da_compra(
    conn: &Connection,
    compra_id: &str,
) -> Resultado<Option<BTreeMap<String, BTreeMap<String, i64>>>> {
    // (A operação que mexeu em mais de uma compra não diz de qual é cada movimento.)
    let linhas: Vec<(String, String, i64)> = conn
        .prepare_cached(
            "SELECT c.operacao_id, m.produto_id, m.quantidade
               FROM (SELECT DISTINCT operacao_id FROM alteracao
                      WHERE tabela = 'compra' AND chave = json_array(?1) AND operacao_id IS NOT NULL) c
              CROSS JOIN alteracao a ON a.operacao_id = c.operacao_id AND a.tabela = 'estoque_movimento'
              CROSS JOIN estoque_movimento m ON m.id = json_extract(a.chave, '$[0]') AND m.tipo = 'compra'
              WHERE NOT EXISTS (SELECT 1 FROM alteracao o WHERE o.operacao_id = c.operacao_id
                                   AND o.tabela = 'compra' AND o.chave <> json_array(?1))",
        )?
        .query_map([compra_id], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    if linhas.is_empty() {
        // A que foi lançada sem pôr nada no estoque deixa a reserva do lançamento. Só vale com a operação ainda no
        // registro (a junção de duas lojas apaga as dos outros caixas): sem ela, não se sabe se havia movimentos.
        let inicio = crate::operacoes::inicio_da_reserva(compra_id);
        let lancada: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM trabalho_conclusao r
                             JOIN alteracao a ON a.tabela = 'trabalho_conclusao' AND a.chave = json_array(r.id)
                             JOIN alteracao c ON c.operacao_id = a.operacao_id AND c.tabela = 'compra'
                                             AND c.chave = json_array(?2)
                            WHERE r.id >= ?1 AND r.id < ?1 || '~' AND r.comando = 'compra_lancar')",
            [inicio.as_str(), compra_id],
            |l| l.get(0),
        )?;
        return Ok(lancada.then(BTreeMap::new));
    }
    let mut entradas = BTreeMap::<String, BTreeMap<String, i64>>::new();
    for (operacao, produto, quanto) in linhas {
        let peca = raiz(conn, &produto)?;
        let total = entradas.entry(operacao).or_default().entry(peca).or_default();
        *total = numeros::soma([*total, quanto])?;
    }
    Ok(Some(entradas))
}

/// Lança um movimento de estoque (positivo entra, negativo sai). Serviço não
/// tem estoque: para ele, não lança nada. R13 (F3): lança na raiz da peça (a devolução, o cancelamento e o estorno
/// de compra de uma peça juntada entram na peça que ficou).
pub fn lancar(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: Option<&str>,
    produto_id: &str,
    quantidade: i64,
    tipo: &str,
    motivo: &str,
) -> Resultado<()> {
    let produto_id = raiz(conn, produto_id)?;
    let produto_id = produto_id.as_str();
    conn.execute(
        "INSERT INTO estoque_movimento (id, produto_id, quantidade, tipo, motivo, usuario_id, dispositivo, criado_em, contagens_anteriores)
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                CASE WHEN ?4='ajuste' THEN (SELECT json_group_array(id) FROM
                      (SELECT id FROM contagem_atual WHERE produto_id=?2
                        OR produto_id IN (SELECT produto_id FROM peca_raiz WHERE raiz=?2) ORDER BY id)) END
          WHERE NOT EXISTS (SELECT 1 FROM produto WHERE id = ?2 AND tipo = 'servico')",
        params![tempo::novo_id(), produto_id, quantidade, tipo, motivo, usuario_id, dispositivo, tempo::agora()],
    )?;
    Ok(())
}

/// R13 (DP-42): passa o saldo da peça juntada (D) para a raiz (K) com duas linhas diretas (sem o desvio do
/// `lancar`, que mandaria a saída de D para K). O id é pelo conteúdo: o resumo dos ids dos movimentos de D que entram
/// no saldo, e K; `criado_em` é o do último deles e `usuario_id` fica vazio (quem fez está no registro). Assim dois
/// caixas com a mesma visão gravam as mesmas linhas (sem conflito na troca); visões diferentes, ou D juntada em peças
/// diferentes (a disputa), gravam pares diferentes, cada um equilibrado (o total da loja não muda; na disputa D fica
/// negativa até o gerente escolher, e [`desfazer_passagem`] devolve o par da peça que perdeu). Saldo 0 não grava nada.
/// Devolve a quantidade passada.
pub fn passar_por_juncao(conn: &Connection, dispositivo: &str, d: &str, k: &str) -> Resultado<i64> {
    use sha2::{Digest, Sha256};
    let mut movimentos: Vec<(String, i64, String)> = conn
        .prepare("SELECT id, quantidade, criado_em FROM estoque_movimento WHERE produto_id = ?1")?
        .query_map([d], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let saldo: i64 = movimentos.iter().map(|m| m.1).sum();
    if saldo == 0 {
        return Ok(0);
    }
    movimentos.sort();
    let ids: Vec<&str> = movimentos.iter().map(|m| m.0.as_str()).collect();
    let resumo: String = Sha256::digest(ids.join(",").as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect();
    let em = movimentos.iter().map(|m| m.2.clone()).max().unwrap_or_else(tempo::agora);
    for (sufixo, peca, quantidade) in [("saida", d, -saldo), ("entrada", k, saldo)] {
        conn.execute(
            "INSERT OR IGNORE INTO estoque_movimento (id, produto_id, quantidade, tipo, motivo, usuario_id, dispositivo, criado_em)
             VALUES (?1, ?2, ?3, 'juncao', 'Peças juntadas', NULL, ?4, ?5)",
            params![format!("juntar:{resumo}:{sufixo}:{k}"), peca, quantidade, dispositivo, em],
        )?;
    }
    Ok(saldo)
}

/// R13 (definição final 4): o gerente escolheu outra peça para D; as passagens de D para `perdeu` voltam para D (um
/// par de volta para cada entrada, com id pelo id dela: idempotente e igual em qualquer caixa). Devolve quantas.
pub fn desfazer_passagem(conn: &Connection, dispositivo: &str, d: &str, perdeu: &str) -> Resultado<usize> {
    // M-1 da R7: só as passagens da própria D: a entrada `juntar:<h>:entrada:<perdeu>` cuja saída gêmea
    // `juntar:<h>:saida:<perdeu>` é de D (outra peça já juntada na que perdeu fica como está).
    let sufixo = format!(":entrada:{perdeu}");
    let entradas: Vec<(String, i64, String)> = conn
        .prepare(
            "SELECT e.id, e.quantidade, e.criado_em FROM estoque_movimento e
              WHERE e.produto_id = ?1 AND e.tipo = 'juncao' AND substr(e.id, 1, 7) = 'juntar:'
                AND substr(e.id, -length(?2)) = ?2
                AND EXISTS (SELECT 1 FROM estoque_movimento s
                             WHERE s.id = substr(e.id, 1, length(e.id) - length(?2)) || ':saida:' || ?1
                               AND s.produto_id = ?3 AND s.tipo = 'juncao')",
        )?
        .query_map(params![perdeu, sufixo, d], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (id, quantidade, em) in &entradas {
        for (lado, peca, q) in [("saida", perdeu, -quantidade), ("entrada", d, *quantidade)] {
            conn.execute(
                "INSERT OR IGNORE INTO estoque_movimento (id, produto_id, quantidade, tipo, motivo, usuario_id, dispositivo, criado_em)
                 VALUES (?1, ?2, ?3, 'juncao', 'Junção escolhida em outra peça', NULL, ?4, ?5)",
                params![format!("{id}:volta:{lado}"), peca, q, dispositivo, em],
            )?;
        }
    }
    Ok(entradas.len())
}

/// A mensagem de quantidade quebrada numa unidade que não vende quebrado.
pub fn inteira(unidade: &str) -> String {
    format!("{unidade} é contado inteiro (sem vírgula).")
}

pub(crate) fn precisa_recontar(conn: &Connection, produto_id: &str) -> Resultado<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM contagem_atual WHERE produto_id=?1 OR produto_id IN
            (SELECT produto_id FROM peca_raiz WHERE raiz=?1)
            GROUP BY produto_id HAVING COUNT(DISTINCT dispositivo)>1)",
        [produto_id],
        |l| l.get(0),
    )?)
}

/// Acerta o estoque para a quantidade contada agora. Lança só a diferença.
/// Devolve o novo saldo.
pub fn ajustar(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    produto_id: &str,
    contado: &str,
    motivo: &str,
) -> Resultado<i64> {
    let contado = numeros::ler_quantidade(contado)
        .map_err(|m| Erro::campo("quantidade", m))?
        .ok_or_else(|| Erro::campo("quantidade", "Digite a quantidade contada."))?;
    if contado < 0 {
        return Err(Erro::campo("quantidade", "A quantidade não pode ser negativa."));
    }
    let motivo = texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga o motivo do ajuste."));
    }
    if texto::tamanho(&motivo) > 120 {
        return Err(Erro::campo("motivo", "Use no máximo 120 letras."));
    }
    // B5 da R7: a contagem feita na ficha de uma peça juntada é a da peça que ficou.
    let raiz_da_peca = raiz(conn, produto_id)?;
    let produto_id = raiz_da_peca.as_str();
    let (servico, unidade, fracionada): (bool, String, bool) = conn
        .query_row(
            "SELECT p.tipo = 'servico', p.unidade, COALESCE((SELECT fracionada FROM unidade WHERE sigla = p.unidade), 0)
               FROM produto p WHERE p.id = ?1",
            [produto_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Peça".into()))?;
    if servico {
        return Err(Erro::validacao("Serviço não tem estoque."));
    }
    // NEW-B8B2-01 (0.9.18): unidade inteira (UN, PC, PAR...) não fica com
    // estoque quebrado, como já não vende quebrado.
    if contado % 1000 != 0 && !fracionada {
        return Err(Erro::campo("quantidade", inteira(&unidade)));
    }
    let atual = saldo(conn, produto_id)?;
    let diferenca = contado - atual;
    // A recontagem também confirma um saldo que já bateu. Só nesse caso
    // a confirmação sem movimento de unidades tem algo a registrar.
    if diferenca == 0 && !precisa_recontar(conn, produto_id)? {
        return Err(Erro::campo("quantidade", "O estoque já está com essa quantidade."));
    }
    lancar(conn, dispositivo, Some(usuario_id), produto_id, diferenca, "ajuste", &motivo)?;
    let sinal = if diferenca > 0 { "+" } else { "" };
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "estoque.ajustar",
        "produto",
        produto_id,
        &[
            format!(
                "Estoque: {} → {} ({sinal}{})",
                numeros::escrever_quantidade(atual),
                numeros::escrever_quantidade(contado),
                numeros::escrever_quantidade(diferenca)
            ),
            format!("Motivo: {motivo}"),
        ],
    )?;
    Ok(contado)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::{produtos, usuarios};

    #[test]
    fn movimentos_da_ficha_incluem_venda_e_devolucao_sem_custos() {
        let b = Banco::em_memoria().unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap().id;
        let mut f = produtos::ficha_nova(&b.conn).unwrap();
        f.nome = "Cabo".into();
        f.custo = "1,00".into();
        f.unidade = "MT".into();
        f.estoque_inicial = "5".into();
        let id = produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        for (q, tipo, motivo) in [(-1500, "venda", "Venda 1842 · Caixa"), (500, "devolucao", "Custo reservado")] {
            lancar(&b.conn, &b.dispositivo, Some(&u), &id, q, tipo, motivo).unwrap();
        }
        let linhas = movimentos_da_ficha(&b.conn, &id).unwrap();
        assert_eq!(linhas.len(), 3);
        assert_eq!(linhas[0]["saldo"], numeros::escrever_quantidade(saldo(&b.conn, &id).unwrap()));
        assert_eq!(linhas[0]["saldo"], "4");
        assert!(linhas.iter().any(|l| l["descricao"] == "Venda 1842" && l["quantidade"] == "-1,5"));
        assert!(linhas.iter().any(|l| l["descricao"] == "Devolução" && l["usuario"] == "Maria"));
        assert!(!format!("{linhas:?}").contains("reservado"));
        assert!(movimentos_da_ficha(&b.conn, "outra").unwrap().is_empty());
        assert!(!precisa_recontar(&b.conn, &id).unwrap());
        // Duas contagens offline, nenhuma conhecia a outra.
        for caixa in ["a", "b"] {
            lancar(&b.conn, caixa, Some(&u), &id, 1000, "ajuste", "Contagem").unwrap();
        }
        b.conn.execute("UPDATE estoque_movimento SET contagens_anteriores='[]' WHERE tipo='ajuste'", []).unwrap();
        assert!(precisa_recontar(&b.conn, &id).unwrap());
        assert_eq!(ajustar(&b.conn, &b.dispositivo, &u, &id, "6", "Recontagem").unwrap(), 6000);
        assert!(!precisa_recontar(&b.conn, &id).unwrap());
    }

    fn campo_do_erro(e: Erro) -> (String, String) {
        match e {
            Erro::Validacao { campo, mensagem } => (campo.unwrap_or_default(), mensagem),
            outro => panic!("{outro:?}"),
        }
    }

    /// NEW-B8B2-01: unidade inteira não aceita estoque quebrado (no ajuste,
    /// no estoque inicial e no mínimo); a fracionada aceita.
    #[test]
    fn unidade_inteira_sem_estoque_quebrado() {
        let b = Banco::em_memoria().unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap().id;
        let mut f = produtos::ficha_nova(&b.conn).unwrap();
        f.nome = "Parafuso".into();
        f.custo = "1,00".into();
        f.unidade = "UN".into();
        f.estoque_inicial = "2,5".into();
        let (campo, msg) = campo_do_erro(produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap_err());
        assert_eq!((campo.as_str(), msg.as_str()), ("estoqueInicial", "UN é contado inteiro (sem vírgula)."));
        f.estoque_inicial = "2".into();
        f.estoque_minimo = "0,5".into();
        let (campo, _) = campo_do_erro(produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap_err());
        assert_eq!(campo, "estoqueMinimo");
        f.estoque_minimo = "1".into();
        let parafuso = produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        let (campo, msg) =
            campo_do_erro(ajustar(&b.conn, &b.dispositivo, &u, &parafuso, "2,5", "contagem").unwrap_err());
        assert_eq!((campo.as_str(), msg.as_str()), ("quantidade", "UN é contado inteiro (sem vírgula)."));
        assert_eq!(saldo(&b.conn, &parafuso).unwrap(), 2_000, "nada lançado");
        assert_eq!(ajustar(&b.conn, &b.dispositivo, &u, &parafuso, "3", "contagem").unwrap(), 3_000);

        let mut g = produtos::ficha_nova(&b.conn).unwrap();
        g.nome = "Cabo".into();
        g.custo = "1,00".into();
        g.unidade = "MT".into();
        g.estoque_inicial = "2,5".into();
        g.estoque_minimo = "0,5".into();
        let cabo = produtos::salvar(&b.conn, &b.dispositivo, &u, &g).unwrap();
        assert_eq!(ajustar(&b.conn, &b.dispositivo, &u, &cabo, "1,25", "contagem").unwrap(), 1_250);
    }
}
