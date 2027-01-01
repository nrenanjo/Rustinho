//! 016 T120 B. O bloco e a tela de destino usam a mesma busca. Dados fictícios.
#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use comum::{cnpj_da_nota_de_exemplo, id, Loja, SENHA_BIA, XML_COMPRA};
use serde_json::{json, Value};

fn ids(itens: &Value) -> Vec<String> {
    itens.as_array().unwrap_or_else(|| panic!("Não veio lista: {itens}")).iter().map(id).collect()
}

fn destino(l: &mut Loja, lista: &str, termo: &str, filtro: &str) -> Vec<String> {
    if lista == "oficina" {
        ids(&l.ok("os_listar", json!({"quais":filtro,"texto":termo}))["itens"])
    } else {
        ids(&l.ok("compras_listar", json!({"filtro":filtro,"texto":termo,"completa":true})))
    }
}

#[track_caller]
fn conferir(l: &mut Loja, lista: &str, termo: &str, esperados: &[&str]) {
    let r = l.ok("busca_universal", json!({"lista":lista,"busca":termo,"oculto":true}));
    if !esperados.is_empty() && termo.contains('/') {
        let data = if lista == "oficina" { "Previsão" } else { "Emissão" };
        assert_eq!(r["data"], data, "{lista}: {termo}");
    }
    let tela = destino(l, lista, termo, "todas");
    assert_eq!(ids(&r["itens"]), tela, "{lista}: {termo}");
    assert_eq!(tela, esperados, "{lista}: {termo}");
    assert_eq!(r["total"], esperados.len(), "{lista}: {termo}");
}

fn ordem(l: &mut Loja, cliente: &str, mecanico: &str, previsao: &str) -> String {
    id(&l.ok(
        "os_salvar",
        json!({
            "clienteId":cliente, "mecanicoId":mecanico,"previsao":previsao,
            "telefone":"(15) 90000-0001", "placa":"TST1A23","veiculo":"Cupê Azul",
            "defeito":"Revisão", "itens":[{"tipo":"servico","descricao":"Revisão","preco":"10"}]
        }),
    ))
}

#[test]
fn t120_b_os_palavras_invertidas_placa_numero_e_telefones() {
    let mut l = Loja::nova("t120-b-oficina");
    let cliente = l.pessoa("cliente", "José do Vale");
    let mecanico = l.usuario_caixa("Nélio", SENHA_BIA);
    let os = ordem(&mut l, &cliente, &mecanico, "31/12/2028");
    l.conexao().execute("UPDATE pessoa SET celular='15900000002' WHERE id=?1", [&cliente]).unwrap();
    let numero = l.numero("SELECT numero FROM ordem_servico");
    for t in [
        "azul jose",
        "jose cupe nelio",
        "nelio tst-1a23",
        "TST1A23",
        "(15) 90000-0001",
        "15900000001",
        "15 90000-0002",
        "15900000002",
        "31/12 vale",
        "12/2028",
    ] {
        conferir(&mut l, "oficina", t, &[&os]);
    }
    conferir(&mut l, "oficina", &format!("os {numero}"), &[&os]);
    conferir(&mut l, "oficina", &format!("os {numero}0"), &[]);
    conferir(&mut l, "oficina", "vale cinza", &[]);
    assert_eq!(destino(&mut l, "oficina", "azul jose", "abertas"), [os.as_str()]);
    assert!(destino(&mut l, "oficina", "azul jose", "prontas").is_empty());
    l.conexao().execute("UPDATE pessoa SET celular='15900000001' WHERE id=?1", [&cliente]).unwrap();
    conferir(&mut l, "oficina", "15900000001", &[&os]);
}

#[test]
fn t120_b_os_previsao_em_anos_distintos_e_bissexto() {
    let mut l = Loja::nova("t120-b-previsao");
    let cliente = l.pessoa("cliente", "Lídia");
    let recente = ordem(&mut l, &cliente, "", "29/02/2032");
    let antiga = ordem(&mut l, &cliente, "", "29/02/2028");
    conferir(&mut l, "oficina", "29/02", &[&recente, &antiga]);
    conferir(&mut l, "oficina", "(29/02)", &[&recente, &antiga]);
    conferir(&mut l, "oficina", "29/02/2028", &[&antiga]);
    conferir(&mut l, "oficina", "02/2032", &[&recente]);
    for t in ["29/02/2031", "30/02", "13/2032", "32/12"] {
        conferir(&mut l, "oficina", t, &[]);
    }
}

#[test]
fn t120_b_compra_por_emitente_e_item_sem_achar_texto_alheio_do_xml() {
    let mut l = Loja::nova("t120-b-emitente");
    let caminho = l.pasta.join("teste.xml");
    std::fs::write(&caminho, XML_COMPRA).unwrap();
    cnpj_da_nota_de_exemplo(&l);
    let notas = l.ok("compra_importar", json!({"caminho":caminho.display().to_string()}));
    let nota = id(&notas["compras"][0]);
    l.conexao().execute("UPDATE compra SET fornecedor_id=NULL WHERE id=?1", [&nota]).unwrap();
    let chave: String = l.conexao().query_row("SELECT chave FROM compra WHERE id=?1", [&nota], |r| r.get(0)).unwrap();
    assert_eq!(chave.len(), 44);
    let grupos: Vec<_> = chave.as_bytes().chunks(4).map(|b| std::str::from_utf8(b).unwrap()).collect();
    conferir(&mut l, "compras", &format!("distribuidora {}", grupos.join(".")), &[&nota]);
    conferir(&mut l, "compras", &format!("{} distribuidora", grupos.join(" ")), &[&nota]);
    let mut invertidos = grupos.clone();
    invertidos.reverse();
    conferir(&mut l, "compras", &format!("{} distribuidora", invertidos.join(" ")), &[]);
    conferir(&mut l, "compras", "mercadoria", &[]);
    for t in [
        "distribuidora",
        "rolamento distribuidora",
        "distribuidora traseira",
        "NF 12345",
        "08/10 distribuidora",
        "(08/10) distribuidora",
        "08/10/2026",
        "10/2026",
        &chave,
    ] {
        conferir(&mut l, "compras", t, &[&nota]);
    }
    conferir(&mut l, "compras", "nf 1234", &[]);
    assert_eq!(destino(&mut l, "compras", "rolamento distribuidora", "rascunho"), [nota.as_str()]);
    assert!(destino(&mut l, "compras", "rolamento distribuidora", "lancada").is_empty());
}

#[test]
fn t120_b_emissao_mais_recente_primeiro_antes_do_limite_e_virada_de_ano() {
    let mut l = Loja::nova("t120-b-emissao");
    for (id, dia, situacao) in
        [("a", "2028-12-31", "rascunho"), ("b", "2029-12-31", "lancada"), ("c", "2030-01-01", "rascunho")]
    {
        l.conexao().execute(
            "INSERT INTO compra(id,numero,emissao,situacao,criado_em,dispositivo) VALUES(?1,'12345',?2,?3,?2,'teste')",
            [id,dia,situacao]).unwrap();
    }
    conferir(&mut l, "compras", "31/12", &["b", "a"]);
    conferir(&mut l, "compras", "31/12/2028", &["a"]);
    conferir(&mut l, "compras", "01/2030", &["c"]);
    conferir(&mut l, "compras", "01/01", &["c"]);
    conferir(&mut l, "compras", "31/11/2028", &[]);
    assert_eq!(destino(&mut l, "compras", "31/12", "rascunho"), ["a"]);
    assert_eq!(destino(&mut l, "compras", "31/12", "lancada"), ["b"]);
}
