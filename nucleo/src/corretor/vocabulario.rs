//! T079, fatia 2: o que o corretor aprende com cada pessoa, as escolhas dela e os comandos das telas.
//!
//! As três tabelas (migração 0041) só recebem linhas novas, com id sorteado, e viajam entre os computadores da loja:
//! a mesma pessoa usando dois computadores sem rede nunca abre uma diferença para o gerente.
//! - `vocabulario_uso`: a palavra ou expressão fora do dicionário usada num documento salvo. Aprendida = usada em
//!   [`DOCUMENTOS_PARA_APRENDER`] documentos distintos, com usos não esquecidos.
//! - `vocabulario_esquecido`: o "esquecer" cancela os usos que ele lista (sem relógio).
//! - `usuario_preferencia`: vale a linha de maior `ordem` (empate: o maior id).
//!
//! As posições que vão e voltam da tela são em unidades UTF-16 (as do `TextInput` do QML).

use std::collections::HashSet;
use std::sync::OnceLock;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use unicode_normalization::char::is_combining_mark;

use super::{composta, no_estilo, respeita_acentos, sem_acentos, Corretor, Idioma, SUGESTOES};
use crate::erro::{Erro, Resultado};
use crate::tempo;

/// Em quantos documentos distintos a palavra precisa aparecer para virar aprendida.
pub const DOCUMENTOS_PARA_APRENDER: i64 = 2;
/// Palavras de uma expressão, no máximo.
const PALAVRAS_POR_EXPRESSAO: usize = 4;
/// Usos gravados num documento, no máximo, somados todos os pedidos dele (cada campo ensina no seu pedido, e salvar
/// de novo o mesmo cadastro é o mesmo documento): um texto colado com centenas de termos desconhecidos (uma lista de
/// códigos, outro idioma) não enche a tabela que viaja. Os primeiros termos do documento contam; os outros contam
/// quando aparecerem em outro documento.
pub const USOS_POR_DOCUMENTO: i64 = 100;

const LIGADO: &str = "corretor_ligado";
const PT_BR: &str = "corretor_pt_br";
const EN_US: &str = "corretor_en_us";

/// A frase quando o último idioma é desligado.
pub const TEXTO_SEM_IDIOMA: &str = "Sem nenhum idioma, o corretor ficou desligado.";
/// A frase quando o corretor é ligado sem nenhum idioma.
pub const TEXTO_VOLTOU_PORTUGUES: &str = "O corretor voltou com o português ligado.";

static DICIONARIOS: OnceLock<Result<Corretor, String>> = OnceLock::new();

/// Os dicionários, carregados uma vez por programa (o primeiro a pedir espera a carga). A carga que falha, ou que
/// quebra, fica guardada como erro: o corretor responde com o erro (o campo só deixa de sugerir e o motivo vai para
/// o registro) e o resto do Rustinho segue sem perceber.
pub fn dicionarios() -> Resultado<&'static Corretor> {
    DICIONARIOS
        .get_or_init(|| carga_contida(Corretor::carregar))
        .as_ref()
        .map_err(|e| Erro::Interno(format!("dicionários do corretor: {e}")))
}

/// A carga sem deixar um pânico escapar: ele vira o erro guardado (sem tentar de novo a cada tecla).
fn carga_contida<F>(carregar: F) -> Result<Corretor, String>
where
    F: FnOnce() -> Result<Corretor, String> + std::panic::UnwindSafe,
{
    std::panic::catch_unwind(carregar).unwrap_or_else(|_| Err("a carga dos dicionários quebrou".to_string()))
}

/// Começa a carregar os dicionários em segundo plano (ao abrir o Rustinho), para a primeira sugestão não esperar.
pub fn aquecer() {
    if DICIONARIOS.get().is_some() {
        return;
    }
    let _ = std::thread::Builder::new().name("corretor".into()).spawn(|| {
        let _ = dicionarios();
    });
}

// ---------------------------------------------------------------------------------------------------------------
// Palavras do texto
// ---------------------------------------------------------------------------------------------------------------

/// Uma palavra do texto: letras e números seguidos, com hífen ou apóstrofo entre eles ("guarda-chuva", "d'água").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palavra {
    /// Como foi escrita (o apóstrofo curvo vira o reto, como nos dicionários).
    pub texto: String,
    /// Posição na tela (UTF-16), do começo e logo depois do fim.
    pub inicio: usize,
    pub fim: usize,
    pub letras: usize,
    /// Tem algarismo ("CG160", "15W40"): é código, não é conferida nem aprendida.
    pub tem_digito: bool,
    /// Separada da anterior só por espaços (forma expressão com ela).
    pub colada: bool,
}

impl Palavra {
    /// Conta para o corretor: sem algarismo e com 2 letras ou mais.
    fn conta(&self) -> bool {
        !self.tem_digito && self.letras >= 2
    }
}

fn parte_da_palavra(c: char) -> bool {
    c.is_alphanumeric() || is_combining_mark(c)
}

fn conector(c: char) -> bool {
    matches!(c, '-' | '\'' | '\u{2019}')
}

fn espaco(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\u{a0}')
}

/// As palavras do texto, em ordem.
pub fn palavras(texto: &str) -> Vec<Palavra> {
    let cs: Vec<char> = texto.chars().collect();
    let mut pos = Vec::with_capacity(cs.len() + 1);
    let mut p = 0;
    for c in &cs {
        pos.push(p);
        p += c.len_utf16();
    }
    pos.push(p);
    let mut saida: Vec<Palavra> = Vec::new();
    let mut so_espacos = true;
    let mut i = 0;
    while i < cs.len() {
        if !cs[i].is_alphanumeric() {
            if !espaco(cs[i]) {
                so_espacos = false;
            }
            i += 1;
            continue;
        }
        let mut j = i;
        loop {
            while j < cs.len() && parte_da_palavra(cs[j]) {
                j += 1;
            }
            if j + 1 < cs.len() && conector(cs[j]) && cs[j + 1].is_alphanumeric() {
                j += 1;
                continue;
            }
            break;
        }
        let pedaco = &cs[i..j];
        saida.push(Palavra {
            texto: pedaco.iter().map(|&c| if c == '\u{2019}' { '\'' } else { c }).collect(),
            inicio: pos[i],
            fim: pos[j],
            letras: pedaco.iter().filter(|c| c.is_alphabetic()).count(),
            tem_digito: pedaco.iter().any(|c| c.is_numeric()),
            colada: !saida.is_empty() && so_espacos,
        });
        so_espacos = true;
        i = j;
    }
    saida
}

/// A chave de um termo: minúsculas, espaços simples, apóstrofo reto.
pub fn chave_de(termo: &str) -> String {
    termo.replace('\u{2019}', "'").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn juntar(lista: &[Palavra]) -> String {
    lista.iter().map(|w| w.texto.as_str()).collect::<Vec<_>>().join(" ")
}

/// A sequência forma expressão: cada palavra colada na anterior e nenhuma com algarismo.
fn expressao_possivel(lista: &[Palavra]) -> bool {
    lista.iter().all(|w| !w.tem_digito) && lista.iter().skip(1).all(|w| w.colada)
}

// ---------------------------------------------------------------------------------------------------------------
// Escolhas
// ---------------------------------------------------------------------------------------------------------------

/// As escolhas do corretor de uma pessoa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Escolhas {
    pub ligado: bool,
    pub pt_br: bool,
    pub en_us: bool,
}

impl Escolhas {
    pub fn idiomas(&self) -> Vec<Idioma> {
        let mut v = Vec::new();
        if self.pt_br {
            v.push(Idioma::PtBr);
        }
        if self.en_us {
            v.push(Idioma::EnUs);
        }
        v
    }
}

/// As escolhas para a tela e os comandos (`Deserialize` com os nomes da tela).
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EscolhasEntrada {
    pub ligado: Option<bool>,
    pub pt_br: Option<bool>,
    pub en_us: Option<bool>,
}

fn preferencia(conn: &Connection, usuario: &str, chave: &str) -> Resultado<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT valor FROM usuario_preferencia WHERE usuario_id = ?1 AND chave = ?2
              ORDER BY ordem DESC, id DESC LIMIT 1",
            params![usuario, chave],
            |l| l.get(0),
        )
        .optional()?)
}

fn gravar_preferencia(conn: &Connection, usuario: &str, chave: &str, valor: &str) -> Resultado<()> {
    conn.execute(
        "INSERT INTO usuario_preferencia (id, usuario_id, chave, valor, ordem, gravada_em)
         VALUES (?1, ?2, ?3, ?4,
                 (SELECT COALESCE(MAX(ordem), 0) + 1 FROM usuario_preferencia WHERE usuario_id = ?2 AND chave = ?3),
                 ?5)",
        params![tempo::novo_id(), usuario, chave, valor, tempo::agora()],
    )?;
    Ok(())
}

/// Como estão gravadas (sem nada gravado, tudo ligado).
fn escolhas_gravadas(conn: &Connection, usuario: &str) -> Resultado<Escolhas> {
    let ligada = |chave: &str| -> Resultado<bool> { Ok(preferencia(conn, usuario, chave)?.as_deref() != Some("0")) };
    Ok(Escolhas { ligado: ligada(LIGADO)?, pt_br: ligada(PT_BR)?, en_us: ligada(EN_US)? })
}

/// As escolhas que valem: sem nenhum idioma (dois computadores desligando um idioma cada, sem rede), desligado.
pub fn escolhas(conn: &Connection, usuario: &str) -> Resultado<Escolhas> {
    let mut e = escolhas_gravadas(conn, usuario)?;
    e.ligado = e.ligado && (e.pt_br || e.en_us);
    Ok(e)
}

/// Grava as escolhas mudadas (só as chaves que mudaram ganham linha nova). Desligar o último idioma desliga o
/// corretor; ligar o corretor sem idioma liga o português. Devolve as escolhas que valem e o aviso, se houve.
pub fn salvar_escolhas(conn: &Connection, usuario: &str, pedido: &EscolhasEntrada) -> Resultado<Value> {
    let antes = escolhas_gravadas(conn, usuario)?;
    let mut novo = Escolhas {
        ligado: pedido.ligado.unwrap_or(antes.ligado),
        pt_br: pedido.pt_br.unwrap_or(antes.pt_br),
        en_us: pedido.en_us.unwrap_or(antes.en_us),
    };
    let mut aviso = None;
    if novo.ligado && !novo.pt_br && !novo.en_us {
        let desligou_idioma = (antes.pt_br && !novo.pt_br) || (antes.en_us && !novo.en_us);
        if desligou_idioma {
            novo.ligado = false;
            aviso = Some(TEXTO_SEM_IDIOMA);
        } else {
            novo.pt_br = true;
            aviso = Some(TEXTO_VOLTOU_PORTUGUES);
        }
    }
    for (chave, a, n) in
        [(LIGADO, antes.ligado, novo.ligado), (PT_BR, antes.pt_br, novo.pt_br), (EN_US, antes.en_us, novo.en_us)]
    {
        if a != n {
            gravar_preferencia(conn, usuario, chave, if n { "1" } else { "0" })?;
        }
    }
    let valem = escolhas(conn, usuario)?;
    Ok(json!({ "ligado": valem.ligado, "ptBr": valem.pt_br, "enUs": valem.en_us, "aviso": aviso }))
}

// ---------------------------------------------------------------------------------------------------------------
// Vocabulário
// ---------------------------------------------------------------------------------------------------------------

/// Uma palavra ou expressão aprendida: a chave (minúsculas) e como a pessoa escreveu da última vez.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Aprendida {
    pub chave: String,
    pub termo: String,
}

/// O uso não cancelado por um "esquecer" (para as consultas abaixo; `u` é a `vocabulario_uso`).
const USO_VALE: &str = "NOT EXISTS (SELECT 1 FROM vocabulario_esquecido e, json_each(e.usos) j
                                     WHERE e.usuario_id = u.usuario_id AND e.chave = u.chave AND j.value = u.id)";

/// As aprendidas da pessoa, em ordem alfabética (sem acento).
pub fn aprendidas(conn: &Connection, usuario: &str) -> Resultado<Vec<Aprendida>> {
    let mut lista: Vec<Aprendida> = conn
        .prepare(&format!(
            "SELECT u.chave, u.termo, MAX(u.usado_em) FROM vocabulario_uso u
              WHERE u.usuario_id = ?1 AND {USO_VALE}
              GROUP BY u.chave HAVING COUNT(DISTINCT u.documento) >= ?2"
        ))?
        .query_map(params![usuario, DOCUMENTOS_PARA_APRENDER], |l| {
            Ok(Aprendida { chave: l.get(0)?, termo: l.get(1)? })
        })?
        .collect::<Result<_, _>>()?;
    lista.sort_by_cached_key(|a| (sem_acentos(&a.chave), a.chave.clone()));
    Ok(lista)
}

fn documentos_da_chave(conn: &Connection, usuario: &str, chave: &str) -> Resultado<i64> {
    Ok(conn.query_row(
        &format!(
            "SELECT COUNT(DISTINCT u.documento) FROM vocabulario_uso u
              WHERE u.usuario_id = ?1 AND u.chave = ?2 AND {USO_VALE}"
        ),
        params![usuario, chave],
        |l| l.get(0),
    )?)
}

fn ja_usada_no_documento(conn: &Connection, usuario: &str, chave: &str, documento: &str) -> Resultado<bool> {
    Ok(conn.query_row(
        &format!(
            "SELECT EXISTS(SELECT 1 FROM vocabulario_uso u
                            WHERE u.usuario_id = ?1 AND u.chave = ?2 AND u.documento = ?3 AND {USO_VALE})"
        ),
        params![usuario, chave, documento],
        |l| l.get(0),
    )?)
}

/// Os termos de um texto que contam uso: as palavras que nenhum idioma ligado reconhece e as expressões de 2 a 4
/// palavras coladas com pelo menos uma delas, que começam e terminam com 3 letras ou mais.
fn candidatos(dic: &Corretor, idiomas: &[Idioma], textos: &[String]) -> Vec<(String, String)> {
    let mut vistos = HashSet::new();
    let mut palavras_novas = Vec::new();
    let mut expressoes = Vec::new();
    for texto in textos {
        let lista = palavras(texto);
        let desconhecida: Vec<bool> =
            lista.iter().map(|w| w.conta() && !dic.palavra_correta(&w.texto, idiomas)).collect();
        for (w, &d) in lista.iter().zip(&desconhecida) {
            if d && vistos.insert(chave_de(&w.texto)) {
                palavras_novas.push((chave_de(&w.texto), w.texto.clone()));
            }
        }
        for i in 0..lista.len() {
            for n in 2..=PALAVRAS_POR_EXPRESSAO {
                let Some(trecho) = lista.get(i..i + n) else { break };
                if !expressao_possivel(trecho) {
                    break;
                }
                let bordas = trecho[0].letras >= 3 && trecho[n - 1].letras >= 3;
                if bordas && desconhecida[i..i + n].iter().any(|&d| d) {
                    let termo = juntar(trecho);
                    if vistos.insert(chave_de(&termo)) {
                        expressoes.push((chave_de(&termo), termo));
                    }
                }
            }
        }
    }
    palavras_novas.extend(expressoes);
    palavras_novas
}

/// Conta um uso de cada termo do documento salvo (uma vez por documento). Devolve os que viraram aprendidos agora.
/// Com o corretor desligado, nada é aprendido.
pub fn aprender(conn: &Connection, usuario: &str, documento: &str, textos: &[String]) -> Resultado<Vec<String>> {
    let documento = documento.trim();
    if documento.is_empty() {
        return Err(Erro::campo("documento", "Falta dizer qual documento foi salvo."));
    }
    let e = escolhas(conn, usuario)?;
    if !e.ligado {
        return Ok(Vec::new());
    }
    let dic = dicionarios()?;
    let ja: HashSet<String> = aprendidas(conn, usuario)?.into_iter().map(|a| a.chave).collect();
    let agora = tempo::agora();
    let mut gravados: i64 = conn.query_row(
        "SELECT COUNT(*) FROM vocabulario_uso WHERE usuario_id = ?1 AND documento = ?2",
        params![usuario, documento],
        |l| l.get(0),
    )?;
    let mut novas = Vec::new();
    for (chave, termo) in candidatos(dic, &e.idiomas(), textos) {
        if vetado(dic, &chave) {
            continue;
        }
        if gravados >= USOS_POR_DOCUMENTO {
            break;
        }
        if ja.contains(&chave) || ja_usada_no_documento(conn, usuario, &chave, documento)? {
            continue;
        }
        conn.execute(
            "INSERT INTO vocabulario_uso (id, usuario_id, chave, termo, documento, usado_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![tempo::novo_id(), usuario, &chave, &termo, documento, &agora],
        )?;
        gravados += 1;
        if documentos_da_chave(conn, usuario, &chave)? >= DOCUMENTOS_PARA_APRENDER {
            novas.push(termo);
        }
    }
    Ok(novas)
}

/// Esquece a palavra ou expressão (Esc no balão, lixeira nas Configurações): cancela os usos que valem. Volta a
/// contar do zero se for usada de novo. A palavra do dicionário não se esquece. Devolve quantos usos cancelou.
pub fn esquecer(conn: &Connection, usuario: &str, termo: &str) -> Resultado<usize> {
    let chave = chave_de(termo);
    if chave.is_empty() {
        return Err(Erro::campo("chave", "Escolha a palavra para esquecer."));
    }
    let ids: Vec<String> = conn
        .prepare(&format!(
            "SELECT u.id FROM vocabulario_uso u WHERE u.usuario_id = ?1 AND u.chave = ?2 AND {USO_VALE} ORDER BY u.id"
        ))?
        .query_map(params![usuario, &chave], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    if ids.is_empty() {
        if !chave.contains(' ') && dicionarios()?.palavra_correta(&chave, &[Idioma::PtBr, Idioma::EnUs]) {
            return Err(Erro::validacao(format!("“{chave}” é do dicionário: não dá para esquecer.")));
        }
        return Ok(0);
    }
    conn.execute(
        "INSERT INTO vocabulario_esquecido (id, usuario_id, chave, usos, esquecido_em) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![tempo::novo_id(), usuario, &chave, json!(ids).to_string(), tempo::agora()],
    )?;
    Ok(ids.len())
}

/// As escolhas e a lista das aprendidas (Configurações › Corretor).
pub fn ler(conn: &Connection, usuario: &str) -> Resultado<Value> {
    let e = escolhas(conn, usuario)?;
    Ok(json!({ "ligado": e.ligado, "ptBr": e.pt_br, "enUs": e.en_us, "aprendidas": aprendidas(conn, usuario)? }))
}

// ---------------------------------------------------------------------------------------------------------------
// Sugestões
// ---------------------------------------------------------------------------------------------------------------

fn vetado(dic: &Corretor, texto: &str) -> bool {
    let lista = palavras(texto);
    lista.iter().enumerate().any(|(i, p)| {
        let s = chave_de(&p.texto);

        // O VERO marca também palavras de ligação como NOSUGGEST.
        // Entre duas palavras da expressão, elas fazem parte do contexto.
        let ligacao_interna = matches!(s.as_str(), "do" | "e" | "o" | "os")
            && p.colada
            && lista.get(i + 1).is_some_and(|proxima| proxima.colada);

        dic.en_us.sem_sugestao.contains(&s) || (!ligacao_interna && dic.pt_br.sem_sugestao.contains(&s))
    })
}

#[derive(Clone)]
struct Sugestao {
    texto: String,
    inicio: usize,
    fim: usize,
    chave: Option<String>,
}

impl Sugestao {
    fn ordem(&self, inicio_palavra: usize) -> (u8, usize) {
        // Entre expressões, prefira a que aproveita mais palavras já digitadas.
        if self.inicio < inicio_palavra {
            return (2, self.inicio);
        }
        // Entre aprendidas, a mais curta primeiro. O dicionário já traz as peças na ordem de preferência.
        match (composta(&self.texto), self.chave.is_some()) {
            (false, true) => (0, self.texto.chars().count()),
            (false, false) => (1, 0),
            (true, true) => (3, self.texto.chars().count()),
            (true, false) => (4, 0),
        }
    }
}

fn sugerir_ao_balao(saida: &mut Vec<Sugestao>, inicio: usize, digitado: &str, s: Sugestao) {
    let ordem = s.ordem(inicio);
    let pos = saida.partition_point(|x| x.ordem(inicio) <= ordem);
    if pos == SUGESTOES {
        return;
    }
    let chave = chave_de(&s.texto);
    if chave == chave_de(digitado) {
        return;
    }
    // A mesma legenda pode corrigir o trecho inteiro ou só a última
    // palavra. Fica a edição prioritária, mesmo que tenha chegado depois.
    if let Some(i) = saida.iter().position(|x| chave_de(&x.texto) == chave) {
        if i < pos {
            return;
        }
        saida.remove(i);
    }
    saida.insert(pos, s);
    saida.truncate(SUGESTOES);
}

/// As palavras erradas fora do cursor e até quatro sugestões a partir da terceira letra.
/// O cursor é dado em UTF-16. Sem ele, todas as palavras são conferidas.
pub fn sugerir(conn: &Connection, usuario: &str, texto: &str, cursor: Option<usize>) -> Resultado<Value> {
    sugerir_no_campo(conn, usuario, texto, cursor, None, false, false)
}

/// A posição é a do TextInput, em UTF-16. Verificar a palavra inteira em
/// torno dela, inclusive pontuação, antes de separar as palavras do dicionário.
fn pesquisa_sem_grafia(conn: &Connection, texto: &str, cursor: Option<usize>, lista: &[Palavra]) -> Resultado<bool> {
    let Some(cursor) = cursor else { return Ok(true) };
    let mut inicio = 0;
    let mut fim = texto.len();
    let mut posicao = 0;
    for (i, c) in texto.char_indices() {
        if c.is_whitespace() {
            if posicao >= cursor {
                fim = i;
                break;
            }
            inicio = i + c.len_utf8();
        }
        posicao += c.len_utf16();
    }
    let parte = &texto[inicio..fim];
    if parte.chars().any(|c| c.is_numeric() || c == '@') || parte.chars().filter(|c| c.is_alphabetic()).count() < 3 {
        return Ok(true);
    }
    // Um código pode ocupar várias palavras no meio da descrição. Guardar as
    // fronteiras para não confundir "porca rolam" com o código "AB-ROLAM".
    // O trecho que o editor substituiria é o do dicionário. "porca,rolam"
    // e "porca rolam" precisam proteger o mesmo código, inclusive após emoji.
    let mut termo = None;
    let mut tudo = String::new();
    let mut limites = vec![0];
    for palavra in lista {
        let inicio = tudo.len();
        tudo.push_str(&crate::texto::compactar(&palavra.texto));
        if palavra.inicio <= cursor && cursor <= palavra.fim {
            termo = Some((inicio, tudo.len()));
        }
        limites.push(tudo.len());
    }
    let Some((de, ate)) = termo else { return Ok(true) };
    let termo = &tudo[de..ate];
    if termo.is_empty() {
        return Ok(true);
    }
    let cobre = |codigo: &str| {
        limites.iter().copied().take_while(|&i| i <= de).any(|i| {
            let j = i + codigo.len();
            j >= ate && tudo[i..].starts_with(codigo) && limites.binary_search(&j).is_ok()
        })
    };
    // Uma só varredura, fora da fila dos resultados, mesmo para consultas longas.
    let mut consulta = conn.prepare_cached(
        "SELECT codigo_compacto FROM produto_codigo_antigo WHERE instr(codigo_compacto,?1)>0
         UNION ALL SELECT codigo_compacto FROM produto_fornecedor WHERE instr(codigo_compacto,?1)>0
         UNION ALL SELECT codigos FROM produto WHERE instr(codigos,?1)>0",
    )?;
    let mut linhas = consulta.query([termo])?;
    while let Some(linha) = linhas.next()? {
        if linha.get::<_, String>(0)?.split_whitespace().any(cobre) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn sugerir_no_campo(
    conn: &Connection,
    usuario: &str,
    texto: &str,
    cursor: Option<usize>,
    maximo: Option<usize>,
    maiusculas: bool,
    pesquisa: bool,
) -> Resultado<Value> {
    let e = escolhas(conn, usuario)?;
    if !e.ligado {
        return Ok(json!({ "ligado": false, "erradas": [], "palavra": null, "sugestoes": [] }));
    }
    let lista = palavras(texto);
    if pesquisa && pesquisa_sem_grafia(conn, texto, cursor, &lista)? {
        return Ok(json!({"ligado":true, "erradas":[], "palavra":null, "sugestoes":[]}));
    }
    let idiomas = e.idiomas();
    let dic = dicionarios()?;
    let total = texto.encode_utf16().count();
    let atual = cursor.map(|c| c.min(total)).and_then(|c| lista.iter().position(|w| w.inicio <= c && c <= w.fim));
    let mut aprendidas = aprendidas(conn, usuario)?;
    aprendidas.retain(|a| !vetado(dic, &a.termo));
    let palavras_aprendidas: HashSet<&str> =
        aprendidas.iter().filter(|a| !a.chave.contains(' ')).map(|a| a.chave.as_str()).collect();
    let erradas: Vec<Value> = lista
        .iter()
        .enumerate()
        .filter(|(k, w)| {
            !pesquisa
                && Some(*k) != atual
                && w.conta()
                && !palavras_aprendidas.contains(chave_de(&w.texto).as_str())
                && !dic.palavra_correta(&w.texto, &idiomas)
        })
        .map(|(_, w)| json!({ "inicio": w.inicio, "fim": w.fim }))
        .collect();
    let Some(k) = atual else {
        return Ok(json!({ "ligado": true, "erradas": erradas, "palavra": null, "sugestoes": [] }));
    };
    let w = &lista[k];
    let mut saida: Vec<Sugestao> = Vec::new();
    if w.letras >= 3 && !w.tem_digito {
        // 1. Aprendidas que começam na palavra atual, inclusive expressões sem contexto anterior.
        let chave = chave_de(&w.texto);
        let base = sem_acentos(&chave);
        let aprendida_inteira = palavras_aprendidas.contains(chave.as_str());
        // A reserva de contexto precisa conhecer também as simples que ficaram fora das quatro vagas.
        let mut simples = HashSet::new();
        let espaco = |inicio: usize| super::Espaco {
            limite: maximo.map_or(usize::MAX, |m| m.saturating_sub(total - (w.fim - inicio))),
            maiusculas,
        };
        let disponivel = espaco(w.inicio);
        let mut oferecer = |saida: &mut Vec<Sugestao>, texto: String, chave: Option<String>| {
            if chave.is_some() && !disponivel.cabe(&texto) {
                return;
            }
            if w.colada && !composta(&texto) {
                simples.insert(texto.clone());
            }
            let s = Sugestao { texto, inicio: w.inicio, fim: w.fim, chave };
            sugerir_ao_balao(saida, w.inicio, &w.texto, s);
        };
        for a in &aprendidas {
            if a.chave != chave && sem_acentos(&a.chave).starts_with(&base) && respeita_acentos(&chave, &a.chave) {
                oferecer(&mut saida, no_estilo(&w.texto, &a.termo), Some(a.chave.clone()));
            }
        }
        // 2. Garanta vaga para a primeira simples de cada origem antes do corte.
        let mut termos =
            if aprendida_inteira { Vec::new() } else { dic.sugerir_no_espaco(&w.texto, &idiomas, disponivel) };
        termos.retain(|t| {
            let chave = chave_de(t);
            !saida.iter().any(|s| chave_de(&s.texto) == chave)
        });
        if termos.iter().any(|t| !composta(t)) {
            saida.truncate(SUGESTOES - 1);
        }
        for t in termos {
            oferecer(&mut saida, t, None);
        }
        // 3. Entre quatro simples, reserve uma vaga para a primeira edição distinta.
        let reservar = saida.len() == SUGESTOES && saida.iter().all(|s| !composta(&s.texto));
        let mut antes = 0;
        while antes < PALAVRAS_POR_EXPRESSAO - 1 && k > antes && expressao_possivel(&lista[k - antes - 1..=k]) {
            antes += 1;
        }
        'contextos: for n in (1..=antes).rev() {
            let trecho = &lista[k - n..=k];
            let digitado = juntar(trecho);
            let inicio = trecho[0].inicio;
            let fixo = texto.encode_utf16().skip(inicio).take(w.inicio - inicio);
            let prefixo = chave_de(&digitado);
            let base = sem_acentos(&prefixo);
            for a in aprendidas.iter().filter(|a| a.chave.contains(' ')) {
                let alvo = sem_acentos(&a.chave);
                if alvo.starts_with(&base) && alvo != base && respeita_acentos(&prefixo, &a.chave) {
                    // Na busca, o contexto ajuda a completar a palavra atual, mas pode
                    // conter códigos. Nunca reescrever nem mudar a caixa do prefixo.
                    if pesquisa {
                        let resto = a.termo.split_whitespace().skip(n).collect::<Vec<_>>().join(" ");
                        if !resto.is_empty() {
                            let s = Sugestao {
                                texto: no_estilo(&w.texto, &resto),
                                inicio: w.inicio,
                                fim: w.fim,
                                chave: Some(a.chave.clone()),
                            };
                            if disponivel.cabe(&s.texto) {
                                sugerir_ao_balao(&mut saida, w.inicio, &w.texto, s);
                            }
                        }
                        continue;
                    }
                    let s = Sugestao {
                        texto: no_estilo(&digitado, &a.termo),
                        inicio,
                        fim: w.fim,
                        chave: Some(a.chave.clone()),
                    };
                    if !espaco(inicio).cabe(&s.texto) {
                        continue;
                    }
                    if reservar {
                        // Só há repetição se substituir apenas a última palavra der o mesmo texto no campo.
                        let repetida = s.texto.rsplit_once(' ').is_some_and(|(_, termo)| {
                            simples.contains(termo)
                                && fixo.clone().chain(termo.encode_utf16()).eq(s.texto.encode_utf16())
                        });
                        if repetida {
                            continue;
                        }
                        let ultima = SUGESTOES - 1;
                        let unica_do_dicionario = saida.iter().position(|x| x.chave.is_none()) == Some(ultima);
                        saida.remove(if unica_do_dicionario { ultima - 1 } else { ultima });
                        saida.push(s);
                        break 'contextos;
                    }
                    sugerir_ao_balao(&mut saida, w.inicio, &digitado, s);
                }
            }
        }
    }
    let sugestoes: Vec<Value> = saida
        .into_iter()
        .map(|s| {
            json!({ "texto": s.texto, "inicio": s.inicio, "fim": s.fim, "aprendida": s.chave.is_some(), "chave": s.chave })
        })
        .collect();
    Ok(json!({
        "ligado": true,
        "erradas": erradas,
        "palavra": { "inicio": w.inicio, "fim": w.fim },
        "sugestoes": sugestoes,
    }))
}

// ---------------------------------------------------------------------------------------------------------------
// Comandos das telas
// ---------------------------------------------------------------------------------------------------------------

pub mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use super::EscolhasEntrada;
    use crate::despacho::{ler, Classe, Comando, Pedido};
    use crate::erro::Resultado;

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "corretor_aprender", classe: Classe::Caixa, funcao: corretor_aprender },
        Comando { nome: "corretor_esquecer", classe: Classe::Caixa, funcao: corretor_esquecer },
        Comando { nome: "corretor_ler", classe: Classe::Leitura, funcao: corretor_ler },
        Comando { nome: "corretor_salvar", classe: Classe::Caixa, funcao: corretor_salvar },
        Comando { nome: "corretor_sugerir", classe: Classe::Leitura, funcao: corretor_sugerir },
    ];

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct AprenderEntrada {
        documento: String,
        textos: Vec<String>,
    }

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct EsquecerEntrada {
        chave: String,
    }

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct SugerirEntrada {
        texto: String,
        cursor: Option<usize>,
        maximo: Option<usize>,
        maiusculas: bool,
        pesquisa: bool,
    }

    fn corretor_aprender(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: AprenderEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        let novas = super::aprender(&tx, p.usuario_id, &d.documento, &d.textos)?;
        tx.commit()?;
        Ok(json!({ "aprendidas": novas }))
    }

    fn corretor_esquecer(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: EsquecerEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        let n = super::esquecer(&tx, p.usuario_id, &d.chave)?;
        tx.commit()?;
        Ok(json!({ "esquecidos": n }))
    }

    fn corretor_ler(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        super::ler(&*p.conn, p.usuario_id)
    }

    fn corretor_salvar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: EscolhasEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        let r = super::salvar_escolhas(&tx, p.usuario_id, &d)?;
        tx.commit()?;
        Ok(r)
    }

    fn corretor_sugerir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: SugerirEntrada = ler(dados)?;
        super::sugerir_no_campo(&*p.conn, p.usuario_id, &d.texto, d.cursor, d.maximo, d.maiusculas, d.pesquisa)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn trechos(t: &str) -> Vec<(String, usize, usize, bool)> {
        palavras(t).into_iter().map(|w| (w.texto, w.inicio, w.fim, w.colada)).collect()
    }

    #[test]
    fn palavras_com_hifen_apostrofo_e_posicoes_utf16() {
        assert_eq!(
            trechos("Bomba d’água, guarda-chuva"),
            vec![("Bomba".into(), 0, 5, false), ("d'água".into(), 6, 12, true), ("guarda-chuva".into(), 14, 26, false),]
        );
        // O emoji ocupa 2 posições na tela (UTF-16); a palavra depois dele fica no lugar certo.
        assert_eq!(trechos("Óleo 🚗 Dudu"), vec![("Óleo".into(), 0, 4, false), ("Dudu".into(), 8, 12, false)]);
        // Hífen e apóstrofo nas pontas não são da palavra.
        assert_eq!(trechos("-freio- 'x'"), vec![("freio".into(), 1, 6, false), ("x".into(), 9, 10, false)]);
    }

    #[test]
    fn codigo_com_algarismo_nao_conta_e_quebra_a_expressao() {
        let l = palavras("Pastilha CG160 Titan");
        assert!(l[1].tem_digito && !l[1].conta());
        assert!(!expressao_possivel(&l[0..2]) && !expressao_possivel(&l[1..3]));
        assert!(l[2].colada, "colada vale só pelo espaço; o algarismo é que quebra");
    }

    #[test]
    fn pontuacao_e_quebra_de_linha_separam_expressoes() {
        let l = palavras("Dudu, do fusca\nazul");
        assert_eq!(l.iter().map(|w| w.colada).collect::<Vec<_>>(), vec![false, false, true, false]);
    }

    // Diretriz do dono (15/12): a falha de um módulo não estraga os outros. O pânico na carga dos dicionários vira o
    // erro guardado do corretor, sem escapar para quem pediu.
    #[test]
    fn t079_carga_que_quebra_vira_erro_guardado() {
        let r = carga_contida(|| panic!("dicionário estragado de propósito"));
        assert_eq!(r.err().as_deref(), Some("a carga dos dicionários quebrou"));
        let r = carga_contida(|| Err("arquivo ruim".to_string()));
        assert_eq!(r.err().as_deref(), Some("arquivo ruim"));
    }

    #[test]
    fn t079_nosuggest_preserva_ligacao_interna_sem_liberar_outros_verbetes() {
        let dic = dicionarios().unwrap();

        for ligacao in ["do", "e", "o", "os"] {
            assert!(dic.pt_br.sem_sugestao.contains(ligacao));

            assert!(!vetado(dic, &format!("Juvinho {ligacao} Fusca")));
            assert!(vetado(dic, ligacao));
            assert!(vetado(dic, &format!("{ligacao} Fusca")));
            assert!(vetado(dic, &format!("Juvinho {ligacao}")));
        }

        assert!(!vetado(dic, "Juvinho DO Fusca"));
        assert!(vetado(dic, "Juvinho, do Fusca"));
        assert!(vetado(dic, "Juvinho do, Fusca"));

        // Outros verbetes portugueses marcados continuam vetados.
        assert!(vetado(dic, "Juvinho bi Fusca"));
        assert!(vetado(dic, "Juvinho auto Fusca"));

        // O veto inglês vale em qualquer posição da expressão.
        assert!(vetado(dic, "bullshit"));
        assert!(vetado(dic, "bullshit Juvinho"));
        assert!(vetado(dic, "Juvinho bullshit Fusca"));
        assert!(vetado(dic, "Juvinho BULLSHIT"));
    }

    #[test]
    fn chave_em_minusculas_com_espaco_simples() {
        assert_eq!(chave_de("  Dudu   do\tFusca "), "dudu do fusca");
        assert_eq!(chave_de("D’ÁGUA"), "d'água");
    }
}
