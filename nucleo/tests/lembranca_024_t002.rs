//! 024 T002 (`02a` §1.4 e §7): a lembrança da tela, pelos comandos que as telas usam. Dados de mentira. O que precisa do
//! banco por dentro (não viaja, modo seguro) está em `src/recuperacao/testes_lembranca.rs`.

use rustinho_nucleo::Servico;
use serde_json::{json, Value};

const SENHA: &str = "balcao-azul-2026";

fn chamar(s: &mut Servico, comando: &str, dados: Value) -> Value {
    serde_json::from_str(&s.chamar(comando, &dados.to_string())).unwrap()
}

fn ok(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let r = chamar(s, comando, dados);
    assert_eq!(r["ok"], true, "{comando}: {r}");
    r["dados"].clone()
}

fn guardar(s: &mut Servico, tela: &str, estado: Value) -> Value {
    ok(s, "lembranca_guardar", json!({ "tela": tela, "estado": estado }))["guardado"].clone()
}

fn ler(s: &mut Servico, tela: &str) -> Value {
    ok(s, "lembranca_ler", json!({ "tela": tela }))["estado"].clone()
}

/// A loja com a Ana (gerente) e a Bia; devolve o id de cada uma. Quem fica conectada é a Ana.
fn loja() -> (Servico, String, String) {
    let mut s = Servico::em_memoria().unwrap();
    let inicio = json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA });
    ok(&mut s, "configurar_inicio", inicio);
    let bia = json!({ "nome": "Bia", "senha": SENHA, "senha2": SENHA, "gerente": false, "ativo": true,
                      "chaveOperacao": "bia" });
    ok(&mut s, "usuario_salvar", bia);
    let lista = ok(&mut s, "usuarios_entrada", json!({}));
    let id = |nome: &str| {
        let u = lista.as_array().unwrap().iter().find(|u| u["nome"] == nome).unwrap();
        u["id"].as_str().unwrap().to_string()
    };
    let (ana, bia) = (id("Ana"), id("Bia"));
    (s, ana, bia)
}

fn entrar(s: &mut Servico, quem: &str) {
    ok(s, "sair", json!({}));
    ok(s, "entrar", json!({ "id": quem, "senha": SENHA }));
}

#[test]
fn t002_a_tela_volta_como_estava_e_cada_pessoa_tem_a_sua() {
    let (mut s, ana, bia) = loja();
    let pecas =
        json!({ "busca": "óleo", "aba": "Em falta", "filtros": { "grupos": ["b1", "b2"], "soComEstoque": true } });
    assert_eq!(ler(&mut s, "TelaPecas"), Value::Null, "nada guardado ainda");
    assert_eq!(guardar(&mut s, "TelaPecas", pecas.clone()), true);
    assert_eq!(guardar(&mut s, "TelaCompras", json!({ "aba": "Notas" })), true);
    assert_eq!(ler(&mut s, "TelaPecas"), pecas, "a busca, a aba e o filtro voltam");
    assert_eq!(ler(&mut s, "TelaCompras"), json!({ "aba": "Notas" }), "cada tela com a sua");

    entrar(&mut s, &bia);
    assert_eq!(ler(&mut s, "TelaPecas"), Value::Null, "a Bia não recebe a busca da Ana");
    assert_eq!(guardar(&mut s, "TelaPecas", json!({ "busca": "vela" })), true);
    entrar(&mut s, &ana);
    assert_eq!(ler(&mut s, "TelaPecas"), pecas, "a da Ana ficou como estava");

    // A última gravação de uma tela aberta pela Ana chega com a Bia já conectada: não vai para a lembrança da Bia.
    let da_ana = ok(&mut s, "lembranca_ler", json!({ "tela": "TelaPecas" }))["de"].clone();
    assert_eq!(da_ana, json!(ana));
    entrar(&mut s, &bia);
    let tarde = json!({ "tela": "TelaPecas", "de": da_ana, "estado": { "busca": "da Ana" } });
    assert_eq!(ok(&mut s, "lembranca_guardar", tarde), json!({ "guardado": false }));
    assert_eq!(ler(&mut s, "TelaPecas"), json!({ "busca": "vela" }));

    // Sem nada para lembrar, a linha sai.
    assert_eq!(guardar(&mut s, "TelaPecas", json!({})), false);
    assert_eq!(ler(&mut s, "TelaPecas"), Value::Null);
}

#[test]
fn t002_nao_e_rascunho() {
    let (mut s, _, _) = loja();
    guardar(&mut s, "TelaReceber", json!({ "busca": "Zé", "mostrarPagas": true }));
    let painel = ok(&mut s, "trabalho_listar", json!({}));
    assert_eq!(painel["meus"], json!([]), "a lembrança não aparece em Rascunhos: {painel}");
    let avisos = ok(&mut s, "avisos_do_dia", json!({})).to_string();
    assert!(!avisos.contains("TelaReceber"), "nem nos avisos: {avisos}");
}

#[test]
fn t002_a_de_tela_de_acesso_some_quando_a_operacao_termina() {
    let mut s = Servico::em_memoria().unwrap();
    let acesso = |estado: Value| json!({ "tela": "TelaPrimeiroAcesso", "acesso": true, "estado": estado });
    let pedido = json!({ "tela": "TelaPrimeiroAcesso", "acesso": true });
    let digitado = json!({ "loja": "Auto Peças Ribeira", "computador": "Balcão", "nome": "Ana" });
    assert_eq!(ok(&mut s, "lembranca_guardar", acesso(digitado.clone()))["guardado"], true, "sem ninguém conectado");
    assert_eq!(ok(&mut s, "lembranca_ler", pedido.clone())["estado"], digitado, "a queda não apaga o que foi digitado");
    // Uma tela de dentro, sem ninguém conectado, não guarda nem recebe a de acesso.
    assert_eq!(guardar(&mut s, "TelaPrimeiroAcesso", json!({ "busca": "x" })), false);
    assert_eq!(ler(&mut s, "TelaPrimeiroAcesso"), Value::Null);

    // A loja nasceu. Quem entrou não lê a de acesso, e a última gravação da tela que está saindo a apaga.
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA }),
    );
    assert_eq!(ok(&mut s, "lembranca_ler", pedido.clone())["estado"], Value::Null);
    assert_eq!(ok(&mut s, "lembranca_guardar", acesso(digitado))["guardado"], false);
    ok(&mut s, "sair", json!({}));
    assert_eq!(ok(&mut s, "lembranca_ler", pedido)["estado"], Value::Null, "sumiu do computador");

    // Terminar sem entrar (o Juntar): a tela manda apagar.
    let juntar = |estado: Value| json!({ "tela": "TelaJuntar", "acesso": true, "estado": estado });
    ok(&mut s, "lembranca_guardar", juntar(json!({ "endereco": "192.168.0.10" })));
    ok(&mut s, "lembranca_guardar", juntar(Value::Null));
    assert_eq!(ok(&mut s, "lembranca_ler", json!({ "tela": "TelaJuntar", "acesso": true }))["estado"], Value::Null);
}

#[test]
fn t002_senha_convite_e_codigo_nao_entram() {
    let mut s = Servico::em_memoria().unwrap();
    let estado = json!({ "endereco": "192.168.0.10", "convite": "qualquer coisa", "senha": "segredo-123",
                         "codigoRecuperacao": "ABCD", "busca": "ABCD-EFGH-JKLM-NPQR-STUV" });
    ok(&mut s, "lembranca_guardar", json!({ "tela": "TelaJuntar", "acesso": true, "estado": estado }));
    let lida = ok(&mut s, "lembranca_ler", json!({ "tela": "TelaJuntar", "acesso": true }))["estado"].clone();
    assert_eq!(lida, json!({ "endereco": "192.168.0.10", "busca": "" }));
}

#[test]
fn t002_pedido_torto_nao_grava() {
    let (mut s, _, _) = loja();
    for d in [
        json!({ "tela": " ", "estado": { "a": 1 } }),
        json!({ "tela": "x".repeat(81), "estado": { "a": 1 } }),
        json!({ "tela": "TelaPecas", "estado": "texto" }),
    ] {
        let r = chamar(&mut s, "lembranca_guardar", d.clone());
        assert_eq!(r["ok"], false, "{d}: {r}");
    }
    assert_eq!(ler(&mut s, "TelaPecas"), Value::Null);
}
