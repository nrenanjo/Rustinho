//! Tratamento de texto para busca: sem acentos, minúsculas, códigos compactos.

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// Prepara um texto para busca: minúsculas, sem acentos, só letras, números
/// e os sinais `.`, `-` e `/` dentro das palavras.
///
/// "Pastilha de Freio Diant. (VW)" → "pastilha de freio diant vw"
/// "Motor 1.6 8V" → "motor 1.6 8v"
pub fn normalizar(texto: &str) -> String {
    let sem_acento: String = texto
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '/') { c } else { ' ' })
        .collect();
    sem_acento
        .split_whitespace()
        .map(|palavra| palavra.trim_matches(|c| matches!(c, '.' | '-' | '/')))
        .filter(|palavra| !palavra.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Deixa só letras e números, em minúsculas e sem acentos.
/// Serve para comparar códigos: "KP-1017A" e "kp 1017a" viram "kp1017a".
pub fn compactar(texto: &str) -> String {
    texto
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Todas as palavras, sem cortar no décimo termo ou concatenar texto digitado em SQL.
pub fn palavras_json(texto: &str) -> String {
    serde_json::json!(normalizar(texto).split_whitespace().collect::<Vec<_>>()).to_string()
}

/// Uma data sem ano vale para qualquer ano, inclusive 29/02.
/// Com ano explícito, confira o calendário desse ano.
pub fn data_de_busca(t: &str) -> bool {
    fn numero(t: &str, largura: usize) -> Option<u16> {
        if t.len() != largura || !t.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        t.parse::<u16>().ok().filter(|n| *n > 0)
    }
    let Some((inicio, resto)) = t.split_once('/') else { return false };
    let Some(primeiro) = numero(inicio, 2) else { return false };
    let (mes, ano) = if let Some((m, a)) = resto.split_once('/') {
        let Some(ano) = numero(a, 4) else { return false };
        (m, ano)
    } else if resto.len() == 4 {
        return primeiro <= 12 && numero(resto, 4).is_some();
    } else {
        (resto, 2000)
    };
    let bissexto = ano % 4 == 0 && (ano % 100 != 0 || ano % 400 == 0);
    let ultimo = match numero(mes, 2) {
        Some(2) if bissexto => 29,
        Some(2) => 28,
        Some(4 | 6 | 9 | 11) => 30,
        Some(1..=12) => 31,
        _ => return false,
    };
    primeiro <= ultimo
}

/// Para as duas listas com número de documento e data. Um número após
/// “os” ou “nf” é exato. As outras palavras combinam em qualquer ordem.
#[derive(Default)]
pub struct BuscaPorCampos {
    pub numero: Option<String>,
    pub datas: Vec<String>,
    pub palavras: Vec<String>,
}

pub fn busca_por_campos(entrada: &str, sigla: &str) -> BuscaPorCampos {
    let mut busca = BuscaPorCampos::default();
    let t = normalizar(entrada);
    // Telefone, documento ou chave completos, mesmo com dígitos separados por espaços.
    if t.bytes().all(|b| b.is_ascii_digit() || matches!(b, b' ' | b'.' | b'-' | b'/')) {
        let so_numeros = compactar(&t);
        if matches!(so_numeros.len(), 10 | 11 | 14 | 44) {
            busca.palavras.push(so_numeros);
            return busca;
        }
    }
    let mut termos = t.split_whitespace().peekable();
    while let Some(palavra) = termos.next() {
        if sigla == "nf" && palavra.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            // A chave também pode vir colada em grupos, antes ou depois
            // do nome. A ordem dos dígitos faz parte da identidade da nota.
            let mut chave = compactar(palavra);
            let mut resto = termos.clone();
            while chave.len() < 44 {
                let Some(grupo) = resto.next_if(|g| g.bytes().all(|c| c.is_ascii_digit())) else { break };
                chave.push_str(grupo);
            }
            if chave.len() == 44 && chave.bytes().all(|c| c.is_ascii_digit()) {
                termos = resto;
                busca.palavras.push(chave);
                continue;
            }
        }
        if palavra == sigla
            && busca.numero.is_none()
            && termos.peek().is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        {
            busca.numero = termos.next().map(str::to_owned);
        } else if data_de_busca(palavra) {
            busca.datas.push(palavra.to_owned());
        } else {
            busca.palavras.push(palavra.to_owned());
        }
    }
    busca
}

/// Tira espaços das pontas e espaços repetidos no meio.
pub fn limpar(texto: &str) -> String {
    texto.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Quantidade de caracteres (não de bytes).
pub fn tamanho(texto: &str) -> usize {
    texto.chars().count()
}

/// Nomes alternativos de montadoras, para a busca achar "vw" e "volkswagen".
pub fn sinonimos_montadora(montadora_normalizada: &str) -> &'static [&'static str] {
    match montadora_normalizada {
        "vw" | "volks" | "volkswagen" => &["vw", "volkswagen"],
        "gm" | "chevrolet" | "chevy" => &["gm", "chevrolet"],
        "mb" | "mercedes" | "mercedes-benz" | "mercedes benz" => &["mb", "mercedes", "benz"],
        "citroen" => &["citroen"],
        "land rover" | "land-rover" => &["land rover", "landrover"],
        _ => &[],
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn normaliza_acentos_e_pontuacao() {
        assert_eq!(normalizar("Pastilha de Freio Diant. (VW)"), "pastilha de freio diant vw");
        assert_eq!(normalizar("  Coração  ÇÃO ção "), "coracao cao cao");
        assert_eq!(normalizar("Motor 1.6 8V"), "motor 1.6 8v");
        assert_eq!(normalizar("KP-1017A"), "kp-1017a");
        assert_eq!(normalizar(" - . / "), "");
        assert_eq!(normalizar("1ª linha"), "1a linha");
    }

    #[test]
    fn compacta_codigos() {
        assert_eq!(compactar("KP-1017A"), "kp1017a");
        assert_eq!(compactar("8482.20.10"), "84822010");
        assert_eq!(compactar(" 32206 a "), "32206a");
    }

    #[test]
    fn limpa_espacos() {
        assert_eq!(limpar("  Gol   G5 "), "Gol G5");
    }
}
