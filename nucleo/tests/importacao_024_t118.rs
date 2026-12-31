//! 024 T118 (`02b` §10): a importação de cadastros guardada nos Rascunhos, pelos comandos que a janelinha usa. Os arquivos
//! escolhidos voltam com o nome certo, a senha nunca vai junto, e o que já foi cadastrado não se oferece de novo.

#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use comum::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const COM_CARA_DE_CODIGO: &str = "DANF-2026-0012-3456-7890.xml";
/// Quem emitiu a `nf501.xml`.
const EMITENTE_DA_NOTA: &str = "33444555000181";

fn nota(l: &Loja, nome: &str) -> PathBuf {
    let acervo = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao/compras/nf501.xml");
    let p = l.pasta.join(nome);
    std::fs::copy(acervo, &p).unwrap();
    p
}

fn guardar(l: &mut Loja, chave: &str, estado: Value) -> Value {
    let pedido = json!({ "tipo": "importacao", "alvoId": "", "titulo": "Importar cadastros por XML", "estado": estado,
                         "chaveOperacao": chave });
    l.ok("trabalho_guardar", pedido)
}

#[test]
fn t118_o_arquivo_com_nome_de_codigo_volta_inteiro_e_o_resto_continua_filtrado() {
    let mut l = Loja::nova("t118-nomes");
    let caminho = nota(&l, COM_CARA_DE_CODIGO).display().to_string();
    let estado = json!({ "origem": "pecas", "passo": 3, "arquivos": [caminho, "digitado DANF-2026-0012-3456-7890"],
                         "fora": ["qCompras"], "senha": "segredo", "obs": "li DANF-2026-0012-3456-7890" });
    let g = guardar(&mut l, "k1", estado);
    assert_eq!(g["retirados"], json!(["arquivos.1", "obs"]), "{g}");

    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    let volta = l.ok("trabalho_abrir", json!({ "id": g["id"] }));
    let e = &volta["estado"];
    assert_eq!((&e["arquivos"][0], &e["passo"], &e["fora"]), (&json!(caminho), &json!(3), &json!(["qCompras"])));
    let texto = volta.to_string();
    assert!(!texto.contains("segredo") && !texto.contains("digitado DANF"), "{texto}");
    // O que voltou serve para conferir os arquivos: este está no lugar; depois de apagado, é dito pelo nome.
    let r = l.ok("arquivos_conferir", json!({ "arquivos": [e["arquivos"][0]] }));
    assert_eq!((&r["existem"], &r["faltam"]), (&json!([caminho]), &json!([])));
    std::fs::remove_file(&caminho).unwrap();
    let r = l.ok("arquivos_conferir", json!({ "arquivos": [e["arquivos"][0]] }));
    assert_eq!((&r["existem"], &r["faltam"]), (&json!([]), &json!([caminho])));
}

#[test]
fn t118_a_queda_logo_depois_de_cadastrar_nao_oferece_cadastrar_de_novo() {
    let mut l = Loja::nova("t118-queda");
    cnpj_da_nota_de_exemplo(&l);
    let caminho = nota(&l, "a.xml").display().to_string();
    let g = guardar(&mut l, "k2", json!({ "passo": 3, "arquivos": [caminho], "fora": [] }));
    let resumo = |l: &mut Loja| l.ok("trabalho_abrir", json!({ "id": g["id"] }))["resumo"].clone();
    assert_eq!(resumo(&mut l)["jaConcluida"], json!(false));
    let pedido = json!({ "arquivos": [caminho], "fornecedores": true, "pecasFornecedor": true, "chaveOperacao": "k2" });
    l.ok("importar_cadastros", pedido);
    let pecas = l.numero("SELECT COUNT(*) FROM produto");
    assert!(pecas > 0);
    // O programa caiu antes de a janelinha tirar o rascunho.
    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    assert_eq!(resumo(&mut l)["jaConcluida"], json!(true));
    l.ok("trabalho_concluir", json!({ "id": g["id"], "tipo": "importacao" }));
    assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho WHERE situacao = 'aberto'"), 0);
    assert_eq!(l.numero("SELECT COUNT(*) FROM produto"), pecas);
}

/// Um campo que o núcleo não manda valeria "nada" na tela, sem ninguém saber: foi assim que uma peça já cadastrada mudava
/// sem a prévia dizer (B1 da volta 1). Tudo o que a janelinha lê da prévia está na resposta de verdade.
#[test]
fn t118_tudo_o_que_a_janelinha_le_da_previa_o_nucleo_manda() {
    let mut l = Loja::nova("t118-campos");
    cnpj_da_nota_de_exemplo(&l);
    let caminho = nota(&l, "a.xml").display().to_string();
    let previa = l.ok("importar_previa", json!({ "arquivos": [caminho] }));
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let qml = std::fs::read_to_string(raiz.join("app/qml/ImportarCadastros.qml")).unwrap();
    let mut lidos = std::collections::BTreeSet::new();
    for de in ["previa.", "leitura.", "r.dados."] {
        for (i, _) in qml.match_indices(de) {
            let campo: String =
                qml[i + de.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if !campo.is_empty() {
                lidos.insert(campo);
            }
        }
    }
    for certo in ["comprasNovas", "mudamPelaLoja", "mudamPeloFornecedor", "vaoParaPendencias"] {
        assert!(lidos.contains(certo), "a tela não lê {certo}: {lidos:?}");
    }
    // Só este pode faltar: ele vem quando há duas fichas do mesmo fornecedor para escolher, e a tela conta com isso.
    let faltam: Vec<_> = lidos.iter().filter(|c| previa.get(c.as_str()).is_none()).collect();
    assert_eq!(faltam, ["fornecedoresConferir"], "a tela lê o que o núcleo não manda");
    let primeira = qml.split_once("r.dados.fornecedoresConferir").unwrap().1;
    assert!(primeira.starts_with("?.length)"), "a tela precisa perguntar antes se ele veio");
    for nome in ["Distribuidora Exemplo", "Distribuidora Exemplo Filial"] {
        let ficha = l.pessoa("fornecedor", nome);
        l.executar(&format!("UPDATE pessoa SET documento = '{EMITENTE_DA_NOTA}' WHERE id = '{ficha}'"));
    }
    let com_duas = l.ok("importar_previa", json!({ "arquivos": [caminho] }));
    let conferir = com_duas["fornecedoresConferir"].as_array().unwrap_or_else(|| panic!("{com_duas}"));
    assert_eq!(conferir.len(), 1, "{com_duas}");
    assert_eq!(conferir[0]["documento"], EMITENTE_DA_NOTA);
    assert_eq!(conferir[0]["fichas"].as_array().map(Vec::len), Some(2), "{com_duas}");
    for origem in ["mudamPelaLoja", "mudamPeloFornecedor"] {
        assert_eq!(previa[origem], json!({ "quantas": 0, "exemplos": [] }));
    }
}
