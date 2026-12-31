//! T024 (016, D17, D31): o que o "Print" do código de recuperação decide antes de gravar, sem Qt (testável aqui):
//! o endereço escolhido no diálogo vira caminho, o nome sugerido e os avisos do destino.
//!
//! R2.8 (016): o destino é resolvido uma vez só, e o cartão vai para o lugar que foi conferido (`conferir_destino` e
//! `Lugar`); a conferência e a gravação rodam fora da linha da janela (`fora_da_janela`).

use std::ffi::OsString;
use std::fs::File;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Component, Path, PathBuf};
use std::sync::{mpsc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// O nome sugerido no diálogo (D17, S-14 refeito por S2-f): `Rustinho-<AAAA-MM-DD>.png`, sem o nome da loja e sem a
/// palavra "código". A data vem do `geradoEm` do núcleo ("AAAA-MM-DD HH:MM"); fora do formato, só `Rustinho.png`.
pub fn nome_sugerido(gerado_em: &str) -> String {
    let data = gerado_em.get(..10).unwrap_or("");
    let b = data.as_bytes();
    let formato = b.len() == 10
        && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() });
    if formato {
        format!("Rustinho-{data}.png")
    } else {
        "Rustinho.png".to_string()
    }
}

/// O endereço do diálogo (`file:///…`, `file:///C:/…` ou `file://servidor/…`) vira caminho. Um endereço com servidor
/// vira caminho de rede (`//servidor/…`). Fora de `file:`, None.
pub fn caminho_do_endereco(endereco: &str) -> Option<String> {
    let resto = endereco.strip_prefix("file://")?;
    let decodificado = decodificar(resto)?;
    if let Some(local) = decodificado.strip_prefix('/') {
        // "file:///C:/pasta" → "C:/pasta"; "file:///home/x" → "/home/x".
        let b = local.as_bytes();
        if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
            return Some(local.to_string());
        }
        return Some(decodificado);
    }
    if decodificado.is_empty() {
        return None;
    }
    Some(format!("//{decodificado}"))
}

/// O caminho serve para gravar: local e absoluto. No Windows, um caminho de rede (`\\servidor\pasta`) também serve: o
/// aviso de rede (D31) vem depois. Fora do Windows, "//servidor/…" vem de um endereço de rede (`file://servidor/…`) e
/// não é um caminho deste computador.
pub fn caminho_aceito(caminho: &str) -> bool {
    if caminho.starts_with("//") || caminho.starts_with("\\\\") {
        return cfg!(windows);
    }
    Path::new(caminho).is_absolute()
}

/// O "%20" e os outros escapes da URL. None se o escape estiver quebrado, se o resultado não for UTF-8 ou se
/// tiver caractere de controle (o "%00" cortaria o caminho no sistema; revisão 36, m2).
fn decodificar(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut saida = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let par = s.get(i + 1..i + 3)?;
            saida.push(u8::from_str_radix(par, 16).ok()?);
            i += 3;
        } else {
            saida.push(b[i]);
            i += 1;
        }
    }
    let texto = String::from_utf8(saida).ok()?;
    if texto.chars().any(char::is_control) {
        return None;
    }
    Some(texto)
}

/// Para onde a pessoa quer gravar (D31).
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Destino {
    /// Uma pasta comum (ou não deu para saber): grava sem aviso.
    Comum,
    /// A pasta das cópias de segurança, ou uma subpasta dela: não grava, e o diálogo abre de novo.
    DasCopias,
    /// Uma pasta copiada para a internet ou de outro computador: o aviso, com "Salvar aqui mesmo assim".
    NuvemOuRede,
}

/// As pastas de nuvem reconhecidas pelo nome (OneDrive, Dropbox, Google Drive e iCloud), comparadas sem maiúsculas.
/// O OneDrive de empresa se chama "OneDrive - Empresa"; por isso o começo do nome também vale.
const PASTAS_DE_NUVEM: &[&str] =
    &["onedrive", "dropbox", "google drive", "googledrive", "my drive", "meu drive", "icloud drive", "iclouddrive"];

/// As variáveis do sistema que apontam a pasta da nuvem (o OneDrive as define no Windows).
const VARIAVEIS_DE_NUVEM: &[&str] = &["OneDrive", "OneDriveConsumer", "OneDriveCommercial"];

/// Os sistemas de arquivos de rede (Linux, na tabela de montagens).
const SISTEMAS_DE_REDE: &[&str] =
    // Revisão 36, m8: também o rclone, o WebDAV, o kio-fuse do KDE e as montagens de nuvem por FUSE.
    &[
        "smb",
        "smb3",
        "smbfs",
        "cifs",
        "nfs",
        "nfs4",
        "sshfs",
        "fuse.sshfs",
        "gvfs",
        "fuse.gvfsd-fuse",
        "fuse.rclone",
        "rclone",
        "davfs",
        "fuse.davfs2",
        "fuse.kio-fuse",
        "fuse.s3fs",
        "fuse.onedriver",
        "fuse.google-drive-ocamlfuse",
        "ceph",
        "fuse.ceph",
        "glusterfs",
        "fuse.glusterfs",
        "9p",
        "afs",
        "ncpfs",
    ];

/// Quantos links seguidos o `classificar` segue (o mesmo teto do Linux para o caminho); um laço de links para nele.
const MAX_SALTOS_DE_LINK: usize = 40;

/// O lugar conferido, onde o cartão é gravado (R2.8, ressalva R7 do código): a pasta real, segura desde a conferência,
/// e o nome do arquivo, já sem links. Trocar um link ou uma pasta do caminho depois da conferência não muda para onde o
/// cartão vai.
pub struct Lugar {
    /// A pasta aberta. No Linux, a gravação passa por ela, e não pelo nome. No Windows, enquanto ela fica aberta (sem
    /// partilhar a troca de nome), o sistema não deixa mudar o nome dela nem o das pastas de cima.
    pasta: File,
    pasta_real: PathBuf,
    nome: OsString,
    // A escolha vale para este arquivo (ou para o nome ainda livre). O
    // descritor impede o reaproveitamento da identidade enquanto se grava.
    original: Option<File>,
}

impl Lugar {
    /// Segura a pasta do `arquivo` (um caminho já sem link no fim). None se ela não abre ou não é uma pasta.
    pub(crate) fn segurar(arquivo: &Path) -> Option<Lugar> {
        let nome = arquivo.file_name()?.to_os_string();
        let (pasta, pasta_real) = segurar_pasta(arquivo.parent()?)?;
        let seguro = caminho_da_pasta_segura(&pasta, &pasta_real)?;
        let original = arquivo_escolhido(&Path::new(&seguro).join(&nome))?;
        Some(Lugar { pasta, pasta_real, nome, original })
    }

    /// Caminho real conferido. No cartão fica restrito à gravação. No PDF identifica o arquivo entregue.
    pub fn real(&self) -> PathBuf {
        self.pasta_real.join(&self.nome)
    }

    pub fn existe(&self) -> bool {
        self.original.is_some()
    }

    // A limpeza só pode olhar na pasta que recebeu o temporário, inclusive
    // quando outro diretório tomou o endereço que a pessoa conhecia.
    pub(crate) fn para_limpeza(&self) -> PathBuf {
        #[cfg(unix)]
        return Path::new(&pelo_numero(&self.pasta)).join(&self.nome);
        #[cfg(windows)]
        return self.real();
    }

    /// O caminho para gravar, dentro da pasta segura. None se a pasta mudou de lugar depois da conferência, ou se o
    /// nome não é um texto comum: aí não se grava.
    pub fn para_gravar(&self) -> Option<String> {
        let pasta = caminho_da_pasta_segura(&self.pasta, &self.pasta_real)?;
        match (&self.original, arquivo_escolhido(&Path::new(&pasta).join(&self.nome))?) {
            (None, None) => (),
            (Some(antes), Some(agora)) if mesmo_arquivo(antes, &agora) => (),
            _ => return None,
        }
        Some(format!("{pasta}/{}", self.nome.to_str()?))
    }
}

// O nome temporário do PDF pode mudar. Manter uma referência ao arquivo
// impede que outro arquivo com o mesmo nome seja tratado como nosso.
pub(crate) struct ArquivoGerado {
    referencia: File,
    estado: std::fs::Metadata,
    // Os bytes gerados pelo Rustinho. Nunca usar o que está no disco
    // como referência, pois o arquivo pode mudar antes da primeira leitura.
    conteudo: Vec<u8>,
}

impl ArquivoGerado {
    pub(crate) fn segurar(caminho: &Path, conteudo: Vec<u8>) -> Option<Self> {
        let referencia = arquivo_escolhido(caminho)??;
        let estado = referencia.metadata().ok()?;
        Some(Self { referencia, estado, conteudo })
    }

    fn mesmo_destino(&self, caminho: &Path) -> bool {
        let Some(Some(atual)) = arquivo_escolhido(caminho) else { return false };
        let Ok(estado) = atual.metadata() else { return false };
        mesmo_arquivo(&self.referencia, &atual)
            && self.estado.len() == estado.len()
            && estado.len() == self.conteudo.len() as u64
            && self.estado.modified().is_ok_and(|data| estado.modified().ok() == Some(data))
    }

    fn mesmos_bytes(&self, leitura: &mut File) -> bool {
        use std::io::Read;
        let mut bloco = [0u8; 32 * 1024];
        for esperado in self.conteudo.chunks(bloco.len()) {
            let lido = &mut bloco[..esperado.len()];
            if leitura.read_exact(lido).is_err() || lido != esperado {
                return false;
            }
        }
        matches!(leitura.read(&mut bloco[..1]), Ok(0))
    }

    // A leitura completa ocorre na tarefa de entrega ou de descarte.
    // Conferir o nome outra vez depois da leitura protege contra uma troca
    // enquanto o disco ainda estava ocupado.
    pub(crate) fn corresponde(&self, caminho: &Path) -> bool {
        #[cfg(unix)]
        {
            if !self.mesmo_destino(caminho) {
                return false;
            }
            // Ler pela referência ao arquivo regular, sem seguir uma
            // possível substituição do nome durante a abertura.
            let Ok(mut leitura) = File::open(pelo_numero(&self.referencia)) else { return false };
            self.mesmos_bytes(&mut leitura) && self.mesmo_destino(caminho)
        }
        #[cfg(windows)]
        self.proteger_leitura(caminho).is_some()
    }

    #[cfg(unix)]
    pub(crate) fn conferir_para_fila(&mut self, caminho: &Path) -> bool {
        // A troca de nome mudou o ctime. Guardar o estado já no destino
        // antes de comparar o conteúdo para detectar mudanças até o aceite.
        let Ok(estado) = self.referencia.metadata() else { return false };
        if !self.corresponde(caminho) {
            return false;
        }
        self.estado = estado;
        self.mesmo_pdf_na_fila(caminho)
    }

    #[cfg(unix)]
    pub(crate) fn mesmo_pdf_na_fila(&self, caminho: &Path) -> bool {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::MetadataExt;
        // Conferir pelo descritor já aberto. A fila não abre nem lê o
        // documento. O núcleo do sistema informa o nome atual e o estado.
        std::fs::read_link(pelo_numero(&self.referencia)).is_ok_and(|p| p == caminho)
            && crate::ponte::qobject::rustinho_pdf_inalterado(
                self.referencia.as_raw_fd(),
                self.estado.len(),
                self.estado.mtime(),
                self.estado.mtime_nsec(),
                self.estado.ctime(),
                self.estado.ctime_nsec(),
            )
    }

    #[cfg(windows)]
    pub(crate) fn proteger_leitura(&self, caminho: &Path) -> Option<File> {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        let mut protegido = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(caminho)
            .ok()?;
        (mesmo_arquivo(&self.referencia, &protegido)
            && self.mesmos_bytes(&mut protegido)
            && self.mesmo_destino(caminho))
        .then_some(protegido)
    }
}

fn arquivo_escolhido(caminho: &Path) -> Option<Option<File>> {
    let mut opcoes = std::fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        const O_PATH: i32 = 0o10_000_000;
        const O_NOFOLLOW: i32 = 0o400_000;
        opcoes.read(true).custom_flags(O_PATH | O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_READ_ATTRIBUTES: u32 = 0x80;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        opcoes.access_mode(FILE_READ_ATTRIBUTES).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    match opcoes.open(caminho) {
        Ok(f) => f.metadata().ok()?.is_file().then_some(Some(f)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(None),
        Err(_) => None,
    }
}

#[cfg(unix)]
fn mesmo_arquivo(antes: &File, agora: &File) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (antes.metadata(), agora.metadata()) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

#[cfg(windows)]
fn mesmo_arquivo(antes: &File, agora: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    crate::ponte::qobject::rustinho_mesmo_arquivo(antes.as_raw_handle() as usize, agora.as_raw_handle() as usize)
}

/// Abre a pasta só para segurá-la (`O_PATH`: não pede permissão de leitura) e pergunta ao sistema onde ela está.
#[cfg(unix)]
fn segurar_pasta(pasta: &Path) -> Option<(File, PathBuf)> {
    use std::os::unix::fs::OpenOptionsExt;
    const O_PATH: i32 = 0o10_000_000;
    let aberta = std::fs::OpenOptions::new().read(true).custom_flags(O_PATH).open(pasta).ok()?;
    if !aberta.metadata().ok()?.is_dir() {
        return None;
    }
    let real = std::fs::read_link(pelo_numero(&aberta)).ok()?;
    Some((aberta, real))
}

/// O endereço de uma pasta aberta pelo número dela: vale mesmo que o nome da pasta mude.
#[cfg(unix)]
fn pelo_numero(aberta: &File) -> String {
    use std::os::fd::AsRawFd;
    format!("/proc/self/fd/{}", aberta.as_raw_fd())
}

#[cfg(unix)]
fn caminho_da_pasta_segura(aberta: &File, conferida: &Path) -> Option<String> {
    let numero = pelo_numero(aberta);
    (std::fs::read_link(&numero).ok()? == conferida).then_some(numero)
}

/// No Windows: o caminho real (sem links), a pasta dele aberta sem `FILE_SHARE_DELETE` e a conferência de que, já
/// segura, ela continua no mesmo lugar. Há volumes em que o Windows não diz o caminho real (alguns discos virtuais):
/// ali vale o caminho dado, com a pasta segura do mesmo jeito.
#[cfg(windows)]
fn segurar_pasta(pasta: &Path) -> Option<(File, PathBuf)> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_LIST_DIRECTORY_E_READ_ATTRIBUTES: u32 = 0x1 | 0x80;
    const FILE_SHARE_READ_E_WRITE: u32 = 0x1 | 0x2;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let real = pasta.canonicalize().unwrap_or_else(|_| pasta.to_path_buf());
    let aberta = std::fs::OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY_E_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ_E_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(&real)
        .ok()?;
    (aberta.metadata().ok()?.is_dir() && continua_no_lugar(&real)).then_some((aberta, real))
}

#[cfg(windows)]
fn caminho_da_pasta_segura(_aberta: &File, conferida: &Path) -> Option<String> {
    if !continua_no_lugar(conferida) {
        return None;
    }
    Some(sem_prefixo_estendido(conferida.to_str()?))
}

#[cfg(windows)]
fn continua_no_lugar(conferida: &Path) -> bool {
    conferida.canonicalize().map_or(true, |agora| agora == conferida)
}

/// Resolve o destino uma vez e o classifica. O `Lugar` é onde se grava (R7: a mesma resolução nas duas etapas); None se
/// a pasta não abre (não existe, um laço de links): nada é gravado.
pub fn conferir_destino(
    caminho: &Path,
    copias: &[PathBuf],
    ambiente: &dyn Fn(&str) -> Option<OsString>,
    montagens: Option<&str>,
) -> (Destino, Option<Lugar>) {
    // Os links do próprio arquivo, um por um, até o fim da cadeia (que pode ainda não existir).
    let mut saltos = vec![caminho.to_path_buf()];
    let mut fim = None;
    while saltos.len() <= MAX_SALTOS_DE_LINK {
        let atual = &saltos[saltos.len() - 1];
        let Ok(alvo) = std::fs::read_link(atual) else {
            fim = Some(atual.clone());
            break;
        };
        // Um link relativo é relativo à pasta dele.
        let alvo = match atual.parent() {
            Some(pasta) if !alvo.is_absolute() => pasta.join(alvo),
            _ => alvo,
        };
        saltos.push(alvo);
    }
    let lugar = fim.as_deref().and_then(Lugar::segurar);
    let real = lugar.as_ref().map(Lugar::real);
    (classificar(&saltos, real, copias, ambiente, montagens), lugar)
}

/// Classifica o destino. `saltos`: o caminho escolhido e cada link do arquivo; `real`: onde o cartão será gravado.
/// `copias`: a pasta das cópias configurada e a padrão. `ambiente`: as variáveis do sistema. `montagens`: o conteúdo de
/// `/proc/self/mountinfo` (None fora do Linux ou se não deu para ler).
///
/// Revisão 32, achados 7 e 11: o nome dado pode passar por links. A pasta pode ser um link para dentro da nuvem
/// ("Imagens" → "OneDrive/Fotos"), e o próprio arquivo pode ser um link (o QSaveFile grava no alvo). Por isso também
/// é classificado o caminho real (a pasta resolvida com o nome, e o alvo do link do arquivo), e vale o mais restrito:
/// cópias, depois nuvem ou rede, depois comum.
fn classificar(
    saltos: &[PathBuf],
    real: Option<PathBuf>,
    copias: &[PathBuf],
    ambiente: &dyn Fn(&str) -> Option<OsString>,
    montagens: Option<&str>,
) -> Destino {
    // O lugar da gravação e, revisão 36, m1, cada salto da cadeia de links: o caminho dado e a pasta dele resolvida.
    let mut candidatos: Vec<PathBuf> = saltos.to_vec();
    candidatos.extend(real);
    for salto in saltos {
        if let (Some(pasta), Some(nome)) = (salto.parent(), salto.file_name()) {
            if let Ok(pasta) = pasta.canonicalize() {
                candidatos.push(pasta.join(nome));
            }
        }
    }
    let peso = |d: Destino| match d {
        Destino::DasCopias => 2,
        Destino::NuvemOuRede => 1,
        Destino::Comum => 0,
    };
    candidatos
        .iter()
        .map(|c| classificar_um(c, copias, ambiente, montagens))
        .max_by_key(|d| peso(*d))
        .unwrap_or(Destino::Comum)
}

/// Revisão 36, R3: no Windows o `canonicalize` devolve `\\?\C:\...` (o caminho estendido). Esse prefixo não é rede:
/// sai antes de olhar o começo do caminho. O `\\?\UNC\servidor\pasta` é rede de verdade e vira `\\servidor\pasta`.
pub(crate) fn sem_prefixo_estendido(texto: &str) -> String {
    if let Some(resto) = texto.strip_prefix("\\\\?\\UNC\\") {
        format!("\\\\{resto}")
    } else if let Some(resto) = texto.strip_prefix("\\\\?\\") {
        resto.to_string()
    } else {
        texto.to_string()
    }
}

fn classificar_um(
    caminho: &Path,
    copias: &[PathBuf],
    ambiente: &dyn Fn(&str) -> Option<OsString>,
    montagens: Option<&str>,
) -> Destino {
    let pasta = caminho.parent().unwrap_or(caminho);
    let pasta_real = pasta.canonicalize().ok();
    let dentro = |raiz: &Path| {
        let raiz_real = raiz.canonicalize().ok();
        let candidatos = [Some(pasta), pasta_real.as_deref()];
        let raizes = [Some(raiz), raiz_real.as_deref()];
        candidatos.iter().flatten().any(|p| raizes.iter().flatten().any(|r| comeca_com(p, r)))
    };
    if copias.iter().filter(|c| !c.as_os_str().is_empty()).any(|c| dentro(c)) {
        return Destino::DasCopias;
    }
    let texto = sem_prefixo_estendido(&caminho.to_string_lossy());
    if texto.starts_with("//") || texto.starts_with("\\\\") {
        return Destino::NuvemOuRede;
    }
    let nuvem_pelo_nome = caminho.components().any(|c| match c {
        Component::Normal(n) => {
            let n = n.to_string_lossy().to_lowercase();
            PASTAS_DE_NUVEM.iter().any(|p| n == *p || n.starts_with(&format!("{p} - ")))
        }
        _ => false,
    });
    if nuvem_pelo_nome {
        return Destino::NuvemOuRede;
    }
    let nuvem_pela_variavel =
        VARIAVEIS_DE_NUVEM.iter().filter_map(|v| ambiente(v)).filter(|v| !v.is_empty()).any(|v| dentro(Path::new(&v)));
    if nuvem_pela_variavel {
        return Destino::NuvemOuRede;
    }
    let real = pasta_real.as_deref().unwrap_or(pasta);
    if let Some(tipo) = montagens.and_then(|m| sistema_de_arquivos(m, real)) {
        if SISTEMAS_DE_REDE.contains(&tipo.as_str()) {
            return Destino::NuvemOuRede;
        }
    }
    Destino::Comum
}

/// `p` está dentro de `raiz` (ou é ela), comparando por partes; no Windows, sem maiúsculas.
fn comeca_com(p: &Path, raiz: &Path) -> bool {
    if cfg!(windows) {
        let baixo = |x: &Path| PathBuf::from(x.to_string_lossy().to_lowercase().replace('\\', "/"));
        baixo(p).starts_with(baixo(raiz))
    } else {
        p.starts_with(raiz)
    }
}

/// O tipo do sistema de arquivos da montagem mais funda que contém `pasta`, lido do `mountinfo`.
fn sistema_de_arquivos(mountinfo: &str, pasta: &Path) -> Option<String> {
    let mut melhor: Option<(usize, String)> = None;
    for linha in mountinfo.lines() {
        let (antes, depois) = match linha.split_once(" - ") {
            Some(par) => par,
            None => continue,
        };
        let ponto = match antes.split(' ').nth(4) {
            Some(p) => p.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\"),
            None => continue,
        };
        let tipo = match depois.split(' ').next() {
            Some(t) => t.to_string(),
            None => continue,
        };
        let ponto = Path::new(&ponto);
        if pasta.starts_with(ponto) {
            let fundura = ponto.components().count();
            if melhor.as_ref().is_none_or(|(f, _)| fundura >= *f) {
                melhor = Some((fundura, tipo));
            }
        }
    }
    melhor.map(|(_, t)| t)
}

/// Por quanto tempo a janela espera pela conferência do destino. Quase sempre ela sai na hora, e a recusa ou a pergunta
/// aparece no mesmo gesto; num disco parado, a janela segue e a resposta chega depois.
pub const ESPERA_DA_CONFERENCIA: Duration = Duration::from_millis(250);

/// Quanto o programa espera, ao fechar, pelas tarefas de cartão e impressão.
pub const ESPERA_AO_FECHAR: Duration = Duration::from_secs(60);

pub fn espera_ao_fechar() -> Duration {
    #[cfg(feature = "build-de-teste")]
    if let Some(ms) = std::env::var("RUSTINHO_TESTE_PRINT_ESPERA").ok().and_then(|v| v.parse().ok()) {
        return Duration::from_millis(ms);
    }
    ESPERA_AO_FECHAR
}

// A decisão é de cada cartão. Uma impressão de PDF ou um pedido seguinte
// nunca desfaz uma desistência. O último sinal ao gravador e o vencimento
// disputam a mesma mudança de estado, sem manter a trava durante a escrita.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fase {
    Preparando,
    Desistiu,
    Publicando,
}

pub(crate) struct Cartao {
    numero: i32,
    fase: Mutex<Fase>,
}

static CARTOES: Mutex<Vec<std::sync::Weak<Cartao>>> = Mutex::new(Vec::new());

impl Cartao {
    pub fn novo(numero: i32) -> std::sync::Arc<Self> {
        let pedido = std::sync::Arc::new(Self { numero, fase: Mutex::new(Fase::Preparando) });
        let mut todos = CARTOES.lock().unwrap_or_else(|e| e.into_inner());
        todos.retain(|p| p.strong_count() > 0);
        todos.push(std::sync::Arc::downgrade(&pedido));
        pedido
    }

    pub fn liberar(&self, definitivo: bool) -> bool {
        let mut fase = self.fase.lock().unwrap_or_else(|e| e.into_inner());
        if *fase != Fase::Preparando {
            return false;
        }
        if definitivo {
            *fase = Fase::Publicando;
        }
        true
    }

    pub fn desistir(&self) -> bool {
        let mut fase = self.fase.lock().unwrap_or_else(|e| e.into_inner());
        if *fase == Fase::Publicando {
            return false;
        }
        *fase = Fase::Desistiu;
        true
    }

    pub fn desistiu(&self) -> bool {
        *self.fase.lock().unwrap_or_else(|e| e.into_inner()) == Fase::Desistiu
    }

    pub fn anotar_falha(&self, conferir: bool) {
        FALHAS.lock().unwrap_or_else(|e| e.into_inner()).push((self.numero, conferir));
    }
}

pub fn desistir(numero: i32) -> bool {
    CARTOES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .filter_map(std::sync::Weak::upgrade)
        .any(|p| p.numero == numero && p.desistir())
}

// A fila do Qt pode parar antes que a janela receba a resposta. Conservar
// o pedido e a necessidade de conferir a pasta, sem dados do cartão.
static FALHAS: Mutex<Vec<(i32, bool)>> = Mutex::new(Vec::new());

pub const CONFERIR_PASTA: &str = "Confira a pasta. Não consegui confirmar se a imagem do código foi salva. Procure a imagem e o arquivo anterior também entre os arquivos ocultos que terminam em .part ou .anterior. Se moveu ou copiou a pasta, confira os dois locais.";

pub fn avisado(numero: i32) {
    FALHAS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(n, _)| *n != numero);
}

pub struct Fechamento {
    pub aviso: Option<&'static str>,
    pub ainda_gravando: bool,
}

pub fn ao_fechar() -> Fechamento {
    let terminou = esperar_o_fim(espera_ao_fechar());
    let mut ha_cartao = false;
    let mut publicando = false;
    if !terminou {
        let todos = CARTOES.lock().unwrap_or_else(|e| e.into_inner());
        for pedido in todos.iter().filter_map(std::sync::Weak::upgrade) {
            ha_cartao = true;
            publicando |= !pedido.desistir();
        }
    }
    let falhas = FALHAS.lock().unwrap_or_else(|e| e.into_inner());
    let aviso = if falhas.iter().any(|(_, conferir)| *conferir) {
        Some(CONFERIR_PASTA)
    } else if publicando {
        Some("Confira a imagem do código na pasta escolhida. O disco demorou a responder e não foi possível confirmar a gravação.")
    } else if ha_cartao || !falhas.is_empty() {
        Some("A imagem do código não foi salva. Se precisar de outro código, peça a um gerente.")
    } else {
        None
    };
    if ha_cartao {
        eprintln!("Rustinho: o disco não respondeu. {}", aviso.unwrap_or_default());
    }
    // O PDF também usa o Qt, mesmo sem um cartão que precise de aviso.
    Fechamento { aviso, ainda_gravando: !terminou }
}

/// Quantas tarefas de cartão e PDF estão em andamento.
static EM_ANDAMENTO: (Mutex<u32>, Condvar) = (Mutex::new(0), Condvar::new());

/// Uma tarefa de cartão ou PDF em andamento; sai da conta quando a tarefa acaba, também por um erro inesperado.
pub(crate) struct Andamento;

impl Andamento {
    pub(crate) fn comecar() -> Andamento {
        *EM_ANDAMENTO.0.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        Andamento
    }
}

impl Drop for Andamento {
    fn drop(&mut self) {
        *EM_ANDAMENTO.0.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        EM_ANDAMENTO.1.notify_all();
    }
}

/// Espera a gravação do cartão e as tarefas de impressão antes de desmontar o Qt. `false` = passou do limite.
pub fn esperar_o_fim(limite: Duration) -> bool {
    let fim = Instant::now() + limite;
    let mut quantos = EM_ANDAMENTO.0.lock().unwrap_or_else(|e| e.into_inner());
    while *quantos > 0 {
        let falta = fim.saturating_duration_since(Instant::now());
        if falta.is_zero() {
            return false;
        }
        quantos = EM_ANDAMENTO.1.wait_timeout(quantos, falta).unwrap_or_else(|e| e.into_inner()).0;
    }
    true
}

/// R2.8 (achado 10 da revisão 32): confere e grava fora da linha da janela. `conferir` devolve o que gravar ou a resposta
/// da recusa; `gravar` devolve a resposta da gravação.
///
/// Devolve a resposta só se ela saiu da conferência dentro do `prazo` (a janela não espera mais que isso). Senão devolve
/// None, e a resposta chega uma vez só em `responder`, da outra linha. Um erro inesperado responde `inesperado`.
pub fn fora_da_janela<T>(
    prazo: Duration,
    inesperado: String,
    conferir: impl FnOnce() -> Result<T, String> + Send + 'static,
    gravar: impl FnOnce(T) -> String + Send + 'static,
    responder: impl FnOnce(String) + Send + 'static,
) -> Option<String> {
    // Sem fila: ou a janela ainda espera e recebe a resposta, ou o envio falha e ela vai pelo `responder`.
    let (envia, recebe) = mpsc::sync_channel::<String>(0);
    let andamento = Andamento::comecar();
    let falhou = inesperado.clone();
    let tarefa = move || {
        let _andamento = andamento;
        let recusa = match catch_unwind(AssertUnwindSafe(conferir)) {
            Ok(Ok(lugar)) => {
                // Vai gravar: a janela para de esperar agora.
                drop(envia);
                return responder(catch_unwind(AssertUnwindSafe(|| gravar(lugar))).unwrap_or(inesperado));
            }
            Ok(Err(recusa)) => recusa,
            Err(_) => inesperado,
        };
        if let Err(mpsc::SendError(recusa)) = envia.send(recusa) {
            responder(recusa);
        }
    };
    if std::thread::Builder::new().name("print-do-codigo".into()).spawn(tarefa).is_err() {
        return Some(falhou);
    }
    recebe.recv_timeout(prazo).ok()
}

/// Só no build de teste: para entre a conferência e a gravação (R7). Com `RUSTINHO_TESTE_PRINT_PAUSA=<pasta>`, avisa
/// criando `<pasta>/conferido` e espera `<pasta>/siga` (até 30 s): o roteiro troca o destino nesse meio-tempo.
#[cfg(feature = "build-de-teste")]
pub fn pausa_de_teste() {
    let Some(sinais) = std::env::var_os("RUSTINHO_TESTE_PRINT_PAUSA").map(PathBuf::from) else { return };
    let _ = std::fs::write(sinais.join("conferido"), b"");
    for _ in 0..3000 {
        if sinais.join("siga").exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn sem_variaveis(_: &str) -> Option<OsString> {
        None
    }

    /// Só o aviso do destino, como a ponte o pede (a mesma resolução).
    fn classificar(
        caminho: &Path,
        copias: &[PathBuf],
        ambiente: &dyn Fn(&str) -> Option<OsString>,
        montagens: Option<&str>,
    ) -> Destino {
        conferir_destino(caminho, copias, ambiente, montagens).0
    }

    // N-55: o nome sugerido não leva o nome da loja nem a palavra "código".
    #[test]
    fn n55_nome_sugerido() {
        assert_eq!(nome_sugerido("2026-12-06 14:05"), "Rustinho-2026-12-06.png");
        assert_eq!(nome_sugerido("2030-01-31 00:00"), "Rustinho-2030-01-31.png");
        assert_eq!(nome_sugerido(""), "Rustinho.png");
        assert_eq!(nome_sugerido("06/12/2026 14:05"), "Rustinho.png");
        assert_eq!(nome_sugerido("2026-1x-06 14:05"), "Rustinho.png");
        let n = nome_sugerido("2026-12-06 14:05").to_lowercase();
        assert!(!n.contains("auto peças") && !n.contains("são joão") && !n.contains("codigo") && !n.contains("código"));
    }

    // N-54 (o caminho) e D17: só `file:`; o servidor vira caminho de rede.
    #[test]
    fn n54_endereco_vira_caminho() {
        assert_eq!(
            caminho_do_endereco("file:///home/ana/Imagens/Rustinho-2026-12-06.png").as_deref(),
            Some("/home/ana/Imagens/Rustinho-2026-12-06.png")
        );
        assert_eq!(
            caminho_do_endereco("file:///home/ana/Minhas%20Imagens/a%C3%A7%C3%A3o.png").as_deref(),
            Some("/home/ana/Minhas Imagens/ação.png")
        );
        assert_eq!(
            caminho_do_endereco("file:///C:/Users/Ana/Pictures/a.png").as_deref(),
            Some("C:/Users/Ana/Pictures/a.png")
        );
        assert_eq!(caminho_do_endereco("file://servidor/fotos/a.png").as_deref(), Some("//servidor/fotos/a.png"));
        assert_eq!(caminho_do_endereco("/home/ana/a.png"), None);
        assert_eq!(caminho_do_endereco("content://x/1"), None);
        assert_eq!(caminho_do_endereco("file:///home/%ZZ.png"), None);
        assert_eq!(caminho_do_endereco("file://"), None);
        // Revisão 36, m2: NUL e outros caracteres de controle não viram caminho.
        assert_eq!(caminho_do_endereco("file:///home/ana/a%00.png"), None);
        assert_eq!(caminho_do_endereco("file:///home/ana/a%0Ab.png"), None);
        assert_eq!(caminho_do_endereco("file:///home/ana/a%7F.png"), None);
    }

    // N-56: a pasta das cópias (e subpasta) recusa; nuvem e rede avisam; pasta comum, nada.
    #[test]
    fn n56_destino() {
        let copias = vec![PathBuf::from("/dados/rustinho/backups"), PathBuf::from("/home/ana/Copias")];
        let c = |p: &str| classificar(Path::new(p), &copias, &sem_variaveis, None);
        assert_eq!(c("/dados/rustinho/backups/Rustinho-2026-12-06.png"), Destino::DasCopias);
        assert_eq!(c("/home/ana/Copias/sub/funda/a.png"), Destino::DasCopias);
        assert_eq!(c("/home/ana/CopiasVelhas/a.png"), Destino::Comum, "só a pasta, não o começo do nome");
        assert_eq!(c("/home/ana/Imagens/a.png"), Destino::Comum);
        for nuvem in [
            "/home/ana/OneDrive/a.png",
            "/home/ana/OneDrive - Auto Peças/Fotos/a.png",
            "/home/ana/Dropbox/a.png",
            "/home/ana/Google Drive/a.png",
            "/home/ana/GoogleDrive/Meu Drive/a.png",
            "/home/ana/iCloud Drive/a.png",
            "/home/ana/onedrive/a.png",
        ] {
            assert_eq!(c(nuvem), Destino::NuvemOuRede, "{nuvem}");
        }
        assert_eq!(c("/home/ana/OneDriveVelho/a.png"), Destino::Comum, "um nome que só começa igual não é a nuvem");
        assert_eq!(c("//servidor/fotos/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("\\\\servidor\\fotos\\a.png"), Destino::NuvemOuRede);
        // A cópia ganha da nuvem: a pasta das cópias dentro do OneDrive continua recusada.
        let na_nuvem = vec![PathBuf::from("/home/ana/OneDrive/backups")];
        assert_eq!(
            classificar(Path::new("/home/ana/OneDrive/backups/a.png"), &na_nuvem, &sem_variaveis, None),
            Destino::DasCopias
        );
        // Uma pasta das cópias vazia (não configurada) não recusa tudo.
        assert_eq!(classificar(Path::new("/a.png"), &[PathBuf::new()], &sem_variaveis, None), Destino::Comum);
    }

    // Revisão 32, achados 7 e 11: os links. A pasta "Imagens" que é um link para "OneDrive/Fotos" avisa; o arquivo
    // que é um link para dentro da nuvem avisa, e para dentro das cópias recusa (o QSaveFile gravaria no alvo).
    #[cfg(unix)]
    #[test]
    fn r32_a7_a11_links_na_pasta_e_no_arquivo() {
        use std::os::unix::fs::symlink;
        let raiz = std::env::temp_dir().join(format!("rustinho-print-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let nuvem = raiz.join("OneDrive").join("Fotos");
        let copias = raiz.join("dados").join("backups");
        let comum = raiz.join("Comum");
        for p in [&nuvem, &copias, &comum] {
            std::fs::create_dir_all(p).unwrap();
        }
        symlink(&nuvem, raiz.join("Imagens")).unwrap();
        symlink(nuvem.join("alvo.png"), comum.join("para-a-nuvem.png")).unwrap();
        symlink(Path::new("../dados/backups/alvo.png"), comum.join("para-as-copias.png")).unwrap();
        let lista = vec![copias.clone()];
        let c = |p: &Path| classificar(p, &lista, &sem_variaveis, None);
        let pela_pasta = c(&raiz.join("Imagens").join("a.png"));
        let arquivo_nuvem = c(&comum.join("para-a-nuvem.png"));
        let arquivo_copias = c(&comum.join("para-as-copias.png"));
        let normal = c(&comum.join("normal.png"));
        let _ = std::fs::remove_dir_all(&raiz);
        assert_eq!(pela_pasta, Destino::NuvemOuRede, "a pasta é um link para a nuvem");
        assert_eq!(arquivo_nuvem, Destino::NuvemOuRede, "o arquivo é um link para a nuvem");
        assert_eq!(arquivo_copias, Destino::DasCopias, "o arquivo é um link (relativo) para as cópias");
        assert_eq!(normal, Destino::Comum);
    }

    // Revisão 36, m1: a cadeia de links (o arquivo é um link para outro link). Com o fim que ainda não existe (cada
    // salto conta), com o fim que existe (o caminho real conta) e com um laço (para, sem travar).
    #[cfg(unix)]
    #[test]
    fn r36_m1_cadeia_de_links() {
        use std::os::unix::fs::symlink;
        let raiz = std::env::temp_dir().join(format!("rustinho-print-cadeia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let nuvem = raiz.join("OneDrive").join("Fotos");
        let copias = raiz.join("dados").join("backups");
        let comum = raiz.join("Comum");
        for p in [&nuvem, &copias, &comum] {
            std::fs::create_dir_all(p).unwrap();
        }
        // duplo → meio → as cópias (o alvo final não existe)
        symlink(Path::new("../dados/backups/alvo.png"), comum.join("meio.png")).unwrap();
        symlink(Path::new("meio.png"), comum.join("duplo.png")).unwrap();
        // duplo-nuvem → meio-nuvem → a nuvem (o alvo final existe)
        std::fs::write(nuvem.join("existe.png"), b"x").unwrap();
        symlink(nuvem.join("existe.png"), comum.join("meio-nuvem.png")).unwrap();
        symlink(comum.join("meio-nuvem.png"), comum.join("duplo-nuvem.png")).unwrap();
        // um laço: a → b → a
        symlink(Path::new("b.png"), comum.join("a.png")).unwrap();
        symlink(Path::new("a.png"), comum.join("b.png")).unwrap();
        let lista = vec![copias.clone()];
        let c = |p: &Path| classificar(p, &lista, &sem_variaveis, None);
        let para_copias = c(&comum.join("duplo.png"));
        let para_nuvem = c(&comum.join("duplo-nuvem.png"));
        let laco = c(&comum.join("a.png"));
        let _ = std::fs::remove_dir_all(&raiz);
        assert_eq!(para_copias, Destino::DasCopias, "dois links até as cópias");
        assert_eq!(para_nuvem, Destino::NuvemOuRede, "dois links até a nuvem");
        assert_eq!(laco, Destino::Comum, "o laço de links para e não trava");
    }

    // R2.8 (R7): a pasta e o arquivo trocados por links depois da conferência não mudam para onde o cartão vai: ele fica
    // na pasta conferida. A troca é feita entre as duas etapas; a gravação usa o caminho do `Lugar`.
    #[cfg(unix)]
    #[test]
    fn r7_o_lugar_gravado_e_o_conferido() {
        use std::os::unix::fs::symlink;
        let raiz = std::env::temp_dir().join(format!("rustinho-print-r7-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let (comum, nuvem) = (raiz.join("Comum"), raiz.join("OneDrive"));
        for p in [&comum, &nuvem] {
            std::fs::create_dir_all(p).unwrap();
        }
        let atalho = raiz.join("Imagens");
        symlink(&comum, &atalho).unwrap();
        let (destino, lugar) = conferir_destino(&atalho.join("a.png"), &[], &sem_variaveis, None);
        let lugar = lugar.expect("a pasta abre");
        assert_eq!((destino, lugar.real()), (Destino::Comum, comum.canonicalize().unwrap().join("a.png")));
        std::fs::remove_file(&atalho).unwrap();
        symlink(&nuvem, &atalho).unwrap();
        std::fs::write(lugar.para_gravar().unwrap(), b"cartao").unwrap();
        let (na_comum, na_nuvem) = (comum.join("a.png").is_file(), nuvem.join("a.png").exists());

        // A própria pasta conferida mudou de lugar: não grava (o caminho conferido já não é o dela).
        std::fs::rename(&comum, nuvem.join("Comum")).unwrap();
        let mudou = lugar.para_gravar();

        // O arquivo escolhido é um link: o lugar é o alvo dele, e o link continua.
        let alvo = nuvem.join("alvo.png");
        symlink(&alvo, raiz.join("link.png")).unwrap();
        let (destino_link, lugar_link) = conferir_destino(&raiz.join("link.png"), &[], &sem_variaveis, None);
        let real_link = lugar_link.map(|l| l.real());
        // A pasta que não existe e o laço de links não têm lugar.
        symlink("laco.png", raiz.join("laco.png")).unwrap();
        let sem_pasta = conferir_destino(&raiz.join("nao-existe/a.png"), &[], &sem_variaveis, None).1.is_none();
        let laco = conferir_destino(&raiz.join("laco.png"), &[], &sem_variaveis, None).1.is_none();
        let alvo_real = nuvem.canonicalize().unwrap().join("alvo.png");
        let _ = std::fs::remove_dir_all(&raiz);
        assert!(na_comum && !na_nuvem, "gravou no destino trocado (na conferida: {na_comum}; na trocada: {na_nuvem})");
        assert_eq!(mudou, None, "a pasta conferida saiu do lugar");
        assert_eq!((destino_link, real_link), (Destino::NuvemOuRede, Some(alvo_real)));
        assert!(sem_pasta && laco);
    }

    #[test]
    fn r7_caminho_aceito() {
        for ruim in ["", "Rustinho.png", "../a.png"] {
            assert!(!caminho_aceito(ruim), "{ruim}");
        }
        assert_eq!(caminho_aceito("//servidor/pasta/a.png"), cfg!(windows));
        assert_eq!(caminho_aceito(r"\\servidor\pasta\a.png"), cfg!(windows));
        assert!(caminho_aceito(if cfg!(windows) { "C:/Users/Ana/a.png" } else { "/home/ana/a.png" }));
    }

    #[test]
    fn t012_cartao_desistido_nao_e_reativado_por_pdf_ou_outro_cartao() {
        let a = Cartao::novo(27012);
        assert!(a.liberar(false));
        assert!(desistir(27012));
        let _pdf = Andamento::comecar();
        let b = Cartao::novo(27013);
        assert!(!a.liberar(true));
        assert!(b.liberar(false));
        assert!(b.liberar(true));
        assert!(!desistir(27013));
        assert!(!b.liberar(true));
    }

    // R2.8. A janela pode parar de esperar, mas a resposta deve chegar uma única vez.
    #[test]
    fn r28_a10_fora_da_janela() {
        let espera = |ms| std::thread::sleep(Duration::from_millis(ms));
        let prazo = Duration::from_millis(250);
        let (envia, chegou) = mpsc::channel::<String>();
        let responder = || {
            let envia = envia.clone();
            move |r: String| envia.send(r).unwrap()
        };
        let uma_so = |esperada: &str| {
            assert_eq!(chegou.recv_timeout(Duration::from_secs(10)).as_deref(), Ok(esperada));
            assert!(chegou.recv_timeout(Duration::from_millis(100)).is_err(), "respondeu duas vezes");
        };
        let ruim = || "inesperado".to_string();

        let antes = Instant::now();
        let na_hora = fora_da_janela(
            prazo,
            ruim(),
            || Ok(7),
            move |n| {
                espera(1200);
                format!("gravou {n}")
            },
            responder(),
        );
        assert_eq!(na_hora, None);
        assert!(antes.elapsed() < Duration::from_millis(600), "segurou a janela por {:?}", antes.elapsed());
        assert!(chegou.try_recv().is_err(), "respondeu antes de gravar");
        assert!(!esperar_o_fim(Duration::from_millis(50)), "ainda está gravando");
        assert!(esperar_o_fim(Duration::from_secs(10)));
        uma_so("gravou 7");

        let recusa = || Err::<(), _>("recusa".to_string());
        let nunca = |_| panic!("não era para gravar");
        assert_eq!(
            fora_da_janela(Duration::from_secs(5), ruim(), recusa, nunca, responder()).as_deref(),
            Some("recusa")
        );
        assert!(chegou.recv_timeout(Duration::from_millis(100)).is_err(), "respondeu duas vezes");

        let lenta = move || {
            espera(700);
            recusa()
        };
        assert_eq!(fora_da_janela(prazo, ruim(), lenta, nunca, responder()), None, "a conferência parada não segura");
        uma_so("recusa");

        let quebra = || -> Result<(), String> { panic!("de propósito (esperado no teste)") };
        let r = fora_da_janela(Duration::from_secs(5), ruim(), quebra, nunca, responder());
        assert_eq!(r.as_deref(), Some("inesperado"));
        let quebra = |_| -> String { panic!("de propósito (esperado no teste)") };
        assert_eq!(fora_da_janela(prazo, ruim(), || Ok(()), quebra, responder()), None);
        uma_so("inesperado");
        assert!(esperar_o_fim(Duration::from_secs(10)));
    }

    // Revisão 36, R3: o caminho estendido do Windows (`\\?\C:\...`, que o canonicalize devolve) é pasta comum; o
    // `\\?\UNC\servidor\...` continua rede.
    #[test]
    fn r36_r3_caminho_estendido_do_windows() {
        let c = |p: &str| classificar(Path::new(p), &[], &sem_variaveis, None);
        assert_eq!(c(r"\\?\C:\Users\Ana\Pictures\a.png"), Destino::Comum);
        assert_eq!(c(r"\\?\D:\Fotos\Rustinho-2026-12-13.png"), Destino::Comum);
        assert_eq!(c(r"\\?\UNC\servidor\fotos\a.png"), Destino::NuvemOuRede);
        assert_eq!(c(r"\\servidor\fotos\a.png"), Destino::NuvemOuRede);
        assert_eq!(sem_prefixo_estendido(r"\\?\UNC\s\x"), r"\\s\x");
        assert_eq!(sem_prefixo_estendido(r"\\?\C:\a"), r"C:\a");
        assert_eq!(sem_prefixo_estendido("/home/ana/a.png"), "/home/ana/a.png");
    }

    // Revisão 36, R3, no próprio Windows: uma pasta que existe (o canonicalize entra e põe o prefixo) é comum.
    #[cfg(windows)]
    #[test]
    fn r36_r3_pasta_que_existe_no_windows() {
        let pasta = std::env::temp_dir().join(format!("rustinho-print-r36-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let d = classificar(&pasta.join("a.png"), &[], &sem_variaveis, None);
        let _ = std::fs::remove_dir_all(&pasta);
        assert_eq!(d, Destino::Comum);
    }

    // N-56: as variáveis do sistema que apontam a nuvem, com qualquer nome de pasta.
    #[test]
    fn n56_variaveis_de_nuvem() {
        let amb = |v: &str| (v == "OneDriveCommercial").then(|| OsString::from("/home/ana/Arquivos da Empresa"));
        assert_eq!(
            classificar(Path::new("/home/ana/Arquivos da Empresa/x/a.png"), &[], &amb, None),
            Destino::NuvemOuRede
        );
        assert_eq!(classificar(Path::new("/home/ana/Imagens/a.png"), &[], &amb, None), Destino::Comum);
        let vazia = |_: &str| Some(OsString::new());
        assert_eq!(classificar(Path::new("/home/ana/Imagens/a.png"), &[], &vazia, None), Destino::Comum);
    }

    // N-56: smb, nfs, cifs, sshfs e gvfs pela tabela de montagens (a montagem mais funda vale).
    #[test]
    fn n56_sistemas_de_rede() {
        let tabela = "\
22 1 0:21 / / rw,relatime shared:1 - btrfs /dev/nvme0n1p2 rw
30 22 0:40 / /mnt/loja rw shared:5 - cifs //servidor/loja rw
31 22 0:41 / /mnt/nfs rw - nfs4 servidor:/x rw
32 22 0:42 / /run/user/1000/gvfs rw - fuse.gvfsd-fuse gvfsd-fuse rw
33 22 0:43 / /home/ana/remoto rw - fuse.sshfs ana@servidor: rw
34 30 0:44 / /mnt/loja/local rw - ext4 /dev/sdb1 rw
35 22 0:45 / /mnt/com\\040espaco rw - smb3 //s/x rw
36 22 0:46 / /home/ana/rclone rw - fuse.rclone drive: rw
37 22 0:47 / /home/ana/kio rw - fuse.kio-fuse kio-fuse rw
38 22 0:48 / /home/ana/dav rw - davfs https://s/dav rw
";
        let c = |p: &str| classificar(Path::new(p), &[], &sem_variaveis, Some(tabela));
        assert_eq!(c("/mnt/loja/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/mnt/nfs/fotos/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/run/user/1000/gvfs/smb-share:server=s,share=x/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/home/ana/remoto/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/mnt/com espaco/a.png"), Destino::NuvemOuRede);
        // Revisão 36, m8.
        assert_eq!(c("/home/ana/rclone/Fotos/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/home/ana/kio/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/home/ana/dav/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/mnt/loja/local/a.png"), Destino::Comum, "a montagem mais funda (ext4) vale");
        assert_eq!(c("/home/ana/Imagens/a.png"), Destino::Comum);
        // Tabela estranha: na dúvida, grava sem aviso.
        assert_eq!(
            classificar(Path::new("/mnt/loja/a.png"), &[], &sem_variaveis, Some("lixo\n\n - \n")),
            Destino::Comum
        );
    }
}
