//! A lembrança da tela (024 T002; `02a` §1.4): a busca, a vista aberta, os filtros, a pessoa escolhida para entrar. A tela
//! volta como estava depois de uma queda, do F11, da guia ou de uma entrada nova.
//!
//! Não é rascunho: não aparece em Rascunhos, não pergunta nada, não viaja para os outros computadores e não guarda
//! trabalho nem dinheiro. É uma linha por computador, pessoa e tela.
//!
//! - **De quem é:** da pessoa conectada, dita pela sessão do núcleo, nunca pela tela. Sem ninguém conectado, só as telas
//!   de acesso (`acesso`: escolher quem entra, criar a loja, entrar numa loja) guardam, numa linha sem pessoa.
//! - **A de acesso acaba com a operação:** com alguém conectado ela não é mais lida, e guardar a apaga. A última
//!   gravação de uma tela de acesso que está saindo não a traz de volta.
//! - **Segredos:** passa pelo mesmo filtro dos rascunhos ([`super::sanitizar_estado`]), que diz de quais campos tirou.
//! - **Modo seguro:** não grava e não dá erro: perder a lembrança não atrapalha quem está consultando.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::erro::{Erro, Resultado};
use crate::{registro, tempo};

/// O maior nome de tela aceito.
const NOME_MAX: usize = 80;

/// O pedido da tela.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pedido {
    pub tela: String,
    /// Tela de antes de entrar: a lembrança não tem pessoa.
    pub acesso: bool,
    /// O retrato da tela; nulo ou sem nada apaga a lembrança.
    pub estado: Value,
    /// De quem era a tela quando ela leu a lembrança (o `de` da resposta de `ler`). A pessoa mudou no meio: a tela de
    /// uma não grava na lembrança da outra.
    pub de: Option<String>,
}

/// A dona da linha: a pessoa conectada, ou ninguém nas telas de acesso. `None`: não há o que guardar nem ler.
fn dono(acesso: bool, usuario: Option<&str>) -> Option<&str> {
    match (acesso, usuario) {
        (true, None) => Some(""),
        (false, Some(u)) if !u.is_empty() => Some(u),
        _ => None,
    }
}

fn nome_da_tela(tela: &str) -> Resultado<&str> {
    let tela = tela.trim();
    if tela.is_empty() || tela.chars().count() > NOME_MAX {
        return Err(Erro::validacao("A tela não disse o nome dela para guardar a lembrança."));
    }
    Ok(tela)
}

fn apagar(conn: &Connection, dispositivo: &str, dono: &str, tela: &str) -> Resultado<()> {
    conn.execute(
        "DELETE FROM lembranca_tela WHERE dispositivo_id = ?1 AND usuario_id = ?2 AND tela = ?3",
        params![dispositivo, dono, tela],
    )?;
    Ok(())
}

/// Guarda a lembrança desta tela. `true`: o retrato está no disco. `retirados`: ver [`super::TrabalhoGuardado`].
pub fn guardar(
    conn: &Connection,
    dispositivo: &str,
    usuario: Option<&str>,
    p: &Pedido,
    retirados: &mut Vec<String>,
) -> Resultado<bool> {
    let tela = nome_da_tela(&p.tela)?;
    if !p.estado.is_null() && !p.estado.is_object() {
        return Err(Erro::validacao("A lembrança da tela precisa ser um objeto."));
    }
    let Some(dono) = dono(p.acesso, usuario) else {
        if p.acesso {
            // Já há alguém conectado: a operação de acesso terminou.
            apagar(conn, dispositivo, "", tela)?;
        }
        return Ok(false);
    };
    if p.de.as_deref().is_some_and(|de| de != dono) {
        return Ok(false);
    }
    let estado = super::sanitizar_dizendo(&p.estado, "", retirados);
    if estado.as_object().is_none_or(|o| o.is_empty()) {
        apagar(conn, dispositivo, dono, tela)?;
        return Ok(false);
    }
    // O retrato igual ao de antes não mexe no disco.
    conn.execute(
        "INSERT INTO lembranca_tela (dispositivo_id, usuario_id, tela, estado_json, atualizado_em)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (dispositivo_id, usuario_id, tela)
         DO UPDATE SET estado_json = excluded.estado_json, atualizado_em = excluded.atualizado_em
          WHERE estado_json <> excluded.estado_json",
        params![dispositivo, dono, tela, serde_json::to_string(&estado)?, tempo::agora()],
    )?;
    Ok(true)
}

/// A lembrança desta tela, para quem está conectado agora. Uma linha que não abre conta como nenhuma: a tela abre limpa.
pub fn ler(conn: &Connection, dispositivo: &str, usuario: Option<&str>, tela: &str, acesso: bool) -> Resultado<Value> {
    let tela = nome_da_tela(tela)?;
    let Some(dono) = dono(acesso, usuario) else {
        return Ok(Value::Null);
    };
    let texto: Option<String> = conn
        .query_row(
            "SELECT estado_json FROM lembranca_tela WHERE dispositivo_id = ?1 AND usuario_id = ?2 AND tela = ?3",
            params![dispositivo, dono, tela],
            |l| l.get(0),
        )
        .optional()?;
    Ok(match texto.map(|t| serde_json::from_str::<Value>(&t)) {
        Some(Ok(v)) if v.is_object() => v,
        Some(_) => {
            registro::anotar(&format!("lembrança da tela {tela}: não deu para ler; a tela abre limpa"));
            Value::Null
        }
        None => Value::Null,
    })
}

/// Quem atende os dois comandos: o computador, a pessoa conectada (se há) e o modo seguro.
pub struct Atendente<'a> {
    pub conn: &'a Connection,
    pub dispositivo: &'a str,
    pub usuario: Option<&'a str>,
    pub modo_seguro: bool,
}

impl Atendente<'_> {
    /// O comando `lembranca_guardar`. `retirados` só vem quando o filtro dos segredos tirou um texto de algum campo.
    pub fn guardar(&self, p: &Pedido) -> Resultado<Value> {
        let mut retirados = Vec::new();
        let guardado = !self.modo_seguro && guardar(self.conn, self.dispositivo, self.usuario, p, &mut retirados)?;
        let mut resposta = json!({ "guardado": guardado });
        if !retirados.is_empty() {
            resposta["retirados"] = json!(retirados);
        }
        Ok(resposta)
    }

    /// O comando `lembranca_ler`: o retrato (ou nulo) e de quem ele é.
    pub fn ler(&self, p: &Pedido) -> Resultado<Value> {
        let estado = match ler(self.conn, self.dispositivo, self.usuario, &p.tela, p.acesso) {
            // No modo seguro o arquivo pode ser de uma estrutura sem a tabela, ou estar com defeito bem nela.
            Err(e) if self.modo_seguro => {
                registro::anotar(&format!("lembrança da tela, no modo seguro: {e}"));
                Value::Null
            }
            r => r?,
        };
        Ok(json!({ "estado": estado, "de": self.usuario.unwrap_or_default() }))
    }
}

#[cfg(test)]
#[path = "testes_lembranca.rs"]
mod testes;
