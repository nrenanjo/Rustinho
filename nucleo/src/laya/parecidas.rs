//! Descrições de peças parecidas: palavras com peso, dicionário de abreviações, medidas, lados opostos e código igual.
//!
//! Não usa inteligência artificial. A nota, de 0 a 1, ordena as peças; não prova que é a mesma peça. É a busca melhorada do
//! estudo do Laya (`busca_nova.py`), com as mesmas contas, conferida em descrições públicas contra a original.
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

/// Quanto vale uma abreviação fora do dicionário.
const PARCIAL: f64 = 0.75;
/// Parte da nota que olha só a descrição mais curta.
const CONTIDA: f64 = 0.35;
/// Multiplica a nota quando medida ou lado se contradizem.
const CONTRA: f64 = 0.35;
/// Nota de partida quando dividem um código raro escrito na descrição, e em quantas peças, no máximo, ele ainda é raro.
const REF: f64 = 0.6;
const REF_RARA: u32 = 12;
/// Multiplica a nota quando as duas têm código escrito e nenhum combina.
const SEM_REF: f64 = 0.75;
/// Nota de partida quando o código do fornecedor é o mesmo ou está na descrição.
const CODIGO: f64 = 0.85;
/// Multiplicam a nota: NCM diferentes, marcas de casas diferentes e o mesmo fornecedor com outro código.
const NCM_OUTRO: f64 = 0.8;
const MARCA_OUTRA: f64 = 0.6;
const MESMO_FORNECEDOR: f64 = 0.6;

const UNIDADES: [(&str, &str); 25] = [
    ("AMPERES", "A"),
    ("AMPERE", "A"),
    ("AMP", "A"),
    ("A", "A"),
    ("VOLTS", "V"),
    ("VOLT", "V"),
    ("V", "V"),
    ("WATTS", "W"),
    ("W", "W"),
    ("LITROS", "L"),
    ("LITRO", "L"),
    ("LTS", "L"),
    ("LT", "L"),
    ("L", "L"),
    ("GRAMAS", "G"),
    ("GR", "G"),
    ("G", "G"),
    ("MTS", "M"),
    ("MT", "M"),
    ("M", "M"),
    ("MM", "MM"),
    ("CM", "CM"),
    ("ML", "ML"),
    ("KG", "KG"),
    ("DOT", "DOT"),
];
const DIRECAO: [&str; 9] = ["TERMINAL", "BARRA", "CAIXA", "BOMBA", "COLUNA", "SETOR", "BRACO", "FLUIDO", "OLEO"];

struct Dicionario {
    formas: HashMap<String, String>,
    opostos: Vec<Vec<String>>,
    /// Marca → casa: marcas da mesma casa não se contradizem.
    marcas: HashMap<String, usize>,
    ligacoes: BTreeSet<String>,
}

fn dicionario() -> &'static Dicionario {
    static D: OnceLock<Dicionario> = OnceLock::new();
    D.get_or_init(|| {
        let v: Value = serde_json::from_str(include_str!("../recursos/laya/abreviacoes.json")).unwrap_or_default();
        let palavras = |v: &Value| v.as_str().unwrap_or("").split(' ').map(String::from).collect::<Vec<_>>();
        let lista = |v: &Value| v.as_array().into_iter().flatten().map(palavras).collect::<Vec<_>>();
        let formas = v["formas"].as_object().into_iter().flatten();
        Dicionario {
            formas: formas.flat_map(|(longa, c)| palavras(c).into_iter().map(|c| (c, longa.clone()))).collect(),
            opostos: lista(&v["opostos"]),
            marcas: lista(&v["marcas"])
                .into_iter()
                .enumerate()
                .flat_map(|(n, m)| m.into_iter().map(move |m| (m, n)))
                .collect(),
            ligacoes: palavras(&v["ligacoes"]).into_iter().collect(),
        }
    })
}

/// Maiúsculas sem acento, só letras e algarismos, separados por um espaço.
pub fn normalizar(texto: &str) -> String {
    let limpo: String = texto
        .nfkd()
        .filter(char::is_ascii)
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { ' ' })
        .collect();
    limpo.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn so_numeros(t: &str) -> bool {
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
}
fn so_letras(t: &str) -> bool {
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphabetic())
}
fn tem_numero(t: &str) -> bool {
    t.bytes().any(|b| b.is_ascii_digit())
}
fn ano(t: &str) -> bool {
    t.len() == 4 && so_numeros(t) && (t.starts_with("19") || t.starts_with("20"))
}
/// De quantos algarismos é o número.
fn algarismos(t: &str, de: usize, ate: usize) -> bool {
    (de..=ate).contains(&t.len()) && so_numeros(t)
}
fn unidade(t: &str) -> Option<&'static str> {
    UNIDADES.iter().find(|(u, _)| *u == t && t != "DOT").map(|(_, c)| *c)
}
/// "12.5AMP" → ("12.5", "AMP"): até 4 algarismos, o decimal e o resto. 38631A é código, não ampère.
fn numero_e_resto(t: &str) -> Option<(&str, &str)> {
    let n = t.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 || n > 4 {
        return None;
    }
    let decimal = t[n..].strip_prefix('.').map_or(0, |r| r.bytes().take_while(u8::is_ascii_digit).count());
    Some(t.split_at(if decimal > 0 { n + 1 + decimal } else { n }))
}
/// A medida escrita junto: "90A", "12.5MM", "4DOT".
fn medida(t: &str) -> Option<(f64, &'static str)> {
    let (n, u) = numero_e_resto(t)?;
    let u = UNIDADES.iter().find(|(escrita, certa)| *escrita == u && escrita == certa)?.1;
    Some((n.parse().ok()?, u))
}

/// Dois anos curtos em ordem: 95 e 99, 08 e 12, 93 e 03. 90 e 14 não: é mais fácil ser 90 ampères.
fn anos(a: &str, b: &str) -> bool {
    let (Ok(a), Ok(b)) = (a.parse::<i32>(), b.parse::<i32>()) else { return false };
    60 <= a && a < b || a < b && b <= 30 || a >= 60 && b <= 30 && b + 100 - a <= 16
}

/// Troca, da esquerda para a direita, o começo do que resta: a regra devolve quantas palavras usou e o que fica no lugar.
fn trocar(t: Vec<String>, regra: impl Fn(&[&str], &[String]) -> Option<(usize, Vec<String>)>) -> Vec<String> {
    let mut saida: Vec<String> = Vec::with_capacity(t.len());
    let mut i = 0;
    while i < t.len() {
        let resto: Vec<&str> = t[i..].iter().take(6).map(String::as_str).collect();
        match regra(&resto, &saida) {
            Some((n, novas)) => {
                saida.extend(novas);
                i += n;
            }
            None => {
                saida.push(t[i].clone());
                i += 1;
            }
        }
    }
    saida
}

fn uma(s: impl Into<String>) -> Vec<String> {
    vec![s.into()]
}

/// Junta o que a descrição escreve separado (medidas, L/D, C/) e tira a faixa de anos. "" marca o lugar do que saiu.
fn juntar(nome: &str) -> Vec<String> {
    let t: Vec<String> = nome.split(' ').map(String::from).collect();
    let t = trocar(t, |r, _| match r {
        ["L", x @ ("D" | "E"), ..] => Some((2, uma(format!("L{x}")))),
        _ => None,
    });
    let t = trocar(t, |r, antes| match r {
        ["EM", "DIAN" | "DIANT" | "DIANTE", ..] => Some((2, uma(""))),
        ["DIANTE", ..] if antes.last().is_some_and(|a| ano(a)) => Some((1, uma(""))),
        _ => None,
    });
    let t = trocar(t, |r, _| match r {
        ["FRAS", "LE", ..] => Some((2, uma("FRASLE"))),
        ["METAL", "LEVE", ..] => Some((2, uma("METALLEVE"))),
        _ => None,
    });
    let t = trocar(t, |r, _| match r {
        ["DOT", n, ..] if so_numeros(n) => Some((2, uma(format!("{n}DOT")))),
        [d, ..] if d.strip_prefix("DOT").is_some_and(so_numeros) => Some((1, uma(format!("{}DOT", &d[3..])))),
        _ => None,
    });
    let t = dimensoes(t);
    // 2009 A 2012 e 1.6 A 2.0 são faixas; 90 A 14V é ampère.
    let sem_unidade = |depois: Option<&&str>| depois.is_none_or(|u| unidade(u).is_none());
    let t = trocar(t, |r, _| match r {
        [a, "A", b, ..] if ano(a) && ano(b) => Some((2, uma(*a))),
        _ => None,
    });
    let t = trocar(t, |r, _| match r {
        [a, "A", b, ..] if ano(a) && algarismos(b, 2, 2) && sem_unidade(r.get(3)) => Some((2, uma(*a))),
        _ => None,
    });
    let t = trocar(t, |r, _| match r {
        [a, "A", b, ..] if algarismos(a, 2, 2) && algarismos(b, 2, 2) && sem_unidade(r.get(3)) && anos(a, b) => {
            Some((2, uma(*a)))
        }
        _ => None,
    });
    let um = |x: &str| algarismos(x, 1, 1);
    let t = trocar(t, |r, _| match r {
        [a, b, "A", c, d, ..] if um(a) && um(b) && um(c) && um(d) => Some((3, vec![a.to_string(), b.to_string()])),
        _ => None,
    });
    // 7,5A e 12,5A, mas não 1.6 90A; depois, 0,5L, que virou 0 5L.
    let decimal = |t: Vec<String>, inteiro: usize, fracao: usize, quais: &'static [&'static str]| {
        trocar(t, move |r, _| match r {
            [a, b, u, ..] if algarismos(a, 1, inteiro) && algarismos(b, 1, fracao) && quais.contains(u) => {
                Some((3, uma(format!("{a}.{b}{u}"))))
            }
            [a, b, ..] if algarismos(a, 1, inteiro) => {
                let n = b.bytes().take_while(u8::is_ascii_digit).count();
                ((1..=fracao).contains(&n) && quais.contains(&&b[n..])).then(|| (2, uma(format!("{a}.{b}"))))
            }
            _ => None,
        })
    };
    let t = decimal(t, 2, 1, &["A", "AMP", "AMPERE", "AMPERES"]);
    let t = decimal(t, 1, 3, &["L", "LT", "LTS", "LITRO", "LITROS", "KG"]);
    let t = trocar(t, |r, _| {
        let (n, resto) = numero_e_resto(r[0])?;
        if resto.is_empty() {
            return Some((2, uma(format!("{n}{}", unidade(r.get(1)?)?))));
        }
        Some((1, uma(format!("{n}{}", unidade(resto)?))))
    });
    let t = trocar(t, |r, _| match r {
        ["SEMI", s, ..] if s.starts_with("SINT") => Some((2, uma(format!("SEMIS{s}")))),
        _ => None,
    });
    trocar(t, |r, _| {
        let letra = r.get(1).is_some_and(|x| x.starts_with(|c: char| c.is_ascii_uppercase()));
        match r[0] {
            "S" if letra => Some((1, uma("SEM"))),
            "C" if letra => Some((1, uma("COM"))),
            _ => None,
        }
    })
}

/// 110 X 140 X 12 → 110X140X12.
fn dimensoes(t: Vec<String>) -> Vec<String> {
    let comeca = |x: Option<&String>| x.is_some_and(|x| x.starts_with(|c: char| c.is_ascii_digit()));
    let termina = |x: &str| x.ends_with(|c: char| c.is_ascii_digit());
    let mut saida: Vec<String> = Vec::with_capacity(t.len());
    let mut i = 0;
    while i < t.len() {
        let mut atual = t[i].clone();
        i += 1;
        loop {
            if termina(&atual) && t.get(i).is_some_and(|x| x == "X") && comeca(t.get(i + 1)) {
                atual = format!("{atual}X{}", t[i + 1]);
                i += 2;
            } else if termina(&atual)
                && t.get(i)
                    .and_then(|x| x.strip_prefix('X'))
                    .is_some_and(|x| x.starts_with(|c: char| c.is_ascii_digit()))
                || atual.strip_suffix('X').is_some_and(termina) && comeca(t.get(i))
            {
                atual.push_str(&t[i]);
                i += 1;
            } else {
                break;
            }
        }
        saida.push(atual);
    }
    saida
}

/// A palavra anterior, também abreviada e sem contar DE ou DA, é das que se juntam a "direção"?
fn pede_direcao(antes: &[String]) -> bool {
    let d = dicionario();
    let w = antes.iter().rev().find(|x| !d.ligacoes.contains(*x)).map_or("", String::as_str);
    let inteira = d.formas.get(w).map_or(w, String::as_str);
    let quais = || DIRECAO.iter();
    quais().any(|x| *x == inteira) || w.len() >= 4 && quais().any(|x| x.starts_with(w))
}

/// DIR, SUP e LD: lado ou posição, a não ser que o resto mostre outra coisa.
///
/// LD com o lado escrito, junto ou longe, é "lado": LD ESQ, LD E, LD MOT (motorista) e LD DIANT LE são o esquerdo. LD
/// sozinho é o direito; LD LE, juntos, são os dois. DIR só é direção depois de TERMINAL, CX, BARRA DE e afins, e se o lado
/// também estiver escrito.
fn conforme_o_resto(t: Vec<String>) -> Vec<String> {
    let os_dois = || Some(vec!["DIREITO".to_string(), "ESQUERDO".to_string()]);
    let t = trocar(t, |r, _| match r {
        ["LD", "E" | "A", "LE", ..] | ["LE", "E" | "A", "LD", ..] => Some((3, os_dois()?)),
        ["LD", "LE", ..] | ["LE", "LD", ..] => Some((2, os_dois()?)),
        _ => None,
    });
    let t = trocar(t, |r, _| match r {
        ["LD" | "LADO", "D", "E", ..] | ["LD" | "LADO", "E", "D" | "LE", ..] => Some((3, os_dois()?)),
        _ => None,
    });
    let t = trocar(t, |r, _| match r {
        ["LD" | "LADO", "E" | "ESQ" | "ESQUERDO" | "ESQUERDA" | "MOT" | "MOTORISTA", ..] => Some((2, uma("ESQUERDO"))),
        _ => None,
    });
    let t = trocar(t, |r, _| match r {
        ["LD" | "LADO", "D" | "DIR" | "DIREITO" | "DIREITA" | "PASS" | "PASSAGEIRO", ..] => Some((2, uma("DIREITO"))),
        _ => None,
    });
    let t = trocar(t, |r, _| match r {
        [x @ ("ESQ" | "ESQUERDO" | "ESQUERDA" | "DIR" | "DIREITO" | "DIREITA"), "LD" | "LADO", ..] => {
            Some((2, uma(*x)))
        }
        _ => None,
    });
    let tem = |quais: &[&str]| t.iter().any(|x| quais.contains(&x.as_str()));
    let lado = tem(&["ESQ", "ESQUERDO", "ESQUERDA", "LE", "DIREITO", "DIREITA"]);
    let mut saida = Vec::with_capacity(t.len());
    for (i, x) in t.iter().enumerate() {
        let repete = t[i + 1..].contains(x);
        saida.push(match x.as_str() {
            "DIR" if repete || lado && pede_direcao(&t[..i]) => "DIRECAO".to_string(),
            "DIR" => "DIREITO".to_string(),
            "SUP" if repete || i == 0 || tem(&["INF", "INFER", "INFERIOR", "SUPERIOR"]) => "SUPORTE".to_string(),
            "SUP" => "SUPERIOR".to_string(),
            "LD" if lado || tem(&["DIR"]) => continue, // o lado está escrito em outro lugar: LD DIANT ESQ
            "LD" if tem(&["MOTORISTA"]) => "ESQUERDO".to_string(),
            "LD" => "DIREITO".to_string(),
            _ => x.clone(),
        });
    }
    saida
}

/// As palavras que contam de uma descrição normalizada.
pub fn palavras(nome: &str) -> Vec<String> {
    let d = dicionario();
    let t: Vec<String> = juntar(nome).into_iter().filter(|x| !x.is_empty()).collect();
    let mut saida = Vec::with_capacity(t.len());
    for x in conforme_o_resto(t) {
        let mut x = d.formas.get(&x).cloned().unwrap_or(x);
        if x.len() > 4 && x.ends_with('S') && so_letras(&x) && !d.marcas.contains_key(&x) {
            x.pop(); // plural
        }
        if !d.ligacoes.contains(&x) {
            saida.push(x);
        }
    }
    saida
}

/// O código do fornecedor só serve de sinal se for comprido e tiver número.
fn codigo_util(codigo: &str) -> String {
    let c: String = codigo.chars().flat_map(char::to_uppercase).filter(char::is_ascii_alphanumeric).collect();
    let c = c.trim_start_matches('0');
    if c.len() >= 5 && tem_numero(c) {
        c.to_string()
    } else {
        String::new()
    }
}

fn dimensao(t: &str) -> Option<&str> {
    let numeros = t.trim_end_matches(|c: char| c.is_ascii_uppercase());
    (numeros.contains('X') && numeros.split('X').all(so_numeros)).then_some(numeros)
}

/// Um pedaço com cara de código de fábrica: tem número e não é medida, dimensão nem ano.
fn referencia(t: &str) -> bool {
    let eletrica = || {
        let v: Vec<&str> = t.split_inclusive(['V', 'A', 'W']).collect();
        v.len() == 2
            && v.iter().all(|x| so_numeros(x.trim_end_matches(['V', 'A', 'W'])) && !so_numeros(x) && x.len() >= 2)
    };
    let rosca =
        || t.strip_prefix('M').and_then(|r| r.split_once('X')).is_some_and(|(a, b)| so_numeros(a) && so_numeros(b));
    tem_numero(t)
        && t.len() >= if so_numeros(t) { 4 } else { 3 }
        && medida(t).is_none()
        && !(dimensao(t).is_some() || rosca() || ano(t) || t.strip_suffix("DOT").is_some_and(so_numeros) || eletrica())
}

/// "ROLAM" por "ROLAMENTO", "PLTO" por "PLATO": mesma letra inicial e as letras na ordem.
fn abrevia(curta: &str, longa: &str) -> bool {
    if !(3 <= curta.len()
        && curta.len() < longa.len()
        && curta.as_bytes()[0] == longa.as_bytes()[0]
        && so_letras(curta)
        && so_letras(longa))
    {
        return false;
    }
    let mut resto = longa.bytes();
    longa.starts_with(curta) || curta.len() >= 4 && curta.bytes().all(|c| resto.any(|r| r == c))
}

/// Uma descrição pronta para comparar.
pub struct Peca {
    conjunto: BTreeSet<String>,
    refs: Vec<String>,
    medidas: Vec<(&'static str, f64)>,
    lados: Vec<Vec<String>>,
    com: Vec<String>,
    sem: Vec<String>,
    marcas: Vec<usize>,
    corrido: String,
    codigo: String,
    ncm: String,
    fornecedor: String,
}

impl Peca {
    /// `nome` já normalizado; `codigo` é o do fornecedor; `ncm` e `fornecedor` podem ficar vazios.
    pub fn nova(nome: &str, codigo: &str, ncm: &str, fornecedor: &str) -> Peca {
        let d = dicionario();
        let termos = palavras(nome);
        let depois = |de: &str| termos.windows(2).filter(|w| w[0] == de).map(|w| w[1].clone()).collect();
        let (com, sem) = (depois("COM"), depois("SEM"));
        let marcas = termos.iter().filter_map(|t| d.marcas.get(t).copied()).collect();
        let conjunto: BTreeSet<String> = termos.into_iter().filter(|t| t != "COM").collect();
        Peca {
            refs: conjunto.iter().filter(|t| referencia(t)).cloned().collect(),
            medidas: conjunto.iter().filter_map(|t| medida(t).map(|(n, u)| (u, n))).collect(),
            lados: d.opostos.iter().map(|o| o.iter().filter(|x| conjunto.contains(*x)).cloned().collect()).collect(),
            com,
            sem,
            marcas,
            corrido: nome.replace(' ', ""),
            codigo: codigo_util(codigo),
            ncm: if algarismos(ncm, 8, 8) && ncm.bytes().any(|b| b != b'0') { ncm.to_string() } else { String::new() },
            fornecedor: fornecedor.to_string(),
            conjunto,
        }
    }

    /// Tem ao menos uma palavra de verdade? Só códigos e números, a busca comum resolve sozinha.
    pub fn tem_palavra(&self) -> bool {
        self.conjunto.iter().any(|t| t.len() >= 3 && so_letras(t))
    }

    fn mesmo_codigo(&self, b: &Peca) -> bool {
        // Cada fornecedor numera o próprio catálogo. Uma referência impressa na descrição é outro sinal.
        let mesmo_fornecedor = !self.fornecedor.is_empty() && self.fornecedor == b.fornecedor;
        !self.codigo.is_empty() && (mesmo_fornecedor && self.codigo == b.codigo || b.corrido.contains(&self.codigo))
            || !b.codigo.is_empty() && self.corrido.contains(&b.codigo)
    }

    fn contradiz(&self, b: &Peca) -> bool {
        let cruza = |x: &[String], y: &[String]| x.iter().any(|t| y.contains(t));
        let mut medidas_a = self.conjunto.iter().filter_map(|x| dimensao(x));
        let medidas_b = b.conjunto.iter().filter_map(|x| dimensao(x));
        cruza(&self.com, &b.sem) // C/ABS contra S/ABS
            || cruza(&self.sem, &b.com)
            || (medidas_a.clone().next().is_some()
                && medidas_b.clone().next().is_some()
                && !medidas_a.any(|x| medidas_b.clone().any(|y| x == y)))
            || self.medidas.iter().any(|(u, _)| {
                let da = |p: &Peca| p.medidas.iter().filter(|m| m.0 == *u).map(|m| m.1).collect::<Vec<_>>();
                let outras = da(b);
                !outras.is_empty() && !da(self).iter().any(|n| outras.contains(n))
            })
            || self.lados.iter().zip(&b.lados).any(|(x, y)| !x.is_empty() && !y.is_empty() && !cruza(x, y))
    }
}

/// O peso de cada palavra, pelo cadastro: palavra rara diz mais.
#[derive(Default)]
pub struct Pesos {
    vezes: HashMap<String, u32>,
    quantas: u32,
}

impl Pesos {
    pub fn acrescentar(&mut self, p: &Peca) {
        for t in &p.conjunto {
            *self.vezes.entry(t.clone()).or_default() += 1;
        }
        self.quantas += 1;
    }

    fn vezes(&self, t: &str) -> u32 {
        self.vezes.get(t).copied().unwrap_or(0)
    }

    fn peso(&self, t: &str) -> f64 {
        (f64::from(self.quantas + 2) / f64::from(self.vezes(t) + 1)).ln()
    }

    /// O quanto as duas descrições se parecem, de 0 a 1.
    pub fn nota(&self, a: &Peca, b: &Peca) -> f64 {
        if a.conjunto.is_empty() || b.conjunto.is_empty() {
            return 0.0;
        }
        let soma = |p: &Peca| p.conjunto.iter().map(|t| self.peso(t)).sum::<f64>();
        let (pa, pb) = (soma(a), soma(b));
        let comum: f64 = a.conjunto.intersection(&b.conjunto).map(|t| self.peso(t)).sum();
        let (mut ganho_a, mut ganho_b) = (comum, comum);
        let mut livres: Vec<&String> = b.conjunto.difference(&a.conjunto).collect();
        let codigo = |t: &str| t.len() >= 5 && tem_numero(t);
        for t in a.conjunto.difference(&b.conjunto) {
            if let Some(i) = livres.iter().position(|u| abrevia(t, u) || abrevia(u, t)) {
                ganho_a += PARCIAL * self.peso(t);
                ganho_b += PARCIAL * self.peso(livres.remove(i));
            } else if codigo(t) && b.corrido.contains(t.as_str()) {
                ganho_a += PARCIAL * self.peso(t); // 32 206 e 32206
            }
        }
        for u in livres {
            if codigo(u) && a.corrido.contains(u.as_str()) {
                ganho_b += PARCIAL * self.peso(u);
            }
        }
        let parte = |g: f64, p: f64| if p != 0.0 { g / p } else { 0.0 };
        let dos_dois = parte(ganho_a + ganho_b, pa + pb);
        let do_curto = parte(ganho_a, pa).max(parte(ganho_b, pb));
        let mut n = (1.0 - CONTIDA) * dos_dois + CONTIDA * do_curto * (0.5 + dos_dois).min(1.0);
        let iguais: Vec<&String> = a.refs.iter().filter(|t| b.refs.contains(t)).collect();
        if a.mesmo_codigo(b) {
            n = CODIGO + (1.0 - CODIGO) * n;
        } else if iguais.iter().any(|t| self.vezes(t) <= REF_RARA) {
            n = REF + (1.0 - REF) * n;
        } else if !a.refs.is_empty()
            && !b.refs.is_empty()
            && iguais.is_empty()
            && !a.refs.iter().any(|t| b.corrido.contains(t.as_str()))
            && !b.refs.iter().any(|t| a.corrido.contains(t.as_str()))
        {
            n *= SEM_REF;
        }
        if a.contradiz(b) {
            n *= CONTRA;
        }
        if !a.marcas.is_empty() && !b.marcas.is_empty() && !a.marcas.iter().any(|m| b.marcas.contains(m)) {
            n *= MARCA_OUTRA;
        }
        if !a.ncm.is_empty() && !b.ncm.is_empty() && a.ncm != b.ncm {
            n *= NCM_OUTRO;
        }
        // Um fornecedor quase nunca vende a mesma peça com dois códigos. Código curto demais não diz nada.
        let dois_codigos = !a.codigo.is_empty() && !b.codigo.is_empty() && !a.mesmo_codigo(b);
        if !a.fornecedor.is_empty() && a.fornecedor == b.fornecedor && dois_codigos {
            n *= MESMO_FORNECEDOR;
        }
        n.min(1.0)
    }
}
