//! 016 T102. Duas aberturas reais sobre um banco de ensaio. Só se altera
//! a referência do banco fictício, nunca o relógio do computador.
use rustinho_nucleo::{banco::Banco, tempo, Servico};
use serde_json::{json, Value};
use std::path::PathBuf;

const SENHA: &str = "balcao-azul-2026";
fn pedir(s: &mut Servico, comando: &str, mut p: Value) -> Value {
    if rustinho_nucleo::api::NAO_REPETIR.contains(&comando) {
        p["chaveOperacao"] = json!(tempo::novo_id());
    }
    let r: Value = serde_json::from_str(&s.chamar(comando, &p.to_string())).unwrap();
    s.chamar("entrega_confirmar", "{}");
    r
}
fn ok(s: &mut Servico, comando: &str, p: Value) -> Value {
    let r = pedir(s, comando, p);
    assert_eq!(r["ok"], true, "{comando}: {}", r["erro"]);
    r["dados"].clone()
}
fn preparar() -> (PathBuf, Value) {
    let pasta = std::env::temp_dir().join(format!("relogio-t102-{}", tempo::novo_id()));
    std::fs::create_dir(&pasta).unwrap();
    let arq = pasta.join("loja.db");
    let mut s = Servico::abrir(&arq).unwrap();
    let id = ok(
        &mut s,
        "configurar_inicio",
        json!({"loja":"Oficina de ensaio","caixa":"Caixa 1","nome":"Ana","senha":SENHA,"senha2":SENHA}),
    )["usuario"]["id"]
        .clone();
    drop(s);
    let b = Banco::abrir(&arq).unwrap();
    assert_eq!(b.conn.execute("UPDATE config SET valor=json_set(valor,'$.maior.ms',json_extract(valor,'$.maior.ms')+2*86400000) WHERE chave='contas_relogio_local'",[]).unwrap(),1);
    (arq, id)
}
fn aviso(s: &mut Servico) -> Value {
    let l = ok(s, "avisos_do_dia", json!({}));
    l.as_array().unwrap().iter().find(|a| a["id"] == "relogio_contas").cloned().unwrap_or(Value::Null)
}

#[test]
fn t102_pausa_local_sobrevive_a_duas_aberturas_e_nao_viaja_com_a_loja() {
    let (arq, id) = preparar();
    let mut pausas = vec![];
    for _ in 0..2 {
        let b = Banco::abrir(&arq).unwrap();
        let n: i64 = b
            .conn
            .query_row(
                "SELECT count(*) FROM auditoria WHERE acao='relogio.recuo' AND dispositivo=?1",
                [&b.dispositivo],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "a ocorrência precisa estar gravada antes da entrada");
        let n:i64=b.conn.query_row("SELECT count(*) FROM alteracao WHERE tabela='config' AND chave IN (json_array('contas_relogio_local'),json_array('contas_avisos_desde'))",[],|r|r.get(0)).unwrap();
        assert_eq!(n, 0);
        drop(b);
        let mut s = Servico::abrir(&arq).unwrap();
        ok(&mut s, "entrar", json!({"id":id,"senha":SENHA}));
        let a = aviso(&mut s);
        let alvo = a["alvo"].as_str().unwrap();
        pausas.push(alvo.split_once('/').unwrap().0.to_string());
        assert!(!pausas.last().unwrap().is_empty());
        let r = pedir(&mut s, "aviso_resolver", json!({"id":"relogio_contas","alvo":alvo}));
        assert_eq!(r["ok"], false);
        assert!(!aviso(&mut s).is_null());
    }
    assert_eq!(pausas[0], pausas[1]);
}
