//! Desistência de entrar numa loja e limpeza de uma junção interrompida.

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use crate::erro::{Erro, Resultado};
use crate::loja::{recebeu_de_outro, sem_usuarios, MARCA_JUNCAO, OUTRA_LOJA};
use crate::{config, sync, tempo};

/// Marcas de antes (T006b, P5: a loja escolhida na entrada e a confirmação por caixa saíram); a desistência ainda as
/// limpa de um banco que as tenha.
const MARCA_ALVO: &str = "juntar_alvo";
const PREFIXO_PAR: &str = "loja_par:";

/// Desistir de entrar numa loja (o caixa ainda sem usuários): tudo o que a
/// tentativa deixou sai, numa transação só — a troca de dados desligada, a
/// senha e os endereços da rede, os caixas conhecidos, as pendências, e cada
/// registro que veio de outro caixa (o banco não tinha dado próprio). Um
/// registro de fábrica (tabela de preço, unidade, categoria...) que a outra
/// loja tenha mudado volta a ser o de fábrica. Devolve quantos registros saíram.
///
/// A4 (0.9.15): só com uma tentativa de verdade (a marca da entrada, a loja
/// escolhida ou dados de outro caixa); sem ela, não mexe em nada (repetir a
/// desistência também não). Um registro que veio de outro caixa e também foi
/// mexido aqui tem origem incerta: nada é apagado e a desistência é recusada
/// (a loja nova continua bloqueada, para a recuperação com o suporte).
/// Preferências deste computador, a identidade dele e os arquivos (backups)
/// não são tocados.
pub fn desistir_da_juncao(conn: &mut Connection) -> Resultado<usize> {
    if !sem_usuarios(conn)? {
        return Err(Erro::validacao(
            "Este caixa já está configurado (tem usuários): não há junção para desistir. Para mudar a troca de \
             dados, use Configurações.",
        ));
    }
    let marcado =
        config::ler(conn, MARCA_JUNCAO)?.is_some() || crate::troca::protocolo4::guardado::tem_linha_raiz(conn)?;
    if !marcado && !recebeu_de_outro(conn)? {
        return Ok(0);
    }
    // T075 (OPUS-D-2): a troca de dados para antes de qualquer leitura do que apagar. Uma puxada em andamento
    // termina o lote que está aplicando e sai; daqui até o fim, nenhum lote entra. Antes, ela seguia por cima
    // da limpeza e a outra loja voltava. Depois, a troca fica desligada (sem `sync_ligado` nem senha).
    let caminho = conn.path().map(std::path::PathBuf::from);
    let _parada = sync::interromper(caminho.as_deref());
    let eu = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
    let incertos: i64 = conn.query_row(
        "SELECT COUNT(*) FROM (SELECT DISTINCT a.tabela, a.chave FROM alteracao a
                                WHERE a.dispositivo <> ?1
                                  AND EXISTS (SELECT 1 FROM alteracao b
                                               WHERE b.dispositivo = ?1 AND b.tabela = a.tabela AND b.chave = a.chave))",
        [&eu],
        |l| l.get(0),
    )?;
    if incertos > 0 {
        crate::registro::anotar(&format!(
            "entrada na loja: desistência recusada ({incertos} registros de origem incerta)"
        ));
        let quais = if incertos == 1 {
            "1 registro veio de outro caixa e também foi mexido neste computador, e não dá para saber de quem ele é"
                .into()
        } else {
            format!(
                "{incertos} registros vieram de outro caixa e também foram mexidos neste computador, e não dá para saber \
                 de quem são"
            )
        };
        return Err(Erro::validacao(format!(
            "Não deu para desfazer a entrada na loja: {quais}. Nada foi apagado. Chame o suporte para recuperar este \
             computador antes de criar uma loja nova."
        )));
    }
    let tocados: Vec<(String, String)> = conn
        .prepare("SELECT DISTINCT tabela, chave FROM alteracao WHERE dispositivo <> ?1")?
        .query_map([&eu], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    // Um banco novo, de fábrica, para pôr de volta o que era de fábrica.
    let fabrica = crate::banco::Banco::em_memoria()?;
    let tx = conn.transaction()?;
    tx.execute_batch("PRAGMA defer_foreign_keys = ON")?;
    tx.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", [])?;
    let mut saiu = 0;
    for (tabela, chave) in &tocados {
        if !sync::TABELAS.contains(&tabela.as_str()) {
            continue;
        }
        let (todas, pk) = sync::colunas_da_tabela(&tx, tabela)?;
        let valores: Vec<Value> = serde_json::from_str(chave).unwrap_or_default();
        if valores.len() != pk.len() || pk.is_empty() {
            continue;
        }
        let onde =
            pk.iter().enumerate().map(|(i, c)| format!("\"{c}\" = ?{}", i + 1)).collect::<Vec<_>>().join(" AND ");
        let args: Vec<rusqlite::types::Value> = valores.iter().map(json_para_sql).collect();
        saiu +=
            tx.execute(&format!("DELETE FROM \"{tabela}\" WHERE {onde}"), rusqlite::params_from_iter(args.iter()))?;
        if tabela == "config" {
            continue;
        }
        // De fábrica? Volta como era.
        let lista = todas.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
        let linha: Option<Vec<rusqlite::types::Value>> = fabrica
            .conn
            .query_row(
                &format!("SELECT {lista} FROM \"{tabela}\" WHERE {onde}"),
                rusqlite::params_from_iter(args.iter()),
                |l| (0..todas.len()).map(|i| l.get::<_, rusqlite::types::Value>(i)).collect(),
            )
            .optional()?;
        if let Some(linha) = linha {
            let marcas = (1..=todas.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ");
            tx.execute(
                &format!("INSERT INTO \"{tabela}\" ({lista}) VALUES ({marcas})"),
                rusqlite::params_from_iter(linha.iter()),
            )?;
        }
    }
    tx.execute("DELETE FROM alteracao WHERE dispositivo <> ?1", [&eu])?;
    for t in ["sync_par", "sync_endereco", "sync_pendencia", "sync_referencia", "sync_conflito"] {
        tx.execute(&format!("DELETE FROM {t}"), [])?;
    }
    // 010 (revisão 24, B3): também o que a viagem do registro de caixas anotou de cada caixa da loja (o último registro
    // visto e os itens de conta desconhecida, que davam o aviso de Início).
    tx.execute(
        "DELETE FROM config WHERE chave IN ('sync_ligado', 'sync_senha', 'sync_enderecos', 'sync_pendencias',
                                            'sync_quebradas', 'sync_atrasadas', ?1, ?2, ?4)
            OR chave LIKE ?3 OR chave LIKE 'p4_registro_visto:%' OR chave LIKE ?5",
        params![
            MARCA_JUNCAO,
            OUTRA_LOJA,
            format!("{PREFIXO_PAR}%"),
            MARCA_ALVO,
            format!("{}:%", crate::sync::CHAVE_P4_DESCONHECIDOS)
        ],
    )?;
    // 0.9.19 (protocolo 4): o que a entrada pelo convite deixou da loja também sai —
    // o pino da raiz e o registro de caixas e convites dela. A identidade deste
    // computador (o arquivo, fora do banco) fica: ela é deste computador, não da loja.
    crate::troca::protocolo4::cofre::desfazer_convites_da_entrada(&tx)?;
    tx.execute("DELETE FROM config WHERE chave IN ('p4_raiz', 'p4_convivencia_p3_ate')", [])?;
    // 010 (T006a, P4; §6, E7): a entrada pelo convite da Beta deixou a linha-raiz e o registro da loja (as contas, as
    // aprovações e as retiradas). Saem pela exceção: os gatilhos barram o `DELETE` nessas tabelas fora dela.
    crate::dados::excecao::com_excecao(&tx, || {
        // T020 (P3): e o item `livres` (a 0036).
        for t in
            ["caixa_retirada_chave", "caixa_retirada", "caixa_aprovacao", "conta_evento", "loja_livres", "loja_raiz"]
        {
            tx.execute(&format!("DELETE FROM {t}"), [])?;
        }
        Ok(())
    })?;
    tx.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", [])?;
    // Faixas de códigos: o que este caixa possa ter recebido não vale mais.
    crate::faixas::nova_geracao(&tx, "desistiu de entrar na loja")?;
    config::gravar(&tx, "sync_geracao", &tempo::novo_id())?;
    // Só nos testes: uma falha no fim da limpeza (a transação inteira volta).
    #[cfg(test)]
    if config::ler(&tx, "juntar_falhar_teste")?.is_some() {
        return Err(Erro::Interno("falha simulada no meio da desistência".into()));
    }
    tx.commit()?;
    crate::registro::anotar(&format!("entrada na loja desfeita: {saiu} registros recebidos saíram"));
    Ok(saiu)
}

fn json_para_sql(v: &Value) -> rusqlite::types::Value {
    use rusqlite::types::Value as V;
    match v {
        Value::Null => V::Null,
        Value::Bool(b) => V::Integer(*b as i64),
        Value::Number(n) => n.as_i64().map(V::Integer).or_else(|| n.as_f64().map(V::Real)).unwrap_or(V::Null),
        Value::String(s) => V::Text(s.clone()),
        outro => V::Text(outro.to_string()),
    }
}
