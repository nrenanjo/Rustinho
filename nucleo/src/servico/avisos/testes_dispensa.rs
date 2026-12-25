//! 024 T004: a dispensa no modo seguro (o banco com defeito) e o que não viaja. O resto está em
//! `nucleo/tests/avisos_024_t004.rs`.

use serde_json::{json, Value};

const SENHA: &str = "balcao-azul-2026";

fn ok(s: &mut crate::Servico, comando: &str, dados: Value) -> Value {
    let r: Value = serde_json::from_str(&s.chamar(comando, &dados.to_string())).unwrap();
    assert_eq!(r["ok"], true, "{comando}: {r}");
    r["dados"].clone()
}

fn entrar(s: &mut crate::Servico) {
    let ana = ok(s, "usuarios_entrada", json!({}))[0]["id"].clone();
    ok(s, "entrar", json!({ "id": ana, "senha": SENHA }));
}

/// No modo seguro dispensar não grava nem dá erro, e o que já estava dispensado continua. O aviso do modo seguro não sai.
/// Num banco sem a tabela (de uma versão de antes, que com defeito abre sem ser atualizado), idem.
#[test]
fn t004_no_modo_seguro_nao_grava_nem_da_erro() {
    let pasta = std::env::temp_dir().join(format!("rustinho-024-t004-seguro-{}", crate::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let db = pasta.join("rustinho.db");
    for sem_tabela in [false, true] {
        let _ = std::fs::remove_file(&db);
        let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
        let inicio = json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA });
        ok(&mut s, "configurar_inicio", inicio);
        ok(&mut s, "entrega_confirmar", json!({}));
        assert_eq!(ok(&mut s, "aviso_dispensar", json!({ "id": "tela.antes" })), json!({ "dispensado": true }));
        drop(s);
        if sem_tabela {
            let antiga = "DROP TABLE aviso_dispensado; DROP TRIGGER trabalho_motivo_sai_junto;
                          DROP TABLE trabalho_motivo; DROP TABLE conta_uso;
                          ALTER TABLE sync_par DROP COLUMN relogio_ms; PRAGMA user_version = 46;";
            rusqlite::Connection::open(&db).unwrap().execute_batch(antiga).unwrap();
        }
        crate::testes_modo_seguro::estragar_lista_livre(&db);
        let antes = crate::testes_modo_seguro::sha(&db);
        let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
        assert!(s.banco_para_teste().em_modo_seguro(), "o banco devia abrir em modo seguro");
        entrar(&mut s);
        for id in ["banco_defeito", "tela.agora", "backup"] {
            let r = ok(&mut s, "aviso_dispensar", json!({ "id": id, "marca": "" }));
            assert_eq!(r, json!({ "dispensado": false }), "{id}: sem erro e sem gravar");
        }
        let r = ok(&mut s, "avisos_do_dia", json!({ "comDispensados": true }));
        let do_defeito = r["avisos"].as_array().unwrap().iter().find(|a| a["id"] == "banco_defeito").expect("fica");
        assert_eq!((&do_defeito["classe"], &do_defeito["guardado"]), (&json!("estado"), &json!(false)));
        assert_eq!(r["dispensados"], if sem_tabela { json!([]) } else { json!(["tela.antes"]) });
        drop(s);
        assert_eq!(crate::testes_modo_seguro::sha(&db), antes, "o arquivo do banco ficou como estava");
    }
    let _ = std::fs::remove_dir_all(&pasta);
}

/// O que não dá para resolver no modo seguro não vira aviso nele: o trabalho do usuário desativado, o caixa que entrou e o
/// que espera em Compras. Nada se perdeu: continua no banco.
#[test]
fn t004_no_modo_seguro_nao_avisa_do_que_nao_da_para_resolver() {
    const OS_TRES: [&str; 3] = ["rascunhos_desativados", "caixa_entrou.disp3", "arquivos_sem_cnpj"];
    let vistos = |s: &mut crate::Servico| -> Vec<String> {
        let avisos = ok(s, "avisos_do_dia", json!({}));
        avisos.as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap().to_string()).collect()
    };
    let pasta = std::env::temp_dir().join(format!("rustinho-024-t005-seguro-{}", crate::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let db = pasta.join("rustinho.db");
    let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
    let inicio = json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA });
    ok(&mut s, "configurar_inicio", inicio);
    ok(&mut s, "entrega_confirmar", json!({}));
    let fila = json!({ "caminhos": [pasta.join("nota.xml")], "guardarEspera": true, "chaveOperacao": "c1" });
    let r: Value = serde_json::from_str(&s.chamar("compra_importar", &fila.to_string())).unwrap();
    assert_eq!(r["campo"], "requisito:loja.cnpj", "{r}");
    let b = s.banco_para_teste();
    let (disp, ana): (String, String) =
        (b.dispositivo.clone(), b.conn.query_row("SELECT id FROM usuario", [], |l| l.get(0)).unwrap());
    let bruno = crate::usuarios::criar(&b.conn, &disp, "Bruno", SENHA, false).unwrap().id;
    let carrinho = crate::recuperacao::GuardarEntrada {
        tipo: "venda".into(),
        estado: json!({ "itens": [1] }),
        ..Default::default()
    };
    crate::recuperacao::guardar(&b.conn, &disp, &bruno, carrinho).unwrap();
    crate::usuarios::alterar(&b.conn, &bruno, "Bruno", false, None).unwrap();
    b.conn
        .execute_batch(&format!(
            "INSERT INTO caixa_aprovacao (resumo, chave, conta, tipo, json) VALUES ('r3', 'c3', 'conta', 'atendente',
                 json_object('atendente', json_object('dispositivo', 'disp3', 'nome', 'Caixa 3')));
             INSERT INTO auditoria (id, quando, usuario_id, dispositivo, acao, entidade, entidade_id, detalhes)
                  VALUES ('a3', '2026-12-23T10:00:00Z', '{ana}', '{disp}', 'aprovar_caixa', 'caixa', 'c3', '[]');"
        ))
        .unwrap();
    let antes = vistos(&mut s);
    assert!(OS_TRES.iter().all(|id| antes.iter().any(|v| v == id)), "com o banco bom, os três aparecem: {antes:?}");
    drop(s);

    crate::testes_modo_seguro::estragar_lista_livre(&db);
    let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
    assert!(s.banco_para_teste().em_modo_seguro(), "o banco devia abrir em modo seguro");
    entrar(&mut s);
    let agora = vistos(&mut s);
    assert!(agora.iter().any(|v| v == "banco_defeito"), "{agora:?}");
    assert!(OS_TRES.iter().all(|id| agora.iter().all(|v| v != id)), "{agora:?}");
    let guardados = "SELECT COUNT(*) FROM trabalho";
    assert_eq!(s.banco_para_teste().conn.query_row(guardados, [], |l| l.get::<_, i64>(0)).unwrap(), 2);
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// Fora do modo seguro o aviso de estado também não se dispensa, mesmo que a tela peça.
#[test]
fn t004_o_aviso_de_estado_nao_se_dispensa() {
    let b = crate::banco::Banco::em_memoria().unwrap();
    let atuais = crate::avisos::so_do_modo_seguro(&b.conn, "defeito");
    assert!(!super::dispensar(&b.conn, "d1", "ana", &atuais, "banco_defeito", None).unwrap());
    b.conn
        .execute_batch(
            "INSERT INTO aviso_dispensado (dispositivo_id, usuario_id, aviso, marca, grau, dispensado_em)
             VALUES ('d1', 'ana', 'banco_defeito', '', 9, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))",
        )
        .unwrap();
    let dispensas = super::desta_pessoa(&b.conn, "d1", "ana").unwrap();
    let avisos = crate::avisos::filtrar(&b.conn, Some("ana"), &dispensas, atuais).unwrap();
    assert_eq!((dispensas.len(), avisos.len(), avisos[0].guardado), (1, 1, false));
}

/// A dispensa e o motivo por confirmar são deste computador: nunca entram na troca de dados.
#[test]
fn t004_a_dispensa_nao_viaja() {
    use crate::dados::esquema::{Classe, TABELAS};
    for nome in ["aviso_dispensado", "trabalho_motivo"] {
        let t = TABELAS.iter().find(|t| t.nome == nome).expect(nome);
        assert!(matches!(t.classe, Classe::Local), "{nome}");
    }
}
