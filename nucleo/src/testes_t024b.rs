//! 010 (T024b, `plano_T024b.md` v2, fase A): a abertura diz o que fazer sem texto técnico, as frases genéricas são da
//! família da frase segura e a lista das pendências não repete a mesma frase.
//!
//! Os marcadores e as frases novas entram aqui como literais, para o teste compilar no código de antes (onde reprova
//! pela causa certa). Na fase B, o B6 iguala cada literal à constante nova.

use std::path::{Path, PathBuf};

/// A frase segura (doc 26 §4).
const FRASE_SEGURA: &str = "Não deu certo agora. Tente de novo; se continuar, avise o suporte.";
const FRASE_VERSAO_MAIS_NOVA: &str = "Estes dados são de uma versão mais nova do Rustinho. Instale a versão mais nova.";

fn pasta_nova(nome: &str) -> PathBuf {
    let p =
        std::env::temp_dir().join(format!("rustinho-t024b-{nome}-{}-{}", std::process::id(), crate::tempo::novo_id()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// Uma loja nova (só a estrutura) em `pasta/rustinho.db`, fechada.
fn banco_atual(pasta: &Path) -> PathBuf {
    let db = pasta.join("rustinho.db");
    drop(crate::Servico::abrir_para_teste(&db, false).expect("a loja nova abre"));
    db
}

fn abrir_com_erro(db: &Path) -> crate::Erro {
    match crate::Servico::abrir_para_teste(db, false) {
        Ok(_) => panic!("a abertura devia recusar"),
        Err(e) => e,
    }
}

fn anotados_com(pedacos: &[&str]) -> usize {
    crate::registro::textos_anotados_de_teste().iter().filter(|t| pedacos.iter().all(|p| t.contains(p))).count()
}

/// A1: dados de uma versão mais nova (estrutura N+1, com uma tabela a mais) dão o marcador próprio e a frase que diz o
/// que fazer, sem "Erro interno" nem o número da estrutura. O detalhe (o caminho e a estrutura) vai ao registro.
#[test]
fn t024b_a1_versao_mais_nova_tem_marcador_e_frase() {
    let pasta = pasta_nova("a1");
    let db = banco_atual(&pasta);
    let futura = {
        let c = rusqlite::Connection::open(&db).unwrap();
        let v: i64 = c.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        c.execute_batch("CREATE TABLE tabela_de_uma_versao_futura_t024b (id TEXT PRIMARY KEY)").unwrap();
        c.pragma_update(None, "user_version", v + 1).unwrap();
        v + 1
    };
    let e = abrir_com_erro(&db);
    let texto = e.to_string();
    assert_eq!(e.nome_do_campo(), Some("versao_mais_nova"), "a versão mais nova não tem o marcador: {texto}");
    assert_eq!(texto, FRASE_VERSAO_MAIS_NOVA);
    assert_eq!(e.para_a_tela(), FRASE_VERSAO_MAIS_NOVA);
    let nome = pasta.file_name().unwrap().to_string_lossy().to_string();
    assert!(!texto.contains("estrutura") && !texto.contains(&futura.to_string()), "{texto}");
    assert!(
        anotados_com(&[&nome, "estrutura", &futura.to_string()]) >= 1,
        "o registro não anotou o caminho e a estrutura {futura}"
    );
    let _ = std::fs::remove_dir_all(&pasta);
}

/// Prova da dev.3 com o banco da dev.4 (29/12/2026): a versão nova acrescenta colunas às tabelas de antes, e isso não a faz
/// "de outra linha". Uma tabela de antes que falta, ou sem uma coluna, continua sendo de outra linha.
#[test]
fn t024b_a1_versao_mais_nova_com_coluna_a_mais() {
    let pasta = pasta_nova("a1c");
    let db = banco_atual(&pasta);
    {
        let c = rusqlite::Connection::open(&db).unwrap();
        let v: i64 = c.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        c.execute_batch("ALTER TABLE venda ADD COLUMN coluna_futura TEXT NOT NULL DEFAULT ''").unwrap();
        c.pragma_update(None, "user_version", v + 1).unwrap();
    }
    let e = abrir_com_erro(&db);
    assert_eq!((e.nome_do_campo(), e.to_string().as_str()), (Some("versao_mais_nova"), FRASE_VERSAO_MAIS_NOVA));
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch("ALTER TABLE venda RENAME COLUMN criado_em TO de_outra")
        .unwrap();
    assert_eq!(abrir_com_erro(&db).to_string(), crate::banco::TEXTO_OUTRA_LINHA);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// A2: a atualização que falhou (o arquivo de estado `falhou`) dá o marcador próprio e uma frase sem o caminho, o
/// motivo nem o arquivo guardado. O motivo e o arquivo guardado vão ao registro.
#[test]
fn t024b_a2_falha_da_atualizacao_sem_caminho_nem_motivo() {
    let pasta = pasta_nova("a2");
    let db = banco_atual(&pasta);
    let id = crate::tempo::novo_id();
    let v: i64 = rusqlite::Connection::open(&db).unwrap().query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
    let motivo = format!("MOTIVO_T024B_{id} near x");
    let guardado = format!("rustinho.db.falha-t024b-{id}.db");
    let estado = serde_json::json!({
        "fase": "falhou", "versao_antes": v, "versao_alvo": v, "copia": "rustinho.db.antes-t024b.db",
        "motivo": motivo, "guardado_em": guardado, "quando": "2026-12-07 00:00:00"
    });
    std::fs::write(crate::migracao::arquivo_de_estado(&db), estado.to_string()).unwrap();
    let e = abrir_com_erro(&db);
    let texto = e.to_string();
    assert_eq!(e.nome_do_campo(), Some("atualizacao_falhou"), "a falha da atualização não tem o marcador: {texto}");
    assert!(!texto.contains('/') && !texto.contains('\\'), "caminho na tela: {texto}");
    assert!(!texto.contains("MOTIVO_T024B") && !texto.contains("falha-t024b"), "motivo ou arquivo na tela: {texto}");
    assert!(!texto.contains("Motivo"), "{texto}");
    assert!(texto.contains("posto de volta"), "{texto}");
    assert!(texto.contains("Tentar a atualização de novo"), "{texto}");
    assert!(anotados_com(&[&format!("MOTIVO_T024B_{id}")]) >= 1, "o motivo não foi ao registro");
    assert!(anotados_com(&[&format!("falha-t024b-{id}")]) >= 1, "o arquivo guardado não foi ao registro");
    let _ = std::fs::remove_dir_all(&pasta);
}

/// A3: a pasta dos dados que não dá para usar (aqui, um arquivo no lugar dela) dá o marcador próprio e a frase sem o
/// texto do sistema nem o caminho. A causa exata é só do Linux (AQ-10: no Windows o tipo do erro pode ser outro).
#[test]
fn t024b_a3_pasta_dos_dados_sem_texto_do_sistema() {
    let pasta = pasta_nova("a3");
    std::fs::write(pasta.join("sou-um-arquivo"), b"x").unwrap();
    let db = pasta.join("sou-um-arquivo").join("dados").join("rustinho.db");
    let e = abrir_com_erro(&db);
    let texto = e.to_string();
    assert_eq!(e.nome_do_campo(), Some("pasta_dos_dados"), "a pasta dos dados não tem o marcador: {texto}");
    assert!(texto.starts_with("Não deu para usar a pasta dos dados"), "{texto}");
    assert!(!texto.contains("os error"), "texto do sistema na tela: {texto}");
    assert!(!texto.contains(&*pasta.to_string_lossy()) && !texto.contains('/'), "caminho na tela: {texto}");
    // Parecer 107, M-2: o detalhe (o caminho e o texto do sistema) vai ao registro. O contador de teste conta a
    // anotação mesmo sem a pasta do registro (AQ-8: no programa, sem ela, o detalhe se perde; fica dito no relato).
    let nome = pasta.file_name().unwrap().to_string_lossy().to_string();
    assert!(
        anotados_com(&["abertura: a pasta dos dados não serviu (", &nome, "os error"]) >= 1,
        "o registro não anotou o caminho e o texto do sistema da pasta dos dados"
    );
    #[cfg(unix)]
    assert_eq!(
        texto,
        "Não deu para usar a pasta dos dados: no lugar da pasta tem um arquivo. Tente de novo; se continuar, avise o \
         suporte."
    );
    let _ = std::fs::remove_dir_all(&pasta);
}

/// A4: o erro do banco e o erro interno chegam à tela como a frase segura (sem "banco de dados", "erro do programa"
/// nem "registro técnico").
#[test]
fn t024b_a4_erro_do_banco_e_interno_sao_a_frase_segura() {
    let banco = crate::Erro::Banco(rusqlite::Error::QueryReturnedNoRows);
    let interno = crate::Erro::Interno("falha de teste".into());
    assert_eq!(banco.para_a_tela(), FRASE_SEGURA);
    assert_eq!(interno.para_a_tela(), FRASE_SEGURA);
}

/// A7 (B-1): na lista das pendências, o `ultimo_erro` igual ao `detalhe` não se repete (vai vazio); diferente, fica.
/// A coluna não muda.
#[test]
fn t024b_a7_pendencia_nao_repete_a_mesma_frase() {
    let b = crate::banco::Banco::em_memoria().unwrap();
    let igual = "Os dados não passaram na conferência do seu computador.";
    for (id, detalhe, ultimo) in [("t024b-a", igual, igual), ("t024b-b", igual, "Outra frase de teste.")] {
        b.conn
            .execute(
                "INSERT INTO sync_pendencia (lado, alteracao_id, motivo, detalhe, ultimo_erro, criado_em, atualizado_em)
                 VALUES ('recebida', ?1, 'erro_aplicacao', ?2, ?3, '2026-12-07 00:00:00', '2026-12-07 00:00:00')",
                rusqlite::params![id, detalhe, ultimo],
            )
            .unwrap();
    }
    let lista = crate::sync::pendencias_da_troca(&b.conn).unwrap();
    let a = lista.iter().find(|p| p.alteracao_id == "t024b-a").expect("a pendência a");
    let bb = lista.iter().find(|p| p.alteracao_id == "t024b-b").expect("a pendência b");
    assert_eq!(a.detalhe, igual);
    assert_eq!(a.ultimo_erro, "", "a mesma frase aparece duas vezes na tela");
    assert_eq!((bb.detalhe.as_str(), bb.ultimo_erro.as_str()), (igual, "Outra frase de teste."));
    let coluna: String = b
        .conn
        .query_row("SELECT ultimo_erro FROM sync_pendencia WHERE alteracao_id = 't024b-a'", [], |l| l.get(0))
        .unwrap();
    assert_eq!(coluna, igual, "a coluna não muda");
}

// Fase B (a correção): B1, B2 e B6. O B3 está no `backup.rs`, o B4 no `p4.rs` e o B5 e o B5b na ponte (`ponte.rs`).

/// B1 (V2): a frase da pasta dos dados sai do tipo do erro (nunca do texto do sistema): sem permissão, disco cheio
/// (o conselho é deste computador) e um tipo "outro" (sem causa, a frase segura do disco). Sintéticos: o `unshare -r`
/// não deixa provar a permissão de verdade.
#[test]
fn t024b_b1_a_frase_da_pasta_dos_dados_pelo_tipo_do_erro() {
    use std::io::{Error, ErrorKind as K};
    let frase = |k: K| {
        let e = crate::api::erro_da_pasta_dos_dados(&Error::new(k, "texto do sistema t024b-b1"));
        assert_eq!(e.nome_do_campo(), Some(crate::api::CAMPO_PASTA_DOS_DADOS), "{e}");
        assert_eq!(e.para_a_tela(), e.to_string());
        e.to_string()
    };
    assert_eq!(
        frase(K::PermissionDenied),
        "Não deu para usar a pasta dos dados: sem permissão para usar a pasta. Tente de novo; se continuar, avise o \
         suporte."
    );
    assert_eq!(
        frase(K::StorageFull),
        "Não deu para usar a pasta dos dados: o disco está cheio. Libere espaço neste computador e tente de novo."
    );
    assert_eq!(frase(K::Other), "Não deu para usar a pasta dos dados. Tente de novo; se continuar, avise o suporte.");
    for k in [K::PermissionDenied, K::StorageFull, K::Other] {
        assert!(!frase(k).contains("t024b-b1"), "o texto do sistema foi para a tela");
    }
}

/// B2 (V2 e V3): a frase da tela de erro da abertura. Os quatro marcadores e a recusa escrita de propósito (o "já está
/// aberto") ficam como estão; o erro do banco ("database is locked") e o interno viram a frase segura, sem o caminho;
/// o registro leva o caminho e o texto do banco.
#[test]
fn t024b_b2_a_frase_da_abertura() {
    use crate::Erro;
    let pasta = pasta_nova("b2");
    let db = pasta.join("rustinho.db");
    for (campo, texto) in [
        (crate::banco::CAMPO_ANTES_DA_BETA, crate::banco::TEXTO_ANTES_DA_BETA),
        (crate::banco::CAMPO_VERSAO_MAIS_NOVA, crate::banco::TEXTO_VERSAO_MAIS_NOVA),
        (crate::migracao::CAMPO_ATUALIZACAO_FALHOU, crate::migracao::TEXTO_ATUALIZACAO_FALHOU),
        (crate::api::CAMPO_PASTA_DOS_DADOS, "Não deu para usar a pasta dos dados: o disco está cheio. Libere espaço."),
    ] {
        assert_eq!(crate::api::frase_da_abertura(&Erro::campo(campo, texto), &db), texto, "{campo}");
    }
    let aberto = "O Rustinho já está aberto neste computador (frase de teste t024b-b2).";
    assert_eq!(crate::api::frase_da_abertura(&Erro::validacao(aberto), &db), aberto);

    let travado = Erro::Banco(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
        Some("database is locked".into()),
    ));
    let t = crate::api::frase_da_abertura(&travado, &db);
    assert_eq!(t, FRASE_SEGURA);
    assert!(!t.contains("database") && !t.contains('/') && !t.contains('\\'), "{t}");
    let nome = pasta.file_name().unwrap().to_string_lossy().to_string();
    assert!(
        anotados_com(&["abertura: ", &nome, "database is locked"]) >= 1,
        "o registro não levou o caminho e o texto do banco"
    );
    let interno = Erro::Interno("falha de teste t024b-b2".into());
    assert_eq!(crate::api::frase_da_abertura(&interno, &db), FRASE_SEGURA);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// B6: cada literal da fase A é igual à constante nova (as frases e os marcadores). Uma palavra mudada numa das
/// constantes reprova aqui (M25).
#[test]
fn t024b_b6_os_literais_da_fase_a_sao_as_constantes() {
    assert_eq!(FRASE_SEGURA, crate::erro::TEXTO_FRASE_SEGURA);
    assert_eq!(FRASE_SEGURA, crate::erro::TEXTO_ERRO_DO_BANCO);
    assert_eq!(FRASE_SEGURA, crate::erro::TEXTO_ERRO_INTERNO);
    assert_eq!(FRASE_VERSAO_MAIS_NOVA, crate::banco::TEXTO_VERSAO_MAIS_NOVA);
    assert_eq!("versao_mais_nova", crate::banco::CAMPO_VERSAO_MAIS_NOVA);
    assert_eq!("atualizacao_falhou", crate::migracao::CAMPO_ATUALIZACAO_FALHOU);
    assert_eq!("pasta_dos_dados", crate::api::CAMPO_PASTA_DOS_DADOS);
    assert_eq!("Não deu para usar a pasta dos dados", crate::api::TEXTO_PASTA_DOS_DADOS);
    // O literal do A12 (`api.rs`, `panico_antes_do_commit_desfaz_e_bloqueia`).
    assert_eq!(
        "Não deu certo agora. Confira se a operação foi gravada antes de repetir e reabra o Rustinho; se o problema \
         voltar, avise o suporte.",
        crate::erro::TEXTO_PELA_METADE
    );
    // O A2 confere pedaços da frase da atualização que falhou.
    // O Main.qml mostra o botão da atualização pela ponte (não pelo texto), mas o texto continua a dizer o nome dele.
    for pedaco in ["posto de volta", "Tentar a atualização de novo"] {
        assert!(crate::migracao::TEXTO_ATUALIZACAO_FALHOU.contains(pedaco), "{pedaco}");
    }
}

/// T099 (Astra #10, rev36 m6): com o ajuste das cópias ilegível, `pastas_das_copias` devolve o erro (antes devolvia só
/// a pasta padrão, e o Print podia gravar dentro da pasta configurada).
#[test]
fn t099_ajuste_das_copias_ilegivel_devolve_o_erro() {
    let mut s = crate::Servico::em_memoria().unwrap();
    let pastas = s.pastas_das_copias().expect("com o ajuste legível, as pastas");
    assert!(!pastas.is_empty());
    s.banco_para_teste().conn.execute_batch("ALTER TABLE config RENAME TO config_fora").unwrap();
    assert!(s.pastas_das_copias().is_err(), "ajuste ilegível: erro, não só a padrão");
}
