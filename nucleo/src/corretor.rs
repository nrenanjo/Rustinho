//! Correção ortográfica offline. Aqui, as palavras isoladas nos dicionários; em [`vocabulario`], o texto dos campos,
//! o que cada pessoa ensina ao corretor e os comandos das telas.
use spellbook::Dictionary;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

const PT_AFF: &str = include_str!("../recursos/dicionarios/pt_BR.aff");
const PT_DIC: &str = include_str!("../recursos/dicionarios/pt_BR.dic");
const EN_AFF: &str = include_str!("../recursos/dicionarios/en_US.aff");
const EN_DIC: &str = include_str!("../recursos/dicionarios/en_US.dic");
// Termos comuns do exemplo da T079 ausentes como verbetes isolados no VERO recebido.
// O complemento é separado: os arquivos de terceiros continuam intactos.
const COMPLEMENTO_PT: &[&str] = &["lâmpada", "automóvel", "automático"];

pub mod vocabulario;
pub use vocabulario::comandos::COMANDOS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Idioma {
    PtBr,
    EnUs,
}

struct Lexico {
    dicionario: Dictionary,
    entradas: Vec<String>,
    sem_acentos: Vec<String>,
    /// Verbetes marcados como "não sugerir" (NOSUGGEST): valem na conferência, nunca como sugestão.
    sem_sugestao: std::collections::HashSet<String>,
}

impl Lexico {
    fn carregar(aff: &str, dic: &str, complemento: &[&str]) -> Result<Self, String> {
        let mut dicionario = Dictionary::new(aff, dic).map_err(|e| e.to_string())?;
        for &termo in complemento {
            dicionario.add(termo).map_err(|e| e.to_string())?;
        }
        let sem_sugestao = aff
            .lines()
            .find_map(|linha| linha.strip_prefix("NOSUGGEST "))
            .and_then(|flag| flag.trim().chars().next());
        let proibidas: std::collections::HashSet<String> = dic
            .lines()
            .skip(1)
            .filter_map(|linha| {
                let termo = linha.split(['/', '\t']).next()?;
                let flags = linha.split_once('/').map(|(_, r)| r.split('\t').next().unwrap_or("")).unwrap_or("");
                (!termo.is_empty() && sem_sugestao.is_some_and(|flag| flags.contains(flag))).then(|| termo.to_lowercase())
            })
            .collect();
        let mut entradas: Vec<String> = dic
            .lines()
            .skip(1) // a primeira linha do .dic é a contagem de verbetes
            .filter_map(|linha| {
                let termo = linha.split(['/', '\t']).next()?;
                let flags = linha.split_once('/').map(|(_, r)| r.split('\t').next().unwrap_or("")).unwrap_or("");
                (!termo.is_empty()
                    && !sem_sugestao.is_some_and(|flag| flags.contains(flag))
                    && termo.chars().all(|c| c.is_alphabetic() || c == '-'))
                .then(|| termo.to_lowercase())
            })
            .collect();
        entradas.extend(complemento.iter().map(|termo| termo.to_lowercase()));
        entradas.sort_unstable();
        entradas.dedup();

        let mut sem_acentos: Vec<String> = entradas
            .iter()
            .filter(|termo| termo.nfd().any(is_combining_mark))
            .filter(|termo| dicionario.check(termo))
            .map(|termo| sem_acentos(termo))
            .collect();
        sem_acentos.sort_unstable();
        sem_acentos.dedup();
        Ok(Self { dicionario, entradas, sem_acentos, sem_sugestao: proibidas })
    }

    fn correta(&self, palavra: &str) -> bool {
        self.dicionario.check(palavra)
            || (caixa_alta(palavra) && self.sem_acentos.binary_search(&sem_acentos(palavra)).is_ok())
    }

    fn sugerir(&self, palavra: &str, saida: &mut Vec<String>) {
        let prefixo = palavra.to_lowercase();
        let inicio = self.entradas.partition_point(|termo| termo.as_str() < prefixo.as_str());
        for termo in self.entradas[inicio..].iter().take_while(|t| t.starts_with(&prefixo)) {
            if self.dicionario.check(termo) {
                adicionar(saida, palavra, termo);
            }
            if saida.len() == 3 {
                return;
            }
        }
        let mut correcoes = Vec::new();
        self.dicionario.suggest(palavra, &mut correcoes);
        for termo in correcoes {
            if self.sem_sugestao.contains(&termo.to_lowercase()) {
                continue;
            }
            adicionar(saida, palavra, &termo);
            if saida.len() == 3 {
                return;
            }
        }
    }
}

/// Dicionários carregados uma vez pelo chamador, sem acesso à rede.
pub struct Corretor {
    pt_br: Lexico,
    en_us: Lexico,
}

impl Corretor {
    pub fn carregar() -> Result<Self, String> {
        Ok(Self {
            pt_br: Lexico::carregar(PT_AFF, PT_DIC, COMPLEMENTO_PT).map_err(|e| format!("pt-BR: {e}"))?,
            en_us: Lexico::carregar(EN_AFF, EN_DIC, &[]).map_err(|e| format!("en-US: {e}"))?,
        })
    }

    fn lexico(&self, idioma: Idioma) -> &Lexico {
        match idioma {
            Idioma::PtBr => &self.pt_br,
            Idioma::EnUs => &self.en_us,
        }
    }

    /// Aceita a palavra se um dos idiomas habilitados a reconhecer.
    pub fn palavra_correta(&self, palavra: &str, idiomas: &[Idioma]) -> bool {
        idiomas.iter().any(|&idioma| self.lexico(idioma).correta(palavra))
    }

    /// Até três correções ou complementos, na ordem dos idiomas habilitados.
    pub fn sugerir(&self, palavra: &str, idiomas: &[Idioma]) -> Vec<String> {
        if palavra.chars().filter(|c| c.is_alphabetic()).count() < 3
            || !palavra.chars().all(|c| c.is_alphabetic() || c == '-')
        {
            return Vec::new();
        }
        let mut saida = Vec::new();
        for &idioma in idiomas {
            self.lexico(idioma).sugerir(palavra, &mut saida);
            if saida.len() == 3 {
                break;
            }
        }
        saida
    }
}

fn sem_acentos(palavra: &str) -> String {
    palavra.nfd().filter(|&c| !is_combining_mark(c)).collect::<String>().to_lowercase()
}

fn caixa_alta(palavra: &str) -> bool {
    palavra.chars().any(|c| c.is_alphabetic())
        && palavra.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase())
}

/// O termo no estilo do que foi digitado: tudo em maiúsculas, ou com a primeira letra maiúscula; em minúsculas, como
/// o termo é (um nome aprendido continua com a maiúscula de quem ensinou).
fn no_estilo(palavra: &str, termo: &str) -> String {
    if caixa_alta(palavra) {
        termo.to_uppercase()
    } else if palavra.chars().next().is_some_and(|c| c.is_uppercase()) {
        let mut letras = termo.chars();
        match letras.next() {
            Some(primeira) => primeira.to_uppercase().chain(letras).collect(),
            None => String::new(),
        }
    } else {
        termo.to_owned()
    }
}

fn adicionar(saida: &mut Vec<String>, palavra: &str, termo: &str) {
    if palavra.to_lowercase() == termo.to_lowercase() {
        return;
    }
    let termo = no_estilo(palavra, termo);
    if !saida.contains(&termo) {
        saida.push(termo);
    }
}
