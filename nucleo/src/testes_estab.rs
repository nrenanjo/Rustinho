//! Frente estab (0.9.18): estabilidade de backup e restauração.
//!
//! - Restaurar do Drive: baixar e conferir o backup (que pode levar até meia
//!   hora) não param a troca de dados; ela para só em volta da troca do banco.
//! - Queda (falta de luz) antes da troca do banco, depois da troca e depois de
//!   terminar: ao abrir de novo, o banco fica certo e nada é feito duas vezes.
//! - M-04 (auditoria 0.9.14): o registro "restaurou um backup" vai na mesma
//!   transação que termina a restauração (também quando ela termina ao abrir).
//! - Erro depois de trocar o banco (antes de pôr de volta o que é deste
//!   computador): a troca de dados não roda com o banco pela metade e o
//!   serviço pede para fechar e abrir (a restauração termina ao abrir).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde_json::{json, Value};

use crate::backup::{self, queda_de_teste};

fn pasta_nova(nome: &str) -> PathBuf {
    let p =
        std::env::temp_dir().join(format!("rustinho-estab-{nome}-{}-{}", std::process::id(), crate::tempo::novo_id()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn chamar(s: &mut crate::Servico, cmd: &str, d: Value) -> Value {
    serde_json::from_str(&crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| {
        s.chamar(cmd, x)
    }))
    .unwrap()
}

fn ok(s: &mut crate::Servico, cmd: &str, d: Value) -> Value {
    let r = chamar(s, cmd, d);
    assert_eq!(r["ok"], true, "{cmd}: {r}");
    r["dados"].clone()
}

fn peca(s: &mut crate::Servico, nome: &str) {
    let mut f = ok(s, "produto_novo", json!({}));
    f["nome"] = json!(nome);
    f["custo"] = json!("10");
    f["estoqueInicial"] = json!("3");
    ok(s, "produto_salvar", f);
}

/// Uma loja num arquivo e um backup dela.
struct Loja {
    pasta: PathBuf,
    db: PathBuf,
    ana: String,
    backup: String,
}

/// Gerente Ana (1234), "Caixa 1", a peça "Antes do backup", a troca de dados
/// ligada e um outro caixa conhecido (contador 7); o backup; e, depois dele,
/// a peça "Depois do backup" e o nome deste caixa trocado para "Caixa Nova"
/// (é deste computador: tem de ficar depois de restaurar).
fn loja(nome: &str) -> Loja {
    let pasta = pasta_nova(nome);
    let db = pasta.join("rustinho.db");
    let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
    );
    peca(&mut s, "Antes do backup");
    ok(&mut s, "sync_salvar", json!({ "ligado": true, "enderecos": "" }));
    s.banco_para_teste()
        .conn
        .execute(
            "INSERT INTO sync_par (dispositivo, nome, endereco, cursor) VALUES ('outro', 'Caixa 2', '10.0.0.2:47810', 7)",
            [],
        )
        .unwrap();
    let ana: String = s.banco_para_teste().conn.query_row("SELECT id FROM usuario", [], |l| l.get(0)).unwrap();
    drop(s);
    let feito = backup::fazer(&db, false).expect("backup");
    let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
    ok(&mut s, "entrar", json!({ "id": ana, "senha": "12345678" }));
    peca(&mut s, "Depois do backup");
    crate::config::gravar(&s.banco_para_teste().conn, "caixa_nome", "Caixa Nova").unwrap();
    drop(s);
    Loja { pasta, db, ana, backup: feito.arquivo }
}

fn ler(db: &Path, chave: &str) -> Option<String> {
    let c = Connection::open(db).unwrap();
    c.query_row("SELECT valor FROM config WHERE chave = ?1", [chave], |l| l.get(0)).ok()
}

fn numero(db: &Path, sql: &str) -> i64 {
    Connection::open(db).unwrap().query_row(sql, [], |l| l.get(0)).unwrap()
}

fn tem_peca(db: &Path, nome: &str) -> bool {
    numero(db, &format!("SELECT COUNT(*) FROM produto WHERE nome = '{nome}'")) > 0
}

/// O banco inteiro e sem referência quebrada.
fn conferir_banco(db: &Path) {
    let c = Connection::open(db).unwrap();
    let ok: String = c.query_row("PRAGMA integrity_check", [], |x| x.get(0)).unwrap();
    assert_eq!(ok, "ok");
    let chaves: i64 = c.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |x| x.get(0)).unwrap();
    assert_eq!(chaves, 0, "referência quebrada");
}

/// E7-9 (ES-3 (a)): o texto do aviso do Início sobre a restauração interrompida, se houver.
fn aviso_da_restauracao(db: &Path) -> Option<String> {
    let b = crate::banco::Banco::abrir(db).unwrap();
    crate::avisos::do_dia(&b.conn).unwrap().into_iter().find(|a| a.id == "restauracao_interrompida").map(|a| a.texto)
}

fn restauracoes_na_auditoria(db: &Path) -> i64 {
    numero(db, "SELECT COUNT(*) FROM auditoria WHERE acao = 'backup.restaurar'")
}

fn cursor_do_outro(db: &Path) -> i64 {
    numero(db, "SELECT cursor FROM sync_par WHERE dispositivo = 'outro'")
}

#[test]
fn ser06_copia_de_outra_loja_nao_e_valida_para_conferir_nem_restaurar() {
    let _vez = backup::testes::um_por_vez();
    let a = loja("ser06-a");
    let b = loja("ser06-b");
    let mut s = crate::Servico::abrir_para_teste(&a.db, false).unwrap();
    ok(&mut s, "entrar", json!({"id":a.ana,"senha":"12345678"}));
    for cmd in ["backup_restaurar", "backup_conferir"] {
        for senha in ["errada", "12345678"] {
            let r = chamar(&mut s, cmd, json!({"arquivo":b.backup,"nuvem":false,"senha":senha}));
            assert_eq!(r["ok"], false);
            assert_eq!(r["erro"], backup::TEXTO_COPIA_DE_OUTRA_LOJA);
            assert_eq!(crate::usuarios::falhas(&s.banco_para_teste().conn, "backup").unwrap(), None);
        }
    }
    assert_eq!(restauracoes_na_auditoria(&a.db), 0);
    ok(&mut s, "backup_conferir", json!({"arquivo":a.backup,"senha":"12345678"}));
}

#[test]
fn ser02_registro_ilegivel_nao_da_acesso_nem_troca_o_banco_na_conferencia() {
    use crate::troca::protocolo4::guardado;
    let _vez = backup::testes::um_por_vez();
    let l = loja("ser02-registro");
    let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
    let entrada = json!({"id":l.ana,"senha":"12345678"});
    ok(&mut s, "entrar", entrada.clone());
    let pedido = json!({"arquivo":l.backup,"nuvem":false,"senha":"12345678"});
    let antes = ok(&mut s, "backup_conferir", pedido.clone());
    assert!(antes.get("avisoLoja").is_none());
    let c = &s.banco_para_teste().conn;
    crate::dados::excecao::com_excecao(c, || Ok(c.execute("UPDATE loja_raiz SET json = 'x'", [])?)).unwrap();
    let conferida = ok(&mut s, "backup_conferir", pedido.clone());
    assert!(conferida["avisoLoja"].as_str().is_some_and(|m| m.contains("não foi possível confirmar se é desta loja")));
    assert_eq!(conferida["loja"], antes["loja"]);
    assert!(guardado::raiz(&s.banco_para_teste().conn).is_err());
    drop(s);
    let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
    let r = chamar(&mut s, "entrar", entrada);
    assert_eq!(r["ok"], false);
    assert_eq!(r["campo"], guardado::CAMPO_REGISTRO_DA_LOJA_ILEGIVEL, "{r}");
    for cmd in ["backup_conferir", "backup_restaurar", "inicio_restaurar"] {
        let r = chamar(&mut s, cmd, pedido.clone());
        assert_eq!(r["ok"], false, "{cmd}");
    }
    assert_eq!(restauracoes_na_auditoria(&l.db), 0);
    assert!(tem_peca(&l.db, "Depois do backup"));
}

#[test]
fn ser02_restaurar_e_conferir_compartilham_a_espera_entre_aberturas() {
    let _vez = backup::testes::um_por_vez();
    let l = loja("ser02");
    let entrar = || {
        let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
        ok(&mut s, "entrar", json!({"id": l.ana, "senha": "12345678"}));
        s
    };
    let pedido = |senha: &str| json!({"arquivo": l.backup, "nuvem": false, "senha": senha});
    let mut s = entrar();
    let vazio = chamar(&mut s, "backup_restaurar", pedido(""));
    assert_eq!(vazio["campo"], "senha");
    let outro_erro = chamar(&mut s, "backup_conferir", json!({"arquivo": l.pasta.join("ausente"),"senha":"teste"}));
    assert_eq!(outro_erro["ok"], false);
    for cmd in ["backup_conferir", "backup_restaurar", "backup_restaurar", "backup_conferir", "backup_restaurar"] {
        let r = chamar(&mut s, cmd, pedido("incorreta-ser02"));
        assert_eq!(r["campo"], "senha", "{cmd}: {r}");
        assert!(!r.to_string().contains("Muitas senhas erradas"), "{r}");
    }
    drop(s);
    let mut s = entrar();
    for cmd in ["backup_conferir", "backup_restaurar"] {
        let r = chamar(&mut s, cmd, pedido("12345678"));
        assert!(r.to_string().contains("Muitas senhas erradas"), "{cmd}: {r}");
    }
    assert!(tem_peca(&l.db, "Depois do backup"));
    assert_eq!(restauracoes_na_auditoria(&l.db), 0);
    assert_eq!(numero(&l.db, "SELECT count(*) FROM auditoria WHERE acao='gerente.senha_errada'"), 5);
    let c = &s.banco_para_teste().conn;
    assert_eq!(crate::usuarios::falhas(c, "gerente").unwrap(), None);
    c.execute("UPDATE entrada_falha SET ultima=ultima-31 WHERE usuario_id='backup'", []).unwrap();
    ok(&mut s, "backup_conferir", pedido("12345678"));
    assert_eq!(crate::usuarios::falhas(&s.banco_para_teste().conn, "backup").unwrap(), None);
    let r = chamar(&mut s, "backup_restaurar", pedido("incorreta-ser02"));
    assert_eq!(r["campo"], "senha");
    ok(&mut s, "backup_restaurar", pedido("12345678"));
    assert_eq!(restauracoes_na_auditoria(&l.db), 1);
}

#[test]
fn mor05_conferir_copia_so_com_autorizacao_nao_libera_restauracao() {
    let l = loja("mor05-conferir");
    let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
    let c = &s.banco_para_teste().conn;
    let bia = crate::usuarios::criar(c, "disp", "Bia", "caixa-teste", true).unwrap().id;
    ok(&mut s, "entrar", json!({"id":bia,"senha":"caixa-teste"}));
    let conferir = json!({"arquivo":l.backup,"senha":"12345678"});
    let restaurar = json!({"arquivo":l.pasta.join("inexistente.rustinho"),"nuvem":false});
    let negada = |s: &mut crate::Servico, cmd: &str, d: &Value| {
        let r = chamar(s, cmd, d.clone());
        assert_eq!(r["ok"], false, "{cmd}: {r}");
        assert_eq!(r["campo"], "gerente", "{cmd}: {r}");
    };
    negada(&mut s, "backup_conferir", &conferir);
    negada(&mut s, "backup_restaurar", &restaurar);
    ok(&mut s, "gerente_liberar", json!({"acao":"backup","senha":"12345678"}));
    ok(&mut s, "backup_conferir", conferir.clone());
    negada(&mut s, "backup_restaurar", &restaurar);
    ok(&mut s, "gerente_encerrar", json!({"acoes":["backup"]}));
    negada(&mut s, "backup_conferir", &conferir);
    drop(s);
    assert!(tem_peca(&l.db, "Depois do backup"));
    assert_eq!(restauracoes_na_auditoria(&l.db), 0);
    assert!(!marca(&l).exists());
}

fn marca(l: &Loja) -> PathBuf {
    backup::marca_da_restauracao(&l.db)
}

/// Restaura pelo serviço (como a tela), "caindo" na etapa pedida: a
/// restauração sai dali na hora, sem arrumar nada, como numa falta de luz.
/// Depois o serviço some (o programa "morreu") e o banco é aberto de novo.
fn restaurar_caindo(l: &Loja, etapa: &'static str) -> Value {
    let _vez = backup::testes::um_por_vez();
    let r = {
        let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
        ok(&mut s, "entrar", json!({ "id": l.ana, "senha": "12345678" }));
        queda_de_teste::ETAPA.with(|e| e.set(etapa));
        let r = chamar(&mut s, "backup_restaurar", json!({ "arquivo": l.backup, "nuvem": false, "senha": "12345678" }));
        queda_de_teste::ETAPA.with(|e| e.set(""));
        r
    };
    assert_eq!(r["ok"], false, "a queda simulada não aconteceu: {r}");
    assert!(marca(l).exists(), "a marca da restauração fica (a queda foi depois de gravá-la)");
    r
}

/// Parecer 114, M-1 (T023): a gravação da marca falha no meio (disco cheio, por exemplo). A restauração é recusada,
/// e nenhuma marca fica ao lado do banco (nem inteira, nem pela metade, nem a provisória): a troca de dados não para, e
/// a próxima abertura não avisa de uma restauração que nem começou.
#[test]
fn t023_a_marca_que_falha_ao_gravar_nao_fica() {
    let l = loja("t023-marca");
    {
        let _vez = backup::testes::um_por_vez();
        let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
        ok(&mut s, "entrar", json!({ "id": l.ana, "senha": "12345678" }));
        queda_de_teste::ETAPA.with(|e| e.set("gravar_a_marca"));
        let r = chamar(&mut s, "backup_restaurar", json!({ "arquivo": l.backup, "nuvem": false, "senha": "12345678" }));
        queda_de_teste::ETAPA.with(|e| e.set(""));
        assert_eq!(r["ok"], false, "a falha simulada não aconteceu: {r}");
        assert!(!marca(&l).exists(), "nenhuma marca pela metade ao lado do banco");
        assert!(!crate::banco::restauracao_pela_metade(&l.db), "a troca de dados não fica parada");
        let sobras: Vec<String> = std::fs::read_dir(&l.pasta)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".restaurando"))
            .collect();
        assert!(sobras.is_empty(), "sobras da marca: {sobras:?}");
    }
    drop(crate::banco::Banco::abrir(&l.db).unwrap());
    assert_eq!(aviso_da_restauracao(&l.db), None, "nenhum aviso de restauração interrompida");
    assert!(tem_peca(&l.db, "Depois do backup"), "os dados são os de antes");
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// M6 da R1 da 008: segue um dos dois botões da faixa da tela de Backup como a tela faz (a cópia que o resumo dá, pela
/// restauração de sempre, com a senha de um gerente). Devolve o resumo depois.
fn seguir_botao(l: &Loja, botao: &str) -> Value {
    let _vez = backup::testes::um_por_vez();
    let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
    ok(&mut s, "entrar", json!({ "id": l.ana, "senha": "12345678" }));
    let antes = ok(&mut s, "backup_ler", json!({}));
    let c = antes["interrompida"][botao].clone();
    assert!(c.is_object(), "o botão \"{botao}\" aparece: {}", antes["interrompida"]);
    let arquivo = if c["nuvem"] == json!(true) { c["nome"].clone() } else { c["caminho"].clone() };
    ok(&mut s, "backup_restaurar", json!({ "arquivo": arquivo, "nuvem": c["nuvem"], "senha": "12345678" }));
    drop(s);
    let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
    ok(&mut s, "entrar", json!({ "id": l.ana, "senha": "12345678" }));
    ok(&mut s, "backup_ler", json!({}))
}

/// M6 da R1 da 008 (ES-3 (a)): a restauração caiu ANTES de trocar o banco (os dados são os de antes). A faixa oferece
/// os dois caminhos; "Tentar de novo" restaura a mesma cópia, e a faixa e o aviso saem.
#[test]
fn m6_queda_antes_da_troca_tentar_de_novo() {
    let l = loja("m6-tentar");
    restaurar_caindo(&l, "antes_da_troca");
    drop(crate::banco::Banco::abrir(&l.db).unwrap());
    assert!(tem_peca(&l.db, "Depois do backup"), "os dados são os de antes");
    assert_eq!(
        aviso_da_restauracao(&l.db).as_deref(),
        Some("A restauração não terminou. Nada foi perdido: os dados de antes estão guardados.")
    );
    let depois = seguir_botao(&l, "tentar");
    assert!(!tem_peca(&l.db, "Depois do backup") && tem_peca(&l.db, "Antes do backup"), "a cópia foi restaurada");
    assert_eq!(depois["interrompida"], Value::Null, "a faixa saiu");
    assert_eq!(aviso_da_restauracao(&l.db), None, "o aviso saiu");
    conferir_banco(&l.db);
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// M1 da R2 da 008: a restauração caiu ANTES de trocar o banco e o caixa continuou trabalhando (uma peça nova). A
/// faixa NÃO oferece "Voltar aos dados de antes": a cópia do começo desfaria a peça nova (o caso da sonda do revisor).
#[test]
fn m1_r2_queda_antes_da_troca_nao_oferece_voltar() {
    let l = loja("m1-r2-sem-voltar");
    restaurar_caindo(&l, "antes_da_troca");
    drop(crate::banco::Banco::abrir(&l.db).unwrap());
    let _vez = backup::testes::um_por_vez();
    let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
    ok(&mut s, "entrar", json!({ "id": l.ana, "senha": "12345678" }));
    peca(&mut s, "Peça depois da queda");
    let r = ok(&mut s, "backup_ler", json!({}));
    assert!(r["interrompida"]["tentar"].is_object(), "{}", r["interrompida"]);
    assert_eq!(r["interrompida"]["voltar"], Value::Null, "sem troca, não oferece voltar: {}", r["interrompida"]);
    drop(s);
    assert!(tem_peca(&l.db, "Peça depois da queda"));
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// M6 da R1 da 008 (ES-3 (a)): a restauração caiu DEPOIS de trocar o banco e terminou ao abrir (os dados são os da
/// cópia). "Voltar aos dados de antes" restaura a cópia de antes, feita no começo da restauração.
#[test]
fn m6_queda_depois_da_troca_voltar_aos_dados_de_antes() {
    let l = loja("m6-voltar");
    restaurar_caindo(&l, "depois_da_troca");
    drop(crate::banco::Banco::abrir(&l.db).unwrap());
    assert!(!tem_peca(&l.db, "Depois do backup"), "terminou ao abrir: os dados são os da cópia");
    assert_eq!(
        aviso_da_restauracao(&l.db).as_deref(),
        Some(
            "A restauração foi interrompida e terminou ao abrir. Nada foi perdido: os dados de antes estão guardados."
        )
    );
    // M1 da R2: a hora mostrada é a da cópia de antes (o nome dela), e não a da reabertura.
    {
        let _vez = backup::testes::um_por_vez();
        let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
        ok(&mut s, "entrar", json!({ "id": l.ana, "senha": "12345678" }));
        let v = ok(&mut s, "backup_ler", json!({}))["interrompida"]["voltar"].clone();
        let nome =
            std::path::Path::new(v["caminho"].as_str().unwrap()).file_name().unwrap().to_string_lossy().to_string();
        let (dia, hora) = (&nome[9..17], &nome[18..24]);
        let esperado = format!("{}/{}/{} {}:{}", &dia[6..8], &dia[4..6], &dia[..4], &hora[..2], &hora[2..4]);
        assert_eq!(v["quando"], json!(esperado), "{v}");
    }
    let depois = seguir_botao(&l, "voltar");
    assert!(tem_peca(&l.db, "Depois do backup"), "voltaram os dados de antes da restauração");
    assert_eq!(depois["interrompida"], Value::Null, "a faixa saiu");
    assert_eq!(aviso_da_restauracao(&l.db), None, "o aviso saiu");
    conferir_banco(&l.db);
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// E7-7 (PEND-30 (a), decisão do proprietário de 26/11/2026): o Rustinho reinstalado (banco vazio) com as cópias na pasta
/// de backup deste computador: a primeira tela lista as cópias e restaura a escolhida com a senha de um gerente da cópia.
/// Só cópias dessa pasta, só sem usuários.
#[test]
fn e7_7_banco_vazio_oferece_restaurar_a_copia_da_pasta() {
    let l = loja("pend30");
    for sufixo in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{sufixo}", l.db.display()));
    }
    let _vez = backup::testes::um_por_vez();
    let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
    let copias = chamar(&mut s, "inicio_copias", json!({}));
    let lista = copias["dados"].as_array().cloned().unwrap_or_default();
    assert!(lista.iter().any(|c| c["caminho"] == json!(l.backup)), "a cópia da pasta aparece: {copias}");
    // Uma cópia VÁLIDA fora da pasta de backup é recusada (a tela não escolhe arquivo qualquer).
    let fora_dir = l.pasta.join("outra-pasta");
    std::fs::create_dir_all(&fora_dir).unwrap();
    let fora_arq = fora_dir.join(std::path::Path::new(&l.backup).file_name().unwrap());
    std::fs::copy(&l.backup, &fora_arq).unwrap();
    let fora =
        chamar(&mut s, "inicio_restaurar", json!({ "arquivo": fora_arq.display().to_string(), "senha": "12345678" }));
    assert_eq!(fora["ok"], false, "{fora}");
    // A senha errada não restaura.
    let errada = chamar(&mut s, "inicio_restaurar", json!({ "arquivo": l.backup, "senha": "errada00" }));
    assert_eq!(errada["ok"], false, "{errada}");
    ok(&mut s, "inicio_restaurar", json!({ "arquivo": l.backup, "senha": "12345678" }));
    drop(s);
    assert!(tem_peca(&l.db, "Antes do backup"), "a loja voltou da cópia");
    // Com usuários: a lista vem vazia, e restaurar por aqui é recusado.
    let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
    let copias = chamar(&mut s, "inicio_copias", json!({}));
    assert_eq!(copias["dados"], json!([]), "{copias}");
    let de_novo = chamar(&mut s, "inicio_restaurar", json!({ "arquivo": l.backup, "senha": "12345678" }));
    assert_eq!(de_novo["ok"], false, "{de_novo}");
    drop(s);
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// B5 da R1 da 008: a restauração da primeira tela (a) não acontece no meio de entrar numa loja que já existe (como a
/// loja nova), e (b) depois de 5 senhas erradas seguidas espera, mesmo com a senha certa.
#[test]
fn b5_inicio_restaurar_guarda_e_tentativas() {
    let l = loja("b5-pend30");
    for sufixo in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{sufixo}", l.db.display()));
    }
    let _vez = backup::testes::um_por_vez();
    // (a) No meio de entrar numa loja.
    {
        let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
        let c = rusqlite::Connection::open(&l.db).unwrap();
        crate::banco::registrar_funcoes(&c).unwrap();
        crate::config::gravar(&c, "juntar_tentativa", "x").unwrap();
        let r = chamar(&mut s, "inicio_restaurar", json!({ "arquivo": l.backup, "senha": "12345678" }));
        assert_eq!(r["ok"], false, "{r}");
        assert!(r.to_string().contains("começou a entrar numa loja"), "{r}");
        assert!(!tem_peca(&l.db, "Antes do backup"), "nada foi restaurado");
        c.execute("DELETE FROM config WHERE chave = 'juntar_tentativa'", []).unwrap();
    }
    // (b) Cinco senhas erradas: a sexta tentativa espera, mesmo com a senha certa.
    let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
    for _ in 0..5 {
        let r = chamar(&mut s, "inicio_restaurar", json!({ "arquivo": l.backup, "senha": "errada00" }));
        assert_eq!(r["ok"], false, "{r}");
        assert!(!r.to_string().contains("Muitas senhas erradas"), "as cinco primeiras não esperam: {r}");
    }
    let r = chamar(&mut s, "inicio_restaurar", json!({ "arquivo": l.backup, "senha": "12345678" }));
    assert_eq!(r["ok"], false, "{r}");
    assert!(r.to_string().contains("Muitas senhas erradas"), "{r}");
    assert!(!tem_peca(&l.db, "Antes do backup"), "nada foi restaurado");
    drop(s);
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// B5 da R2 da 008: sem o Google Drive na Beta, a recuperação de um computador perdido é o pen drive. A primeira tela
/// procura as cópias numa pasta escolhida e restaura de lá; a cópia de fora da pasta escolhida continua recusada.
#[test]
fn b5_r2_primeira_tela_restaura_do_pen_drive() {
    let l = loja("b5-r2-pen-drive");
    let pen = l.pasta.join("pen-drive");
    std::fs::create_dir_all(&pen).unwrap();
    let no_pen = pen.join(std::path::Path::new(&l.backup).file_name().unwrap());
    std::fs::rename(&l.backup, &no_pen).unwrap();
    for sufixo in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{sufixo}", l.db.display()));
    }
    let _vez = backup::testes::um_por_vez();
    let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
    assert_eq!(ok(&mut s, "inicio_copias", json!({})), json!([]), "a pasta padrão não tem a cópia");
    let no_pen_txt = no_pen.display().to_string();
    let lista = ok(&mut s, "inicio_copias", json!({ "pasta": pen.display().to_string() }));
    assert!(lista.as_array().unwrap().iter().any(|c| c["caminho"] == json!(no_pen_txt)), "{lista}");
    // Controle: a mesma cópia sem dizer a pasta (a pasta padrão) é recusada.
    let fora = chamar(&mut s, "inicio_restaurar", json!({ "arquivo": no_pen_txt, "senha": "12345678" }));
    assert_eq!(fora["ok"], false, "{fora}");
    ok(
        &mut s,
        "inicio_restaurar",
        json!({ "arquivo": no_pen_txt, "senha": "12345678", "pasta": pen.display().to_string() }),
    );
    drop(s);
    assert!(tem_peca(&l.db, "Antes do backup"), "a loja voltou da cópia do pen drive");
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// Sem queda: um registro na auditoria, no banco restaurado, de quem restaurou.
#[test]
fn m04_restaurar_registra_na_auditoria_uma_vez() {
    let l = loja("m04-normal");
    {
        let _vez = backup::testes::um_por_vez();
        let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
        ok(&mut s, "entrar", json!({ "id": l.ana, "senha": "12345678" }));
        ok(&mut s, "backup_restaurar", json!({ "arquivo": l.backup, "nuvem": false, "senha": "12345678" }));
    }
    assert!(!tem_peca(&l.db, "Depois do backup") && tem_peca(&l.db, "Antes do backup"));
    assert_eq!(restauracoes_na_auditoria(&l.db), 1);
    let quem: String = Connection::open(&l.db)
        .unwrap()
        .query_row("SELECT usuario_id FROM auditoria WHERE acao = 'backup.restaurar'", [], |x| x.get(0))
        .unwrap();
    assert_eq!(quem, l.ana);
    assert!(!marca(&l).exists());
    conferir_banco(&l.db);
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// Queda ANTES de trocar o banco (a marca já estava gravada): o banco é o de
/// antes, inteiro. Ao abrir, nada é "terminado": a troca de dados não
/// recomeça do zero, a geração dos códigos das peças não muda (a faixa deste
/// caixa continua valendo) e nada vai para a auditoria como restaurado.
#[test]
fn estab_queda_antes_da_troca_nao_finge_restauracao() {
    let l = loja("antes-da-troca");
    let geracao = ler(&l.db, "sync_geracao");
    let codigos = ler(&l.db, "codigos_geracao");
    restaurar_caindo(&l, "antes_da_troca");
    // Abre de novo (como o programa: termina o que estava pela metade).
    drop(crate::banco::Banco::abrir(&l.db).unwrap());
    assert!(!marca(&l).exists(), "a marca saiu");
    assert!(tem_peca(&l.db, "Depois do backup"), "o banco não foi trocado");
    assert_eq!(ler(&l.db, "caixa_nome").as_deref(), Some("Caixa Nova"));
    assert_eq!(cursor_do_outro(&l.db), 7, "a troca de dados não recomeçou do zero");
    assert_eq!(ler(&l.db, "sync_geracao"), geracao, "a geração da troca de dados não mudou");
    assert_eq!(ler(&l.db, "codigos_geracao"), codigos, "a faixa de códigos deste caixa continua valendo");
    assert_eq!(restauracoes_na_auditoria(&l.db), 0, "não houve restauração");
    // E7-9: o Início conta, com o texto neutro (nada foi trocado aqui).
    assert_eq!(
        aviso_da_restauracao(&l.db).as_deref(),
        Some("A restauração não terminou. Nada foi perdido: os dados de antes estão guardados.")
    );
    conferir_banco(&l.db);
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// Queda DEPOIS de trocar o banco, antes de pôr de volta o que é deste
/// computador: ao abrir, a restauração termina (o nome deste caixa volta, a
/// troca de dados recomeça) e fica UM registro na auditoria (M-04: antes,
/// o registro era gravado depois e se perdia).
#[test]
fn m04_queda_depois_da_troca_termina_e_registra_ao_abrir() {
    let l = loja("depois-da-troca");
    let geracao = ler(&l.db, "sync_geracao");
    restaurar_caindo(&l, "depois_da_troca");
    drop(crate::banco::Banco::abrir(&l.db).unwrap());
    assert!(!marca(&l).exists());
    assert!(!tem_peca(&l.db, "Depois do backup") && tem_peca(&l.db, "Antes do backup"), "o banco é o do backup");
    assert_eq!(ler(&l.db, "caixa_nome").as_deref(), Some("Caixa Nova"), "o nome deste caixa voltou");
    assert_eq!(cursor_do_outro(&l.db), 0, "a troca de dados recomeça");
    assert_ne!(ler(&l.db, "sync_geracao"), geracao);
    assert_eq!(restauracoes_na_auditoria(&l.db), 1, "a restauração ficou registrada (uma vez)");
    assert!(ler(&l.db, "restauracao_troca").is_none(), "a marca de dentro do banco saiu");
    // E7-9: o Início conta que ela terminou nesta abertura.
    assert_eq!(
        aviso_da_restauracao(&l.db).as_deref(),
        Some(
            "A restauração foi interrompida e terminou ao abrir. Nada foi perdido: os dados de antes estão guardados."
        )
    );
    conferir_banco(&l.db);
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// Queda depois de TERMINAR (o que é deste computador já voltou), antes de
/// tirar a marca: ao abrir, nada é refeito (a troca de dados não ganha outra
/// geração) e o registro na auditoria é um só.
#[test]
fn estab_queda_depois_de_terminar_nao_refaz() {
    let l = loja("antes-de-tirar-a-marca");
    restaurar_caindo(&l, "antes_de_tirar_a_marca");
    let geracao_restaurada = ler(&l.db, "sync_geracao");
    drop(crate::banco::Banco::abrir(&l.db).unwrap());
    assert!(!marca(&l).exists());
    assert!(!tem_peca(&l.db, "Depois do backup"));
    assert_eq!(ler(&l.db, "caixa_nome").as_deref(), Some("Caixa Nova"));
    assert_eq!(ler(&l.db, "sync_geracao"), geracao_restaurada, "nada foi refeito ao abrir");
    assert_eq!(restauracoes_na_auditoria(&l.db), 1);
    conferir_banco(&l.db);
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// Erro DEPOIS de trocar o banco (atualizar a estrutura, pôr de volta o que
/// é deste computador): o banco já é o do backup, com o nome, a identidade e
/// os contadores da troca de dados de quando o backup foi feito. Até fechar e
/// abrir (quando a restauração termina), nada é gravado e a troca de dados
/// não roda com esse banco pela metade.
#[test]
fn estab_erro_depois_da_troca_nao_deixa_usar_o_banco_pela_metade() {
    let l = loja("erro-depois-da-troca");
    {
        let _vez = backup::testes::um_por_vez();
        let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
        ok(&mut s, "entrar", json!({ "id": l.ana, "senha": "12345678" }));
        queda_de_teste::ETAPA.with(|e| e.set("falhar_ao_terminar"));
        let r = chamar(&mut s, "backup_restaurar", json!({ "arquivo": l.backup, "nuvem": false, "senha": "12345678" }));
        queda_de_teste::ETAPA.with(|e| e.set(""));
        assert_eq!(r["ok"], false, "{r}");
        assert!(marca(&l).exists(), "a marca fica: a restauração termina ao abrir");
        // A troca de dados não abre o banco pela metade.
        assert!(crate::sync::abrir_conexao(&l.db).is_err(), "a troca de dados não pode usar o banco pela metade");
        // Nada é gravado até fechar e abrir (nem entrando de novo).
        let _ = chamar(&mut s, "entrar", json!({ "id": l.ana, "senha": "12345678" }));
        let r = chamar(&mut s, "caixa_abrir", json!({ "valor": "10" }));
        assert_eq!(r["ok"], false, "gravou no banco pela metade: {r}");
        // O backup ao fechar não copia o banco pela metade.
        let r = chamar(&mut s, "backup_ao_fechar", json!({}));
        assert_eq!(r["dados"]["feito"], false, "{r}");
    }
    drop(crate::banco::Banco::abrir(&l.db).unwrap());
    assert!(!marca(&l).exists());
    assert!(crate::sync::abrir_conexao(&l.db).is_ok());
    assert_eq!(ler(&l.db, "caixa_nome").as_deref(), Some("Caixa Nova"));
    assert_eq!(cursor_do_outro(&l.db), 0);
    assert_eq!(restauracoes_na_auditoria(&l.db), 1);
    assert_eq!(numero(&l.db, "SELECT COUNT(*) FROM caixa_sessao WHERE fechado_em IS NULL"), 0);
    conferir_banco(&l.db);
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// 010 (T024a, T7; ponto o do plano): o erro depois de trocar o banco mostra só a frase da restauração pela metade,
/// sem o "({e})" técnico no fim (o detalhe já vai ao registro). A frase pura é a mesma que a troca de dados e os
/// ajustes usam (`motor.rs`, `ajustes.rs`).
#[test]
fn t024a_restauracao_pela_metade_mostra_so_a_frase() {
    let l = loja("t024a-pela-metade");
    {
        let _vez = backup::testes::um_por_vez();
        let mut s = crate::Servico::abrir_para_teste(&l.db, false).unwrap();
        ok(&mut s, "entrar", json!({ "id": l.ana, "senha": "12345678" }));
        queda_de_teste::ETAPA.with(|e| e.set("falhar_ao_terminar"));
        let r = chamar(&mut s, "backup_restaurar", json!({ "arquivo": l.backup, "nuvem": false, "senha": "12345678" }));
        queda_de_teste::ETAPA.with(|e| e.set(""));
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["erro"], crate::banco::RESTAURACAO_PELA_METADE, "{r}");
    }
    // Ao abrir, a restauração termina (como no teste de cima).
    drop(crate::banco::Banco::abrir(&l.db).unwrap());
    assert!(!marca(&l).exists());
    let _ = std::fs::remove_dir_all(&l.pasta);
}

/// Item 2: restaurar uma cópia do Google Drive. O download (aqui, um rclone
/// que leva 3 s para "baixar") NÃO para a troca de dados com os outros caixas
/// (antes, ela ficava parada durante todo o download, que pode levar até meia
/// hora); na hora de trocar o banco, ela está parada.
#[cfg(unix)]
#[test]
fn estab_baixar_do_drive_nao_para_a_troca_de_dados() {
    use std::os::unix::fs::PermissionsExt;
    let _vez = backup::testes::um_por_vez();
    if !backup::testes::rclone_para_teste() {
        eprintln!("rclone não instalado: teste pulado");
        return;
    }
    let l = loja("drive-pausa");
    let nuvem = l.pasta.join("drive");
    std::fs::create_dir_all(&nuvem).unwrap();
    let nome = Path::new(&l.backup).file_name().unwrap().to_string_lossy().to_string();
    std::fs::copy(&l.backup, nuvem.join(&nome)).unwrap();
    let lento = l.pasta.join("rclone-lento.sh");
    std::fs::write(&lento, "#!/bin/sh\nif [ \"$1\" = copyto ]; then sleep 3; fi\nexec rclone \"$@\"\n").unwrap();
    std::fs::set_permissions(&lento, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _ambiente_1 = backup::testes::ambiente("RUSTINHO_REMOTO", nuvem.display().to_string());
    let _ambiente_2 = backup::testes::ambiente("RUSTINHO_RCLONE", lento.display().to_string());
    let db = l.db.clone();
    let tarefa = std::thread::spawn(move || {
        let mut b = crate::banco::Banco::abrir(&db).unwrap();
        let r = backup::restaurar(&mut b.conn, Some(&db), &nome, true, "12345678");
        (r.map(|_| ()).map_err(|e| e.to_string()), queda_de_teste::PAUSADA_NA_TROCA.with(|p| p.get()))
    });
    let inicio = Instant::now();
    while backup::fazendo() != "Baixando do Google Drive…" {
        assert!(inicio.elapsed() < Duration::from_secs(60), "não começou a baixar");
        std::thread::sleep(Duration::from_millis(20));
    }
    // Durante o download, a troca de dados consegue a vez dela.
    let (avisa, espera) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _t = crate::sync::travar();
        let _ = avisa.send(());
    });
    let livre = espera.recv_timeout(Duration::from_millis(1500)).is_ok();
    let (r, pausada) = tarefa.join().unwrap();
    std::env::remove_var("RUSTINHO_RCLONE");
    std::env::remove_var("RUSTINHO_REMOTO");
    r.unwrap();
    assert!(livre, "a troca de dados ficou parada durante o download do Drive");
    assert_eq!(pausada, Some(true), "na troca do banco, a troca de dados estava parada");
    assert!(!tem_peca(&l.db, "Depois do backup") && tem_peca(&l.db, "Antes do backup"));
    assert_eq!(ler(&l.db, "caixa_nome").as_deref(), Some("Caixa Nova"));
    conferir_banco(&l.db);
    let _ = std::fs::remove_dir_all(&l.pasta);
}
