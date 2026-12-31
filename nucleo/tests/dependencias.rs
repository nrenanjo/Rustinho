//! Quem pode depender de quem (modularização, etapa 0).
//!
//! Lê os fontes do núcleo seguindo as declarações `mod` a partir do
//! `nucleo/src/lib.rs` (com `#[path]` e `include!`), monta o grafo entre os
//! módulos de primeiro nível pelos caminhos que citam um módulo e separa o
//! código de produção do código de teste: módulos declarados sob
//! `#[cfg(test)]`, itens e trechos sob `#[cfg(test)]` e o recurso
//! `ancoras-de-teste`, que só os testes ligam. O `#[cfg(test)]` de fora
//! esconde só o que ele marca: o item, a instrução, o braço de `match` ou o
//! elemento de uma lista (campo, variante, parâmetro, argumento), que acaba na
//! vírgula; o `#![cfg(test)]` de dentro, até o fim do bloco em que está; o
//! `cfg_attr(test, …)`, só o próprio atributo. Na dúvida o leitor acaba o
//! trecho de teste cedo: pode reprovar à toa, nunca deixar passar.
//!
//! Vale o caminho escrito de qualquer jeito, inclusive em grupos
//! (`use crate::{a::X, b}`): a partir da raiz (`crate::produtos`), da pasta de
//! cima (`super::produtos`, entre vizinhos da mesma pasta de domínio) ou de um
//! nome à vista (`lote::X` dentro do `compras`). Vale também dentro de um
//! atributo: à vista (`#[derive(super::produtos::X)]`), num texto com `::`
//! (`#[serde(default = "crate::produtos::padrao")]`) ou num texto com um nome
//! só, que no `compras` pode ser um módulo de dentro dele (`with = "lote"`).
//! Só ficam de fora as frases (o `doc`, as notas de `deprecated` e `must_use`,
//! o `reason` dos avisos) e os nomes que o serde grava (`rename`, `tag`…),
//! porque não criam dependência.
//!
//! Reprova em produção o que esconderia do leitor de quem o código depende:
//!
//! - apelido ou `*` para a crate ou para uma pasta inteira, e `super` dentro de
//!   um grupo (`super::{super::x}`);
//! - macro própria (`macro_rules!`) e `#[macro_use]` acima dos módulos: os
//!   caminhos e os pedaços que uma macro recebe valem onde ela é chamada, e o
//!   leitor só a vê onde está escrita;
//! - `include!` sem o nome do arquivo ou com apelido; `path` dentro de
//!   `cfg_attr` ou num módulo em bloco; o mesmo arquivo em dois módulos;
//! - função chamada pelo nome do símbolo (`no_mangle`, `export_name`,
//!   `link_name`);
//! - texto de atributo que não dá para ler como caminho: com `\`, que pode ser
//!   o próprio `::` (`\x3a\x3a`), ou com aspas, parênteses ou colchetes soltos;
//! - `use` no `mod.rs` de uma pasta de domínio, que só declara os módulos;
//! - no `lib.rs`, um nome que não venha, um por um, de um módulo daqui ou de uma
//!   crate de fora ([`CRATES_REEXPORTADAS`]), ou que tome o nome de um módulo.
//!
//! Fica de fora a chamada que não diz o módulo de quem é chamado: o método de
//! um valor (`x.gravar()`) ou de um tipo (`T::novo()`) com o `impl` noutro
//! módulo que não o do tipo, e a função recebida como valor. Os testes
//! `trava_*` do fim do arquivo conferem cada jeito.
//!
//! Os ciclos de produção que já existiam ficavam REGISTRADOS em
//! [`SETAS_EM_CICLO`]: cada entrada era uma seta `de → para` que estava dentro
//! de um ciclo, e cada etapa da modularização tirou da lista os ciclos que
//! desfez. Desde o passo 10 da T100 a lista está VAZIA e não volta a crescer:
//! o teste falha com qualquer seta dentro de um ciclo (dependência circular
//! nova) e também se alguém registrar uma seta na lista.
//!
//! Para ver o grafo inteiro (setas, contagens, componentes e pares):
//! `RUSTINHO_DEPENDENCIAS_MOSTRAR=1 cargo test -p rustinho-nucleo --test dependencias -- --nocapture`.
//!
//! Sem dependências novas: um leitor de fontes simples (comentários, textos,
//! textos crus, caracteres e tempos de vida) basta para achar os caminhos; os
//! testes `leitor_*` do fim do arquivo conferem o leitor.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

/// Setas de produção que estão dentro de um ciclo. Formato: módulo de origem e
/// os destinos que fecham ciclo. Uma etapa que desfaz um ciclo tira as setas
/// dele daqui; nunca se acrescenta uma seta (isso seria aceitar um ciclo novo).
///
/// - Etapa 0 (commit `f4ddbb5`): 137 setas, um componente de 34 módulos.
/// - Etapa 1: `VERSAO` desceu para a base e `registro → api` e `backup → api`
///   sumiram; com elas, 90 setas saíram de ciclo. Ficam 47, em 4 componentes
///   (2, 3, 7 e 10 módulos).
/// - Etapa 4 (ciclo D): o comprovante (`impressao`) recebe pronto o corpo da
///   DRE e da lista de compra; `impressao → dre` e `impressao → reposicao`
///   sumiram, e as 4 setas de `dre`/`impressao`/`reposicao` saíram. Ficam 43.
/// - Etapa 4 (ciclo C): as datas do `receber` foram para `tempo`, o cálculo
///   dos cheques de `vendas` para `cheques`, as duas consultas do resumo do
///   caixa para `caixa` e a OS que vira venda para `vendas`; 13 setas saíram.
///   Ficam 30; do componente C, só `cheques ↔ receber` (decisão do dono).
/// - 0.9.19 Beta (010, T005): saiu o `loja::garantir_ao_abrir` (não se cria loja sem senha), e com ele a seta
///   `banco → loja`.
/// - T100, passo 2: as gravações das parcelas descem para o crediário; saem duas setas em ciclo.
/// - T100, passo 3: as portas de sempre descem para o portátil; saem quatro setas em ciclo.
/// - T100, passo 4: o ciclo recebe a trava e as frases descem para rede_local; saem duas setas em ciclo.
/// - T100, passo 5: a desistência sobe para juncao; saem cinco setas em ciclo.
/// - T100, passo 6: a estrutura desce para um módulo próprio; saem duas setas em ciclo.
/// - T100, passo 7: a troca usa a estrutura; saem quatro setas em ciclo.
/// - T100, passo 8: o backup usa a estrutura; saem duas setas em ciclo.
/// - T100, passo 9: quem recomeça a troca é a própria troca, e o nome do caixa desce para caminhos; saem duas setas em
///   ciclo.
/// - T100, passo 10: quem dá os códigos às peças e às pessoas sobe para atribuicao; saem as quatro últimas setas. A
///   lista fica vazia.
const SETAS_EM_CICLO: &[(&str, &[&str])] = &[];

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

// ---------------------------------------------------------------- leitor

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tipo {
    Nome,
    Simbolo,
    Texto,
    Outro,
}

#[derive(Clone, Debug)]
struct Token {
    tipo: Tipo,
    texto: String,
    linha: usize,
}

fn letra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Divide o fonte em nomes, símbolos (`::` junto) e textos; comentários somem.
fn tokens(fonte: &str, onde: &str) -> Vec<Token> {
    let c: Vec<char> = fonte.chars().collect();
    let n = c.len();
    let em = |k: usize| if k < n { c[k] } else { '\0' };
    let mut v = Vec::new();
    let mut i = 0;
    let mut linha = 1;
    while i < n {
        let ch = c[i];
        let linha_do_token = linha;
        let mut por = |tipo: Tipo, texto: String| v.push(Token { tipo, texto, linha: linha_do_token });
        if ch == '\n' {
            linha += 1;
            i += 1;
            continue;
        }
        // As duas marcas de direção também são espaço para o compilador.
        if ch.is_whitespace() || ch == '\u{200e}' || ch == '\u{200f}' {
            i += 1;
            continue;
        }
        if ch == '/' && em(i + 1) == '/' {
            while i < n && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && em(i + 1) == '*' {
            let mut nivel = 0;
            while i < n {
                if c[i] == '/' && em(i + 1) == '*' {
                    nivel += 1;
                    i += 2;
                } else if c[i] == '*' && em(i + 1) == '/' {
                    nivel -= 1;
                    i += 2;
                    if nivel == 0 {
                        break;
                    }
                } else {
                    if c[i] == '\n' {
                        linha += 1;
                    }
                    i += 1;
                }
            }
            continue;
        }
        // Texto cru: r"…", r#"…"#, br"…", cr#"…"#.
        let cru = match ch {
            'r' => Some(i + 1),
            'b' | 'c' if em(i + 1) == 'r' => Some(i + 2),
            _ => None,
        };
        if let Some(mut j) = cru {
            let mut cercas = 0;
            while em(j) == '#' {
                cercas += 1;
                j += 1;
            }
            if em(j) == '"' {
                j += 1;
                let comeco = j;
                loop {
                    assert!(j < n, "{onde}:{linha_do_token}: texto cru sem fim");
                    if c[j] == '"' && (0..cercas).all(|k| em(j + 1 + k) == '#') {
                        break;
                    }
                    if c[j] == '\n' {
                        linha += 1;
                    }
                    j += 1;
                }
                por(Tipo::Texto, c[comeco..j].iter().collect());
                i = j + 1 + cercas;
                continue;
            }
        }
        // Texto: "…", b"…", c"…".
        let aspas = match ch {
            '"' => Some(i),
            'b' | 'c' if em(i + 1) == '"' => Some(i + 1),
            _ => None,
        };
        if let Some(a) = aspas {
            let mut j = a + 1;
            while j < n && c[j] != '"' {
                if c[j] == '\\' {
                    j += 1;
                }
                if j < n && c[j] == '\n' {
                    linha += 1;
                }
                j += 1;
            }
            assert!(j < n, "{onde}:{linha_do_token}: texto sem fim");
            por(Tipo::Texto, c[a + 1..j].iter().collect());
            i = j + 1;
            continue;
        }
        // Caractere ('a', '\n', '\'', b'x') ou tempo de vida ('a, 'static).
        let apostrofo = match ch {
            '\'' => Some(i),
            'b' if em(i + 1) == '\'' => Some(i + 1),
            _ => None,
        };
        if let Some(a) = apostrofo {
            if em(a + 1) == '\\' {
                let mut j = a + 3;
                while j < n && c[j] != '\'' {
                    j += 1;
                }
                i = j + 1;
            } else if em(a + 2) == '\'' {
                i = a + 3;
            } else {
                let mut j = a + 1;
                while j < n && letra(c[j]) {
                    j += 1;
                }
                i = j;
            }
            por(Tipo::Outro, String::new());
            continue;
        }
        if letra(ch) {
            // `r#nome` é o mesmo nome.
            if ch == 'r' && em(i + 1) == '#' && letra(em(i + 2)) {
                i += 2;
            }
            let mut j = i;
            while j < n && letra(c[j]) {
                j += 1;
            }
            let tipo = if ch.is_ascii_digit() { Tipo::Outro } else { Tipo::Nome };
            por(tipo, c[i..j].iter().collect());
            i = j;
            continue;
        }
        if ch == ':' && em(i + 1) == ':' {
            por(Tipo::Simbolo, "::".into());
            i += 2;
            continue;
        }
        por(Tipo::Simbolo, ch.to_string());
        i += 1;
    }
    v
}

/// Para cada `(`, `[` e `{`, onde ele fecha (e vice-versa).
fn pares(t: &[Token], onde: &str) -> Vec<usize> {
    let mut par = vec![usize::MAX; t.len()];
    let mut pilha: Vec<usize> = Vec::new();
    for (i, k) in t.iter().enumerate() {
        if k.tipo != Tipo::Simbolo {
            continue;
        }
        let fecha = match k.texto.as_str() {
            "(" | "[" | "{" => {
                pilha.push(i);
                continue;
            }
            ")" => "(",
            "]" => "[",
            "}" => "{",
            _ => continue,
        };
        let a = pilha.pop().unwrap_or_else(|| panic!("{onde}:{}: '{}' sem abrir", k.linha, k.texto));
        assert_eq!(t[a].texto, fecha, "{onde}: '{}' da linha {} fechado na linha {}", t[a].texto, t[a].linha, k.linha);
        par[a] = i;
        par[i] = a;
    }
    if let Some(&a) = pilha.last() {
        panic!("{onde}:{}: '{}' sem fechar", t[a].linha, t[a].texto);
    }
    par
}

fn simbolo(t: &[Token], k: usize, s: &str) -> bool {
    t.get(k).is_some_and(|x| x.tipo == Tipo::Simbolo && x.texto == s)
}

fn nome(t: &[Token], k: usize, s: &str) -> bool {
    t.get(k).is_some_and(|x| x.tipo == Tipo::Nome && x.texto == s)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tri {
    Sim,
    Nao,
    Talvez,
}

/// Avalia um predicado de `cfg` sem saber a plataforma: `test` e o recurso
/// `ancoras-de-teste` valem "não"; o resto (windows, unix, target_os…) "talvez".
fn predicado(t: &[Token], p: &mut usize, onde: &str) -> Tri {
    let rotulo = t[*p].texto.clone();
    *p += 1;
    if simbolo(t, *p, "(") {
        *p += 1;
        let mut itens = Vec::new();
        while !simbolo(t, *p, ")") {
            itens.push(predicado(t, p, onde));
            if simbolo(t, *p, ",") {
                *p += 1;
            }
        }
        *p += 1;
        match rotulo.as_str() {
            "any" if itens.contains(&Tri::Sim) => Tri::Sim,
            "any" if itens.iter().all(|x| *x == Tri::Nao) => Tri::Nao,
            "all" if itens.contains(&Tri::Nao) => Tri::Nao,
            "all" if itens.iter().all(|x| *x == Tri::Sim) => Tri::Sim,
            "any" | "all" => Tri::Talvez,
            "not" => match itens.first() {
                Some(Tri::Sim) => Tri::Nao,
                Some(Tri::Nao) => Tri::Sim,
                _ => Tri::Talvez,
            },
            outro => panic!("{onde}: cfg({outro}…) desconhecido; ensine o leitor"),
        }
    } else if simbolo(t, *p, "=") {
        let valor = t[*p + 1].texto.clone();
        *p += 2;
        if rotulo == "feature" && valor == "ancoras-de-teste" {
            Tri::Nao
        } else {
            Tri::Talvez
        }
    } else if rotulo == "test" {
        Tri::Nao
    } else {
        Tri::Talvez
    }
}

/// Onde termina o item (ou a instrução) que começa em `inicio`: no `;`, no fim
/// do bloco `{…}` (a não ser que siga `else`, `.` ou `?`), na vírgula de um
/// braço de `match`, ou antes do fechamento do grupo de fora.
fn extensao(t: &[Token], par: &[usize], inicio: usize) -> usize {
    let mut j = inicio;
    let mut braco = false;
    while j < t.len() {
        if t[j].tipo == Tipo::Simbolo {
            match t[j].texto.as_str() {
                "(" | "[" => {
                    j = par[j] + 1;
                    continue;
                }
                "{" => {
                    j = par[j] + 1;
                    if nome(t, j, "else") || simbolo(t, j, ".") || simbolo(t, j, "?") {
                        continue;
                    }
                    return j;
                }
                ";" => return j + 1,
                "," if braco => return j + 1,
                ")" | "]" | "}" => return j,
                "=" if simbolo(t, j + 1, ">") => {
                    braco = true;
                    j += 2;
                    continue;
                }
                _ => {}
            }
        }
        j += 1;
    }
    t.len()
}

/// O texto do símbolo em `k` (vazio se não for símbolo).
fn sim(t: &[Token], k: usize) -> &str {
    match t.get(k) {
        Some(x) if x.tipo == Tipo::Simbolo => &x.texto,
        _ => "",
    }
}

/// O `(`, `[` ou `{` ainda aberto mais perto antes de `k` (pulando os grupos
/// que já fecharam).
fn abertura(t: &[Token], par: &[usize], k: usize) -> Option<usize> {
    let mut j = k;
    while j > 0 {
        j -= 1;
        match sim(t, j) {
            ")" | "]" | "}" => j = par[j],
            "(" | "[" | "{" => return Some(j),
            _ => {}
        }
    }
    None
}

/// Onde acaba o que um `#![cfg(test)]` esconde: o bloco em que ele está (ou o
/// arquivo). O compilador tira o item inteiro que tem o bloco (a função com a
/// assinatura, o `match`), mas o bloco basta: acabar cedo só pode reprovar à
/// toa, nunca deixar passar.
fn fim_do_bloco(t: &[Token], par: &[usize], i: usize) -> usize {
    abertura(t, par, i).map_or(t.len(), |o| par[o])
}

/// O que vem antes do atributo em `i` e dos outros atributos colados nele.
fn antes_dos_atributos(t: &[Token], par: &[usize], i: usize) -> Option<usize> {
    let mut k = i;
    while k > 0 {
        if sim(t, k - 1) == "]" {
            let a = par[k - 1];
            if a >= 1 && sim(t, a - 1) == "#" {
                k = a - 1;
                continue;
            }
            if a >= 2 && sim(t, a - 1) == "!" && sim(t, a - 2) == "#" {
                k = a - 2;
                continue;
            }
        }
        return Some(k - 1);
    }
    None
}

/// O que a chave `{` aberta em `b` guarda.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chave {
    /// Instruções ou itens: corpo de função, `impl`, `mod`, `if`, laço, bloco
    /// solto, corpo de fecho.
    Bloco,
    /// Os braços de um `match`.
    Bracos,
    /// Os campos de uma `struct` ou de uma `union`: só tipos.
    Campos,
    /// Qualquer outra lista (variantes de um `enum`, campos de um valor ou de
    /// um padrão) e o que o leitor não reconhece.
    Lista,
}

/// Lê o que vem antes da chave em `b`: logo antes (`=`, `else`, `loop`, `|`…
/// só abrem bloco) ou, no mesmo nível, a palavra que manda nela (`fn`,
/// `impl`, `if`, `match`, `struct`…). Uma chave de valor (`S { a: 1 }`) nunca
/// passa por bloco: na dúvida, é `Lista`.
fn chave(t: &[Token], par: &[usize], b: usize) -> Chave {
    let Some(k) = b.checked_sub(1) else { return Chave::Bloco };
    let antes = &t[k];
    let so_bloco = match antes.tipo {
        Tipo::Simbolo => {
            [";", "{", "}", "(", "[", ",", "=", "|"].contains(&antes.texto.as_str())
                || antes.texto == ">" && sim(t, k.wrapping_sub(1)) == "="
        }
        Tipo::Nome => ["else", "loop", "unsafe", "async", "move", "const"].contains(&antes.texto.as_str()),
        _ => false,
    };
    if so_bloco {
        return Chave::Bloco;
    }
    let mut k = k;
    let mut angulo = 0i32;
    let mut igual = false;
    let mut em = false;
    let achou = loop {
        let x = &t[k];
        let fora = angulo <= 0;
        if x.tipo == Tipo::Simbolo {
            match x.texto.as_str() {
                ")" | "]" => k = par[k],
                "}" | ";" | "(" | "[" | "{" => return Chave::Lista,
                ">" if sim(t, k.wrapping_sub(1)) == "=" => return Chave::Lista,
                ">" if sim(t, k.wrapping_sub(1)) == "-" => k -= 1,
                ">" => angulo += 1,
                "<" => angulo -= 1,
                "," if fora => return Chave::Lista,
                "=" if fora => igual = true,
                _ => {}
            }
        } else if x.tipo == Tipo::Nome {
            let antes = k.wrapping_sub(1);
            // `if let P = x {`, `while let …`, `&& let …`: a chave é do `if`.
            let condicao = igual && (nome(t, antes, "if") || nome(t, antes, "while") || sim(t, antes) == "&");
            match x.texto.as_str() {
                "if" | "while" => break Chave::Bloco,
                "match" => break Chave::Bracos,
                "let" if condicao => {}
                "struct" | "union" if !igual && t[k + 1].tipo == Tipo::Nome => return Chave::Campos,
                "mod" | "trait" | "extern" if !igual => break Chave::Bloco,
                "fn" | "impl" if fora && !igual => break Chave::Bloco,
                "in" if fora => em = true,
                "for" if fora && em => break Chave::Bloco,
                // Dentro de `<…>` (`Vec<fn()>`, `<const N: usize>`), em `impl X
                // for Y` e em `for<'a>`, a palavra não manda na chave; `union`
                // também é nome comum.
                "fn" | "impl" | "const" if !fora => {}
                "for" | "union" => {}
                "struct" | "enum" | "let" | "mod" | "trait" | "extern" | "fn" | "impl" | "const" | "static"
                | "type" | "return" | "break" => return Chave::Lista,
                _ => {}
            }
        }
        if k == 0 {
            return Chave::Lista;
        }
        k -= 1;
    };
    // Num guarda de `match` (`P if x == S { … }.y => …`) a chave é de um valor.
    let mut j = par[b] + 1;
    while j < t.len() {
        match sim(t, j) {
            "(" | "[" | "{" => {
                j = par[j] + 1;
                continue;
            }
            "=" if sim(t, j + 1) == ">" => return Chave::Lista,
            ";" | "," | ")" | "]" | "}" => break,
            _ => {}
        }
        j += 1;
    }
    achou
}

/// Se o `(` em `o` abre uma lista que só tem padrões e tipos: os parâmetros
/// de uma função (`fn f(…)`, `fn f<T>(…)`, o tipo `fn(…)`) ou os campos de uma
/// `struct` de tupla (`struct S(…)`).
fn parenteses_de_tipos(t: &[Token], par: &[usize], o: usize) -> bool {
    let Some(mut k) = o.checked_sub(1) else { return false };
    if nome(t, k, "fn") {
        return true;
    }
    if sim(t, k) == ">" {
        if sim(t, k.wrapping_sub(1)) == "-" {
            return false;
        }
        let mut nivel = 0;
        loop {
            match sim(t, k) {
                ")" | "]" | "}" => k = par[k],
                "(" | "[" | "{" | ";" => return false,
                ">" if sim(t, k.wrapping_sub(1)) != "-" => nivel += 1,
                "<" => {
                    nivel -= 1;
                    if nivel == 0 {
                        break;
                    }
                }
                _ => {}
            }
            let Some(antes) = k.checked_sub(1) else { return false };
            k = antes;
        }
        let Some(antes) = k.checked_sub(1) else { return false };
        k = antes;
    }
    t[k].tipo == Tipo::Nome && (nome(t, k.wrapping_sub(1), "fn") || nome(t, k.wrapping_sub(1), "struct"))
}

/// Onde termina o elemento de uma lista (campo, variante, parâmetro,
/// argumento, elemento de tupla ou de vetor, braço de `match`) que começa em
/// `inicio`: na vírgula, no `|` dos parâmetros de um fecho, no `>` dos
/// parâmetros genéricos, no `;`, no fim de um bloco `{…}` (a não ser que siga
/// `else`, `.` ou `?`) ou antes do fechamento da lista. Os `<…>` guardam as
/// vírgulas de dentro só num turbofish (`::<…>`) e, com `tipos`, numa lista de
/// tipos e padrões (`parenteses_de_tipos`, `Chave::Campos`); fora disso `<`
/// pode ser comparação (`a: x < y, b: …`), e acabar cedo é o seguro.
fn extensao_na_lista(t: &[Token], par: &[usize], inicio: usize, tipos: bool) -> usize {
    let mut j = inicio;
    let mut angulo = 0usize;
    while j < t.len() {
        match sim(t, j) {
            "(" | "[" => {
                j = par[j] + 1;
                continue;
            }
            "{" => {
                j = par[j] + 1;
                if angulo > 0 || nome(t, j, "else") || simbolo(t, j, ".") || simbolo(t, j, "?") {
                    continue;
                }
                return j;
            }
            ";" | ")" | "]" | "}" => return j,
            "," | "|" if angulo == 0 => return j,
            "<" if tipos || angulo > 0 || sim(t, j.wrapping_sub(1)) == "::" => angulo += 1,
            ">" if matches!(sim(t, j.wrapping_sub(1)), "-" | "=") => {}
            ">" if angulo > 0 => angulo -= 1,
            ">" => return j,
            _ => {}
        }
        j += 1;
    }
    t.len()
}

/// Onde termina o que um `#[cfg(…)]` de fora esconde: o atributo começa em
/// `i` e o que ele marca, em `s`. Num item, numa instrução ou no primeiro
/// braço de um `match`, vale `extensao`; num elemento de lista (depois de `(`,
/// `<`, `|`, de uma vírgula ou da chave de uma lista), `extensao_na_lista`,
/// que para na vírgula. O compilador tira só o elemento, e o que vem depois
/// dele é produção. Na dúvida o leitor trata como lista: acabar cedo só pode
/// reprovar à toa, nunca deixar passar.
fn fim_do_marcado(t: &[Token], par: &[usize], i: usize, s: usize) -> usize {
    let lista = |tipos| extensao_na_lista(t, par, s, tipos);
    let Some(k) = antes_dos_atributos(t, par, i) else { return extensao(t, par, s) };
    match sim(t, k) {
        ";" | "}" => extensao(t, par, s),
        "{" => match chave(t, par, k) {
            Chave::Bloco | Chave::Bracos => extensao(t, par, s),
            Chave::Campos => lista(true),
            Chave::Lista => lista(false),
        },
        "(" => lista(parenteses_de_tipos(t, par, k)),
        "," => match abertura(t, par, k) {
            Some(o) if sim(t, o) == "{" => lista(chave(t, par, o) == Chave::Campos),
            Some(o) if sim(t, o) == "(" => lista(parenteses_de_tipos(t, par, o)),
            _ => lista(false),
        },
        _ => lista(false),
    }
}

/// Onde começa cada item do grupo aberto em `j` (`{a::X, b}`).
fn itens_do_grupo(t: &[Token], par: &[usize], j: usize) -> Vec<usize> {
    let mut v = Vec::new();
    let mut k = j + 1;
    let mut comeco = true;
    while k < par[j] {
        if comeco {
            v.push(k);
            comeco = false;
        }
        if simbolo(t, k, "(") || simbolo(t, k, "[") || simbolo(t, k, "{") {
            k = par[k];
        } else if simbolo(t, k, ",") {
            comeco = true;
        }
        k += 1;
    }
    v
}

/// Se o nome em `k` está num grupo de `use` que continua um caminho
/// (`super::{super::x}`, também em `super::{{super as c}}`).
fn continua_caminho(t: &[Token], par: &[usize], k: usize) -> bool {
    let mut k = k;
    while let Some(o) = abertura(t, par, k) {
        match sim(t, o.wrapping_sub(1)) {
            "::" => return true,
            "{" | "," => k = o,
            _ => return false,
        }
    }
    false
}

/// Os primeiros nomes depois de `crate::` (ou de `super::` até a raiz ou até
/// uma pasta de domínio): `crate::a::X` dá `a`; `crate::{a::X, b}` dá `a` e
/// `b`. O `self` de um grupo (`crate::{self as raiz}`) sai como `self`.
fn alvos(t: &[Token], par: &[usize], j: usize) -> Vec<String> {
    if t.get(j).is_some_and(|x| x.tipo == Tipo::Nome) {
        return alvo_do_nome(t, par, j);
    }
    if !simbolo(t, j, "{") {
        return vec!["?".into()];
    }
    let mut v = Vec::new();
    for k in itens_do_grupo(t, par, j) {
        match t[k].tipo {
            Tipo::Nome => v.extend(alvo_do_nome(t, par, k)),
            _ => v.push("?".into()),
        }
    }
    v
}

/// O que um caminho pede a um módulo que também é pasta, a partir do que vem
/// depois de `compras::`: `compras::pendencias` quando segue um nome (quem lê a
/// crate sabe se ele é módulo da pasta: `Grafo::filhos`), `compras` para uma
/// função dele e para o `self`, `compras::*` para a pasta inteira e
/// `compras::as` para um apelido dela.
fn alvos_da_pasta(t: &[Token], par: &[usize], j: usize, pasta: &str) -> Vec<String> {
    if simbolo(t, j, "{") {
        return itens_do_grupo(t, par, j).into_iter().flat_map(|k| alvos_da_pasta(t, par, k, pasta)).collect();
    }
    if nome(t, j, "self") && nome(t, j + 1, "as") {
        return vec![format!("{pasta}::as")];
    }
    match t.get(j) {
        // `use compras::lote::g` no próprio `compras`, depois de `use crate::compras`.
        Some(x) if MODULOS_PASTA.contains(&x.texto.as_str()) => alvo_do_nome(t, par, j),
        Some(x) if x.texto == "*" => vec![format!("{pasta}::*")],
        Some(x) if x.tipo == Tipo::Nome && x.texto != "self" && !simbolo(t, j + 1, "(") => {
            vec![format!("{pasta}::{}", x.texto)]
        }
        _ => vec![pasta.to_string()],
    }
}

/// O módulo de um nome depois de `crate::`: o próprio nome ou, se for uma
/// pasta de domínio, o módulo dentro dela (`crate::dados::esquema` é `esquema`).
/// Em `crate::a::b::…` fica `a::b`: se `b` for um módulo com arquivo próprio
/// dentro de `a` (`crate::compras::pendencias`, passo 3.4), o alvo é `b`; senão,
/// `a` (veja `ler_crate`).
fn alvo_do_nome(t: &[Token], par: &[usize], k: usize) -> Vec<String> {
    if PASTAS_DE_DOMINIO.contains(&t[k].texto.as_str()) && simbolo(t, k + 1, "::") {
        return alvos(t, par, k + 2);
    }
    if MODULOS_PASTA.contains(&t[k].texto.as_str()) {
        if simbolo(t, k + 1, "::") {
            return alvos_da_pasta(t, par, k + 2, &t[k].texto);
        }
        if nome(t, k + 1, "as") {
            return vec![format!("{}::as", t[k].texto)];
        }
    }
    if simbolo(t, k + 1, "::") && t.get(k + 2).is_some_and(|x| x.tipo == Tipo::Nome) && simbolo(t, k + 3, "::") {
        return vec![format!("{}::{}", t[k].texto, t[k + 2].texto)];
    }
    vec![t[k].texto.clone()]
}

#[derive(Debug)]
struct Referencia {
    /// Caminho do módulo de onde sai a referência (vazio = raiz da crate).
    de: Vec<String>,
    alvo: String,
    teste: bool,
    linha: usize,
}

#[derive(Debug)]
struct Declaracao {
    caminho: Vec<String>,
    arquivo: Option<String>,
    teste: bool,
}

#[derive(Debug)]
struct Inclusao {
    arquivo: String,
    caminho: Vec<String>,
    teste: bool,
}

#[derive(Debug, Default)]
struct Analise {
    /// Funções que estariam disponíveis ao compilar o aplicativo sem recursos de teste.
    funcoes_do_programa: BTreeSet<String>,
    /// Tipos, variantes e constantes citados fora dos trechos de teste.
    nomes_com_maiuscula: BTreeSet<String>,
    refs: Vec<Referencia>,
    mods: Vec<Declaracao>,
    inclusoes: Vec<Inclusao>,
    /// Jeitos de escrever, em produção, que esconderiam o caminho do leitor.
    problemas: Vec<String>,
    /// Tabelas em que um texto de SQL grava (veja `escritas_sql`).
    escritas: Vec<Escrita>,
    /// Lugares que abrem uma transação (contrato C5, passo 3.5).
    transacoes: Vec<Transacao>,
    /// Tabelas que um texto de SQL lê (FROM/JOIN; veja `leituras_sql`). Só
    /// para o inventário da fase 8 (`RUSTINHO_DEPENDENCIAS_LUGARES`).
    leituras: Vec<Escrita>,
}

/// Uma abertura de transação: `.transaction()`, `.unchecked_transaction()`,
/// `.transaction_with_behavior(…)` ou um texto de SQL que começa com `BEGIN`.
#[derive(Debug)]
struct Transacao {
    de: Vec<String>,
    teste: bool,
    linha: usize,
}

#[derive(Debug)]
struct Escrita {
    de: Vec<String>,
    tabela: String,
    teste: bool,
    linha: usize,
    minuscula: bool,
}

/// O conserto pedido quando um caminho não dá para seguir.
const ESCREVA: &str =
    "assim a trava não vê de quem o código depende: escreva o caminho do módulo (`crate::produtos::…`)";

/// Se o código no `caminho` fica acima dos módulos do grafo: no `lib.rs` ou no
/// `mod.rs` de uma pasta (de domínio ou o `compras`).
fn acima_dos_modulos(caminho: &[String]) -> bool {
    match caminho {
        [] => true,
        [d] => PASTAS_DE_DOMINIO.contains(&d.as_str()) || MODULOS_PASTA.contains(&d.as_str()),
        _ => false,
    }
}

/// Se o texto em `k`, dentro de um atributo, é uma frase, e não caminho: o
/// `doc` (também `doc(alias = …)` num `cfg_attr`), as notas de `deprecated` e
/// `must_use`, o `reason` dos avisos (`allow`, `expect`…) e as mensagens de
/// `diagnostic::on_unimplemented`. Nenhum deles cria dependência.
fn frase(t: &[Token], par: &[usize], k: usize) -> bool {
    const CHAVES: &[&str] = &["doc", "deprecated", "must_use", "reason"];
    const DONOS: &[&str] = &["doc", "deprecated", "allow", "expect", "warn", "deny", "forbid", "on_unimplemented"];
    let chave =
        k >= 2 && simbolo(t, k - 1, "=") && t[k - 2].tipo == Tipo::Nome && CHAVES.contains(&t[k - 2].texto.as_str());
    let dono = abertura(t, par, k).is_some_and(|o| {
        sim(t, o) == "(" && o > 0 && t[o - 1].tipo == Tipo::Nome && DONOS.contains(&t[o - 1].texto.as_str())
    });
    chave || dono
}

/// Se o texto em `k`, dentro de um `#[serde(…)]`, é um nome que o serde grava
/// ou uma mensagem dele (`rename = "lote"`, `rename(serialize = "lote")`,
/// `tag`, `alias`…): nunca é caminho.
fn nome_gravado(t: &[Token], par: &[usize], k: usize) -> bool {
    const CHAVES: &[&str] = &["rename", "rename_all", "rename_all_fields", "alias", "tag", "content", "expecting"];
    let dono = |k: usize| abertura(t, par, k).and_then(|o| o.checked_sub(1));
    if k < 2 || !simbolo(t, k - 1, "=") {
        return false;
    }
    let chave = if nome(t, k - 2, "serialize") || nome(t, k - 2, "deserialize") { dono(k) } else { Some(k - 2) };
    chave.is_some_and(|c| CHAVES.contains(&t[c].texto.as_str()) && dono(c).is_some_and(|d| nome(t, d, "serde")))
}

/// Se o texto de um atributo, já sem `\`, dá para ler como código: sem aspas e
/// com `(`, `[` e `{` que fecham na ordem.
fn legivel(texto: &str) -> bool {
    let mut abertos = Vec::new();
    for c in texto.chars() {
        let abre = match c {
            '"' => return false,
            '(' | '[' | '{' => {
                abertos.push(c);
                continue;
            }
            ')' => '(',
            ']' => '[',
            '}' => '{',
            _ => continue,
        };
        if abertos.pop() != Some(abre) {
            return false;
        }
    }
    abertos.is_empty()
}

/// Atributos que deixam uma função ser chamada pelo nome do símbolo, sem
/// caminho nenhum (`extern "C" { fn x(); }`).
const PELO_SIMBOLO: &[&str] = &["no_mangle", "export_name", "link_name"];

/// Lê um arquivo que está no módulo `base`; `teste_inicial` quando o arquivo
/// inteiro é de teste.
fn analisar(fonte: &str, onde: &str, base: &[String], teste_inicial: bool) -> Analise {
    analisar_dentro(fonte, onde, base, &[], teste_inicial, 1)
}

/// O mesmo para um trecho que está dentro dos módulos em bloco `dentro` e
/// começa na `linha`: o texto de um atributo, lido como caminho.
fn analisar_dentro(
    fonte: &str,
    onde: &str,
    base: &[String],
    dentro: &[String],
    teste_inicial: bool,
    linha: usize,
) -> Analise {
    let mut t = tokens(fonte, onde);
    for x in &mut t {
        x.linha += linha - 1;
    }
    let par = pares(&t, onde);
    let n = t.len();
    let mut a = Analise::default();
    let mut fim_teste = if teste_inicial { usize::MAX } else { 0 };
    let mut blocos: Vec<(String, usize)> = dentro.iter().map(|m| (m.clone(), usize::MAX)).collect();
    let mut arquivo_pendente: Option<String> = None;
    // Até onde os caminhos já foram lidos (grupo de um `use`).
    let mut lido = 0;
    // Até onde vai o `use` que está sendo lido.
    let mut uso = 0;
    let no_arquivo_da_pasta = base.len() == 1 && MODULOS_PASTA.contains(&base[0].as_str());
    // O atributo que está sendo lido como código: até onde ele vai e até onde
    // ele é só de teste (`cfg_attr(test, …)`).
    let mut atributo = 0;
    let mut atributo_de_teste = 0;
    let mut i = 0;
    while i < n {
        while blocos.last().is_some_and(|b| i > b.1) {
            blocos.pop();
        }
        let caminho: Vec<String> = base.iter().cloned().chain(blocos.iter().map(|b| b.0.clone())).collect();
        let teste = i < fim_teste || i < atributo_de_teste;
        if !teste && t[i].tipo == Tipo::Nome && t[i].texto.starts_with(char::is_uppercase) {
            a.nomes_com_maiuscula.insert(t[i].texto.clone());
        }
        if !teste && nome(&t, i, "fn") && t.get(i + 1).is_some_and(|x| x.tipo == Tipo::Nome) {
            a.funcoes_do_programa.insert(t[i + 1].texto.clone());
        }
        if simbolo(&t, i, "#") && (simbolo(&t, i + 1, "[") || (simbolo(&t, i + 1, "!") && simbolo(&t, i + 2, "["))) {
            let interno = simbolo(&t, i + 1, "!");
            let abre = if interno { i + 2 } else { i + 1 };
            let fecha = par[abre];
            let corpo = &t[abre + 1..fecha];
            if nome(corpo, 0, "cfg") && simbolo(corpo, 1, "(") {
                let mut p = 2;
                if predicado(corpo, &mut p, onde) == Tri::Nao {
                    let fim = if interno {
                        fim_do_bloco(&t, &par, i)
                    } else {
                        let mut s = fecha + 1;
                        while simbolo(&t, s, "#") && simbolo(&t, s + 1, "[") {
                            s = par[s + 1] + 1;
                        }
                        fim_do_marcado(&t, &par, i, s)
                    };
                    fim_teste = fim_teste.max(fim);
                }
                i = fecha + 1;
                continue;
            }
            if nome(corpo, 0, "path") && simbolo(corpo, 1, "=") && corpo.get(2).is_some_and(|x| x.tipo == Tipo::Texto) {
                arquivo_pendente = Some(corpo[2].texto.clone());
                i = fecha + 1;
                continue;
            }
            // A documentação não cria dependência.
            if nome(corpo, 0, "doc") {
                i = fecha + 1;
                continue;
            }
            // Os outros atributos são lidos como código, e os textos com `::`
            // dentro deles como caminho (veja abaixo).
            if nome(corpo, 0, "cfg_attr") && simbolo(corpo, 1, "(") {
                let mut p = 2;
                let so_de_teste = predicado(corpo, &mut p, onde) == Tri::Nao;
                if so_de_teste {
                    atributo_de_teste = fecha;
                }
                let arquivo = (p..corpo.len()).find(|&k| {
                    nome(corpo, k, "path")
                        && simbolo(corpo, k + 1, "=")
                        && corpo.get(k + 2).is_some_and(|x| x.tipo == Tipo::Texto)
                });
                if let Some(k) = arquivo {
                    if !so_de_teste {
                        arquivo_pendente = Some(corpo[k + 2].texto.clone());
                    }
                    if !teste && !so_de_teste {
                        a.problemas.push(format!(
                            "{onde}:{}: `path` dentro de `cfg_attr`: o leitor segue um arquivo e o programa pode usar outro; escreva o `#[path]` sem condição",
                            t[i].linha
                        ));
                    }
                }
            }
            // O que está num `cfg_attr(test, …)` é só de teste.
            let teste = teste || i < atributo_de_teste;
            let tem = |n: &str| corpo.iter().any(|x| x.tipo == Tipo::Nome && x.texto == n);
            if !teste && tem("macro_use") && acima_dos_modulos(&caminho) {
                a.problemas.push(format!(
                    "{onde}:{}: `#[macro_use]` leva as macros aos módulos de baixo; {ESCREVA}",
                    t[i].linha
                ));
            }
            if !teste && corpo.iter().any(|x| x.tipo == Tipo::Nome && PELO_SIMBOLO.contains(&x.texto.as_str())) {
                a.problemas.push(format!("{onde}:{}: função chamada pelo nome do símbolo; {ESCREVA}", t[i].linha));
            }
            atributo = fecha;
            i = abre + 1;
            continue;
        }
        // Dentro de um atributo, o texto é caminho para o compilador
        // (`#[serde(default = "crate::produtos::padrao")]`, `with = "…"`) e vale
        // onde o atributo está; as frases (`frase`) ficam de fora. Não é SQL.
        if i < atributo && t[i].tipo == Tipo::Texto {
            let texto = &t[i].texto;
            let com_dois_pontos = texto.contains("::");
            if !frase(&t, &par, i) && (com_dois_pontos || !nome_gravado(&t, &par, i)) {
                // O `\` pode ser o próprio `::` (`\x3a\x3a`) ou uma letra do nome.
                if texto.contains('\\') || (com_dois_pontos && !legivel(texto)) {
                    if !teste {
                        a.problemas.push(format!(
                            "{onde}:{}: texto de atributo que não dá para ler como caminho (`\\`, aspas, parênteses ou colchetes soltos); {ESCREVA}",
                            t[i].linha
                        ));
                    }
                } else if com_dois_pontos {
                    let d = analisar_dentro(texto, onde, base, &caminho[base.len()..], teste, t[i].linha);
                    a.refs.extend(d.refs);
                    a.problemas.extend(d.problemas);
                } else if no_arquivo_da_pasta && legivel(texto) {
                    // Um nome só (`with = "lote"`) é o módulo à vista no `compras`.
                    if let [x] = tokens(texto, onde).as_slice() {
                        if x.tipo == Tipo::Nome {
                            let alvo = format!("{}::{}", base[0], x.texto);
                            a.refs.push(Referencia { de: caminho.clone(), alvo, teste, linha: t[i].linha });
                        }
                    }
                }
            }
            i += 1;
            continue;
        }
        // O `super::`, os nomes à vista e os pedaços que uma macro recebe valem
        // no módulo que a chama, e o leitor a lê onde ela está escrita.
        if !teste && nome(&t, i, "macro_rules") && simbolo(&t, i + 1, "!") {
            a.problemas.push(format!(
                "{onde}:{}: macro própria: os caminhos dela valem onde ela é chamada, e a trava só a lê onde está escrita; escreva uma função",
                t[i].linha
            ));
        }
        // Um `use` (o `+ use<'a>` de um tipo não é).
        if nome(&t, i, "use") && !simbolo(&t, i + 1, "<") {
            uso = (i..n).find(|&k| simbolo(&t, k, ";")).unwrap_or(n);
            // `pub use produtos as loja;` no `mod.rs` da pasta: quem escreve
            // `super::loja` chega ao `produtos`, e o leitor vê o `loja`.
            if !teste && matches!(caminho.as_slice(), [d] if PASTAS_DE_DOMINIO.contains(&d.as_str())) {
                a.problemas.push(format!(
                    "{onde}:{}: `use` no mod.rs de uma pasta, que só declara os módulos; {ESCREVA}",
                    t[i].linha
                ));
            }
        }
        if nome(&t, i, "mod") && t.get(i + 1).is_some_and(|x| x.tipo == Tipo::Nome) {
            let m = t[i + 1].texto.clone();
            if simbolo(&t, i + 2, ";") {
                let mut c = caminho.clone();
                c.push(m);
                a.mods.push(Declaracao { caminho: c, arquivo: arquivo_pendente.take(), teste });
                i += 3;
                continue;
            }
            if simbolo(&t, i + 2, "{") {
                blocos.push((m, par[i + 2]));
                if arquivo_pendente.take().is_some() && !teste {
                    a.problemas.push(format!(
                        "{onde}:{}: `#[path]` num módulo em bloco muda a pasta dos módulos de dentro, e o leitor não a segue",
                        t[i].linha
                    ));
                }
                i += 3;
                continue;
            }
        }
        if nome(&t, i, "include")
            && simbolo(&t, i + 1, "!")
            && simbolo(&t, i + 2, "(")
            && t.get(i + 3).is_some_and(|x| x.tipo == Tipo::Texto)
            && simbolo(&t, i + 4, ")")
        {
            a.inclusoes.push(Inclusao { arquivo: t[i + 3].texto.clone(), caminho, teste });
            i += 5;
            continue;
        }
        if !teste && nome(&t, i, "include") && (simbolo(&t, i + 1, "!") || (i < uso && nome(&t, i + 1, "as"))) {
            a.problemas.push(format!(
                "{onde}:{}: `include!` sem o nome do arquivo escrito ou com apelido; {ESCREVA}",
                t[i].linha
            ));
        }
        if !teste && i < uso && nome(&t, i, "super") && continua_caminho(&t, &par, i) {
            a.problemas.push(format!(
                "{onde}:{}: `super` dentro de um grupo: escreva o caminho inteiro (`super::super::…`)",
                t[i].linha
            ));
        }
        let mut guardar = |alvos: Vec<String>| {
            for alvo in alvos {
                if alvo != "self" {
                    a.refs.push(Referencia { de: caminho.clone(), alvo, teste, linha: t[i].linha });
                } else if !teste {
                    a.problemas.push(format!("{onde}:{}: `self` da pasta inteira; {ESCREVA}", t[i].linha));
                }
            }
        };
        let comeca_caminho = t[i].tipo == Tipo::Nome && !(i > 0 && simbolo(&t, i - 1, "::"));
        // Da raiz (`crate::`), da pasta de cima (`super::`, quantos forem) ou do
        // próprio módulo (`self::`): `pasta` é de onde o resto do caminho parte.
        if comeca_caminho && ["crate", "self", "super"].contains(&t[i].texto.as_str()) {
            let mut pasta = if nome(&t, i, "crate") { Vec::new() } else { caminho.clone() };
            let mut j = i;
            let segue = loop {
                if nome(&t, j, "super") {
                    assert!(pasta.pop().is_some(), "{onde}:{}: super:: acima da raiz", t[i].linha);
                }
                if !simbolo(&t, j + 1, "::") {
                    break false;
                }
                j += 2;
                if !nome(&t, j, "super") {
                    break true;
                }
            };
            let raiz_ou_dominio = match pasta.as_slice() {
                [] => true,
                [d] => PASTAS_DE_DOMINIO.contains(&d.as_str()),
                _ => false,
            };
            let modulo_pasta = pasta.len() == 1 && MODULOS_PASTA.contains(&pasta[0].as_str());
            let da_macro = i > 0 && simbolo(&t, i - 1, "$");
            // `use crate as x`, `extern crate self as x`, `use super as x`.
            let apelido = !segue
                && (nome(&t, i, "crate") && (nome(&t, i + 1, "as") || nome(&t, i + 1, "self"))
                    || nome(&t, j, "super") && nome(&t, j + 1, "as"));
            if da_macro {
                // `$crate`: a macro já reprova.
            } else if apelido && raiz_ou_dominio {
                if !teste {
                    a.problemas.push(format!("{onde}:{}: apelido para a pasta inteira; {ESCREVA}", t[i].linha));
                }
            } else if apelido && modulo_pasta {
                guardar(vec![format!("{}::as", pasta[0])]);
            } else if segue && raiz_ou_dominio {
                guardar(alvos(&t, &par, j));
            } else if segue && modulo_pasta {
                guardar(alvos_da_pasta(&t, &par, j, &pasta[0]));
            }
            if segue && simbolo(&t, j, "{") {
                lido = lido.max(par[j]);
            }
            i = if segue { j } else { j + 1 };
            continue;
        }
        // De um nome à vista: `compras::lote::X` depois de `use crate::compras`,
        // ou `lote::X` e `use lote as l` no arquivo do próprio `compras`.
        if comeca_caminho && i >= lido {
            let e_pasta = MODULOS_PASTA.contains(&t[i].texto.as_str());
            if e_pasta && (simbolo(&t, i + 1, "::") || i < uso) {
                guardar(alvo_do_nome(&t, &par, i));
            } else if no_arquivo_da_pasta && nome(&t, i, "use") && i < uso {
                guardar(alvos_da_pasta(&t, &par, i + 1, &base[0]));
                lido = uso;
            } else if no_arquivo_da_pasta && simbolo(&t, i + 1, "::") {
                guardar(alvos_da_pasta(&t, &par, i, &base[0]));
            }
        }
        let abre_por_metodo = t[i].tipo == Tipo::Nome
            && ["transaction", "unchecked_transaction", "transaction_with_behavior"].contains(&t[i].texto.as_str())
            && i > 0
            && simbolo(&t, i - 1, ".")
            && simbolo(&t, i + 1, "(");
        let abre_por_sql = t[i].tipo == Tipo::Texto && t[i].texto.trim_start().to_uppercase().starts_with("BEGIN");
        if abre_por_metodo || abre_por_sql {
            a.transacoes.push(Transacao { de: caminho.clone(), teste, linha: t[i].linha });
        }
        if t[i].tipo == Tipo::Texto {
            for (tabela, minuscula) in escritas_sql_com_caixa(&t[i].texto) {
                a.escritas.push(Escrita { de: caminho.clone(), tabela, teste, linha: t[i].linha, minuscula });
            }
            for tabela in leituras_sql(&t[i].texto) {
                a.leituras.push(Escrita { de: caminho.clone(), tabela, teste, linha: t[i].linha, minuscula: false });
            }
        }
        i += 1;
    }
    a
}

/// Os nomes que o `lib.rs` põe na raiz com `use` e o caminho inteiro de cada
/// um (`pub use erro::{Erro, Resultado as R};` dá `Erro` → `erro::Erro` e `R` →
/// `erro::Resultado`). O `*` sai com o nome `*`. Vale o `use` sem `pub`: quem
/// está embaixo da raiz também o vê.
fn reexportes(fonte: &str, onde: &str) -> Vec<(String, Vec<String>)> {
    fn abrir(t: &[Token], par: &[usize], mut k: usize, pai: &[String], v: &mut Vec<(String, Vec<String>)>) {
        let mut caminho = pai.to_vec();
        while t.get(k).is_some_and(|x| x.tipo == Tipo::Nome) && simbolo(t, k + 1, "::") {
            // O `crate::` e o `self::` do começo são a própria raiz.
            if !caminho.is_empty() || !["crate", "self"].contains(&t[k].texto.as_str()) {
                caminho.push(t[k].texto.clone());
            }
            k += 2;
        }
        if simbolo(t, k, "{") {
            for item in itens_do_grupo(t, par, k) {
                abrir(t, par, item, &caminho, v);
            }
            return;
        }
        if !nome(t, k, "self") {
            caminho.push(t[k].texto.clone());
        } else if caminho.is_empty() {
            caminho.push("self".into());
        }
        let n = if nome(t, k + 1, "as") { t[k + 2].texto.clone() } else { caminho.last().cloned().unwrap_or_default() };
        v.push((n, caminho));
    }
    let t = tokens(fonte, onde);
    let par = pares(&t, onde);
    let mut v = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if simbolo(&t, i, "{") {
            i = par[i];
        } else if nome(&t, i, "use") {
            abrir(&t, &par, i + 1, &[], &mut v);
            i = (i..t.len()).find(|&k| simbolo(&t, k, ";")).unwrap();
        }
        i += 1;
    }
    v
}

// ----------------------------------------------------- um dono por tabela

/// As tabelas em que cada texto de SQL grava (INSERT, REPLACE, UPDATE,
/// DELETE). Nome montado na hora (`{tabela}`, `{}`) vira "*". Eventos de
/// gatilho (`AFTER UPDATE ON t`) e `ON CONFLICT … DO UPDATE SET` não gravam
/// por si (o corpo do gatilho, sim).
///
/// Palavras-chave em maiúsculas OU em minúsculas (a dev.3 gravou
/// `produto_gtin` e `xml_pendencia_identificacao` em minúsculas e a trava não
/// as via: AUD33-K02); mistas ("Update") não contam. Para texto comum não
/// contar ("update depois"), o UPDATE só vale com SET logo depois do nome.
fn escritas_sql(texto: &str) -> Vec<String> {
    escritas_sql_com_caixa(texto).into_iter().map(|(t, _)| t).collect()
}

/// Como `escritas_sql`, dizendo também se a gravação estava em minúsculas.
fn escritas_sql_com_caixa(texto: &str) -> Vec<(String, bool)> {
    let p: Vec<String> = texto
        .split(|c: char| c.is_whitespace() || c == '(' || c == ',' || c == ';')
        .filter(|x| !x.is_empty())
        .map(String::from)
        .collect();
    // A palavra em maiúsculas, se estiver toda em maiúsculas ou toda em minúsculas.
    let maiusc = |k: usize| {
        let x = p.get(k).cloned().unwrap_or_default();
        if x == x.to_ascii_lowercase() {
            x.to_ascii_uppercase()
        } else {
            x
        }
    };
    let tabela = |k: usize| -> Option<String> {
        let t = p.get(k)?;
        if t.starts_with('{') {
            return Some("*".into());
        }
        let t = t.strip_prefix("main.").or_else(|| t.strip_prefix("temp.")).unwrap_or(t);
        let t = t.trim_matches('"');
        (t.chars().next()?.is_ascii_alphabetic() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
            .then(|| t.to_string())
    };
    let mut v = Vec::new();
    for k in 0..p.len() {
        let mut j = k + 1;
        let alvo = match maiusc(k).as_str() {
            // "INSERT OR REPLACE INTO": o REPLACE não é outra gravação.
            "REPLACE" if k > 0 && maiusc(k - 1) == "OR" => continue,
            "INSERT" | "REPLACE" => {
                if maiusc(j) == "OR" {
                    j += 2;
                }
                if maiusc(j) != "INTO" {
                    continue;
                }
                tabela(j + 1)
            }
            "UPDATE" => {
                if maiusc(j) == "OR" {
                    j += 2;
                }
                if ["SET", "ON", "OF"].contains(&maiusc(j).as_str()) || maiusc(j + 1) != "SET" {
                    continue;
                }
                tabela(j)
            }
            "DELETE" if maiusc(j) == "FROM" => tabela(j + 1),
            _ => continue,
        };
        if let Some(t) = alvo {
            v.push((t, p.get(k).is_some_and(|x| x.chars().any(|c| c.is_ascii_lowercase()))));
        }
    }
    v
}

/// As tabelas que um texto de SQL lê: o nome depois de FROM ou JOIN (em
/// maiúsculas ou minúsculas), menos o `DELETE FROM` (gravação). Subconsulta
/// (`FROM (SELECT`) e nome montado na hora não contam. Só para o inventário
/// da fase 8: o filtro pelas tabelas do esquema fica com quem imprime.
fn leituras_sql(texto: &str) -> Vec<String> {
    let p: Vec<&str> = texto
        .split(|c: char| c.is_whitespace() || c == ')' || c == ',' || c == ';')
        .filter(|x| !x.is_empty())
        .collect();
    let mut v = Vec::new();
    for k in 0..p.len() {
        let w = p[k];
        let chave = w == "FROM" || w == "from" || w == "JOIN" || w == "join";
        if !chave || (k > 0 && (p[k - 1] == "DELETE" || p[k - 1] == "delete")) {
            continue;
        }
        let Some(t) = p.get(k + 1) else { continue };
        let t = t.strip_prefix("main.").unwrap_or(t).trim_matches('"');
        if t.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            v.push(t.to_string());
        }
    }
    v
}

// ----------------------------------------------------------------- grafo

#[derive(Debug, Default)]
struct Grafo {
    /// Módulos de primeiro nível e se são só de teste.
    modulos: BTreeMap<String, bool>,
    /// Os módulos com arquivo próprio dentro de um módulo que também é pasta
    /// (`compras::pendencias`).
    filhos: BTreeSet<String>,
    /// Setas entre módulos de primeiro nível, com quantas referências.
    producao: BTreeMap<(String, String), usize>,
    teste: BTreeMap<(String, String), usize>,
    /// Setas para nomes que o `lib.rs` reexporta de outra crate.
    externas: BTreeMap<(String, String), usize>,
    /// Primeiro lugar de cada seta de produção (para as mensagens).
    exemplo: BTreeMap<(String, String), String>,
    /// (tabela, módulo) que grava nela no código de produção, com o primeiro lugar.
    escritores: BTreeMap<(String, String), String>,
    /// Toda gravação de produção: (lugar, tabela, módulo, em minúsculas).
    gravacoes: Vec<(String, String, String, bool)>,
    /// Toda referência de produção entre módulos daqui: (de, para, lugar, alvo).
    lugares: Vec<(String, String, String, String)>,
    /// Toda leitura de produção: (lugar, tabela, módulo).
    leituras: Vec<(String, String, String)>,
    /// Módulo que abre a própria transação no código de produção, com o primeiro lugar.
    transacoes: BTreeMap<String, String>,
    /// Problemas de leitura (o teste falha se houver).
    problemas: Vec<String>,
}

/// Pastas de domínio (dev.3.3, passo 3.1) que só agrupam módulos: o lib.rs
/// os reexporta nos caminhos de antes. O `compras` é ao mesmo tempo a pasta e
/// o módulo de antes (`compras.rs` virou `compras/mod.rs`), por isso não está aqui.
const PASTAS_DE_DOMINIO: &[&str] = &["cadastros", "catalogo", "dados", "integracoes", "operacao", "servico", "troca"];

/// Módulos que também são pasta (o `compras.rs` virou `compras/mod.rs`): os
/// submódulos com arquivo próprio são módulos do grafo (`compras::pendencias`).
const MODULOS_PASTA: &[&str] = &["compras"];

/// As crates de fora que o `lib.rs` reexporta.
const CRATES_REEXPORTADAS: &[&str] = &["rustinho_base"];

/// O módulo de um caminho: o primeiro nome; dentro de uma pasta de domínio, o
/// módulo de dentro dela (`dados::banco` é `banco`; o `dados::esquema`, novo
/// da 3.2, também); no `compras`, os submódulos de arquivo próprio
/// (`importar`, reexportado pelo lib.rs, e o `pendencias`, novo da 3.4). Os
/// módulos escritos dentro do próprio arquivo (`compras::comandos`) e os de
/// dentro de qualquer outro módulo (`protocolo4::contas`) são parte dele, como
/// para quem os usa. Assim o grafo fica igual ao de antes das pastas.
fn modulo_de(caminho: &[String], filhos: &BTreeSet<String>) -> Option<String> {
    match caminho {
        [d, m, ..] if PASTAS_DE_DOMINIO.contains(&d.as_str()) || filhos.contains(&format!("{d}::{m}")) => {
            Some(m.clone())
        }
        [m, ..] => Some(m.clone()),
        [] => None,
    }
}

fn ler_crate(src: &Path) -> Grafo {
    let ler = |p: &Path| std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let lib = src.join("lib.rs");
    let raizes = reexportes(&ler(&lib), &lib.display().to_string());
    let reexp: BTreeMap<String, String> = raizes.iter().map(|(n, c)| (n.clone(), c[0].clone())).collect();
    let mut g = Grafo::default();
    let mut caminhos: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // Cada arquivo lido e o módulo em que foi lido (e se só como teste).
    let mut lidos: BTreeMap<PathBuf, (Vec<String>, bool)> = BTreeMap::new();
    let mut refs: Vec<(Referencia, String)> = Vec::new();
    let mut escritas: Vec<(Escrita, String)> = Vec::new();
    let mut transacoes: Vec<(Transacao, String)> = Vec::new();
    let mut leituras: Vec<(Escrita, String)> = Vec::new();
    let mut fila: VecDeque<(PathBuf, Vec<String>, bool)> = VecDeque::from([(lib.clone(), Vec::new(), false)]);
    while let Some((arq, caminho, teste)) = fila.pop_front() {
        let real = arq.canonicalize().unwrap_or_else(|e| panic!("{}: {e}", arq.display()));
        let onde = arq.strip_prefix(src).unwrap_or(&arq).display().to_string();
        // O mesmo arquivo em dois módulos (`#[path]` ou `include!`) seria lido
        // uma vez só, e o que ele usa ficaria só com um dos dois.
        // Lido antes só como teste (`#[cfg(test)] pub mod x; #[cfg(not(test))]
        // mod x;`), é lido de novo como produção.
        let antes = lidos.get(&real).filter(|(antes, so_teste)| !(*so_teste && !teste && *antes == caminho));
        if let Some((antes, so_teste)) = antes {
            if *antes != caminho && !(*so_teste && teste) {
                g.problemas.push(format!(
                    "{onde} está em dois módulos ({} e {}): a trava o lê uma vez só; use o módulo dele pelo caminho",
                    antes.join("::"),
                    caminho.join("::")
                ));
            }
            continue;
        }
        lidos.insert(real, (caminho.clone(), teste));
        let a = analisar(&ler(&arq), &onde, &caminho, teste);
        let pasta = arq.parent().unwrap().to_path_buf();
        let haste = arq.file_stem().unwrap().to_string_lossy().to_string();
        let filhos = if ["lib", "mod", "main"].contains(&haste.as_str()) { pasta.clone() } else { pasta.join(&haste) };
        for d in a.mods {
            let m = d.caminho.last().unwrap().clone();
            let pasta_de_dominio = d.caminho.len() == 1 && PASTAS_DE_DOMINIO.contains(&m.as_str());
            let de_dominio = d.caminho.len() == 2
                && (PASTAS_DE_DOMINIO.contains(&d.caminho[0].as_str())
                    || MODULOS_PASTA.contains(&d.caminho[0].as_str()));
            if (d.caminho.len() == 1 && !pasta_de_dominio) || de_dominio {
                g.modulos.entry(m.clone()).and_modify(|x| *x &= d.teste).or_insert(d.teste);
                // O grafo conhece cada módulo pelo nome: dois com o mesmo nome
                // virariam um só, e a dependência entre eles sumiria.
                match caminhos.insert(m.clone(), d.caminho.clone()) {
                    Some(outro) if outro != d.caminho => g.problemas.push(format!(
                        "dois módulos com o mesmo nome: {} e {}",
                        outro.join("::"),
                        d.caminho.join("::")
                    )),
                    _ => {}
                }
            }
            if d.caminho.len() == 2 && MODULOS_PASTA.contains(&d.caminho[0].as_str()) {
                g.filhos.insert(d.caminho.join("::"));
            }
            let arquivo = match d.arquivo {
                Some(p) => pasta.join(p),
                None => {
                    let mut base = filhos.clone();
                    for b in &d.caminho[caminho.len()..d.caminho.len() - 1] {
                        base.push(b);
                    }
                    let plano = base.join(format!("{m}.rs"));
                    if plano.exists() {
                        plano
                    } else {
                        base.join(&m).join("mod.rs")
                    }
                }
            };
            fila.push_back((arquivo, d.caminho, d.teste));
        }
        for inc in a.inclusoes {
            fila.push_back((pasta.join(&inc.arquivo), inc.caminho, inc.teste));
        }
        g.problemas.extend(a.problemas);
        refs.extend(a.refs.into_iter().map(|r| (r, onde.clone())));
        escritas.extend(a.escritas.into_iter().map(|e| (e, onde.clone())));
        transacoes.extend(a.transacoes.into_iter().map(|x| (x, onde.clone())));
        leituras.extend(a.leituras.into_iter().map(|e| (e, onde.clone())));
    }
    // Todo arquivo .rs da pasta tem de ter sido lido (senão o leitor perdeu algum).
    let mut pendentes = vec![src.to_path_buf()];
    while let Some(p) = pendentes.pop() {
        for item in std::fs::read_dir(&p).unwrap() {
            let c = item.unwrap().path();
            if c.is_dir() {
                pendentes.push(c);
            } else if c.extension().is_some_and(|e| e == "rs") && !lidos.contains_key(&c.canonicalize().unwrap()) {
                g.problemas.push(format!("arquivo não alcançado pelas declarações mod: {}", c.display()));
            }
        }
    }
    // O lib.rs só reexporta o módulo inteiro de uma pasta; o que é de dentro dele
    // sai pelo módulo (`pub use banco::caminho_padrao`), para a seta ter dono.
    // E o nome de um módulo é só dele, cada nome vem de um lugar só e, no fim,
    // de um módulo daqui ou de uma crate de fora (o que é escrito no próprio
    // lib.rs não tem módulo, e a dependência se perderia ali).
    let mut de_onde: BTreeMap<&str, &[String]> = BTreeMap::new();
    for (n, c) in &raizes {
        let (origem, inteiro) = (&c[0], c.join("::"));
        let de_pasta = PASTAS_DE_DOMINIO.contains(&origem.as_str()) || MODULOS_PASTA.contains(&origem.as_str());
        let conhecida = de_pasta
            || g.modulos.contains_key(origem)
            || (origem != n && reexp.contains_key(origem))
            || CRATES_REEXPORTADAS.contains(&origem.as_str());
        if n == "*" {
            g.problemas.push(format!("lib.rs: `{inteiro}` esconde os nomes que reexporta: escreva cada um"));
        } else if caminhos.get(n).is_some_and(|m| m != c) {
            g.problemas
                .push(format!("lib.rs: {n} é o nome de um módulo ({}), e não de {inteiro}", caminhos[n].join("::")));
        } else if de_pasta && !g.modulos.contains_key(n) {
            g.problemas.push(format!("lib.rs: {n} vem da pasta {origem}: reexporte pelo módulo dono dele"));
        } else if !conhecida {
            g.problemas
                .push(format!("lib.rs: {n} vem de {origem}, que não é módulo daqui nem está em CRATES_REEXPORTADAS"));
        } else if de_onde.insert(n, c).is_some_and(|outro| outro != c.as_slice()) {
            g.problemas.push(format!("lib.rs: {n} vem de dois lugares: a trava só segue um"));
        }
    }
    for (r, onde) in refs {
        let Some(de) = modulo_de(&r.de, &g.filhos) else { continue };
        let so_teste = g.modulos.get(&de).copied().unwrap_or(false);
        let teste = r.teste || so_teste;
        // Segue as reexportações do lib.rs até um módulo daqui ou outra crate:
        // `crate::Erro` → `erro` → `rustinho_base`.
        // `a::b` (veja `alvo_do_nome`): `b` se for módulo da pasta `a`; senão, `a`
        // (`protocolo4::loja` é o `protocolo4`, não o módulo `loja`).
        let mut para = match r.alvo.split_once("::") {
            Some((_, filho)) if g.filhos.contains(&r.alvo) => filho.to_string(),
            Some((pai, x @ ("*" | "as"))) if !teste && (x == "as" || pai != de) => {
                g.problemas.push(format!("{onde}:{}: `{pai}` inteiro (`*` ou apelido); {ESCREVA}", r.linha));
                continue;
            }
            Some((pai, _)) => pai.to_string(),
            None => r.alvo.clone(),
        };
        let mut passos = 0;
        while !g.modulos.contains_key(&para) && passos < 8 {
            match reexp.get(&para) {
                Some(origem) if *origem != para => para = origem.clone(),
                _ => break,
            }
            passos += 1;
        }
        let externa = !g.modulos.contains_key(&para);
        if r.alvo == "?" {
            g.problemas.push(format!("{onde}:{}: `*` ou caminho que o leitor não segue; {ESCREVA}", r.linha));
            continue;
        }
        if externa && passos == 0 {
            g.problemas.push(format!("{onde}:{}: crate::{} não é módulo nem reexportação do lib.rs", r.linha, r.alvo));
            continue;
        }
        if para == de {
            continue;
        }
        let chave = (de, para);
        if externa {
            if !teste {
                *g.externas.entry(chave).or_default() += 1;
            }
        } else if teste {
            *g.teste.entry(chave).or_default() += 1;
        } else {
            if g.modulos[&chave.1] {
                g.problemas.push(format!("{onde}:{}: código de produção usa o módulo de teste {}", r.linha, chave.1));
            }
            g.exemplo.entry(chave.clone()).or_insert_with(|| format!("{onde}:{}", r.linha));
            g.lugares.push((chave.0.clone(), chave.1.clone(), format!("{onde}:{}", r.linha), r.alvo.clone()));
            *g.producao.entry(chave).or_default() += 1;
        }
    }
    for (e, onde) in escritas {
        let Some(de) = modulo_de(&e.de, &g.filhos) else { continue };
        if e.teste || g.modulos.get(&de).copied().unwrap_or(false) {
            continue;
        }
        g.gravacoes.push((format!("{onde}:{}", e.linha), e.tabela.clone(), de.clone(), e.minuscula));
        g.escritores.entry((e.tabela, de)).or_insert_with(|| format!("{onde}:{}", e.linha));
    }
    for (e, onde) in leituras {
        let Some(de) = modulo_de(&e.de, &g.filhos) else { continue };
        if e.teste || g.modulos.get(&de).copied().unwrap_or(false) {
            continue;
        }
        g.leituras.push((format!("{onde}:{}", e.linha), e.tabela, de));
    }
    for (x, onde) in transacoes {
        let Some(de) = modulo_de(&x.de, &g.filhos) else { continue };
        // Aberta pelo atendente do comando (o submódulo `comandos` de cada
        // domínio): é a regra C5, não conta.
        if x.teste || g.modulos.get(&de).copied().unwrap_or(false) || x.de.iter().any(|n| n == "comandos") {
            continue;
        }
        g.transacoes.entry(de).or_insert_with(|| format!("{onde}:{}", x.linha));
    }
    g
}

/// Componentes fortemente conexos (Tarjan): módulo → número do componente.
fn componentes(setas: &BTreeSet<(String, String)>) -> BTreeMap<String, usize> {
    struct Estado<'a> {
        vizinhos: BTreeMap<&'a str, Vec<&'a str>>,
        indice: BTreeMap<&'a str, usize>,
        baixo: BTreeMap<&'a str, usize>,
        pilha: Vec<&'a str>,
        na_pilha: BTreeSet<&'a str>,
        proximo: usize,
        comp: BTreeMap<String, usize>,
        ncomp: usize,
    }
    fn visitar<'a>(e: &mut Estado<'a>, v: &'a str) {
        e.indice.insert(v, e.proximo);
        e.baixo.insert(v, e.proximo);
        e.proximo += 1;
        e.pilha.push(v);
        e.na_pilha.insert(v);
        for w in e.vizinhos.get(v).cloned().unwrap_or_default() {
            if !e.indice.contains_key(w) {
                visitar(e, w);
                let b = e.baixo[v].min(e.baixo[w]);
                e.baixo.insert(v, b);
            } else if e.na_pilha.contains(w) {
                let b = e.baixo[v].min(e.indice[w]);
                e.baixo.insert(v, b);
            }
        }
        if e.baixo[v] == e.indice[v] {
            loop {
                let w = e.pilha.pop().unwrap();
                e.na_pilha.remove(w);
                e.comp.insert(w.to_string(), e.ncomp);
                if w == v {
                    break;
                }
            }
            e.ncomp += 1;
        }
    }
    let mut e = Estado {
        vizinhos: BTreeMap::new(),
        indice: BTreeMap::new(),
        baixo: BTreeMap::new(),
        pilha: Vec::new(),
        na_pilha: BTreeSet::new(),
        proximo: 0,
        comp: BTreeMap::new(),
        ncomp: 0,
    };
    let mut nos = BTreeSet::new();
    for (a, b) in setas {
        e.vizinhos.entry(a.as_str()).or_default().push(b.as_str());
        nos.insert(a.as_str());
        nos.insert(b.as_str());
    }
    for v in nos {
        if !e.indice.contains_key(v) {
            visitar(&mut e, v);
        }
    }
    e.comp
}

/// As setas que estão dentro de algum ciclo.
fn setas_em_ciclo(setas: &BTreeSet<(String, String)>) -> BTreeSet<(String, String)> {
    let comp = componentes(setas);
    setas.iter().filter(|(a, b)| comp[a] == comp[b]).cloned().collect()
}

/// Um caminho de `de` até `ate` (o mais curto), para mostrar o ciclo.
fn caminho(setas: &BTreeSet<(String, String)>, de: &str, ate: &str) -> Vec<String> {
    let mut veio: BTreeMap<String, String> = BTreeMap::new();
    let mut fila = VecDeque::from([de.to_string()]);
    while let Some(v) = fila.pop_front() {
        if v == ate {
            let mut c = vec![v.clone()];
            let mut x = v;
            while let Some(p) = veio.get(&x) {
                c.push(p.clone());
                x = p.clone();
            }
            c.reverse();
            return c;
        }
        for (_, b) in setas.range((v.clone(), String::new())..).take_while(|(a, _)| *a == v) {
            if b != de && !veio.contains_key(b) {
                veio.insert(b.clone(), v.clone());
                fila.push_back(b.clone());
            }
        }
    }
    Vec::new()
}

fn mostrar(g: &Grafo) {
    let setas: BTreeSet<_> = g.producao.keys().cloned().collect();
    let comp = componentes(&setas);
    let prod: Vec<_> = g.modulos.iter().filter(|(_, t)| !**t).map(|(m, _)| m.as_str()).collect();
    let test: Vec<_> = g.modulos.iter().filter(|(_, t)| **t).map(|(m, _)| m.as_str()).collect();
    println!("== módulos de produção ({}): {}", prod.len(), prod.join(" "));
    println!("== módulos só de teste ({}): {}", test.len(), test.join(" "));
    println!("== setas de produção: {} ({} referências)", g.producao.len(), g.producao.values().sum::<usize>());
    for ((a, b), n) in &g.producao {
        println!("P {a} -> {b} {n}");
    }
    println!("== setas só de teste: {} ({} referências)", g.teste.len(), g.teste.values().sum::<usize>());
    for ((a, b), n) in &g.teste {
        println!("T {a} -> {b} {n}");
    }
    println!("== setas para outra crate (reexportadas no lib.rs): {}", g.externas.len());
    for ((a, b), n) in &g.externas {
        println!("X {a} -> {b} {n}");
    }
    let mut grupos: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    for (m, c) in &comp {
        grupos.entry(*c).or_default().push(m);
    }
    let ciclicos: Vec<_> = grupos.values().filter(|v| v.len() > 1).collect();
    println!("== componentes com ciclo (produção): {}", ciclicos.len());
    for v in &ciclicos {
        println!("C {} módulos: {}", v.len(), v.join(" "));
    }
    let em_ciclo = setas_em_ciclo(&setas);
    println!("== setas em ciclo (produção): {}", em_ciclo.len());
    println!("== pares mútuos (produção; ida/volta; entre parênteses contando os testes):");
    for ((a, b), n) in &g.producao {
        if a < b {
            if let Some(m) = g.producao.get(&(b.clone(), a.clone())) {
                let ta = n + g.teste.get(&(a.clone(), b.clone())).unwrap_or(&0);
                let tb = m + g.teste.get(&(b.clone(), a.clone())).unwrap_or(&0);
                println!("M {a} <-> {b} {n}/{m} ({ta}/{tb})");
            }
        }
    }
    println!("== pares mútuos só ao contar os testes (produção ida/volta; teste ida/volta):");
    let conta = |m: &BTreeMap<(String, String), usize>, a: &str, b: &str| {
        m.get(&(a.to_string(), b.to_string())).copied().unwrap_or(0)
    };
    let todas: BTreeSet<_> = g.producao.keys().chain(g.teste.keys()).cloned().collect();
    for (a, b) in &todas {
        if a < b && todas.contains(&(b.clone(), a.clone())) {
            let (pi, pv) = (conta(&g.producao, a, b), conta(&g.producao, b, a));
            if pi == 0 || pv == 0 {
                println!("MT {a} <-> {b} {pi}/{pv} {}/{}", conta(&g.teste, a, b), conta(&g.teste, b, a));
            }
        }
    }
    println!("== por módulo (produção): saídas / entradas");
    for m in &prod {
        let s = g.producao.keys().filter(|(a, _)| a == m).count();
        let e = g.producao.keys().filter(|(_, b)| b == m).count();
        println!("F {m} {s} {e}");
    }
    println!("== SETAS_EM_CICLO como está hoje:");
    let mut por: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (a, b) in &em_ciclo {
        por.entry(a).or_default().push(format!("\"{b}\""));
    }
    for (a, bs) in por {
        println!("    (\"{a}\", &[{}]),", bs.join(", "));
    }
}

fn setas_registradas() -> BTreeSet<(String, String)> {
    let mut v = BTreeSet::new();
    for (a, bs) in SETAS_EM_CICLO {
        for b in *bs {
            assert!(v.insert((a.to_string(), b.to_string())), "seta repetida na lista: {a} → {b}");
        }
    }
    v
}

#[test]
fn nenhum_ciclo_novo_entre_os_modulos_do_nucleo() {
    let src = raiz().join("nucleo/src");
    let g = ler_crate(&src);
    assert!(g.problemas.is_empty(), "o leitor de fontes não entendeu tudo: {:#?}", g.problemas);
    assert!(g.modulos.len() > 40 && !g.producao.is_empty(), "o leitor achou pouco: {:?}", g.modulos.keys());
    if std::env::var_os("RUSTINHO_DEPENDENCIAS_MOSTRAR").is_some() {
        mostrar(&g);
    }
    let setas: BTreeSet<_> = g.producao.keys().cloned().collect();
    let em_ciclo = setas_em_ciclo(&setas);
    let registradas = setas_registradas();
    println!(
        "{} módulos, {} setas de produção, {} em ciclo ({} registradas)",
        g.modulos.len(),
        setas.len(),
        em_ciclo.len(),
        registradas.len()
    );
    let mut erros = Vec::new();
    if !registradas.is_empty() {
        erros.push(format!(
            "SETAS_EM_CICLO ficou vazia na T100 e não volta a crescer: desfaça o ciclo em vez de registrar {registradas:?}"
        ));
    }
    for (a, b) in em_ciclo.difference(&registradas) {
        let volta = caminho(&setas, b, a);
        erros.push(format!(
            "dependência circular NOVA: {a} → {b} ({} referência(s), a primeira em {}); fecha o ciclo {a} → {}",
            g.producao[&(a.clone(), b.clone())],
            g.exemplo[&(a.clone(), b.clone())],
            volta.join(" → ")
        ));
    }
    for (a, b) in registradas.difference(&em_ciclo) {
        erros.push(format!(
            "{a} → {b} não está mais em ciclo: tire-a de SETAS_EM_CICLO (assim o ciclo não pode voltar)"
        ));
    }
    assert!(erros.is_empty(), "{}", erros.join("\n"));
}

/// A base (`rustinho-base`, etapa 1) fica embaixo de tudo: sem ciclo entre os
/// seus módulos, sem depender de nenhuma crate do Rustinho e sem SQL (do
/// SQLite só aparece o tipo `rusqlite::Error`, em `erro.rs`, que o núcleo
/// examina em `Erro::Banco`). E a versão que ela dá é a do núcleo.
#[test]
fn base_fica_embaixo_sem_sql_e_sem_ciclos() {
    let pasta = raiz().join("base");
    let g = ler_crate(&pasta.join("src"));
    assert!(g.problemas.is_empty(), "o leitor de fontes não entendeu a base: {:#?}", g.problemas);
    let setas: BTreeSet<_> = g.producao.keys().cloned().collect();
    let em_ciclo = setas_em_ciclo(&setas);
    assert!(em_ciclo.is_empty(), "ciclo dentro da base: {em_ciclo:?}");
    println!("base: {} módulos, {} setas de produção: {setas:?}", g.modulos.len(), setas.len());

    let manifesto = std::fs::read_to_string(pasta.join("Cargo.toml")).unwrap();
    let mut secao = String::new();
    for linha in manifesto.lines().map(str::trim) {
        if linha.starts_with('[') {
            secao = linha.to_string();
        } else if secao.contains("dependencies") {
            assert!(!linha.starts_with("rustinho"), "a base não pode depender do Rustinho ({secao}: {linha})");
        }
    }

    let mut pendentes = vec![pasta.join("src")];
    while let Some(p) = pendentes.pop() {
        for item in std::fs::read_dir(&p).unwrap() {
            let c = item.unwrap().path();
            if c.is_dir() {
                pendentes.push(c);
                continue;
            }
            if c.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let t = tokens(&std::fs::read_to_string(&c).unwrap(), &c.display().to_string());
            for (i, k) in t.iter().enumerate() {
                if k.tipo == Tipo::Nome && k.texto == "rusqlite" {
                    let so_o_tipo = simbolo(&t, i + 1, "::") && nome(&t, i + 2, "Error") && !simbolo(&t, i + 3, "::");
                    assert!(
                        c.ends_with("erro.rs") && so_o_tipo,
                        "{}:{}: a base só pode citar o tipo rusqlite::Error, em erro.rs",
                        c.display(),
                        k.linha
                    );
                }
            }
        }
    }

    assert_eq!(rustinho_nucleo::VERSAO, env!("CARGO_PKG_VERSION"), "a versão da base é a do núcleo");
}

/// Quem grava em cada tabela no código de produção (etapa 4 da
/// modularização: "um dono por tabela"). Desde a dev.3.3, passo 3.2 (ARQ-10),
/// a lista sai do `dados::esquema` do núcleo (os `escritores` de cada tabela),
/// a mesma fonte da `sync::TABELAS`: tabela e os módulos que gravam nela
/// (INSERT, REPLACE, UPDATE ou DELETE num texto de SQL; ler não conta). Um
/// módulo que passe a gravar numa tabela em que não gravava faz o teste falhar
/// — a gravação nova vai pela função do dono, como `pagar::criar_da_compra` —,
/// e um escritor que deixou de gravar tem de sair do esquema (para não voltar).
/// `*` = nome de tabela montado na hora (`esquema::GRAVAM_QUALQUER_TABELA`).
/// As tabelas com mais de um escritor são as que ainda precisam de um dono só
/// (ARQ-01).
///
/// Para ver o que o código grava hoje: `RUSTINHO_DEPENDENCIAS_MOSTRAR=1 cargo
/// test -p rustinho-nucleo --test dependencias -- --nocapture nenhum_escritor_novo`.
///
/// Dev.3.3, passo 1.4 (AUD33-K02): as duas tabelas da migração 0024
/// (`produto_gtin`, `xml_pendencia_identificacao`) são gravadas em minúsculas.
/// Se o leitor voltar a não ver minúsculas, elas "deixam de ter escritor" e o
/// teste falha.
fn escritores() -> Vec<(&'static str, &'static [&'static str])> {
    use rustinho_nucleo::dados::esquema;
    let mut v = vec![("*", esquema::GRAVAM_QUALQUER_TABELA)];
    v.extend(esquema::TABELAS.iter().chain(esquema::TEMPORARIAS).map(|t| (t.nome, t.escritores)));
    v
}

/// Dev.3.3, passo 3.5 (contrato C5; a regra está no cabeçalho de
/// `servico/despacho.rs`): o comando abre a transação e o domínio recebe
/// `&Transaction`. Abrem pela regra o serviço, o banco e a estrutura
/// (migrações). Os atendentes dos comandos (o submódulo `comandos` de cada
/// domínio) não contam.
const ABREM_PELA_REGRA: &[&str] = &["api", "banco", "estrutura"];

/// Os módulos que ainda abrem a própria transação, como estavam antes da
/// regra. Cada um passa a receber a do comando quando for mexido na fase dele
/// (6 a 8). Módulo novo abrindo a própria transação faz o teste falhar; um que
/// deixou de abrir tem de sair daqui (para não voltar). A de `atribuicao` não é
/// nova: é uma das de `faixas`, que mudou de lugar no passo 10 da T100.
const TRANSACAO_PROPRIA: &[&str] = &["atribuicao", "backup", "faixas", "juncao", "sync"];

#[test]
fn so_os_modulos_de_hoje_abrem_a_propria_transacao() {
    let g = ler_crate(&raiz().join("nucleo/src"));
    assert!(g.problemas.is_empty(), "o leitor de fontes não entendeu tudo: {:#?}", g.problemas);
    if std::env::var_os("RUSTINHO_DEPENDENCIAS_MOSTRAR").is_some() {
        println!("== abrem a própria transação ({}):", g.transacoes.len());
        for (m, lugar) in &g.transacoes {
            println!("TX {m} {lugar}");
        }
    }
    let mut erros = Vec::new();
    for (m, lugar) in &g.transacoes {
        if !ABREM_PELA_REGRA.contains(&m.as_str()) && !TRANSACAO_PROPRIA.contains(&m.as_str()) {
            erros.push(format!(
                "NOVO: {m} abre a própria transação (primeiro em {lugar}); pela regra C5 o comando abre e o domínio recebe &Transaction"
            ));
        }
    }
    for m in TRANSACAO_PROPRIA.iter().chain(ABREM_PELA_REGRA) {
        if !g.transacoes.contains_key(*m) {
            erros.push(format!("{m} não abre mais a própria transação: tire-o da lista (assim não volta)"));
        }
    }
    assert!(erros.is_empty(), "{}", erros.join("\n"));
}

#[test]
fn nenhum_escritor_novo_por_tabela() {
    let g = ler_crate(&raiz().join("nucleo/src"));
    assert!(g.problemas.is_empty(), "o leitor de fontes não entendeu tudo: {:#?}", g.problemas);
    let atuais: BTreeSet<(String, String)> = g.escritores.keys().cloned().collect();
    let mut por_tabela: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (t, m) in &atuais {
        por_tabela.entry(t).or_default().push(m);
    }
    if std::env::var_os("RUSTINHO_DEPENDENCIAS_MOSTRAR").is_some() {
        println!("== ESCRITORES como está hoje ({} tabelas, {} pares):", por_tabela.len(), atuais.len());
        for (t, ms) in &por_tabela {
            let v: Vec<String> = ms.iter().map(|m| format!("\"{m}\"")).collect();
            println!("    (\"{t}\", &[{}]),", v.join(", "));
        }
        println!("== gravações em minúsculas (AUD33-K02):");
        for (lugar, t, m, _) in g.gravacoes.iter().filter(|x| x.3) {
            println!("K02 {lugar}: {m} grava {t}");
        }
        println!("== tabelas com mais de um escritor:");
        for (t, ms) in por_tabela.iter().filter(|(_, ms)| ms.len() > 1) {
            println!("E {t}: {}", ms.join(", "));
        }
    }
    let lista = escritores();
    let mut registrados = BTreeSet::new();
    for (t, ms) in &lista {
        for m in *ms {
            assert!(registrados.insert((t.to_string(), m.to_string())), "repetido na lista: {t} ← {m}");
        }
    }
    let mut erros = Vec::new();
    for (t, m) in atuais.difference(&registrados) {
        let outros: Vec<&str> = lista.iter().filter(|(x, _)| x == t).flat_map(|(_, ms)| ms.iter().copied()).collect();
        erros.push(format!(
            "escritor NOVO: {m} grava a tabela {t} (primeiro em {}); quem já gravava: {outros:?}",
            g.escritores[&(t.clone(), m.clone())]
        ));
    }
    for (t, m) in registrados.difference(&atuais) {
        erros.push(format!("{m} não grava mais a tabela {t}: tire-o do dados::esquema (assim não volta)"));
    }
    assert!(erros.is_empty(), "{}", erros.join("\n"));
    assert!(atuais.len() > 40, "o leitor achou poucas gravações: {}", atuais.len());
}

/// Inventário da fase 8 (preparação, prep 8/9): com
/// `RUSTINHO_DEPENDENCIAS_LUGARES=1 … -- --nocapture lugares_da_fase_8`
/// imprime cada referência das setas em ciclo (LC), cada gravação das tabelas
/// com mais de um escritor (LW) e cada leitura de tabela do esquema feita fora
/// dos escritores dela (LR). Sem a variável não faz nada.
#[test]
fn lugares_da_fase_8() {
    if std::env::var_os("RUSTINHO_DEPENDENCIAS_LUGARES").is_none() {
        return;
    }
    let g = ler_crate(&raiz().join("nucleo/src"));
    assert!(g.problemas.is_empty(), "o leitor de fontes não entendeu tudo: {:#?}", g.problemas);
    let setas: BTreeSet<_> = g.producao.keys().cloned().collect();
    let em_ciclo = setas_em_ciclo(&setas);
    println!("== LC: referências das setas em ciclo (de, para, lugar, alvo)");
    for (de, para, lugar, alvo) in &g.lugares {
        if em_ciclo.contains(&(de.clone(), para.clone())) {
            println!("LC\t{de}\t{para}\t{lugar}\t{alvo}");
        }
    }
    let mut por_tabela: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (t, m) in g.escritores.keys() {
        por_tabela.entry(t).or_default().insert(m);
    }
    println!("== LW: gravações das tabelas com mais de um escritor (tabela, módulo, lugar)");
    for (lugar, t, m, _) in &g.gravacoes {
        if por_tabela.get(t.as_str()).is_some_and(|ms| ms.len() > 1) {
            println!("LW\t{t}\t{m}\t{lugar}");
        }
    }
    let tabelas: BTreeMap<&str, &[&str]> = escritores().into_iter().collect();
    println!("== LR: leituras fora dos escritores da tabela (tabela, módulo, escritores, lugar)");
    for (lugar, t, m) in &g.leituras {
        if let Some(ms) = tabelas.get(t.as_str()) {
            if *t != "*" && !ms.contains(&m.as_str()) {
                println!("LR\t{t}\t{m}\t{}\t{lugar}", ms.join(","));
            }
        }
    }
}

// ------------------------------------------------- conferência do leitor

fn refs(fonte: &str) -> Vec<(String, bool)> {
    analisar(fonte, "trecho", &["m".to_string()], false).refs.into_iter().map(|r| (r.alvo, r.teste)).collect()
}

#[test]
fn leitor_ignora_comentarios_textos_e_caracteres() {
    let fonte = r##"
        // crate::a
        /* crate::b /* crate::c */ crate::d */
        /// [`crate::e`]
        const T: &str = "crate::f \" crate::g";
        const U: &str = r#"crate::h "  crate::i"#;
        const C: char = '"';
        const D: char = '\'';
        fn f<'a>(x: &'a str) -> &'a str { x }
        use crate::certo::X;
    "##;
    assert_eq!(refs(fonte), vec![("certo".to_string(), false)]);
}

#[test]
fn leitor_separa_producao_de_teste() {
    let fonte = r#"
        #[cfg(test)]
        mod testes { use crate::a; fn f() { crate::b::g(); } }
        #[cfg(not(test))]
        use crate::c;
        #[cfg(any(windows, test))]
        use crate::d;
        #[cfg(any(test, feature = "ancoras-de-teste"))]
        pub fn de_teste() { crate::e::x() }
        fn h() {
            #[cfg(test)]
            if crate::f::y() { crate::g::z() } else { crate::h::w() }
            crate::i::v();
            match k {
                #[cfg(test)]
                "teste" => crate::j::u(),
                _ => crate::k::t(),
            }
        }
    "#;
    let r = refs(fonte);
    let teste: Vec<_> = r.iter().filter(|x| x.1).map(|x| x.0.as_str()).collect();
    let producao: Vec<_> = r.iter().filter(|x| !x.1).map(|x| x.0.as_str()).collect();
    assert_eq!(teste, ["a", "b", "e", "f", "g", "h", "j"]);
    assert_eq!(producao, ["c", "d", "i", "k"]);
}

/// O `#[cfg(test)]` num elemento de lista esconde só o elemento, até a
/// vírgula; o `#![cfg(test)]`, só o bloco em que está.
#[test]
fn leitor_separa_teste_dentro_de_listas() {
    let fonte = r#"
        pub struct M { #[cfg(test)] pub a: crate::a::A, pub b: crate::b::B }
        pub enum E { #[cfg(test)] A(crate::c::C), B(crate::d::D) }
        pub fn f(#[cfg(test)] _x: HashMap<u8, crate::e::E>, _y: crate::f::F) {}
        fn g() { #![cfg(test)] crate::g::G; }
        fn h(x: u8) -> S {
            let v = [#[cfg(test)] crate::h::h(), crate::i::i()];
            match x { #[cfg(test)] 1 => crate::j::j(), _ => crate::k::k() }
            S { #[cfg(test)] a: x < crate::l::L, b: crate::m::M }
        }
        fn p<#[cfg(test)] T: Into<crate::n::N>>(_: crate::o::O) {}
    "#;
    let r = refs(fonte);
    let teste: Vec<_> = r.iter().filter(|x| x.1).map(|x| x.0.as_str()).collect();
    let producao: Vec<_> = r.iter().filter(|x| !x.1).map(|x| x.0.as_str()).collect();
    assert_eq!(teste, ["a", "c", "e", "g", "h", "j", "l", "n"]);
    assert_eq!(producao, ["b", "d", "f", "i", "k", "m", "o"]);
}

/// O caminho num texto de atributo vale na linha do atributo; as frases ficam
/// de fora.
#[test]
fn leitor_le_o_caminho_no_texto_do_atributo() {
    let fonte = "\n\n#[serde(default = \"crate::a::f\")]\n#[deprecated(note = \"crate::b::g\")]\nstruct S;";
    let a = analisar(fonte, "trecho", &["m".to_string()], false);
    let v: Vec<_> = a.refs.iter().map(|r| (r.alvo.as_str(), r.linha)).collect();
    assert_eq!(v, [("a", 3)]);
    // No `compras`, um nome só pode ser um módulo de dentro; o que o serde grava, não.
    let fonte = "#[serde(rename = \"a\", with = \"b\")] #[outra(rename = \"c\")] struct S;";
    let a = analisar(fonte, "trecho", &["compras".to_string()], false);
    let v: Vec<_> = a.refs.iter().map(|r| r.alvo.as_str()).collect();
    assert_eq!(v, ["compras::b", "compras::c"]);
}

#[test]
fn leitor_entende_grupos_super_e_modulos_em_bloco() {
    let fonte = r#"
        use crate::{a::X, b::{Y, Z}, self as raiz};
        use super::c::W;
        pub(crate) fn f() {}
        pub(super) fn g() {}
        mod dentro { use super::*; use super::super::d; }
        macro_rules! m { () => { $crate::e::f() } }
    "#;
    let r: Vec<_> = refs(fonte).into_iter().map(|x| x.0).collect();
    assert_eq!(r, ["a", "b", "c", "d"]);
}

#[test]
fn leitor_entende_modulo_dentro_de_pasta_de_dominio() {
    let fonte = r#"
        use crate::dados::esquema::TABELAS;
        use crate::{troca::sync, catalogo::{busca, produtos::X}, banco};
        fn f() -> usize { crate::dados::esquema::QUE_VIAJAM.len() }
    "#;
    let r: Vec<_> = refs(fonte).into_iter().map(|x| x.0).collect();
    assert_eq!(r, ["esquema", "sync", "busca", "produtos", "banco", "esquema"]);
}

#[test]
fn leitor_guarda_o_submodulo_de_um_modulo_pasta() {
    let fonte = r#"
        use crate::compras::pendencias::{registrar, resolver};
        fn f() { crate::compras::lancar(); crate::compras::Cabecalho::novo(); }
    "#;
    let r: Vec<_> = refs(fonte).into_iter().map(|x| x.0).collect();
    assert_eq!(r, ["compras::pendencias", "compras", "compras::Cabecalho"]);
}

/// Uma crate de mentira, com as pastas do núcleo e sem nenhum ciclo, mais o
/// `texto` no fim do `arquivo`: o que a trava diz dela (os problemas de leitura
/// e as setas em ciclo). Já existem `produtos` e `pessoas → faixas`, `lote →
/// pendencias`, `lote → compras` e `protocolo4 → loja`.
fn trava(arquivo: &str, texto: &str) -> (Vec<String>, BTreeSet<(String, String)>) {
    trava_com(&[(arquivo, texto)], &[])
}

/// O mesmo com vários textos e com arquivos `novos`.
fn trava_com(textos: &[(&str, &str)], novos: &[(&str, &str)]) -> (Vec<String>, BTreeSet<(String, String)>) {
    static VEZ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let vez = VEZ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let src = std::env::temp_dir().join(format!("rustinho-dependencias-{}-{vez}", std::process::id()));
    let mut arquivos = BTreeMap::from([
        (
            "lib.rs",
            "pub mod cadastros; pub mod catalogo; pub mod compras; pub mod troca;
             pub use cadastros::pessoas; pub use catalogo::{faixas, produtos}; pub use troca::loja;
             pub use produtos::Peca;"
                .to_string(),
        ),
        ("cadastros/mod.rs", "pub mod pessoas;".into()),
        ("cadastros/pessoas.rs", "use crate::faixas::Faixa; pub fn g() {}".into()),
        ("catalogo/mod.rs", "pub mod faixas; pub mod produtos;".into()),
        ("catalogo/faixas.rs", "pub struct Faixa;".into()),
        (
            "catalogo/produtos.rs",
            "use crate::faixas::Faixa; pub use serde::Serialize; pub struct Peca; pub fn g() {}
             pub fn vazio(_: &()) -> bool { true }"
                .into(),
        ),
        ("compras/mod.rs", "pub mod lote; pub mod pendencias; pub struct Compra; pub fn lancar() {}".into()),
        (
            "compras/lote.rs",
            "use crate::compras::pendencias::Pendencia; use crate::compras::Compra; pub fn g() {}
             pub fn serialize<S: serde::Serializer>(_: &u8, s: S) -> Result<S::Ok, S::Error> { s.serialize_u8(0) }
             pub fn deserialize<'a, D: serde::Deserializer<'a>>(_: D) -> Result<u8, D::Error> { Ok(0) }"
                .into(),
        ),
        ("compras/pendencias.rs", "pub struct Pendencia;".into()),
        ("troca/mod.rs", "pub mod loja; pub mod protocolo4;".into()),
        ("troca/loja.rs", "pub struct Loja;".into()),
        ("troca/protocolo4/mod.rs", "pub mod loja; use crate::loja::Loja;".into()),
        ("troca/protocolo4/loja.rs", "pub struct Raiz;".into()),
    ]);
    for (arquivo, texto) in textos {
        let alvo = arquivos.get_mut(arquivo).unwrap_or_else(|| panic!("{arquivo} não está na crate de mentira"));
        alvo.push('\n');
        alvo.push_str(texto);
    }
    for (arquivo, texto) in novos {
        assert!(arquivos.insert(arquivo, texto.to_string()).is_none(), "{arquivo} já está na crate de mentira");
    }
    for (nome, fonte) in &arquivos {
        let f = src.join(nome);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, fonte).unwrap();
    }
    let g = ler_crate(&src);
    std::fs::remove_dir_all(&src).unwrap();
    let setas: BTreeSet<_> = g.producao.keys().cloned().collect();
    (g.problemas, setas_em_ciclo(&setas))
}

/// Um ciclo novo reprova seja qual for o jeito de escrever o caminho. Cada caso
/// é código que compila; o `super::` entre vizinhos da mesma pasta, os nomes
/// dentro do `compras` (também num `with = "lote"`), os caminhos dentro de um
/// atributo e o que vem depois de um campo, variante, parâmetro ou argumento sob
/// `#[cfg(test)]` (ou de um `#![cfg(test)]`) passavam despercebidos até o passo
/// 10 da T100.
#[test]
fn trava_ve_o_ciclo_em_todo_jeito_de_escrever_o_caminho() {
    let casos: &[(&str, &str, &str, &[&str])] = &[
        (
            "catalogo/faixas.rs",
            "faixas",
            "produtos",
            &[
                "fn f() { crate::produtos::g() }",
                "fn f() { crate::catalogo::produtos::g() }",
                "use crate::Peca;",
                "fn f() { super::produtos::g() }",
                "use super::produtos;",
                "use super::produtos as p;",
                "use super::{produtos::{g, Peca}};",
                "fn f() { self::super::produtos::g() }",
                "mod dentro { use super::super::produtos::g; }",
                "#[cfg(not(test))] use super::produtos::g;",
                "fn f() { super::super::produtos::g() }",
                "use super::super::catalogo::{produtos as p};",
                "fn f() { super::r#produtos::g() }",
                "#[derive(serde::Deserialize)] pub struct M { #[serde(default = \"crate::produtos::g\")] pub x: () }",
                "#[derive(serde::Serialize)] pub struct M { #[serde(skip_serializing_if = \"super::produtos::vazio\")] pub x: () }",
                "#[derive(serde::Deserialize)] pub struct M { #[cfg_attr(not(test), serde(default = \"crate::catalogo::produtos::g\"))] pub x: () }",
                "#[derive(super::produtos::Serialize)] pub struct M;",
                "#[derive(serde::Deserialize)] pub struct M { #[serde(default = r#\"super::produtos::g\"#)] pub x: () }",
                "fn f() { crate\u{200e}::\u{200f}produtos::g() }",
                // Depois de um elemento de lista sob `#[cfg(test)]`, de um
                // `#![cfg(test)]` e num atributo dentro de módulos em bloco.
                "pub struct M { #[cfg(test)] pub a: u8, pub b: Option<crate::produtos::Peca> }",
                "pub enum E { #[cfg(test)] A, B(Option<crate::produtos::Peca>) }",
                "pub fn f(#[cfg(test)] _a: u8, _b: Option<crate::produtos::Peca>) {}",
                "fn f() { #![cfg(test)] } fn h() { let _ = crate::produtos::g; }",
                "pub struct S; impl S { #![cfg(test)] fn a() {} } fn h() { crate::produtos::g() }",
                "pub trait T { #![cfg(test)] fn a(); } fn h() { crate::produtos::g() }",
                "fn h(x: u8) { match x { #![cfg(test)] _ => {} } crate::produtos::g() }",
                "fn h() { { #![cfg(test)] } crate::produtos::g() }",
                "pub struct M { #[cfg(test)] pub a: std::collections::HashMap<u8, u8>, pub b: crate::produtos::Peca }",
                "pub struct L { #[cfg(test)] pub a: bool, pub b: () } pub fn f(x: u8, y: u8) -> L { L { #[cfg(test)] a: x < y, b: crate::produtos::g() } }",
                "fn t(#[cfg(test)] _: u8, _: ()) {} pub fn f() { t(#[cfg(test)] 1, crate::produtos::g()) }",
                "pub fn f() -> usize { let v = [#[cfg(test)] (), crate::produtos::g()]; v.len() }",
                "pub fn f() { let _ = (#[cfg(test)] 1u8, crate::produtos::g()); }",
                "pub fn f() { let c = |_a: (), #[cfg(test)] _b: u8| crate::produtos::g(); c((), #[cfg(test)] 1) }",
                "pub fn f<#[cfg(test)] T>(_x: crate::produtos::Peca) {}",
                "#[repr(u8)] pub enum E { #[cfg(test)] A = 1 << 2, B(crate::produtos::Peca) }",
                "pub enum E { A { #[cfg(test)] x: u8, y: crate::produtos::Peca } }",
                "pub enum E { A(#[cfg(test)] u8, crate::produtos::Peca) }",
                "pub struct T(#[cfg(test)] pub u8, pub crate::produtos::Peca);",
                "pub type F = fn(#[cfg(test)] u8, crate::produtos::Peca);",
                "pub struct S { #[cfg(test)] pub a: u8, pub b: u8 } pub fn f(x: u8) -> u8 { match x { 1 if 2 == S { #[cfg(test)] a: 1, b: { crate::produtos::g(); 2 } }.b => 0, _ => 1 } }",
                "pub fn f(x: u8) -> u8 { match x { #[cfg(test)] 1 => 0, 2 => { crate::produtos::g(); 1 } _ => 2 } }",
                "mod a { pub mod b { #[derive(serde::Deserialize)] pub struct M { #[serde(default = \"super::super::super::produtos::g\")] pub x: () } } }",
            ],
        ),
        (
            "catalogo/faixas.rs",
            "faixas",
            "pessoas",
            &["fn f() { super::super::pessoas::g() }", "use super::super::{cadastros::pessoas::g};"],
        ),
        (
            "compras/pendencias.rs",
            "pendencias",
            "lote",
            &[
                "fn f() { crate::compras::lote::g() }",
                "use crate::compras::lote;",
                "use crate::compras::{lote::g, Compra};",
                "use crate::{compras::{lote as l}, produtos};",
                "use crate::compras; fn f() { compras::lote::g() }",
                "fn f() { super::lote::g() }",
                "use super::{lote, Compra};",
                "#[derive(serde::Deserialize)] pub struct M { #[serde(default = \"super::lote::g\")] pub x: () }",
                "#[derive(serde::Serialize)] pub struct M { #[serde(with = \"super::lote\")] pub x: u8 }",
                "use crate::compras::{{lote::g}};",
                "use crate::compras; use {compras::lote};",
            ],
        ),
        (
            "compras/mod.rs",
            "compras",
            "lote",
            &[
                "fn f() { lote::g() }",
                "fn f() { self::lote::g() }",
                "pub use lote::g;",
                "use lote as l;",
                "use {lote as l};",
                "mod comandos { use super::*; fn f() { lote::g() } }",
                "mod comandos { fn f() { super::lote::g() } }",
                "#[derive(serde::Deserialize)] pub struct M { #[serde(default = \"lote::g\")] pub x: () }",
                // O módulo de dentro num nome só: o jeito mais comum do `with`.
                "#[derive(serde::Serialize, serde::Deserialize)] pub struct M { #[serde(with = \"lote\")] pub x: u8 }",
                "#[derive(serde::Serialize)] pub struct M { #[serde(with = r\"lote\")] pub x: u8 }",
                "#[derive(serde::Serialize)] pub struct M { #[serde(rename = \"y\", with = \" r#lote \")] pub x: u8 }",
                "#[derive(serde::Serialize)] pub struct M { #[cfg_attr(not(test), serde(with = \"lote\"))] pub x: u8 }",
                "mod comandos { use super::*; #[derive(serde::Serialize)] pub struct M { #[serde(with = \"lote\")] pub x: u8 } }",
                "use {{lote::g}};",
                "use crate::compras; use compras::lote::g;",
                "use crate::compras; use {compras::lote::g};",
                "pub fn f<'a>(x: &'a u8) -> impl Sized + use<'a> { lote::g(); x }",
            ],
        ),
        (
            "troca/loja.rs",
            "loja",
            "protocolo4",
            &["use crate::troca::protocolo4::loja::Raiz;", "use super::protocolo4;"],
        ),
    ];
    let mut passaram = Vec::new();
    for (arquivo, de, para, textos) in casos {
        for texto in *textos {
            let (problemas, em_ciclo) = trava(arquivo, texto);
            if !problemas.is_empty() || !em_ciclo.contains(&(de.to_string(), para.to_string())) {
                passaram.push(format!("{arquivo}: {texto} → {problemas:?} {em_ciclo:?}"));
            }
        }
    }
    assert!(passaram.is_empty(), "a trava não viu {} jeito(s):\n{}", passaram.len(), passaram.join("\n"));
}

/// O que esconderia o caminho do leitor não passa calado em produção.
#[test]
fn trava_nao_aceita_apelido_nem_tudo_de_uma_pasta() {
    let casos: &[(&str, &[&str])] = &[
        (
            "catalogo/faixas.rs",
            &[
                "use super::*; fn f() { produtos::g() }",
                "use crate::*;",
                "use crate::catalogo::*;",
                "use super as c; fn f() { c::produtos::g() }",
                "use super::{self as c};",
                "use super::super as r;",
                "use crate as r; fn f() { r::produtos::g() }",
                "use crate::{self as r};",
                "use crate::catalogo;",
                "use crate::catalogo as c;",
                "use crate::catalogo::{self};",
                "use crate::catalogo::{self as c, faixas};",
                "extern crate self as nucleo;",
                "macro_rules! m { () => { $crate::produtos::g() } }",
                "use crate::compras::*;",
                "use crate::compras as c;",
                "use crate::compras; use compras as c;",
                "use crate::compras::{self as c};",
                "#[no_mangle] pub extern \"C\" fn rustinho_g() {}",
                "#[unsafe(export_name = \"rustinho_h\")] pub extern \"C\" fn h() {}",
                "extern \"C\" { #[link_name = \"rustinho_g\"] fn g2(); }",
                "include!(concat!(\"../compras/\", \"pendencias.rs\"));",
                "include!(\"../compras/pendencias.rs\");",
                "#[cfg_attr(not(test), path = \"dentro\")] mod outra {}",
                "#[macro_export] macro_rules! m { () => {} }",
                "#[cfg_attr(not(test), macro_export)] macro_rules! m { () => {} }",
                "macro_rules! m { ($p:literal) => { #[derive(serde::Deserialize)] pub struct M { #[serde(default = $p)] pub x: () } } } m!(\"crate::produtos::g\");",
                "macro_rules! m { ($a:meta) => { #[derive(serde::Deserialize)] pub struct M { #[$a] pub x: () } } } m!(serde(default = \"crate::produtos::g\"));",
                "#[derive(serde::Deserialize)] pub struct M { #[serde(default = \"// x\\ncrate::produtos::g\")] pub x: () }",
                "#[derive(serde::Serialize)] pub struct M { #[serde(rename = \"a::b (\")] pub x: () }",
                // O `::` escrito com `\\`: o leitor não o vê, o serde sim.
                "#[derive(serde::Deserialize)] pub struct M { #[serde(default = \"crate\\x3a\\x3aprodutos\\x3a\\x3ag\")] pub x: () }",
                "#[derive(serde::Deserialize)] pub struct M { #[serde(default = \"super\\u{3a}\\u{3a}produtos\\u{3a}\\u{3a}g\")] pub x: () }",
                "#[derive(serde::Deserialize)] pub struct M { #[serde(default = \"crate:\\x3aprodutos:\\x3ag\")] pub x: () }",
                // Macro própria: vale onde é chamada, não onde está escrita.
                "macro_rules! m { () => { super::faixas::Faixa } } pub fn f() -> Faixa { m!() }",
                "macro_rules! m { () => {} } pub(crate) use m;",
                "#[cfg_attr(test, macro_export)] macro_rules! t { () => {} }",
                "#[macro_use] mod a { macro_rules! m { () => { super::produtos::g() } } } pub fn f() { m!() }",
                "macro_rules! m { ($a:ident, $b:ident) => { $a::$b::g() } } pub fn f() { m!(crate, produtos) }",
                "macro_rules! m { (#[cfg(test)] $i:item) => { $i } } m! { #[cfg(test)] pub fn f() { crate::produtos::g() } }",
                "use crate::compras; use {compras as c}; pub fn f() { c::lote::g() }",
                "mod dentro { use super::{super::produtos::g}; }",
                "mod dentro { use super::{super as c}; use c::produtos::g; }",
                "mod dentro { use super::{Faixa, {super as c}}; use c::produtos::g; }",
                "use std::include as inc; inc!(\"../compras/pendencias.rs\");",
                "#[path = \"dentro\"] mod outra {}",
            ],
        ),
        ("compras/pendencias.rs", &["use super::*; fn f() { lote::g() }", "use super as c;"]),
        ("compras/lote.rs", &["macro_rules! m { () => { super::pendencias::Pendencia } }"]),
        (
            "compras/mod.rs",
            &[
                "macro_rules! m { () => {} }",
                "#[path = \"pendencias.rs\"] mod outra;",
                "#[macro_use] mod dentro {}",
                "#[derive(serde::Serialize)] pub struct M { #[serde(with = \"\\x6cote\")] pub x: u8 }",
                "use crate::compras as c; fn f() { c::lote::g() }",
                "use crate::compras::{self as c}; fn f() { c::lote::g() }",
                "use self::{self as c}; fn f() { c::lote::g() }",
                "use {self as c}; fn f() { c::lote::g() }",
                "mod comandos { use super as c; fn f() { c::lote::g() } }",
            ],
        ),
        (
            "catalogo/mod.rs",
            &[
                "macro_rules! m { () => {} }",
                "#[macro_use] mod dentro {}",
                "pub(crate) use produtos as loja;",
                "pub use self::produtos::g;",
            ],
        ),
        (
            "lib.rs",
            &[
                "pub use catalogo::produtos::g;",
                "pub use compras::lote::g;",
                "pub use catalogo as c;",
                "macro_rules! m { () => { crate::produtos::g() } }",
                "#[macro_use] mod dentro {}",
                "#[cfg_attr(not(test), macro_use)] mod dentro {}",
                "pub use catalogo::produtos as protocolo4;",
                "use catalogo::produtos as lote;",
                "pub use {catalogo::produtos::g};",
                "pub use produtos::*;",
                "mod ponte { pub use crate::produtos::g; } pub use ponte::g;",
                "#[cfg(windows)] pub use loja::Loja as L; #[cfg(not(windows))] pub use produtos::Peca as L;",
            ],
        ),
        ("troca/mod.rs", &["#[path = \"loja.rs\"] pub mod produtos;"]),
    ];
    let mut passaram = Vec::new();
    for (arquivo, textos) in casos {
        for texto in *textos {
            if trava(arquivo, texto).0.is_empty() {
                passaram.push(format!("{arquivo}: {texto}"));
            }
        }
    }
    // O leitor lê o `ponte.rs` e o programa daqui usa o `ponte.inc`.
    let condicional =
        "#[cfg_attr(not(windows), path = \"ponte.inc\")] #[cfg_attr(windows, path = \"ponte.rs\")] mod ponte;";
    if trava_com(&[("lib.rs", condicional)], &[("ponte.rs", ""), ("ponte.inc", "")]).0.is_empty() {
        passaram.push(format!("lib.rs: {condicional}"));
    }
    assert!(passaram.is_empty(), "passou calado em {} caso(s):\n{}", passaram.len(), passaram.join("\n"));
}

/// O que não fecha ciclo continua passando: a crate de mentira como está, os
/// vizinhos no sentido certo, o próprio módulo, o código de teste (também o
/// `cfg_attr(test, …)` e o elemento de lista sob `#[cfg(test)]` com vírgulas
/// dentro de `<…>`) e as frases dos atributos.
#[test]
fn trava_deixa_passar_o_que_nao_fecha_ciclo() {
    let casos: &[(&str, &str)] = &[
        ("catalogo/faixas.rs", ""),
        ("catalogo/faixas.rs", "pub(super) fn a() {} pub(crate) fn b() {} mod dentro { use super::*; use super::Faixa; }"),
        ("catalogo/faixas.rs", "#[cfg(test)] mod testes { use super::*; use super::super::produtos::g; use crate as r; }"),
        ("catalogo/faixas.rs", "enum E { A } impl E { fn f(self) -> u8 { self as u8 } } mod a { pub struct X; } use self::a::X; use crate::compras;"),
        ("catalogo/produtos.rs", "use super::faixas::{self}; use super::super::faixas as f;"),
        ("compras/lote.rs", "use super::{lancar, pendencias, Compra as C}; fn f(lote: i64) -> u8 { lote as u8 }"),
        ("compras/mod.rs", "use crate::{compras, produtos}; mod comandos { use super::*; fn f() { compras::lancar(); Vec::<u8>::new(); } }"),
        ("troca/protocolo4/mod.rs", "mod guardado { use super::loja::Raiz; use super::super::loja::Loja; }"),
        (
            "catalogo/faixas.rs",
            "#[derive(serde::Serialize)] pub struct S { #[serde(skip_serializing_if = \"Option::is_none\")] pub x: Option<u8> }
             #[doc = \"crate::produtos::g\"] #[allow(clippy::needless_return)] #[cfg_attr(not(test), allow(dead_code))] fn d() {}
             #[cfg(test)] macro_rules! m { () => { super::faixas::Faixa } } #[macro_use] mod dentro {}",
        ),
        ("catalogo/faixas.rs", "#[derive(serde::Deserialize)] pub struct T { #[cfg_attr(test, serde(default = \"crate::produtos::g\"))] pub x: () }"),
        ("lib.rs", "#[cfg(test)] macro_rules! m { () => { crate::produtos::g() } }"),
        ("lib.rs", "#[cfg_attr(test, macro_use)] mod dentro {} #[cfg(test)] #[macro_use] mod outro {}"),
        ("catalogo/faixas.rs", "#[cfg(test)] #[macro_export] macro_rules! t { () => {} }"),
        ("compras/lote.rs", "#[derive(serde::Deserialize)] pub struct M { #[serde(default = \"super::lancar\")] pub x: () }"),
        ("compras/mod.rs", "#[derive(serde::Deserialize)] pub struct N { #[serde(default = \"self::lancar\")] pub x: () }"),
        ("catalogo/faixas.rs", "#[cfg_attr(test, path = \"dentro\")] mod outra {}"),
        // Os nomes que o serde grava, as frases com `\\` e a conta `as` não são caminho.
        ("compras/mod.rs", "#[derive(serde::Serialize)] #[serde(tag = \"lote\")] pub enum M { #[serde(rename = \"lote\")] A { x: u8 } } #[derive(serde::Serialize)] pub struct N { #[serde(rename(serialize = \"lote\"))] pub x: u8 }"),
        ("compras/mod.rs", "#[derive(serde::Deserialize)] #[serde(expecting = \"diga \\\"sim\\\"\")] pub struct M { #[serde(alias = \"lote\", default = \"lancar\")] pub x: () }"),
        ("compras/mod.rs", "#[cfg(test)] #[derive(serde::Serialize)] pub struct M { #[serde(with = \"lote\")] pub x: u8 }"),
        ("compras/mod.rs", "#[deprecated(note = \"o \\\"lote\\\"\")] pub fn d(compras: i64) -> u8 { compras as u8 }"),
        ("catalogo/faixas.rs", "pub fn d(compras: i64) -> u8 { compras as u8 }"),
        ("lib.rs", "use loja::Loja; pub use produtos::{vazio, Peca as P}; pub use crate::pessoas::g;"),
        ("catalogo/faixas.rs", "#[deprecated(note = \"use crate::produtos::g\")] pub fn d() {} #[must_use = \"veja crate::produtos::g\"] pub fn e() -> u8 { 0 }"),
        ("catalogo/faixas.rs", "#[allow(dead_code, reason = \"veja crate::produtos::g\")] fn d() {}"),
        ("catalogo/faixas.rs", "#[cfg_attr(not(test), doc = \"veja crate::produtos::g\")] #[cfg_attr(not(test), doc(alias = \"crate::produtos::g\"))] pub fn d() {}"),
        ("catalogo/faixas.rs", "pub struct M { #[cfg(test)] pub x: std::collections::HashMap<u8, crate::produtos::Peca>, pub y: u8 }"),
        ("catalogo/faixas.rs", "pub fn f(#[cfg(test)] _x: std::collections::HashMap<u8, crate::produtos::Peca>, _y: u8) {}"),
        ("catalogo/faixas.rs", "pub fn f() -> usize { [#[cfg(test)] std::collections::HashMap::<u8, crate::produtos::Peca>::new().len(), 0].len() }"),
        ("catalogo/faixas.rs", "#[derive(serde::Serialize)] pub struct M { #[cfg(test)] #[serde(skip_serializing_if = \"crate::produtos::vazio\")] pub x: (), pub y: u8 }"),
    ];
    for (arquivo, texto) in casos {
        let (problemas, em_ciclo) = trava(arquivo, texto);
        assert!(problemas.is_empty() && em_ciclo.is_empty(), "{arquivo}: {texto} → {problemas:?} {em_ciclo:?}");
    }
}

/// O módulo declarado duas vezes, para teste e para produção (com visibilidade
/// ou arquivo diferente), é de produção: o arquivo lido antes como teste é lido
/// de novo.
#[test]
fn trava_ve_o_modulo_declarado_para_teste_e_para_producao() {
    let ponte = ("ponte.rs", "pub fn p() -> crate::faixas::Faixa { crate::faixas::Faixa }");
    let uso = ("catalogo/faixas.rs", "pub fn f() { crate::ponte::p(); }");
    for (raiz, novos) in [
        ("#[cfg(test)] pub mod ponte; #[cfg(not(test))] mod ponte;", vec![ponte]),
        ("#[cfg(not(test))] mod ponte; #[cfg(test)] pub mod ponte;", vec![ponte]),
        (
            "#[cfg(not(test))] mod ponte; #[cfg(test)] #[path = \"ponte_falsa.rs\"] mod ponte;",
            vec![ponte, ("ponte_falsa.rs", "pub fn p() {}")],
        ),
    ] {
        let (problemas, em_ciclo) = trava_com(&[("lib.rs", raiz), uso], &novos);
        assert!(problemas.is_empty(), "{raiz} → {problemas:?}");
        assert!(em_ciclo.contains(&("ponte".to_string(), "faixas".to_string())), "{raiz} → {em_ciclo:?}");
    }
    let (problemas, em_ciclo) = trava_com(&[("lib.rs", "#[cfg(test)] mod ponte;")], &[ponte]);
    assert!(problemas.is_empty() && em_ciclo.is_empty(), "só de teste → {problemas:?} {em_ciclo:?}");
}

/// O ciclo que passa por um módulo de dentro de outro: num arquivo próprio ou em
/// bloco, ele é parte do de fora para quem o usa e para o que ele usa, mesmo
/// reexportado no `lib.rs` ou com o nome de um módulo que já existe.
#[test]
fn trava_ve_o_ciclo_que_passa_por_um_modulo_de_dentro() {
    let usa = "pub fn p() { crate::produtos::g() }";
    let bloco = format!("pub mod ponte {{ {usa} }}");
    let homonimo = format!("pub mod pessoas {{ {usa} }}");
    let faixas = "catalogo/faixas.rs";
    for (textos, novos) in [
        (
            vec![
                ("troca/loja.rs", "pub mod ponte;"),
                ("lib.rs", "pub use loja::ponte;"),
                (faixas, "use crate::loja::ponte;"),
            ],
            vec![("troca/loja/ponte.rs", usa)],
        ),
        (vec![("troca/loja.rs", &bloco), ("lib.rs", "pub use loja::ponte;"), (faixas, "use crate::ponte;")], vec![]),
        (vec![("compras/mod.rs", &homonimo), (faixas, "use crate::compras::pessoas::p;")], vec![]),
    ] {
        let (problemas, em_ciclo) = trava_com(&textos, &novos);
        assert!(problemas.is_empty(), "{textos:?} → {problemas:?}");
        assert!(em_ciclo.iter().any(|x| x.0 == "faixas"), "{textos:?} → {em_ciclo:?}");
    }
}

#[test]
fn mor04_atalhos_exclusivos_de_teste_ficam_fora_do_programa() {
    let src = raiz().join("nucleo/src");
    let mut encontrados = Vec::new();
    for (arquivo,atalhos) in [
        ("servico/avisos.rs","minimizar"),
        ("compras/reposicao.rs","lista_compra_html"),
        ("compras/mod.rs","itens_sem_decisao_efetivos importar_xml"),
        ("compras/importar.rs","resolver_pendencia contar_pendencias previa importar previa_com"),
        ("integracoes/fiscal_porta.rs","ligar"),
        ("catalogo/busca.rs","buscar_pagina"),
        ("catalogo/faixas.rs","faixas"),
        ("cadastros/usuarios.rs","criar alterar"),
        ("cadastros/pessoas.rs","salvar"),
        ("operacao/caixa.rs","movimentar"),
        ("integracoes/backup.rs","fazer restaurar"),
        ("troca/protocolo4.rs","trocar_senha_em"),
        ("troca/protocolo4/anuncio.rs","montar montar_com"),
        ("troca/protocolo4/acao.rs","conferir_gerente trocar_senha_e_codigo_para_o_programa aperto"),
        ("troca/protocolo4/cofre.rs","carregar_ou_criar carregar_existente listar_convites_ativos carregar_existente_no_caminho caminho_identidade_se_existir"),
        ("troca/protocolo4/contas.rs","calcular_com_novos"),
        ("troca/protocolo4/guardado.rs","sem_os_recusados"),
        ("troca/sync/referencias.rs","conferir_referencias"),
    ] {
        let fonte=std::fs::read_to_string(src.join(arquivo)).unwrap();
        let base:Vec<_>=arquivo.trim_end_matches(".rs").split('/').filter(|s|*s!="mod").map(str::to_owned).collect();
        let a=analisar(&fonte,arquivo,&base,false);
        assert!(!a.funcoes_do_programa.is_empty(), "não foi possível ler {arquivo}");
        for atalho in atalhos.split_whitespace() {
            if a.funcoes_do_programa.contains(atalho) {
                encontrados.push(format!("{arquivo}::{atalho}"));
            }
        }
    }
    assert!(encontrados.is_empty(), "atalhos no programa: {encontrados:#?}");
}

#[test]
fn mor11_entrada_por_convite_sem_atalhos_de_senha_de_rede() {
    let src = raiz().join("nucleo/src");
    let mut sobras = Vec::new();
    for (arquivo, vigente, antigos) in [
        ("troca/loja.rs", "juntando", "comecar_juncao esquecer_recusa"),
        ("troca/protocolo4.rs", "publica_troca", "segredo_comum trocar_senha_em"),
        ("servico/requisitos.rs", "conferir", "PREFIXO"),
    ] {
        let fonte = std::fs::read_to_string(src.join(arquivo)).unwrap();
        let base: Vec<_> = arquivo.trim_end_matches(".rs").split('/').map(str::to_owned).collect();
        let a = analisar(&fonte, arquivo, &base, false);
        assert!(a.funcoes_do_programa.contains(vigente), "faltou {vigente}");
        for nome in antigos.split_whitespace() {
            if a.funcoes_do_programa.contains(nome) || a.nomes_com_maiuscula.contains(nome) {
                sobras.push(nome);
            }
        }
    }
    assert!(sobras.is_empty(), "sobras no programa: {sobras:?}");
}

#[test]
fn dad12_leitores_dos_formatos_um_e_dois_ficam_fora_do_programa() {
    let arquivo = "integracoes/backup.rs";
    let fonte = std::fs::read_to_string(raiz().join("nucleo/src").join(arquivo)).unwrap();
    let a = analisar(&fonte, arquivo, &["integracoes".into(), "backup".into()], false);
    for vigente in ["desembrulhar", "conferir", "limite_do_banco", "limpar_chave_antiga"] {
        assert!(a.funcoes_do_programa.contains(vigente), "faltou {vigente}");
    }
    let antigos: Vec<_> = ["limite_formato_antigo", "ler_formatos_um_e_dois"]
        .into_iter()
        .filter(|nome| a.funcoes_do_programa.contains(*nome))
        .collect();
    assert!(antigos.is_empty(), "rotinas antigas no programa: {antigos:?}");
}

#[test]
fn tro20_tipos_e_constantes_de_ensaio_ficam_fora_do_programa() {
    let src = raiz().join("nucleo/src/troca");
    let mut encontrados = Vec::new();
    for (arquivo, ensaio, vigente) in [
        ("protocolo4.rs", "Aprovacao", "Retirada"),
        ("protocolo4/acao.rs", "ContaGerente", "QualquerGerente"),
        ("protocolo4/cofre.rs", "ConviteAtivo", "ConviteGerado"),
        ("protocolo4/contas.rs", "MUDANCAS_RESERVADAS", "MUDANCAS_COMUNS"),
    ] {
        let fonte = std::fs::read_to_string(src.join(arquivo)).unwrap();
        let base: Vec<_> = arquivo.trim_end_matches(".rs").split('/').map(str::to_owned).collect();
        let a = analisar(&fonte, arquivo, &base, false);
        assert!(a.nomes_com_maiuscula.contains(vigente), "{arquivo} perdeu {vigente}");
        if a.nomes_com_maiuscula.contains(ensaio) {
            encontrados.push(ensaio);
        }
    }
    assert!(encontrados.is_empty(), "itens de ensaio no programa: {encontrados:?}");
}

/// Autor, computador e instante ficam no histórico da operação. A linha que viaja entre caixas
/// não recebe esses dados descartáveis e não precisa pedir a hora para definir um código.
#[test]
fn pec13_assinaturas_do_catalogo_sem_argumentos_descartados() {
    let mut divergencias = Vec::new();
    for (arquivo, funcao, esperados) in [
        ("produtos.rs", "juntar_cadastro", 3),
        ("produtos.rs", "escolher_juncao", 3),
        ("codigos.rs", "definir_codigo_interno", 5),
    ] {
        let fonte = std::fs::read_to_string(raiz().join("nucleo/src/catalogo").join(arquivo)).unwrap();
        let t = tokens(&fonte, arquivo);
        let par = pares(&t, arquivo);
        let abre = (0..t.len()).find(|&i| nome(&t, i, "fn") && nome(&t, i + 1, funcao)).unwrap() + 2;
        assert!(simbolo(&t, abre, "("));
        let parametros = t[abre + 1..par[abre]].iter().filter(|p| p.texto == ":").count();
        if parametros != esperados {
            divergencias.push((funcao, parametros, esperados));
        }
    }
    assert!(divergencias.is_empty(), "{divergencias:?}");
}

#[test]
fn leitor_acha_aberturas_de_transacao() {
    let fonte = r#"
        fn a(c: &mut Connection) { let tx = c.transaction()?; }
        fn b(c: &Connection) { c.unchecked_transaction()?; c.execute_batch("BEGIN IMMEDIATE")?; }
        fn transaction() {} // não é abertura
        #[cfg(test)]
        fn t(c: &mut Connection) { c.transaction_with_behavior(x)?; }
    "#;
    let a = analisar(fonte, "trecho", &["m".to_string()], false);
    let v: Vec<(usize, bool)> = a.transacoes.iter().map(|x| (x.linha, x.teste)).collect();
    assert_eq!(v, [(2, false), (3, false), (3, false), (6, true)]);
}

#[test]
fn leitor_acha_ciclos() {
    let s = |v: &[(&str, &str)]| -> BTreeSet<(String, String)> {
        v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    };
    let setas = s(&[("a", "b"), ("b", "c"), ("c", "a"), ("c", "d"), ("d", "e"), ("e", "d"), ("f", "a")]);
    assert_eq!(setas_em_ciclo(&setas), s(&[("a", "b"), ("b", "c"), ("c", "a"), ("d", "e"), ("e", "d")]));
    assert_eq!(caminho(&setas, "b", "a"), ["b", "c", "a"]);
}

#[test]
fn leitor_acha_leituras_sql() {
    assert_eq!(leituras_sql("SELECT a FROM venda v JOIN venda_item i ON 1"), ["venda", "venda_item"]);
    assert_eq!(leituras_sql("select x from main.pessoa where id in (select y from cheque)"), ["pessoa", "cheque"]);
    assert!(leituras_sql("DELETE FROM venda WHERE id = 1").is_empty());
    assert!(leituras_sql("SELECT 1 FROM (SELECT 2)").is_empty());
}

#[test]
fn leitor_acha_escritas_sql() {
    assert_eq!(escritas_sql("INSERT INTO venda (id) VALUES (?1)"), ["venda"]);
    assert_eq!(escritas_sql("INSERT OR REPLACE INTO config(chave, valor) VALUES (?1, ?2)"), ["config"]);
    // K02: minúsculas contam (as seis gravações da dev.3 são assim); mistas, não.
    assert_eq!(escritas_sql("insert into config values (1)"), ["config"]);
    assert_eq!(escritas_sql("insert or ignore into produto_gtin (id) values (?1)"), ["produto_gtin"]);
    assert_eq!(escritas_sql_com_caixa("delete from a; DELETE FROM b"), [("a".into(), true), ("b".into(), false)]);
    assert_eq!(
        escritas_sql("update xml_pendencia_identificacao\n                set situacao = 'resolvida'"),
        ["xml_pendencia_identificacao"]
    );
    assert!(escritas_sql("Insert Into config values (1)").is_empty());
    assert!(escritas_sql("depois do update, delete o arquivo; insert depois").is_empty());
    assert_eq!(escritas_sql("UPDATE OR IGNORE produto SET x = 1"), ["produto"]);
    assert_eq!(escritas_sql("DELETE FROM main.sync_par WHERE id = ?1"), ["sync_par"]);
    assert_eq!(escritas_sql("REPLACE INTO a (x) VALUES (1); UPDATE b SET y = 2;"), ["a", "b"]);
    assert_eq!(escritas_sql("INSERT INTO {tabela} ({colunas}) VALUES ({marcas})"), ["*"]);
    assert_eq!(escritas_sql("INSERT INTO x (id) VALUES (1) ON CONFLICT(id) DO UPDATE SET y = 2"), ["x"]);
    assert!(escritas_sql("CREATE TRIGGER t AFTER UPDATE OF x ON venda BEGIN SELECT 1; END").is_empty());
    assert!(escritas_sql("CREATE TRIGGER t BEFORE DELETE ON venda BEGIN SELECT 1; END").is_empty());
    assert_eq!(
        escritas_sql("CREATE TRIGGER t AFTER INSERT ON venda BEGIN INSERT INTO alteracao (t) VALUES (1); END"),
        ["alteracao"]
    );
    assert!(escritas_sql("SELECT * FROM venda WHERE situacao = 'atualizar'").is_empty());
    assert!(escritas_sql("Não deu para apagar (delete) o arquivo; update depois").is_empty());
}
