//! 010 (T009b, M-30; `plano_T009b.md` com a emenda do parecer 89): guardar a loja de antes da Beta e começar uma loja
//! nova. As lojas antigas são as amostras de verdade de `nucleo/tests/amostras_beta/` (geradas pelos programas
//! publicados; a `dev1_wal_pendente` tem a Bia só no `-wal`).

use std::path::{Path, PathBuf};

use crate::loja_antiga::{guardar_loja_de_antes_da_beta, PASTA_DAS_GUARDADAS};

fn amostra(nome: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/amostras_beta").join(nome)
}

fn pasta_nova(nome: &str) -> PathBuf {
    let p =
        std::env::temp_dir().join(format!("rustinho-t009b-{nome}-{}-{}", std::process::id(), crate::tempo::novo_id()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn sha(caminho: &Path) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(std::fs::read(caminho).unwrap()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Os arquivos da pasta (sem subpastas), com o SHA de cada um. O `-shm` (o índice que o SQLite refaz a cada leitura)
/// entra só pela presença: os bytes dele são detalhe do SQLite (parecer 95, B-3). A `.trava` também: no Windows o
/// programa aberto a mantém travada e ler os bytes dela falha (os error 33, J1 da T023); o conteúdo não é dado da loja.
fn retrato(pasta: &Path) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(pasta)
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            let s = if so_pela_presenca(&n) { "presente".to_string() } else { sha(&e.path()) };
            (n, s)
        })
        .collect();
    v.sort();
    v
}

fn so_pela_presenca(nome: &str) -> bool {
    nome.ends_with("-shm") || nome.ends_with(".trava")
}

/// T023 (J1, t009b no Windows): o retrato não lê os bytes da `.trava`. Dois conteúdos diferentes dão o mesmo retrato;
/// e sem leitura (o que no Windows falha com a trava presa) a `.trava` aparece como presente.
#[test]
fn t023_o_retrato_nao_le_a_trava() {
    let a = pasta_nova("retrato-trava-a");
    let b = pasta_nova("retrato-trava-b");
    std::fs::write(a.join("rustinho.db.trava"), b"processo 1").unwrap();
    std::fs::write(b.join("rustinho.db.trava"), b"outro processo, outro tamanho").unwrap();
    assert_eq!(retrato(&a), retrato(&b), "a .trava entra só pela presença");
    assert_eq!(retrato(&a), vec![("rustinho.db.trava".to_string(), "presente".to_string())]);
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// A loja da `dev1_wal_pendente` (o `.db`, o `-wal` e o `-shm`) na pasta, mais os acompanhantes de mentira: o estado
/// de uma atualização (`.migracao`), o arquivo dos códigos (`.codigos`) e uma restauração pela metade (`.restaurando`);
/// e uma pasta `backups/` com uma cópia, que fica onde está.
fn loja_antiga_com_acompanhantes(pasta: &Path) -> PathBuf {
    let db = pasta.join("rustinho.db");
    for (de, para) in [
        ("dev1_wal_pendente.db", "rustinho.db"),
        ("dev1_wal_pendente.db-wal", "rustinho.db-wal"),
        ("dev1_wal_pendente.db-shm", "rustinho.db-shm"),
    ] {
        std::fs::copy(amostra(de), pasta.join(para)).unwrap();
    }
    std::fs::write(pasta.join("rustinho.db.migracao"), b"{\"fase\":\"Falhou\"}").unwrap();
    std::fs::write(pasta.join("rustinho.db.codigos"), b"contadores da loja antiga").unwrap();
    std::fs::write(pasta.join("rustinho.db.restaurando"), b"pela metade").unwrap();
    std::fs::create_dir_all(pasta.join("backups")).unwrap();
    std::fs::write(pasta.join("backups/antiga.rbk"), b"copia antiga").unwrap();
    db
}

/// O que a abertura do Rustinho já fez antes de mostrar o botão: a mesma leitura (só leitura) da conferência de antes
/// da Beta. Num banco em WAL, o SQLite refaz o índice temporário (`-shm`) e, sem ele, cria o `-shm` e um `-wal` vazio,
/// mesmo só lendo; os dados (o `.db` e o conteúdo do `-wal`) não mudam. A foto "antes" é tirada depois desta leitura,
/// como na tela de verdade; os dados de origem são conferidos à parte (`dados_iguais_a_amostra`).
fn como_a_abertura_ja_leu(db: &Path) {
    let _ = crate::banco::e_de_antes_da_beta(db);
}

/// O `.db` e o `-wal` guardados são os bytes da amostra (os dados não mudaram em nenhum momento).
fn dados_iguais_a_amostra(pasta: &Path) {
    assert_eq!(sha(&pasta.join("rustinho.db")), sha(&amostra("dev1_wal_pendente.db")), "o .db mudou");
    assert_eq!(sha(&pasta.join("rustinho.db-wal")), sha(&amostra("dev1_wal_pendente.db-wal")), "o -wal mudou");
}

/// Os usuários de um banco guardado, lidos numa cópia (abrir um banco com `-wal` mexe no `-shm`: o guardado fica
/// intacto).
fn usuarios_da_copia(pasta_guardada: &Path) -> Vec<String> {
    let copia = pasta_nova("leitura");
    for e in std::fs::read_dir(pasta_guardada).unwrap().flatten() {
        std::fs::copy(e.path(), copia.join(e.file_name())).unwrap();
    }
    let c = rusqlite::Connection::open(copia.join("rustinho.db")).unwrap();
    let mut s = c.prepare("SELECT nome FROM usuario ORDER BY nome").unwrap();
    let v = s.query_map([], |l| l.get(0)).unwrap().map(Result::unwrap).collect();
    drop(s);
    drop(c);
    let _ = std::fs::remove_dir_all(&copia);
    v
}

#[test]
fn t009b_guarda_a_loja_antiga_com_os_acompanhantes_e_a_nova_abre_vazia() {
    let pasta = pasta_nova("guarda");
    let db = loja_antiga_com_acompanhantes(&pasta);
    como_a_abertura_ja_leu(&db);
    let antes = retrato(&pasta);
    let backup_antes = sha(&pasta.join("backups/antiga.rbk"));

    let (guardada, arquivos) = guardar_loja_de_antes_da_beta(&db).expect("a loja antiga é guardada");
    dados_iguais_a_amostra(&guardada);

    // Tudo o que acompanha o banco foi junto, com os mesmos nomes e os mesmos bytes; a trava fica.
    assert_eq!(guardada.parent().unwrap(), pasta.join(PASTA_DAS_GUARDADAS));
    let movidos: Vec<(String, String)> = antes.iter().filter(|(n, _)| n != "rustinho.db.trava").cloned().collect();
    assert_eq!(movidos.len(), 6, "a amostra tem o banco, o -wal, o -shm e três acompanhantes");
    assert_eq!(retrato(&guardada), movidos, "o guardado não é igual ao de antes");
    assert_eq!(arquivos.last().map(|a| a.nome.as_str()), Some("rustinho.db"), "o banco não foi o último");
    for (n, _) in &movidos {
        assert!(!pasta.join(n).exists(), "{n} ficou na pasta de dados (valeria para a loja nova)");
    }
    assert_eq!(sha(&pasta.join("backups/antiga.rbk")), backup_antes, "a pasta das cópias mudou");
    // A loja guardada reabre como era (a Bia, que só estava no `-wal`, continua lá).
    assert_eq!(usuarios_da_copia(&guardada), vec!["Ana".to_string(), "Bia".to_string()]);
    // A próxima abertura cria uma loja vazia da Beta.
    let nova = crate::banco::Banco::abrir(&db).expect("a loja nova abre");
    let usuarios: i64 = nova.conn.query_row("SELECT COUNT(*) FROM usuario", [], |l| l.get(0)).unwrap();
    assert_eq!(usuarios, 0, "a loja nova não começou vazia");
    drop(nova);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// B-6 do parecer 114: a sonda numa pasta virgem (só o `.db`, em WAL, sem `-wal` nem `-shm`). O SQLite cria o `-shm`
/// e um `-wal` vazio mesmo só lendo; o `.db` não muda, e a loja guardada leva os três, com o `.db` igual ao de antes.
#[test]
fn t023_a_sonda_na_pasta_virgem() {
    let pasta = pasta_nova("sonda-virgem");
    let db = pasta.join("rustinho.db");
    std::fs::copy(amostra("dev1_wal_pendente.db"), &db).unwrap();
    let original = sha(&db);
    assert_eq!(retrato(&pasta), vec![("rustinho.db".to_string(), original.clone())], "a pasta começa virgem");
    assert!(crate::banco::e_de_antes_da_beta(&db).unwrap());
    assert_eq!(sha(&db), original, "a sonda não muda o .db");
    let nomes: Vec<String> = retrato(&pasta).into_iter().map(|(n, _)| n).collect();
    assert_eq!(nomes, ["rustinho.db", "rustinho.db-shm", "rustinho.db-wal"], "o que a sonda deixa na pasta");
    assert_eq!(std::fs::metadata(pasta.join("rustinho.db-wal")).unwrap().len(), 0, "o -wal criado é vazio");
    let (guardada, _) = guardar_loja_de_antes_da_beta(&db).expect("a loja antiga é guardada");
    assert_eq!(sha(&guardada.join("rustinho.db")), original, "o .db guardado é o de antes");
    for n in &nomes {
        assert!(!pasta.join(n).exists(), "{n} ficou na pasta de dados");
    }
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn t009b_recusa_sem_mudar_nada_o_que_nao_e_loja_de_antes_da_beta() {
    // Uma loja da Beta (vazia), uma loja de antes da Beta sem usuário (migra, não é recusada ao abrir), um arquivo que
    // não é banco e a falta do arquivo.
    for caso in ["beta", "antiga sem usuário", "não é banco", "sem arquivo"] {
        let pasta = pasta_nova("recusa");
        let db = pasta.join("rustinho.db");
        match caso {
            "beta" => drop(crate::banco::Banco::abrir(&db).unwrap()),
            "antiga sem usuário" => {
                std::fs::copy(amostra("v0918_estrutura27.db"), &db).unwrap();
                // As funções do Rustinho que os gatilhos da `usuario` usam.
                let c = rusqlite::Connection::open(&db).unwrap();
                crate::banco::registrar_funcoes(&c).unwrap();
                c.execute_batch("DELETE FROM usuario;").unwrap();
                drop(c);
            }
            "não é banco" => std::fs::write(&db, b"isto nao e um banco").unwrap(),
            _ => {}
        }
        como_a_abertura_ja_leu(&db);
        let antes = retrato(&pasta);
        assert!(guardar_loja_de_antes_da_beta(&db).is_err(), "{caso}: devia recusar");
        assert_eq!(retrato(&pasta), antes, "{caso}: a pasta mudou");
        assert!(!pasta.join(PASTA_DAS_GUARDADAS).exists(), "{caso}: criou a pasta das guardadas");
        let _ = std::fs::remove_dir_all(&pasta);
    }
}

#[test]
fn t009b_com_outro_rustinho_aberto_recusa_sem_mudar_nada() {
    let pasta = pasta_nova("trava");
    let db = loja_antiga_com_acompanhantes(&pasta);
    let outro = crate::api::travar(&db).expect("o outro Rustinho pega a trava");
    como_a_abertura_ja_leu(&db);
    let antes = retrato(&pasta);
    let e = guardar_loja_de_antes_da_beta(&db).expect_err("com outro Rustinho aberto, devia recusar");
    assert!(e.para_a_tela().contains("já está aberto"), "{e}");
    assert_eq!(retrato(&pasta), antes, "a pasta mudou");
    dados_iguais_a_amostra(&pasta);
    assert!(!pasta.join(PASTA_DAS_GUARDADAS).exists());
    drop(outro);
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn t009b_a_subpasta_nunca_sobrescreve() {
    let raiz = pasta_nova("sufixo");
    std::fs::create_dir_all(raiz.join("2026-12-05-173005")).unwrap();
    std::fs::write(raiz.join("2026-12-05-173005/rustinho.db"), b"a de antes").unwrap();
    let p = crate::loja_antiga::criar_subpasta_com(&raiz, "2026-12-05-173005").unwrap();
    assert_eq!(p, raiz.join("2026-12-05-173005-2"));
    assert_eq!(std::fs::read(raiz.join("2026-12-05-173005/rustinho.db")).unwrap(), b"a de antes");
    let _ = std::fs::remove_dir_all(&raiz);
}

#[test]
fn t009b_o_predicado_e_o_da_abertura() {
    // `e_de_antes_da_beta` diz sim exatamente quando a abertura recusa com o `CAMPO_ANTES_DA_BETA`.
    for (nome, esperado) in
        [("v0918_estrutura27.db", true), ("dev1_estrutura28.db", true), ("dev1_wal_pendente.db", true)]
    {
        let pasta = pasta_nova("predicado");
        let db = pasta.join("rustinho.db");
        std::fs::copy(amostra(nome), &db).unwrap();
        assert_eq!(crate::banco::e_de_antes_da_beta(&db).unwrap(), esperado, "{nome}");
        let e = crate::banco::Banco::abrir(&db).err().expect("a abertura recusa");
        assert_eq!(e.nome_do_campo(), Some(crate::banco::CAMPO_ANTES_DA_BETA), "{nome}");
        let _ = std::fs::remove_dir_all(&pasta);
    }
    let pasta = pasta_nova("predicado-beta");
    let db = pasta.join("rustinho.db");
    drop(crate::banco::Banco::abrir(&db).unwrap());
    assert!(!crate::banco::e_de_antes_da_beta(&db).unwrap(), "uma loja da Beta não é de antes");
    assert!(!crate::banco::e_de_antes_da_beta(&pasta.join("nao-existe.db")).unwrap());
    let _ = std::fs::remove_dir_all(&pasta);
}

/// T009b P2, pelo caminho da tela: a loja criada pelo `configurar_inicio` (a API, como a boas-vindas) entrega o
/// código de recuperação uma vez só, pelo `codigo_de_recuperacao_ver` (T024c, RCOP); a cópia feita depois abre num
/// computador vazio com esse código, como a pessoa o vê (`formatar_codigo`) e em minúsculas.
#[test]
fn t009b_p2_o_codigo_da_criacao_abre_a_copia() {
    // A cópia e a restauração usam a vez única do backup: sem ela, na lib em paralelo, este teste e o
    // `estab_queda_antes_da_troca_nao_finge_restauracao` se esbarravam ("Tem um backup em andamento"; `t009b_lib`).
    let _vez = crate::backup::testes::um_por_vez();
    let pasta = pasta_nova("p2-codigo");
    let db = pasta.join("loja").join("rustinho.db");
    std::fs::create_dir_all(db.parent().unwrap()).unwrap();
    let codigo = {
        let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
        let d = serde_json::json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "senha-da-ana-1",
                                    "senha2": "senha-da-ana-1" })
        .to_string();
        let r: serde_json::Value =
            serde_json::from_str(&crate::apoio_chave::chamar(crate::api::NAO_REPETIR, "configurar_inicio", &d, |x| {
                s.chamar("configurar_inicio", x)
            }))
            .unwrap();
        assert_eq!(r["ok"], true, "{r}");
        // T024c (RCOP): o código só sai pelo `codigo_de_recuperacao_ver`, uma vez.
        let v: serde_json::Value = serde_json::from_str(&s.chamar("codigo_de_recuperacao_ver", "")).unwrap();
        v["dados"]["codigo"].as_str().expect("o código").to_string()
    };
    let copia = crate::backup::fazer(&db, false).expect("a cópia").arquivo;
    let mostrado = crate::troca::protocolo4::loja::formatar_codigo(&codigo);
    // T024c (AK-16 c): o código anotado em grupos de 5, como as devs publicadas o mostravam, continua abrindo a cópia
    // depois da troca para grupos de 4.
    let cru = crate::troca::protocolo4::loja::normalizar_codigo(&codigo);
    let grupos_de_5 =
        cru.as_bytes().chunks(5).map(|g| String::from_utf8_lossy(g).into_owned()).collect::<Vec<_>>().join("-");
    for (nome, texto) in [
        ("cru", codigo.clone()),
        ("mostrado", mostrado.clone()),
        ("minusculas", mostrado.to_lowercase()),
        ("grupos_de_5", grupos_de_5),
    ] {
        let vazio = pasta.join(nome).join("rustinho.db");
        std::fs::create_dir_all(vazio.parent().unwrap()).unwrap();
        let mut b = crate::banco::Banco::abrir(&vazio).unwrap();
        // T024c (AK-7): a mensagem diz só a forma do código, nunca o valor.
        crate::backup::restaurar(&mut b.conn, Some(&vazio), &copia, false, &texto)
            .unwrap_or_else(|e| panic!("{nome} ({} caracteres): {}", texto.chars().count(), e.para_a_tela()));
    }
    let _ = std::fs::remove_dir_all(&pasta);
}

// ---------------------------------------------------------------------------
// Parecer 95, M-2: o desfazer e a conferência depois de mover, com falhas injetadas no `mover`.
// ---------------------------------------------------------------------------

/// Uma loja antiga pronta para guardar, como a tela a vê, e a foto da pasta.
fn loja_para_injetar(nome: &str) -> (PathBuf, PathBuf, Vec<(String, String)>) {
    let pasta = pasta_nova(nome);
    let db = loja_antiga_com_acompanhantes(&pasta);
    como_a_abertura_ja_leu(&db);
    let antes = retrato(&pasta);
    (pasta, db, antes)
}

/// O movimento vai para a pasta das guardadas (ida) ou volta dela?
fn e_ida(pasta: &Path, para: &Path) -> bool {
    para.starts_with(pasta.join(PASTA_DAS_GUARDADAS))
}

fn nome_de(p: &Path) -> String {
    p.file_name().unwrap().to_string_lossy().into_owned()
}

/// A foto sem a `.trava` (vazia, criada pela trava da C-12 e deixada, como na guarda que dá certo).
fn sem_trava(v: Vec<(String, String)>) -> Vec<(String, String)> {
    v.into_iter().filter(|(n, _)| n != "rustinho.db.trava").collect()
}

#[test]
fn t009b_m2_a_falha_no_terceiro_movimento_desfaz_tudo_na_ordem_inversa() {
    let (pasta, db, antes) = loja_para_injetar("falha3");
    let mut idas: Vec<String> = Vec::new();
    let mut voltas: Vec<String> = Vec::new();
    let r = crate::loja_antiga::guardar_com(&db, &mut |de, para| {
        if e_ida(&pasta, para) {
            if idas.len() == 2 {
                return Err(std::io::Error::other("falha injetada no 3º movimento"));
            }
            idas.push(nome_de(de));
        } else {
            voltas.push(nome_de(de));
        }
        std::fs::rename(de, para)
    });
    let e = r.expect_err("a falha no meio tem de recusar");
    assert!(e.para_a_tela().contains("nada foi mudado"), "{}", e.para_a_tela());
    assert_eq!(idas.len(), 2);
    let invertidas: Vec<String> = idas.iter().rev().cloned().collect();
    assert_eq!(voltas, invertidas, "o desfazer não foi na ordem inversa");
    assert_eq!(sem_trava(retrato(&pasta)), sem_trava(antes), "a pasta de dados não voltou ao que era");
    dados_iguais_a_amostra(&pasta);
    let sobrou: Vec<_> = std::fs::read_dir(pasta.join(PASTA_DAS_GUARDADAS)).unwrap().flatten().collect();
    assert!(sobrou.is_empty(), "sobrou subpasta: {sobrou:?}");
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn t009b_m2_o_arquivo_que_muda_ao_mover_e_recusado_e_tudo_volta() {
    let (pasta, db, antes) = loja_para_injetar("muda");
    let r = crate::loja_antiga::guardar_com(&db, &mut |de, para| {
        std::fs::rename(de, para)?;
        // Um outro programa escreve no arquivo logo depois de ele chegar à subpasta.
        if e_ida(&pasta, para) && nome_de(para) == "rustinho.db.codigos" {
            use std::io::Write;
            std::fs::OpenOptions::new().append(true).open(para)?.write_all(b"!")?;
        }
        Ok(())
    });
    let e = r.expect_err("o arquivo que mudou ao mover tem de recusar a guarda");
    assert!(e.para_a_tela().contains("nada foi mudado"), "{}", e.para_a_tela());
    // Tudo voltou à pasta de dados (o que o outro programa escreveu fica, como ele escreveu).
    let depois = sem_trava(retrato(&pasta));
    let antes = sem_trava(antes);
    let nomes = |v: &[(String, String)]| v.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    assert_eq!(nomes(&depois), nomes(&antes), "nem tudo voltou");
    for ((n, s), (_, s0)) in depois.iter().zip(&antes) {
        if n != "rustinho.db.codigos" {
            assert_eq!(s, s0, "{n} mudou");
        }
    }
    dados_iguais_a_amostra(&pasta);
    let sobrou: Vec<_> = std::fs::read_dir(pasta.join(PASTA_DAS_GUARDADAS)).unwrap().flatten().collect();
    assert!(sobrou.is_empty(), "sobrou subpasta: {sobrou:?}");
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn t009b_m2_o_desfazer_que_falha_nao_diz_nada_foi_mudado() {
    let (pasta, db, _) = loja_para_injetar("desfazer");
    let mut idas = 0;
    let r = crate::loja_antiga::guardar_com(&db, &mut |de, para| {
        if e_ida(&pasta, para) {
            idas += 1;
            if idas == 3 {
                return Err(std::io::Error::other("falha injetada no 3º movimento"));
            }
            std::fs::rename(de, para)
        } else {
            Err(std::io::Error::other("falha injetada no desfazer"))
        }
    });
    let e = r.expect_err("devia recusar");
    assert_eq!(e.para_a_tela(), crate::loja_antiga::TEXTO_GUARDA_INCOMPLETA);
    assert!(!e.para_a_tela().contains("nada foi mudado"));
    let _ = std::fs::remove_dir_all(&pasta);
}
