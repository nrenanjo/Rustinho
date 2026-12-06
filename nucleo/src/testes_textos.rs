//! 010 (T021, P1; desenho A B-9 e B-22): os textos que chegam à tela não usam termos técnicos.
//!
//! O teste lê o código do núcleo e confere toda constante `TEXTO_*` de texto (`pub const TEXTO_X: &str = "…";`, ou
//! `&'static str`). Um texto novo entra sozinho na conferência. Quem precisa de um termo da lista (um texto que nunca
//! chega à tela) entra na lista `FORA_DA_TELA`, com o motivo.
//!
//! **Limites (parecer 81, B-6):** só as constantes `TEXTO_*` do `nucleo/src`. Ficam de fora, e chegam à tela: os
//! textos escritos direto no `Erro::validacao`/`Erro::campo`, os do QML e os de `base/src/erro.rs` (o
//! `TEXTO_ERRO_DO_BANCO`; o `TEXTO_ERRO_INTERNO`, que substituiu na tela o "Erro interno: …", tem o seu teste abaixo).
//! Uma varredura do QML pelos mesmos termos ainda não serve de teste: os literais do QML misturam nomes de comandos
//! ("resumo") e termos certos do fiscal ("protocolo", "chave de acesso").

use std::path::{Path, PathBuf};

/// Termos que a pessoa no caixa não precisa conhecer (B-9: "chave da loja" e "vagas"; o resto pelo mesmo critério).
const PROIBIDOS: &[&str] = &[
    "chave da loja",
    "chave de segurança",
    "vagas",
    "hash",
    "protocolo",
    "resumo",
    "marcador",
    "derivaç",
    "assinatura",
    "linha-raiz",
    "token",
    // T021 (P8; parecer 77, B-6): telas da fase C que ainda não existem. Sai daqui quando a C as entregar.
    "minha conta",
    "'sair da loja'",
    "'deixar de ser gerente'",
    "pela própria conta",
];

/// Constantes que não chegam à tela, com o motivo. Hoje nenhuma precisa (parecer 81, B-6: o `TEXTO_SO_ACRESCIMO`
/// não usa termo da lista).
const FORA_DA_TELA: &[(&str, &str)] = &[];

fn arquivos_rs(pasta: &Path, saida: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(pasta).expect("a pasta do código abre") {
        let p = e.expect("item da pasta").path();
        if p.is_dir() {
            arquivos_rs(&p, saida);
        } else if p.extension().is_some_and(|x| x == "rs") {
            saida.push(p);
        }
    }
}

/// O texto de um literal de string do Rust a partir de `"` (sem as aspas), e onde ele termina.
fn literal(s: &[char], mut i: usize) -> (String, usize) {
    assert_eq!(s[i], '"');
    i += 1;
    let mut t = String::new();
    while s[i] != '"' {
        if s[i] == '\\' {
            i += 1;
            match s[i] {
                '\n' => {
                    // Continuação de linha: o Rust pula a quebra e o espaço do começo da linha seguinte.
                    i += 1;
                    while s[i].is_whitespace() {
                        i += 1;
                    }
                    continue;
                }
                'n' => t.push('\n'),
                't' => t.push('\t'),
                outro => t.push(outro),
            }
            i += 1;
        } else {
            t.push(s[i]);
            i += 1;
        }
    }
    (t, i + 1)
}

/// Todas as constantes `TEXTO_*: &str` do código, com o texto de cada uma.
fn textos_do_codigo() -> Vec<(String, String, String)> {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut arquivos = Vec::new();
    arquivos_rs(&raiz, &mut arquivos);
    arquivos.sort();
    let mut achados = Vec::new();
    for arq in arquivos {
        let codigo = std::fs::read_to_string(&arq).expect("o arquivo abre");
        let s: Vec<char> = codigo.chars().collect();
        let mut i = 0;
        while let Some(pos) = codigo_a_partir(&s, i, "const TEXTO_") {
            let ini_nome = pos + "const ".len();
            let mut fim_nome = ini_nome;
            while s[fim_nome].is_alphanumeric() || s[fim_nome] == '_' {
                fim_nome += 1;
            }
            let nome: String = s[ini_nome..fim_nome].iter().collect();
            let mut j = fim_nome;
            // Só as de texto: `: &str =` ou `: &'static str =` (parecer 81, B-6: antes, o segundo era pulado).
            let resto: String = s[j..(j + 20).min(s.len())].iter().collect();
            let tipo = resto.trim_start_matches(':').trim_start();
            if !tipo.starts_with("&str") && !tipo.starts_with("&'static str") {
                i = fim_nome;
                continue;
            }
            let mut texto = String::new();
            let mut pedacos = 0;
            while s[j] != ';' {
                if s[j] == '"' {
                    let (t, k) = literal(&s, j);
                    texto.push_str(&t);
                    pedacos += 1;
                    j = k;
                } else {
                    j += 1;
                }
            }
            assert!(pedacos > 0, "{}: {nome} não é um literal simples (o teste não sabe ler)", arq.display());
            achados.push((arq.strip_prefix(&raiz).unwrap().display().to_string(), nome, texto));
            i = j;
        }
    }
    achados
}

fn codigo_a_partir(s: &[char], de: usize, procura: &str) -> Option<usize> {
    let p: Vec<char> = procura.chars().collect();
    (de..s.len().saturating_sub(p.len())).find(|&i| s[i..i + p.len()] == p[..])
}

#[test]
fn t021_os_textos_da_tela_sem_termos_tecnicos() {
    let textos = textos_do_codigo();
    // O teste não pode passar por não achar nada: hoje são 88 constantes (parecer 81, B-6: o piso acompanha).
    assert!(textos.len() >= 85, "o teste achou só {} constantes TEXTO_*", textos.len());
    let mut ruins = Vec::new();
    for (arq, nome, texto) in &textos {
        if FORA_DA_TELA.iter().any(|(n, _)| n == nome) {
            continue;
        }
        let minusculo = texto.to_lowercase();
        for termo in PROIBIDOS {
            if minusculo.contains(termo) {
                ruins.push(format!("{arq}: {nome} usa \"{termo}\": {texto}"));
            }
        }
    }
    assert!(ruins.is_empty(), "textos da tela com termos técnicos:\n{}", ruins.join("\n"));
}

#[test]
fn t021_a_lista_de_fora_da_tela_existe() {
    // Uma exceção cujo nome sumiu do código é lixo: sai da lista.
    let textos = textos_do_codigo();
    for (nome, _) in FORA_DA_TELA {
        assert!(textos.iter().any(|(_, n, _)| n == nome), "{nome} não existe mais: tire da lista FORA_DA_TELA");
    }
}

#[test]
fn t021_o_texto_do_passar_diz_o_limite() {
    // Pareceres 48 B-2 e 50 B-7: a recusa diz de quanto a quanto, e o número é o do limite de verdade.
    let limite = crate::troca::protocolo4::contas::VAGAS_MAXIMAS;
    let texto = crate::troca::protocolo4::acao::TEXTO_PASSAR_QUANTAS;
    assert!(texto.contains(&format!("de 1 a {limite}")), "o texto não diz o limite {limite}: {texto}");
}

#[test]
fn t021_o_leitor_entende_a_continuacao_de_linha() {
    // O próprio leitor: um literal partido em duas linhas vira um texto só, sem a quebra nem o recuo.
    let s: Vec<char> = "\"Esta loja \\\n     ainda não.\"".chars().collect();
    assert_eq!(literal(&s, 0).0, "Esta loja ainda não.");
    let s: Vec<char> = "\"Marque \\\"Ativo\\\".\"".chars().collect();
    assert_eq!(literal(&s, 0).0, "Marque \"Ativo\".");
}

/// Parecer 81, B-6: uma constante `&'static str` também é lida (antes era pulada em silêncio).
#[allow(dead_code, clippy::redundant_static_lifetimes)]
const TEXTO_PROVA_DO_LEITOR_ESTATICO: &'static str = "Um texto estático para o leitor.";

#[test]
fn t021_o_leitor_entende_static_str() {
    let textos = textos_do_codigo();
    assert!(
        textos.iter().any(|(_, n, t)| n == "TEXTO_PROVA_DO_LEITOR_ESTATICO" && t == "Um texto estático para o leitor."),
        "a constante `&'static str` não foi lida"
    );
}

/// Parecer 83 (B-N4b), pelo caminho de verdade (a API): o `Erro::Interno` chega à tela como frase simples, sem o
/// prefixo "Erro interno: …" nem o texto técnico; o detalhe vai só para o registro técnico (como o `Erro::Banco`,
/// G02). A frase não usa termo da lista `PROIBIDOS`.
#[test]
fn t021_o_erro_interno_chega_a_tela_como_frase_simples() {
    let pasta = std::env::temp_dir().join(format!(
        "rustinho-textos-interno-{}-{}",
        std::process::id(),
        crate::tempo::novo_id()
    ));
    std::fs::create_dir_all(&pasta).unwrap();
    let mut s = crate::Servico::abrir_para_teste(&pasta.join("rustinho.db"), false).unwrap();
    let chamar = |s: &mut crate::Servico, comando: &str, dados: serde_json::Value| -> serde_json::Value {
        let d = dados.to_string();
        serde_json::from_str(&crate::apoio_chave::chamar(crate::api::NAO_REPETIR, comando, &d, |x| {
            s.chamar(comando, x)
        }))
        .unwrap()
    };
    // Com a sessão aberta (sem ela, a resposta é o "Entre com seu usuário", e o erro interno nem acontece).
    let inicio = chamar(
        &mut s,
        "configurar_inicio",
        serde_json::json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
    );
    assert_eq!(inicio["ok"], true, "{inicio}");
    let comando = "comando_que_nao_existe_t021_interno";
    let r = chamar(&mut s, comando, serde_json::json!({}));
    assert_eq!(r["ok"], false, "{r}");
    let erro = r["erro"].as_str().unwrap_or_default();
    assert_eq!(erro, crate::erro::TEXTO_ERRO_INTERNO, "a tela recebeu: {erro}");
    assert!(!erro.contains("Erro interno") && !erro.contains(comando), "texto técnico na tela: {erro}");
    // O detalhe ficou no registro técnico (o comando e o texto de sempre).
    let detalhe = format!("{comando}: Erro interno: comando desconhecido: {comando}");
    assert_eq!(crate::registro::ler_teste_contagem(&detalhe), 1, "o detalhe não foi para o registro: {detalhe}");
    let minusculo = crate::erro::TEXTO_ERRO_INTERNO.to_lowercase();
    for p in PROIBIDOS {
        assert!(!minusculo.contains(p), "a frase do erro interno usa \"{p}\"");
    }
    let _ = std::fs::remove_dir_all(&pasta);
}

/// 010 (T022, P7; parecer 81 B-6 e emenda do 87, M-3): o QML não diz "pela chave". A pessoa no caixa não sabe o que é a
/// chave de um computador: a retirada é "por um gerente". Lista própria, só desses termos (a lista `PROIBIDOS` inteira
/// não serve ao QML, ver o topo). Compara em minúsculas e ignora as linhas de comentário (`//`).
const PROIBIDOS_NO_QML: &[&str] = &["pela chave", "chave dele"];

fn achados_no_qml(pasta: &Path) -> Vec<String> {
    let mut achados = vec![];
    let mut arquivos: Vec<PathBuf> = std::fs::read_dir(pasta)
        .expect("a pasta do QML abre")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "qml"))
        .collect();
    arquivos.sort();
    for arquivo in arquivos {
        let texto = std::fs::read_to_string(&arquivo).expect("o QML lê");
        for (n, linha) in texto.lines().enumerate() {
            if linha.trim_start().starts_with("//") {
                continue;
            }
            let minusculas = linha.to_lowercase();
            for termo in PROIBIDOS_NO_QML {
                if minusculas.contains(termo) {
                    achados.push(format!("{}:{}: {termo}", arquivo.display(), n + 1));
                }
            }
        }
    }
    achados
}

#[test]
fn t022_o_qml_nao_fala_pela_chave() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut achados = vec![];
    // As pastas de QML do programa (as de teste e a do instalador ficam de fora).
    for pasta in
        ["app/qml", "app/base", "app/qml_android", "android/rust/qml", "android/rust/base", "android/rust/qml_android"]
    {
        let p = raiz.join(pasta);
        assert!(p.is_dir(), "a pasta {} existe", p.display());
        achados.extend(achados_no_qml(&p));
    }
    assert!(achados.is_empty(), "o QML ainda diz:\n{}", achados.join("\n"));
}

#[test]
fn t022_a_varredura_do_qml_acha_o_termo() {
    // O próprio leitor: acha em maiúsculas e não acha em comentário.
    let pasta = std::env::temp_dir().join(format!("rustinho-t022-qml-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::write(pasta.join("A.qml"), "Text { text: \"Retirado PELA CHAVE\" }\n// pela chave dele\n").unwrap();
    let achados = achados_no_qml(&pasta);
    std::fs::remove_dir_all(&pasta).unwrap();
    assert_eq!(achados.len(), 1, "{achados:?}");
    assert!(achados[0].ends_with(":1: pela chave"), "{achados:?}");
}
