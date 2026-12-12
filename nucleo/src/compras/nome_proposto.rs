//! 016, item 1 (T037; decisões D9 e D10): o nome que o assistente das pendências propõe para uma peça nova.
//!
//! - **D9, o código original grudado:** muitas notas trazem a descrição como `CÓDIGO - NOME` (ex.:
//!   `000 430 20 70 - SILENCIOSO VALVULA APU`). Quando a descrição casa com a regra, a tabela propõe o nome = o resto
//!   e o código original = o código, e mostra o texto do XML embaixo. O Rustinho nunca escreve um nome que não esteja
//!   no XML: o resto volta literal, sem tirar nem pôr nada.
//! - **D10, "vale conferir":** um nome muito abreviado (`V.SOL.CAM.VW.FORD 2000> 24V.`) ganha a marca, que nunca
//!   bloqueia.
//!
//! Os limiares ficam nas constantes abaixo. A T004 (11/12) os conferiu nas 3.284 descrições distintas das compras e
//! pendências reais, numa cópia congelada, e ajustou duas coisas:
//! - **D9:** 15 descrições do tipo `03899ROL ROLAMENTO CARDAN - C/ SUPORTE - SAB` separavam um "código" com palavras
//!   dentro. Agora um grupo só de letras com 4 ou mais (`ROLAMENTO`, `CABO`) tira a descrição da regra. As 605 que
//!   continuam separando são todas código de verdade (`000 430 20 70`, `2T0198156`, `N 000127 008203`).
//! - **D10:** a média antiga contava números e medidas (`12MM`, `M16X1`) como palavras e marcava 69% das peças. Agora
//!   a média é só das palavras de letras com 2 ou mais, e o limite é 3; os pontos de abreviação passam a valer a
//!   partir de 2 (`INT.OLEO MB1113 TDS.S/MANOMET`). Resultado: 11% marcadas, e os exemplos do mockup não mudam.

/// D9: o código tem no máximo 30 caracteres.
pub const CODIGO_MAX: usize = 30;
/// D9: o código tem no máximo 4 grupos (separados por espaço).
pub const GRUPOS_MAX: usize = 4;
/// D9 (T004): um grupo do código só de letras, com este tanto ou mais, é palavra, não código.
pub const PALAVRA_NO_CODIGO: usize = 4;
/// D9: o resto tem pelo menos 2 palavras.
pub const RESTO_MIN_PALAVRAS: usize = 2;
/// D10 (T004): com 2 ou mais pontos de abreviação, vale conferir.
pub const PONTOS_MIN: usize = 2;
/// D10 (T004): com menos de 3 letras por palavra, em média, vale conferir.
pub const MEDIA_MIN: f64 = 3.0;
/// D10 (T004): só entram na média as palavras feitas só de letras, com este tanto ou mais.
pub const PALAVRA_MIN_LETRAS: usize = 2;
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
/// 4 grupos, nenhum deles uma palavra (só letras, 4 ou mais; T004). Sem espaço sobrando nas pontas (senão os grupos
/// não batem com o que se vê).
fn codigo_valido(codigo: &str) -> bool {
    let tamanho = codigo.chars().count();
    (1..=CODIGO_MAX).contains(&tamanho)
        && codigo.trim() == codigo
        && codigo.chars().any(|c| c.is_ascii_digit())
        && codigo.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || " ./-".contains(c))
        && codigo.split_whitespace().count() <= GRUPOS_MAX
        && !codigo.split_whitespace().any(|g| g.len() >= PALAVRA_NO_CODIGO && g.chars().all(|c| c.is_ascii_uppercase()))
}

/// D10: o nome merece uma conferida? Marca com 2 ou mais pontos de abreviação (um "." logo depois de uma letra), ou
/// com média menor que 3 letras por palavra, ou com menos de 8 letras. Na média só entram as palavras feitas só de
/// letras, com 2 ou mais (separadas por qualquer coisa que não seja letra ou dígito): números, medidas como `12MM` e
/// letras soltas como o "X" de `12 X 40` ficam de fora (T004). Sem nenhuma palavra assim, a média é 0 e marca. Nos
/// limites exatos (1 ponto, média 3, 8 letras) não marca.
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
    let (soma, palavras) = nome
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| p.chars().count() >= PALAVRA_MIN_LETRAS && p.chars().all(char::is_alphabetic))
        .fold((0, 0), |(s, q), p| (s + p.chars().count(), q + 1));
    let media = if palavras == 0 { 0.0 } else { soma as f64 / palavras as f64 };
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
        // Só pelos pontos: 2 marcam, 1 não (o M-51 marcaria com 1). Média 4, 12 letras.
        assert!(vale_conferir("ABCD. EFGH. IJKL"));
        assert!(!vale_conferir("ABCD. EFGH IJKL"));
        // Só pela média: 8 letras em 4 palavras (média 2) marca; média exatamente 3 não.
        assert!(vale_conferir("AB CD EF GH"));
        assert!(!vale_conferir("ABC DEF GHI"));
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

    /// T004: descrições tiradas dos dados reais (cópia congelada de 11/12). Com a regra antiga, a D9 separava um
    /// "código" com palavras dentro, e a D10 marcava 69% das peças porque contava números e medidas na média.
    #[test]
    fn t004_d9_codigo_com_palavra_nao_separa() {
        for d in [
            "03899ROL ROLAMENTO CARDAN - C/ SUPORTE - SAB",
            "CABO DE ACO 3/4 - ALMA DE ACO 6X25 POLIDO",
            "ROLAMENTO NSK 20X52X15 - TECNOLOGIA E CONFIABILIDADE",
            "3111014CT ARRUELA LISA M14 - ZINCADA(113PCS KG)",
        ] {
            assert_eq!(separa(d), None, "{d}");
        }
        // Os códigos de verdade continuam separando, com letras no meio ou não.
        assert_eq!(
            separa("TRA130302 - CANO INJETOR 2  CIL CUMMINS"),
            Some(("TRA130302", "CANO INJETOR 2  CIL CUMMINS"))
        );
        assert_eq!(separa("2T0198156 - JG REPARO COMPRESSOR"), Some(("2T0198156", "JG REPARO COMPRESSOR")));
        assert_eq!(separa("N 000127 008203 - ARRUELA PRESSAO 8MM"), Some(("N 000127 008203", "ARRUELA PRESSAO 8MM")));
        // O limite: um grupo de 3 letras ainda é código; de 4, é palavra (o M-51b aceitaria).
        assert!(separa("ABC 123 - PORCA CASTELO").is_some());
        assert_eq!(separa("ABCD 123 - PORCA CASTELO"), None);
    }

    #[test]
    fn t004_d10_numeros_e_letras_soltas_fora_da_media() {
        // Números, medidas e o "X" de "12 X 40" não puxam a média para baixo (o M-51c marcaria a primeira).
        assert!(!vale_conferir("PARAF SEXT MA 12 X  40 RI ACO 1358"));
        assert!(!vale_conferir("CORREIA-V DUPLA-PESADO 2X13X1675"));
        assert!(!vale_conferir("JUNTA COLETOR ESCAPE CUMMINS MULTILAMINA"));
        // Abreviados de verdade continuam marcando, também com 2 pontos só.
        assert!(vale_conferir("INT.OLEO MB1113 TDS.S/MANOMET"));
        assert!(vale_conferir("CB.BAT.P/CHUP.2,50MTS.600AMP"));
        assert!(vale_conferir("REG.VOLT.SCANIA 112>24V.105A."));
    }

    /// Revisão 24, A6: os três limites que os casos acima não prendiam.
    #[test]
    fn t004_d10_limites_da_media() {
        // Palavras de 2 letras entram na média: 11 letras em 4 palavras dá 2,75 (com o mínimo 3, só "BOMBA" contaria).
        assert!(vale_conferir("DE AR DO BOMBA"));
        // Palavra com dígito fica fora da média: só as quatro de 2 letras contam (contando o número, daria 3,2).
        assert!(vale_conferir("AB CD EF GH 12345678"));
        // Nenhuma palavra que conte: a média é 0 e marca (8 letras soltas, no limite das letras).
        assert!(vale_conferir("A B C D E F G H"));
    }
}
