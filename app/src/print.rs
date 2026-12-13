//! T024 (016, D17, D31): o que o "Print" do código de recuperação decide antes de gravar, sem Qt (testável aqui):
//! o endereço escolhido no diálogo vira caminho, o nome sugerido e os avisos do destino.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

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

/// O "%20" e os outros escapes da URL. None se o escape estiver quebrado ou o resultado não for UTF-8.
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
    String::from_utf8(saida).ok()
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
    &["smb", "smb3", "smbfs", "cifs", "nfs", "nfs4", "sshfs", "fuse.sshfs", "gvfs", "fuse.gvfsd-fuse"];

/// Classifica o destino. `copias`: a pasta das cópias configurada e a padrão. `ambiente`: as variáveis do sistema.
/// `montagens`: o conteúdo de `/proc/self/mountinfo` (None fora do Linux ou se não deu para ler).
///
/// Revisão 32, achados 7 e 11: o nome dado pode passar por links. A pasta pode ser um link para dentro da nuvem
/// ("Imagens" → "OneDrive/Fotos"), e o próprio arquivo pode ser um link (o QSaveFile grava no alvo). Por isso também
/// é classificado o caminho real (a pasta resolvida com o nome, e o alvo do link do arquivo), e vale o mais restrito:
/// cópias, depois nuvem ou rede, depois comum.
pub fn classificar(
    caminho: &Path,
    copias: &[PathBuf],
    ambiente: &dyn Fn(&str) -> Option<OsString>,
    montagens: Option<&str>,
) -> Destino {
    let mut candidatos = vec![caminho.to_path_buf()];
    if let (Some(pasta), Some(nome)) = (caminho.parent(), caminho.file_name()) {
        if let Ok(real) = pasta.canonicalize() {
            candidatos.push(real.join(nome));
        }
        if let Ok(alvo) = std::fs::read_link(caminho) {
            // Um link relativo é relativo à pasta dele; o alvo pode nem existir ainda (o QSaveFile o cria).
            let alvo = if alvo.is_absolute() { alvo } else { pasta.join(alvo) };
            if let (Some(pa), Some(na)) = (alvo.parent(), alvo.file_name()) {
                candidatos.push(pa.canonicalize().map(|r| r.join(na)).unwrap_or_else(|_| alvo.clone()));
            }
            candidatos.push(alvo);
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
    let texto = caminho.to_string_lossy();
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

#[cfg(test)]
mod testes {
    use super::*;

    fn sem_variaveis(_: &str) -> Option<OsString> {
        None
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
";
        let c = |p: &str| classificar(Path::new(p), &[], &sem_variaveis, Some(tabela));
        assert_eq!(c("/mnt/loja/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/mnt/nfs/fotos/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/run/user/1000/gvfs/smb-share:server=s,share=x/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/home/ana/remoto/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/mnt/com espaco/a.png"), Destino::NuvemOuRede);
        assert_eq!(c("/mnt/loja/local/a.png"), Destino::Comum, "a montagem mais funda (ext4) vale");
        assert_eq!(c("/home/ana/Imagens/a.png"), Destino::Comum);
        // Tabela estranha: na dúvida, grava sem aviso.
        assert_eq!(
            classificar(Path::new("/mnt/loja/a.png"), &[], &sem_variaveis, Some("lixo\n\n - \n")),
            Destino::Comum
        );
    }
}
