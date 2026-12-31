//! PEND-10: os caminhos (endereços) até os outros caixas e o ciclo de puxada.
//!
//! Um caixa é o seu `dispositivo`; o endereço é só um jeito de chegar nele e
//! ele pode ter vários (cabo, Wi-Fi, digitado). Cada caminho tem a sua
//! situação (`sync_endereco`, só deste computador): quando funcionou, quantas
//! vezes falhou, quando pode ser tentado de novo, e por qual interface a última
//! conexão saiu de verdade. O contador de troca (`cursor`, `marca`, `geracao`)
//! continua sendo do caixa (`sync_par`), nunca do caminho.
//!
//! `ciclo` decide **quem** puxar e **por onde**, com limites: um caminho por
//! caixa de cada vez, no máximo 3 caminhos por caixa, quem está bem primeiro,
//! no máximo `MORTOS_POR_CICLO` caixas fora do ar e `orcamento` de tempo para
//! eles. Não segura o banco enquanto espera a rede. A rede em si (a puxada)
//! entra como função, para os testes simularem tudo sem rede nenhuma.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::config;
use crate::erro::{Erro, Resultado};
use crate::rede_local::{self, Caminho, Confirmacao, Interface, Saida};

/// O endereço é de uma das interfaces deste mesmo caixa.
pub const ESTE_MESMO_CAIXA: &str = "Este endereço é deste mesmo caixa.";
/// Tempo que um ciclo gasta, no máximo, começando tentativas com caixas fora do ar.
pub const ORCAMENTO: Duration = Duration::from_secs(8);
/// Quantos caixas fora do ar são tentados num ciclo (os outros ficam para o próximo).
pub const MORTOS_POR_CICLO: usize = 4;
/// Sem notícia há mais que isso, um caminho aprendido não é mais tentado sozinho.
const SEM_NOTICIA_MS: i64 = 7 * 24 * 60 * 60 * 1000;
/// Anunciou há menos que isso: está no ar (anuncia a cada 10 s).
const FRESCO_MS: i64 = 60_000;
/// Um endereço que é deste próprio caixa só é conferido de novo depois disto.
const ESPERA_DO_PROPRIO_MS: i64 = 10 * 60 * 1000;

/// Uma linha de `sync_endereco`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registro {
    pub endereco: String,
    pub dispositivo: String,
    pub digitado: bool,
    pub visto_ms: i64,
    pub ultimo_ok_ms: i64,
    pub tentado_ms: i64,
    pub falhas: i64,
    pub proxima_ms: i64,
    pub erro: String,
    pub interface: String,
    pub confirmada: bool,
}

const COLUNAS: &str =
    "endereco, dispositivo, digitado, visto_ms, ultimo_ok_ms, tentado_ms, falhas, proxima_ms, erro, interface, confirmada";

fn ler(l: &rusqlite::Row) -> rusqlite::Result<Registro> {
    Ok(Registro {
        endereco: l.get(0)?,
        dispositivo: l.get(1)?,
        digitado: l.get::<_, i64>(2)? != 0,
        visto_ms: l.get(3)?,
        ultimo_ok_ms: l.get(4)?,
        tentado_ms: l.get(5)?,
        falhas: l.get(6)?,
        proxima_ms: l.get(7)?,
        erro: l.get(8)?,
        interface: l.get(9)?,
        confirmada: l.get::<_, i64>(10)? != 0,
    })
}

pub fn linha(conn: &Connection, endereco: &str) -> Resultado<Option<Registro>> {
    Ok(conn
        .query_row(&format!("SELECT {COLUNAS} FROM sync_endereco WHERE endereco = ?1"), [endereco], ler)
        .optional()?)
}

pub fn todas(conn: &Connection) -> Resultado<Vec<Registro>> {
    let mut c = conn.prepare(&format!("SELECT {COLUNAS} FROM sync_endereco ORDER BY endereco"))?;
    let linhas = c.query_map([], ler)?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// De quem é o endereço, se já se sabe.
pub fn dono_do_endereco(conn: &Connection, endereco: &str) -> Resultado<Option<String>> {
    Ok(conn
        .query_row("SELECT dispositivo FROM sync_endereco WHERE endereco = ?1 AND dispositivo <> ''", [endereco], |l| {
            l.get(0)
        })
        .optional()?)
}

/// Vale a pena preparar algo demorado para mandar por este endereço? Não, se a última tentativa por ele falhou, ou se ele
/// nunca funcionou e outro endereço do mesmo caixa funciona. O que não se conhece vale.
pub(crate) fn sem_falha(conn: &Connection, endereco: &str) -> Resultado<bool> {
    Ok(conn.query_row(
        "SELECT NOT EXISTS (
            SELECT 1 FROM sync_endereco e
             WHERE e.endereco = ?1
               AND (e.falhas > 0
                    OR (e.ultimo_ok_ms = 0 AND e.dispositivo <> ''
                        AND EXISTS (SELECT 1 FROM sync_endereco o
                                     WHERE o.dispositivo = e.dispositivo AND o.falhas = 0 AND o.ultimo_ok_ms > 0))))",
        [endereco],
        |l| l.get(0),
    )?)
}

/// Nome de um caixa para a tela ("este caixa" para o próprio).
pub(crate) fn nome_do_caixa(conn: &Connection, dispositivo: &str) -> Resultado<String> {
    if dispositivo.is_empty() {
        return Ok(String::new());
    }
    if config::ler(conn, "dispositivo_id")?.as_deref() == Some(dispositivo) {
        return Ok(format!("{} (este caixa)", config::nome_caixa(conn)?));
    }
    Ok(conn
        .query_row("SELECT nome FROM sync_par WHERE dispositivo = ?1", [dispositivo], |l| l.get::<_, String>(0))
        .optional()?
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "outro caixa".into()))
}

/// O que a tela mostra de um caminho.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaminhoPar {
    pub endereco: String,
    /// "cabo", "Wi-Fi", "rede"... só quando a conexão **confirmou** ter saído
    /// por essa interface; senão vazio (nunca se inventa).
    pub via: String,
    pub em_uso: bool,
    pub digitado: bool,
    pub erro: String,
}

/// Os caminhos de um caixa, o que está em uso primeiro.
pub fn caminhos_do_par(conn: &Connection, dispositivo: &str) -> Resultado<Vec<CaminhoPar>> {
    let mut c = conn.prepare(&format!(
        "SELECT {COLUNAS} FROM sync_endereco WHERE dispositivo = ?1 ORDER BY ultimo_ok_ms DESC, endereco"
    ))?;
    let linhas: Vec<Registro> = c.query_map([dispositivo], ler)?.collect::<Result<_, _>>()?;
    let em_uso = linhas.iter().position(|r| r.ultimo_ok_ms > 0 && r.falhas == 0);
    Ok(linhas
        .into_iter()
        .enumerate()
        .map(|(i, r)| CaminhoPar {
            via: if r.confirmada { r.interface.clone() } else { String::new() },
            em_uso: Some(i) == em_uso,
            digitado: r.digitado,
            erro: r.erro,
            endereco: r.endereco,
        })
        .collect())
}

/// Um outro caixa se apresentou (anúncio ou pedido) vindo de `endereco`: o
/// endereço vira mais um caminho dele, sem apagar os outros. Zera a espera
/// desse caminho (o caixa está lá). Se o endereço era de outro caixa (o DHCP
/// o reaproveitou), muda de dono sem herdar contador nem histórico.
pub fn aprender(conn: &Connection, dispositivo: &str, nome: &str, endereco: &str, agora_ms: i64) -> Resultado<()> {
    let antes = dono_do_endereco(conn, endereco)?;
    conn.execute(
        "INSERT INTO sync_par (dispositivo, nome, endereco, visto_em) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (dispositivo) DO UPDATE SET nome = excluded.nome, visto_em = excluded.visto_em,
             endereco = CASE WHEN sync_par.endereco = '' THEN excluded.endereco ELSE sync_par.endereco END",
        params![dispositivo, nome, endereco, crate::tempo::agora()],
    )?;
    conn.execute(
        "INSERT INTO sync_endereco (endereco, dispositivo, visto_ms) VALUES (?1, ?2, ?3)
         ON CONFLICT (endereco) DO UPDATE SET
             falhas       = CASE WHEN sync_endereco.dispositivo = excluded.dispositivo THEN sync_endereco.falhas ELSE 0 END,
             ultimo_ok_ms = CASE WHEN sync_endereco.dispositivo = excluded.dispositivo THEN sync_endereco.ultimo_ok_ms ELSE 0 END,
             erro         = CASE WHEN sync_endereco.dispositivo = excluded.dispositivo THEN sync_endereco.erro ELSE '' END,
             interface    = CASE WHEN sync_endereco.dispositivo = excluded.dispositivo THEN sync_endereco.interface ELSE '' END,
             confirmada   = CASE WHEN sync_endereco.dispositivo = excluded.dispositivo THEN sync_endereco.confirmada ELSE 0 END,
             dispositivo  = excluded.dispositivo,
             visto_ms     = excluded.visto_ms,
             proxima_ms   = 0",
        params![endereco, dispositivo, agora_ms],
    )?;
    if let Some(anterior) = antes.filter(|a| a != dispositivo) {
        refazer_endereco_do_par(conn, &anterior)?;
    }
    Ok(())
}

/// `sync_par.endereco` é o caminho em uso (ou, sem nenhum, o melhor conhecido).
fn refazer_endereco_do_par(conn: &Connection, dispositivo: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE sync_par SET endereco = COALESCE(
             (SELECT endereco FROM sync_endereco WHERE dispositivo = sync_par.dispositivo
               ORDER BY ultimo_ok_ms DESC, visto_ms DESC LIMIT 1), '')
          WHERE dispositivo = ?1 AND endereco NOT IN (SELECT endereco FROM sync_endereco WHERE dispositivo = ?1)",
        [dispositivo],
    )?;
    Ok(())
}

/// Os endereços digitados em Configurações (já com a porta). Os que saíram da
/// lista deixam de ser "digitados" (viram caminhos aprendidos e envelhecem
/// como os outros); os que nunca conversaram e saíram da lista são esquecidos.
pub fn digitar(conn: &Connection, enderecos: &[String], agora_ms: i64) -> Resultado<()> {
    for e in enderecos {
        conn.execute(
            "INSERT INTO sync_endereco (endereco, digitado, visto_ms) VALUES (?1, 1, ?2)
             ON CONFLICT (endereco) DO UPDATE SET digitado = 1",
            params![e, agora_ms],
        )?;
    }
    let digitados: Vec<String> = {
        let mut c = conn.prepare("SELECT endereco FROM sync_endereco WHERE digitado = 1")?;
        let v = c.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
        v
    };
    for e in digitados.iter().filter(|e| !enderecos.contains(e)) {
        conn.execute("UPDATE sync_endereco SET digitado = 0 WHERE endereco = ?1", [e])?;
    }
    conn.execute("DELETE FROM sync_endereco WHERE digitado = 0 AND dispositivo = ''", [])?;
    Ok(())
}

/// Tira o que envelheceu: caminho aprendido que falhou e está há mais de 7 dias
/// sem notícia, **se** o mesmo caixa tem outro caminho com notícia. (O último
/// caminho de um caixa fica listado para o gerente apagar, mas deixa de ser
/// tentado sozinho — veja `ciclo`.) Digitado nunca sai.
fn limpar(conn: &Connection, agora_ms: i64) -> Resultado<()> {
    let limite = agora_ms - SEM_NOTICIA_MS;
    let apagou = conn.execute(
        "DELETE FROM sync_endereco
          WHERE digitado = 0 AND falhas > 0 AND MAX(visto_ms, ultimo_ok_ms) < ?1
            AND EXISTS (SELECT 1 FROM sync_endereco o
                         WHERE o.dispositivo = sync_endereco.dispositivo AND o.endereco <> sync_endereco.endereco
                           AND MAX(o.visto_ms, o.ultimo_ok_ms) >= ?1)",
        [limite],
    )?;
    if apagou > 0 {
        let pares: Vec<String> = {
            let mut c = conn.prepare("SELECT dispositivo FROM sync_par")?;
            let v = c.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
            v
        };
        for d in pares {
            refazer_endereco_do_par(conn, &d)?;
        }
    }
    Ok(())
}

/// O que o ciclo precisa saber do momento.
#[derive(Debug, Clone)]
pub struct Ambiente {
    /// O `dispositivo` deste caixa.
    pub proprio: String,
    /// As interfaces deste computador agora; `None` = o sistema não soube
    /// listar (nada é descartado nem classificado, como era antes).
    pub interfaces: Option<Vec<Interface>>,
    /// Interfaces de VPN/virtual/celular que o gerente liberou pelo nome.
    pub liberadas: Vec<String>,
    pub agora_ms: i64,
    /// Quanto tempo o ciclo pode gastar começando tentativas com caixas fora do ar.
    pub orcamento: Duration,
}

impl Ambiente {
    pub fn novo(proprio: &str, agora_ms: i64) -> Ambiente {
        Ambiente { proprio: proprio.into(), interfaces: None, liberadas: Vec::new(), agora_ms, orcamento: ORCAMENTO }
    }
}

/// O que uma puxada que funcionou devolve.
#[derive(Debug, Clone)]
pub struct Puxada {
    pub dispositivo: String,
    pub total: usize,
    pub confirmacao: Confirmacao,
}

#[derive(Debug, Clone)]
pub struct Tentativa {
    pub endereco: String,
    pub dispositivo: String,
    pub ok: bool,
    pub erro: String,
}

#[derive(Debug, Clone, Default)]
pub struct Resumo {
    pub tentativas: Vec<Tentativa>,
    /// Quantos caixas fora do ar (ou que falharam) foram tentados.
    pub mortos_tentados: usize,
    /// O orçamento de tempo acabou antes de tentar todos os que faltavam.
    pub parou_por_tempo: bool,
}

struct Grupo {
    chave: String,
    regs: Vec<Registro>,
    /// Está bem: puxou há pouco sem falhar, ou anunciou há pouco.
    ativo: bool,
    melhor_ok: i64,
    ultima_noticia: i64,
    menos_tentado: i64,
}

fn agrupar(todas: Vec<Registro>, agora_ms: i64) -> Vec<Grupo> {
    let mut mapa: HashMap<String, Vec<Registro>> = HashMap::new();
    for r in todas {
        let chave = if r.dispositivo.is_empty() { format!("?{}", r.endereco) } else { r.dispositivo.clone() };
        mapa.entry(chave).or_default().push(r);
    }
    let mut grupos: Vec<Grupo> = mapa
        .into_iter()
        .map(|(chave, regs)| {
            let ativo = regs.iter().any(|r| {
                (r.ultimo_ok_ms > 0 && r.falhas == 0)
                    || (agora_ms - r.visto_ms <= FRESCO_MS && r.visto_ms > 0 && !r.digitado)
            });
            Grupo {
                melhor_ok: regs.iter().map(|r| r.ultimo_ok_ms).max().unwrap_or(0),
                ultima_noticia: regs.iter().map(|r| r.visto_ms).max().unwrap_or(0),
                menos_tentado: regs.iter().map(|r| r.tentado_ms).min().unwrap_or(0),
                chave,
                regs,
                ativo,
            }
        })
        .collect();
    // Quem está bem primeiro (o que funcionou há menos tempo à frente); depois os
    // outros, os menos tentados primeiro — assim todos têm a sua vez, em rodízio.
    grupos.sort_by(|a, b| {
        b.ativo
            .cmp(&a.ativo)
            .then_with(|| {
                if a.ativo {
                    b.melhor_ok.cmp(&a.melhor_ok).then(b.ultima_noticia.cmp(&a.ultima_noticia))
                } else {
                    a.menos_tentado.cmp(&b.menos_tentado)
                }
            })
            .then(a.chave.cmp(&b.chave))
    });
    grupos
}

fn candidatos(g: &Grupo, amb: &Ambiente) -> Vec<Caminho> {
    let interfaces = amb.interfaces.as_deref();
    let validos: Vec<Caminho> = g
        .regs
        .iter()
        .filter(|r| r.digitado || amb.agora_ms - r.visto_ms.max(r.ultimo_ok_ms) <= SEM_NOTICIA_MS)
        .filter(|r| r.digitado || rede_local::caminho_aprendido_vale(interfaces, &r.endereco, &amb.liberadas))
        .map(|r| Caminho {
            endereco: r.endereco.clone(),
            digitado: r.digitado,
            visto_ms: r.visto_ms,
            ultimo_ok_ms: r.ultimo_ok_ms,
            falhas: r.falhas,
            // O relógio voltou. Uma tentativa ainda no futuro não pode manter
            // a rota suspensa. Preservar a pausa maior do próprio caixa.
            proxima_ms: if r.tentado_ms > amb.agora_ms
                || r.proxima_ms.saturating_sub(amb.agora_ms) > ESPERA_DO_PROPRIO_MS
            {
                0
            } else {
                r.proxima_ms
            },
        })
        .collect();
    rede_local::ordenar(&validos, interfaces, amb.agora_ms)
}

/// Uma retirada usa as mesmas interfaces e destinos do ciclo normal. A espera
/// após falhas só é ignorada nesta tentativa, sem alterar o histórico da rota.
pub(super) fn rotas_de_retirada(conn: &Connection, amb: &Ambiente) -> Resultado<Vec<Vec<String>>> {
    let mut rotas = Vec::new();
    for mut grupo in agrupar(todas(conn)?, amb.agora_ms) {
        for r in &mut grupo.regs {
            r.proxima_ms = 0;
        }
        let enderecos: Vec<_> = candidatos(&grupo, amb).into_iter().map(|c| c.endereco).collect();
        if !enderecos.is_empty() {
            rotas.push(enderecos);
        }
    }
    Ok(rotas)
}

fn curto(t: &str) -> String {
    let t: String = t.chars().take(160).collect();
    t.replace(['\n', '\r'], " ")
}

fn marcar_ok(conn: &Connection, amb: &Ambiente, endereco: &str, p: &Puxada, saida: Option<&Saida>) -> Resultado<()> {
    let confirmada = saida.is_some_and(|s| p.confirmacao.confirmada(s));
    let interface = if confirmada {
        rede_local::tipo_do_caminho(amb.interfaces.as_deref(), endereco).rotulo().to_string()
    } else {
        String::new()
    };
    let antes = linha(conn, endereco)?;
    if saida.is_some() && !confirmada && antes.as_ref().is_none_or(|a| a.confirmada || a.ultimo_ok_ms == 0) {
        crate::registro::anotar(&format!(
            "troca de dados: a conexão a um caixa não saiu pela interface planejada (caminho não confirmado, {})",
            rede_local::ip_do_endereco(endereco).map_or_else(String::new, |ip| ip.to_string())
        ));
    }
    let dispositivo =
        if p.dispositivo.is_empty() { antes.map(|a| a.dispositivo).unwrap_or_default() } else { p.dispositivo.clone() };
    conn.execute(
        "UPDATE sync_endereco SET dispositivo = ?2, falhas = 0, proxima_ms = 0, ultimo_ok_ms = ?3, tentado_ms = ?3,
                erro = '', interface = ?4, confirmada = ?5
          WHERE endereco = ?1",
        params![endereco, dispositivo, amb.agora_ms, interface, confirmada as i64],
    )?;
    if !dispositivo.is_empty() {
        conn.execute("UPDATE sync_par SET endereco = ?2 WHERE dispositivo = ?1", params![dispositivo, endereco])?;
    }
    Ok(())
}

/// 010 (T024a, V7 do 26a, com a emenda E-99): o erro do programa ou do banco na troca com um caixa (o TLS, por
/// exemplo). O ciclo tenta de novo sozinho.
pub const TEXTO_TROCA_FALHOU: &str =
    "Não deu para trocar os dados com este caixa agora. O Rustinho tenta de novo sozinho.";
/// 010 (T024a, E-99 B-3): o erro de rede sem causa conhecida, no ciclo (que tenta de novo sozinho; o "Tente de novo"
/// da frase do `rede()` não serve aqui).
pub const TEXTO_REDE_OUTRO_CICLO: &str = "Não deu para falar com este caixa agora. O Rustinho tenta de novo sozinho.";
/// O que o ciclo acrescenta às frases de rede com causa.
const TENTA_SOZINHO: &str = " O Rustinho tenta de novo sozinho.";

/// 010 (T024a): o que o ciclo grava para a tela de uma falha com o caixa de `endereco`. O erro do programa e o do banco
/// vão ao registro (uma linha enquanto o texto não muda; E-99, M-4) e viram `TEXTO_TROCA_FALHOU`; as frases do erro
/// de rede ganham a promessa de que o Rustinho tenta de novo; o resto (as frases de validação, já em português) passa
/// como está.
fn texto_da_tela(e: &Erro, endereco: &str) -> String {
    use crate::rede_local::{TEXTO_REDE_CAIU, TEXTO_REDE_NAO_RESPONDEU, TEXTO_REDE_OUTRO, TEXTO_REDE_SEM_REDE};
    if matches!(e, Erro::Interno(_) | Erro::Banco(_)) {
        crate::registro::anotar_limitado(&format!("troca:{endereco}"), &format!("troca de dados com {endereco}: {e}"));
        return TEXTO_TROCA_FALHOU.to_string();
    }
    let t = e.to_string();
    if t == TEXTO_REDE_OUTRO {
        TEXTO_REDE_OUTRO_CICLO.to_string()
    } else if [TEXTO_REDE_NAO_RESPONDEU, TEXTO_REDE_CAIU, TEXTO_REDE_SEM_REDE].contains(&t.as_str()) {
        format!("{t}{TENTA_SOZINHO}")
    } else {
        t
    }
}

/// `e` é o erro como veio (a decisão de "é deste mesmo caixa" é sobre ele); `tela` é o texto para a tela.
fn marcar_falha(conn: &Connection, amb: &Ambiente, endereco: &str, e: &Erro, tela: &str) -> Resultado<()> {
    let proprio = e.to_string().contains(ESTE_MESMO_CAIXA);
    let erro = curto(tela);
    if proprio {
        // Outra interface deste mesmo caixa: não é falha de caminho de ninguém.
        conn.execute(
            "UPDATE sync_endereco SET tentado_ms = ?2, proxima_ms = ?3, erro = ?4 WHERE endereco = ?1",
            params![endereco, amb.agora_ms, amb.agora_ms + ESPERA_DO_PROPRIO_MS, erro],
        )?;
        return Ok(());
    }
    let falhas: i64 = conn
        .query_row("SELECT falhas FROM sync_endereco WHERE endereco = ?1", [endereco], |l| l.get(0))
        .optional()?
        .unwrap_or(0)
        + 1;
    conn.execute(
        "UPDATE sync_endereco SET falhas = ?2, tentado_ms = ?3, proxima_ms = ?4, erro = ?5, confirmada = 0, interface = ''
          WHERE endereco = ?1",
        params![endereco, falhas, amb.agora_ms, amb.agora_ms + rede_local::espera_ms(falhas), erro],
    )?;
    Ok(())
}

/// Um ciclo de puxada. `puxar(endereco, saida)` faz a troca de verdade com o
/// caixa daquele endereço, saindo pela `saida` planejada.
///
/// - os caixas que estão bem vão primeiro; os fora do ar, em rodízio e em
///   número limitado (`MORTOS_POR_CICLO`), enquanto o `orcamento` de tempo durar;
/// - de cada caixa, um caminho de cada vez: o primeiro que funcionar encerra a
///   vez dele; o que falhar entra em espera (8, 16, 30 s) e o próximo é
///   tentado no mesmo ciclo (até 3);
/// - um caminho cuja interface sumiu deste computador nem é tentado.
pub fn ciclo<G>(
    conn: &Connection,
    amb: &Ambiente,
    parar: &dyn Fn() -> bool,
    travar: impl Fn() -> G,
    puxar: &mut dyn FnMut(&str, Option<&Saida>) -> Resultado<Puxada>,
) -> Resumo {
    let mut resumo = Resumo::default();
    let preparo = {
        let _t = travar();
        limpar(conn, amb.agora_ms).and_then(|_| todas(conn))
    };
    let Ok(todas) = preparo else { return resumo };
    // T-109: o orçamento vale para o tempo gasto tentando caixas fora do ar, não para
    // eventual espera pela trava global no preparo (ex.: restauração de backup em curso).
    let inicio = Instant::now();
    for g in agrupar(todas, amb.agora_ms) {
        if parar() {
            break;
        }
        let cands = candidatos(&g, amb);
        if cands.is_empty() {
            continue;
        }
        if !g.ativo {
            if resumo.mortos_tentados >= MORTOS_POR_CICLO {
                continue;
            }
            if inicio.elapsed() >= amb.orcamento {
                resumo.parou_por_tempo = true;
                continue;
            }
        }
        let mut deu_certo = false;
        let mut ultimo_erro = String::new();
        for c in cands {
            if parar() || (!g.ativo && inicio.elapsed() >= amb.orcamento) {
                if !g.ativo {
                    resumo.parou_por_tempo = true;
                }
                break;
            }
            let saida = rede_local::saida_para(amb.interfaces.as_deref(), &c.endereco);
            let r = puxar(&c.endereco, saida.as_ref());
            let _t = travar();
            match r {
                Ok(p) => {
                    let _ = marcar_ok(conn, amb, &c.endereco, &p, saida.as_ref());
                    resumo.tentativas.push(Tentativa {
                        endereco: c.endereco.clone(),
                        dispositivo: p.dispositivo,
                        ok: true,
                        erro: String::new(),
                    });
                    deu_certo = true;
                    break;
                }
                Err(e) => {
                    // 010 (T024a): a mesma cópia de tela vai ao caminho, à tentativa e ao caixa.
                    let texto = curto(&texto_da_tela(&e, &c.endereco));
                    let _ = marcar_falha(conn, amb, &c.endereco, &e, &texto);
                    resumo.tentativas.push(Tentativa {
                        endereco: c.endereco.clone(),
                        dispositivo: String::new(),
                        ok: false,
                        erro: texto.clone(),
                    });
                    ultimo_erro = texto;
                }
            }
        }
        if !deu_certo && !ultimo_erro.is_empty() {
            // O que aparece para o caixa: o erro da última tentativa.
            let _t = travar();
            let dispositivo = g.regs.iter().find(|r| !r.dispositivo.is_empty()).map(|r| r.dispositivo.clone());
            if let Some(d) = dispositivo {
                let _ = conn.execute("UPDATE sync_par SET erro = ?2 WHERE dispositivo = ?1", params![d, ultimo_erro]);
            }
        }
        if !g.ativo || !deu_certo {
            resumo.mortos_tentados += 1;
        }
    }
    resumo
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::erro::{Erro, Resultado};
    use crate::rede_local::{Confirmacao, Interface, Saida, Tipo};
    use crate::sync::{self, Motor};
    use crate::teste_rede::{porta_livre, Encaminhador, Modo};
    use crate::{config, estoque, produtos, usuarios};
    use rusqlite::Connection;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};

    const T0: i64 = 1_800_000_000_000;
    const CABO: &str = "10.0.1.5:47810";
    const WIFI: &str = "10.0.2.5:47810";

    fn interfaces(com_cabo: bool) -> Vec<Interface> {
        let mut v = vec![Interface::de_teste("wlan0", [10, 0, 2, 9], 24, Tipo::Wifi)];
        if com_cabo {
            v.insert(0, Interface::de_teste("eno1", [10, 0, 1, 9], 24, Tipo::Cabo));
        }
        v
    }

    fn ambiente(agora: i64, com_cabo: bool) -> Ambiente {
        let mut a = Ambiente::novo("eu", agora);
        a.interfaces = Some(interfaces(com_cabo));
        a
    }

    fn nada() -> Confirmacao {
        Confirmacao { preso_ao_ip: false, preso_a_interface: None, local: None }
    }

    /// Roda um ciclo em que `decide(endereco)` diz o que acontece com cada
    /// caminho (sem rede nenhuma): Ok = puxou, Err = falhou.
    fn rodar_com(conn: &Connection, a: &Ambiente, decide: impl Fn(&str) -> Resultado<()>) -> Resumo {
        let mut puxar = |e: &str, _s: Option<&Saida>| -> Resultado<Puxada> {
            decide(e)?;
            let dispositivo = linha(conn, e).unwrap().map(|l| l.dispositivo).unwrap_or_default();
            Ok(Puxada { dispositivo, total: 0, confirmacao: nada() })
        };
        ciclo(conn, a, &|| false, sync::travar, &mut puxar)
    }

    fn rodar(conn: &Connection, a: &Ambiente, vivos: &[&str]) -> Resumo {
        rodar_com(
            conn,
            a,
            |e| {
                if vivos.contains(&e) {
                    Ok(())
                } else {
                    Err(Erro::validacao("Falha na rede: sem rota"))
                }
            },
        )
    }

    fn tentados(r: &Resumo) -> Vec<&str> {
        r.tentativas.iter().map(|t| t.endereco.as_str()).collect()
    }

    fn l(conn: &Connection, e: &str) -> Registro {
        linha(conn, e).unwrap().unwrap_or_else(|| panic!("sem caminho {e}"))
    }

    // ------------------------------------------------------------------
    // Registro de caminhos
    // ------------------------------------------------------------------

    /// T-04 · CA-D2, CA-I1: dois anúncios do mesmo dispositivo por origens
    /// diferentes são **um** par com dois caminhos; outro dispositivo, outro par.
    #[test]
    fn t04_dois_enderecos_do_mesmo_caixa_sao_um_par() {
        let b = Banco::em_memoria().unwrap();
        aprender(&b.conn, "d1", "Caixa 2", CABO, T0).unwrap();
        aprender(&b.conn, "d1", "Caixa 2", WIFI, T0 + 10).unwrap();
        aprender(&b.conn, "d2", "Caixa 3", "10.0.1.6:47810", T0 + 20).unwrap();
        aprender(&b.conn, "d1", "Caixa 2", CABO, T0 + 30).unwrap(); // repetido: não duplica
        let pares = sync::pares(&b.conn).unwrap();
        assert_eq!(pares.len(), 2);
        let d1 = pares.iter().find(|p| p.dispositivo == "d1").unwrap();
        let d2 = pares.iter().find(|p| p.dispositivo == "d2").unwrap();
        assert_eq!((d1.caminhos.len(), d2.caminhos.len()), (2, 1));
        assert_eq!(l(&b.conn, CABO).visto_ms, T0 + 30);
    }

    /// T-14 · CA-I3: o endereço passou a ser de outro caixa (o DHCP reaproveitou
    /// o IP): não herda contador nem histórico do anterior, e o anterior não perde o dele.
    #[test]
    fn t14_endereco_que_mudou_de_dono_nao_herda_contador() {
        let b = Banco::em_memoria().unwrap();
        aprender(&b.conn, "d1", "Caixa 2", CABO, T0).unwrap();
        b.conn.execute("UPDATE sync_par SET cursor = 50, marca = 'm50' WHERE dispositivo = 'd1'", []).unwrap();
        b.conn
            .execute(
                "UPDATE sync_endereco SET falhas = 2, erro = 'antigo', ultimo_ok_ms = 5 WHERE endereco = ?1",
                [CABO],
            )
            .unwrap();
        aprender(&b.conn, "d3", "Caixa 4", CABO, T0 + 100).unwrap();
        let r = l(&b.conn, CABO);
        assert_eq!((r.dispositivo.as_str(), r.falhas, r.erro.as_str(), r.ultimo_ok_ms), ("d3", 0, "", 0));
        let cursor = |d: &str| -> i64 {
            b.conn.query_row("SELECT cursor FROM sync_par WHERE dispositivo = ?1", [d], |x| x.get(0)).unwrap()
        };
        assert_eq!((cursor("d1"), cursor("d3")), (50, 0), "cada um com o seu contador");
        let pares = sync::pares(&b.conn).unwrap();
        assert_eq!(pares.iter().find(|p| p.dispositivo == "d1").unwrap().caminhos.len(), 0);
    }

    #[test]
    fn tro13_acerto_do_relogio_libera_rota_sem_ignorar_esperas_normais() {
        for digitado in [true, false] {
            let b = Banco::em_memoria().unwrap();
            let futuro = T0 + 3_600_000;
            if digitado {
                digitar(&b.conn, &[CABO.to_string()], futuro).unwrap();
            } else {
                aprender(&b.conn, "d1", "Caixa 2", CABO, futuro).unwrap();
            }
            assert!(tentados(&rodar(&b.conn, &ambiente(futuro, true), &[])).contains(&CABO));
            assert!(tentados(&rodar(&b.conn, &ambiente(futuro + 100, true), &[])).is_empty());
            assert!(
                tentados(&rodar(&b.conn, &ambiente(T0, true), &[CABO])).contains(&CABO),
                "a rota continuou presa no futuro, digitada = {digitado}"
            );
            assert_eq!(l(&b.conn, CABO).proxima_ms, 0);
            rodar_com(&b.conn, &ambiente(T0 + 1, true), |_| Err(Erro::validacao(ESTE_MESMO_CAIXA)));
            assert!(
                tentados(&rodar(&b.conn, &ambiente(T0 + 60_000, true), &[])).is_empty(),
                "a pausa normal do próprio caixa continua valendo"
            );
            assert!(tentados(&rodar(&b.conn, &ambiente(T0 + 600_000, true), &[])).is_empty());
            assert!(tentados(&rodar(&b.conn, &ambiente(T0 + 600_001, true), &[CABO])).contains(&CABO));
        }
    }

    /// Um anúncio vindo do caminho zera a espera dele (o outro caixa está lá).
    #[test]
    fn anuncio_zera_a_espera_do_caminho() {
        let b = Banco::em_memoria().unwrap();
        aprender(&b.conn, "d1", "Caixa 2", CABO, T0).unwrap();
        rodar(&b.conn, &ambiente(T0, true), &[]);
        assert!(l(&b.conn, CABO).proxima_ms > T0);
        aprender(&b.conn, "d1", "Caixa 2", CABO, T0 + 1_000).unwrap();
        assert_eq!(l(&b.conn, CABO).proxima_ms, 0);
    }

    // ------------------------------------------------------------------
    // Ordem, falha e espera
    // ------------------------------------------------------------------

    /// T-06, CA-R1, CA-R6: o cabo vai primeiro mesmo com o Wi-Fi mais recente;
    /// um caminho por par em cada ciclo.
    #[test]
    fn t06_um_caminho_por_par_e_cabo_primeiro() {
        let b = Banco::em_memoria().unwrap();
        aprender(&b.conn, "d1", "Caixa 2", CABO, T0).unwrap();
        aprender(&b.conn, "d1", "Caixa 2", WIFI, T0 + 500).unwrap();
        let r = rodar(&b.conn, &ambiente(T0 + 1_000, true), &[CABO, WIFI]);
        assert_eq!(tentados(&r), [CABO], "só o cabo, e só ele");
        assert!(r.tentativas[0].ok);
        assert!(l(&b.conn, CABO).ultimo_ok_ms == T0 + 1_000);
    }

    /// T-07 · CA-R2 e T-08 · CA-R3 (com relógio injetado): cabo caído → o mesmo
    /// ciclo entrega pelo Wi-Fi; o cabo espera 8, 16 e 30 s; ao voltar, reassume.
    #[test]
    fn t07_t08_falha_no_cabo_usa_o_wifi_e_o_cabo_reassume() {
        let b = Banco::em_memoria().unwrap();
        aprender(&b.conn, "d1", "Caixa 2", CABO, T0).unwrap();
        aprender(&b.conn, "d1", "Caixa 2", WIFI, T0).unwrap();
        let r = rodar(&b.conn, &ambiente(T0, true), &[WIFI]);
        assert_eq!(tentados(&r), [CABO, WIFI]);
        assert_eq!((r.tentativas[0].ok, r.tentativas[1].ok), (false, true));
        let c = l(&b.conn, CABO);
        assert_eq!((c.falhas, c.proxima_ms), (1, T0 + 8_000));
        assert!(c.erro.contains("sem rota"), "{}", c.erro);

        // dentro da espera o cabo nem é tentado
        let r = rodar(&b.conn, &ambiente(T0 + 5_000, true), &[WIFI]);
        assert_eq!(tentados(&r), [WIFI]);
        // 8 s: tenta, falha de novo, agora espera 16 s
        let r = rodar(&b.conn, &ambiente(T0 + 8_000, true), &[WIFI]);
        assert_eq!(tentados(&r), [CABO, WIFI]);
        assert_eq!((l(&b.conn, CABO).falhas, l(&b.conn, CABO).proxima_ms), (2, T0 + 24_000));
        // 24 s: terceira falha, espera 30 s (o máximo)
        rodar(&b.conn, &ambiente(T0 + 24_000, true), &[WIFI]);
        assert_eq!((l(&b.conn, CABO).falhas, l(&b.conn, CABO).proxima_ms), (3, T0 + 54_000));
        rodar(&b.conn, &ambiente(T0 + 54_000, true), &[WIFI]);
        assert_eq!(l(&b.conn, CABO).proxima_ms, T0 + 84_000, "nunca passa de 30 s");
        // o cabo volta: na primeira tentativa depois da espera, funciona e é o preferido de novo
        let r = rodar(&b.conn, &ambiente(T0 + 84_000, true), &[CABO, WIFI]);
        assert_eq!(tentados(&r), [CABO]);
        assert_eq!(l(&b.conn, CABO).falhas, 0);
        let r = rodar(&b.conn, &ambiente(T0 + 88_000, true), &[CABO, WIFI]);
        assert_eq!(tentados(&r), [CABO], "o cabo reassumiu");
    }

    /// T-09 e T-26 · CA-R4: a interface do cabo some da lista entre dois ciclos;
    /// o ciclo seguinte não tenta o endereço dela (não gasta o tempo-limite da
    /// conexão) e entrega pelo outro caminho.
    #[test]
    fn t09_t26_interface_que_sumiu_nao_e_tentada() {
        let b = Banco::em_memoria().unwrap();
        aprender(&b.conn, "d1", "Caixa 2", CABO, T0).unwrap();
        aprender(&b.conn, "d1", "Caixa 2", WIFI, T0).unwrap();
        assert_eq!(tentados(&rodar(&b.conn, &ambiente(T0, true), &[CABO, WIFI])), [CABO]);
        // cabo desconectado: o cabo nem entra na lista; se fosse tentado, este teste trava 3 s
        let inicio = Instant::now();
        let mut puxar = |e: &str, _s: Option<&Saida>| -> Resultado<Puxada> {
            assert_ne!(e, CABO, "o caminho do cabo desconectado foi tentado");
            Ok(Puxada { dispositivo: "d1".into(), total: 0, confirmacao: nada() })
        };
        let r = ciclo(&b.conn, &ambiente(T0 + 4_000, false), &|| false, sync::travar, &mut puxar);
        assert_eq!(tentados(&r), [WIFI]);
        assert!(inicio.elapsed() < Duration::from_millis(500), "{:?}", inicio.elapsed());
        // cabo plugado de novo: volta a ser o preferido
        assert_eq!(tentados(&rodar(&b.conn, &ambiente(T0 + 8_000, true), &[CABO, WIFI])), [CABO]);
    }

    /// T-15 · CA-I4: o endereço é deste mesmo caixa (outra interface dele): o
    /// caminho espera muito, não conta como falha e não vira par.
    #[test]
    fn t15_endereco_proprio_nao_vira_par_nem_penaliza() {
        let b = Banco::em_memoria().unwrap();
        digitar(&b.conn, &["10.0.9.9:47810".to_string()], T0).unwrap();
        aprender(&b.conn, "d1", "Caixa 2", CABO, T0).unwrap();
        let r = rodar_com(&b.conn, &ambiente(T0, true), |e| {
            if e == "10.0.9.9:47810" {
                Err(Erro::validacao(ESTE_MESMO_CAIXA))
            } else {
                Ok(())
            }
        });
        assert!(tentados(&r).contains(&"10.0.9.9:47810"));
        let p = l(&b.conn, "10.0.9.9:47810");
        assert_eq!(p.falhas, 0, "não é falha de caminho");
        assert!(p.proxima_ms >= T0 + 300_000, "espera longa: {}", p.proxima_ms);
        assert!(p.erro.contains("deste mesmo caixa"));
        assert_eq!(sync::pares(&b.conn).unwrap().len(), 1, "só o outro caixa é par");
        // o caminho do outro caixa não foi afetado
        assert_eq!((l(&b.conn, CABO).falhas, l(&b.conn, CABO).proxima_ms), (0, 0));
    }

    /// CA-D4: o que o gerente digita vira caminho; o que sai da lista deixa de
    /// ser "digitado" (e some se nunca conversou); o que já conversou fica como
    /// um caminho aprendido qualquer.
    #[test]
    fn digitar_e_tirar_da_lista() {
        let b = Banco::em_memoria().unwrap();
        let (x, y) = ("10.4.0.1:47810".to_string(), "10.4.0.2:47810".to_string());
        digitar(&b.conn, &[x.clone(), y.clone()], T0).unwrap();
        assert!(l(&b.conn, &x).digitado && l(&b.conn, &y).digitado);
        b.conn.execute("UPDATE sync_endereco SET dispositivo = 'd9' WHERE endereco = ?1", [&y]).unwrap(); // y já conversou
        digitar(&b.conn, std::slice::from_ref(&x), T0 + 1).unwrap();
        assert!(l(&b.conn, &x).digitado);
        assert!(!l(&b.conn, &y).digitado, "deixou de ser digitado, mas conversou: fica como aprendido");
        digitar(&b.conn, &[], T0 + 2).unwrap();
        assert!(linha(&b.conn, &x).unwrap().is_none(), "nunca conversou e saiu da lista: some");
        assert!(linha(&b.conn, &y).unwrap().is_some());
    }

    /// T-17 · CA-R5: o IP do par mudou; o novo é aprendido, o velho some só
    /// depois de falhar **e** de 7 dias sem notícia; o digitado nunca some;
    /// o contador é preservado.
    #[test]
    fn t17_ip_que_mudou_e_expiracao() {
        const DIA: i64 = 86_400_000;
        let b = Banco::em_memoria().unwrap();
        aprender(&b.conn, "d1", "Caixa 2", CABO, T0).unwrap();
        rodar(&b.conn, &ambiente(T0, true), &[CABO]);
        b.conn.execute("UPDATE sync_par SET cursor = 40 WHERE dispositivo = 'd1'", []).unwrap();
        let novo = "10.0.1.77:47810";
        aprender(&b.conn, "d1", "Caixa 2", novo, T0 + 1_000).unwrap();
        // o velho falha; o novo atende, no mesmo ciclo
        let r = rodar(&b.conn, &ambiente(T0 + 2_000, true), &[novo]);
        assert_eq!(tentados(&r), [CABO, novo]);
        assert_eq!(l(&b.conn, novo).falhas, 0);
        // digitado também de d1, e também falhando
        digitar(&b.conn, &["10.0.5.5:47810".to_string()], T0).unwrap();
        b.conn
            .execute("UPDATE sync_endereco SET dispositivo = 'd1', falhas = 3 WHERE endereco = '10.0.5.5:47810'", [])
            .unwrap();
        // passam 8 dias; o novo continua funcionando (visto e ok recentes)
        let depois = T0 + 8 * DIA;
        aprender(&b.conn, "d1", "Caixa 2", novo, depois - 1_000).unwrap();
        let r = rodar(&b.conn, &ambiente(depois, true), &[novo]);
        assert_eq!(tentados(&r)[0], novo.to_string().as_str(), "o que funciona vai primeiro");
        assert!(linha(&b.conn, CABO).unwrap().is_none(), "o velho, falho e sem notícia há 7 dias, saiu");
        assert!(linha(&b.conn, "10.0.5.5:47810").unwrap().is_some(), "digitado nunca some sozinho");
        let cursor: i64 =
            b.conn.query_row("SELECT cursor FROM sync_par WHERE dispositivo = 'd1'", [], |x| x.get(0)).unwrap();
        assert_eq!(cursor, 40);
    }

    // ------------------------------------------------------------------
    // Dezenas de caixas fora do ar
    // ------------------------------------------------------------------

    fn caixas_mortos(b: &Banco, n: usize) {
        for i in 0..n {
            // anunciaram há uma hora e nunca mais: fora do ar
            aprender(
                &b.conn,
                &format!("morto{i:02}"),
                &format!("Morto {i}"),
                &format!("10.1.{i}.5:47810"),
                T0 - 3_600_000,
            )
            .unwrap();
        }
    }

    /// T-25 · CA-B1: quem respondeu há pouco primeiro; quem nunca respondeu
    /// por último; rodízio entre os mortos (ninguém fica sem vez).
    #[test]
    fn t25_ordem_dos_pares_e_rodizio_entre_os_mortos() {
        let b = Banco::em_memoria().unwrap();
        aprender(&b.conn, "bom1", "Bom 1", "10.2.1.5:47810", T0).unwrap();
        aprender(&b.conn, "bom2", "Bom 2", "10.2.2.5:47810", T0).unwrap();
        b.conn.execute("UPDATE sync_endereco SET ultimo_ok_ms = 100 WHERE endereco = '10.2.1.5:47810'", []).unwrap();
        b.conn.execute("UPDATE sync_endereco SET ultimo_ok_ms = 200 WHERE endereco = '10.2.2.5:47810'", []).unwrap();
        caixas_mortos(&b, 6);
        let vivos = ["10.2.1.5:47810", "10.2.2.5:47810"];
        let r1 = rodar(&b.conn, &Ambiente::novo("eu", T0), &vivos);
        let t1 = tentados(&r1);
        assert_eq!(&t1[..2], ["10.2.2.5:47810", "10.2.1.5:47810"], "o que respondeu há menos tempo primeiro");
        assert_eq!(t1.len(), 2 + MORTOS_POR_CICLO, "só alguns mortos por ciclo: {t1:?}");
        // o ciclo seguinte (depois da espera) começa pelos mortos que ainda não tiveram vez
        let r2 = rodar(&b.conn, &Ambiente::novo("eu", T0 + 60_000), &vivos);
        let t2 = tentados(&r2);
        let novos: Vec<&&str> = t2[2..].iter().filter(|e| !t1.contains(e)).collect();
        assert_eq!(novos.len(), 6 - MORTOS_POR_CICLO, "os dois que faltavam entraram: {t2:?}");
        assert_eq!(
            &t2[2..2 + novos.len()],
            novos.iter().map(|e| **e).collect::<Vec<_>>().as_slice(),
            "e foram os primeiros"
        );
    }

    /// T-34, T-36 · CA-B1, CA-B2, CA-B4: 40 caixas mortos e 1 saudável. O
    /// saudável sincroniza no primeiro ciclo; o ciclo tem limite de tempo;
    /// nunca há duas conexões ao mesmo tempo; as linhas não crescem.
    #[test]
    fn t34_t36_quarenta_mortos_e_um_saudavel() {
        let b = Banco::em_memoria().unwrap();
        caixas_mortos(&b, 40);
        aprender(&b.conn, "bom", "Bom", "10.2.1.5:47810", T0).unwrap();
        let ao_mesmo_tempo = Arc::new(AtomicUsize::new(0));
        let maximo = Arc::new(AtomicUsize::new(0));
        let rodada = |agora: i64, orcamento: Duration| {
            let mut a = Ambiente::novo("eu", agora);
            a.orcamento = orcamento;
            let (m, mx) = (ao_mesmo_tempo.clone(), maximo.clone());
            let mut puxar = |e: &str, _s: Option<&Saida>| -> Resultado<Puxada> {
                let agora = m.fetch_add(1, Ordering::SeqCst) + 1;
                mx.fetch_max(agora, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(100)); // um "tempo-limite" encolhido
                m.fetch_sub(1, Ordering::SeqCst);
                if e.starts_with("10.2.") {
                    Ok(Puxada { dispositivo: "bom".into(), total: 0, confirmacao: nada() })
                } else {
                    Err(Erro::validacao("Falha na rede: tempo esgotado"))
                }
            };
            let inicio = Instant::now();
            let r = ciclo(&b.conn, &a, &|| false, sync::travar, &mut puxar);
            (r, inicio.elapsed())
        };
        let (r, _) = rodada(T0, Duration::from_secs(60));
        assert_eq!(tentados(&r)[0], "10.2.1.5:47810", "o saudável é o primeiro");
        assert!(r.tentativas[0].ok);
        assert_eq!(r.mortos_tentados, MORTOS_POR_CICLO, "no máximo {MORTOS_POR_CICLO} mortos por ciclo");
        // com o orçamento curto, o ciclo para por tempo (e o saudável ainda foi o primeiro)
        let (r, duracao) = rodada(T0 + 120_000, Duration::from_millis(250));
        assert!(r.parou_por_tempo);
        assert_eq!(tentados(&r)[0], "10.2.1.5:47810");
        assert!(duracao < Duration::from_millis(900), "{duracao:?}");
        assert_eq!(maximo.load(Ordering::SeqCst), 1, "uma conexão de cada vez, não uma por caixa");
        // em cinco ciclos todos os mortos tiveram vez, as linhas não cresceram e o erro é um texto só
        for i in 1..=12 {
            rodada(T0 + 120_000 + i * 60_000, Duration::from_secs(60));
        }
        let n: i64 = b.conn.query_row("SELECT COUNT(*) FROM sync_endereco", [], |x| x.get(0)).unwrap();
        assert_eq!(n, 41);
        let sem_vez: i64 =
            b.conn.query_row("SELECT COUNT(*) FROM sync_endereco WHERE tentado_ms = 0", [], |x| x.get(0)).unwrap();
        assert_eq!(sem_vez, 0, "ninguém ficou sem vez");
        let erro_mais_longo: i64 =
            b.conn.query_row("SELECT MAX(LENGTH(erro)) FROM sync_endereco", [], |x| x.get(0)).unwrap();
        assert!(erro_mais_longo < 200);
    }

    /// T-35 · CA-B3: durante um ciclo cheio de mortos, uma gravação feita por
    /// outra conexão ao mesmo arquivo conclui rápido: o ciclo não segura o banco
    /// enquanto espera a rede.
    ///
    /// O-6 (auditoria da 0.9.15): a prova principal não depende mais do relógio.
    /// Enquanto o ciclo "espera a rede" (dentro de cada tentativa), outra
    /// conexão tenta pegar a gravação do banco (`BEGIN IMMEDIATE`): se o ciclo
    /// segurasse o banco, ela falharia, com a máquina livre ou carregada. O
    /// tempo de cada gravação continua medido e anotado na saída.
    ///
    /// 0.9.18: a sonda espera até 1 s (antes, zero). Com espera zero ela
    /// também falhava quando coincidia com uma das gravações do PRÓPRIO teste
    /// (o laço abaixo grava 8 vezes): "database is locked" em paralelo, com a
    /// máquina carregada, sem o ciclo segurar nada. A prova continua certa: a
    /// sonda roda dentro da tarefa do ciclo, então um banco preso pelo ciclo
    /// não seria solto durante a espera e ela falharia do mesmo jeito.
    #[test]
    fn t35_operacoes_locais_continuam_durante_o_ciclo() {
        let pasta = std::env::temp_dir().join(format!("rustinho-caminhos-{}", crate::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let arquivo = pasta.join("rustinho.db");
        let b = Banco::abrir(&arquivo).unwrap();
        caixas_mortos(&b, 20);
        let caminho = arquivo.clone();
        let ciclo_lento = thread::spawn(move || {
            let conn = Connection::open(&caminho).unwrap();
            conn.busy_timeout(Duration::from_secs(10)).unwrap();
            let sonda = Connection::open(&caminho).unwrap();
            sonda.busy_timeout(Duration::from_secs(1)).unwrap();
            let mut presos = Vec::new();
            let mut puxar = |e: &str, _s: Option<&Saida>| -> Resultado<Puxada> {
                // No meio da "espera da rede": o banco tem de estar livre.
                if let Err(x) = sonda.execute_batch("BEGIN IMMEDIATE; ROLLBACK;") {
                    presos.push(format!("{e}: {x}"));
                }
                thread::sleep(Duration::from_millis(250));
                Err(Erro::validacao("Falha na rede: tempo esgotado"))
            };
            let mut a = Ambiente::novo("eu", T0);
            a.orcamento = Duration::from_secs(2);
            let r = ciclo(&conn, &a, &|| false, sync::travar, &mut puxar);
            (r, presos)
        });
        thread::sleep(Duration::from_millis(100));
        let mut piores = Duration::ZERO;
        for i in 0..8 {
            let inicio = Instant::now();
            config::gravar(&b.conn, "teste_local", &i.to_string()).unwrap();
            piores = piores.max(inicio.elapsed());
            thread::sleep(Duration::from_millis(100));
        }
        let (r, presos) = ciclo_lento.join().unwrap();
        assert!(!r.tentativas.is_empty(), "o ciclo estava de fato rodando");
        assert!(presos.is_empty(), "o ciclo segurou o banco enquanto esperava a rede: {presos:?}");
        // Diagnóstico (não reprova): com a máquina livre fica bem abaixo de 200 ms.
        println!("T-35: a gravação local mais lenta durante o ciclo levou {piores:?}");
        std::fs::remove_dir_all(pasta).ok();
    }

    /// T-109: o orçamento de tempo do ciclo vale para as tentativas de rede,
    /// não para a espera da trava no preparo (ex.: restauração de backup em curso).
    /// Usa uma `RwLock` local ao teste (sem adquirir a trava global `TRAVA`),
    /// garantindo isolamento total frente aos testes paralelos de `--lib`.
    #[test]
    fn t109_orcamento_conta_depois_do_preparo() {
        let b = Banco::em_memoria().unwrap();
        caixas_mortos(&b, 6);
        let trava = Arc::new(std::sync::RwLock::new(()));
        let trava_bg = Arc::clone(&trava);
        let (pronto_tx, pronto_rx) = std::sync::mpsc::channel();
        let bloqueio = thread::spawn(move || {
            let _pausa = trava_bg.write().unwrap();
            pronto_tx.send(()).unwrap();
            thread::sleep(Duration::from_millis(400));
        });
        pronto_rx.recv().unwrap();
        let mut a = Ambiente::novo("eu", T0);
        a.orcamento = Duration::from_millis(300);
        let mut puxar = |_e: &str, _s: Option<&Saida>| -> Resultado<Puxada> {
            thread::sleep(Duration::from_millis(120));
            Err(Erro::validacao("Falha na rede: tempo esgotado"))
        };
        let r = ciclo(&b.conn, &a, &|| false, || trava.read().unwrap(), &mut puxar);
        bloqueio.join().unwrap();
        assert!(
            !r.tentativas.is_empty(),
            "T-109: espera no preparo (trava pausada) não pode consumir o orçamento das tentativas de rede"
        );
        assert!(r.parou_por_tempo, "T-109: o orçamento ainda deve limitar as tentativas após o preparo");
        assert!(
            r.tentativas.len() < 6,
            "T-109: o ciclo deve parar pelo orçamento antes de tentar todos os 6 mortos ({} tentativas)",
            r.tentativas.len()
        );
    }

    /// T-37 · CA-B5: um dos mortos volta; é sincronizado sozinho assim que a
    /// espera (no máximo 30 s) acaba, sem reiniciar nada, com o contador dele.
    #[test]
    fn t37_morto_que_volta_sincroniza_sozinho() {
        let b = Banco::em_memoria().unwrap();
        caixas_mortos(&b, 6);
        b.conn.execute("UPDATE sync_par SET cursor = 77 WHERE dispositivo = 'morto03'", []).unwrap();
        let alvo = "10.1.3.5:47810";
        let mut agora = T0;
        for _ in 0..8 {
            rodar(&b.conn, &Ambiente::novo("eu", agora), &[]);
            agora += 4_000;
        }
        // voltou; no pior caso espera 30 s + 1 ciclo de 4 s
        let mut quando = None;
        for passo in 0..=((30_000 + 4_000) / 4_000) {
            let r = rodar(&b.conn, &Ambiente::novo("eu", agora + passo * 4_000), &[alvo]);
            if r.tentativas.iter().any(|t| t.endereco == alvo && t.ok) {
                quando = Some(passo * 4_000);
                break;
            }
        }
        let quando = quando.expect("o caixa que voltou nunca foi tentado");
        assert!(quando <= 34_000, "demorou {quando} ms");
        let cursor: i64 =
            b.conn.query_row("SELECT cursor FROM sync_par WHERE dispositivo = 'morto03'", [], |x| x.get(0)).unwrap();
        assert_eq!(cursor, 77, "o contador dele continua o mesmo");
    }

    /// T-38 · CA-B6: caixa sem notícia há mais de 7 dias deixa de ser tentado
    /// sozinho (continua listado); o digitado continua sendo tentado.
    #[test]
    fn t38_sem_noticia_ha_7_dias_nao_e_mais_tentado() {
        const DIA: i64 = 86_400_000;
        let b = Banco::em_memoria().unwrap();
        aprender(&b.conn, "velho", "Velho", "10.3.1.5:47810", T0).unwrap();
        digitar(&b.conn, &["10.3.2.5:47810".to_string()], T0).unwrap();
        let r = rodar(&b.conn, &Ambiente::novo("eu", T0 + 8 * DIA), &[]);
        assert_eq!(tentados(&r), ["10.3.2.5:47810"], "só o digitado");
        assert!(sync::pares(&b.conn).unwrap().iter().any(|p| p.dispositivo == "velho"), "continua listado");
        // se ele voltar a anunciar, volta a ser tentado
        aprender(&b.conn, "velho", "Velho", "10.3.1.5:47810", T0 + 8 * DIA).unwrap();
        let r = rodar(&b.conn, &Ambiente::novo("eu", T0 + 8 * DIA + 1_000), &[]);
        assert!(tentados(&r).contains(&"10.3.1.5:47810"));
    }

    /// Virtual/celular aprendido pelo anúncio não é tentado sem liberação; o
    /// digitado é sempre usado (CA-A3).
    #[test]
    fn caminho_de_interface_virtual_so_com_liberacao_ou_digitado() {
        let b = Banco::em_memoria().unwrap();
        let mut a = ambiente(T0, true);
        a.interfaces.as_mut().unwrap().push(Interface::de_teste("tailscale0", [100, 100, 1, 1], 24, Tipo::Virtual));
        aprender(&b.conn, "d1", "Caixa 2", "100.100.1.9:47810", T0).unwrap();
        digitar(&b.conn, &["100.100.1.10:47810".to_string()], T0).unwrap();
        let r = rodar(&b.conn, &a, &[]);
        assert_eq!(tentados(&r), ["100.100.1.10:47810"], "só o digitado");
        a.liberadas = vec!["tailscale0".into()];
        a.agora_ms = T0 + 60_000;
        let r = rodar(&b.conn, &a, &[]);
        assert!(tentados(&r).contains(&"100.100.1.9:47810"), "liberada: o aprendido entra");
    }

    // ------------------------------------------------------------------
    // Com servidores de verdade (neste computador, endereços 127.0.0.x)
    // ------------------------------------------------------------------

    struct Caixa {
        caminho: PathBuf,
        banco: Banco,
        /// A gerente da loja da Beta (T006b, D15).
        ana: String,
        /// A porta que este caixa informa (e, depois de `servir`, a que ele
        /// abriu de verdade).
        pt: u16,
        pu: u16,
        servido: bool,
        motor: Option<Motor>,
    }

    fn caminho_novo(nome: &str) -> PathBuf {
        let pasta = std::env::temp_dir().join(format!("rustinho-caminhos-{nome}-{}", crate::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        pasta.join("rustinho.db")
    }

    /// T006b (D15): o caixa A é a loja da Beta (a linha-raiz, um gerente e a troca ligada sem a senha da rede). Como
    /// antes, ele não distribui as faixas de códigos (quem precisa, como o `t20`, configura); o gerente tem outro nome
    /// que o da `faixas::para_testes::configurar` ("Ana").
    fn loja_a() -> Caixa {
        let caminho = caminho_novo("A");
        let banco = Banco::abrir(&caminho).unwrap();
        config::gravar(&banco.conn, "caixa_nome", "A").unwrap();
        let ana = usuarios::criar(&banco.conn, &banco.dispositivo, "Gerente da loja", "1234", true).unwrap().id;
        usuarios::definir_gerente(&banco.conn, &ana, true).unwrap();
        crate::troca::sync::para_testes_beta::virar_loja_da_beta(&banco, &caminho, &ana, "1234").unwrap();
        sync::salvar_ajustes(&banco.conn, true, "").unwrap();
        Caixa { caminho, banco, ana, pt: porta_livre(), pu: porta_livre(), servido: false, motor: None }
    }

    /// T006b (D15): um caixa da loja de `a`, aprovado sem rede (os dados chegam pela troca, como antes).
    fn caixa_da_loja(a: &Caixa, nome: &str) -> Caixa {
        let caminho = caminho_novo(nome);
        let banco = crate::troca::sync::apoio_beta::aprovar_sem_rede(&a.banco, &a.ana, &caminho, nome);
        let ana = a.ana.clone();
        Caixa { caminho, banco, ana, pt: porta_livre(), pu: porta_livre(), servido: false, motor: None }
    }

    impl Caixa {
        /// Liga o servidor deste caixa. A primeira vez com portas escolhidas
        /// pelo sistema na hora de abrir (C8: sem intervalo entre reservar e
        /// usar); depois, de novo nas mesmas (os outros já conhecem o endereço).
        fn servir(&mut self) {
            let (pt, pu) = if self.servido { (self.pt, self.pu) } else { (0, 0) };
            let m = Motor::iniciar(self.caminho.clone(), pt, pu);
            let (pt, pu) = m.portas(Duration::from_secs(10)).expect("as portas do caixa abriram");
            (self.pt, self.pu, self.servido) = (pt, pu, true);
            self.motor = Some(m);
        }
        fn conexao(&self) -> Connection {
            let c = Connection::open(&self.caminho).unwrap();
            c.busy_timeout(Duration::from_secs(10)).unwrap();
            crate::banco::registrar_funcoes(&c).unwrap();
            c
        }
        fn destino(&self) -> std::net::SocketAddr {
            ([127, 0, 0, 1], self.pt).into()
        }
        fn dispositivo(&self) -> String {
            self.banco.dispositivo.clone()
        }
    }

    impl Drop for Caixa {
        fn drop(&mut self) {
            if let Some(mut m) = self.motor.take() {
                m.encerrar(Duration::from_secs(20));
            }
        }
    }

    /// A tem dados (um usuário, uma peça e `n` movimentos de estoque).
    fn popular(a: &Caixa, n: usize) {
        let u = usuarios::criar(&a.banco.conn, &a.banco.dispositivo, "Maria", "balcao-azul-2026", true).unwrap();
        let mut f = produtos::ficha_nova(&a.banco.conn).unwrap();
        f.nome = "Pastilha".into();
        f.custo = "40".into();
        f.estoque_inicial = "5".into();
        let p = produtos::salvar(&a.banco.conn, &a.banco.dispositivo, &u.id, &f).unwrap();
        for i in 0..n {
            estoque::lancar(&a.banco.conn, &a.banco.dispositivo, Some(&u.id), &p, 1000, "compra", &format!("lote {i}"))
                .unwrap();
        }
    }

    /// Os movimentos de estoque (ids) e as peças de cada banco: iguais, sem repetição.
    fn conteudo(c: &Connection) -> (Vec<String>, Vec<String>, i64) {
        let ids = |sql: &str| -> Vec<String> {
            c.prepare(sql).unwrap().query_map([], |l| l.get(0)).unwrap().collect::<Result<_, _>>().unwrap()
        };
        let repetidos: i64 =
            c.query_row("SELECT COUNT(*) - COUNT(DISTINCT id) FROM estoque_movimento", [], |l| l.get(0)).unwrap();
        (ids("SELECT id FROM estoque_movimento ORDER BY id"), ids("SELECT id FROM produto ORDER BY id"), repetidos)
    }

    fn eth_cabo() -> Interface {
        Interface::de_teste("cabo0", [127, 0, 0, 2], 32, Tipo::Cabo)
    }
    fn eth_wifi() -> Interface {
        Interface::de_teste("wlan9", [127, 0, 0, 3], 32, Tipo::Wifi)
    }

    /// Um ciclo de verdade de `b`: usa `puxar_por` com a porta local dele.
    fn ciclo_real(b: &Caixa, agora: i64, ifs: Vec<Interface>) -> Resumo {
        let conn = b.conexao();
        let mut a = Ambiente::novo(&b.dispositivo(), agora);
        a.interfaces = Some(ifs);
        let (caminho, porta) = (b.caminho.clone(), b.pt);
        let mut puxar = |e: &str, s: Option<&Saida>| sync::puxar_por(&caminho, e, porta, None, s);
        ciclo(&conn, &a, &|| false, sync::travar, &mut puxar)
    }

    /// T-07 (real), T-27 e T-28 no ciclo, CA-T1, CA-T4, CA-R3: pelo cabo (127.0.0.2)
    /// e pelo Wi-Fi (127.0.0.3). Cabo cai: o mesmo ciclo entrega pelo Wi-Fi. O cabo
    /// volta: reassume, a conexão sai do IP dele e a tela mostra "cabo".
    #[test]
    fn i01_cabo_cai_wifi_entrega_e_cabo_reassume() {
        let mut a = loja_a();
        popular(&a, 3);
        a.servir();
        let b = caixa_da_loja(&a, "B");
        let mut cabo = Encaminhador::novo([127, 0, 0, 2], a.destino());
        let wifi = Encaminhador::novo([127, 0, 0, 3], a.destino());
        {
            let c = b.conexao();
            aprender(&c, &a.dispositivo(), "A", &cabo.endereco(), T0).unwrap();
            aprender(&c, &a.dispositivo(), "A", &wifi.endereco(), T0).unwrap();
        }
        cabo.fechar();
        let r = ciclo_real(&b, T0, vec![eth_cabo(), eth_wifi()]);
        assert_eq!(tentados(&r), [cabo.endereco(), wifi.endereco()], "{r:?}");
        let (ma, mb) = (conteudo(&a.conexao()), conteudo(&b.conexao()));
        assert_eq!(ma, mb, "os dados chegaram pelo Wi-Fi, completos");
        assert!(!ma.0.is_empty());
        assert_eq!(*wifi.origens.lock().unwrap(), [Ipv4Addr::new(127, 0, 0, 3)], "saiu do IP do Wi-Fi");
        let c = b.conexao();
        assert!(l(&c, &wifi.endereco()).confirmada);
        assert_eq!(l(&c, &wifi.endereco()).interface, "Wi-Fi");

        // o cabo volta; depois da espera é tentado, funciona e reassume
        cabo.abrir();
        let r = ciclo_real(&b, T0 + 8_000, vec![eth_cabo(), eth_wifi()]);
        assert_eq!(tentados(&r), [cabo.endereco()]);
        assert_eq!(*cabo.origens.lock().unwrap(), [Ipv4Addr::new(127, 0, 0, 2)], "saiu do IP do cabo");
        let pares = sync::pares(&c).unwrap();
        assert_eq!(pares.len(), 1, "um par só, com dois caminhos");
        assert_eq!(pares[0].via, "cabo");
        assert_eq!(pares[0].endereco, cabo.endereco());
        assert_eq!(pares[0].caminhos.len(), 2);
    }

    /// T-10 · CA-C1: a resposta cortada em qualquer ponto (0, 1, 10 bytes, no
    /// meio, no fim − 1) não aplica nada parcial nem avança o contador; a
    /// tentativa por outro caminho completa; os bancos ficam iguais.
    #[test]
    fn t10_resposta_cortada_em_qualquer_ponto() {
        let mut a = loja_a();
        popular(&a, 4);
        a.servir();
        // medida: quantos bytes tem a resposta inteira
        let medida = {
            let b0 = caixa_da_loja(&a, "B0");
            let e = Encaminhador::novo([127, 0, 0, 2], a.destino());
            let r = ciclo_real(&b0, T0, vec![eth_cabo(), eth_wifi()]);
            assert!(r.tentativas.is_empty(), "sem caminhos ainda");
            aprender(&b0.conexao(), &a.dispositivo(), "A", &e.endereco(), T0).unwrap();
            ciclo_real(&b0, T0, vec![eth_cabo(), eth_wifi()]);
            e.bytes_da_resposta.load(Ordering::SeqCst)
        };
        assert!(medida > 100, "medida = {medida}");
        let b = caixa_da_loja(&a, "B");
        let cabo = Encaminhador::novo([127, 0, 0, 2], a.destino());
        let mut wifi = Encaminhador::novo([127, 0, 0, 3], a.destino());
        wifi.fechar();
        {
            let c = b.conexao();
            aprender(&c, &a.dispositivo(), "A", &cabo.endereco(), T0).unwrap();
            aprender(&c, &a.dispositivo(), "A", &wifi.endereco(), T0).unwrap();
        }
        let antes = conteudo(&b.conexao());
        let cursor = |c: &Connection| -> i64 {
            c.query_row("SELECT COALESCE(MAX(cursor), 0) FROM sync_par", [], |x| x.get(0)).unwrap()
        };
        let mut agora = T0;
        for corte in [0, 1, 10, medida / 2, medida - 1] {
            cabo.modo(Modo::CortaResposta(corte));
            agora += 120_000; // passou qualquer espera
            let r = ciclo_real(&b, agora, vec![eth_cabo(), eth_wifi()]);
            assert!(r.tentativas.iter().all(|t| !t.ok), "corte em {corte}: {r:?}");
            assert_eq!(conteudo(&b.conexao()), antes, "corte em {corte}: nada parcial pode ficar");
            assert_eq!(cursor(&b.conexao()), 0, "corte em {corte}: o contador não avança");
        }
        // agora o Wi-Fi existe: o mesmo ciclo tenta o cabo (cortado), falha e completa pelo Wi-Fi
        wifi.abrir();
        agora += 120_000;
        let r = ciclo_real(&b, agora, vec![eth_cabo(), eth_wifi()]);
        assert_eq!(tentados(&r), [cabo.endereco(), wifi.endereco()]);
        assert_eq!(conteudo(&a.conexao()), conteudo(&b.conexao()));
        assert_eq!(conteudo(&b.conexao()).2, 0, "sem registro duplicado");
        assert!(cursor(&b.conexao()) > 0);
    }

    /// T-11 · CA-C2: o lote foi aplicado mas o contador não foi gravado (queda
    /// de energia no meio): repetir não duplica nada e o contador avança.
    #[test]
    fn t11_lote_aplicado_sem_contador_gravado() {
        let mut a = loja_a();
        popular(&a, 3);
        a.servir();
        let mut b = caixa_da_loja(&a, "B");
        let (lista, _) = sync::alteracoes_desde(&a.banco.conn, 0, 100_000).unwrap();
        let ultima = lista.iter().map(|x| x.seq).max().unwrap();
        sync::aplicar(&mut b.banco.conn, &lista).unwrap(); // aplicou; contador continua 0
        let cursor0: i64 =
            b.banco.conn.query_row("SELECT COALESCE(MAX(cursor), 0) FROM sync_par", [], |x| x.get(0)).unwrap();
        assert_eq!(cursor0, 0);
        let p = sync::puxar_por(&b.caminho, &a.destino().to_string(), b.pt, None, None).unwrap();
        assert_eq!(p.total, 0, "nada novo: o que veio já estava aplicado");
        let cursor: i64 = b
            .banco
            .conn
            .query_row("SELECT cursor FROM sync_par WHERE dispositivo = ?1", [a.dispositivo()], |x| x.get(0))
            .unwrap();
        assert_eq!(cursor, ultima, "o contador avançou");
        assert_eq!(conteudo(&a.conexao()), conteudo(&b.conexao()));
        drop(b.motor.take());
    }

    /// T-12 · CA-C3: lotes pequenos; o lote 1 vem pelo cabo, o cabo cai, o lote
    /// 2 em diante vem pelo Wi-Fi a partir do contador gravado: sem buracos, sem repetição.
    #[test]
    fn t12_troca_de_caminho_no_meio_da_puxada() {
        let mut a = loja_a();
        popular(&a, 10);
        config::gravar(&a.banco.conn, "sync_lote_teste", "4").unwrap();
        a.servir();
        let b = caixa_da_loja(&a, "B");
        let cabo = Encaminhador::novo([127, 0, 0, 2], a.destino());
        let wifi = Encaminhador::novo([127, 0, 0, 3], a.destino());
        cabo.modo(Modo::UmaSo); // atende a 1ª conexão (lote 1) e derruba as seguintes
        {
            let c = b.conexao();
            aprender(&c, &a.dispositivo(), "A", &cabo.endereco(), T0).unwrap();
            aprender(&c, &a.dispositivo(), "A", &wifi.endereco(), T0).unwrap();
        }
        let r = ciclo_real(&b, T0, vec![eth_cabo(), eth_wifi()]);
        assert_eq!(tentados(&r), [cabo.endereco(), wifi.endereco()], "{r:?}");
        assert_eq!(cabo.conexoes.load(Ordering::SeqCst), 2, "lote 1 e a tentativa do lote 2");
        assert!(wifi.conexoes.load(Ordering::SeqCst) >= 2, "os outros lotes vieram pelo Wi-Fi");
        assert_eq!(conteudo(&a.conexao()), conteudo(&b.conexao()), "sem buracos nem repetição");
        let (seq_a, cursor_b): (i64, i64) = (
            a.banco.conn.query_row("SELECT MAX(seq) FROM alteracao", [], |x| x.get(0)).unwrap(),
            b.banco.conn.query_row("SELECT cursor FROM sync_par", [], |x| x.get(0)).unwrap(),
        );
        assert_eq!(cursor_b, seq_a);
    }

    /// T-13 · CA-I2, CA-D4, CA-T5: caminho novo de um caixa conhecido (e um
    /// endereço digitado) continua do contador dele e não reaplica o lote
    /// inicial; `sync_par` segue com uma linha só.
    #[test]
    fn t13_caminho_novo_de_caixa_conhecido_continua_do_contador() {
        let mut a = loja_a();
        popular(&a, 5);
        a.servir();
        let b = caixa_da_loja(&a, "B");
        let primeiro = Encaminhador::novo([127, 0, 0, 2], a.destino());
        aprender(&b.conexao(), &a.dispositivo(), "A", &primeiro.endereco(), T0).unwrap();
        ciclo_real(&b, T0, vec![eth_cabo(), eth_wifi()]);
        let inicial = primeiro.bytes_da_resposta.load(Ordering::SeqCst);
        assert!(inicial > 500, "a 1ª resposta traz tudo: {inicial}");
        // 1) caminho novo (aprendido) com o primeiro fora do ar
        let mut primeiro = primeiro;
        primeiro.fechar();
        let novo = Encaminhador::novo([127, 0, 0, 3], a.destino());
        aprender(&b.conexao(), &a.dispositivo(), "A", &novo.endereco(), T0 + 1).unwrap();
        ciclo_real(&b, T0 + 60_000, vec![eth_cabo(), eth_wifi()]);
        let segunda = novo.bytes_da_resposta.load(Ordering::SeqCst);
        assert!(segunda > 0 && segunda * 3 < inicial, "o caminho novo só traz o que falta: {segunda} contra {inicial}");
        // 2) endereço digitado de um caixa que já é conhecido (a identidade só aparece na conversa)
        let digitado = Encaminhador::novo([127, 0, 0, 4], a.destino());
        digitar(&b.conexao(), &[digitado.endereco()], T0).unwrap();
        let mut novo = novo;
        novo.fechar();
        ciclo_real(
            &b,
            T0 + 120_000,
            vec![eth_cabo(), eth_wifi(), Interface::de_teste("lan4", [127, 0, 0, 4], 32, Tipo::Cabo)],
        );
        let terceira = digitado.bytes_da_resposta.load(Ordering::SeqCst);
        assert!(terceira > 0 && terceira * 3 < inicial, "digitado: {terceira} contra {inicial}");
        let c = b.conexao();
        let pares: i64 = c.query_row("SELECT COUNT(*) FROM sync_par", [], |x| x.get(0)).unwrap();
        assert_eq!(pares, 1);
        assert_eq!(l(&c, &digitado.endereco()).dispositivo, a.dispositivo(), "associado ao caixa na 1ª conversa");
        assert_eq!(conteudo(&a.conexao()), conteudo(&b.conexao()));
    }

    /// T-19 · CA-C5: duas puxadas do mesmo par ao mesmo tempo (cenário forçado)
    /// terminam iguais, sem duplicata.
    #[test]
    fn t19_duas_puxadas_ao_mesmo_tempo() {
        let mut a = loja_a();
        popular(&a, 6);
        a.servir();
        let b = caixa_da_loja(&a, "B");
        let alvo = a.destino().to_string();
        let tarefas: Vec<_> = (0..2)
            .map(|_| {
                let (caminho, alvo, porta) = (b.caminho.clone(), alvo.clone(), b.pt);
                thread::spawn(move || sync::puxar_por(&caminho, &alvo, porta, None, None))
            })
            .collect();
        for t in tarefas {
            t.join().unwrap().unwrap();
        }
        assert_eq!(conteudo(&a.conexao()), conteudo(&b.conexao()));
        assert_eq!(conteudo(&b.conexao()).2, 0);
    }

    /// T-20 · CA-C4. Mudar o caminho da troca não interfere na numeração local.
    #[test]
    fn t20_pedido_de_faixa_refeito_por_outro_caminho() {
        let mut a = loja_a();
        crate::faixas::para_testes::configurar(&a.banco, "A", 0);
        a.servir();
        let b = caixa_da_loja(&a, "B");
        let perde = Encaminhador::novo([127, 0, 0, 2], a.destino());
        let bom = Encaminhador::novo([127, 0, 0, 3], a.destino());
        perde.modo(Modo::PerdeNaConexao(2));
        let c = b.conexao();
        aprender(&c, &a.dispositivo(), "A", &perde.endereco(), T0).unwrap();
        let ifs = vec![eth_cabo(), eth_wifi()];
        ciclo_real(&b, T0, ifs.clone());
        use crate::faixas::para_testes::{codigo, peca};
        assert!(crate::faixas::para_testes::minhas(&b.banco).is_empty());
        let primeira = peca(&b.banco, &b.ana, "Primeira");
        let inicio = codigo(&b.banco, &primeira);
        let prefixo = inicio.strip_suffix("-0001").unwrap();
        let teve_antes = {
            let c2 = b.conexao();
            c2.query_row(
                "SELECT COUNT(*) FROM faixa_codigo WHERE dispositivo = ?1 AND inicio >= 100000",
                [b.dispositivo()],
                |x| x.get::<_, i64>(0),
            )
            .unwrap()
        };
        assert_eq!(teve_antes, 0, "a resposta se perdeu: B não gravou faixa nenhuma");
        // outro caminho
        aprender(&c, &a.dispositivo(), "A", &bom.endereco(), T0 + 1).unwrap();
        let mut perde = perde;
        perde.fechar();
        ciclo_real(&b, T0 + 120_000, ifs);
        let em_b = crate::faixas::para_testes::minhas(&b.banco);
        assert!(em_b.is_empty(), "B não solicitou nenhuma faixa: {em_b:?}");
        assert_eq!(codigo(&b.banco, &primeira), inicio);
        let segunda = peca(&b.banco, &b.ana, "Segunda");
        assert_eq!(codigo(&b.banco, &segunda), format!("{prefixo}-0002"));
        let em_a: i64 = a
            .banco
            .conn
            .query_row(
                "SELECT COUNT(DISTINCT inicio) FROM faixa_codigo WHERE dispositivo = ?1 AND inicio >= 100000",
                [b.dispositivo()],
                |x| x.get(0),
            )
            .unwrap();
        assert_eq!(em_a, 0, "A não distribuiu faixas");
    }

    /// T-16 · CA-F1, CA-C6: todos os caminhos caídos. O ciclo termina rápido, as
    /// vendas (gravação local) continuam, cada caminho guarda o seu erro e,
    /// quando um volta, a sincronização retoma sozinha. Nada usa a internet.
    #[test]
    fn t16_todos_os_caminhos_caidos_e_volta_sozinho() {
        let mut a = loja_a();
        popular(&a, 2);
        a.servir();
        let b = caixa_da_loja(&a, "B");
        let mut cabo = Encaminhador::novo([127, 0, 0, 2], a.destino());
        let mut wifi = Encaminhador::novo([127, 0, 0, 3], a.destino());
        {
            let c = b.conexao();
            aprender(&c, &a.dispositivo(), "A", &cabo.endereco(), T0).unwrap();
            aprender(&c, &a.dispositivo(), "A", &wifi.endereco(), T0).unwrap();
        }
        cabo.fechar();
        wifi.fechar();
        let inicio = Instant::now();
        let r = ciclo_real(&b, T0, vec![eth_cabo(), eth_wifi()]);
        // No Windows, a conexão recusada demora uns 2 s por caminho (o
        // sistema tenta de novo antes de desistir); no Linux é na hora.
        let limite = if cfg!(windows) { 10 } else { 3 };
        assert!(inicio.elapsed() < Duration::from_secs(limite), "{:?}", inicio.elapsed());
        assert!(r.tentativas.iter().all(|t| !t.ok) && r.tentativas.len() == 2);
        let c = b.conexao();
        assert!(!l(&c, &cabo.endereco()).erro.is_empty() && !l(&c, &wifi.endereco()).erro.is_empty());
        let par = &sync::pares(&c).unwrap()[0];
        assert!(!par.erro.is_empty() && par.caminhos.iter().all(|x| !x.erro.is_empty()));
        // venda local continua: gravar enquanto tudo está caído
        let u: String = b.banco.conn.query_row("SELECT 'x'", [], |x| x.get(0)).unwrap();
        config::gravar(&b.banco.conn, "teste_local", &u).unwrap();
        assert!(!conteudo(&a.conexao()).0.is_empty() && conteudo(&b.conexao()).0.is_empty());
        // o Wi-Fi volta; sem reiniciar nada, o ciclo seguinte (depois da espera) sincroniza
        wifi.abrir();
        let r = ciclo_real(&b, T0 + 30_000, vec![eth_cabo(), eth_wifi()]);
        assert!(r.tentativas.iter().any(|t| t.ok && t.endereco == wifi.endereco()));
        assert_eq!(conteudo(&a.conexao()), conteudo(&b.conexao()));
        assert_eq!(sync::pares(&b.conexao()).unwrap()[0].erro, "", "o erro some quando volta");
    }

    use std::net::Ipv4Addr;

    // ------------------------------------------------------------------
    // 010 (T024a, T9; V7 do 26a com a emenda E-99): o que o ciclo grava para a tela
    // ------------------------------------------------------------------

    /// Um ciclo com um caixa só (um caminho, o cabo) em que a puxada falha com o erro que `erro()` faz. Devolve a
    /// tentativa, o erro do caminho (`sync_endereco.erro`) e o do caixa (`sync_par.erro`).
    fn t024a_falha_no_ciclo(erro: impl Fn() -> Erro) -> (Tentativa, String, String) {
        let b = Banco::em_memoria().unwrap();
        aprender(&b.conn, "d1", "Caixa 2", CABO, T0).unwrap();
        let r = rodar_com(&b.conn, &ambiente(T0, true), |_| Err(erro()));
        assert_eq!(r.tentativas.len(), 1, "{r:?}");
        let par: String =
            b.conn.query_row("SELECT erro FROM sync_par WHERE dispositivo = 'd1'", [], |x| x.get(0)).unwrap();
        (r.tentativas[0].clone(), l(&b.conn, CABO).erro, par)
    }

    /// T9: o erro do programa (o TLS, `Interno`) e o do banco (`Banco`) não vão para a tela: a tentativa, o caminho e
    /// o caixa ficam com a frase de que o Rustinho tenta de novo sozinho, e o detalhe vai ao registro
    /// ("troca de dados com {endereco}: {e}"). Na falha de rede (as frases do `rede()`), a frase ganha
    /// " O Rustinho tenta de novo sozinho."; a de "outro" vira a do ciclo (E-99, B-3).
    #[test]
    fn t024a_o_ciclo_grava_a_frase_e_o_detalhe_vai_ao_registro() {
        const FALHOU: &str = "Não deu para trocar os dados com este caixa agora. O Rustinho tenta de novo sozinho.";
        let id = crate::tempo::novo_id();
        let interno = format!("tls: o aperto de mão falhou (teste {id})");
        let banco = format!("coluna_de_teste_{id}");
        let fabricas: Vec<(Box<dyn Fn() -> Erro + '_>, String)> = vec![
            (Box::new(|| Erro::Interno(interno.clone())), Erro::Interno(interno.clone()).to_string()),
            (
                Box::new(|| Erro::Banco(rusqlite::Error::InvalidColumnName(banco.clone()))),
                Erro::Banco(rusqlite::Error::InvalidColumnName(banco.clone())).to_string(),
            ),
        ];
        for (fabrica, detalhe) in fabricas {
            let (t, caminho, par) = t024a_falha_no_ciclo(&*fabrica);
            assert!(!t.ok);
            assert_eq!(t.erro, FALHOU, "Tentativa.erro ({detalhe})");
            assert_eq!(caminho, FALHOU, "sync_endereco.erro ({detalhe})");
            assert_eq!(par, FALHOU, "sync_par.erro ({detalhe})");
            assert_eq!(
                crate::registro::ler_teste_contagem(&format!("troca de dados com {CABO}: {detalhe}")),
                1,
                "o detalhe não foi ao registro: {detalhe}"
            );
        }

        // As frases do `rede()` (E-99, M-3), escritas aqui como o `rede()` novo as devolve.
        let sozinho = " O Rustinho tenta de novo sozinho.";
        let rede = [
            (
                "O outro computador não respondeu. Veja se ele está ligado e na mesma rede.",
                format!("O outro computador não respondeu. Veja se ele está ligado e na mesma rede.{sozinho}"),
            ),
            (
                "A conexão com o outro computador caiu. Veja o cabo ou o Wi-Fi dos dois.",
                format!("A conexão com o outro computador caiu. Veja o cabo ou o Wi-Fi dos dois.{sozinho}"),
            ),
            (
                "Este computador está sem rede. Veja o cabo ou o Wi-Fi.",
                format!("Este computador está sem rede. Veja o cabo ou o Wi-Fi.{sozinho}"),
            ),
            (
                "Não deu para falar com o outro computador agora. Tente de novo; se continuar, avise o suporte.",
                "Não deu para falar com este caixa agora. O Rustinho tenta de novo sozinho.".to_string(),
            ),
        ];
        for (do_rede, na_tela) in rede {
            let (t, caminho, par) = t024a_falha_no_ciclo(|| Erro::validacao(do_rede));
            assert_eq!(t.erro, na_tela, "Tentativa.erro");
            assert_eq!(caminho, na_tela, "sync_endereco.erro");
            assert_eq!(par, na_tela, "sync_par.erro");
        }

        // Controle: uma validação qualquer (já em português) passa como está.
        let (t, _, par) = t024a_falha_no_ciclo(|| Erro::validacao("Frase de teste da troca."));
        assert_eq!((t.erro.as_str(), par.as_str()), ("Frase de teste da troca.", "Frase de teste da troca."));
    }

    /// T15 (E-99, M-3): cada cópia de tela do ciclo (com a promessa de tentar de novo) tem no máximo 120 caracteres.
    #[test]
    fn t024a_as_copias_de_tela_do_ciclo_cabem_em_120() {
        use crate::rede_local::{TEXTO_REDE_CAIU, TEXTO_REDE_NAO_RESPONDEU, TEXTO_REDE_OUTRO, TEXTO_REDE_SEM_REDE};
        let erros = [
            Erro::Interno("tls (teste de tamanho)".into()),
            Erro::Banco(rusqlite::Error::InvalidQuery),
            Erro::validacao(TEXTO_REDE_NAO_RESPONDEU),
            Erro::validacao(TEXTO_REDE_CAIU),
            Erro::validacao(TEXTO_REDE_SEM_REDE),
            Erro::validacao(TEXTO_REDE_OUTRO),
        ];
        for e in &erros {
            let t = texto_da_tela(e, "10.9.9.9:47810");
            assert!(t.chars().count() <= 120, "{} caracteres: {t}", t.chars().count());
            assert!(t.ends_with("O Rustinho tenta de novo sozinho."), "{t}");
        }
    }
}
