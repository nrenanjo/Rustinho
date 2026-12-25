//! 024 T005 (`02f` §7.3, N14): a anotação do gerente. Ele abre o trabalho de um usuário desativado, muda alguma coisa e
//! toca em "Anotar": as mudanças viram um rascunho **dele**, ligado ao original, que fica intacto. Concluir ou descartar um
//! encerra o outro, para a mesma venda não sair duas vezes.
//!
//! A ligação é a origem da cópia (`origemTrabalhoId`, a mesma das versões): a conclusão de um já vale para o outro na hora
//! de vender ou receber. Aqui fica quem pode anotar e quem sai junto. Na dúvida, o outro fica, porque nada digitado some
//! calado: o usuário voltou a ser ativo, o original não é mais a versão que o gerente viu ou outro gerente também tem a
//! dele.
//!
//! A versão vista é o resumo do original (`resumo_sha256`) que a tela abriu, guardado no retrato da anotação ([`VISTA`]).
//! Ela viaja com a anotação para os outros computadores. A hora não serve: uma versão escrita antes em outro computador
//! pode chegar depois da anotação.

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use super::{nome_do_tipo, validar_acesso_gerente_7b};
use crate::auditoria;
use crate::erro::{Erro, Resultado};
use crate::operacoes::{antes_de_retirar, origem_guardada, raiz_do_trabalho};

/// No retrato da anotação, a versão do original que o gerente viu. Só o núcleo escreve: ao anotar, e de novo a cada vez que
/// a anotação é guardada (o que a tela mandar neste campo não vale).
pub(super) const VISTA: &str = "anotacaoVista";

/// O que a anotação nova precisa do original.
pub(super) struct Original {
    /// Quem escreveu o original: as origens dele são conferidas como dele.
    pub dono: String,
    /// A revisão do cadastro que o original viu, para o aviso de "mudou depois" continuar valendo.
    pub base_atualizado_em: String,
    /// A versão guardada aqui agora, para quando a tela não diz qual abriu.
    pub resumo: String,
}

/// Uma anotação nova deste gerente sobre o trabalho `original`. Confere quem pode e deixa no histórico; é por esse registro
/// que a origem de outra pessoa é aceita depois, no caminho que passa pela anotação (`operacoes::conferir_origens`),
/// mesmo que o usuário volte a ser ativo.
pub(super) fn nova(
    conn: &Connection,
    dispositivo_atual: &str,
    gerente_id: &str,
    original: &str,
    tipo: &str,
) -> Resultado<Original> {
    let (l, nome_gerente) = validar_acesso_gerente_7b(conn, dispositivo_atual, gerente_id, original)?;
    if l.usuario_id == gerente_id || l.tipo != tipo {
        return Err(Erro::campo("anotacaoDe", "Este rascunho pertence a outra tela."));
    }
    auditoria::registrar(
        conn,
        dispositivo_atual,
        Some(gerente_id),
        "trabalho.gerente_anotar",
        "trabalho",
        &l.id,
        &[
            format!("Autor original: {} ({})", l.usuario_nome, l.usuario_id),
            format!("Gerente responsável: {nome_gerente} ({gerente_id})"),
            format!("Trabalho: {} · {}", nome_do_tipo(&l.tipo), l.titulo),
            "Ação: anotou mudanças num rascunho próprio; o original ficou como estava".to_string(),
        ],
    )?;
    Ok(Original { dono: l.usuario_id, base_atualizado_em: l.base_atualizado_em, resumo: l.resumo_sha256 })
}

/// A versão vista guardada no retrato da anotação `estado_json`, se há. Retrato ilegível não tem versão vista: o original
/// fica.
pub(super) fn vista_no_retrato(estado_json: &str) -> Option<String> {
    let retrato: Value = serde_json::from_str(estado_json).ok()?;
    retrato.get(VISTA)?.as_str().filter(|v| !v.is_empty()).map(str::to_string)
}

/// O trabalho de outra pessoa de onde este rascunho partiu, se ele ainda está guardado.
pub(super) fn original_de(conn: &Connection, id: &str, autor: &str) -> Resultado<Option<String>> {
    let (mut atual, mut vistos) = (id.to_string(), HashSet::new());
    while vistos.insert(atual.clone()) {
        let Some(pai) = origem_guardada(conn, &atual)? else { break };
        let dono: Option<String> =
            conn.query_row("SELECT usuario_id FROM trabalho WHERE id = ?1", [&pai], |l| l.get(0)).optional()?;
        if dono.is_some_and(|dono| dono != autor) {
            return Ok(Some(pai));
        }
        atual = pai;
    }
    Ok(None)
}

/// As anotações ligadas a este trabalho: o id e de quem é cada uma, a mais nova primeiro.
pub(super) fn deste(conn: &Connection, original: &str) -> Resultado<Vec<(String, String)>> {
    let comeco = format!("versao:{}:", raiz_do_trabalho(original));
    let mut st = conn.prepare(
        "SELECT id, usuario_id FROM trabalho
          WHERE substr(id, 1, length(?1)) = ?1 AND conflito_origem = 0
            AND usuario_id <> (SELECT usuario_id FROM trabalho WHERE id = ?2)
          ORDER BY atualizado_ms DESC, id DESC",
    )?;
    let copias: Vec<(String, String)> =
        st.query_map([&comeco, original], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut ligadas = Vec::new();
    for (id, autor) in copias {
        if original_de(conn, &id, &autor)?.as_deref() == Some(original) {
            ligadas.push((id, autor));
        }
    }
    Ok(ligadas)
}

/// O original que sai junto com esta anotação (lido antes de ela sair do banco), se é seguro encerrá-lo.
pub(super) fn encerra_junto(
    conn: &Connection,
    dispositivo_atual: &str,
    gerente_id: &str,
    anotacao: &str,
) -> Resultado<Option<String>> {
    let Some(original) = original_de(conn, anotacao, gerente_id)? else { return Ok(None) };
    // A anotação já saiu antes (a tela pediu de novo), ou não diz que versão viu: não há o que encerrar.
    let retrato: Option<String> =
        conn.query_row("SELECT estado_json FROM trabalho WHERE id = ?1", [anotacao], |l| l.get(0)).optional()?;
    let Some(vista) = retrato.as_deref().and_then(vista_no_retrato) else { return Ok(None) };
    let atual: Option<String> =
        conn.query_row("SELECT resumo_sha256 FROM trabalho WHERE id = ?1", [&original], |l| l.get(0)).optional()?;
    let igual = atual.as_deref() == Some(vista.as_str());
    let so_esta = deste(conn, &original)?.iter().all(|(id, _)| id == anotacao);
    let pode = match validar_acesso_gerente_7b(conn, dispositivo_atual, gerente_id, &original) {
        Ok(_) => true,
        Err(Erro::Validacao { .. }) => false,
        Err(e) => return Err(e),
    };
    Ok((igual && so_esta && pode).then_some(original))
}

/// O original foi concluído ou descartado por este gerente: as anotações dele saem junto, cada uma com o seu registro. As
/// de outro gerente ficam, e a tela mostra que o trabalho já foi concluído.
pub(super) fn encerrar_as_minhas(
    conn: &Connection,
    dispositivo_atual: &str,
    gerente_id: &str,
    minhas: &[(String, String)],
    motivo: &str,
) -> Resultado<()> {
    for (id, _) in minhas.iter().filter(|(_, autor)| autor == gerente_id) {
        let (tipo, titulo): (String, String) =
            conn.query_row("SELECT tipo, titulo FROM trabalho WHERE id = ?1", [id], |l| Ok((l.get(0)?, l.get(1)?)))?;
        antes_de_retirar(conn, id)?;
        conn.execute("DELETE FROM trabalho WHERE id = ?1", params![id])?;
        auditoria::registrar(
            conn,
            dispositivo_atual,
            Some(gerente_id),
            "trabalho.descartar",
            "trabalho",
            id,
            &[format!("{}: {titulo}", nome_do_tipo(&tipo)), format!("Motivo: {motivo}")],
        )?;
    }
    Ok(())
}
