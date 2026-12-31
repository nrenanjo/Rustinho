//! 010 (T021, P1; desenho A B-9 e B-22): os textos que chegam à tela não usam termos técnicos.
//!
//! O teste lê o código do núcleo e confere toda constante `TEXTO_*` de texto (`pub const TEXTO_X: &str = "…";`, ou
//! `&'static str`). Um texto novo entra sozinho na conferência. Quem precisa de um termo da lista (um texto que nunca
//! chega à tela) entra na lista `FORA_DA_TELA`, com o motivo.
//!
//! A T021 confere as constantes. A G4 também lê os textos do QML do computador, inclusive fora de `avisar`.
//! Textos montados com variáveis ainda precisam de revisão na tela.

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
    // T023 (plano §3.2) mantém as expressões sobre anulação. O convite tem um botão "Anular".
    "anular a conta",
    "anulação da conta",
    "anular uma ação",
    "sucessor",
    // T023 (parecer 111, M-3; 117, M-4): culpa a pessoa e não ajuda. "banco" e "mexido" soltos não entram: pegariam
    // textos bons (`TEXTO_ANTES_DA_BETA`, `TEXTO_SEM_O_REGISTRO_DA_LOJA`, `TEXTO_SEM_IDENTIDADE_DA_LOJA`).
    "mexido por fora",
];

/// Constantes que não chegam à tela, com o motivo (parecer 81, B-6: o `TEXTO_SO_ACRESCIMO` não usa termo da lista).
/// A guarda `t023_as_constantes_fora_da_tela_nao_chegam_a_tela` confere que nenhuma é usada pelo serviço, pela ponte
/// ou pelo QML.
const FORA_DA_TELA: &[(&str, &str)] =
    &[("TEXTO_TETO_SAIDAS", "só vai ao registro técnico quando o limite defensivo do cálculo dispara")];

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

/// Parecer 111, M-3 (T023): o texto da loja ilegível não fala de "banco" nem de "mexido" (palavra técnica que culpa a
/// pessoa), e diz o que fazer.
#[test]
fn t023_o_registro_da_loja_ilegivel_sem_banco_nem_mexido() {
    let t = crate::troca::protocolo4::guardado::TEXTO_REGISTRO_DA_LOJA_ILEGIVEL.to_lowercase();
    assert!(!t.contains("banco") && !t.contains("mexido"), "{t}");
    assert!(t.contains("restaure uma cópia de segurança"), "{t}");
}

/// T023 (parecer 109, B-1; parecer 117, B-2): os literais do `avisos.rs` (textos de `format!`, que a varredura dos
/// `TEXTO_*` não vê) não falam em "senha da rede". Os comentários não contam.
#[test]
fn t023_os_avisos_sem_a_senha_da_rede() {
    let texto = std::fs::read_to_string(raiz().join("nucleo/src/servico/avisos.rs")).expect("o avisos.rs abre");
    let achados: Vec<String> = texto
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim_start().starts_with("//") && l.to_lowercase().contains("senha da rede"))
        .map(|(i, l)| format!("avisos.rs:{}: {}", i + 1, l.trim()))
        .collect();
    assert!(achados.is_empty(), "{}", achados.join("\n"));
}

/// T023 (parecer 109, M-1; plano §6.2; parecer 117, B-2): o manual, o README e o LEIA-ME do portátil ensinam a entrada
/// pelo convite. "senha da rede" só fica nas linhas de histórico do manual, marcadas com `<!-- histórico -->`.
///
/// Parecer 119 N-1: também o roteiro que vai no ZIP do Windows como `ROTEIRO-DE-TESTE.txt`. Parecer 121 M-6: também
/// as outras formas ("chave da rede", "senha/chave", "ligada e com senha"). Parecer 119 N-10: só a frase exata das
/// notas fica isenta, não qualquer linha com "não existe mais".
#[test]
fn t023_os_documentos_sem_a_senha_da_rede() {
    const TERMOS: &[&str] = &["senha da rede", "chave da rede", "senha/chave", "e com senha"];
    const A_NOTA_QUE_DIZ_QUE_ACABOU: &str = "não existe mais \"senha da rede\".";
    let mut achados = vec![];
    for arq in [
        "MANUAL.md",
        "README.md",
        "instalador/portatil/LEIA-ME.txt",
        "instalador/portatil/NOTAS-DA-VERSAO.md",
        "docs/ROTEIRO-linux-completo.md",
    ] {
        let texto = std::fs::read_to_string(raiz().join(arq)).expect("o documento abre");
        for (i, l) in texto.lines().enumerate() {
            if l.contains("<!-- histórico -->") {
                continue;
            }
            let l = l.to_lowercase().replace(A_NOTA_QUE_DIZ_QUE_ACABOU, "");
            if let Some(t) = TERMOS.iter().find(|t| l.contains(*t)) {
                achados.push(format!("{arq}:{} ({t})", i + 1));
            }
        }
    }
    assert!(achados.is_empty(), "a rede com senha fora do histórico: {}", achados.join(", "));
}

/// Parecer 119 N-12 (T023): um texto do núcleo que manda usar um botão pelo nome (`use "…"`) cita um botão que existe
/// nas telas, com o nome exato.
#[test]
fn t023_o_botao_citado_existe_na_tela() {
    let marca: Vec<char> = "use \\\"".chars().collect();
    let telas: String = qmls("app/qml").iter().map(|f| f.texto.iter().collect::<String>()).collect();
    let mut citados = vec![];
    let mut faltam = vec![];
    for f in fontes_do_nucleo() {
        let s = &f.texto;
        let mut i = 0;
        while i + marca.len() <= s.len() {
            if s[i..i + marca.len()] == marca[..] {
                let ini = i + marca.len();
                let mut fim = ini;
                while fim < s.len() && s[fim] != '\\' {
                    fim += 1;
                }
                let nome: String = s[ini..fim].iter().collect();
                if !telas.contains(&format!("\"{nome}\"")) {
                    faltam.push(format!("{}:{}: {nome}", f.arquivo, linha(f, i)));
                }
                citados.push(nome);
                i = fim;
            }
            i += 1;
        }
    }
    assert!(!citados.is_empty(), "a busca não achou nenhum texto que cita um botão");
    assert!(faltam.is_empty(), "botões citados que não existem nas telas: {}", faltam.join(", "));
}

/// Os textos do núcleo e dos documentos de quem usa que citam `lugar` ("Configurações › …"), com qualquer das setas.
fn mandam_a(lugar: &str, documentos: &[&str]) -> Vec<String> {
    let liso = |t: &str| {
        let t = t.replace('→', "›").replace(" > ", " › ").replace('\\', " ");
        t.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let mut achados = vec![];
    for f in fontes_do_nucleo() {
        if liso(&f.texto.iter().collect::<String>()).contains(lugar) {
            achados.push(f.arquivo.to_string());
        }
    }
    for arq in documentos {
        if liso(&std::fs::read_to_string(raiz().join(arq)).expect("o documento abre")).contains(lugar) {
            achados.push(arq.to_string());
        }
    }
    achados
}

/// Os caixas ficam em Configurações › Simultaneidade › Caixas. Nenhum texto do núcleo, do manual, do README ou do LEIA-ME
/// manda ao lugar antigo, que não existe mais.
#[test]
fn nenhum_texto_manda_ao_lugar_antigo_dos_caixas() {
    let antigo = ["Configurações › ", "Caixas da loja"].concat();
    let achados = mandam_a(&antigo, &["MANUAL.md", "README.md", "instalador/portatil/LEIA-ME.txt"]);
    assert!(achados.is_empty(), "mandam a um lugar que não existe: {}", achados.join(", "));
}

/// O backup fica em Configurações › Simultaneidade › Backup (`TelaConfiguracoes.qml`). Nenhum texto do núcleo, do manual,
/// do README ou do LEIA-ME manda ao lugar antigo, nem ao caminho invertido.
#[test]
fn nenhum_texto_manda_ao_lugar_antigo_do_backup() {
    let documentos = ["MANUAL.md", "README.md", "instalador/portatil/LEIA-ME.txt"];
    for antigo in [["Configurações › ", "Backup"].concat(), ["Backup › ", "Simultaneidade"].concat()] {
        let achados = mandam_a(&antigo, &documentos);
        assert!(achados.is_empty(), "mandam a “{antigo}”, que não existe: {}", achados.join(", "));
    }
}

/// As Duplicatas saíram de Simultaneidade: ficam em Assistente de XML › Duplicatas (`TelaDuplicatas.qml`), junto dos
/// códigos das peças, que eram uma pílula do Gerente; e "Caixas da loja" é um quadro de Configurações › Simultaneidade ›
/// Caixas. Nenhum texto cita os lugares de antes.
#[test]
fn nenhum_texto_manda_ao_lugar_antigo_das_duplicatas_dos_codigos_nem_a_caixas_da_loja() {
    let tela = std::fs::read_to_string(raiz().join("app/qml/TelaDuplicatas.qml")).expect("a tela abre");
    for nome in ["sobretitulo: \"Assistente de XML\"", "titulo: \"Duplicatas\"", "titulo: \"Códigos das peças\""] {
        assert!(tela.contains(nome), "{nome}");
    }
    let documentos = ["MANUAL.md", "README.md", "instalador/portatil/LEIA-ME.txt"];
    for (lugar, parte) in [
        ("Simultaneidade › ", "Duplicatas"),
        ("Simultaneidade › ", "Diferenças"),
        ("em \"", "Caixas da loja\""),
        ("Gerente › ", "Códigos"),
        ("em vermelho no ", "Gerente"),
    ] {
        let antigo = [lugar, parte].concat();
        let achados = mandam_a(&antigo, &documentos);
        assert!(achados.is_empty(), "citam “{antigo}”, o lugar de antes: {}", achados.join(", "));
    }
}

#[test]
fn respostas_dono_caminho_do_assistente_e_acerto_do_cheque() {
    let manual = std::fs::read_to_string(raiz().join("MANUAL.md")).unwrap();
    assert!(manual.contains("**Início › Assistente de XML**"));
    assert!(manual.contains("**Cheque recusado.**"));
    let tela = std::fs::read_to_string(raiz().join("app/qml/TelaPendenciasXml.qml")).unwrap();
    assert!(tela.contains(r#"nomeNaNavegacao: "Assistente de XML""#));
}

/// O manual lista as pílulas de Configurações com os nomes e na ordem da tela.
#[test]
fn o_manual_lista_as_pilulas_das_configuracoes() {
    let tela = std::fs::read_to_string(raiz().join("app/qml/TelaConfiguracoes.qml")).expect("a tela abre");
    let modelo = tela.split_once("\"Partes das Configurações\"").expect("as pílulas").1.split_once(']').unwrap().0;
    let nomes: Vec<_> =
        modelo.split("nome: \"").skip(1).map(|p| format!("**{}**", p.split('"').next().unwrap())).collect();
    assert!(nomes.len() > 5, "{nomes:?}");
    let (fim, comeco) = nomes.split_last().unwrap();
    let lista = format!("- **Configurações** em pílulas: {} e {fim}.", comeco.join(", "));
    let manual = std::fs::read_to_string(raiz().join("MANUAL.md")).expect("o manual abre");
    assert!(manual.contains(&lista), "o manual devia dizer: {lista}");
}

/// T023 (119 N-4): o Windows da Beta é o ZIP portátil. As notas e o README dão as portas dele (as do portátil, não
/// as do instalado) e avisam que ele só troca dados com outro portátil.
#[test]
fn t023_as_notas_dao_as_portas_do_portatil() {
    use crate::dados::portatil::{PORTA_TCP, PORTA_UDP};
    let portas = format!("portas {PORTA_TCP} e {PORTA_UDP}");
    for arq in ["instalador/portatil/NOTAS-DA-VERSAO.md", "README.md"] {
        let texto = std::fs::read_to_string(raiz().join(arq)).expect("o arquivo abre");
        assert!(texto.contains(&portas), "{arq} sem as {portas}");
        assert!(texto.contains("só com outro Rustinho portátil"), "{arq} sem o aviso do portátil");
        assert!(!texto.contains(&format!("portas {} e", crate::sync::PORTA_TCP)), "{arq} com as portas do instalado");
    }
}

/// Parecer 119 N-1 (T023): o roteiro antigo (da senha da rede) não vai mais no ZIP portátil, e o LEIA-ME não manda
/// segui-lo.
#[test]
fn t023_o_zip_portatil_sem_o_roteiro_antigo() {
    let mut achados = vec![];
    for arq in
        [".github/workflows/validar.yml", ".github/workflows/validar-windows.yml", "instalador/portatil/LEIA-ME.txt"]
    {
        let texto = std::fs::read_to_string(raiz().join(arq)).expect("o arquivo abre");
        for (i, l) in texto.lines().enumerate() {
            if l.contains("ROTEIRO-DE-TESTE") || l.contains("ROTEIRO-linux-completo") || l.contains("do roteiro") {
                achados.push(format!("{arq}:{}", i + 1));
            }
        }
    }
    assert!(achados.is_empty(), "o ZIP ainda leva ou cita o roteiro antigo: {}", achados.join(", "));
}

/// T023 (plano §2, 111 B-4; parecer 117, B-5): os limites de aprovação dizem o próximo passo, também a quem é o único
/// gerente (o suporte), no modelo do `TEXTO_TETO_APROVAR_ESTE`.
#[test]
fn t023_os_limites_de_aprovacao_dizem_o_proximo_passo() {
    use crate::troca::protocolo4::{ingresso, registro_plano, retirada};
    for t in
        [registro_plano::TEXTO_LIMITE_DE_APROVACOES, ingresso::TEXTO_TETO_AO_GERAR, retirada::TEXTO_TETO_APROVAR_ESTE]
    {
        assert!(t.contains("fale com o suporte do Rustinho"), "sem o próximo passo: {t}");
    }
    assert!(registro_plano::TEXTO_LIMITE_DE_APROVACOES.contains("continuam funcionando"));
}

/// T023 (plano §3.2, item 2; parecer 110, M-2): uma constante de `FORA_DA_TELA` não pode ser usada pelo código que
/// chega à tela: a ponte (`app/src`), o serviço (`nucleo/src/servico`) e o QML. Devolve os usos achados.
fn usos_fora_da_tela(nomes: &[&str], fontes: &[&Fonte]) -> Vec<String> {
    let mut usos = vec![];
    for f in fontes {
        let s = &f.mascara;
        for nome in nomes {
            let p: Vec<char> = nome.chars().collect();
            let mut i = 0;
            while i + p.len() <= s.len() {
                let antes_ok = i == 0 || !(s[i - 1].is_alphanumeric() || s[i - 1] == '_');
                let depois_ok = i + p.len() == s.len() || !(s[i + p.len()].is_alphanumeric() || s[i + p.len()] == '_');
                if s[i..i + p.len()] == p[..] && antes_ok && depois_ok {
                    usos.push(format!("{}:{}: {nome}", f.arquivo, linha(f, i)));
                }
                i += 1;
            }
        }
    }
    usos
}

#[test]
fn t023_as_constantes_fora_da_tela_nao_chegam_a_tela() {
    let nomes: Vec<&str> = FORA_DA_TELA.iter().map(|(n, _)| *n).collect();
    let mut fontes: Vec<&Fonte> =
        fontes_do_nucleo().iter().filter(|f| f.arquivo.contains("nucleo/src/servico/")).collect();
    fontes.extend(fontes_da_ponte().iter());
    let qml: Vec<Fonte> =
        ["app/qml", "app/base", "android/rust/qml", "android/rust/base"].iter().flat_map(|p| qmls(p)).collect();
    fontes.extend(qml.iter());
    assert!(fontes.iter().any(|f| f.arquivo.ends_with("servico/api.rs")), "o serviço foi lido");
    let usos = usos_fora_da_tela(&nomes, &fontes);
    assert!(usos.is_empty(), "constantes de FORA_DA_TELA usadas no caminho da tela:\n{}", usos.join("\n"));
}

#[test]
fn t023_a_guarda_de_fora_da_tela_acha_o_uso() {
    // O caso sintético: uma constante listada, usada por um texto de tela (no serviço), é pega; o mesmo nome dentro de
    // um texto ou de um comentário, ou como parte de outro nome, não.
    let f = fonte_rust(
        "nucleo/src/servico/canario.rs",
        "fn t() -> Erro { Erro::validacao(TEXTO_SO_DA_FASE_C) }\n// TEXTO_SO_DA_FASE_C\nconst X: &str = \"TEXTO_SO_DA_FASE_C\";\nconst TEXTO_SO_DA_FASE_C_2: u8 = 0;\n",
    );
    let usos = usos_fora_da_tela(&["TEXTO_SO_DA_FASE_C"], &[&f]);
    assert_eq!(usos, vec!["nucleo/src/servico/canario.rs:1: TEXTO_SO_DA_FASE_C".to_string()]);
}

/// Parecer 113, M-1, e 117, M-1 (T023): nesta Beta o código de recuperação só abre (restaura) uma cópia de
/// segurança. Um texto do núcleo que o cita fora disso promete um caminho que não existe (por exemplo, "se ele esqueceu,
/// ele usa o código de recuperação"). Só as constantes da cópia podem citá-lo. 017 (T007): e a que aparece junto do
/// primeiro código de um gerente, porque agora ele também deixa entrar (`entrar_com_codigo`).
const CODIGO_SO_NA_COPIA: &[&str] =
    &["TEXTO_SENHA_DA_COPIA_ERRADA", "TEXTO_DIGITE_A_SENHA_DA_COPIA", "TEXTO_PRIMEIRO_CODIGO"];

#[test]
fn t023_o_codigo_de_recuperacao_so_nos_textos_da_copia() {
    let textos = textos_do_codigo();
    let ruins: Vec<String> = textos
        .iter()
        .filter(|(_, nome, texto)| {
            texto.to_lowercase().contains("código de recuperação") && !CODIGO_SO_NA_COPIA.contains(&nome.as_str())
        })
        .map(|(arq, nome, texto)| format!("{arq}: {nome}: {texto}"))
        .collect();
    assert!(ruins.is_empty(), "textos que prometem o código de recuperação fora da cópia:\n{}", ruins.join("\n"));
    for nome in CODIGO_SO_NA_COPIA {
        assert!(textos.iter().any(|(_, n, _)| n == nome), "{nome} não existe mais: tire da lista CODIGO_SO_NA_COPIA");
    }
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
///
/// T023 (plano §3.2) também cobre os restos do "primeiro caixa" e os usos de "código de recuperação" fora de
/// `EXCECOES_NO_QML`. "anular" solto não entra (o botão "Anular" do convite é legítimo).
const PROIBIDOS_NO_QML: &[&str] = &[
    "pela chave",
    "chave dele",
    "anular a conta",
    "anulação da conta",
    "anular uma ação",
    "primeiro caixa da loja",
    "primeiro caixa dela",
    "código de recuperação",
];

/// T023 (parecer 117, M-1): onde um termo de `PROIBIDOS_NO_QML` é legítimo, por arquivo: (arquivo, termo, quantas
/// vezes, motivo). Um uso a mais (ou a menos) no arquivo reprova: a lista acompanha o QML.
///
/// 017 (T000, v2.2, item 9). A T012 inclui as exceções de "código de recuperação" com as contagens do QML pronto.
/// - `JanelaEsqueciASenha.qml` pede o código para o gerente definir uma senha nova.
/// - `TelaConfiguracoes.qml` oferece "Gerar código novo" em "Minha senha" para o gerente renovar o próprio código.
const EXCECOES_NO_QML: &[(&str, &str, usize, &str)] = &[
    (
        "Main.qml",
        "código de recuperação",
        2,
        "o painel que entrega o código a quem criou a loja e a pergunta \"Você anotou o código de recuperação?\"",
    ),
    ("TelaBoasVindas.qml", "código de recuperação", 2, "restaurar a cópia de segurança com o código"),
    ("SecaoBackup.qml", "código de recuperação", 1, "abrir uma cópia pela seção de backup"),
    ("JanelaEsqueciASenha.qml", "código de recuperação", 2, "explicação e campo do código na entrada"),
    ("SaidasDeGerente.qml", "código de recuperação", 1, "avisar se o novo código deixou de valer"),
    ("TelaConfiguracoes.qml", "código de recuperação", 1, "explicar a troca do código em Minha senha"),
    // 13/12 (a37r): o MatrizQr entrou na T022 (dcea4652) sem a exceção, e a bateria inteira do núcleo reprovou.
    (
        "MatrizQr.qml",
        "código de recuperação",
        1,
        "o nome acessível do QR que leva o mesmo código, no painel que o entrega a quem criou a loja",
    ),
];

/// O texto do QML com as linhas de comentário (`//`) em branco e as concatenações de literais (`"…" + "…"`, também
/// partidas em linhas) juntas, em minúsculas, com a linha de origem de cada caractere. Sem a junção, "pela " + "chave"
/// escaparia (plano §3.2, item 3).
fn qml_juntado(texto: &str) -> (Vec<char>, Vec<usize>) {
    let (mut c, mut l) = (vec![], vec![]);
    for (n, linha) in texto.lines().enumerate() {
        if !linha.trim_start().starts_with("//") {
            for x in linha.chars() {
                c.push(x.to_lowercase().next().unwrap_or(x));
                l.push(n + 1);
            }
        }
        c.push('\n');
        l.push(n + 1);
    }
    let (mut s, mut ls) = (vec![], vec![]);
    let mut i = 0;
    while i < c.len() {
        if c[i] == '"' {
            let mut j = i + 1;
            while j < c.len() && c[j].is_whitespace() {
                j += 1;
            }
            if c.get(j) == Some(&'+') {
                let mut k = j + 1;
                while k < c.len() && c[k].is_whitespace() {
                    k += 1;
                }
                if c.get(k) == Some(&'"') {
                    i = k + 1;
                    continue;
                }
            }
        }
        s.push(c[i]);
        ls.push(l[i]);
        i += 1;
    }
    (s, ls)
}

/// Os termos de `PROIBIDOS_NO_QML` num texto de QML: (linha, termo).
fn termos_no_qml(texto: &str) -> Vec<(usize, &'static str)> {
    let (s, linhas) = qml_juntado(texto);
    let mut achados = vec![];
    for termo in PROIBIDOS_NO_QML {
        let p: Vec<char> = termo.chars().collect();
        let mut i = 0;
        while i + p.len() <= s.len() {
            if s[i..i + p.len()] == p[..] {
                achados.push((linhas[i], *termo));
            }
            i += 1;
        }
    }
    achados.sort();
    achados
}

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
        let nome = arquivo.file_name().unwrap().to_string_lossy().into_owned();
        let termos = termos_no_qml(&texto);
        for (n, termo) in &termos {
            let quantas = termos.iter().filter(|(_, t)| t == termo).count();
            if EXCECOES_NO_QML.iter().any(|(a, t, q, _)| *a == nome && t == termo && *q == quantas) {
                continue;
            }
            achados.push(format!("{}:{}: {termo}", arquivo.display(), n));
        }
    }
    achados
}

#[test]
fn t012_textos_de_recuperacao_no_computador() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app");
    let pastas = [raiz.join("qml"), raiz.join("base")];
    let achados: Vec<_> = pastas.iter().flat_map(|p| achados_no_qml(p)).collect();
    assert!(achados.is_empty(), "Rever as ocorrências na interface: {achados:#?}");
    // Também acusar uma exceção que deixou de ter qualquer ocorrência.
    for &(arquivo, termo, esperadas, motivo) in EXCECOES_NO_QML {
        let caminho = pastas.iter().map(|p| p.join(arquivo)).find(|p| p.is_file()).expect(arquivo);
        let texto = std::fs::read_to_string(caminho).unwrap();
        let total = termos_no_qml(&texto).iter().filter(|(_, t)| *t == termo).count();
        assert_eq!(total, esperadas, "{arquivo}, {termo}, {motivo}");
    }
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

/// 017 (T011; M-7): palavras do núcleo que a pessoa não precisa conhecer também não aparecem nas telas do computador: lá, são
/// "permissões de criar gerentes" e "quem vai cuidar da loja". Só ficam os nomes dos comandos (`vagas_passar`…).
fn palavras_do_nucleo_no_qml(texto: &str) -> Vec<(usize, String)> {
    const COMANDOS: &[&str] = &["vagas_ofertas", "vagas_passar", "vagas_aceitar"];
    let (s, linhas) = qml_juntado(texto);
    let mut achados = vec![];
    let mut i = 0;
    while i < s.len() {
        let mut j = i;
        while j < s.len() && (s[j].is_alphanumeric() || s[j] == '_') {
            j += 1;
        }
        let palavra: String = s[i..j].iter().collect();
        if (palavra.starts_with("vaga") || palavra.starts_with("sucessor")) && !COMANDOS.contains(&palavra.as_str()) {
            achados.push((linhas[i], palavra));
        }
        i = j.max(i + 1);
    }
    achados
}

#[test]
fn t017_o_qml_nao_fala_em_vagas_nem_em_sucessor() {
    assert_eq!(
        palavras_do_nucleo_no_qml("// vagas\nText { text: \"5 vagas\" }\nx(\"vagas_passar\", \"o sucessor\")"),
        vec![(2, "vagas".to_string()), (3, "sucessor".to_string())]
    );
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for pasta in ["app/qml", "app/base"] {
        for e in std::fs::read_dir(raiz.join(pasta)).expect("a pasta do QML abre") {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "qml") {
                let achados = palavras_do_nucleo_no_qml(&std::fs::read_to_string(&p).unwrap());
                assert!(achados.is_empty(), "{}: {achados:?}", p.display());
            }
        }
    }
}

/// 017 (T011; desenho v2 §1.3.7): os textos que mandam a pessoa a "Minha conta" apontam para um lugar que existe, com os dois
/// botões que eles citam, e nenhum diz que "nesta versão" não dá para sair.
#[test]
fn t017_os_textos_levam_a_minha_conta_que_existe() {
    use crate::servico::api::{TEXTO_DESATIVAR_A_SI, TEXTO_REBAIXAR_A_SI};
    use crate::troca::protocolo4::contas::TEXTO_SEM_MUDANCAS;
    for texto in [TEXTO_REBAIXAR_A_SI, TEXTO_DESATIVAR_A_SI, TEXTO_SEM_MUDANCAS] {
        assert!(texto.contains("\"Minha conta\"") && !texto.to_lowercase().contains("nesta versão"), "{texto}");
    }
    assert!(TEXTO_SEM_MUDANCAS.contains("deixar de ser gerente ou sair da loja"));
    let qml = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/qml/TelaConfiguracoes.qml");
    let qml = std::fs::read_to_string(qml).unwrap();
    for trecho in ["titulo: \"Minha conta\"", "text: \"Deixar de ser gerente\"", "text: \"Sair da loja\""] {
        assert_eq!(qml.matches(trecho).count(), 1, "{trecho}");
    }
}

/// T023 (plano §3.2, item 3) confere a linha onde cada termo começa. Só "pela chave" atravessa a junção.
#[test]
fn t023_a_varredura_do_qml_junta_as_concatenacoes() {
    let qml = "Item {\n    Text { text: \"Retirado pela \" +\n        \"chave dele.\" }\n}\n";
    assert_eq!(termos_no_qml(qml), vec![(2, "pela chave"), (3, "chave dele")]);
    // Sem o `+` entre os dois, não é uma frase só.
    assert!(termos_no_qml("Text { text: \"pela \"; x: \"chave\" }").is_empty());
}

/// T023 (parecer 117, M-1): a exceção vale por arquivo e pela contagem; um uso novo no mesmo arquivo reprova, e o
/// termo noutro arquivo também.
#[test]
fn t023_as_excecoes_do_qml_contam() {
    let pasta =
        std::env::temp_dir().join(format!("rustinho-t023-qml-{}-{}", std::process::id(), crate::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let dois = "Text { text: \"Código de recuperação\" }\nText { text: \"o código de recuperação\" }\n";
    std::fs::write(pasta.join("TelaBoasVindas.qml"), dois).unwrap();
    std::fs::write(pasta.join("TelaUsuarios.qml"), "Text { text: \"use o código de recuperação\" }\n").unwrap();
    let achados = achados_no_qml(&pasta);
    assert_eq!(achados.len(), 1, "{achados:?}");
    assert!(achados[0].contains("TelaUsuarios.qml:1: código de recuperação"), "{achados:?}");
    std::fs::write(pasta.join("TelaBoasVindas.qml"), format!("{dois}Text {{ text: \"e o código de recuperação\" }}\n"))
        .unwrap();
    assert_eq!(achados_no_qml(&pasta).len(), 4, "um uso a mais na TelaBoasVindas reprova os três");
    std::fs::remove_dir_all(&pasta).unwrap();
}

// =====================================================================================================================
// 010 (T024b, `plano_T024b.md` v2 §4): a guarda G1 a G6, as três listas e os testes de fonte do `Main.qml` (A13 a A16).
//
// O leitor de fonte troca o conteúdo das strings, dos chars e dos comentários por espaço (a "máscara", com as quebras
// de linha e as aspas mantidas) e tira só cada item depois de um `#[cfg(test)]`, até a chave que o fecha ou o `;`.
// Nunca corta o arquivo no primeiro `#[cfg(test)]` (o erro do leitor do P0). Os arquivos de teste ficam de fora.
// =====================================================================================================================

/// Termos que a tela nunca mostra (G2 e G4; comparados em minúsculas).
const TERMOS_TECNICOS: &[&str] = &["os error", "constraint", "permission denied", "erro interno", "no such file"];
/// G1: os nomes que, numa marca de `format!` (`{e}`, `{e:?}`) ou como argumento de um `{}`, levam o texto do sistema.
const MARCAS_G1: &[&str] = &["e", "erro", "err", "motivo", "d", "defeito"];
/// G6: os mesmos, na regra negativa das colunas que a tela mostra.
const MARCAS_G6: &[&str] = &["e", "erro", "motivo"];

/// Achados da G1 que ainda chegam à tela, de propósito, até a versão indicada: (arquivo, trecho, motivo).
const VISIVEL: &[(&str, &str, &str)] = &[
    ("nucleo/src/integracoes/codigo.rs", "Não consegui ler a foto da câmera", "V21, sai na 0.9.20"),
    (
        "nucleo/src/dados/migracao.rs",
        "Não foi possível guardar a cópia de segurança do banco",
        "V3 fora dos três casos da abertura, sai na 0.9.20",
    ),
];
/// O que nenhum padrão da guarda vê (vai ao registro, ou à tela por um caminho que a guarda não lê): um teste confere
/// que o trecho ainda está no arquivo.
const SO_REGISTRADA: &[(&str, &str, &str)] = &[
    ("nucleo/src/servico/supervisao.rs", "\"erro interno\"", "0.9.20"),
    ("nucleo/src/troca/sync/cliente.rs", "Endereço inválido: {e}", "V9, 0.9.20"),
    ("nucleo/src/integracoes/arquivos.rs", "não abriu ({e})", "V16, 0.9.20"),
    ("nucleo/src/servico/api.rs", "pub const TEXTO_MODO_SEGURO", "V11, 0.9.20"),
    (
        "nucleo/src/integracoes/backup.rs",
        "gravar(&conn, \"backup_nuvem_erro\", &e.to_string())",
        "o Drive, M-5, 0.9.20",
    ),
    ("nucleo/src/integracoes/backup.rs", "gravar(conn, \"backup_nuvem_erro\", &e.to_string())", "o Drive, M-5, 0.9.20"),
];
/// Achados da G1 que não são texto do sistema: (arquivo, trecho, motivo).
const ISENTOS: &[(&str, &str, &str)] = &[
    ("nucleo/src/servico/api.rs", "campo, e.to_string()", "o `e` já é uma validação de senha"),
    (
        "nucleo/src/troca/sync/p4.rs",
        "\"enderecos\", erro.to_string()",
        "o `erro` é a validação do `cliente.rs:61`, que está em SO_REGISTRADA",
    ),
];
/// Dívidas da G6: o Drive, desligado na Beta (M-5), sai na 0.9.20.
const DIVIDAS_G6: &[(&str, &str)] = &[
    ("nucleo/src/integracoes/backup.rs", "gravar(&conn, \"backup_nuvem_erro\", &e.to_string())"),
    ("nucleo/src/integracoes/backup.rs", "gravar(conn, \"backup_nuvem_erro\", &e.to_string())"),
];
/// G6: de onde o texto gravado pode vir (as origens aceitas; a medida conta os lugares que saem delas). A regra que
/// reprova é a negativa (`origem_ruim`).
const ORIGENS_DA_TELA: &[&str] = &[
    "texto_da_tela",
    "curto",
    "para_a_tela",
    "TEXTO_",
    "PROTOCOLO_DIFERENTE",
    "invalida",
    "depende_de_pendente",
    "a.incompativel",
];
/// As pastas de QML do programa (as mesmas da T022).
const PASTAS_QML: &[&str] =
    &["app/qml", "app/base", "app/qml_android", "android/rust/qml", "android/rust/base", "android/rust/qml_android"];

/// Um arquivo lido pela guarda: o caminho a partir da raiz do repositório, o texto e a máscara (do mesmo tamanho).
struct Fonte {
    arquivo: String,
    texto: Vec<char>,
    mascara: Vec<char>,
}

/// O que a guarda achou: o arquivo, a linha, o trecho (a chamada inteira, com os espaços juntados) e o motivo.
#[derive(Debug)]
struct Achado {
    arquivo: String,
    linha: usize,
    trecho: String,
    motivo: String,
}

impl Achado {
    fn casa(&self, arquivo: &str, trecho: &str) -> bool {
        self.arquivo == arquivo && self.trecho.contains(&compactar(trecho))
    }
}

impl std::fmt::Display for Achado {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let trecho: String = self.trecho.chars().take(160).collect();
        write!(f, "{}:{}: {}: {trecho}", self.arquivo, self.linha, self.motivo)
    }
}

fn compactar(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn eh_nome(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn apagar(m: &mut [char], de: usize, ate: usize) {
    let ate = ate.min(m.len());
    if de >= ate {
        return;
    }
    for c in &mut m[de..ate] {
        if *c != '\n' {
            *c = ' ';
        }
    }
}

/// Uma string crua do Rust que começa em `i` (`r"`, `r#"`, `br"`): o começo do conteúdo, a aspa que fecha e o fim.
fn string_crua(s: &[char], i: usize) -> Option<(usize, usize, usize)> {
    let mut k = i;
    if s.get(k) == Some(&'b') {
        k += 1;
    }
    if s.get(k) != Some(&'r') {
        return None;
    }
    k += 1;
    let mut cercas = 0;
    while s.get(k) == Some(&'#') {
        cercas += 1;
        k += 1;
    }
    if s.get(k) != Some(&'"') {
        return None;
    }
    let ini = k + 1;
    (ini..s.len())
        .find(|&j| s[j] == '"' && (1..=cercas).all(|h| s.get(j + h) == Some(&'#')))
        .map(|j| (ini, j, j + 1 + cercas))
}

/// A máscara do Rust: o conteúdo das strings (com escape e cruas), dos chars e dos comentários vira espaço.
fn mascarar_rust(s: &[char]) -> Vec<char> {
    let mut m = s.to_vec();
    let n = s.len();
    let mut i = 0;
    while i < n {
        let c = s[i];
        let depois_de_nome = i > 0 && eh_nome(s[i - 1]);
        if c == '/' && s.get(i + 1) == Some(&'/') {
            let j = (i..n).find(|&j| s[j] == '\n').unwrap_or(n);
            apagar(&mut m, i, j);
            i = j;
        } else if c == '/' && s.get(i + 1) == Some(&'*') {
            let (mut prof, mut j) = (1, i + 2);
            while j < n && prof > 0 {
                if s[j] == '/' && s.get(j + 1) == Some(&'*') {
                    prof += 1;
                    j += 2;
                } else if s[j] == '*' && s.get(j + 1) == Some(&'/') {
                    prof -= 1;
                    j += 2;
                } else {
                    j += 1;
                }
            }
            apagar(&mut m, i, j);
            i = j;
        } else if let Some((ini, fecha, fim)) =
            ((c == 'r' || c == 'b') && !depois_de_nome).then(|| string_crua(s, i)).flatten()
        {
            apagar(&mut m, ini, fecha);
            i = fim;
        } else if c == '"' {
            let mut j = i + 1;
            while j < n && s[j] != '"' {
                j += if s[j] == '\\' { 2 } else { 1 };
            }
            apagar(&mut m, i + 1, j);
            i = j + 1;
        } else if c == '\'' {
            if s.get(i + 1) == Some(&'\\') {
                let j = (i + 3..n).find(|&j| s[j] == '\'').unwrap_or(n);
                apagar(&mut m, i + 1, j);
                i = j + 1;
            } else if s.get(i + 2) == Some(&'\'') {
                apagar(&mut m, i + 1, i + 2);
                i += 3;
            } else {
                // Um tempo de vida (`'a`, `'static`).
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    m
}

/// A máscara do QML/JavaScript: comentários e strings (`"`, `'` e a de crase).
fn mascarar_js(s: &[char]) -> Vec<char> {
    let mut m = s.to_vec();
    let n = s.len();
    let mut i = 0;
    while i < n {
        let c = s[i];
        if c == '/' && s.get(i + 1) == Some(&'/') {
            let j = (i..n).find(|&j| s[j] == '\n').unwrap_or(n);
            apagar(&mut m, i, j);
            i = j;
        } else if c == '/' && s.get(i + 1) == Some(&'*') {
            let j = (i + 2..n).find(|&j| s[j] == '*' && s.get(j + 1) == Some(&'/')).map_or(n, |j| j + 2);
            apagar(&mut m, i, j);
            i = j;
        } else if c == '"' || c == '\'' || c == '`' {
            let mut j = i + 1;
            while j < n && s[j] != c && !(c != '`' && s[j] == '\n') {
                j += if s[j] == '\\' { 2 } else { 1 };
            }
            apagar(&mut m, i + 1, j);
            i = j + 1;
        } else {
            i += 1;
        }
    }
    m
}

/// A chave, o parêntese ou o colchete que fecha o que abre em `abre` (na máscara).
fn fechar(m: &[char], abre: usize) -> Option<usize> {
    let mut prof = 0i32;
    for (j, &c) in m.iter().enumerate().skip(abre) {
        match c {
            '(' | '[' | '{' => prof += 1,
            ')' | ']' | '}' => {
                prof -= 1;
                if prof == 0 {
                    return Some(j);
                }
            }
            _ => {}
        }
    }
    None
}

/// O parêntese da chamada que contém `pos` (`None` se o que contém for um colchete ou uma chave).
fn abre_que_contem(m: &[char], pos: usize) -> Option<usize> {
    let mut prof = 0i32;
    for (j, &c) in m[..pos].iter().enumerate().rev() {
        match c {
            ')' | ']' | '}' => prof += 1,
            '(' | '[' | '{' if prof > 0 => prof -= 1,
            '(' => return Some(j),
            '[' | '{' => return None,
            _ => {}
        }
    }
    None
}

/// O bloco (`{ … }`) que contém `pos`.
fn bloco_que_contem(m: &[char], pos: usize) -> Option<(usize, usize)> {
    let mut prof = 0i32;
    for (j, &c) in m[..pos].iter().enumerate().rev() {
        match c {
            '}' => prof += 1,
            '{' if prof > 0 => prof -= 1,
            '{' => return fechar(m, j).map(|f| (j, f)),
            _ => {}
        }
    }
    None
}

/// Os argumentos entre `abre` e `fecha` (as vírgulas de fora de parênteses, colchetes e chaves).
fn argumentos(m: &[char], abre: usize, fecha: usize) -> Vec<(usize, usize)> {
    let mut v = vec![];
    let mut ini = abre + 1;
    let mut prof = 0i32;
    for (j, &c) in m.iter().enumerate().take(fecha).skip(abre + 1) {
        match c {
            '(' | '[' | '{' => prof += 1,
            ')' | ']' | '}' => prof -= 1,
            ',' if prof == 0 => {
                v.push((ini, j));
                ini = j + 1;
            }
            _ => {}
        }
    }
    if ini < fecha && m[ini..fecha].iter().any(|c| !c.is_whitespace()) {
        v.push((ini, fecha));
    }
    v
}

fn todas(s: &[char], de: usize, procura: &str) -> Vec<usize> {
    let mut v = vec![];
    let mut i = de;
    while let Some(p) = codigo_a_partir(s, i, procura) {
        v.push(p);
        i = p + 1;
    }
    v
}

fn pedaco(s: &[char], de: usize, ate: usize) -> String {
    s[de.min(s.len())..ate.min(s.len())].iter().collect()
}

fn linha(f: &Fonte, pos: usize) -> usize {
    f.texto[..pos.min(f.texto.len())].iter().filter(|&&c| c == '\n').count() + 1
}

/// As strings entre `de` e `ate`: a aspa que abre e a que fecha (as aspas ficam na máscara, aos pares).
fn literais_em(f: &Fonte, de: usize, ate: usize) -> Vec<(usize, usize)> {
    let mut v = vec![];
    let mut k = de;
    while k < ate.min(f.mascara.len()) {
        let c = f.mascara[k];
        if c == '"' || c == '`' || (c == '\'' && f.arquivo.ends_with(".qml")) {
            let j = (k + 1..f.mascara.len()).find(|&j| f.mascara[j] == c).unwrap_or(f.mascara.len());
            v.push((k, j));
            k = j + 1;
        } else {
            k += 1;
        }
    }
    v
}

/// O texto de uma string (sem escape; a crua fica como está).
fn conteudo(f: &Fonte, k: usize, j: usize) -> String {
    let cru = k > 0 && (f.texto[k - 1] == '#' || (f.texto[k - 1] == 'r' && !f.arquivo.ends_with(".qml")));
    let s = &f.texto[k + 1..j.min(f.texto.len())];
    if cru {
        return s.iter().collect();
    }
    let mut t = String::new();
    let mut i = 0;
    while i < s.len() {
        if s[i] == '\\' && i + 1 < s.len() {
            match s[i + 1] {
                '\n' => {
                    i += 2;
                    while i < s.len() && s[i].is_whitespace() {
                        i += 1;
                    }
                    continue;
                }
                'n' => t.push('\n'),
                't' => t.push('\t'),
                outro => t.push(outro),
            }
            i += 2;
        } else {
            t.push(s[i]);
            i += 1;
        }
    }
    t
}

/// Tira cada item depois de um `#[cfg(test)]` (até a chave que o fecha ou o `;`), trocando por espaço.
fn sem_testes(f: &mut Fonte) {
    let marca = "#[cfg(test)]";
    let mut i = 0;
    while let Some(p) = codigo_a_partir(&f.mascara, i, marca) {
        let n = f.mascara.len();
        let mut k = p + marca.len();
        loop {
            while k < n && f.mascara[k].is_whitespace() {
                k += 1;
            }
            if f.mascara.get(k) == Some(&'#') && f.mascara.get(k + 1) == Some(&'[') {
                k = fechar(&f.mascara, k + 1).map_or(n, |x| x + 1);
            } else {
                break;
            }
        }
        let mut fim = n;
        let mut prof = 0i32;
        for (j, &c) in f.mascara.iter().enumerate().skip(k) {
            match c {
                '(' | '[' => prof += 1,
                ')' | ']' => prof -= 1,
                ';' if prof == 0 => {
                    fim = j + 1;
                    break;
                }
                '{' if prof == 0 => {
                    fim = fechar(&f.mascara, j).map_or(n, |x| x + 1);
                    break;
                }
                _ => {}
            }
        }
        apagar(&mut f.texto, p, fim);
        apagar(&mut f.mascara, p, fim);
        i = fim.max(p + 1);
    }
}

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Arquivos que só existem nos testes, um a um. T023 (parecer 115, B-6): antes, a isenção era pelo nome (`teste*`,
/// `*_teste*`), e um arquivo de produção com "teste" no nome escaparia das conferências de texto. Um arquivo de teste
/// novo entra aqui à mão.
const ARQUIVOS_DE_TESTE: &[&str] = &[
    "nucleo/src/integracoes/arquivos_teste_rar.rs",
    "nucleo/src/integracoes/nfe_assinatura/testes.rs",
    "nucleo/src/operacao/dre/testes.rs",
    "nucleo/src/teste_rede.rs",
    "nucleo/src/testes_0915.rs",
    "nucleo/src/testes_abertura.rs",
    "nucleo/src/testes_avisos.rs",
    "nucleo/src/testes_chave.rs",
    "nucleo/src/testes_codigo_fornecedor.rs",
    "nucleo/src/testes_codigo_fornecedor_troca.rs",
    "nucleo/src/testes_conferencia_receber.rs",
    "nucleo/src/testes_consulta.rs",
    "nucleo/src/testes_devolucao_e_contas.rs",
    "nucleo/src/testes_disputa_fornecedor.rs",
    "nucleo/src/testes_estab.rs",
    "nucleo/src/testes_fase6.rs",
    "nucleo/src/testes_juncao.rs",
    "nucleo/src/testes_loja.rs",
    "nucleo/src/testes_loja_antiga.rs",
    "nucleo/src/testes_loja_documentos.rs",
    "nucleo/src/testes_lote_pendencias.rs",
    "nucleo/src/testes_modo_seguro.rs",
    "nucleo/src/testes_nav.rs",
    "nucleo/src/testes_precos.rs",
    "nucleo/src/testes_qt1b_rerevisao.rs",
    "nucleo/src/testes_qt1b_revisao.rs",
    "nucleo/src/testes_r0.rs",
    "nucleo/src/testes_r03.rs",
    "nucleo/src/testes_rvi03.rs",
    "nucleo/src/testes_supervisao.rs",
    "nucleo/src/testes_t024b.rs",
    "nucleo/src/testes_t024c.rs",
    "nucleo/src/testes_textos.rs",
    "nucleo/src/testes_triagem_pendencias.rs",
    "nucleo/src/troca/sync/apoio_beta.rs",
    "nucleo/src/troca/sync/para_testes_beta.rs",
    "nucleo/src/troca/sync/testes_beta_troca.rs",
    "nucleo/src/troca/sync/testes_p4_beta.rs",
    "nucleo/src/troca/sync/testes_precos_na_troca.rs",
];

#[test]
fn mor15_um_filtro_para_os_digitos() {
    let mut repetidos = Vec::new();
    for caminho in ["catalogo/produtos.rs", "operacao/encomendas.rs", "compras/mod.rs"] {
        let fonte = std::fs::read_to_string(raiz().join("nucleo/src").join(caminho)).unwrap();
        if fonte.lines().any(|linha| linha.contains(".filter(") && linha.contains(".is_ascii_digit()")) {
            repetidos.push(caminho);
        }
    }
    assert!(repetidos.is_empty(), "Há cópias de documento::digitos em {repetidos:?}");
}

#[test]
fn mor15_um_ponto_para_sincronizar_pastas() {
    let mut copias = Vec::new();
    for caminho in
        ["dados/mod.rs", "dados/protecao.rs", "dados/migracao.rs", "integracoes/backup.rs", "servico/loja_antiga.rs"]
    {
        let fonte = std::fs::read_to_string(raiz().join("nucleo/src").join(caminho)).unwrap();
        if fonte.contains("fn sincronizar_pasta(") || fonte.contains("fn gravar_pasta(") {
            copias.push(caminho);
        }
    }
    assert_eq!(copias.len(), 1, "Rotinas de sincronização em {copias:?}");
    assert_ne!(copias[0], "dados/mod.rs", "pastas de domínio só agrupam módulos");
}

fn de_teste(p: &Path) -> bool {
    let nome = p.strip_prefix(raiz()).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    ARQUIVOS_DE_TESTE.contains(&nome.as_str())
}

/// A lista continua explícita. Confere também o caminho inverso, para que
/// incluir um módulo só de teste não mude a análise do código da loja.
#[test]
fn t023_modulos_de_teste_da_raiz_estao_na_lista() {
    let lib = include_str!("lib.rs").replace("\r\n", "\n");
    let declarados: std::collections::BTreeSet<_> = lib
        .split("#[cfg(test)]\nmod ")
        .skip(1)
        .filter_map(|trecho| trecho.split_once(';'))
        .map(|(nome, _)| nome)
        .filter(|nome| nome.starts_with("testes_") && nome.chars().all(eh_nome))
        .map(|nome| format!("nucleo/src/{nome}.rs"))
        .collect();
    let listados: std::collections::BTreeSet<_> = ARQUIVOS_DE_TESTE
        .iter()
        .filter(|nome| nome.starts_with("nucleo/src/testes_"))
        .map(|nome| nome.to_string())
        .collect();
    assert!(declarados.contains("nucleo/src/testes_devolucao_e_contas.rs"));
    assert_eq!(declarados, listados);
}

/// T023 (parecer 115, B-6): a lista existe arquivo por arquivo, e o nome sozinho não isenta.
#[test]
fn t023_os_arquivos_de_teste_sao_uma_lista() {
    for a in ARQUIVOS_DE_TESTE {
        assert!(raiz().join(a).is_file(), "{a} não existe: tire da lista");
    }
    assert!(de_teste(&raiz().join("nucleo/src/testes_textos.rs")));
    let troca = include_str!("troca/sync.rs").replace("\r\n", "\n");
    assert!(troca.contains("#[cfg(test)]\nmod testes_precos_na_troca;"));
    assert!(de_teste(&raiz().join("nucleo/src/troca/sync/testes_precos_na_troca.rs")));
    assert!(!de_teste(&raiz().join("nucleo/src/troca/sync/aplicacao.rs")));
    assert!(!de_teste(&raiz().join("nucleo/src/servico/um_teste_novo.rs")), "o nome sozinho não isenta");
    assert!(!de_teste(&raiz().join("nucleo/src/testes_de_producao.rs")), "o nome sozinho não isenta");
}

fn fonte_rust(arquivo: &str, codigo: &str) -> Fonte {
    let texto: Vec<char> = codigo.chars().collect();
    let mascara = mascarar_rust(&texto);
    let mut f = Fonte { arquivo: arquivo.into(), texto, mascara };
    sem_testes(&mut f);
    f
}

fn fonte_qml(arquivo: &str, codigo: &str) -> Fonte {
    let texto: Vec<char> = codigo.chars().collect();
    let mascara = mascarar_js(&texto);
    Fonte { arquivo: arquivo.into(), texto, mascara }
}

fn ler_fontes(pastas: &[&str]) -> Vec<Fonte> {
    let raiz = raiz();
    let mut v = vec![];
    for pasta in pastas {
        let mut arquivos = vec![];
        arquivos_rs(&raiz.join(pasta), &mut arquivos);
        arquivos.sort();
        for a in arquivos {
            if de_teste(&a) {
                continue;
            }
            let nome = a.strip_prefix(&raiz).unwrap().to_string_lossy().replace('\\', "/");
            v.push(fonte_rust(&nome, &std::fs::read_to_string(&a).expect("o arquivo abre")));
        }
    }
    v
}

/// O código de produção do núcleo e da base (lido uma vez por processo).
fn fontes_do_nucleo() -> &'static [Fonte] {
    static F: std::sync::OnceLock<Vec<Fonte>> = std::sync::OnceLock::new();
    F.get_or_init(|| ler_fontes(&["nucleo/src", "base/src"]))
}

/// O código de produção da ponte (`app/src`).
fn fontes_da_ponte() -> &'static [Fonte] {
    static F: std::sync::OnceLock<Vec<Fonte>> = std::sync::OnceLock::new();
    F.get_or_init(|| ler_fontes(&["app/src"]))
}

fn qmls(pasta: &str) -> Vec<Fonte> {
    let p = raiz().join(pasta);
    let mut arquivos: Vec<PathBuf> = std::fs::read_dir(&p)
        .expect("a pasta do QML abre")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "qml"))
        .collect();
    arquivos.sort();
    arquivos
        .iter()
        .map(|a| {
            let nome = format!("{pasta}/{}", a.file_name().unwrap().to_string_lossy());
            fonte_qml(&nome, &std::fs::read_to_string(a).expect("o QML lê"))
        })
        .collect()
}

/// TEL-28 e MOR-13. A declaração sozinha não é uso pela interface.
#[test]
fn mor13_nomes_sem_consumidor_na_janela_ou_no_tema() {
    let nomes = [
        "antesDeSairPorAtalho",
        "temRascunhoAbertoNaPilha",
        "encerrarGerente",
        "cancelarMovimento",
        "azulEscuroDaFaixa",
        "vidroBordaNo",
        "informativo",
        "bordaInformativo",
        "buscaFio",
        "pilulaClara",
        "pilulaClaraSobre",
        "rosaSobre",
        "seletorFundo",
        "roxoTintaClara",
        "roxoTintaSuaveClara",
        "roxoApagadoClaro",
        "roxoAzulClaro",
        "roxoDouradoClaro",
        "roxoVerdeClaro",
        "roxoVermelhoClaro",
        "roxoFaixaClara",
        "roxoFaixaEscura",
    ];
    let mut usos = std::collections::HashMap::new();
    for f in qmls("app/qml").into_iter().chain(qmls("app/base")) {
        let texto = f.mascara.iter().collect::<String>();
        for palavra in texto.split(|c| !eh_nome(c)).filter(|p| !p.is_empty()) {
            *usos.entry(palavra.to_owned()).or_insert(0) += 1;
        }
    }
    let avulsos: Vec<_> = nomes.into_iter().filter(|n| usos.get(*n) == Some(&1)).collect();
    assert!(avulsos.is_empty(), "Sem consumidor na interface: {avulsos:?}");
}

/// TEL-29. Os testes de interface devem entrar pelos mesmos controles que o usuário.
#[test]
fn tel29_sem_atalhos_exclusivos_das_provas() {
    let mut extras = Vec::new();
    for (arquivo, declaracao) in [
        ("qml/ListaBase", "function abrirLinhaAtual"),
        ("base/Api", "function temOperacaoEmCurso"),
        ("qml/Progresso", "property bool andando"),
        ("qml/PendenciasDaImportacao", "property alias textoDaBusca"),
        ("qml/TelaPecas", "property bool abrirPendenciasXml"),
        ("qml/TelaPendenciasXml", "property string fornecedorDocumento"),
    ] {
        let caminho = format!("app/{arquivo}.qml");
        let texto = std::fs::read_to_string(raiz().join(&caminho)).unwrap();
        let fonte = fonte_qml(&caminho, &texto);
        if fonte.mascara.iter().collect::<String>().contains(declaracao) {
            extras.push(arquivo);
        }
    }
    assert!(extras.is_empty(), "Atalhos de teste no aplicativo: {extras:?}");
}

fn achado(f: &Fonte, de: usize, ate: usize, motivo: String) -> Achado {
    let ini = f.texto[..de].iter().rposition(|&c| c == '\n').map_or(0, |x| x + 1);
    Achado {
        arquivo: f.arquivo.clone(),
        linha: linha(f, de),
        trecho: compactar(&pedaco(&f.texto, ini, ate + 1)),
        motivo,
    }
}

/// O pedaço `[de, ate)` leva o texto do sistema? Um `.to_string()` de um nome em minúsculas (o erro, uma variável), ou
/// um `format!` com uma das `marcas` (`{e}`, `{e:?}`) ou com `{}` cujo argumento é uma delas.
fn leva_texto_do_sistema(f: &Fonte, de: usize, ate: usize, marcas: &[&str]) -> Option<String> {
    let m = &f.mascara;
    for q in todas(m, de, ".to_string()") {
        if q >= ate {
            break;
        }
        let mut k = q;
        while k > de && (eh_nome(m[k - 1]) || m[k - 1] == '.') {
            k -= 1;
        }
        let quem = pedaco(m, k, q);
        if quem.starts_with(|c: char| c.is_lowercase() || c == '_') {
            return Some(format!("{quem}.to_string()"));
        }
    }
    for q in todas(m, de, "format!(") {
        if q >= ate {
            break;
        }
        let abre = q + "format!".len();
        let fecha = fechar(m, abre).unwrap_or(ate).min(ate);
        let args = argumentos(m, abre, fecha);
        let Some(&(a0, b0)) = args.first() else { continue };
        let Some(&(k, j)) = literais_em(f, a0, b0).first() else { continue };
        let molde = conteudo(f, k, j).replace("{{", "");
        for marca in marcas {
            if molde.contains(&format!("{{{marca}}}")) || molde.contains(&format!("{{{marca}:")) {
                return Some(format!("format! com {{{marca}}}"));
            }
        }
        if molde.contains("{}") || molde.contains("{:") {
            for &(a, b) in &args[1..] {
                let nome = pedaco(m, a, b).trim().trim_start_matches('&').trim().to_string();
                if marcas.contains(&nome.as_str()) {
                    return Some(format!("format! com {{}} de {nome}"));
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------------------------------
// G1: o argumento de todo `Erro::validacao(` e `Erro::campo(`.
// ---------------------------------------------------------------------------------------------------------------------

fn achados_g1(fontes: &[Fonte]) -> Vec<Achado> {
    let mut v = vec![];
    for f in fontes {
        for chamada in ["Erro::validacao(", "Erro::campo("] {
            for p in todas(&f.mascara, 0, chamada) {
                let abre = p + chamada.len() - 1;
                let fecha = fechar(&f.mascara, abre).unwrap_or(f.mascara.len() - 1);
                if let Some(motivo) = leva_texto_do_sistema(f, abre + 1, fecha, MARCAS_G1) {
                    v.push(achado(f, p, fecha, motivo));
                }
            }
        }
    }
    v
}

#[test]
fn t024b_g1_erro_validacao_sem_texto_do_sistema() {
    let achados = achados_g1(fontes_do_nucleo());
    let ruins: Vec<String> = achados
        .iter()
        .filter(|a| !VISIVEL.iter().chain(ISENTOS).any(|(arq, t, _)| a.casa(arq, t)))
        .map(|a| a.to_string())
        .collect();
    assert!(
        ruins.is_empty(),
        "G1: {} validação(ões) com o texto do sistema (de {} achados):\n{}",
        ruins.len(),
        achados.len(),
        ruins.join("\n")
    );
}

#[test]
fn t024b_g1_canario_do_leitor() {
    let codigo = "fn a(e: E) -> Erro { Erro::validacao(format!(\"Falhou: {e}\")) }\n\
                  // Erro::validacao(format!(\"{e}\"))\n\
                  fn b() -> &'static str { r#\"Erro::validacao(format!(\"{e}\"))\"# }\n\
                  #[cfg(test)]\n\
                  mod t { fn c(e: E) -> Erro { Erro::campo(\"x\", e.to_string()) } }\n\
                  fn d(erro: E) -> Erro { Erro::campo(\"x\", format!(\"{} e {}\", 1, erro)) }\n\
                  fn g() -> char { '\"' } fn h(e: E) -> Erro { Erro::validacao(format!(\"x {e:?}\")) }\n\
                  fn i(e: E) -> Erro { Erro::campo(\"x\", e.to_string()) }\n\
                  fn j() -> Erro { Erro::validacao(TEXTO_X.to_string()) }\n";
    let f = fonte_rust("nucleo/src/canario.rs", codigo);
    let achados = achados_g1(std::slice::from_ref(&f));
    let linhas: Vec<usize> = achados.iter().map(|a| a.linha).collect();
    assert_eq!(linhas, vec![1, 7, 6, 8], "{achados:#?}");
}

// ---------------------------------------------------------------------------------------------------------------------
// G2: as `TEXTO_*` e os literais das respostas de erro.
// ---------------------------------------------------------------------------------------------------------------------

/// As constantes `TEXTO_*: &str`: (arquivo, linha, nome, texto). Texto vazio = o leitor não achou o literal.
fn constantes_texto(fontes: &[Fonte]) -> Vec<(String, usize, String, String)> {
    let mut v = vec![];
    for f in fontes {
        let m = &f.mascara;
        for p in todas(m, 0, "const TEXTO_") {
            if p > 0 && eh_nome(m[p - 1]) {
                continue;
            }
            let ini = p + "const ".len();
            let mut fim = ini;
            while fim < m.len() && eh_nome(m[fim]) {
                fim += 1;
            }
            let nome = pedaco(m, ini, fim);
            let resto = pedaco(m, fim, fim + 24);
            let tipo = resto.trim_start().trim_start_matches(':').trim_start();
            if !tipo.starts_with("&str") && !tipo.starts_with("&'static str") {
                continue;
            }
            let Some(pv) = (fim..m.len()).find(|&j| m[j] == ';') else { continue };
            let texto: String = literais_em(f, fim, pv).iter().map(|&(k, j)| conteudo(f, k, j)).collect();
            v.push((f.arquivo.clone(), linha(f, p), nome, texto));
        }
    }
    v
}

fn literal_logo_depois(f: &Fonte, mut x: usize, pular: &[char]) -> Option<(usize, usize)> {
    while x < f.mascara.len() && (f.mascara[x].is_whitespace() || pular.contains(&f.mascara[x])) {
        x += 1;
    }
    (f.mascara.get(x) == Some(&'"')).then(|| literais_em(f, x, x + 1)[0])
}

/// Os literais de `resposta_de_erro("…")`, de `"erro": "…"` e de `unwrap_or_else(|_| "…")`: (arquivo, linha, texto).
fn literais_de_resposta<'a>(fontes: impl IntoIterator<Item = &'a Fonte>) -> Vec<(String, usize, String)> {
    let mut v = vec![];
    for f in fontes {
        let m = &f.mascara;
        for (padrao, pular) in [("resposta_de_erro(", &[][..]), ("unwrap_or_else(|_|", &['('][..])] {
            for p in todas(m, 0, padrao) {
                if p >= 3 && m[p - 3..p] == ['f', 'n', ' '] {
                    continue;
                }
                if let Some((k, j)) = literal_logo_depois(f, p + padrao.len(), pular) {
                    v.push((f.arquivo.clone(), linha(f, k), conteudo(f, k, j)));
                }
            }
        }
        for (k, j) in literais_em(f, 0, m.len()) {
            if conteudo(f, k, j) != "erro" {
                continue;
            }
            let mut x = j + 1;
            while x < m.len() && m[x].is_whitespace() {
                x += 1;
            }
            if m.get(x) != Some(&':') {
                continue;
            }
            if let Some((k2, j2)) = literal_logo_depois(f, x + 1, &[]) {
                v.push((f.arquivo.clone(), linha(f, k2), conteudo(f, k2, j2)));
            }
        }
    }
    v
}

fn tem_termo_tecnico(texto: &str) -> Option<&'static str> {
    let t = texto.to_lowercase();
    TERMOS_TECNICOS.iter().copied().find(|termo| t.contains(termo))
}

/// A máscara tira comentários, inclusive entre duas partes da mesma frase.
fn frases_qml(f: &Fonte) -> Vec<(usize, String)> {
    let mut frases = vec![];
    let mut literais = literais_em(f, 0, f.mascara.len()).into_iter().peekable();
    while let Some((inicio, mut fim)) = literais.next() {
        let mut texto = conteudo(f, inicio, fim);
        while let Some(&(k, j)) = literais.peek() {
            if pedaco(&f.mascara, fim + 1, k).trim() != "+" {
                break;
            }
            texto.push_str(&conteudo(f, k, j));
            fim = j;
            literais.next();
        }
        // Em `typeof nome !== "undefined"`, a palavra faz parte do código.
        let antes = f.mascara[..inicio].iter().rev().skip_while(|c| c.is_whitespace());
        if texto == "undefined" && antes.take(3).copied().eq(['=', '=', '!']) {
            continue;
        }
        frases.push((inicio, texto));
    }
    frases
}

fn termo_na_tela(texto: &str) -> Option<&'static str> {
    let t = compactar(texto).to_lowercase();
    // Os comandos e campos internos não são frases. Resumo é uma aba e a NF-e tem protocolo.
    let permitido = |termo: &str| match termo {
        "resumo" => {
            matches!(t.as_str(), "resumo" | "manter cadastros e resumos (")
                || !t.split(|c| !eh_nome(c)).any(|p| matches!(p, "resumo" | "resumos"))
        }
        "vagas" => matches!(t.as_str(), "vagas_aceitar" | "vagas_ofertas"),
        "protocolo" => {
            matches!(t.as_str(), "protocolo" | "protocolo de autorização" | "· protocolo")
                || t.contains("portal da nf-e e registrar o protocolo")
        }
        _ => false,
    };
    let termos = [
        "access denied",
        "not found",
        "failed",
        "error",
        "undefined",
        "sqlite",
        "timeout",
        "ticket",
        "rebaixado para",
        "este banco foi registrado",
        "o gerente o retira",
        "você errou",
        "culpa sua",
        "então dá para desfazer",
        "recebe de novo dos outros tudo",
        "configurações › backup",
    ];
    tem_termo_tecnico(&t)
        .or_else(|| PROIBIDOS.iter().chain(&termos).copied().find(|termo| t.contains(termo) && !permitido(termo)))
}

#[test]
fn t024b_g4_frases_do_computador() {
    for (pasta, minimo) in [("app/qml", 10_000), ("app/base", 300)] {
        let mut ruins = vec![];
        let mut total = 0;
        for f in qmls(pasta) {
            for (p, texto) in frases_qml(&f) {
                total += 1;
                if let Some(termo) = termo_na_tela(&texto) {
                    ruins.push(format!("{}:{}: {termo}", f.arquivo, linha(&f, p)));
                }
            }
        }
        assert!(total >= minimo, "G4: só {total} literais em {pasta}");
        assert!(ruins.is_empty(), "G4: reveja as frases do QML:\n{}", ruins.join("\n"));
    }
}

#[test]
fn t024b_g4_frases_fora_de_avisar() {
    let f = fonte_qml(
        "A.qml",
        r#"
        // text: "Erro interno"
        Text { text: 'PERMISSION ' + /* motivo */ "denied" }
        property string dica: "Não mande o token."
        Nota { text: "Você errou." }
        Campo { rotulo: "Protocolo de autorização" }
        visible: typeof Sistema !== "undefined"
        Text { text: "undefined" }
    "#,
    );
    let linhas: Vec<_> =
        frases_qml(&f).into_iter().filter(|(_, t)| termo_na_tela(t).is_some()).map(|(p, _)| linha(&f, p)).collect();
    assert_eq!(linhas, [3, 4, 5, 8]);
}

#[test]
fn t024b_g2_textos_de_erro_sem_termos_tecnicos() {
    let constantes = constantes_texto(fontes_do_nucleo());
    let literais = literais_de_resposta(fontes_do_nucleo().iter().chain(fontes_da_ponte()));
    let mut ruins = vec![];
    for (arq, l, nome, texto) in &constantes {
        if texto.is_empty() {
            ruins.push(format!("{arq}:{l}: {nome}: o leitor não achou o texto"));
        } else if let Some(termo) = tem_termo_tecnico(texto) {
            ruins.push(format!("{arq}:{l}: {nome} diz \"{termo}\": {texto}"));
        }
    }
    for (arq, l, texto) in &literais {
        if let Some(termo) = tem_termo_tecnico(texto) {
            ruins.push(format!("{arq}:{l}: diz \"{termo}\": {texto}"));
        }
    }
    let populacao = format!("{} constantes e {} literais", constantes.len(), literais.len());
    assert!(ruins.is_empty(), "G2 ({populacao}): {} achado(s):\n{}", ruins.len(), ruins.join("\n"));
    // Os pisos do P0 (110 e 17): o teste não passa por não achar nada. Fase B (T024b): a fase A mediu 16 literais
    // (t024b_a1), e a correção trocou 6 por constantes (`api.rs`, o pânico; `consulta.rs`; os quatro da ponte: os
    // pânicos da operação e do aperto, o da abertura e o da loja antiga). O piso dos literais passa a 10.
    assert!(constantes.len() >= 110 && literais.len() >= 10, "G2: a população caiu: {populacao}");
}

#[test]
fn t024b_g2_canario_do_leitor() {
    let codigo = "pub const TEXTO_X: &str = \"Falhou (os error 2).\";\n\
                  // pub const TEXTO_Y: &str = \"erro interno\";\n\
                  fn r() -> Value { json!({ \"ok\": false, \"erro\": \"Erro interno ao gravar.\" }) }\n\
                  pub const TEXTO_Z: &str = \"Tudo certo \\\n     de novo.\";\n";
    let f = fonte_rust("nucleo/src/canario.rs", codigo);
    let c = constantes_texto(std::slice::from_ref(&f));
    let nomes: Vec<(&str, &str)> = c.iter().map(|(_, _, n, t)| (n.as_str(), t.as_str())).collect();
    assert_eq!(nomes, vec![("TEXTO_X", "Falhou (os error 2)."), ("TEXTO_Z", "Tudo certo de novo.")]);
    let l = literais_de_resposta([&f]);
    assert_eq!(l.len(), 1, "{l:?}");
    assert_eq!((l[0].1, tem_termo_tecnico(&l[0].2)), (3, Some("erro interno")));
}

// ---------------------------------------------------------------------------------------------------------------------
// G3: as funções de frase, por tipo (plano v2 §4; parecer 107, M-1). Uma tabela fixa "tipo → frase" para
// `para_a_tela` (as 5 variantes), `frase_da_abertura` (os 4 marcadores, a validação sem marcador e as outras 4
// variantes), `frase_do_disco` (cada `ErrorKind` esperado, fora e dentro das pastas do Rustinho) e
// `erro_da_pasta_dos_dados` (os mesmos tipos). O erro de teste leva o texto do sistema (com caminho e "os error"), e
// nenhuma frase pode trazê-lo, nem caminho, nem termo da G2. Diferença do plano: o `frase_da_rede` fica no módulo
// privado `sync::cifra`, fora do alcance daqui; a tabela dele é o `t024a_frase_da_rede_por_tipo` (T13 da T024a), e a
// G3 confere só que as 4 frases da rede estão limpas.
// ---------------------------------------------------------------------------------------------------------------------

/// G3: o texto do sistema que os erros de teste levam.
const SISTEMA_G3: &str = "SISTEMA_G3 /tmp/g3\\x: Not a directory (os error 20)";
/// G3: a frase segura (literal; o B6 a iguala à constante).
const FRASE_SEGURA_G3: &str = "Não deu certo agora. Tente de novo; se continuar, avise o suporte.";

fn frase_limpa_g3(onde: &str, frase: &str) {
    assert!(!frase.trim().is_empty(), "G3 {onde}: frase vazia");
    assert!(!frase.contains("SISTEMA_G3"), "G3 {onde}: o texto do sistema foi para a frase: {frase}");
    assert!(!frase.contains('/') && !frase.contains('\\'), "G3 {onde}: caminho na frase: {frase}");
    assert!(tem_termo_tecnico(frase).is_none(), "G3 {onde}: termo técnico na frase: {frase}");
}

fn erro_do_banco_g3() -> crate::Erro {
    erro_do_sqlite_g3(rusqlite::ffi::SQLITE_CORRUPT)
}

fn erro_do_sqlite_g3(codigo: i32) -> crate::Erro {
    crate::Erro::Banco(rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(codigo), Some(SISTEMA_G3.into())))
}

/// 016 (foto do mut12a: "Venda não encontrado."): a frase do `Erro::NaoEncontrado` concorda com o gênero. Lê o
/// código: toda palavra usada em `NaoEncontrado` (com o texto entre aspas) está numa das duas listas de `erro.rs`, e a frase sai certa.
#[test]
fn nao_encontrado_concorda_com_o_genero() {
    use crate::Erro;
    fn ler(d: &std::path::Path, achadas: &mut std::collections::BTreeSet<String>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                ler(&p, achadas);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let texto = std::fs::read_to_string(&p).unwrap();
                for parte in texto.split("NaoEncontrado(\"").skip(1) {
                    achadas.insert(parte.split('"').next().unwrap().to_string());
                }
            }
        }
    }
    let mut achadas = std::collections::BTreeSet::new();
    ler(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut achadas);
    assert!(achadas.len() > 20, "a leitura achou poucas palavras: {achadas:?}");
    let sem_lista: Vec<&String> = achadas
        .iter()
        .filter(|a| !crate::erro::FEMININOS.contains(&a.as_str()) && !crate::erro::MASCULINOS.contains(&a.as_str()))
        .collect();
    assert!(sem_lista.is_empty(), "palavras sem gênero em erro.rs (FEMININOS ou MASCULINOS): {sem_lista:?}");
    for (palavra, frase) in [
        ("Venda", "Venda não encontrada."),
        ("Ordem de serviço", "Ordem de serviço não encontrada."),
        ("Nota fiscal", "Nota fiscal não encontrada."),
        ("Cliente", "Cliente não encontrado."),
        ("Caixa", "Caixa não encontrado."),
    ] {
        assert_eq!(Erro::NaoEncontrado(palavra.into()).para_a_tela(), frase);
    }
    for f in crate::erro::FEMININOS {
        assert!(Erro::NaoEncontrado((*f).into()).to_string().ends_with(" não encontrada."), "{f}");
    }
    for m in crate::erro::MASCULINOS {
        assert!(Erro::NaoEncontrado((*m).into()).to_string().ends_with(" não encontrado."), "{m}");
    }
}

/// Confere que a tabela tem as 5 variantes de `Erro`: com uma variante nova, este `match` não compila.
fn variante_g3(e: &crate::Erro) -> &'static str {
    use crate::Erro;
    match e {
        Erro::Validacao { .. } => "Validacao",
        Erro::SemSessao => "SemSessao",
        Erro::NaoEncontrado(_) => "NaoEncontrado",
        Erro::Banco(_) => "Banco",
        Erro::Interno(_) => "Interno",
    }
}

#[test]
fn t024b_g3_para_a_tela_por_variante() {
    use crate::Erro;
    let tabela: Vec<(Erro, &str)> = vec![
        (Erro::validacao("Frase de teste da G3."), "Frase de teste da G3."),
        (Erro::campo("x", "Frase de teste da G3."), "Frase de teste da G3."),
        (Erro::SemSessao, "Entre com seu usuário para continuar."),
        (Erro::NaoEncontrado("Peça".into()), "Peça não encontrada."),
        (erro_do_banco_g3(), FRASE_SEGURA_G3),
        (erro_do_sqlite_g3(rusqlite::ffi::SQLITE_BUSY), FRASE_SEGURA_G3),
        (erro_do_sqlite_g3(rusqlite::ffi::SQLITE_READONLY), FRASE_SEGURA_G3),
        // O disco cheio, a pessoa resolve: a causa e o conselho das outras frases de disco.
        (
            erro_do_sqlite_g3(rusqlite::ffi::SQLITE_FULL),
            "Não deu para gravar: o disco está cheio. Libere espaço neste computador e tente de novo.",
        ),
        (Erro::Interno(SISTEMA_G3.into()), FRASE_SEGURA_G3),
    ];
    let mut vistas = std::collections::BTreeSet::new();
    for (e, esperada) in &tabela {
        let tipo = variante_g3(e);
        vistas.insert(tipo);
        let frase = e.para_a_tela();
        assert_eq!(frase, *esperada, "G3 para_a_tela: {tipo}");
        frase_limpa_g3(&format!("para_a_tela {tipo}"), &frase);
    }
    assert_eq!(vistas.len(), 5, "G3: a tabela do para_a_tela perdeu uma variante: {vistas:?}");
}

#[test]
fn t024b_g3_frase_da_abertura_por_tipo() {
    use crate::Erro;
    let caminho = Path::new("/tmp/g3/rustinho.db");
    let pasta =
        crate::api::erro_da_pasta_dos_dados(&std::io::Error::new(std::io::ErrorKind::PermissionDenied, SISTEMA_G3));
    let tabela: Vec<(&str, Erro, &str)> = vec![
        (
            "antes da Beta",
            Erro::campo(crate::banco::CAMPO_ANTES_DA_BETA, crate::banco::TEXTO_ANTES_DA_BETA),
            crate::banco::TEXTO_ANTES_DA_BETA,
        ),
        (
            "versão mais nova",
            Erro::campo(crate::banco::CAMPO_VERSAO_MAIS_NOVA, crate::banco::TEXTO_VERSAO_MAIS_NOVA),
            "Estes dados são de uma versão mais nova do Rustinho. Instale a versão mais nova.",
        ),
        (
            "atualização que falhou",
            Erro::campo(crate::migracao::CAMPO_ATUALIZACAO_FALHOU, crate::migracao::TEXTO_ATUALIZACAO_FALHOU),
            crate::migracao::TEXTO_ATUALIZACAO_FALHOU,
        ),
        (
            "pasta dos dados",
            pasta,
            "Não deu para usar a pasta dos dados: sem permissão para usar a pasta. Tente de novo; se continuar, avise o \
             suporte.",
        ),
        ("validação sem marcador", Erro::validacao("Frase de teste da G3."), "Frase de teste da G3."),
        ("sem sessão", Erro::SemSessao, FRASE_SEGURA_G3),
        ("não encontrado", Erro::NaoEncontrado("Peça".into()), FRASE_SEGURA_G3),
        ("banco", erro_do_banco_g3(), FRASE_SEGURA_G3),
        ("interno", Erro::Interno(SISTEMA_G3.into()), FRASE_SEGURA_G3),
    ];
    let mut vistas = std::collections::BTreeSet::new();
    for (tipo, e, esperada) in &tabela {
        vistas.insert(variante_g3(e));
        let frase = crate::api::frase_da_abertura(e, caminho);
        assert_eq!(frase, *esperada, "G3 frase_da_abertura: {tipo}");
        frase_limpa_g3(&format!("frase_da_abertura {tipo}"), &frase);
    }
    assert_eq!(vistas.len(), 5, "G3: a tabela da abertura perdeu uma variante: {vistas:?}");
}

#[test]
fn t024b_g3_frase_do_disco_e_da_pasta_dos_dados_por_tipo() {
    use crate::arquivos::{
        frase_do_disco, TEXTO_DISCO_ARQUIVO_GRANDE as GRANDE, TEXTO_DISCO_ARQUIVO_NO_LUGAR as LUGAR,
        TEXTO_DISCO_CHEIO as CHEIO, TEXTO_DISCO_SEM_PERMISSAO as PERMISSAO, TEXTO_DISCO_SO_LEITURA as LEITURA,
        TEXTO_DISCO_SUMIU as SUMIU,
    };
    use std::io::ErrorKind as K;
    // (tipo, a causa fora das pastas do Rustinho, a causa numa pasta do próprio Rustinho).
    let tabela = [
        (K::StorageFull, Some(CHEIO), Some(CHEIO)),
        (K::QuotaExceeded, Some(CHEIO), Some(CHEIO)),
        (K::FileTooLarge, Some(GRANDE), Some(GRANDE)),
        (K::PermissionDenied, Some(PERMISSAO), Some(PERMISSAO)),
        (K::NotFound, Some(SUMIU), None),
        (K::ReadOnlyFilesystem, Some(LEITURA), Some(LEITURA)),
        (K::NotADirectory, Some(LUGAR), Some(LUGAR)),
        (K::AlreadyExists, Some(LUGAR), Some(LUGAR)),
        (K::Other, None, None),
        (K::Interrupted, None, None),
        (K::InvalidData, None, None),
        (K::TimedOut, None, None),
    ];
    for (k, fora, dentro) in tabela {
        assert_eq!(frase_do_disco(k, false), fora, "G3 frase_do_disco {k:?} fora do Rustinho");
        assert_eq!(frase_do_disco(k, true), dentro, "G3 frase_do_disco {k:?} numa pasta do Rustinho");
        for causa in [fora, dentro].into_iter().flatten() {
            frase_limpa_g3(&format!("frase_do_disco {k:?}"), causa);
        }
        let frase = crate::api::erro_da_pasta_dos_dados(&std::io::Error::new(k, SISTEMA_G3)).to_string();
        let esperada = match dentro {
            Some(c) if c == CHEIO => {
                format!("Não deu para usar a pasta dos dados: {c}. Libere espaço neste computador e tente de novo.")
            }
            Some(c) if c == GRANDE => "Não deu para usar a pasta dos dados: o arquivo é grande demais. O disco deste \
                 computador não aceita um arquivo desse tamanho, mesmo com espaço livre. Avise o suporte."
                .to_string(),
            Some(c) => {
                format!("Não deu para usar a pasta dos dados: {c}. Tente de novo; se continuar, avise o suporte.")
            }
            None => "Não deu para usar a pasta dos dados. Tente de novo; se continuar, avise o suporte.".to_string(),
        };
        assert_eq!(frase, esperada, "G3 erro_da_pasta_dos_dados {k:?}");
        frase_limpa_g3(&format!("erro_da_pasta_dos_dados {k:?}"), &frase);
    }
    // As frases da rede (a tabela por tipo é o T13 da T024a, no `sync::cifra`).
    for f in [
        crate::rede_local::TEXTO_REDE_NAO_RESPONDEU,
        crate::rede_local::TEXTO_REDE_CAIU,
        crate::rede_local::TEXTO_REDE_SEM_REDE,
        crate::rede_local::TEXTO_REDE_OUTRO,
    ] {
        frase_limpa_g3("frase_da_rede", f);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// G4: o argumento de `avisar(` no QML.
// ---------------------------------------------------------------------------------------------------------------------

/// Cada `avisar(` do arquivo: a posição e as strings do argumento.
fn avisos_qml(f: &Fonte) -> Vec<(usize, Vec<String>)> {
    let mut v = vec![];
    for p in todas(&f.mascara, 0, "avisar(") {
        if p > 0 && eh_nome(f.mascara[p - 1]) {
            continue;
        }
        let abre = p + "avisar".len();
        let fim_da_linha = (abre..f.mascara.len()).find(|&j| f.mascara[j] == '\n').unwrap_or(f.mascara.len());
        let fecha = fechar(&f.mascara, abre).filter(|&x| x - abre < 3000).unwrap_or(fim_da_linha);
        let lits = literais_em(f, abre, fecha).iter().map(|&(k, j)| conteudo(f, k, j)).collect();
        v.push((p, lits));
    }
    v
}

#[test]
fn t024b_g4_avisar_sem_termos_tecnicos() {
    let mut contagem = std::collections::BTreeMap::new();
    let mut ruins = vec![];
    for pasta in PASTAS_QML {
        let mut n = 0;
        for f in qmls(pasta) {
            for (p, lits) in avisos_qml(&f) {
                n += 1;
                if let Some(termo) = lits.iter().find_map(|t| tem_termo_tecnico(t)) {
                    ruins.push(format!("{}:{}: \"{termo}\"", f.arquivo, linha(&f, p)));
                }
            }
        }
        contagem.insert(*pasta, n);
    }
    let app = contagem["app/qml"] + contagem["app/base"];
    assert!(ruins.is_empty(), "G4 ({contagem:?}): {} aviso(s) com termo técnico:\n{}", ruins.len(), ruins.join("\n"));
    assert!(app >= 200, "G4: a população caiu: {contagem:?}");
    // 08/12/2026: Android suspenso pelo proprietário; a cópia `android/rust` não é mantida (mesma dívida da T023
    // que o `copias_android`). Na volta do Android, copiar e religar a comparação de `app` com
    // `android/rust/qml` + `android/rust/base`.
}

#[test]
fn t024b_g4_canario_do_leitor() {
    let codigo = "avisar(\"Falha: permission denied\", \"erro\")\n\
                  // avisar(\"os error\")\n\
                  Text { text: \"avisar('os error')\" }\n\
                  janela.avisar('constraint ' + x, \"erro\")\n\
                  podeAvisar(\"os error\")\n\
                  avisar(\"Tudo certo.\")\n";
    let f = fonte_qml("app/qml/Canario.qml", codigo);
    let a = avisos_qml(&f);
    let com_termo: Vec<usize> = a
        .iter()
        .filter(|(_, l)| l.iter().any(|t| tem_termo_tecnico(t).is_some()))
        .map(|(p, _)| linha(&f, *p))
        .collect();
    assert_eq!((a.len(), com_termo), (3, vec![1, 4]), "{a:?}");
}

// ---------------------------------------------------------------------------------------------------------------------
// G5: a família da frase segura.
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn t024b_g5_a_familia_da_frase_segura() {
    let alvo = ["TEXTO_ERRO_DO_BANCO", "TEXTO_ERRO_INTERNO", "TEXTO_COMPROMETIDO", "TEXTO_PELA_METADE"];
    let constantes = constantes_texto(fontes_do_nucleo());
    let achadas: Vec<_> = constantes.iter().filter(|c| alvo.contains(&c.2.as_str())).collect();
    let mut ruins = vec![];
    for nome in alvo {
        let n = achadas.iter().filter(|c| c.2 == nome).count();
        if n != 1 {
            ruins.push(format!("{nome}: achada {n} vez(es)"));
        }
    }
    for (arq, l, nome, texto) in &achadas {
        let t = texto.to_lowercase();
        for termo in ["banco de dados", "erro do programa", "registro técnico", "erro interno"] {
            if t.contains(termo) {
                ruins.push(format!("{arq}:{l}: {nome} diz \"{termo}\""));
            }
        }
        if !t.starts_with("não deu certo agora") {
            ruins.push(format!("{arq}:{l}: {nome} não começa por \"Não deu certo agora\""));
        }
        if (nome == "TEXTO_COMPROMETIDO" || nome == "TEXTO_PELA_METADE")
            && (!t.contains("reabra o rustinho") || t.contains("tente de novo"))
        {
            ruins.push(format!("{arq}:{l}: {nome} tem de mandar reabrir o Rustinho, e não tentar de novo"));
        }
    }
    assert!(ruins.is_empty(), "G5:\n{}", ruins.join("\n"));
    assert_eq!(achadas.len(), 4);
}

// ---------------------------------------------------------------------------------------------------------------------
// G6: as colunas que a tela mostra (`sync_par.erro`, `sync_endereco.erro`, `sync_pendencia.detalhe` e `.ultimo_erro`,
// `backup_erro` e `backup_nuvem_erro`) e os chamadores de `guardar_pendencia(` e do `guardar(` da aplicação.
// ---------------------------------------------------------------------------------------------------------------------

/// O número do `?N` gravado na `coluna` de um SQL (`coluna = ?N`, ou a posição dela num `INSERT`).
fn parametro_da_coluna(sql: &str, coluna: &str) -> Option<usize> {
    let s: Vec<char> = sql.chars().collect();
    for p in todas(&s, 0, coluna) {
        let depois = p + coluna.chars().count();
        if (p > 0 && eh_nome(s[p - 1])) || s.get(depois).is_some_and(|&c| eh_nome(c)) {
            continue;
        }
        let resto = pedaco(&s, depois, s.len());
        let resto = resto.trim_start();
        if let Some(r) = resto.strip_prefix('=') {
            if let Some(r) = r.trim_start().strip_prefix('?') {
                let n: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
                return n.parse().ok();
            }
        }
    }
    let colunas = sql.split_once('(')?.1.split_once(')')?.0;
    let valores = sql.split_once("VALUES")?.1.split_once('(')?.1.rsplit_once(')')?.0;
    let i = colunas.split(',').position(|c| c.trim() == coluna)?;
    let v = valores.split(',').nth(i)?.trim();
    v.strip_prefix('?')?.parse().ok()
}

/// Uma inserção pode apenas ler as pendências. Se não der para identificar
/// um único destino, a G6 continua exigindo o parâmetro de detalhe.
fn insere_em_pendencia(sql: &str) -> bool {
    let sql = sql.to_ascii_lowercase();
    if !sql.contains("insert") || !sql.contains("sync_pendencia") {
        return false;
    }
    let sql = sql.trim_end().trim_end_matches(';');
    let Some((inicio, _)) = sql.split_once('(') else { return true };
    let palavras: Vec<_> = inicio.split_whitespace().collect();
    let tabela = match palavras.as_slice() {
        ["insert", "into", tabela] | ["insert", "or", _, "into", tabela] => *tabela,
        _ => return true,
    };
    tabela == "sync_pendencia" || !tabela.chars().all(eh_nome) || sql.contains(';')
}

/// As colunas da tela que um SQL grava (vazio = não grava nenhuma).
fn colunas_gravadas(sql: &str) -> Vec<&'static str> {
    let mut v = vec![];
    let insert = insere_em_pendencia(sql);
    for coluna in ["erro", "ultimo_erro"] {
        if parametro_da_coluna(sql, coluna).is_some() {
            v.push(coluna);
        }
    }
    if insert {
        v.push("detalhe");
    }
    v
}

/// A atribuição de `nome` antes de `antes`, na mesma função: (começo do valor, fim do valor, posição do nome).
fn atribuicao(f: &Fonte, nome: &str, antes: usize) -> Option<(usize, usize, usize)> {
    let m = &f.mascara;
    let inicio = (0..antes).rev().find(|&k| m[k..].starts_with(&['f', 'n', ' ']) && (k == 0 || !eh_nome(m[k - 1])))?;
    let tamanho = nome.chars().count();
    let mut achada = None;
    for q in todas(m, inicio, nome) {
        if q >= antes {
            break;
        }
        let depois = q + tamanho;
        if (q > 0 && (eh_nome(m[q - 1]) || m[q - 1] == '.')) || depois >= m.len() || eh_nome(m[depois]) {
            continue;
        }
        let mut x = depois;
        while x < m.len() && (m[x].is_whitespace() || m[x] == ')') {
            x += 1;
        }
        if m.get(x) == Some(&':') && m.get(x + 1) != Some(&':') {
            while x < m.len() && !"=;{,|)".contains(m[x]) {
                x += 1;
            }
        }
        if m.get(x) != Some(&'=') || matches!(m.get(x + 1), Some(&'=') | Some(&'>')) {
            continue;
        }
        let comeco = (inicio..q).rev().find(|&y| matches!(m[y], ';' | '{' | '}')).map_or(inicio, |y| y + 1);
        let declaracao = pedaco(m, comeco, q);
        let d = declaracao.trim_start();
        let ate_a_chave = d.starts_with("if ") || d.starts_with("while ") || d.starts_with("else if ");
        let mut prof = 0i32;
        let mut fim = x + 1;
        while fim < m.len() {
            match m[fim] {
                '{' if prof == 0 && ate_a_chave => break,
                ';' if prof == 0 => break,
                '(' | '[' | '{' => prof += 1,
                ')' | ']' | '}' => prof -= 1,
                _ => {}
            }
            if prof < 0 {
                break;
            }
            fim += 1;
        }
        achada = Some((x + 1, fim, q));
    }
    achada
}

/// A regra negativa da G6: o valor gravado (e cada atribuição de que ele vem, na mesma função, de nome em nome) não
/// leva `.to_string()` nem `format!` com `{e}`, `{erro}` ou `{motivo}`.
fn origem_ruim(f: &Fonte, mut a: usize, mut b: usize, mut onde: usize) -> Option<String> {
    for _ in 0..6 {
        if let Some(m) = leva_texto_do_sistema(f, a, b, MARCAS_G6) {
            return Some(m);
        }
        let nome = pedaco(&f.mascara, a, b).trim().trim_start_matches('&').trim().to_string();
        if nome.is_empty() || !nome.chars().all(eh_nome) || !nome.starts_with(|c: char| c.is_lowercase() || c == '_') {
            return None;
        }
        let (ra, rb, q) = atribuicao(f, &nome, onde)?;
        (a, b, onde) = (ra, rb, q);
    }
    None
}

/// Os lugares, os chamadores e os achados da G6. Um lugar que o leitor não sabe ler também é achado.
struct MedidaG6 {
    lugares: usize,
    chamadores: usize,
    de_origem_aceita: usize,
    achados: Vec<Achado>,
}

fn achados_g6(fontes: &[Fonte]) -> MedidaG6 {
    let mut r = MedidaG6 { lugares: 0, chamadores: 0, de_origem_aceita: 0, achados: vec![] };
    for f in fontes {
        let m = &f.mascara;
        // (abre, fecha, o argumento gravado, é chamador)
        let mut gravacoes: Vec<(usize, usize, Option<(usize, usize)>, bool)> = vec![];
        for (k, j) in literais_em(f, 0, m.len()) {
            let texto = conteudo(f, k, j);
            let gravar = texto == "backup_erro" || texto == "backup_nuvem_erro";
            let colunas = if gravar { vec![] } else { colunas_gravadas(&texto) };
            if !gravar && colunas.is_empty() {
                continue;
            }
            let Some(abre) = abre_que_contem(m, k) else {
                if !gravar {
                    r.achados.push(achado(f, k, j, "a G6 não achou a chamada deste SQL".into()));
                }
                continue;
            };
            let fecha = fechar(m, abre).unwrap_or(m.len() - 1);
            let args = argumentos(m, abre, fecha);
            if gravar {
                let mut x = abre;
                while x > 0 && (eh_nome(m[x - 1]) || m[x - 1] == ':') {
                    x -= 1;
                }
                if !pedaco(m, x, abre).ends_with("gravar") {
                    continue;
                }
                gravacoes.push((abre, fecha, args.get(2).copied(), false));
                continue;
            }
            let Some(i) = args.iter().position(|&(a, b)| a <= k && k < b) else { continue };
            let Some(&(pa, pb)) = args.get(i + 1) else {
                r.achados.push(achado(f, abre, fecha, "a G6 não achou os parâmetros".into()));
                continue;
            };
            let inicio = (pa..pb).find(|&x| !m[x].is_whitespace()).unwrap_or(pa);
            let colchete = if pedaco(m, inicio, pb).starts_with('[') {
                Some(inicio)
            } else {
                (inicio..pb).find(|&x| m[x] == '[').filter(|&x| pedaco(m, inicio, x).trim_end().ends_with("params!"))
            };
            let Some(colchete) = colchete else {
                r.achados.push(achado(f, abre, fecha, "a G6 não sabe ler estes parâmetros".into()));
                continue;
            };
            let itens = argumentos(m, colchete, fechar(m, colchete).unwrap_or(pb));
            for coluna in colunas {
                match parametro_da_coluna(&texto, coluna).and_then(|n| itens.get(n.wrapping_sub(1))) {
                    Some(&valor) => gravacoes.push((abre, fecha, Some(valor), false)),
                    None => r.achados.push(achado(f, abre, fecha, format!("a G6 não achou o parâmetro de {coluna}"))),
                }
            }
        }
        let mut chamadas: Vec<(&str, usize)> = vec![("guardar_pendencia(", 4)];
        if f.arquivo.ends_with("troca/sync/aplicacao.rs") {
            chamadas.push(("guardar(", 3));
        }
        for (chamada, indice) in chamadas {
            for p in todas(m, 0, chamada) {
                if (p > 0 && (eh_nome(m[p - 1]) || m[p - 1] == '.' || m[p - 1] == ':'))
                    || (p >= 3 && m[p - 3..p] == ['f', 'n', ' '])
                {
                    continue;
                }
                let abre = p + chamada.len() - 1;
                let fecha = fechar(m, abre).unwrap_or(m.len() - 1);
                gravacoes.push((abre, fecha, argumentos(m, abre, fecha).get(indice).copied(), true));
            }
        }
        for (abre, fecha, valor, chamador) in gravacoes {
            if chamador {
                r.chamadores += 1;
            } else {
                r.lugares += 1;
            }
            let Some((a, b)) = valor else {
                r.achados.push(achado(f, abre, fecha, "a G6 não achou o valor gravado".into()));
                continue;
            };
            if ORIGENS_DA_TELA.iter().any(|o| pedaco(&f.texto, a, b).contains(o)) {
                r.de_origem_aceita += 1;
            }
            if let Some(motivo) = origem_ruim(f, a, b, abre) {
                r.achados.push(achado(f, abre, fecha, motivo));
            }
        }
    }
    r
}

#[test]
fn t024b_g6_as_colunas_da_tela_sem_texto_do_sistema() {
    let g6 = achados_g6(fontes_do_nucleo());
    let ruins: Vec<String> = g6
        .achados
        .iter()
        .filter(|a| !DIVIDAS_G6.iter().any(|(arq, t)| a.casa(arq, t)))
        .map(|a| a.to_string())
        .collect();
    assert!(ruins.is_empty(), "G6: {} gravação(ões) com o texto do sistema:\n{}", ruins.len(), ruins.join("\n"));
    // O piso do P0 (17 lugares); o dos chamadores é o medido nas rodadas `t024b_a1` e `t024b_b1` (7: os de
    // `guardar_pendencia(` e os do `guardar(` da aplicação; parecer 107, M-3). Menos que isso, o leitor deixou de ver.
    assert!(g6.lugares >= 17, "G6: só {} lugares", g6.lugares);
    assert!(g6.chamadores >= 7, "G6: só {} chamadores (medidos: 7)", g6.chamadores);
}

#[test]
fn t024b_g6_distingue_origem_e_destino_da_pendencia() {
    let codigo = r#"fn gravar(conn: &Connection, e: &Erro) {
    conn.prepare_cached("INSERT INTO alteracao (id) SELECT alteracao_id FROM sync_pendencia");
    conn.execute("INSERT INTO sync_pendencia (detalhe) VALUES (?1)", [e.to_string()]);
    conn.execute("insert or ignore into sync_pendencia (detalhe) VALUES (?1)", [format!("falhou: {e}")]);
    conn.prepare_cached("INSERT INTO sync_pendencia (detalhe) SELECT detalhe FROM sync_pendencia");
}"#;
    let f = fonte_rust("nucleo/src/troca/canario.rs", codigo);
    let g6 = achados_g6(&[f]);
    let mut achados = g6.achados;
    achados.sort_by_key(|a| a.linha);
    let linhas: Vec<_> = achados.iter().map(|a| a.linha).collect();
    assert_eq!((g6.lugares, linhas), (2, vec![3, 4, 5]), "{:#?}", achados);
    assert_eq!(achados[0].motivo, "e.to_string()");
    assert_eq!(achados[1].motivo, "format! com {e}");
    assert_eq!(achados[2].motivo, "a G6 não achou os parâmetros");
}

#[test]
fn t024b_g6_canario_do_leitor() {
    let codigo = "fn ruim(conn: &Connection, e: &Erro) {\n\
                  let t = e.to_string();\n\
                  let u = t;\n\
                  conn.execute(\"UPDATE sync_par SET erro = ?2 WHERE dispositivo = ?1\", params![d, u]);\n\
                  }\n\
                  fn bom(conn: &Connection, e: &Erro) {\n\
                  let t = curto(&e.para_a_tela());\n\
                  conn.execute(\"UPDATE sync_par SET erro = ?2 WHERE dispositivo = ?1\", params![d.to_string(), t]);\n\
                  config::gravar(conn, \"backup_erro\", &e.para_a_tela());\n\
                  }\n\
                  fn ruim2(conn: &Connection, e: &Erro) {\n\
                  config::gravar(conn, \"backup_nuvem_erro\", &format!(\"falhou: {e}\"));\n\
                  let x = config::ler(conn, \"backup_erro\");\n\
                  }\n\
                  // conn.execute(\"UPDATE sync_par SET erro = ?2\", params![d, e.to_string()]);\n";
    let f = fonte_rust("nucleo/src/troca/canario.rs", codigo);
    let g6 = achados_g6(std::slice::from_ref(&f));
    let linhas: Vec<usize> = g6.achados.iter().map(|a| a.linha).collect();
    assert_eq!((g6.lugares, linhas), (4, vec![4, 12]), "{:#?}", g6.achados);
    assert_eq!(
        parametro_da_coluna("INSERT INTO sync_pendencia (lado, motivo, detalhe) VALUES ('r', ?2, ?5)", "detalhe"),
        Some(5)
    );
}

/// A medida da guarda no código de hoje (a rodada a lê com `--nocapture`). Passa sempre que o leitor lê.
#[test]
fn t024b_g_medidas() {
    let g1 = achados_g1(fontes_do_nucleo());
    let constantes = constantes_texto(fontes_do_nucleo());
    let literais = literais_de_resposta(fontes_do_nucleo().iter().chain(fontes_da_ponte()));
    let g6 = achados_g6(fontes_do_nucleo());
    let mut avisar = std::collections::BTreeMap::new();
    for pasta in PASTAS_QML {
        avisar.insert(*pasta, qmls(pasta).iter().map(|f| avisos_qml(f).len()).sum::<usize>());
    }
    eprintln!("MEDIDA_T024B G1 achados={} arquivos={}", g1.len(), fontes_do_nucleo().len());
    for a in &g1 {
        eprintln!("MEDIDA_T024B G1 {a}");
    }
    eprintln!("MEDIDA_T024B G2 constantes={} literais={}", constantes.len(), literais.len());
    eprintln!("MEDIDA_T024B G4 {avisar:?}");
    eprintln!(
        "MEDIDA_T024B G6 lugares={} chamadores={} de_origem_aceita={} achados={}",
        g6.lugares,
        g6.chamadores,
        g6.de_origem_aceita,
        g6.achados.len()
    );
    for a in &g6.achados {
        eprintln!("MEDIDA_T024B G6 {a}");
    }
    assert!(!fontes_do_nucleo().is_empty());
}

#[test]
fn t024b_listas_da_guarda_valem() {
    let g1 = achados_g1(fontes_do_nucleo());
    let g6 = achados_g6(fontes_do_nucleo());
    let mut ruins = vec![];
    for (lista, entradas) in [("VISIVEL", VISIVEL), ("ISENTOS", ISENTOS)] {
        for (arq, trecho, motivo) in entradas {
            assert!(!motivo.is_empty(), "{lista}: {arq} sem motivo");
            if !g1.iter().any(|a| a.casa(arq, trecho)) {
                ruins.push(format!("{lista}: {arq} \"{trecho}\" sem achado na G1: tire da lista"));
            }
        }
    }
    for (arq, trecho, motivo) in SO_REGISTRADA {
        assert!(!motivo.is_empty(), "SO_REGISTRADA: {arq} sem motivo");
        let texto = std::fs::read_to_string(raiz().join(arq)).unwrap_or_default();
        if !texto.contains(trecho) {
            ruins.push(format!("SO_REGISTRADA: {arq} \"{trecho}\" sumiu: tire da lista"));
        }
    }
    for (arq, trecho) in DIVIDAS_G6 {
        if !g6.achados.iter().any(|a| a.casa(arq, trecho)) {
            ruins.push(format!("DIVIDAS_G6: {arq} \"{trecho}\" sem achado na G6: tire da lista"));
        }
    }
    assert!(ruins.is_empty(), "{}", ruins.join("\n"));
}

/// Parecer 116, B-3 (T023; pedido PN-3 das telas): o `Api.qml` (nas duas cópias) não mostra mais "Resposta inválida do
/// sistema." nem "Erro desconhecido."; no lugar, as frases seguras do núcleo (o detalhe vai ao registro). Sai da
/// `SO_REGISTRADA` e vira guarda.
#[test]
fn t023_o_api_qml_sem_as_frases_genericas() {
    let mut ruins = vec![];
    for arq in ["app/base/Api.qml", "android/rust/base/Api.qml"] {
        let texto = std::fs::read_to_string(raiz().join(arq)).expect("o Api.qml abre");
        for frase in ["Resposta inválida do sistema.", "Erro desconhecido."] {
            if texto.contains(frase) {
                ruins.push(format!("{arq}: \"{frase}\""));
            }
        }
    }
    assert!(ruins.is_empty(), "frases genéricas na tela:\n{}", ruins.join("\n"));
}

#[test]
fn t024b_o_leitor_tira_so_o_item_de_teste() {
    // O erro do leitor do P0: cortar o arquivo no primeiro `#[cfg(test)]`. O que vem depois do item continua lido.
    let codigo = "#[cfg(test)]\nmod limites { fn x() { let a = [0u8; 2]; } }\n#[cfg(test)]\nmod outro;\n\
                  fn depois(e: E) -> Erro { Erro::validacao(format!(\"{e}\")) }\n";
    let f = fonte_rust("nucleo/src/canario.rs", codigo);
    assert!(!pedaco(&f.texto, 0, f.texto.len()).contains("limites"));
    assert!(!pedaco(&f.texto, 0, f.texto.len()).contains("outro"));
    assert_eq!(achados_g1(std::slice::from_ref(&f)).len(), 1);
}

// ---------------------------------------------------------------------------------------------------------------------
// A13 a A16: o `Main.qml` das duas cópias.
// ---------------------------------------------------------------------------------------------------------------------

fn mains() -> Vec<Fonte> {
    ["app/qml/Main.qml", "android/rust/qml/Main.qml"]
        .iter()
        .map(|a| fonte_qml(a, &std::fs::read_to_string(raiz().join(a)).expect("o Main.qml lê")))
        .collect()
}

/// A13: o botão "Tentar a atualização de novo" não decide pelo texto da tela.
#[test]
fn t024b_a13_nenhuma_decisao_pelo_texto_do_erro() {
    for f in mains() {
        let achados: Vec<usize> = todas(&f.mascara, 0, "erroGeral.indexOf(").iter().map(|&p| linha(&f, p)).collect();
        assert!(achados.is_empty(), "{}: erroGeral.indexOf( nas linhas {achados:?}", f.arquivo);
    }
}

/// A14: o rascunho de tipo desconhecido diz o que fazer, sem "não suportado".
#[test]
fn t024b_a14_rascunho_desconhecido_sem_nao_suportado() {
    for f in mains() {
        let lits: Vec<String> = avisos_qml(&f).into_iter().flat_map(|(_, l)| l).collect();
        assert!(!lits.iter().any(|t| t.to_lowercase().contains("não suportado")), "{}: \"não suportado\"", f.arquivo);
        assert!(
            lits.iter().any(|t| t == "Não deu para abrir este rascunho. Avise o suporte."),
            "{}: falta a frase do rascunho",
            f.arquivo
        );
    }
}

/// A15 (AQ-14, AR-3, AS-2): um único "Fechar o Rustinho", que só fecha, sem backup nem comando; e a marca respeitada
/// na primeira linha do `tentarFecharJanela`.
#[test]
fn t024b_a15_fechar_o_rustinho_so_fecha() {
    for f in mains() {
        let botoes: Vec<usize> =
            todas(&f.texto, 0, "\"fecharORustinho\"").into_iter().filter(|&p| f.mascara[p] == '"').collect();
        assert_eq!(botoes.len(), 1, "{}: o botão fecharORustinho", f.arquivo);
        let (a, b) = bloco_que_contem(&f.mascara, botoes[0]).expect("o bloco do botão");
        let bloco = compactar(&pedaco(&f.texto, a, b + 1));
        for preciso in [
            "objectName: \"fecharORustinho\"",
            "text: \"Fechar o Rustinho\"",
            "visible: janela.versaoMaisNova",
            "onClicked: { janela.fecharSemBackup = true; Qt.quit() }",
        ] {
            assert!(bloco.contains(preciso), "{}: o botão sem `{preciso}`: {bloco}", f.arquivo);
        }
        for proibido in ["backup_ao_fechar", "fecharComBackup", "Api.chamar", "Sistema."] {
            assert!(!bloco.contains(proibido), "{}: o botão chama `{proibido}`: {bloco}", f.arquivo);
        }
        assert!(
            compactar(&pedaco(&f.mascara, 0, f.mascara.len())).contains("property bool fecharSemBackup: false"),
            "{}: falta a propriedade fecharSemBackup",
            f.arquivo
        );
        let p = codigo_a_partir(&f.mascara, 0, "function tentarFecharJanela(").expect("o tentarFecharJanela");
        let abre = (p..f.mascara.len()).find(|&k| f.mascara[k] == '{').unwrap();
        let primeira = (abre + 1..f.mascara.len()).find(|&k| !f.mascara[k].is_whitespace()).unwrap();
        let fim = (primeira..f.texto.len()).find(|&k| f.texto[k] == '\n').unwrap_or(f.texto.len());
        assert_eq!(
            pedaco(&f.texto, primeira, fim).trim(),
            "if (janela.fecharSemBackup && janela.erroGeral !== \"\") return true",
            "{}: a primeira instrução do tentarFecharJanela",
            f.arquivo
        );
    }
}

/// A16 (AQ-1, AR-1): o "Tentar de novo" tenta abrir de novo e, se não for o caso, faz o de hoje.
#[test]
fn t024b_a16_tentar_de_novo_tenta_abrir() {
    for f in mains() {
        let botoes: Vec<usize> =
            todas(&f.texto, 0, "text: \"Tentar de novo\"").into_iter().filter(|&p| f.mascara[p] == 't').collect();
        assert_eq!(botoes.len(), 1, "{}: o botão \"Tentar de novo\"", f.arquivo);
        let (a, b) = bloco_que_contem(&f.mascara, botoes[0]).expect("o bloco do botão");
        let bloco = compactar(&pedaco(&f.texto, a, b + 1));
        for preciso in [
            "if (Sistema.tentar_abrir_de_novo()) { janela.erroGeral = \"\"; janela.abrirBanco() }",
            "else if (janela.atualizarEstado()) janela.iniciar()",
        ] {
            assert!(bloco.contains(preciso), "{}: o botão sem `{preciso}`: {bloco}", f.arquivo);
        }
    }
}
