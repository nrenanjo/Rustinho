//! 024 T005 (`02a` §3.2): o motivo do descarte que a pessoa escreveu e ainda não confirmou. Fica preso ao rascunho (não é
//! outro rascunho, não o muda e sai junto com ele, pelo gatilho do `sync::criar_gatilhos`), é de quem escreveu e só deste
//! computador. O confirmado vai para o histórico, no descarte.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};

use super::{sem_convite_nem_codigo, validar_acesso_gerente_7b};
use crate::erro::{Erro, Resultado};
use crate::tempo;

const MOTIVO_MAX: usize = 200;

/// Guarda o motivo; em branco, apaga o que estava guardado. Só quem pode descartar este rascunho: quem o começou ou, no de
/// um usuário desativado, o gerente. Devolve se o filtro dos segredos tirou um pedaço do texto.
pub fn guardar(
    conn: &Connection,
    dispositivo_atual: &str,
    usuario_id: &str,
    id: &str,
    motivo: &str,
) -> Resultado<bool> {
    let id = id.trim();
    let dono: Option<String> =
        conn.query_row("SELECT usuario_id FROM trabalho WHERE id = ?1", [id], |l| l.get(0)).optional()?;
    let proprio = match dono {
        Some(dono) => crate::operacoes::mesmo_dono(conn, usuario_id, &dono)?,
        None => false,
    };
    if !proprio {
        validar_acesso_gerente_7b(conn, dispositivo_atual, usuario_id, id)?;
    }
    if motivo.chars().count() > MOTIVO_MAX {
        return Err(Erro::campo("motivo", format!("O motivo pode ter até {MOTIVO_MAX} letras.")));
    }
    let fica = sem_convite_nem_codigo(motivo);
    // A edição pertence a quem a fez. Ao limpar um motivo herdado, guardar a
    // escolha em branco sem alterar a anotação de origem se o vínculo mudar.
    let vazio = fica.trim().is_empty();
    let herdado = vazio
        && conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM trabalho_motivo m JOIN usuario_vinculo v ON v.anterior=m.usuario_id
          WHERE m.trabalho_id=?1 AND v.principal=?2)",
            [id, usuario_id],
            |l| l.get::<_, bool>(0),
        )?;
    if vazio && !herdado {
        conn.execute("DELETE FROM trabalho_motivo WHERE trabalho_id = ?1 AND usuario_id = ?2", [id, usuario_id])?;
    } else {
        conn.execute(
            "INSERT INTO trabalho_motivo (trabalho_id, usuario_id, motivo, atualizado_em) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (trabalho_id, usuario_id)
             DO UPDATE SET motivo = excluded.motivo, atualizado_em = excluded.atualizado_em",
            params![id, usuario_id, if vazio { "" } else { &fica }, tempo::agora()],
        )?;
    }
    Ok(fica != motivo)
}

/// Os motivos que esta pessoa deixou por confirmar, pelo rascunho.
pub(super) fn desta_pessoa(conn: &Connection, usuario_id: &str) -> Resultado<HashMap<String, String>> {
    // Na coleta por trabalho, a anotação do cadastro atual tem a última palavra.
    let mut st = conn.prepare(
        "SELECT m.trabalho_id, m.motivo FROM trabalho_motivo m
           LEFT JOIN usuario_vinculo v ON v.anterior=m.usuario_id
          WHERE COALESCE(v.principal, m.usuario_id)=?1
          ORDER BY m.usuario_id=?1, m.atualizado_em, m.usuario_id",
    )?;
    let linhas = st.query_map([usuario_id], |l| Ok((l.get(0)?, l.get(1)?)))?;
    Ok(linhas.collect::<Result<_, _>>()?)
}
