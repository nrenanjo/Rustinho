//! Código de barras (GTIN/EAN): conferência do dígito verificador.

/// Confere se o código de barras é um GTIN válido (8, 12, 13 ou 14 números
/// com o último dígito verificador correto).
pub fn gtin_valido(codigo: &str) -> bool {
    let digitos: Vec<u32> = codigo.chars().filter_map(|c| c.to_digit(10)).collect();
    if digitos.len() != codigo.len() || ![8, 12, 13, 14].contains(&digitos.len()) || digitos.iter().all(|d| *d == 0) {
        return false;
    }
    let (corpo, verificador) = digitos.split_at(digitos.len() - 1);
    // Da direita para a esquerda, pesos 3, 1, 3, 1...
    let soma: u32 = corpo.iter().rev().enumerate().map(|(i, d)| if i % 2 == 0 { d * 3 } else { *d }).sum();
    (10 - soma % 10) % 10 == verificador[0]
}

/// Identidade para comparação. Conserva o código original na ficha e na nota.
/// Códigos próprios e dígitos inválidos não ganham nem perdem zeros.
pub fn chave(codigo: &str) -> String {
    if gtin_valido(codigo) {
        format!("{codigo:0>14}")
    } else {
        codigo.to_owned()
    }
}

/// Grafias que podem estar nos índices de códigos de barras. O preenchimento
/// à esquerda não muda o dígito, pois os pesos partem da direita.
pub fn formas(codigo: &str) -> Vec<String> {
    if !gtin_valido(codigo) {
        return vec![codigo.to_owned()];
    }
    let significativo = codigo.trim_start_matches('0');
    [8, 12, 13, 14].into_iter().filter(|&n| n >= significativo.len()).map(|n| format!("{significativo:0>n$}")).collect()
}

/// T087 (D-T087): o que vai no `cEAN`/`cEANTrib` de um item da nota. Só um GTIN válido sai como GTIN; código vazio
/// ou que não é GTIN (o "Cód.não-GTIN" da ficha) sai "SEM GTIN", para a nota não ser rejeitada (611).
pub fn gtin_para_nota(codigo: &str) -> String {
    let limpo = limpar_codigo_barras(codigo);
    if gtin_valido(&limpo) {
        limpo
    } else {
        "SEM GTIN".to_string()
    }
}

/// T087: o código de barras preenchido que não é GTIN (a pílula "Cód.não-GTIN").
pub fn nao_gtin(codigo: &str) -> bool {
    let limpo = limpar_codigo_barras(codigo);
    !limpo.is_empty() && !gtin_valido(&limpo)
}

/// T087 (revisão de 10/12): o código de barras como fica guardado, uma regra só para a ficha, a importação e a nota.
/// Sempre sem espaços. O traço sai só quando, sem ele, o código é um GTIN válido ("789-1234567895"); no código que
/// não é GTIN ("ABC-12345") ele faz parte do código e fica, senão o segundo salvar gravaria "ABC12345" como outro.
pub fn limpar_codigo_barras(codigo: &str) -> String {
    let sem_espaco: String = codigo.chars().filter(|c| !c.is_whitespace()).collect();
    let sem_traco: String = sem_espaco.chars().filter(|c| *c != '-').collect();
    if gtin_valido(&sem_traco) {
        sem_traco
    } else {
        sem_espaco
    }
}

#[cfg(test)]
mod testes {
    use super::{gtin_para_nota, gtin_valido, limpar_codigo_barras, nao_gtin};

    #[test]
    fn t087_limpar_codigo_barras() {
        assert_eq!(limpar_codigo_barras(" 789 1234567895 "), "7891234567895");
        assert_eq!(limpar_codigo_barras("789-1234567895"), "7891234567895");
        assert_eq!(limpar_codigo_barras("ABC-12345"), "ABC-12345");
        assert_eq!(limpar_codigo_barras(" ABC -12345"), "ABC-12345");
        assert_eq!(limpar_codigo_barras("789-1234567890"), "789-1234567890"); // dígito final não confere
        assert!(!nao_gtin("789-1234567895"));
        assert_eq!(gtin_para_nota("789-1234567895"), "7891234567895");
    }

    #[test]
    fn t087_nota_so_leva_gtin_valido() {
        assert_eq!(gtin_para_nota("7891234567895"), "7891234567895");
        assert_eq!(gtin_para_nota(" 7891234567895 "), "7891234567895");
        assert_eq!(gtin_para_nota("7891234567890"), "SEM GTIN"); // dígito final não confere
        assert_eq!(gtin_para_nota("ABC123"), "SEM GTIN");
        assert_eq!(gtin_para_nota("12345"), "SEM GTIN");
        assert_eq!(gtin_para_nota(""), "SEM GTIN");
        assert!(nao_gtin("7891234567890"));
        assert!(nao_gtin("ABC123"));
        assert!(!nao_gtin("7891234567895"));
        assert!(!nao_gtin(""));
    }

    #[test]
    fn mor03_zeros_nao_identificam_peca() {
        for tamanho in [8, 12, 13, 14] {
            let zeros = "0".repeat(tamanho);
            assert!(!gtin_valido(&zeros));
            assert!(nao_gtin(&zeros));
            assert_eq!(gtin_para_nota(&zeros), "SEM GTIN");
        }
        assert!(gtin_valido("036000291452"));
    }

    #[test]
    fn mor16_so_gtin_valido_tem_grafias_equivalentes() {
        for c in ["", "0", "00000000", "036000291453", "00ABC-123", "000360002914520"] {
            assert_eq!(super::chave(c), c);
            assert_eq!(super::formas(c), [c]);
        }
        let formas = ["96385074", "000096385074", "0000096385074", "00000096385074"];
        for c in formas {
            assert_eq!(super::chave(c), formas[3]);
            assert_eq!(super::formas(c), formas);
        }
        assert_eq!(super::formas("036000291452"), ["036000291452", "0036000291452", "00036000291452"]);
        assert_eq!(super::formas("12345678901231"), ["12345678901231"]);
    }

    #[test]
    fn confere_digito() {
        assert!(gtin_valido("7891234567895"));
        assert!(gtin_valido("4006381333931"));
        assert!(gtin_valido("96385074")); // GTIN-8
        assert!(gtin_valido("036000291452")); // GTIN-12 (UPC)
        assert!(!gtin_valido("7891234567890"));
        assert!(!gtin_valido("123"));
        assert!(!gtin_valido("789123456789A"));
        assert!(!gtin_valido(""));
    }
}
