//! Os gatilhos do Rustinho postos em dia: só o que falta ou está diferente é gravado, e tudo numa transação só.
//!
//! Antes, cada abertura apagava e criava de novo todos os gatilhos, um a um e fora de transação: mais de 300
//! confirmações, cada uma à espera do disco (minutos num computador com o disco ocupado), e uma queda no meio deixava
//! o banco sem parte deles. Quem sabe o que cada gatilho faz (`troca::sync`, `protocolo4::guardado`) só diz como ele
//! deve ser; aqui se compara com o que está guardado e se grava a diferença.

use std::collections::BTreeMap;

use rusqlite::Connection;

use crate::erro::Resultado;

/// Um gatilho como ele deve estar no banco.
pub(crate) struct Gatilho {
    pub nome: String,
    /// O `CREATE TRIGGER <nome> …` inteiro, com a tabela e o corpo, sem o `;` do fim. O SQLite guarda este texto como
    /// ele veio, e é por ele que se sabe se o gatilho está certo: um texto novo (outra versão do Rustinho, uma coluna a
    /// mais) é gravado uma vez.
    pub sql: String,
}

/// Reutiliza a declaração da própria estrutura. Na reabertura e na restauração
/// valem as mesmas regras de chegada das vendas de uma loja recém-criada.
pub(crate) fn dos_orcamentos() -> Resultado<Vec<Gatilho>> {
    let fonte = include_str!("../migracoes/0055_conferencias.sql");
    ["orcamento_apos_chegada", "orcamento_apos_mudanca"]
        .into_iter()
        .map(|nome| {
            let inicio = format!("CREATE TRIGGER {nome} ");
            let sql = fonte
                .find(&inicio)
                .and_then(|i| fonte[i..].split_once("\nEND;"))
                .map(|(corpo, _)| format!("{corpo}\nEND"))
                .ok_or_else(|| crate::erro::Erro::Interno(format!("faltou a definição de {nome} na estrutura 55")))?;
            Ok(Gatilho { nome: nome.into(), sql })
        })
        .collect()
}

/// Dos `certos`, os que faltam no banco ou estão lá diferentes, com o mesmo nome. Só lê.
pub(crate) fn a_mudar<'a>(conn: &Connection, certos: &'a [Gatilho]) -> Resultado<Vec<&'a Gatilho>> {
    let guardados: BTreeMap<String, String> = conn
        .prepare("SELECT name, COALESCE(sql, '') FROM sqlite_master WHERE type = 'trigger'")?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(certos.iter().filter(|g| guardados.get(&g.nome) != Some(&g.sql)).collect())
}

/// Cria ou troca cada um, dentro da transação de quem chama: é tudo ou nada, e um erro desfaz só isto e a deixa aberta,
/// com o que já tinha feito. Os outros gatilhos do banco não são tocados.
pub(crate) fn trocar(tx: &Connection, mudar: &[&Gatilho]) -> Resultado<()> {
    tx.execute_batch("SAVEPOINT gatilhos_em_dia")?;
    for g in mudar {
        if let Err(e) = tx.execute_batch(&format!("DROP TRIGGER IF EXISTS {};\n{};", g.nome, g.sql)) {
            let _ = tx.execute_batch("ROLLBACK TO gatilhos_em_dia; RELEASE gatilhos_em_dia");
            return Err(e.into());
        }
    }
    Ok(tx.execute_batch("RELEASE gatilhos_em_dia")?)
}
