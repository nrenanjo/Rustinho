//! Backup: cópias do banco na pasta escolhida (e, fora da Beta, no Google Drive).
//!
//! Como funciona (T023, parecer 114, B-4: o cabeçalho de antes falava só do formato da 0.9.11 e do Drive):
//! - Uma vez por dia (no horário escolhido, ou na hora se passou um dia
//!   inteiro sem cópia) e ao fechar o Rustinho, o banco é copiado inteiro
//!   (`VACUUM INTO`, que tira uma "foto" sem parar o caixa), comprimido em
//!   zip e criptografado (ChaCha20-Poly1305), em pedaços de 1 MB: nem o
//!   banco grande inteiro precisa caber na memória.
//! - Chave, numa loja da Beta (tipo 4, [`tipo4`]): o corpo é cifrado para a
//!   chave pública das cópias, que está na linha-raiz da loja (o backup
//!   automático funciona sem ninguém digitar nada). O cabeçalho, legível sem
//!   senha, leva a linha-raiz e os cadeados das contas dos gerentes ativos:
//!   abrir a cópia pede a senha (ou o código de recuperação) de um gerente,
//!   até num computador novo. Sem nenhuma conta de gerente, a cópia nem é
//!   feita, e as antigas ficam.
//! - Os tipos 1 e 2 só têm leitor nas provas de estruturas antigas.
//! - Chave, numa loja de antes da Beta (tipo 3): um par
//!   X25519 da loja; a parte secreta fica trancada com a senha de cada
//!   gerente (Argon2), e cada arquivo leva os cadeados dos gerentes do dia.
//! - A proteção é a da senha do gerente: senha curta se descobre testando
//!   todas (o mínimo de 4 é decisão do dono, M-28, com o risco explicado).
//! - Depois de gravar, o Rustinho abre a cópia e confere se ela está inteira.
//!   Cópia que não abre não conta como backup e vira aviso na tela inicial.
//! - Guarda os últimos N dias (um por dia; do dia de hoje, todos) e nunca
//!   apaga as 3 cópias mais novas de cada caixa.
//! - Google Drive: pelo programa `rclone`; na nuvem só vão cópias
//!   criptografadas. A 0.9.19 Beta sai **sem** o Drive (DRV-BETA, abaixo): o
//!   código fica e é testado, mas no programa está desligado.
//! - Restaurar: guarda antes uma cópia do que existe, troca o conteúdo do
//!   banco e mantém o que é deste computador (nome do caixa, sincronização,
//!   pasta do backup). Com a sincronização ligada, este caixa recebe de novo
//!   dos outros tudo o que mudou depois da data do backup.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::ChaCha20Poly1305;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::dados::{estrutura, protecao::sincronizar_pasta};
use crate::erro::{Erro, Resultado};
use crate::{config, sync, tempo, texto};

pub use crate::dados::estrutura::marca_da_restauracao;

/// E7-2 a E7-4 (0.9.19, etapa 7): o cofre contínuo (lotes) e o estado da proteção.
pub mod cofre;
/// 010 (T005 P6): o cabeçalho das cópias tipo 4 (as da Beta).
pub mod tipo4;

/// Começo de todo arquivo de backup do Rustinho.
const MAGICA: &[u8; 8] = b"RUSTBKP1";
const EXTENSAO: &str = "rbk";
/// Nome da conexão do rclone com o Google Drive.
pub const REMOTO: &str = "rustinho-drive";
/// Pasta dentro do Google Drive.
const PASTA_NUVEM: &str = "Rustinho Backup";
/// Dias guardados se ninguém mudar.
pub const DIAS_PADRAO: i64 = 30;
/// E7-5 (P-09 (a), decisão do proprietário de 26/11/2026): no Google Drive, as cópias do dia ficam 90 dias (ou mais, se
/// o ajuste da loja pedir mais). A pasta do computador segue o ajuste.
pub const DIAS_NO_DRIVE: i64 = 90;
/// E7-8 (ES-2 (a)): as sessões de caixa deste computador que estavam abertas na cópia restaurada, e de quando é a cópia.
/// Local (não viaja). O aviso do Início (`avisos::do_dia`) dura enquanto alguma delas continuar aberta.
pub const GAVETA_DA_RESTAURACAO: &str = "backup_gaveta_da_restauracao";
/// E7-9 (ES-3 (a)): uma restauração que caiu no meio foi resolvida nesta abertura (local; o aviso do Início dura 3 dias).
pub const RESTAURACAO_INTERROMPIDA: &str = "backup_restauracao_interrompida";
/// O texto quando o Google Drive é pedido nesta versão.
pub const SEM_DRIVE_NESTA_VERSAO: &str =
    "O Google Drive está indisponível nesta Beta. As cópias continuam neste computador e no pen drive.";
/// DRV-BETA (decisão do proprietário de 27/11/2026): a 0.9.19 Beta sai **sem o Google Drive**. A credencial
/// compartilhada do rclone vai parar de funcionar em 2026, e a chave própria (a 12.1) fica para a 0.9.20. O código do
/// Drive e do cofre continua aqui e testado (os testes ligam o Drive por `DRIVE_NOS_TESTES`); no programa, desligado.
pub const DRIVE_NESTA_VERSAO: bool = false;
/// Só nos testes da biblioteca: o Drive fica ligado, para exercitar o código da 0.9.20. Os testes do DRV-BETA o
/// desligam com `testes::SemDrive` (sob a trava `UM_POR_VEZ`). O valor do programa (`DRIVE_NESTA_VERSAO`) é conferido
/// fora da biblioteca, em `nucleo/tests/contratos.rs`.
#[cfg(test)]
pub(crate) static DRIVE_NOS_TESTES: AtomicBool = AtomicBool::new(true);

/// O Google Drive existe nesta versão?
pub fn drive_disponivel() -> bool {
    #[cfg(test)]
    if DRIVE_NOS_TESTES.load(Ordering::SeqCst) {
        return true;
    }
    DRIVE_NESTA_VERSAO
}

/// Horário do backup do dia se ninguém mudar.
pub const HORA_PADRAO: &str = "18:00";
/// Cópias mais novas de cada caixa que nunca são apagadas.
const SEMPRE_GUARDAR: usize = 3;
/// Dias sem backup até aparecer o aviso.
pub const DIAS_ATE_AVISAR: i64 = 2;

// ---------------------------------------------------------------------------
// Trabalho em segundo plano (um de cada vez).
// ---------------------------------------------------------------------------

static OCUPADO: AtomicBool = AtomicBool::new(false);
static FAZENDO: Mutex<String> = Mutex::new(String::new());

/// Enquanto existir, ninguém mais começa um backup.
struct Vez;

impl Vez {
    fn pegar(texto: &str) -> Option<Vez> {
        if OCUPADO.swap(true, Ordering::SeqCst) {
            return None;
        }
        dizer(texto);
        Some(Vez)
    }
}

impl Drop for Vez {
    fn drop(&mut self) {
        dizer("");
        OCUPADO.store(false, Ordering::SeqCst);
    }
}

fn dizer(texto: &str) {
    if let Ok(mut f) = FAZENDO.lock() {
        *f = texto.to_string();
    }
}

/// O que o backup está fazendo agora ("" = nada).
pub fn fazendo() -> String {
    FAZENDO.lock().map(|f| f.clone()).unwrap_or_default()
}

/// M5 da R1 da 008: a vez do cofre contínuo, separada da do backup do dia (o envio de uma cópia grande para o Drive
/// pode levar meia hora, e o cofre não espera por ele). A restauração pega as duas: nada do cofre grava no banco
/// enquanto ele é trocado.
static COFRE: AtomicBool = AtomicBool::new(false);

pub(crate) struct VezDoCofre;

impl VezDoCofre {
    pub(crate) fn pegar() -> Option<VezDoCofre> {
        // Sem `then_some(VezDoCofre)`: o valor seria criado (e descartado) mesmo com a vez ocupada, e o `Drop` dele
        // soltaria a vez de quem a tem.
        if COFRE.swap(true, Ordering::SeqCst) {
            return None;
        }
        Some(VezDoCofre)
    }

    /// Espera a vez até `limite`.
    pub(crate) fn esperar(limite: Duration) -> Option<VezDoCofre> {
        let inicio = Instant::now();
        loop {
            if let Some(v) = VezDoCofre::pegar() {
                return Some(v);
            }
            if inicio.elapsed() >= limite {
                return None;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

impl Drop for VezDoCofre {
    fn drop(&mut self) {
        COFRE.store(false, Ordering::SeqCst);
    }
}

pub fn ocupado() -> bool {
    OCUPADO.load(Ordering::SeqCst)
}

// ---------------------------------------------------------------------------
// Ajustes (deste computador, menos a senha, que é da loja).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Ajustes {
    pub pasta: PathBuf,
    pub dias: i64,
    /// "HH:MM"
    pub hora: String,
    pub nuvem: bool,
    /// Parte pública da chave da loja. None = ainda não tem (cópia sem
    /// criptografia, até um gerente entrar).
    pub publica: Option<[u8; 32]>,
}

#[cfg(test)]
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn de_hex(t: &str) -> Option<Vec<u8>> {
    if !t.len().is_multiple_of(2) {
        return None;
    }
    (0..t.len()).step_by(2).map(|i| u8::from_str_radix(t.get(i..i + 2)?, 16).ok()).collect()
}

/// Tamanho do "cadeado" de um gerente: sal (16), nonce (12) e a parte
/// secreta da chave trancada (32 + 16 de conferência).
const ACESSO: usize = 76;

/// A parte pública da chave das cópias: a da linha-raiz assinada (010, T005 P6). Sem a linha-raiz (ainda não é de
/// loja nenhuma), ou com ela ilegível (M2 e B-8 das revisões: a ilegível não derruba quem só quer os ajustes), nenhuma.
/// (T006b, P6: a chave de antes, a `config.backup_publica`, que um caixa conseguia gravar pela troca, saiu.)
pub fn publica_da_loja(conn: &Connection) -> Resultado<Option<[u8; 32]>> {
    Ok(crate::troca::protocolo4::guardado::raiz(conn).ok().flatten().map(|r| r.publica_copias))
}

fn publica_de(segredo: &[u8; 32]) -> [u8; 32] {
    x25519_dalek::PublicKey::from(&x25519_dalek::StaticSecret::from(*segredo)).to_bytes()
}

/// Só nos testes de formato antigo (tipos 1–3): tranca a parte secreta com a senha (Argon2 + ChaCha20-Poly1305).
#[cfg(test)]
fn trancar(segredo: &[u8; 32], senha: &str) -> Resultado<Vec<u8>> {
    let sal: [u8; 16] = aleatorio()?;
    let nonce: [u8; 12] = aleatorio()?;
    let cifra = ChaCha20Poly1305::new_from_slice(&chave_da_senha(senha, &sal)?)
        .map_err(|_| Erro::Interno("chave inválida".into()))?;
    let corpo = cifra
        .encrypt(&nonce.into(), segredo.as_slice())
        .map_err(|_| Erro::Interno("falha ao proteger a chave do backup".into()))?;
    Ok([sal.as_slice(), nonce.as_slice(), corpo.as_slice()].concat())
}

fn destrancar(acesso: &[u8], senha: &str) -> Option<[u8; 32]> {
    if acesso.len() != ACESSO || senha.is_empty() {
        return None;
    }
    let k = chave_da_senha(senha, &acesso[..16]).ok()?;
    let cifra = ChaCha20Poly1305::new_from_slice(&k).ok()?;
    let nonce: [u8; 12] = acesso[16..28].try_into().ok()?;
    cifra.decrypt(&nonce.into(), &acesso[28..]).ok()?.try_into().ok()
}

/// Cadeados dos gerentes ativos (para ir junto em cada backup).
fn acessos_da_loja(conn: &Connection) -> Resultado<Vec<Vec<u8>>> {
    let mut c = conn.prepare(
        "SELECT backup_acesso FROM usuario WHERE gerente = 1 AND ativo = 1 AND backup_acesso IS NOT NULL ORDER BY id",
    )?;
    let lista: Vec<String> = c.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
    Ok(lista.iter().filter_map(|t| de_hex(t)).filter(|v| v.len() == ACESSO).collect())
}

/// Mesmo sem usuários o banco pode conter credenciais antigas. Mantê-las fora das novas cópias.
pub(crate) fn limpar_chave_antiga(conn: &Connection) -> Resultado<()> {
    conn.execute("DELETE FROM config WHERE chave IN ('backup_senha', 'backup_chave')", [])?;
    Ok(())
}

/// Pasta padrão: `backups` ao lado do banco.
pub fn pasta_padrao(caminho_db: Option<&Path>) -> PathBuf {
    caminho_db.and_then(|c| c.parent()).map(|p| p.join("backups")).unwrap_or_else(|| PathBuf::from("backups"))
}

pub fn ajustes(conn: &Connection, caminho_db: Option<&Path>) -> Resultado<Ajustes> {
    let pasta = config::ler(conn, "backup_pasta")?
        .filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
        // Portátil: uma pasta de fora (vinda de outro lugar) não vale.
        .filter(|p| crate::portatil::raiz().is_none_or(|r| crate::portatil::dentro_de(r, p)))
        .unwrap_or_else(|| pasta_padrao(caminho_db));
    let dias = config::ler(conn, "backup_dias")?
        .and_then(|d| d.parse().ok())
        .filter(|d| (1..=365).contains(d))
        .unwrap_or(DIAS_PADRAO);
    let hora = config::ler(conn, "backup_hora")?.filter(|h| hora_valida(h)).unwrap_or_else(|| HORA_PADRAO.to_string());
    // DRV-BETA: sem o Drive nesta versão, nada vai para lá, mesmo com o ajuste ligado numa versão anterior.
    let nuvem = drive_disponivel() && config::ligado(conn, "backup_nuvem")?;
    Ok(Ajustes { pasta, dias, hora, nuvem, publica: publica_da_loja(conn)? })
}

fn hora_valida(h: &str) -> bool {
    let b = h.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && h[..2].parse::<u8>().is_ok_and(|x| x < 24)
        && h[3..].parse::<u8>().is_ok_and(|x| x < 60)
        && b[..2].iter().chain(&b[3..]).all(u8::is_ascii_digit)
}

/// O que vem da tela.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AjustesEntrada {
    pub pasta: String,
    pub dias: String,
    pub hora: String,
}

pub fn salvar_ajustes(conn: &Connection, caminho_db: Option<&Path>, e: &AjustesEntrada) -> Resultado<()> {
    let pasta = e.pasta.trim();
    if !pasta.is_empty() && !Path::new(pasta).is_absolute() {
        return Err(Erro::campo("pasta", "Escolha uma pasta do computador."));
    }
    let dias: i64 = e.dias.trim().parse().map_err(|_| Erro::campo("dias", "Escreva quantos dias (de 1 a 365)."))?;
    if !(1..=365).contains(&dias) {
        return Err(Erro::campo("dias", "Use de 1 a 365 dias."));
    }
    let mut hora = e.hora.trim().to_string();
    if hora.len() == 4 && hora.as_bytes()[1] == b':' {
        hora.insert(0, '0');
    }
    if !hora_valida(&hora) {
        return Err(Erro::campo("hora", "Escreva o horário assim: 18:00."));
    }
    // O portátil guarda os backups só dentro da própria pasta.
    if let Some(raiz) = crate::portatil::raiz() {
        if !pasta.is_empty() && !crate::portatil::dentro_de(raiz, Path::new(pasta)) {
            return Err(Erro::campo(
                "pasta",
                format!("No Rustinho portátil, os backups ficam dentro da pasta dele ({}).", raiz.display()),
            ));
        }
    }
    let padrao = pasta_padrao(caminho_db);
    config::gravar(conn, "backup_pasta", if Path::new(pasta) == padrao { "" } else { pasta })?;
    config::gravar(conn, "backup_dias", &dias.to_string())?;
    config::gravar(conn, "backup_hora", &hora)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Situação (gravada neste computador).
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Situacao {
    /// Último backup que deu certo (UTC) e o seu tamanho.
    pub ultimo: String,
    pub ultimo_tamanho: i64,
    pub ultimo_arquivo: String,
    /// Erro da última tentativa ("" = deu certo).
    pub erro: String,
    pub erro_quando: String,
    pub nuvem_ultimo: String,
    pub nuvem_erro: String,
    /// Desde quando está ligado (para o aviso de "2 dias sem backup").
    pub desde: String,
    pub nuvem_desde: String,
}

pub fn situacao(conn: &Connection) -> Resultado<Situacao> {
    let l = |k: &str| -> Resultado<String> { Ok(config::ler(conn, k)?.unwrap_or_default()) };
    Ok(Situacao {
        ultimo: l("backup_ultimo")?,
        ultimo_tamanho: l("backup_ultimo_tamanho")?.parse().unwrap_or(0),
        ultimo_arquivo: l("backup_ultimo_arquivo")?,
        erro: l("backup_erro")?,
        erro_quando: l("backup_erro_quando")?,
        nuvem_ultimo: l("backup_nuvem_ultimo")?,
        nuvem_erro: l("backup_nuvem_erro")?,
        desde: l("backup_desde")?,
        nuvem_desde: l("backup_nuvem_desde")?,
    })
}

// ---------------------------------------------------------------------------
// Nome dos arquivos: rustinho-AAAAMMDD-HHMMSS-<caixa>[~sequência][-antes].rbk
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NomeBackup {
    pub nome: String,
    /// "AAAAMMDD"
    pub dia: String,
    /// "HHMMSS"
    pub hora: String,
    #[serde(skip)]
    sequencia: u32,
    pub caixa: String,
    /// Cópia feita logo antes de uma restauração.
    pub antes: bool,
}

impl NomeBackup {
    fn ordem(&self) -> (&str, &str, u32) {
        (&self.dia, &self.hora, self.sequencia)
    }
}

pub fn ler_nome(nome: &str) -> Option<NomeBackup> {
    let meio = nome.strip_prefix("rustinho-")?.strip_suffix(&format!(".{EXTENSAO}"))?;
    let mut partes = meio.splitn(3, '-');
    let dia = partes.next()?;
    let hora = partes.next()?;
    let resto = partes.next()?;
    if dia.len() != 8 || hora.len() != 6 || !dia.bytes().chain(hora.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (caixa, antes) = match resto.strip_suffix("-antes") {
        Some(c) => (c, true),
        None => (resto, false),
    };
    let (caixa, sequencia) = match caixa.split_once('~') {
        Some((nome, n)) => {
            let numero = n.parse::<u32>().ok()?;
            if numero < 2 || n != numero.to_string() {
                return None;
            }
            (nome, numero)
        }
        None => (caixa, 1),
    };
    if caixa.is_empty() || !caixa.chars().all(char::is_alphanumeric) {
        return None;
    }
    Some(NomeBackup {
        nome: nome.to_string(),
        dia: dia.into(),
        hora: hora.into(),
        sequencia,
        caixa: caixa.into(),
        antes,
    })
}

/// Nome do arquivo de um backup. `defeito`: cópia de um banco com defeito de
/// integridade (A3) — "rustinho-defeito-...", que não é um nome de backup
/// (`ler_nome` não reconhece): não aparece para restaurar, não conta nem é
/// apagada pela retenção e não vai para o Drive. Fica para o suporte.
fn montar_nome(conn: &Connection, antes: bool, defeito: bool) -> Resultado<String> {
    let (dia, hora): (String, String) = conn.query_row(
        "SELECT strftime('%Y%m%d', 'now', 'localtime'), strftime('%H%M%S', 'now', 'localtime')",
        [],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?;
    #[cfg(test)]
    let hora = if queda_de_teste::agora("mesmo_segundo") { "000000".to_owned() } else { hora };
    let mut caixa = texto::compactar(&config::nome_caixa(conn)?);
    if caixa.is_empty() {
        caixa = "caixa".into();
    }
    Ok(format!(
        "rustinho-{}{dia}-{hora}-{caixa}{}.{EXTENSAO}",
        if defeito { "defeito-" } else { "" },
        if antes { "-antes" } else { "" }
    ))
}

/// Quais cópias apagar: de cada caixa, guarda todas de hoje, a mais nova de
/// cada dia até `dias` atrás e, sempre, as 3 mais novas. A cópia de antes de
/// restaurar fica os `dias` inteiros (T082).
pub fn para_apagar(nomes: &[String], hoje: &str, dias: i64) -> Vec<String> {
    let limite = dia_menos(hoje, dias);
    let mut lista: Vec<NomeBackup> = nomes.iter().filter_map(|n| ler_nome(n)).collect();
    // Mais novas primeiro.
    lista.sort_by(|a, b| b.ordem().cmp(&a.ordem()));
    let mut apagar = Vec::new();
    let mut vistos: Vec<(String, usize, Vec<String>)> = Vec::new(); // (caixa, quantas, dias já guardados)
    for b in lista {
        // T082 (AUD-A-3): a cópia de antes de restaurar fica os `dias` da retenção, fora da regra "uma por dia"
        // e das 3 mais novas (é o que guarda o trabalho de antes de uma restauração errada).
        if b.antes {
            if b.dia.as_str() != hoje && b.dia.as_str() <= limite.as_str() {
                apagar.push(b.nome);
            }
            continue;
        }
        let pos = match vistos.iter().position(|v| v.0 == b.caixa) {
            Some(p) => p,
            None => {
                vistos.push((b.caixa.clone(), 0, Vec::new()));
                vistos.len() - 1
            }
        };
        let v = &mut vistos[pos];
        v.1 += 1;
        if v.1 <= SEMPRE_GUARDAR {
            v.2.push(b.dia.clone());
            continue;
        }
        let guardar = b.dia.as_str() == hoje || (b.dia.as_str() > limite.as_str() && !v.2.contains(&b.dia));
        if guardar {
            v.2.push(b.dia.clone());
        } else {
            apagar.push(b.nome);
        }
    }
    apagar
}

/// "AAAAMMDD" menos `dias`.
fn dia_menos(dia: &str, dias: i64) -> String {
    let ler = || -> Option<time::Date> {
        let mes = time::Month::try_from(dia.get(4..6)?.parse::<u8>().ok()?).ok()?;
        time::Date::from_calendar_date(dia.get(..4)?.parse().ok()?, mes, dia.get(6..8)?.parse().ok()?).ok()
    };
    match ler() {
        Some(d) => {
            let d = d - time::Duration::days(dias);
            format!("{:04}{:02}{:02}", d.year(), u8::from(d.month()), d.day())
        }
        None => String::new(),
    }
}

// ---------------------------------------------------------------------------
// Formato do arquivo: MAGICA, 1 byte, depois:
//   0 = sem senha: o zip (rustinho.db + info.json) como está;
//   1 = com senha, até a 0.9.1: sal 16, nonce 12, o zip criptografado inteiro;
//   2 = com senha, desde a 0.9.11: sal 16, começo do nonce 7, e o zip
//       criptografado em pedaços de 1 MB (cada um com o número do pedaço e
//       a marca de último; nada pode ser cortado, trocado de lugar ou mudado).
// ---------------------------------------------------------------------------

const PEDACO: usize = 1024 * 1024;

fn chave_da_senha(senha: &str, sal: &[u8]) -> Resultado<[u8; 32]> {
    let mut k = [0u8; 32];
    crate::usuarios::argon2()
        .hash_password_into(senha.as_bytes(), sal, &mut k)
        .map_err(|e| Erro::Interno(format!("não foi possível proteger o backup: {e}")))?;
    Ok(k)
}

fn aleatorio<const N: usize>() -> Resultado<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| Erro::Interno(format!("sem números aleatórios: {e}")))?;
    Ok(b)
}

fn nonce_do_pedaco(comeco: &[u8; 7], numero: u32, ultimo: bool) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[..7].copy_from_slice(comeco);
    n[7..11].copy_from_slice(&numero.to_be_bytes());
    n[11] = ultimo as u8;
    n
}

/// Lê até encher o buffer (ou acabar o arquivo). Devolve quantos leu.
fn ler_cheio(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

/// Chave de um arquivo do formato 3 (a mesma dos dois lados da troca).
fn chave_do_arquivo(
    segredo_ou_efemero: &[u8; 32],
    outra_publica: &[u8; 32],
    efemera: &[u8; 32],
    publica: &[u8; 32],
) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let comum = x25519_dalek::StaticSecret::from(*segredo_ou_efemero)
        .diffie_hellman(&x25519_dalek::PublicKey::from(*outra_publica));
    let mut h = Sha256::new();
    h.update(b"rustinho-backup-3");
    h.update(comum.as_bytes());
    h.update(efemera);
    h.update(publica);
    h.finalize().into()
}

fn escrever_pedacos(
    entrada: &mut impl Read,
    destino: &mut impl Write,
    chave: &[u8; 32],
    comeco: &[u8; 7],
) -> Resultado<()> {
    // 010 (T024a, B-4): ler o zip temporário é deste computador; gravar no destino é da pasta do backup.
    let ler_falha = |e: std::io::Error| erro_de_disco(Onde::Computador, e);
    let falha = |e: std::io::Error| erro_de_disco(Onde::Gravar, e);
    let cifra = ChaCha20Poly1305::new_from_slice(chave).map_err(|_| Erro::Interno("chave inválida".into()))?;
    let mut atual = vec![0u8; PEDACO];
    let mut proximo = vec![0u8; PEDACO];
    let mut n = ler_cheio(entrada, &mut atual).map_err(ler_falha)?;
    let mut numero: u32 = 0;
    loop {
        let m = if n == PEDACO { ler_cheio(entrada, &mut proximo).map_err(ler_falha)? } else { 0 };
        let ultimo = m == 0;
        let corpo = cifra
            .encrypt(&nonce_do_pedaco(comeco, numero, ultimo).into(), &atual[..n])
            .map_err(|_| Erro::Interno("falha ao criptografar o backup".into()))?;
        destino.write_all(&corpo).map_err(falha)?;
        if ultimo {
            return Ok(());
        }
        std::mem::swap(&mut atual, &mut proximo);
        n = m;
        numero = numero.checked_add(1).ok_or_else(|| Erro::validacao("O backup ficou grande demais."))?;
    }
}

fn ler_pedacos(
    f: &mut impl Read,
    destino: &mut impl Write,
    chave: &[u8; 32],
    comeco: &[u8; 7],
    senha_errada: fn() -> Erro,
) -> Resultado<()> {
    let ler_falha = |e: std::io::Error| erro_de_disco(Onde::Ler, e);
    let gravar_falha = |e: std::io::Error| erro_de_disco(Onde::Computador, e);
    let incompleto = || Erro::validacao("O backup está incompleto (o arquivo foi cortado).");
    let cifra = ChaCha20Poly1305::new_from_slice(chave).map_err(|_| Erro::Interno("chave inválida".into()))?;
    let tamanho = PEDACO + 16;
    let mut atual = vec![0u8; tamanho];
    let mut proximo = vec![0u8; tamanho];
    let mut n = ler_cheio(f, &mut atual).map_err(ler_falha)?;
    let mut numero: u32 = 0;
    loop {
        if n < 16 {
            return Err(incompleto());
        }
        let m = if n == tamanho { ler_cheio(f, &mut proximo).map_err(ler_falha)? } else { 0 };
        let ultimo = m == 0;
        let claro = cifra.decrypt(&nonce_do_pedaco(comeco, numero, ultimo).into(), &atual[..n]).map_err(|_| {
            if numero == 0 {
                senha_errada()
            } else {
                Erro::validacao("O backup está estragado.")
            }
        })?;
        destino.write_all(&claro).map_err(gravar_falha)?;
        if ultimo {
            return Ok(());
        }
        std::mem::swap(&mut atual, &mut proximo);
        n = m;
        numero = numero.checked_add(1).ok_or_else(|| Erro::validacao("O backup está estragado."))?;
    }
}

/// Grava o zip (do arquivo `origem`) no formato do backup, em `destino`.
/// Com a chave pública da loja: formato 3 (criptografado), levando junto
/// os cadeados dos gerentes. Devolve a chave do arquivo (para conferir a
/// cópia logo depois, sem precisar de senha).
fn embrulhar(
    origem: &Path,
    destino: &mut impl Write,
    publica: Option<&[u8; 32]>,
    acessos: &[Vec<u8>],
    cabecalho: Option<&tipo4::Cabecalho>,
) -> Resultado<Option<[u8; 32]>> {
    // 010 (T024a, B-4): abrir o zip temporário é deste computador; gravar no destino é da pasta do backup.
    let falha = |e: std::io::Error| erro_de_disco(Onde::Gravar, e);
    // 010 (T024b, AM-1): o registro leva a pasta privada que contém a temporária (`.rustinho-tmp-<id>/zip`), estável
    // entre as tentativas; com o caminho do arquivo, a mesma falha anotava uma linha a cada vez.
    let mut entrada = std::fs::File::open(origem).map_err(|e| match origem.parent().and_then(|p| p.parent()) {
        Some(privada) => erro_de_disco_em(Onde::Computador, privada, e),
        None => erro_de_disco(Onde::Computador, e),
    })?;
    destino.write_all(MAGICA).map_err(falha)?;
    // 010 (T005 P6): numa loja da Beta, o tipo 4: o cabeçalho e o corpo cifrado para a pública das cópias da
    // linha-raiz (e não para a `backup_publica`, que um caixa roubado poderia trocar).
    if let Some(c) = cabecalho {
        let bytes = c.bytes()?;
        let p = c.raiz.publica_copias;
        let efemero: [u8; 32] = aleatorio()?;
        let efemera = publica_de(&efemero);
        let chave = tipo4::chave_do_arquivo(&efemero, &p, &efemera, &p, &bytes);
        let comeco: [u8; 7] = aleatorio()?;
        destino.write_all(&[4]).map_err(falha)?;
        destino.write_all(&(bytes.len() as u32).to_be_bytes()).map_err(falha)?;
        destino.write_all(&bytes).map_err(falha)?;
        destino.write_all(&efemera).map_err(falha)?;
        destino.write_all(&comeco).map_err(falha)?;
        escrever_pedacos(&mut entrada, destino, &chave, &comeco)?;
        return Ok(Some(chave));
    }
    let Some(p) = publica else {
        destino.write_all(&[0]).map_err(falha)?;
        std::io::copy(&mut entrada, destino).map_err(falha)?;
        return Ok(None);
    };
    let efemero: [u8; 32] = aleatorio()?;
    let efemera = publica_de(&efemero);
    let chave = chave_do_arquivo(&efemero, p, &efemera, p);
    let comeco: [u8; 7] = aleatorio()?;
    let acessos: Vec<&Vec<u8>> = acessos.iter().filter(|a| a.len() == ACESSO).take(255).collect();
    destino.write_all(&[3]).map_err(falha)?;
    destino.write_all(p).map_err(falha)?;
    destino.write_all(&efemera).map_err(falha)?;
    destino.write_all(&comeco).map_err(falha)?;
    destino.write_all(&[acessos.len() as u8]).map_err(falha)?;
    for a in acessos {
        destino.write_all(a).map_err(falha)?;
    }
    escrever_pedacos(&mut entrada, destino, &chave, &comeco)?;
    Ok(Some(chave))
}

/// 010 (T005 P6, G4): a cópia é de outra loja (a chave da loja do cabeçalho não é a deste computador).
pub const TEXTO_COPIA_DE_OUTRA_LOJA: &str =
    "Esta cópia é de outra loja. Para não misturar as duas lojas, ela não foi restaurada; nada foi mudado.";
/// 010 (T005 P6, F4): o banco de dentro da cópia não é da loja do cabeçalho.
pub const TEXTO_COPIA_ESTRAGADA: &str =
    "Esta cópia está estragada (o banco de dentro não é da loja dela). Ela não foi restaurada; nada foi mudado.";
/// 010 (T009, P4; B-2 da revisão 16): o registro da loja dentro da cópia não se lê.
pub const TEXTO_COPIA_COM_O_REGISTRO_ILEGIVEL: &str = "Esta cópia foi feita quando o registro da loja já estava com \
     defeito, e não serve para restaurar. Ela não foi restaurada; nada foi mudado. Use uma cópia mais antiga ou fale \
     com o suporte do Rustinho.";

/// 010 (T005 P6, G4): as contas de agora dos gerentes deste computador (vazias sem a chave da Beta).
fn contas_daqui(conn: &Connection) -> Resultado<Vec<tipo4::ContaNoCabecalho>> {
    // M2 da revisão intermediária: com a linha-raiz ilegível, nenhuma conta daqui (a do cabeçalho da cópia abre).
    match crate::troca::protocolo4::guardado::raiz(conn) {
        Ok(Some(r)) => tipo4::contas_dos_gerentes(conn, &r),
        _ => Ok(Vec::new()),
    }
}

/// 010 (T005 P6, F3): a cópia é da Beta (tipo 4, com o banco de estrutura da Beta), lida pelo cabeçalho, sem a senha.
/// As boas-vindas listam só estas.
pub fn da_beta(arquivo: &Path) -> bool {
    tipo4::do_arquivo(arquivo).is_some_and(|c| c.estrutura >= estrutura::PRIMEIRA_ESTRUTURA_DA_BETA as i64)
}

/// O arquivo pede senha?
pub fn tem_senha(bytes: &[u8]) -> Option<bool> {
    if bytes.len() < 9 || &bytes[..8] != MAGICA {
        return None;
    }
    Some(bytes[8] != 0)
}

fn senha_errada() -> Erro {
    Erro::campo("senha", "A senha não abre este backup (ou o arquivo está estragado).")
}

fn senha_de_gerente_errada() -> Erro {
    Erro::campo(
        "senha",
        "Essa senha não abre este backup. Use a senha de um gerente: a atual deste caixa ou a de quando o backup foi feito.",
    )
}

/// 010 (T009b P2; parecer 89, M5): na cópia da Beta (tipo 4), o código de recuperação de um gerente também abre.
pub const TEXTO_SENHA_DA_COPIA_ERRADA: &str =
    "Essa senha não abre esta cópia. Use a senha de um gerente (a atual ou a de quando a cópia foi feita) ou o código \
     de recuperação de um gerente.";
pub const TEXTO_DIGITE_A_SENHA_DA_COPIA: &str =
    "Digite a senha de um gerente ou o código de recuperação para abrir esta cópia.";

/// Maior backup do formato antigo (que é lido inteiro na memória).
#[cfg(test)]
#[cfg(target_os = "android")]
const TAMANHO_FORMATO_ANTIGO: u64 = 128 * 1024 * 1024;
#[cfg(test)]
#[cfg(not(target_os = "android"))]
const TAMANHO_FORMATO_ANTIGO: u64 = 1024 * 1024 * 1024;

/// Maior backup do formato antigo, com ajuste só para os testes (F-11): o
/// teste de "grande demais" não precisa de um arquivo de gigabytes.
#[cfg(test)]
fn limite_formato_antigo() -> u64 {
    let v = limites_de_teste::FORMATO_ANTIGO.with(|c| c.get());
    if v == 0 {
        TAMANHO_FORMATO_ANTIGO
    } else {
        v
    }
}

/// Maior banco dentro de um backup, com o mesmo ajuste para os testes.
fn limite_do_banco() -> u64 {
    #[cfg(test)]
    {
        let v = limites_de_teste::BANCO.with(|c| c.get());
        if v != 0 {
            return v;
        }
    }
    TAMANHO_BANCO
}

/// Ajuste dos limites por teste (cada teste roda na sua própria thread, então
/// um teste não muda o limite dos outros).
#[cfg(test)]
mod limites_de_teste {
    use std::cell::Cell;
    thread_local! {
        pub static FORMATO_ANTIGO: Cell<u64> = const { Cell::new(0) };
        pub static BANCO: Cell<u64> = const { Cell::new(0) };
        /// F01: idade mínima (s) das sobras de uma queda que o backup apaga.
        pub static IDADE_DAS_SOBRAS: Cell<Option<u64>> = const { Cell::new(None) };
        /// A3 da R1 da 008: o cofre "cai" logo depois de gravar o claro do lote (sem limpar nada).
        pub static QUEDA_NO_LOTE: Cell<bool> = const { Cell::new(false) };
        /// M5 da R1 da 008: quanto (s) o fechar espera o cofre, e a restauração espera a vez do cofre.
        pub static COFRE_AO_FECHAR: Cell<Option<u64>> = const { Cell::new(None) };
        pub static COFRE_NA_RESTAURACAO: Cell<Option<u64>> = const { Cell::new(None) };
    }
}

/// Como abrir um backup.
pub enum Como<'a> {
    /// A chave do arquivo (logo depois de fazer, para conferir).
    Chave([u8; 32]),
    /// Senha digitada: de um gerente (formato 3) ou do backup (antigos),
    /// e os cadeados dos gerentes de agora deste caixa. 010 (T005 P6, G4): no
    /// tipo 4, também as contas de agora deste computador (quem trocou a senha
    /// depois da cópia restaura com a de agora).
    Senha { senha: &'a str, acessos: &'a [Vec<u8>], contas: &'a [tipo4::ContaNoCabecalho] },
}

/// Tira o zip de dentro do backup e grava em `destino`.
fn desembrulhar(arquivo: &Path, destino: &mut impl Write, como: &Como) -> Resultado<()> {
    // Parecer 101 (AJ-9): o caminho do backup vai ao registro (nunca à tela). 010 (T024b, AM-1): a pasta do backup, e
    // não o arquivo (que muda a cada tentativa e furava o limite do registro).
    let ler_falha = |e: std::io::Error| erro_de_disco_em(Onde::Ler, arquivo.parent().unwrap_or(arquivo), e);
    let gravar_falha = |e: std::io::Error| erro_de_disco(Onde::Computador, e);
    let mut f = std::fs::File::open(arquivo).map_err(ler_falha)?;
    let mut cabeca = [0u8; 9];
    if ler_cheio(&mut f, &mut cabeca).map_err(ler_falha)? < 9 || tem_senha(&cabeca).is_none() {
        return Err(Erro::validacao("Este arquivo não é um backup do Rustinho."));
    }
    let tipo = cabeca[8];
    if tipo == 0 {
        std::io::copy(&mut f, destino).map_err(gravar_falha)?;
        return Ok(());
    }
    let incompleto = || Erro::validacao("O backup está incompleto (o arquivo foi cortado).");
    let (senha, acessos_aqui) = match como {
        Como::Senha { senha, acessos, .. } => (*senha, *acessos),
        Como::Chave(_) => ("", &[][..]),
    };
    if tipo == 4 {
        // 010 (T005 P6): o cabeçalho (legível sem a senha), a efêmera, o começo do nonce e os pedaços.
        let (cab, bytes) = tipo4::ler(&mut f)?;
        let mut fixo = [0u8; 32 + 7];
        if ler_cheio(&mut f, &mut fixo).map_err(ler_falha)? < fixo.len() {
            return Err(incompleto());
        }
        let efemera: [u8; 32] = fixo[..32].try_into().unwrap_or_default();
        let comeco: [u8; 7] = fixo[32..39].try_into().unwrap_or_default();
        let publica = cab.raiz.publica_copias;
        let chave = match como {
            Como::Chave(k) => *k,
            Como::Senha { contas, .. } => {
                if senha.is_empty() {
                    return Err(Erro::campo("senha", TEXTO_DIGITE_A_SENHA_DA_COPIA));
                }
                let segredo = tipo4::abrir_segredo(&cab, senha, contas)
                    .ok_or_else(|| Erro::campo("senha", TEXTO_SENHA_DA_COPIA_ERRADA))?;
                tipo4::chave_do_arquivo(&segredo, &efemera, &efemera, &publica, &bytes)
            }
        };
        return ler_pedacos(&mut f, destino, &chave, &comeco, senha_errada);
    }
    if tipo == 3 {
        let mut fixo = [0u8; 32 + 32 + 7 + 1];
        if ler_cheio(&mut f, &mut fixo).map_err(ler_falha)? < fixo.len() {
            return Err(incompleto());
        }
        let publica: [u8; 32] = fixo[..32].try_into().unwrap_or_default();
        let efemera: [u8; 32] = fixo[32..64].try_into().unwrap_or_default();
        let comeco: [u8; 7] = fixo[64..71].try_into().unwrap_or_default();
        let mut no_arquivo = vec![0u8; fixo[71] as usize * ACESSO];
        if ler_cheio(&mut f, &mut no_arquivo).map_err(ler_falha)? < no_arquivo.len() {
            return Err(incompleto());
        }
        let chave = match como {
            Como::Chave(k) => *k,
            Como::Senha { .. } => {
                if senha.is_empty() {
                    return Err(Erro::campo("senha", "Digite a senha de um gerente para abrir este backup."));
                }
                let mut tentados: Vec<&[u8]> = Vec::new();
                let segredo = no_arquivo
                    .chunks(ACESSO)
                    .chain(acessos_aqui.iter().map(|a| a.as_slice()))
                    .filter(|a| {
                        let novo = !tentados.contains(a);
                        tentados.push(a);
                        novo
                    })
                    .find_map(|a| destrancar(a, senha).filter(|s| publica_de(s) == publica))
                    .ok_or_else(senha_de_gerente_errada)?;
                chave_do_arquivo(&segredo, &efemera, &efemera, &publica)
            }
        };
        return ler_pedacos(&mut f, destino, &chave, &comeco, senha_errada);
    }
    if !matches!(tipo, 1 | 2) {
        return Err(Erro::validacao("Este backup é de uma versão mais nova do Rustinho. Atualize o Rustinho antes."));
    }
    #[cfg(test)]
    if estrutura::estruturas_antigas_no_teste() {
        return ler_formatos_um_e_dois(f, arquivo, destino, tipo, senha);
    }
    Err(Erro::campo(estrutura::CAMPO_ANTES_DA_BETA, TEXTO_COPIA_ANTES_DA_BETA))
}

#[cfg(test)]
fn ler_formatos_um_e_dois(
    mut f: std::fs::File,
    arquivo: &Path,
    destino: &mut impl Write,
    tipo: u8,
    senha: &str,
) -> Resultado<()> {
    let ler_falha = |e: std::io::Error| erro_de_disco_em(Onde::Ler, arquivo.parent().unwrap_or(arquivo), e);
    let gravar_falha = |e: std::io::Error| erro_de_disco(Onde::Computador, e);
    let incompleto = || Erro::validacao("O backup está incompleto (o arquivo foi cortado).");
    // Formatos antigos (até a 0.9.11): a senha do backup de então.
    let mut sal = [0u8; 16];
    if ler_cheio(&mut f, &mut sal).map_err(ler_falha)? < 16 {
        return Err(incompleto());
    }
    if senha.is_empty() {
        return Err(Erro::campo("senha", "Este backup é de antes da 0.9.11: digite a senha do backup daquela época."));
    }
    let chave = chave_da_senha(senha, &sal)?;
    if tipo == 1 {
        // Formato antigo: lido inteiro na memória, então tem tamanho máximo.
        let tamanho = std::fs::metadata(arquivo).map(|m| m.len()).unwrap_or(u64::MAX);
        if tamanho > limite_formato_antigo() {
            return Err(Erro::validacao(
                "Este backup antigo é grande demais para abrir neste aparelho. Abra num computador.",
            ));
        }
        let cifra = ChaCha20Poly1305::new_from_slice(&chave).map_err(|_| Erro::Interno("chave inválida".into()))?;
        let mut nonce = [0u8; 12];
        if ler_cheio(&mut f, &mut nonce).map_err(ler_falha)? < 12 {
            return Err(incompleto());
        }
        let mut corpo = Vec::new();
        f.read_to_end(&mut corpo).map_err(ler_falha)?;
        let claro = cifra.decrypt(&nonce.into(), corpo.as_slice()).map_err(|_| senha_errada())?;
        destino.write_all(&claro).map_err(gravar_falha)?;
        return Ok(());
    }
    let mut comeco = [0u8; 7];
    if ler_cheio(&mut f, &mut comeco).map_err(ler_falha)? < 7 {
        return Err(incompleto());
    }
    ler_pedacos(&mut f, destino, &chave, &comeco, senha_errada)
}

/// Tipo de um arquivo de backup (0 = sem criptografia).
fn tipo_do_arquivo(arquivo: &Path) -> Option<u8> {
    let mut cabeca = [0u8; 9];
    std::fs::File::open(arquivo).ok()?.read_exact(&mut cabeca).ok()?;
    tem_senha(&cabeca).map(|_| cabeca[8])
}

// ---------------------------------------------------------------------------
// Fazer e conferir.
// ---------------------------------------------------------------------------

fn abrir_conexao(caminho_db: &Path) -> Resultado<Connection> {
    let mut conn = Connection::open(caminho_db)?;
    conn.busy_timeout(Duration::from_secs(20))?;
    // D-05: espera a vez de gravar em vez de falhar (veja `Banco::preparar`).
    conn.set_transaction_behavior(rusqlite::TransactionBehavior::Immediate);
    estrutura::registrar_funcoes(&conn)?;
    Ok(conn)
}

/// Pasta temporária própria, apagada ao sair.
struct Temporaria(PathBuf);

impl Temporaria {
    /// F01 (dev.3.3): a pasta temporária fica SEMPRE na pasta privada do
    /// Rustinho (a do banco), nunca na de destino do backup nem ao lado do
    /// arquivo aberto (pen drive, pasta sincronizada com a nuvem): é nela que
    /// fica, por um instante, a cópia do banco sem tranca.
    fn nova(privada: &Path) -> Resultado<Temporaria> {
        let p = privada.join(format!(".rustinho-tmp-{}", tempo::novo_id()));
        // Parecer 101 (AJ-9): a pasta privada vai ao registro (a temporária muda a cada vez, e a mesma falha seguida
        // deixaria de ser uma linha só).
        std::fs::create_dir_all(&p).map_err(|e| erro_de_disco_em(Onde::Computador, privada, e))?;
        crate::arquivos::so_do_usuario(&p, "pasta temporária do backup");
        Ok(Temporaria(p))
    }
}

/// A pasta privada do Rustinho: a do banco (sem banco em arquivo, só nos
/// testes, a temporária do sistema).
fn pasta_privada(caminho_db: Option<&Path>) -> PathBuf {
    caminho_db.and_then(Path::parent).map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir)
}

/// Sobras de uma queda no meio do backup ou da restauração (pastas
/// temporárias na pasta privada, com a cópia sem tranca): saem no backup
/// seguinte. Só as com mais de uma hora, para não apagar a de uma conferência
/// que esteja em andamento.
fn apagar_sobras(privada: &Path) {
    let idade = idade_das_sobras();
    for e in std::fs::read_dir(privada).into_iter().flatten().flatten() {
        if !e.file_name().to_string_lossy().starts_with(".rustinho-tmp-") {
            continue;
        }
        let velha =
            e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d >= idade);
        if velha {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

fn limite_do_cofre_na_restauracao() -> u64 {
    #[cfg(test)]
    if let Some(s) = limites_de_teste::COFRE_NA_RESTAURACAO.with(|c| c.get()) {
        return s;
    }
    120
}

fn idade_das_sobras() -> Duration {
    #[cfg(test)]
    if let Some(s) = limites_de_teste::IDADE_DAS_SOBRAS.with(|c| c.get()) {
        return Duration::from_secs(s);
    }
    Duration::from_secs(3600)
}

impl Drop for Temporaria {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Informações guardadas dentro do backup.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Info {
    pub versao: String,
    pub estrutura: i64,
    pub loja: String,
    pub caixa: String,
    pub dispositivo: String,
    pub quando: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    so_para_suporte: bool,
    // Somente o computador que conferiu a cópia pode informar esta ressalva.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    aviso_loja: Option<String>,
}

impl Info {
    fn exigir_restauravel(&self) -> Resultado<()> {
        if self.so_para_suporte {
            return Err(Erro::validacao("Esta cópia é só para o suporte. Escolha outro backup para restaurar a loja."));
        }
        Ok(())
    }
}

/// Cópia pronta.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Feito {
    pub arquivo: String,
    pub tamanho: i64,
}

/// Um erro de disco na pasta do backup (a escolhida pela pessoa).
fn erro_pasta(pasta: &Path, e: std::io::Error) -> Erro {
    erro_de_disco(Onde::Pasta(pasta), e)
}

/// 010 (T024a, V5 e V6 do 26a, com a emenda E-99): onde um erro de disco do backup aconteceu. Decide o começo da
/// frase, o conselho e se a pasta é do próprio Rustinho (`Computador`, `Restauracao`).
enum Onde<'a> {
    /// A pasta do backup (gravar nela).
    Pasta(&'a Path),
    /// Gravar o arquivo do backup no destino.
    Gravar,
    /// Ler um backup (para conferir ou restaurar).
    Ler,
    /// A pasta privada e a temporária deste computador (a cópia do banco, o zip, o backup aberto).
    Computador,
    /// A marca da restauração, ao lado do banco (antes de trocar o banco).
    Restauracao,
}

/// O conselho do erro na pasta do backup (e ao gravar o arquivo nela).
const TEXTO_CONSELHO_PASTA: &str =
    "Confira o pen drive ou o disco, ou escolha outra pasta em Configurações › Simultaneidade › Backup.";
/// O conselho quando o disco da pasta do backup não aceita um arquivo desse tamanho: não falta espaço, falta outro disco.
const TEXTO_CONSELHO_PASTA_GRANDE: &str = "Este disco não aceita um arquivo desse tamanho, mesmo com espaço livre. \
     Use outro pen drive ou disco, ou escolha outra pasta em Configurações › Simultaneidade › Backup.";
/// O conselho do erro ao ler um backup.
const TEXTO_CONSELHO_LER: &str = "Confira se o pen drive ou o disco com o backup está ligado.";
/// Quantos caracteres do nome da pasta a frase mostra, no máximo (o "…" conta). E-99 (M-3) pedia 20; com 20, a causa
/// mais longa ("no lugar da pasta tem um arquivo") passava dos 90 caracteres que o aviso do Início mostra
/// (`avisos.rs`, `curto`). Com 16, a causa inteira cabe (o teste T15 mede).
const NOME_DA_PASTA_NA_TELA: usize = 16;

/// O nome da pasta para a frase: só o último pedaço do caminho, cortado com "…". `None` na raiz e num nome que começa
/// com "." (a pasta temporária do cofre, que a pessoa não escolheu): a frase diz "a pasta escolhida".
fn nome_da_pasta(p: &Path) -> Option<String> {
    let nome = p.file_name()?.to_string_lossy().to_string();
    if nome.is_empty() || nome.starts_with('.') {
        return None;
    }
    if nome.chars().count() <= NOME_DA_PASTA_NA_TELA {
        return Some(nome);
    }
    let mut curto: String = nome.chars().take(NOME_DA_PASTA_NA_TELA - 1).collect();
    curto.push('…');
    Some(curto)
}

impl Onde<'_> {
    fn inicio(&self) -> String {
        match self {
            Onde::Pasta(p) => match nome_da_pasta(p) {
                Some(n) => format!("Não deu para gravar o backup na pasta “{n}”"),
                None => "Não deu para gravar o backup na pasta escolhida".into(),
            },
            Onde::Gravar => "Não deu para gravar o backup".into(),
            Onde::Ler => "Não deu para ler o backup".into(),
            Onde::Computador => "Não deu para preparar a cópia neste computador".into(),
            Onde::Restauracao => "Não deu para começar a restauração, e nada foi mudado".into(),
        }
    }

    /// O conselho depois da `causa`. Parecer 101 (AJ-7): o disco cheio num lugar do próprio Rustinho pede para liberar
    /// espaço neste computador. O arquivo grande demais tem conselho próprio: liberar espaço não resolve.
    fn conselho(&self, causa: &str) -> &'static str {
        if causa == crate::arquivos::TEXTO_DISCO_ARQUIVO_GRANDE {
            return match self {
                Onde::Pasta(_) | Onde::Gravar => TEXTO_CONSELHO_PASTA_GRANDE,
                Onde::Computador | Onde::Restauracao => crate::arquivos::TEXTO_DISCO_GRANDE_NESTE_COMPUTADOR,
                Onde::Ler => crate::arquivos::TEXTO_DISCO_TENTE_DE_NOVO,
            };
        }
        match self {
            Onde::Pasta(_) | Onde::Gravar => TEXTO_CONSELHO_PASTA,
            Onde::Ler => TEXTO_CONSELHO_LER,
            Onde::Computador if causa == crate::arquivos::TEXTO_DISCO_CHEIO => TEXTO_CONSELHO_LIBERAR_ESPACO,
            // 010 (T024b, AM-2): na restauração, a frase não diz qual disco; o conselho diz.
            Onde::Restauracao if causa == crate::arquivos::TEXTO_DISCO_CHEIO => {
                TEXTO_CONSELHO_LIBERAR_ESPACO_NESTE_COMPUTADOR
            }
            Onde::Computador | Onde::Restauracao => crate::arquivos::TEXTO_DISCO_TENTE_DE_NOVO,
        }
    }

    fn interno(&self) -> bool {
        matches!(self, Onde::Computador | Onde::Restauracao)
    }

    /// A causa de um erro de disco aqui (`None` = o ramo "outro"). Parecer 101 (AJ-8): ao ler um backup, o que falta
    /// é o arquivo, não a pasta.
    fn causa(&self, kind: std::io::ErrorKind) -> Option<&'static str> {
        match self {
            Onde::Ler if kind == std::io::ErrorKind::NotFound => Some(TEXTO_BACKUP_NAO_ENCONTRADO),
            _ => crate::arquivos::frase_do_disco(kind, self.interno()),
        }
    }

    /// O lugar, para o registro (com o caminho inteiro, que fica só no registro local). Parecer 101 (AJ-9): o
    /// `caminho`, quando o chamador o tem à mão, vai junto.
    fn para_o_registro(&self, caminho: Option<&Path>) -> String {
        let lugar = match self {
            Onde::Pasta(p) => return format!("pasta {}", p.display()),
            Onde::Gravar => "gravar o arquivo",
            Onde::Ler => "ler o arquivo",
            Onde::Computador => "pasta deste computador",
            Onde::Restauracao => "marca da restauração",
        };
        match caminho {
            Some(c) => format!("{lugar} ({})", c.display()),
            None => lugar.into(),
        }
    }

    /// A chave do `registro::anotar_limitado` (parecer 101, AJ-1): o lugar e o tipo do erro. O caminho entra só na
    /// pasta do backup, que é o próprio lugar (a escolhida pela pessoa; uma por loja).
    fn chave_do_registro(&self, kind: std::io::ErrorKind) -> String {
        match self {
            Onde::Pasta(p) => format!("backup:pasta {}:{kind:?}", p.display()),
            Onde::Gravar => format!("backup:gravar:{kind:?}"),
            Onde::Ler => format!("backup:ler:{kind:?}"),
            Onde::Computador => format!("backup:computador:{kind:?}"),
            Onde::Restauracao => format!("backup:restauracao:{kind:?}"),
        }
    }
}

/// O conselho do disco cheio num lugar do próprio Rustinho (parecer 101, AJ-7).
const TEXTO_CONSELHO_LIBERAR_ESPACO: &str = "Libere espaço e tente de novo.";
/// O conselho do disco cheio na restauração (010, T024b, AM-2): a marca fica ao lado do banco, neste computador.
const TEXTO_CONSELHO_LIBERAR_ESPACO_NESTE_COMPUTADOR: &str = "Libere espaço neste computador e tente de novo.";
/// A causa ao ler um backup que não está lá (parecer 101, AJ-8).
const TEXTO_BACKUP_NAO_ENCONTRADO: &str = "o arquivo do backup não foi encontrado";

/// A frase da tela de um erro de disco de um `kind`, sem anotar.
fn frase_de_disco(onde: &Onde, kind: std::io::ErrorKind) -> Erro {
    let inicio = onde.inicio();
    match onde.causa(kind) {
        Some(causa) => Erro::validacao(format!("{inicio}: {causa}. {}", onde.conselho(causa))),
        None => Erro::validacao(format!("{inicio}. {}", crate::arquivos::TEXTO_DISCO_TENTE_DE_NOVO)),
    }
}

/// Um erro de disco do backup: o detalhe (o lugar com o caminho e o texto do sistema) vai ao registro; a tela recebe
/// a frase com o lugar, a causa e o conselho (no ramo "outro", sem o texto do sistema).
fn erro_de_disco(onde: Onde, e: std::io::Error) -> Erro {
    erro_de_disco_com(onde, None, e)
}

/// Como o `erro_de_disco`, com o caminho que o chamador tem à mão (só no registro; parecer 101, AJ-9).
fn erro_de_disco_em(onde: Onde, caminho: &Path, e: std::io::Error) -> Erro {
    erro_de_disco_com(onde, Some(caminho), e)
}

fn erro_de_disco_com(onde: Onde, caminho: Option<&Path>, e: std::io::Error) -> Erro {
    // Parecer 101 (AJ-1): o backup automático tenta de novo a cada 5 minutos; a mesma falha seguida anota uma vez
    // (de novo quando o texto muda ou depois de 6 horas).
    crate::registro::anotar_limitado(
        &onde.chave_do_registro(e.kind()),
        &format!("backup: {}: {e}", onde.para_o_registro(caminho)),
    );
    frase_de_disco(&onde, e.kind())
}

/// O erro ao comprimir: o de disco (o `ZipError::Io`, como o disco cheio) vira a frase de disco deste computador; o
/// resto continua erro do programa.
fn erro_do_zip(e: zip::result::ZipError) -> Erro {
    match e {
        zip::result::ZipError::Io(io) => erro_de_disco(Onde::Computador, io),
        outro => Erro::Interno(format!("falha ao comprimir: {outro}")),
    }
}

/// O erro da cópia do banco (`VACUUM INTO`): o disco cheio (`SQLITE_FULL`) vira a frase de disco deste computador
/// (o detalhe vai ao registro); o resto continua erro do banco.
fn erro_do_vacuum(e: rusqlite::Error) -> Erro {
    match &e {
        rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::DiskFull => {
            // Parecer 101 (AJ-1): uma linha enquanto a mesma falha se repete.
            crate::registro::anotar_limitado(
                "backup:computador:vacuum",
                &format!("backup: {}: {e}", Onde::Computador.para_o_registro(None)),
            );
            frase_de_disco(&Onde::Computador, std::io::ErrorKind::StorageFull)
        }
        _ => e.into(),
    }
}

/// O que a cópia que não passou na conferência diz (ponto l; E-99, B-2). O detalhe vai ao registro.
const TEXTO_COPIA_NAO_CONFERIU: &str =
    "A cópia foi gravada, mas não passou na conferência e foi apagada. Os backups antigos foram mantidos.";
/// O que a restauração diz quando a cópia de antes não foi guardada (ponto n; E-99, B-2).
const TEXTO_SEM_COPIA_DE_ANTES: &str = "Nada foi mudado, porque a cópia de antes não foi guardada.";

/// Faz uma cópia agora (no computador). `antes` = cópia de antes de restaurar.
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn fazer(caminho_db: &Path, antes: bool) -> Resultado<Feito> {
    let conn = abrir_conexao(caminho_db)?;
    let r = fazer_com(&conn, caminho_db, antes);
    // A3: no banco com defeito nada é gravado (nem a situação do backup).
    if (!antes || r.is_err()) && estrutura::defeito(caminho_db).is_none() {
        anotar(&conn, &r)?;
    }
    r
}

fn anotar(conn: &Connection, r: &Resultado<Feito>) -> Resultado<()> {
    match r {
        Ok(f) => {
            config::gravar(conn, "backup_ultimo", &tempo::agora())?;
            config::gravar(conn, "backup_ultimo_tamanho", &f.tamanho.to_string())?;
            config::gravar(conn, "backup_ultimo_arquivo", &f.arquivo)?;
            config::gravar(conn, "backup_erro", "")?;
        }
        Err(e) => {
            // 010 (T024a, ponto k): o backup automático não passa pelo `envelope`: o detalhe do erro do programa e do
            // banco vai ao registro aqui, e a tela recebe a frase simples.
            // Parecer 101 (AJ-1): uma linha enquanto a mesma falha se repete (o automático tenta a cada 5 minutos). A
            // chave é a do banco deste computador (uma só no Rustinho; nos testes, cada um tem o seu).
            if matches!(e, Erro::Interno(_) | Erro::Banco(_)) {
                crate::registro::anotar_limitado(
                    &format!("backup:anotar:{}", conn.path().unwrap_or_default()),
                    &format!("backup: {e}"),
                );
            }
            config::gravar(conn, "backup_erro", &e.para_a_tela())?;
            config::gravar(conn, "backup_erro_quando", &tempo::agora())?;
        }
    }
    Ok(())
}

pub(crate) fn fazer_com(conn: &Connection, caminho_db: &Path, antes: bool) -> Resultado<Feito> {
    fazer_com_reserva(conn, caminho_db, antes, None, None)
}

/// Como o `fazer_com`. `reserva` é o cabeçalho a usar quando a linha-raiz deste computador não se lê (M2 da revisão
/// intermediária: a cópia de antes de uma restauração, que é o remédio, usa o cabeçalho da cópia que entra).
fn fazer_com_reserva(
    conn: &Connection,
    caminho_db: &Path,
    antes: bool,
    reserva: Option<&tipo4::Cabecalho>,
    encerrando: Option<&str>,
) -> Resultado<Feito> {
    fazer_conferindo(conn, caminho_db, antes, reserva, encerrando, || Ok(())).map(|(feito, ())| feito)
}

/// A junção só recebe a transação para confirmar depois que a cópia está pronta.
/// Se ela recusar a mudança, a guarda do parcial descarta só este arquivo.
pub(crate) fn copiar_para_juncao<T>(
    conn: &Connection,
    caminho_db: &Path,
    preparar: impl FnOnce() -> Resultado<T>,
) -> Resultado<T> {
    fazer_conferindo(conn, caminho_db, true, None, None, preparar).map(|(_, preparada)| preparada)
}

fn fazer_conferindo<T>(
    conn: &Connection,
    caminho_db: &Path,
    antes: bool,
    reserva: Option<&tipo4::Cabecalho>,
    encerrando: Option<&str>,
    preparar: impl FnOnce() -> Resultado<T>,
) -> Resultado<(Feito, T)> {
    let a = ajustes(conn, Some(caminho_db))?;
    // 010 (T005 P6): numa loja da Beta, o tipo 4, com os cadeados das contas dos gerentes no cabeçalho.
    let cabecalho = match (tipo4::montar(conn), reserva) {
        // B-5 do parecer 114: na loja sem nenhuma conta de gerente, a cópia de antes sairia sem cadeado (ninguém a
        // abriria, e o "voltar" ofereceria uma cópia que não abre): usa o cabeçalho da cópia que entra, cujos gerentes
        // são os da loja depois da restauração.
        (Ok(Some(c)), Some(r)) if antes && c.contas.is_empty() => {
            crate::registro::anotar(
                "a loja não tem conta de gerente: a cópia de antes usa o cabeçalho da cópia que entra",
            );
            Some(r.clone())
        }
        (Ok(c), _) => c,
        (Err(e), Some(r)) => {
            crate::registro::anotar(&format!(
                "a linha-raiz deste computador não se lê ({e}): a cópia de antes usa o cabeçalho da cópia que entra"
            ));
            Some(r.clone())
        }
        (Err(e), None) => return Err(e),
    };
    if cabecalho.as_ref().is_some_and(|c| c.contas.is_empty()) && !antes {
        crate::registro::anotar("backup sem nenhuma conta de gerente: não foi feito; os antigos foram mantidos");
        return Err(Erro::validacao(
            "Não deu para fazer o backup: nenhum gerente consegue abrir os backups novos agora. Os backups antigos \
             foram mantidos.",
        ));
    }
    // T073 (OPUS-A-3), T091 (N3 da 2ª conferência) e T096 (N3 da 3ª): trancado sem nenhum cadeado de gerente,
    // ninguém abre o backup. Ele nem é feito (nem a cópia do banco, que o automático repetiria a cada 5 minutos):
    // sai como erro (o aviso do Início), e os antigos ficam. A cópia de antes de restaurar segue como sempre.
    if cabecalho.is_none() && a.publica.is_some() && !antes && acessos_da_loja(conn)?.is_empty() {
        crate::registro::anotar("backup sem nenhum cadeado de gerente: não foi feito; os antigos foram mantidos");
        return Err(Erro::validacao(
            "Não deu para fazer o backup: nenhum gerente consegue abrir os backups novos agora. Peça a um gerente \
             para entrar no Rustinho com a senha dele, e faça o backup de novo. Os backups antigos foram mantidos.",
        ));
    }
    std::fs::create_dir_all(&a.pasta).map_err(|e| erro_pasta(&a.pasta, e))?;
    let privada = pasta_privada(Some(caminho_db));
    apagar_sobras(&privada);
    let uso_da_pasta = proteger_parciais(&a.pasta)?;
    let tmp = Temporaria::nova(&privada)?;

    // FALHA-06: o banco de origem também é conferido. Com defeito, o backup
    // é feito assim mesmo (pode ser o que sobrou de bom), mas sai como erro
    // ("não íntegro") e os backups antigos não são apagados.
    let defeito_na_origem =
        estrutura::conferir_integridade(conn).err().map(|e| e.to_string()).or_else(|| estrutura::defeito(caminho_db));

    // 1. Foto do banco.
    let foto = tmp.0.join("rustinho.db");
    // T072 (AUD-A-2): com o defeito numa página de dados, nem a cópia lógica sai. Na cópia de antes de restaurar
    // (restaurar é a saída do banco com defeito), vão os arquivos do banco como estão, para o suporte, e a
    // restauração segue; antes, ela era recusada e o caixa ficava sem saída pelo programa.
    let mut wal_bruto = None;
    let mut copia_bruta = false;
    if let Err(e) = conn.execute("VACUUM INTO ?1", [foto.display().to_string()]) {
        match &defeito_na_origem {
            Some(d) if antes => {
                crate::registro::anotar(&format!(
                    "a cópia lógica do banco com defeito ({d}) não saiu ({e}); a cópia de antes de restaurar leva os \
                     arquivos do banco como estão"
                ));
                // 010 (T024a, ponto h): a cópia vai para a pasta temporária deste computador (não para a do backup).
                std::fs::copy(caminho_db, &foto).map_err(|e| erro_de_disco(Onde::Computador, e))?;
                copia_bruta = true;
                let mut wal = caminho_db.as_os_str().to_owned();
                wal.push("-wal");
                let wal = PathBuf::from(wal);
                if wal.exists() {
                    let destino_wal = tmp.0.join("rustinho.db-wal");
                    std::fs::copy(&wal, &destino_wal).map_err(|e| erro_de_disco(Onde::Computador, e))?;
                    wal_bruto = Some(destino_wal);
                }
            }
            Some(d) => {
                // 010 (T024b, V11): o defeito e o erro do banco vão ao registro; a tela recebe a frase sem eles.
                crate::registro::anotar(&format!(
                    "backup de um banco com defeito de integridade ({d}) não saiu ({e}); os backups antigos ficaram"
                ));
                return Err(Erro::validacao(
                    "O banco deste caixa tem um defeito de integridade e não deu para fazer o backup dele. Os backups \
                     antigos foram mantidos. Chame o suporte antes de restaurar.",
                ));
            }
            // 010 (T024a, ponto j): o disco cheio vira a frase de disco deste computador.
            None => return Err(erro_do_vacuum(e)),
        }
    }
    // No fechamento, a foto já deve retratar uma saída normal. O banco em uso
    // só é encerrado quando a cópia estiver pronta e a pessoa não puder mais desistir.
    if let Some(pessoa) = encerrando.filter(|_| !copia_bruta && defeito_na_origem.is_none()) {
        let mut copia = Connection::open_with_flags(&foto, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let tx = copia.transaction()?;
        let dispositivo = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
        crate::recuperacao::lembranca::esquecer_buscas(&tx, &dispositivo, pessoa)?;
        crate::recuperacao::encerrar_sessao(&tx, &dispositivo)?;
        tx.commit()?;
    }
    // M1 da R1 da 008: o que a cópia TEM deste computador é o `MAX(seq)` lido NA FOTO (e não a hora do nome, gravado
    // depois do zip: o que entrasse no meio contaria como coberto sem estar na cópia).
    // A cópia de um banco com defeito é só para o suporte: nunca conta como proteção, e nada é gravado nele (A3).
    // B1 da R2: também o banco marcado com defeito por outra conferência (o modo seguro), mesmo com o `quick_check` bom.
    let seq_da_foto: Option<i64> =
        if copia_bruta || defeito_na_origem.is_some() || estrutura::defeito(caminho_db).is_some() {
            None
        } else {
            Connection::open_with_flags(&foto, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok().and_then(|f| {
                f.query_row(
                    "SELECT COALESCE(MAX(seq), 0) FROM alteracao WHERE dispositivo = ?1",
                    [config::ler(conn, "dispositivo_id").ok().flatten().unwrap_or_default()],
                    |l| l.get(0),
                )
                .ok()
            })
        };
    let estrutura: i64 = conn.query_row("PRAGMA user_version", [], |l| l.get(0))?;
    let info = Info {
        versao: crate::VERSAO.into(),
        estrutura,
        loja: config::nome_loja(conn)?,
        caixa: config::nome_caixa(conn)?,
        dispositivo: config::ler(conn, "dispositivo_id")?.unwrap_or_default(),
        quando: tempo::agora(),
        so_para_suporte: defeito_na_origem.is_some(),
        aviso_loja: None,
    };

    // 2. Zip (num arquivo, não na memória).
    let caminho_zip = tmp.0.join("backup.zip");
    // 010 (T024a, pontos h e i): o zip fica na pasta temporária deste computador; antes, o erro dele culpava a pasta
    // do backup por engano.
    let no_computador = |e: std::io::Error| erro_de_disco(Onde::Computador, e);
    let arquivo_zip = std::fs::File::create(&caminho_zip).map_err(no_computador)?;
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(arquivo_zip));
    let opcoes =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    zip.start_file("info.json", opcoes).map_err(erro_do_zip)?;
    zip.write_all(serde_json::to_string_pretty(&info)?.as_bytes()).map_err(no_computador)?;
    zip.start_file("rustinho.db", opcoes).map_err(erro_do_zip)?;
    let mut f = std::fs::File::open(&foto).map_err(no_computador)?;
    std::io::copy(&mut f, &mut zip).map_err(no_computador)?;
    drop(f);
    if let Some(w) = &wal_bruto {
        zip.start_file("rustinho.db-wal", opcoes).map_err(erro_do_zip)?;
        let mut f = std::fs::File::open(w).map_err(no_computador)?;
        std::io::copy(&mut f, &mut zip).map_err(no_computador)?;
        drop(f);
        let _ = std::fs::remove_file(w);
    }
    let mut fim = zip.finish().map_err(erro_do_zip)?;
    fim.flush().map_err(no_computador)?;
    drop(fim);
    let _ = std::fs::remove_file(&foto);
    // Só nos testes (F01): o Rustinho cai aqui, com o zip SEM tranca gravado
    // na pasta temporária, sem arrumar nada (como numa falta de luz).
    #[cfg(test)]
    if queda_de_teste::agora("backup_depois_do_zip") {
        std::mem::forget(tmp);
        return Err(queda_de_teste::erro());
    }

    // 3. Criptografia e gravação (primeiro com outro nome, para não deixar meio arquivo).
    let acessos = acessos_da_loja(conn)?;
    let nome = montar_nome(conn, antes, defeito_na_origem.is_some())?;
    let parcial = a.pasta.join(format!(".{nome}.{}.parcial", tempo::novo_id()));
    // Parecer 114, M-2 (T023): o ".parcial" sai em qualquer erro daqui até o nome final (antes, o `?` saía e o deixava
    // na pasta; com o disco quase cheio, cada tentativa deixava mais um).
    let guarda;
    let chave_do_arquivo;
    {
        let saida = std::fs::File::create_new(&parcial).map_err(|e| erro_pasta(&a.pasta, e))?;
        guarda = Parcial(Some(parcial.clone()));
        crate::arquivos::so_do_usuario(&parcial, "backup");
        let mut escrita = std::io::BufWriter::new(saida);
        chave_do_arquivo = embrulhar(&caminho_zip, &mut escrita, a.publica.as_ref(), &acessos, cabecalho.as_ref())?;
        let saida = escrita.into_inner().map_err(|e| erro_pasta(&a.pasta, e.into_error()))?;
        saida.sync_all().map_err(|e| erro_pasta(&a.pasta, e))?;
        // Só nos testes (parecer 114, M-2): um erro de gravação depois de o ".parcial" existir.
        #[cfg(test)]
        if queda_de_teste::agora("backup_na_gravacao") {
            return Err(queda_de_teste::erro());
        }
    }
    // 4. Reler enquanto a cópia ainda está fora da lista e da cobertura.
    let como = match chave_do_arquivo {
        Some(k) => Como::Chave(k),
        None => Como::Senha { senha: "", acessos: &[], contas: &[] },
    };
    // A cópia dos arquivos de um banco com defeito (T072) não passa na conferência do banco, por definição:
    // ela fica para o suporte, como está.
    if !copia_bruta {
        if let Err(e) = conferir_com(&parcial, &como, &privada) {
            // 010 (T024a, ponto l): o detalhe vai ao registro; os antigos só sairiam no passo 5, mais abaixo.
            // Parecer 101 (AJ-1): uma linha enquanto a mesma falha se repete; a chave é a do banco deste computador.
            crate::registro::anotar_limitado(
                &format!("backup:conferencia:{}", caminho_db.display()),
                &format!("backup: a cópia gravada não passou na conferência e foi apagada: {e}"),
            );
            return Err(Erro::validacao(format!("{TEXTO_COPIA_NAO_CONFERIU} {}", e.para_a_tela())));
        }
    }

    // Só depois da leitura a cópia recebe o nome final e a sequência protegida.
    let id_local = cabecalho.as_ref().and_then(|_| id_copia_local(&parcial));
    let preparada = preparar()?;
    let (nome, destino) = concluir_copia(&parcial, &a.pasta, &nome, antes).map_err(|e| erro_pasta(&a.pasta, e))?;
    guarda.desarmar();
    drop(uso_da_pasta);
    sincronizar_pasta(&a.pasta);
    if let Some(sq) = seq_da_foto {
        cofre::anotar_seq_da_copia(conn, &nome, sq)?;
    }
    let tamanho = std::fs::metadata(&destino).map(|m| m.len() as i64).unwrap_or(0);

    if let Some(d) = &defeito_na_origem {
        // 010 (T024b, V11): o defeito e o caminho da cópia vão ao registro; a tela diz só o nome da pasta.
        crate::registro::anotar(&format!(
            "backup de um banco com defeito de integridade: {d}; a cópia para o suporte ficou em {}",
            destino.display()
        ));
        // A cópia de antes de restaurar continua: restaurar é justamente o
        // que se faz com um banco estragado (nada apagado, a cópia fica).
        if antes {
            return Ok((Feito { arquivo: destino.display().to_string(), tamanho }, preparada));
        }
        let onde = match destino.parent().and_then(nome_da_pasta) {
            Some(nome) => format!("na pasta “{nome}”"),
            None => "na pasta escolhida".to_string(),
        };
        return Err(Erro::validacao(format!(
            "O banco deste caixa tem um defeito de integridade. Foi feita só uma cópia para o suporte, {onde} \
             (pode estar incompleta: não é um backup confiável e não aparece para restaurar). Os backups antigos \
             foram mantidos. Restaure um backup bom ou chame o suporte."
        )));
    }

    // 5. A retenção só cuida das cópias tipo 4 que este computador fez e conferiu.
    if let (Some(id), Some(cab)) = (id_local, cabecalho.as_ref()) {
        if seq_da_foto.is_some() && !info.dispositivo.is_empty() {
            registrar_local(conn, &a, &cab.raiz.loja_id, &info.dispositivo, id, antes)?;
        }
    }

    Ok((Feito { arquivo: destino.display().to_string(), tamanho }, preparada))
}

// A verificação e a troca do nome precisam ser uma só operação, inclusive
// quando o outro gravador não é o Rustinho e desconhece o arquivo de reserva.
#[cfg(target_os = "linux")]
fn mover_sem_substituir(de: &Path, para: &Path) -> std::io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let (c_de, c_para) = (CString::new(de.as_os_str().as_bytes())?, CString::new(para.as_os_str().as_bytes())?);
    // Ambas as cadeias permanecem válidas até o retorno da chamada.
    let rc = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            c_de.as_ptr(),
            libc::AT_FDCWD,
            c_para.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if rc == 0 {
        return Ok(());
    }
    let erro = std::io::Error::last_os_error();
    // O kernel ou o disco (NTFS pelo ntfs-3g, NFS, sshfs) não oferece esta forma de mudar o nome.
    if matches!(erro.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS | libc::EOPNOTSUPP)) {
        return mover_por_ligacao(de, para);
    }
    Err(erro)
}

/// O mesmo com uma segunda ligação para o arquivo, que também falha se o nome já existe. Sem ligações no disco, confere e
/// muda o nome: quem chama já reservou esse nome.
#[cfg(target_os = "linux")]
fn mover_por_ligacao(de: &Path, para: &Path) -> std::io::Result<()> {
    match std::fs::hard_link(de, para) {
        Ok(()) => std::fs::remove_file(de),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(e),
        Err(_) if para.symlink_metadata().is_ok() => Err(std::io::ErrorKind::AlreadyExists.into()),
        Err(_) => std::fs::rename(de, para),
    }
}

#[cfg(windows)]
fn mover_sem_substituir(de: &Path, para: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(de: *const u16, para: *const u16, opcoes: u32) -> i32;
    }
    let caminho = |p: &Path| -> std::io::Result<Vec<u16>> {
        let mut texto: Vec<_> = p.as_os_str().encode_wide().collect();
        if texto.contains(&0) {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        texto.push(0);
        Ok(texto)
    };
    let (de, para) = (caminho(de)?, caminho(para)?);
    // Nomes terminados em zero. MOVEFILE_WRITE_THROUGH, sem REPLACE_EXISTING.
    if unsafe { MoveFileExW(de.as_ptr(), para.as_ptr(), 8) } != 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

// O relógio de outro computador pode estar atrasado. Só examinar sobras
// quando nenhum caixa estiver escrevendo, relendo ou reservando um nome.
// O arquivo da trava fica na pasta para todos usarem a mesma referência.
fn proteger_parciais(pasta: &Path) -> Resultado<std::fs::File> {
    let uso = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(pasta.join(".rustinho-parciais.lock"))
        .map_err(|e| erro_pasta(pasta, e))?;
    if uso.try_lock().is_ok() {
        if let Ok(lista) = std::fs::read_dir(pasta) {
            for e in lista.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if !n.starts_with(".rustinho-") || !(n.ends_with(".parcial") || n.starts_with(".rustinho-tmp-")) {
                    continue;
                }
                let idade = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
                if idade.is_none_or(|d| d < idade_das_sobras()) {
                    continue;
                }
                if n.starts_with(".rustinho-tmp-") {
                    let _ = std::fs::remove_dir_all(e.path());
                } else {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        uso.unlock().map_err(|e| erro_pasta(pasta, e))?;
    }
    // Vários caixas podem gravar em paralelo. Só a limpeza é exclusiva.
    uso.lock_shared().map_err(|e| erro_pasta(pasta, e))?;
    Ok(uso)
}

/// Em uma pasta compartilhada dois caixas podem ter o mesmo nome e a mesma
/// hora. A reserva exclusiva entre caixas precede a verificação do destino.
/// Só a cópia já conferida aparece na lista, mesmo em volumes sem vínculos.
fn concluir_copia(parcial: &Path, pasta: &Path, nome: &str, antes: bool) -> std::io::Result<(String, PathBuf)> {
    use std::io::ErrorKind;
    let final_nome = format!("{}.{EXTENSAO}", if antes { "-antes" } else { "" });
    let inicio = nome.strip_suffix(&final_nome).ok_or(ErrorKind::InvalidInput)?;
    for n in 1..=u32::MAX {
        let novo = if n == 1 { nome.to_string() } else { format!("{inicio}~{n}{final_nome}") };
        let destino = pasta.join(&novo);
        let reserva = pasta.join(format!(".{novo}.reserva.parcial"));
        match std::fs::File::create_new(&reserva) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
        let _reserva = Parcial(Some(reserva));
        match destino.symlink_metadata() {
            Ok(_) => continue,
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        #[cfg(test)]
        if let Some(troca) = queda_de_teste::NA_CONCLUSAO.take() {
            troca(&destino);
        }
        #[cfg(any(target_os = "linux", windows))]
        match mover_sem_substituir(parcial, &destino) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
        #[cfg(not(any(target_os = "linux", windows)))]
        std::fs::rename(parcial, &destino)?;
        return Ok((novo, destino));
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// DAD-01. O nome do caixa pode se repetir. No tipo 4, cada arquivo já tem uma
/// pública efêmera aleatória, logo depois do cabeçalho. Não é preciso abrir o banco.
fn id_copia_local(arquivo: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    if !arquivo.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut f = std::fs::File::open(arquivo).ok()?;
    let mut inicio = [0u8; 9];
    f.read_exact(&mut inicio).ok()?;
    if &inicio[..8] != MAGICA || inicio[8] != 4 {
        return None;
    }
    let (_, cab) = tipo4::ler(&mut f).ok()?;
    let mut efemera = [0u8; 32];
    f.read_exact(&mut efemera).ok()?;
    let mut resumo = Sha256::new();
    resumo.update(cab);
    resumo.update(efemera);
    resumo.update(f.metadata().ok()?.len().to_be_bytes());
    Some(resumo.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

// Retirar o candidato do nome compartilhado antes da conferência definitiva.
// O nome reservado continua aparecendo na restauração se faltar energia ou
// se uma terceira cópia ocupar o endereço original durante a conferência.
#[cfg(any(target_os = "linux", windows))]
fn reter_copia(arquivo: &Path, esperada: &str) -> bool {
    let Some(n) = arquivo.file_name().and_then(|f| f.to_str()).and_then(ler_nome) else { return false };
    let sequencia = (uuid::Uuid::now_v7().as_u128() as u32).max(2);
    let sufixo = if n.antes { "-antes" } else { "" };
    let separado =
        arquivo.with_file_name(format!("rustinho-{}-{}-{}~{sequencia}{sufixo}.{EXTENSAO}", n.dia, n.hora, n.caixa));
    if separado == arquivo || mover_sem_substituir(arquivo, &separado).is_err() {
        return false;
    }
    if id_copia_local(&separado).as_deref() == Some(esperada) && std::fs::remove_file(&separado).is_ok() {
        return true;
    }
    let _ = mover_sem_substituir(&separado, arquivo);
    false
}

fn chave_das_copias_locais(a: &Ajustes, loja: &str, dispositivo: &str) -> String {
    // Configuração local, separada inclusive quando se alternam o disco e o pen drive.
    let escopo = format!("{loja}\n{dispositivo}\n{}", a.pasta.display());
    format!("backup_locais_{}", crate::recuperacao::sha256_hex(&escopo))
}

const PAUSA_LIMPEZA: &str = "backup_limpeza_pausa";
const FUTURA_CONFERIDA: &str = "backup_limpeza_futura_conferida";

pub(crate) fn pausa_da_limpeza(conn: &Connection) -> Resultado<Option<String>> {
    Ok(config::ler(conn, PAUSA_LIMPEZA)?.filter(|p| !p.is_empty()))
}

fn limpeza_suspensa(conn: &Connection) -> Resultado<bool> {
    Ok(pausa_da_limpeza(conn)?.is_some())
}

pub(crate) fn retomar_limpeza(conn: &Connection, pausa: &str) -> Resultado<()> {
    if pausa.is_empty() || config::ler(conn, PAUSA_LIMPEZA)?.as_deref() != Some(pausa) {
        return Err(Erro::validacao("A situação das cópias mudou. Confira a data e a hora de novo."));
    }
    let futura = config::ler(conn, "backup_limpeza_futura")?.unwrap_or_default();
    config::gravar(conn, FUTURA_CONFERIDA, &futura)?;
    config::gravar(conn, PAUSA_LIMPEZA, "")
}

fn conferir_datas_da_limpeza(conn: &Connection, nomes: &[String], hoje: &str, chave: &str) -> Resultado<bool> {
    let ultima: Option<String> = conn
        .query_row("SELECT strftime('%Y%m%d', valor, 'localtime') FROM config WHERE chave = 'backup_ultimo'", [], |l| {
            l.get(0)
        })
        .optional()?
        .flatten();
    let intervalo = ultima.is_some_and(|d| d < dia_menos(hoje, 7) || d.as_str() > hoje);
    // A confirmação vale só para aquelas cópias naquela pasta. Conferir
    // a pasta local não desfaz a conferência da remota, nem o inverso.
    use std::collections::BTreeSet;
    let carregar = |k: &str| -> Resultado<BTreeSet<String>> {
        Ok(config::ler(conn, k)?.unwrap_or_default().lines().map(String::from).collect())
    };
    let gravar = |k: &str, s: &BTreeSet<String>| {
        config::gravar(conn, k, &s.iter().map(String::as_str).collect::<Vec<_>>().join("\n"))
    };
    let escopo = format!("{}:", crate::recuperacao::sha256_hex(chave));
    let anteriores = carregar("backup_limpeza_futura")?;
    let mut atuais = anteriores.clone();
    atuais.retain(|s| !s.starts_with(&escopo));
    for nome in nomes {
        if ler_nome(nome).is_some_and(|n| n.dia.as_str() > hoje) {
            atuais.insert(format!("{escopo}{}", crate::recuperacao::sha256_hex(nome)));
        }
    }
    let mut conferidas = carregar(FUTURA_CONFERIDA)?;
    let pausa = limpeza_suspensa(conn)?;
    let mudou = anteriores != atuais;
    let suspender = pausa || intervalo || !atuais.is_subset(&conferidas);
    if suspender && (!pausa || mudou) {
        config::gravar(conn, PAUSA_LIMPEZA, &tempo::novo_id())?;
    }
    if mudou {
        gravar("backup_limpeza_futura", &atuais)?;
    }
    if !conferidas.is_subset(&atuais) {
        conferidas.retain(|n| atuais.contains(n));
        gravar(FUTURA_CONFERIDA, &conferidas)?;
    }
    Ok(!suspender)
}

fn registrar_local(
    conn: &Connection,
    a: &Ajustes,
    loja: &str,
    dispositivo: &str,
    id: String,
    antes: bool,
) -> Resultado<()> {
    use std::collections::{BTreeMap, BTreeSet};
    let chave = chave_das_copias_locais(a, loja, dispositivo);
    let registro = config::ler(conn, &chave)?.unwrap_or_default();
    let mut minhas: BTreeSet<&str> = registro.lines().collect();
    minhas.insert(&id);
    let mut aqui = BTreeMap::new();
    for nome in nomes_na_pasta(&a.pasta) {
        if let Some(marca) = id_copia_local(&a.pasta.join(&nome)) {
            if minhas.contains(marca.as_str()) {
                aqui.insert(nome, marca);
            }
        }
    }
    // Sem reencontrar a cópia recém-conferida na pasta, não fazer a limpeza.
    if !aqui.values().any(|m| m == &id) {
        return Ok(());
    }
    let hoje: String = conn.query_row("SELECT strftime('%Y%m%d', 'now', 'localtime')", [], |l| l.get(0))?;
    let nomes: Vec<_> = aqui.keys().cloned().collect();
    // Outro pen drive pode voltar ao mesmo caminho. Limitar só as marcas ausentes,
    // na ordem da última vez em que apareceram, sem perder nenhuma da pasta atual.
    let presentes: BTreeSet<_> = aqui.values().map(String::as_str).collect();
    let mut ausentes: Vec<_> = registro.lines().rev().filter(|m| !presentes.contains(m)).take(1024).collect();
    ausentes.reverse();
    let gravar = |aqui: &BTreeMap<String, String>| {
        let marcas: BTreeSet<_> = aqui.values().map(String::as_str).collect();
        let todas = ausentes.iter().copied().chain(marcas).collect::<Vec<_>>();
        config::gravar(conn, &chave, &todas.join("\n"))
    };
    gravar(&aqui)?;
    // Registrar a origem para a próxima diária, preservando até a cópia escolhida para restaurar.
    if antes {
        return Ok(());
    }
    if !conferir_datas_da_limpeza(conn, &nomes, &hoje, &chave)? {
        return Ok(());
    }
    let nomes: Vec<_> = nomes.into_iter().filter(|n| ler_nome(n).is_some_and(|b| b.dia <= hoje)).collect();
    let antes_da_limpeza = aqui.len();
    for nome in para_apagar(&nomes, &hoje, a.dias) {
        let arquivo = a.pasta.join(&nome);
        // A pasta pode ter mudado enquanto a retenção era calculada.
        if id_copia_local(&arquivo).is_some_and(|id| aqui.get(&nome) == Some(&id)) {
            #[cfg(test)]
            if let Some(troca) = queda_de_teste::NA_RETENCAO.take() {
                troca(&arquivo);
            }
            #[cfg(any(target_os = "linux", windows))]
            let apagada = reter_copia(&arquivo, &aqui[&nome]);
            #[cfg(not(any(target_os = "linux", windows)))]
            let apagada = std::fs::remove_file(arquivo).is_ok();
            if apagada {
                aqui.remove(&nome);
            }
        }
    }
    if aqui.len() < antes_da_limpeza {
        gravar(&aqui)?;
    }
    Ok(())
}

fn nomes_na_pasta(pasta: &Path) -> Vec<String> {
    std::fs::read_dir(pasta)
        .map(|l| {
            l.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| ler_nome(n).is_some())
                .collect()
        })
        .unwrap_or_default()
}

/// 010 (T024b, B-4 a): descomprime o banco do backup. Ler (descomprimir) que falha é o backup estragado; gravar que
/// falha (o disco cheio, sem permissão) é o disco deste computador, com a frase de disco (antes, tudo virava
/// "estragado", e a pessoa desistia de um backup bom).
fn copiar_do_zip(leitor: &mut impl Read, escritor: &mut impl Write) -> Resultado<u64> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = match leitor.read(&mut buf) {
            Ok(0) => return Ok(total),
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(Erro::validacao("O backup está estragado (falha ao descomprimir).")),
        };
        escritor.write_all(&buf[..n]).map_err(|e| erro_de_disco(Onde::Computador, e))?;
        total += n as u64;
    }
}

/// Abre o backup numa pasta temporária e confere. Devolve o caminho do
/// banco tirado de dentro (vale enquanto `tmp` existir) e as informações.
fn abrir(arquivo: &Path, como: &Como, tmp: &Temporaria) -> Resultado<(PathBuf, Info)> {
    let caminho_zip = tmp.0.join("aberto.zip");
    // 010 (T024a, ponto m): o zip e o banco abertos ficam na pasta temporária deste computador.
    let no_computador = |e: std::io::Error| erro_de_disco(Onde::Computador, e);
    {
        let saida = std::fs::File::create(&caminho_zip).map_err(no_computador)?;
        let mut escrita = std::io::BufWriter::new(saida);
        desembrulhar(arquivo, &mut escrita, como)?;
        escrita.flush().map_err(no_computador)?;
    }
    let arquivo_zip = std::fs::File::open(&caminho_zip).map_err(no_computador)?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(arquivo_zip))
        .map_err(|_| Erro::validacao("O backup está estragado (o zip não abre)."))?;
    let mut info = Info::default();
    if let Ok(mut f) = zip.by_name("info.json") {
        let mut t = String::new();
        f.read_to_string(&mut t).map_err(|_| Erro::validacao("O backup está estragado."))?;
        info = serde_json::from_str(&t).unwrap_or_default();
    }
    let db = tmp.0.join("restaurar.db");
    {
        let f = zip.by_name("rustinho.db").map_err(|_| Erro::validacao("O backup não tem o banco de dados."))?;
        // O tamanho escrito no zip pode mentir: o limite vale também ao descomprimir.
        let limite = limite_do_banco();
        if f.size() > limite {
            return Err(Erro::validacao("O banco dentro do backup é grande demais para abrir neste aparelho."));
        }
        let mut saida = std::fs::File::create(&db).map_err(no_computador)?;
        let copiado = copiar_do_zip(&mut f.take(limite + 1), &mut saida)?;
        if copiado > limite {
            return Err(Erro::validacao("O banco dentro do backup é grande demais para abrir neste aparelho."));
        }
    }
    let c = Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    estrutura::conferir_integridade(&c).map_err(|_| Erro::validacao("O banco dentro do backup está estragado."))?;
    let estrutura: i64 = c.query_row("PRAGMA user_version", [], |l| l.get(0))?;
    let tem_config: Option<i64> = c
        .query_row("SELECT COUNT(*) FROM config", [], |l| l.get(0))
        .optional()
        .map_err(|_| Erro::validacao("O arquivo não tem os dados do Rustinho."))?;
    if estrutura < 1 || tem_config.is_none() {
        return Err(Erro::validacao("O arquivo não tem os dados do Rustinho."));
    }
    drop(c);
    // T071 (AUD-A-1): a mesma conferência da abertura (N01), pelo conteúdo, antes de qualquer troca. Um backup
    // de outra linha de versões (como a 0.9.18-dev.3) passava, trocava o banco e na abertura seguinte o Rustinho
    // não abria mais. O de uma versão mais nova continua com a recusa própria, em quem restaura.
    if usize::try_from(estrutura).is_ok_and(|v| v <= estrutura::versao_da_estrutura()) {
        match estrutura::conferir_linhagem(&db) {
            Ok(()) => {}
            // 010 (T002, D8): uma cópia de antes da Beta (com dados) tem o texto próprio, e não o de "outra linha".
            Err(Erro::Validacao { campo: Some(c), .. }) if c == estrutura::CAMPO_ANTES_DA_BETA => {
                crate::registro::anotar(&format!(
                    "backup recusado, sem nada mudado: a estrutura {estrutura} é de antes da Beta"
                ));
                return Err(Erro::campo(estrutura::CAMPO_ANTES_DA_BETA, TEXTO_COPIA_ANTES_DA_BETA));
            }
            Err(_) => {
                crate::registro::anotar(&format!(
                    "backup recusado, sem nada mudado: a estrutura {estrutura} é de outra linha"
                ));
                return Err(Erro::validacao(
                    "Esse backup é de outra linha de versões do Rustinho (como a 0.9.18-dev.3) e este programa não \
                     consegue usá-lo. Nada foi mudado. Use o Rustinho que fez o backup, ou chame o suporte.",
                ));
            }
        }
    }
    info.estrutura = estrutura;
    Ok((db, info))
}

/// 010 (T002): o que a tela mostra quando a cópia é de uma loja de antes da Beta.
pub const TEXTO_COPIA_ANTES_DA_BETA: &str = "Esta cópia é de uma versão anterior do Rustinho. A Beta é só para lojas \
     novas e não usa cópias antigas: nada foi mudado. Use a versão em que esta loja foi criada.";

/// Maior banco dentro de um backup.
#[cfg(target_os = "android")]
const TAMANHO_BANCO: u64 = 1024 * 1024 * 1024;
#[cfg(not(target_os = "android"))]
const TAMANHO_BANCO: u64 = 16 * 1024 * 1024 * 1024;

/// Verifica a loja antes de pedir a senha e o conteúdo antes de considerar a cópia válida.
/// A conferência termina aqui. Só a restauração pode pausar a troca e substituir o banco.
fn abrir_copia_da_loja(
    conn: &Connection,
    local: &Path,
    senha: &str,
    tmp: &Temporaria,
    cabecalho: Option<&tipo4::Cabecalho>,
    raiz_daqui: Option<&crate::troca::protocolo4::loja::LinhaRaiz>,
    raiz_ilegivel: bool,
) -> Resultado<(PathBuf, Info)> {
    let beta_ou_vazio = raiz_ilegivel || raiz_daqui.is_some() || crate::usuarios::quantidade(conn)? == 0;
    match (cabecalho, raiz_daqui) {
        (None, _)
            if beta_ou_vazio
                && tipo_do_arquivo(local).is_some_and(|t| t < 4)
                && !estrutura::estruturas_antigas_no_teste() =>
        {
            return Err(Erro::campo(estrutura::CAMPO_ANTES_DA_BETA, TEXTO_COPIA_ANTES_DA_BETA));
        }
        (Some(c), Some(r)) if c.raiz.chave_loja != r.chave_loja => {
            return Err(Erro::validacao(TEXTO_COPIA_DE_OUTRA_LOJA));
        }
        // B8 da revisão intermediária: um computador com loja, mas sem a linha-raiz (uma loja pelo caminho de antes),
        // não recebe a cópia de uma loja da Beta sem comparar a loja.
        (Some(_), None) if !raiz_ilegivel && crate::usuarios::quantidade(conn)? > 0 => {
            return Err(Erro::validacao(TEXTO_COPIA_DE_OUTRA_LOJA));
        }
        _ => {}
    }
    let acessos = acessos_da_loja(conn)?;
    let contas = match cabecalho.filter(|_| raiz_ilegivel) {
        Some(c) => tipo4::contas_dos_gerentes(conn, &c.raiz)?,
        None => contas_daqui(conn)?,
    };
    let (db, info) = abrir(local, &Como::Senha { senha, acessos: &acessos, contas: &contas }, tmp)?;
    info.exigir_restauravel()?;
    // F4: o banco de dentro tem de ser da loja do cabeçalho (a mesma linha-raiz), antes do `restore`.
    if let Some(c) = cabecalho {
        let dentro = Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let raiz_de_dentro = crate::troca::protocolo4::guardado::raiz(&dentro);
        drop(dentro);
        match raiz_de_dentro {
            // 010 (T009, P4; B-2 da revisão 16): a linha-raiz de dentro não se lê (a cópia foi feita com o registro da
            // loja já com defeito): o texto diz isso, em vez de "estragada".
            // Revisão 31, B-21: só o erro da linha-raiz que não confere; outro erro (do banco) segue como é.
            Err(e) if crate::troca::protocolo4::guardado::e_registro_ilegivel(&e) => {
                return Err(Erro::validacao(TEXTO_COPIA_COM_O_REGISTRO_ILEGIVEL))
            }
            Err(e) => return Err(e),
            Ok(r) if r.as_ref() != Some(&c.raiz) => return Err(Erro::validacao(TEXTO_COPIA_ESTRAGADA)),
            Ok(_) => {}
        }
        // B4 da revisão intermediária (G5 na leitura): cada conta do cabeçalho é uma conta do banco de dentro, com a
        // mesma chave própria.
        let dentro = Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        estrutura::registrar_funcoes(&dentro)?;
        let contas_de_dentro = crate::troca::protocolo4::guardado::contas(&dentro, &c.raiz)?;
        drop(dentro);
        let bate =
            c.contas.iter().all(|k| contas_de_dentro.conta(&k.id).is_some_and(|conta| conta.chave == k.chave_nova));
        if !bate {
            return Err(Erro::validacao(TEXTO_COPIA_ESTRAGADA));
        }
    }
    if info.estrutura as usize > estrutura::versao_da_estrutura() {
        return Err(Erro::validacao("Esse backup é de uma versão mais nova do Rustinho. Atualize o Rustinho antes."));
    }
    Ok((db, info))
}

/// Confere a cópia sem substituir o banco.
pub fn conferir(conn: &Connection, arquivo: &Path, senha: &str) -> Resultado<Info> {
    let privada = pasta_privada(conn.path().filter(|p| !p.is_empty()).map(Path::new));
    let tmp = Temporaria::nova(&privada)?;
    let cabecalho = tipo4::do_arquivo(arquivo);
    // O registro danificado é justamente o caso em que a loja precisa conferir
    // uma cópia antes de restaurar. A senha e o banco da cópia continuam obrigatórios.
    let (raiz, ilegivel) = match crate::troca::protocolo4::guardado::raiz(conn) {
        Ok(raiz) => (raiz, false),
        Err(e) if crate::troca::protocolo4::guardado::e_registro_ilegivel(&e) => {
            crate::registro::anotar("conferência de cópia com o registro local ilegível, sem comparar a loja local");
            (None, true)
        }
        Err(e) => return Err(e),
    };
    let (_, mut info) = abrir_copia_da_loja(conn, arquivo, senha, &tmp, cabecalho.as_ref(), raiz.as_ref(), ilegivel)?;
    if ilegivel {
        info.aviso_loja = Some(
            "A cópia abriu, mas não foi possível confirmar se é desta loja. O registro deste computador está ilegível."
                .into(),
        );
    }
    Ok(info)
}

fn conferir_com(arquivo: &Path, como: &Como, privada: &Path) -> Resultado<Info> {
    #[cfg(test)]
    if queda_de_teste::agora("backup_na_conferencia") {
        queda_de_teste::PARCIAL_NA_CONFERENCIA.with(|p| {
            p.set(Some(arquivo.extension().is_some_and(|ext| ext == "parcial")));
        });
        return Err(queda_de_teste::erro());
    }
    let tmp = Temporaria::nova(privada)?;
    abrir(arquivo, como, &tmp).map(|(_, i)| i)
}

/// Cópias que estão na pasta, mais novas primeiro.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Copia {
    pub nome: String,
    pub caminho: String,
    /// "15/10/2026 18:30"
    pub quando: String,
    pub caixa: String,
    pub tamanho: i64,
    pub tem_senha: bool,
    pub antes: bool,
    /// Está no Google Drive (e não neste computador).
    pub nuvem: bool,
}

fn quando_de(b: &NomeBackup) -> String {
    format!("{}/{}/{} {}:{}", &b.dia[6..8], &b.dia[4..6], &b.dia[..4], &b.hora[..2], &b.hora[2..4])
}

pub fn listar(pasta: &Path) -> Vec<Copia> {
    let mut lista: Vec<(NomeBackup, Copia)> = nomes_na_pasta(pasta)
        .into_iter()
        .filter_map(|n| {
            let b = ler_nome(&n)?;
            let caminho = pasta.join(&n);
            let tamanho = std::fs::metadata(&caminho).ok()?.len() as i64;
            let mut cabeca = [0u8; 9];
            let senha = std::fs::File::open(&caminho)
                .ok()
                .and_then(|mut f| f.read_exact(&mut cabeca).ok())
                .and_then(|_| tem_senha(&cabeca))?;
            let c = Copia {
                nome: n,
                caminho: caminho.display().to_string(),
                quando: quando_de(&b),
                caixa: b.caixa.clone(),
                tamanho,
                tem_senha: senha,
                antes: b.antes,
                nuvem: false,
            };
            Some((b, c))
        })
        .collect();
    lista.sort_by(|a, b| b.0.ordem().cmp(&a.0.ordem()));
    lista.into_iter().map(|x| x.1).collect()
}

// ---------------------------------------------------------------------------
// Automático.
// ---------------------------------------------------------------------------

/// Está na hora do backup do dia? (Ainda não teve hoje e já passou do
/// horário, ou ficou um dia inteiro sem.)
pub fn esta_na_hora(conn: &Connection, caminho_db: Option<&Path>) -> Resultado<bool> {
    let a = ajustes(conn, caminho_db)?;
    let s = situacao(conn)?;
    if s.ultimo.is_empty() {
        return Ok(true);
    }
    let (hoje_teve, ontem_ou_hoje, passou): (bool, bool, bool) = conn.query_row(
        "SELECT date(?1, 'localtime') = date('now', 'localtime'),
                date(?1, 'localtime') >= date('now', 'localtime', '-1 day'),
                strftime('%H:%M', 'now', 'localtime') >= ?2",
        params![s.ultimo, a.hora],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
    )?;
    Ok(!hoje_teve && (passou || !ontem_ou_hoje))
}

/// Faz o que estiver pendente: o backup do dia e o envio para o Google
/// Drive. Roda em segundo plano (a tela chama de tempos em tempos).
pub fn automatico(caminho_db: PathBuf) {
    // A3: banco com defeito (modo seguro): nada automático. Nem com o banco
    // trocado por uma restauração que não terminou (0.9.18).
    if estrutura::defeito(&caminho_db).is_some() || estrutura::restauracao_pela_metade(&caminho_db) {
        return;
    }
    std::thread::spawn(move || {
        let Some(_vez) = Vez::pegar("Fazendo o backup…") else { return };
        let Ok(conn) = abrir_conexao(&caminho_db) else { return };
        if config::ler(&conn, "backup_desde").ok().flatten().is_none() {
            let _ = config::gravar(&conn, "backup_desde", &tempo::agora());
        }
        if esta_na_hora(&conn, Some(&caminho_db)).unwrap_or(false) {
            let r = fazer_com(&conn, &caminho_db, false);
            let _ = anotar(&conn, &r);
        }
        let _ = enviar_pendentes(&conn, &caminho_db);
    });
}

/// E7-2 (A4 e M5 da R1 da 008): o cofre contínuo, no temporizador próprio da tela (a cada minuto) e na vez própria
/// dele: o backup do dia (a cópia e o envio dela) não o segura. Depois de uma falha, espera mais a cada vez (até 15
/// min). O erro fica anotado no cofre.
pub fn cofre_automatico(caminho_db: PathBuf) {
    if estrutura::defeito(&caminho_db).is_some() || estrutura::restauracao_pela_metade(&caminho_db) {
        return;
    }
    std::thread::spawn(move || {
        let Some(_vez) = VezDoCofre::pegar() else { return };
        if estrutura::restauracao_pela_metade(&caminho_db) {
            return;
        }
        let Ok(conn) = abrir_conexao(&caminho_db) else { return };
        let _ = cofre::volta_com_espera(&conn, &caminho_db);
    });
}

/// M5 e B8 da R1 da 008: ao fechar, o cofre manda o que falta (sem a espera crescente), por até 20 s; o que não der
/// fica para a próxima vez que abrir.
fn cofre_ao_fechar(caminho_db: &Path) {
    let limite = Duration::from_secs(limite_do_cofre_ao_fechar());
    let (tx, rx) = std::sync::mpsc::channel();
    let c = caminho_db.to_path_buf();
    std::thread::spawn(move || {
        if let Some(_vez) = VezDoCofre::esperar(limite) {
            if let Ok(conn) = abrir_conexao(&c) {
                let _ = cofre::volta(&conn, &c);
            }
        }
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(limite);
}

fn limite_do_cofre_ao_fechar() -> u64 {
    #[cfg(test)]
    if let Some(s) = limites_de_teste::COFRE_AO_FECHAR.with(|c| c.get()) {
        return s;
    }
    20
}

/// "Fazer backup agora": cópia no computador e envio para o Drive.
pub fn agora(caminho_db: PathBuf) -> Resultado<()> {
    let vez = Vez::pegar("Fazendo o backup…")
        .ok_or_else(|| Erro::validacao("Já tem um backup em andamento. Espere terminar."))?;
    std::thread::spawn(move || {
        let _vez = vez;
        let Ok(conn) = abrir_conexao(&caminho_db) else { return };
        let r = fazer_com(&conn, &caminho_db, false);
        // A3: no banco com defeito, só a cópia para o suporte; nada gravado nele.
        if estrutura::defeito(&caminho_db).is_none() {
            let _ = anotar(&conn, &r);
        }
        if r.is_ok() {
            let _ = enviar_pendentes(&conn, &caminho_db);
        }
    });
    Ok(())
}

/// Ao fechar o Rustinho: cópia no computador (espera terminar), se a última
/// tem mais de meia hora. O Drive fica para a próxima vez que abrir.
pub fn ao_fechar(caminho_db: &Path) -> Resultado<bool> {
    ao_fechar_sessao(caminho_db, None)
}

pub(crate) fn ao_fechar_sessao(caminho_db: &Path, pessoa: Option<&str>) -> Resultado<bool> {
    // A3: banco com defeito (modo seguro): não faz cópia ao fechar. Nem do
    // banco trocado por uma restauração que não terminou (0.9.18): ela
    // termina ao abrir, e só então o banco é o da loja de novo.
    if estrutura::defeito(caminho_db).is_some() || estrutura::restauracao_pela_metade(caminho_db) {
        return Ok(false);
    }
    // O cofre antes da cópia: o último minuto de vendas vai para o Drive.
    cofre_ao_fechar(caminho_db);
    // Se um backup está no meio, espera ele acabar (até 2 minutos).
    let inicio = Instant::now();
    let _vez = loop {
        if let Some(v) = Vez::pegar("Fazendo o backup antes de fechar…") {
            break v;
        }
        if inicio.elapsed() > Duration::from_secs(120) {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let conn = abrir_conexao(caminho_db)?;
    let s = situacao(&conn)?;
    let recente: bool = !s.ultimo.is_empty()
        && conn
            .query_row("SELECT ?1 > strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-30 minutes')", [&s.ultimo], |l| l.get(0))?;
    if recente {
        return Ok(false);
    }
    let r = fazer_com_reserva(&conn, caminho_db, false, None, pessoa);
    anotar(&conn, &r)?;
    r.map(|_| true)
}

// ---------------------------------------------------------------------------
// Google Drive pelo rclone.
// ---------------------------------------------------------------------------

/// O rclone que vem junto com o Rustinho (instalador do Windows, AppImage)
/// ou, se não vier, o do sistema.
fn programa_rclone() -> String {
    if let Some(p) = std::env::var("RUSTINHO_RCLONE").ok().filter(|p| !p.is_empty()) {
        return p;
    }
    let nome = if cfg!(windows) { "rclone.exe" } else { "rclone" };
    if let Some(junto) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join(nome))) {
        if junto.is_file() {
            return junto.display().to_string();
        }
    }
    "rclone".into()
}

/// Comando do rclone sem abrir janela preta no Windows.
fn comando_rclone() -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(programa_rclone());
    // O portátil tem a sua configuração do Google Drive: nunca usa a do
    // Rustinho instalado (veja `portatil`).
    if let Some(conf) = crate::portatil::rclone_conf() {
        c.env("RCLONE_CONFIG", conf);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const SEM_JANELA: u32 = 0x0800_0000;
        c.creation_flags(SEM_JANELA);
    }
    c
}

/// Onde ficam as cópias na nuvem ("rustinho-drive:Rustinho Backup").
/// `RUSTINHO_REMOTO` troca (testes).
fn base_nuvem() -> String {
    std::env::var("RUSTINHO_REMOTO").ok().filter(|p| !p.is_empty()).unwrap_or_else(|| format!("{REMOTO}:{PASTA_NUVEM}"))
}

/// E7-1 da 0.9.19 (P-08 (a), 12.4 (a), decisões do proprietário de 26/11/2026): cada computador manda as cópias para a
/// pasta dele, dentro da pasta da loja, só com identificadores (`<loja_id>/<dispositivo_id>/diarias`): duas lojas na
/// mesma conta do Google nunca se misturam (A4), e o Google não vê o nome da loja nem o do caixa. As cópias de antes, na
/// raiz, ficam onde estão até a retenção delas (só quem as mandou apaga).
///
/// Sem a identidade da loja (um caixa de loja de antes da 0.9.15 que ainda não a recebeu pela troca, `loja::garantir_ao_
/// abrir`), devolve `None`, e o envio continua como antes (a raiz, com o nome de antes): o backup nunca para por isso.
fn pasta_do_caixa(conn: &Connection) -> Resultado<Option<String>> {
    // B1 da revisão intermediária (F5): o `loja_id` da linha-raiz.
    let loja = crate::loja::id(conn)?;
    let disp = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
    if loja.trim().is_empty() || disp.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(format!("{}/{}/{}/diarias", base_nuvem(), loja.trim(), disp.trim())))
}

/// O nome da cópia no Drive (12.4 (a)): o do computador com o nome do caixa trocado por um identificador curto deste
/// computador ("rustinho-AAAAMMDD-HHMMSS-<8 letras do dispositivo>[-antes].rbk"). Continua um nome de backup
/// (`ler_nome`) e continua ordenável pela data.
fn nome_no_drive(conn: &Connection, local: &str) -> Resultado<String> {
    let b = ler_nome(local).ok_or_else(|| Erro::validacao("Esse arquivo não é um backup do Rustinho."))?;
    let disp: String = config::ler(conn, "dispositivo_id")?
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect();
    let disp = if disp.is_empty() { "caixa".to_string() } else { disp };
    let seq = if b.sequencia > 1 { format!("~{}", b.sequencia) } else { String::new() };
    Ok(format!("rustinho-{}-{}-{disp}{seq}{}.{EXTENSAO}", b.dia, b.hora, if b.antes { "-antes" } else { "" }))
}

/// Roda o rclone esperando no máximo `limite`. Devolve a saída.
fn rclone(args: &[&str], limite: Duration) -> Resultado<String> {
    let mut filho = comando_rclone()
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| Erro::validacao(falta_rclone()))?;
    let inicio = Instant::now();
    // Lê a saída em outra linha para o cano não encher.
    let mut out = filho.stdout.take();
    let mut err = filho.stderr.take();
    let leitor = std::thread::spawn(move || {
        let mut s = String::new();
        let mut e = String::new();
        if let Some(o) = out.as_mut() {
            let _ = o.read_to_string(&mut s);
        }
        if let Some(x) = err.as_mut() {
            let _ = x.read_to_string(&mut e);
        }
        (s, e)
    });
    let estado = loop {
        if let Some(st) = filho.try_wait().map_err(|e| Erro::Interno(format!("rclone: {e}")))? {
            break st;
        }
        if inicio.elapsed() > limite {
            let _ = filho.kill();
            let _ = filho.wait();
            return Err(Erro::validacao("O Google Drive demorou demais para responder. Confira a internet."));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let (saida, erro) = leitor.join().unwrap_or_default();
    if estado.success() {
        Ok(saida)
    } else {
        Err(Erro::validacao(explicar_rclone(&erro)))
    }
}

/// E7-6 (A2 da R1 da 008): o começo do texto da credencial vencida (a tela mostra "Reconectar" com ele).
const CREDENCIAL_VENCIDA: &str = "A conexão com o Google Drive venceu.";

fn credencial_vencida(texto: &str) -> bool {
    texto.contains(CREDENCIAL_VENCIDA)
}

fn explicar_rclone(erro: &str) -> String {
    let e = erro.to_lowercase();
    if e.contains("didn't find section")
        || e.contains("not found in config")
        || (e.contains("couldn't find") && e.contains("remote"))
    {
        "O Google Drive não está conectado neste computador.".into()
    } else if e.contains("token") && (e.contains("expired") || e.contains("invalid") || e.contains("revoked")) {
        // E7-6 (12.1-c (a), decisão de 26/11/2026): só o gerente reconecta. As vendas continuam, e o que este caixa fez
        // espera na fila (o cofre) até a conexão voltar.
        format!(
            "{CREDENCIAL_VENCIDA} Um gerente precisa conectar de novo, em Configurações › Simultaneidade › Backup. As \
             vendas continuam normalmente, e nada se perde: o Rustinho manda tudo quando a conexão voltar."
        )
    } else if e.contains("quota") || (e.contains("storage") && e.contains("exceeded")) {
        "O Google Drive está cheio.".into()
    } else if e.contains("no such host") || e.contains("dial tcp") || e.contains("network") || e.contains("timeout") {
        "Sem internet para falar com o Google Drive.".into()
    } else {
        let ultima = erro.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("erro desconhecido");
        format!("O Google Drive recusou: {}", ultima.trim().chars().take(160).collect::<String>())
    }
}

fn falta_rclone() -> &'static str {
    if cfg!(windows) {
        "Falta o programa rclone, que vem com o instalador. Instale o Rustinho de novo."
    } else {
        "Falta instalar o programa rclone. No terminal: sudo pacman -S rclone"
    }
}

/// O rclone está instalado?
pub fn rclone_instalado() -> bool {
    comando_rclone().arg("version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// O Google Drive já foi conectado neste computador?
pub fn drive_conectado() -> bool {
    if std::env::var("RUSTINHO_REMOTO").is_ok_and(|r| !r.is_empty()) {
        return true;
    }
    rclone(&["listremotes"], Duration::from_secs(15))
        .map(|s| s.lines().any(|l| l.trim() == format!("{REMOTO}:")))
        .unwrap_or(false)
}

/// Abre o navegador para a pessoa entrar na conta do Google. Espera até 5
/// minutos. Só dá acesso aos arquivos que o próprio Rustinho criar.
pub fn conectar_drive(caminho_db: PathBuf) -> Resultado<()> {
    if !drive_disponivel() {
        return Err(Erro::validacao(SEM_DRIVE_NESTA_VERSAO));
    }
    if !rclone_instalado() {
        return Err(Erro::validacao(falta_rclone()));
    }
    let vez = Vez::pegar("Esperando você entrar na conta do Google no navegador…")
        .ok_or_else(|| Erro::validacao("Já tem um backup em andamento. Espere terminar."))?;
    std::thread::spawn(move || {
        let _vez = vez;
        let Ok(conn) = abrir_conexao(&caminho_db) else { return };
        let criar = || rclone(&["mkdir", &base_nuvem()], Duration::from_secs(60));
        let r = if drive_conectado() {
            // A2 da R1 da 008 (12.1-c (a): só o gerente reconecta): com a credencial vencida, o remoto continua na
            // lista; o navegador abre de novo pelo `config reconnect`.
            match criar() {
                Err(e) if credencial_vencida(&e.to_string()) => {
                    rclone(&["config", "reconnect", &format!("{REMOTO}:"), "--auto-confirm"], Duration::from_secs(300))
                        .and_then(|_| criar())
                }
                outro => outro,
            }
        } else {
            rclone(&["config", "create", REMOTO, "drive", "scope=drive.file"], Duration::from_secs(300))
                .and_then(|_| criar())
        };
        match r {
            Ok(_) => {
                let _ = config::gravar(&conn, "backup_nuvem", "1");
                let _ = config::gravar(&conn, "backup_nuvem_desde", &tempo::agora());
                let _ = config::gravar(&conn, "backup_nuvem_erro", "");
                // A conexão voltou: o cofre tenta já no próximo minuto (sem a espera das falhas).
                let _ = config::gravar(&conn, cofre::ESPERA, "");
                let _ = config::gravar(&conn, cofre::LOTE_ERRO, "");
                dizer("Enviando para o Google Drive…");
                let _ = enviar_pendentes(&conn, &caminho_db);
            }
            Err(e) => {
                let _ = config::gravar(&conn, "backup_nuvem_erro", &e.to_string());
            }
        }
    });
    Ok(())
}

/// Para de mandar para o Drive (as cópias que já estão lá ficam).
pub fn desligar_drive(conn: &Connection) -> Resultado<()> {
    config::gravar(conn, "backup_nuvem", "0")?;
    config::gravar(conn, "backup_nuvem_erro", "")?;
    Ok(())
}

fn nomes_na_nuvem(pasta: &str) -> Resultado<Vec<(String, i64)>> {
    match rclone(&["lsf", "--files-only", "--format", "ps", "--separator", "|", pasta], Duration::from_secs(60)) {
        Ok(s) => Ok(s
            .lines()
            .filter_map(|l| {
                let (n, t) = l.split_once('|')?;
                ler_nome(n)?;
                Some((n.to_string(), t.trim().parse().unwrap_or(0)))
            })
            .collect()),
        Err(e) if e.to_string().contains("directory not found") => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// Cópias que ESTE computador mandou para o Drive e ainda estão lá (0.9.18),
/// uma por linha. Configuração local: não vai para a troca de dados (não está
/// em `sync::CONFIG_DA_LOJA`) e fica como está ao restaurar um backup.
const ENVIADAS_AO_DRIVE: &str = "backup_nuvem_enviadas";
/// E7-1: as cópias que este computador mandou para a pasta dele (`pasta_do_caixa`), pelo nome no Drive. A lista antiga
/// (`ENVIADAS_AO_DRIVE`) fica só para as cópias de antes, na raiz, até a retenção delas.
const ENVIADAS_NA_PASTA: &str = "backup_nuvem_enviadas_pasta";

fn lista_local(conn: &Connection, chave: &str) -> Resultado<Vec<String>> {
    Ok(config::ler(conn, chave)?
        .map(|t| t.lines().filter(|l| ler_nome(l).is_some()).map(String::from).collect())
        .unwrap_or_default())
}

fn enviadas_ao_drive(conn: &Connection) -> Resultado<Vec<String>> {
    Ok(config::ler(conn, ENVIADAS_AO_DRIVE)?
        .map(|t| t.lines().filter(|l| ler_nome(l).is_some()).map(String::from).collect())
        .unwrap_or_default())
}

/// Quais cópias do Drive este computador apaga (0.9.18): só as que ele mesmo
/// mandou (`minhas`), pela regra de `para_apagar`. A pasta do Drive é a mesma
/// para todos os computadores da conta do Google — os outros caixas da loja,
/// outra loja na mesma conta, um Rustinho portátil de teste — e o nome do
/// caixa no arquivo pode se repetir ("Caixa 1"): antes, cada computador
/// aplicava a sua retenção a tudo o que estava lá e apagava cópias dos
/// outros. Cópia que não se sabe de quem é fica.
pub fn apagar_no_drive(la: &[String], minhas: &[String], hoje: &str, dias: i64) -> Vec<String> {
    let minhas_la: Vec<String> = la
        .iter()
        .filter(|n| minhas.contains(n) && ler_nome(n).is_some_and(|x| x.dia.as_str() <= hoje))
        .cloned()
        .collect();
    para_apagar(&minhas_la, hoje, dias)
}

fn conferir_datas_remotas(
    conn: &Connection,
    la: &[String],
    minhas: &[String],
    hoje: &str,
    pasta: &str,
) -> Resultado<bool> {
    let minhas_la: Vec<_> = la.iter().filter(|n| minhas.contains(n)).cloned().collect();
    conferir_datas_da_limpeza(conn, &minhas_la, hoje, pasta)
}

/// Tamanho e resumo MD5 de um arquivo, pelo rclone (D3, 0.9.18): no
/// computador, o rclone lê o arquivo; no Google Drive, é o resumo que o
/// próprio Drive calculou do que guardou.
fn tamanho_e_md5(caminho: &str) -> Resultado<(i64, String)> {
    let saida = rclone(
        &["lsf", "--files-only", "--format", "sh", "--hash", "MD5", "--separator", "|", caminho],
        Duration::from_secs(600),
    )?;
    saida
        .lines()
        .find_map(|l| {
            let (t, h) = l.split_once('|')?;
            Some((t.trim().parse().ok()?, h.trim().to_ascii_lowercase()))
        })
        .ok_or_else(|| Erro::validacao("Não deu para conferir a cópia no Google Drive."))
}

/// Configuração local com a última cópia conferida no Drive (D3, 0.9.18):
/// nome, tamanho, MD5 e quando. Como `ENVIADAS_AO_DRIVE`, é deste computador.
const CONFERIDA_NO_DRIVE: &str = "backup_nuvem_confirmada";

/// Manda para o Drive a cópia mais nova que ainda não está lá e apaga as
/// antigas de lá que este computador mandou. Só cópias com senha vão para a
/// nuvem.
///
/// D3 (aprovada em 24/10/2026): a cópia só conta como guardada depois de o
/// Rustinho conferir a que ficou lá — o tamanho e o MD5 (calculado pelo
/// Drive) iguais aos da cópia daqui — e anotar a conferência. Uma cópia com
/// o mesmo nome e outro conteúdo (um envio que parou no meio, uma cópia
/// estragada) é mandada de novo. Sem a conferência, nada conta: fica o erro
/// na tela, a hora do último envio não muda e as cópias antigas de lá não
/// são apagadas.
fn enviar_pendentes(conn: &Connection, caminho_db: &Path) -> Resultado<()> {
    let a = ajustes(conn, Some(caminho_db))?;
    if !a.nuvem {
        return Ok(());
    }
    let r = (|| -> Resultado<()> {
        let loja = crate::loja::id(conn)?;
        let dispositivo = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
        let chave = chave_das_copias_locais(&a, &loja, &dispositivo);
        let registro = config::ler(conn, &chave)?.unwrap_or_default();
        let minhas_locais: std::collections::BTreeSet<_> = registro.lines().collect();
        let copias = listar(&a.pasta);
        let propria = copias.iter().find(|c| {
            !c.antes
                && c.tem_senha
                && id_copia_local(Path::new(&c.caminho)).is_some_and(|id| minhas_locais.contains(id.as_str()))
        });
        let Some(c) = propria else {
            if !copias.iter().any(|c| !c.antes && !c.tem_senha) {
                return Ok(());
            }
            return Err(Erro::validacao(
                "Um gerente precisa entrar no Rustinho antes: sem a chave da loja nada vai para o Google Drive.",
            ));
        };
        let daqui = tamanho_e_md5(&c.caminho)?;
        let destino = pasta_do_caixa(conn)?;
        let (pasta, nome, chave_da_lista) = match &destino {
            Some(p) => (p.clone(), nome_no_drive(conn, &c.nome)?, ENVIADAS_NA_PASTA),
            None => (base_nuvem(), c.nome.clone(), ENVIADAS_AO_DRIVE),
        };
        let remoto = format!("{pasta}/{nome}");
        let la = nomes_na_nuvem(&pasta)?;
        let mut minhas = lista_local(conn, chave_da_lista)?;
        let enviar = || -> Resultado<()> {
            dizer("Enviando para o Google Drive…");
            // Pelo resumo (não pela data): uma cópia de lá com o mesmo
            // tamanho e a mesma data, mas estragada, também é trocada.
            rclone(&["copyto", "--checksum", "--retries", "3", &c.caminho, &remoto], Duration::from_secs(1800))
                .map(|_| ())
        };
        // Lá só com o mesmo nome e o mesmo tamanho não precisa mandar agora;
        // a conferência abaixo decide se é a mesma cópia.
        let mut enviou = false;
        if !la.iter().any(|(n, t)| *n == nome && *t == daqui.0) {
            enviar()?;
            enviou = true;
        }
        // A de lá, pelo que o próprio Drive diz dela (falta de internet aqui
        // é erro, não "diferente").
        let conferir = || -> Resultado<bool> { Ok(!daqui.1.is_empty() && tamanho_e_md5(&remoto)? == daqui) };
        let mut conferida = conferir()?;
        if !conferida && !enviou {
            enviar()?;
            conferida = conferir()?;
        }
        // Mandada por este computador (conferida ou não): é dele para a
        // retenção apagar um dia.
        if !minhas.contains(&nome) {
            minhas.push(nome.clone());
        }
        if !conferida {
            config::gravar(conn, chave_da_lista, &minhas.join("\n"))?;
            return Err(Erro::validacao(
                "A cópia no Google Drive não confere com a deste computador (tamanho ou conteúdo diferente): ela \
                 não conta como guardada. O Rustinho manda de novo no próximo envio.",
            ));
        }
        // Conferir de novo ou recuperar um arquivo danificado não renova a data do último backup.
        let anterior = config::ler(conn, CONFERIDA_NO_DRIVE)?
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .filter(|v| v["pasta"].as_str() == Some(pasta.as_str()))
            .and_then(|v| ler_nome(v["nome"].as_str()?));
        let nova = ler_nome(&nome).is_some_and(|n| anterior.is_none_or(|p| n.ordem() > p.ordem()));
        if nova {
            let quando = tempo::agora();
            config::gravar(
                conn,
                CONFERIDA_NO_DRIVE,
                &json!({
                    "nome": nome,
                    "pasta": pasta,
                    "tamanho": daqui.0,
                    "md5": daqui.1,
                    "quando": quando,
                    // M1 da R1 da 008: o que esta cópia tem deste computador (pela foto).
                    "seq": cofre::seq_da_copia(conn, &c.nome)?,
                })
                .to_string(),
            )?;
            config::gravar(conn, "backup_nuvem_ultimo", &quando)?;
        }
        let hoje: String = conn.query_row("SELECT strftime('%Y%m%d', 'now', 'localtime')", [], |l| l.get(0))?;
        let mut nomes: Vec<String> = la.into_iter().map(|x| x.0).collect();
        if !nomes.contains(&nome) {
            nomes.push(nome.clone());
        }
        // T097 (N2 da 3ª conferência) e T006b (P6; BUG-20261129-CHVB): a chave das cópias é a da linha-raiz assinada,
        // e a retenção do Drive vale sem a confirmação de antes (que nunca acontecia na Beta).
        let dias_no_drive = a.dias.max(DIAS_NO_DRIVE);
        // O envio já foi conferido. Registrar a cópia mesmo que a limpeza
        // precise esperar a leitura da raiz ou a confirmação do gerente.
        config::gravar(conn, chave_da_lista, &minhas.join("\n"))?;
        let diarias_ok = conferir_datas_remotas(conn, &nomes, &minhas, &hoje, &pasta)?;
        let mut antigas = if destino.is_some() { enviadas_ao_drive(conn)? } else { Vec::new() };
        let base = base_nuvem();
        let raiz = if antigas.is_empty() {
            Vec::new()
        } else {
            // As duas pastas seguem a mesma pausa. Conferir as duas antes
            // da primeira exclusão, inclusive se as diárias já pediram pausa.
            let Ok(lista) = nomes_na_nuvem(&base) else { return Ok(()) };
            let raiz: Vec<String> = lista.into_iter().map(|x| x.0).collect();
            if !conferir_datas_remotas(conn, &raiz, &antigas, &hoje, &base)? {
                return Ok(());
            }
            raiz
        };
        if !diarias_ok {
            return Ok(());
        }
        let apagar = apagar_no_drive(&nomes, &minhas, &hoje, dias_no_drive);
        for velho in apagar {
            // Se não deu para apagar agora, continua na lista: tenta de novo
            // no próximo envio.
            if rclone(&["deletefile", &format!("{pasta}/{velho}")], Duration::from_secs(60)).is_ok() {
                minhas.retain(|n| *n != velho);
            }
        }
        // Só as que continuam lá (as apagadas por outro caminho saem da lista).
        minhas.retain(|n| nomes.contains(n));
        config::gravar(conn, chave_da_lista, &minhas.join("\n"))?;
        if !antigas.is_empty() {
            for velho in apagar_no_drive(&raiz, &antigas, &hoje, dias_no_drive) {
                if rclone(&["deletefile", &format!("{base}/{velho}")], Duration::from_secs(60)).is_ok() {
                    antigas.retain(|n| *n != velho);
                }
            }
            antigas.retain(|n| raiz.contains(n));
            config::gravar(conn, ENVIADAS_AO_DRIVE, &antigas.join("\n"))?;
        }
        Ok(())
    })();
    match &r {
        Ok(()) => config::gravar(conn, "backup_nuvem_erro", "")?,
        Err(e) => config::gravar(conn, "backup_nuvem_erro", &e.to_string())?,
    }
    r
}

/// Cópias que estão no Google Drive, mais novas primeiro.
/// E7-1: as de antes (na raiz) e as das pastas da loja deste computador (`<loja_id>/<dispositivo>/diarias/`, de todos os
/// caixas da loja). O `nome` é o caminho a partir da raiz do Rustinho no Drive (o que `restaurar` baixa); as de outra loja
/// na mesma conta não aparecem.
pub fn listar_nuvem(conn: &Connection) -> Resultado<Vec<Copia>> {
    if !drive_disponivel() {
        return Ok(Vec::new());
    }
    let mut achadas: Vec<(String, i64, String)> =
        nomes_na_nuvem(&base_nuvem())?.into_iter().map(|(n, t)| (n.clone(), t, String::new())).collect();
    // B1 da revisão intermediária (F5): o `loja_id` da linha-raiz.
    let loja = crate::loja::id(conn)?;
    let este = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
    if !loja.is_empty() {
        let pasta_loja = format!("{}/{loja}", base_nuvem());
        match rclone(
            // B6 da R1 da 008: só as pastas `diarias/` (a dos lotes pode ter milhares de arquivos).
            &[
                "lsf",
                "-R",
                "--files-only",
                "--include",
                "/*/diarias/*",
                "--format",
                "ps",
                "--separator",
                "|",
                &pasta_loja,
            ],
            Duration::from_secs(60),
        ) {
            Ok(saida) => {
                for l in saida.lines() {
                    let Some((caminho, t)) = l.split_once('|') else { continue };
                    let partes: Vec<&str> = caminho.split('/').collect();
                    if let [disp, "diarias", arquivo] = partes[..] {
                        achadas.push((
                            format!("{loja}/{disp}/diarias/{arquivo}"),
                            t.trim().parse().unwrap_or(0),
                            disp.to_string(),
                        ));
                    }
                }
            }
            Err(e) if e.to_string().contains("directory not found") => {}
            Err(e) => return Err(e),
        }
    }
    let nome_deste = texto::compactar(&config::nome_caixa(conn)?);
    let mut lista: Vec<(NomeBackup, Copia)> = achadas
        .into_iter()
        .filter_map(|(n, tamanho, disp)| {
            let b = ler_nome(n.rsplit('/').next().unwrap_or(&n))?;
            // Nas pastas novas o nome não traz o caixa (12.4): o deste computador pelo nome dele; o de outro caixa,
            // "Outro caixa".
            let caixa = if disp.is_empty() {
                b.caixa.clone()
            } else if disp == este {
                nome_deste.clone()
            } else {
                "Outro caixa".to_string()
            };
            let c = Copia {
                nome: n,
                caminho: String::new(),
                quando: quando_de(&b),
                caixa,
                tamanho,
                tem_senha: true,
                antes: b.antes,
                nuvem: true,
            };
            Some((b, c))
        })
        .collect();
    lista.sort_by(|a, b| b.0.ordem().cmp(&a.0.ordem()));
    Ok(lista.into_iter().map(|x| x.1).collect())
}

// ---------------------------------------------------------------------------
// Restaurar.
// ---------------------------------------------------------------------------

/// Volta o banco para o que está no backup. `arquivo` é o caminho no
/// computador ou, com `nuvem`, o nome do arquivo no Google Drive.
/// Antes, guarda uma cópia do que existe agora (`caminho_db`, se houver).
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn restaurar(
    conn: &mut Connection,
    caminho_db: Option<&Path>,
    arquivo: &str,
    nuvem: bool,
    senha: &str,
) -> Resultado<Info> {
    restaurar_por(conn, caminho_db, arquivo, nuvem, senha, None)
}

/// Como `restaurar`, registrando na auditoria quem restaurou (M-04, 0.9.18):
/// o registro vai na mesma transação que termina a restauração — também
/// quando ela termina ao abrir, depois de uma queda —, nunca depois dela.
pub fn restaurar_por(
    conn: &mut Connection,
    caminho_db: Option<&Path>,
    arquivo: &str,
    nuvem: bool,
    senha: &str,
    usuario_id: Option<&str>,
) -> Resultado<Info> {
    restaurar_conferindo(conn, caminho_db, arquivo, nuvem, senha, usuario_id, None)
}

pub(crate) struct ConferenciaFiscal<'a> {
    pub escolhas: &'a [crate::nota_fiscal::conferencia::Escolha],
    pub gerente: &'a dyn Fn(&Connection) -> Resultado<String>,
    pub reparo: bool,
    pub escolhido: Option<&'a str>,
}

pub(crate) fn restaurar_conferindo(
    conn: &mut Connection,
    caminho_db: Option<&Path>,
    arquivo: &str,
    nuvem: bool,
    senha: &str,
    usuario_id: Option<&str>,
    fiscal: Option<ConferenciaFiscal<'_>>,
) -> Resultado<Info> {
    let _vez = Vez::pegar("Restaurando…")
        .ok_or_else(|| Erro::validacao("Tem um backup em andamento. Espere terminar e tente de novo."))?;
    // M5 da R1 da 008: o cofre termina a volta dele antes (ele grava no banco que vai ser trocado).
    let _cofre = VezDoCofre::esperar(Duration::from_secs(limite_do_cofre_na_restauracao())).ok_or_else(|| {
        Erro::validacao(
            "O Rustinho está mandando as últimas vendas para o Google Drive. Espere um minuto e tente de novo.",
        )
    })?;
    let tmp = Temporaria::nova(&pasta_privada(caminho_db))?;

    if nuvem && !drive_disponivel() {
        return Err(Erro::validacao(SEM_DRIVE_NESTA_VERSAO));
    }
    let local = if nuvem {
        // E7-1: `arquivo` pode ser o caminho na pasta da loja (`<loja>/<caixa>/diarias/<nome>`); o nome é o do fim, e
        // o caminho não pode subir (`..`) nem começar na raiz.
        let base_do_nome = arquivo.rsplit('/').next().unwrap_or(arquivo);
        if ler_nome(base_do_nome).is_none() || !caminho_na_nuvem_permitido(conn, arquivo)? {
            return Err(Erro::validacao("Esse arquivo não é um backup do Rustinho."));
        }
        dizer("Baixando do Google Drive…");
        let destino = tmp.0.join(base_do_nome);
        rclone(
            &["copyto", &format!("{}/{arquivo}", base_nuvem()), &destino.display().to_string()],
            Duration::from_secs(1800),
        )?;
        destino
    } else {
        PathBuf::from(arquivo)
    };

    dizer("Conferindo o backup…");
    // 010 (T017, B-16): o ramo da cópia sem criptografia (tipo 0), que conferia a senha de um gerente pela `usuario`,
    // saiu: a tipo 0 é uma cópia de antes da Beta e é recusada abaixo, sem abrir o corpo (o teste
    // `t017_a_copia_tipo_0_continua_recusada`).
    // 010 (T005 P6; §7, F3, G4): a cópia de antes da Beta (tipos 0 a 3) é recusada sem abrir o corpo, num computador
    // da Beta ou vazio; a de outra loja, antes de pedir a senha.
    let cabecalho = tipo4::do_arquivo(&local);
    // M2 da revisão intermediária: com a linha-raiz deste computador ilegível, a restauração (o remédio) continua: não
    // compara a loja, e a cópia de antes usa o cabeçalho da cópia que entra.
    let raiz_daqui = crate::troca::protocolo4::guardado::raiz(conn);
    let raiz_ilegivel = raiz_daqui.is_err();
    if raiz_ilegivel {
        // B-3 da revisão curta: fica no registro do programa que a loja não foi comparada.
        crate::registro::anotar(
            "restauração com a linha-raiz deste computador ilegível: a loja da cópia não foi comparada; a cópia de \
             antes usa o cabeçalho da cópia que entra",
        );
    }
    let raiz_daqui = raiz_daqui.unwrap_or(None);
    let (db, info) =
        abrir_copia_da_loja(conn, &local, senha, &tmp, cabecalho.as_ref(), raiz_daqui.as_ref(), raiz_ilegivel)?;

    // A troca de dados com os outros caixas para daqui até o fim (0.9.18):
    // baixar do Drive (até meia hora) e conferir o backup só leem o arquivo
    // dele e não precisam pará-la. Daqui em diante, nada da troca de dados
    // grava neste banco: a cópia de antes é exatamente o banco que sai, e o
    // que é deste computador (contadores da troca, numeração) é lido e posto
    // de volta sem ninguém mexer no meio.
    let _pausa = sync::pausar();

    // A raiz já conferiu com o banco de dentro. A senha que abriu o
    // arquivo também precisa ser de um gerente ainda ativo aqui. Um
    // código de recuperação ou uma senha antiga não autoriza o reparo.
    let gerente_do_reparo = if let Some(f) = fiscal.as_ref() {
        if f.reparo != raiz_ilegivel {
            return Err(Erro::validacao("O registro da loja mudou. Confira a cópia de novo."));
        }
        if f.reparo {
            let c = cabecalho.as_ref().ok_or_else(|| Erro::validacao(TEXTO_COPIA_ESTRAGADA))?;
            Some(crate::troca::protocolo4::acao::gerente_do_reparo(conn, senha, &c.raiz, f.escolhido)?)
        } else {
            None
        }
    } else {
        None
    };

    // Avaliar na cópia temporária. A consulta e uma recusa não mexem no
    // banco que está em uso nem criam outra cópia a cada nota conferida.
    // Mesmo no reparo, repor as fichas para as contas mais recentes. Sem
    // essas fichas, quem autorizou poderia perder a entrada depois da troca.
    let raiz_comum = match (&cabecalho, &raiz_daqui) {
        (Some(_), Some(raiz)) => Some(raiz),
        (Some(c), None)
            if raiz_ilegivel && !crate::troca::protocolo4::guardado::contas(conn, &c.raiz)?.contas.is_empty() =>
        {
            Some(&c.raiz)
        }
        _ => None,
    };
    if let Some(raiz) = raiz_comum {
        preservar_dados_dos_caixas(conn, &db, raiz, fiscal.as_ref(), gerente_do_reparo.as_deref())?;
    } else if raiz_ilegivel && crate::nota_fiscal::ha_notas_ou_transferencias(conn)? {
        return Err(Erro::validacao(
            "Não foi possível confirmar que as notas e a cópia são da mesma loja. Confira o arquivo antes de restaurar.",
        ));
    } else if fiscal.as_ref().is_some_and(|f| !f.escolhas.is_empty()) {
        return Err(Erro::validacao("A cópia mudou. Confira a nota de novo."));
    }

    // Cópia do que existe agora, por segurança.
    let mut copia_de_antes = String::new();
    if let Some(c) = caminho_db {
        dizer("Guardando uma cópia de agora…");
        // B-5 do parecer 114: a reserva vale também para a loja sem conta de gerente (o `fazer_com_reserva` só a usa
        // nesses dois casos).
        let sem_contas = !raiz_ilegivel && tipo4::montar(conn)?.is_some_and(|c| c.contas.is_empty());
        let r =
            fazer_com_reserva(conn, c, true, if raiz_ilegivel || sem_contas { cabecalho.as_ref() } else { None }, None);
        if r.is_err() && estrutura::defeito(c).is_none() {
            anotar(conn, &r)?;
        }
        // 010 (T024a, ponto n; E-99, B-2): a tela recebe a frase simples. O detalhe do erro do programa e do banco vai
        // ao registro (o `anotar` de cima não roda no banco com defeito).
        copia_de_antes = r
            .map_err(|e| {
                if matches!(e, Erro::Interno(_) | Erro::Banco(_)) {
                    crate::registro::anotar(&format!("restauração: a cópia de antes não foi guardada: {e}"));
                }
                Erro::validacao(format!("{TEXTO_SEM_COPIA_DE_ANTES} {}", e.para_a_tela()))
            })?
            .arquivo;
    }

    // O que é deste computador fica como está.
    let mut pendente = Pendente::ler(conn)?;
    // Marca dentro do banco que vai entrar (chave deste computador, que não
    // vai para os outros caixas e sai ao terminar): depois de uma queda, ela
    // diz se o banco chegou a ser trocado.
    pendente.troca = tempo::novo_id();
    pendente.auditoria = gerente_do_reparo.as_deref().or(usuario_id).map(|u| (u.to_string(), info.quando.clone()));
    pendente.copia_quando = info.quando.clone();
    pendente.copia_dispositivo = info.dispositivo.clone();
    pendente.arquivo = arquivo.to_string();
    pendente.nuvem = nuvem;
    pendente.antes = copia_de_antes;
    marcar_banco_que_entra(&db, &pendente.troca)?;
    // D-08: anota ao lado do banco o que é deste computador ANTES de trocar o
    // banco. Se o Rustinho cair no meio, ao abrir de novo termina daqui.
    let marca = caminho_db.map(marca_da_restauracao);
    if let Some(m) = &marca {
        pendente.gravar(m)?;
    }
    #[cfg(test)]
    if queda_de_teste::agora("antes_da_troca") {
        return Err(queda_de_teste::erro());
    }

    dizer("Restaurando…");
    #[cfg(test)]
    queda_de_teste::anotar_pausa();
    if let Err(e) = conn.restore(rusqlite::MAIN_DB, &db, None::<fn(rusqlite::backup::Progress)>) {
        // O banco não foi trocado: não há o que terminar depois.
        if let Some(m) = &marca {
            let _ = std::fs::remove_file(m);
        }
        return Err(e.into());
    }
    // R-3: o banco desta conexão é outro; a contagem de peças guardada dela
    // (a do cabeçalho de Peças) não vale mais. A troca não muda as marcas que
    // a refariam (data_version, total_changes).
    crate::catalogo::contagem::esquecer(conn);
    // Só nos testes de queda (T6.3): cai aqui, como numa falta de luz.
    #[cfg(feature = "ancoras-de-teste")]
    if std::env::var("RUSTINHO_TESTE_CAIR_RESTAURANDO").is_ok_and(|v| v == "1") {
        std::process::abort();
    }
    #[cfg(test)]
    if queda_de_teste::agora("depois_da_troca") {
        return Err(queda_de_teste::erro());
    }
    let terminar = (|| -> Resultado<()> {
        #[cfg(test)]
        if queda_de_teste::agora("falhar_ao_terminar") {
            return Err(Erro::Interno("falha simulada ao terminar (teste)".into()));
        }
        estrutura::migrar(conn)?;
        let tx = conn.transaction()?;
        crate::operacoes::reconciliar_antigas(&tx)?;
        tx.commit()?;
        sync::criar_gatilhos(conn)?;
        pendente.aplicar(conn)?;
        sync::registrar_existentes(conn)
    })();
    if let Err(e) = terminar {
        // O banco já é o do backup, mas o que é deste computador (nome,
        // identidade, contadores da troca de dados) ainda não voltou. A marca
        // fica: ao abrir de novo, a restauração termina (D-08). Até lá a troca
        // de dados não usa este banco (`estrutura::restauracao_pela_metade`).
        crate::registro::anotar(&format!("restauração: o banco foi trocado, mas não deu para terminar: {e}"));
        // 010 (T024a, ponto o): a frase pura (o detalhe já foi ao registro, logo acima).
        return Err(Erro::validacao(estrutura::RESTAURACAO_PELA_METADE));
    }
    #[cfg(test)]
    if queda_de_teste::agora("antes_de_tirar_a_marca") {
        return Err(queda_de_teste::erro());
    }
    if let Some(m) = &marca {
        let _ = std::fs::remove_file(m);
    }
    Ok(info)
}

/// Chave deste computador (não vai para os outros caixas: não é da loja)
/// gravada no banco que vai entrar, com a marca da restauração (0.9.18).
/// Só existe no banco trocado até `Pendente::aplicar`, que a tira.
const CHAVE_DA_TROCA: &str = "restauracao_troca";

/// Se a cópia ainda separava os cadastros, aplicar também a escolha do
/// gerente. O vínculo só prevalece quando consta do registro assinado.
fn cadastros_para_repor(
    atual: &Connection,
    copia: &Connection,
    raiz: &crate::troca::protocolo4::loja::LinhaRaiz,
) -> Resultado<std::collections::BTreeSet<String>> {
    use crate::troca::protocolo4::guardado;
    let estado = guardado::contas(atual, raiz)?;
    let mut repor = std::collections::BTreeSet::new();
    // O registro de gerência será preservado mesmo se for mais novo que a
    // cópia. Sem a ficha correspondente, o gerente nem aparece na entrada.
    let mut gerentes = atual.prepare("SELECT id FROM usuario WHERE gerente=1 AND ativo=1")?;
    for id in gerentes.query_map([], |l| l.get::<_, String>(0))? {
        let id = id?;
        if estado.conta_da_senha(&id).is_some()
            && !copia.query_row("SELECT EXISTS(SELECT 1 FROM usuario WHERE id=?1)", [&id], |l| l.get::<_, bool>(0))?
        {
            repor.insert(id);
        }
    }
    let existentes = guardado::contas(copia, raiz)?.vinculos;
    for (anterior, principal) in estado.vinculos {
        if !existentes.contains_key(&anterior)
            && copia.query_row(
                "SELECT EXISTS(SELECT 1 FROM usuario WHERE id IN (?1,?2))",
                params![anterior, principal],
                |l| l.get::<_, bool>(0),
            )?
        {
            repor.insert(principal);
        }
    }
    Ok(repor)
}

/// A loja e a cópia já foram conferidas. Gravar na cópia temporária antes da troca
/// também cobre uma queda entre a substituição do banco e a retomada.
/// A marca de retomada nunca recebe credenciais.
fn preservar_historico_fiscal(
    atual: &Connection,
    tx: &rusqlite::Transaction<'_>,
    decisao: Option<&ConferenciaFiscal<'_>>,
    gerente_do_reparo: Option<&str>,
) -> Resultado<()> {
    let escolhas = decisao.map(|d| d.escolhas).unwrap_or_default();
    let gerente = if escolhas.is_empty() {
        None
    } else if let Some(id) = gerente_do_reparo {
        Some(id.to_owned())
    } else {
        decisao.map(|d| (d.gerente)(atual)).transpose()?
    };
    crate::nota_fiscal::conferencia::conferir(atual, tx, escolhas, gerente.as_deref(), &mut |_| None)?;
    crate::auditoria::repor_transferencias(atual, tx)?;
    Ok(())
}

fn preservar_dados_dos_caixas(
    atual: &Connection,
    db: &Path,
    raiz: &crate::troca::protocolo4::loja::LinhaRaiz,
    decisao: Option<&ConferenciaFiscal<'_>>,
    gerente_do_reparo: Option<&str>,
) -> Resultado<()> {
    let mut senhas = atual.prepare("SELECT id,senha_hash,senha_em FROM usuario WHERE gerente=0 AND senha_em>0")?;
    let mut linhas = senhas.query([])?;
    let mut copia = Connection::open(db)?;
    estrutura::registrar_funcoes(&copia)?;
    let repor = cadastros_para_repor(atual, &copia, raiz)?;
    let mut proxima = linhas.next()?;
    let fiscal = crate::nota_fiscal::ha_notas_ou_transferencias(atual)?;
    let escolhas = decisao.map(|d| d.escolhas).unwrap_or_default();
    if !fiscal && !escolhas.is_empty() {
        return Err(Erro::validacao("A nota mudou. Confira a cópia de novo."));
    }
    if proxima.is_none() && repor.is_empty() && !fiscal {
        return Ok(());
    }
    estrutura::migrar(&mut copia)?;
    // A publicação inicial acontece depois da reconciliação, como na abertura normal.
    let tx = copia.transaction()?;
    crate::operacoes::reconciliar_antigas(&tx)?;
    tx.commit()?;
    sync::criar_gatilhos(&copia)?;
    let tx = copia.transaction()?;
    if let Some(id) = config::ler(atual, "dispositivo_id")? {
        config::gravar(&tx, "dispositivo_id", &id)?;
    }
    if fiscal {
        preservar_historico_fiscal(atual, &tx, decisao, gerente_do_reparo)?;
    }
    let desempate = |c: &Connection, id: &str, em: i64| -> Resultado<(i64, String)> {
        Ok(c.query_row(
            "SELECT ordem,id FROM alteracao
             WHERE tabela='usuario' AND chave=json_array(?1) AND compactada=0 AND json_valid(dados)
               AND json_extract(dados,'$.senha_em')=?2 AND json_type(dados,'$.senha_hash')='text'
             ORDER BY ordem DESC,id DESC LIMIT 1",
            params![id, em],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )
        .optional()?
        .unwrap_or_default())
    };
    while let Some(linha) = proxima {
        let (id, hash, em) = (linha.get::<_, String>(0)?, linha.get::<_, String>(1)?, linha.get::<_, i64>(2)?);
        let empate: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM usuario WHERE id=?1 AND senha_em=?2 AND senha_hash IS NOT ?3)",
            params![id, em, hash],
            |l| l.get(0),
        )?;
        let vencedor = desempate(atual, &id, em)?;
        let local_venceu = empate && vencedor > desempate(&tx, &id, em)?;
        let seq: i64 = tx.query_row("SELECT COALESCE(MAX(seq),0) FROM alteracao", [], |l| l.get(0))?;
        if crate::usuarios::preservar_senha(&tx, &id, &hash, em, local_venceu)? && !vencedor.1.is_empty() {
            sync::ligar_usuario_restaurado(atual, &tx, &id, seq, Some(&vencedor.1))?;
        }
        proxima = linhas.next()?;
    }
    for principal in repor {
        let seq: i64 = tx.query_row("SELECT COALESCE(MAX(seq),0) FROM alteracao", [], |l| l.get(0))?;
        if crate::usuarios::recompor_cadastro(atual, &tx, &principal)? {
            sync::ligar_usuario_restaurado(atual, &tx, &principal, seq, None)?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Grava a marca da troca no banco tirado do backup (o arquivo temporário),
/// antes de ele entrar no lugar do banco. Sem registrar alteração para a
/// troca de dados (a chave é deste computador; e, num banco de versão mais
/// antiga, os gatilhos ficam parados enquanto grava).
fn marcar_banco_que_entra(db: &Path, troca: &str) -> Resultado<()> {
    let c = Connection::open(db)?;
    estrutura::registrar_funcoes(&c)?;
    let tem_estado: bool = c.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'sync_estado')",
        [],
        |l| l.get(0),
    )?;
    let tx = c.unchecked_transaction()?;
    if tem_estado {
        tx.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", [])?;
    }
    config::gravar(&tx, CHAVE_DA_TROCA, troca)?;
    if tem_estado {
        tx.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", [])?;
    }
    tx.commit()?;
    Ok(())
}

/// Só nos testes: a restauração "cai" na etapa pedida (sai na hora, sem
/// arrumar nada, como numa falta de luz) ou falha ao terminar; e se a troca
/// de dados estava parada na hora de trocar o banco.
#[cfg(test)]
pub(crate) mod queda_de_teste {
    use std::cell::Cell;
    type MudancaNaPasta = Box<dyn FnOnce(&std::path::Path)>;
    thread_local! {
        pub static NA_RETENCAO: Cell<Option<MudancaNaPasta>> = const { Cell::new(None) };
        pub static NA_CONCLUSAO: Cell<Option<MudancaNaPasta>> = const { Cell::new(None) };
        pub static ETAPA: Cell<&'static str> = const { Cell::new("") };
        pub static PARCIAL_NA_CONFERENCIA: Cell<Option<bool>> = const { Cell::new(None) };
        pub static PAUSADA_NA_TROCA: Cell<Option<bool>> = const { Cell::new(None) };
        /// 7.6: quando o banco foi trocado (para o teste da tarefa de leitura).
        pub static TROCA_EM: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
    }
    pub fn agora(etapa: &str) -> bool {
        ETAPA.with(|e| e.get() == etapa)
    }
    pub fn erro() -> crate::erro::Erro {
        crate::erro::Erro::Interno("queda simulada (teste)".into())
    }
    pub fn anotar_pausa() {
        PAUSADA_NA_TROCA.with(|p| p.set(Some(crate::sync::pausada_para_teste())));
        TROCA_EM.with(|t| t.set(Some(std::time::Instant::now())));
    }
}

/// Parecer 114, M-2 (T023): o ".parcial" de uma cópia que está sendo gravada. Sai sozinho se a gravação não chegar ao
/// nome final (qualquer `?` no caminho) e depois de dar o nome definitivo à cópia.
struct Parcial(Option<PathBuf>);

impl Parcial {
    fn desarmar(mut self) {
        self.0 = None;
    }
}

impl Drop for Parcial {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Parecer 114, M-1 (T023): o nome provisório da marca, enquanto ela é escrita (ao lado do banco, como ela). Uma que
/// sobrou de uma queda no meio da escrita é só lixo: a abertura a apaga (`terminar_restauracao_pela_metade`).
fn marca_provisoria(marca: &Path) -> PathBuf {
    let mut nome = marca.as_os_str().to_owned();
    nome.push(".gravando");
    PathBuf::from(nome)
}

/// O que é deste computador e não pode vir do backup: configurações locais
/// (nome do caixa, identidade, pasta do backup...), os outros caixas e os
/// caminhos até eles, e a numeração das alterações deste caixa.
#[derive(Debug, Serialize, Deserialize)]
pub struct Pendente {
    locais: Vec<(String, String)>,
    pares: Vec<(String, String, String)>,
    caminhos: Vec<(String, String, i64, i64)>,
    seq: i64,
    /// Identidade da loja de antes (FALHA-01): um backup de antes da
    /// identidade não deixa a loja sem ela (marcas de versões antigas não têm).
    #[serde(default)]
    loja: String,
    /// A marca gravada no banco que entra (`CHAVE_DA_TROCA`, 0.9.18). Vazia
    /// numa marca de versão antiga.
    #[serde(default)]
    troca: String,
    /// Quem restaurou e de quando é o backup (M-04, 0.9.18): o registro na
    /// auditoria vai na transação que termina a restauração.
    #[serde(default)]
    auditoria: Option<(String, String)>,
    /// E7-8 (ES-2 (a), 0.9.19): de quando é a cópia (para o aviso da gaveta que estava aberta nela). Vazia numa marca
    /// de versão antiga.
    #[serde(default)]
    copia_quando: String,
    /// M2 da R1 da 008: o computador que fez a cópia (para a gaveta dele que estava aberta, quando a cópia vem de outro
    /// computador, como na reinstalação da PEND-30). Vazio numa marca de versão antiga.
    #[serde(default)]
    copia_dispositivo: String,
    /// M6 da R1 da 008 (ES-3 (a)): o que estava sendo restaurado (para "Tentar de novo") e a cópia de antes, feita por
    /// segurança no começo (para "Voltar aos dados de antes"). Vazios numa marca de versão antiga.
    #[serde(default)]
    arquivo: String,
    #[serde(default)]
    nuvem: bool,
    #[serde(default)]
    antes: String,
    /// 010 (T005 P6, §7): as linhas do registro da Beta de antes da restauração; voltam por cima das da cópia (só
    /// acrescenta: o que estava retirado continua retirado). (T006b, P4: o registro da cadeia de antes, o campo
    /// `registro`, saiu; numa marca gravada antes, ele é ignorado.)
    #[serde(default)]
    registro_beta: crate::troca::protocolo4::guardado::LinhasDoRegistro,
}

fn pertence_ao_banco(chave: &str) -> bool {
    sync::chave_da_loja(chave)
        || sync::marca_das_que_passaram_a_viajar(chave)
        || matches!(chave, crate::fiscal::CHAVE_CATALOGO | crate::fiscal::CHAVE_PULADAS)
}

fn contador_da_serie(chave: &str) -> bool {
    chave.starts_with("fiscal_numero:") || chave.starts_with("fiscal_ultimo_de_antes:")
}

fn numeros_livres(texto: &str) -> std::collections::BTreeSet<i64> {
    texto.split(',').filter_map(|s| s.trim().parse().ok()).filter(|n| *n > 0).collect()
}

impl Pendente {
    fn ler(conn: &Connection) -> Resultado<Pendente> {
        let mut locais: Vec<(String, String)> = Vec::new();
        {
            let mut c = conn.prepare("SELECT chave, valor FROM config")?;
            for l in c.query_map([], |l| Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?)))? {
                let (k, v) = l?;
                // N-I1 (D-I2): a marca da 5.2 é do banco, e não deste caixa:
                // fica a do banco que entra.
                // C-M6 da R1: a versão do catálogo de regras é a do banco que entra (ela diz que regras ele já tem):
                // com a deste computador, um backup antigo voltaria sem as regras do programa e sem quem as pusesse.
                if !pertence_ao_banco(&k)
                    || k.starts_with(sync::PREFIXO_ESTACAO_FISCAL)
                    || k.starts_with(sync::PREFIXO_PISO_CONFIRMADO)
                {
                    locais.push((k, v));
                }
            }
        }
        crate::cadastros::sem_uso::relogio::preparar_restauracao(conn, &mut locais)?;
        let pares: Vec<(String, String, String)> = {
            let mut c = conn.prepare("SELECT dispositivo, nome, endereco FROM sync_par")?;
            let l = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?;
            l.collect::<Result<_, _>>()?
        };
        // Os caminhos até os outros caixas também são deste computador, não do backup.
        let caminhos: Vec<(String, String, i64, i64)> = {
            let mut c = conn.prepare("SELECT endereco, dispositivo, digitado, visto_ms FROM sync_endereco")?;
            let l = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?;
            l.collect::<Result<_, _>>()?
        };
        let seq: i64 = conn
            .query_row("SELECT seq FROM sqlite_sequence WHERE name = 'alteracao'", [], |l| l.get(0))
            .optional()?
            .unwrap_or(0);
        // M2 da revisão intermediária: a linha-raiz ilegível não impede a restauração.
        let loja = crate::loja::id(conn).unwrap_or_default();
        let registro_beta = crate::troca::protocolo4::guardado::linhas_do_registro(conn)?;
        Ok(Pendente {
            locais,
            pares,
            caminhos,
            seq,
            loja,
            troca: String::new(),
            auditoria: None,
            copia_quando: String::new(),
            copia_dispositivo: String::new(),
            arquivo: String::new(),
            nuvem: false,
            antes: String::new(),
            registro_beta,
        })
    }

    /// Depois de uma queda: o banco chegou a ser trocado (a marca de dentro
    /// dele é a desta restauração)? None = marca de uma versão antiga (não
    /// dá para saber).
    fn banco_trocado(&self, conn: &Connection) -> Resultado<Option<bool>> {
        if self.troca.is_empty() {
            return Ok(None);
        }
        Ok(Some(config::ler(conn, CHAVE_DA_TROCA)?.as_deref() == Some(self.troca.as_str())))
    }

    /// Grava a marca e garante que chegou ao disco antes de seguir.
    fn gravar(&self, marca: &Path) -> Resultado<()> {
        // 010 (T024a, ponto p): a marca é gravada antes de trocar o banco: nada foi mudado.
        let erro = |e: std::io::Error| erro_de_disco(Onde::Restauracao, e);
        // Parecer 114, M-1 (T023): a marca nasce inteira ou não nasce. Ela é escrita ao lado, com outro nome, e só
        // então renomeada: um erro no meio (disco cheio) não deixa uma marca pela metade, que pararia a troca de
        // dados até a próxima abertura e acenderia lá o aviso de uma restauração que nem começou.
        let provisoria = marca_provisoria(marca);
        let r = (|| -> Resultado<()> {
            let mut f = std::fs::File::create(&provisoria).map_err(erro)?;
            crate::arquivos::so_do_usuario(&provisoria, "restauração");
            f.write_all(serde_json::to_string(self)?.as_bytes()).map_err(erro)?;
            #[cfg(test)]
            if queda_de_teste::agora("gravar_a_marca") {
                return Err(queda_de_teste::erro());
            }
            f.sync_all().map_err(erro)?;
            drop(f);
            std::fs::rename(&provisoria, marca).map_err(erro)
        })();
        if r.is_err() {
            let _ = std::fs::remove_file(&provisoria);
        }
        r?;
        // A marca tem de existir no disco antes de o banco ser trocado.
        if let Some(pasta) = marca.parent() {
            sincronizar_pasta(pasta);
        }
        Ok(())
    }

    /// Põe de volta o que é deste computador (depois de trocar o banco).
    fn aplicar(&self, conn: &mut Connection) -> Resultado<()> {
        let tx = conn.transaction()?;
        // RC2-5: o banco que entrou já é da 5.2 (tem as marcas
        // sync_inicio:<tabela>)? Então o índice dele já está certo. Lido antes
        // de mexer na configuração.
        let ja_da_5_2 = sync::tem_as_marcas_da_5_2(&tx)?;
        tx.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", [])?;
        // A mesma regra vale para as duas pontas, inclusive na retomada de uma
        // restauração interrompida por uma versão anterior.
        let da_copia = tx
            .prepare("SELECT chave, valor FROM config")?
            .query_map([], |l| Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<std::collections::HashMap<_, _>>>()?;
        for k in da_copia.keys() {
            if !pertence_ao_banco(k) && !contador_da_serie(k) {
                tx.execute("DELETE FROM config WHERE chave = ?1", [k])?;
            }
        }
        tx.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", [])?;
        for (k, v) in &self.locais {
            if k.starts_with(sync::PREFIXO_ESTACAO_FISCAL) {
                if crate::nota_fiscal::manter_reserva_atual(v, da_copia.get(k).map(String::as_str)) {
                    config::gravar(&tx, k, v)?;
                }
                continue;
            }
            if k.starts_with(sync::PREFIXO_PISO_CONFIRMADO) && !da_copia.contains_key(k) {
                config::gravar(&tx, k, v)?;
                continue;
            }
            if pertence_ao_banco(k) {
                continue;
            }
            let anterior = da_copia.get(k).map(String::as_str).unwrap_or_default();
            if contador_da_serie(k) {
                let numero = |s: &str| s.trim().parse::<i64>().unwrap_or(0);
                let maior = numero(v).max(numero(anterior));
                config::gravar(&tx, k, &maior.to_string())?;
            } else if k.starts_with("fiscal_numeros_livres:") {
                let comuns = numeros_livres(v)
                    .intersection(&numeros_livres(anterior))
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                config::gravar(&tx, k, &comuns)?;
            } else {
                config::gravar(&tx, k, v)?;
            }
        }
        // Recebe tudo de novo dos outros caixas (fica com o mais novo de cada registro).
        tx.execute("DELETE FROM sync_par", [])?;
        for (d, n, e) in &self.pares {
            tx.execute(
                "INSERT INTO sync_par (dispositivo, nome, endereco, cursor) VALUES (?1, ?2, ?3, 0)",
                params![d, n, e],
            )?;
        }
        // T009 (E5) e 010 (T005 P6): o registro de antes volta por cima do do backup (junta, nunca tira: a retirada
        // feita depois do backup continua valendo), e os convites que vieram no backup perdem o segredo (não voltam a
        // valer).
        // 010 (T016, parecer 52, M-3): antes de juntar, as saídas forjadas da cópia saem, e a linha deste computador vence
        // a da cópia com o mesmo resumo e outro conteúdo.
        crate::troca::protocolo4::guardado::limpar_saidas(&tx)?;
        crate::troca::protocolo4::guardado::preferir_as_saidas_deste(&tx, &self.registro_beta)?;
        crate::troca::protocolo4::guardado::juntar_linhas(&tx, &self.registro_beta)?;
        // 010 (T016; desenho A §6.2, M-7): depois de juntar, só as 3 menores saídas de cada tipo que conferem ficam.
        crate::troca::protocolo4::guardado::limpar_saidas(&tx)?;
        // 010 (T020, P3; §10.3, M-7): e só o item `livres` escolhido entre os que conferem.
        crate::troca::protocolo4::guardado::limpar_livres_apos_juncao(&tx, &self.registro_beta)?;
        // 010 (T018; desenho A §8.2): o passo único depois da junção (a `usuario` da cópia fica igual ao estado das
        // contas: a linha mexida não fica gerente sem conta, e a de gerente fica com o marcador).
        if let Some(estado) = crate::troca::protocolo4::acao::estado_em_memoria(&tx)? {
            crate::cadastros::sem_uso::relogio::proteger_recuo(&tx)?;
            crate::troca::protocolo4::guardado::refazer_usuarios(&tx, &estado)?;
        }
        crate::troca::protocolo4::cofre::apagar_segredos_de_convites(&tx)?;
        tx.execute("DELETE FROM sync_endereco", [])?;
        for (e, d, digitado, visto) in &self.caminhos {
            tx.execute(
                "INSERT INTO sync_endereco (endereco, dispositivo, digitado, visto_ms) VALUES (?1, ?2, ?3, ?4)",
                params![e, d, digitado, visto],
            )?;
        }
        // A numeração das alterações deste caixa continua de onde estava; este
        // caixa recomeça do zero com os outros e ganha geração nova (os outros
        // também recomeçam com ele).
        sync::depois_de_restaurar(&tx, self.seq)?;
        // N-I1: o banco que entrou pode ser de antes da 5.2, com o índice da
        // peça velho (D01). Refaz aqui os derivados de todas as linhas (só
        // colunas que não viajam: nada vai para os outros caixas).
        // RC2-5: só quando o banco que entrou não é da 5.2, e uma vez só: se
        // depois de pôr de volta a configuração deste caixa a marca continua
        // faltando (D-I2), a abertura seguinte registra as linhas e não refaz
        // os derivados de novo (sync::DERIVADOS_REFEITOS).
        tx.execute("DELETE FROM config WHERE chave = ?1", [sync::DERIVADOS_REFEITOS])?;
        if !ja_da_5_2 {
            sync::refazer_todos_os_derivados(&tx)?;
            if !sync::tem_as_marcas_da_5_2(&tx)? {
                config::gravar(&tx, sync::DERIVADOS_REFEITOS, &tempo::agora())?;
            }
        }
        // M-04: o registro de quem restaurou, junto (depois da numeração das
        // alterações ter voltado: o registro vai para os outros caixas).
        if let Some((usuario, quando)) = &self.auditoria {
            let dispositivo = config::ler(&tx, "dispositivo_id")?.unwrap_or_default();
            crate::auditoria::registrar(&tx, &dispositivo, Some(usuario), "backup.restaurar", "config", quando, &[])?;
        }
        // QT-1b: o "programa aberto" e as operações em curso da hora do backup não valem para este banco.
        crate::operacoes::depois_de_restaurar(&tx)?;
        // E7-8 (ES-2 (a), decisão do proprietário de 26/11/2026): a gaveta deste caixa que estava aberta na cópia volta
        // aberta (nada é fechado sozinho), com o aviso para conferir o dinheiro e fechar. A marca é local (não viaja) e
        // o aviso some quando a sessão é fechada.
        let dispositivo = config::ler(&tx, "dispositivo_id")?.unwrap_or_default();
        let abertas: Vec<String> = tx
            .prepare("SELECT id FROM caixa_sessao WHERE fechado_em IS NULL AND dispositivo = ?1")?
            .query_map([&dispositivo], |l| l.get(0))?
            .collect::<Result<_, _>>()?;
        // M2 da R1 da 008: a cópia veio de OUTRO computador (a loja reinstalada): a gaveta dele que estava aberta na
        // cópia não é deste caixa e não fecha aqui; o Início avisa por 3 dias para contar o dinheiro dela. As gavetas
        // dos outros caixas da loja (que continuam funcionando) não entram.
        let de_outro: Vec<String> = if !self.copia_dispositivo.is_empty() && self.copia_dispositivo != dispositivo {
            tx.prepare("SELECT id FROM caixa_sessao WHERE fechado_em IS NULL AND dispositivo = ?1")?
                .query_map([&self.copia_dispositivo], |l| l.get(0))?
                .collect::<Result<_, _>>()?
        } else {
            Vec::new()
        };
        if abertas.is_empty() && de_outro.is_empty() {
            tx.execute("DELETE FROM config WHERE chave = ?1", [GAVETA_DA_RESTAURACAO])?;
        } else {
            config::gravar(
                &tx,
                GAVETA_DA_RESTAURACAO,
                &json!({
                    "sessoes": abertas,
                    "deOutro": de_outro,
                    "copia": self.copia_quando,
                    "quando": tempo::agora(),
                })
                .to_string(),
            )?;
        }
        // M6 da R1 da 008: uma restauração que termina resolve a interrompida de antes (o aviso e os botões saem).
        tx.execute("DELETE FROM config WHERE chave = ?1", [RESTAURACAO_INTERROMPIDA])?;
        tx.commit()?;
        Ok(())
    }
}

/// M3 da R1 da 008: a lista de permissão do caminho na nuvem (o que a lista da tela mostra): o nome de uma cópia de
/// antes, na raiz; ou `<loja>/<caixa>/diarias/<nome>`, com a loja SENDO esta (sem identidade da loja, só a raiz). Os
/// identificadores só com letras, números e "-"; nada de `..`, de "/" sobrando ou de outras pastas.
fn caminho_na_nuvem_permitido(conn: &Connection, arquivo: &str) -> Resultado<bool> {
    let partes: Vec<&str> = arquivo.split('/').collect();
    let id_ok = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    Ok(match partes.as_slice() {
        [nome] => ler_nome(nome).is_some(),
        [loja, caixa, "diarias", nome] => {
            let esta = crate::loja::id(conn)?;
            !esta.is_empty() && *loja == esta && id_ok(caixa) && ler_nome(nome).is_some()
        }
        _ => false,
    })
}

/// Ao abrir o banco: uma restauração que caiu no meio (D-08) termina agora.
/// Devolve se havia uma pela metade.
pub fn terminar_restauracao_pela_metade(conn: &mut Connection, caminho_db: &Path) -> Resultado<bool> {
    let marca = marca_da_restauracao(caminho_db);
    // Parecer 114, M-1 (T023): a marca provisória que sobrou de uma queda no meio da escrita não diz nada.
    let _ = std::fs::remove_file(marca_provisoria(&marca));
    let Ok(texto) = std::fs::read_to_string(&marca) else { return Ok(false) };
    // E7-9 (ES-3 (a), decisão do proprietário de 26/11/2026): a loja nunca abre pela metade (o D-08 termina, ou nada foi
    // trocado), e o Início avisa (`RESTAURACAO_INTERROMPIDA`). `terminou_agora`: o Rustinho terminou a restauração nesta
    // abertura. Nos outros casos (nada trocado, ou já tinha terminado antes de a marca sair) o texto é o neutro.
    let mut terminou_agora = false;
    let lida = serde_json::from_str::<Pendente>(&texto).ok();
    match serde_json::from_str::<Pendente>(&texto) {
        // 0.9.18: a marca de dentro do banco não é a desta restauração — ou
        // ele não chegou a ser trocado (o banco é o de antes, inteiro), ou a
        // restauração já tinha terminado (a marca de dentro sai ao terminar,
        // na mesma transação). Nos dois casos não há nada a terminar: antes,
        // o banco de antes "terminava" uma restauração que não houve (a troca
        // de dados recomeçava do zero e a faixa de códigos deste caixa era
        // abandonada).
        Ok(p) if p.banco_trocado(conn)? == Some(false) => crate::registro::anotar(
            "restauração interrompida: o banco não chegou a ser trocado (ou ela já tinha terminado); nada a terminar",
        ),
        Ok(p) => {
            sync::criar_gatilhos(conn)?;
            p.aplicar(conn)?;
            terminou_agora = true;
            crate::registro::anotar("restauração interrompida: terminada ao abrir");
        }
        // Marca estragada (caiu enquanto ela era gravada): o banco ainda não
        // tinha sido trocado, então não há o que terminar.
        Err(_) => crate::registro::anotar("restauração interrompida antes de começar: nada a terminar"),
    }
    config::gravar(
        conn,
        RESTAURACAO_INTERROMPIDA,
        &json!({
            "terminouAgora": terminou_agora,
            "quando": tempo::agora(),
            "arquivo": lida.as_ref().map(|p| p.arquivo.clone()).unwrap_or_default(),
            "nuvem": lida.as_ref().is_some_and(|p| p.nuvem),
            "copia": lida.as_ref().map(|p| p.copia_quando.clone()).unwrap_or_default(),
            "antes": lida.as_ref().map(|p| p.antes.clone()).unwrap_or_default(),
        })
        .to_string(),
    )?;
    let _ = std::fs::remove_file(&marca);
    Ok(true)
}

/// M6 da R1 da 008 (ES-3 (a)): os dois caminhos depois de uma restauração interrompida (até 3 dias), no formato das
/// cópias da lista (a tela confirma e pede a senha de um gerente como em qualquer restauração):
/// - "tentar": a mesma cópia de novo;
/// - "voltar": a cópia de antes, feita por segurança no começo da restauração.
/// Cada um só aparece se o arquivo existe (a cópia da nuvem, pelo nome).
fn restauracao_interrompida(conn: &Connection) -> Resultado<Value> {
    let Some(marca) = config::ler(conn, RESTAURACAO_INTERROMPIDA)? else { return Ok(Value::Null) };
    let v: Value = serde_json::from_str(&marca).unwrap_or_default();
    let quando = v["quando"].as_str().unwrap_or("");
    let recente: bool = conn
        .query_row("SELECT julianday('now') - julianday(?1) <= 3", [quando], |l| l.get::<_, Option<bool>>(0))?
        .unwrap_or(false);
    if !recente {
        return Ok(Value::Null);
    }
    let hora = |iso: &str| -> String {
        conn.query_row("SELECT strftime('%d/%m/%Y às %H:%M', ?1, 'localtime')", [iso], |l| {
            l.get::<_, Option<String>>(0)
        })
        .ok()
        .flatten()
        .unwrap_or_default()
    };
    let arquivo = v["arquivo"].as_str().unwrap_or("");
    let nuvem = v["nuvem"].as_bool().unwrap_or(false);
    // B4 da R3: a cópia que veio do Drive não pode ser tentada de novo sem o Drive nesta versão.
    let tentar = if arquivo.is_empty() || (nuvem && !drive_disponivel()) || (!nuvem && !Path::new(arquivo).is_file()) {
        Value::Null
    } else if nuvem {
        json!({ "nuvem": true, "nome": arquivo, "caminho": "", "quando": hora(v["copia"].as_str().unwrap_or("")) })
    } else {
        json!({ "nuvem": false, "nome": "", "caminho": arquivo, "quando": hora(v["copia"].as_str().unwrap_or("")) })
    };
    // M1 da R2 da 008: "Voltar aos dados de antes" só quando o banco FOI trocado (a restauração terminou ao abrir).
    // Sem troca, os dados de agora já são os de antes, e voltar à cópia do começo desfaria o que foi feito depois da
    // queda. A hora é a da cópia de antes (o nome dela), e não a da reabertura.
    let terminou = v["terminouAgora"].as_bool().unwrap_or(false);
    let antes = v["antes"].as_str().unwrap_or("");
    let voltar = match Path::new(antes).file_name().and_then(|n| ler_nome(&n.to_string_lossy())) {
        Some(b) if terminou && Path::new(antes).is_file() => {
            json!({ "nuvem": false, "nome": "", "caminho": antes, "quando": quando_de(&b) })
        }
        _ => Value::Null,
    };
    Ok(json!({ "terminouAgora": v["terminouAgora"].as_bool().unwrap_or(false), "tentar": tentar, "voltar": voltar }))
}

/// Resumo para a tela.
pub fn resumo(conn: &Connection, caminho_db: Option<&Path>, com_drive: bool) -> Resultado<Value> {
    let a = ajustes(conn, caminho_db)?;
    let s = situacao(conn)?;
    let (rclone_ok, drive) =
        // B5 da R3: sem o Drive nesta versão, nem o `rclone version` roda.
        if com_drive && drive_disponivel() { (rclone_instalado(), a.nuvem && drive_conectado()) } else { (false, false) };
    // A2 da R1 da 008: a credencial venceu (na cópia do dia ou no cofre): a tela oferece "Reconectar".
    let lote_erro = config::ler(conn, cofre::LOTE_ERRO)?.unwrap_or_default();
    let reconectar = drive && (credencial_vencida(&s.nuvem_erro) || credencial_vencida(&lote_erro));
    let interrompida = restauracao_interrompida(conn)?;
    Ok(json!({
        "interrompida": interrompida,
        "limpezaSuspensa": limpeza_suspensa(conn)?,
        "pausaLimpeza": config::ler(conn, PAUSA_LIMPEZA)?.unwrap_or_default(),
        "pasta": a.pasta.display().to_string(),
        "pastaPadrao": pasta_padrao(caminho_db).display().to_string(),
        "dias": a.dias.to_string(),
        "hora": a.hora,
        "temSenha": a.publica.is_some(),
        "nuvem": a.nuvem,
        "rclone": rclone_ok,
        "drive": drive,
        // DRV-BETA: a tela informa que o Google Drive está indisponível nesta Beta.
        "driveNaVersao": drive_disponivel(),
        "situacao": s,
        "ocupado": ocupado(),
        "fazendo": fazendo(),
        "lista": listar(&a.pasta),
        "sincronizacao": sync::ajustes(conn)?.ligado,
        // E7-4: a proteção deste computador (nunca "em dia" sem prova).
        "protecao": cofre::protecao(conn)?,
        "loteErro": lote_erro,
        "reconectar": reconectar,
    }))
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;

    pub(crate) fn restaurar_contas_em_memoria(antes: &Connection, copia: &mut Connection) {
        Pendente::ler(antes).unwrap().aplicar(copia).unwrap();
    }

    /// O pen drive em NTFS e a pasta de rede não aceitam o `renameat2` sem substituir: a cópia entra do outro jeito, e nunca por
    /// cima de um arquivo que já existe.
    #[cfg(target_os = "linux")]
    #[test]
    fn disco_sem_renameat2_recebe_a_copia_sem_substituir() {
        let pasta = pasta_teste("sem-renameat2");
        let (de, para) = (pasta.join("copia.parcial"), pasta.join("copia.rbk"));
        std::fs::write(&de, "nova").unwrap();
        mover_por_ligacao(&de, &para).unwrap();
        assert!(!de.exists());
        std::fs::write(&de, "outra").unwrap();
        let erro = mover_por_ligacao(&de, &para).unwrap_err();
        assert_eq!(erro.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!((std::fs::read(&de).unwrap(), std::fs::read(&para).unwrap()), (b"outra".to_vec(), b"nova".to_vec()));
        // Nem ligações: a pasta de destino não existe para `hard_link`, e o erro do disco aparece em vez de sumir.
        assert!(mover_por_ligacao(&de, &pasta.join("nao-existe/copia.rbk")).is_err() && de.exists());
    }

    /// 010 (T024b, A10; AM-1): duas falhas iguais ao ler backups da mesma pasta anotam uma linha só: o registro leva a
    /// pasta do backup (estável), não o arquivo (que muda a cada tentativa e furava o limite).
    #[test]
    fn t024b_a10_desembrulhar_anota_a_pasta_uma_vez() {
        let _vez = um_por_vez();
        let pasta = pasta_teste("t024b-a10");
        let (a, b) = (pasta.join("nao-existe-a.rbk"), pasta.join("nao-existe-b.rbk"));
        let e = std::fs::File::open(&a).unwrap_err();
        let esperado = format!("backup: {}: {e}", Onde::Ler.para_o_registro(Some(pasta.as_path())));
        for arquivo in [&a, &b] {
            let mut saida = Vec::new();
            assert!(desembrulhar(arquivo, &mut saida, &Como::Chave([0u8; 32])).is_err());
        }
        assert_eq!(
            crate::registro::ler_teste_contagem(&esperado),
            1,
            "o registro não anotou a pasta uma vez: {esperado}"
        );
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T024b, A10b; AM-1): o mesmo no `embrulhar`. A temporária (`.rustinho-tmp-<id>`) muda a cada vez; o registro
    /// leva a pasta privada que a contém (P0 c).
    #[test]
    fn t024b_a10b_embrulhar_anota_a_pasta_privada_uma_vez() {
        let _vez = um_por_vez();
        let privada = pasta_teste("t024b-a10b");
        let origens =
            [privada.join(".rustinho-tmp-t024b-1").join("zip"), privada.join(".rustinho-tmp-t024b-2").join("zip")];
        let e = std::fs::File::open(&origens[0]).unwrap_err();
        let esperado = format!("backup: {}: {e}", Onde::Computador.para_o_registro(Some(privada.as_path())));
        assert!(esperado.contains("pasta deste computador ("), "{esperado}");
        for origem in &origens {
            let mut saida = Vec::new();
            assert!(embrulhar(origem, &mut saida, None, &[], None).is_err());
        }
        assert_eq!(
            crate::registro::ler_teste_contagem(&esperado),
            1,
            "o registro não anotou a pasta privada uma vez: {esperado}"
        );
        let _ = std::fs::remove_dir_all(&privada);
    }

    /// 010 (T024b, A11; AM-2): o disco cheio na restauração diz qual disco ("neste computador"); o do `Computador`
    /// fica como está.
    #[test]
    fn t024b_a11_disco_cheio_na_restauracao_diz_neste_computador() {
        let cheio = std::io::ErrorKind::StorageFull;
        assert_eq!(
            frase_de_disco(&Onde::Restauracao, cheio).to_string(),
            "Não deu para começar a restauração, e nada foi mudado: o disco está cheio. Libere espaço neste computador \
             e tente de novo."
        );
        assert_eq!(
            frase_de_disco(&Onde::Computador, cheio).to_string(),
            "Não deu para preparar a cópia neste computador: o disco está cheio. Libere espaço e tente de novo."
        );
    }

    /// 010 (T024b, B3; B-4 a): ao descomprimir o banco do backup, o disco cheio deste computador sai com a frase de
    /// disco (e não "estragado", que fazia a pessoa desistir de um backup bom); ler que falha continua "estragado"; o
    /// que deu certo conta os bytes.
    #[test]
    fn t024b_b3_descomprimir_separa_o_disco_do_backup_estragado() {
        struct Cheio;
        impl Write for Cheio {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::from(std::io::ErrorKind::StorageFull))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        struct Quebrado;
        impl Read for Quebrado {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "deflate"))
            }
        }
        let e = copiar_do_zip(&mut &b"banco"[..], &mut Cheio).unwrap_err().to_string();
        assert_eq!(
            e,
            "Não deu para preparar a cópia neste computador: o disco está cheio. Libere espaço e tente de novo."
        );
        let e = copiar_do_zip(&mut Quebrado, &mut Vec::new()).unwrap_err().to_string();
        assert_eq!(e, "O backup está estragado (falha ao descomprimir).");
        let mut saida = Vec::new();
        assert_eq!(copiar_do_zip(&mut &b"banco"[..], &mut saida).unwrap(), 5);
        assert_eq!(saida, b"banco");
    }

    /// C-M6 da R1: a restauração não preserva a versão do catálogo de regras deste computador (nem o aviso das
    /// puladas): fica a do banco que entra, e o catálogo se aplica de novo ao abrir se ele for de antes.
    #[test]
    fn r1_cm6_restauracao_nao_preserva_a_versao_do_catalogo() {
        let b = crate::banco::Banco::em_memoria().unwrap();
        crate::config::gravar(&b.conn, crate::fiscal::CHAVE_PULADAS, "RS CEST 16 (x): a loja já tem regra própria")
            .unwrap();
        let p = Pendente::ler(&b.conn).unwrap();
        let chaves: Vec<&str> = p.locais.iter().map(|(k, _)| k.as_str()).collect();
        assert!(chaves.contains(&"dispositivo_id"), "o resto do que é deste computador continua preservado");
        assert!(!chaves.contains(&crate::fiscal::CHAVE_CATALOGO), "{chaves:?}");
        assert!(!chaves.contains(&crate::fiscal::CHAVE_PULADAS), "{chaves:?}");
    }
    use crate::banco::{self, Banco};

    /// Restaurar usa a vez única do backup: um teste desses de cada vez.
    pub(super) static UM_POR_VEZ: Mutex<()> = Mutex::new(());

    /// A mesma vez, para os testes de outros módulos que restauram ou mexem
    /// nas variáveis do rclone.
    /// Cada teste começa com as variáveis do rclone limpas: um teste que parou no meio (sem chegar ao `remove_var`)
    /// não deixa o seguinte achar que o rclone não está instalado e pular como aprovado (achado em 27/11/2026).
    pub(crate) fn um_por_vez() -> std::sync::MutexGuard<'static, ()> {
        let trava = UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("RUSTINHO_RCLONE");
        std::env::remove_var("RUSTINHO_REMOTO");
        trava
    }

    /// Uma variável de ambiente só durante o teste: volta ao valor de antes ao sair, **mesmo se o teste falhar**. Antes,
    /// um teste que parava no meio deixava o `RUSTINHO_RCLONE` apontando para um rclone falso, e os testes seguintes
    /// achavam que o rclone não estava instalado, pulavam e contavam como aprovados (27/11/2026).
    pub(crate) struct Ambiente {
        nome: &'static str,
        antes: Option<std::ffi::OsString>,
    }

    pub(crate) fn ambiente(nome: &'static str, valor: impl AsRef<std::ffi::OsStr>) -> Ambiente {
        let antes = std::env::var_os(nome);
        std::env::set_var(nome, valor);
        Ambiente { nome, antes }
    }

    impl Drop for Ambiente {
        fn drop(&mut self) {
            match &self.antes {
                Some(v) => std::env::set_var(self.nome, v),
                None => std::env::remove_var(self.nome),
            }
        }
    }

    /// Os testes que precisam do rclone pulam sem ele, salvo com `RUSTINHO_EXIGIR_RCLONE` (a CI), em que reprovam.
    /// Antes, na CI sem o rclone, todos esses testes pulavam e contavam como aprovados (27/11/2026).
    pub(crate) fn rclone_para_teste() -> bool {
        if rclone_instalado() {
            return true;
        }
        assert!(
            std::env::var_os("RUSTINHO_EXIGIR_RCLONE").is_none(),
            "o rclone é exigido (RUSTINHO_EXIGIR_RCLONE) e não está instalado"
        );
        false
    }

    /// B4 da R3 da 008: sem o Drive nesta versão, uma restauração interrompida que vinha do Drive não oferece "Tentar de
    /// novo" (o botão seria recusado).
    #[test]
    fn b4_r3_sem_drive_nao_oferece_tentar_a_copia_da_nuvem() {
        let _trava = um_por_vez();
        let _sem_drive = SemDrive::agora();
        let b = crate::banco::Banco::em_memoria().unwrap();
        let marca = |nuvem: bool| {
            config::gravar(
                &b.conn,
                RESTAURACAO_INTERROMPIDA,
                &json!({ "terminouAgora": false, "quando": tempo::agora(), "nuvem": nuvem,
                         "arquivo": "loja/caixa/diarias/rustinho-20261126-100000-caixa1.rbk", "copia": "", "antes": "" })
                .to_string(),
            )
            .unwrap();
        };
        marca(true);
        assert_eq!(restauracao_interrompida(&b.conn).unwrap()["tentar"], Value::Null);
    }

    /// 27/11/2026: (a) cada teste começa com as variáveis do rclone limpas, mesmo que o anterior tenha parado no meio;
    /// (b) com `RUSTINHO_EXIGIR_RCLONE`, a falta do rclone reprova em vez de pular.
    #[test]
    fn testes_comecam_limpos_e_a_ci_exige_o_rclone() {
        {
            let _trava = um_por_vez();
            // Um teste "para no meio" com o rclone falso apontado.
            std::env::set_var("RUSTINHO_RCLONE", "/nao/existe/rclone");
        }
        let _trava = um_por_vez();
        assert!(std::env::var_os("RUSTINHO_RCLONE").is_none(), "o próximo teste começa sem o rclone falso");
        let _falso = ambiente("RUSTINHO_RCLONE", "/nao/existe/rclone");
        let _exige = ambiente("RUSTINHO_EXIGIR_RCLONE", "1");
        assert!(std::panic::catch_unwind(rclone_para_teste).is_err(), "sem o rclone, com a exigência, reprova");
    }

    /// DRV-BETA: o Drive desligado, como no programa, só durante o teste (volta a ligar ao sair, mesmo com falha).
    pub(crate) struct SemDrive;

    impl SemDrive {
        pub(crate) fn agora() -> SemDrive {
            DRIVE_NOS_TESTES.store(false, Ordering::SeqCst);
            SemDrive
        }
    }

    impl Drop for SemDrive {
        fn drop(&mut self) {
            DRIVE_NOS_TESTES.store(true, Ordering::SeqCst);
        }
    }

    pub(super) fn pasta_teste(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("rustinho-teste-backup-{nome}-{}", tempo::novo_id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn nomes() {
        let b = ler_nome("rustinho-20261015-183005-caixa1.rbk").unwrap();
        assert_eq!(
            (b.dia.as_str(), b.hora.as_str(), b.caixa.as_str(), b.antes),
            ("20261015", "183005", "caixa1", false)
        );
        assert!(ler_nome("rustinho-20261015-183005-caixa1-antes.rbk").unwrap().antes);
        assert!(ler_nome("rustinho-2026101-183005-caixa1.rbk").is_none());
        assert!(ler_nome("foto.rbk").is_none());
        assert!(ler_nome("rustinho-20261015-183005-.rbk").is_none());
        assert_eq!(dia_menos("20261001", 1), "20260930");
        assert!(hora_valida("18:00") && !hora_valida("24:00") && !hora_valida("8:00"));
    }

    #[test]
    fn quais_apagar() {
        let n = |d: &str, h: &str, c: &str| format!("rustinho-{d}-{h}-{c}.rbk");
        let nomes = vec![
            n("20261015", "090000", "caixa1"),
            n("20261015", "180000", "caixa1"),
            n("20261015", "190000", "caixa1"),
            n("20261015", "200000", "caixa1"),
            n("20261014", "100000", "caixa1"),
            n("20261014", "180000", "caixa1"),
            n("20261001", "180000", "caixa1"),
            n("20260901", "180000", "caixa1"),
            n("20260901", "180000", "caixa2"),
            "outro-arquivo.txt".to_string(),
        ];
        let mut apagar = para_apagar(&nomes, "20261015", 30);
        apagar.sort();
        // Hoje: todos ficam. Dia 14: só o mais novo. Dia 01/09: passou de 30
        // dias. caixa2 tem uma só cópia: fica (as 3 mais novas sempre ficam).
        assert_eq!(apagar, vec![n("20260901", "180000", "caixa1"), n("20261014", "100000", "caixa1")]);
    }

    /// T082 (AUD-A-3 = OPUS-A-9 da auditoria da 0.9.18-dev.3.3.3): a cópia de antes de restaurar entrava na regra
    /// "uma por dia" e ia embora no dia seguinte (o backup do fim do dia, já do banco restaurado, era o mais novo
    /// do dia); com ela ia o trabalho de antes de uma restauração errada. Agora ela fica os `dias` da retenção.
    #[test]
    fn a_copia_de_antes_de_restaurar_fica_os_dias_da_retencao() {
        let nomes = vec![
            "rustinho-20261015-100500-caixa1-antes.rbk".to_string(),
            "rustinho-20261015-180000-caixa1.rbk".to_string(),
            "rustinho-20261015-193000-caixa1.rbk".to_string(),
            "rustinho-20261016-180000-caixa1.rbk".to_string(),
        ];
        let apagar = para_apagar(&nomes, "20261016", 30);
        assert!(!apagar.iter().any(|n| n.contains("-antes")), "a cópia de antes de restaurar foi apagada: {apagar:?}");
        // Passados os dias da retenção, ela sai.
        let apagar = para_apagar(&nomes, "20261201", 30);
        assert!(apagar.iter().any(|n| n.contains("-antes")), "{apagar:?}");
    }

    fn embrulhar_bytes(dados: &[u8], publica: Option<&[u8; 32]>, acessos: &[Vec<u8>]) -> (Vec<u8>, Option<[u8; 32]>) {
        let pasta = pasta_teste("embrulho");
        let origem = pasta.join("zip");
        std::fs::write(&origem, dados).unwrap();
        let mut saida = Vec::new();
        let k = embrulhar(&origem, &mut saida, publica, acessos, None).unwrap();
        let _ = std::fs::remove_dir_all(&pasta);
        (saida, k)
    }

    fn desembrulhar_bytes(bytes: &[u8], como: &Como) -> Resultado<Vec<u8>> {
        let pasta = pasta_teste("desembrulho");
        let arquivo = pasta.join("b.rbk");
        std::fs::write(&arquivo, bytes).unwrap();
        let mut saida = Vec::new();
        let r = desembrulhar(&arquivo, &mut saida, como).map(|_| saida);
        let _ = std::fs::remove_dir_all(&pasta);
        r
    }

    fn senha<'a>(s: &'a str, acessos: &'a [Vec<u8>]) -> Como<'a> {
        Como::Senha { senha: s, acessos, contas: &[] }
    }

    /// C-03: o arquivo abre com a senha de um gerente (pelo cadeado que vai
    /// junto ou pelo do caixa), nunca sem senha, e estrago é percebido.
    #[test]
    fn chave_da_loja_e_estrago() {
        let segredo = [5u8; 32];
        let publica = publica_de(&segredo);
        let cadeado_ana = trancar(&segredo, "senha-ana").unwrap();
        let cadeado_bia = trancar(&segredo, "senha-bia").unwrap();
        for tamanho in [20, PEDACO, PEDACO * 2 + 333] {
            let dados: Vec<u8> = (0..tamanho).map(|i| (i % 251) as u8).collect();
            let (com, k) = embrulhar_bytes(&dados, Some(&publica), std::slice::from_ref(&cadeado_ana));
            assert_eq!(tem_senha(&com), Some(true));
            assert_eq!(desembrulhar_bytes(&com, &Como::Chave(k.unwrap())).unwrap(), dados);
            // Pelo cadeado que veio no arquivo (computador novo).
            assert_eq!(desembrulhar_bytes(&com, &senha("senha-ana", &[])).unwrap(), dados);
            // Pelo cadeado de agora deste caixa (gerente novo ou senha nova).
            assert_eq!(
                desembrulhar_bytes(&com, &senha("senha-bia", std::slice::from_ref(&cadeado_bia))).unwrap(),
                dados
            );
            assert_eq!(desembrulhar_bytes(&com, &senha("senha-bia", &[])).unwrap_err().nome_do_campo(), Some("senha"));
            assert_eq!(desembrulhar_bytes(&com, &senha("", &[])).unwrap_err().nome_do_campo(), Some("senha"));
            let mut estragado = com.clone();
            let fim = estragado.len() - 3;
            estragado[fim] ^= 1;
            assert!(desembrulhar_bytes(&estragado, &senha("senha-ana", &[])).is_err());
            if tamanho > PEDACO {
                let cortado = &com[..9 + 72 + ACESSO + PEDACO + 16];
                assert!(desembrulhar_bytes(cortado, &senha("senha-ana", &[])).is_err());
            }
        }
        // O segredo nunca está no arquivo.
        let (com, _) = embrulhar_bytes(b"PK x", Some(&publica), std::slice::from_ref(&cadeado_ana));
        assert!(!com.windows(32).any(|w| w == segredo));
        // Sem chave da loja: cópia simples.
        let (sem, k) = embrulhar_bytes(b"PK conteudo", None, &[]);
        assert!(k.is_none());
        assert_eq!(desembrulhar_bytes(&sem, &senha("", &[])).unwrap(), b"PK conteudo");
        assert!(desembrulhar_bytes(b"nada a ver", &senha("", &[])).is_err());
    }

    /// Um backup (formato sem senha: magia + 0 + zip) com um "banco" de
    /// `tamanho` bytes dentro, gravado em `pasta`.
    fn backup_com_banco_de(pasta: &Path, tamanho: usize, mentir_tamanho: Option<u32>) -> PathBuf {
        empacotar_banco_do_teste(pasta, &vec![7u8; tamanho], mentir_tamanho)
    }

    fn empacotar_banco_do_teste(pasta: &Path, bytes: &[u8], mentir_tamanho: Option<u32>) -> PathBuf {
        use std::io::Write as _;
        let mut zip_bytes = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut zip_bytes);
            let opcoes = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            z.start_file("rustinho.db", opcoes).unwrap();
            z.write_all(bytes).unwrap();
            z.finish().unwrap();
        }
        let mut zip_bytes = zip_bytes.into_inner();
        if let Some(falso) = mentir_tamanho {
            // O tamanho "descomprimido" escrito na lista do zip passa a mentir.
            let pos = zip_bytes.windows(4).position(|w| w == b"PK\x01\x02").expect("diretório central");
            zip_bytes[pos + 24..pos + 28].copy_from_slice(&falso.to_le_bytes());
        }
        let mut arquivo = MAGICA.to_vec();
        arquivo.push(0);
        arquivo.extend(zip_bytes);
        let caminho = pasta.join("grande.rbk");
        std::fs::write(&caminho, arquivo).unwrap();
        caminho
    }

    #[test]
    fn a3_marca_anterior_continua_so_para_suporte() {
        let _vez = um_por_vez();
        let (pasta, db, b, _, _) = loja_com_gtin("a3-marca");
        drop(b);
        // Simular duas leituras diferentes do mesmo caminho em uma pasta só deste teste.
        let original = std::fs::read(&db).unwrap();
        crate::testes_modo_seguro::estragar_lista_livre(&db);
        assert!(estrutura::conferir_arquivo(&db, false).is_some());
        std::fs::write(&db, original).unwrap();
        let c = abrir_conexao(&db).unwrap();
        estrutura::conferir_integridade(&c).unwrap();
        let manual = fazer_com(&c, &db, false);
        let anterior = fazer_com(&c, &db, true).unwrap();
        assert!(estrutura::defeito(&db).is_some());
        assert!(manual.is_err(), "a origem ainda está marcada com defeito");
        assert!(anterior.arquivo.contains("rustinho-defeito-"));
        assert!(listar(&pasta.join("backups")).is_empty());
        assert_eq!(config::ler(&c, "backup_seq_das_copias").unwrap(), None);
    }

    #[test]
    fn a3_copia_de_suporte_renomeada_nao_pode_substituir_a_loja() {
        let _vez = um_por_vez();
        let pasta = pasta_teste("a3-escolha-manual");
        let (db, b, _, _) = beta_loja(&pasta, "loja");
        drop(b);
        let original = std::fs::read(&db).unwrap();
        crate::testes_modo_seguro::estragar_lista_livre(&db);
        assert!(estrutura::conferir_arquivo(&db, false).is_some());
        std::fs::write(&db, original).unwrap();
        let mut c = abrir_conexao(&db).unwrap();
        let suporte = fazer_com(&c, &db, true).unwrap();
        let manual = pasta.join("selecionada.rbk");
        std::fs::copy(&suporte.arquivo, &manual).unwrap();
        config::gravar(&c, "loja_nome", "Nome posterior").unwrap();
        let conferir_manual = conferir(&c, &manual, "1111");
        let tentativa = restaurar(&mut c, Some(&db), &manual.display().to_string(), false, "1111");
        assert_eq!(config::ler(&c, "loja_nome").unwrap().as_deref(), Some("Nome posterior"));
        for resultado in [conferir_manual, tentativa] {
            assert!(resultado.unwrap_err().to_string().contains("suporte"));
        }
    }

    #[test]
    fn a3_releitura_falhou_nao_fica_no_catalogo_nem_conta_como_protecao() {
        let _vez = um_por_vez();
        let (pasta, db, b, _, _) = loja_com_gtin("a3-releitura");
        let dir = pasta.join("backups");
        let antigo = fazer(&db, false).unwrap();
        let conteudo = std::fs::read(&antigo.arquivo).unwrap();
        let mapa = config::ler(&b.conn, "backup_seq_das_copias").unwrap();
        assert!(mapa.is_some());
        config::gravar(&b.conn, "caixa_nome", "Outro nome").unwrap();
        queda_de_teste::ETAPA.with(|e| e.set("backup_na_conferencia"));
        let tentativa = fazer(&db, false);
        queda_de_teste::ETAPA.with(|e| e.set(""));
        assert!(tentativa.is_err());
        assert_eq!(listar(&dir).len(), 1);
        assert_eq!(std::fs::read(&antigo.arquivo).unwrap(), conteudo);
        assert_eq!(config::ler(&b.conn, "backup_seq_das_copias").unwrap(), mapa);
        assert_eq!(queda_de_teste::PARCIAL_NA_CONFERENCIA.with(|p| p.take()), Some(true));
        assert!(!std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == "parcial")));
    }

    #[test]
    fn a3_lista_livre_recusa_restauracao_inicial_e_na_loja() {
        use std::io::Write as _;
        let _vez = um_por_vez();
        let pasta = pasta_teste("a3-entrada");
        let (db, mut b, _, _) = beta_loja(&pasta, "origem");
        let cab = tipo4::montar(&b.conn).unwrap().unwrap();
        let foto = pasta.join("foto.db");
        b.conn.execute("VACUUM INTO ?1", [foto.display().to_string()]).unwrap();
        crate::testes_modo_seguro::estragar_lista_livre(&foto);
        let pacote = pasta.join("pacote.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&pacote).unwrap());
        zip.start_file("rustinho.db", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(&std::fs::read(&foto).unwrap()).unwrap();
        zip.finish().unwrap();
        let copia = pasta.join("teste.rbk");
        let mut saida = std::fs::File::create(&copia).unwrap();
        embrulhar(&pacote, &mut saida, None, &[], Some(&cab)).unwrap();
        drop(saida);
        let (vazio, mut novo) = beta_vazio(&pasta, "novo");
        for (caminho, destino) in [(&vazio, &mut novo), (&db, &mut b)] {
            config::gravar(&destino.conn, "loja_nome", "Destino conservado").unwrap();
            let disp = destino.dispositivo.clone();
            let erro =
                restaurar(&mut destino.conn, Some(caminho), &copia.display().to_string(), false, "1111").unwrap_err();
            assert_eq!(erro.to_string(), "O banco dentro do backup está estragado.");
            assert_eq!(config::ler(&destino.conn, "loja_nome").unwrap().as_deref(), Some("Destino conservado"));
            assert_eq!(config::ler(&destino.conn, "dispositivo_id").unwrap(), Some(disp));
        }
    }

    #[test]
    fn a3_lista_livre_dentro_da_copia() {
        let pasta = pasta_teste("lista-livre");
        let db = pasta.join("rustinho.db");
        drop(Banco::abrir(&db).unwrap());
        crate::testes_modo_seguro::estragar_lista_livre(&db);
        let arquivo = empacotar_banco_do_teste(&pasta, &std::fs::read(&db).unwrap(), None);
        let erro = conferir_com(&arquivo, &sem_senha(), &pasta).err().map(|e| e.to_string());
        assert_eq!(erro.as_deref(), Some("O banco dentro do backup está estragado."));
    }

    /// Arquivos SEM tranca (o banco ou o zip antes da criptografia) que
    /// sobraram em pastas temporárias do backup dentro de `pasta`.
    fn copias_sem_tranca(pasta: &Path) -> Vec<PathBuf> {
        let mut achados = Vec::new();
        for e in std::fs::read_dir(pasta).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with(".rustinho-tmp-") && e.path().is_dir() {
                for f in std::fs::read_dir(e.path()).into_iter().flatten().flatten() {
                    achados.push(f.path());
                }
            }
        }
        achados
    }

    /// F01 (dev.3.3, passo 2.3): o Rustinho cai no meio do backup (falta de
    /// luz: nada é arrumado). Na pasta de destino (pen drive, pasta
    /// sincronizada com a nuvem) não pode ficar cópia do banco sem tranca; a
    /// sobra fica na pasta privada do Rustinho (onde o próprio banco já está)
    /// e sai no backup seguinte.
    #[test]
    fn f01_queda_no_meio_do_backup_nao_deixa_copia_sem_tranca_no_destino() {
        let _trava = um_por_vez();
        let privada = pasta_teste("f01-privada");
        let destino = pasta_teste("f01-destino");
        let caminho = privada.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Loja Teste").unwrap();
        config::gravar(&b.conn, "caixa_nome", "Caixa 1").unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        let ajustes = AjustesEntrada { pasta: destino.display().to_string(), dias: "7".into(), hora: "18:00".into() };
        salvar_ajustes(&b.conn, Some(&caminho), &ajustes).unwrap();

        queda_de_teste::ETAPA.with(|e| e.set("backup_depois_do_zip"));
        let r = fazer(&caminho, false);
        queda_de_teste::ETAPA.with(|e| e.set(""));
        assert!(r.is_err(), "a queda simulada não aconteceu");
        let no_destino = copias_sem_tranca(&destino);
        assert!(no_destino.is_empty(), "cópia do banco SEM tranca ficou na pasta de destino: {no_destino:?}");
        assert!(!copias_sem_tranca(&privada).is_empty(), "a sobra da queda devia estar na pasta privada");

        // O backup seguinte apaga a sobra antiga e funciona.
        limites_de_teste::IDADE_DAS_SOBRAS.with(|c| c.set(Some(0)));
        let feito = fazer(&caminho, false);
        limites_de_teste::IDADE_DAS_SOBRAS.with(|c| c.set(None));
        let feito = feito.unwrap();
        assert!(PathBuf::from(&feito.arquivo).starts_with(&destino), "{}", feito.arquivo);
        assert!(copias_sem_tranca(&privada).is_empty(), "a sobra da queda não foi apagada");
        assert!(copias_sem_tranca(&destino).is_empty());
    }

    fn sem_senha() -> Como<'static> {
        Como::Senha { senha: "", acessos: &[], contas: &[] }
    }

    /// F-11: o banco dentro do backup que passa do limite é recusado, e o
    /// motivo é o limite (um banco do mesmo tamanho dentro do limite passa
    /// desta etapa e só falha adiante, por não ser um banco de verdade).
    #[test]
    fn f11_banco_dentro_do_backup_maior_que_o_limite_e_recusado() {
        let pasta = pasta_teste("f11-banco");
        let arquivo = backup_com_banco_de(&pasta, 5000, None);
        limites_de_teste::BANCO.with(|c| c.set(1000));
        let e = conferir_com(&arquivo, &sem_senha(), &std::env::temp_dir()).unwrap_err().to_string();
        assert!(e.contains("grande demais"), "{e}");
        // Controle: com o limite acima do tamanho, o erro é outro (não é banco).
        limites_de_teste::BANCO.with(|c| c.set(10_000));
        let e = conferir_com(&arquivo, &sem_senha(), &std::env::temp_dir()).unwrap_err().to_string();
        assert!(!e.contains("grande demais"), "o limite não deveria disparar: {e}");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// F-11: o tamanho escrito no zip pode mentir. O limite vale também ao
    /// descomprimir (o que foi copiado de fato), não só pelo que o zip diz.
    #[test]
    fn f11_zip_que_mente_o_tamanho_nao_passa_do_limite() {
        let pasta = pasta_teste("f11-mentira");
        let arquivo = backup_com_banco_de(&pasta, 5000, Some(100));
        limites_de_teste::BANCO.with(|c| c.set(1000));
        let e = conferir_com(&arquivo, &sem_senha(), &std::env::temp_dir()).unwrap_err().to_string();
        // O que importa: não grava 5000 bytes como se coubessem em 1000. Com a
        // `zip` 9 (R-07, C8), a própria biblioteca já recusa o tamanho que
        // mente ("estragado"); com a 2.4 era o limite daqui ("grande demais").
        // As duas recusas valem; aceitar o backup, não.
        assert!(e.contains("grande demais") || e.contains("estragado"), "{e}");
        let temp = std::fs::read_dir(&pasta).unwrap().filter_map(|x| x.ok()).count();
        assert_eq!(temp, 1, "a pasta temporária foi apagada (sobrou só o backup)");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn dad12_recusa_os_formatos_um_e_dois_antes_de_ler_o_corpo() {
        for tipo in [1, 2] {
            let mut cabeca = MAGICA.to_vec();
            cabeca.push(tipo);
            for como in [senha("", &[]), senha("teste", &[]), Como::Chave([0; 32])] {
                let erro = desembrulhar_bytes(&cabeca, &como).unwrap_err();
                assert_eq!(erro.nome_do_campo(), Some(estrutura::CAMPO_ANTES_DA_BETA), "tipo {tipo}, {erro}");
            }
        }
    }

    /// F-11: o formato antigo (lido inteiro na memória) acima do limite é
    /// recusado antes de ler o corpo.
    #[test]
    fn f11_formato_antigo_acima_do_limite_e_recusado_sem_ler_o_corpo() {
        let _antigas = estrutura::estruturas_antigas_neste_teste();
        let pasta = pasta_teste("f11-antigo");
        let mut b = MAGICA.to_vec();
        b.push(1);
        b.extend([3u8; 16]); // sal
        b.extend(vec![9u8; 4000]); // "corpo"
        let arquivo = pasta.join("antigo.rbk");
        std::fs::write(&arquivo, &b).unwrap();
        limites_de_teste::FORMATO_ANTIGO.with(|c| c.set(1000));
        let como = Como::Senha { senha: "qualquer", acessos: &[], contas: &[] };
        let e = conferir_com(&arquivo, &como, &std::env::temp_dir()).unwrap_err().to_string();
        assert!(e.contains("grande demais"), "{e}");
        // Controle: dentro do limite o erro é outro (senha errada/estragado).
        limites_de_teste::FORMATO_ANTIGO.with(|c| c.set(1_000_000));
        let e = conferir_com(&arquivo, &como, &std::env::temp_dir()).unwrap_err().to_string();
        assert!(!e.contains("grande demais"), "{e}");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Backups antigos (formato 2, da senha do backup) continuam abrindo com
    /// aquela senha.
    #[test]
    fn formato_antigo_abre_com_a_senha_de_entao() {
        let _antigas = estrutura::estruturas_antigas_neste_teste();
        let sal = [7u8; 16];
        let k = chave_da_senha("segredo1", &sal).unwrap();
        let comeco = [1u8; 7];
        let mut b = MAGICA.to_vec();
        b.push(2);
        b.extend(sal);
        b.extend(comeco);
        escrever_pedacos(&mut &b"PK antigo"[..], &mut b, &k, &comeco).unwrap();
        assert_eq!(desembrulhar_bytes(&b, &senha("segredo1", &[])).unwrap(), b"PK antigo");
        assert_eq!(desembrulhar_bytes(&b, &senha("errada", &[])).unwrap_err().nome_do_campo(), Some("senha"));
        assert_eq!(desembrulhar_bytes(&b, &senha("", &[])).unwrap_err().nome_do_campo(), Some("senha"));
    }

    /// A chave antiga (guardada em claro) sai do banco ao abrir.
    #[test]
    fn chave_antiga_sai_do_banco() {
        let b = Banco::em_memoria().unwrap();
        config::gravar(&b.conn, "backup_senha", "segredo1").unwrap();
        config::gravar(&b.conn, "backup_chave", "aa:bb").unwrap();
        limpar_chave_antiga(&b.conn).unwrap();
        assert!(config::ler(&b.conn, "backup_senha").unwrap().is_none());
        assert!(config::ler(&b.conn, "backup_chave").unwrap().is_none());
    }

    /// Cópias falsas, de 60 dias atrás, na pasta dos backups (a retenção de 30 dias as apagaria).
    fn copias_velhas(pasta: &Path) -> Vec<PathBuf> {
        std::fs::create_dir_all(pasta).unwrap();
        (0..4)
            .map(|i| {
                let p = pasta.join(format!("rustinho-20260901-18000{i}-caixa1.rbk"));
                std::fs::write(&p, b"copia velha").unwrap();
                p
            })
            .collect()
    }

    fn rbk_na_pasta(pasta: &Path) -> usize {
        std::fs::read_dir(pasta)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".rbk"))
            .count()
    }

    /// Parecer 114, M-2 (T023): a gravação da cópia falha depois de o ".parcial" existir. Nenhum ".parcial" fica na
    /// pasta das cópias; e um ".parcial" antigo (de uma queda de antes) sai no próximo backup que dá certo.
    #[test]
    fn t023_o_parcial_nao_fica_na_pasta() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("t023-parcial");
        let caminho = pasta.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Loja Teste").unwrap();
        config::gravar(&b.conn, "caixa_nome", "Caixa 1").unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        let copias = ajustes(&b.conn, Some(&caminho)).unwrap().pasta;
        let parciais = || -> Vec<String> {
            std::fs::read_dir(&copias)
                .map(|l| {
                    l.flatten()
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .filter(|n| n.ends_with(".parcial"))
                        .collect()
                })
                .unwrap_or_default()
        };
        for _ in 0..3 {
            queda_de_teste::ETAPA.with(|e| e.set("backup_na_gravacao"));
            let r = fazer(&caminho, false);
            queda_de_teste::ETAPA.with(|e| e.set(""));
            assert!(r.is_err(), "a falha simulada não aconteceu");
            assert_eq!(parciais(), Vec::<String>::new(), "o .parcial ficou na pasta");
        }
        std::fs::write(copias.join(".rustinho-antiga.rbk.parcial"), b"meia copia").unwrap();
        limites_de_teste::IDADE_DAS_SOBRAS.with(|c| c.set(Some(0)));
        fazer(&caminho, false).unwrap();
        limites_de_teste::IDADE_DAS_SOBRAS.with(|c| c.set(None));
        assert_eq!(parciais(), Vec::<String>::new(), "o .parcial antigo saiu no backup que deu certo");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn fazer_conferir_e_restaurar() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("ciclo");
        let caminho = pasta.join("rustinho.db");
        let mut b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Loja Teste").unwrap();
        config::gravar(&b.conn, "caixa_nome", "Caixa 1").unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        b.conn.execute("INSERT INTO sync_par (dispositivo, nome, endereco, cursor) VALUES ('outro', 'Caixa 2', '10.0.0.2:47810', 999)", []).unwrap();
        // Os caminhos até os outros caixas também são deste computador (PEND-10).
        b.conn.execute("INSERT INTO sync_endereco (endereco, dispositivo, digitado, visto_ms) VALUES ('10.0.0.2:47810', 'outro', 0, 5)", []).unwrap();

        let feito = fazer(&caminho, false).unwrap();
        // Depois do backup os caminhos mudam (um aprendido, um digitado): é isto que deve ficar.
        b.conn.execute("DELETE FROM sync_endereco", []).unwrap();
        b.conn.execute("INSERT INTO sync_endereco (endereco, dispositivo, digitado, visto_ms) VALUES ('172.16.0.7:47810', 'outro', 0, 5), ('192.168.9.9:47810', '', 1, 5)", []).unwrap();
        let arquivo = PathBuf::from(&feito.arquivo);
        assert!(arquivo.exists());
        assert_eq!(tipo_do_arquivo(&arquivo), Some(4));
        assert_eq!(conferir(&b.conn, &arquivo, "1111").unwrap().loja, "Loja Teste");
        assert!(conferir(&b.conn, &arquivo, "").is_err(), "sem senha não abre");
        assert!(conferir(&b.conn, &arquivo, "outra").is_err());
        let s = situacao(&b.conn).unwrap();
        assert!(!s.ultimo.is_empty() && s.erro.is_empty());
        assert!(!esta_na_hora(&b.conn, Some(&caminho)).unwrap());

        // Depois do backup: nome da loja muda e este caixa ganha outro nome.
        config::gravar(&b.conn, "loja_nome", "Nome Errado").unwrap();
        config::gravar(&b.conn, "caixa_nome", "Caixa 3").unwrap();
        let seq_antes: i64 =
            b.conn.query_row("SELECT seq FROM sqlite_sequence WHERE name = 'alteracao'", [], |l| l.get(0)).unwrap();

        // Senha errada ou vazia: não muda nada.
        assert!(restaurar(&mut b.conn, Some(&caminho), &feito.arquivo, false, "errada").is_err());
        assert!(restaurar(&mut b.conn, Some(&caminho), &feito.arquivo, false, "").is_err());
        assert_eq!(config::nome_loja(&b.conn).unwrap(), "Nome Errado");

        let info = restaurar(&mut b.conn, Some(&caminho), &feito.arquivo, false, "1111").unwrap();
        assert_eq!(info.loja, "Loja Teste");
        assert_eq!(config::nome_loja(&b.conn).unwrap(), "Loja Teste");
        // O que é deste computador ficou.
        assert_eq!(config::nome_caixa(&b.conn).unwrap(), "Caixa 3");
        assert_eq!(config::ler(&b.conn, "dispositivo_id").unwrap().unwrap(), b.dispositivo);
        let cursor: i64 =
            b.conn.query_row("SELECT cursor FROM sync_par WHERE dispositivo = 'outro'", [], |l| l.get(0)).unwrap();
        assert_eq!(cursor, 0);
        let caminhos: Vec<(String, String, i64)> = b
            .conn
            .prepare("SELECT endereco, dispositivo, digitado FROM sync_endereco ORDER BY endereco")
            .unwrap()
            .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            caminhos,
            vec![
                ("172.16.0.7:47810".to_string(), "outro".to_string(), 0),
                ("192.168.9.9:47810".to_string(), String::new(), 1)
            ],
            "os caminhos deste computador continuam depois de restaurar"
        );
        let seq_depois: i64 =
            b.conn.query_row("SELECT seq FROM sqlite_sequence WHERE name = 'alteracao'", [], |l| l.get(0)).unwrap();
        assert!(seq_depois >= seq_antes);
        // E uma cópia de antes de restaurar foi guardada.
        let lista = listar(&ajustes(&b.conn, Some(&caminho)).unwrap().pasta);
        assert!(lista.iter().any(|c| c.antes));
        // O banco continua funcionando depois.
        config::gravar(&b.conn, "loja_nome", "Depois").unwrap();
        drop(b);
        let b = Banco::abrir(&caminho).unwrap();
        assert_eq!(config::nome_loja(&b.conn).unwrap(), "Depois");

        // Computador novo (outro banco, outra chave): abre com a senha da Ana de então.
        let pasta2 = pasta_teste("novo");
        let b2 = Banco::abrir(&pasta2.join("rustinho.db")).unwrap();
        assert_eq!(conferir(&b2.conn, &arquivo, "1111").unwrap().loja, "Loja Teste");
        let _ = std::fs::remove_dir_all(&pasta);
        let _ = std::fs::remove_dir_all(&pasta2);
    }

    /// d) As etiquetas emitidas depois da cópia podem estar na prateleira.
    /// O caixa restaurado precisa de outro prefixo mesmo antes de sincronizar.
    #[test]
    fn caixa_restaurado_nao_reusa_codigos_da_faixa() {
        use crate::faixas::para_testes::*;
        let _trava = um_por_vez();
        let (mut a, u) = loja("Caixa A");
        let pasta = pasta_teste("faixa");
        let caminho = pasta.join("rustinho.db");
        let mut b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "caixa_nome", "Caixa B").unwrap();
        config::gravar(&b.conn, "codigos_espera_teste", "0").unwrap();
        trocar(&mut a, &mut b);
        assert!(minhas(&b).is_empty());
        // T006b (P6): a chave das cópias é a da linha-raiz (aqui, uma loja da Beta com o gerente u).
        crate::loja::criar_da_beta(&b.conn, &u, "1234", None).unwrap();
        let p1 = peca(&b, &u, "P1");
        trocar(&mut a, &mut b);
        let feito = fazer(&caminho, false).unwrap();
        // Depois do backup: P2 vai para A; P3 fica só em B (e a etiqueta sai).
        let p2 = peca(&b, &u, "P2");
        trocar(&mut a, &mut b);
        let p3 = peca(&b, &u, "P3");
        assert!(crate::etiquetas::etiqueta(&b.conn, &p3).unwrap().bloqueio.is_empty());
        let c1 = codigo(&b, &p1);
        let c2 = codigo(&b, &p2);
        let c3 = codigo(&b, &p3);
        let antigo = c1.strip_suffix("-0001").unwrap();
        assert_eq!(c2, format!("{antigo}-0002"));
        assert_eq!(c3, format!("{antigo}-0003"));

        restaurar(&mut b.conn, Some(&caminho), &feito.arquivo, false, "1234").unwrap();
        assert_eq!(codigo(&b, &p1), c1);
        assert!(minhas(&b).is_empty());
        assert!(!crate::faixas::precisa(&b.conn).unwrap());
        let p4 = peca(&b, &u, "P4");
        let c4 = codigo(&b, &p4);
        let novo = c4.strip_suffix("-0001").unwrap();
        assert_ne!(antigo, novo);
        // Depois da troca, P2 mantém o código que já era conhecido por A.
        trocar(&mut a, &mut b);
        assert_eq!(codigo(&b, &p4), c4);
        assert_eq!(codigo(&b, &p2), c2);
        for x in [&a, &b] {
            assert!(todas(x).iter().all(|(_, c)| c != &c3));
        }
        let p5 = peca(&b, &u, "P5");
        assert_eq!(codigo(&b, &p5), format!("{novo}-0002"));
        trocar(&mut a, &mut b);
        assert_eq!(todas(&a), todas(&b));
        assert!(codigos_repetidos(&a).is_empty());
        // Fechar e abrir de novo não muda nada.
        drop(b);
        let b = Banco::abrir(&caminho).unwrap();
        assert!(minhas(&b).is_empty());
        let p6 = peca(&b, &u, "P6");
        assert_eq!(codigo(&b, &p6), format!("{novo}-0003"));
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn pasta_que_nao_da() {
        let pasta = pasta_teste("ruim");
        let caminho = pasta.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        // Um arquivo no lugar da pasta: não dá para criar.
        let bloqueio = pasta.join("bloqueio");
        std::fs::write(&bloqueio, "x").unwrap();
        config::gravar(&b.conn, "backup_pasta", &bloqueio.join("sub").display().to_string()).unwrap();
        let e = fazer(&caminho, false).unwrap_err();
        assert!(e.to_string().contains("Não deu para"), "{e}");
        assert!(!situacao(&b.conn).unwrap().erro.is_empty());
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn ajustes_validos() {
        let b = Banco::em_memoria().unwrap();
        let e = |p: &str, d: &str, h: &str| AjustesEntrada { pasta: p.into(), dias: d.into(), hora: h.into() };
        assert_eq!(salvar_ajustes(&b.conn, None, &e("rel", "30", "18:00")).unwrap_err().nome_do_campo(), Some("pasta"));
        assert_eq!(salvar_ajustes(&b.conn, None, &e("", "0", "18:00")).unwrap_err().nome_do_campo(), Some("dias"));
        assert_eq!(salvar_ajustes(&b.conn, None, &e("", "30", "25:00")).unwrap_err().nome_do_campo(), Some("hora"));
        let pasta = std::env::temp_dir().join("bk");
        salvar_ajustes(&b.conn, None, &e(&pasta.display().to_string(), "15", "9:30")).unwrap();
        let a = ajustes(&b.conn, None).unwrap();
        assert_eq!((a.dias, a.hora.as_str()), (15, "09:30"));
    }

    /// T023 (parecer 115, M-2): sem o rclone, a recusa da cópia sem a chave da loja e o `tem_senha` do `listar` também
    /// são testados (antes, os dois só rodavam dentro do `nuvem_pelo_rclone`, que pula sem o rclone).
    #[test]
    fn t023_sem_a_chave_da_loja_nada_vai_para_a_nuvem() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("t023-nuvem-sem-chave");
        let caminho = pasta.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Sem Chave").unwrap();
        config::gravar(&b.conn, "backup_nuvem", "1").unwrap();
        fazer(&caminho, false).unwrap();
        let pasta_das_copias = ajustes(&b.conn, Some(&caminho)).unwrap().pasta;
        let lista = listar(&pasta_das_copias);
        assert_eq!(lista.len(), 1, "{lista:?}");
        assert!(!lista[0].tem_senha, "sem a chave da loja, a cópia sai sem senha");
        let e = enviar_pendentes(&b.conn, &caminho).unwrap_err();
        assert!(e.to_string().contains("Um gerente precisa entrar"), "{e}");
        assert!(!situacao(&b.conn).unwrap().nuvem_erro.is_empty());

        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        std::thread::sleep(Duration::from_millis(1100));
        fazer(&caminho, false).unwrap();
        let lista = listar(&pasta_das_copias);
        assert_eq!(lista.len(), 2, "{lista:?}");
        assert!(lista[0].tem_senha, "a mais nova, com a chave da loja, sai com senha");
        assert!(!lista[1].tem_senha);
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn nuvem_pelo_rclone() {
        let _trava = um_por_vez();
        // Usa uma pasta comum no lugar do Google Drive (o rclone trata igual).
        if !rclone_para_teste() {
            eprintln!("rclone não instalado: teste da nuvem pulado");
            return;
        }
        let pasta = pasta_teste("nuvem");
        let nuvem = pasta.join("drive");
        let _ambiente_1 = ambiente("RUSTINHO_REMOTO", nuvem.display().to_string());
        let caminho = pasta.join("rustinho.db");
        let mut b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Na Nuvem").unwrap();
        config::gravar(&b.conn, "backup_nuvem", "1").unwrap();

        // Sem chave da loja (nenhum gerente entrou ainda) não vai para a nuvem.
        fazer(&caminho, false).unwrap();
        assert!(enviar_pendentes(&b.conn, &caminho).is_err());
        assert!(!situacao(&b.conn).unwrap().nuvem_erro.is_empty());

        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        std::thread::sleep(Duration::from_millis(1100));
        fazer(&caminho, false).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        let la = listar_nuvem(&b.conn).unwrap();
        assert_eq!(la.len(), 1);
        assert!(situacao(&b.conn).unwrap().nuvem_erro.is_empty());
        // Enviar de novo não duplica.
        enviar_pendentes(&b.conn, &caminho).unwrap();
        assert_eq!(listar_nuvem(&b.conn).unwrap().len(), 1);

        config::gravar(&b.conn, "loja_nome", "Mudou").unwrap();
        restaurar(&mut b.conn, Some(&caminho), &la[0].nome, true, "1111").unwrap();
        assert_eq!(config::nome_loja(&b.conn).unwrap(), "Na Nuvem");
        std::env::remove_var("RUSTINHO_REMOTO");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// E7-1 da 0.9.19 (A4; P-08 (a) e 12.4 (a), decisões de 26/11/2026): duas lojas na mesma conta do Google não se
    /// misturam (cada uma só vê e restaura as suas), as cópias ficam em `<loja_id>/<dispositivo_id>/diarias/`, o nome no
    /// Drive não traz o nome do caixa, e a cópia de antes (na raiz) continua na lista da loja que a mandou.
    #[test]
    fn e7_1_duas_lojas_na_mesma_conta_nao_se_misturam() {
        let _trava = um_por_vez();
        if !rclone_para_teste() {
            eprintln!("rclone não instalado: teste da nuvem pulado");
            return;
        }
        let pasta = pasta_teste("nuvem-duas-lojas");
        let nuvem = pasta.join("drive");
        std::fs::create_dir_all(&nuvem).unwrap();
        let _ambiente_2 = ambiente("RUSTINHO_REMOTO", nuvem.display().to_string());
        // T006b (P5 e P6): a loja da Beta (a identidade é a da linha-raiz).
        let loja = |nome: &str, caixa: &str| {
            let caminho = pasta.join(nome).join("rustinho.db");
            std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
            let b = Banco::abrir(&caminho).unwrap();
            config::gravar(&b.conn, "loja_nome", nome).unwrap();
            config::gravar(&b.conn, "caixa_nome", caixa).unwrap();
            config::gravar(&b.conn, "backup_nuvem", "1").unwrap();
            let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
            crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
            crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
            fazer(&caminho, false).unwrap();
            enviar_pendentes(&b.conn, &caminho).unwrap();
            (b, caminho)
        };
        // Uma cópia de antes, na raiz, mandada pela loja A (a lista antiga dela).
        let antiga = format!("rustinho-20260101-180000-caixa1.{EXTENSAO}");
        std::fs::write(nuvem.join(&antiga), b"x").unwrap();
        let (mut a, caminho_a) = loja("Loja A", "Caixa 1");
        config::gravar(&a.conn, ENVIADAS_AO_DRIVE, &antiga).unwrap();
        let (b, _) = loja("Loja B", "Caixa 1");
        let da_a = listar_nuvem(&a.conn).unwrap();
        let da_b = listar_nuvem(&b.conn).unwrap();
        let novas = |l: &[Copia]| l.iter().filter(|c| c.nome.contains("/diarias/")).count();
        assert_eq!(novas(&da_a), 1, "a loja A vê só a dela: {:?}", da_a.iter().map(|c| &c.nome).collect::<Vec<_>>());
        assert_eq!(novas(&da_b), 1, "a loja B vê só a dela: {:?}", da_b.iter().map(|c| &c.nome).collect::<Vec<_>>());
        let nome_a = &da_a.iter().find(|c| c.nome.contains("/diarias/")).unwrap().nome;
        let loja_a = crate::loja::id(&a.conn).unwrap();
        assert!(nome_a.starts_with(&format!("{loja_a}/")), "na pasta da loja: {nome_a}");
        assert!(!nome_a.to_lowercase().contains("caixa1"), "sem o nome do caixa no Drive: {nome_a}");
        assert_eq!(
            da_a.iter().find(|c| c.nome.contains("/diarias/")).unwrap().caixa,
            "caixa1",
            "o caixa pelo nome dele (como os nomes de antes)"
        );
        assert!(da_a.iter().any(|c| c.nome == antiga), "a cópia de antes (raiz) continua na lista");
        // Restaurar pela pasta nova.
        config::gravar(&a.conn, "loja_nome", "Mudou").unwrap();
        let nome_a = nome_a.clone();
        restaurar(&mut a.conn, Some(&caminho_a), &nome_a, true, "1111").unwrap();
        assert_eq!(config::nome_loja(&a.conn).unwrap(), "Loja A");
        // M3 da R1 da 008: um caminho que sobe (`..`) não é aceito, mesmo levando a uma cópia que existe e abre (a da
        // loja B, com a mesma senha de gerente); nem o caminho direto da pasta de OUTRA loja (a lista de permissão).
        let nome_b = da_b.iter().find(|c| c.nome.contains("/diarias/")).unwrap().nome.clone();
        let pasta_a = nome_a.rsplit_once('/').unwrap().0;
        let subindo = format!("{pasta_a}/../../../{nome_b}");
        let e = restaurar(&mut a.conn, Some(&caminho_a), &subindo, true, "1111").unwrap_err().to_string();
        assert!(e.contains("não é um backup do Rustinho"), "{e}");
        let e = restaurar(&mut a.conn, Some(&caminho_a), &nome_b, true, "1111").unwrap_err().to_string();
        assert!(e.contains("não é um backup do Rustinho"), "a pasta de outra loja: {e}");
        assert_eq!(config::nome_loja(&a.conn).unwrap(), "Loja A", "nada foi restaurado");
        std::env::remove_var("RUSTINHO_REMOTO");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T005 P6): uma loja da Beta num arquivo (a Ana com a senha "1111"); devolve o caminho, o banco, o id da Ana e
    /// o código de recuperação dela.
    fn beta_loja(pasta: &Path, nome: &str) -> (PathBuf, Banco, String, String) {
        let c = pasta.join(nome).join("rustinho.db");
        std::fs::create_dir_all(c.parent().unwrap()).unwrap();
        let b = Banco::abrir(&c).unwrap();
        let (ana, codigo) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1111");
        (c, b, ana, codigo)
    }

    /// Um computador vazio num arquivo.
    fn beta_vazio(pasta: &Path, nome: &str) -> (PathBuf, Banco) {
        let c = pasta.join(nome).join("rustinho.db");
        std::fs::create_dir_all(c.parent().unwrap()).unwrap();
        let b = Banco::abrir(&c).unwrap();
        (c, b)
    }

    /// 010 (T005 P6; §7, F1, F3): a cópia tipo 4 leva no cabeçalho as contas dos gerentes ativos e abre num computador
    /// vazio com a senha de um gerente que não é o primeiro (a Bia) e com o código de recuperação da primeira (a Ana).
    /// A senha errada não abre.
    #[test]
    fn beta_copia_tipo4_num_computador_vazio() {
        use crate::troca::protocolo4::acao::{self, Quem};
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-tipo4");
        let (ca, a, ana, codigo) = beta_loja(&pasta, "a");
        let bia = crate::usuarios::criar(&a.conn, &a.dispositivo, "Bia", "2222", true).unwrap().id;
        crate::usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
        let ac = acao::abrir(&a.conn, "1111", Quem::SoDoUsuario(&ana)).unwrap();
        acao::criar_conta(&a.conn, &ac, &bia, "2222").unwrap();
        drop(ac);
        let copia = fazer(&ca, false).unwrap().arquivo;
        assert_eq!(tipo_do_arquivo(Path::new(&copia)), Some(4));
        let cab = tipo4::do_arquivo(Path::new(&copia)).expect("o cabeçalho, sem a senha");
        assert_eq!(cab.contas.len(), 2);
        assert_eq!(Some(cab.raiz.clone()), crate::troca::protocolo4::guardado::raiz(&a.conn).unwrap());
        // B-4 da revisão curta: o código também como a pessoa o digita (minúsculas, com espaços e hífens).
        let digitado = crate::troca::protocolo4::loja::formatar_codigo(&codigo).to_lowercase().replace('-', " - ");
        for (nome, texto) in
            [("pela-bia", "2222"), ("pelo-codigo", codigo.as_str()), ("pelo-codigo-digitado", digitado.as_str())]
        {
            let (cb, mut b) = beta_vazio(&pasta, nome);
            restaurar(&mut b.conn, Some(&cb), &copia, false, texto).unwrap_or_else(|e| panic!("{nome}: {e}"));
            let b = Banco::abrir(&cb).unwrap();
            assert_eq!(crate::troca::protocolo4::guardado::raiz(&b.conn).unwrap().as_ref(), Some(&cab.raiz), "{nome}");
        }
        let (cx, mut x) = beta_vazio(&pasta, "errada");
        // T009b P2 (parecer 89, M5): a recusa cita o código de recuperação, que também abre.
        let e = restaurar(&mut x.conn, Some(&cx), &copia, false, "9999").unwrap_err();
        assert_eq!((e.nome_do_campo(), e.para_a_tela().as_str()), (Some("senha"), TEXTO_SENHA_DA_COPIA_ERRADA));
        let e = restaurar(&mut x.conn, Some(&cx), &copia, false, "").unwrap_err();
        assert_eq!((e.nome_do_campo(), e.para_a_tela().as_str()), (Some("senha"), TEXTO_DIGITE_A_SENHA_DA_COPIA));
        drop(a);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 017 (T007; desenho v2 §4.4): a cópia de segurança continua abrindo com o código da época dela, mesmo depois de o
    /// gerente trocar o código; a de depois, só com o novo. As marcas do computador que fez a cópia não vão junto.
    #[test]
    fn codigo_antigo_ainda_abre_copia_antiga() {
        use crate::troca::protocolo4::acao::{self, Quem};
        use crate::troca::protocolo4::codigo;
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-codigo-trocado");
        let (ca, a, ana, velho) = beta_loja(&pasta, "a");
        let de_antes = fazer(&ca, false).unwrap().arquivo;
        let aberta = acao::abrir(&a.conn, "1111", Quem::SoDoUsuario(&ana)).unwrap();
        let novo = codigo::preparar(&a.conn, &aberta, None).unwrap();
        assert!(codigo::gravar(&a.conn, &novo).unwrap());
        codigo::anotar_erro(&a.conn, "Ana").unwrap();
        drop(aberta);
        let marcas = |b: &Banco| -> i64 {
            let sql =
                "SELECT COUNT(*) FROM config WHERE chave LIKE 'codigo_erros:%' OR chave LIKE 'codigo_mostrado:%' \
                       OR chave LIKE 'meu_codigo:%'";
            b.conn.query_row(sql, [], |l| l.get(0)).unwrap()
        };
        assert_eq!(marcas(&a), 3);
        // Duas cópias no mesmo segundo teriam o mesmo nome.
        let guardada = pasta.join("de-antes.rbk");
        std::fs::copy(&de_antes, &guardada).unwrap();
        let de_antes = guardada.display().to_string();
        let de_depois = fazer(&ca, false).unwrap().arquivo;
        let novo = novo.para_mostrar();
        for (nome, copia, abre, nao_abre) in
            [("antes", &de_antes, &velho, &novo), ("depois", &de_depois, &novo, &velho)]
        {
            let (cb, mut b) = beta_vazio(&pasta, nome);
            let e = restaurar(&mut b.conn, Some(&cb), copia, false, nao_abre).unwrap_err();
            assert_eq!(e.para_a_tela().as_str(), TEXTO_SENHA_DA_COPIA_ERRADA, "{nome}");
            restaurar(&mut b.conn, Some(&cb), copia, false, abre).unwrap_or_else(|e| panic!("{nome}: {e}"));
            let b = Banco::abrir(&cb).unwrap();
            assert_eq!(marcas(&b), 0, "{nome}: as marcas são do computador que fez a cópia");
            assert!(codigo::abrir(&b.conn, "Ana", abre).unwrap().is_some(), "{nome}: e entra com o código da época");
        }
        drop(a);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T005 P6, §7): uma cópia de segurança de verdade da 0.9.18 (gerada pela versão publicada; veja
    /// `tests/amostras_beta/LEIA-ME.md`) é recusada sem abrir o corpo, num computador vazio e num da Beta, com o texto
    /// das cópias; nada muda, e as boas-vindas não a listam.
    #[test]
    fn beta_recusa_a_copia_real_da_0918() {
        use sha2::Digest;
        let _trava = um_por_vez();
        let origem = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/amostras_beta/v0918_copia.rbk");
        let resumo: String =
            sha2::Sha256::digest(std::fs::read(&origem).unwrap()).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(resumo, "ff6b3b2302368808b898a3db6ebe382de373d9c6349dbbc9ad446d3060580103", "a amostra mudou");
        let pasta = pasta_teste("beta-copia-0918");
        std::fs::create_dir_all(&pasta).unwrap();
        let copia = pasta.join("rustinho-20261128-165538-caixa1.rbk");
        std::fs::copy(&origem, &copia).unwrap();
        assert_eq!(tipo_do_arquivo(&copia), Some(3));
        assert!(!da_beta(&copia), "as boas-vindas não a listam");
        let (cv, mut v) = beta_vazio(&pasta, "vazio");
        let (ca, mut a, _, _) = beta_loja(&pasta, "a");
        for (nome, conn, caminho) in [("vazio", &mut v.conn, &cv), ("da Beta", &mut a.conn, &ca)] {
            // Sem abrir o corpo: a senha nem é conferida (com a certa ou a errada, a recusa é a mesma).
            let e = restaurar(conn, Some(caminho), &copia.display().to_string(), false, "senha errada").unwrap_err();
            assert_eq!(e.nome_do_campo(), Some(estrutura::CAMPO_ANTES_DA_BETA), "{nome}: {e}");
            assert_eq!(e.to_string(), TEXTO_COPIA_ANTES_DA_BETA, "{nome}");
        }
        assert_eq!(crate::usuarios::quantidade(&v.conn).unwrap(), 0, "o vazio continua vazio");
        assert!(crate::troca::protocolo4::guardado::raiz(&v.conn).unwrap().is_none());
        assert_eq!(crate::usuarios::quantidade(&a.conn).unwrap(), 1, "a loja da Beta continua a mesma");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T017, desenho A §7.5 item 10; B-16): o ramo da cópia tipo 0 (sem criptografia) que conferia a senha de um
    /// gerente pela `usuario` saiu. A cópia tipo 0 continua recusada sem abrir o corpo, num computador vazio e num da
    /// Beta, com o texto das cópias de antes (e não com o pedido da senha de um gerente). **Guarda** (mutação: aceitar
    /// o tipo 0).
    #[test]
    fn t017_a_copia_tipo_0_continua_recusada() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("t017-tipo-0");
        std::fs::create_dir_all(&pasta).unwrap();
        let antiga = pasta.join("antiga").join("rustinho.db");
        std::fs::create_dir_all(antiga.parent().unwrap()).unwrap();
        {
            let b = Banco::abrir(&antiga).unwrap();
            crate::faixas::para_testes::configurar(&b, "Caixa 9", 0);
        }
        let copia = PathBuf::from(fazer(&antiga, false).unwrap().arquivo);
        assert_eq!(tipo_do_arquivo(&copia), Some(0), "a cópia de uma loja de antes, sem gerente, é a tipo 0");
        let (cv, mut v) = beta_vazio(&pasta, "vazio");
        let (ca, mut a, _, _) = beta_loja(&pasta, "a");
        for (nome, conn, caminho) in [("vazio", &mut v.conn, &cv), ("da Beta", &mut a.conn, &ca)] {
            for senha in ["1234", "senha errada"] {
                let e = restaurar(conn, Some(caminho), &copia.display().to_string(), false, senha).unwrap_err();
                assert_eq!(e.nome_do_campo(), Some(estrutura::CAMPO_ANTES_DA_BETA), "{nome}, {senha}: {e}");
                assert_eq!(e.to_string(), TEXTO_COPIA_ANTES_DA_BETA, "{nome}, {senha}");
            }
        }
        assert_eq!(crate::usuarios::quantidade(&v.conn).unwrap(), 0, "o vazio continua vazio");
        assert_eq!(crate::usuarios::quantidade(&a.conn).unwrap(), 1, "a loja da Beta continua a mesma");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// §7 e F6: numa loja da Beta, a chave antiga das cópias não nasce (nem na criação, nem na entrada, nem na troca de
    /// senha), e os avisos dela (a chave não confirmada, a cópia sem tranca) não aparecem.
    #[test]
    fn beta_sem_a_chave_antiga_das_copias() {
        let mut s = crate::Servico::em_memoria().unwrap();
        let r: Value = serde_json::from_str(&s.chamar(
            "configurar_inicio",
            r#"{"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":"balcao-azul-2026","senha2":"balcao-azul-2026"}"#,
        ))
        .unwrap();
        assert_eq!(r["ok"], true, "{r}");
        let _: Value = serde_json::from_str(&s.chamar(
            "senha_trocar",
            r#"{"atual":"balcao-azul-2026","nova":"verde-claro-2027","nova2":"verde-claro-2027"}"#,
        ))
        .unwrap();
        let c = &s.banco_para_teste().conn;
        assert!(config::ler(c, "backup_publica").unwrap().is_none());
        let acessos: i64 =
            c.query_row("SELECT COUNT(*) FROM usuario WHERE backup_acesso IS NOT NULL", [], |l| l.get(0)).unwrap();
        assert_eq!(acessos, 0);
        let ids: Vec<String> = crate::avisos::do_dia(c).unwrap().into_iter().map(|a| a.id).collect();
        assert!(!ids.iter().any(|i| i == "backup_chave_nao_confirmada" || i == "backup_sem_tranca"), "{ids:?}");
    }

    /// §7: só as contas dos gerentes **ativos** entram no cabeçalho: a de quem deixou de ser gerente não entra, e a senha
    /// dela não abre a cópia num computador vazio.
    #[test]
    fn beta_cabecalho_so_com_os_gerentes_ativos() {
        use crate::troca::protocolo4::acao::{self, Quem};
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-ativos");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let bia = crate::usuarios::criar(&a.conn, &a.dispositivo, "Bia", "2222", true).unwrap().id;
        crate::usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
        let ac = acao::abrir(&a.conn, "1111", Quem::SoDoUsuario(&ana)).unwrap();
        let conta_bia = acao::criar_conta(&a.conn, &ac, &bia, "2222").unwrap();
        drop(ac);
        // 010 (T018; desenho A §8.2): na A, ninguém deixa de ser gerente pelo cadastro (o núcleo recusa); a linha sem
        // gerente com conta só existe mexida por fora (ou, na C, pela saída). A guarda do cabeçalho continua valendo.
        assert!(crate::usuarios::definir_gerente(&a.conn, &bia, false).is_err());
        crate::sync::sem_registrar(&a.conn, |c| {
            c.execute("UPDATE usuario SET gerente = 0 WHERE id = ?1", [&bia])?;
            Ok(())
        })
        .unwrap();
        let copia = fazer(&ca, false).unwrap().arquivo;
        let cab = tipo4::do_arquivo(Path::new(&copia)).unwrap();
        assert_eq!(cab.contas.len(), 1);
        assert!(cab.contas.iter().all(|c| c.id != conta_bia), "a conta de quem deixou de ser gerente não entra");
        let (cv, mut v) = beta_vazio(&pasta, "vazio");
        assert!(restaurar(&mut v.conn, Some(&cv), &copia, false, "2222").is_err());
        // E quem deixou de ser gerente também não abre a ação de gerente (mesmo tendo a conta).
        assert!(acao::abrir(&a.conn, "2222", Quem::SoDoUsuario(&bia)).is_err());
        assert!(acao::abrir(&a.conn, "2222", Quem::Gerente(&bia)).is_err());
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T016; desenho A §6.2, M-7): a restauração deixa só as saídas que conferem. Uma linha de saída forjada
    /// (assinada por outra chave), que está na cópia e neste computador, sai depois do `juntar_linhas`; as outras
    /// linhas ficam.
    #[test]
    fn t016_a_restauracao_tira_a_saida_forjada() {
        use crate::troca::protocolo4::contas::{CorpoEvento, Evento, SairDaLoja};
        use crate::troca::protocolo4::{guardado, hex, loja::Pacote};
        let _trava = um_por_vez();
        let pasta = pasta_teste("t016-saida-forjada");
        let (ca, a, _, _) = beta_loja(&pasta, "a");
        let raiz = guardado::raiz(&a.conn).unwrap().unwrap();
        let ana = *guardado::contas(&a.conn, &raiz).unwrap().contas.keys().next().unwrap();
        let outra = Pacote::novo().unwrap().par_conta().unwrap();
        let forjada = Evento::assinar(
            &outra,
            ana,
            (1, [9; 32]),
            CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] }),
            "2026-12-02T00:00:00Z",
        );
        assert!(guardado::guardar_evento(&a.conn, &forjada).unwrap(), "gravada por fora (sem conferir)");
        let linhas =
            |c: &Connection| -> i64 { c.query_row("SELECT COUNT(*) FROM conta_evento", [], |l| l.get(0)).unwrap() };
        let antes = linhas(&a.conn);
        let copia = fazer(&ca, false).unwrap().arquivo;
        drop(a);
        let mut a = Banco::abrir(&ca).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        let a = Banco::abrir(&ca).unwrap();
        let tem = |r: &str| -> bool {
            a.conn
                .query_row("SELECT COUNT(*) FROM conta_evento WHERE resumo = ?1", [r], |l| l.get::<_, i64>(0))
                .unwrap()
                == 1
        };
        assert!(!tem(&hex(&forjada.resumo())), "a saída forjada saiu");
        assert_eq!(linhas(&a.conn), antes - 1, "e só ela");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T018; desenho A §8.5, teste 11; doc 23 §5): uma cópia com a `usuario` mexida (a gerente com um resumo de
    /// senha no lugar do marcador; um operador sem conta marcado gerente) e um evento com a assinatura de outra chave. A
    /// restauração descarta o evento, e o passo único do `Pendente::aplicar` deixa as linhas iguais ao estado (antes de
    /// abrir o banco de novo).
    #[test]
    fn t018_a_copia_forjada_restaurada_e_descartada() {
        use crate::troca::protocolo4::contas::{CorpoEvento, Evento, SairDaLoja};
        use crate::troca::protocolo4::{guardado, hex, loja::Pacote};
        let _trava = um_por_vez();
        let pasta = pasta_teste("t018-copia-forjada");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let raiz = guardado::raiz(&a.conn).unwrap().unwrap();
        let conta = *guardado::contas(&a.conn, &raiz).unwrap().contas.keys().next().unwrap();
        let forjada = Evento::assinar(
            &Pacote::novo().unwrap().par_conta().unwrap(),
            conta,
            (1, [9; 32]),
            CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] }),
            "2026-12-04T00:00:00Z",
        );
        assert!(guardado::guardar_evento(&a.conn, &forjada).unwrap(), "gravado por fora (sem conferir)");
        // A linha da Ana com um resumo de senha (o marcador some) e um operador marcado como gerente, sem conta. (A Ana
        // continua gerente na linha: sem gerente nenhum, a cópia nem é feita, com razão.)
        let caio = crate::usuarios::criar(&a.conn, &a.dispositivo, "Caio", "caio-1234", true).unwrap().id;
        let resumo = crate::usuarios::argon2_hash_para_teste("senha-da-copia");
        crate::sync::sem_registrar(&a.conn, |c| {
            c.execute("UPDATE usuario SET senha_hash = ?2 WHERE id = ?1", rusqlite::params![ana, resumo])?;
            c.execute("UPDATE usuario SET gerente = 1 WHERE id = ?1", [&caio])?;
            Ok(())
        })
        .unwrap();
        let copia = fazer(&ca, false).unwrap().arquivo;
        drop(a);
        let mut a = Banco::abrir(&ca).unwrap();
        // Abrir já refaz a linha; a cópia é que traz a linha mexida de volta.
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        let linha: (bool, bool, String) = a
            .conn
            .query_row("SELECT gerente, ativo, senha_hash FROM usuario WHERE id = ?1", [&ana], |l| {
                Ok((l.get(0)?, l.get(1)?, l.get(2)?))
            })
            .unwrap();
        assert_eq!(linha, (true, true, crate::usuarios::MARCADOR_DE_GERENTE.to_string()), "o passo único acertou");
        let caio_gerente: bool =
            a.conn.query_row("SELECT gerente FROM usuario WHERE id = ?1", [&caio], |l| l.get(0)).unwrap();
        assert!(!caio_gerente, "o operador sem conta deixou de ser gerente");
        let tem: i64 = a
            .conn
            .query_row("SELECT COUNT(*) FROM conta_evento WHERE resumo = ?1", [hex(&forjada.resumo())], |l| l.get(0))
            .unwrap();
        assert_eq!(tem, 0, "o evento forjado saiu");
        drop(a);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T016, parecer 52, M-3): a cópia tem, no resumo de uma saída legítima que este computador guardou depois, uma
    /// linha disfarçada (outra marca e o JSON ilegível). Pela restauração de verdade, a saída deste computador fica no
    /// lugar; antes, o `INSERT OR IGNORE` ficava com a da cópia, e a saída se perdia.
    #[test]
    fn t016_a_restauracao_prefere_a_saida_deste() {
        use crate::troca::protocolo4::acao::{self, Quem};
        use crate::troca::protocolo4::contas::{CorpoEvento, Evento, SairDaLoja};
        use crate::troca::protocolo4::{guardado, hex};
        let _trava = um_por_vez();
        let pasta = pasta_teste("t016-saida-disfarcada");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let raiz = guardado::raiz(&a.conn).unwrap().unwrap();
        let ac = acao::abrir(&a.conn, "1111", Quem::SoDoUsuario(&ana)).unwrap();
        let corpo = CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] });
        let s = Evento::assinar(&ac.par_conta().unwrap(), ac.conta, (1, [9; 32]), corpo, "2026-12-02T00:00:00Z");
        let r = hex(&s.resumo());
        let disfarce = "INSERT INTO conta_evento (resumo, conta, posicao, anterior, tipo, json, recebido_em) \
                        VALUES (?1, ?2, 2, ?3, 'cadeados', 'x', '2026-12-02T00:00:00Z')";
        a.conn.execute(disfarce, rusqlite::params![r, hex(&ac.conta), hex(&[9; 32])]).unwrap();
        let copia = fazer(&ca, false).unwrap().arquivo;
        crate::dados::excecao::com_excecao(&a.conn, || {
            Ok(a.conn.execute("DELETE FROM conta_evento WHERE resumo = ?1", [&r])?)
        })
        .unwrap();
        guardado::aplicar(&a.conn, &raiz, &[], std::slice::from_ref(&s), &[], &[]).unwrap();
        drop(a);
        let mut a = Banco::abrir(&ca).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        let a = Banco::abrir(&ca).unwrap();
        let json: String =
            a.conn.query_row("SELECT json FROM conta_evento WHERE resumo = ?1", [&r], |l| l.get(0)).unwrap();
        assert_eq!(json, s.para_json().unwrap(), "a saída deste computador");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// A cópia que a versão de antes fez (esta versão não faz: a conferência recusa a estrutura).
    fn copia_de_antes(caminho: &Path) -> String {
        let _antigas = banco::estruturas_antigas_neste_teste();
        fazer(caminho, false).unwrap().arquivo
    }

    /// 0.9.20 (peças e preços; decisão do proprietário de 19/12/2026): a loja em `caminho` e a `copia` dela são de antes
    /// da estrutura 44. Fora da guarda dos testes (o caminho de produção), as duas são recusadas com o texto próprio, e
    /// nada muda: nem o arquivo da loja, nem o computador vazio que ia receber a cópia.
    fn recusadas_por_serem_de_antes(pasta: &Path, caminho: &Path, copia: &str) {
        let bytes = std::fs::read(caminho).unwrap();
        let Err(e) = Banco::abrir(caminho) else { panic!("a loja de antes abriu") };
        assert_eq!(e.nome_do_campo(), Some(banco::CAMPO_ANTES_DA_BETA), "{e}");
        assert!(std::fs::read(caminho).unwrap() == bytes, "a loja de antes continua igual, byte a byte");
        assert!(!da_beta(Path::new(copia)), "as boas-vindas não a listam");
        let (cv, mut v) = beta_vazio(pasta, "vazio-que-recusa");
        let e = restaurar(&mut v.conn, Some(&cv), copia, false, "1111").unwrap_err();
        assert_eq!(
            (e.nome_do_campo(), e.to_string().as_str()),
            (Some(banco::CAMPO_ANTES_DA_BETA), TEXTO_COPIA_ANTES_DA_BETA)
        );
        assert_eq!(crate::usuarios::quantidade(&v.conn).unwrap(), 0, "o vazio continua vazio");
    }

    /// 0.9.20 (peças e preços): a loja e a cópia da estrutura 43 (a da 0.9.20-dev.2) não abrem nesta versão, com o texto
    /// próprio e sem mudar nada. A cópia desta versão leva e devolve os preços, a proteção e o lucro dos serviços.
    #[test]
    fn a_copia_de_antes_da_44_e_recusada_e_a_da_44_devolve_os_precos() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("precos-44");
        let antiga = pasta.join("antiga").join("rustinho.db");
        std::fs::create_dir_all(antiga.parent().unwrap()).unwrap();
        let mut conn = Connection::open(&antiga).unwrap();
        banco::registrar_funcoes(&conn).unwrap();
        banco::migrar_ate(&mut conn, 43).unwrap();
        config::gravar(&conn, "dispositivo_id", "caixa-43").unwrap();
        let b = Banco { conn, dispositivo: "caixa-43".into(), caminho: Some(antiga.clone()), defeito: None };
        crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 43", "1111");
        let copia = copia_de_antes(&antiga);
        drop(b);
        recusadas_por_serem_de_antes(&pasta, &antiga, &copia);

        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        a.conn.execute("UPDATE tabela_preco SET lucro_servico = 5000 WHERE numero = 1", []).unwrap();
        for (nome, preco) in [("Filtro", ""), ("Pastilha", "15,00")] {
            let mut f = crate::produtos::ficha_nova(&a.conn).unwrap();
            f.nome = nome.into();
            f.custo = "10,00".into();
            f.precos[0].preco = preco.into();
            crate::produtos::salvar(&a.conn, &a.dispositivo, &ana, &f).unwrap();
        }
        a.conn.execute("UPDATE produto_preco SET geracao = 2 WHERE protegido = 1", []).unwrap();
        let ler = |c: &Connection| -> Vec<String> {
            c.prepare(
                "SELECT p.nome || ' ' || tabela || ' ' || ifnull(preco, '-') || ' ' || ifnull(lucro, '-') || ' ' || protegido
                        || ' ' || geracao || ' ' || t.lucro_servico
                   FROM produto_preco JOIN produto p ON p.id = produto_id JOIN tabela_preco t ON t.numero = 1
                  ORDER BY p.nome, tabela",
            )
            .unwrap()
            .query_map([], |l| l.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
        };
        let antes = ler(&a.conn);
        assert_eq!(
            antes[..3],
            ["Filtro 1 2000 10000 0 0 5000", "Pastilha 1 1500 5000 1 2 5000", "Pastilha 2 - - 1 2 5000"]
        );
        assert_eq!(antes.len(), 6);
        let copia = fazer(&ca, false).unwrap().arquivo;
        drop(a);
        let (cv, mut v) = beta_vazio(&pasta, "vazio");
        restaurar(&mut v.conn, Some(&cv), &copia, false, "1111").unwrap();
        drop(v);
        assert_eq!(ler(&Banco::abrir(&cv).unwrap().conn), antes);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T020, §10.6 item 14c; B-18): uma loja da estrutura 35 (sem a `loja_livres`), com dados, sobe para a 36 sem
    /// mudar nada do que existia (as tabelas de antes ficam iguais, linha a linha), e uma cópia feita na 35 restaura
    /// num computador da 36: a cópia migra e abre, e a `loja_livres` nasce vazia (nenhuma ação livre até um gerente
    /// salvar). 0.9.20: desde a 44 a loja de antes é recusada fora dos testes; a subida é conferida sob a guarda deles.
    #[test]
    fn t020_a_0036_e_a_copia_da_estrutura_35() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("t020-estrutura-35");
        let (ca, a, _, _) = beta_loja(&pasta, "a");
        // 010 (T018): a loja de teste nasce pelo caminho da B (o resumo da senha na linha da Ana); abrir uma vez a deixa
        // como o programa deixa (o marcador, pelo passo único), e a foto compara só o que a 0036 faz.
        drop(a);
        let a = Banco::abrir(&ca).unwrap();
        // A foto é das tabelas e colunas que a estrutura 35 tem de fato: o que nasceu depois fica fora dela.
        let da_35: Vec<(String, Vec<String>)> = {
            let mut c35 = Connection::open_in_memory().unwrap();
            c35.pragma_update(None, "foreign_keys", true).unwrap();
            estrutura::registrar_funcoes(&c35).unwrap();
            estrutura::migrar_ate(&mut c35, 35).unwrap();
            let mut colunas = c35
                .prepare(
                    "SELECT m.name, c.name FROM sqlite_master m JOIN pragma_table_info(m.name) c
                      WHERE m.type = 'table' ORDER BY m.name, c.cid",
                )
                .unwrap();
            let mut lista: Vec<(String, Vec<String>)> = Vec::new();
            for par in colunas.query_map([], |l| Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?))).unwrap() {
                let (tabela, coluna) = par.unwrap();
                match lista.last_mut() {
                    Some((t, c)) if *t == tabela => c.push(coluna),
                    _ => lista.push((tabela, vec![coluna])),
                }
            }
            lista
        };
        let tabelas = |c: &Connection| -> Vec<(String, Vec<String>)> {
            // Parecer 58, M-2: cada linha como a lista dos valores (`quote` de cada coluna); o erro aparece.
            da_35
                .iter()
                .map(|(t, colunas)| {
                    let expr =
                        colunas.iter().map(|k| format!("quote(\"{k}\")")).collect::<Vec<_>>().join(" || ',' || ");
                    let mut linhas: Vec<String> = c
                        .prepare(&format!("SELECT {expr} FROM \"{t}\""))
                        .unwrap()
                        .query_map([], |l| l.get(0))
                        .unwrap()
                        .collect::<Result<_, _>>()
                        .unwrap();
                    linhas.sort();
                    (t.clone(), linhas)
                })
                .collect()
        };
        // A loja volta à estrutura 35 de verdade, sem o que as tabelas de depois anotaram no registro e nas marcas.
        drop(a);
        estrutura::refazer_na_estrutura(&ca, 35);
        let a = Connection::open(&ca).unwrap();
        estrutura::registrar_funcoes(&a).unwrap();
        a.execute_batch(
            "DELETE FROM alteracao WHERE tabela NOT IN (SELECT name FROM sqlite_master WHERE type = 'table')
                 OR tabela = 'trabalho';
             DELETE FROM config WHERE chave = 'sync_inicio:trabalho' OR (chave LIKE 'sync_inicio:%'
                AND substr(chave, 13) NOT IN (SELECT name FROM sqlite_master WHERE type = 'table'));",
        )
        .unwrap();
        drop(a);
        // A cópia antes da foto (ela pode gravar registros dela; a foto é do banco que a 0036 vai encontrar).
        let copia_35 = copia_de_antes(&ca);
        let antes = tabelas(&Connection::open(&ca).unwrap());
        assert!(antes.iter().any(|(t, l)| t == "usuario" && !l.is_empty()), "a comparação tem linhas de verdade");
        recusadas_por_serem_de_antes(&pasta, &ca, &copia_35);
        let _antigas = banco::estruturas_antigas_neste_teste();
        // Abrir migra para a 36: o que existia fica igual, e a `loja_livres` nasce vazia.
        let a = Banco::abrir(&ca).unwrap();
        let v: i64 = a.conn.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        assert_eq!(v as usize, estrutura::versao_da_estrutura());
        // 016 T081 F4: a abertura grava a marca `sync_inicio:trabalho` (a `trabalho` passou a viajar, e as linhas
        // dela viram alteração uma vez); é a única linha nova esperada.
        let mut depois = tabelas(&a.conn);
        // As tabelas de depois da 35 ficam fora da foto. A `conta_uso` (0048) nasce com uma linha para cada cadastro.
        let uso: Vec<String> = a
            .conn
            .prepare("SELECT tipo FROM conta_uso")
            .unwrap()
            .query_map([], |l| l.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let cadastros = &antes.iter().find(|(t, _)| t == "usuario").unwrap().1;
        assert_eq!(uso.len(), cadastros.len(), "a contagem dos dias sem uso começa para todos: {uso:?}");
        assert!(uso.iter().all(|l| l == "inicio"), "{uso:?}");
        for (t, linhas) in depois.iter_mut().filter(|(t, _)| t == "alteracao" || t == "config") {
            let marca = if t == "config" { "'sync_inicio:conta_uso'," } else { "'conta_uso'" };
            let quantas = linhas.len();
            linhas.retain(|l| !l.contains(marca));
            let esperadas = if t == "config" { 1 } else { uso.len() };
            assert_eq!(quantas - linhas.len(), esperadas, "{t}: cada linha vai uma vez para os outros caixas");
        }
        // A numeração das alterações andou só por essas linhas.
        let numeros = depois.iter_mut().filter(|(t, _)| t == "sqlite_sequence").flat_map(|(_, linhas)| linhas);
        for linha in numeros {
            if let Some(n) = linha.strip_prefix("'alteracao',") {
                *linha = format!("'alteracao',{}", n.parse::<usize>().unwrap() - uso.len());
            }
        }
        // Cada tabela que nasceu depois e viaja deixa a marca dela, e só isso.
        for linhas in depois.iter_mut().filter(|(t, _)| t == "config").map(|(_, l)| l) {
            linhas.retain(|l| {
                l.strip_prefix("'sync_inicio:")
                    .and_then(|x| x.split('\'').next())
                    .is_none_or(|tabela| tabela != "trabalho" && da_35.iter().any(|(t, _)| t == tabela))
            });
        }
        assert_eq!(depois, antes, "a 0036 não muda o que existia");
        let livres: i64 = a.conn.query_row("SELECT COUNT(*) FROM loja_livres", [], |l| l.get(0)).unwrap();
        assert_eq!(livres, 0);
        drop(a);
        // A cópia da 35 restaura na 36.
        let mut a = Banco::abrir(&ca).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia_35, false, "1111").expect("a cópia da 35 restaura");
        let a = Banco::abrir(&ca).unwrap();
        let livres: i64 = a.conn.query_row("SELECT COUNT(*) FROM loja_livres", [], |l| l.get(0)).unwrap();
        assert_eq!(livres, 0, "nenhuma ação livre até um gerente salvar");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// B2: a cópia da 36 conserva venda, pagamento, baixa, operação e dois trabalhos com a mesma chave.
    #[test]
    fn t092_estrutura_36_reconcilia_ao_abrir_e_restaurar() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("t092-b2-36");
        let caminho = pasta.join("rustinho.db");
        let mut antiga = Connection::open(&caminho).unwrap();
        estrutura::registrar_funcoes(&antiga).unwrap();
        estrutura::migrar_ate(&mut antiga, 36).unwrap();
        config::gravar(&antiga, "dispositivo_id", "caixa-b2").unwrap();
        let mut b =
            Banco { conn: antiga, dispositivo: "caixa-b2".into(), caminho: Some(caminho.clone()), defeito: None };
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa B2", "1111");
        let bruno = crate::usuarios::criar(&b.conn, &b.dispositivo, "Bruno", "balcao-bruno-2026", true).unwrap().id;
        let antigo = "2020-01-01T00:00:00Z";
        let resumo = crate::recuperacao::sha256_hex("{}");
        for (id, alvo, chave) in [
            ("t-b2-1", "um", "chave-venda-b2"),
            ("t-b2-2", "dois", "chave-venda-b2"),
            ("t-b2-gerente", "quatro", "chave-gerente-b2"),
            ("t-b2-livre", "tres", "outra"),
        ] {
            b.conn
                .execute(
                    "INSERT INTO trabalho
                     (id, usuario_id, dispositivo_origem, tipo, alvo_id, estado_json, resumo_sha256,
                      chave_operacao, criado_em, atualizado_em)
                     VALUES (?1, ?2, 'caixa-b2', 'venda', ?3, '{}', ?4, ?5, ?6, ?6)",
                    params![id, &ana, alvo, &resumo, chave, antigo],
                )
                .unwrap();
        }
        let op = crate::operacoes::identificar("venda_concluir", "chave-venda-b2", &ana, &json!({}));
        let tx = b.conn.transaction().unwrap();
        tx.execute_batch(
            "INSERT INTO produto (id, codigo, nome, criado_em, atualizado_em, dispositivo)
             VALUES ('p-b2', 'B2', 'Peça B2', '2020-01-01T00:00:00Z', '2020-01-01T00:00:00Z', 'caixa-b2');
             INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em)
             VALUES ('s-b2', 'caixa-b2', 'Caixa B2', '2020-01-01T00:00:00Z');
             INSERT INTO venda (id, tipo, numero, dispositivo, caixa_nome, situacao, sessao_id,
                                subtotal, total, criado_em)
             VALUES ('v-b2', 'venda', 1, 'caixa-b2', 'Caixa B2', 'concluida', 's-b2',
                     3000, 3000, '2020-01-01T00:00:00Z');
             INSERT INTO venda_item (id, venda_id, ordem, produto_id, descricao, quantidade, preco, total)
             VALUES ('i-b2', 'v-b2', 1, 'p-b2', 'Peça B2', 1000, 3000, 3000);
             INSERT INTO venda_pagamento (id, venda_id, forma, valor)
             VALUES ('pg-b2', 'v-b2', 'dinheiro', 3000);
             INSERT INTO estoque_movimento (id, produto_id, quantidade, tipo, dispositivo, criado_em)
             VALUES ('e-b2-in', 'p-b2', 5000, 'inicial', 'caixa-b2', '2020-01-01T00:00:00Z'),
                    ('e-b2-out', 'p-b2', -1000, 'venda', 'caixa-b2', '2020-01-01T00:00:00Z');",
        )
        .unwrap();
        crate::operacoes::marcar(&tx, &op, &json!({"id": "v-b2", "tipo": "venda", "numero": 1})).unwrap();
        let op_gerente = crate::operacoes::identificar("venda_concluir", "chave-gerente-b2", &bruno, &json!({}));
        crate::operacoes::marcar(&tx, &op_gerente, &json!({"id": "v-b2", "tipo": "venda", "numero": 1})).unwrap();
        for chave in [&op.chave[..], &op_gerente.chave[..]] {
            tx.execute(
                "UPDATE operacao_feita SET feita_em = ?1, entregue = 1 WHERE chave = ?2",
                params![antigo, chave],
            )
            .unwrap();
        }
        tx.commit().unwrap();
        let contar = |c: &Connection, sql: &str| c.query_row(sql, [], |l| l.get::<_, i64>(0)).unwrap();
        let copia = copia_de_antes(&caminho);
        drop(b);
        // 0.9.20: desde a 44 esta loja é recusada fora dos testes; a subida é conferida sob a guarda deles.
        recusadas_por_serem_de_antes(&pasta, &caminho, &copia);
        let _antigas = banco::estruturas_antigas_neste_teste();

        let mut b = Banco::abrir(&caminho).unwrap();
        assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM operacao_feita"), 0, "a limpeza veio depois");
        assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM trabalho_conclusao"), 3);
        assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM trabalho WHERE tipo = 'venda' AND exige_conferencia = 1"), 4);
        assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM alteracao WHERE tabela = 'trabalho_conclusao'"), 3);
        let primeira = contar(&b.conn, "SELECT MIN(seq) FROM alteracao WHERE tabela = 'trabalho_conclusao'");
        let trabalho = contar(&b.conn, "SELECT MIN(seq) FROM alteracao WHERE tabela = 'trabalho'");
        assert!(primeira < trabalho, "a publicação inicial começa pelas proteções");
        for id in ["t-b2-1", "t-b2-2", "t-b2-gerente"] {
            let (_, resposta) = crate::operacoes::conclusao_do_trabalho(&b.conn, id).unwrap().unwrap();
            assert_eq!(resposta["id"], "v-b2");
            assert!(crate::operacoes::exigir_trabalho_livre(&b.conn, id, &ana, false, Some(&op)).is_err());
        }
        assert!(crate::operacoes::conclusao_do_trabalho(&b.conn, "t-b2-livre").unwrap().is_none());

        restaurar(&mut b.conn, Some(&caminho), &copia, false, "1111").unwrap();
        assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM trabalho WHERE tipo = 'venda' AND exige_conferencia = 1"), 4);
        assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM trabalho_conclusao"), 3);
        // Publicadas já na restauração, sem precisar reabrir.
        assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM alteracao WHERE tabela = 'trabalho_conclusao'"), 3);
        assert_eq!(crate::operacoes::reconciliar_antigas(&mut b.conn).unwrap(), 0);
        drop(b);
        let b = Banco::abrir(&caminho).unwrap();
        assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM trabalho_conclusao"), 3);
        assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM alteracao WHERE tabela = 'trabalho_conclusao'"), 3);
        assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM venda"), 1);
        assert_eq!(contar(&b.conn, "SELECT SUM(quantidade) FROM estoque_movimento WHERE produto_id = 'p-b2'"), 4000);
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T020, §10.3, M-7; a mutação L7): a cópia tem o item `livres` de geração 1 (o da loja nova); depois dela, um
    /// gerente salvou aqui o de geração 2. Pela restauração de verdade, o `juntar_linhas` traz os dois, e o
    /// `limpar_livres` deixa só o escolhido (o de geração 2). Sem a limpeza, ficavam duas linhas.
    #[test]
    fn t020_a_restauracao_fica_com_um_livres_so() {
        use crate::troca::protocolo4::acao::{self, Quem};
        use crate::troca::protocolo4::guardado;
        use crate::troca::protocolo4::registro_plano::Livres;
        let _trava = um_por_vez();
        let pasta = pasta_teste("t020-restaura-livres");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let raiz = guardado::raiz(&a.conn).unwrap().unwrap();
        let linhas =
            |c: &Connection| -> i64 { c.query_row("SELECT COUNT(*) FROM loja_livres", [], |l| l.get(0)).unwrap() };
        assert_eq!(linhas(&a.conn), 1, "a loja nasce com o item de geração 1");
        let copia = fazer(&ca, false).unwrap().arquivo;
        let ac = acao::abrir(&a.conn, "1111", Quem::SoDoUsuario(&ana)).unwrap();
        let novo = Livres::assinar(
            &ac.par_loja().unwrap(),
            &ac.par_conta().unwrap(),
            ac.conta,
            &raiz.loja_id,
            2,
            vec!["backup".into()],
            "2026-12-03T12:00:00Z",
        );
        let estado = guardado::contas(&a.conn, &raiz).unwrap();
        guardado::aplicar_livres(&a.conn, &raiz, &estado, std::slice::from_ref(&novo)).unwrap();
        assert_eq!(linhas(&a.conn), 1, "aqui, só o de geração 2");
        drop(a);
        let mut a = Banco::abrir(&ca).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        let a = Banco::abrir(&ca).unwrap();
        assert_eq!(linhas(&a.conn), 1, "a restauração fica com um item só");
        let estado = guardado::contas(&a.conn, &raiz).unwrap();
        assert_eq!(guardado::livres(&a.conn, &raiz, &estado).unwrap(), Some(novo), "o de geração 2");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn t020_restauracao_reconhece_conta_local_que_assinou_item_da_copia() {
        use crate::troca::protocolo4::acao::{self, Quem};
        use crate::troca::protocolo4::registro_plano::Livres;
        use crate::troca::protocolo4::{guardado, hex, ingresso};
        let _trava = um_por_vez();
        let pasta = pasta_teste("t020-conta-local-item-copia");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let ac = acao::abrir(&a.conn, "1111", Quem::SoDoUsuario(&ana)).unwrap();
        let raiz = ac.raiz.clone();
        let outro = Banco::em_memoria().unwrap();
        let entrada = ingresso::registro_da_entrada(&a.conn, &raiz).unwrap();
        ingresso::aplicar_entrada(&outro.conn, &entrada).unwrap();
        let bia = crate::usuarios::criar(&outro.conn, &outro.dispositivo, "Bia", "2222", true).unwrap().id;
        crate::usuarios::definir_gerente(&outro.conn, &bia, true).unwrap();
        acao::criar_conta(&outro.conn, &ac, &bia, "2222").unwrap();
        let ac_bia = acao::abrir(&outro.conn, "2222", Quem::SoDoUsuario(&bia)).unwrap();
        let item = Livres::assinar(
            &ac_bia.par_loja().unwrap(),
            &ac_bia.par_conta().unwrap(),
            ac_bia.conta,
            &raiz.loja_id,
            7,
            vec!["backup".into()],
            "2026-12-03T12:00:00Z",
        );
        // A cópia guarda o candidato; a criação da Bia só chega depois da cópia.
        a.conn
            .execute(
                "INSERT INTO loja_livres (resumo, conta, geracao, json) VALUES (?1, ?2, 7, ?3)",
                params![hex(&item.resumo()), hex(&item.conta), item.para_json().unwrap()],
            )
            .unwrap();
        let copia = fazer(&ca, false).unwrap().arquivo;
        crate::dados::excecao::com_excecao(&a.conn, || {
            Ok(a.conn.execute("DELETE FROM loja_livres WHERE resumo = ?1", [hex(&item.resumo())])?)
        })
        .unwrap();
        let (criacoes, eventos, _) = guardado::criacoes_e_eventos(&outro.conn).unwrap();
        for c in criacoes {
            guardado::guardar_criacao(&a.conn, &c).unwrap();
        }
        for e in eventos {
            guardado::guardar_evento(&a.conn, &e).unwrap();
        }
        drop(a);
        let mut a = Banco::abrir(&ca).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        let a = Banco::abrir(&ca).unwrap();
        assert_eq!(guardado::livres_guardados(&a.conn).unwrap(), vec![item]);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T020, parecer 58, M-1; §10.6 item 14b): a cópia traz o item legítimo Y (geração 2) e uma linha forjada no
    /// resumo do X deste computador (geração 5; o mesmo corpo, com a assinatura da loja trocada). Pela restauração de
    /// verdade, o X fica: a limpeza da cópia antes do `juntar_linhas` tira a forjada, e o X entra. Antes, o
    /// `INSERT OR IGNORE` deixava o X de fora, e a loja voltava ao Y.
    #[test]
    fn t020_a_copia_com_livres_forjado_no_resumo_do_local_nao_tira_o_legitimo() {
        use crate::troca::protocolo4::acao::{self, Quem};
        use crate::troca::protocolo4::guardado;
        use crate::troca::protocolo4::registro_plano::Livres;
        let _trava = um_por_vez();
        let pasta = pasta_teste("t020-livres-forjado");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let raiz = guardado::raiz(&a.conn).unwrap().unwrap();
        let ac = acao::abrir(&a.conn, "1111", Quem::SoDoUsuario(&ana)).unwrap();
        let item = |geracao: u32| {
            Livres::assinar(
                &ac.par_loja().unwrap(),
                &ac.par_conta().unwrap(),
                ac.conta,
                &raiz.loja_id,
                geracao,
                vec!["backup".into()],
                "2026-12-03T12:00:00Z",
            )
        };
        let (y, x) = (item(2), item(5));
        let estado = guardado::contas(&a.conn, &raiz).unwrap();
        guardado::aplicar_livres(&a.conn, &raiz, &estado, std::slice::from_ref(&y)).unwrap();
        let mut forjado = x.clone();
        forjado.assinatura_loja[0] ^= 1;
        assert_eq!(forjado.resumo(), x.resumo(), "o mesmo resumo (as assinaturas não entram nele)");
        a.conn
            .execute(
                "INSERT INTO loja_livres (resumo, conta, geracao, json) VALUES (?1, ?2, 5, ?3)",
                rusqlite::params![
                    crate::troca::protocolo4::hex(&x.resumo()),
                    crate::troca::protocolo4::hex(&x.conta),
                    forjado.para_json().unwrap()
                ],
            )
            .unwrap();
        let copia = fazer(&ca, false).unwrap().arquivo;
        // Aqui, depois da cópia: a forjada sai, e o X legítimo vence.
        crate::dados::excecao::com_excecao(&a.conn, || Ok(a.conn.execute("DELETE FROM loja_livres", [])?)).unwrap();
        guardado::aplicar_livres(&a.conn, &raiz, &estado, std::slice::from_ref(&x)).unwrap();
        assert_eq!(guardado::livres(&a.conn, &raiz, &estado).unwrap(), Some(x.clone()));
        drop(a);
        let mut a = Banco::abrir(&ca).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        let a = Banco::abrir(&ca).unwrap();
        let estado = guardado::contas(&a.conn, &raiz).unwrap();
        assert_eq!(guardado::livres(&a.conn, &raiz, &estado).unwrap(), Some(x.clone()), "o X deste computador fica");
        let linhas: Vec<String> = a
            .conn
            .prepare("SELECT json FROM loja_livres")
            .unwrap()
            .query_map([], |l| l.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(linhas, vec![x.para_json().unwrap()], "só o X, com o JSON legítimo");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T016, parecer 54, M-1): a cópia tem, no resumo de um evento que **não é saída** (uma passagem) e que este
    /// computador guardou depois, uma linha marcada como saída com o JSON ilegível. A limpeza antes do `juntar_linhas`
    /// a tira, e o evento deste computador entra; sem ela, o PK ficava ocupado e a limpeza de depois deixava o evento
    /// sumir.
    #[test]
    fn t016_a_restauracao_limpa_antes_de_juntar() {
        use crate::troca::protocolo4::acao::{self, Quem};
        use crate::troca::protocolo4::contas::{CorpoEvento, Evento};
        use crate::troca::protocolo4::loja::{self, publica_de, Cadeados, Finalidade, Pacote};
        use crate::troca::protocolo4::{guardado, hex};
        let _trava = um_por_vez();
        let pasta = pasta_teste("t016-limpa-antes");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let raiz = guardado::raiz(&a.conn).unwrap().unwrap();
        let ac = acao::abrir(&a.conn, "1111", Quem::SoDoUsuario(&ana)).unwrap();
        let ponta = guardado::contas(&a.conn, &raiz).unwrap().ponta(&ac.conta).unwrap();
        // Um conjunto de cadeados novo da Ana (um evento comum, que não é saída).
        let pac = Pacote::novo().unwrap();
        let fechado =
            loja::fechar(&pac, "outra", Finalidade::Senha, &raiz.loja_id, &publica_de(&pac.par_conta().unwrap()))
                .unwrap();
        let corpo = CorpoEvento::Cadeados(Cadeados::novo(vec![(Finalidade::Senha, fechado)]).unwrap());
        let e = Evento::assinar(&ac.par_conta().unwrap(), ac.conta, ponta, corpo, "2026-12-03T00:00:00Z");
        let r = hex(&e.resumo());
        let disfarce = "INSERT INTO conta_evento (resumo, conta, posicao, anterior, tipo, json, recebido_em) \
                        VALUES (?1, ?2, 9, ?3, 'sair_da_loja', 'x', '2026-12-03T00:00:00Z')";
        a.conn.execute(disfarce, rusqlite::params![r, hex(&ac.conta), hex(&[9; 32])]).unwrap();
        let copia = fazer(&ca, false).unwrap().arquivo;
        crate::dados::excecao::com_excecao(&a.conn, || {
            Ok(a.conn.execute("DELETE FROM conta_evento WHERE resumo = ?1", [&r])?)
        })
        .unwrap();
        guardado::aplicar(&a.conn, &raiz, &[], std::slice::from_ref(&e), &[], &[]).unwrap();
        let tem = |c: &Connection| -> Option<String> {
            c.query_row("SELECT json FROM conta_evento WHERE resumo = ?1", [&r], |l| l.get(0)).optional().unwrap()
        };
        assert_eq!(tem(&a.conn), Some(e.para_json().unwrap()), "o evento vale aqui");
        drop(a);
        let mut a = Banco::abrir(&ca).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        let a = Banco::abrir(&ca).unwrap();
        assert_eq!(tem(&a.conn), Some(e.para_json().unwrap()), "o evento deste computador continua");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// M2 da revisão intermediária: com a linha-raiz deste computador ilegível (mexida por fora, ou um bit estragado), a
    /// restauração, que é o remédio que a mensagem manda usar, continua funcionando: ela não compara a loja, a cópia de
    /// antes usa o cabeçalho da cópia que entra, e a conferência da cópia também funciona.
    #[test]
    fn beta_restaurar_com_a_linha_raiz_ilegivel() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-raiz-ilegivel");
        let (ca, a, _, _) = beta_loja(&pasta, "a");
        let copia = fazer(&ca, false).unwrap().arquivo;
        let raiz = crate::troca::protocolo4::guardado::raiz(&a.conn).unwrap().unwrap();
        let mut mexida = raiz.clone();
        mexida.criada_em = "2099-01-01T00:00:00Z".into();
        let json = serde_json::to_string(&mexida).unwrap();
        crate::dados::excecao::com_excecao(&a.conn, || Ok(a.conn.execute("UPDATE loja_raiz SET json = ?1", [json])?))
            .unwrap();
        assert!(crate::troca::protocolo4::guardado::raiz(&a.conn).is_err(), "a linha-raiz ficou ilegível");
        let erro = conferir(&a.conn, Path::new(&copia), "incorreta").unwrap_err();
        assert_eq!(erro.nome_do_campo(), Some("senha"));
        conferir(&a.conn, Path::new(&copia), "1111").expect("a conferência da cópia funciona");
        assert!(crate::troca::protocolo4::guardado::raiz(&a.conn).is_err(), "conferir não restaura");
        // B-8 da revisão curta: com a linha-raiz ilegível, nenhuma pública (nem a da `config`).
        config::gravar(&a.conn, "backup_publica", &hex(&[1; 32])).unwrap();
        assert_eq!(publica_da_loja(&a.conn).unwrap(), None);
        // B-6 da revisão curta: a cópia de antes da Beta continua recusada, mesmo com a linha-raiz ilegível, e sem
        // abrir o corpo (com uma senha errada, a recusa é a "antes da Beta", e não a da senha).
        let velha = pasta.join("rustinho-20261128-165538-caixa1.rbk");
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/amostras_beta/v0918_copia.rbk"), &velha)
            .unwrap();
        drop(a);
        let mut a = Banco::abrir(&ca).unwrap();
        let e = restaurar(&mut a.conn, Some(&ca), &velha.display().to_string(), false, "senha errada").unwrap_err();
        assert_eq!(e.nome_do_campo(), Some(estrutura::CAMPO_ANTES_DA_BETA), "{e}");
        drop(a);
        let mut a = Banco::abrir(&ca).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").expect("a restauração é o remédio");
        let a = Banco::abrir(&ca).unwrap();
        assert_eq!(crate::troca::protocolo4::guardado::raiz(&a.conn).unwrap().as_ref(), Some(&raiz));
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// B-5 do parecer 114: na loja sem nenhuma conta de gerente (a Ana deixou de ser gerente depois da cópia), a
    /// restauração guarda a cópia de antes com o cabeçalho da cópia que entra, e ela abre com a senha da Ana. Antes,
    /// saía sem cadeado nenhum, e o "voltar" oferecia uma cópia que ninguém abria.
    #[test]
    fn t023_a_copia_de_antes_da_loja_sem_gerente_abre() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("t023-antes-sem-gerente");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let copia = fazer(&ca, false).unwrap().arquivo;
        crate::dados::excecao::com_excecao(&a.conn, || {
            Ok(a.conn.execute("UPDATE usuario SET gerente = 0 WHERE id = ?1", [&ana])?)
        })
        .unwrap();
        assert!(tipo4::montar(&a.conn).unwrap().unwrap().contas.is_empty(), "a loja ficou sem conta de gerente");
        // Na mesma conexão: reabrir o banco devolveria a marca de gerente pelo registro (T018), e o caso sumiria.
        let mut a = a;
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        drop(a);
        let a = Banco::abrir(&ca).unwrap();
        let lista = listar(&ajustes(&a.conn, Some(&ca)).unwrap().pasta);
        let de_antes = lista.iter().find(|c| c.antes).expect("a cópia de antes foi guardada");
        let cab = tipo4::do_arquivo(Path::new(&de_antes.caminho)).expect("a cópia de antes é tipo 4");
        assert!(!cab.contas.is_empty(), "a cópia de antes tem o cadeado da Ana");
        conferir(&a.conn, Path::new(&de_antes.caminho), "1111").expect("a cópia de antes abre com a senha da Ana");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// B4 da revisão intermediária (G5 na leitura): um cabeçalho com uma conta que o banco de dentro não tem (a Bia,
    /// criada depois da cópia do banco) é recusado, mesmo abrindo com a senha dela.
    #[test]
    fn beta_cabecalho_com_conta_que_o_banco_nao_tem() {
        use crate::troca::protocolo4::acao::{self, Quem};
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-b4");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let copia_sem_bia = fazer(&ca, false).unwrap().arquivo;
        let bia = crate::usuarios::criar(&a.conn, &a.dispositivo, "Bia", "2222", true).unwrap().id;
        crate::usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
        let ac = acao::abrir(&a.conn, "1111", Quem::SoDoUsuario(&ana)).unwrap();
        acao::criar_conta(&a.conn, &ac, &bia, "2222").unwrap();
        drop(ac);
        let cab_com_bia = tipo4::montar(&a.conn).unwrap().unwrap();
        assert_eq!(cab_com_bia.contas.len(), 2);
        let mut zip = Vec::new();
        desembrulhar(Path::new(&copia_sem_bia), &mut zip, &Como::Senha { senha: "1111", acessos: &[], contas: &[] })
            .unwrap();
        let zip_p = pasta.join("zip_sem_bia");
        std::fs::write(&zip_p, &zip).unwrap();
        let falso = pasta.join("falso.rbk");
        let mut saida = std::fs::File::create(&falso).unwrap();
        embrulhar(&zip_p, &mut saida, None, &[], Some(&cab_com_bia)).unwrap();
        drop(saida);
        let (cv, mut v) = beta_vazio(&pasta, "vazio");
        let e = restaurar(&mut v.conn, Some(&cv), &falso.display().to_string(), false, "2222").unwrap_err();
        assert_eq!(e.to_string(), TEXTO_COPIA_ESTRAGADA);
        drop(a);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// F4 sozinho (a T19 das mutações da revisão intermediária): o banco de dentro com as contas certas, mas sem a
    /// linha-raiz (apagada por fora), é recusado. Aqui o B4 (as contas do cabeçalho no banco de dentro) passa, e só a
    /// conferência da linha-raiz de dentro pega.
    #[test]
    fn beta_banco_de_dentro_sem_a_linha_raiz() {
        assert_eq!(
            restaurar_com_o_banco_de_dentro_mexido("beta-f4-sozinho", "DELETE FROM loja_raiz"),
            TEXTO_COPIA_ESTRAGADA
        );
    }

    /// 010 (T009, P4; B-2 da revisão 16): a cópia com a linha-raiz de dentro ilegível é recusada com o texto que diz
    /// isso (antes, "estragada").
    #[test]
    fn t009_a_copia_com_o_registro_ilegivel() {
        let e =
            restaurar_com_o_banco_de_dentro_mexido("t009-raiz-ilegivel", "UPDATE loja_raiz SET json = '{\"x\": 1}'");
        assert_eq!(e, TEXTO_COPIA_COM_O_REGISTRO_ILEGIVEL);
    }

    /// Uma cópia verdadeira de uma loja da Beta cujo banco de dentro recebeu o `sql` (por fora, pela exceção); o texto da
    /// recusa ao restaurá-la num computador vazio (que fica como estava).
    fn restaurar_com_o_banco_de_dentro_mexido(nome: &str, sql: &str) -> String {
        use std::io::{Read as _, Write as _};
        let _trava = um_por_vez();
        let pasta = pasta_teste(nome);
        let (ca, a, _, _) = beta_loja(&pasta, "a");
        let copia = fazer(&ca, false).unwrap().arquivo;
        let cab = tipo4::montar(&a.conn).unwrap().unwrap();
        let mut zip = Vec::new();
        desembrulhar(Path::new(&copia), &mut zip, &Como::Senha { senha: "1111", acessos: &[], contas: &[] }).unwrap();
        // Tira o banco de dentro do zip, apaga a linha-raiz dele e monta o zip de novo.
        let mut arquivo = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
        let mut partes: Vec<(String, Vec<u8>)> = Vec::new();
        for i in 0..arquivo.len() {
            let mut f = arquivo.by_index(i).unwrap();
            let mut b = Vec::new();
            f.read_to_end(&mut b).unwrap();
            partes.push((f.name().unwrap().to_string(), b));
        }
        let db_tmp = pasta.join("de_dentro.db");
        std::fs::write(&db_tmp, &partes.iter().find(|(n, _)| n == "rustinho.db").unwrap().1).unwrap();
        {
            let c = Connection::open(&db_tmp).unwrap();
            estrutura::registrar_funcoes(&c).unwrap();
            crate::dados::excecao::com_excecao(&c, || Ok(c.execute(sql, [])?)).unwrap();
            c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA journal_mode = DELETE;").unwrap();
        }
        let novo_db = std::fs::read(&db_tmp).unwrap();
        let mut novo = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut novo);
            let opcoes = zip::write::SimpleFileOptions::default();
            for (n, b) in &partes {
                z.start_file(n.as_str(), opcoes).unwrap();
                z.write_all(if n == "rustinho.db" { &novo_db } else { b }).unwrap();
            }
            z.finish().unwrap();
        }
        let zip_p = pasta.join("zip_sem_raiz");
        std::fs::write(&zip_p, novo.into_inner()).unwrap();
        let falso = pasta.join("falso.rbk");
        let mut saida = std::fs::File::create(&falso).unwrap();
        embrulhar(&zip_p, &mut saida, None, &[], Some(&cab)).unwrap();
        drop(saida);
        let (cv, mut v) = beta_vazio(&pasta, "vazio");
        let e = restaurar(&mut v.conn, Some(&cv), &falso.display().to_string(), false, "1111").unwrap_err();
        assert!(crate::troca::protocolo4::guardado::raiz(&v.conn).unwrap().is_none(), "nada mudou");
        drop(a);
        let _ = std::fs::remove_dir_all(&pasta);
        e.to_string()
    }

    /// B1 da revisão intermediária (F5): a pasta do caixa no Drive usa o `loja_id` da linha-raiz, e não o da `config` (que
    /// um caixa roubado poderia gravar pela troca).
    #[test]
    fn beta_pasta_do_caixa_pela_linha_raiz() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-b1");
        let (_ca, a, _, _) = beta_loja(&pasta, "a");
        config::gravar(&a.conn, "loja_id", "0193eeee-eeee-7eee-eeee-eeeeeeeeeeee").unwrap();
        let raiz = crate::troca::protocolo4::guardado::raiz(&a.conn).unwrap().unwrap();
        let p = pasta_do_caixa(&a.conn).unwrap().unwrap();
        assert!(p.contains(&raiz.loja_id), "{p}");
        assert!(!p.contains("0193eeee"), "{p}");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// B8 da revisão intermediária: um computador com loja pelo caminho de antes (com usuários e sem a linha-raiz) não
    /// recebe a cópia de uma loja da Beta.
    #[test]
    fn beta_copia_tipo4_num_computador_de_antes_com_usuarios() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-b8");
        let (cx, _x, _, _) = beta_loja(&pasta, "x");
        let copia = fazer(&cx, false).unwrap().arquivo;
        let co = pasta.join("o").join("rustinho.db");
        std::fs::create_dir_all(co.parent().unwrap()).unwrap();
        let mut o = Banco::abrir(&co).unwrap();
        crate::faixas::para_testes::configurar(&o, "Caixa O", 0);
        let e = restaurar(&mut o.conn, Some(&co), &copia, false, "1111").unwrap_err();
        assert_eq!(e.to_string(), TEXTO_COPIA_DE_OUTRA_LOJA);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// B10 da revisão intermediária: as boas-vindas não listam uma cópia tipo 4 com o banco de estrutura de antes da Beta
    /// (34); e, sem nenhuma conta de gerente ativo, a cópia não é feita (os antigos ficam).
    #[test]
    fn beta_da_beta_pela_estrutura_e_sem_conta_nao_faz() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-b10");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let copia = fazer(&ca, false).unwrap().arquivo;
        assert!(da_beta(Path::new(&copia)));
        let mut cab = tipo4::montar(&a.conn).unwrap().unwrap();
        cab.estrutura = 34;
        let mut zip = Vec::new();
        desembrulhar(Path::new(&copia), &mut zip, &Como::Senha { senha: "1111", acessos: &[], contas: &[] }).unwrap();
        let zip_p = pasta.join("zip");
        std::fs::write(&zip_p, &zip).unwrap();
        let velha = pasta.join("velha.rbk");
        let mut saida = std::fs::File::create(&velha).unwrap();
        embrulhar(&zip_p, &mut saida, None, &[], Some(&cab)).unwrap();
        drop(saida);
        assert!(!da_beta(&velha), "estrutura 34: não é da Beta");
        // Sem gerente ativo com conta (só fica um gerente que chegou pela troca, sem a chave da loja).
        let ze = crate::usuarios::criar(&a.conn, &a.dispositivo, "Zé", "4444", true).unwrap().id;
        crate::usuarios::definir_gerente(&a.conn, &ze, true).unwrap();
        crate::usuarios::definir_gerente(&a.conn, &ana, false).unwrap();
        let e = fazer(&ca, false).unwrap_err();
        assert!(e.to_string().contains("nenhum gerente"), "{e}");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// G4 e F3: a cópia de outra loja é recusada antes da senha; a de antes da Beta (tipo 3), num computador da Beta,
    /// é recusada sem abrir o corpo, com o texto das cópias.
    #[test]
    fn beta_copia_de_outra_loja_e_de_antes_da_beta() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-outra-loja");
        let (ca, mut a, _, _) = beta_loja(&pasta, "a");
        let (cx, _x, _, _) = beta_loja(&pasta, "x");
        let copia_x = fazer(&cx, false).unwrap().arquivo;
        let e = conferir(&a.conn, Path::new(&copia_x), "1111").unwrap_err();
        assert_eq!(e.to_string(), TEXTO_COPIA_DE_OUTRA_LOJA);
        let e = restaurar(&mut a.conn, Some(&ca), &copia_x, false, "senha que nem é conferida").unwrap_err();
        assert_eq!(e.to_string(), TEXTO_COPIA_DE_OUTRA_LOJA);
        // Uma cópia do formato de antes da Beta (o tipo 3: a recusa vem antes de abrir o corpo). T006b (P6): o
        // caminho de antes não gera mais o tipo 3; o arquivo é montado à mão, só com o começo.
        let copia_o = pasta.join("antes-da-beta.rbk");
        let mut bytes = MAGICA.to_vec();
        bytes.push(3);
        bytes.extend([7u8; 200]);
        std::fs::write(&copia_o, &bytes).unwrap();
        assert_eq!(tipo_do_arquivo(&copia_o), Some(3));
        let copia_o = copia_o.display().to_string();
        let e = restaurar(&mut a.conn, Some(&ca), &copia_o, false, "1234").unwrap_err();
        assert_eq!(e.nome_do_campo(), Some(estrutura::CAMPO_ANTES_DA_BETA));
        assert_eq!(e.to_string(), TEXTO_COPIA_ANTES_DA_BETA);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// F4: um arquivo com o cabeçalho de uma loja e o banco de outra (montado com o `embrulhar`, para a cifra bater) é
    /// recusado antes do `restore`, e nada muda no computador.
    #[test]
    fn beta_cabecalho_de_uma_loja_com_o_banco_de_outra() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-f4");
        let (ca, a, _, _) = beta_loja(&pasta, "a");
        let (cx, _x, _, _) = beta_loja(&pasta, "x");
        let copia_x = fazer(&cx, false).unwrap().arquivo;
        // O zip de dentro da cópia de X.
        let mut zip = Vec::new();
        desembrulhar(Path::new(&copia_x), &mut zip, &Como::Senha { senha: "1111", acessos: &[], contas: &[] }).unwrap();
        let zip_x = pasta.join("zip_x");
        std::fs::write(&zip_x, &zip).unwrap();
        // Embrulhado com o cabeçalho de A.
        let cab_a = tipo4::montar(&a.conn).unwrap().unwrap();
        let falso = pasta.join("falso.rbk");
        let mut saida = std::fs::File::create(&falso).unwrap();
        embrulhar(&zip_x, &mut saida, None, &[], Some(&cab_a)).unwrap();
        drop(saida);
        let (cv, mut v) = beta_vazio(&pasta, "vazio");
        let e = restaurar(&mut v.conn, Some(&cv), &falso.display().to_string(), false, "1111").unwrap_err();
        assert_eq!(e.to_string(), TEXTO_COPIA_ESTRAGADA);
        let e = conferir(&a.conn, &falso, "1111").expect_err("SER-06 conferiu o conteúdo de outra loja");
        assert_eq!(e.to_string(), TEXTO_COPIA_ESTRAGADA);
        assert!(crate::troca::protocolo4::guardado::raiz(&v.conn).unwrap().is_none(), "nada mudou");
        drop(a);
        let _ = std::fs::remove_file(&ca);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// G5: o cabeçalho truncado e o inflado (um tamanho acima do teto do cabeçalho, recusado antes de alocar) não abrem; um
    /// cabeçalho mexido (um cadeado tirado) faz a cópia não abrir, porque a chave do arquivo leva o resumo dele.
    #[test]
    fn beta_cabecalho_truncado_inflado_e_mexido() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-g5");
        let (ca, _a, _, _) = beta_loja(&pasta, "a");
        let copia = fazer(&ca, false).unwrap().arquivo;
        let bytes = std::fs::read(&copia).unwrap();
        let (cv, mut v) = beta_vazio(&pasta, "vazio");
        let tentar = |v: &mut Banco, nome: &str, b: &[u8]| -> Resultado<Info> {
            let p = pasta.join(nome);
            std::fs::write(&p, b).unwrap();
            restaurar(&mut v.conn, Some(&cv), &p.display().to_string(), false, "1111")
        };
        assert!(tentar(&mut v, "cortado.rbk", &bytes[..9 + 4 + 20]).is_err());
        let mut inflado = bytes.clone();
        inflado[9..13].copy_from_slice(&(2 * tipo4::CABECALHO_MAXIMO as u32).to_be_bytes());
        // Recusado pelo tamanho declarado, antes de alocar e de ler o resto.
        assert_eq!(tipo4::ler(&mut &inflado[9..]).unwrap_err().to_string(), tipo4::TEXTO_CABECALHO_GRANDE);
        assert!(tentar(&mut v, "inflado.rbk", &inflado).is_err());
        // Mexido: o mesmo cabeçalho sem a conta da Ana (o JSON reescrito com o mesmo tamanho declarado de antes não
        // vale; aqui, com o tamanho certo do novo).
        let tamanho = u32::from_be_bytes(bytes[9..13].try_into().unwrap()) as usize;
        let mut cab: tipo4::Cabecalho = serde_json::from_slice(&bytes[13..13 + tamanho]).unwrap();
        cab.estrutura += 1;
        let novo = serde_json::to_vec(&cab).unwrap();
        let mut mexido = bytes[..9].to_vec();
        mexido.extend_from_slice(&(novo.len() as u32).to_be_bytes());
        mexido.extend_from_slice(&novo);
        mexido.extend_from_slice(&bytes[13 + tamanho..]);
        assert!(tentar(&mut v, "mexido.rbk", &mexido).is_err(), "o cabeçalho mexido não abre a cópia");
        assert!(tentar(&mut v, "boa.rbk", &bytes).is_ok(), "a original abre");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// §7: a cópia é cifrada para a pública das cópias da linha-raiz, mesmo depois que um caixa grava outra
    /// `backup_publica` (um caixa roubado não troca a chave das cópias).
    #[test]
    fn beta_copia_usa_a_chave_da_linha_raiz() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-chave");
        let (ca, a, _, _) = beta_loja(&pasta, "a");
        let outra: [u8; 32] = aleatorio().unwrap();
        config::gravar(&a.conn, "backup_publica", &hex(&publica_de(&outra))).unwrap();
        let copia = fazer(&ca, false).unwrap().arquivo;
        let cab = tipo4::do_arquivo(Path::new(&copia)).unwrap();
        let raiz = crate::troca::protocolo4::guardado::raiz(&a.conn).unwrap().unwrap();
        assert_eq!(cab.raiz.publica_copias, raiz.publica_copias);
        assert_ne!(raiz.publica_copias, publica_de(&outra));
        let (cv, mut v) = beta_vazio(&pasta, "vazio");
        restaurar(&mut v.conn, Some(&cv), &copia, false, "1111").unwrap();
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn dad02_outra_copia_no_futuro_pede_nova_conferencia_mesmo_antes_da_maior_data() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let pausa = || config::ler(c, PAUSA_LIMPEZA).unwrap().unwrap();
        let conferir = |nomes: &[String]| conferir_datas_da_limpeza(c, nomes, "20270101", "pasta").unwrap();
        let mut nomes = vec!["rustinho-20270130-120000-caixa1.rbk".to_owned()];
        assert!(!conferir(&nomes));
        retomar_limpeza(c, &pausa()).unwrap();
        assert!(conferir(&nomes));
        nomes.push("rustinho-20270115-120000-caixa1.rbk".into());
        assert!(!conferir(&nomes), "a segunda cópia também precisa de conferência");
        let anterior = pausa();
        nomes.push("rustinho-20270115-140000-caixa1.rbk".into());
        assert!(!conferir(&nomes));
        assert!(retomar_limpeza(c, &anterior).is_err());
        retomar_limpeza(c, &pausa()).unwrap();
        nomes.reverse();
        assert!(conferir(&nomes));
        assert!(conferir_datas_da_limpeza(c, &nomes, "20270120", "pasta").unwrap());
    }

    #[test]
    fn dad02_nao_limpar_ate_o_gerente_confirmar() {
        let _trava = um_por_vez();
        for modo in ["futura", "8", "7"] {
            let pasta = pasta_teste(&format!("dad02-{modo}"));
            let (caminho, b, _, _) = beta_loja(&pasta, "local");
            let local = ajustes(&b.conn, Some(&caminho)).unwrap().pasta;
            let feita = fazer(&caminho, false).unwrap().arquivo;
            let vencida = local.join("rustinho-20200101-120000-caixa1-antes.rbk");
            std::fs::copy(&feita, &vencida).unwrap();
            if modo == "futura" {
                std::fs::copy(&feita, local.join("rustinho-20990101-120000-caixa1.rbk")).unwrap();
            } else {
                let data: String = b
                    .conn
                    .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ','now','-' || ?1 || ' days')", [modo], |l| l.get(0))
                    .unwrap();
                config::gravar(&b.conn, "backup_ultimo", &data).unwrap();
            }
            fazer(&caminho, false).unwrap();
            assert_eq!(vencida.exists(), modo != "7", "{modo}");
            if modo != "7" {
                fazer(&caminho, false).unwrap();
                assert!(vencida.is_file());
                let v = resumo(&b.conn, Some(&caminho), false).unwrap();
                assert_eq!(v["limpezaSuspensa"], true);
                assert!(retomar_limpeza(&b.conn, "outra").is_err());
                retomar_limpeza(&b.conn, v["pausaLimpeza"].as_str().unwrap()).unwrap();
                fazer(&caminho, false).unwrap();
                assert!(!vencida.exists());
                if modo == "futura" {
                    assert!(local.join("rustinho-20990101-120000-caixa1.rbk").is_file());
                }
            }
        }
    }

    #[test]
    fn com14_reabrir_com_raiz_ilegivel_exige_gerente_atual_sem_dar_sessao() {
        use crate::troca::protocolo4::{acao, guardado};
        let _trava = um_por_vez();
        let pasta = pasta_teste("com14-reabertura");
        let (caminho, b, u, codigo) = beta_loja(&pasta, "teste");
        let id = crate::nota_fiscal::criar_rascunho(&b.conn, &b.dispositivo, &u, 2, 65, 1, None, 100, "", "").unwrap();
        crate::nota_fiscal::marcar_enviada(&b.conn, &u, &id).unwrap();
        let copia = fazer(&caminho, false).unwrap().arquivo;
        let ac = acao::abrir(&b.conn, "1111", acao::Quem::SoDoUsuario(&u)).unwrap();
        acao::trocar_senha(&b.conn, &ac, "3333").unwrap();
        drop(ac);
        b.conn
            .execute(
                "UPDATE nota_fiscal_evento SET id=?1 WHERE nota_id=?2 AND para='enviada'",
                params![tempo::novo_id(), id],
            )
            .unwrap();
        // O seletor da entrada fornece o arquivo, já decodificado uma vez.
        let externa = pasta.join("Cópias %20");
        std::fs::create_dir_all(&externa).unwrap();
        let destino = externa.join(Path::new(&copia).file_name().unwrap());
        std::fs::copy(&copia, &destino).unwrap();
        let mut pedido = json!({"arquivo":destino,"gerente":u,"senha":"3333"});
        drop(b);
        let chamar = |s: &mut crate::Servico, comando: &str, dados: &Value| -> Value {
            serde_json::from_str(&s.chamar(comando, &dados.to_string())).unwrap()
        };
        let mut s = crate::Servico::abrir_para_teste(&caminho, false).unwrap();
        assert_eq!(chamar(&mut s, "inicio_restaurar", &pedido)["ok"], false, "loja íntegra");
        let conn = &s.banco_para_teste().conn;
        crate::dados::excecao::com_excecao(conn, || Ok(conn.execute("UPDATE loja_raiz SET json='x'", [])?)).unwrap();
        drop(s);
        let mut s = crate::Servico::abrir_para_teste(&caminho, false).unwrap();
        let estado = chamar(&mut s, "estado", &json!({}));
        assert_eq!(estado["dados"]["repararRegistro"], true, "{estado}");
        assert!(estado["dados"]["usuario"].is_null());
        assert_eq!(chamar(&mut s, "backup_restaurar", &pedido)["ok"], false);
        for senha in ["1111", &codigo] {
            pedido["senha"] = json!(senha);
            let recusa = chamar(&mut s, "inicio_restaurar", &pedido);
            assert_eq!(recusa["ok"], false);
            assert!(!recusa["campo"].as_str().unwrap_or_default().starts_with("notaFiscal."));
        }
        pedido["senha"] = json!("3333");
        let r = chamar(&mut s, "inicio_restaurar", &pedido);
        let revisao = r["campo"]
            .as_str()
            .and_then(|x| x.strip_prefix("notaFiscal.manual."))
            .unwrap_or_else(|| panic!("faltou a conferência pelo gerente. {r}"));
        assert!(guardado::raiz(&s.banco_para_teste().conn).is_err());
        pedido["conferencias"] = json!([{"revisao":revisao,"origem":"computador","conferiSefaz":true}]);
        let r = chamar(&mut s, "inicio_restaurar", &pedido);
        assert_eq!(r["ok"], true, "{r}");
        let estado = chamar(&mut s, "estado", &json!({}));
        assert_eq!(estado["dados"]["repararRegistro"], false, "{estado}");
        assert!(estado["dados"]["usuario"].is_null());
        assert_eq!(chamar(&mut s, "inicio_restaurar", &pedido)["ok"], false);
        assert_eq!(chamar(&mut s, "entrar", &json!({"id":u,"senha":"3333"}))["ok"], true);
    }

    #[test]
    fn com14_raiz_ilegivel_retomada_pela_api_com_senha_vigente() {
        use crate::troca::protocolo4::guardado;
        let _trava = um_por_vez();
        let pasta = pasta_teste("com14-api-raiz");
        for caixa in [false, true] {
            let (caminho, b, u, codigo) = beta_loja(&pasta, if caixa { "operador" } else { "gerente" });
            let id =
                crate::nota_fiscal::criar_rascunho(&b.conn, &b.dispositivo, &u, 2, 65, 1, None, 100, "", "").unwrap();
            crate::nota_fiscal::marcar_enviada(&b.conn, &u, &id).unwrap();
            let copia = fazer(&caminho, false).unwrap().arquivo;
            let mut s = crate::Servico::com_banco_para_teste(b);
            let chamar = |s: &mut crate::Servico, comando: &str, mut dados: Value| -> Value {
                dados["chaveOperacao"] = json!(tempo::novo_id());
                serde_json::from_str(&s.chamar(comando, &dados.to_string())).unwrap()
            };
            let r = chamar(&mut s, "entrar", json!({"id":u,"senha":"1111"}));
            assert_eq!(r["ok"], true, "{r}");
            if caixa {
                let r = chamar(
                    &mut s,
                    "usuario_salvar",
                    json!({
                    "nome":"Caio","senha":"caio-caixa-11","senha2":"caio-caixa-11","ativo":true}),
                );
                assert_eq!(r["ok"], true, "{r}");
                assert_eq!(chamar(&mut s, "sair", json!({}))["ok"], true);
                let r = chamar(&mut s, "entrar", json!({"id":r["dados"]["id"],"senha":"caio-caixa-11"}));
                assert_eq!(r["ok"], true, "{r}");
            }
            let conn = &s.banco_para_teste().conn;
            let ac = crate::troca::protocolo4::acao::abrir(
                conn,
                "1111",
                crate::troca::protocolo4::acao::Quem::SoDoUsuario(&u),
            )
            .unwrap();
            crate::troca::protocolo4::acao::trocar_senha(conn, &ac, "3333").unwrap();
            drop(ac);
            if caixa {
                let b = s.banco_para_teste();
                for i in 0..crate::troca::protocolo4::acao::GERENTES_SEM_ESCOLHER {
                    let g =
                        crate::usuarios::criar(&b.conn, &b.dispositivo, &format!("Gerente {i}"), "9999", true).unwrap();
                    crate::usuarios::definir_gerente(&b.conn, &g.id, true).unwrap();
                }
            }
            let conn = &s.banco_para_teste().conn;
            crate::dados::excecao::com_excecao(conn, || Ok(conn.execute("UPDATE loja_raiz SET json='x'", [])?))
                .unwrap();
            conn.execute(
                "UPDATE nota_fiscal_evento SET id=?1 WHERE nota_id=?2 AND para='enviada'",
                params![tempo::novo_id(), id],
            )
            .unwrap();
            let mut pedido = json!({"arquivo":copia,"senha":"1111"});
            if caixa {
                let nomes = chamar(&mut s, "gerentes_para_escolher", json!({}));
                assert_eq!(nomes["dados"].as_array().unwrap().len(), 9);
                let escolha = chamar(&mut s, "backup_restaurar", pedido.clone());
                assert_eq!(escolha["campo"], "gerenteReparo", "não chamar autorização comum sem registro. {escolha}");
                pedido["gerente"] = json!(u);
            }
            let antiga = chamar(&mut s, "backup_restaurar", pedido.clone());
            assert_eq!(antiga["campo"], "senha", "a senha antiga da cópia não autoriza nem a leitura. {antiga}");
            pedido["senha"] = json!("3333");
            let aviso = chamar(&mut s, "backup_restaurar", pedido.clone());
            let revisao = aviso["campo"]
                .as_str()
                .and_then(|c| c.strip_prefix("notaFiscal.manual."))
                .unwrap_or_else(|| panic!("não chegou à conferência, caixa={caixa}, {aviso}"));
            pedido["conferencias"] = json!([{"revisao":revisao,"origem":"computador","conferiSefaz":true}]);
            pedido["senha"] = json!(codigo);
            let recusa = chamar(&mut s, "backup_restaurar", pedido.clone());
            assert_eq!(recusa["ok"], false, "código da cópia não autoriza a escolha");
            assert!(guardado::raiz(&s.banco_para_teste().conn).is_err());
            pedido["senha"] = json!("3333");
            let r = chamar(&mut s, "backup_restaurar", pedido);
            assert_eq!(r["ok"], true, "caixa={caixa}, {r}");
            let conn = &s.banco_para_teste().conn;
            assert!(guardado::raiz(conn).unwrap().is_some());
            let ana = crate::troca::protocolo4::acao::Quem::SoDoUsuario(&u);
            assert!(crate::troca::protocolo4::acao::abrir(conn, "1111", ana).is_err(), "não reativar senha antiga");
            assert!(crate::troca::protocolo4::acao::abrir(conn, "3333", ana).is_ok(), "preservar a senha vigente");
            assert!(crate::nota_fiscal::detalhe(conn, &id)
                .unwrap()
                .eventos
                .iter()
                .any(|e| e.detalhe.contains("Os dois históricos foram guardados")));
        }
    }

    #[test]
    fn com14_reparo_preserva_gerente_cadastrado_apos_a_copia() {
        use crate::troca::protocolo4::acao::{self, Quem};
        let _trava = um_por_vez();
        let pasta = pasta_teste("com14-repor-gerente");
        let (caminho, mut b, ana, _) = beta_loja(&pasta, "local");
        let id =
            crate::nota_fiscal::criar_rascunho(&b.conn, &b.dispositivo, &ana, 2, 65, 1, None, 100, "", "").unwrap();
        crate::nota_fiscal::marcar_enviada(&b.conn, &ana, &id).unwrap();
        let copia = fazer(&caminho, false).unwrap().arquivo;
        let bia = crate::usuarios::criar(&b.conn, &b.dispositivo, "Bia", "2222", true).unwrap().id;
        crate::usuarios::definir_gerente(&b.conn, &bia, true).unwrap();
        let ac = acao::abrir(&b.conn, "1111", Quem::SoDoUsuario(&ana)).unwrap();
        acao::criar_conta(&b.conn, &ac, &bia, "2222").unwrap();
        drop(ac);
        crate::dados::excecao::com_excecao(&b.conn, || Ok(b.conn.execute("UPDATE loja_raiz SET json='x'", [])?))
            .unwrap();
        let sem_sessao = |_: &Connection| unreachable!();
        restaurar_conferindo(
            &mut b.conn,
            Some(&caminho),
            &copia,
            false,
            "2222",
            Some(&ana),
            Some(ConferenciaFiscal { escolhas: &[], gerente: &sem_sessao, reparo: true, escolhido: None }),
        )
        .unwrap();
        drop(b);
        let b = Banco::abrir(&caminho).unwrap();
        assert!(acao::abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).is_ok(), "gerente atual ficou sem entrada");
    }

    #[test]
    fn com14_raiz_ilegivel_ainda_exige_conferir_notas() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("com14-raiz");
        let (caminho, mut b, u, _) = beta_loja(&pasta, "local");
        let id = crate::nota_fiscal::criar_rascunho(&b.conn, &b.dispositivo, &u, 2, 65, 1, None, 100, "", "").unwrap();
        crate::nota_fiscal::marcar_enviada(&b.conn, &u, &id).unwrap();
        let copia = fazer(&caminho, false).unwrap().arquivo;
        let mut raiz = crate::troca::protocolo4::guardado::raiz(&b.conn).unwrap().unwrap();
        raiz.criada_em = "2099-01-01T00:00:00Z".into();
        crate::dados::excecao::com_excecao(&b.conn, || {
            Ok(b.conn.execute("UPDATE loja_raiz SET json = ?1", [serde_json::to_string(&raiz).unwrap()])?)
        })
        .unwrap();
        assert!(crate::troca::protocolo4::guardado::raiz(&b.conn).is_err());
        b.conn
            .execute(
                "UPDATE nota_fiscal_evento SET id=?1 WHERE nota_id=?2 AND para='enviada'",
                params![tempo::novo_id(), id],
            )
            .unwrap();
        let (outra, _, _, _) = beta_loja(&pasta, "outra");
        let diferente = fazer(&outra, false).unwrap().arquivo;
        let erro = restaurar(&mut b.conn, Some(&caminho), &diferente, false, "1111").err().expect("não misturar lojas");
        assert!(erro.to_string().contains("loja"), "{erro}");
        assert!(crate::troca::protocolo4::guardado::raiz(&b.conn).is_err());
        let e = restaurar(&mut b.conn, Some(&caminho), &copia, false, "1111").err().expect("não pode ignorar as notas");
        assert!(e.nome_do_campo().is_some_and(|c| c.starts_with("notaFiscal.manual.")), "{e}");
        assert!(crate::troca::protocolo4::guardado::raiz(&b.conn).is_err());
        let escolha = crate::nota_fiscal::conferencia::Escolha {
            revisao: e.nome_do_campo().unwrap().strip_prefix("notaFiscal.manual.").unwrap().into(),
            origem: "computador".into(),
            conferi_sefaz: true,
        };
        let gerente = |_: &Connection| unreachable!("o reparo exige a senha vigente");
        restaurar_conferindo(
            &mut b.conn,
            Some(&caminho),
            &copia,
            false,
            "1111",
            Some(&u),
            Some(ConferenciaFiscal { escolhas: &[escolha], gerente: &gerente, reparo: true, escolhido: None }),
        )
        .unwrap();
        assert!(crate::troca::protocolo4::guardado::raiz(&b.conn).unwrap().is_some());
        assert!(crate::nota_fiscal::detalhe(&b.conn, &id)
            .unwrap()
            .eventos
            .iter()
            .any(|e| e.detalhe.contains("Os dois históricos foram guardados")));
    }

    #[test]
    fn com14_banco_e_copia_ficam_intactos_na_divergencia() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("com14");
        let (caminho, mut b, u, _) = beta_loja(&pasta, "local");
        let id = crate::nota_fiscal::criar_rascunho(&b.conn, &b.dispositivo, &u, 2, 65, 1, None, 100, "", "").unwrap();
        crate::nota_fiscal::marcar_enviada(&b.conn, &u, &id).unwrap();
        let copia = fazer(&caminho, false).unwrap().arquivo;
        let original = std::fs::read(&copia).unwrap();
        b.conn
            .execute(
                "UPDATE nota_fiscal_evento SET id=?1 WHERE nota_id=?2 AND para='enviada'",
                params![tempo::novo_id(), id],
            )
            .unwrap();
        config::gravar(&b.conn, "loja_nome", "Depois").unwrap();
        let e = restaurar(&mut b.conn, Some(&caminho), &copia, false, "1111").err().unwrap();
        assert_eq!(config::ler(&b.conn, "loja_nome").unwrap().as_deref(), Some("Depois"));
        assert!(std::fs::read(&copia).unwrap() == original);
        assert!(e.nome_do_campo().is_some_and(|c| c.starts_with("notaFiscal.manual.")), "{e}");
        assert!(e.to_string().contains("consulta automática está desligada"), "{e}");
    }

    #[test]
    fn com14_restaurar_duas_divergencias_depois_da_conferencia_manual() {
        use crate::nota_fiscal::conferencia::Escolha;
        let _trava = um_por_vez();
        let pasta = pasta_teste("com14-duas");
        let (caminho, mut b, u, _) = beta_loja(&pasta, "local");
        let mut ids = Vec::new();
        for _ in 0..2 {
            let id =
                crate::nota_fiscal::criar_rascunho(&b.conn, &b.dispositivo, &u, 2, 65, 1, None, 100, "", "").unwrap();
            crate::nota_fiscal::marcar_enviada(&b.conn, &u, &id).unwrap();
            ids.push(id);
        }
        ids.sort();
        let copia = fazer(&caminho, false).unwrap().arquivo;
        let original = std::fs::read(&copia).unwrap();
        for id in &ids {
            b.conn.execute("UPDATE nota_fiscal_evento SET id=?1,detalhe='ocorrência após a cópia' WHERE nota_id=?2 AND para='enviada'",params![tempo::novo_id(),id]).unwrap();
            b.conn.execute("UPDATE nota_fiscal SET estado='desconhecida' WHERE id=?1", [id]).unwrap();
        }
        config::gravar(&b.conn, "loja_nome", "Depois").unwrap();
        let gerente = |_: &Connection| Ok(u.clone());
        let mut escolhas = Vec::new();
        for origem in ["computador", "copia"] {
            let e = restaurar_conferindo(
                &mut b.conn,
                Some(&caminho),
                &copia,
                false,
                "1111",
                Some(&u),
                Some(ConferenciaFiscal { escolhas: &escolhas, gerente: &gerente, reparo: false, escolhido: None }),
            )
            .err()
            .unwrap();
            let revisao = e.nome_do_campo().unwrap().strip_prefix("notaFiscal.manual.").unwrap().into();
            escolhas.push(Escolha { revisao, origem: origem.into(), conferi_sefaz: true });
            assert_eq!(config::ler(&b.conn, "loja_nome").unwrap().as_deref(), Some("Depois"));
            assert!(std::fs::read(&copia).unwrap() == original);
            for id in &ids {
                assert_eq!(crate::nota_fiscal::detalhe(&b.conn, id).unwrap().nota.estado, "desconhecida");
            }
        }
        let sem_cargo = |_: &Connection| Err(Erro::campo("gerente", "Gerente inativo."));
        let e = restaurar_conferindo(
            &mut b.conn,
            Some(&caminho),
            &copia,
            false,
            "1111",
            Some(&u),
            Some(ConferenciaFiscal { escolhas: &escolhas, gerente: &sem_cargo, reparo: false, escolhido: None }),
        )
        .err()
        .unwrap();
        assert_eq!(e.nome_do_campo(), Some("gerente"));
        assert_eq!(config::ler(&b.conn, "loja_nome").unwrap().as_deref(), Some("Depois"));
        restaurar_conferindo(
            &mut b.conn,
            Some(&caminho),
            &copia,
            false,
            "1111",
            Some(&u),
            Some(ConferenciaFiscal { escolhas: &escolhas, gerente: &gerente, reparo: false, escolhido: None }),
        )
        .unwrap();
        assert!(std::fs::read(&copia).unwrap() == original);
        assert_ne!(config::ler(&b.conn, "loja_nome").unwrap().as_deref(), Some("Depois"));
        for (id, esperado) in ids.iter().zip(["desconhecida", "enviada"]) {
            let d = crate::nota_fiscal::detalhe(&b.conn, id).unwrap();
            assert_eq!(d.nota.estado, esperado);
            assert!(d.eventos.iter().any(|e| e.detalhe.contains("Os dois históricos foram guardados")));
            assert_eq!(d.eventos.iter().filter(|e| e.de == "rascunho" && e.para == "enviada").count(), 2);
        }
    }

    #[test]
    fn dad08_restaurar_preserva_maiores_por_serie_e_chaves_do_banco() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("dad08");
        let (caminho, mut b, _, _) = beta_loja(&pasta, "local");
        let serie_a = "fiscal_numero:2:65:1";
        let serie_b = "fiscal_numero:2:65:2";
        let piso = "fiscal_ultimo_de_antes:2:65:1";
        let estacao = "fiscal_estacao:65:1";
        let livres = "fiscal_numeros_livres:2:65:1";
        config::gravar(&b.conn, livres, "108,110,111").unwrap();
        for (chave, valor) in [
            (serie_a, "123"),
            (serie_b, "3"),
            (piso, "100"),
            (estacao, "da-copia"),
            (crate::fiscal::CHAVE_CATALOGO, "10"),
            (crate::fiscal::CHAVE_PULADAS, "[]"),
        ] {
            config::gravar(&b.conn, chave, valor).unwrap();
        }
        let copia = fazer(&caminho, false).unwrap().arquivo;
        config::gravar(&b.conn, livres, "105,110,111,113").unwrap();
        for (chave, valor) in
            [(serie_a, "7"), (serie_b, "42"), (piso, "5"), (estacao, "local"), ("caixa_nome", "Nome local")]
        {
            config::gravar(&b.conn, chave, valor).unwrap();
        }
        restaurar(&mut b.conn, Some(&caminho), &copia, false, "1111").unwrap();
        let ler = |k| config::ler(&b.conn, k).unwrap().unwrap_or_default();
        assert_eq!([ler(serie_a), ler(serie_b), ler(piso)], ["123", "42", "100"]);
        assert_eq!(ler(estacao), "da-copia");
        assert_eq!(ler(livres), "110,111");
        assert_eq!(ler("caixa_nome"), "Nome local");
        assert_eq!(ler(crate::fiscal::CHAVE_CATALOGO), "10");
        assert_eq!(ler(crate::fiscal::CHAVE_PULADAS), "[]");
    }

    #[test]
    fn dad02_conferir_raiz_antes_de_limpar_as_diarias() {
        let _trava = um_por_vez();
        if !rclone_para_teste() {
            return;
        }
        let (_, nuvem, caminho, b) = loja_com_drive("dad02-raiz", 30);
        let destino = PathBuf::from(pasta_do_caixa(&b.conn).unwrap().unwrap());
        assert!(destino.starts_with(&nuvem));
        std::fs::create_dir_all(&destino).unwrap();
        let diarias: Vec<_> = ["20200101", "20200102", "20200103"]
            .iter()
            .map(|dia| nome_no_drive(&b.conn, &format!("rustinho-{dia}-123000-caixa1.rbk")).unwrap())
            .collect();
        for nome in &diarias {
            std::fs::write(destino.join(nome), b"simulacao").unwrap();
        }
        let futura = "rustinho-20990101-123000-caixa1.rbk";
        std::fs::write(nuvem.join(futura), b"simulacao").unwrap();
        config::gravar(&b.conn, ENVIADAS_AO_DRIVE, futura).unwrap();
        config::gravar(&b.conn, ENVIADAS_NA_PASTA, &diarias.join("\n")).unwrap();
        fazer(&caminho, false).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        assert!(limpeza_suspensa(&b.conn).unwrap());
        assert!(diarias.iter().all(|n| destino.join(n).is_file()), "limpou antes de conferir a raiz");
        assert_eq!(config::ler(&b.conn, ENVIADAS_NA_PASTA).unwrap().unwrap().lines().count(), 4);
        let pausa = config::ler(&b.conn, PAUSA_LIMPEZA).unwrap().unwrap();
        retomar_limpeza(&b.conn, &pausa).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        assert!(!limpeza_suspensa(&b.conn).unwrap());
        assert!(!destino.join(&diarias[0]).exists());
        assert!(nuvem.join(futura).is_file());
    }

    #[test]
    fn dad02_copia_futura_da_propria_pasta_remota_pausa_a_limpeza() {
        let _trava = um_por_vez();
        if !rclone_para_teste() {
            return;
        }
        let (_, nuvem, caminho, b) = loja_com_drive("dad02-remoto", 30);
        let destino = PathBuf::from(pasta_do_caixa(&b.conn).unwrap().unwrap());
        assert!(destino.starts_with(&nuvem));
        std::fs::create_dir_all(&destino).unwrap();
        let minhas: Vec<_> = ["20200101", "20200102", "20200103", "20990101"]
            .iter()
            .map(|dia| nome_no_drive(&b.conn, &format!("rustinho-{dia}-123000-caixa1.rbk")).unwrap())
            .collect();
        for nome in &minhas {
            std::fs::write(destino.join(nome), b"simulacao").unwrap();
        }
        config::gravar(&b.conn, ENVIADAS_NA_PASTA, &minhas.join("\n")).unwrap();
        fazer(&caminho, false).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        assert!(limpeza_suspensa(&b.conn).unwrap(), "não conferiu as datas remotas");
        assert!(minhas.iter().all(|n| destino.join(n).exists()));
        let pausa = config::ler(&b.conn, PAUSA_LIMPEZA).unwrap().unwrap();
        retomar_limpeza(&b.conn, &pausa).unwrap();
        fazer(&caminho, false).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        assert!(!limpeza_suspensa(&b.conn).unwrap(), "a pasta local não desfaz a conferência da remota");
        assert!(destino.join(&minhas[3]).is_file());
        assert!(!destino.join(&minhas[0]).exists());
    }

    #[test]
    fn dad04_enviar_so_a_copia_deste_computador() {
        let _trava = um_por_vez();
        if !rclone_para_teste() {
            return;
        }
        let (pasta, _, caminho, b) = loja_com_drive("dad04-pasta", 30);
        let minha = fazer(&caminho, false).unwrap().arquivo;
        let (outro, _, _, _) = beta_loja(&pasta, "outra");
        let alheia = fazer(&outro, false).unwrap().arquivo;
        let local = ajustes(&b.conn, Some(&caminho)).unwrap().pasta;
        std::fs::copy(alheia, local.join("rustinho-20991231-115959-caixa1.rbk")).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        let remota = PathBuf::from(pasta_do_caixa(&b.conn).unwrap().unwrap());
        let copias = listar(&remota);
        assert_eq!(copias.len(), 1);
        assert!(std::fs::read(&copias[0].caminho).unwrap() == std::fs::read(minha).unwrap());
    }

    #[test]
    fn dad04_sem_nova_copia_nao_renova_o_envio() {
        let _trava = um_por_vez();
        if !rclone_para_teste() {
            return;
        }
        let (_, _, caminho, b) = loja_com_drive("dad04-data", 30);
        fazer(&caminho, false).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        assert!(!situacao(&b.conn).unwrap().nuvem_ultimo.is_empty());
        let antes = "2020-01-02T00:00:00Z";
        config::gravar(&b.conn, "backup_nuvem_ultimo", antes).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        assert_eq!(situacao(&b.conn).unwrap().nuvem_ultimo, antes);
        let vazia = caminho.parent().unwrap().join("vazia");
        std::fs::create_dir_all(&vazia).unwrap();
        config::gravar(&b.conn, "backup_pasta", &vazia.display().to_string()).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        assert_eq!(situacao(&b.conn).unwrap().nuvem_ultimo, antes);
    }

    #[test]
    fn dad05_antes_nao_faz_o_papel_da_diaria() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("dad05");
        let (caminho, mut b, _, _) = beta_loja(&pasta, "local");
        let copia = fazer(&caminho, false).unwrap().arquivo;
        config::gravar(&b.conn, "backup_ultimo", "2020-01-02T00:00:00Z").unwrap();
        restaurar(&mut b.conn, Some(&caminho), &copia, false, "1111").unwrap();
        let s = situacao(&b.conn).unwrap();
        assert_eq!(s.ultimo_arquivo, copia);
        assert_eq!(s.ultimo, "2020-01-02T00:00:00Z");
        fazer(&caminho, true).unwrap();
        assert_eq!(situacao(&b.conn).unwrap().ultimo_arquivo, copia);
    }

    #[test]
    fn dad06_guardar_antes_de_restaurar_preserva_o_historico() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("dad06");
        let (caminho, b, _, _) = beta_loja(&pasta, "local");
        let local = ajustes(&b.conn, Some(&caminho)).unwrap().pasta;
        let vencida = local.join("rustinho-20200101-120000-caixa1-antes.rbk");
        std::fs::copy(fazer(&caminho, false).unwrap().arquivo, &vencida).unwrap();
        fazer(&caminho, true).unwrap();
        assert!(vencida.is_file());
        fazer(&caminho, false).unwrap();
        assert!(!vencida.exists());
    }

    #[test]
    fn dad07_relogios_diferentes_nao_apagam_gravacao_ou_conferencia_em_curso() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("dad07-relogios");
        let (caminho, b, _, _) = beta_loja(&pasta, "local");
        let local = ajustes(&b.conn, Some(&caminho)).unwrap().pasta;
        std::fs::create_dir_all(&local).unwrap();
        let uso = std::fs::File::create_new(local.join(".rustinho-parciais.lock")).unwrap();
        uso.try_lock_shared().unwrap();
        let anteriores = [".rustinho-outro.rbk.em-conferencia.parcial", ".rustinho-outro.rbk.reserva.parcial"];
        for nome in anteriores {
            let f = std::fs::File::create_new(local.join(nome)).unwrap();
            f.set_modified(std::time::SystemTime::now() - Duration::from_secs(7200)).unwrap();
        }
        fazer(&caminho, false).unwrap();
        for nome in anteriores {
            assert!(local.join(nome).is_file(), "outro caixa usa {nome}");
        }
        drop(uso);
        fazer(&caminho, false).unwrap();
        for nome in anteriores {
            assert!(!local.join(nome).exists(), "sobra de uma gravação encerrada");
        }
    }

    #[test]
    fn dad07_gravacao_protegida_ate_receber_o_nome_final() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("dad07-protecao");
        let (caminho, b, _, _) = beta_loja(&pasta, "local");
        let local = ajustes(&b.conn, Some(&caminho)).unwrap().pasta;
        std::fs::create_dir_all(&local).unwrap();
        let prova = std::fs::File::create_new(local.join(".rustinho-parciais.lock")).unwrap();
        queda_de_teste::NA_CONCLUSAO.set(Some(Box::new(|destino| {
            let uso = std::fs::File::open(destino.parent().unwrap().join(".rustinho-parciais.lock")).unwrap();
            assert!(matches!(uso.try_lock(), Err(std::fs::TryLockError::WouldBlock)));
        })));
        fazer(&caminho, false).unwrap();
        assert!(queda_de_teste::NA_CONCLUSAO.take().is_none());
        prova.try_lock().unwrap();
    }

    #[test]
    fn dad07_outra_copia_em_andamento() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("dad07");
        let (caminho, b, _, _) = beta_loja(&pasta, "local");
        let local = ajustes(&b.conn, Some(&caminho)).unwrap().pasta;
        std::fs::create_dir_all(&local).unwrap();
        let parcial = local.join(".rustinho-outro.rbk.parcial");
        std::fs::write(&parcial, b"gravando").unwrap();
        fazer(&caminho, false).unwrap();
        assert_eq!(std::fs::read(&parcial).unwrap(), b"gravando");
    }

    #[test]
    fn dad01_reserva_de_outro_caixa_e_nome_de_antes_sao_preservados() {
        let pasta = pasta_teste("dad01-reserva");
        let parcial = pasta.join(".rustinho-teste.parcial");
        let nome = "rustinho-20261228-100000-caixa1-antes.rbk";
        let reserva = pasta.join(format!(".{nome}.reserva.parcial"));
        std::fs::write(&reserva, b"outra copia em andamento").unwrap();
        std::fs::write(&parcial, b"copia de teste").unwrap();
        let (novo, caminho) = concluir_copia(&parcial, &pasta, nome, true).unwrap();
        assert_eq!(novo, "rustinho-20261228-100000-caixa1~2-antes.rbk");
        assert!(ler_nome(&novo).unwrap().antes);
        assert_eq!(std::fs::read(caminho).unwrap(), b"copia de teste");
        assert_eq!(std::fs::read(&reserva).unwrap(), b"outra copia em andamento");
        assert!(ler_nome("rustinho-20261228-100000-caixa1~outra-antes.rbk").is_none());
    }

    #[test]
    fn dad01_copias_simultaneas_na_mesma_pasta_nao_substituem_a_primeira() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("dad01-simultaneas");
        let (ca, a, _, _) = beta_loja(&pasta, "a");
        let (cb, b, _, _) = beta_loja(&pasta, "b");
        let destino = ajustes(&a.conn, Some(&ca)).unwrap().pasta;
        config::gravar(&b.conn, "backup_pasta", &destino.display().to_string()).unwrap();
        queda_de_teste::ETAPA.with(|e| e.set("mesmo_segundo"));
        let primeira = fazer(&ca, false).unwrap().arquivo;
        let original = std::fs::read(&primeira).unwrap();
        let segunda = fazer(&cb, false).unwrap().arquivo;
        queda_de_teste::ETAPA.with(|e| e.set(""));
        assert_ne!(primeira, segunda, "duas cópias com o mesmo nome");
        assert!(original == std::fs::read(&primeira).unwrap(), "a primeira cópia foi alterada");
        for (c, arq) in [(&a.conn, primeira), (&b.conn, segunda)] {
            let p = Path::new(&arq);
            assert_eq!(p.parent().unwrap(), destino);
            let n = ler_nome(p.file_name().unwrap().to_str().unwrap()).unwrap();
            assert_eq!(n.caixa, "caixa1");
            assert_eq!(n.hora, "000000");
            conferir(c, p, "1111").unwrap();
        }
    }

    #[test]
    fn dev4_troca_pen_drives_no_mesmo_caminho() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("revezamento");
        let (caminho, b, _, _) = beta_loja(&pasta, "local");
        let local = ajustes(&b.conn, Some(&caminho)).unwrap().pasta;
        let fora = pasta.join("fora");
        let outro = pasta.join("outro");
        let antiga = local.join("rustinho-20200101-120000-caixa1-antes.rbk");
        let guardar = || {
            std::fs::rename(fazer(&caminho, true).unwrap().arquivo, &antiga).unwrap();
            id_copia_local(&antiga).unwrap()
        };
        let a = guardar();
        std::fs::rename(&local, &fora).unwrap();
        let segunda = guardar();
        std::fs::rename(&local, &outro).unwrap();
        std::fs::rename(&fora, &local).unwrap();
        let nova = fazer(&caminho, false).unwrap().arquivo;
        assert!(!antiga.exists(), "esqueceu a cópia vencida do primeiro pen drive");
        assert!(Path::new(&nova).is_file());
        let chave = chave_das_copias_locais(
            &ajustes(&b.conn, Some(&caminho)).unwrap(),
            &crate::loja::id(&b.conn).unwrap(),
            &config::ler(&b.conn, "dispositivo_id").unwrap().unwrap(),
        );
        let registro = config::ler(&b.conn, &chave).unwrap().unwrap();
        assert!(!registro.lines().any(|id| id == a));
        assert!(registro.lines().any(|id| id == segunda));
        std::fs::rename(&local, &fora).unwrap();
        std::fs::rename(&outro, &local).unwrap();
        fazer(&caminho, false).unwrap();
        assert!(!antiga.exists(), "esqueceu a cópia vencida do segundo pen drive");
    }

    #[test]
    fn dad01_retencao_nao_perde_a_copia_que_chegou_durante_a_limpeza() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("dad01-troca");
        let (ca, a, _, _) = beta_loja(&pasta, "a");
        let (cb, b, _, _) = beta_loja(&pasta, "b");
        let destino = ajustes(&a.conn, Some(&ca)).unwrap().pasta;
        let minha = fazer(&ca, false).unwrap().arquivo;
        let antiga = destino.join("rustinho-20200101-120000-caixa1-antes.rbk");
        std::fs::copy(&minha, &antiga).unwrap();
        let outra = fazer(&cb, false).unwrap().arquivo;
        let conteudo = std::fs::read(&outra).unwrap();
        let anterior = pasta.join("guardada.rbk");
        let guardada = anterior.clone();
        queda_de_teste::NA_RETENCAO.set(Some(Box::new(move |nome| {
            std::fs::rename(nome, guardada).unwrap();
            std::fs::copy(outra, nome).unwrap();
        })));
        fazer(&ca, false).unwrap();
        assert!(queda_de_teste::NA_RETENCAO.take().is_none());
        assert!(std::fs::read(anterior).unwrap() == std::fs::read(minha).unwrap());
        assert!(antiga.exists(), "a limpeza retirou a cópia de outra loja");
        assert!(std::fs::read(&antiga).unwrap() == conteudo);
        conferir(&b.conn, &antiga, "1111").unwrap();
    }

    #[test]
    fn dad01_chegada_depois_da_reserva_nao_perde_arquivo() {
        let pasta = pasta_teste("dad01-depois-da-reserva");
        let nome = "rustinho-20261228-100000-caixa1.rbk";
        let parcial = pasta.join(".local.parcial");
        std::fs::write(&parcial, "local").unwrap();
        queda_de_teste::NA_CONCLUSAO.set(Some(Box::new(|destino| {
            std::fs::write(destino, "outra").unwrap();
        })));
        let (novo, destino) = concluir_copia(&parcial, &pasta, nome, false).unwrap();
        assert!(queda_de_teste::NA_CONCLUSAO.take().is_none());
        assert_eq!(std::fs::read_to_string(pasta.join(nome)).unwrap(), "outra");
        assert_eq!(std::fs::read_to_string(destino).unwrap(), "local");
        assert_eq!(ler_nome(&novo).unwrap().sequencia, 2);
    }

    #[test]
    fn dad01_duas_gravacoes_concorrentes_conservam_ambos_os_arquivos() {
        let pasta = pasta_teste("dad01-juntas");
        let nome = "rustinho-20261228-100000-caixa1.rbk";
        let largada = std::sync::Barrier::new(2);
        let gravar = |texto: &str| {
            let parcial = pasta.join(format!(".{texto}.parcial"));
            std::fs::write(&parcial, texto).unwrap();
            largada.wait();
            let (novo, destino) = concluir_copia(&parcial, &pasta, nome, false).unwrap();
            assert_eq!(std::fs::read_to_string(destino).unwrap(), texto);
            novo
        };
        std::thread::scope(|s| {
            let primeira = s.spawn(|| gravar("primeiro"));
            let segunda = gravar("segundo");
            assert_ne!(primeira.join().unwrap(), segunda);
        });
        assert_eq!(nomes_na_pasta(&pasta).len(), 2);
    }

    #[test]
    fn dad01_outro_computador_da_mesma_loja_nao_perde_a_copia() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("dad01-mesma-loja");
        let (ca, a, _, _) = beta_loja(&pasta, "a");
        let destino = ajustes(&a.conn, Some(&ca)).unwrap().pasta;
        let primeira = fazer(&ca, false).unwrap().arquivo;
        let antiga = destino.join("rustinho-20200101-120000-caixa1-antes.rbk");
        std::fs::copy(&primeira, &antiga).unwrap();
        config::gravar(&a.conn, "dispositivo_id", &tempo::novo_id()).unwrap();
        fazer(&ca, false).unwrap();
        assert!(antiga.exists(), "só mudou o computador, a loja é a mesma");
    }

    #[test]
    fn dad01_retencao_preserva_outro_caixa_com_o_mesmo_nome() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("dad01");
        let (ca, a, _, _) = beta_loja(&pasta, "a");
        let (cb, _b, _, _) = beta_loja(&pasta, "b");
        let destino = ajustes(&a.conn, Some(&ca)).unwrap().pasta;
        std::fs::create_dir_all(&destino).unwrap();
        let alheia = fazer(&cb, false).unwrap().arquivo;
        let velha = destino.join("rustinho-20200101-120000-caixa1.rbk");
        let antes = destino.join("rustinho-20200101-120000-caixa1-antes.rbk");
        std::fs::copy(&alheia, &velha).unwrap();
        std::fs::copy(&alheia, &antes).unwrap();
        let minha = fazer(&ca, false).unwrap().arquivo;
        for dia in ["02", "03", "04"] {
            std::fs::copy(&minha, destino.join(format!("rustinho-202001{dia}-120000-caixa1.rbk"))).unwrap();
        }
        fazer(&ca, false).unwrap();
        assert!(velha.exists(), "a mais antiga é de outra loja");
        assert!(antes.exists(), "a de antes de restaurar também é de outra loja");
    }

    /// 010 (T005 P6, H2): numa loja da Beta, a retenção só apaga cópias tipo 4: uma cópia de antes da Beta (tipo 3),
    /// velha, continua na pasta; uma tipo 4 velha sai.
    #[test]
    fn beta_retencao_so_apaga_o_tipo4() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-retencao");
        let (ca, a, _, _) = beta_loja(&pasta, "a");
        let destino = ajustes(&a.conn, Some(&ca)).unwrap().pasta;
        std::fs::create_dir_all(&destino).unwrap();
        // Uma tipo 4 e uma tipo 3, as duas de 2020 (bem mais velhas que os dias guardados).
        let nova = fazer(&ca, false).unwrap().arquivo;
        let velha4 = destino.join("rustinho-20200101-120000-caixa1.rbk");
        std::fs::copy(&nova, &velha4).unwrap();
        let velha3 = destino.join("rustinho-20200102-120000-caixa1.rbk");
        let mut tipo3 = MAGICA.to_vec();
        tipo3.extend_from_slice(&[3; 200]);
        std::fs::write(&velha3, &tipo3).unwrap();
        // Mais 3 novas, para as "sempre guardadas" não serem as velhas.
        for _ in 0..3 {
            std::thread::sleep(std::time::Duration::from_millis(1100));
            fazer(&ca, false).unwrap();
        }
        assert!(velha3.exists(), "a de antes da Beta não é apagada pela retenção");
        assert!(!velha4.exists(), "a tipo 4 velha sai");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn senha_unica_restaurar_empate_entre_caixas_sem_rede() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("senha-empate-restaurar");
        let (ca, mut a, _, _) = beta_loja(&pasta, "a");
        let id = crate::usuarios::criar(&a.conn, &a.dispositivo, "Bia", "antes-1234", true).unwrap().id;
        a.conn.execute("UPDATE usuario SET senha_em=9000000000000000 WHERE id=?1", [&id]).unwrap();
        let copia = fazer(&ca, false).unwrap().arquivo;
        let mut terceiro = Banco::em_memoria().unwrap();
        let espelho = rusqlite::backup::Backup::new(&a.conn, &mut terceiro.conn).unwrap();
        espelho.run_to_completion(1000, std::time::Duration::ZERO, None).unwrap();
        drop(espelho);
        crate::config::gravar(&terceiro.conn, "dispositivo_id", &terceiro.dispositivo).unwrap();
        let intermediario = crate::usuarios::resumo_da_senha("intermediaria-4567").unwrap();
        terceiro.conn.execute("UPDATE usuario SET senha_hash=?2 WHERE id=?1", params![id, intermediario]).unwrap();
        for i in 0..6 {
            a.conn.execute("UPDATE usuario SET nome=?2 WHERE id=?1", params![id, format!("Bia {i}")]).unwrap();
        }
        let outro = crate::usuarios::criar(&a.conn, &a.dispositivo, "Cris", "depois-3456", true).unwrap().id;
        a.conn
            .execute(
                "UPDATE usuario SET senha_hash=(SELECT senha_hash FROM usuario WHERE id=?2) WHERE id=?1",
                params![id, outro],
            )
            .unwrap();
        let ultima = |c: &Connection| -> (i64, String) {
            c.query_row(
            "SELECT ordem,id FROM alteracao WHERE tabela='usuario' AND chave=json_array(?1) ORDER BY ordem DESC,id DESC LIMIT 1",
            [&id],|l|Ok((l.get(0)?,l.get(1)?))).unwrap()
        };
        let antes = ultima(&a.conn);
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        drop(a);
        let mut b = Banco::abrir(&ca).unwrap();
        assert!(ultima(&b.conn) >= antes, "a senha restaurada não perde posição para uma versão intermediária");
        assert!(ultima(&terceiro.conn) < antes);
        let (linhas, mais) = crate::sync::alteracoes_desde(&terceiro.conn, 0, 1000).unwrap();
        assert!(!mais);
        crate::sync::aplicar(&mut b.conn, &linhas).unwrap();
        let (linhas, mais) = crate::sync::alteracoes_desde(&b.conn, 0, 1000).unwrap();
        assert!(!mais);
        crate::sync::aplicar(&mut terceiro.conn, &linhas).unwrap();
        for banco in [&b, &terceiro] {
            assert!(crate::usuarios::conferir_senha(&banco.conn, &id, "depois-3456").is_ok());
            assert!(crate::usuarios::conferir_senha(&banco.conn, &id, "intermediaria-4567").is_err());
        }
        assert!(crate::usuarios::conferir_senha(&b.conn, &id, "depois-3456").is_ok());
        assert!(crate::usuarios::conferir_senha(&b.conn, &id, "antes-1234").is_err());
    }

    #[test]
    fn senha_unica_restaurar_sem_rede_nao_reativa_senha_do_caixa() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("senha-apos-restaurar");
        let (ca, mut a, _, _) = beta_loja(&pasta, "a");
        let id = crate::usuarios::criar(&a.conn, &a.dispositivo, "Bia", "antes-1234", true).unwrap().id;
        let copia = fazer(&ca, false).unwrap().arquivo;
        crate::usuarios::alterar(&a.conn, &id, "Bia Centro", true, Some("depois-3456")).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        drop(a);
        let b = Banco::abrir(&ca).unwrap();
        assert!(crate::usuarios::conferir_senha(&b.conn, &id, "depois-3456").is_ok());
        assert!(crate::usuarios::conferir_senha(&b.conn, &id, "antes-1234").is_err());
        assert_eq!(crate::usuarios::buscar(&b.conn, &id).unwrap().nome, "Bia");
    }

    /// 010 (T005 P6, §7): restaurar uma cópia de antes não tira o que este computador ganhou depois no registro (a
    /// conta da Bia, criada depois da cópia, continua).
    #[test]
    fn beta_restaurar_nao_tira_o_registro_de_depois() {
        use crate::troca::protocolo4::acao::{self, Quem};
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-pendente");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let copia = fazer(&ca, false).unwrap().arquivo;
        let bia = crate::usuarios::criar(&a.conn, &a.dispositivo, "Bia", "2222", true).unwrap().id;
        crate::usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
        let ac = acao::abrir(&a.conn, "1111", Quem::SoDoUsuario(&ana)).unwrap();
        let conta_bia = acao::criar_conta(&a.conn, &ac, &bia, "2222").unwrap();
        drop(ac);
        drop(a);
        let mut a = Banco::abrir(&ca).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        let a = Banco::abrir(&ca).unwrap();
        let raiz = crate::troca::protocolo4::guardado::raiz(&a.conn).unwrap().unwrap();
        let contas = crate::troca::protocolo4::guardado::contas(&a.conn, &raiz).unwrap();
        assert!(contas.conta(&conta_bia).is_some(), "a conta da Bia, de depois da cópia, continua");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T005 P6, G4): quem trocou a senha depois da cópia restaura com a senha de agora (o cadeado vigente deste
    /// computador também é tentado); a de antes também abre (o cadeado do cabeçalho).
    #[test]
    fn beta_restaurar_com_a_senha_de_agora() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("beta-senha-de-agora");
        let (ca, a, ana, _) = beta_loja(&pasta, "a");
        let copia = fazer(&ca, false).unwrap().arquivo;
        let ac = crate::troca::protocolo4::acao::abrir(
            &a.conn,
            "1111",
            crate::troca::protocolo4::acao::Quem::SoDoUsuario(&ana),
        )
        .unwrap();
        crate::troca::protocolo4::acao::trocar_senha(&a.conn, &ac, "3333").unwrap();
        drop(ac);
        drop(a);
        let mut a = Banco::abrir(&ca).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia, false, "3333").expect("a senha de agora abre");
        let mut a = Banco::abrir(&ca).unwrap();
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").expect("a do cabeçalho também");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// M2 da R1 da 008: a cópia restaurada num computador NOVO (a reinstalação da PEND-30) com a gaveta do computador de
    /// antes aberta: o Início avisa para contar o dinheiro dela (por 3 dias); a gaveta não é deste caixa. Controle: a
    /// mesma cópia restaurada no próprio computador dá o aviso de sempre (o da gaveta deste caixa), e não este.
    #[test]
    fn e7_8_m2_gaveta_do_computador_de_antes() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("gaveta-de-outro");
        let ca = pasta.join("a").join("rustinho.db");
        let cb = pasta.join("b").join("rustinho.db");
        std::fs::create_dir_all(ca.parent().unwrap()).unwrap();
        std::fs::create_dir_all(cb.parent().unwrap()).unwrap();
        let mut a = Banco::abrir(&ca).unwrap();
        // 010 (T005 P6, P7): uma loja da Beta: a cópia é tipo 4, e o computador novo (vazio) a abre pelo cadeado da
        // Ana no cabeçalho (F1, F3). Uma cópia de antes da Beta (tipo 3) num computador vazio é recusada.
        crate::faixas::para_testes::configurar_da_beta(&a, "Caixa 1", "1111");
        a.conn
            .execute(
                "INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em, valor_inicial)
                 VALUES ('sessao-a', ?1, 'Caixa 1', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), 20000)",
                [&a.dispositivo],
            )
            .unwrap();
        let copia = fazer(&ca, false).unwrap().arquivo;
        let avisos =
            |b: &Banco| -> Vec<String> { crate::avisos::do_dia(&b.conn).unwrap().into_iter().map(|x| x.id).collect() };
        // O computador novo restaura a cópia do de antes.
        let mut b = Banco::abrir(&cb).unwrap();
        assert_ne!(a.dispositivo, b.dispositivo);
        restaurar(&mut b.conn, Some(&cb), &copia, false, "1111").unwrap();
        let ids = avisos(&b);
        assert!(ids.iter().any(|i| i == "gaveta_de_outro_computador"), "{ids:?}");
        assert!(!ids.iter().any(|i| i == "gaveta_da_restauracao"), "não é a gaveta deste caixa: {ids:?}");
        let texto = crate::avisos::do_dia(&b.conn)
            .unwrap()
            .into_iter()
            .find(|x| x.id == "gaveta_de_outro_computador")
            .unwrap()
            .texto;
        assert!(texto.contains("gaveta de outro computador") && texto.contains("Conte o dinheiro"), "{texto}");
        // Passados 3 dias da restauração, o aviso some.
        let marca: Value =
            serde_json::from_str(&config::ler(&b.conn, GAVETA_DA_RESTAURACAO).unwrap().unwrap()).unwrap();
        let mut velha = marca.clone();
        velha["quando"] = json!("2000-01-01T00:00:00Z");
        config::gravar(&b.conn, GAVETA_DA_RESTAURACAO, &velha.to_string()).unwrap();
        assert!(!avisos(&b).iter().any(|i| i == "gaveta_de_outro_computador"), "some em 3 dias");
        // Controle: no próprio computador, o aviso é o da gaveta deste caixa.
        restaurar(&mut a.conn, Some(&ca), &copia, false, "1111").unwrap();
        let ids = avisos(&a);
        assert!(ids.iter().any(|i| i == "gaveta_da_restauracao"), "{ids:?}");
        assert!(!ids.iter().any(|i| i == "gaveta_de_outro_computador"), "{ids:?}");
        drop(a);
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// E7-8 (ES-2 (a), decisão de 26/11/2026): restaurada uma cópia feita com a gaveta deste caixa aberta, a gaveta volta
    /// aberta (nada fecha sozinho) e o Início avisa com a hora da cópia; fechada a gaveta, o aviso some. Cópia com a gaveta
    /// fechada: sem aviso.
    #[test]
    fn e7_8_gaveta_aberta_na_copia_volta_aberta_com_aviso() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("gaveta-restaurada");
        let caminho = pasta.join("rustinho.db");
        let mut b = Banco::abrir(&caminho).unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        let abrir_gaveta = |b: &Banco, id: &str| {
            b.conn
                .execute(
                    "INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em, valor_inicial)
                     VALUES (?1, ?2, 'Caixa 1', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), 20000)",
                    params![id, b.dispositivo],
                )
                .unwrap();
        };
        let aviso =
            |b: &Banco| crate::avisos::do_dia(&b.conn).unwrap().into_iter().find(|a| a.id == "gaveta_da_restauracao");
        abrir_gaveta(&b, "sessao-1");
        let copia = fazer(&caminho, false).unwrap().arquivo;
        restaurar(&mut b.conn, Some(&caminho), &copia, false, "1111").unwrap();
        let aberta: bool = b
            .conn
            .query_row("SELECT fechado_em IS NULL FROM caixa_sessao WHERE id = 'sessao-1'", [], |l| l.get(0))
            .unwrap();
        assert!(aberta, "a gaveta da cópia volta aberta (nada fecha sozinho)");
        let a = aviso(&b).expect("o aviso da gaveta");
        assert!(
            a.texto.contains("Esta gaveta estava aberta na cópia de") && a.texto.contains("Confira o dinheiro e feche"),
            "{}",
            a.texto
        );
        b.conn
            .execute(
                "UPDATE caixa_sessao SET fechado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = 'sessao-1'",
                [],
            )
            .unwrap();
        assert!(aviso(&b).is_none(), "fechada a gaveta, o aviso some");
        // Cópia com a gaveta fechada: sem aviso.
        let copia2 = fazer(&caminho, false).unwrap().arquivo;
        restaurar(&mut b.conn, Some(&caminho), &copia2, false, "1111").unwrap();
        assert!(aviso(&b).is_none(), "cópia com a gaveta fechada: sem aviso");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// E7-6 (12.1-c (a)): a credencial do Google vencida (a mensagem real do Google, "invalid_grant") diz que um gerente
    /// reconecta, onde, e que as vendas continuam.
    #[test]
    fn e7_6_credencial_vencida_diz_que_o_gerente_reconecta() {
        let real = "Failed to create file system: couldn't fetch token - maybe it has expired? - refresh with \
                    \"rclone config reconnect rustinho-drive:\": oauth2: cannot fetch token: 400 Bad Request\n\
                    Response: {\"error\": \"invalid_grant\", \"error_description\": \"Token has been expired or revoked.\"}";
        let t = explicar_rclone(real);
        assert!(t.contains("Um gerente precisa conectar de novo"), "{t}");
        assert!(t.contains("Configurações › Simultaneidade › Backup") && t.contains("vendas continuam"), "{t}");
    }

    /// E7-5 (P-09 (a), decisão de 26/11/2026): no Drive, as cópias do dia ficam 90 dias, mesmo com o ajuste da loja em
    /// 7 (a pasta do computador segue o ajuste). Com 7 dias, a de 60 dias saía.
    #[test]
    fn e7_5_no_drive_as_copias_ficam_90_dias() {
        let _trava = um_por_vez();
        if !rclone_para_teste() {
            eprintln!("rclone não instalado: teste da nuvem pulado");
            return;
        }
        let pasta = pasta_teste("nuvem-90-dias");
        let nuvem = pasta.join("drive");
        let _ambiente_3 = ambiente("RUSTINHO_REMOTO", nuvem.display().to_string());
        let caminho = pasta.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "backup_nuvem", "1").unwrap();
        config::gravar(&b.conn, "backup_dias", "7").unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        let destino = pasta_do_caixa(&b.conn).unwrap().unwrap();
        std::fs::create_dir_all(&destino).unwrap();
        let disp: String = b.dispositivo.chars().filter(char::is_ascii_alphanumeric).take(8).collect();
        let dia = |n: i64| -> String {
            b.conn
                .query_row(&format!("SELECT strftime('%Y%m%d', 'now', 'localtime', '-{n} days')"), [], |l| l.get(0))
                .unwrap()
        };
        let nome = |n: i64| format!("rustinho-{}-120000-{disp}.{EXTENSAO}", dia(n));
        let antigas: Vec<String> = [100, 95, 60, 59, 58].iter().map(|n| nome(*n)).collect();
        for n in &antigas {
            std::fs::write(Path::new(&destino).join(n), b"x").unwrap();
        }
        config::gravar(&b.conn, ENVIADAS_NA_PASTA, &antigas.join("\n")).unwrap();
        fazer(&caminho, false).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        let ficaram: Vec<String> = nomes_na_nuvem(&destino).unwrap().into_iter().map(|x| x.0).collect();
        std::env::remove_var("RUSTINHO_REMOTO");
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(ficaram.contains(&nome(60)), "a de 60 dias fica no Drive (90 dias): {ficaram:?}");
        assert!(!ficaram.contains(&nome(100)), "a de 100 dias sai: {ficaram:?}");
    }

    /// 0.9.18: a retenção do Drive só vale para o que este computador mandou.
    #[test]
    fn retencao_do_drive_so_nas_proprias_copias() {
        let la: Vec<String> = ["20260101", "20260102", "20260103", "20260104", "20261015"]
            .iter()
            .map(|d| format!("rustinho-{d}-120000-caixa1.{EXTENSAO}"))
            .collect();
        // Antes (até a 0.9.17) a regra valia para tudo o que estava lá:
        // apagava 2 cópias que podiam ser de outro computador "Caixa 1".
        assert_eq!(para_apagar(&la, "20261015", 30).len(), 2);
        // Nenhuma é minha: nada se apaga, mesmo com o mesmo nome de caixa.
        assert!(apagar_no_drive(&la, &[], "20261015", 30).is_empty());
        // Todas minhas: a regra de sempre (as 3 mais novas e as do prazo).
        let mut v = apagar_no_drive(&la, &la, "20261015", 30);
        v.sort();
        assert_eq!(v, la[..2].to_vec());
        // Só uma minha: só ela pode sair, e não sai (é uma das 3 mais novas).
        assert!(apagar_no_drive(&la, &la[..1], "20261015", 30).is_empty());
    }

    /// T096 (N3 da 3ª conferência, sobre a T091): sem nenhum cadeado, a recusa vem antes de copiar e comprimir
    /// o banco (o automático tenta de novo a cada 5 minutos, e cada tentativa copiava o banco inteiro à toa).
    #[test]
    fn sem_cadeado_a_recusa_vem_antes_de_copiar_o_banco() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("sem-cadeado-cedo");
        let caminho = pasta.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        // Sem nenhum gerente ativo, nenhuma conta abre as cópias novas (T006b, P6: a loja da Beta).
        b.conn.execute("UPDATE usuario SET gerente = 0 WHERE id = ?1", [&ana.id]).unwrap();
        // A queda de teste depois do zip: se a recusa vier depois da cópia, a queda acontece antes dela.
        queda_de_teste::ETAPA.with(|e| e.set("backup_depois_do_zip"));
        let r = fazer(&caminho, false).map(|f| f.arquivo);
        queda_de_teste::ETAPA.with(|e| e.set(""));
        assert!(
            r.as_ref().is_err_and(|e| e.to_string().contains("nenhum gerente consegue abrir os backups novos")),
            "a recusa veio depois de copiar e comprimir o banco ({r:?})"
        );
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 0.9.18: dois computadores com o mesmo nome de caixa ("Caixa 1") na
    /// mesma conta do Google (outra loja, um portátil de teste...). O envio
    /// de um não apaga as cópias do outro; as próprias antigas saem.
    #[test]
    fn drive_nao_apaga_copias_de_outro_computador() {
        let _trava = um_por_vez();
        if !rclone_para_teste() {
            eprintln!("rclone não instalado: teste da nuvem pulado");
            return;
        }
        let pasta = pasta_teste("nuvem-outro");
        let nuvem = pasta.join("drive");
        std::fs::create_dir_all(&nuvem).unwrap();
        let _ambiente_5 = ambiente("RUSTINHO_REMOTO", nuvem.display().to_string());
        let caminho = pasta.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Loja A").unwrap();
        config::gravar(&b.conn, "caixa_nome", "Caixa 1").unwrap();
        config::gravar(&b.conn, "backup_nuvem", "1").unwrap();
        config::gravar(&b.conn, "backup_dias", "7").unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        // As cópias antigas de outro computador seguem na raiz; as deste ficam
        // na pasta identificada da loja, anotadas sob a chave da Beta.
        let antigo = |d: u32, h: &str| format!("rustinho-202601{d:02}-{h}-caixa1.{EXTENSAO}");
        let dele: Vec<String> = (1..=5).map(|d| antigo(d, "080000")).collect();
        let minhas_locais: Vec<String> = (1..=5).map(|d| antigo(d, "180000")).collect();
        for n in &dele {
            std::fs::write(nuvem.join(n), b"x").unwrap();
        }
        let destino = pasta_do_caixa(&b.conn).unwrap().unwrap();
        std::fs::create_dir_all(&destino).unwrap();
        let minhas: Vec<String> = minhas_locais.iter().map(|n| nome_no_drive(&b.conn, n).unwrap()).collect();
        for n in &minhas {
            std::fs::write(Path::new(&destino).join(n), b"x").unwrap();
        }
        config::gravar(&b.conn, ENVIADAS_NA_PASTA, &minhas.join("\n")).unwrap();

        fazer(&caminho, false).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        let ficaram: Vec<String> = nomes_na_nuvem(&destino).unwrap().into_iter().map(|x| x.0).collect();
        for n in &dele {
            assert!(nuvem.join(n).exists(), "apagou a cópia do outro computador: {n}");
        }
        // Das minhas antigas (fora do prazo de 7 dias) ficam só as 2 mais
        // novas: com a de hoje, as 3 mais novas deste computador.
        let minhas_ficaram: Vec<&String> = minhas.iter().filter(|n| ficaram.contains(n)).collect();
        assert_eq!(minhas_ficaram, vec![&minhas[3], &minhas[4]]);
        let lista = config::ler(&b.conn, ENVIADAS_NA_PASTA)
            .unwrap()
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect::<Vec<_>>();
        assert_eq!(lista.len(), 3, "{lista:?}");
        assert!(lista.iter().all(|n| ficaram.contains(n)));
        std::env::remove_var("RUSTINHO_REMOTO");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Loja de teste com a cópia no "Drive" (uma pasta comum, pelo rclone):
    /// gerente Ana (chave da loja criada), envio ligado, `dias` de retenção.
    fn loja_com_drive(nome: &str, dias: i64) -> (PathBuf, PathBuf, PathBuf, Banco) {
        let pasta = pasta_teste(nome);
        let nuvem = pasta.join("drive");
        std::fs::create_dir_all(&nuvem).unwrap();
        std::env::set_var("RUSTINHO_REMOTO", nuvem.display().to_string());
        let caminho = pasta.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Loja D3").unwrap();
        config::gravar(&b.conn, "caixa_nome", "Caixa 1").unwrap();
        config::gravar(&b.conn, "backup_nuvem", "1").unwrap();
        config::gravar(&b.conn, "backup_dias", &dias.to_string()).unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        (pasta, nuvem, caminho, b)
    }

    #[test]
    fn dad01_drive_mantem_a_sequencia_de_duas_copias_do_mesmo_segundo() {
        let _trava = um_por_vez();
        if !rclone_para_teste() {
            eprintln!("rclone não instalado: teste da pasta simulada pulado");
            return;
        }
        let _ambiente = ambiente("RUSTINHO_REMOTO", "");
        let (_, nuvem, caminho, b) = loja_com_drive("dad01-sequencia", 30);
        let destino = PathBuf::from(pasta_do_caixa(&b.conn).unwrap().unwrap());
        assert!(destino.starts_with(&nuvem));
        queda_de_teste::ETAPA.with(|e| e.set("mesmo_segundo"));
        let mut arquivos = Vec::new();
        for nome in ["Loja teste A", "Loja teste B"] {
            config::gravar(&b.conn, "loja_nome", nome).unwrap();
            let local = PathBuf::from(fazer(&caminho, false).unwrap().arquivo);
            let nome = nome_no_drive(&b.conn, local.file_name().unwrap().to_str().unwrap()).unwrap();
            enviar_pendentes(&b.conn, &caminho).unwrap();
            arquivos.push((local, nome));
        }
        queda_de_teste::ETAPA.with(|e| e.set(""));
        assert_ne!(arquivos[0].1, arquivos[1].1);
        let gravada = config::ler(&b.conn, CONFERIDA_NO_DRIVE).unwrap().unwrap();
        let ultima: Value = serde_json::from_str(&gravada).unwrap();
        assert_eq!(ultima["nome"], arquivos[1].1);
        let nome_local = arquivos[1].0.file_name().unwrap().to_str().unwrap();
        let seq = cofre::seq_da_copia(&b.conn, nome_local).unwrap().expect("sequência da segunda cópia");
        assert_eq!(ultima["seq"], seq);
        for (local, remoto) in arquivos {
            assert!(!remoto.contains("caixa1"));
            assert!(std::fs::read(local).unwrap() == std::fs::read(destino.join(remoto)).unwrap());
        }
    }

    /// D3 (aprovada em 24/10): a cópia no Drive só conta como guardada depois
    /// de o Rustinho conferir a de lá (tamanho e MD5 iguais aos da daqui) e
    /// anotar a conferência. Lá já havia um arquivo com o mesmo nome e outro
    /// conteúdo (um envio que parou no meio; uma cópia estragada): antes, o
    /// nome igual bastava, nada era enviado e a cópia ruim contava como feita.
    #[test]
    fn d3_copia_ruim_no_drive_e_enviada_de_novo_e_conferida() {
        let _trava = um_por_vez();
        if !rclone_para_teste() {
            eprintln!("rclone não instalado: teste da nuvem pulado");
            return;
        }
        let (pasta, _nuvem, caminho, b) = loja_com_drive("d3-ruim", 30);
        let feito = fazer(&caminho, false).unwrap();
        let nome_local = Path::new(&feito.arquivo).file_name().unwrap().to_string_lossy().to_string();
        let nome = nome_no_drive(&b.conn, &nome_local).unwrap();
        let remoto = PathBuf::from(pasta_do_caixa(&b.conn).unwrap().unwrap()).join(&nome);
        std::fs::create_dir_all(remoto.parent().unwrap()).unwrap();
        let certo = std::fs::read(&feito.arquivo).unwrap();
        // 1. Metade do arquivo (envio que parou no meio).
        std::fs::write(&remoto, &certo[..certo.len() / 2]).unwrap();
        let r = enviar_pendentes(&b.conn, &caminho);
        let la = std::fs::read(&remoto).unwrap();
        assert!(r.is_ok(), "{r:?}");
        assert!(la == certo, "a cópia pela metade no Drive contou como guardada");
        let confirmada = config::ler(&b.conn, "backup_nuvem_confirmada").unwrap().unwrap_or_default();
        assert!(confirmada.contains(&nome), "a conferência foi anotada: {confirmada}");
        // 2. Mesmo tamanho, um byte trocado (cópia estragada lá).
        let mut ruim = certo.clone();
        let fim = ruim.len() - 1;
        ruim[fim] ^= 1;
        std::fs::write(&remoto, &ruim).unwrap();
        enviar_pendentes(&b.conn, &caminho).unwrap();
        assert!(std::fs::read(&remoto).unwrap() == certo, "a cópia estragada no Drive contou como guardada");
        assert!(situacao(&b.conn).unwrap().nuvem_erro.is_empty());
        std::env::remove_var("RUSTINHO_REMOTO");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// D3: o rclone diz que enviou, mas a cópia que ficou lá é menor (envio
    /// cortado). Não conta como guardada: fica o erro na tela, a hora do
    /// último envio não muda, a conferência não é anotada e as cópias antigas
    /// deste computador que estão lá NÃO são apagadas (só depois de uma nova
    /// conferida).
    #[cfg(unix)]
    #[test]
    fn d3_envio_cortado_nao_conta_como_guardado() {
        use std::os::unix::fs::PermissionsExt;
        let _trava = um_por_vez();
        if !rclone_para_teste() {
            eprintln!("rclone não instalado: teste da nuvem pulado");
            return;
        }
        let (pasta, nuvem, caminho, b) = loja_com_drive("d3-cortado", 7);
        let antigas: Vec<String> = (1..=5).map(|d| format!("rustinho-202601{d:02}-180000-caixa1.{EXTENSAO}")).collect();
        for n in &antigas {
            std::fs::write(nuvem.join(n), b"x").unwrap();
        }
        config::gravar(&b.conn, ENVIADAS_AO_DRIVE, &antigas.join("\n")).unwrap();
        // "copyto ... ORIGEM DESTINO": envia e corta o que ficou lá (o
        // destino é o último argumento).
        let cortador = pasta.join("rclone-cortado.sh");
        std::fs::write(
            &cortador,
            "#!/bin/sh\nif [ \"$1\" = copyto ]; then rclone \"$@\" || exit $?; for a; do d=$a; done; \
             truncate -s 100 \"$d\"; exit 0; fi\nexec rclone \"$@\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&cortador, std::fs::Permissions::from_mode(0o755)).unwrap();
        fazer(&caminho, false).unwrap();
        let _ambiente_7 = ambiente("RUSTINHO_RCLONE", cortador.display().to_string());
        let r = enviar_pendentes(&b.conn, &caminho);
        std::env::remove_var("RUSTINHO_RCLONE");
        let s = situacao(&b.conn).unwrap();
        assert!(r.is_err(), "o envio cortado contou como guardado");
        assert!(!s.nuvem_erro.is_empty(), "o erro aparece na tela");
        assert!(s.nuvem_ultimo.is_empty(), "a hora do último envio não muda");
        assert!(config::ler(&b.conn, "backup_nuvem_confirmada").unwrap().is_none());
        for n in &antigas {
            assert!(nuvem.join(n).exists(), "apagou uma cópia antiga sem ter a nova conferida: {n}");
        }
        // Com o envio normal de novo, a nova é conferida e as antigas saem.
        enviar_pendentes(&b.conn, &caminho).unwrap();
        assert!(config::ler(&b.conn, "backup_nuvem_confirmada").unwrap().is_some());
        assert!(!situacao(&b.conn).unwrap().nuvem_ultimo.is_empty());
        assert!(antigas.iter().filter(|n| nuvem.join(n).exists()).count() < antigas.len());
        std::env::remove_var("RUSTINHO_REMOTO");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Item 8 (frente estab): restaurar e fazer backup não andam juntos. Com
    /// um backup em andamento (a vez do backup ocupada), restaurar é recusado
    /// sem mexer em nada (nem a marca de restauração é gravada); com outra
    /// operação em andamento (uma restauração usa a mesma vez), "fazer backup
    /// agora" é recusado e o backup automático não começa. Sem nada em
    /// andamento, a mesma restauração funciona.
    #[test]
    fn estab_restaurar_e_backup_nao_andam_juntos() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("juntos");
        let caminho = pasta.join("rustinho.db");
        let mut b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Antes").unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        let feito = fazer(&caminho, false).unwrap();
        config::gravar(&b.conn, "loja_nome", "Depois").unwrap();
        let backups = ajustes(&b.conn, Some(&caminho)).unwrap().pasta;
        let quantas = listar(&backups).len();

        let vez = Vez::pegar("Fazendo o backup…").expect("ninguém mais estava fazendo backup");
        let e = restaurar(&mut b.conn, Some(&caminho), &feito.arquivo, false, "1111").unwrap_err();
        assert!(e.to_string().contains("backup em andamento"), "{e}");
        assert_eq!(config::nome_loja(&b.conn).unwrap(), "Depois", "nada mudou");
        assert!(!marca_da_restauracao(&caminho).exists());
        let e = agora(caminho.clone()).unwrap_err();
        assert!(e.to_string().contains("em andamento"), "{e}");
        config::gravar(&b.conn, "backup_ultimo", "").unwrap();
        automatico(caminho.clone());
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(listar(&backups).len(), quantas, "o backup automático começou durante outra operação");
        drop(vez);

        let inicio = Instant::now();
        while ocupado() {
            assert!(inicio.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(50));
        }
        restaurar(&mut b.conn, Some(&caminho), &feito.arquivo, false, "1111").unwrap();
        assert_eq!(config::nome_loja(&b.conn).unwrap(), "Antes");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Item 3 (frente estab): um backup estragado na pasta (um byte trocado
    /// no meio, ou o fim cortado) é recusado na conferência, antes de
    /// qualquer mudança: o banco fica como está, a marca da restauração não é
    /// gravada e nem a cópia de antes é feita.
    #[test]
    fn estab_backup_estragado_nao_muda_nada() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("estragado");
        let caminho = pasta.join("rustinho.db");
        let mut b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Antes").unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        let feito = fazer(&caminho, false).unwrap();
        config::gravar(&b.conn, "loja_nome", "Depois").unwrap();
        let backups = ajustes(&b.conn, Some(&caminho)).unwrap().pasta;
        let bytes = std::fs::read(&feito.arquivo).unwrap();
        let mut trocado = bytes.clone();
        let meio = trocado.len() / 2;
        trocado[meio] ^= 0x40;
        let com_byte_trocado = pasta.join("trocado.rbk");
        std::fs::write(&com_byte_trocado, &trocado).unwrap();
        let cortado = pasta.join("cortado.rbk");
        std::fs::write(&cortado, &bytes[..bytes.len() - 100]).unwrap();
        for ruim in [&com_byte_trocado, &cortado] {
            let quantas = listar(&backups).len();
            let e = restaurar(&mut b.conn, Some(&caminho), &ruim.display().to_string(), false, "1111").unwrap_err();
            assert!(e.to_string().contains("estragado") || e.to_string().contains("incompleto"), "{e}");
            assert_eq!(config::nome_loja(&b.conn).unwrap(), "Depois", "nada mudou");
            assert!(!marca_da_restauracao(&caminho).exists());
            assert_eq!(listar(&backups).len(), quantas, "nem a cópia de antes foi feita");
        }
        // O backup bom continua restaurando.
        restaurar(&mut b.conn, Some(&caminho), &feito.arquivo, false, "1111").unwrap();
        assert_eq!(config::nome_loja(&b.conn).unwrap(), "Antes");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// R-3 (revisão cruzada de 13/11, 7.5 × restaurar; sonda S2): a contagem
    /// de peças guardada da conexão (PEND-39) é esquecida logo depois de trocar
    /// o banco (`conn.restore`, na mesma conexão da tela). Antes ela só era
    /// refeita porque alguma gravação na conexão vinha antes (`anotar`, com o
    /// caminho do banco) ou depois (`Pendente::aplicar`). Aqui não há nenhuma:
    /// sem o caminho do banco (sem a cópia de antes) e parando logo depois da
    /// troca (`depois_da_troca`). Em `da963e1`: cabeçalho 30 com 20 peças.
    #[test]
    fn r3_contagem_esquecida_ao_trocar_o_banco() {
        let _vez = um_por_vez();
        let pasta = pasta_teste("r3");
        let caminho = pasta.join("rustinho.db");
        let mut b = Banco::abrir(&caminho).unwrap();
        crate::faixas::assumir(&b.conn).unwrap();
        let u = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1234", true).unwrap().id;
        crate::usuarios::definir_gerente(&b.conn, &u, true).unwrap();
        let nova = |b: &Banco, nome: String| {
            let mut f = crate::produtos::ficha_nova(&b.conn).unwrap();
            f.nome = nome;
            f.custo = "10".into();
            crate::produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        };
        for i in 0..20 {
            nova(&b, format!("Peça {i}"));
        }
        let feito = fazer(&caminho, false).unwrap();
        for i in 20..30 {
            nova(&b, format!("Peça {i}"));
        }
        let cabecalho = |c: &Connection| crate::busca::buscar_pagina(c, "", false, 10, 0).unwrap().total;
        assert_eq!(cabecalho(&b.conn), 30);
        assert_eq!(cabecalho(&b.conn), 30, "a segunda vem da contagem guardada");
        queda_de_teste::ETAPA.with(|e| e.set("depois_da_troca"));
        let r = restaurar(&mut b.conn, None, &feito.arquivo, false, "1234");
        queda_de_teste::ETAPA.with(|e| e.set(""));
        assert!(r.is_err(), "a queda simulada não aconteceu");
        let real: i64 = b.conn.query_row("SELECT COUNT(*) FROM produto WHERE ativo = 1", [], |l| l.get(0)).unwrap();
        assert_eq!(real, 20, "o banco é o do backup");
        assert_eq!(cabecalho(&b.conn), real, "a contagem guardada ficou a do banco de antes da troca");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// RC2-5 (revisão cruzada 2): quantas vezes o índice de todas as peças
    /// foi refeito nesta linha de execução, desde zerar.
    fn refeitos() -> usize {
        crate::sync::REFEITOS_DE_TODAS.with(|c| c.get())
    }

    fn zerar_refeitos() {
        crate::sync::REFEITOS_DE_TODAS.with(|c| c.set(0));
    }

    /// Loja num arquivo com a gerente Ana (1234) e uma peça com um GTIN só no
    /// `produto_gtin`. Devolve (pasta, banco, banco aberto, id da peça, GTIN).
    fn loja_com_gtin(nome: &str) -> (PathBuf, PathBuf, Banco, String, String) {
        let pasta = pasta_teste(nome);
        let db = pasta.join("rustinho.db");
        let b = Banco::abrir(&db).unwrap();
        crate::faixas::assumir(&b.conn).unwrap();
        let u = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1234", true).unwrap().id;
        crate::usuarios::definir_gerente(&b.conn, &u, true).unwrap();
        let gtin = "7895551234560".to_string();
        let mut f = crate::produtos::ficha_nova(&b.conn).unwrap();
        f.nome = "Rolamento traseiro".into();
        f.custo = "10".into();
        f.gtins = vec![crate::catalogo::codigos::GtinFicha {
            gtin: gtin.clone(),
            tipo: "comercial".into(),
            origem: "manual".into(),
        }];
        let id = crate::produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        (pasta, db, b, id, gtin)
    }

    /// RC2-5: um backup já da 5.2 (com a marca `sync_inicio:produto_gtin`, o
    /// índice certo) restaurado não refaz o índice de todas as peças, nem na
    /// restauração nem na abertura seguinte. Em `1606ad0`: refazia uma vez.
    #[test]
    fn rc2_5_backup_da_5_2_nao_refaz_o_indice() {
        let _vez = um_por_vez();
        let (pasta, db, mut b, id, gtin) = loja_com_gtin("rc2-5-com-marca");
        let feito = fazer(&db, false).unwrap();
        zerar_refeitos();
        restaurar(&mut b.conn, Some(&db), &feito.arquivo, false, "1234").unwrap();
        let acha =
            |b: &Banco| crate::busca::buscar(&b.conn, &gtin[4..12], true, 50).unwrap().iter().any(|p| p.id == id);
        assert!(acha(&b), "o pedaço do GTIN acha depois de restaurar");
        drop(b);
        let b = Banco::abrir(&db).unwrap();
        assert!(acha(&b));
        assert_eq!(refeitos(), 0, "um backup da 5.2 refez o índice de todas as peças");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// RC2-5: um backup de antes da 5.2 (índice velho do D01, sem a marca)
    /// restaurado refaz o índice uma vez só: na restauração (o pedaço do GTIN
    /// acha logo depois), e não de novo na abertura seguinte, quando a 5.2
    /// registra os GTINs dele (D-I2). Em `1606ad0`: refazia duas vezes.
    #[test]
    fn rc2_5_backup_de_antes_da_5_2_refaz_o_indice_uma_vez() {
        let _vez = um_por_vez();
        let (pasta, db, b, id, gtin) = loja_com_gtin("rc2-5-sem-marca");
        b.conn
            .execute(
                "UPDATE produto SET busca = 'rolamento traseiro', codigos = ' ' || codigo || ' ' WHERE id = ?1",
                [&id],
            )
            .unwrap();
        b.conn.execute("DELETE FROM config WHERE chave = 'sync_inicio:produto_gtin'", []).unwrap();
        let feito = fazer(&db, false).unwrap();
        drop(b);
        let mut b = Banco::abrir(&db).unwrap(); // atualiza para a 5.2 (R-1)
        zerar_refeitos();
        restaurar(&mut b.conn, Some(&db), &feito.arquivo, false, "1234").unwrap();
        let acha =
            |b: &Banco| crate::busca::buscar(&b.conn, &gtin[4..12], true, 50).unwrap().iter().any(|p| p.id == id);
        assert!(acha(&b), "logo depois de restaurar, o pedaço do GTIN não acha");
        drop(b);
        let b = Banco::abrir(&db).unwrap();
        assert!(acha(&b), "ao abrir de novo, o pedaço do GTIN não acha");
        assert_eq!(refeitos(), 1, "o índice de todas as peças não foi refeito uma vez só");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// T071 (AUD-A-1 = OPUS-A-1 da auditoria da 0.9.18-dev.3.3.3): um backup feito por outra linha de versões
    /// (a 0.9.18-dev.3, com a estrutura 24 ou 25 dela) é recusado ao conferir e ao restaurar, antes de trocar o
    /// banco; antes, a restauração trocava o banco e na abertura seguinte o Rustinho não abria mais (N01). 010 (T002):
    /// essas amostras têm dados e são de antes da Beta, então a recusa agora tem o texto das cópias de antes da Beta.
    #[test]
    fn backup_de_outra_linha_e_recusado_antes_de_trocar_o_banco() {
        use std::io::Write as _;
        let _trava = um_por_vez();
        let amostras = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("amostras_dev3");
        for amostra in ["dev3_estrutura24.db", "dev3_estrutura25.db"] {
            let pasta = pasta_teste("outra-linha");
            let caminho = pasta.join("rustinho.db");
            let mut b = Banco::abrir(&caminho).unwrap();
            config::gravar(&b.conn, "loja_nome", "Loja de Agora").unwrap();
            // o backup sem senha (magia + 0 + zip), com o banco da outra linha dentro
            let mut zip_bytes = std::io::Cursor::new(Vec::new());
            {
                let mut z = zip::ZipWriter::new(&mut zip_bytes);
                let opcoes = zip::write::SimpleFileOptions::default();
                z.start_file("info.json", opcoes).unwrap();
                z.write_all(br#"{"loja":"Loja Teste","caixa":"Caixa 1"}"#).unwrap();
                z.start_file("rustinho.db", opcoes).unwrap();
                z.write_all(&std::fs::read(amostras.join(amostra)).unwrap()).unwrap();
                z.finish().unwrap();
            }
            let mut arquivo = MAGICA.to_vec();
            arquivo.push(0);
            arquivo.extend(zip_bytes.into_inner());
            let rbk = pasta.join("rustinho-20261101-120000-Caixa1.rbk");
            std::fs::write(&rbk, arquivo).unwrap();

            let conferido = conferir(&b.conn, &rbk, "").map(|i| i.loja);
            assert!(
                conferido.as_ref().is_err_and(|e| e.to_string().contains("versão anterior")),
                "{amostra}: a conferência aceitou o backup de outra linha ({conferido:?})"
            );
            let r = restaurar(&mut b.conn, Some(&caminho), rbk.to_str().unwrap(), false, "").map(|i| i.loja);
            assert!(
                r.as_ref().is_err_and(|e| e.to_string().contains("versão anterior")),
                "{amostra}: a restauração não recusou o backup de outra linha ({r:?})"
            );
            assert_eq!(config::nome_loja(&b.conn).unwrap(), "Loja de Agora", "{amostra}: o banco foi trocado");
            drop(b);
            // o Rustinho continua abrindo o banco de antes
            let b = Banco::abrir(&caminho).unwrap_or_else(|e| panic!("{amostra}: o banco não abre mais: {e}"));
            assert_eq!(config::nome_loja(&b.conn).unwrap(), "Loja de Agora");
            drop(b);
            let _ = std::fs::remove_dir_all(&pasta);
        }
    }

    // -----------------------------------------------------------------------------------------------------------------
    // 010 (T024a, V5 e V6 do 26a, com a emenda E-99): os erros de disco do backup na tela são frases simples (o lugar,
    // a causa e o conselho), sem o caminho inteiro nem o texto do sistema ("os error"); o detalhe vai ao registro.
    // -----------------------------------------------------------------------------------------------------------------

    /// O conselho do backup na pasta escolhida (e ao gravar), com o "pen drive" (E-99, M-1 e M-2).
    const T024A_CONSELHO_PASTA: &str =
        "Confira o pen drive ou o disco, ou escolha outra pasta em Configurações › Simultaneidade › Backup.";
    /// O conselho ao ler um backup (E-99).
    const T024A_CONSELHO_LER: &str = "Confira se o pen drive ou o disco com o backup está ligado.";
    /// O ramo "outro" e o conselho dos lugares internos (Computador e Restauração).
    const T024A_TENTE: &str = "Tente de novo; se continuar, avise o suporte.";
    /// O conselho do disco cheio nos lugares internos (parecer 101, AJ-7).
    const T024A_LIBERE: &str = "Libere espaço e tente de novo.";

    /// Contrato do registro (T024a, §1.2): `erro_de_disco` anota "backup: <onde com caminho>: {e}"; para a pasta do
    /// backup, "backup: pasta <caminho inteiro>: <o erro do sistema>".
    fn t024a_registro_da_pasta(caminho: &Path, e: &str) -> String {
        format!("backup: pasta {}: {e}", caminho.display())
    }

    /// T1: disco cheio na pasta do backup. A frase diz o nome da pasta (só o último pedaço), a causa e o conselho; o
    /// caminho inteiro e o "os error" vão só ao registro, uma vez.
    #[test]
    fn t024a_disco_cheio_na_pasta_frase_sem_caminho_e_detalhe_no_registro() {
        let id = tempo::novo_id();
        let caminho = PathBuf::from(format!("/home/ze/Peças-{id}/backups"));
        let detalhe = format!("No space left on device (os error 28) {id}");
        let e = erro_pasta(&caminho, std::io::Error::new(std::io::ErrorKind::StorageFull, detalhe.clone()));
        let frase = e.to_string();
        assert_eq!(
            frase,
            format!("Não deu para gravar o backup na pasta “backups”: o disco está cheio. {T024A_CONSELHO_PASTA}")
        );
        assert_eq!(e.para_a_tela(), frase, "é uma frase para a tela (validação)");
        for proibido in ["/home/ze", "Peças", "os error", id.as_str()] {
            assert!(!frase.contains(proibido), "a tela mostra \"{proibido}\": {frase}");
        }
        assert_eq!(
            crate::registro::ler_teste_contagem(&t024a_registro_da_pasta(&caminho, &detalhe)),
            1,
            "o detalhe (caminho e erro do sistema) vai ao registro uma vez"
        );
    }

    /// T1b: o ramo "outro" (um erro do sistema sem causa conhecida) não mostra o texto do sistema: só o começo e o
    /// "Tente de novo; …". O detalhe continua indo ao registro.
    #[test]
    fn t024a_erro_de_pasta_sem_causa_conhecida_nao_mostra_o_texto_do_sistema() {
        let id = tempo::novo_id();
        let caminho = PathBuf::from(format!("/home/ze/{id}/backups"));
        let detalhe = format!("Input/output error (os error 5) {id}");
        let e = erro_pasta(&caminho, std::io::Error::other(detalhe.clone()));
        let frase = e.to_string();
        assert_eq!(frase, format!("Não deu para gravar o backup na pasta “backups”. {T024A_TENTE}"));
        assert!(!frase.contains("os error") && !frase.contains("Input/output"), "{frase}");
        assert_eq!(crate::registro::ler_teste_contagem(&t024a_registro_da_pasta(&caminho, &detalhe)), 1);
    }

    /// T1c: a causa de cada tipo de erro na pasta do backup (E-99: "sem permissão para usar a pasta", "a pasta não foi
    /// encontrada"; o `IsADirectory` cai no "outro"); sem nome (a raiz) ou com nome que começa com "." (a pasta
    /// temporária do cofre), a frase diz "na pasta escolhida".
    #[test]
    fn t024a_causa_de_cada_tipo_de_erro_na_pasta() {
        use std::io::ErrorKind as K;
        let pasta = Path::new("/media/ze/PENDRIVE/backups");
        let com =
            |causa: &str| format!("Não deu para gravar o backup na pasta “backups”: {causa}. {T024A_CONSELHO_PASTA}");
        let outro = format!("Não deu para gravar o backup na pasta “backups”. {T024A_TENTE}");
        let casos: Vec<(K, String)> = vec![
            (K::StorageFull, com("o disco está cheio")),
            (K::QuotaExceeded, com("o disco está cheio")),
            (
                K::FileTooLarge,
                "Não deu para gravar o backup na pasta “backups”: o arquivo é grande demais. Este disco não aceita um \
                 arquivo desse tamanho, mesmo com espaço livre. Use outro pen drive ou disco, ou escolha outra pasta em \
                 Configurações › Simultaneidade › Backup."
                    .into(),
            ),
            (K::PermissionDenied, com("sem permissão para usar a pasta")),
            (K::NotFound, com("a pasta não foi encontrada")),
            (K::ReadOnlyFilesystem, com("o disco só deixa ler")),
            (K::NotADirectory, com("no lugar da pasta tem um arquivo")),
            (K::AlreadyExists, com("no lugar da pasta tem um arquivo")),
            (K::IsADirectory, outro.clone()),
            (K::Other, outro.clone()),
            (K::Interrupted, outro),
        ];
        for (tipo, esperada) in casos {
            let frase =
                erro_pasta(pasta, std::io::Error::new(tipo, format!("texto do sistema (os error 99) {tipo:?}")))
                    .to_string();
            assert_eq!(frase, esperada, "{tipo:?}");
            assert!(!frase.contains("/media") && !frase.contains("os error"), "{tipo:?}: {frase}");
        }
        for sem_nome in [Path::new("/"), Path::new("/home/ze/.rustinho-tmp-0193")] {
            let frase =
                erro_pasta(sem_nome, std::io::Error::new(K::StorageFull, "No space left on device (os error 28)"))
                    .to_string();
            assert_eq!(
                frase,
                format!("Não deu para gravar o backup na pasta escolhida: o disco está cheio. {T024A_CONSELHO_PASTA}"),
                "{}",
                sem_nome.display()
            );
        }
    }

    /// T2 (o `pasta_que_nao_da` mais forte): com um arquivo no lugar da pasta, o erro gravado para a tela não traz o
    /// caminho; traz o nome da pasta ("“sub”") e a causa.
    #[test]
    fn t024a_pasta_que_nao_da_sem_caminho_na_tela() {
        let pasta = pasta_teste("t024a-ruim");
        let caminho = pasta.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        let bloqueio = pasta.join("bloqueio");
        std::fs::write(&bloqueio, "x").unwrap();
        config::gravar(&b.conn, "backup_pasta", &bloqueio.join("sub").display().to_string()).unwrap();
        let e = fazer(&caminho, false).unwrap_err().to_string();
        let na_tela = situacao(&b.conn).unwrap().erro;
        assert_eq!(e, na_tela);
        // Parecer 101 (AJ-2): o tipo do erro muda com o sistema (no Windows, o esperado é "já existe", com a mesma
        // causa, mas não foi visto aqui). Em todo sistema: o começo com o nome da pasta, sem caminho nem texto do
        // sistema; a frase exata, só no Linux.
        assert!(na_tela.starts_with("Não deu para gravar o backup na pasta “sub”"), "{na_tela}");
        #[cfg(unix)]
        assert_eq!(
            na_tela,
            format!(
                "Não deu para gravar o backup na pasta “sub”: no lugar da pasta tem um arquivo. {T024A_CONSELHO_PASTA}"
            )
        );
        assert!(!na_tela.contains(&pasta.display().to_string()), "o caminho inteiro foi para a tela: {na_tela}");
        assert!(!na_tela.contains("os error"), "{na_tela}");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// T3: o `anotar` (o backup automático não passa pelo `envelope`) grava para a tela a frase genérica do erro do
    /// programa e do banco, e o detalhe vai ao registro ("backup: {e}"). O erro de validação passa como está.
    #[test]
    fn t024a_anotar_grava_a_frase_e_manda_o_detalhe_ao_registro() {
        let b = Banco::em_memoria().unwrap();
        let id = tempo::novo_id();
        let interno = Erro::Interno(format!("falha ao comprimir: teste {id}"));
        let registro_interno = format!("backup: {interno}");
        anotar(&b.conn, &Err(interno)).unwrap();
        assert_eq!(situacao(&b.conn).unwrap().erro, crate::erro::TEXTO_ERRO_INTERNO);
        assert_eq!(crate::registro::ler_teste_contagem(&registro_interno), 1, "{registro_interno}");

        let banco = Erro::Banco(rusqlite::Error::InvalidColumnName(format!("coluna_de_teste_{id}")));
        let registro_banco = format!("backup: {banco}");
        anotar(&b.conn, &Err(banco)).unwrap();
        assert_eq!(situacao(&b.conn).unwrap().erro, crate::erro::TEXTO_ERRO_DO_BANCO);
        assert_eq!(crate::registro::ler_teste_contagem(&registro_banco), 1, "{registro_banco}");

        // Controle: a frase de validação (já em português) vai como está.
        anotar(&b.conn, &Err(Erro::validacao("Frase de validação de teste."))).unwrap();
        assert_eq!(situacao(&b.conn).unwrap().erro, "Frase de validação de teste.");
    }

    /// T4: uma falha interna no meio do `fazer` (a queda de teste depois do zip) não põe "Erro interno: …" na tela.
    #[test]
    fn t024a_falha_interna_no_backup_nao_vai_para_a_tela() {
        let _trava = um_por_vez();
        let privada = pasta_teste("t024a-queda-privada");
        let destino = pasta_teste("t024a-queda-destino");
        let caminho = privada.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Loja Teste").unwrap();
        config::gravar(&b.conn, "caixa_nome", "Caixa 1").unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        let ajustes = AjustesEntrada { pasta: destino.display().to_string(), dias: "7".into(), hora: "18:00".into() };
        salvar_ajustes(&b.conn, Some(&caminho), &ajustes).unwrap();

        queda_de_teste::ETAPA.with(|e| e.set("backup_depois_do_zip"));
        let r = fazer(&caminho, false);
        queda_de_teste::ETAPA.with(|e| e.set(""));
        assert!(r.is_err(), "a queda simulada não aconteceu");
        let na_tela = situacao(&b.conn).unwrap().erro;
        assert_eq!(na_tela, crate::erro::TEXTO_ERRO_INTERNO);
        assert!(!na_tela.contains("Erro interno:") && !na_tela.contains("queda simulada"), "{na_tela}");
        drop(b);
        let _ = std::fs::remove_dir_all(&privada);
        let _ = std::fs::remove_dir_all(&destino);
    }

    /// Um destino de escrita que sempre falha com o erro dado (disco cheio, por exemplo).
    struct T024aEscritaQueFalha(std::io::ErrorKind);

    impl std::io::Write for T024aEscritaQueFalha {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(self.0, "falha do sistema (os error 28)"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Uma origem de leitura que sempre falha com o erro dado.
    struct T024aLeituraQueFalha(std::io::ErrorKind);

    impl std::io::Read for T024aLeituraQueFalha {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(self.0, "falha do sistema (os error 2)"))
        }
    }

    /// T5: gravar o backup com o disco cheio, ler com o arquivo sumido e abrir um backup que não existe: frases com a
    /// causa e o conselho, sem o texto do sistema nem o caminho.
    #[test]
    fn t024a_gravar_e_ler_o_backup_frases_com_a_causa() {
        let chave = [3u8; 32];
        let comeco = [1u8; 7];
        let mut entrada: &[u8] = b"conteudo do zip de teste";
        let e =
            escrever_pedacos(&mut entrada, &mut T024aEscritaQueFalha(std::io::ErrorKind::StorageFull), &chave, &comeco)
                .unwrap_err()
                .to_string();
        assert_eq!(e, format!("Não deu para gravar o backup: o disco está cheio. {T024A_CONSELHO_PASTA}"));

        let mut saida = Vec::new();
        let e = ler_pedacos(
            &mut T024aLeituraQueFalha(std::io::ErrorKind::NotFound),
            &mut saida,
            &chave,
            &comeco,
            senha_errada,
        )
        .unwrap_err()
        .to_string();
        // Parecer 101 (AJ-8): ao ler, o que falta é o arquivo do backup, não a pasta.
        let ler = format!("Não deu para ler o backup: o arquivo do backup não foi encontrado. {T024A_CONSELHO_LER}");
        assert_eq!(e, ler);

        let pasta = pasta_teste("t024a-ausente");
        let ausente = pasta.join("rustinho-20261206-180000-caixa1.rbk");
        let mut saida = Vec::new();
        let e = desembrulhar(&ausente, &mut saida, &sem_senha()).unwrap_err().to_string();
        assert_eq!(e, ler);
        assert!(!e.contains(&pasta.display().to_string()) && !e.contains("os error"), "{e}");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// T6: a pasta temporária que não dá para criar (um arquivo no lugar da pasta privada) e a marca da restauração
    /// que não dá para gravar (pasta ausente): frases sem caminho. No lugar interno, o `NotFound` cai no "outro"
    /// (E-99, M-1).
    #[test]
    fn t024a_pasta_temporaria_e_marca_da_restauracao_sem_caminho() {
        let pasta = pasta_teste("t024a-temporaria");
        let arquivo = pasta.join("nao-e-pasta");
        std::fs::write(&arquivo, "x").unwrap();
        let e = Temporaria::nova(&arquivo).err().expect("a pasta temporária não podia ser criada").to_string();
        // Parecer 101 (AJ-2): o tipo do erro muda com o sistema (no Windows, o esperado é "já existe", com a mesma
        // causa, mas não foi visto aqui). Em todo sistema: o começo, sem caminho nem texto do sistema; a frase exata,
        // só no Linux.
        assert!(e.starts_with("Não deu para preparar a cópia neste computador"), "{e}");
        #[cfg(unix)]
        assert_eq!(
            e,
            format!("Não deu para preparar a cópia neste computador: no lugar da pasta tem um arquivo. {T024A_TENTE}")
        );
        assert!(!e.contains(&pasta.display().to_string()) && !e.contains("os error"), "{e}");

        let b = Banco::em_memoria().unwrap();
        let pendente = Pendente::ler(&b.conn).unwrap();
        let marca = pasta.join("nao-existe").join("rustinho.db.restaurando");
        let e = pendente.gravar(&marca).unwrap_err().to_string();
        assert_eq!(e, format!("Não deu para começar a restauração, e nada foi mudado. {T024A_TENTE}"));
        assert!(!e.contains(&pasta.display().to_string()) && !e.contains("os error"), "{e}");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// T7b: a restauração em que a cópia de antes falha por um erro interno (a queda de teste depois do zip): a frase
    /// diz que nada foi mudado, com a frase genérica no lugar do "Erro interno: queda simulada", e o detalhe vai ao
    /// registro.
    #[test]
    fn t024a_copia_de_antes_que_falha_nao_mostra_o_erro_interno() {
        let _trava = um_por_vez();
        let pasta = pasta_teste("t024a-copia-de-antes");
        let caminho = pasta.join("rustinho.db");
        let mut b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Loja Teste").unwrap();
        config::gravar(&b.conn, "caixa_nome", "Caixa 1").unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        crate::loja::criar_da_beta(&b.conn, &ana.id, "1111", None).unwrap();
        let feito = fazer(&caminho, false).unwrap();
        config::gravar(&b.conn, "loja_nome", "Depois do backup").unwrap();

        // (O texto da queda de teste é fixo: a contagem é a diferença, e só os testes com a trava a provocam.)
        let detalhe = format!("backup: {}", queda_de_teste::erro());
        let anotado_antes = crate::registro::ler_teste_contagem(&detalhe);
        queda_de_teste::ETAPA.with(|e| e.set("backup_depois_do_zip"));
        let r = restaurar(&mut b.conn, Some(&caminho), &feito.arquivo, false, "1111");
        queda_de_teste::ETAPA.with(|e| e.set(""));
        let e = r.expect_err("a cópia de antes devia ter falhado").to_string();
        assert_eq!(
            e,
            format!("Nada foi mudado, porque a cópia de antes não foi guardada. {}", crate::erro::TEXTO_ERRO_INTERNO)
        );
        assert!(!e.contains("Erro interno:") && !e.contains("queda simulada"), "{e}");
        assert_eq!(config::nome_loja(&b.conn).unwrap(), "Depois do backup", "nada foi mudado");
        assert!(
            crate::registro::ler_teste_contagem(&detalhe) > anotado_antes,
            "o detalhe da falha interna não foi ao registro ({detalhe})"
        );
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Contrato do registro (T024a, ponto l, escolhido pelos testes): a cópia que não passa na conferência anota
    /// "backup: a cópia gravada não passou na conferência e foi apagada: {e}".
    fn t024a_registro_da_conferencia(e: &str) -> String {
        format!("backup: a cópia gravada não passou na conferência e foi apagada: {e}")
    }

    /// T17 (ponto l, E-99 M-5 e B-2): com o limite de teste do banco em 1000 bytes (só nesta tarefa), a conferência
    /// recusa a cópia recém-gravada. O teste confere a frase (no erro e na situação do backup), uma linha a mais no
    /// registro com o motivo, que a cópia recusada saiu da pasta e que os backups antigos ficaram. 010 (T024b, AM-3 a):
    /// o comentário de antes descrevia outro jeito de provocar a falha.
    #[test]
    fn t024a_copia_que_nao_passa_na_conferencia_frase_e_antigos_mantidos() {
        let _trava = um_por_vez();
        let privada = pasta_teste("t024a-conferencia-privada");
        let destino = pasta_teste("t024a-conferencia-destino");
        let caminho = privada.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        config::gravar(&b.conn, "loja_nome", "Loja Teste").unwrap();
        config::gravar(&b.conn, "caixa_nome", "Caixa 1").unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        let ajustes = AjustesEntrada { pasta: destino.display().to_string(), dias: "7".into(), hora: "18:00".into() };
        salvar_ajustes(&b.conn, Some(&caminho), &ajustes).unwrap();
        let velhas = copias_velhas(&destino);

        // (O limite de teste vale só nesta tarefa: só este teste provoca este texto no registro.)
        let motivo = "O banco dentro do backup é grande demais para abrir neste aparelho.";
        let anotado_antes = crate::registro::ler_teste_contagem(&t024a_registro_da_conferencia(motivo));
        limites_de_teste::BANCO.with(|c| c.set(1000));
        let r = fazer(&caminho, false);
        limites_de_teste::BANCO.with(|c| c.set(0));
        let e = r.expect_err("a conferência devia ter recusado a cópia").to_string();
        let esperada = format!(
            "A cópia foi gravada, mas não passou na conferência e foi apagada. Os backups antigos foram mantidos. {motivo}"
        );
        assert_eq!(e, esperada);
        assert_eq!(situacao(&b.conn).unwrap().erro, esperada);
        assert_eq!(
            crate::registro::ler_teste_contagem(&t024a_registro_da_conferencia(motivo)) - anotado_antes,
            1,
            "o detalhe da conferência não foi ao registro"
        );
        assert!(velhas.iter().all(|v| v.exists()), "os backups antigos foram apagados");
        assert_eq!(
            rbk_na_pasta(&destino),
            velhas.len(),
            "na pasta devia haver só os backups antigos (a cópia que não passou ficou, ou uma antiga sumiu)"
        );
        drop(b);
        let _ = std::fs::remove_dir_all(&privada);
        let _ = std::fs::remove_dir_all(&destino);
    }

    /// T18 (ponto m, E-99 M-5): o zip temporário que não dá para gravar ao abrir um backup (no lugar dele há uma
    /// pasta) sai com a frase de "Computador", sem caminho nem texto do sistema.
    #[test]
    fn t024a_abrir_com_o_zip_temporario_ilegivel_frase_do_computador() {
        let pasta = pasta_teste("t024a-abrir");
        let tmp = Temporaria::nova(&pasta).unwrap();
        std::fs::create_dir_all(tmp.0.join("aberto.zip")).unwrap();
        let arquivo = pasta.join("rustinho-20261206-180000-caixa1.rbk");
        let e = abrir(&arquivo, &sem_senha(), &tmp).expect_err("abrir devia falhar").to_string();
        // Parecer 101 (AJ-2): o tipo do erro muda com o sistema (no Linux, "é uma pasta", que cai no "outro"; no
        // Windows, criar um arquivo onde há uma pasta costuma dar "sem permissão"). Em todo sistema: a frase de
        // "Computador", sem caminho nem texto do sistema; a frase exata, só no Linux.
        assert!(e.starts_with("Não deu para preparar a cópia neste computador"), "{e}");
        assert!(!e.contains(&pasta.display().to_string()) && !e.contains("os error"), "{e}");
        #[cfg(unix)]
        assert_eq!(e, format!("Não deu para preparar a cópia neste computador. {T024A_TENTE}"));
        drop(tmp);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    // ---------------------------------------------------------------------------------------------------------------
    // 010 (T024a, fase B): testes que usam o que a T024a criou.
    // ---------------------------------------------------------------------------------------------------------------

    /// Todos os lugares de um erro de disco do backup (o da pasta, com `pasta`).
    fn t024a_lugares(pasta: &Path) -> Vec<Onde<'_>> {
        vec![Onde::Pasta(pasta), Onde::Gravar, Onde::Ler, Onde::Computador, Onde::Restauracao]
    }

    /// Todos os tipos de erro de disco que têm causa em algum lugar, e alguns do "outro".
    const T024A_TIPOS: [std::io::ErrorKind; 12] = {
        use std::io::ErrorKind as K;
        [
            K::StorageFull,
            K::QuotaExceeded,
            K::FileTooLarge,
            K::PermissionDenied,
            K::NotFound,
            K::ReadOnlyFilesystem,
            K::NotADirectory,
            K::AlreadyExists,
            K::IsADirectory,
            K::Other,
            K::Interrupted,
            K::InvalidData,
        ]
    };

    /// T13: o `ZipError::Io` (o disco cheio ao comprimir) vira a frase de disco deste computador; o resto do zip
    /// continua erro do programa.
    #[test]
    fn t024a_erro_do_zip() {
        let id = tempo::novo_id();
        let e = erro_do_zip(zip::result::ZipError::Io(std::io::Error::new(
            std::io::ErrorKind::StorageFull,
            format!("No space left on device (os error 28) {id}"),
        )));
        // Parecer 101 (AJ-7): o disco cheio deste computador pede para liberar espaço nele.
        assert_eq!(
            e.to_string(),
            format!("Não deu para preparar a cópia neste computador: o disco está cheio. {T024A_LIBERE}")
        );
        assert_eq!(
            crate::registro::ler_teste_contagem(&format!(
                "backup: pasta deste computador: No space left on device (os error 28) {id}"
            )),
            1
        );
        assert!(matches!(erro_do_zip(zip::result::ZipError::FileNotFound), Erro::Interno(_)));
    }

    /// T13: o `SQLITE_FULL` do `VACUUM INTO` vira a frase de disco deste computador (o detalhe vai ao registro); o
    /// resto continua erro do banco.
    #[test]
    fn t024a_erro_do_vacuum() {
        // (A chave do registro do VACUUM é uma só: a vez única não deixa este teste se misturar com o
        // `t024a_falha_repetida_do_backup_anota_uma_vez`.)
        let _trava = um_por_vez();
        let id = tempo::novo_id();
        let cheio = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
            Some(format!("database or disk is full {id}")),
        );
        let detalhe = format!("backup: pasta deste computador: {cheio}");
        let e = erro_do_vacuum(cheio);
        assert_eq!(
            e.to_string(),
            format!("Não deu para preparar a cópia neste computador: o disco está cheio. {T024A_LIBERE}")
        );
        assert_eq!(crate::registro::ler_teste_contagem(&detalhe), 1);
        let outro = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ERROR), None);
        assert!(matches!(erro_do_vacuum(outro), Erro::Banco(_)));
    }

    /// T13: nenhuma frase de disco do backup é confundida com a credencial vencida do Drive (que a tela lê pelo
    /// texto).
    #[test]
    fn t024a_nenhuma_frase_de_disco_parece_credencial_vencida() {
        let pasta = Path::new("/media/ze/PENDRIVE/backups");
        for onde in t024a_lugares(pasta) {
            for k in T024A_TIPOS {
                let t = frase_de_disco(&onde, k).to_string();
                assert!(!credencial_vencida(&t), "{t}");
            }
        }
    }

    /// T15 (E-99, M-3): com uma pasta de nome de 20 caracteres, cada frase de disco do backup tem a causa inteira nos
    /// 90 primeiros caracteres (o aviso do Início mostra só 90: `avisos.rs`, `curto`).
    #[test]
    fn t024a_a_causa_cabe_nos_90_caracteres_do_aviso() {
        let pasta = PathBuf::from(format!("/media/ze/{}", "n".repeat(20)));
        for onde in t024a_lugares(&pasta) {
            for k in T024A_TIPOS {
                let Some(causa) = onde.causa(k) else { continue };
                let t = frase_de_disco(&onde, k).to_string();
                let comeco: String = t.chars().take(90).collect();
                assert!(comeco.contains(causa), "a causa não cabe nos 90 ({} caracteres): {t}", t.chars().count());
            }
        }
        // O nome cortado: 15 caracteres e o "…" (com 16 ou menos, o nome inteiro).
        assert_eq!(nome_da_pasta(&pasta).as_deref(), Some("nnnnnnnnnnnnnnn…"));
        assert_eq!(nome_da_pasta(Path::new("/x/1234567890123456")).as_deref(), Some("1234567890123456"));
        assert_eq!(nome_da_pasta(Path::new("/x/.oculta")), None);
        assert_eq!(nome_da_pasta(Path::new("/")), None);
    }

    /// B-4: ler o zip temporário (em `escrever_pedacos`) e abri-lo (em `embrulhar`) são deste computador, não da
    /// pasta do backup.
    #[test]
    fn t024a_o_zip_temporario_e_deste_computador() {
        let mut destino = Vec::new();
        let e =
            escrever_pedacos(&mut T024aLeituraQueFalha(std::io::ErrorKind::Other), &mut destino, &[3u8; 32], &[1u8; 7])
                .unwrap_err()
                .to_string();
        assert_eq!(e, format!("Não deu para preparar a cópia neste computador. {T024A_TENTE}"));

        let pasta = pasta_teste("t024a-zip-ausente");
        let mut destino = Vec::new();
        let e = embrulhar(&pasta.join("backup.zip"), &mut destino, None, &[], None).unwrap_err().to_string();
        assert_eq!(e, format!("Não deu para preparar a cópia neste computador. {T024A_TENTE}"));
        assert!(!e.contains(&pasta.display().to_string()), "{e}");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    // ---------------------------------------------------------------------------------------------------------------
    // 010 (T024a, consertos do parecer 101).
    // ---------------------------------------------------------------------------------------------------------------

    /// AJ-1: o backup automático tenta de novo a cada 5 minutos; com a mesma falha seguida, o registro ganha uma linha
    /// só, e não uma a cada vez. Os 4 pontos: o `erro_de_disco` (a pasta do backup que não dá), o `erro_do_vacuum` (o
    /// disco cheio na cópia do banco), o `anotar` (ponto k, o erro do programa) e a conferência (ponto l). As duas
    /// falhas de cada ponto vêm uma logo depois da outra, bem antes das 6 horas em que a mesma linha volta (o T16, em
    /// `registro.rs`, prova as 6 horas com o tempo injetado).
    #[test]
    fn t024a_falha_repetida_do_backup_anota_uma_vez() {
        let _trava = um_por_vez();
        let conta = |linha: &str| crate::registro::ler_teste_contagem(linha);
        let privada = pasta_teste("t024a-repetida-privada");
        let destino = pasta_teste("t024a-repetida-destino");
        let caminho = privada.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();

        // 1. `erro_de_disco`: um arquivo no lugar da pasta do backup (como o T2,
        // `t024a_pasta_que_nao_da_sem_caminho_na_tela`).
        let bloqueio = privada.join("bloqueio");
        std::fs::write(&bloqueio, "x").unwrap();
        let sub = bloqueio.join("sub");
        config::gravar(&b.conn, "backup_pasta", &sub.display().to_string()).unwrap();
        let do_sistema = std::fs::create_dir_all(&sub).expect_err("um arquivo no lugar da pasta");
        let linha = format!("backup: pasta {}: {do_sistema}", sub.display());
        assert!(fazer(&caminho, false).is_err());
        assert!(fazer(&caminho, false).is_err());
        assert_eq!(conta(&linha), 1, "a pasta que não dá, duas vezes seguidas: {linha}");

        // 2. `erro_do_vacuum`: o disco cheio na cópia do banco, duas vezes.
        use rusqlite::ffi::{Error as ErroDoSqlite, SQLITE_FULL};
        let id = tempo::novo_id();
        let cheio = || rusqlite::Error::SqliteFailure(ErroDoSqlite::new(SQLITE_FULL), Some(format!("cheio {id}")));
        let linha = format!("backup: pasta deste computador: {}", cheio());
        let _ = erro_do_vacuum(cheio());
        let _ = erro_do_vacuum(cheio());
        assert_eq!(conta(&linha), 1, "o disco cheio na cópia do banco, duas vezes seguidas: {linha}");

        // 3. O `anotar` (ponto k): o mesmo erro do programa, duas vezes.
        let interno = || Erro::Interno(format!("falha de teste repetida {id}"));
        let linha = format!("backup: {}", interno());
        anotar(&b.conn, &Err(interno())).unwrap();
        anotar(&b.conn, &Err(interno())).unwrap();
        assert_eq!(conta(&linha), 1, "o mesmo erro do programa, duas vezes seguidas: {linha}");

        // 4. A conferência (ponto l): a cópia que não passa (como o T17), duas vezes. O texto é fixo: conta a
        // diferença (a vez única não deixa o T17 rodar junto).
        config::gravar(&b.conn, "loja_nome", "Loja Teste").unwrap();
        config::gravar(&b.conn, "caixa_nome", "Caixa 1").unwrap();
        let ana = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1111", true).unwrap();
        crate::usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
        let ajustes = AjustesEntrada { pasta: destino.display().to_string(), dias: "7".into(), hora: "18:00".into() };
        salvar_ajustes(&b.conn, Some(&caminho), &ajustes).unwrap();
        let motivo = "O banco dentro do backup é grande demais para abrir neste aparelho.";
        let linha = format!("backup: a cópia gravada não passou na conferência e foi apagada: {motivo}");
        let antes = conta(&linha);
        limites_de_teste::BANCO.with(|c| c.set(1000));
        let r1 = fazer(&caminho, false);
        let r2 = fazer(&caminho, false);
        limites_de_teste::BANCO.with(|c| c.set(0));
        assert!(r1.is_err() && r2.is_err(), "a conferência devia ter recusado as duas cópias");
        assert_eq!(conta(&linha) - antes, 1, "a cópia que não passa, duas vezes seguidas: {linha}");
        drop(b);
        let _ = std::fs::remove_dir_all(&privada);
        let _ = std::fs::remove_dir_all(&destino);
    }

    /// AJ-7: o disco cheio num lugar do próprio Rustinho (a pasta deste computador, a marca da restauração) pede para
    /// liberar espaço neste computador. As outras causas e o ramo "outro" continuam com o "Tente de novo; …"; na pasta
    /// do backup, o disco cheio continua com o conselho da pasta. 010 (T024b, AM-2): na restauração, cuja frase não diz
    /// qual disco, o conselho diz "neste computador".
    #[test]
    fn t024a_disco_cheio_neste_computador_pede_para_liberar_espaco() {
        use std::io::ErrorKind as K;
        for (onde, inicio, libere) in [
            (Onde::Computador, "Não deu para preparar a cópia neste computador", "Libere espaço e tente de novo."),
            (
                Onde::Restauracao,
                "Não deu para começar a restauração, e nada foi mudado",
                "Libere espaço neste computador e tente de novo.",
            ),
        ] {
            for k in [K::StorageFull, K::QuotaExceeded] {
                assert_eq!(frase_de_disco(&onde, k).to_string(), format!("{inicio}: o disco está cheio. {libere}"));
            }
            // O arquivo grande demais não pede para liberar espaço (não resolve): o conselho é avisar o suporte.
            assert_eq!(
                frase_de_disco(&onde, K::FileTooLarge).to_string(),
                format!(
                    "{inicio}: o arquivo é grande demais. O disco deste computador não aceita um arquivo desse tamanho, \
                     mesmo com espaço livre. Avise o suporte."
                )
            );
            assert_eq!(
                frase_de_disco(&onde, K::PermissionDenied).to_string(),
                format!("{inicio}: sem permissão para usar a pasta. {T024A_TENTE}")
            );
            assert_eq!(frase_de_disco(&onde, K::Other).to_string(), format!("{inicio}. {T024A_TENTE}"));
        }
        assert_eq!(
            frase_de_disco(&Onde::Gravar, K::StorageFull).to_string(),
            format!("Não deu para gravar o backup: o disco está cheio. {T024A_CONSELHO_PASTA}")
        );
    }

    /// AJ-8: ao ler um backup que não está lá, a causa é o arquivo do backup, não a pasta. Na pasta do backup, o
    /// `NotFound` continua "a pasta não foi encontrada".
    #[test]
    fn t024a_ler_o_backup_que_sumiu_fala_do_arquivo() {
        let k = std::io::ErrorKind::NotFound;
        assert_eq!(
            frase_de_disco(&Onde::Ler, k).to_string(),
            format!("Não deu para ler o backup: o arquivo do backup não foi encontrado. {T024A_CONSELHO_LER}")
        );
        assert_eq!(
            frase_de_disco(&Onde::Pasta(Path::new("/media/ze/PENDRIVE/backups")), k).to_string(),
            format!(
                "Não deu para gravar o backup na pasta “backups”: a pasta não foi encontrada. {T024A_CONSELHO_PASTA}"
            )
        );
    }

    /// AJ-9: onde o caminho estava à mão (o backup lido, a pasta privada, o zip temporário), ele vai ao registro; a
    /// tela continua sem ele.
    #[test]
    fn t024a_o_registro_leva_o_caminho_que_estava_a_mao() {
        // 010 (T024b): as chaves do registro são as mesmas do A10 e do A10b; um de cada vez, para o limite de um não
        // contar a anotação do outro.
        let _vez = um_por_vez();
        let conta = |linha: &str| crate::registro::ler_teste_contagem(linha);
        let pasta = pasta_teste("t024a-caminho-no-registro");
        let longe = |e: &str| !e.contains(&pasta.display().to_string()) && !e.contains("os error");

        // Ler um backup que não está lá (`desembrulhar`).
        let ausente = pasta.join("rustinho-20261206-180000-caixa1.rbk");
        let do_sistema = std::fs::File::open(&ausente).expect_err("o backup não existe");
        let e = desembrulhar(&ausente, &mut std::io::sink(), &sem_senha()).unwrap_err().to_string();
        assert!(longe(&e), "{e}");
        // 010 (T024b, AM-1): a pasta do backup, não o arquivo.
        let linha = format!("backup: ler o arquivo ({}): {do_sistema}", pasta.display());
        assert_eq!(conta(&linha), 1, "{linha}");

        // A pasta privada com um arquivo no lugar (`Temporaria::nova`): vai a privada, não a temporária, que muda a
        // cada vez.
        let arquivo = pasta.join("nao-e-pasta");
        std::fs::write(&arquivo, "x").unwrap();
        let do_sistema = std::fs::create_dir_all(arquivo.join(".rustinho-tmp-teste")).expect_err("um arquivo no lugar");
        let e = Temporaria::nova(&arquivo).err().expect("a pasta temporária não podia ser criada").to_string();
        assert!(longe(&e), "{e}");
        let linha = format!("backup: pasta deste computador ({}): {do_sistema}", arquivo.display());
        assert_eq!(conta(&linha), 1, "{linha}");

        // O zip temporário que não abre (`embrulhar`).
        let zip = pasta.join("backup.zip");
        let do_sistema = std::fs::File::open(&zip).expect_err("o zip não existe");
        let e = embrulhar(&zip, &mut std::io::sink(), None, &[], None).unwrap_err().to_string();
        assert!(longe(&e), "{e}");
        // 010 (T024b, AM-1): a pasta que contém a temporária do zip (aqui, a de cima da `pasta`), não o zip.
        let linha = format!("backup: pasta deste computador ({}): {do_sistema}", pasta.parent().unwrap().display());
        assert_eq!(conta(&linha), 1, "{linha}");
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
