//! Código automático de peças, clientes e fornecedores. Cada geração do
//! caixa tem prefixo próprio e uma contagem local. O código escrito à mão
//! vale em qualquer caixa, se não é de outro cadastro. As faixas de números
//! da versão anterior continuam no banco, mas não prendem nenhum código.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::erro::{Erro, Resultado};
use crate::{config, tempo};

/// Tamanho de cada faixa nova.
pub const TAMANHO_FAIXA: i64 = 100_000;
/// O maior código de números que sai de uma faixa (9 algarismos).
pub const MAIOR_CODIGO: i64 = 999_999_999;
/// Quantas faixas o caixa que passa a distribuir pula, por segurança (o
/// distribuidor antigo pode ter dado faixas que ainda não chegaram).
pub const SALTO_AO_ASSUMIR: i64 = 20;
/// Um caixa de fora não recebe mais de uma faixa nova por minuto (protege
/// contra um caixa com defeito pedindo sem parar). Nos testes, um banco
/// pode diminuir (`codigos_espera_teste`, em segundos).
fn espera_entre_faixas(conn: &Connection) -> Resultado<Duration> {
    #[cfg(test)]
    {
        if let Some(t) = config::ler(conn, "codigos_espera_teste")?.and_then(|t| t.parse::<u64>().ok()) {
            return Ok(Duration::from_secs(t));
        }
    }
    let _ = conn;
    Ok(Duration::from_secs(60))
}

/// Condição SQL de um código "de números" (como os que as faixas dão):
/// só algarismos, sem zero na frente, até 9 algarismos.
const SQL_NUMERO: &str = "codigo GLOB '[1-9]*' AND codigo NOT GLOB '*[^0-9]*' AND length(codigo) <= 9";

/// Para que o código serve. A faixa de um caixa vale para os dois: um código
/// de números de cliente ou fornecedor sai da mesma faixa do caixa que os das
/// peças, então também nunca se repete entre caixas. Cada uso tem a sua
/// própria contagem (os clientes continuam 1, 2, 3... e as peças também).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uso {
    Peca,
    Pessoa,
}

impl Uso {
    fn chave_ultimo(self) -> &'static str {
        match self {
            Uso::Peca => "codigos_ultimo",
            Uso::Pessoa => "codigos_ultimo_pessoa",
        }
    }
    fn tabelas(self) -> &'static [&'static str] {
        match self {
            Uso::Peca => &["produto", "produto_codigo_antigo"],
            Uso::Pessoa => &["pessoa"],
        }
    }
}

/// O valor de um código de números (None para os outros formatos).
pub fn numero(codigo: &str) -> Option<i64> {
    let b = codigo.as_bytes();
    if b.is_empty() || b.len() > 9 || b[0] == b'0' || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    codigo.parse().ok()
}

/// Tamanho das faixas novas. Nos testes, um banco pode pedir faixas
/// pequenas (`codigos_tamanho_teste`) para testar o fim da faixa.
fn tamanho(conn: &Connection) -> Resultado<i64> {
    #[cfg(test)]
    {
        if let Some(t) = config::ler(conn, "codigos_tamanho_teste")?.and_then(|t| t.parse::<i64>().ok()) {
            if t >= 2 {
                return Ok(t);
            }
        }
    }
    let _ = conn;
    Ok(TAMANHO_FAIXA)
}

// ---------------------------------------------------------------------------
// Dono, geração e o arquivo ao lado do banco.
// ---------------------------------------------------------------------------

pub(crate) fn dispositivo(conn: &Connection) -> Resultado<String> {
    config::ler(conn, "dispositivo_id")?
        .filter(|d| !d.is_empty())
        .ok_or_else(|| Erro::Interno("sem dispositivo".into()))
}

/// Geração de códigos deste caixa (só deste computador).
pub fn geracao(conn: &Connection) -> Resultado<String> {
    if let Some(g) = config::ler(conn, "codigos_geracao")?.filter(|g| !g.is_empty()) {
        return Ok(g);
    }
    let g = tempo::novo_id();
    config::gravar(conn, "codigos_geracao", &g)?;
    Ok(g)
}

/// Geração nova: as faixas de antes não são mais usadas por este caixa.
pub fn nova_geracao(conn: &Connection, motivo: &str) -> Resultado<()> {
    crate::registro::anotar(&format!("códigos das peças: geração nova ({motivo})"));
    config::gravar(conn, "codigos_geracao", &tempo::novo_id())?;
    escrever_arquivo(conn)
}

/// O banco veio de outro lugar (ou voltou para trás) sem o arquivo que diz
/// até onde este caixa foi: geração nova e, se ele distribui, a próxima
/// faixa pula `SALTO_AO_ASSUMIR` (pode já ter dado faixas que este banco
/// não tem).
fn banco_de_outro_lugar(conn: &Connection, motivo: &str) -> Resultado<()> {
    if sou_distribuidor(conn)? {
        config::gravar(conn, "codigos_salto", "1")?;
    }
    nova_geracao(conn, motivo)
}

fn ler_numero(conn: &Connection, chave: &str) -> Resultado<i64> {
    Ok(config::ler(conn, chave)?.and_then(|t| t.parse().ok()).unwrap_or(0))
}

/// Último código de peça dado por este caixa na geração atual.
fn ultimo(conn: &Connection, g: &str) -> Resultado<i64> {
    ultimo_de(conn, g, Uso::Peca)
}

/// Último código dado por este caixa na geração atual, para um uso.
fn ultimo_de(conn: &Connection, g: &str, uso: Uso) -> Resultado<i64> {
    Ok(config::ler(conn, uso.chave_ultimo())?
        .and_then(|t| t.split_once('|').filter(|(gg, _)| *gg == g).and_then(|(_, n)| n.parse().ok()))
        .unwrap_or(0))
}

/// O arquivo ao lado do banco ("rustinho.db.codigos").
fn caminho_do_arquivo(conn: &Connection) -> Resultado<Option<PathBuf>> {
    Ok(crate::protecao::arquivo_da_conexao(conn)?.map(|b| {
        let mut nome = b.into_owned().into_os_string();
        nome.push(".codigos");
        PathBuf::from(nome)
    }))
}

// O texto de exibição pode substituir bytes diferentes pelo mesmo caractere.
// Preserve a marca dos caminhos comuns. Uma marca ambígua já gravada precisa
// dar origem a outra geração antes de voltar a reservar códigos.
fn marca_do_arquivo(caminho: &std::path::Path) -> String {
    if let Some(texto) = caminho.to_str().filter(|s| !s.contains(char::REPLACEMENT_CHARACTER)) {
        return texto.to_owned();
    }
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.encode(caminho.as_os_str().as_encoded_bytes());
    format!("bytes:{bytes}")
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Arquivo {
    dispositivo: String,
    geracao: String,
    ultimo: i64,
    /// Último código de cliente ou fornecedor (arquivos de antes dele não têm).
    #[serde(default)]
    ultimo_pessoa: i64,
    #[serde(default)]
    sequencia: i64,
    maior: i64,
}

/// Grava o arquivo com o que este caixa já deu (só aumenta). Um banco que
/// volta para trás (cópia antiga por cima) continua depois disso.
fn escrever_arquivo(conn: &Connection) -> Resultado<()> {
    let Some(caminho) = caminho_do_arquivo(conn)? else { return Ok(()) };
    let g = geracao(conn)?;
    let a = Arquivo {
        dispositivo: dispositivo(conn)?,
        ultimo: ultimo(conn, &g)?,
        sequencia: sequencia(conn, &g)?,
        ultimo_pessoa: ultimo_de(conn, &g, Uso::Pessoa)?,
        geracao: g,
        maior: ler_numero(conn, "codigos_maior")?,
    };
    let novo = caminho.with_extension("codigos-novo");
    let texto = serde_json::to_string(&a)?;
    let gravou = std::fs::write(&novo, texto).and_then(|_| std::fs::rename(&novo, &caminho));
    match gravou {
        Ok(()) => {
            crate::arquivos::so_do_usuario(&caminho, "arquivo dos códigos");
            config::gravar(conn, "codigos_arquivo", &marca_do_arquivo(&caminho))?;
        }
        Err(e) => crate::registro::anotar(&format!("códigos das peças: não gravou o arquivo ({e})")),
    }
    Ok(())
}

/// Ao abrir o banco: confere o arquivo ao lado dele.
/// - O arquivo já existiu e sumiu, ou o banco está em outro lugar: o banco
///   foi copiado ou mudou de computador. Geração nova (duas cópias nunca
///   dão códigos da mesma faixa).
/// - O arquivo diz que este caixa já foi mais longe (cópia antiga por cima):
///   continua depois do que o arquivo diz. Se a geração do arquivo é outra,
///   a deste banco já tinha sido trocada: geração nova.
pub(super) fn conferir_arquivo(conn: &Connection) -> Resultado<()> {
    let Some(caminho) = caminho_do_arquivo(conn)? else { return Ok(()) };
    let marca = config::ler(conn, "codigos_arquivo")?;
    let lido: Option<Arquivo> = std::fs::read(&caminho).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let eu = dispositivo(conn)?;
    let g = geracao(conn)?;
    match lido {
        None => {
            if marca.is_some() {
                banco_de_outro_lugar(conn, "o banco mudou de lugar ou o arquivo dos códigos sumiu")?;
            }
        }
        Some(a) if a.dispositivo == eu => {
            if ler_numero(conn, "codigos_maior")? < a.maior {
                config::gravar(conn, "codigos_maior", &a.maior.to_string())?;
            }
            if a.geracao == g {
                if a.sequencia > sequencia(conn, &g)? {
                    nova_geracao(conn, "a cópia local é anterior ao último código")?;
                    return Ok(());
                }
                if ultimo(conn, &g)? < a.ultimo {
                    config::gravar(conn, "codigos_ultimo", &format!("{g}|{}", a.ultimo))?;
                }
                if ultimo_de(conn, &g, Uso::Pessoa)? < a.ultimo_pessoa {
                    config::gravar(conn, "codigos_ultimo_pessoa", &format!("{g}|{}", a.ultimo_pessoa))?;
                }
                if marca.as_deref() != Some(&marca_do_arquivo(&caminho)) {
                    banco_de_outro_lugar(conn, "o banco veio de outro lugar")?;
                }
            } else {
                nova_geracao(conn, "o banco voltou para trás")?;
            }
        }
        Some(_) => {
            // Arquivo de outro banco neste lugar: este banco começa a usar o
            // arquivo; se ele já tinha arquivo em outro lugar, veio de lá.
            if marca.is_some() {
                banco_de_outro_lugar(conn, "o banco veio de outro lugar")?;
            }
        }
    }
    escrever_arquivo(conn)
}

// ---------------------------------------------------------------------------
// Computador onde o banco está.
// ---------------------------------------------------------------------------

/// O banco foi criado em outro computador (a identidade do computador de
/// agora é diferente da que o banco guardou): é uma cópia.
pub const BLOQUEIO_COPIA: &str = "copia";
/// O sistema não informa a identidade deste computador.
pub const BLOQUEIO_SEM_IDENTIDADE: &str = "sem_identidade";
/// O banco é de antes da conferência do computador e o gerente ainda não
/// confirmou que este é o computador de sempre.
pub const BLOQUEIO_SEM_REGISTRO: &str = "sem_registro";

/// Por que este caixa está sem poder dar códigos nem faixas (None = livre).
/// Fica gravado no banco: só uma ação explícita do gerente tira o bloqueio
/// de uma cópia ou de um banco sem registro.
pub fn bloqueio(conn: &Connection) -> Resultado<Option<String>> {
    Ok(config::ler(conn, "codigos_bloqueio")?.filter(|b| !b.is_empty()))
}

/// O texto do bloqueio, para a tela do gerente.
pub fn texto_do_bloqueio(motivo: &str) -> &'static str {
    match motivo {
        BLOQUEIO_COPIA => {
            "Os dados vieram de outro computador. Para evitar códigos repetidos, este caixa só voltará a criar \
             códigos e trocar dados depois que o gerente escolher “Registrar como caixa novo”."
        }
        BLOQUEIO_SEM_IDENTIDADE => {
            "O Rustinho não conseguiu identificar este computador. Até conseguir, não vai criar códigos de peças. \
             Isso evita códigos repetidos."
        }
        _ => {
            "Antes de criar códigos de peças, o gerente precisa confirmar se este é o computador de sempre \
             ou registrá-lo como caixa novo. Isso evita códigos repetidos."
        }
    }
}

/// Este banco é uma cópia de outro computador (e ninguém o registrou ainda).
pub fn copia_detectada(conn: &Connection) -> Resultado<bool> {
    Ok(bloqueio(conn)?.as_deref() == Some(BLOQUEIO_COPIA))
}

fn ordem_do_bloqueio(motivo: &str) -> u8 {
    match motivo {
        BLOQUEIO_COPIA => 3,
        BLOQUEIO_SEM_REGISTRO => 2,
        _ => 1,
    }
}

/// Ao abrir o banco: compara a identidade do computador de agora com a que
/// o banco guardou. Não olha arquivo nenhum do Rustinho (uma cópia da pasta
/// dos dados leva todos eles), só a identidade que o sistema dá ao computador.
/// - igual: nada muda;
/// - diferente: o banco é uma cópia, bloqueio "copia";
/// - o sistema não informa a identidade: não dá para confirmar, bloqueio;
/// - banco sem identidade guardada: se é novo (sem usuários), guarda a de
///   agora; se já tem usuários (versão antiga), bloqueio até o gerente confirmar.
pub fn conferir_computador(conn: &Connection, atual: Option<&str>) -> Resultado<()> {
    let registrado = config::ler(conn, "computador_id")?.filter(|r| !r.is_empty());
    let motivo = match (registrado.as_deref(), atual) {
        (Some(r), Some(a)) if r == a => {
            // A causa de um bloqueio "sem identidade" passou.
            if bloqueio(conn)?.as_deref() == Some(BLOQUEIO_SEM_IDENTIDADE) {
                conn.execute("DELETE FROM config WHERE chave = 'codigos_bloqueio'", [])?;
            }
            return Ok(());
        }
        (Some(_), Some(_)) => BLOQUEIO_COPIA,
        (_, None) => BLOQUEIO_SEM_IDENTIDADE,
        (None, Some(a)) => {
            let tem_usuarios: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM usuario)", [], |l| l.get(0))?;
            if tem_usuarios {
                BLOQUEIO_SEM_REGISTRO
            } else {
                config::gravar(conn, "computador_id", a)?;
                return Ok(());
            }
        }
    };
    let ja = bloqueio(conn)?;
    if ja.as_deref().map(ordem_do_bloqueio).unwrap_or(0) < ordem_do_bloqueio(motivo) {
        crate::registro::anotar(&format!("códigos das peças: caixa bloqueado ({motivo})"));
        config::gravar(conn, "codigos_bloqueio", motivo)?;
    }
    Ok(())
}

pub fn texto_sem_poder_dar(conn: &Connection) -> Resultado<String> {
    Ok(match bloqueio(conn)? {
        Some(m) => texto_do_bloqueio(&m).to_string(),
        None => "Não foi possível reservar um código neste computador. Tente novamente.".to_string(),
    })
}

/// O gerente confirma que este é o computador de sempre (banco de uma versão
/// sem a conferência do computador). Só vale para o bloqueio "sem_registro".
pub fn confirmar_computador(conn: &Connection, atual: Option<&str>) -> Resultado<()> {
    if bloqueio(conn)?.as_deref() != Some(BLOQUEIO_SEM_REGISTRO) {
        return Err(Erro::validacao("Este caixa não está esperando essa confirmação."));
    }
    let Some(atual) = atual else {
        return Err(Erro::validacao(texto_do_bloqueio(BLOQUEIO_SEM_IDENTIDADE)));
    };
    config::gravar(conn, "computador_id", atual)?;
    conn.execute("DELETE FROM config WHERE chave = 'codigos_bloqueio'", [])?;
    crate::registro::anotar("códigos das peças: o gerente confirmou o computador deste caixa");
    Ok(())
}

/// A parte das faixas em `sync::registrar_caixa_novo`, depois de a troca recomeçar: `velho` é o identificador que o
/// banco tinha, e `atual`, a identidade deste computador.
pub(crate) fn depois_de_registrar_caixa_novo(conn: &Connection, velho: &str, atual: &str) -> Resultado<()> {
    crate::registro::anotar(&format!("códigos das peças: banco registrado como caixa novo (antes {velho})"));
    // `depois_de_restaurar` marcou o banco como "de antes das faixas" se não
    // havia distribuidor; aqui o distribuidor continua sendo quem era.
    nova_geracao(conn, "registrado como caixa novo")?;
    // Por último (`depois_de_restaurar` também mexe nisto): a identidade deste
    // computador fica registrada e o bloqueio sai.
    config::gravar(conn, "computador_id", atual)?;
    conn.execute("DELETE FROM config WHERE chave = 'codigos_bloqueio'", [])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Faixas.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Faixa {
    pub inicio: i64,
    pub fim: i64,
    pub dispositivo: String,
    pub geracao: String,
    pub caixa: String,
    pub distribuidor: String,
    pub criado_em: String,
}

#[cfg(test)]
pub fn faixas(conn: &Connection) -> Resultado<Vec<Faixa>> {
    let mut c = conn.prepare_cached(
        "SELECT inicio, fim, dispositivo, geracao, caixa, distribuidor, criado_em FROM faixa_codigo
          ORDER BY inicio, dispositivo, geracao",
    )?;
    let l = c.query_map([], |l| {
        Ok(Faixa {
            inicio: l.get(0)?,
            fim: l.get(1)?,
            dispositivo: l.get(2)?,
            geracao: l.get(3)?,
            caixa: l.get(4)?,
            distribuidor: l.get(5)?,
            criado_em: l.get(6)?,
        })
    })?;
    Ok(l.collect::<Result<_, _>>()?)
}

/// O maior código de números entre `a` e `b` nas tabelas de um uso, atual ou
/// antigo (0 se não há).
fn maior_existente_de(conn: &Connection, a: i64, b: i64, uso: Uso) -> Resultado<i64> {
    let mut maior = 0;
    for tabela in uso.tabelas() {
        let n: Option<i64> = conn.query_row(
            &format!(
                "SELECT MAX(CAST(codigo AS INTEGER)) FROM {tabela}
                  WHERE {SQL_NUMERO} AND CAST(codigo AS INTEGER) BETWEEN ?1 AND ?2"
            ),
            params![a, b],
            |l| l.get(0),
        )?;
        maior = maior.max(n.unwrap_or(0));
    }
    Ok(maior)
}

/// O maior código de números entre `a` e `b` em qualquer uso (as faixas novas
/// começam depois dele).
fn maior_existente(conn: &Connection, a: i64, b: i64) -> Resultado<i64> {
    Ok(maior_existente_de(conn, a, b, Uso::Peca)?.max(maior_existente_de(conn, a, b, Uso::Pessoa)?))
}

/// O código que a próxima peça deste caixa vai receber (só para mostrar;
/// não reserva nada).
pub fn previsto(conn: &Connection) -> Resultado<Option<String>> {
    previsto_de(conn, Uso::Peca)
}

/// O código que o próximo cliente ou fornecedor deste caixa vai receber.
pub fn previsto_de(conn: &Connection, _uso: Uso) -> Resultado<Option<String>> {
    if bloqueio(conn)?.is_some() {
        return Ok(None);
    }
    Ok(Some(proximo_automatico(conn, &geracao(conn)?)?.0))
}

fn sequencia(conn: &Connection, g: &str) -> Resultado<i64> {
    Ok(config::ler(conn, "codigos_sequencia")?
        .and_then(|s| s.split_once('|').filter(|(origem, _)| *origem == g).and_then(|(_, n)| n.parse().ok()))
        .unwrap_or(0))
}

// Doze símbolos de 32 possibilidades usam 60 bits dos identificadores
// aleatórios do computador e da geração. Até seis algarismos cabem nos
// vinte caracteres do cadastro de clientes. Outro bloco muda o prefixo.
fn prefixo(dispositivo: &str, g: &str, bloco: i64) -> String {
    use sha2::{Digest, Sha256};
    const SIMBOLOS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    let bytes = Sha256::digest(format!("{dispositivo}|{g}|{bloco}").as_bytes());
    let mut p = String::from("C");
    for b in &bytes[..12] {
        p.push(SIMBOLOS[(b & 31) as usize] as char);
    }
    p
}

fn proximo_automatico(conn: &Connection, g: &str) -> Resultado<(String, i64)> {
    let eu = dispositivo(conn)?;
    let mut n = sequencia(conn, g)?;
    loop {
        let p = prefixo(&eu, g, n / 999_999);
        let codigo = format!("{p}-{:04}", n % 999_999 + 1);
        n = n.checked_add(1).ok_or_else(|| Erro::validacao("Confira a sequência de códigos deste caixa."))?;
        let usado:bool=conn.query_row("SELECT
            EXISTS(SELECT 1 FROM produto WHERE length(codigo)>=length(?1) AND
                CASE WHEN codigo NOT GLOB '*[^A-Z0-9-]*' THEN replace(codigo,'-','')=?2 ELSE rustinho_compactar(codigo)=?1 END)
            OR EXISTS(SELECT 1 FROM produto_codigo_antigo WHERE codigo_compacto=?1)
            OR EXISTS(SELECT 1 FROM pessoa WHERE length(codigo)>=length(?1) AND
                CASE WHEN codigo NOT GLOB '*[^A-Z0-9-]*' THEN replace(codigo,'-','')=?2 ELSE rustinho_compactar(codigo)=?1 END)",
            params![crate::texto::compactar(&codigo),codigo.replace('-', "")],|l|l.get(0))?;
        if !usado {
            return Ok((codigo, n));
        }
    }
}

/// Este caixa precisa de mais uma faixa (não tem, ou falta pouco para peças
/// ou para clientes e fornecedores).
pub fn precisa(_conn: &Connection) -> Resultado<bool> {
    // Não há mais pedidos de faixa na troca.
    Ok(false)
}

/// Reserva dentro da transação do cadastro. Os dois cadastros compartilham
/// a sequência local, inclusive sem conexão com qualquer outro computador.
pub fn gerar_para_peca(conn: &Connection) -> Resultado<Option<String>> {
    reservar(conn)
}
pub fn gerar_para_pessoa(conn: &Connection) -> Resultado<Option<String>> {
    reservar(conn)
}

fn reservar(conn: &Connection) -> Resultado<Option<String>> {
    if bloqueio(conn)?.is_some() {
        return Ok(None);
    }
    let g = geracao(conn)?;
    let (codigo, n) = proximo_automatico(conn, &g)?;
    config::gravar(conn, "codigos_sequencia", &format!("{g}|{n}"))?;
    escrever_arquivo(conn)?;
    Ok(Some(codigo))
}

// ---------------------------------------------------------------------------
// Distribuidor.
// ---------------------------------------------------------------------------

/// Quem distribui as faixas na loja.
pub fn distribuidor(conn: &Connection) -> Resultado<Option<String>> {
    Ok(config::ler(conn, "codigos_distribuidor")?.filter(|d| !d.is_empty()))
}

pub fn sou_distribuidor(conn: &Connection) -> Resultado<bool> {
    Ok(distribuidor(conn)?.is_some_and(|d| Some(d) == config::ler(conn, "dispositivo_id").ok().flatten()))
}

/// O cadastro da loja não elege um computador.
pub fn comecar_loja(conn: &Connection) -> Resultado<Inventario> {
    geracao(conn)?;
    let inv = inventario(conn)?;
    config::gravar(conn, "codigos_inventario", &serde_json::to_string(&inv)?)?;
    escrever_arquivo(conn)?;
    Ok(inv)
}

/// O gerente faz este caixa distribuir as faixas (o distribuidor de antes
/// não volta mais). Pula `SALTO_AO_ASSUMIR` faixas na próxima.
pub fn assumir(conn: &Connection) -> Resultado<()> {
    if sou_distribuidor(conn)? {
        return Ok(());
    }
    if let Some(m) = bloqueio(conn)? {
        return Err(Erro::validacao(texto_do_bloqueio(&m)));
    }
    config::gravar(conn, "codigos_distribuidor", &dispositivo(conn)?)?;
    config::gravar(conn, "codigos_salto", "1")?;
    conn.execute("DELETE FROM config WHERE chave = 'codigos_legado'", [])?;
    Ok(())
}

/// Cria uma faixa nova para um dono. Só o distribuidor, dentro de uma
/// transação de escrita.
fn nova_faixa(conn: &Connection, dono: &str, geracao_dono: &str, nome_dono: &str) -> Resultado<Faixa> {
    let t = tamanho(conn)?;
    let maior_fim: i64 = conn.query_row("SELECT COALESCE(MAX(fim), 0) FROM faixa_codigo", [], |l| l.get(0))?;
    let base = maior_fim.max(ler_numero(conn, "codigos_maior")?).max(maior_existente(conn, 1, MAIOR_CODIGO)?);
    let mut inicio = (base / t + 1) * t;
    if config::ler(conn, "codigos_salto")?.as_deref() == Some("1") {
        inicio += SALTO_AO_ASSUMIR * t;
    }
    let fim = inicio + t - 1;
    if fim > MAIOR_CODIGO {
        return Err(Erro::validacao(
            "Acabaram as faixas de códigos de números. Use códigos com letras e chame quem cuida do sistema.",
        ));
    }
    let f = Faixa {
        inicio,
        fim,
        dispositivo: dono.to_string(),
        geracao: geracao_dono.to_string(),
        caixa: nome_dono.chars().take(60).collect(),
        distribuidor: dispositivo(conn)?,
        criado_em: tempo::agora(),
    };
    conn.execute(
        "INSERT INTO faixa_codigo (inicio, fim, dispositivo, geracao, caixa, distribuidor, criado_em)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![f.inicio, f.fim, f.dispositivo, f.geracao, f.caixa, f.distribuidor, f.criado_em],
    )?;
    config::gravar(conn, "codigos_maior", &fim.to_string())?;
    conn.execute("DELETE FROM config WHERE chave = 'codigos_salto'", [])?;
    escrever_arquivo(conn)?;
    crate::registro::anotar(&format!("códigos das peças: faixa {inicio} a {fim} dada a um caixa"));
    Ok(f)
}

fn ultima_faixa_dada() -> &'static Mutex<HashMap<String, Instant>> {
    static M: std::sync::OnceLock<Mutex<HashMap<String, Instant>>> = std::sync::OnceLock::new();
    M.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Dentro de uma transação de escrita, para o pedido de outro caixa: as
/// faixas dele que ele ainda não tem (a resposta de antes se perdeu) ou, se
/// não há, uma faixa nova (no máximo uma por minuto para cada caixa).
/// Devolve os inícios.
pub fn distribuir_dentro(
    conn: &Connection,
    dono: &str,
    geracao_dono: &str,
    nome_dono: &str,
    tenho: &[i64],
) -> Resultado<Vec<i64>> {
    if let Some(m) = bloqueio(conn)? {
        return Err(Erro::validacao(texto_do_bloqueio(&m)));
    }
    if !sou_distribuidor(conn)? {
        return Err(Erro::validacao("Este caixa não distribui as faixas de códigos."));
    }
    if dono.is_empty() || geracao_dono.is_empty() {
        return Err(Erro::validacao("Pedido de faixa sem caixa."));
    }
    let do_dono: Vec<i64> = conn
        .prepare_cached("SELECT inicio FROM faixa_codigo WHERE dispositivo = ?1 AND geracao = ?2 ORDER BY inicio")?
        .query_map(params![dono, geracao_dono], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    let faltam: Vec<i64> = do_dono.iter().filter(|i| !tenho.contains(i)).copied().collect();
    if !faltam.is_empty() {
        return Ok(faltam);
    }
    if dono == dispositivo(conn)? {
        return Err(Erro::validacao("Pedido de faixa do próprio distribuidor."));
    }
    let chave = format!("{dono}|{geracao_dono}");
    let espera = espera_entre_faixas(conn)?;
    if ultima_faixa_dada().lock().unwrap_or_else(|e| e.into_inner()).get(&chave).is_some_and(|t| t.elapsed() < espera) {
        return Ok(Vec::new());
    }
    let f = nova_faixa(conn, dono, geracao_dono, nome_dono)?;
    let mut m = ultima_faixa_dada().lock().unwrap_or_else(|e| e.into_inner());
    if m.len() > 1000 {
        m.clear();
    }
    m.insert(chave, Instant::now());
    Ok(vec![f.inicio])
}

/// Atende o pedido de faixa de outro caixa (numa transação de escrita só:
/// dois pedidos ao mesmo tempo nunca recebem a mesma faixa). Devolve as
/// chaves (inicio, dono, geração) das faixas que vão na resposta.
pub fn atender_pedido(
    conn: &mut Connection,
    dono: &str,
    geracao_dono: &str,
    nome_dono: &str,
    tenho: &[i64],
) -> Resultado<Vec<(i64, String, String)>> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let inicios = distribuir_dentro(&tx, dono, geracao_dono, nome_dono, tenho)?;
    tx.commit()?;
    Ok(inicios.into_iter().map(|i| (i, dono.to_string(), geracao_dono.to_string())).collect())
}

/// O que o caixa já tem (para o pedido): os inícios das faixas dele.
pub fn pedido(conn: &Connection) -> Resultado<Value> {
    let (eu, g) = (dispositivo(conn)?, geracao(conn)?);
    let tenho: Vec<i64> = conn
        .prepare_cached("SELECT inicio FROM faixa_codigo WHERE dispositivo = ?1 AND geracao = ?2")?
        .query_map(params![eu, g], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    // Etapa B da 0.9.20: quem dá a faixa confere se os dois têm a mesma estrutura.
    Ok(json!({ "dispositivo": eu, "geracao": g, "tenho": tenho, "nome": config::nome_caixa(conn)?,
               "esquema": crate::dados::estrutura::versao_da_estrutura() as i64 }))
}

/// A parte das faixas na manutenção (veja `atribuicao::manter`): o
/// distribuidor cria a própria faixa quando falta, e os códigos que esperam
/// a confirmação dele são confirmados.
pub(super) fn manter_faixas(conn: &mut Connection) -> Resultado<()> {
    // Só trava o banco para escrever quando há o que fazer (a manutenção
    // roda a cada poucos segundos, junto com o uso normal do caixa).
    if bloqueio(conn)?.is_none() && config::ler(conn, "codigos_legado")?.as_deref() == Some("1") {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if config::ler(&tx, "codigos_inventario")?.is_none() {
            comecar_loja(&tx)?;
        }
        config::gravar(&tx, "codigos_legado", "0")?;
        tx.commit()?;
    }
    if tem_esperando(conn)? && posso_confirmar(conn)? {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        confirmar_esperando(&tx)?;
        tx.commit()?;
    }
    Ok(())
}

/// Depois de restaurar um backup: geração nova (a faixa de antes não é mais
/// usada; até onde ela foi, só o banco perdido sabia). Backup de antes das
/// faixas: a loja escolhe o distribuidor de novo.
pub fn depois_de_restaurar(conn: &Connection) -> Resultado<()> {
    nova_geracao(conn, "backup restaurado")?;
    // O banco restaurado pode ser de outro computador (backup de um caixa
    // que quebrou): quem restaura é o gerente, e a geração nova já impede o
    // uso da faixa de antes; este computador passa a ser o do banco.
    conn.execute("DELETE FROM config WHERE chave IN ('codigos_bloqueio', 'computador_id')", [])?;
    match crate::computador::atual() {
        Some(a) => config::gravar(conn, "computador_id", &a)?,
        None => config::gravar(conn, "codigos_bloqueio", BLOQUEIO_SEM_IDENTIDADE)?,
    }
    let tem_usuarios: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM usuario)", [], |l| l.get(0))?;
    if distribuidor(conn)?.is_none() && tem_usuarios {
        config::gravar(conn, "codigos_legado", "1")?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Código digitado à mão (ou vindo de uma importação).
// ---------------------------------------------------------------------------

/// Confere um código escrito à mão para uma peça: nunca um código antigo de
/// outra (o atual, quem salva já conferiu).
pub fn conferir_digitado(conn: &Connection, produto_id: &str, codigo: &str) -> Resultado<()> {
    if let Some(outro) = conn
        .query_row(
            "SELECT p.nome FROM produto_codigo_antigo a JOIN produto p ON p.id = a.produto_id
              WHERE a.codigo = ?1 AND a.produto_id <> ?2 LIMIT 1",
            params![codigo, produto_id],
            |l| l.get::<_, String>(0),
        )
        .optional()?
    {
        return Err(Erro::campo("codigo", format!("O código {codigo} já foi da peça \"{outro}\". Use outro código.")));
    }
    conferir_numero(conn, codigo, "A-123")
}

/// Confere um código escrito à mão para um cliente ou fornecedor (o de outra
/// pessoa, quem salva já conferiu).
pub fn conferir_digitado_pessoa(conn: &Connection, codigo: &str) -> Resultado<()> {
    conferir_numero(conn, codigo, "C-123")
}

/// O caixa copiado, ou ainda não confirmado, não aceita código só de números:
/// o caixa de origem pode ter dado o mesmo.
fn conferir_numero(conn: &Connection, codigo: &str, exemplo: &str) -> Resultado<()> {
    match bloqueio(conn)? {
        Some(m) if numero(codigo).is_some() => {
            Err(Erro::campo("codigo", format!("{} Use um código com letras (ex.: {exemplo}).", texto_do_bloqueio(&m))))
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------------
// Confirmação dos códigos que não são de números (letras, traço, zero na frente).
// ---------------------------------------------------------------------------
//
// O caixa bloqueado (cópia, ou computador não confirmado) nem aceita número; o
// código com letras escrito nele fica "esperando" (`codigo_validado = 0`):
// - sem bloqueio, o próprio caixa confirma o código que está livre, na hora ou
//   na manutenção. Se já é de outra peça, ela continua esperando, em conflito,
//   que o gerente vê. Nada é renumerado nem trocado sozinho;
// - dois caixas sem rede podem confirmar o mesmo código (com letras ou só de
//   números): a repetição aparece em Duplicatas (`repetidos`);
// - esperando: a peça vende e é achada pelo nome, mas a etiqueta não sai e o
//   leitor não acha a peça por esse código;
// - os códigos que já existiam antes desta versão valem como confirmados.

/// Este código precisa de confirmação (não é de números).
pub fn exige_confirmacao(codigo: &str) -> bool {
    !codigo.is_empty() && numero(codigo).is_none()
}

/// Este caixa pode confirmar códigos: não está bloqueado.
pub fn posso_confirmar(conn: &Connection) -> Resultado<bool> {
    Ok(bloqueio(conn)?.is_none())
}

/// Nenhuma outra peça tem este código confirmado (nem o teve: código antigo).
fn codigo_livre(conn: &Connection, produto_id: &str, codigo: &str) -> Resultado<bool> {
    let ocupado: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM produto WHERE codigo = ?1 AND id <> ?2 AND codigo_validado = 1)
             OR EXISTS (SELECT 1 FROM produto_codigo_antigo WHERE codigo = ?1 AND produto_id <> ?2)",
        params![codigo, produto_id],
        |l| l.get(0),
    )?;
    Ok(!ocupado)
}

/// O valor de `produto.codigo_validado` para uma peça que está sendo salva
/// com este código (código novo ou trocado): 1 = vale, 0 = espera a
/// conferência em Duplicatas.
pub fn confirmado_ao_salvar(conn: &Connection, produto_id: &str, codigo: &str) -> Resultado<i64> {
    if !exige_confirmacao(codigo) {
        return Ok(1);
    }
    Ok((posso_confirmar(conn)? && codigo_livre(conn, produto_id, codigo)?) as i64)
}

/// Confirma (dentro de uma transação de escrita) os códigos
/// que estão esperando e são livres, na ordem em que as peças foram criadas:
/// se duas peças esperam o mesmo código, a mais antiga fica com ele e a outra
/// continua esperando, em conflito. Devolve quantos foram confirmados.
pub fn confirmar_esperando(conn: &Connection) -> Resultado<usize> {
    if !posso_confirmar(conn)? {
        return Ok(0);
    }
    let esperando: Vec<(String, String)> = conn
        .prepare_cached(
            "SELECT id, codigo FROM produto WHERE codigo_validado = 0 AND codigo <> '' ORDER BY criado_em, id LIMIT 2000",
        )?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut n = 0;
    for (id, codigo) in esperando {
        if !exige_confirmacao(&codigo) || codigo_livre(conn, &id, &codigo)? {
            // Só o valor da coluna muda (a peça em si não é alterada).
            conn.execute("UPDATE produto SET codigo_validado = 1 WHERE id = ?1 AND codigo_validado = 0", [&id])?;
            n += 1;
        }
    }
    Ok(n + confirmar_esperando_pessoas(conn)?)
}

/// O mesmo para clientes e fornecedores (PEND-07): na ordem em que foram
/// cadastrados, o mais antigo fica com o código; o outro continua esperando,
/// em conflito, até o gerente dar um código novo. Nada é renumerado sozinho.
fn confirmar_esperando_pessoas(conn: &Connection) -> Resultado<usize> {
    let esperando: Vec<(String, String)> = conn
        .prepare_cached(
            "SELECT id, codigo FROM pessoa WHERE codigo_validado = 0 AND codigo <> '' ORDER BY criado_em, id LIMIT 2000",
        )?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut n = 0;
    for (id, codigo) in esperando {
        if !exige_confirmacao(&codigo) || codigo_livre_pessoa(conn, &id, &codigo)? {
            // Só o valor da coluna muda (os dados da pessoa não são alterados).
            conn.execute("UPDATE pessoa SET codigo_validado = 1 WHERE id = ?1 AND codigo_validado = 0", [&id])?;
            n += 1;
        }
    }
    Ok(n)
}

/// Nenhuma outra pessoa (cliente ou fornecedor) tem este código confirmado.
fn codigo_livre_pessoa(conn: &Connection, pessoa_id: &str, codigo: &str) -> Resultado<bool> {
    let ocupado: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM pessoa WHERE codigo = ?1 AND id <> ?2 AND codigo_validado = 1)",
        params![codigo, pessoa_id],
        |l| l.get(0),
    )?;
    Ok(!ocupado)
}

/// O valor de `pessoa.codigo_validado` para uma pessoa que está sendo salva
/// com este código (novo ou trocado): 1 = vale, 0 = espera conferência.
pub fn confirmado_ao_salvar_pessoa(conn: &Connection, pessoa_id: &str, codigo: &str) -> Resultado<i64> {
    if !exige_confirmacao(codigo) {
        return Ok(1);
    }
    Ok((posso_confirmar(conn)? && codigo_livre_pessoa(conn, pessoa_id, codigo)?) as i64)
}

/// A pessoa espera a confirmação do código.
pub fn pessoa_esperando_confirmacao(conn: &Connection, pessoa_id: &str) -> Resultado<bool> {
    Ok(conn
        .query_row("SELECT codigo_validado = 0 AND codigo <> '' FROM pessoa WHERE id = ?1", [pessoa_id], |l| {
            l.get::<_, bool>(0)
        })
        .optional()?
        .unwrap_or(false))
}

/// Clientes e fornecedores que esperam a confirmação do código, para o
/// gerente: com o conflito (outra pessoa com o mesmo código) quando há.
pub fn esperando_pessoas(conn: &Connection) -> Resultado<Vec<Value>> {
    let mut c = conn.prepare(
        "SELECT p.id, p.nome, p.codigo, p.dispositivo,
                (SELECT o.nome FROM pessoa o WHERE o.codigo = p.codigo AND o.id <> p.id
                  ORDER BY o.codigo_validado DESC, o.criado_em, o.id LIMIT 1)
           FROM pessoa p WHERE p.codigo_validado = 0 AND p.codigo <> ''
          ORDER BY p.criado_em, p.id LIMIT 200",
    )?;
    let linhas: Vec<(String, String, String, String, Option<String>)> =
        c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)))?.collect::<Result<_, _>>()?;
    let mut r = Vec::new();
    for (id, nome, codigo, disp, outra) in linhas {
        r.push(json!({
            "id": id, "nome": nome, "codigo": codigo,
            "caixa": crate::caminhos::nome_do_caixa(conn, &disp)?,
            "conflito": outra.is_some(),
            "outraPessoa": outra.unwrap_or_default(),
        }));
    }
    Ok(r)
}

fn tem_esperando(conn: &Connection) -> Resultado<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM produto WHERE codigo_validado = 0 AND codigo <> '')
             OR EXISTS (SELECT 1 FROM pessoa WHERE codigo_validado = 0 AND codigo <> '')",
        [],
        |l| l.get(0),
    )?)
}

/// A peça espera a confirmação do código.
pub fn esperando_confirmacao(conn: &Connection, produto_id: &str) -> Resultado<bool> {
    Ok(conn
        .query_row("SELECT codigo_validado = 0 AND codigo <> '' FROM produto WHERE id = ?1", [produto_id], |l| {
            l.get::<_, bool>(0)
        })
        .optional()?
        .unwrap_or(false))
}

/// As peças que esperam a confirmação do código, para o gerente: com o
/// conflito (outra peça com o mesmo código) quando há.
pub fn esperando(conn: &Connection) -> Resultado<Vec<Value>> {
    let mut c = conn.prepare(
        "SELECT p.id, p.nome, p.codigo, p.dispositivo,
                (SELECT o.nome FROM produto o WHERE o.codigo = p.codigo AND o.id <> p.id
                  ORDER BY o.codigo_validado DESC, o.criado_em, o.id LIMIT 1)
           FROM produto p WHERE p.codigo_validado = 0 AND p.codigo <> ''
          ORDER BY p.criado_em, p.id LIMIT 200",
    )?;
    let linhas: Vec<(String, String, String, String, Option<String>)> =
        c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)))?.collect::<Result<_, _>>()?;
    let mut r = Vec::new();
    for (id, nome, codigo, disp, outra) in linhas {
        r.push(json!({
            "id": id, "nome": nome, "codigo": codigo,
            "caixa": crate::caminhos::nome_do_caixa(conn, &disp)?,
            "conflito": outra.is_some(),
            "outraPeca": outra.unwrap_or_default(),
        }));
    }
    Ok(r)
}

// ---------------------------------------------------------------------------
// Conferência dos códigos (inventário) e repetições.
// ---------------------------------------------------------------------------

/// Retrato dos códigos das peças.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Inventario {
    pub quando: String,
    pub pecas: i64,
    /// Código a definir (vazio).
    pub sem_codigo: i64,
    /// Só números, sem zero na frente, até 9 algarismos (como as faixas dão).
    pub de_numeros: i64,
    pub maior: i64,
    /// Limite da primeira faixa (99.999) e quantos ficam dentro e acima.
    pub limite: i64,
    pub ate_limite: i64,
    pub acima_do_limite: i64,
    /// Só números, mas com zero na frente ou mais de 9 algarismos.
    pub fora_do_padrao: i64,
    /// Com letras, traço, espaço...
    pub com_letras: i64,
    /// Códigos que aparecem em mais de uma peça, e quantas peças.
    pub repetidos: i64,
    pub pecas_repetidas: i64,
    pub exemplos_acima: Vec<String>,
    pub exemplos_fora: Vec<String>,
    pub exemplos_letras: Vec<String>,
    pub exemplos_repetidos: Vec<String>,
}

pub fn inventario(conn: &Connection) -> Resultado<Inventario> {
    let limite = tamanho(conn)? - 1;
    let mut inv = conn.query_row(
        &format!(
            "SELECT COUNT(*), TOTAL(codigo = ''), TOTAL({SQL_NUMERO}),
                    COALESCE(MAX(CASE WHEN {SQL_NUMERO} THEN CAST(codigo AS INTEGER) END), 0),
                    TOTAL(({SQL_NUMERO}) AND CAST(codigo AS INTEGER) <= ?1),
                    TOTAL(({SQL_NUMERO}) AND CAST(codigo AS INTEGER) > ?1),
                    TOTAL(codigo <> '' AND codigo NOT GLOB '*[^0-9]*' AND NOT ({SQL_NUMERO})),
                    TOTAL(codigo GLOB '*[^0-9]*')
               FROM produto"
        ),
        [limite],
        |l| {
            Ok(Inventario {
                pecas: l.get(0)?,
                sem_codigo: l.get::<_, f64>(1)? as i64,
                de_numeros: l.get::<_, f64>(2)? as i64,
                maior: l.get(3)?,
                ate_limite: l.get::<_, f64>(4)? as i64,
                acima_do_limite: l.get::<_, f64>(5)? as i64,
                fora_do_padrao: l.get::<_, f64>(6)? as i64,
                com_letras: l.get::<_, f64>(7)? as i64,
                ..Default::default()
            })
        },
    )?;
    inv.quando = tempo::agora();
    inv.limite = limite;
    let (repetidos, pecas): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(n), 0) FROM
           (SELECT COUNT(*) n FROM produto WHERE codigo <> '' GROUP BY codigo HAVING COUNT(*) > 1)",
        [],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?;
    inv.repetidos = repetidos;
    inv.pecas_repetidas = pecas;
    let exemplos = |sql: &str| -> Resultado<Vec<String>> {
        let mut c = conn.prepare(sql)?;
        let l = c.query_map([limite], |l| l.get(0))?;
        Ok(l.collect::<Result<_, _>>()?)
    };
    inv.exemplos_acima = exemplos(&format!(
        "SELECT codigo FROM produto WHERE {SQL_NUMERO} AND CAST(codigo AS INTEGER) > ?1
          ORDER BY CAST(codigo AS INTEGER) DESC LIMIT 5"
    ))?;
    inv.exemplos_fora = exemplos(&format!(
        "SELECT codigo FROM produto WHERE codigo <> '' AND codigo NOT GLOB '*[^0-9]*' AND NOT ({SQL_NUMERO}) AND ?1 = ?1
          ORDER BY codigo LIMIT 5"
    ))?;
    inv.exemplos_letras =
        exemplos("SELECT codigo FROM produto WHERE codigo GLOB '*[^0-9]*' AND ?1 = ?1 ORDER BY codigo LIMIT 5")?;
    inv.exemplos_repetidos = exemplos(
        "SELECT codigo FROM produto WHERE codigo <> '' AND ?1 = ?1 GROUP BY codigo HAVING COUNT(*) > 1
          ORDER BY codigo LIMIT 5",
    )?;
    Ok(inv)
}

/// Uma peça numa repetição.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PecaRepetida {
    pub id: String,
    pub variacao: String,
    pub nome: String,
    pub codigo: String,
    /// O código repetido é um código antigo desta peça.
    pub antigo: bool,
}

/// Um código que leva a mais de uma peça.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Repetido {
    /// "interno" (código da peça), "barras" ou "original" (R13: o mesmo código original com a mesma marca: a peça
    /// pode ter sido cadastrada em dobro).
    pub tipo: String,
    pub codigo: String,
    pub pecas: Vec<PecaRepetida>,
}

/// Códigos que levam a mais de uma peça: o mesmo código interno em duas
/// peças, o código antigo de uma igual ao atual de outra, ou o mesmo código
/// de barras. Nada é trocado sozinho: o gerente decide. R13 (DP-42): também o mesmo código original com a mesma marca
/// (compactados, sem vazios); a peça juntada com outra sai dos grupos (ela já é a outra).
pub fn repetidos(conn: &Connection) -> Resultado<Vec<Repetido>> {
    let fora_da_lista: std::collections::BTreeSet<String> = conn
        // T029 (R12-B2 da 007): a linha sem `produto_id` (só por fora da troca, como um backup) não quebra a leitura.
        .prepare(
            "SELECT produto_id FROM produto_juncao WHERE produto_id IS NOT NULL
             UNION ALL SELECT produto_id FROM produto_apagado WHERE produto_id IS NOT NULL",
        )?
        .query_map([], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    let mut grupos: BTreeMap<(String, String, String), Vec<PecaRepetida>> = BTreeMap::new();
    let mut juntar = |tipo: &str, codigo: String, chave: String, p: PecaRepetida| {
        if fora_da_lista.contains(&p.id) {
            return;
        }
        let g = grupos.entry((tipo.to_string(), codigo, chave)).or_default();
        if !g.iter().any(|x| x.id == p.id && x.antigo == p.antigo) {
            g.push(p);
        }
    };
    // Mesma equivalência da busca. O rótulo guarda a grafia da primeira ficha.
    // Primeiro os códigos atuais. Só um código antigo sem par atual não cria pendência.
    {
        let mut rotulos = std::collections::HashMap::new();
        let mut c =
            conn.prepare("SELECT codigo,id,nome,variacao FROM produto WHERE codigo<>'' ORDER BY codigo,nome,id")?;
        let mut linhas = c.query([])?;
        while let Some(l) = linhas.next()? {
            let codigo: String = l.get(0)?;
            let id: String = l.get(1)?;
            if fora_da_lista.contains(&id) {
                continue;
            }
            let chave = crate::texto::compactar(&codigo);
            if chave.is_empty() {
                continue;
            }
            let rotulo = rotulos.entry(chave).or_insert_with(|| codigo.clone()).clone();
            juntar(
                "interno",
                rotulo,
                String::new(),
                PecaRepetida { id, nome: l.get(2)?, variacao: l.get(3)?, codigo, antigo: false },
            );
        }
        let mut antigos = conn.prepare(
            "SELECT a.codigo,p.id,p.nome,p.codigo,p.variacao FROM produto_codigo_antigo a
               JOIN produto p ON p.id=a.produto_id ORDER BY a.codigo,p.nome,p.id",
        )?;
        let mut linhas = antigos.query([])?;
        while let Some(l) = linhas.next()? {
            let antigo: String = l.get(0)?;
            let chave = crate::texto::compactar(&antigo);
            let Some(rotulo) = rotulos.get(&chave) else { continue };
            let codigo: String = l.get(3)?;
            if crate::texto::compactar(&codigo) == chave {
                continue;
            }
            juntar(
                "interno",
                rotulo.clone(),
                String::new(),
                PecaRepetida { id: l.get(1)?, nome: l.get(2)?, codigo, variacao: l.get(4)?, antigo: true },
            );
        }
    }
    // D04: o mesmo GTIN no código de barras ou nos GTINs guardados (o dono responde).
    for (gtin, id, chave) in crate::catalogo::codigos::gtins_em_mais_de_uma_peca(conn)? {
        let (nome, codigo, variacao) =
            conn.query_row("SELECT nome, codigo, variacao FROM produto WHERE id = ?1", [&id], |l| {
                Ok((l.get(0)?, l.get(1)?, l.get(2)?))
            })?;
        juntar("barras", gtin, chave, PecaRepetida { id, nome, codigo, variacao, antigo: false });
    }
    {
        let mut originais: BTreeMap<(String, String), String> = BTreeMap::new();
        let mut c = conn.prepare(
            "SELECT id, nome, codigo, codigo_original, marca, variacao FROM produto
              WHERE codigo_original <> '' AND marca <> '' ORDER BY nome, id",
        )?;
        let linhas = c.query_map([], |l| {
            Ok((
                l.get::<_, String>(0)?,
                l.get::<_, String>(1)?,
                l.get::<_, String>(2)?,
                l.get::<_, String>(3)?,
                l.get::<_, String>(4)?,
                l.get::<_, String>(5)?,
            ))
        })?;
        for l in linhas {
            let (id, nome, codigo, original, marca, variacao) = l?;
            let chave = (crate::texto::compactar(&original), crate::texto::compactar(&marca));
            if chave.0.is_empty() || chave.1.is_empty() {
                continue;
            }
            let rotulo = originais.entry(chave).or_insert_with(|| format!("{original} · {marca}")).clone();
            juntar("original", rotulo, String::new(), PecaRepetida { id, nome, codigo, variacao, antigo: false });
        }
    }
    let mut lista: Vec<_> = grupos
        .into_iter()
        .filter(|(_, p)| p.len() > 1)
        .map(|((tipo, codigo, _), pecas)| Repetido { tipo, codigo, pecas })
        .collect();
    // O literal e o GTIN podem apontar para as mesmas fichas. Os dois grupos
    // são vizinhos por tipo e rótulo, com as peças na ordem de nome e id.
    lista.dedup_by(|a, b| {
        a.tipo == "barras"
            && b.tipo == "barras"
            && a.codigo == b.codigo
            && a.pecas.iter().map(|p| &p.id).eq(b.pecas.iter().map(|p| &p.id))
    });
    Ok(lista)
}

/// Uma pessoa dentro de um código repetido.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PessoaRepetida {
    pub id: String,
    pub nome: String,
    /// "cliente", "fornecedor" ou "cliente e fornecedor"
    pub papel: String,
    pub caixa: String,
}

/// Código ou documento usado em mais de uma ficha. O documento fica no banco.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PessoasRepetidas {
    pub tipo: &'static str,
    pub codigo: String,
    pub pessoas: Vec<PessoaRepetida>,
}

/// Cadastros feitos sem comunicação podem coincidir. Para documentos,
/// agrupa pela primeira chave do grupo, sem passar o número para a tela.
pub fn repetidos_pessoas(conn: &Connection) -> Resultado<Vec<PessoasRepetidas>> {
    let mut c = conn.prepare(
        "SELECT 0 AS por_documento, codigo AS chave, id, nome, cliente, fornecedor, dispositivo, criado_em FROM pessoa
          WHERE codigo IN (SELECT codigo FROM pessoa WHERE codigo <> '' GROUP BY codigo HAVING COUNT(*) > 1)
          UNION ALL
         SELECT 1, d.chave, p.id, p.nome, p.cliente, p.fornecedor, p.dispositivo, p.criado_em FROM pessoa p
           JOIN (SELECT documento, MIN(id) AS chave FROM pessoa WHERE documento <> ''
                   GROUP BY documento HAVING COUNT(*) > 1) d ON d.documento = p.documento
          ORDER BY por_documento, chave, criado_em, id",
    )?;
    let mut linhas = c.query([])?;
    let mut grupos: Vec<PessoasRepetidas> = Vec::new();
    let mut anterior = String::new();
    while let Some(l) = linhas.next()? {
        let por_documento: bool = l.get(0)?;
        let tipo = if por_documento { "documento" } else { "codigo" };
        let chave: String = l.get(1)?;
        let (id, nome, cliente, fornecedor, disp): (String, String, bool, bool, String) =
            (l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?);
        let papel = match (cliente, fornecedor) {
            (true, true) => "cliente e fornecedor",
            (false, true) => "fornecedor",
            _ => "cliente",
        };
        let p =
            PessoaRepetida { id, nome, papel: papel.to_string(), caixa: crate::caminhos::nome_do_caixa(conn, &disp)? };
        match grupos.last_mut() {
            Some(g) if g.tipo == tipo && chave == anterior => g.pessoas.push(p),
            _ => {
                let codigo = if por_documento { String::new() } else { chave.clone() };
                grupos.push(PessoasRepetidas { tipo, codigo, pessoas: vec![p] });
                anterior = chave;
            }
        }
    }
    Ok(grupos)
}

/// Por que esta peça não pode ter etiqueta agora (código a definir, ou um
/// código dela leva também a outra peça). None = pode.
pub fn problema_da_peca(conn: &Connection, produto_id: &str) -> Resultado<Option<String>> {
    let (codigo, barras): (String, String) = conn
        .query_row("SELECT codigo, codigo_barras FROM produto WHERE id = ?1", [produto_id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Peça".into()))?;
    if codigo.is_empty() {
        return Ok(Some("Peça sem código. Confira em Duplicatas no assistente de XML.".into()));
    }
    let outra = |sql: &str, valor: &str| -> Resultado<Option<String>> {
        Ok(conn.query_row(sql, params![valor, produto_id], |l| l.get::<_, String>(0)).optional()?)
    };
    if let Some(n) = outra(
        "SELECT p.nome FROM produto p WHERE rustinho_compactar(p.codigo) = rustinho_compactar(?1) AND p.id <> ?2
          AND NOT EXISTS (SELECT 1 FROM produto_juncao j WHERE j.produto_id=p.id)
          AND NOT EXISTS (SELECT 1 FROM produto_apagado x WHERE x.produto_id = p.id) LIMIT 1",
        &codigo,
    )? {
        return Ok(Some(format!("O código {codigo} também é da peça \"{n}\".")));
    }
    if let Some(n) = outra(
        "SELECT p.nome FROM produto_codigo_antigo a JOIN produto p ON p.id = a.produto_id
          WHERE rustinho_compactar(a.codigo) = rustinho_compactar(?1) AND a.produto_id <> ?2
            AND NOT EXISTS (SELECT 1 FROM produto_juncao j WHERE j.produto_id=p.id)
            AND NOT EXISTS (SELECT 1 FROM produto_apagado x WHERE x.produto_id = p.id) LIMIT 1",
        &codigo,
    )? {
        return Ok(Some(format!("O código {codigo} já foi da peça \"{n}\" (etiquetas antigas).")));
    }
    if esperando_confirmacao(conn, produto_id)? {
        return Ok(Some(format!(
            "O código {codigo} ainda não foi confirmado. Confira em Duplicatas no assistente de XML. \
             Até lá, venda pelo nome. O leitor e a etiqueta ficam indisponíveis para esse código."
        )));
    }
    // D04: um GTIN da peça (o código de barras ou um guardado) que leva também a outra.
    if let Some((gtin, n)) = crate::catalogo::codigos::gtin_de_outra_peca(conn, produto_id)? {
        return Ok(Some(if gtin == barras {
            format!("O código de barras {barras} também é da peça \"{n}\".")
        } else {
            format!("O GTIN {gtin} desta peça também é da peça \"{n}\".")
        }));
    }
    Ok(None)
}

/// Para o aviso, basta saber se há algum. Um código repetido já pede conferência por si.
pub(crate) fn codigos_pendentes(conn: &Connection) -> Resultado<(bool, bool)> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM produto WHERE codigo='')
             OR EXISTS (SELECT 1 FROM pessoa WHERE codigo=''),
                EXISTS (SELECT 1 FROM produto p WHERE p.codigo_validado=0 AND p.codigo<>''
                         AND NOT EXISTS (SELECT 1 FROM produto o WHERE o.codigo=p.codigo AND o.id<>p.id))
             OR EXISTS (SELECT 1 FROM pessoa p WHERE p.codigo_validado=0 AND p.codigo<>''
                         AND NOT EXISTS (SELECT 1 FROM pessoa o WHERE o.codigo=p.codigo AND o.id<>p.id))",
        [],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?)
}

/// Tudo sobre os códigos, para Assistente de XML › Duplicatas.
pub fn situacao(conn: &Connection) -> Resultado<Value> {
    let eu = dispositivo(conn)?;
    let (pendentes, deste): (i64, i64) =
        conn.query_row("SELECT COUNT(*), TOTAL(dispositivo = ?1) FROM produto WHERE codigo = ''", [&eu], |l| {
            Ok((l.get(0)?, l.get::<_, f64>(1)? as i64))
        })?;
    let inventario: Option<Inventario> =
        config::ler(conn, "codigos_inventario")?.and_then(|t| serde_json::from_str(&t).ok());
    let bloqueio_json = match bloqueio(conn)? {
        Some(m) => {
            let tem_identidade = crate::computador::atual().is_some();
            json!({
                "motivo": m,
                "texto": texto_do_bloqueio(&m),
                "podeConfirmar": m == BLOQUEIO_SEM_REGISTRO && tem_identidade,
                "podeRegistrar": tem_identidade,
            })
        }
        None => Value::Null,
    };
    Ok(json!({
        "bloqueio": bloqueio_json,
        "proximoCodigo": previsto(conn)?,
        "pendentes": pendentes,
        "pendentesDeste": deste,
        "pessoasPendentes": conn.query_row("SELECT COUNT(*) FROM pessoa WHERE codigo = ''", [], |l| l.get::<_, i64>(0))?,
        "pessoasRepetidas": repetidos_pessoas(conn)?,
        "esperando": esperando(conn)?,
        "pessoasEsperando": esperando_pessoas(conn)?,
        "repetidos": repetidos(conn)?,
        "juntadas": juntadas_para_ver(conn)?,
        "inventario": inventario,
        "agora": self::inventario(conn)?,
    }))
}

/// R13 (DP-42): uma peça juntada que ainda pede o gerente: sobrou estoque nela, alguma coisa ainda a cita (chegou de
/// outro caixa depois da junção, ou é local deste computador), ela voltou a ficar ativa ("Usar a do outro" num
/// conflito), está num círculo (duas peças juntadas uma na outra em caixas sem rede) ou a junção está em disputa
/// (juntada em peças diferentes em dois caixas).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JuntadaParaVer {
    pub id: String,
    pub nome: String,
    pub codigo: String,
    pub para_id: String,
    pub para_nome: String,
    /// O que ainda cita a peça (frases curtas), vazio se nada.
    pub sobras: Vec<String>,
    pub circulo: bool,
    pub disputa: bool,
}

/// As juntadas que pedem o gerente (veja [`JuntadaParaVer`]).
pub fn juntadas_para_ver(conn: &Connection) -> Resultado<Vec<JuntadaParaVer>> {
    let linhas: Vec<(String, String, String, String, i64)> = conn
        .prepare(
            "SELECT j.produto_id, j.para_id, p.nome, p.codigo, p.ativo FROM produto_juncao j
               JOIN produto p ON p.id = j.produto_id ORDER BY p.nome, p.id",
        )?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)))?
        .collect::<Result<_, _>>()?;
    let mut lista = Vec::new();
    for (id, para, nome, codigo, ativo) in linhas {
        let mut sobras = Vec::new();
        let saldo = crate::estoque::saldo(conn, &id)?;
        if saldo != 0 {
            sobras.push(format!("Estoque: {}", crate::numeros::escrever_quantidade(saldo)));
        }
        if ativo != 0 {
            sobras.push("Voltou a ficar ativa".into());
        }
        let contar = |sql: &str| -> Resultado<i64> { Ok(conn.query_row(sql, [&id], |l| l.get(0))?) };
        for (sql, o_que) in [
            ("SELECT COUNT(*) FROM produto_fornecedor WHERE produto_id = ?1", "código(s) de fornecedor"),
            (
                "SELECT COUNT(*) + EXISTS (SELECT 1 FROM produto WHERE id = ?1 AND codigo_barras <> '')
                   FROM produto_gtin WHERE produto_id = ?1",
                "código(s) de barras",
            ),
            (
                "SELECT COUNT(*) FROM encomenda WHERE produto_id = ?1 AND situacao NOT IN ('entregue', 'cancelada')",
                "encomenda(s)",
            ),
            (
                "SELECT COUNT(*) FROM compra_item WHERE produto_id = ?1
                   AND compra_id IN (SELECT id FROM compra WHERE situacao = 'rascunho')",
                "item(ns) de compra em rascunho",
            ),
            (
                "SELECT COUNT(*) FROM venda_item WHERE produto_id = ?1
                   AND venda_id IN (SELECT id FROM venda WHERE tipo = 'orcamento' AND situacao = 'aberto')",
                "item(ns) de orçamento aberto",
            ),
            (
                "SELECT COUNT(*) FROM ordem_servico_item WHERE produto_id = ?1
                   AND ordem_id IN (SELECT id FROM ordem_servico WHERE situacao NOT IN ('entregue', 'cancelada'))",
                "item(ns) de OS aberta",
            ),
            (
                "SELECT COUNT(*) FROM xml_pendencia_identificacao
                  WHERE situacao = 'pendente' AND (produto_id = ?1 OR instr(candidatos_json, '\"' || ?1 || '\"') > 0)",
                "pendência(s) do XML",
            ),
        ] {
            let n = contar(sql)?;
            if n > 0 {
                sobras.push(format!("{n} {o_que}"));
            }
        }
        let raiz = crate::estoque::raiz(conn, &id)?;
        let circulo = conn
            .query_row("SELECT 1 FROM produto_juncao WHERE produto_id = ?1", [&raiz], |_| Ok(()))
            .optional()?
            .is_some();
        let disputa: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM sync_conflito WHERE tabela = 'produto_juncao' AND resolvido_em IS NULL
               AND chave = json_array(?1))",
            [&id],
            |l| l.get(0),
        )?;
        if sobras.is_empty() && !circulo && !disputa {
            continue;
        }
        let para_nome: String = conn
            .query_row("SELECT nome FROM produto WHERE id = ?1", [&para], |l| l.get(0))
            .optional()?
            .unwrap_or_default();
        lista.push(JuntadaParaVer { id, nome, codigo, para_id: para, para_nome, sobras, circulo, disputa });
    }
    Ok(lista)
}

/// Só os dados necessários ao aviso. Nenhum documento ou nome de pessoa sai daqui.
pub(crate) struct ResumoCodigos {
    pub total: i64,
    pub de_pecas: i64,
    pub tem_pessoas: bool,
    pub tem_documento: bool,
    pub unica_peca: Option<(String, String)>,
}

pub(crate) fn resumo_codigos(conn: &Connection) -> Resultado<ResumoCodigos> {
    let mut pecas = repetidos(conn)?;
    let de_pecas = pecas.len() as i64;
    let pessoas = repetidos_pessoas(conn)?;
    let total = de_pecas + (pessoas.len() + juntadas_para_ver(conn)?.len()) as i64;
    Ok(ResumoCodigos {
        total,
        de_pecas,
        tem_pessoas: !pessoas.is_empty(),
        tem_documento: pessoas.iter().any(|g| g.tipo == "documento"),
        unica_peca: if total == 1 { pecas.pop().map(|r| (r.tipo, r.codigo)) } else { None },
    })
}

/// Total de grupos que precisam de conferência.
pub fn para_ver(conn: &Connection) -> Resultado<i64> {
    Ok(resumo_codigos(conn)?.total)
}

#[cfg(test)]
pub(crate) fn tamanho_de_teste(conn: &Connection, t: i64) {
    config::gravar(conn, "codigos_tamanho_teste", &t.to_string()).unwrap();
}

/// Ajudantes dos testes: lojas e caixas em memória e a troca de dados entre
/// eles (o mesmo log e o mesmo pedido de faixa da troca pela rede, sem a
/// rede).
#[cfg(test)]
pub(crate) mod para_testes {
    use super::*;
    use crate::atribuicao::manter;
    use crate::banco::Banco;
    use crate::{produtos, sync, usuarios};

    /// Loja configurada como na primeira tela: gerente, nome, e este caixa
    /// distribui as faixas. `tamanho` = tamanho das faixas (0 = o normal).
    pub fn loja_com(nome: &str, tamanho: i64) -> (Banco, String) {
        let b = Banco::em_memoria().unwrap();
        let u = configurar(&b, nome, tamanho);
        (b, u)
    }

    pub fn loja(nome: &str) -> (Banco, String) {
        loja_com(nome, 0)
    }

    /// Configura `b` como uma loja nova (usuário gerente "Ana").
    pub fn configurar(b: &Banco, nome: &str, tamanho: i64) -> String {
        if tamanho > 0 {
            tamanho_de_teste(&b.conn, tamanho);
        }
        config::gravar(&b.conn, "codigos_espera_teste", "0").unwrap();
        config::gravar(&b.conn, "loja_nome", "Loja Teste").unwrap();
        config::gravar(&b.conn, "caixa_nome", nome).unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1234", true).unwrap().id;
        usuarios::definir_gerente(&b.conn, &u, true).unwrap();
        comecar_loja(&b.conn).unwrap();
        u
    }

    /// 010 (T005 P7): uma loja da Beta (a chave da loja, a linha-raiz e a conta da gerente "Ana", com a `senha`), sem
    /// a aprovação deste computador (como num banco sem a identidade do processo). Devolve o id da Ana e o código de
    /// recuperação dela.
    pub fn configurar_da_beta(b: &Banco, nome: &str, senha: &str) -> (String, String) {
        config::gravar(&b.conn, "codigos_espera_teste", "0").unwrap();
        config::gravar(&b.conn, "loja_nome", "Loja Teste").unwrap();
        config::gravar(&b.conn, "caixa_nome", nome).unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", senha, true).unwrap().id;
        usuarios::definir_gerente(&b.conn, &u, true).unwrap();
        comecar_loja(&b.conn).unwrap();
        let criada = crate::loja::criar_da_beta(&b.conn, &u, senha, None).unwrap();
        (u, criada.codigo)
    }

    /// Caixa novo que vai entrar na loja (sem usuários: recebe tudo).
    pub fn caixa_novo(nome: &str) -> Banco {
        let b = Banco::em_memoria().unwrap();
        config::gravar(&b.conn, "caixa_nome", nome).unwrap();
        config::gravar(&b.conn, "codigos_espera_teste", "0").unwrap();
        b
    }

    /// Uma faixa que este caixa tinha na versão anterior, quando cada caixa dava números da faixa dele.
    pub fn faixa_antiga(b: &Banco, inicio: i64, fim: i64) {
        b.conn
            .execute(
                "INSERT INTO faixa_codigo (inicio, fim, dispositivo, geracao, distribuidor, criado_em)
                 VALUES (?1, ?2, ?3, ?4, ?3, '2026-12-01T00:00:00Z')",
                params![inicio, fim, b.dispositivo, geracao(&b.conn).unwrap()],
            )
            .unwrap();
    }

    /// `para` recebe tudo o que `de` tem no log (como na troca de dados).
    pub fn receber(para: &mut Banco, de: &Banco) -> usize {
        let (lista, _) = sync::alteracoes_desde(&de.conn, 0, 10_000_000).unwrap();
        sync::aplicar(&mut para.conn, &lista).unwrap()
    }

    pub fn trocar(a: &mut Banco, b: &mut Banco) {
        receber(a, b);
        receber(b, a);
        manter(&mut a.conn).unwrap();
        manter(&mut b.conn).unwrap();
    }

    /// Como depois de puxar do distribuidor: recebe tudo dele e, se precisa,
    /// pede a faixa; depois a manutenção dá código às peças a definir.
    pub fn pedir_faixa(caixa: &mut Banco, dist: &mut Banco) -> usize {
        receber(caixa, dist);
        let mut n = 0;
        if precisa(&caixa.conn).unwrap() {
            let mut pedido = pedido(&caixa.conn).unwrap();
            pedido["tipo"] = json!("faixa");
            pedido["protocolo"] = json!(sync::PROTOCOLO);
            let r = sync::responder_faixa(&mut dist.conn, &pedido).unwrap();
            n = sync::gravar_faixa_recebida(&mut caixa.conn, &r).unwrap();
        }
        manter(&mut caixa.conn).unwrap();
        n
    }

    /// Cadastra uma peça com o código em branco (o Rustinho dá).
    pub fn peca(b: &Banco, u: &str, nome: &str) -> String {
        peca_com(b, u, nome, "").unwrap()
    }

    pub fn peca_com(b: &Banco, u: &str, nome: &str, codigo: &str) -> Resultado<String> {
        let mut f = produtos::ficha_nova(&b.conn)?;
        f.nome = nome.into();
        f.codigo = codigo.into();
        f.custo = "10".into();
        if let Some(p) = f.precos.iter_mut().find(|p| p.tabela == 1) {
            p.preco = "20,00".into();
            p.lucro = String::new();
        }
        produtos::salvar(&b.conn, &b.dispositivo, u, &f)
    }

    pub fn codigo(b: &Banco, id: &str) -> String {
        b.conn.query_row("SELECT codigo FROM produto WHERE id = ?1", [id], |l| l.get(0)).unwrap()
    }

    /// (id, código) de todas as peças, em ordem de id.
    pub fn todas(b: &Banco) -> Vec<(String, String)> {
        let mut c = b.conn.prepare("SELECT id, codigo FROM produto ORDER BY id").unwrap();
        let l = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
        l.collect::<Result<_, _>>().unwrap()
    }

    /// Códigos (não vazios) que estão em mais de uma peça.
    pub fn codigos_repetidos(b: &Banco) -> Vec<String> {
        let mut c = b
            .conn
            .prepare(
                "SELECT codigo FROM produto WHERE codigo <> '' GROUP BY codigo HAVING COUNT(*) > 1 ORDER BY codigo",
            )
            .unwrap();
        let l = c.query_map([], |l| l.get(0)).unwrap();
        l.collect::<Result<_, _>>().unwrap()
    }

    /// As faixas deste caixa: (início, fim).
    pub fn minhas(b: &Banco) -> Vec<(i64, i64)> {
        let g = geracao(&b.conn).unwrap();
        let todas = faixas(&b.conn).unwrap();
        todas.iter().filter(|f| f.dispositivo == b.dispositivo && f.geracao == g).map(|f| (f.inicio, f.fim)).collect()
    }
}

#[cfg(test)]
mod testes {
    use super::para_testes::*;
    use super::*;
    use crate::atribuicao::manter;
    use crate::banco::Banco;
    use crate::sync::registrar_caixa_novo;
    use crate::{busca, etiquetas, produtos};

    #[test]
    fn pec10_codigo_manual_alto_nao_muda_sequencia_local_nem_do_outro_caixa() {
        let (mut a, u) = loja("A");
        let mut b = caixa_novo("B");
        receber(&mut b, &a);
        let um = previsto(&a.conn).unwrap().unwrap();
        let dois = previsto(&b.conn).unwrap().unwrap();
        let manual = peca_com(&a, &u, "Manual", "999999000").unwrap();
        assert_eq!(previsto(&a.conn).unwrap().as_ref(), Some(&um));
        trocar(&mut a, &mut b);
        assert_eq!(previsto(&b.conn).unwrap().as_ref(), Some(&dois));
        let local = peca(&a, &u, "Local");
        let outra = peca(&b, &u, "Outra");
        assert_ne!(um, dois);
        trocar(&mut a, &mut b);
        for banco in [&a, &b] {
            assert_eq!(codigo(banco, &manual), "999999000");
            assert_eq!(codigo(banco, &local), um);
            assert_eq!(codigo(banco, &outra), dois);
            assert!(distribuidor(&banco.conn).unwrap().is_none());
        }
    }

    #[test]
    fn pec05_prefixo_dois_caixas_sem_rede_troca_e_busca() {
        let (mut a, u) = loja("A");
        let mut b = caixa_novo("B");
        let antiga = peca_com(&a, &u, "Antiga", "L-700").unwrap();
        receber(&mut b, &a);
        let p = peca(&a, &u, "Local A");
        let q = peca(&b, &u, "Local B");
        let x = codigo(&a, &p);
        let y = codigo(&b, &q);
        for c in [&x, &y] {
            assert!(c.starts_with('C') && c.ends_with("-0001") && c.len() <= 20 && c.len() >= 16, "{c}");
        }
        assert_ne!(x, y);
        assert!(!precisa(&b.conn).unwrap());
        assert_eq!(previsto(&b.conn).unwrap().unwrap(), y.replace("-0001", "-0002"));
        let pessoa = gerar_para_pessoa(&b.conn).unwrap().unwrap();
        assert_eq!(pessoa, y.replace("-0001", "-0002"));
        trocar(&mut a, &mut b);
        for base in [&a, &b] {
            assert_eq!(codigo(base, &antiga), "L-700");
            assert!(codigos_repetidos(base).is_empty());
            for (c, id) in [(&x, &p), (&y, &q)] {
                assert_eq!(codigo(base, id), *c);
                assert_eq!(busca::pelo_codigo_exato(&base.conn, &c.replace('-', "")).unwrap()[0].id, *id);
            }
            assert!(distribuidor(&base.conn).unwrap().is_none());
        }
    }

    #[test]
    fn pec05_prefixo_apos_restaurar_e_registrar_de_novo() {
        let (a, u) = loja("A");
        let p = peca(&a, &u, "Original");
        let antigo = codigo(&a, &p);
        let prefixo = |s: &str| s.split('-').next().unwrap().to_owned();
        depois_de_restaurar(&a.conn).unwrap();
        let restaurado = codigo(&a, &peca(&a, &u, "Restaurada"));
        depois_de_registrar_caixa_novo(&a.conn, "antigo", "novo").unwrap();
        let novo = codigo(&a, &peca(&a, &u, "Novo"));
        for c in [&antigo, &restaurado, &novo] {
            assert!(c.ends_with("-0001"), "{c}");
        }
        assert_ne!(prefixo(&antigo), prefixo(&restaurado));
        assert_ne!(prefixo(&antigo), prefixo(&novo));
        assert_ne!(prefixo(&novo), prefixo(&restaurado));
        assert_eq!(codigo(&a, &p), antigo);
    }

    #[test]
    fn pec02_apagada_preserva_historico_sem_bloquear_etiqueta() {
        let (b, u) = loja("Teste");
        assumir(&b.conn).unwrap();
        let atual = peca(&b, &u, "Atual");
        let antiga = peca(&b, &u, "Histórico");
        let c = &b.conn;
        c.execute("UPDATE produto SET codigo_original='TESTE', marca='Teste', codigo=?1", [codigo(&b, &atual)])
            .unwrap();
        assert!(problema_da_peca(c, &atual).unwrap().is_some());
        assert_eq!(repetidos(c).unwrap().len(), 2);
        c.execute(
            "INSERT INTO produto_apagado (produto_id, em, por) VALUES (?1, ?2, ?3)",
            params![antiga, crate::tempo::agora(), u],
        )
        .unwrap();
        assert!(repetidos(c).unwrap().is_empty());
        assert_eq!(problema_da_peca(c, &atual).unwrap(), None);
    }

    #[test]
    fn pec02_codigos_do_historico_nao_bloqueiam_a_peca_atual() {
        let (b, u) = loja("Teste");
        assumir(&b.conn).unwrap();
        let atual = peca(&b, &u, "Atual");
        let antiga = peca(&b, &u, "Outra");
        let c = &b.conn;
        let cod = codigo(&b, &atual);
        c.execute(
            "INSERT INTO produto_codigo_antigo (codigo, produto_id, codigo_compacto, trocado_em)
                    VALUES (?1, ?2, ?1, ?3)",
            params![cod, antiga, crate::tempo::agora()],
        )
        .unwrap();
        c.execute(
            "INSERT INTO produto_apagado (produto_id, em, por) VALUES (?1, ?2, ?3)",
            params![antiga, crate::tempo::agora(), u],
        )
        .unwrap();
        assert_eq!(problema_da_peca(c, &atual).unwrap(), None);
    }

    #[test]
    fn pec02_barras_do_historico_nao_bloqueiam_a_peca_atual() {
        let (b, u) = loja("Teste");
        assumir(&b.conn).unwrap();
        let atual = peca(&b, &u, "Atual");
        let antiga = peca(&b, &u, "Outra");
        let c = &b.conn;
        c.execute(
            "INSERT INTO produto_apagado (produto_id, em, por) VALUES (?1, ?2, ?3)",
            params![antiga, crate::tempo::agora(), u],
        )
        .unwrap();
        c.execute("UPDATE produto SET codigo_barras='TESTE-02'", []).unwrap();
        assert_eq!(problema_da_peca(c, &atual).unwrap(), None);
    }

    fn temp(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("rustinho-faixas-{nome}-{}", tempo::novo_id()));
        std::fs::create_dir_all(&p).unwrap();
        p.join("rustinho.db")
    }

    fn erro_do_codigo(r: Resultado<String>) -> String {
        match r {
            Err(Erro::Validacao { campo: Some(c), mensagem }) if c == "codigo" => mensagem,
            outro => panic!("esperava erro no código, veio {outro:?}"),
        }
    }

    /// O código só de números escrito à mão vale em qualquer caixa: as faixas da versão anterior (as de outro caixa e as
    /// de antes de restaurar um backup) não prendem nenhum número. Só não vale o código atual ou antigo de outra peça.
    #[test]
    fn codigo_de_numeros_a_mao_nao_fica_preso_as_faixas_antigas() {
        let (mut a, u) = loja("Caixa 1");
        let mut b = caixa_novo("Caixa 2");
        faixa_antiga(&a, 1, 99_999);
        trocar(&mut a, &mut b);
        let faixas_de_b: i64 = b.conn.query_row("SELECT COUNT(*) FROM faixa_codigo", [], |l| l.get(0)).unwrap();
        assert_eq!(faixas_de_b, 1, "a faixa do Caixa 1 chegou ao Caixa 2");
        // Dentro da faixa do Caixa 1, e fora de todas.
        let p = peca_com(&b, &u, "Cruzeta do cardã", "4455").unwrap();
        peca_com(&b, &u, "Lona de freio", "250000").unwrap();
        // O próprio Caixa 1, depois de restaurar um backup.
        depois_de_restaurar(&a.conn).unwrap();
        peca_com(&a, &u, "Tambor de freio", "4456").unwrap();
        // O que é de outra peça continua recusado: o atual e o antigo.
        assert!(erro_do_codigo(peca_com(&b, &u, "Outra", "4455")).contains("já é da peça"));
        produtos::trocar_codigo(&b.conn, &b.dispositivo, &u, &p).unwrap();
        assert!(erro_do_codigo(peca_com(&b, &u, "Outra", "4455")).contains("já foi da peça"));
        // O caixa copiado continua sem aceitar número.
        config::gravar(&b.conn, "codigos_bloqueio", BLOQUEIO_COPIA).unwrap();
        assert!(erro_do_codigo(peca_com(&b, &u, "Outra", "4457")).contains("outro computador"));
    }

    /// Um caixa ainda na versão anterior dá números da faixa dele e não troca dados com este (as estruturas do banco são
    /// diferentes: `sync::mesma_estrutura`). Quando ele é atualizado, o mesmo número pode estar em duas peças: cada uma
    /// continua com o estoque e as vendas dela, e o gerente resolve em Duplicatas.
    #[test]
    fn numero_repetido_por_um_caixa_da_versao_anterior_vai_para_duplicatas() {
        let (mut a, u) = loja("Caixa 1");
        let mut b = caixa_novo("Caixa 2");
        faixa_antiga(&a, 1, 99_999);
        trocar(&mut a, &mut b);
        let com_estoque = |b: &Banco, nome: &str, estoque: &str| {
            let mut f = produtos::ficha_nova(&b.conn).unwrap();
            f.nome = nome.into();
            f.codigo = "4455".into();
            f.custo = "10".into();
            f.precos[0].preco = "20,00".into();
            f.precos[0].lucro = String::new();
            f.estoque_inicial = estoque.into();
            produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap()
        };
        // Sem trocar dados: o 4455 da faixa do Caixa 1, e o mesmo número escrito à mão no Caixa 2.
        let da_faixa = com_estoque(&a, "Cruzeta do cardã", "5");
        let a_mao = com_estoque(&b, "Lona de freio", "8");
        let venda = vender(&b, &u, &[&a_mao]);
        let conferir = |banco: &Banco, codigo_da_lona: &str| {
            let c = &banco.conn;
            for (id, nome, cod, saldo) in
                [(&da_faixa, "Cruzeta do cardã", "4455", 5000), (&a_mao, "Lona de freio", codigo_da_lona, 7000)]
            {
                let gravado: (String, String) = c
                    .query_row("SELECT nome, codigo FROM produto WHERE id = ?1", [id], |l| Ok((l.get(0)?, l.get(1)?)))
                    .unwrap();
                assert_eq!(gravado, (nome.to_string(), cod.to_string()));
                assert_eq!(crate::estoque::saldo(c, id).unwrap(), saldo, "{nome}");
            }
            let vendida: String =
                c.query_row("SELECT produto_id FROM venda_item WHERE venda_id = ?1", [&venda], |l| l.get(0)).unwrap();
            assert_eq!(vendida, a_mao);
            let grupos = repetidos(c).unwrap();
            assert_eq!(grupos.len(), 1);
            assert_eq!(
                (grupos[0].tipo.as_str(), grupos[0].codigo.as_str(), grupos[0].pecas.len()),
                ("interno", "4455", 2)
            );
            assert!(crate::avisos::do_dia(c).unwrap().iter().any(|x| x.id == "codigos"), "o Início chama o gerente");
            // O leitor mostra as duas e pergunta qual é.
            assert_eq!(busca::pelo_codigo_exato(c, "4455").unwrap().len(), 2);
        };
        // O Caixa 1 é atualizado e os dois voltam a trocar dados.
        trocar(&mut a, &mut b);
        for banco in [&a, &b] {
            conferir(banco, "4455");
            for id in [&da_faixa, &a_mao] {
                assert!(etiquetas::etiqueta(&banco.conn, id).unwrap().bloqueio.contains("também é da peça"));
            }
        }
        // "Dar código novo" a uma delas: nada mais muda, e a etiqueta velha ainda acha as duas.
        let novo = produtos::trocar_codigo(&a.conn, &a.dispositivo, &u, &a_mao).unwrap();
        trocar(&mut a, &mut b);
        for banco in [&a, &b] {
            conferir(banco, &novo);
            assert!(etiquetas::etiqueta(&banco.conn, &a_mao).unwrap().bloqueio.is_empty());
        }
    }

    /// a) Dois caixas sem rede cadastram peças; um terceiro entrou na loja e
    /// caiu da rede antes de receber a faixa. Depois da troca, os três têm as
    /// mesmas peças com os mesmos códigos, nenhum código repetido, e nenhum
    /// código que já existia mudou.
    #[test]
    fn a_dois_caixas_sem_rede_criam_pecas() {
        let (mut a, u) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        pedir_faixa(&mut b, &mut a);
        assert!(minhas(&a).is_empty() && minhas(&b).is_empty());
        // Sem rede: cada um cadastra 30 peças.
        let mut de_a = Vec::new();
        let mut de_b = Vec::new();
        for i in 0..30 {
            de_a.push(peca(&a, &u, &format!("Peça A{i}")));
            de_b.push(peca(&b, &u, &format!("Peça B{i}")));
        }
        let codigos_a: Vec<String> = de_a.iter().map(|id| codigo(&a, id)).collect();
        let codigos_b: Vec<String> = de_b.iter().map(|id| codigo(&b, id)).collect();
        for (idx, (x, y)) in codigos_a.iter().zip(&codigos_b).enumerate() {
            let final_esperado = format!("-{:04}", idx + 1);
            assert!(x.ends_with(&final_esperado) && y.ends_with(&final_esperado));
            assert_ne!(x, y);
        }
        let mut c = caixa_novo("Caixa C");
        receber(&mut c, &a);
        let f = produtos::ficha_nova(&c.conn).unwrap();
        assert!(f.codigo.is_empty() && f.codigo_aviso.is_empty());
        let de_c: Vec<_> = (0..3).map(|i| peca(&c, &u, &format!("Peça C{i}"))).collect();
        assert_eq!(codigo(&c, &de_c[0]), f.codigo_previsto);
        let antes: Vec<_> = de_c.iter().map(|id| codigo(&c, id)).collect();
        // A rede volta: todos trocam com todos.
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut c);
        pedir_faixa(&mut c, &mut a);
        trocar(&mut b, &mut c);
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut c);

        // Convergem: as mesmas peças, com os mesmos códigos, nos três.
        let ta = todas(&a);
        assert_eq!(ta.len(), 63);
        assert_eq!(ta, todas(&b));
        assert_eq!(ta, todas(&c));
        // Nenhum repetido, nenhum a definir, os de antes iguais.
        for x in [&a, &b, &c] {
            assert!(codigos_repetidos(x).is_empty());
            assert!(repetidos(&x.conn).unwrap().is_empty());
            assert_eq!(de_a.iter().map(|id| codigo(x, id)).collect::<Vec<_>>(), codigos_a);
            assert_eq!(de_b.iter().map(|id| codigo(x, id)).collect::<Vec<_>>(), codigos_b);
        }
        let codigos_c: Vec<String> = de_c.iter().map(|id| codigo(&a, id)).collect();
        assert_eq!(codigos_c, antes);
    }

    /// b) Um computador novo entra numa loja com milhares de peças.
    #[test]
    fn b_computador_novo_entra_numa_loja_com_milhares_de_pecas() {
        let (mut a, u) = loja("Caixa A");
        {
            let tx = a.conn.unchecked_transaction().unwrap();
            for i in 0..3000 {
                let mut f = produtos::ficha_nova(&tx).unwrap();
                f.nome = format!("Peça {i}");
                f.custo = "10".into();
                produtos::salvar(&tx, &a.dispositivo, &u, &f).unwrap();
            }
            tx.commit().unwrap();
        }
        assert!(previsto(&a.conn).unwrap().unwrap().ends_with("-3001"));
        let mut n = caixa_novo("Computador novo");
        receber(&mut n, &a);
        let p = peca(&n, &u, "Sem comunicação");
        assert!(codigo(&n, &p).ends_with("-0001"));
        assert!(problema_da_peca(&n.conn, &p).unwrap().is_none());
        assert!(etiquetas::etiqueta(&n.conn, &p).unwrap().bloqueio.is_empty());
        pedir_faixa(&mut n, &mut a);
        assert!(minhas(&n).is_empty());
        let q = peca(&n, &u, "Feita depois");
        assert!(codigo(&n, &q).ends_with("-0002"));
        assert!(etiquetas::etiqueta(&n.conn, &q).unwrap().bloqueio.is_empty());
        receber(&mut a, &n);
        assert_eq!(todas(&a), todas(&n));
        assert_eq!(todas(&a).len(), 3002);
        assert!(codigos_repetidos(&a).is_empty());
        // O inventário ficou guardado quando a loja começou.
        let inv: Inventario =
            serde_json::from_str(&config::ler(&a.conn, "codigos_inventario").unwrap().unwrap()).unwrap();
        assert_eq!(inv.pecas, 0);
        assert_eq!(inventario(&a.conn).unwrap().maior, 0);
    }

    /// c) Caixa sem rede quase acaba a faixa, e depois acaba (faixas de 100
    /// números neste teste). Nada sai da faixa, nada repete; quando a rede
    /// volta, ele recebe outra faixa e as peças a definir ganham código.
    #[test]
    fn c_caixa_sem_rede_esgota_a_faixa() {
        let (mut a, u) = loja_com("A", 100);
        let mut b = caixa_novo("B");
        receber(&mut b, &a);
        let g = geracao(&b.conn).unwrap();
        config::gravar(&b.conn, "codigos_sequencia", &format!("{g}|999997")).unwrap();
        let x = codigo(&b, &peca(&b, &u, "Penúltimo"));
        let y = codigo(&b, &peca(&b, &u, "Último"));
        let z = codigo(&b, &peca(&b, &u, "Próximo"));
        assert!(x.ends_with("-999998") && y.ends_with("-999999") && z.ends_with("-0001"));
        assert_ne!(&y[..13], &z[..13]);
        for i in 0..105 {
            for base in [&a, &b] {
                peca(base, &u, &format!("P{i}"));
            }
        }
        trocar(&mut a, &mut b);
        assert_eq!(todas(&a), todas(&b));
        assert_eq!(todas(&a).len(), 213);
        assert!(codigos_repetidos(&a).is_empty() && !precisa(&b.conn).unwrap());
    }

    /// e) Duas lojas que já tinham os mesmos códigos passam a trocar dados.
    /// Nenhuma peça é renumerada; a repetição aparece para o gerente; os dois
    /// continuam dando códigos sem criar repetição nova.
    #[test]
    fn e_dois_caixas_com_codigos_que_ja_coincidiam() {
        let (mut a, ua) = loja("Caixa A");
        let (mut b, ub) = loja("Caixa B");
        // Reproduzir duas lojas que usavam a primeira faixa numérica.
        faixa_antiga(&a, 1, 99_999);
        faixa_antiga(&b, 1, 99_999);
        let de_a: Vec<_> = (1..=5).map(|i| peca_com(&a, &ua, &format!("A{i}"), &i.to_string()).unwrap()).collect();
        let de_b: Vec<_> = (1..=5).map(|i| peca_com(&b, &ub, &format!("B{i}"), &i.to_string()).unwrap()).collect();
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut b);
        assert_eq!(todas(&a), todas(&b));
        for x in [&a, &b] {
            // Códigos de antes ficaram como estavam.
            assert_eq!(de_a.iter().map(|id| codigo(x, id)).collect::<Vec<_>>(), ["1", "2", "3", "4", "5"]);
            assert_eq!(de_b.iter().map(|id| codigo(x, id)).collect::<Vec<_>>(), ["1", "2", "3", "4", "5"]);
            let r = repetidos(&x.conn).unwrap();
            assert_eq!(r.len(), 5);
            assert!(r.iter().all(|g| g.pecas.len() == 2 && g.tipo == "interno"));
            assert_eq!(para_ver(&x.conn).unwrap(), 5, "as faixas antigas não entram na conta");
        }
        let (mut dono, mut outro, u_dono, u_outro) = (a, b, ua, ub);
        let n1 = peca(&dono, &u_dono, "Nova A");
        let n2 = peca(&outro, &u_outro, "Nova B");
        assert_ne!(codigo(&dono, &n1), codigo(&outro, &n2));
        trocar(&mut dono, &mut outro);
        assert_eq!(todas(&dono), todas(&outro));
        assert_eq!(codigos_repetidos(&dono), ["1", "2", "3", "4", "5"], "nenhuma repetição nova");
        // A peça repetida continua podendo ser alterada sem trocar o código.
        let mut f = produtos::ficha(&dono.conn, &de_a[2]).unwrap();
        assert!(f.codigo_aviso.contains("também é da peça"), "{}", f.codigo_aviso);
        f.observacoes = "conferida".into();
        produtos::salvar(&dono.conn, &dono.dispositivo, &u_dono, &f).unwrap();
        assert_eq!(codigo(&dono, &de_a[2]), "3");
        // Escrever um código repetido à mão não passa.
        assert!(erro_do_codigo(peca_com(&dono, &u_dono, "X", "3")).contains("já é da peça"));
        // Busca exata: as duas; nenhuma é escolhida sozinha (veja `f_...`).
        assert_eq!(busca::pelo_codigo_exato(&dono.conn, "3").unwrap().len(), 2);
    }

    /// f) Busca, leitor, etiquetas e venda diante de uma colisão: código
    /// atual repetido, código antigo de uma igual ao atual de outra, e código
    /// de barras repetido. Nenhuma peça é escolhida sozinha.
    #[test]
    fn f_busca_leitor_etiqueta_e_venda_com_colisao() {
        let (mut a, ua) = loja("Caixa A");
        let (b, ub) = loja("Caixa B");
        let p = peca_com(&a, &ua, "Filtro de óleo", "1").unwrap();
        let q = peca_com(&b, &ub, "Pastilha de freio", "1").unwrap();
        receber(&mut a, &b);
        assert_eq!((codigo(&a, &p), codigo(&a, &q)), ("1".into(), "1".into()));
        // Leitor: as duas, nunca uma só.
        let achou = busca::pelo_codigo_exato(&a.conn, "1").unwrap();
        let mut ids: Vec<&str> = achou.iter().map(|x| x.id.as_str()).collect();
        ids.sort();
        let mut esperado = vec![p.as_str(), q.as_str()];
        esperado.sort();
        assert_eq!(ids, esperado);
        // Etiqueta: não sai para nenhuma das duas.
        for id in [&p, &q] {
            let e = etiquetas::etiqueta(&a.conn, id).unwrap();
            assert!(e.bloqueio.contains("também é da peça"), "{}", e.bloqueio);
            let pedido = etiquetas::Pedido {
                itens: vec![etiquetas::Item { produto_id: id.clone(), quantidade: 1, ..Default::default() }],
                modelo: String::new(),
                inicio: 1,
                barras: true,
                loja: false,
                ajuste_x: 0,
                ajuste_y: 0,
            };
            assert!(etiquetas::montar(&a.conn, &pedido).is_err(), "impressão recusada");
        }
        // O gerente resolve trocando o código de uma (controlado, à mão):
        // o código antigo fica guardado e o leitor continua perguntando.
        // (Duas lojas juntadas: a configuração da outra loja trocou quem
        // distribui; o gerente escolhe este caixa, que confirma os códigos
        // com letras.)
        assumir(&a.conn).unwrap();
        let mut f = produtos::ficha(&a.conn, &q).unwrap();
        f.codigo = "PF-1".into();
        produtos::salvar(&a.conn, &a.dispositivo, &ua, &f).unwrap();
        assert_eq!(busca::pelo_codigo_exato(&a.conn, "1").unwrap().len(), 2, "etiqueta velha da pastilha");
        assert_eq!(busca::pelo_codigo_exato(&a.conn, "PF-1").unwrap().len(), 1);
        let r = repetidos(&a.conn).unwrap();
        assert_eq!(r.len(), 1);
        assert!(r[0].pecas.iter().any(|x| x.id == q && x.antigo));
        assert!(etiquetas::etiqueta(&a.conn, &q).unwrap().bloqueio.is_empty(), "o código novo da pastilha é só dela");
        assert!(etiquetas::etiqueta(&a.conn, &p).unwrap().bloqueio.contains("já foi da peça"));
        // O código antigo nunca vai para outra peça.
        assert!(erro_do_codigo(peca_com(&a, &ua, "Outra", "1")).contains("já é da peça"));
        let mut g = produtos::ficha(&a.conn, &p).unwrap();
        g.codigo = "FO-1".into();
        produtos::salvar(&a.conn, &a.dispositivo, &ua, &g).unwrap();
        assert!(erro_do_codigo(peca_com(&a, &ua, "Outra", "1")).contains("já foi da peça"));
        // O gerador também não volta a dar o 1 (nem os antigos): a faixa 1 a
        // 99.999 está cruzada com a da outra loja. (Se este caixa não ficou
        // como distribuidor, a peça fica a definir.)
        let nova = peca(&a, &ua, "Nova");
        let c = codigo(&a, &nova);
        assert!(c.starts_with('C') && c.ends_with("-0001"));

        // Código de barras repetido (duas lojas cadastraram a mesma peça).
        a.conn.execute("UPDATE produto SET codigo_barras = '7891234567895' WHERE id IN (?1, ?2)", [&p, &nova]).unwrap();
        assert!(etiquetas::etiqueta(&a.conn, &p).unwrap().bloqueio.contains("código de barras"));
        assert!(repetidos(&a.conn).unwrap().iter().any(|g| g.tipo == "barras" && g.pecas.len() == 2));

        // Venda: a peça entra pelo id escolhido; o item guarda o código dela.
        crate::caixa::abrir(&a.conn, &a.dispositivo, &ua, "Caixa A", "0").unwrap();
        let e = crate::vendas::VendaEntrada {
            itens: vec![
                crate::vendas::ItemEntrada { produto_id: p.clone(), quantidade: "1".into(), ..Default::default() },
                crate::vendas::ItemEntrada { produto_id: q.clone(), quantidade: "1".into(), ..Default::default() },
            ],
            tabela: 1,
            pagamentos: vec![crate::vendas::PagamentoEntrada {
                forma: "dinheiro".into(),
                valor: "100".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let venda = crate::vendas::concluir(&a.conn, &a.dispositivo, &ua, &e).unwrap();
        let mut c =
            a.conn.prepare("SELECT produto_id, codigo FROM venda_item WHERE venda_id = ?1 ORDER BY codigo").unwrap();
        let itens: Vec<(String, String)> =
            c.query_map([&venda], |l| Ok((l.get(0)?, l.get(1)?))).unwrap().collect::<Result<_, _>>().unwrap();
        assert_eq!(itens, vec![(p.clone(), "FO-1".to_string()), (q.clone(), "PF-1".to_string())]);
    }

    /// Banco de uma versão de antes das faixas, com códigos repetidos, acima
    /// de 99.999, com letras e com zero na frente: a conversão confere tudo,
    /// não renumera nada e a primeira faixa cobre o maior código que existe.
    #[test]
    fn migracao_com_codigos_repetidos_e_acima_de_99999_sem_renumerar() {
        // 010 (T002): a maquinaria de estruturas antigas, que a Beta recusa (a recusa tem os testes dela).
        let _antigas = crate::dados::banco::estruturas_antigas_neste_teste();
        let caminho = temp("migracao");
        {
            let mut conn = rusqlite::Connection::open(&caminho).unwrap();
            crate::banco::registrar_funcoes(&conn).unwrap();
            crate::banco::migrar_ate(&mut conn, 12).unwrap();
            conn.execute(
                "INSERT INTO usuario (id, nome, senha_hash, criado_em, atualizado_em, dispositivo, gerente)
                 VALUES ('u1', 'Ana', 'x', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'velho', 1)",
                [],
            )
            .unwrap();
            for (id, codigo, nome) in [
                ("p1", "7", "Filtro A"),
                ("p2", "7", "Filtro B"),
                ("p3", "150000", "Correia"),
                ("p4", "A-12", "Vela"),
                ("p5", "007", "Junta"),
                ("p6", "12", "Pastilha"),
                ("p7", "1234567890", "Óleo"),
            ] {
                conn.execute(
                    "INSERT INTO produto (id, codigo, nome, busca, codigos, criado_em, atualizado_em, dispositivo)
                     VALUES (?1, ?2, ?3, lower(?3) || ' ' || lower(?2), ' ' || lower(replace(?2, '-', '')) || ' ',
                             '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'velho')",
                    [id, codigo, nome],
                )
                .unwrap();
            }
        }
        let mut a = Banco::abrir(&caminho).unwrap();
        // Banco de antes da conferência do computador: nenhum código novo, e
        // a primeira faixa só sai depois de o gerente confirmar o computador.
        assert_eq!(bloqueio(&a.conn).unwrap().as_deref(), Some(BLOQUEIO_SEM_REGISTRO));
        assert_eq!(gerar_para_peca(&a.conn).unwrap(), None);
        assert!(config::ler(&a.conn, "codigos_inventario").unwrap().is_none());
        confirmar_computador(&a.conn, crate::computador::atual().as_deref()).unwrap();
        manter(&mut a.conn).unwrap();
        // Conferiu antes de dar a primeira faixa.
        let inv: Inventario =
            serde_json::from_str(&config::ler(&a.conn, "codigos_inventario").unwrap().unwrap()).unwrap();
        assert_eq!(inv.pecas, 7);
        assert_eq!((inv.repetidos, inv.pecas_repetidas), (1, 2));
        assert_eq!(inv.de_numeros, 4);
        assert_eq!((inv.limite, inv.ate_limite, inv.acima_do_limite), (99_999, 3, 1));
        assert_eq!(inv.exemplos_acima, ["150000"]);
        assert_eq!(inv.fora_do_padrao, 2);
        assert_eq!(inv.com_letras, 1);
        assert_eq!(inv.maior, 150_000);
        assert_eq!(inv.exemplos_repetidos, ["7"]);
        assert!(!sou_distribuidor(&a.conn).unwrap());
        // Nada renumerado.
        let antes = [
            ("p1", "7"),
            ("p2", "7"),
            ("p3", "150000"),
            ("p4", "A-12"),
            ("p5", "007"),
            ("p6", "12"),
            ("p7", "1234567890"),
        ];
        let ver = |b: &Banco| -> Vec<(String, String)> {
            antes.iter().map(|(id, _)| (id.to_string(), codigo(b, id))).collect()
        };
        let esperado: Vec<(String, String)> = antes.iter().map(|(i, c)| (i.to_string(), c.to_string())).collect();
        assert_eq!(ver(&a), esperado);
        assert_eq!(repetidos(&a.conn).unwrap().len(), 1);
        // Os códigos com letras (e os outros) de antes valem como confirmados.
        let esperando_n: i64 =
            a.conn.query_row("SELECT COUNT(*) FROM produto WHERE codigo_validado = 0", [], |l| l.get(0)).unwrap();
        assert_eq!(esperando_n, 0);
        assert_eq!(busca::pelo_codigo_exato(&a.conn, "A-12").unwrap().len(), 1);
        assert!(etiquetas::etiqueta(&a.conn, "p4").unwrap().bloqueio.is_empty());
        // A próxima peça vai depois do maior código da faixa.
        let u = "u1";
        let nova = peca(&a, u, "Nova");
        assert!(codigo(&a, &nova).ends_with("-0001"));
        // Peça repetida pode ser alterada sem mudar o código.
        let mut f = produtos::ficha(&a.conn, "p1").unwrap();
        f.custo = "12".into();
        f.precos[0].preco = "25,00".into();
        produtos::salvar(&a.conn, &a.dispositivo, u, &f).unwrap();
        assert_eq!(codigo(&a, "p1"), "7");
        // Outro caixa entra: a faixa dele não tem nenhum código que já existe.
        let mut b = caixa_novo("Caixa B");
        pedir_faixa(&mut b, &mut a);
        assert!(minhas(&b).is_empty());
        assert_eq!(ver(&b), esperado, "o outro caixa recebe os mesmos códigos");
        // Abrir de novo não muda nada.
        drop(a);
        let a = Banco::abrir(&caminho).unwrap();
        assert_eq!(ver(&a), esperado);
        assert!(minhas(&a).is_empty());
    }

    /// Pedidos de faixa ao mesmo tempo (várias conexões no mesmo banco do
    /// distribuidor, como os atendimentos da rede), junto com o distribuidor
    /// criando peças e a própria faixa: nenhuma faixa se cruza.
    #[test]
    fn reserva_concorrente() {
        let caminho = temp("concorrente");
        let a = Banco::abrir(&caminho).unwrap();
        let u = configurar(&a, "Caixa A", 100);
        drop(a);
        let mut tarefas = Vec::new();
        for t in 0..8 {
            // Aberto antes de os outros gravarem sem parar: a prova é da reserva, e não da espera de 5 s da abertura.
            let b = Banco::abrir(&caminho).unwrap();
            b.conn.busy_timeout(Duration::from_secs(30)).unwrap();
            let pessoa = u.clone();
            tarefas.push(move || {
                for i in 0..32 {
                    let tx = b.conn.unchecked_transaction().unwrap();
                    tx.execute("UPDATE config SET valor=valor WHERE chave='codigos_geracao'", []).unwrap();
                    let mut f = produtos::ficha_nova(&tx).unwrap();
                    f.nome = format!("P{t} {i}");
                    f.custo = "10".into();
                    produtos::salvar(&tx, &b.dispositivo, &pessoa, &f).unwrap();
                    tx.commit().unwrap();
                }
            });
        }
        let tarefas: Vec<_> = tarefas.into_iter().map(std::thread::spawn).collect();
        for t in tarefas {
            t.join().unwrap();
        }
        let a = Banco::abrir(&caminho).unwrap();
        assert!(faixas(&a.conn).unwrap().is_empty());
        assert_eq!(todas(&a).len(), 256);
        assert!(codigos_repetidos(&a).is_empty());
        assert!(previsto(&a.conn).unwrap().unwrap().ends_with("-0257"));
    }

    /// Com o Rustinho aberto, a peça com código a definir recebe o código sozinha, mesmo com a troca de dados desligada:
    /// quem cuida disso é a tarefa de fundo da troca, a cada poucos segundos.
    #[test]
    fn com_o_rustinho_aberto_o_codigo_que_faltava_sai_sozinho() {
        let caminho = temp("sozinho");
        let b = Banco::abrir(&caminho).unwrap();
        let u = configurar(&b, "Caixa A", 0);
        config::gravar(&b.conn, "codigos_bloqueio", BLOQUEIO_COPIA).unwrap();
        let p = peca(&b, &u, "Sem código");
        assert_eq!(codigo(&b, &p), "");
        b.conn.execute("DELETE FROM config WHERE chave = 'codigos_bloqueio'", []).unwrap();
        let mut motor = crate::sync::Motor::iniciar(caminho, 0, 0);
        let limite = Instant::now() + Duration::from_secs(60);
        while codigo(&b, &p).is_empty() && Instant::now() < limite {
            std::thread::sleep(Duration::from_millis(100));
        }
        motor.encerrar(Duration::from_secs(45));
        assert!(codigo(&b, &p).ends_with("-0001"));
    }

    /// Tentativas de usar uma faixa já usada: o distribuidor que volta para
    /// trás (cópia antiga do banco por cima), com e sem o arquivo ao lado do
    /// banco.
    #[test]
    fn faixa_ja_usada_nao_volta() {
        let caminho = temp("ja-usada");
        let mut a = Banco::abrir(&caminho).unwrap();
        let u = configurar(&a, "Caixa A", 0);
        let copia = caminho.with_file_name("copia.db");
        a.conn.backup(rusqlite::MAIN_DB, &copia, None).unwrap();
        let mut b = caixa_novo("Caixa B");
        pedir_faixa(&mut b, &mut a);
        let antes = geracao(&a.conn).unwrap();
        peca(&a, &u, "Após a cópia");
        b.conn
            .execute(
                "INSERT INTO faixa_codigo(inicio,fim,dispositivo,geracao,distribuidor,criado_em)
                    VALUES(100000,199999,?1,?2,?1,'2026-10-16')",
                params![b.dispositivo, geracao(&b.conn).unwrap()],
            )
            .unwrap();
        let pb = peca(&b, &u, "De B");
        assert!(codigo(&b, &pb).ends_with("-0001"));

        // 1. A volta para trás: a cópia de antes de dar a faixa de B, por cima.
        drop(a);
        for fim in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{fim}", caminho.display()));
        }
        std::fs::copy(&copia, &caminho).unwrap();
        let mut a = Banco::abrir(&caminho).unwrap();
        assert!(faixas(&a.conn).unwrap().iter().all(|f| f.dispositivo != b.dispositivo), "a cópia não tem a de B");
        let mut c = caixa_novo("Caixa C");
        pedir_faixa(&mut c, &mut a);
        assert_ne!(antes, geracao(&a.conn).unwrap());

        // 2. A mesma cópia antiga em outro lugar, sem o arquivo: geração nova e
        // o distribuidor pula 20 faixas (não sabe até onde já deu).
        drop(a);
        let outro = temp("ja-usada-outro-lugar");
        std::fs::copy(&copia, &outro).unwrap();
        let mut a2 = Banco::abrir(&outro).unwrap();
        assert_ne!(antes, geracao(&a2.conn).unwrap());
        let mut d = caixa_novo("Caixa D");
        pedir_faixa(&mut d, &mut a2);
        assert_ne!(previsto(&d.conn).unwrap(), previsto(&a2.conn).unwrap());
        assert!(faixas(&a2.conn).unwrap().iter().all(|f| f.fim < 100_000 || f.inicio > 299_999), "nada cruza B e C");
    }

    // -----------------------------------------------------------------------
    // Cópia do banco para outro computador (identidade do computador).
    // -----------------------------------------------------------------------

    fn copiar_pasta(de: &std::path::Path, para: &std::path::Path) {
        std::fs::create_dir_all(para).unwrap();
        for e in std::fs::read_dir(de).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                std::fs::copy(e.path(), para.join(e.file_name())).unwrap();
            }
        }
    }

    fn esvaziar_pasta(p: &std::path::Path) {
        for e in std::fs::read_dir(p).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                std::fs::remove_file(e.path()).unwrap();
            }
        }
    }

    fn pasta_de(caminho: &std::path::Path) -> PathBuf {
        caminho.parent().unwrap().to_path_buf()
    }

    fn eu_pc(nome: &str) -> String {
        crate::computador::impressao(nome)
    }

    /// g) O banco e o arquivo `rustinho.db.codigos` são copiados para outro
    /// computador e ficam no mesmo caminho, com o mesmo identificador de
    /// caixa e a mesma geração de códigos. Só a identidade do computador
    /// mostra que é uma cópia: o caixa copiado não dá código nenhum (as
    /// peças ficam com código a definir), não distribui faixa, não aceita
    /// código só de números nem troca dados, e continua assim depois de
    /// fechar e abrir.
    #[test]
    fn g_banco_copiado_com_o_arquivo_dos_codigos_para_outro_computador_nao_da_codigo() {
        let caminho = temp("copia-integral");
        let pasta = pasta_de(&caminho);
        let (u, g_a, d_a);
        {
            let a = Banco::abrir_em(&caminho, Some("pc-a")).unwrap();
            u = configurar(&a, "Caixa A", 0);
            let p1 = peca(&a, &u, "Filtro");
            assert!(codigo(&a, &p1).ends_with("-0001"));
            assert_eq!(bloqueio(&a.conn).unwrap(), None);
            g_a = geracao(&a.conn).unwrap();
            d_a = a.dispositivo.clone();
        }
        assert!(std::path::Path::new(&format!("{}.codigos", caminho.display())).exists());
        // A pasta inteira vai para o outro computador.
        let levada = pasta_de(&temp("copia-integral-levada"));
        copiar_pasta(&pasta, &levada);

        // O caixa de sempre continua a dar códigos (o outro computador não vê).
        {
            let a = Banco::abrir_em(&caminho, Some("pc-a")).unwrap();
            assert_eq!(bloqueio(&a.conn).unwrap(), None);
            assert_eq!(geracao(&a.conn).unwrap(), g_a);
            let p2 = peca(&a, &u, "Vela");
            assert!(codigo(&a, &p2).ends_with("-0002"));
        }

        // No outro computador, a cópia está no mesmo caminho.
        esvaziar_pasta(&pasta);
        copiar_pasta(&levada, &pasta);
        let b = Banco::abrir_em(&caminho, Some("pc-b")).unwrap();
        assert_eq!(b.dispositivo, d_a, "a cópia tem o mesmo identificador de caixa");
        assert_eq!(geracao(&b.conn).unwrap(), g_a, "e a mesma geração de códigos (o arquivo ao lado bate)");
        assert_eq!(bloqueio(&b.conn).unwrap().as_deref(), Some(BLOQUEIO_COPIA));
        assert!(copia_detectada(&b.conn).unwrap());
        // Nada de código: nem da faixa que a cópia herdou. E nenhuma faixa
        // nova é criada para si enquanto bloqueado.
        let faixas_antes = faixas(&b.conn).unwrap().len();
        assert_eq!(gerar_para_peca(&b.conn).unwrap(), None);
        assert_eq!(previsto(&b.conn).unwrap(), None);
        assert!(!precisa(&b.conn).unwrap(), "não pede faixa");
        let nova = peca(&b, &u, "Correia");
        assert_eq!(codigo(&b, &nova), "", "fica com código a definir");
        let mut b = b;
        assert_eq!(manter(&mut b.conn).unwrap(), 0);
        assert_eq!(codigo(&b, &nova), "");
        assert_eq!(faixas(&b.conn).unwrap().len(), faixas_antes, "bloqueado não cria faixa");
        // Código só de números, nem o que seria o próximo da faixa herdada.
        let erro = erro_do_codigo(peca_com(&b, &u, "À mão", "2"));
        assert!(erro.contains("vieram de outro computador"), "{erro}");
        // Não distribui faixa (esta cópia era o distribuidor).
        assert!(!sou_distribuidor(&b.conn).unwrap());
        let r = distribuir_dentro(&b.conn, "outro-caixa", "g", "Caixa X", &[]);
        assert!(matches!(r, Err(Erro::Validacao { .. })), "{r:?}");
        let r = assumir(&b.conn);
        assert!(r.is_err());
        // A ficha da peça nova explica.
        let ficha = produtos::ficha_nova(&b.conn).unwrap();
        assert!(ficha.codigo_aviso.contains("outro computador"), "{}", ficha.codigo_aviso);
        // O gerente vê o bloqueio.
        let sit = situacao(&b.conn).unwrap();
        assert_eq!(sit["bloqueio"]["motivo"], "copia");
        assert_eq!(sit["bloqueio"]["podeRegistrar"], true);
        assert_eq!(sit["bloqueio"]["podeConfirmar"], false);
        // Não troca dados: a troca de dados recusa antes de abrir a rede.
        let r = crate::sync::puxar(&caminho, "127.0.0.1:9", 0);
        // T006b: pela recusa da cópia (e não por outra, como a falta de aprovação na loja).
        assert!(matches!(&r, Err(e) if e.to_string() == texto_do_bloqueio(BLOQUEIO_COPIA)), "{r:?}");
        // Fechou e abriu de novo: continua bloqueado (fica gravado).
        drop(b);
        let b = Banco::abrir_em(&caminho, Some("pc-b")).unwrap();
        assert_eq!(bloqueio(&b.conn).unwrap().as_deref(), Some(BLOQUEIO_COPIA));
        assert_eq!(gerar_para_peca(&b.conn).unwrap(), None);
    }

    /// g) Identidade diferente, ausente ou nunca registrada: o caixa não dá
    /// código; só o registro explícito libera (e só se o computador sabe
    /// dizer quem é). Voltar ao computador de origem não desfaz sozinho o
    /// bloqueio de uma cópia.
    #[test]
    fn g_identidade_divergente_ou_nao_confirmada_bloqueia_e_so_o_registro_libera() {
        let caminho = temp("identidade");
        {
            let a = Banco::abrir_em(&caminho, Some("pc-a")).unwrap();
            configurar(&a, "Caixa A", 0);
            assert_eq!(config::ler(&a.conn, "computador_id").unwrap(), Some(eu_pc("pc-a")));
            // Só a impressão digital fica no banco, nunca o identificador.
            assert!(!config::ler(&a.conn, "computador_id").unwrap().unwrap().contains("pc-a"));
        }
        // O sistema não informa a identidade: não dá para confirmar.
        {
            let a = Banco::abrir_em(&caminho, None).unwrap();
            assert_eq!(bloqueio(&a.conn).unwrap().as_deref(), Some(BLOQUEIO_SEM_IDENTIDADE));
            assert_eq!(gerar_para_peca(&a.conn).unwrap(), None);
            assert!(registrar_caixa_novo(&a.conn, None, None).is_err());
            assert!(confirmar_computador(&a.conn, None).is_err());
            // Sem identidade a troca de dados não é recusada (não há prova de cópia).
            assert!(!copia_detectada(&a.conn).unwrap());
        }
        // O computador de sempre voltou a informar: o bloqueio por falta de
        // identidade passa sozinho.
        {
            let a = Banco::abrir_em(&caminho, Some("pc-a")).unwrap();
            assert_eq!(bloqueio(&a.conn).unwrap(), None);
            assert!(gerar_para_peca(&a.conn).unwrap().is_some());
            // Sem bloqueio, não há o que registrar.
            assert!(registrar_caixa_novo(&a.conn, Some(&eu_pc("pc-a")), None).is_err());
        }
        // Outro computador: cópia. Sem identidade depois, continua cópia.
        {
            let a = Banco::abrir_em(&caminho, Some("pc-b")).unwrap();
            assert_eq!(bloqueio(&a.conn).unwrap().as_deref(), Some(BLOQUEIO_COPIA));
        }
        {
            let a = Banco::abrir_em(&caminho, None).unwrap();
            assert_eq!(bloqueio(&a.conn).unwrap().as_deref(), Some(BLOQUEIO_COPIA));
        }
        // O banco voltar ao computador de origem não libera sozinho.
        {
            let a = Banco::abrir_em(&caminho, Some("pc-a")).unwrap();
            assert_eq!(bloqueio(&a.conn).unwrap().as_deref(), Some(BLOQUEIO_COPIA));
            assert_eq!(gerar_para_peca(&a.conn).unwrap(), None);
            // "Confirmar o computador de sempre" é só para banco sem registro:
            // uma cópia só se libera registrando como caixa novo.
            assert!(confirmar_computador(&a.conn, Some(&eu_pc("pc-a"))).is_err());
            assert_eq!(bloqueio(&a.conn).unwrap().as_deref(), Some(BLOQUEIO_COPIA));
        }
    }

    /// g) O caixa copiado é registrado como caixa novo: identificador e
    /// geração novos, sem faixa; pede uma ao distribuidor e nunca repete um
    /// código do caixa de onde veio a cópia (que continua a dar os dele).
    #[test]
    fn g_caixa_registrado_como_novo_recebe_faixa_nova_e_nao_repete_codigos_do_original() {
        let caminho = temp("registrar-novo");
        let pasta = pasta_de(&caminho);
        let u;
        {
            let a = Banco::abrir_em(&caminho, Some("pc-a")).unwrap();
            u = configurar(&a, "Caixa A", 10);
            for n in ["Filtro", "Vela", "Correia"] {
                peca(&a, &u, n);
            }
        }
        let levada = pasta_de(&temp("registrar-novo-levada"));
        copiar_pasta(&pasta, &levada);
        // O caixa A segue: mais duas peças.
        {
            let a = Banco::abrir_em(&caminho, Some("pc-a")).unwrap();
            peca(&a, &u, "Pastilha");
            peca(&a, &u, "Disco");
            assert_eq!(todas(&a).iter().filter(|(_, c)| !c.is_empty()).count(), 5);
        }
        let a_final = pasta_de(&temp("registrar-novo-a"));
        copiar_pasta(&pasta, &a_final);

        // A cópia, no mesmo caminho, no outro computador.
        esvaziar_pasta(&pasta);
        copiar_pasta(&levada, &pasta);
        let (novo, g_antes, d_a);
        {
            let b = Banco::abrir_em(&caminho, Some("pc-b")).unwrap();
            d_a = b.dispositivo.clone();
            g_antes = geracao(&b.conn).unwrap();
            assert_eq!(bloqueio(&b.conn).unwrap().as_deref(), Some(BLOQUEIO_COPIA));
            novo = registrar_caixa_novo(&b.conn, Some(&eu_pc("pc-b")), Some("Caixa B")).unwrap();
            assert_ne!(novo, d_a);
            assert_eq!(config::ler(&b.conn, "dispositivo_id").unwrap().as_deref(), Some(novo.as_str()));
            assert_eq!(config::ler(&b.conn, "caixa_nome").unwrap().as_deref(), Some("Caixa B"));
            assert_eq!(config::ler(&b.conn, "computador_id").unwrap(), Some(eu_pc("pc-b")));
            assert_ne!(geracao(&b.conn).unwrap(), g_antes);
            assert_eq!(bloqueio(&b.conn).unwrap(), None);
            // A faixa de antes (do caixa de onde veio a cópia) não é dele.
            assert!(minhas(&b).is_empty());
            assert!(!sou_distribuidor(&b.conn).unwrap());
            assert!(distribuidor(&b.conn).unwrap().is_none());
            assert!(previsto(&b.conn).unwrap().unwrap().ends_with("-0001"));
            // Troca de dados do zero com todos os caixas.
            let cursores: i64 =
                b.conn.query_row("SELECT COALESCE(SUM(cursor), 0) FROM sync_par", [], |l| l.get(0)).unwrap();
            assert_eq!(cursores, 0);
        }
        // Do outro computador, B continua de onde está (outro caminho: tanto faz).
        let caminho_b = temp("registrar-novo-b");
        copiar_pasta(&pasta, &pasta_de(&caminho_b));
        // O banco de B é o rustinho.db da pasta; o nome do arquivo é o mesmo.
        let mut b = Banco::abrir_em(&caminho_b, Some("pc-b")).unwrap();
        assert_eq!(b.dispositivo, novo);
        assert_eq!(bloqueio(&b.conn).unwrap(), None);
        // O caixa A (onde o original continuou) volta a abrir.
        esvaziar_pasta(&pasta);
        copiar_pasta(&a_final, &pasta);
        let mut a = Banco::abrir_em(&caminho, Some("pc-a")).unwrap();
        assert_eq!(a.dispositivo, d_a);
        assert!(!sou_distribuidor(&a.conn).unwrap());

        // B cadastra uma peça antes de ter faixa: código a definir.
        let sem = peca(&b, &u, "Junta");
        let depois_a = peca(&a, &u, "Amortecedor");
        assert_ne!(&codigo(&a, &depois_a)[..13], &codigo(&b, &sem)[..13]);
        trocar(&mut a, &mut b);
        assert!(codigos_repetidos(&a).is_empty());
        assert!(codigos_repetidos(&b).is_empty());
        assert_eq!(todas(&a), todas(&b));
    }

    // -----------------------------------------------------------------------
    // Códigos com letras: só valem depois de confirmados pelo distribuidor.
    // -----------------------------------------------------------------------

    fn confirmado(b: &Banco, id: &str) -> bool {
        b.conn.query_row("SELECT codigo_validado FROM produto WHERE id = ?1", [id], |l| l.get::<_, i64>(0)).unwrap()
            == 1
    }

    fn vender(b: &Banco, u: &str, ids: &[&str]) -> String {
        crate::caixa::abrir(&b.conn, &b.dispositivo, u, "Caixa", "0").ok();
        let e = crate::vendas::VendaEntrada {
            itens: ids
                .iter()
                .map(|id| crate::vendas::ItemEntrada {
                    produto_id: id.to_string(),
                    quantidade: "1".into(),
                    ..Default::default()
                })
                .collect(),
            tabela: 1,
            pagamentos: vec![crate::vendas::PagamentoEntrada {
                forma: "dinheiro".into(),
                valor: "100".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        crate::vendas::concluir(&b.conn, &b.dispositivo, u, &e).unwrap()
    }

    /// h) Loja de um caixa só: o caixa que distribui é a única autoridade e
    /// o código com letras vale na hora (leitor, etiqueta). Os códigos que
    /// já existiam continuam valendo quando um segundo caixa entra.
    #[test]
    fn h_loja_de_um_caixa_so_confirma_na_hora_e_o_segundo_caixa_recebe_os_codigos_validos() {
        let (mut a, ua) = loja("Caixa A");
        let p = peca_com(&a, &ua, "Filtro", "AB-1").unwrap();
        assert!(confirmado(&a, &p));
        assert_eq!(busca::pelo_codigo_exato(&a.conn, "AB-1").unwrap().len(), 1);
        assert!(etiquetas::etiqueta(&a.conn, &p).unwrap().bloqueio.is_empty());
        assert!(esperando(&a.conn).unwrap().is_empty());
        // Código de números da faixa: sempre valeu.
        let n = peca(&a, &ua, "Vela");
        assert!(confirmado(&a, &n));
        // Um segundo caixa entra: recebe a loja e os códigos continuam válidos.
        let mut b = caixa_novo("Caixa B");
        pedir_faixa(&mut b, &mut a);
        assert!(confirmado(&b, &p));
        assert_eq!(busca::pelo_codigo_exato(&b.conn, "AB-1").unwrap().len(), 1);
        assert!(etiquetas::etiqueta(&b.conn, &p).unwrap().bloqueio.is_empty());
        assert_eq!(para_ver(&b.conn).unwrap(), 0);
    }

    /// h) Um caixa que não distribui deixa o código com letras esperando.
    /// Enquanto espera: vende e acha pelo nome, mas não sai etiqueta e o
    /// leitor não acha a peça por esse código. Quando a peça chega ao
    /// distribuidor, ele confirma (só a coluna muda) e a confirmação volta.
    #[test]
    fn h_codigo_com_letras_espera_a_confirmacao_do_distribuidor() {
        let (mut a, ua) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        pedir_faixa(&mut b, &mut a);
        let p = peca_com(&b, &ua, "Correia dentada", "CD-2").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        b.conn.execute("UPDATE produto SET codigo_validado=0 WHERE id=?1", [&p]).unwrap();
        assert_eq!(codigo(&b, &p), "CD-2", "o código não é trocado");
        assert!(!confirmado(&b, &p));
        // Leitor: não acha por esse código, e a venda avisa que espera.
        assert!(busca::pelo_codigo_exato(&b.conn, "CD-2").unwrap().is_empty());
        assert_eq!(busca::esperando_pelo_codigo(&b.conn, "cd 2").unwrap(), 1);
        // Pelo nome acha; pelo texto do código lista, mas nunca como "exata".
        assert_eq!(busca::buscar(&b.conn, "correia", false, 10).unwrap().len(), 1);
        let lista = busca::buscar(&b.conn, "CD-2", false, 10).unwrap();
        assert!(lista.iter().all(|x| !x.codigo_exato));
        // Etiqueta não sai (nem pela impressão direta).
        let e = etiquetas::etiqueta(&b.conn, &p).unwrap();
        assert!(e.bloqueio.contains("ainda não foi confirmado"), "{}", e.bloqueio);
        let pedido = etiquetas::Pedido {
            itens: vec![etiquetas::Item { produto_id: p.clone(), quantidade: 1, ..Default::default() }],
            modelo: String::new(),
            inicio: 1,
            barras: true,
            loja: false,
            ajuste_x: 0,
            ajuste_y: 0,
        };
        assert!(etiquetas::montar(&b.conn, &pedido).is_err());
        assert!(produtos::ficha(&b.conn, &p).unwrap().codigo_aviso.contains("ainda não foi confirmado"));
        // Vende normalmente.
        let venda = vender(&b, &ua, &[&p]);
        let guardado: String =
            b.conn.query_row("SELECT codigo FROM venda_item WHERE venda_id = ?1", [&venda], |l| l.get(0)).unwrap();
        assert_eq!(guardado, "CD-2");
        // O gerente vê a peça esperando, sem conflito.
        let sit = situacao(&b.conn).unwrap();
        assert_eq!(sit["esperando"].as_array().unwrap().len(), 1);
        assert_eq!(sit["esperando"][0]["conflito"], false);
        assert_eq!(para_ver(&b.conn).unwrap(), 0);

        // A peça chega ao distribuidor: ele confirma, sem mexer na peça.
        receber(&mut a, &b);
        let atualizado_antes: String =
            a.conn.query_row("SELECT atualizado_em FROM produto WHERE id = ?1", [&p], |l| l.get(0)).unwrap();
        manter(&mut a.conn).unwrap();
        assert!(confirmado(&a, &p));
        let atualizado_depois: String =
            a.conn.query_row("SELECT atualizado_em FROM produto WHERE id = ?1", [&p], |l| l.get(0)).unwrap();
        assert_eq!(atualizado_antes, atualizado_depois);
        assert_eq!(codigo(&a, &p), "CD-2");
        // A confirmação volta ao caixa B pela troca de dados.
        assert!(!confirmado(&b, &p));
        receber(&mut b, &a);
        assert!(confirmado(&b, &p));
        assert_eq!(busca::pelo_codigo_exato(&b.conn, "CD-2").unwrap().len(), 1);
        assert!(etiquetas::etiqueta(&b.conn, &p).unwrap().bloqueio.is_empty());
        assert!(situacao(&b.conn).unwrap()["esperando"].as_array().unwrap().is_empty());
    }

    /// h) Dois caixas sem rede cadastram o mesmo código com letras: só um
    /// confirma (o distribuidor decide, numa gravação só); o outro continua
    /// esperando, com o conflito visível ao gerente. Nenhum código é trocado
    /// sozinho. O gerente resolve dando um código novo à que esperava, e o
    /// código que ela nunca teve confirmado não fica guardado como antigo.
    #[test]
    fn h_dois_caixas_offline_com_o_mesmo_codigo_so_um_confirma() {
        let (mut a, ua) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        let mut c = caixa_novo("Caixa C");
        pedir_faixa(&mut b, &mut a);
        pedir_faixa(&mut c, &mut a);
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut c);
        // Sem rede: B e C cadastram peças diferentes com o mesmo código.
        let pb = peca_com(&b, &ua, "Vela de ignição", "AB-7").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        b.conn.execute("UPDATE produto SET codigo_validado=0 WHERE id=?1", [&pb]).unwrap();
        let pc = peca_com(&c, &ua, "Bomba de combustível", "AB-7").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        c.conn.execute("UPDATE produto SET codigo_validado=0 WHERE id=?1", [&pc]).unwrap();
        assert!(!confirmado(&b, &pb) && !confirmado(&c, &pc));
        // Também o próprio distribuidor, sem saber, cadastra outra com ele.
        // (Tem de ser antes de receber as deles: depois, o cadastro recusaria.)
        let pa = peca_com(&a, &ua, "Palheta", "AB-7").unwrap();
        assert!(confirmado(&a, &pa), "o caixa confirma na hora");
        // A troca de dados junta tudo.
        receber(&mut a, &b);
        receber(&mut a, &c);
        manter(&mut a.conn).unwrap();
        // Só a do distribuidor tem o código confirmado.
        assert!(confirmado(&a, &pa));
        assert!(!confirmado(&a, &pb) && !confirmado(&a, &pc));
        receber(&mut b, &a);
        receber(&mut c, &a);
        receber(&mut b, &c);
        receber(&mut c, &b);
        for banco in [&a, &b, &c] {
            // Nenhum código foi trocado.
            assert_eq!(codigo(banco, &pa), "AB-7");
            assert_eq!(codigo(banco, &pb), "AB-7");
            assert_eq!(codigo(banco, &pc), "AB-7");
            // O leitor acha só a confirmada.
            let achou = busca::pelo_codigo_exato(&banco.conn, "AB-7").unwrap();
            assert_eq!(achou.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), vec![pa.as_str()]);
            // As duas que esperam não têm etiqueta, e dizem por quê.
            for id in [&pb, &pc] {
                let bloqueio = etiquetas::etiqueta(&banco.conn, id).unwrap().bloqueio;
                assert!(bloqueio.contains("também é da peça"), "{bloqueio}");
            }
            assert!(etiquetas::etiqueta(&banco.conn, &pa).unwrap().bloqueio.contains("também é da peça"));
            // O gerente vê o conflito.
            let sit = situacao(&banco.conn).unwrap();
            let esp = sit["esperando"].as_array().unwrap();
            assert_eq!(esp.len(), 2);
            assert!(esp.iter().all(|e| e["conflito"] == true && e["outraPeca"] == "Palheta"));
            assert!(para_ver(&banco.conn).unwrap() >= 1);
            assert_eq!(repetidos(&banco.conn).unwrap().len(), 1);
        }
        // Vende normalmente enquanto espera.
        vender(&b, &ua, &[&pb]);

        // O gerente, no distribuidor, resolve as duas que esperavam.
        for id in [&pb, &pc] {
            let novo = produtos::trocar_codigo(&a.conn, &a.dispositivo, &ua, id).unwrap();
            assert!(novo.starts_with('C') && novo.contains('-'));
        }
        let antigos: i64 = a.conn.query_row("SELECT COUNT(*) FROM produto_codigo_antigo", [], |l| l.get(0)).unwrap();
        assert_eq!(antigos, 0, "um código que nunca foi confirmado não é guardado como antigo");
        assert!(confirmado(&a, &pb) && confirmado(&a, &pc));
        assert!(etiquetas::etiqueta(&a.conn, &pa).unwrap().bloqueio.is_empty());
        assert!(repetidos(&a.conn).unwrap().is_empty());
        assert_eq!(para_ver(&a.conn).unwrap(), 0);
        receber(&mut b, &a);
        receber(&mut c, &a);
        assert!(codigos_repetidos(&b).is_empty() && codigos_repetidos(&c).is_empty());
        assert_eq!(todas(&a), todas(&b));
        assert_eq!(todas(&a), todas(&c));
    }

    /// h) Desta vez o caixa B cadastra primeiro e pede a confirmação antes de
    /// o distribuidor ter a mesma ideia: a mais antiga confirma; a outra
    /// espera. E dois pedidos ao mesmo tempo (duas peças esperando o mesmo
    /// código, chegando juntas) confirmam exatamente uma.
    #[test]
    fn h_confirmacao_e_atomica_no_distribuidor() {
        let (mut a, ua) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        let mut c = caixa_novo("Caixa C");
        pedir_faixa(&mut b, &mut a);
        pedir_faixa(&mut c, &mut a);
        let pb = peca_com(&b, &ua, "Peça de B", "ZZ-9").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        b.conn.execute("UPDATE produto SET codigo_validado=0 WHERE id=?1", [&pb]).unwrap();
        let pc = peca_com(&c, &ua, "Peça de C", "ZZ-9").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        c.conn.execute("UPDATE produto SET codigo_validado=0 WHERE id=?1", [&pc]).unwrap();
        // A de C foi criada antes (a de B, depois): é ela que fica com o código.
        b.conn.execute("UPDATE produto SET criado_em = '2026-10-18T10:00:00Z' WHERE id = ?1", [&pb]).unwrap();
        c.conn.execute("UPDATE produto SET criado_em = '2026-10-18T09:00:00Z' WHERE id = ?1", [&pc]).unwrap();
        // As duas chegam juntas ao distribuidor, na mesma troca.
        receber(&mut a, &b);
        receber(&mut a, &c);
        manter(&mut a.conn).unwrap();
        manter(&mut a.conn).unwrap(); // repetir não muda nada
        let confirmadas = [&pb, &pc].iter().filter(|id| confirmado(&a, id)).count();
        assert_eq!(confirmadas, 1, "exatamente uma confirma");
        // Fica com a que foi criada primeiro.
        assert!(confirmado(&a, &pc) && !confirmado(&a, &pb));
        // Um terceiro cadastro do mesmo código no distribuidor é recusado:
        // já é de outra peça confirmada.
        let r = peca_com(&a, &ua, "Terceira", "ZZ-9");
        assert!(matches!(r, Err(Erro::Validacao { .. })), "{r:?}");
    }

    /// i) O distribuidor se perde (computador quebrado) com uma faixa dada
    /// que os outros caixas ainda não receberam. O gerente faz outro caixa
    /// distribuir: a faixa nova pula 20 faixas, então não cruza com nenhuma
    /// que o distribuidor perdido tenha dado. Os códigos que já existem não
    /// mudam, e os caixas continuam sem repetir.
    #[test]
    fn i_distribuidor_perdido_outro_caixa_assume_sem_repetir() {
        let (mut a, u) = loja("A");
        let mut b = caixa_novo("B");
        let mut c = caixa_novo("C");
        faixa_antiga(&a, 1, 99_999);
        let antigo = peca_com(&a, &u, "Legado", "1").unwrap();
        receber(&mut b, &a);
        receber(&mut c, &a);
        // O antigo distribuidor fica fora de comunicação.
        let pb = peca(&b, &u, "Em B");
        let pc = peca(&c, &u, "Em C");
        assert_ne!(codigo(&b, &pb), codigo(&c, &pc));
        trocar(&mut b, &mut c);
        assert_eq!(todas(&b), todas(&c));
        assert_eq!(codigo(&b, &antigo), "1");
        let pa = peca(&a, &u, "Em A");
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut c);
        assert!(codigos_repetidos(&a).is_empty());
        assert_eq!(codigo(&c, &pa), codigo(&a, &pa));
        assert_eq!(todas(&a), todas(&b));
    }
}

/// Código de clientes e fornecedores (PEND-01): sai da faixa do caixa, como o
/// das peças, e nunca se repete entre caixas sem rede.
#[cfg(test)]
mod testes_pessoas {
    use super::para_testes::*;
    use super::*;
    use crate::atribuicao::{atribuir_pendentes, definir_todas_pessoas_pendentes, definir_todos_pendentes, manter};
    use crate::banco::Banco;
    use crate::sync::registrar_caixa_novo;
    use crate::{pessoas, produtos};
    use std::path::PathBuf;

    fn temp(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("rustinho-pessoas-{nome}-{}", tempo::novo_id()));
        std::fs::create_dir_all(&p).unwrap();
        p.join("rustinho.db")
    }

    fn pessoa_com(b: &Banco, u: &str, papel: &str, nome: &str, codigo: &str) -> Resultado<String> {
        let mut f = pessoas::ficha_nova(&b.conn, papel)?;
        f.nome = nome.into();
        f.codigo = codigo.into();
        pessoas::salvar(&b.conn, &b.dispositivo, u, &f)
    }

    fn cliente(b: &Banco, u: &str, nome: &str) -> String {
        pessoa_com(b, u, "cliente", nome, "").unwrap()
    }

    fn codigo_p(b: &Banco, id: &str) -> String {
        b.conn.query_row("SELECT codigo FROM pessoa WHERE id = ?1", [id], |l| l.get(0)).unwrap()
    }

    fn todas_p(b: &Banco) -> Vec<(String, String, String)> {
        let mut c = b.conn.prepare("SELECT id, codigo, nome FROM pessoa ORDER BY id").unwrap();
        let l = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?))).unwrap();
        l.collect::<Result<_, _>>().unwrap()
    }

    fn repetidos_p(b: &Banco) -> Vec<String> {
        let mut c = b
            .conn
            .prepare("SELECT codigo FROM pessoa WHERE codigo <> '' GROUP BY codigo HAVING COUNT(*) > 1 ORDER BY codigo")
            .unwrap();
        let l = c.query_map([], |l| l.get(0)).unwrap();
        l.collect::<Result<_, _>>().unwrap()
    }

    fn pessoa_pendente(b: &Banco, id: &str) -> bool {
        b.conn.query_row("SELECT codigo_validado = 0 FROM pessoa WHERE id = ?1", [id], |l| l.get(0)).unwrap()
    }

    fn erro_codigo(r: Resultado<String>) -> String {
        match r {
            Err(Erro::Validacao { campo: Some(c), mensagem }) if c == "codigo" => mensagem,
            outro => panic!("esperava erro no código, veio {outro:?}"),
        }
    }

    #[test]
    fn pec11_aviso_de_codigo_nao_repete_consultas_nem_mostra_documento() {
        use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };
        let (b, u) = loja("Teste");
        peca_com(&b, &u, "Peça primeira", "ABC-7").unwrap();
        let outra = peca_com(&b, &u, "Peça segunda", "XYZ-8").unwrap();
        let p1 = cliente(&b, &u, "Pessoa um");
        let p2 = cliente(&b, &u, "Pessoa dois");
        let pecas = Arc::new(AtomicUsize::new(0));
        let pessoas = Arc::new(AtomicUsize::new(0));
        let (a, p) = (pecas.clone(), pessoas.clone());
        b.conn
            .authorizer(Some(move |ctx: AuthContext<'_>| {
                match ctx.action {
                    AuthAction::Read { table_name: "produto_codigo_antigo", column_name: "codigo" } => {
                        a.fetch_add(1, Ordering::Relaxed);
                    }
                    AuthAction::Read { table_name: "pessoa", column_name: "documento" } => {
                        p.fetch_add(1, Ordering::Relaxed);
                    }
                    _ => {}
                }
                Authorization::Allow
            }))
            .unwrap();
        let medir = || {
            pecas.store(0, Ordering::Relaxed);
            pessoas.store(0, Ordering::Relaxed);
            let aviso = crate::avisos::do_dia(&b.conn).unwrap().into_iter().find(|x| x.id == "codigos");
            ((pecas.load(Ordering::Relaxed), pessoas.load(Ordering::Relaxed)), aviso)
        };
        let (normal, nenhum) = medir();
        assert!(nenhum.is_none() && normal.0 > 0 && normal.1 > 0, "{normal:?}");
        b.conn.execute("UPDATE produto SET codigo='ABC-7',codigo_validado=0 WHERE id=?1", [&outra]).unwrap();
        let (unico, aviso) = medir();
        assert_eq!(aviso.unwrap().alvo, "codigo:interno|ABC-7");
        let documento = "00000000000";
        b.conn.execute("UPDATE pessoa SET documento=?1 WHERE id IN (?2,?3)", params![documento, p1, p2]).unwrap();
        let (misto, aviso) = medir();
        let aviso = aviso.unwrap();
        assert!(aviso.alvo.is_empty() && aviso.texto.contains("cadastros"));
        let json = serde_json::to_string(&aviso).unwrap();
        for segredo in [documento, "Pessoa um", "Pessoa dois", p1.as_str(), p2.as_str()] {
            assert!(!json.contains(segredo));
        }
        // A presença de repetidos não deve disparar outra varredura das mesmas colunas.
        assert_eq!((unico, misto), (normal, normal));
    }

    #[test]
    fn pec05_avisos_orientam_sem_indicar_um_caixa_central() {
        let (b, u) = loja("Teste");
        let id = cliente(&b, &u, "Teste");
        let item = peca(&b, &u, "Teste");
        let mut avisos = vec![texto_do_bloqueio(BLOQUEIO_COPIA).to_owned()];
        for codigo in ["", "TESTE-MANUAL"] {
            b.conn.execute("UPDATE pessoa SET codigo=?1,codigo_validado=0 WHERE id=?2", params![codigo, id]).unwrap();
            b.conn
                .execute("UPDATE produto SET codigo=?1,codigo_validado=0 WHERE id=?2", params![codigo, item])
                .unwrap();
            avisos.push(pessoas::ficha(&b.conn, &id).unwrap().codigo_aviso);
            avisos.push(problema_da_peca(&b.conn, &item).unwrap().unwrap());
        }
        for aviso in avisos {
            assert!(!aviso.is_empty() && !aviso.contains("faixa") && !aviso.contains("distribui"), "{aviso}");
        }
    }

    #[test]
    fn pec03_documento_repetido_offline_permite_editar_e_avisa_sem_expor_numero() {
        let (mut a, u) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        trocar(&mut a, &mut b);
        let doc = (0..100).map(|n| format!("000000001{n:02}")).find(|d| crate::documento::cpf_valido(d)).unwrap();
        let nova = |b: &Banco, nome: &str| {
            let mut p = pessoas::ficha_nova(&b.conn, "cliente").unwrap();
            p.nome = nome.into();
            p.documento = doc.clone();
            pessoas::salvar(&b.conn, &b.dispositivo, &u, &p)
        };
        let id_a = nova(&a, "Ficha A").unwrap();
        let id_b = nova(&b, "Ficha B").unwrap();
        trocar(&mut a, &mut b);
        assert_ne!(id_a, id_b);
        for (origem, id) in [(&a, &id_a), (&b, &id_b)] {
            let mut ficha = pessoas::ficha(&origem.conn, id).unwrap();
            ficha.observacoes = "Editada depois da troca".into();
            ficha.ativo = false;
            pessoas::salvar(&origem.conn, &origem.dispositivo, &u, &ficha).unwrap();
            let depois = pessoas::ficha(&origem.conn, id).unwrap();
            assert!(!depois.ativo);
            assert_eq!(depois.documento, ficha.documento);
            assert_eq!(depois.observacoes, ficha.observacoes);
        }
        assert!(nova(&a, "Outra ficha").is_err());
        let id = cliente(&a, &u, "Sem documento");
        let mut terceira = pessoas::ficha(&a.conn, &id).unwrap();
        terceira.documento = doc.clone();
        assert!(pessoas::salvar(&a.conn, &a.dispositivo, &u, &terceira).is_err());
        trocar(&mut a, &mut b);
        for banco in [&a, &b] {
            let vista = situacao(&banco.conn).unwrap();
            let grupo = &vista["pessoasRepetidas"][0];
            assert_eq!(grupo["tipo"], "documento");
            assert_eq!(grupo["pessoas"].as_array().unwrap().len(), 2);
            assert!(!vista.to_string().contains(&doc));
            let aviso = crate::avisos::do_dia(&banco.conn).unwrap().into_iter().find(|x| x.id == "codigos").unwrap();
            assert!(aviso.texto.contains("cadastro") && !aviso.resumo.contains("código"));
        }
    }

    #[test]
    fn pec05_prefixo_na_busca_de_cliente_e_fornecedor_sem_hifen() {
        let (b, u) = loja("Caixa A");
        for papel in ["cliente", "fornecedor"] {
            let id = pessoa_com(&b, &u, papel, "Ficha de teste", "").unwrap();
            let codigo = codigo_p(&b, &id);
            assert!(codigo.contains('-'));
            for termo in [codigo.clone(), codigo.replace('-', "").to_lowercase()] {
                let lista = pessoas::buscar(&b.conn, &termo, papel, false, 10).unwrap();
                assert_eq!(lista.len(), 1, "{papel}: {termo}");
                assert_eq!(lista[0].id, id);
            }
        }
    }

    /// Cada caixa usa um prefixo próprio para clientes e fornecedores.
    #[test]
    fn j_dois_caixas_offline_nao_repetem_codigo_de_pessoa() {
        let (mut a, ua) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        pedir_faixa(&mut b, &mut a);
        trocar(&mut a, &mut b);
        // Clientes e fornecedores compartilham a sequência local.
        let a1 = cliente(&a, &ua, "Ana Clara");
        let a2 = pessoa_com(&a, &ua, "fornecedor", "Auto Peças Sul", "").unwrap();
        assert!(codigo_p(&a, &a1).ends_with("-0001") && codigo_p(&a, &a2).ends_with("-0002"));
        // Sem rede, os dois cadastram vários.
        let mut ids = Vec::new();
        for i in 0..5 {
            ids.push(cliente(&a, &ua, &format!("Cliente A{i}")));
            ids.push(cliente(&b, &ua, &format!("Cliente B{i}")));
            ids.push(pessoa_com(&b, &ua, "fornecedor", &format!("Fornecedor B{i}"), "").unwrap());
        }
        let de_b = todas_p(&b);
        assert_eq!(de_b.len(), 10);
        assert!(de_b.iter().all(|(id, c, _)| ids.contains(id) && c.starts_with('C') && !pessoa_pendente(&b, id)));
        // Troca de dados: ninguém repete, nada muda.
        let antes_a: Vec<_> = todas_p(&a);
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut b);
        assert!(repetidos_p(&a).is_empty() && repetidos_p(&b).is_empty());
        assert!(repetidos_pessoas(&a.conn).unwrap().is_empty());
        for (id, cod, nome) in antes_a {
            assert_eq!(codigo_p(&b, &id), cod, "o código de {nome} não mudou");
        }
        assert_eq!(todas_p(&a), todas_p(&b));
        assert_eq!(todas_p(&a).len(), 17);
        // As peças continuam com a contagem delas.
        let p = peca(&a, &ua, "Filtro");
        assert!(codigo(&a, &p).ends_with("-0008"));
    }

    /// Cadastro de antes das faixas (código 300, outros) continua como está e
    /// o próximo vem depois; códigos repetidos de antes só aparecem para o
    /// gerente.
    #[test]
    fn j_codigos_de_antes_continuam_e_o_proximo_vem_depois() {
        let (a, u) = loja("Caixa A");
        let velho = pessoa_com(&a, &u, "cliente", "Cliente antigo", "300").unwrap();
        let letras = pessoa_com(&a, &u, "cliente", "Cliente com letras", "C-7").unwrap();
        let novo = cliente(&a, &u, "Cliente novo");
        assert_eq!(codigo_p(&a, &velho), "300");
        assert_eq!(codigo_p(&a, &letras), "C-7");
        assert!(codigo_p(&a, &novo).ends_with("-0001"));
        // Código repetido de antes (duas lojas juntadas): nada é trocado.
        a.conn.execute("UPDATE pessoa SET codigo = '300' WHERE id = ?1", [&novo]).unwrap();
        let grupos = repetidos_pessoas(&a.conn).unwrap();
        assert_eq!(grupos.len(), 1);
        assert_eq!(grupos[0].codigo, "300");
        assert_eq!(grupos[0].pessoas.len(), 2);
        assert!(para_ver(&a.conn).unwrap() >= 1);
        assert_eq!(situacao(&a.conn).unwrap()["pessoasRepetidas"].as_array().unwrap().len(), 1);
        assert_eq!(codigo_p(&a, &velho), "300");
        // A pessoa com código repetido continua podendo ser alterada.
        let mut f = pessoas::ficha(&a.conn, &novo).unwrap();
        assert!(f.codigo_aviso.contains("também é de"), "{}", f.codigo_aviso);
        f.telefone = "(15) 3552-1000".into();
        pessoas::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();
        assert_eq!(codigo_p(&a, &novo), "300");
        // Mas escolher à mão um código que já é de outra continua recusado.
        f.codigo = "C-7".into();
        assert!(
            erro_codigo(pessoas::salvar(&a.conn, &a.dispositivo, &u, &f).map(|_| String::new())).contains("já é de")
        );
        // O gerente resolve: código novo para uma delas.
        let c = pessoas::trocar_codigo(&a.conn, &a.dispositivo, &u, &novo).unwrap();
        assert!(c.ends_with("-0002"));
        assert!(repetidos_pessoas(&a.conn).unwrap().is_empty());
        assert_eq!(codigo_p(&a, &velho), "300");
    }

    /// Caixa sem faixa: o cadastro fica com código a definir; o código sai
    /// quando a faixa chega, sem mudar mais nada.
    #[test]
    fn j_caixa_sem_faixa_deixa_codigo_a_definir_e_recebe_depois() {
        let (mut a, ua) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        trocar(&mut a, &mut b);
        // A falta de rede não interrompe a geração. Apenas uma cópia não registrada fica sem código.
        assert!(!previsto(&b.conn).unwrap().unwrap().is_empty());
        config::gravar(&b.conn, "codigos_bloqueio", BLOQUEIO_SEM_REGISTRO).unwrap();
        let ficha = pessoas::ficha_nova(&b.conn, "cliente").unwrap();
        assert_eq!(ficha.codigo, "");
        assert!(!ficha.codigo_aviso.is_empty());
        let c1 = cliente(&b, &ua, "Cliente sem faixa");
        let f1 = pessoa_com(&b, &ua, "fornecedor", "Fornecedor sem faixa", "").unwrap();
        assert_eq!((codigo_p(&b, &c1).as_str(), codigo_p(&b, &f1).as_str()), ("", ""));
        assert_eq!(situacao(&b.conn).unwrap()["pessoasPendentes"], 2);
        let nome_antes: String =
            b.conn.query_row("SELECT nome FROM pessoa WHERE id = ?1", [&c1], |l| l.get(0)).unwrap();
        // A pessoa a definir pode ser alterada sem receber código escolhido.
        let mut f = pessoas::ficha(&b.conn, &c1).unwrap();
        assert!(f.codigo_aviso.contains("a definir"));
        f.telefone = "(15) 3552-0000".into();
        pessoas::salvar(&b.conn, &b.dispositivo, &ua, &f).unwrap();
        // A faixa chega.

        confirmar_computador(&b.conn, Some("pc-b")).unwrap();
        manter(&mut b.conn).unwrap();
        let (cc, cf) = (codigo_p(&b, &c1), codigo_p(&b, &f1));
        for c in [&cc, &cf] {
            assert!(c.starts_with('C') && c.contains('-'));
        }
        assert_ne!(cc, cf);
        // Um cadastro que já tem código nunca é sobrescrito pela atribuição.
        assert!(!pessoas::definir_codigo(&b.conn, &b.dispositivo, &c1, "999999").unwrap());
        assert_eq!(codigo_p(&b, &c1), cc);
        let nome_depois: String =
            b.conn.query_row("SELECT nome FROM pessoa WHERE id = ?1", [&c1], |l| l.get(0)).unwrap();
        assert_eq!(nome_antes, nome_depois);
        trocar(&mut a, &mut b);
        assert_eq!(codigo_p(&a, &c1), cc);
        assert!(repetidos_p(&a).is_empty());
        assert_eq!(situacao(&a.conn).unwrap()["pessoasPendentes"], 0);
    }

    /// Código escrito à mão: de números vale em qualquer caixa, mesmo na faixa
    /// que outro tinha na versão anterior; com letras vale, e dois caixas sem
    /// rede com o mesmo código ficam como estão, com o conflito visível ao
    /// gerente.
    #[test]
    fn j_codigo_digitado_e_mesmo_codigo_com_letras_em_dois_caixas() {
        let (mut a, ua) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        let mut c = caixa_novo("Caixa C");
        pedir_faixa(&mut b, &mut a);
        pedir_faixa(&mut c, &mut a);
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut c);
        // As faixas da versão anterior não prendem nenhum número: o da faixa de A, o da faixa de B e o de nenhuma.
        faixa_antiga(&a, 1, 99_999);
        faixa_antiga(&b, 100_000, 199_999);
        receber(&mut b, &a);
        for codigo in ["50", "100040", "250000000"] {
            let id = pessoa_com(&b, &ua, "cliente", &format!("Cliente {codigo}"), codigo).unwrap();
            assert_eq!(codigo_p(&b, &id), codigo);
        }
        assert!(erro_codigo(pessoa_com(&b, &ua, "fornecedor", "X", "50")).contains("já é de"));
        // O automático de B continua depois do digitado, sem repetir.
        let seguinte = cliente(&b, &ua, "Cliente seguinte");
        assert!(codigo_p(&b, &seguinte).ends_with("-0001"));
        // Mesmo código com letras em dois caixas sem rede.
        let pb = pessoa_com(&b, &ua, "cliente", "Mecânica do Zé", "C-9").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        b.conn.execute("UPDATE pessoa SET codigo_validado=0 WHERE id=?1", [&pb]).unwrap();
        let pc = pessoa_com(&c, &ua, "cliente", "Auto Elétrica Lima", "C-9").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        c.conn.execute("UPDATE pessoa SET codigo_validado=0 WHERE id=?1", [&pc]).unwrap();
        // PEND-07: nenhum dos dois caixas confirma sozinho; a de B é mais antiga.
        assert!(pessoa_pendente(&b, &pb) && pessoa_pendente(&c, &pc));
        b.conn.execute("UPDATE pessoa SET criado_em = '2026-10-18T09:00:00Z' WHERE id = ?1", [&pb]).unwrap();
        c.conn.execute("UPDATE pessoa SET criado_em = '2026-10-18T10:00:00Z' WHERE id = ?1", [&pc]).unwrap();
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut c);
        trocar(&mut b, &mut c);
        trocar(&mut a, &mut b);
        for banco in [&a, &b, &c] {
            assert_eq!(codigo_p(banco, &pb), "C-9", "nada foi trocado");
            assert_eq!(codigo_p(banco, &pc), "C-9", "nada foi trocado");
            assert!(!pessoa_pendente(banco, &pb), "a mais antiga ficou com o código");
            assert!(pessoa_pendente(banco, &pc), "a outra espera, em conflito");
            let grupos = repetidos_pessoas(&banco.conn).unwrap();
            assert_eq!(grupos.len(), 1);
            assert_eq!(grupos[0].codigo, "C-9");
            assert_eq!(grupos[0].pessoas.len(), 2);
            assert!(para_ver(&banco.conn).unwrap() >= 1);
        }
        // O gerente dá código novo a uma; a outra fica com o dela.
        let novo = pessoas::trocar_codigo(&a.conn, &a.dispositivo, &ua, &pc).unwrap();
        assert!(novo.starts_with('C') && novo.contains('-'));
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut c);
        for banco in [&a, &b, &c] {
            assert!(repetidos_pessoas(&banco.conn).unwrap().is_empty());
            assert_eq!(codigo_p(banco, &pb), "C-9");
            assert_eq!(codigo_p(banco, &pc), novo);
        }
    }

    /// Cópia do banco: caixa bloqueado não dá código de pessoa; depois de
    /// registrado como caixa novo, o código vem de faixa nova, nunca da de
    /// antes.
    #[test]
    fn j_banco_copiado_nao_da_codigo_de_pessoa_ate_ser_registrado() {
        let (mut a, ua) = loja("Caixa A");
        let antes = cliente(&a, &ua, "Cliente de antes");
        let anterior = codigo_p(&a, &antes);
        assert!(anterior.ends_with("-0001"));
        // O banco aparece em outro computador.
        conferir_computador(&a.conn, Some("outro-computador")).unwrap();
        assert_eq!(bloqueio(&a.conn).unwrap().as_deref(), Some(BLOQUEIO_COPIA));
        let ficha = pessoas::ficha_nova(&a.conn, "cliente").unwrap();
        assert!(ficha.codigo_aviso.contains("outro computador"), "{}", ficha.codigo_aviso);
        let c = cliente(&a, &ua, "Cliente na cópia");
        assert_eq!(codigo_p(&a, &c), "", "sem código enquanto bloqueado");
        let n = atribuir_pendentes(&mut a.conn).unwrap();
        assert_eq!(n, 0);
        assert!(erro_codigo(pessoa_com(&a, &ua, "cliente", "Y", "2")).contains("outro computador"));
        // Registro explícito.
        registrar_caixa_novo(&a.conn, Some("outro-computador"), Some("Caixa copiado")).unwrap();
        a.dispositivo = config::ler(&a.conn, "dispositivo_id").unwrap().unwrap();
        manter(&mut a.conn).unwrap();
        // A cópia já não é o distribuidor (o identificador mudou) e ainda não
        // tem faixa: o cadastro continua a definir. O gerente faz este caixa
        // distribuir (a recuperação do manual) e dá o código dele, de uma
        // faixa que pula as de antes.
        assert_eq!(codigo_p(&a, &c), "");
        assert!(!sou_distribuidor(&a.conn).unwrap());
        assert!(previsto(&a.conn).unwrap().is_some());
        manter(&mut a.conn).unwrap();
        assert_eq!(definir_todas_pessoas_pendentes(&a.conn).unwrap(), 1);
        let depois = codigo_p(&a, &c);
        assert_ne!(&depois[..13], &anterior[..13]);
        assert_eq!(codigo_p(&a, &antes), anterior);
        let outro = cliente(&a, &ua, "Cliente depois");
        assert_ne!(codigo_p(&a, &outro), depois);
        assert!(repetidos_p(&a).is_empty());
    }

    /// Depois de restaurar um backup (geração nova) o código de pessoa vem de
    /// faixa nova; o que o backup perdeu nunca é reutilizado.
    #[test]
    fn j_restaurar_backup_nao_reaproveita_codigo_de_pessoa() {
        let (a, u) = loja("Caixa A");
        let antes = cliente(&a, &u, "Cliente");
        assert!(codigo_p(&a, &antes).ends_with("-0001"));
        depois_de_restaurar(&a.conn).unwrap();
        let mut a = a;
        manter(&mut a.conn).unwrap();
        let depois = cliente(&a, &u, "Cliente depois do backup");
        assert_ne!(&codigo_p(&a, &antes)[..13], &codigo_p(&a, &depois)[..13]);
    }

    /// A faixa que acaba só por causa de clientes também faz o caixa pedir
    /// outra; nada se repete.
    #[test]
    fn j_faixa_esgotada_por_pessoas_pede_outra() {
        let (mut a, u) = loja_com("Caixa A", 10);
        let mut vistos = Vec::new();
        for i in 0..25 {
            let id = cliente(&a, &u, &format!("Cliente {i}"));
            vistos.push(codigo_p(&a, &id));
            manter(&mut a.conn).unwrap();
        }
        assert!(vistos.iter().all(|c| !c.is_empty()), "{vistos:?}");
        let mut unicos = vistos.clone();
        unicos.sort();
        unicos.dedup();
        assert_eq!(unicos.len(), 25);
        assert!(minhas(&a).is_empty() && !precisa(&a.conn).unwrap());
    }

    /// Um caixa comum (que não distribui) cuja faixa acaba só por causa de
    /// clientes pede a próxima, e o cadastro que ficou a definir recebe o
    /// código dela.
    #[test]
    fn j_caixa_comum_com_faixa_acabando_por_pessoas_pede_outra() {
        let (a, u) = loja_com("A", 10);
        let mut b = caixa_novo("B");
        receber(&mut b, &a);
        for i in 1..=35 {
            let id = cliente(&b, &u, &format!("Pessoa {i}"));
            assert!(codigo_p(&b, &id).ends_with(&format!("-{i:04}")));
            assert!(!pessoa_pendente(&b, &id));
        }
        assert!(!precisa(&b.conn).unwrap());
        assert!(minhas(&b).is_empty());
        assert!(repetidos_p(&b).is_empty());
    }

    /// O gerente, num caixa que distribui, dá código a cadastros a definir de
    /// qualquer caixa.
    #[test]
    fn j_gerente_define_pessoas_a_definir_de_outro_caixa() {
        let (mut a, ua) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        trocar(&mut a, &mut b);
        config::gravar(&b.conn, "codigos_bloqueio", BLOQUEIO_COPIA).unwrap();
        let c = cliente(&b, &ua, "Cliente do B");
        receber(&mut a, &b);
        assert_eq!(definir_todas_pessoas_pendentes(&a.conn).unwrap(), 1);
        let cod = codigo_p(&a, &c);
        assert!(cod.ends_with("-0001"));
        receber(&mut b, &a);
        assert_eq!(codigo_p(&b, &c), cod);
    }

    #[cfg(unix)]
    #[test]
    fn j_copias_com_nomes_que_parecem_iguais_nao_repetem_codigo() {
        use std::os::unix::ffi::OsStrExt;
        let raiz = temp("pastas");
        let pasta = |nome| raiz.with_file_name(std::ffi::OsStr::from_bytes(nome));
        let a = pasta(b"caixa-\xff");
        let b = pasta(b"caixa-\xfe");
        assert_ne!(a, b);
        assert_eq!(a.display().to_string(), b.display().to_string());
        std::fs::create_dir_all(&a).unwrap();
        let abrir = |p: &std::path::Path| Banco::abrir_em(&p.join("rustinho.db"), Some("pc-a")).unwrap();
        let g = {
            let banco = abrir(&a);
            configurar(&banco, "Caixa A", 0);
            assert!(gerar_para_peca(&banco.conn).unwrap().unwrap().ends_with("-0001"));
            geracao(&banco.conn).unwrap()
        };
        std::fs::create_dir_all(&b).unwrap();
        for arq in ["rustinho.db", "rustinho.db.codigos"] {
            std::fs::copy(a.join(arq), b.join(arq)).unwrap();
        }
        let origem = abrir(&a);
        assert_eq!(geracao(&origem.conn).unwrap(), g);
        let seguinte = gerar_para_pessoa(&origem.conn).unwrap().unwrap();
        assert!(seguinte.ends_with("-0002"));
        let copia = abrir(&b);
        assert_ne!(gerar_para_pessoa(&copia.conn).unwrap().as_ref(), Some(&seguinte), "as cópias deram o mesmo código");
        assert!(bloqueio(&copia.conn).unwrap().is_some() || geracao(&copia.conn).unwrap() != g);
        let geracao_copia = geracao(&copia.conn).unwrap();
        drop(copia);
        let copia = abrir(&b);
        assert_eq!(geracao(&copia.conn).unwrap(), geracao_copia, "reabrir a mesma pasta mudou o prefixo");
        let visual = b.join("rustinho.db.codigos").display().to_string();
        config::gravar(&copia.conn, "codigos_arquivo", &visual).unwrap();
        drop(copia);
        let recuperada = abrir(&b);
        assert_ne!(geracao(&recuperada.conn).unwrap(), geracao_copia, "uma marca ambígua foi reutilizada");
    }

    #[cfg(unix)]
    #[test]
    fn j_codigo_nao_se_repete_em_pasta_sem_utf8() {
        use std::os::unix::ffi::OsStrExt;
        let pasta = temp("sem-utf8").with_file_name(std::ffi::OsStr::from_bytes(b"caixa-\xff"));
        std::fs::create_dir(&pasta).unwrap();
        let db = pasta.join("rustinho.db");
        let a = Banco::abrir(&db).unwrap();
        let u = configurar(&a, "Caixa A", 0);
        let id = cliente(&a, &u, "Um");
        let primeiro = codigo_p(&a, &id);
        let arquivo = pasta.join("rustinho.db.codigos");
        assert_eq!(caminho_do_arquivo(&a.conn).unwrap().as_deref(), Some(arquivo.as_path()));
        let lido: Arquivo = serde_json::from_slice(&std::fs::read(&arquivo).unwrap()).unwrap();
        assert_eq!(lido.sequencia, 1);
        config::gravar(&a.conn, "codigos_sequencia", "").unwrap();
        drop(a);
        let b = Banco::abrir(&db).unwrap();
        let id = cliente(&b, &u, "Dois");
        assert_ne!(primeiro, codigo_p(&b, &id), "a sequência voltou a usar o mesmo código");
    }

    /// O arquivo ao lado do banco guarda também a contagem das pessoas, e um
    /// arquivo de antes dela continua legível.
    #[test]
    fn j_arquivo_ao_lado_guarda_a_contagem_das_pessoas() {
        let antigo: Arquivo =
            serde_json::from_str(r#"{"dispositivo":"d","geracao":"g","ultimo":5,"maior":9}"#).unwrap();
        assert_eq!((antigo.ultimo, antigo.ultimo_pessoa), (5, 0));
        let caminho = temp("arquivo");
        let (dispositivo_antes, u);
        {
            let a = Banco::abrir(&caminho).unwrap();
            u = configurar(&a, "Caixa A", 0);
            dispositivo_antes = a.dispositivo.clone();
            let c1 = cliente(&a, &u, "Um");
            let c2 = cliente(&a, &u, "Dois");
            assert!(codigo_p(&a, &c1).ends_with("-0001") && codigo_p(&a, &c2).ends_with("-0002"));
        }
        let lido: Arquivo =
            serde_json::from_slice(&std::fs::read(format!("{}.codigos", caminho.display())).unwrap()).unwrap();
        assert_eq!((lido.dispositivo.as_str(), lido.sequencia), (dispositivo_antes.as_str(), 2));
        // Um banco que voltou para trás (cópia antiga por cima) continua depois
        // do que o arquivo diz.
        {
            let a = Banco::abrir(&caminho).unwrap();
            config::gravar(&a.conn, "codigos_sequencia", "").unwrap();
            conferir_arquivo(&a.conn).unwrap();
            let g = geracao(&a.conn).unwrap();
            assert_ne!(g, lido.geracao);
            let c3 = cliente(&a, &u, "Três");
            assert!(codigo_p(&a, &c3).ends_with("-0001"));
            assert!(repetidos_p(&a).is_empty());
        }
    }

    /// Banco de antes desta parte: os códigos de pessoas de antes não mudam
    /// (nem os repetidos nem os acima de 99.999) e a primeira faixa cobre o
    /// maior deles.
    #[test]
    fn j_migracao_nao_renumera_pessoas_e_faixa_cobre_o_maior_codigo() {
        // 010 (T002): a maquinaria de estruturas antigas, que a Beta recusa (a recusa tem os testes dela).
        let _antigas = crate::dados::banco::estruturas_antigas_neste_teste();
        let caminho = temp("migracao");
        {
            let mut conn = rusqlite::Connection::open(&caminho).unwrap();
            crate::banco::registrar_funcoes(&conn).unwrap();
            crate::banco::migrar_ate(&mut conn, 14).unwrap();
            conn.execute(
                "INSERT INTO usuario (id, nome, senha_hash, criado_em, atualizado_em, dispositivo, gerente)
                 VALUES ('u1', 'Ana', 'x', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'velho', 1)",
                [],
            )
            .unwrap();
            for (id, codigo, nome) in [
                ("c1", "1", "Cliente 1"),
                ("c2", "2", "Cliente 2"),
                ("c3", "2", "Cliente 2 de outra loja"),
                ("c4", "250000", "Cliente grande"),
                ("c5", "C-9", "Cliente com letras"),
                ("c6", "123456789012", "Cliente longo"),
            ] {
                conn.execute(
                    "INSERT INTO pessoa (id, codigo, cliente, nome, busca, criado_em, atualizado_em, dispositivo)
                     VALUES (?1, ?2, 1, ?3, lower(?3), '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'velho')",
                    [id, codigo, nome],
                )
                .unwrap();
            }
            conn.execute("INSERT INTO config (chave, valor) VALUES ('codigos_legado', '1')", []).ok();
        }
        let mut a = Banco::abrir(&caminho).unwrap();
        let versao: i64 = a.conn.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        assert_eq!(versao as usize, crate::banco::versao_da_estrutura());
        confirmar_computador(&a.conn, crate::computador::atual().as_deref()).ok();
        manter(&mut a.conn).unwrap();
        let esperado = [("c1", "1"), ("c2", "2"), ("c3", "2"), ("c4", "250000"), ("c5", "C-9"), ("c6", "123456789012")];
        for (id, cod) in esperado {
            assert_eq!(codigo_p(&a, id), cod, "{id} não pode mudar");
        }
        assert_eq!(repetidos_pessoas(&a.conn).unwrap().len(), 1);
        // PEND-07: os cadastros de antes valem como confirmados (nenhum fica esperando).
        for (id, _) in esperado {
            assert!(!pessoa_pendente(&a, id), "{id} de antes não pode ficar esperando");
        }
        assert!(situacao(&a.conn).unwrap()["pessoasEsperando"].as_array().unwrap().is_empty());
        // A primeira faixa cobre o 250.000 (e o próximo cliente vem depois).
        assert!(minhas(&a).is_empty());
        let novo = cliente(&a, "u1", "Cliente novo");
        assert!(codigo_p(&a, &novo).ends_with("-0001"));
        // A peça nova não é afetada pelos clientes.
        let p = produtos_nova(&a);
        assert!(codigo(&a, &p).ends_with("-0002"));
    }

    // ---------------------------------------------------------------------
    // PEND-07: código com letras de cliente/fornecedor só vale depois de
    // confirmado, como o das peças.
    // ---------------------------------------------------------------------

    /// Loja de um caixa só: o código com letras vale na hora. Quando um
    /// segundo caixa entra, os códigos continuam válidos.
    #[test]
    fn k_loja_de_um_caixa_so_confirma_pessoa_na_hora() {
        let (mut a, ua) = loja("Caixa A");
        let p = pessoa_com(&a, &ua, "cliente", "Mecânica Central", "C-1").unwrap();
        assert!(!pessoa_pendente(&a, &p));
        let ficha = pessoas::ficha(&a.conn, &p).unwrap();
        assert!(!ficha.codigo_pendente && ficha.codigo_aviso.is_empty(), "{}", ficha.codigo_aviso);
        assert!(situacao(&a.conn).unwrap()["pessoasEsperando"].as_array().unwrap().is_empty());
        let mut b = caixa_novo("Caixa B");
        pedir_faixa(&mut b, &mut a);
        assert!(!pessoa_pendente(&b, &p));
        assert_eq!(para_ver(&b.conn).unwrap(), 0);
    }

    /// Caixa que não distribui: o código com letras espera. Acha pelo nome,
    /// mostra o aviso, mantém o código ao ser alterada; o distribuidor confirma
    /// sem mexer nos dados da pessoa e a confirmação volta.
    #[test]
    fn k_pessoa_com_letras_espera_a_confirmacao_do_distribuidor() {
        let (mut a, ua) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        pedir_faixa(&mut b, &mut a);
        let f = pessoa_com(&b, &ua, "fornecedor", "Distribuidora Vale", "F-22").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        b.conn.execute("UPDATE pessoa SET codigo_validado=0 WHERE id=?1", [&f]).unwrap();
        assert_eq!(codigo_p(&b, &f), "F-22", "o código não é trocado");
        assert!(pessoa_pendente(&b, &f));
        let ficha = pessoas::ficha(&b.conn, &f).unwrap();
        assert!(ficha.codigo_pendente);
        assert!(ficha.codigo_aviso.contains("ainda não foi confirmado"), "{}", ficha.codigo_aviso);
        // Consulta pelo nome acha, e a lista marca o código como pendente.
        let achou = pessoas::buscar(&b.conn, "vale", "fornecedor", false, 10).unwrap();
        assert_eq!(achou.len(), 1);
        assert!(achou[0].codigo_pendente);
        // A edição local confirma um código livre, sem trocá-lo.
        let mut alt = ficha.clone();
        alt.telefone = "(15) 3552-9999".into();
        pessoas::salvar(&b.conn, &b.dispositivo, &ua, &alt).unwrap();
        assert!(!pessoa_pendente(&b, &f));
        assert_eq!(codigo_p(&b, &f), "F-22");
        assert!(situacao(&b.conn).unwrap()["pessoasEsperando"].as_array().unwrap().is_empty());
        assert!(repetidos_pessoas(&b.conn).unwrap().is_empty());
        assert_eq!(para_ver(&b.conn).unwrap(), 0);
        manter(&mut b.conn).unwrap();
        assert!(!pessoa_pendente(&b, &f));
        receber(&mut a, &b);
        let antes: (String, String) = a
            .conn
            .query_row("SELECT atualizado_em, telefone FROM pessoa WHERE id = ?1", [&f], |l| Ok((l.get(0)?, l.get(1)?)))
            .unwrap();
        manter(&mut a.conn).unwrap();
        assert!(!pessoa_pendente(&a, &f));
        let depois: (String, String) = a
            .conn
            .query_row("SELECT atualizado_em, telefone FROM pessoa WHERE id = ?1", [&f], |l| Ok((l.get(0)?, l.get(1)?)))
            .unwrap();
        assert_eq!(antes, depois);
        assert_eq!(codigo_p(&a, &f), "F-22");
        // A troca não retira a confirmação local.
        assert!(!pessoa_pendente(&b, &f));
        receber(&mut b, &a);
        assert!(!pessoa_pendente(&b, &f));
        assert!(!pessoas::ficha(&b.conn, &f).unwrap().codigo_pendente);
        assert!(situacao(&b.conn).unwrap()["pessoasEsperando"].as_array().unwrap().is_empty());
    }

    /// Dois caixas sem rede com o mesmo código, e o distribuidor também: só um
    /// confirma; os outros esperam com o conflito visível ao gerente; nada é
    /// trocado sozinho. O gerente resolve dando código novo, que vale na hora.
    #[test]
    fn k_mesmo_codigo_em_varios_caixas_so_um_confirma_e_o_gerente_resolve() {
        let (mut a, ua) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        let mut c = caixa_novo("Caixa C");
        pedir_faixa(&mut b, &mut a);
        pedir_faixa(&mut c, &mut a);
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut c);
        let pb = pessoa_com(&b, &ua, "cliente", "Oficina do Zé", "AB-7").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        b.conn.execute("UPDATE pessoa SET codigo_validado=0 WHERE id=?1", [&pb]).unwrap();
        let pc = pessoa_com(&c, &ua, "fornecedor", "Peças Lima", "AB-7").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        c.conn.execute("UPDATE pessoa SET codigo_validado=0 WHERE id=?1", [&pc]).unwrap();
        let pa = pessoa_com(&a, &ua, "cliente", "Auto Posto Sul", "AB-7").unwrap();
        assert!(!pessoa_pendente(&a, &pa), "o caixa confirma na hora");
        assert!(pessoa_pendente(&b, &pb) && pessoa_pendente(&c, &pc));
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut c);
        trocar(&mut b, &mut c);
        trocar(&mut a, &mut b);
        for banco in [&a, &b, &c] {
            for id in [&pa, &pb, &pc] {
                assert_eq!(codigo_p(banco, id), "AB-7", "nenhum código foi trocado sozinho");
            }
            assert!(!pessoa_pendente(banco, &pa));
            assert!(pessoa_pendente(banco, &pb) && pessoa_pendente(banco, &pc));
            let sit = situacao(banco_conn(banco)).unwrap();
            let esp = sit["pessoasEsperando"].as_array().unwrap();
            assert_eq!(esp.len(), 2);
            assert!(esp.iter().all(|e| e["conflito"] == true && e["outraPessoa"] == "Auto Posto Sul"));
            assert_eq!(repetidos_pessoas(&banco.conn).unwrap().len(), 1);
            assert!(para_ver(&banco.conn).unwrap() >= 1);
        }
        // O gerente resolve as duas que esperavam: código novo da faixa, que vale na hora.
        for id in [&pb, &pc] {
            let novo = pessoas::trocar_codigo(&a.conn, &a.dispositivo, &ua, id).unwrap();
            assert!(novo.starts_with('C') && novo.contains('-'));
            assert!(!pessoa_pendente(&a, id));
        }
        assert!(repetidos_pessoas(&a.conn).unwrap().is_empty());
        assert_eq!(para_ver(&a.conn).unwrap(), 0);
        trocar(&mut a, &mut b);
        trocar(&mut a, &mut c);
        assert_eq!(todas_p(&a), todas_p(&b));
        assert_eq!(todas_p(&a), todas_p(&c));
        assert!(repetidos_p(&b).is_empty() && repetidos_p(&c).is_empty());
        // A auditoria do gerente ficou registrada para as duas.
        let n: i64 = a
            .conn
            .query_row(
                "SELECT COUNT(*) FROM auditoria WHERE acao = 'pessoa.alterar' AND detalhes LIKE '%código repetido resolvido pelo gerente%'",
                [],
                |l| l.get(0),
            )
            .unwrap();
        assert_eq!(n, 2);
    }

    fn banco_conn(b: &Banco) -> &Connection {
        &b.conn
    }

    /// Duas esperando o mesmo código chegando juntas ao distribuidor: a mais
    /// antiga confirma, exatamente uma; repetir a manutenção não muda nada; e
    /// um novo cadastro do mesmo código no distribuidor é recusado.
    #[test]
    fn k_confirmacao_de_pessoas_e_atomica_e_na_ordem_de_criacao() {
        let (mut a, ua) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        let mut c = caixa_novo("Caixa C");
        pedir_faixa(&mut b, &mut a);
        pedir_faixa(&mut c, &mut a);
        let pb = pessoa_com(&b, &ua, "cliente", "Cliente de B", "ZZ-9").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        b.conn.execute("UPDATE pessoa SET codigo_validado=0 WHERE id=?1", [&pb]).unwrap();
        let pc = pessoa_com(&c, &ua, "cliente", "Cliente de C", "ZZ-9").unwrap();
        // Cadastro anterior à numeração local, ainda à espera da confirmação.
        c.conn.execute("UPDATE pessoa SET codigo_validado=0 WHERE id=?1", [&pc]).unwrap();
        b.conn.execute("UPDATE pessoa SET criado_em = '2026-10-18T10:00:00Z' WHERE id = ?1", [&pb]).unwrap();
        c.conn.execute("UPDATE pessoa SET criado_em = '2026-10-18T09:00:00Z' WHERE id = ?1", [&pc]).unwrap();
        receber(&mut a, &b);
        receber(&mut a, &c);
        manter(&mut a.conn).unwrap();
        manter(&mut a.conn).unwrap();
        let confirmadas = [&pb, &pc].iter().filter(|id| !pessoa_pendente(&a, id)).count();
        assert_eq!(confirmadas, 1, "exatamente uma confirma");
        assert!(!pessoa_pendente(&a, &pc) && pessoa_pendente(&a, &pb), "a mais antiga fica com o código");
        let r = pessoa_com(&a, &ua, "cliente", "Terceiro", "ZZ-9");
        assert!(matches!(r, Err(Erro::Validacao { .. })), "{r:?}");
        // Uma pessoa esperando não bloqueia outro caixa de confirmar a sua: só
        // código CONFIRMADO ocupa o código.
        let livre = pessoa_com(&a, &ua, "cliente", "Outra com letras", "QQ-1").unwrap();
        assert!(!pessoa_pendente(&a, &livre));
    }

    /// Mudar o código de um cadastro existente (sem mudar mais nada) grava a
    /// mudança e passa pela mesma confirmação. (Antes, uma alteração só de
    /// código era descartada em silêncio.)
    #[test]
    fn k_alterar_so_o_codigo_da_pessoa_grava_e_confirma_de_novo() {
        let (mut a, ua) = loja("Caixa A");
        let mut b = caixa_novo("Caixa B");
        pedir_faixa(&mut b, &mut a);
        trocar(&mut a, &mut b);
        let p = pessoa_com(&a, &ua, "cliente", "Cliente Troca", "T-1").unwrap();
        trocar(&mut a, &mut b);
        // No caixa B (não distribui) só o código muda.
        let mut f = pessoas::ficha(&b.conn, &p).unwrap();
        assert!(!f.codigo_pendente);
        f.codigo = "T-2".into();
        pessoas::salvar(&b.conn, &b.dispositivo, &ua, &f).unwrap();
        assert_eq!(codigo_p(&b, &p), "T-2", "a mudança só do código foi gravada");
        assert!(!pessoa_pendente(&b, &p), "a confirmação é local");
        trocar(&mut a, &mut b);
        assert_eq!(codigo_p(&a, &p), "T-2");
        assert!(!pessoa_pendente(&a, &p));
        trocar(&mut a, &mut b);
        assert!(!pessoa_pendente(&b, &p));
        // No distribuidor, o código novo vale na hora.
        let mut f = pessoas::ficha(&a.conn, &p).unwrap();
        f.codigo = "T-3".into();
        pessoas::salvar(&a.conn, &a.dispositivo, &ua, &f).unwrap();
        assert!(!pessoa_pendente(&a, &p));
        assert_eq!(codigo_p(&a, &p), "T-3");
    }

    /// Banco copiado (caixa bloqueado) não confirma: o código com letras de
    /// pessoa espera, e depois de registrado como caixa novo e assumindo a
    /// distribuição, o próprio caixa confirma. Nada é renumerado.
    #[test]
    fn k_banco_copiado_deixa_pessoa_com_letras_esperando() {
        let (mut a, ua) = loja("Caixa A");
        let antes = pessoa_com(&a, &ua, "cliente", "Cliente de antes", "X-1").unwrap();
        assert!(!pessoa_pendente(&a, &antes));
        conferir_computador(&a.conn, Some("outro-computador")).unwrap();
        assert_eq!(bloqueio(&a.conn).unwrap().as_deref(), Some(BLOQUEIO_COPIA));
        // Bloqueado: nem o distribuidor da cópia confirma.
        let na_copia = pessoa_com(&a, &ua, "cliente", "Cliente na cópia", "X-2").unwrap();
        assert_eq!(codigo_p(&a, &na_copia), "X-2");
        assert!(pessoa_pendente(&a, &na_copia));
        assert!(!pessoa_pendente(&a, &antes), "o que já valia continua valendo");
        manter(&mut a.conn).unwrap();
        assert!(pessoa_pendente(&a, &na_copia), "bloqueado não confirma");
        // A própria função de confirmar também recusa, chamada direto (não
        // depende de quem a chama ter olhado o bloqueio antes).
        assert_eq!(confirmar_esperando(&a.conn).unwrap(), 0, "bloqueado não confirma, nem chamando direto");
        assert!(pessoa_pendente(&a, &na_copia));
        // Registra como caixa novo e assume as faixas: agora confirma.
        registrar_caixa_novo(&a.conn, Some("outro-computador"), Some("Caixa copiado")).unwrap();
        assumir(&a.conn).unwrap();
        manter(&mut a.conn).unwrap();
        assert!(!pessoa_pendente(&a, &na_copia));
        assert_eq!(codigo_p(&a, &na_copia), "X-2");
        assert_eq!(codigo_p(&a, &antes), "X-1");
    }

    fn peca_validada(b: &Banco, id: &str) -> bool {
        b.conn.query_row("SELECT codigo_validado = 1 FROM produto WHERE id = ?1", [id], |l| l.get(0)).unwrap()
    }

    /// PEND-08, testado para PEÇAS e para PESSOAS criadas num banco copiado
    /// (caixa bloqueado): sem código enquanto bloqueado (e código de números
    /// digitado é recusado); código com letras espera; depois do registro como
    /// caixa novo a manutenção NÃO atribui sozinha (o identificador antigo é
    /// o mesmo do caixa original, então não dá para saber quem é dono); o
    /// gerente faz este caixa distribuir e dá os códigos de uma faixa que pula
    /// as de antes. Nada de antes é renumerado e nada se repete.
    #[test]
    fn l_pend08_pecas_e_pessoas_criadas_no_banco_copiado() {
        let (mut a, ua) = loja("Caixa A");
        let p_antes = peca(&a, &ua, "Peça de antes");
        let c_antes = cliente(&a, &ua, "Cliente de antes");
        let originais = (codigo(&a, &p_antes), codigo_p(&a, &c_antes));
        assert_ne!(originais.0, originais.1);

        conferir_computador(&a.conn, Some("outro-computador")).unwrap();
        assert_eq!(bloqueio(&a.conn).unwrap().as_deref(), Some(BLOQUEIO_COPIA));
        // Cadastros feitos na cópia.
        let p_sem = peca(&a, &ua, "Peça na cópia");
        let p_letras = peca_com(&a, &ua, "Peça com letras na cópia", "CP-1").unwrap();
        let c_sem = cliente(&a, &ua, "Cliente na cópia");
        let c_letras = pessoa_com(&a, &ua, "fornecedor", "Fornecedor com letras na cópia", "FC-1").unwrap();
        assert_eq!((codigo(&a, &p_sem).as_str(), codigo_p(&a, &c_sem).as_str()), ("", ""));
        assert_eq!((codigo(&a, &p_letras).as_str(), codigo_p(&a, &c_letras).as_str()), ("CP-1", "FC-1"));
        assert!(!peca_validada(&a, &p_letras) && pessoa_pendente(&a, &c_letras), "bloqueado não confirma");
        // Número digitado à mão é recusado nos dois.
        assert!(matches!(peca_com(&a, &ua, "X", "7"), Err(Erro::Validacao { .. })));
        assert!(erro_codigo(pessoa_com(&a, &ua, "cliente", "X", "7")).contains("outro computador"));
        assert_eq!(atribuir_pendentes(&mut a.conn).unwrap(), 0);
        assert_eq!(definir_todos_pendentes_ou_zero(&a), 0);

        // O gerente registra como caixa novo.
        registrar_caixa_novo(&a.conn, Some("outro-computador"), Some("Caixa copiado")).unwrap();
        a.dispositivo = config::ler(&a.conn, "dispositivo_id").unwrap().unwrap();
        manter(&mut a.conn).unwrap();
        // PEND-08: não é automático, e nada foi trocado.
        assert_eq!((codigo(&a, &p_sem).as_str(), codigo_p(&a, &c_sem).as_str()), ("", ""));
        assert!(peca_validada(&a, &p_letras) && !pessoa_pendente(&a, &c_letras));
        assert_eq!(codigo(&a, &p_letras), "CP-1");
        assert_eq!(codigo_p(&a, &c_letras), "FC-1");

        // O gerente faz este caixa distribuir e dá os códigos a definir.
        assert!(!sou_distribuidor(&a.conn).unwrap());
        manter(&mut a.conn).unwrap();
        assert!(peca_validada(&a, &p_letras) && !pessoa_pendente(&a, &c_letras), "agora confirma");
        assert_eq!(definir_todos_pendentes(&a.conn).unwrap(), 1);
        assert_eq!(definir_todas_pessoas_pendentes(&a.conn).unwrap(), 1);
        for (nome, c) in [("peça", codigo(&a, &p_sem)), ("pessoa", codigo_p(&a, &c_sem))] {
            assert_ne!(&c[..13], &originais.0[..13], "{nome}");
        }
        assert_eq!((codigo(&a, &p_antes), codigo_p(&a, &c_antes)), originais);
        // Novos cadastros seguem sem repetir.
        let p_novo = peca(&a, &ua, "Peça nova");
        let c_novo = cliente(&a, &ua, "Cliente novo");
        assert_ne!(codigo(&a, &p_novo), codigo(&a, &p_sem));
        assert_ne!(codigo_p(&a, &c_novo), codigo_p(&a, &c_sem));
        assert!(codigos_repetidos(&a).is_empty() && repetidos_p(&a).is_empty());
        assert_eq!(para_ver(&a.conn).unwrap(), 0);
    }

    /// Quantos cadastros o gerente conseguiria definir agora (0 se bloqueado).
    fn definir_todos_pendentes_ou_zero(b: &Banco) -> usize {
        definir_todos_pendentes(&b.conn).unwrap_or_default()
    }

    fn produtos_nova(b: &Banco) -> String {
        let mut f = produtos::ficha_nova(&b.conn).unwrap();
        f.nome = "Peça".into();
        f.custo = "10".into();
        produtos::salvar(&b.conn, &b.dispositivo, "u1", &f).unwrap()
    }
}
