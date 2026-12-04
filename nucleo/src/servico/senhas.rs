//! Política das senhas novas (F-17).
//!
//! Vale só para a senha que a pessoa **digita para criar ou trocar**: entrar
//! com uma senha antiga continua funcionando, e nada aqui apaga, troca ou
//! tranca nada.
//!
//! Decisão do dono da loja (0.9.13) + M-28 (doc 21, definitiva; 010, T013): a única exigência é o tamanho.
//! - Operador: pelo menos 4 caracteres (M-29).
//! - Gerente (M-28, que substitui a DP-33): pelo menos 4 caracteres; a tela recomenda uma senha maior, sem exigir (doc
//!   23 §3, R2).
//! - Senha nova: no máximo 128 caracteres. O login e a conferência de senhas
//!   antigas continuam aceitando até 256 (`MAXIMO`), para ninguém ficar de fora.
//!   Conta caracteres, não bytes: acento não pesa dobrado.
//! - Qualquer caractere vale (espaços, acentos, emoji). Não recusa senha
//!   comum, sequência, repetição, trecho do teclado nem nome parecido.
//!
//! A senha não é normalizada (NFC/NFKC) antes de virar hash: mudar isso
//! mudaria a chave dos backups e da rede feitos com acentos decompostos.

use serde::Serialize;

/// Limite aceito no login e na conferência (senhas antigas podem ser longas).
pub const MAXIMO: usize = 256;
/// Limite para senha nova.
pub const MAXIMO_NOVA: usize = 128;
pub const MINIMO_OPERADOR: usize = 4;
pub const MINIMO_GERENTE: usize = 4;

/// Quem vai usar a senha e onde. Hoje só o papel (gerente) muda a mensagem;
/// os nomes ficam para não mudar quem chama.
#[derive(Debug, Clone, Copy, Default)]
pub struct Contexto<'a> {
    pub usuario: &'a str,
    pub loja: &'a str,
    pub caixa: &'a str,
    pub gerente: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problema {
    Curta,
    Comprida,
}

impl Problema {
    /// Texto curto, sem a senha, para a auditoria e para o painel do gerente.
    pub fn codigo(self) -> &'static str {
        match self {
            Problema::Curta => "curta",
            Problema::Comprida => "comprida",
        }
    }

    /// Códigos antigos ("comum", "sequencia"...) gravados por versões
    /// anteriores não valem mais: voltam `None` e o aviso some sozinho.
    pub fn do_codigo(c: &str) -> Option<Problema> {
        [Problema::Curta, Problema::Comprida].into_iter().find(|p| p.codigo() == c)
    }

    /// Mensagem para quem está criando a senha (diz o que mudar).
    pub fn mensagem(self, gerente: bool) -> String {
        match self {
            Problema::Curta if gerente => {
                format!("A senha de gerente precisa ter pelo menos {MINIMO_GERENTE} caracteres. {RECOMENDACAO_GERENTE}")
            }
            Problema::Curta => {
                format!("A senha precisa ter pelo menos {MINIMO_OPERADOR} caracteres. Quanto mais longa, mais segura.")
            }
            Problema::Comprida => format!("Senha comprida demais: use no máximo {MAXIMO_NOVA} caracteres."),
        }
    }

    /// Frase curta para o aviso de quem entrou com uma senha antiga.
    pub fn resumo(self) -> &'static str {
        match self {
            Problema::Curta => "é curta",
            Problema::Comprida => "é comprida demais",
        }
    }
}

pub fn minimo(gerente: bool) -> usize {
    if gerente {
        MINIMO_GERENTE
    } else {
        MINIMO_OPERADOR
    }
}

/// M-28 (doc 23 §3, R2; parecer 40, M-2): a recomendação de uma senha maior para o gerente, sem exigir. Ela não cabe
/// na dica de dentro do campo, então a tela a mostra numa nota abaixo dele (e a mensagem de recusa a repete).
pub const RECOMENDACAO_GERENTE: &str =
    "Recomendamos uma senha maior, como uma frase curta: ela protege a loja e as cópias de segurança.";

/// Texto de apoio do campo "senha" nas telas (curto: ele fica dentro do campo).
pub fn dica(gerente: bool) -> String {
    format!("Pelo menos {} caracteres", minimo(gerente))
}

/// Avalia a senha. `None` = dentro da política (só o tamanho conta).
pub fn avaliar(senha: &str, ctx: &Contexto) -> Option<Problema> {
    let total = senha.chars().count();
    if total > MAXIMO_NOVA {
        return Some(Problema::Comprida);
    }
    if total < minimo(ctx.gerente) {
        return Some(Problema::Curta);
    }
    None
}

#[cfg(test)]
mod testes {
    use super::*;

    fn op(s: &str) -> Option<Problema> {
        avaliar(s, &Contexto::default())
    }
    fn ger(s: &str) -> Option<Problema> {
        avaliar(s, &Contexto { gerente: true, ..Contexto::default() })
    }
    fn com(s: &str, usuario: &str, loja: &str, caixa: &str) -> Option<Problema> {
        avaliar(s, &Contexto { usuario, loja, caixa, gerente: false })
    }

    /// S-01 / M-28 (010, T013): limites de tamanho (operador 4, gerente 4, senha nova até 128; login aceita até 256).
    #[test]
    fn s01_tamanhos() {
        assert_eq!(op("caf"), Some(Problema::Curta));
        assert_eq!(op("café"), None, "4 caracteres para operador");
        assert_eq!(ger("caf"), Some(Problema::Curta), "3 caracteres é curto para gerente");
        assert_eq!(ger("café"), None, "4 caracteres para gerente (M-28)");
        assert_eq!(ger("1234567"), None, "7 caracteres para gerente (M-28)");
        assert_eq!(ger("café-ok!"), None, "8 caracteres para gerente");
        assert_eq!(op(""), Some(Problema::Curta));
        let max: String = (0..)
            .map(|i| format!("açúcar{i}-"))
            .flat_map(|w| w.chars().collect::<Vec<_>>())
            .take(MAXIMO_NOVA)
            .collect();
        assert_eq!(max.chars().count(), 128);
        assert_eq!(op(&max), None, "128 caracteres passa");
        assert_eq!(op(&format!("{max}z")), Some(Problema::Comprida));
        assert_eq!(ger(&format!("{max}z")), Some(Problema::Comprida));
        assert_eq!(MAXIMO, 256, "o login continua aceitando senhas antigas longas");
        // Parecer 40, B-1: com os dois mínimos iguais (M-28 e M-29), avaliar o gerente como operador dá o mesmo
        // resultado (a mutação Y6 é equivalente). Se um dia os dois mudarem, este teste obriga a rever a regra.
        assert_eq!((MINIMO_OPERADOR, MINIMO_GERENTE), (4, 4));
    }

    /// S-02: acento conta como um caractere; espaços, emoji e outros alfabetos valem.
    #[test]
    fn s02_unicode_e_espacos() {
        assert_eq!(op("áéíó"), None, "4 caracteres, 8 bytes");
        assert_eq!(op("áéí"), Some(Problema::Curta));
        assert_eq!(ger("áéí"), Some(Problema::Curta), "3 caracteres unicode");
        assert_eq!(ger("áéíó"), None, "4 caracteres unicode (M-28)");
        assert_eq!(op("pão de queijo 2026"), None);
        assert_eq!(op("    "), None, "4 espaços: só o tamanho conta");
        assert_eq!(ger("    "), None, "4 espaços: só o tamanho conta");
        assert_eq!(op("日本語の"), None);
        assert_eq!(op("🙂🔑🙂🔒"), None);
    }

    /// S-03: sem nenhuma outra restrição além do tamanho mínimo de cada papel (0.9.13 + M-28).
    #[test]
    fn s03_sem_restricoes_alem_do_tamanho() {
        for s in ["1234", "0000", "1111", "abcd", "senha", "qwerty"] {
            assert_eq!(op(s), None, "operador {s}");
            assert_eq!(ger(s), None, "gerente com 4 ou mais (M-28): {s}");
        }
        assert_eq!(ger("abc"), Some(Problema::Curta), "gerente com 3");
        for s in ["12345678", "password", "abababab", "rustinho", "CAFECOMPAO"] {
            assert_eq!(op(s), None, "{s}");
            assert_eq!(ger(s), None, "{s}");
        }
        assert_eq!(com("mariasouza", "Maria Souza", "", ""), None, "nome do usuário vale");
        assert_eq!(com("fantiautopecas", "Ana", "Fanti Auto Peças", "Caixa 1"), None, "nome da loja vale");
        assert_eq!(com("caixa1", "Ana", "Loja", "Caixa 1"), None, "nome do computador vale");
    }

    /// S-04: mensagens claras, sem a senha; códigos antigos não voltam mais como problema.
    #[test]
    fn s04_mensagens_e_codigos() {
        for p in [Problema::Curta, Problema::Comprida] {
            assert!(!p.mensagem(false).is_empty() && !p.mensagem(true).is_empty() && !p.resumo().is_empty());
            assert_eq!(Problema::do_codigo(p.codigo()), Some(p));
        }
        // M-28: o mínimo de gerente é 4, e a tela recomenda uma senha maior, sem exigir (doc 23 §3, R2).
        assert!(Problema::Curta.mensagem(true).contains("pelo menos 4 caracteres"));
        assert!(Problema::Curta.mensagem(true).contains("Recomendamos uma senha maior"));
        assert!(Problema::Curta.mensagem(true).contains("cópias de segurança"));
        assert!(Problema::Curta.mensagem(false).contains('4'));
        // Parecer 40, B-2: a recusa do operador não fala de gerente nem traz a recomendação.
        assert!(!Problema::Curta.mensagem(false).contains("gerente"));
        assert!(!Problema::Curta.mensagem(false).contains("Recomendamos"));
        assert!(Problema::Comprida.mensagem(false).contains("128"));
        for antigo in ["comum", "sequencia", "repetida", "teclado", "nome", "nada"] {
            assert_eq!(Problema::do_codigo(antigo), None, "{antigo}");
        }
        assert_eq!(dica(false), "Pelo menos 4 caracteres");
        // Parecer 40, M-2: a dica é curta (cabe no campo); a recomendação fica na nota da tela.
        assert_eq!(dica(true), "Pelo menos 4 caracteres");
        assert!(dica(true).chars().count() <= 27, "a dica cabe no campo, como \"Rua, número, bairro, cidade\"");
    }
}
