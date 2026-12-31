//! 024 T002: o que a lembrança da tela deixa no banco. Os comandos, como as telas os usam, estão em
//! `nucleo/tests/lembranca_024_t002.rs`.

use serde_json::json;

use super::*;
use crate::banco::Banco;
use crate::sync;

fn pedido(tela: &str, estado: Value) -> Pedido {
    Pedido { tela: tela.into(), estado, ..Default::default() }
}

#[test]
fn r8_sair_so_esquece_buscas_da_pessoa_neste_computador() {
    let b = Banco::em_memoria().unwrap();
    let visita =
        |dispositivo, usuario| Atendente { conn: &b.conn, dispositivo, usuario: Some(usuario), modo_seguro: false };
    let a = visita("balcao", "ana");
    let outra = visita("balcao", "bia");
    let longe = visita("oficina", "ana");
    let ordens = pedido("busca/TelaOrdens", json!({"textos":{"ordens/abertas":"filtro"}}));
    let etiquetas = pedido("busca/TelaEtiquetas", json!({"textos":{"lista/pecas":"vela"}}));
    let folha = pedido("TelaEtiquetas", json!({"inicio":4,"versao":"a"}));
    let percurso = pedido("TelaDuplicatas", json!({"passo":"peca"}));
    for pessoa in [&a, &outra, &longe] {
        for tela in [&ordens, &etiquetas, &folha, &percurso] {
            assert_eq!(pessoa.guardar(tela).unwrap()["guardado"], true);
        }
    }
    let fechar = |de| serde_json::from_value::<Pedido>(json!({"de":de,"limparBuscas":true})).unwrap();
    assert!(a.guardar(&fechar("bia")).is_err());
    let segura = Atendente { modo_seguro: true, ..visita("balcao", "ana") };
    assert_ne!(segura.guardar(&fechar("ana")).unwrap()["apagado"], true);
    for tela in [&ordens, &etiquetas] {
        assert_eq!(a.ler(tela).unwrap()["estado"], tela.estado);
    }
    assert_eq!(a.guardar(&fechar("ana")).unwrap()["apagado"], true);
    for tela in [&ordens, &etiquetas] {
        assert_eq!(a.ler(tela).unwrap()["estado"], Value::Null);
        for pessoa in [&outra, &longe] {
            assert_eq!(pessoa.ler(tela).unwrap()["estado"], tela.estado);
        }
    }
    for tela in [&folha, &percurso] {
        assert_eq!(a.ler(tela).unwrap()["estado"], tela.estado);
    }
    assert_eq!(a.guardar(&fechar("ana")).unwrap()["apagado"], true);
}

#[test]
fn r8_se_falhar_ao_fechar_nenhuma_busca_se_perde() {
    let b = Banco::em_memoria().unwrap();
    let a = Atendente { conn: &b.conn, dispositivo: "balcao", usuario: Some("ana"), modo_seguro: false };
    let telas = ["busca/TelaEtiquetas", "busca/TelaOrdens"];
    for tela in telas {
        a.guardar(&pedido(tela, json!({"texto":tela}))).unwrap();
    }
    let fechar: Pedido = serde_json::from_value(json!({"de":"ana","limparBuscas":true})).unwrap();
    b.conn
        .execute_batch(
            "CREATE TEMP TRIGGER recusar_segunda BEFORE DELETE ON lembranca_tela
             WHEN OLD.tela = 'busca/TelaOrdens' BEGIN SELECT RAISE(ABORT, 'prova'); END;",
        )
        .unwrap();
    assert!(a.guardar(&fechar).is_err());
    for tela in telas {
        assert_eq!(ler(&b.conn, "balcao", Some("ana"), tela, false).unwrap(), json!({"texto":tela}));
    }
    b.conn.execute_batch("DROP TRIGGER recusar_segunda").unwrap();
    assert_eq!(a.guardar(&fechar).unwrap()["apagado"], true);
}

#[test]
fn t002_so_confirma_a_exclusao_de_quem_pediu() {
    let b = Banco::em_memoria().unwrap();
    let mut a = Atendente { conn: &b.conn, dispositivo: "balcao", usuario: Some("ana"), modo_seguro: false };
    let folha = pedido("TelaEtiquetas", json!({ "inicio": 4 }));
    let limpar = Pedido { de: Some("ana".into()), ..pedido("TelaEtiquetas", Value::Null) };
    assert_eq!(a.guardar(&folha).unwrap()["guardado"], true);
    a.modo_seguro = true;
    assert_eq!(a.guardar(&limpar).unwrap(), json!({ "guardado": false }));
    a.modo_seguro = false;
    a.usuario = Some("bia");
    assert_eq!(a.guardar(&limpar).unwrap(), json!({ "guardado": false }));
    a.usuario = Some("ana");
    assert_eq!(a.ler(&folha).unwrap()["estado"]["inicio"], 4);
    assert_eq!(a.guardar(&limpar).unwrap(), json!({ "guardado": false, "apagado": true }));
    assert_eq!(a.ler(&folha).unwrap()["estado"], Value::Null);
}

#[test]
fn t002_impressao_so_retira_a_versao_que_leu() {
    let b = Banco::em_memoria().unwrap();
    let mut a = Atendente { conn: &b.conn, dispositivo: "balcao", usuario: Some("ana"), modo_seguro: false };
    let folha = |v| pedido("TelaEtiquetas", json!({ "inicio": 4, "versao": v }));
    let limpar = |estado: Value| -> Pedido {
        serde_json::from_value(json!({
            "tela": "TelaEtiquetas", "de": "ana", "estado": null, "estadoEsperado": estado
        }))
        .unwrap()
    };
    a.guardar(&folha("a")).unwrap();
    let antiga = limpar(a.ler(&folha("a")).unwrap()["estado"].clone());
    a.guardar(&folha("b")).unwrap();
    let atual = limpar(a.ler(&folha("b")).unwrap()["estado"].clone());
    assert_eq!(a.guardar(&antiga).unwrap()["superada"], true);
    a.modo_seguro = true;
    assert_eq!(a.guardar(&atual).unwrap(), json!({ "guardado": false }));
    a.modo_seguro = false;
    a.usuario = Some("bia");
    assert_eq!(a.guardar(&atual).unwrap(), json!({ "guardado": false }));
    a.usuario = Some("ana");
    assert_eq!(a.ler(&atual).unwrap()["estado"], folha("b").estado);
    assert_eq!(a.guardar(&atual).unwrap()["apagado"], true);
    assert_eq!(a.ler(&atual).unwrap()["estado"], Value::Null);
}

#[test]
fn t002_nao_viaja_e_e_de_cada_computador() {
    let b = Banco::em_memoria().unwrap();
    let ultima = || sync::alteracoes_desde(&b.conn, 0, 10_000).unwrap().0.len();
    let antes = ultima();
    assert!(guardar(&b.conn, "balcao", Some("ana"), &pedido("TelaPecas", json!({ "busca": "vela" })), &mut Vec::new())
        .unwrap());
    assert!(guardar(
        &b.conn,
        "oficina",
        Some("ana"),
        &pedido("TelaPecas", json!({ "busca": "disco" })),
        &mut Vec::new()
    )
    .unwrap());
    assert_eq!(ultima(), antes, "nada para mandar aos outros computadores");
    assert!(crate::dados::esquema::TABELAS
        .iter()
        .any(|t| t.nome == "lembranca_tela" && t.classe == crate::dados::esquema::Classe::Local));
    // A cópia de um computador restaurada em outro não traz a busca de lá.
    assert_eq!(ler(&b.conn, "balcao", Some("ana"), "TelaPecas", false).unwrap(), json!({ "busca": "vela" }));
    assert_eq!(ler(&b.conn, "oficina", Some("ana"), "TelaPecas", false).unwrap(), json!({ "busca": "disco" }));
    assert_eq!(ler(&b.conn, "deposito", Some("ana"), "TelaPecas", false).unwrap(), Value::Null);
}

#[test]
fn t002_o_igual_nao_regrava_e_a_linha_ruim_abre_limpa() {
    let b = Banco::em_memoria().unwrap();
    let p = pedido("TelaPecas", json!({ "busca": "vela" }));
    assert!(guardar(&b.conn, "balcao", Some("ana"), &p, &mut Vec::new()).unwrap());
    let mudancas = b.conn.total_changes();
    assert!(guardar(&b.conn, "balcao", Some("ana"), &p, &mut Vec::new()).unwrap(), "já está guardada");
    assert_eq!(b.conn.total_changes(), mudancas, "e o disco não foi tocado");
    // Pela metade, ou inteira mas sem ser o retrato de uma tela.
    for ruim in ["{\"busca\":", "[1]", "\"vela\""] {
        b.conn.execute("UPDATE lembranca_tela SET estado_json = ?1", [ruim]).unwrap();
        assert_eq!(ler(&b.conn, "balcao", Some("ana"), "TelaPecas", false).unwrap(), Value::Null, "{ruim}");
    }
}

/// No modo seguro a tela continua lendo o que havia, não grava nada e não recebe erro; num banco sem a tabela, idem.
#[test]
fn t002_no_modo_seguro_nao_grava_nem_da_erro() {
    let pasta = std::env::temp_dir().join(format!("rustinho-024-t002-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    std::fs::create_dir_all(&pasta).unwrap();
    let db = pasta.join("rustinho.db");
    let chamar = |s: &mut crate::Servico, comando: &str, dados: Value| -> Value {
        serde_json::from_str(&s.chamar(comando, &dados.to_string())).unwrap()
    };
    let vela = json!({ "tela": "TelaEntrar", "acesso": true, "estado": { "pessoa": "ana" } });
    let disco = json!({ "tela": "TelaEntrar", "acesso": true, "estado": { "pessoa": "bia" } });
    for sem_tabela in [false, true] {
        let _ = std::fs::remove_file(&db);
        let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
        assert_eq!(chamar(&mut s, "lembranca_guardar", vela.clone())["dados"]["guardado"], true);
        drop(s);
        if sem_tabela {
            // O banco da versão de antes (a 0045 traz a lembrança), que com defeito abre sem ser atualizado.
            std::fs::remove_file(&db).unwrap();
            let mut antigo = rusqlite::Connection::open(&db).unwrap();
            crate::dados::estrutura::registrar_funcoes(&antigo).unwrap();
            crate::dados::estrutura::migrar_ate(&mut antigo, 44).unwrap();
        }
        crate::testes_modo_seguro::estragar_lista_livre(&db);
        let antes = crate::testes_modo_seguro::sha(&db);
        let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
        assert!(s.banco_para_teste().em_modo_seguro(), "o banco devia abrir em modo seguro");
        let r = chamar(&mut s, "lembranca_guardar", disco.clone());
        assert_eq!((&r["ok"], &r["dados"]["guardado"]), (&json!(true), &json!(false)), "sem erro e sem gravar: {r}");
        let r = chamar(&mut s, "lembranca_ler", json!({ "tela": "TelaEntrar", "acesso": true }));
        assert_eq!(r["ok"], true, "{r}");
        let esperado = if sem_tabela { Value::Null } else { json!({ "pessoa": "ana" }) };
        assert_eq!(r["dados"]["estado"], esperado, "{r}");
        drop(s);
        assert_eq!(crate::testes_modo_seguro::sha(&db), antes, "o arquivo do banco ficou como estava");
    }
    let _ = std::fs::remove_dir_all(&pasta);
}
