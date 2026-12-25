//! A mudança que os outros caixas só aplicam inteira: a de preços (0.9.20, projeto de peças e preços, etapa B), a nota de
//! compra da importação, o lançamento da compra e a devolução, e o que desfaz um deles ou a venda.
//!
//! Aplicar uma tabela, religar uma peça ou salvar a ficha mexe em várias linhas de uma vez. A troca de dados manda
//! as alterações aos poucos; sem saber quantas são, o outro caixa venderia com parte dos preços novos e parte dos de
//! antes. E lançaria uma nota de compra a que falta um item: a peça dele nunca entraria no estoque. Aqui, quem fez a
//! mudança numera as alterações dela antes de confirmar: cada uma leva a sua posição e o total. Quem recebe
//! (`troca::sync`) guarda as que chegam e só mexe nos preços, ou mostra a nota, quando tem todas.
//!
//! Fica nos dados, e não na troca, para a ficha e as tabelas não dependerem dela.

use rusqlite::{params, Connection};

use crate::erro::Resultado;

/// O que nunca é numerado: numa loja da Beta, algumas destas linhas são descartadas de propósito por quem recebe, e a
/// mudança ficaria incompleta para sempre no caixa seguinte. Elas viajam como sempre, uma a uma.
const DE_FORA: &str = "'config', 'usuario'";

/// Na devolução e no lançamento da compra, também não é numerado o rascunho de quem os fez: um rascunho que não se lê não
/// segura dinheiro nem estoque.
const DE_FORA_COM_RESERVA: &str = "'config', 'usuario', 'trabalho'";

/// A alteração desta tabela nunca é numerada (quem recebe confere).
pub(crate) fn fica_de_fora(tabela: &str) -> bool {
    matches!(tabela, "config" | "usuario")
}

/// Numera as alterações da operação em andamento (a transação `tx`), se ela mexeu em preços ou nos itens de uma nota de
/// compra. É a última coisa antes do `COMMIT`: o que for gravado depois fica fora da conta. Rodar de novo refaz a conta.
///
/// Uma tabela de preço de milhares de peças é numerada dentro do prazo da tela, então a conta é feita por trechos: as
/// alterações de uma transação são seguidas no registro (ninguém mais grava enquanto ela está aberta), e só as que ficam
/// de fora, poucas, interrompem a contagem.
pub(crate) fn numerar(tx: &Connection) -> Resultado<()> {
    let operacao = operacao_de_agora(tx)?;
    let so_vale_inteira: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM alteracao
                         WHERE operacao_id = ?1 AND tabela IN ('produto_preco', 'tabela_preco', 'compra_item'))",
        [&operacao],
        |l| l.get(0),
    )?;
    if !so_vale_inteira {
        return Ok(());
    }
    numerar_menos(tx, &operacao, DE_FORA)
}

/// O mesmo para a operação que começa por uma reserva (`operacoes::reservar_sobre`, `reservar_documento` e
/// `reservar_desfazer`): a devolução, o lançamento da compra, e desfazer a devolução, cancelar a venda ou estornar a
/// compra. A reserva é a primeira parte dela. Quem a recebe sabe que há uma operação a caminho, de qual
/// documento é e que faltam partes, também o terceiro caixa, que só a recebeu do segundo (`sync::chegada`).
pub(crate) fn numerar_com_a_reserva(tx: &Connection) -> Resultado<()> {
    numerar_menos(tx, &operacao_de_agora(tx)?, DE_FORA_COM_RESERVA)
}

fn operacao_de_agora(tx: &Connection) -> Resultado<String> {
    Ok(tx.query_row("SELECT rustinho_operacao()", [], |l| l.get(0))?)
}

fn numerar_menos(tx: &Connection, operacao: &str, de_fora: &str) -> Resultado<()> {
    let (todas, primeira, ultima): (i64, i64, i64) =
        tx.query_row("SELECT COUNT(*), MIN(seq), MAX(seq) FROM alteracao WHERE operacao_id = ?1", [operacao], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?))
        })?;
    if ultima - primeira + 1 != todas {
        return numerar_uma_a_uma(tx, operacao, de_fora);
    }
    // (O `+`: procura só entre as desta operação, e não em tudo o que a loja já mexeu nessas tabelas. A importação passa
    // aqui a cada peça.)
    let puladas: Vec<i64> = tx
        .prepare(&format!(
            "SELECT seq FROM alteracao WHERE +tabela IN ({de_fora}) AND seq BETWEEN ?1 AND ?2 ORDER BY seq"
        ))?
        .query_map([primeira, ultima], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    let total = todas - puladas.len() as i64;
    if total < 2 {
        return Ok(());
    }
    let mut trecho =
        tx.prepare("UPDATE alteracao SET grupo_posicao = seq - ?1, grupo_total = ?2 WHERE seq > ?3 AND seq < ?4")?;
    let mut depois_de = primeira - 1;
    for (antes, ate) in puladas.into_iter().chain([ultima + 1]).enumerate() {
        trecho.execute(params![primeira - 1 + antes as i64, total, depois_de, ate])?;
        depois_de = ate;
    }
    Ok(())
}

/// Acaba aqui a mudança de um cadastro, e o que vier depois, na mesma transação, já é outra. Para quem grava de uma vez
/// muitos cadastros (a importação das notas): cada peça vai inteira com os preços dela, cada nota de compra vai inteira com
/// os itens dela, e no caixa que recebe um cadastro só espera por outro de que depende (a nota, pelas peças dela).
pub(crate) fn separar(tx: &Connection) -> Resultado<()> {
    numerar(tx)?;
    tx.query_row("SELECT rustinho_operacao_acabou()", [], |_| Ok(()))?;
    Ok(())
}

/// O mesmo para o que só vale inteiro ainda que não mexa em preços: o que o assistente das pendências do XML faz com cada
/// peça (cadastrar, ligar os códigos da nota, e desfazer) e com a nota em rascunho que muda junto. A alteração sozinha não
/// é numerada: ela já é inteira.
pub(crate) fn separar_inteira(tx: &Connection) -> Resultado<()> {
    let operacao: String = tx.query_row("SELECT rustinho_operacao()", [], |l| l.get(0))?;
    numerar_uma_a_uma(tx, &operacao, DE_FORA)?;
    tx.query_row("SELECT rustinho_operacao_acabou()", [], |_| Ok(()))?;
    Ok(())
}

/// O mesmo, sem contar com que as alterações estejam seguidas: a posição de cada uma sai da ordem delas.
fn numerar_uma_a_uma(tx: &Connection, operacao: &str, de_fora: &str) -> Resultado<()> {
    let desta = format!("FROM alteracao WHERE operacao_id = ?1 AND tabela NOT IN ({de_fora})");
    let total: i64 = tx.query_row(&format!("SELECT COUNT(*) {desta}"), [operacao], |l| l.get(0))?;
    if total < 2 {
        return Ok(());
    }
    tx.execute(
        &format!(
            "UPDATE alteracao SET grupo_posicao = n.posicao, grupo_total = ?2
               FROM (SELECT seq AS s, ROW_NUMBER() OVER (ORDER BY seq) AS posicao {desta}) AS n
              WHERE alteracao.seq = n.s"
        ),
        params![operacao, total],
    )?;
    Ok(())
}

/// A maior geração do acompanhamento que este computador conhece para a peça: a das linhas gravadas e a das versões que
/// passaram pela troca (também as que perderam e as apagadas).
pub(crate) fn geracao_dos_precos(conn: &Connection, produto_id: &str) -> Resultado<i64> {
    Ok(conn.query_row(
        "SELECT MAX(COALESCE((SELECT MAX(geracao) FROM produto_preco WHERE produto_id = ?1), 0),
                    COALESCE((SELECT MAX(a.precedencia) / 2 FROM tabela_preco t
                               JOIN alteracao a ON a.tabela = 'produto_preco' AND a.chave = json_array(?1, t.numero)), 0))",
        [produto_id],
        |l| l.get(0),
    )?)
}
