//! 010 (T009b, M-30; `plano_T009b.md` com a emenda do parecer 89): começar uma loja nova num computador cuja loja é de
//! antes da Beta. A Beta não abre essa loja (`banco::TEXTO_ANTES_DA_BETA`); aqui ela é guardada, sem mudança, numa
//! subpasta `lojas-guardadas/<data e hora>/` da pasta de dados, com os nomes originais (o banco, o `-wal`, o `-shm` e os
//! arquivos que o acompanham: `.migracao`, `.codigos`, `.restaurando`…). Assim a próxima abertura cria uma loja vazia
//! da Beta, e nada da loja antiga vale para a nova (parecer 89, A2); para voltar à loja antiga basta devolver os
//! arquivos à pasta de dados (o estado é exatamente o de antes).
//!
//! Garantias:
//! - só age com a trava do banco (C-12): com outro Rustinho aberto nestes dados, recusa sem mudar nada (A1);
//! - só age se o banco for mesmo de antes da Beta (`banco::e_de_antes_da_beta`); em qualquer outro caso, recusa;
//! - nunca sobrescreve: a subpasta é criada de forma exclusiva (com `-2`, `-3`… se o nome já existe), e cada destino é
//!   conferido antes (`symlink_metadata`, que não segue atalhos);
//! - move os acompanhantes primeiro e o banco por último; numa falha, desfaz na ordem inversa (M1);
//! - confere o tamanho e o SHA-256 de cada arquivo no lugar novo e anota tudo no registro técnico.

use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::erro::{Erro, Resultado};

/// A pasta, dentro da pasta de dados, onde ficam as lojas guardadas.
pub const PASTA_DAS_GUARDADAS: &str = "lojas-guardadas";

/// A recusa quando o banco não é de antes da Beta (nada foi mudado).
pub const TEXTO_NAO_E_DE_ANTES_DA_BETA: &str =
    "Os dados deste computador não são de uma versão anterior do Rustinho; nada foi mudado.";

/// Um arquivo guardado: o nome, o tamanho e o SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArquivoGuardado {
    pub nome: String,
    pub tamanho: u64,
    pub sha256: String,
}

fn sha256_do_arquivo(caminho: &Path) -> std::io::Result<(u64, String)> {
    let mut f = std::fs::File::open(caminho)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut total = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        h.update(&buf[..n]);
    }
    let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok((total, hex))
}

fn erro_io(o_que: &str, e: std::io::Error) -> Erro {
    crate::registro::anotar(&format!("guardar a loja de antes da Beta: {o_que}: {e}"));
    Erro::validacao(format!(
        "Não deu para guardar os dados da loja antiga ({o_que}); nada foi mudado. Tente de novo; se continuar, chame o \
         suporte."
    ))
}

fn sincronizar_pasta(pasta: &Path) {
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(pasta) {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = pasta;
}

/// Os arquivos que acompanham o banco `nome` na `pasta`: ele mesmo e todo arquivo `nome-…` ou `nome.…`, menos a
/// trava. O banco fica por último (é o último a ser movido).
fn acompanhantes(pasta: &Path, nome: &str) -> std::io::Result<Vec<String>> {
    let trava = format!("{nome}.trava");
    let mut lista = Vec::new();
    for e in std::fs::read_dir(pasta)? {
        let e = e?;
        let Some(n) = e.file_name().to_str().map(str::to_owned) else { continue };
        let casa = n == nome || n.starts_with(&format!("{nome}-")) || n.starts_with(&format!("{nome}."));
        if !casa || n == trava {
            continue;
        }
        if std::fs::symlink_metadata(e.path())?.is_dir() {
            continue;
        }
        lista.push(n);
    }
    lista.sort();
    lista.retain(|n| n != nome);
    lista.push(nome.to_string());
    Ok(lista)
}

/// A data e a hora do nome da subpasta, "AAAA-MM-DD-HHMMSS", no fuso do computador (parecer 95, B-5: quem procura a
/// pasta pela hora vê a hora do relógio dele). Sem o fuso, a hora UTC, no mesmo formato.
fn carimbo_local() -> String {
    let local = rusqlite::Connection::open_in_memory().and_then(|c| {
        c.query_row("SELECT strftime('%Y-%m-%d-%H%M%S', 'now', 'localtime')", [], |l| l.get::<_, String>(0))
    });
    match local {
        Ok(s) if s.len() == 17 => s,
        _ => {
            let c: String = crate::tempo::agora().chars().filter(|c| c.is_ascii_digit() || *c == '-').collect();
            // "2026-12-05T17:30:05Z" vira "2026-12-05173005"; separa a data da hora.
            if c.len() == 16 {
                format!("{}-{}", &c[..10], &c[10..])
            } else {
                c
            }
        }
    }
}

/// Cria a subpasta nova (exclusiva) para a loja guardada, com a data e a hora locais no nome.
fn criar_subpasta(raiz: &Path) -> std::io::Result<PathBuf> {
    criar_subpasta_com(raiz, &carimbo_local())
}

/// A subpasta `base` em `raiz`, ou `base-2`, `base-3`… se o nome já existe: o `create_dir` falha se a pasta existe, e
/// nada de antes é reaproveitado nem sobrescrito.
pub(crate) fn criar_subpasta_com(raiz: &Path, base: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(raiz)?;
    for n in 1..=1000 {
        let nome = if n == 1 { base.to_string() } else { format!("{base}-{n}") };
        let p = raiz.join(&nome);
        match std::fs::create_dir(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("nomes esgotados"))
}

/// Guarda a loja de antes da Beta do banco `caminho` (veja o módulo). Devolve a subpasta e os arquivos guardados.
pub fn guardar_loja_de_antes_da_beta(caminho: &Path) -> Resultado<(PathBuf, Vec<ArquivoGuardado>)> {
    guardar_com(caminho, &mut |de, para| std::fs::rename(de, para))
}

/// A recusa quando a guarda falhou e o desfazer também (parte dos arquivos pode ter ficado na subpasta). Não diz
/// "nada foi mudado" (parecer 95, B-2).
pub const TEXTO_GUARDA_INCOMPLETA: &str = "Não deu para guardar os dados da loja antiga, e parte deles pode ter ficado \
     na pasta \"lojas-guardadas\", dentro da pasta de dados do Rustinho. Não apague nada dessa pasta e chame o suporte.";

/// A guarda, com o `mover` (o `rename`) como parâmetro: os testes injetam a falha de um movimento e o arquivo que muda
/// ao mover (parecer 95, M-2). Numa falha, o desfazer usa o mesmo `mover`, na ordem inversa.
pub(crate) fn guardar_com(
    caminho: &Path,
    mover: &mut dyn FnMut(&Path, &Path) -> std::io::Result<()>,
) -> Resultado<(PathBuf, Vec<ArquivoGuardado>)> {
    // Sem o banco de antes da Beta, recusa antes de tudo (nem a trava é criada).
    if !crate::banco::e_de_antes_da_beta(caminho)? {
        return Err(Erro::validacao(TEXTO_NAO_E_DE_ANTES_DA_BETA));
    }
    // A1: a trava da C-12 durante todo o trabalho (outro Rustinho aberto nestes dados recusa aqui); com ela, confere
    // de novo.
    let _trava = crate::api::travar(caminho)?;
    if !crate::banco::e_de_antes_da_beta(caminho)? {
        return Err(Erro::validacao(TEXTO_NAO_E_DE_ANTES_DA_BETA));
    }
    let pasta = caminho.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    let nome =
        caminho.file_name().and_then(|n| n.to_str()).ok_or_else(|| Erro::validacao(TEXTO_NAO_E_DE_ANTES_DA_BETA))?;
    let nomes = acompanhantes(&pasta, nome).map_err(|e| erro_io("listar os arquivos", e))?;
    let mut antes = Vec::new();
    for n in &nomes {
        let (tamanho, sha256) = sha256_do_arquivo(&pasta.join(n)).map_err(|e| erro_io("ler os arquivos", e))?;
        antes.push(ArquivoGuardado { nome: n.clone(), tamanho, sha256 });
    }
    let raiz = pasta.join(PASTA_DAS_GUARDADAS);
    let destino = criar_subpasta(&raiz).map_err(|e| erro_io("criar a pasta", e))?;
    sincronizar_pasta(&raiz);
    let resumo: Vec<String> = antes.iter().map(|a| format!("{} ({} bytes, {})", a.nome, a.tamanho, a.sha256)).collect();
    // Parecer 95, B-2: a intenção vai ao registro antes do primeiro movimento (uma queda no meio deixa rastro).
    crate::registro::anotar(&format!(
        "guardar a loja de antes da Beta em {}: começando: {}",
        destino.display(),
        resumo.join("; ")
    ));
    match mover_conferindo(&pasta, &destino, &antes, mover) {
        Ok(()) => {
            crate::registro::anotar(&format!("loja de antes da Beta guardada em {}", destino.display()));
            Ok((destino, antes))
        }
        Err((o_que, e, true)) => Err(erro_io(o_que, e)),
        Err((o_que, e, false)) => {
            crate::registro::anotar(&format!(
                "guardar a loja de antes da Beta: {o_que}: {e}; o desfazer NÃO terminou: veja {}",
                destino.display()
            ));
            Err(Erro::validacao(TEXTO_GUARDA_INCOMPLETA))
        }
    }
}

/// Move os arquivos de `antes` (nessa ordem: o banco é o último) de `pasta` para `destino` e confere o tamanho e o
/// SHA-256 de cada um no lugar novo. Numa falha, desfaz na ordem inversa e devolve o que falhou, o erro e se o
/// desfazer terminou (tudo de volta e a subpasta apagada).
fn mover_conferindo(
    pasta: &Path,
    destino: &Path,
    antes: &[ArquivoGuardado],
    mover: &mut dyn FnMut(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), (&'static str, std::io::Error, bool)> {
    let desfazer = |movidos: &[String], mover: &mut dyn FnMut(&Path, &Path) -> std::io::Result<()>| {
        let mut tudo = true;
        for n in movidos.iter().rev() {
            tudo &= mover(&destino.join(n), &pasta.join(n)).is_ok();
        }
        tudo &= std::fs::remove_dir(destino).is_ok();
        sincronizar_pasta(pasta);
        if let Some(raiz) = destino.parent() {
            sincronizar_pasta(raiz);
        }
        tudo
    };
    let mut movidos: Vec<String> = Vec::new();
    for a in antes {
        let n = &a.nome;
        let alvo = destino.join(n);
        if std::fs::symlink_metadata(&alvo).is_ok() {
            let ok = desfazer(&movidos, mover);
            return Err(("o destino já existe", std::io::Error::from(std::io::ErrorKind::AlreadyExists), ok));
        }
        if let Err(e) = mover(&pasta.join(n), &alvo) {
            let ok = desfazer(&movidos, mover);
            return Err(("mover os arquivos", e, ok));
        }
        movidos.push(n.clone());
    }
    sincronizar_pasta(destino);
    sincronizar_pasta(pasta);
    for a in antes {
        let depois = sha256_do_arquivo(&destino.join(&a.nome));
        if !matches!(&depois, Ok((t, s)) if *t == a.tamanho && *s == a.sha256) {
            let ok = desfazer(&movidos, mover);
            return Err((
                "conferir os arquivos guardados",
                std::io::Error::other(format!("{} mudou ao mover", a.nome)),
                ok,
            ));
        }
    }
    Ok(())
}
