//! A conferência dos avisos durante a busca roda no leitor. A escrita fica
//! na conexão da sessão, só para a ocorrência que o leitor acabou de conferir.
#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use comum::Loja;
use serde_json::{json, Value};

fn ler(l: &mut Loja, dados: Value) -> Value {
    let (e, r) = std::sync::mpsc::channel();
    l.servico().consultar("aviso", "avisos_do_dia", &dados.to_string(), Box::new(move |s| e.send(s).unwrap()));
    let resposta: Value = serde_json::from_str(&r.recv_timeout(std::time::Duration::from_secs(5)).unwrap()).unwrap();
    assert_eq!(resposta["ok"], true, "{resposta}");
    resposta["dados"].clone()
}

#[test]
fn conferir_sem_gravar_e_dispensar_so_uma_vez() {
    let mut l = Loja::nova("aviso-busca");
    l.ok(
        "encomenda_criar",
        json!({"clienteNome":"Bia","telefone":"00000000000","descricao":"Pastilha","quantidade":"1"}),
    );
    let dados = json!({"comDispensados":true});
    let avisos = ler(&mut l, dados.clone());
    assert_eq!(avisos, l.ok("avisos_do_dia", dados));
    let marca = &avisos["avisos"].as_array().unwrap().iter().find(|a| a["id"] == "encomendas").unwrap()["marca"];
    let consulta = ler(&mut l, json!({"conferirDispensa":true}));
    assert!(consulta["conferencia"].is_string());
    let mut p = json!({"id":"encomendas","marca":marca,"conferencia":consulta["conferencia"]});
    assert_eq!(l.numero("SELECT count(*) FROM aviso_dispensado"), 0);
    let mut outra = p.clone();
    outra["marca"] = json!("outra");
    assert_eq!(l.ok("aviso_dispensar", outra)["dispensado"], false);
    assert_eq!(l.ok("aviso_dispensar", p.clone())["dispensado"], true);
    assert_eq!(l.ok("aviso_dispensar", p.clone())["dispensado"], false);
    assert_eq!(l.numero("SELECT count(*) FROM aviso_dispensado WHERE aviso='encomendas'"), 1);
    p["conferencia"] = ler(&mut l, json!({"conferirDispensa":true}))["conferencia"].clone();
    l.reabrir();
    l.entrar("Ana", comum::SENHA_ANA);
    assert_eq!(l.ok("aviso_dispensar", p)["dispensado"], false);
}

#[test]
fn entrega_na_janela_reconfere_a_pessoa_e_o_papel() {
    let mut l = Loja::nova("aviso-papel");
    l.usuario_caixa("Bia", comum::SENHA_BIA);
    let d = json!({"comDispensados":true,"paraInicio":true});
    let gerente = ler(&mut l, d.clone());
    let checar = json!({"somenteAcesso":true});
    assert_eq!(gerente["acesso"], l.ok("avisos_do_dia", checar.clone()));
    assert_eq!(gerente["acesso"]["gerente"], true);
    l.entrar("Bia", comum::SENHA_BIA);
    let agora = l.ok("avisos_do_dia", checar);
    assert_ne!(agora, gerente["acesso"]);
    assert_eq!(agora["gerente"], false);
    assert_eq!(agora, ler(&mut l, d)["acesso"]);
}
