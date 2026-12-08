//! 010 (T024c, RCOP; `plano_T024c.md` com as emendas E-C1 a E-C3): o código de recuperação só sai pelo
//! `codigo_de_recuperacao_ver`, aparece em 5 grupos de 4 e não fica no disco.
//!
//! Os códigos daqui são sorteados pelo próprio teste, numa loja descartável. Nenhuma mensagem imprime o código: só o
//! tamanho e a forma (AK-7). Por isso nada de `assert_eq!` com o código (ele mostraria os dois lados).

use serde_json::Value;

use crate::troca::protocolo4::loja::{
    formatar_codigo, gerar_codigo, normalizar_codigo, parece_codigo, ALFABETO_CODIGO, TAMANHO_CODIGO,
};

const INICIO: &str =
    r#"{"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":"balcao-azul-2026","senha2":"balcao-azul-2026"}"#;

/// Os tokens de um texto, cortados como no roteiro de tela (AL-1): separados por tudo o que não é letra, algarismo
/// ou hífen.
fn tokens(texto: &str) -> impl Iterator<Item = &str> {
    texto.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).filter(|t| !t.is_empty())
}

/// O texto sem hífens e espaços, em maiúsculas (AL-9).
fn compacto(texto: &str) -> String {
    texto.chars().filter(|c| !c.is_whitespace() && *c != '-').flat_map(char::to_uppercase).collect()
}

/// O que o texto tem do código: o código inteiro, uma janela de 8 caracteres dele, ou um token com a forma de um
/// código. Devolve só os nomes do que achou (nunca o trecho).
fn achados(texto: &str, codigo: &str) -> Vec<&'static str> {
    let mut v = Vec::new();
    let c = compacto(texto);
    if c.contains(codigo) {
        v.push("o código inteiro");
    } else if codigo.as_bytes().windows(8).any(|j| c.contains(std::str::from_utf8(j).unwrap())) {
        v.push("um trecho de 8 caracteres do código");
    }
    if tokens(texto).any(parece_codigo) {
        v.push("um token com a forma de um código");
    }
    v
}

/// Todos os textos de um JSON (chaves e valores), com o caminho de cada um.
fn textos_do_json(v: &Value, caminho: String, saida: &mut Vec<(String, String)>) {
    match v {
        Value::String(s) => saida.push((caminho, s.clone())),
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                textos_do_json(x, format!("{caminho}[{i}]"), saida);
            }
        }
        Value::Object(o) => {
            for (k, x) in o {
                saida.push((format!("{caminho}.<chave>"), k.clone()));
                textos_do_json(x, format!("{caminho}.{k}"), saida);
            }
        }
        _ => {}
    }
}

/// O código pelo único caminho que deve existir: o `codigo_de_recuperacao_ver`, uma vez só. Devolve o código cru.
fn codigo_pela_janelinha(s: &mut crate::Servico) -> String {
    let v: Value = serde_json::from_str(&s.chamar("codigo_de_recuperacao_ver", "")).unwrap();
    let mostrado = v["dados"]["codigo"].as_str().expect("o código vem uma vez pelo codigo_de_recuperacao_ver");
    let codigo = normalizar_codigo(mostrado);
    assert!(parece_codigo(&codigo), "o código entregue não tem a forma certa ({} caracteres)", codigo.chars().count());
    let v: Value = serde_json::from_str(&s.chamar("codigo_de_recuperacao_ver", "")).unwrap();
    assert!(v["dados"]["codigo"].is_null(), "o codigo_de_recuperacao_ver entregou o código uma segunda vez");
    codigo
}

/// N1 (com AL-1 e AK-16 d): a resposta do `configurar_inicio` não leva o código: nem o campo `codigoDeRecuperacao`,
/// nem o código em nenhum outro texto (inteiro, em janela de 8 ou com a forma de um código). Hoje reprova: a resposta
/// leva o campo (`api.rs:3361`).
#[test]
fn t024c_n1_a_criacao_da_loja_nao_devolve_o_codigo() {
    let mut s = crate::Servico::em_memoria().unwrap();
    let r: Value = serde_json::from_str(&s.chamar("configurar_inicio", INICIO)).unwrap();
    assert_eq!(r["ok"], true, "a criação da loja não deu certo: {}", r["erro"]);
    let codigo = codigo_pela_janelinha(&mut s);
    assert!(
        r["dados"].get("codigoDeRecuperacao").is_none(),
        "a resposta do configurar_inicio ainda leva o campo codigoDeRecuperacao"
    );
    let mut textos = Vec::new();
    textos_do_json(&r, "resposta".into(), &mut textos);
    for (caminho, texto) in &textos {
        let a = achados(texto, &codigo);
        assert!(a.is_empty(), "{caminho} ({} caracteres) tem {a:?}", texto.chars().count());
    }
}

/// N2 (com AK-16 b): o código aparece em 5 grupos de 4, separados por hífen (24 caracteres). O código anotado em
/// grupos de 5 (o formato das devs publicadas) e o escrito com espaços e em minúsculas continuam valendo. Hoje
/// reprova: `formatar_codigo` faz grupos de 5 (`loja.rs:557`).
#[test]
fn t024c_n2_o_codigo_aparece_em_5_grupos_de_4() {
    assert_eq!(TAMANHO_CODIGO % 4, 0, "o tamanho do código não se divide em grupos de 4");
    let codigo = gerar_codigo().unwrap();
    let mostrado = formatar_codigo(&codigo);
    let tamanhos: Vec<usize> = mostrado.split('-').map(str::len).collect();
    assert_eq!(tamanhos, vec![4; 5], "os grupos mostrados têm estes tamanhos");
    assert_eq!(mostrado.chars().count(), 24, "o código mostrado tem 24 caracteres");
    assert!(
        mostrado.split('-').all(|g| g.bytes().all(|b| ALFABETO_CODIGO.contains(&b))),
        "algum grupo mostrado tem caractere fora do alfabeto"
    );
    assert!(normalizar_codigo(&mostrado) == codigo, "o código mostrado não volta ao código");
    let grupos_de_5 =
        codigo.as_bytes().chunks(5).map(|g| String::from_utf8_lossy(g).into_owned()).collect::<Vec<_>>().join("-");
    assert!(
        normalizar_codigo(&grupos_de_5) == codigo && parece_codigo(&grupos_de_5),
        "o código anotado em grupos de 5 deixou de valer"
    );
    let com_espacos = mostrado.replace('-', " ").to_lowercase();
    assert!(normalizar_codigo(&com_espacos) == codigo, "o código escrito com espaços e em minúsculas deixou de valer");
}

/// N3 (com AL-9): depois de criar a loja numa pasta e fechar o serviço, nenhum arquivo da pasta (banco, `-wal`,
/// registro) tem o código, inteiro ou em janela de 8, depois de tirar hífens e espaços. AK-8: o mesmo nos textos que o
/// processo anotou no registro (`textos_anotados_de_teste`), que pegam também a anotação que foi para a pasta de outro
/// teste na lib em paralelo. Guarda: passava antes da fase B.
#[test]
fn t024c_n3_o_codigo_nao_fica_no_disco() {
    let pasta =
        std::env::temp_dir().join(format!("rustinho-t024c-n3-{}-{}", std::process::id(), crate::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let db = pasta.join("rustinho.db");
    let codigo = {
        let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
        let r: Value = serde_json::from_str(&s.chamar("configurar_inicio", INICIO)).unwrap();
        assert_eq!(r["ok"], true, "a criação da loja não deu certo: {}", r["erro"]);
        codigo_pela_janelinha(&mut s)
    };
    let mut arquivos = Vec::new();
    let mut pendentes = vec![pasta.clone()];
    while let Some(p) = pendentes.pop() {
        for item in std::fs::read_dir(&p).unwrap().flatten() {
            let caminho = item.path();
            if caminho.is_dir() {
                pendentes.push(caminho);
            } else {
                arquivos.push(caminho);
            }
        }
    }
    assert!(arquivos.iter().any(|a| a.ends_with("rustinho.db")), "o banco não ficou na pasta");
    for a in &arquivos {
        let bytes = std::fs::read(a).unwrap();
        let texto = String::from_utf8_lossy(&bytes);
        let c = compacto(&texto);
        let nome = a.strip_prefix(&pasta).unwrap().display().to_string();
        assert!(!c.contains(&codigo), "{nome} ({} bytes) tem o código inteiro", bytes.len());
        assert!(
            !codigo.as_bytes().windows(8).any(|j| c.contains(std::str::from_utf8(j).unwrap())),
            "{nome} ({} bytes) tem um trecho de 8 caracteres do código",
            bytes.len()
        );
    }
    // Só o código deste teste (inteiro ou em janela de 8): outro teste da lib em paralelo pode anotar um código dele.
    for (i, texto) in crate::registro::textos_anotados_de_teste().iter().enumerate() {
        let c = compacto(texto);
        let tem =
            c.contains(&codigo) || codigo.as_bytes().windows(8).any(|j| c.contains(std::str::from_utf8(j).unwrap()));
        assert!(!tem, "o texto anotado nº {i} ({} caracteres) tem um trecho do código", texto.chars().count());
    }
    let _ = std::fs::remove_dir_all(&pasta);
}
