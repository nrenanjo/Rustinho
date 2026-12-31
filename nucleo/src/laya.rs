//! O Laya: ajuda a achar a peça certa nas buscas e no assistente de XML. Tudo neste computador, sem internet.
//!
//! - [`parecidas`] compara as palavras das descrições (abreviações, medidas, lados, códigos) e separa as mais próximas;
//! - [`rede`] é o Laya em si: lê as duas descrições e diz a chance de serem a mesma peça;
//! - o que a pessoa escolhe vira exemplo: a mesma busca acha a peça escolhida antes, e a descrição que ela ligou a uma peça
//!   passa a valer como outro nome dela.
//!
//! O Laya só sugere. Sem o arquivo ou com o disjuntor desligado, fica a busca comum. Se o arquivo não abrir, ainda se
//! comparam as palavras. A leitura das descrições roda na tarefa própria (`Servico::consultar`) e para com outro pedido.
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::busca::{self, ProdutoResumo};
use crate::erro::Resultado;
use crate::{config, tempo};

mod parecidas;
mod rede;
use parecidas::{normalizar, Peca, Pesos};

pub use comandos::COMANDOS;

/// As escolhas dos disjuntores ficam neste computador. Sem escolha, ligado.
const NAS_BUSCAS: &str = "laya_buscas";
const NO_ASSISTENTE: &str = "laya_assistente";
/// "Seguir o computador" (pedido do dono, 29/12/2026). Ligado: num computador lento, ele não lê as descrições e valem as
/// palavras. Desligado: lê sempre, mesmo que demore.
const SEGUIR: &str = "laya_seguir";

/// Quantas peças o Laya compara em cada busca e em cada item de nota.
const NA_BUSCA: usize = 8;
/// Até onde a lista da busca comum é olhada, atrás de uma peça já escolhida antes.
const NA_LISTA: i64 = 100;
const NO_ITEM: usize = 5;
/// Quanto ele pode demorar, seguindo o computador. Passou disso, vale só a comparação de palavras.
const LIMITE_BUSCA: Duration = Duration::from_millis(2500);
const LIMITE_ITEM: Duration = Duration::from_secs(6);
/// O peso do Laya na ordem da busca; o resto é da comparação de palavras.
const PESO: f64 = 0.25;
/// Nota mínima das palavras para uma peça que a busca comum não achou entrar em "Parecidas".
const PARECIDA: f64 = 0.45;
/// No assistente: a nota mínima das palavras e a chance mínima do Laya para sugerir. Medidas em notas reais (feature 025).
const CORTE: f64 = 0.8;
const VETO: f32 = 0.37;
/// Quantos textos escolhidos ficam guardados.
const GUARDADOS: i64 = 5000;

/// Uma medida mais velha não vale: o computador podia estar ocupado naquela hora.
const MEDIDA_VALE: Duration = Duration::from_secs(600);

static VEZ: AtomicU64 = AtomicU64::new(0);
/// Quanto durou cada leitura na última conta, e quando foi.
static RITMO: Mutex<Option<(Duration, Instant)>> = Mutex::new(None);

/// Chegou outro pedido: a conta que estiver rodando para.
pub(crate) fn interromper() {
    VEZ.fetch_add(1, Ordering::Relaxed);
}

// ---------------------------------------------------------------------------------------------------------------
// O arquivo do Laya
// ---------------------------------------------------------------------------------------------------------------

/// `laya.bin`: ao lado do programa (Windows) ou em `../share/rustinho` (AppImage).
fn arquivo() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("RUSTINHO_LAYA") {
        return Some(PathBuf::from(p)).filter(|p| p.is_file());
    }
    let pasta = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [pasta.join("laya.bin"), pasta.join("../share/rustinho/laya.bin")].into_iter().find(|p| p.is_file())
}

// Só o v1 de 8 mil passos. A aba pode consultar a falha sem esperar a leitura do arquivo.
const TAMANHO: usize = 137_894_272;
static ABERTO: OnceLock<Option<rede::Laya>> = OnceLock::new();

fn ler_arquivo(caminho: PathBuf) -> Result<Vec<u8>, String> {
    // Nem uma troca de arquivo durante a leitura pode aumentar a reserva.
    let mut arquivo = std::fs::File::open(caminho).map_err(|e| e.to_string())?;
    if arquivo.metadata().map_err(|e| e.to_string())?.len() != TAMANHO as u64 {
        return Err("tamanho diferente do esperado".into());
    }
    let mut dados = Vec::new();
    dados.try_reserve_exact(TAMANHO).map_err(|_| "faltou memória")?;
    dados.resize(TAMANHO, 0);
    arquivo.read_exact(&mut dados).map_err(|e| e.to_string())?;
    Ok(dados)
}

/// Aberto na primeira vez que alguém precisa; uma falha fica anotada uma vez só, e o Rustinho segue sem ele.
fn laya() -> Option<&'static rede::Laya> {
    ABERTO
        .get_or_init(|| match ler_arquivo(arquivo()?).and_then(rede::Laya::abrir) {
            Ok(l) => Some(l),
            Err(e) => {
                crate::registro::anotar(&format!("laya: o arquivo não abriu: {e}"));
                None
            }
        })
        .as_ref()
}

fn ritmo() -> Option<Duration> {
    let medida = *RITMO.lock().unwrap_or_else(|e| e.into_inner());
    medida.filter(|(_, quando)| quando.elapsed() < MEDIDA_VALE).map(|(cada, _)| cada)
}

/// Este computador lê tudo isso dentro do limite? Sem medida, tenta-se.
fn cabe(leituras: usize, ritmo: Option<Duration>, limite: Duration) -> bool {
    ritmo.is_none_or(|cada| cada.saturating_mul(leituras as u32) <= limite)
}

/// Quanto se espera pelo Laya: o limite de sempre, ou o que for preciso quando a pessoa desligou "Seguir o computador".
fn limite(conn: &Connection, de_sempre: Duration) -> Resultado<Duration> {
    Ok(if ligado(conn, SEGUIR)? { de_sempre } else { Duration::MAX })
}

/// A chance de cada par ser a mesma peça. `None`: sem o Laya, sem tempo ou com outro pedido na frente.
fn chances(pares: &[(&str, &str)], nas_duas_ordens: bool, limite: Duration, vez: u64) -> Option<Vec<f32>> {
    let leituras = pares.len() * if nas_duas_ordens { 2 } else { 1 };
    if leituras == 0 || !cabe(leituras, ritmo(), limite) {
        return None;
    }
    let laya = laya()?;
    let comeco = Instant::now();
    let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get());
    let parar = || comeco.elapsed() > limite || VEZ.load(Ordering::Relaxed) != vez;
    let notas = laya.notas(pares, nas_duas_ordens, (nucleos / 2).clamp(1, 8), &parar);
    // Parou por tempo: cada leitura custa pelo menos isto. Parou por outro pedido: não mediu nada.
    if notas.is_some() || comeco.elapsed() > limite {
        *RITMO.lock().unwrap_or_else(|e| e.into_inner()) = Some((comeco.elapsed() / leituras as u32, Instant::now()));
    }
    notas
}

// ---------------------------------------------------------------------------------------------------------------
// O cadastro pronto para comparar
// ---------------------------------------------------------------------------------------------------------------

struct Entrada {
    id: String,
    servico: bool,
    /// O nome com a marca e, depois, as descrições de notas que alguém ligou a esta peça.
    nomes: Vec<(String, Peca)>,
}

struct Cadastro {
    /// Muda quando uma peça ou uma ligação muda.
    versao: String,
    entradas: Vec<Entrada>,
    pesos: Pesos,
}

fn cadastro(conn: &Connection) -> Resultado<Arc<Cadastro>> {
    static PRONTO: Mutex<Option<Arc<Cadastro>>> = Mutex::new(None);
    // A alteração recebida pode ser mais antiga que a última data do cadastro. Na restauração muda a conexão.
    // Guardar a busca digitada não mexe na sequência de alterações. Os vínculos do XML são locais.
    let versao: String = conn.query_row(
        "SELECT rustinho_conexao() || ' ' || COALESCE((SELECT MAX(seq) FROM alteracao), 0) || ' ' ||
                COUNT(*) || ' ' || COALESCE(MAX(resolvido_em), '')
           FROM xml_pendencia_identificacao WHERE situacao = 'resolvida'",
        [],
        |l| l.get(0),
    )?;
    let mut pronto = PRONTO.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(c) = pronto.as_ref().filter(|c| c.versao == versao && conn.path().is_some_and(|p| !p.is_empty())) {
        return Ok(c.clone());
    }
    *pronto = None;
    let (mut entradas, mut onde, mut pesos) = (Vec::new(), HashMap::new(), Pesos::default());
    let mut c = conn.prepare("SELECT id, nome, marca, ncm, tipo = 'servico' FROM produto WHERE ativo = 1")?;
    let mut linhas = c.query([])?;
    while let Some(l) = linhas.next()? {
        let (id, nome, marca, ncm): (String, String, String, String) = (l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?);
        let nome = com_marca(&nome, &marca);
        let peca = Peca::nova(&nome, "", &ncm, "");
        pesos.acrescentar(&peca);
        onde.insert(id.clone(), entradas.len());
        entradas.push(Entrada { id, servico: l.get(4)?, nomes: vec![(nome, peca)] });
    }
    let mut c = conn.prepare(
        "SELECT produto_id, descricao, codigo_fornecedor, ncm, fornecedor_documento FROM xml_pendencia_identificacao
          WHERE situacao = 'resolvida' AND produto_id IS NOT NULL GROUP BY produto_id, descricao_compacta",
    )?;
    let mut linhas = c.query([])?;
    while let Some(l) = linhas.next()? {
        let Some(n) = onde.get(&l.get::<_, String>(0)?) else { continue };
        let nome = normalizar(&l.get::<_, String>(1)?);
        let peca = Peca::nova(&nome, &l.get::<_, String>(2)?, &l.get::<_, String>(3)?, &l.get::<_, String>(4)?);
        pesos.acrescentar(&peca);
        entradas[*n].nomes.push((nome, peca));
    }
    let novo = Arc::new(Cadastro { versao, entradas, pesos });
    *pronto = Some(novo.clone());
    Ok(novo)
}

fn com_marca(nome: &str, marca: &str) -> String {
    let (nome, marca) = (normalizar(nome), normalizar(marca));
    if marca.is_empty() || format!(" {nome} ").contains(&format!(" {marca} ")) {
        nome
    } else {
        format!("{nome} {marca}")
    }
}

impl Cadastro {
    /// As `quantas` peças mais próximas: (nota das palavras, posição, o nome que mais combinou).
    fn proximas(&self, p: &Peca, minimo: f64, quantas: usize, fora: &HashSet<&str>) -> Vec<(f64, usize, usize)> {
        let mut achadas: Vec<(f64, usize, usize)> = Vec::new();
        for (n, e) in self.entradas.iter().enumerate().filter(|(_, e)| !fora.contains(e.id.as_str())) {
            let melhor = e.nomes.iter().enumerate().map(|(k, (_, q))| (self.pesos.nota(p, q), k));
            if let Some((nota, k)) = melhor.max_by(|a, b| a.0.total_cmp(&b.0)).filter(|m| m.0 >= minimo) {
                achadas.push((nota, n, k));
            }
        }
        achadas.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        achadas.truncate(quantas);
        achadas
    }
}

// ---------------------------------------------------------------------------------------------------------------
// O que ele aprende
// ---------------------------------------------------------------------------------------------------------------

/// As palavras que contam, em ordem alfabética: "vela ngk gol" e "Vela gol NGK" são o mesmo texto.
fn chave(texto: &str) -> String {
    let mut p = parecidas::palavras(&normalizar(texto));
    p.sort_unstable();
    p.dedup();
    p.join(" ")
}

/// Por peça, quantas vezes ela foi escolhida para este texto.
fn escolhas(conn: &Connection, texto: &str) -> Resultado<HashMap<String, i64>> {
    let mut c = conn.prepare_cached("SELECT produto_id, vezes FROM laya_escolha WHERE texto = ?1")?;
    let linhas = c.query_map([chave(texto)], |l| Ok((l.get(0)?, l.get(1)?)))?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// A pessoa procurou por este texto e escolheu esta peça. O que ela liga no assistente de XML não passa por aqui: as próprias
/// pendências resolvidas já são o exemplo (veja [`cadastro`]).
pub fn aprender(conn: &Connection, texto: &str, produto: &str) -> Resultado<()> {
    if produto.is_empty() || !ligado(conn, NAS_BUSCAS)? || arquivo().is_none() {
        return Ok(());
    }
    if !Peca::nova(&normalizar(texto), "", "", "").tem_palavra() {
        return Ok(());
    }
    let chave = chave(texto);
    conn.execute(
        "INSERT INTO laya_escolha (texto, produto_id, vezes, ultima) VALUES (?1, ?2, 1, ?3)
         ON CONFLICT (texto, produto_id) DO UPDATE SET vezes = vezes + 1, ultima = excluded.ultima",
        params![chave, produto, tempo::agora()],
    )?;
    conn.execute(
        "DELETE FROM laya_escolha
          WHERE rowid IN (SELECT rowid FROM laya_escolha ORDER BY ultima DESC, rowid DESC LIMIT -1 OFFSET ?1)",
        [GUARDADOS],
    )?;
    Ok(())
}

fn ligado(conn: &Connection, qual: &str) -> Resultado<bool> {
    Ok(config::ler(conn, qual)?.as_deref() != Some("0"))
}

/// O que a aba Laya mostra.
pub fn estado(conn: &Connection) -> Resultado<Value> {
    let aprendidas: i64 = conn.query_row(
        "SELECT (SELECT COALESCE(SUM(vezes), 0) FROM laya_escolha) +
                (SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'resolvida' AND produto_id IS NOT NULL)",
        [],
        |l| l.get(0),
    )?;
    let caminho = arquivo();
    let so_palavras = match ABERTO.get() {
        Some(aberto) => aberto.is_none(),
        None => caminho.as_ref().is_some_and(|p| !p.metadata().is_ok_and(|m| m.len() == TAMANHO as u64)),
    };
    Ok(json!({
        "disponivel": caminho.is_some(),
        "soPalavras": so_palavras,
        "buscas": ligado(conn, NAS_BUSCAS)?,
        "assistente": ligado(conn, NO_ASSISTENTE)?,
        "seguir": ligado(conn, SEGUIR)?,
        // Vazia enquanto não houver medida.
        "velocidade": ritmo().map_or("", |r| if cabe(NA_BUSCA, Some(r), LIMITE_BUSCA) { "boa" } else { "lenta" }),
        "aprendidas": aprendidas,
    }))
}

pub fn salvar(
    conn: &Connection,
    buscas: Option<bool>,
    assistente: Option<bool>,
    seguir: Option<bool>,
) -> Resultado<()> {
    for (qual, valor) in [(NAS_BUSCAS, buscas), (NO_ASSISTENTE, assistente), (SEGUIR, seguir)] {
        if let Some(v) = valor {
            config::gravar(conn, qual, if v { "1" } else { "0" })?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// Nas buscas
// ---------------------------------------------------------------------------------------------------------------

/// A ordem do Laya para as primeiras peças que a busca comum achou, e as parecidas que ela não achou. A busca comum continua
/// mandando: nenhuma peça some, e quem procurou por código fica com a ordem de sempre.
///
/// `rapido`: só a comparação de palavras, que sai na hora. Aí `falta` diz se a leitura do Laya ainda pode mudar a ordem, e a
/// tela pede de novo sem `rapido`.
pub fn ordenar_busca(conn: &Connection, texto: &str, inativas: bool, rapido: bool) -> Resultado<Value> {
    let vez = VEZ.load(Ordering::Relaxed);
    let nada = json!({ "ordem": [], "parecidas": [], "falta": false });
    let procurado = normalizar(texto);
    let p = Peca::nova(&procurado, "", "", "");
    if !ligado(conn, NAS_BUSCAS)? || arquivo().is_none() || !p.tem_palavra() {
        return Ok(nada);
    }
    let achadas = busca::buscar(conn, texto, inativas, NA_LISTA)?;
    // O código que aguarda conferência continua no topo, embora não autorize a venda direta pelo leitor.
    let codigo = crate::texto::compactar(texto);
    if achadas.iter().any(|a| a.codigo_exato || crate::texto::compactar(&a.codigo) == codigo) {
        return Ok(nada);
    }
    let cadastro = cadastro(conn)?;
    let aprendidas = escolhas(conn, texto)?;
    let vistas: HashSet<&str> = achadas.iter().map(|a| a.id.as_str()).collect();
    // Só há lugar para as parecidas quando a busca comum trouxe pouco.
    let faltam = NA_BUSCA.saturating_sub(achadas.len());
    let mut ids: Vec<String> = Vec::new();
    if faltam > 0 {
        ids.extend(aprendidas.keys().filter(|id| !vistas.contains(id.as_str())).cloned());
        let proximas = cadastro.proximas(&p, PARECIDA, faltam, &vistas);
        ids.extend(proximas.iter().map(|(_, n, _)| cadastro.entradas[*n].id.clone()));
        let mut ja = HashSet::new();
        ids.retain(|id| ja.insert(id.clone()));
        ids.truncate(faltam);
    }
    let mut parecidas = busca::resumos(conn, &ids)?;
    parecidas.retain(|p| p.ativo || inativas);
    parecidas.iter_mut().for_each(|p| p.achou = "Parecida".into());
    // As primeiras da lista e, de onde estiver, a que a pessoa já escolheu para este texto.
    let primeiras: Vec<ProdutoResumo> = achadas
        .iter()
        .enumerate()
        .filter(|(n, a)| *n < NA_BUSCA || aprendidas.contains_key(&a.id))
        .map(|(_, a)| a.clone())
        .take(2 * NA_BUSCA)
        .collect();
    let linhas: Vec<Linha> = primeiras
        .iter()
        .chain(&parecidas)
        .map(|r| {
            let texto = texto_da_peca(r);
            let vezes = aprendidas.get(&r.id).copied().unwrap_or(0) as f64;
            let palavras = cadastro.pesos.nota(&p, &Peca::nova(&texto, "", "", ""));
            Linha { texto, ativa: r.ativo, palavras, escolhida: vezes / (vezes + 1.0) }
        })
        .collect();
    let (daqui, de_fora) = linhas.split_at(primeiras.len());
    let mut disputam = em_disputa(daqui);
    disputam.extend(em_disputa(de_fora).into_iter().map(|n| daqui.len() + n));
    let limite = limite(conn, LIMITE_BUSCA)?;
    let mut chance = vec![None; linhas.len()];
    if !rapido {
        let pares: Vec<(&str, &str)> =
            disputam.iter().map(|n| (procurado.as_str(), linhas[*n].texto.as_str())).collect();
        // Uma ordem só: na medida de 29/12 (96 buscas), acertou tanto quanto as duas, com metade das contas.
        for (n, c) in disputam.iter().zip(chances(&pares, false, limite, vez).unwrap_or_default()) {
            chance[*n] = Some(f64::from(c));
        }
    }
    // Sem o Laya, os pontos dele ficam em zero para todas e valem as palavras.
    let nota = |n: usize| linhas[n].certa() + PESO * chance[n].unwrap_or(0.0);
    let ordenar = |de: usize, ate: usize| -> Vec<usize> {
        let mut ordem: Vec<usize> = (de..ate).collect();
        // No empate, a ordem da busca comum.
        ordem.sort_by(|a, b| linhas[*b].ativa.cmp(&linhas[*a].ativa).then(nota(*b).total_cmp(&nota(*a))));
        ordem
    };
    let ordem = ordenar(0, primeiras.len());
    let parecidas: Vec<&ProdutoResumo> =
        ordenar(primeiras.len(), linhas.len()).into_iter().map(|n| &parecidas[n - primeiras.len()]).collect();
    let ids = ordem.iter().map(|n| &primeiras[*n].id).chain(parecidas.iter().map(|p| &p.id));
    Ok(json!({
        "ordem": ids.collect::<Vec<_>>(),
        "parecidas": parecidas,
        "falta": rapido && !disputam.is_empty() && cabe(disputam.len(), ritmo(), limite),
    }))
}

struct Linha {
    texto: String,
    ativa: bool,
    /// A nota da comparação de palavras.
    palavras: f64,
    /// De 0 a 1: quanto a pessoa já escolheu esta peça para este texto.
    escolhida: f64,
}

impl Linha {
    /// Os pontos que não dependem do Laya.
    fn certa(&self) -> f64 {
        (1.0 - PESO) * self.palavras + self.escolhida
    }
}

/// As que o Laya ainda pode pôr em primeiro. Com uma só, não há o que ler: cada leitura custa tempo de quem espera.
fn em_disputa(linhas: &[Linha]) -> Vec<usize> {
    let maior = linhas.iter().filter(|l| l.ativa).map(Linha::certa).fold(f64::MIN, f64::max);
    let v: Vec<usize> = (0..linhas.len()).filter(|n| linhas[*n].ativa && linhas[*n].certa() + PESO > maior).collect();
    if v.len() > 1 {
        v
    } else {
        Vec::new()
    }
}

/// O nome, a marca e os carros, como a pessoa lê na lista.
fn texto_da_peca(p: &ProdutoResumo) -> String {
    let carros = normalizar(&p.aplicacoes);
    let nome = com_marca(&p.nome, &p.marca);
    if carros.is_empty() {
        nome
    } else {
        format!("{nome} {carros}")
    }
}

// ---------------------------------------------------------------------------------------------------------------
// No assistente de XML
// ---------------------------------------------------------------------------------------------------------------

/// As peças do cadastro que podem ser o item desta pendência, da mais provável para a menos. Vazia: ele não achou nenhuma que
/// valha sugerir. Quem decide é a pessoa.
pub fn sugerir(conn: &Connection, pendencia: &str) -> Resultado<Value> {
    let vez = VEZ.load(Ordering::Relaxed);
    if !ligado(conn, NO_ASSISTENTE)? || arquivo().is_none() {
        return Ok(json!({ "sugestoes": [] }));
    }
    let pedida: Option<(String, String, String, String)> = conn
        .query_row(
            "SELECT descricao, codigo_fornecedor, ncm, fornecedor_documento FROM xml_pendencia_identificacao
              WHERE id = ?1 AND situacao = 'pendente'",
            [pendencia],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
        )
        .optional()?;
    // A pendência pode ter sido resolvida enquanto isso.
    let Some((descricao, codigo, ncm, fornecedor)) = pedida else { return Ok(json!({ "sugestoes": [] })) };
    let nome = normalizar(&descricao);
    let p = Peca::nova(&nome, &codigo, &ncm, &fornecedor);
    let cadastro = cadastro(conn)?;
    // O item de uma nota é mercadoria: ligado a um serviço, não entraria no estoque.
    let servicos: HashSet<&str> = cadastro.entradas.iter().filter(|e| e.servico).map(|e| e.id.as_str()).collect();
    let proximas = cadastro.proximas(&p, CORTE, NO_ITEM, &servicos);
    let pares: Vec<(&str, &str)> =
        proximas.iter().map(|(_, n, k)| (nome.as_str(), cadastro.entradas[*n].nomes[*k].0.as_str())).collect();
    let chances = chances(&pares, true, limite(conn, LIMITE_ITEM)?, vez);
    let certas: Vec<String> = proximas
        .iter()
        .enumerate()
        .filter(|(i, _)| chances.as_ref().is_none_or(|c| c[*i] >= VETO))
        .map(|(_, (_, n, _))| cadastro.entradas[*n].id.clone())
        .collect();
    let mut sugestoes = busca::resumos(conn, &certas)?;
    sugestoes.iter_mut().for_each(|p| p.achou = "Sugestão do Laya".into());
    Ok(json!({ "sugestoes": sugestoes }))
}

// ---------------------------------------------------------------------------------------------------------------
// Comandos das telas
// ---------------------------------------------------------------------------------------------------------------

pub mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::despacho::{ler, Classe, Comando, Pedido};
    use crate::erro::Resultado;

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "laya_aprender", classe: Classe::Caixa, funcao: laya_aprender },
        Comando { nome: "laya_buscar", classe: Classe::Leitura, funcao: laya_buscar },
        Comando { nome: "laya_ler", classe: Classe::Leitura, funcao: laya_ler },
        Comando { nome: "laya_salvar", classe: Classe::Caixa, funcao: laya_salvar },
        Comando { nome: "laya_sugerir", classe: Classe::Leitura, funcao: laya_sugerir },
    ];

    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct Entrada {
        id: String,
        texto: String,
        inativas: bool,
        rapido: bool,
        produto_id: String,
        buscas: Option<bool>,
        assistente: Option<bool>,
        seguir: Option<bool>,
    }

    fn laya_aprender(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Entrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        super::aprender(&tx, &d.texto, &d.produto_id)?;
        tx.commit()?;
        Ok(json!({}))
    }

    fn laya_buscar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Entrada = ler(dados)?;
        super::ordenar_busca(p.conn, &d.texto, d.inativas, d.rapido)
    }

    fn laya_ler(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        super::estado(p.conn)
    }

    fn laya_salvar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Entrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        super::salvar(&tx, d.buscas, d.assistente, d.seguir)?;
        tx.commit()?;
        super::estado(p.conn)
    }

    fn laya_sugerir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Entrada = ler(dados)?;
        super::sugerir(p.conn, &d.id)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn seguir_o_computador_so_le_o_que_cabe_no_tempo() {
        let (rapido, lento) = (Some(Duration::from_millis(90)), Some(Duration::from_millis(400)));
        assert!(cabe(NA_BUSCA, None, LIMITE_BUSCA), "sem medida, tenta");
        assert!(cabe(NA_BUSCA, rapido, LIMITE_BUSCA) && cabe(2 * NO_ITEM, rapido, LIMITE_ITEM));
        assert!(!cabe(NA_BUSCA, lento, LIMITE_BUSCA));
        assert!(cabe(2, lento, LIMITE_BUSCA), "duas peças ainda dão tempo");
        assert!(cabe(NA_BUSCA, Some(Duration::from_secs(60)), Duration::MAX), "desligado, lê sempre");

        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE config (chave TEXT PRIMARY KEY, valor TEXT NOT NULL)").unwrap();
        assert_eq!(limite(&c, LIMITE_BUSCA).unwrap(), LIMITE_BUSCA, "de fábrica, segue o computador");
        salvar(&c, None, None, Some(false)).unwrap();
        assert_eq!(limite(&c, LIMITE_BUSCA).unwrap(), Duration::MAX);
        assert!(
            ligado(&c, NAS_BUSCAS).unwrap() && ligado(&c, NO_ASSISTENTE).unwrap(),
            "os outros dois ficam como estavam"
        );
    }
}
