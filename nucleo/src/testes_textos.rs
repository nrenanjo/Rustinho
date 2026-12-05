//! 010 (T021, P1; desenho A B-9 e B-22): os textos que chegam à tela não usam termos técnicos.
//!
//! O teste lê o código do núcleo e confere toda constante `TEXTO_*` de texto (`pub const TEXTO_X: &str = "…";`, ou
//! `&'static str`). Um texto novo entra sozinho na conferência. Quem precisa de um termo da lista (um texto que nunca
//! chega à tela) entra na lista `FORA_DA_TELA`, com o motivo.
//!
//! **Limites (parecer 81, B-6):** só as constantes `TEXTO_*` do `nucleo/src`. Ficam de fora, e chegam à tela: os
//! textos escritos direto no `Erro::validacao`/`Erro::campo`, os do QML e os de `base/src/erro.rs` (o
//! `TEXTO_ERRO_DO_BANCO` e o prefixo "Erro interno: …" do `Erro::Interno`, que espera o conserto em `base/src/erro.rs`).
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
