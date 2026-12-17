//! Permissões dos arquivos e pastas de dados.

use std::path::Path;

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
