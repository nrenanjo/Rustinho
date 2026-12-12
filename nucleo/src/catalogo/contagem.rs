//! A contagem de peças guardada por conexão (PEND-39, passo 7.5): o total do
//! cabeçalho de Peças, refeito só quando o banco mudou. É da busca
//! (`busca::total_guardado`), num módulo próprio e sem dependência de outro
//! módulo do núcleo: assim o backup a esquece ao trocar o banco (R-3) sem
//! criar ciclo entre os módulos (`backup → busca` fecharia `backup → busca →
//! produtos → faixas → sync → banco → backup`; veja `tests/dependencias.rs`).

use std::sync::Mutex;

use rusqlite::Connection;

use crate::erro::Resultado;

/// ((conexão, com as inativas), (data_version, total_changes), peças).
type Guardada = ((i64, bool), (i64, u64), i64);
static GUARDADAS: Mutex<Vec<Guardada>> = Mutex::new(Vec::new());

/// O número que `banco::registrar_funcoes` deu à conexão (`rustinho_conexao()`).
fn numero_da_conexao(conn: &Connection) -> Option<i64> {
    conn.prepare_cached("SELECT rustinho_conexao()").and_then(|mut c| c.query_row([], |l| l.get(0))).ok()
}

/// A contagem guardada desta conexão, se o banco não mudou desde ela: nesta
/// conexão (o número de mudanças dela) ou em outra (`PRAGMA data_version`: a
/// troca de dados, o backup). Senão, `contar` e guarda. Sem o número da
/// conexão, conta sempre.
pub(crate) fn guardada(
    conn: &Connection,
    incluir_inativas: bool,
    contar: impl FnOnce() -> Resultado<i64>,
) -> Resultado<i64> {
    let Some(conexao) = numero_da_conexao(conn) else {
        return contar();
    };
    let chave = (conexao, incluir_inativas);
    let versao: i64 = conn.prepare_cached("PRAGMA data_version")?.query_row([], |l| l.get(0))?;
    let marca = (versao, conn.total_changes());
    let ja =
        GUARDADAS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|g| g.0 == chave && g.1 == marca).map(|g| g.2);
    if let Some(n) = ja {
        return Ok(n);
    }
    let n = contar()?;
    let mut guardadas = GUARDADAS.lock().unwrap_or_else(|e| e.into_inner());
    guardadas.retain(|g| g.0 != chave);
    if guardadas.len() >= 32 {
        guardadas.remove(0);
    }
    guardadas.push((chave, marca, n));
    Ok(n)
}

/// R-3 (revisão cruzada de 13/11): esquece a contagem e as respostas guardadas
/// (`resposta_guardada`) da conexão. O
/// backup chama logo depois de trocar o banco nela (`conn.restore`): a troca
/// pela API de backup do SQLite não muda o `data_version` nem o
/// `total_changes` desta conexão, e a marca não perceberia.
pub fn esquecer(conn: &Connection) {
    if let Some(conexao) = numero_da_conexao(conn) {
        GUARDADAS.lock().unwrap_or_else(|e| e.into_inner()).retain(|g| g.0 .0 != conexao);
        RESPOSTAS.lock().unwrap_or_else(|e| e.into_inner()).retain(|g| g.0 .0 != conexao);
    }
}

/// ((conexão, pergunta), (data_version, total_changes), resposta).
type Resposta = ((i64, String), (i64, u64), bool);
static RESPOSTAS: Mutex<Vec<Resposta>> = Mutex::new(Vec::new());

/// 016 (revisão 22, achado 2): o mesmo guardado, para uma resposta sim/não que só depende do banco (o lote do aviso
/// "ainda pode ser desfeito?", que o Início pergunta a cada abertura e a cada clique). Refeita só quando o banco mudou
/// (nesta conexão ou em outra); o backup a esquece com a contagem (`esquecer`). Sem o número da conexão, calcula
/// sempre. Dentro de uma transação também calcula sempre e não guarda (revisão 23, F3): se ela for desfeita, o
/// `total_changes` não volta, e a resposta do estado desfeito ficaria valendo.
pub(crate) fn resposta_guardada(
    conn: &Connection,
    pergunta: &str,
    calcular: impl FnOnce() -> Resultado<bool>,
) -> Resultado<bool> {
    if !conn.is_autocommit() {
        return calcular();
    }
    let Some(conexao) = numero_da_conexao(conn) else {
        return calcular();
    };
    let versao: i64 = conn.prepare_cached("PRAGMA data_version")?.query_row([], |l| l.get(0))?;
    let marca = (versao, conn.total_changes());
    let ja = RESPOSTAS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|g| g.0 .0 == conexao && g.0 .1 == pergunta && g.1 == marca)
        .map(|g| g.2);
    if let Some(r) = ja {
        return Ok(r);
    }
    let r = calcular()?;
    let mut respostas = RESPOSTAS.lock().unwrap_or_else(|e| e.into_inner());
    respostas.retain(|g| !(g.0 .0 == conexao && g.0 .1 == pergunta));
    if respostas.len() >= 32 {
        respostas.remove(0);
    }
    respostas.push(((conexao, pergunta.to_string()), marca, r));
    Ok(r)
}

#[cfg(test)]
mod testes {
    use std::cell::Cell;

    use super::*;

    /// Revisão 22 (achado 2): a resposta guardada vale enquanto o banco não muda; uma gravação nesta conexão, o
    /// `esquecer` do backup e outra pergunta a refazem.
    #[test]
    fn resposta_guardada_so_vale_com_o_banco_igual() {
        let b = crate::banco::Banco::em_memoria().unwrap();
        let chamadas = Cell::new(0);
        let perguntar = |p: &str, r: bool| {
            resposta_guardada(&b.conn, p, || {
                chamadas.set(chamadas.get() + 1);
                Ok(r)
            })
            .unwrap()
        };
        assert!(perguntar("lote:a", true));
        assert!(perguntar("lote:a", false), "o banco igual: a resposta guardada");
        assert_eq!(chamadas.get(), 1);
        assert!(!perguntar("lote:b", false), "outra pergunta, outra resposta");
        assert_eq!(chamadas.get(), 2);
        b.conn.execute("INSERT INTO config (chave, valor) VALUES ('teste_resposta', '1')", []).unwrap();
        assert!(!perguntar("lote:a", false), "o banco mudou: refeita");
        assert_eq!(chamadas.get(), 3);
        esquecer(&b.conn);
        assert!(perguntar("lote:a", true), "o backup esqueceu: refeita");
        assert_eq!(chamadas.get(), 4);
    }

    /// Revisão 23 (F1): outro caixa (outra conexão no mesmo arquivo, como na troca de dados) gravou: a resposta
    /// guardada desta conexão é refeita, pelo `data_version`.
    #[test]
    fn resposta_guardada_refeita_quando_outra_conexao_grava() {
        let pasta = std::env::temp_dir().join(format!("rustinho-resposta-{}", crate::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("rustinho.db");
        let b = crate::banco::Banco::abrir_em(&caminho, Some("pc-a")).unwrap();
        let outra = Connection::open(&caminho).unwrap();
        crate::banco::registrar_funcoes(&outra).unwrap();
        let chamadas = Cell::new(0);
        let perguntar = |r: bool| {
            resposta_guardada(&b.conn, "lote:outra", || {
                chamadas.set(chamadas.get() + 1);
                Ok(r)
            })
            .unwrap()
        };
        assert!(perguntar(true));
        assert!(perguntar(false), "nada mudou: a resposta guardada");
        assert_eq!(chamadas.get(), 1);
        outra.execute("INSERT INTO config (chave, valor) VALUES ('teste_outra', '1')", []).unwrap();
        assert!(!perguntar(false), "outra conexão gravou: refeita");
        assert_eq!(chamadas.get(), 2);
        drop(outra);
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Revisão 23 (F3): a resposta calculada dentro de uma transação que é desfeita não fica guardada.
    #[test]
    fn resposta_guardada_nao_guarda_dentro_de_transacao() {
        let b = crate::banco::Banco::em_memoria().unwrap();
        let chamadas = Cell::new(0);
        let perguntar = |r: bool| {
            resposta_guardada(&b.conn, "lote:transacao", || {
                chamadas.set(chamadas.get() + 1);
                Ok(r)
            })
            .unwrap()
        };
        b.conn.execute_batch("BEGIN").unwrap();
        b.conn.execute("INSERT INTO config (chave, valor) VALUES ('teste_transacao', '1')", []).unwrap();
        assert!(perguntar(true), "dentro da transação: calculada");
        b.conn.execute_batch("ROLLBACK").unwrap();
        assert!(!perguntar(false), "desfeita: a resposta de dentro não vale");
        assert_eq!(chamadas.get(), 2);
    }
}
