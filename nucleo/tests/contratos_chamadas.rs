//! Dev.3.3, passo 1.3 — contrato das chamadas das telas (C02, K04).
//!
//! - C02: o contrato antigo (`api.rs`) só conferia `Api.chamar("…")`. Aqui
//!   entram TODAS as formas com que as telas chamam o núcleo: `Api.chamar`,
//!   `Api.chamarDemorado`, `chamarGerente` e `chamarGerenteDemorado` (com
//!   qualquer prefixo: `janela.`, `tela.janela.`…). Cada nome tem de ser um
//!   comando que existe (`api::comandos()`). Trava: passa hoje.
//! - K04: as formas ERRADAS de chamar com a senha do gerente, que a tela
//!   publicada mostrou (H11, H12). Caracterização: falha em `4b253c6`
//!   apontando `SecaoBackup.qml:69`, `:81` e `TelaReceber.qml:865` (e as
//!   cópias do Android), até o passo 2.1.

use std::path::{Path, PathBuf};

const SOLICITAR: &str = "senhaGerenteDaAcao.solicitar(\"";
const FORMAS: &[&str] =
    &["Api.chamar(\"", "Api.chamarDemorado(\"", "chamarGerente(\"", "chamarGerenteDemorado(\"", SOLICITAR];

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// Os QML das telas (computador e Android), com o caminho relativo à raiz.
fn arquivos_qml() -> Vec<(String, String)> {
    let r = raiz();
    let mut lista = Vec::new();
    for pasta in
        ["app/qml", "app/qml_android", "app/base", "android/rust/qml", "android/rust/qml_android", "android/rust/base"]
    {
        let Ok(itens) = std::fs::read_dir(r.join(pasta)) else { continue };
        let mut nomes: Vec<_> =
            itens.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "qml")).collect();
        nomes.sort();
        for p in nomes {
            let texto = std::fs::read_to_string(&p).unwrap_or_default();
            lista.push((format!("{pasta}/{}", p.file_name().unwrap().to_string_lossy()), texto));
        }
    }
    lista
}

fn linha_de(texto: &str, pos: usize) -> usize {
    texto[..pos].matches('\n').count() + 1
}

/// (forma, comando, linha) de cada chamada ao núcleo no texto de uma tela.
/// `chamarGerente("` não é contado dentro de `chamarGerenteDemorado("` nem em
/// `Api.chamar("` dentro de `Api.chamarDemorado("` (as formas são exatas).
fn chamadas(texto: &str) -> Vec<(&'static str, String, usize)> {
    let mut v = Vec::new();
    for forma in FORMAS {
        let mut inicio = 0;
        while let Some(i) = texto[inicio..].find(forma) {
            let pos = inicio + i;
            let antes = texto[..pos].chars().last();
            // `chamarGerente(` precisa começar a palavra (não `xchamarGerente(`).
            let comeca = forma.starts_with("Api.") || !antes.is_some_and(|c| c.is_alphanumeric() || c == '_');
            let resto = &texto[pos + forma.len()..];
            if comeca {
                let nome: String = resto.chars().take_while(|c| *c != '"').collect();
                v.push((*forma, nome, linha_de(texto, pos)));
            }
            inicio = pos + forma.len();
        }
    }
    v
}

/// O segundo argumento de uma chamada (o texto até a vírgula seguinte no
/// nível de parênteses e chaves da chamada).
fn segundo_argumento(resto: &str) -> String {
    // `resto` começa logo depois do nome do comando e da aspa de fechamento.
    let mut nivel = 0i32;
    let mut arg = String::new();
    let mut comecou = false;
    for c in resto.chars() {
        if !comecou {
            if c == ',' {
                comecou = true;
            } else if c == ')' {
                return String::new();
            }
            continue;
        }
        match c {
            '(' | '{' | '[' => nivel += 1,
            ')' | '}' | ']' if nivel == 0 => break,
            ')' | '}' | ']' => nivel -= 1,
            ',' if nivel == 0 => break,
            _ => {}
        }
        arg.push(c);
    }
    arg.trim().to_string()
}

#[test]
fn chamadas_extraidas_de_todas_as_formas() {
    let t = "Api.chamar(\"a_x\", {})\nAPI\njanela.chamarGerente(\"b_y\", d, f)\n\
             Api.chamarDemorado(\"c_z\", {}, \"t\", f)\n tela.janela.chamarGerenteDemorado(\"d_w\", {}, \"t\", f)";
    let t = format!(
        r#"{t}
        senhaGerenteDaAcao.solicitar("e_v", dados, texto, pronto)
        outra.solicitar("nao_e_comando", dados)
        outra_senhaGerenteDaAcao.solicitar("tambem_nao", dados)"#
    );
    let nomes: Vec<String> = chamadas(&t).into_iter().map(|(_, n, _)| n).collect();
    for n in ["a_x", "b_y", "c_z", "d_w", "e_v"] {
        assert!(nomes.contains(&n.to_string()), "{n} não foi extraído: {nomes:?}");
    }
    assert_eq!(nomes.len(), 5, "nenhuma chamada contada duas vezes: {nomes:?}");
}

/// C02 — toda chamada das telas, em qualquer forma, usa um comando que existe.
#[test]
fn toda_chamada_das_telas_usa_comando_que_existe() {
    let comandos = rustinho_nucleo::api::comandos();
    let mut faltam = Vec::new();
    let mut total = 0;
    for (arq, texto) in arquivos_qml() {
        for (forma, nome, linha) in chamadas(&texto) {
            total += 1;
            if !comandos.contains(&nome.as_str()) {
                faltam.push(format!("{arq}:{linha} {forma}…{nome}"));
            }
        }
    }
    assert!(total > 200, "poucas chamadas achadas ({total}): o leitor dos QML quebrou?");
    assert!(faltam.is_empty(), "as telas chamam comandos que não existem: {faltam:#?}");
}

/// K04 — formas erradas de chamar com a senha do gerente:
/// 1. `chamarGerente`/`chamarGerenteDemorado` com uma FUNÇÃO no lugar dos
///    dados (o segundo argumento) — a resposta é descartada (H12);
/// 2. um diálogo de motivo que chama `acao(motivo)` com um argumento só e usa
///    o retorno na hora, numa tela em que as ações são `(m, pronto) => …`
///    (assíncronas, respondem pelo `pronto`) — o retorno é `undefined` (H11).
#[test]
fn chamadas_com_senha_do_gerente_na_forma_certa() {
    let mut erradas = Vec::new();
    for (arq, texto) in arquivos_qml() {
        for forma in ["chamarGerente(\"", "chamarGerenteDemorado(\"", SOLICITAR] {
            let mut inicio = 0;
            while let Some(i) = texto[inicio..].find(forma) {
                let pos = inicio + i;
                let depois_do_nome = &texto[pos + forma.len()..];
                let resto = &depois_do_nome[depois_do_nome.find('"').map(|x| x + 1).unwrap_or(0)..];
                let arg = segundo_argumento(resto);
                let e_funcao = arg.starts_with("function") || arg.contains("=>");
                if e_funcao {
                    erradas.push(format!("{arq}:{} função no lugar dos dados: {forma}…", linha_de(&texto, pos)));
                }
                inicio = pos + forma.len();
            }
        }
        if texto.contains("(m, pronto) =>") {
            let mut inicio = 0;
            while let Some(i) = texto[inicio..].find("= acao(") {
                let pos = inicio + i;
                let args = &texto[pos + "= acao(".len()..];
                let fim = args.find(')').unwrap_or(0);
                if !args[..fim].contains(',') {
                    erradas.push(format!(
                        "{arq}:{} diálogo de motivo usa o retorno de acao(…) sem o `pronto`",
                        linha_de(&texto, pos)
                    ));
                }
                inicio = pos + 1;
            }
        }
    }
    assert!(erradas.is_empty(), "chamadas com a senha do gerente na forma errada: {erradas:#?}");
}

/// Separa os nomes e operadores do trecho QML. Ignora comentários e o texto entre aspas.
fn tokens_do_pedido(mut s: &str) -> Vec<&str> {
    let mut partes = Vec::new();
    while let Some(c) = s.chars().next() {
        if c.is_whitespace() {
            s = s.trim_start();
        } else if s.starts_with("//") {
            s = s.split_once('\n').map_or("", |(_, resto)| resto);
        } else if s.starts_with("/*") {
            s = s.split_once("*/").map_or("", |(_, resto)| resto);
        } else if matches!(c, '"' | '\'') {
            let mut chars = s[1..].chars();
            while let Some(t) = chars.next() {
                if t == c {
                    break;
                }
                if t == '\\' {
                    chars.next();
                }
            }
            partes.push("literal");
            s = chars.as_str();
        } else {
            let nome = |t: char| t.is_alphanumeric() || matches!(t, '_' | '$');
            let n = if nome(c) { s.find(|t| !nome(t)).unwrap_or(s.len()) } else { c.len_utf8() };
            partes.push(&s[..n]);
            s = &s[n..];
        }
    }
    partes
}

/// Em Configurações o comando só é enviado depois que o gerente confirma.
fn solicita_em_tarefa(texto: &str) -> bool {
    let Some((_, trecho)) = texto.split_once("id: senhaGerenteDaAcao") else { return false };
    let partes = tokens_do_pedido(trecho);
    let Some(inicio) = partes.windows(4).position(|t| t == ["function", "confirmar", "(", ")"]) else { return false };
    let (pedido, trecho) = partes.split_at(inicio);
    let Some(fim) = trecho.windows(2).position(|t| t == ["onClosed", ":"]) else { return false };
    let confirmacao = &trecho[..fim];
    let envio = ["Api", ".", "chamarDemorado", "(", "comandoPedido", ",", "dadosPedido", ",", "textoPedido", ","];
    let permitidas = |tokens: &[&str], nomes: &[&str]| {
        tokens.iter().enumerate().filter(|(_, t)| **t == "Api").all(|(i, _)| {
            tokens.get(i + 1) == Some(&".")
                && tokens.get(i + 2).is_some_and(|n| nomes.contains(n))
                && tokens.get(i + 3) == Some(&"(")
        })
    };
    pedido.windows(5).any(|t| t == ["senhaGerenteDaAcao", ".", "comando", "=", "comando"])
        && permitidas(pedido, &["comChave"])
        && confirmacao.windows(4).any(|t| t == ["const", "comandoPedido", "=", "comando"])
        && permitidas(confirmacao, &["comGerenteEscolhido", "gerentesParaEscolher", "chamarDemorado"])
        && confirmacao.iter().filter(|t| **t == "chamarDemorado").count() == 1
        && confirmacao.windows(envio.len()).any(|t| t == envio)
}

#[test]
fn o_pedido_do_gerente_so_conta_se_a_confirmacao_usar_tarefa() {
    let tela = std::fs::read_to_string(raiz().join("app/qml/TelaConfiguracoes.qml")).unwrap();
    assert!(solicita_em_tarefa(&tela));
    let envio = "Api.chamarDemorado(comandoPedido";
    for chamada in ["Api.chamar (comandoPedido, dadosPedido)", "Api /* pedido */ . chamar\n(comandoPedido, {})"] {
        let duplicada = tela.replacen(envio, &format!("{chamada}\n{envio}"), 1);
        assert!(!solicita_em_tarefa(&duplicada), "Também despachou na janela: {chamada}");
    }
    assert!(!solicita_em_tarefa(&tela.replacen(envio, &format!("// {envio}"), 1)));
    assert!(!solicita_em_tarefa(&tela.replace("Api.chamarDemorado(comandoPedido", "Api.chamar(comandoPedido")));
    assert!(!solicita_em_tarefa(&tela.replace("const comandoPedido = comando", "const comandoPedido = outro")));
}

/// T012/T013 (DT-P4-30, N-16): os comandos que abrem a identidade deste computador
/// (um Argon2 e o cofre de senhas do sistema, até alguns segundos) ou que esperam
/// a rede só são chamados pelas telas pelo caminho demorado (numa tarefa à parte,
/// com a espera na tela): nunca na linha da janela.
#[test]
fn identidade_do_caixa_so_pelo_caminho_demorado() {
    const ABREM_A_IDENTIDADE: &[&str] = &[
        "p4_identidade",
        "p4_gerar_convite",
        "p4_juntar_com_convite",
        "p4_aprovar_este_caixa",
        "p4_gerar_identidade_nova",
        "caixa_retirar",
        // T009b P3 (parecer 89, M4): criar a loja deriva as chaves da loja e da conta do primeiro gerente.
        "configurar_inicio",
    ];
    let mut na_linha_da_janela = Vec::new();
    let mut demoradas = std::collections::BTreeSet::new();
    for (arq, texto) in arquivos_qml() {
        for (forma, nome, linha) in chamadas(&texto) {
            if !ABREM_A_IDENTIDADE.contains(&nome.as_str()) {
                continue;
            }
            // O `solicitar` serve só na tela cujo próprio diálogo manda o pedido pelo caminho demorado (a cópia do Android
            // tem o dela). Que cada comando é chamado por alguma tela, quem prova é a do computador.
            if forma.contains("Demorado") || forma == SOLICITAR && solicita_em_tarefa(&texto) {
                if arq.starts_with("app/") {
                    demoradas.insert(nome);
                }
            } else {
                na_linha_da_janela.push(format!("{arq}:{linha} {forma}…{nome}"));
            }
        }
    }
    for &nome in ABREM_A_IDENTIDADE {
        assert!(demoradas.contains(nome), "faltou chamada demorada para {nome}");
    }
    assert!(na_linha_da_janela.is_empty(), "abrem a identidade na linha da janela: {na_linha_da_janela:#?}");
}
