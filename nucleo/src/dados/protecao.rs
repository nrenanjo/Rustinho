//! Permissões e gravação dos arquivos e pastas de dados.

use std::path::Path;

/// O nome que o SQLite conhece, sem substituir bytes de uma pasta Linux
/// que não seja UTF-8. Um banco em memória não tem arquivo. Fica aqui, e não
/// no `banco`, porque o relógio dos caixas e as faixas de códigos precisam dela
/// e o `banco` depende dos dois.
pub(crate) fn arquivo_da_conexao(
    conn: &rusqlite::Connection,
) -> crate::erro::Resultado<Option<std::borrow::Cow<'_, Path>>> {
    if let Some(p) = conn.path() {
        return Ok((!p.is_empty()).then(|| std::borrow::Cow::Borrowed(Path::new(p))));
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let bytes: Vec<u8> =
            conn.query_row("SELECT CAST(file AS BLOB) FROM pragma_database_list WHERE name='main'", [], |r| r.get(0))?;
        if !bytes.is_empty() {
            return Ok(Some(std::borrow::Cow::Owned(std::path::PathBuf::from(std::ffi::OsString::from_vec(bytes)))));
        }
    }
    Ok(None)
}

/// Depois de criar ou renomear um arquivo, tenta gravar também a entrada da pasta.
/// No Windows a pasta não abre assim. Mantém a garantia do próprio sistema.
pub(crate) fn sincronizar_pasta(pasta: &Path) {
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(pasta) {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = pasta;
}

/// Aplica e confere as permissões. A falha traz o texto para o registro.
pub fn so_do_usuario(caminho: &Path, o_que: &str) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let Ok(antes) = std::fs::metadata(caminho) else {
            return Err(format!("permissões: {o_que} não existe para proteger"));
        };
        let modo = if antes.is_dir() { 0o700 } else { 0o600 };
        if let Err(e) = std::fs::set_permissions(caminho, std::fs::Permissions::from_mode(modo)) {
            return Err(format!("permissões: não deu para proteger {o_que} ({:?})", e.kind()));
        }
        let ficou = std::fs::metadata(caminho).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
        if ficou != modo {
            return Err(format!("permissões: {o_que} ficou com {ficou:o} (a pasta não aceita)"));
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let _ = (caminho, o_que);
        Ok(())
    }
}
