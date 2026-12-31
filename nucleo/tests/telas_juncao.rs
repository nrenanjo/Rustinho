//! R13 (DP-42), revisão R8-N5: travas que leem o texto dos QML da peça juntada, para o que o roteiro de tela não
//! alcança. Na ficha de uma peça juntada em outra o estoque é 0 e a contagem vale para a peça que ficou: o botão
//! "Ajustar" não aparece ali (antes: o diálogo dizia "o sistema mostra 0" e a ficha continuava 0 depois do ajuste),
//! e a nota da junção diz onde contar. A igualdade das duas cópias (computador e Android) é do `copias_android.rs`.

use std::path::{Path, PathBuf};

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn ler(caminho: &str) -> String {
    std::fs::read_to_string(raiz().join(caminho)).unwrap_or_else(|e| panic!("{caminho}: {e}"))
}

/// O pedaço do QML de `comeca` até `acaba`.
fn trecho<'a>(qml: &'a str, comeca: &str, acaba: &str) -> &'a str {
    let i = qml.find(comeca).unwrap_or_else(|| panic!("não achei {comeca}"));
    &qml[i..i + qml[i..].find(acaba).unwrap_or_else(|| panic!("não achei {acaba} depois de {comeca}"))]
}

#[test]
fn r8_n5_ajustar_nao_aparece_na_ficha_da_peca_juntada() {
    let qml = ler("app/qml/TelaPeca.qml");
    // Desde a dev.4 o "Ajustar" é a ação do cartão do estoque: sem o texto, o cartão não mostra o botão.
    // R9-B3: a linha inteira (a inversão da condição contém o mesmo trecho e sumiria com o Ajustar das peças comuns).
    let cartao = trecho(&qml, "objectName: \"cartaoEstoque\"", "onClicou:");
    let acao = cartao.lines().find(|l| l.trim_start().starts_with("acao:")).expect("a ação do cartão do estoque");
    let esperada = "acao: !tela.nova && !tela.consulta && !tela.ficha?.juntadaCom ? \"Ajustar\" : \"\"";
    assert_eq!(acao.trim(), esperada, "o Ajustar some só na peça juntada (e na nova, e na consulta)");
    assert_eq!(qml.matches("ajusteEstoque.abrirCom(").count(), 1, "o ajuste só se abre por abrirAjuste");
    // Se ela foi juntada em outro caixa com a ficha aberta, o ajuste também não abre.
    let abrir = trecho(&qml, "function abrirAjuste(", "ajusteEstoque.abrirCom(");
    let (recusa, _) = abrir.split_once("A peça mudou em outro caixa").expect("a recusa da peça que mudou");
    assert!(recusa.contains("atual.juntadaCom"), "{abrir}");
}

#[test]
fn r8_n5_nota_da_juntada_diz_onde_contar() {
    let qml = ler("app/qml/TelaPeca.qml");
    let inicio = qml.find("objectName: \"notaJuntada\"").expect("a nota da junção");
    let nota = &qml[inicio..inicio + qml[inicio..].find("font.pixelSize").unwrap()];
    assert!(nota.contains("conte na peça que ficou"), "{nota}");
}
