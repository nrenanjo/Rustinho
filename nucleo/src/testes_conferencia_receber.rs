//! A conferência do gerente no Receber: o rascunho de quem saiu é de uma operação só (o recebimento ou a dívida). A
//! outra, feita no meio da conferência, não leva o ID dele nem o conclui; a própria conclui uma vez só (a repetição não
//! grava de novo, e outra chave sobre o mesmo rascunho é recusada).
use serde_json::{json, Value};

fn chamar(s: &mut crate::Servico, cmd: &str, d: Value) -> Value {
    serde_json::from_str(&s.chamar(cmd, &d.to_string())).unwrap()
}
fn ok(s: &mut crate::Servico, cmd: &str, d: Value) -> Value {
    let r = chamar(s, cmd, d);
    assert_eq!(r["ok"], true, "{cmd}: {r}");
    r["dados"].clone()
}
fn contar(s: &mut crate::Servico, sql: &str) -> i64 {
    s.banco_para_teste().conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

fn conferir(rascunho_de_divida: bool) {
    let mut s = crate::Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
    );
    ok(&mut s, "caixa_abrir", json!({ "valor": "100", "chaveOperacao": "abrir-1" }));
    let lista = ok(&mut s, "usuarios_entrada", json!({}));
    let ana =
        lista.as_array().unwrap().iter().find(|u| u["nome"] == "Ana").unwrap()["id"].as_str().unwrap().to_string();
    let (cli, beto) = {
        let b = s.banco_para_teste();
        let disp = b.dispositivo.clone();
        let mut c = crate::pessoas::ficha_nova(&b.conn, "cliente").unwrap();
        c.nome = "Oficina do Ze".into();
        let cli = crate::pessoas::salvar(&b.conn, &disp, &ana, &c).unwrap();
        let beto = crate::usuarios::criar(&b.conn, &disp, "Beto", "beto-senha-2026", true).unwrap().id;
        (cli, beto)
    };
    ok(&mut s, "sair", json!({}));
    ok(&mut s, "entrar", json!({ "id": beto, "senha": "beto-senha-2026" }));
    ok(
        &mut s,
        "receber_lancar",
        json!({"clienteId":cli,"descricao":"Freio","valor":"10","parcelas":2,"chaveOperacao":"d1"}),
    );
    let conta = ok(&mut s, "receber_cliente", json!({"id":cli}));
    let p1 = conta["parcelas"][0]["id"].as_str().unwrap().to_string();
    let estado = if rascunho_de_divida {
        json!({"clienteId":cli,"marcadas":[],"pagarAberto":false,"pagar":null,"lancarAberto":true,
               "lancar":{"cliente":cli,"descricao":"Oleo","valor":"50,00","parcelas":"1","chave":"k-orig"}})
    } else {
        json!({"clienteId":cli,"marcadas":[p1],"pagarAberto":true,
               "pagar":{"valor":"5,00","forma":"dinheiro","chave":"k-orig"},"lancarAberto":false,"lancar":null})
    };
    let t = ok(
        &mut s,
        "trabalho_guardar",
        json!({"tipo":"receber","alvoId":cli,"titulo":"Recebimento","estado":estado,"chaveOperacao":"k-orig"}),
    );
    let tid = t["id"].as_str().unwrap().to_string();
    ok(&mut s, "sair", json!({}));
    s.banco_para_teste().conn.execute("UPDATE usuario SET ativo = 0 WHERE id = ?1", [&beto]).unwrap();
    ok(&mut s, "entrar", json!({ "id": ana, "senha": "12345678" }));
    ok(&mut s, "trabalho_gerente_abrir", json!({"id":tid,"motivo":"Conferir"}));

    let vivo = format!("SELECT count(*) FROM trabalho WHERE id='{tid}' AND concluida_resultado IS NULL");
    let marcas = format!("SELECT count(*) FROM trabalho_conclusao WHERE trabalho_id='{tid}'");
    let dividas = "SELECT count(*) FROM conta_receber";
    let recebimentos = "SELECT count(*) FROM recebimento";

    let divida = |tr: &str, ch: &str| json!({"clienteId":cli,"descricao":"Outra","valor":"7","parcelas":1,"trabalhoId":tr,"chaveOperacao":ch});
    let baixa = |tr: &str, ch: &str| json!({"clienteId":cli,"contas":[p1],"valor":"5","forma":"dinheiro","trabalhoId":tr,"chaveOperacao":ch});

    let (cmd_outra, outra, contador) = if rascunho_de_divida {
        ("receber_baixar", baixa("", "n1"), recebimentos)
    } else {
        ("receber_lancar", divida("", "n1"), dividas)
    };
    let antes = contar(&mut s, contador);
    ok(&mut s, cmd_outra, outra.clone());
    assert_eq!(contar(&mut s, contador), antes + 1, "a outra operação foi feita uma vez");
    let rep = chamar(&mut s, cmd_outra, outra);
    assert_eq!((rep["ok"].clone(), rep["repetida"].clone()), (json!(true), json!(true)), "{rep}");
    assert_eq!(contar(&mut s, contador), antes + 1, "sem lançamento em dobro");
    assert_eq!(contar(&mut s, &vivo), 1, "o rascunho continua vivo");
    assert_eq!(contar(&mut s, &marcas), 0, "sem marca de conclusão");

    // A operação do rascunho, com o ID dele.
    let (cmd, propria, contador) = if rascunho_de_divida {
        ("receber_lancar", divida(&tid, "k-orig"), dividas)
    } else {
        ("receber_baixar", baixa(&tid, "k-orig"), recebimentos)
    };
    let antes = contar(&mut s, contador);
    ok(&mut s, cmd, propria.clone());
    assert_eq!(contar(&mut s, contador), antes + 1);
    assert_eq!(contar(&mut s, &marcas), 1, "conclusão marcada");
    let rep = chamar(&mut s, cmd, propria.clone());
    assert_eq!(rep["repetida"], true, "{rep}");
    // Outra chave sobre o mesmo rascunho, antes de o gerente o dar por concluído: recusada.
    let mut denovo = propria.clone();
    denovo["chaveOperacao"] = json!("k-2");
    let r = chamar(&mut s, cmd, denovo);
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(contar(&mut s, contador), antes + 1);
    ok(&mut s, "trabalho_gerente_concluir", json!({"id":tid,"motivo":"Concluido"}));
    assert_eq!(contar(&mut s, &format!("SELECT count(*) FROM trabalho WHERE id='{tid}'")), 0);
}

#[test]
fn no_rascunho_de_recebimento_o_gerente_lanca_outra_divida() {
    conferir(false);
}

#[test]
fn no_rascunho_de_divida_o_gerente_recebe_outra_conta() {
    conferir(true);
}
