//! Erros do Rustinho, com mensagens prontas para mostrar ao usuário.

use std::fmt;

/// Tudo o que pode dar errado no núcleo.
#[derive(Debug)]
pub enum Erro {
    /// Problema no que foi digitado. `campo` diz qual campo destacar na tela.
    Validacao { campo: Option<String>, mensagem: String },
    /// O comando precisa de alguém conectado (tela de entrada).
    SemSessao,
    /// Registro procurado não existe.
    NaoEncontrado(String),
    /// Falha do SQLite.
    Banco(rusqlite::Error),
    /// Erro de programação ou de dados inesperados.
    Interno(String),
}

/// Atalho para `Result<T, Erro>`.
pub type Resultado<T> = Result<T, Erro>;

impl Erro {
    /// Erro de validação ligado a um campo da tela.
    pub fn campo(campo: &str, mensagem: impl Into<String>) -> Self {
        Erro::Validacao { campo: Some(campo.to_string()), mensagem: mensagem.into() }
    }

    /// Erro de validação sem campo específico.
    pub fn validacao(mensagem: impl Into<String>) -> Self {
        Erro::Validacao { campo: None, mensagem: mensagem.into() }
    }

    /// Nome do campo com problema, se houver.
    pub fn nome_do_campo(&self) -> Option<&str> {
        match self {
            Erro::Validacao { campo, .. } => campo.as_deref(),
            // A tela volta para a entrada quando o campo é "sessao" (D-07).
            Erro::SemSessao => Some("sessao"),
            _ => None,
        }
    }
}

/// 010 (T024b, V4; doc 26 §4): a frase segura, a de todo erro que a pessoa no caixa não precisa entender. Diz o que
/// fazer, sem "banco de dados", "erro do programa" nem "registro técnico".
pub const TEXTO_FRASE_SEGURA: &str = "Não deu certo agora. Tente de novo; se continuar, avise o suporte.";

/// G02 (dev.3.3): o que a tela mostra de um erro do banco. O texto do SQLite
/// ("no such table: …", "database is locked") não ajuda quem está no caixa:
/// vai só para o registro (o `Display` continua com ele, para os
/// registros), e a tela diz o que fazer. 010 (T024b): é a frase segura (o texto fica escrito aqui, para a guarda G5
/// do `testes_textos` ler; T023, parecer 113, B-7: o teste `as_tres_frases_seguras_sao_iguais`, abaixo, as mantém
/// iguais).
pub const TEXTO_ERRO_DO_BANCO: &str = "Não deu certo agora. Tente de novo; se continuar, avise o suporte.";

/// 010 (parecer 83, B-N4b): o mesmo para o erro interno. O "Erro interno: <texto técnico>" (o nome do comando, o
/// erro da biblioteca) não ajuda quem está no caixa: o `Display` continua com ele para o registro, e a tela
/// recebe esta frase. 010 (T024b): a frase segura.
pub const TEXTO_ERRO_INTERNO: &str = "Não deu certo agora. Tente de novo; se continuar, avise o suporte.";

/// O disco encheu enquanto o Rustinho gravava. A gravação foi desfeita inteira, e "tente de novo", sozinho, não resolve:
/// a pessoa precisa saber que falta espaço. A causa e o conselho são os das outras frases de disco (`arquivos` e `api`).
pub const TEXTO_SEM_ESPACO_PARA_GRAVAR: &str =
    "Não deu para gravar: o disco está cheio. Libere espaço neste computador e tente de novo.";

/// O `SQLITE_FULL`: o banco precisou crescer e não havia espaço. Fica o número porque a base só cita o tipo do erro.
const SEM_ESPACO: i32 = 13;

/// 010 (T024b, V4): um comando parou no meio (pânico) e pode ter gravado ou não: a pessoa confere antes de repetir e
/// reabre o Rustinho (até lá, nada mais é gravado).
pub const TEXTO_PELA_METADE: &str = "Não deu certo agora. Confira se a operação foi gravada antes de repetir e reabra \
     o Rustinho; se o problema voltar, avise o suporte.";

impl Erro {
    /// A mensagem para a tela: a de sempre, menos no erro do banco e no
    /// erro interno (curtas, sem o texto técnico). O disco cheio, a pessoa resolve: tem frase própria.
    pub fn para_a_tela(&self) -> String {
        match self {
            Erro::Banco(e) if e.sqlite_error().is_some_and(|f| f.extended_code & 0xff == SEM_ESPACO) => {
                TEXTO_SEM_ESPACO_PARA_GRAVAR.to_string()
            }
            Erro::Banco(_) => TEXTO_ERRO_DO_BANCO.to_string(),
            Erro::Interno(_) => TEXTO_ERRO_INTERNO.to_string(),
            outro => outro.to_string(),
        }
    }
}

/// O que pode faltar (`Erro::NaoEncontrado`) e é palavra feminina: a frase diz "não encontrada".
pub const FEMININOS: &[&str] = &[
    "Categoria",
    "Compra",
    "Conta",
    "Devolução",
    "Diferença",
    "Encomenda",
    "Identidade deste caixa",
    "Nota fiscal",
    "Ordem de serviço",
    "Parcela",
    "Peça",
    "Pendência",
    "Pendência de identificação",
    "Regra de ST",
    "Venda",
];

/// O que pode faltar e é palavra masculina ("não encontrado"). Toda palavra nova entra numa das duas listas (o teste
/// `testes_textos::nao_encontrado_concorda_com_o_genero` lê o código e reprova a que faltar).
pub const MASCULINOS: &[&str] = &[
    "Cadastro",
    "Caixa",
    "Cheque",
    "Cliente",
    "Conflito",
    "Convite",
    "Fechamento",
    "Item da venda",
    "Item do fechamento",
    "Movimento",
    "Orçamento",
    "Pagamento",
    "Peça ou serviço",
    "Recebimento",
    "Usuário",
    "Vale-troca",
    "Vendedor",
];

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Erro::Validacao { mensagem, .. } => write!(f, "{mensagem}"),
            Erro::SemSessao => write!(f, "Entre com seu usuário para continuar."),
            // 016 (revisão 16, foto do mut12a): "Venda não encontrado." Concorda com o gênero do que faltou.
            Erro::NaoEncontrado(o_que) => {
                let fim = if FEMININOS.contains(&o_que.as_str()) { "encontrada" } else { "encontrado" };
                write!(f, "{o_que} não {fim}.")
            }
            Erro::Banco(e) => write!(f, "Erro no banco de dados: {e}"),
            Erro::Interno(msg) => write!(f, "Erro interno: {msg}"),
        }
    }
}

impl std::error::Error for Erro {}

impl From<rusqlite::Error> for Erro {
    fn from(e: rusqlite::Error) -> Self {
        Erro::Banco(e)
    }
}

impl From<serde_json::Error> for Erro {
    fn from(e: serde_json::Error) -> Self {
        Erro::Interno(format!("dados em formato inesperado ({e})"))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// T023 (parecer 113, B-7): as três frases seguras são o mesmo texto, e a tela recebe a frase segura do erro do
    /// banco e do interno, sem o texto técnico (que fica só no `Display`, para o registro).
    #[test]
    fn as_tres_frases_seguras_sao_iguais() {
        assert_eq!(TEXTO_ERRO_DO_BANCO, TEXTO_FRASE_SEGURA);
        assert_eq!(TEXTO_ERRO_INTERNO, TEXTO_FRASE_SEGURA);
        let interno = Erro::Interno("comando x: detalhe técnico".into());
        assert_eq!(interno.para_a_tela(), TEXTO_FRASE_SEGURA);
        assert!(interno.to_string().contains("detalhe técnico"));
        // A base só cita o tipo `rusqlite::Error` (guarda `base_fica_embaixo_sem_sql_e_sem_ciclos`).
        use rusqlite::Error as ErroDoBanco;
        let banco = Erro::Banco(ErroDoBanco::InvalidQuery);
        assert_eq!(banco.para_a_tela(), TEXTO_FRASE_SEGURA);
        assert_eq!(Erro::validacao("Digite o nome.").para_a_tela(), "Digite o nome.");
    }
}
