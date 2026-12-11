//! 016, item 1 (T037; decisões D9 e D10): o nome que o assistente das pendências propõe para uma peça nova.
//!
//! - **D9, o código original grudado:** muitas notas trazem a descrição como `CÓDIGO - NOME` (ex.:
//!   `000 430 20 70 - SILENCIOSO VALVULA APU`). Quando a descrição casa com a regra, a tabela propõe o nome = o resto
//!   e o código original = o código, e mostra o texto do XML embaixo. O Rustinho nunca escreve um nome que não esteja
//!   no XML: o resto volta literal, sem tirar nem pôr nada.
//! - **D10, "vale conferir":** um nome muito abreviado (`V.SOL.CAM.VW.FORD 2000> 24V.`) ganha a marca, que nunca
//!   bloqueia.
//!
//! As duas são só pela especificação: os limiares ficam nas constantes abaixo, e a T004 os confere nas descrições
//! reais (ela depende da cópia congelada do banco do dono, que ainda não foi feita).

/// D9: o código tem no máximo 30 caracteres.
pub const CODIGO_MAX: usize = 30;
/// D9: o código tem no máximo 4 grupos (separados por espaço).
pub const GRUPOS_MAX: usize = 4;
/// D9: o resto tem pelo menos 2 palavras.
pub const RESTO_MIN_PALAVRAS: usize = 2;
/// D10: com 3 ou mais pontos de abreviação, vale conferir.
pub const PONTOS_MIN: usize = 3;
/// D10: com menos de 4 letras por palavra, em média, vale conferir.
pub const MEDIA_MIN: f64 = 4.0;
/// D10: com menos de 8 letras, vale conferir.
pub const LETRAS_MIN: usize = 8;

/// O separador entre o código e o nome (a primeira ocorrência).
const SEPARADOR: &str = " - ";

/// D9: a descrição separada em código original e nome proposto. Os dois são pedaços do texto do XML.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodigoGrudado<'a> {
    pub codigo: &'a str,
    pub resto: &'a str,
}

/// D9: separa `CÓDIGO - RESTO` na primeira ocorrência de " - ". Devolve `None` quando a descrição não casa com a
/// regra (o nome proposto é então a descrição inteira, como hoje).
pub fn separar_codigo_grudado(descricao: &str) -> Option<CodigoGrudado<'_>> {
    let i = descricao.find(SEPARADOR)?;
    let codigo = &descricao[..i];
    let resto = &descricao[i + SEPARADOR.len()..];
    (codigo_valido(codigo) && resto.split_whitespace().count() >= RESTO_MIN_PALAVRAS)
        .then_some(CodigoGrudado { codigo, resto })
}

/// O código da D9: de 1 a 30 caracteres, pelo menos um dígito, só `A-Z`, `0-9`, espaço, `.`, `/` e `-`, e no máximo
/// 4 grupos. Sem espaço sobrando nas pontas (senão os grupos não batem com o que se vê).
fn codigo_valido(codigo: &str) -> bool {
    let tamanho = codigo.chars().count();
    (1..=CODIGO_MAX).contains(&tamanho)
        && codigo.trim() == codigo
        && codigo.chars().any(|c| c.is_ascii_digit())
        && codigo.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || " ./-".contains(c))
        && codigo.split_whitespace().count() <= GRUPOS_MAX
}

/// D10: o nome merece uma conferida? Marca com 3 ou mais pontos de abreviação (um "." logo depois de uma letra), ou
/// com média menor que 4 letras por palavra (as palavras separadas por espaço e por "."), ou com menos de 8 letras.
/// Nos limites exatos (2 pontos, média 4, 8 letras) não marca.
pub fn vale_conferir(nome: &str) -> bool {
    let mut pontos = 0;
    let mut anterior_letra = false;
    for c in nome.chars() {
        if c == '.' && anterior_letra {
            pontos += 1;
        }
        anterior_letra = c.is_alphabetic();
    }
    let letras = nome.chars().filter(|c| c.is_alphabetic()).count();
    let palavras = nome.split(|c: char| c.is_whitespace() || c == '.').filter(|p| !p.is_empty()).count();
    let media = if palavras == 0 { 0.0 } else { letras as f64 / palavras as f64 };
    pontos >= PONTOS_MIN || media < MEDIA_MIN || letras < LETRAS_MIN
}

#[cfg(test)]
mod testes {
    use super::*;

    fn separa(descricao: &str) -> Option<(&str, &str)> {
        separar_codigo_grudado(descricao).map(|g| (g.codigo, g.resto))
    }

    /// N-35: os exemplos do mockup com "no XML" (b, c, d, e, g) dão o código e o resto certos, e o resto é literal.
    #[test]
    fn n35_exemplos_do_mockup() {
        let casos = [
            (
                "N 000935 016002 - PORCA CASTELO ALTA - M16X1 5X19MM CH",
                "N 000935 016002",
                "PORCA CASTELO ALTA - M16X1 5X19MM CH",
            ),
            (
                "176815X - JOGO PRISIONEIRO CUBO TRAS M12X1 75X60MM C",
                "176815X",
                "JOGO PRISIONEIRO CUBO TRAS M12X1 75X60MM C",
            ),
            ("000 430 20 70 - SILENCIOSO VALVULA APU", "000 430 20 70", "SILENCIOSO VALVULA APU"),
            ("000 477 13 02 - FILTRO SEPARADOR DE AGUA", "000 477 13 02", "FILTRO SEPARADOR DE AGUA"),
            ("5-280X - CRUZETA CARDAN 49,2X154,9MM", "5-280X", "CRUZETA CARDAN 49,2X154,9MM"),
        ];
        for (descricao, codigo, resto) in casos {
            assert_eq!(separa(descricao), Some((codigo, resto)), "{descricao}");
            // Nunca um nome que não esteja no XML: o resto é um pedaço literal da descrição.
            assert!(descricao.ends_with(resto));
        }
        // Os do mockup sem código grudado (a e f) não separam.
        assert_eq!(separa("V.SOL.CAM.VW.FORD 2000> 24V."), None);
        assert_eq!(separa("RET.CUBO DIANT.110X140X12"), None);
    }

    /// N-35: os casos em que a regra não separa.
    #[test]
    fn n35_nao_separa() {
        // O código sem dígito (o M-49 aceitaria).
        assert_eq!(separa("ABC - PORCA CASTELO"), None);
        // 31 caracteres no código; 30 ainda separa.
        let trinta = "1".repeat(30);
        let trinta_e_um = "1".repeat(31);
        assert!(separa(&format!("{trinta} - PORCA CASTELO")).is_some());
        assert_eq!(separa(&format!("{trinta_e_um} - PORCA CASTELO")), None);
        // 5 grupos; 4 ainda separa.
        assert!(separa("1 2 3 4 - PORCA CASTELO").is_some());
        assert_eq!(separa("1 2 3 4 5 - PORCA CASTELO"), None);
        // Caractere fora da lista (minúscula, vírgula, barra invertida, "*").
        assert_eq!(separa("12a - PORCA CASTELO"), None);
        assert_eq!(separa("1,2 - PORCA CASTELO"), None);
        assert_eq!(separa("12\\3 - PORCA CASTELO"), None);
        assert_eq!(separa("12* - PORCA CASTELO"), None);
        // O resto com 1 palavra (o M-50 aceitaria).
        assert_eq!(separa("123 - PORCA"), None);
        assert_eq!(separa("123 - PORCA   "), None);
        // Sem o separador com os espaços.
        assert_eq!(separa("123-PORCA CASTELO"), None);
        assert_eq!(separa("123 -PORCA CASTELO"), None);
        // Código vazio ou com espaço sobrando na ponta.
        assert_eq!(separa(" - PORCA CASTELO"), None);
        assert_eq!(separa(" 123 - PORCA CASTELO"), None);
        assert_eq!(separa(""), None);
    }

    /// N-35: os falsos positivos da D9, documentados. Os seis primeiros casam com a regra (por isso a T004 mede nos
    /// dados reais, e a tabela sempre mostra o texto do XML embaixo, com o nome editável). "90 GRAUS - COTOVELO" não
    /// casa pela regra literal: o resto "COTOVELO" tem 1 palavra só. (A matriz dizia "os 7 casam"; vale a regra da D9,
    /// registrado no R3 do plano do item 1.)
    #[test]
    fn n35_falsos_positivos_documentados() {
        for d in [
            "24V - LAMPADA H4",
            "12V - BUZINA CARACOL",
            "H4 - LAMPADA 24V",
            "M16X1 - PORCA CASTELO",
            "2 - JOGO DE JUNTAS",
            "1/2 - LUVA ROSCA",
        ] {
            assert!(separa(d).is_some(), "{d}");
        }
        assert_eq!(separa("90 GRAUS - COTOVELO"), None);
    }

    /// N-36: os três critérios da D10 e os limites exatos.
    #[test]
    fn n36_vale_conferir() {
        // Mockup: a e f marcam; b, c, d, e e g não.
        assert!(vale_conferir("V.SOL.CAM.VW.FORD 2000> 24V."));
        assert!(vale_conferir("RET.CUBO DIANT.110X140X12"));
        for nome in [
            "PORCA CASTELO ALTA M16X1 5X19MM",
            "JOGO PRISIONEIRO CUBO TRAS M12X1 75X60MM",
            "SILENCIOSO VALVULA APU",
            "FILTRO SEPARADOR DE AGUA",
            "CRUZETA CARDAN 49,2X154,9MM",
        ] {
            assert!(!vale_conferir(nome), "{nome}");
        }
        // Só pelos pontos: 3 marcam, 2 não (o M-51 marcaria com 2). Média 4, 16 letras.
        assert!(vale_conferir("AB. CDEF. GHIJ. KLMNOP"));
        assert!(!vale_conferir("AB. CDEF. GHIJ KLMNOP"));
        // Só pela média: 10 letras em 3 palavras marca; média exatamente 4 não.
        assert!(vale_conferir("ABC DEF GHIJ"));
        assert!(!vale_conferir("ABCD EFGH IJKL"));
        // Só pelas letras: 7 marca, 8 não.
        assert!(vale_conferir("ABCDEFG"));
        assert!(!vale_conferir("ABCD EFGH"));
        // O ponto depois de número não é de abreviação (24 letras em 4 palavras; 28 em 7, média 4).
        assert!(!vale_conferir("PARAFUSO SEXTAVADO 1. ARRUELA"));
        assert!(!vale_conferir("PARAFUSO SEXTAVADO 1. 2. 3. ARRUELA LISA"));
        // Vazio e só números: marcam (menos de 8 letras), sem dividir por zero.
        assert!(vale_conferir(""));
        assert!(vale_conferir("123 456"));
        // Letras acentuadas contam como letras.
        assert!(!vale_conferir("ÓLEO HIDRÁULICO"));
    }
}
