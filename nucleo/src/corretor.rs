//! Correção ortográfica offline. Aqui, as palavras isoladas nos dicionários; em [`vocabulario`], o texto dos campos,
//! o que cada pessoa ensina ao corretor e os comandos das telas.
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

use spellbook::Dictionary;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

const PT_AFF: &str = include_str!("../recursos/dicionarios/pt_BR.aff");
const PT_DIC: &str = include_str!("../recursos/dicionarios/pt_BR.dic");
const EN_AFF: &str = include_str!("../recursos/dicionarios/en_US.aff");
const EN_DIC: &str = include_str!("../recursos/dicionarios/en_US.dic");
// Ordem de preferência no balcão. O VERO nem sempre traz a forma usada na loja como verbete
// isolado. Mantemos as formas comuns juntas, com a base antes da derivada.
const COMPLEMENTO_PT: &str = "\
    automóvel automático automação carro caminhão carreta carroceria reboque semirreboque
    rolamento roda rolete pneu cubo eixo freio pastilha disco tambor lona pinça cilindro
    amortecedor batente bucha bandeja pivô mola suspensão coxim terminal direção volante
    motor filtro óleo bomba radiador mangueira correia tensor junta cabeçote válvula vela
    pistão biela virabrequim retentor sensor bico bobina cabo embreagem câmbio escapamento
    parafuso porca arruela abraçadeira aditivo fluido graxa bateria alternador fusível relé
    cardã diferencial cruzeta compressor cuíca tacógrafo catraca longarina baú engate
    farol lanterna lâmpada retrovisor palheta limpador maçaneta calota buzina suporte
    acessório tapete capa alarme câmera película friso rack bagageiro antena rádio multimídia
    para-choque para-brisa para-lama quebra-sol
    certa certamente";
const SUGESTOES: usize = 4;

fn composta(termo: &str) -> bool {
    termo.contains(['-', ' '])
}

// As bases sem acentos já coincidem. Compare as letras marcadas em minúsculas,
// na mesma posição, inclusive quando o teclado enviou o acento em separado.
fn respeita_acentos(prefixo: &str, termo: &str) -> bool {
    prefixo.is_ascii() || prefixo.nfc().zip(termo.nfc()).all(|(p, t)| p.is_ascii() || p == t)
}

pub mod vocabulario;
pub use vocabulario::comandos::COMANDOS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Idioma {
    PtBr,
    EnUs,
}

mod ngramas;

#[cfg(feature = "ancoras-de-teste")]
thread_local! {
    pub static BUSCAS_NGRAMAS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

type Faixa = Vec<(Box<str>, u32)>;

// Cada byte marca um bit. Colisões só deixam passar termos que serão conferidos letra a letra.
fn mascara(termo: &str) -> u32 {
    termo.bytes().fold(0, |bits, b| bits | (1 << (b & 31)))
}

#[derive(Clone, Copy)]
struct Espaco {
    limite: usize,
    maiusculas: bool,
}

impl Espaco {
    fn cabe(self, termo: &str) -> bool {
        if self.limite == usize::MAX {
            return true;
        }
        if self.maiusculas {
            termo.chars().flat_map(char::to_uppercase).map(char::len_utf16).sum::<usize>() <= self.limite
        } else {
            termo.encode_utf16().count() <= self.limite
        }
    }
}

#[derive(Clone, Copy)]
struct Busca<'a> {
    texto: &'a str,
    espaco: Espaco,
}

struct Consulta {
    palavra: String,
    ngramas: bool,
    correcoes: Vec<String>,
}

struct Lexico {
    dicionario: Dictionary,
    com_ordinais: Option<Dictionary>,
    ngramas: ngramas::NGramas,
    /// Cada faixa já está em ordem alfabética, separada por composição e número de caracteres.
    entradas: BTreeMap<(bool, usize), Faixa>,
    preferidas: Vec<(&'static str, String)>,
    substituicoes: Vec<(String, String)>,
    recentes: Mutex<VecDeque<Consulta>>,
    sem_acentos: Vec<String>,
    /// Verbetes marcados como "não sugerir" (NOSUGGEST): valem na conferência, nunca como sugestão.
    sem_sugestao: std::collections::HashSet<String>,
}

impl Lexico {
    fn carregar(
        aff: &str,
        dic: &'static str,
        complemento: &'static str,
        original: Option<&str>,
    ) -> Result<Self, String> {
        let mut dicionario = Dictionary::new(aff, dic).map_err(|e| e.to_string())?;
        let mut ngramas = ngramas::NGramas::novo(original.unwrap_or(aff), dic);
        let sem_sugestao =
            aff.lines().find_map(|linha| linha.strip_prefix("NOSUGGEST ")).and_then(|flag| flag.trim().chars().next());
        let proibidas: std::collections::HashSet<String> = dic
            .lines()
            .skip(1)
            .filter_map(|linha| {
                let termo = linha.split(['/', '\t']).next()?;
                let flags = linha.split_once('/').map(|(_, r)| r.split('\t').next().unwrap_or("")).unwrap_or("");
                (!termo.is_empty() && sem_sugestao.is_some_and(|flag| flags.contains(flag)))
                    .then(|| termo.to_lowercase())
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
        let mut preferidas = Vec::new();
        for termo in complemento.split_whitespace().filter(|t| !proibidas.contains(*t)) {
            if !dicionario.check(termo) {
                dicionario.add(termo).map_err(|e| e.to_string())?;
                ngramas.inserir(termo);
            }
            preferidas.push((termo, sem_acentos(termo)));
            entradas.push(termo.to_owned());
        }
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
        let mut faixas = BTreeMap::<_, Faixa>::new();
        for termo in entradas {
            if !proibidas.contains(&termo) {
                let faixa = faixas.entry((composta(&termo), termo.chars().count())).or_default();
                let letras = mascara(&termo);
                faixa.push((termo.into_boxed_str(), letras));
            }
        }

        let substituicoes = aff
            .lines()
            .filter_map(|linha| {
                let mut campos = linha.strip_prefix("REP ")?.split_whitespace();
                Some((campos.next()?.to_owned(), campos.next()?.replace('_', " ")))
            })
            .collect();
        Ok(Self {
            dicionario,
            com_ordinais: None,
            ngramas,
            entradas: faixas,
            preferidas,
            substituicoes,
            recentes: Mutex::default(),
            sem_acentos,
            sem_sugestao: proibidas,
        })
    }

    fn ingles() -> Result<Self, String> {
        // No en_US incorporado, as duas COMPOUNDRULE só formam ordinais com algarismos.
        // A sugestão aceita letras e hífen. Evite testar cada divisão de cada tentativa.
        let regras = EN_AFF.lines().filter(|l| !l.starts_with("COMPOUNDRULE ")).collect::<Vec<_>>().join("\n");
        let mut ingles = Self::carregar(&regras, EN_DIC, "", None)?;
        ingles.com_ordinais = Some(Dictionary::new(EN_AFF, EN_DIC).map_err(|e| e.to_string())?);
        Ok(ingles)
    }

    fn correta(&self, palavra: &str) -> bool {
        self.com_ordinais.as_ref().unwrap_or(&self.dicionario).check(palavra)
            || (caixa_alta(palavra) && self.sem_acentos.binary_search(&sem_acentos(palavra)).is_ok())
    }

    fn completar(&self, palavra: Busca<'_>, compostas: bool, acentuar: bool, saida: &mut Vec<String>) {
        let prefixo = palavra.texto.to_lowercase();
        let base = sem_acentos(&prefixo);
        for (termo, chave) in &self.preferidas {
            if chave.starts_with(&base) && respeita_acentos(&prefixo, termo) && composta(termo) == compostas {
                adicionar(saida, palavra, termo);
                if saida.len() == SUGESTOES {
                    return;
                }
            }
        }

        // Depois das peças, antes que as derivações ocupem as quatro vagas.
        if acentuar && composta(&prefixo) == compostas {
            self.acentuar(palavra, &prefixo, saida);
            if saida.len() == SUGESTOES {
                return;
            }
        }

        // Uma busca binária em cada tamanho possível, do menor para o maior. Não ordena por tecla.
        let minimo = prefixo.chars().count() + 1;
        let maximo = palavra.espaco.limite;
        if minimo > maximo {
            return;
        }
        for (_, faixa) in self.entradas.range((compostas, minimo)..=(compostas, maximo)) {
            let inicio = faixa.partition_point(|(t, _)| t.as_ref() < prefixo.as_str());
            for (termo, _) in faixa[inicio..].iter().take_while(|(t, _)| t.starts_with(&prefixo)) {
                if self.dicionario.check(termo) {
                    adicionar(saida, palavra, termo);
                    if saida.len() == SUGESTOES {
                        return;
                    }
                }
            }
        }
    }

    fn sugerir_se_valida(&self, palavra: Busca<'_>, termo: &str, saida: &mut Vec<String>) {
        if !self.sem_sugestao.contains(termo) && self.dicionario.check(termo) {
            adicionar(saida, palavra, termo);
        }
    }

    // A conferência também reconhece flexões que não são verbetes, como elétrica.
    fn acentuar(&self, palavra: Busca<'_>, prefixo: &str, saida: &mut Vec<String>) {
        for (sem, com) in [
            ("a", "á"),
            ("a", "â"),
            ("a", "ã"),
            ("a", "à"),
            ("c", "ç"),
            ("e", "é"),
            ("e", "ê"),
            ("i", "í"),
            ("o", "ó"),
            ("o", "ô"),
            ("o", "õ"),
            ("u", "ú"),
            ("u", "ü"),
            ("ca", "çã"),
            ("co", "çõ"),
        ] {
            for (i, _) in prefixo.match_indices(sem) {
                let mut termo = prefixo.to_owned();
                termo.replace_range(i..i + sem.len(), com);
                self.sugerir_se_valida(palavra, &termo, saida);
                if saida.len() == SUGESTOES {
                    return;
                }
            }
        }
    }

    // Sem complemento, tente primeiro uma letra duplicada ou duas vizinhas invertidas.
    fn corrigir_vizinhas(&self, palavra: Busca<'_>, saida: &mut Vec<String>) -> bool {
        let mut duplicada = false;
        let minusculas = palavra.texto.to_lowercase();
        for ((i, a), b) in minusculas.char_indices().zip(minusculas.chars().skip(1)) {
            let mut termo = minusculas.clone();
            termo.remove(i);
            if a != b {
                termo.insert(i + b.len_utf8(), a);
            }
            let antes = saida.len();
            self.sugerir_se_valida(palavra, &termo, saida);
            duplicada |= a == b && saida.len() > antes;
        }
        duplicada
    }

    fn contem_em_ordem(termo: &str, chave: &str) -> bool {
        let mut letras = termo.chars();
        chave.chars().all(|c| letras.any(|t| t == c))
    }

    fn omissao_preferida(&self, chave: &str, tamanho: usize) -> bool {
        self.preferidas.iter().any(|(termo, _)| {
            !composta(termo) && termo.chars().count() == tamanho && Self::contem_em_ordem(termo, chave)
        })
    }

    fn completar_omissoes(&self, palavra: Busca<'_>, chave: &str, tamanho: usize, saida: &mut Vec<String>) {
        let Some(faixa) = self.entradas.get(&(false, tamanho)) else { return };
        let exigidas = mascara(chave);
        for (termo, presentes) in faixa {
            if presentes & exigidas != exigidas {
                continue;
            }
            if Self::contem_em_ordem(termo, chave) {
                self.sugerir_se_valida(palavra, termo, saida);
            }
        }
    }

    fn preferencia(&self, termo: &str) -> Option<usize> {
        let chave = termo.to_lowercase();
        self.preferidas.iter().position(|(p, _)| *p == chave)
    }

    // Ao mover o cursor ou apagar uma letra, reaproveite só a busca no léxico imutável.
    // A caixa e a etapa importam. Nunca guarde sugestões aprendidas nem segure a trava na busca.
    fn buscar(&self, palavra: &str, ngramas: bool) -> Vec<String> {
        const LIMITE: usize = 32;
        if let Ok(recentes) = self.recentes.lock() {
            if let Some(c) = recentes.iter().find(|c| c.ngramas == ngramas && c.palavra == palavra) {
                return c.correcoes.clone();
            }
        }
        #[cfg(feature = "ancoras-de-teste")]
        if ngramas {
            BUSCAS_NGRAMAS.set(BUSCAS_NGRAMAS.get() + 1);
        }
        let mut correcoes = Vec::new();
        if !ngramas || !self.ngramas.sugerir(palavra, &mut correcoes) {
            self.dicionario.suggester().with_ngram_suggestions(ngramas).suggest(palavra, &mut correcoes);
        }
        if correcoes.len() <= LIMITE {
            if let Ok(mut recentes) = self.recentes.lock() {
                if recentes.len() == LIMITE {
                    recentes.pop_front();
                }
                recentes.push_back(Consulta { palavra: palavra.to_owned(), ngramas, correcoes: correcoes.clone() });
            }
        }
        correcoes
    }

    // Entre as correções diretas, REP inclui peças e, com letra duplicada, as demais substituições.
    fn corrigir_rep(&self, palavra: Busca<'_>, duplicada: bool, saida: &mut Vec<String>) {
        let chave = palavra.texto.to_lowercase();
        let valida = |p: &str| !p.is_empty() && !self.sem_sugestao.contains(p) && self.dicionario.check(p);
        for (de, para) in &self.substituicoes {
            for (i, _) in chave.match_indices(de.as_str()) {
                let mut termo = chave.clone();
                termo.replace_range(i..i + de.len(), para);
                if !duplicada && !self.preferidas.iter().any(|(p, _)| *p == termo) {
                    continue;
                }
                if termo.split(' ').all(valida) {
                    adicionar(saida, palavra, &termo);
                }
            }
        }
    }

    fn corrigir(&self, palavra: Busca<'_>, ngramas: bool, saida: &mut Vec<String>) {
        for termo in self.buscar(palavra.texto, ngramas) {
            if self.sem_sugestao.contains(&termo.to_lowercase()) {
                continue;
            }
            // O Spellbook 0.4.2 pode aplicar uma regra REP sem validar a última palavra.
            // Uma divisão inválida impediria a busca por letras omitidas.
            if termo.contains(' ') && termo.split(' ').any(|p| p.is_empty() || !self.dicionario.check(p)) {
                continue;
            }
            adicionar(saida, palavra, &termo);
        }
    }
}

/// Dicionários carregados uma vez pelo chamador, sem acesso à rede.
pub struct Corretor {
    pt_br: Lexico,
    en_us: Lexico,
}

// O Spellbook tenta os sufixos que acrescentam zero letras em toda consulta, inclusive
// para cada grafia candidata. Prepare o índice uma vez, só na cópia em memória do VERO.
fn afixos_pt() -> String {
    let mut afixos = String::with_capacity(PT_AFF.len());
    for linha in PT_AFF.lines() {
        let nova = indexar_sufixo(linha);
        afixos.push_str(nova.as_deref().unwrap_or(linha));
        afixos.push('\n');
    }
    afixos
}

fn afixos_consulta_pt() -> String {
    // No VERO, Ý é NOSUGGEST e não é classe de afixo. Como continuação nas siglas de
    // estados, só faz o Spellbook 0.4.2 tentar um segundo sufixo em toda grafia.
    // Os vetos dos verbetes e as regras originais dos n-gramas permanecem intactos.
    let mut aff = String::with_capacity(PT_AFF.len());
    let mut extras = "";
    for linha in afixos_pt().lines() {
        if linha.starts_with("SFX 5 ") {
            aff.push_str(&linha.replace("/Ý", ""));
        } else if linha.split_whitespace().eq(["SFX", "a", "r", "0", "[aei]r"]) {
            // Última regra de sufixo vazio. As três formas só retiram o r.
            aff.push_str("SFX a ar a ar");
            extras = "SFX a Y 2\nSFX a er e er\nSFX a ir i ir\n";
        } else {
            aff.push_str(linha);
        }
        aff.push('\n');
    }
    aff.push_str(extras);
    aff
}

// Em "SFX D o 0 ão", retirar o "o" exige que sobre "ã". A regra equivalente
// "SFX D ão ã ão" só é consultada para palavras terminadas em "ã". A condição
// continua sendo conferida sobre a mesma raiz. Não expandir classes como [aei].
fn indexar_sufixo(linha: &str) -> Option<String> {
    let mut campos = linha.strip_prefix("SFX ")?.split_whitespace();
    let classe = campos.next()?;
    let retirar = campos.next()?;
    let acrescentar = campos.next()?;
    if acrescentar.chars().count() != 1 {
        return None;
    }
    let condicao = campos.next()?;
    if campos.next().is_some() {
        return None;
    }
    let literal = condicao.rsplit(|c: char| !c.is_alphabetic()).next()?;
    let retirar = if retirar == "0" { "" } else { retirar };
    let manter = literal.strip_suffix(retirar)?;
    if manter.is_empty() {
        return None;
    }
    let acrescentar = if acrescentar == "0" { "" } else { acrescentar };
    Some(format!("SFX {classe} {literal} {manter}{acrescentar} {condicao}"))
}

impl Corretor {
    #[cfg(feature = "ancoras-de-teste")]
    pub fn limpar_buscas_para_teste(&self, palavra: &str) {
        for lexico in [&self.pt_br, &self.en_us] {
            lexico.recentes.lock().unwrap().retain(|c| c.palavra != palavra);
        }
    }

    pub fn carregar() -> Result<Self, String> {
        Ok(Self {
            pt_br: Lexico::carregar(&afixos_consulta_pt(), PT_DIC, COMPLEMENTO_PT, Some(PT_AFF))
                .map_err(|e| format!("pt-BR: {e}"))?,
            en_us: Lexico::ingles().map_err(|e| format!("en-US: {e}"))?,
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
        // A conferência e a sugestão devem ler a mesma palavra mesmo com o acento em separado.
        let normalizada = palavra.chars().any(is_combining_mark).then(|| palavra.nfc().collect::<String>());
        let palavra = normalizada.as_deref().unwrap_or(palavra);
        idiomas.iter().any(|&idioma| self.lexico(idioma).correta(palavra))
    }

    /// Até quatro sugestões. Entre complementos da mesma classe, vale a ordem dos idiomas.
    pub fn sugerir(&self, palavra: &str, idiomas: &[Idioma]) -> Vec<String> {
        self.sugerir_no_espaco(palavra, idiomas, Espaco { limite: usize::MAX, maiusculas: false })
    }

    fn sugerir_no_espaco(&self, palavra: &str, idiomas: &[Idioma], espaco: Espaco) -> Vec<String> {
        let normalizada: String = palavra.nfc().collect();
        let palavra = normalizada.as_str();
        if palavra.len() > spellbook::MAX_WORD_LEN
            || palavra.chars().filter(|c| c.is_alphabetic()).count() < 3
            || !palavra.chars().all(|c| c.is_alphabetic() || c == '-')
        {
            return Vec::new();
        }
        let invalida = !self.palavra_correta(palavra, idiomas);
        let palavra = Busca { texto: palavra, espaco };
        let mut saida = Vec::with_capacity(SUGESTOES);
        for compostas in [false, true] {
            for &idioma in idiomas {
                let acentuar = invalida && idioma == Idioma::PtBr;
                self.lexico(idioma).completar(palavra, compostas, acentuar, &mut saida);
                if saida.len() == SUGESTOES {
                    return saida;
                }
            }
        }
        if !saida.is_empty() {
            return saida;
        }
        let mut duplicada = false;
        if invalida {
            for &idioma in idiomas {
                duplicada |= self.lexico(idioma).corrigir_vizinhas(palavra, &mut saida);
            }
        }
        let vizinhas = !saida.is_empty();
        let pt = idiomas.contains(&Idioma::PtBr);
        let chave = palavra.texto.to_lowercase();
        let n = chave.chars().count();
        let omissoes = |tamanho, saida: &mut Vec<String>| {
            if tamanho <= espaco.limite {
                for &idioma in idiomas {
                    self.lexico(idioma).completar_omissoes(palavra, &chave, tamanho, saida);
                }
            }
        };
        if invalida && pt && self.pt_br.omissao_preferida(&chave, n + 2) {
            omissoes(n + 2, &mut saida);
        }
        let mut comuns = Vec::new();
        for &idioma in idiomas {
            let lexico = self.lexico(idioma);
            if vizinhas {
                lexico.corrigir_rep(palavra, duplicada, &mut saida);
            }
            // REP já trata as substituições da letra repetida.
            if !duplicada {
                lexico.corrigir(palavra, false, &mut comuns);
            }
        }
        // Uma remoção isolada não encerra a busca. Mesmo com REP, procure a faixa
        // inteira se faltar uma letra de uma peça (carrta → carreta).
        if duplicada && (saida.len() == 1 || (pt && self.pt_br.omissao_preferida(&chave, n + 1))) {
            omissoes(n + 1, &mut saida);
        }
        // Uma inversão isolada disputa as vagas com as correções comuns.
        // Se houver alternativas diretas para uma peça, só acrescente outras peças.
        let peca = |t: &String| pt && self.pt_br.preferencia(t).is_some();
        let so_pecas = vizinhas && saida.len() > 1 && saida.iter().any(peca);
        for termo in comuns {
            if (!so_pecas || peca(&termo)) && !saida.contains(&termo) {
                saida.push(termo);
            }
        }
        if invalida && saida.is_empty() {
            omissoes(n + 2, &mut saida);
            if saida.is_empty() {
                for &idioma in idiomas {
                    self.lexico(idioma).corrigir(palavra, true, &mut saida);
                }
            }
        }
        // Ordenação estável antes do único corte das correções.
        saida.sort_by_cached_key(|t| {
            let pos = if pt { self.pt_br.preferencia(t) } else { None };
            (composta(t), pos.unwrap_or(usize::MAX))
        });
        saida.truncate(SUGESTOES);
        saida
    }
}

fn sem_acentos(palavra: &str) -> String {
    if palavra.is_ascii() {
        return palavra.to_ascii_lowercase();
    }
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

fn adicionar(saida: &mut Vec<String>, palavra: Busca<'_>, termo: &str) {
    if palavra.texto.to_lowercase() == termo.to_lowercase() {
        return;
    }
    let termo = no_estilo(palavra.texto, termo);
    if palavra.espaco.cabe(&termo) && !saida.contains(&termo) {
        saida.push(termo);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn revisao_laya_corretor_reconhece_acento_em_separado() {
        let dic = vocabulario::dicionarios().unwrap();
        let pt = &[Idioma::PtBr];
        assert!(dic.palavra_correta("caminhão", pt));
        assert!(dic.palavra_correta("caminha\u{303}o", pt));
    }

    #[test]
    fn r12_omissao_de_peca_concorre_com_a_correcao_comum() {
        let lexico = |dic, pecas| Lexico::carregar("SET UTF-8\n", dic, pecas, None).unwrap();
        let c = Corretor { pt_br: lexico("3\nabc\nabxcdy\nazbcdz\n", "azbcdz"), en_us: lexico("2\nabc\nacbcdz\n", "") };
        assert_eq!(c.sugerir("abcd", &[Idioma::EnUs]), ["abc"]);
        assert_eq!(c.sugerir("abcd", &[Idioma::PtBr]), ["azbcdz", "abxcdy", "abc"]);
        assert_eq!(c.sugerir("ABCD", &[Idioma::EnUs, Idioma::PtBr]), ["AZBCDZ", "ACBCDZ", "ABXCDY", "ABC"]);
    }

    #[test]
    fn r12_ordinais_so_na_conferencia_do_ingles() {
        let dic = vocabulario::dicionarios().unwrap();
        for termo in ["11th", "21st"] {
            assert!(dic.palavra_correta(termo, &[Idioma::EnUs]));
            assert!(!dic.en_us.dicionario.check(termo));
        }
        let original = Dictionary::new(EN_AFF, EN_DIC).unwrap();
        for palavra in ["filtrp", "suspnsin", "geet", "qzxwkjvf", "produqx", "RECEIVE", "motorits"] {
            let mut esperado = Vec::new();
            original.suggester().with_ngram_suggestions(false).suggest(palavra, &mut esperado);
            assert_eq!(dic.en_us.buscar(palavra, false), esperado, "{palavra}");
        }
    }

    #[test]
    fn r12_duplicada_usa_rep_dos_dois_idiomas_sem_busca_geral() {
        // A letra repetida se resolve no primeiro léxico. Só o segundo tem a regra bb → xb.
        // A busca geral também poderia trocar uma letra por s e oferecer outra peça.
        let pt_br =
            Lexico::carregar("SET UTF-8\nTRY s\n", "4\nabc\nabsc\nabcs\naxbc\n", "axbc abc absc", None).unwrap();
        let en_us = Lexico::carregar("SET UTF-8\nREP 1\nREP bb xb\n", "1\naxbc\n", "", None).unwrap();
        let dic = Corretor { pt_br, en_us };
        let ambos = &[Idioma::PtBr, Idioma::EnUs];
        assert_eq!(dic.sugerir("abcc", ambos), ["abc"]);
        assert_eq!(dic.sugerir("ABBC", ambos), ["AXBC", "ABC"]);
        for lexico in [&dic.pt_br, &dic.en_us] {
            assert!(lexico.recentes.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn r12_inversao_nao_exclui_a_correcao_comum() {
        let dic = vocabulario::dicionarios().unwrap();
        let original = Dictionary::new(EN_AFF, EN_DIC).unwrap();
        for palavra in ["herat", "HERAT"] {
            let mut esperado = Vec::new();
            original.suggester().with_ngram_suggestions(false).suggest(palavra, &mut esperado);
            esperado.sort_by_key(|t| composta(t));
            esperado.truncate(SUGESTOES);
            assert!(esperado.iter().any(|t| t.eq_ignore_ascii_case("heat")), "{esperado:?}");
            let lista = dic.sugerir(palavra, &[Idioma::EnUs]);
            assert!(lista[0].eq_ignore_ascii_case("heart"), "{lista:?}");
            assert_eq!(lista, esperado, "{palavra}");
        }
    }

    #[test]
    fn r12_duplicada_disputa_com_todas_as_omissoes_antes_do_corte() {
        let lexico = |dic, pecas| Lexico::carregar("SET UTF-8\n", dic, pecas, None).unwrap();
        let c = Corretor {
            en_us: lexico("5\nabc\nabacc\nabbcc\nabcbc\nabcdc\n", ""),
            pt_br: lexico("1\nazbcc\n", "azbcc"),
        };
        assert_eq!(c.sugerir("abcc", &[Idioma::EnUs]), ["abc", "abacc", "abbcc", "abcbc"]);
        assert_eq!(c.sugerir("abcc", &[Idioma::EnUs, Idioma::PtBr]), ["azbcc", "abc", "abacc", "abbcc"]);
    }

    #[test]
    fn r12_peca_na_quinta_omissao_entra_antes_do_corte() {
        let lexico = |dic, pecas| Lexico::carregar("SET UTF-8\n", dic, pecas, None).unwrap();
        let c = Corretor {
            en_us: lexico("4\nabxcdy\nacbcdz\nadbcdz\naebcdz\n", ""),
            pt_br: lexico("5\nabxcdy\nacbcdz\nadbcdz\naebcdz\nazbcdz\n", "azbcdz"),
        };
        let esperado = ["azbcdz", "abxcdy", "acbcdz", "adbcdz"];
        assert_eq!(c.sugerir("abcd", &[Idioma::PtBr]), esperado);
        assert_eq!(c.sugerir("abcd", &[Idioma::EnUs, Idioma::PtBr]), esperado);
    }

    #[test]
    fn r12_peca_na_quinta_troca_entra_antes_do_corte() {
        let dic = "5\nbacdef\nacbdef\nabdcef\nabcedf\nabcdfe\n";
        let lexico = |preferidas| Lexico::carregar("SET UTF-8\n", dic, preferidas, None).unwrap();
        let c = Corretor { pt_br: lexico("abcdfe"), en_us: lexico("") };
        let idiomas = &[Idioma::EnUs, Idioma::PtBr];
        assert_eq!(c.sugerir("abcdef", idiomas), ["abcdfe", "bacdef", "acbdef", "abdcef"]);
        assert_eq!(c.sugerir("abcdef", &[Idioma::EnUs]), ["bacdef", "acbdef", "abdcef", "abcedf"]);
    }

    #[test]
    fn r12_sufixos_deixam_de_ser_testados_em_toda_terminacao() {
        let afixos = afixos_pt();
        assert_eq!(PT_AFF.lines().count(), afixos.lines().count());
        let mut indexados = 0;
        let mut curtos = 0;
        for (antes, depois) in PT_AFF.lines().zip(afixos.lines()) {
            if antes == depois {
                continue;
            }
            let a: Vec<_> = antes.split_whitespace().collect();
            let b: Vec<_> = depois.split_whitespace().collect();
            assert_eq!((a.len(), b.len()), (5, 5));
            assert_eq!(a[0], "SFX");
            assert_eq!((b[0], b[1], b[4]), (a[0], a[1], a[4]));
            assert!(b[2].chars().all(char::is_alphabetic) && a[4].ends_with(b[2]), "{depois}");
            if a[3] == "0" {
                assert_eq!(b[2].strip_prefix(b[3]), Some(a[2]), "{antes} → {depois}");
                indexados += 1;
            } else {
                assert_eq!(a[3].chars().count(), 1);
                let comum = b[3].strip_suffix(a[3]).unwrap();
                assert!(!comum.is_empty());
                let retirar = if a[2] == "0" { "" } else { a[2] };
                assert_eq!(b[2].strip_prefix(comum), Some(retirar), "{antes} → {depois}");
                curtos += 1;
            }
        }
        // Das 58 regras sem acréscimo do VERO, só [aei]r não tem final fixo antes do r.
        assert_eq!(indexados, 57);
        assert_eq!(curtos, 386);
    }

    #[test]
    fn r12_flexoes_e_lista_completa_na_ordem_do_original() {
        let mut dic = Corretor::carregar().unwrap();
        let pt = &[Idioma::PtBr];
        let ambos = &[Idioma::PtBr, Idioma::EnUs];
        for forma in ["irmã", "campeã", "produz", "traz", "dormi", "parti", "elétrica", "ação"] {
            assert!(dic.palavra_correta(forma, pt), "{forma}");
        }
        let entradas = [
            "filtrp", "Filtrp", "FILTRP", "motpr", "freioo", "motorits", "eletrica", "acao", "irma", "pás", "cert",
            "para", "aut", "cardã",
        ];
        let pt_original = Lexico::carregar(PT_AFF, PT_DIC, COMPLEMENTO_PT, None).unwrap();
        assert!(!PT_AFF.lines().any(|l| l.starts_with("SFX Ý ") || l.starts_with("PFX Ý ")));
        for forma in ["fala", "bebe", "parti", "Abade-Minas", "produqx", "qzxwkjvf"] {
            assert_eq!(dic.pt_br.correta(forma), pt_original.correta(forma), "{forma}");
            assert_eq!(dic.pt_br.buscar(forma, false), pt_original.buscar(forma, false), "{forma}");
        }
        let en_original = Dictionary::new(EN_AFF, EN_DIC).unwrap();
        // Compare a busca sem o corte do balão com o Spellbook nos dicionários completos.
        for (idioma, original, erro, alvo) in [
            (Idioma::PtBr, &pt_original.dicionario, "qzvirabrequimkx", "virabrequim"),
            (Idioma::EnUs, &en_original, "transmissxxn", "transmission"),
        ] {
            let lexico = dic.lexico(idioma);
            let mut esperado = Vec::new();
            for palavra in entradas {
                original.suggester().with_ngram_suggestions(false).suggest(palavra, &mut esperado);
                assert_eq!(lexico.buscar(palavra, false), esperado, "{idioma:?} {palavra}");
            }
            original.suggester().with_ngram_suggestions(false).suggest(erro, &mut esperado);
            assert!(esperado.is_empty(), "{erro} sem n-gramas → {esperado:?}");
            original.suggest(erro, &mut esperado);
            assert_eq!(esperado.first().map(String::as_str), Some(alvo), "{erro}");
            assert_eq!(lexico.buscar(erro, true), esperado, "{erro}");
            esperado.truncate(SUGESTOES);
            assert_eq!(dic.sugerir(erro, &[idioma]), esperado, "{erro}");
        }

        // Preserve também a comparação da lista final com os afixos sem indexação.
        let atuais = entradas.map(|p| dic.sugerir(p, ambos));
        dic.pt_br = pt_original;
        for (palavra, atual) in entradas.into_iter().zip(atuais) {
            assert_eq!(atual, dic.sugerir(palavra, ambos), "{palavra}");
        }
    }
}
