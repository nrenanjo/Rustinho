//! Gravações de vales e acertos de ordem, dentro da transação de quem chama.
//! As escolhas feitas nos outros caixas recompõem as duas tabelas juntas.
use crate::{config, erro::Resultado, tempo};
use rusqlite::{params, Connection};

pub(crate) struct Emissao<'a> {
    pub(crate) dispositivo: &'a str,
    pub(crate) caixa_nome: &'a str,
    pub(crate) cliente_nome: &'a str,
    pub(crate) devolucao: &'a str,
    pub(crate) usuario_id: &'a str,
    pub(crate) agora: &'a str,
    pub(crate) cliente_id: Option<&'a str>,
    pub(crate) valor: i64,
}

pub(crate) fn emitir(conn: &Connection, emissao: Emissao<'_>) -> Resultado<String> {
    let Emissao { dispositivo, caixa_nome, cliente_nome, devolucao, usuario_id, agora, cliente_id, valor } = emissao;
    let numero: i64 =
        conn.query_row("SELECT COALESCE(MAX(numero),0)+1 FROM vale WHERE dispositivo=?1", [dispositivo], |l| l.get(0))?;
    let vid = tempo::novo_id();
    conn.execute(
            "INSERT INTO vale (id, numero, dispositivo, caixa_nome, cliente_id, cliente_nome, valor, devolucao_id, usuario_id, criado_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![vid, numero, dispositivo, caixa_nome, cliente_id, cliente_nome, valor, devolucao, usuario_id, agora],
        )?;
    Ok(vid)
}

pub(crate) fn cancelar(conn: &Connection, vale: &str, agora: &str, usuario_id: &str, motivo: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE vale SET cancelado_em = ?2, cancelado_por = ?3, motivo_cancelamento = ?4 WHERE id = ?1",
        params![vale, agora, usuario_id, motivo],
    )?;
    Ok(())
}

pub(crate) fn acertar(conn: &Connection, vale_id: &str, sobra: i64) -> Resultado<()> {
    conn.execute("UPDATE vale SET acertado = acertado + ?2 WHERE id = ?1", params![vale_id, sobra])?;
    Ok(())
}

pub(crate) struct Acerto<'a> {
    pub(crate) id: &'a str,
    pub(crate) ordem: &'a str,
    pub(crate) forma: &'a str,
    pub(crate) gerente: &'a str,
    pub(crate) disp: &'a str,
    pub(crate) agora: &'a str,
    pub(crate) caixa: &'a str,
    pub(crate) centavos: i64,
}

pub(crate) fn registrar_acerto(conn: &Connection, acerto: Acerto<'_>) -> Resultado<()> {
    let Acerto { id, ordem, forma, gerente, disp, agora, caixa, centavos } = acerto;
    let mut vale = None;
    if forma == "vale" {
        let vid = tempo::novo_id();
        conn.execute(
            "INSERT INTO vale(id,numero,dispositivo,caixa_nome,cliente_id,cliente_nome,valor,usuario_id,criado_em)
             SELECT ?1,(SELECT COALESCE(MAX(numero),0)+1 FROM vale WHERE dispositivo=?2),?2,?3,
                    cliente_id,cliente_nome,?4,?5,?6 FROM ordem_servico WHERE id=?7",
            params![vid, disp, config::nome_caixa(conn)?, centavos, gerente, agora, ordem],
        )?;
        vale = Some(vid);
    }
    conn.execute(
        "INSERT INTO ordem_acerto(id,ordem_id,valor,forma,vale_id,usuario_id,dispositivo,quando,caixa_nome)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![id, ordem, centavos, forma, vale, gerente, disp, agora, caixa],
    )?;
    Ok(())
}

/// A decisão viaja uma vez. Cada caixa refaz o efeito a partir da mesma
/// rodada, inclusive quando o pagamento do vale ou uma escolha chega depois.
pub(crate) fn rever_escolhas_acerto(c: &Connection) -> Resultado<()> {
    if !c.query_row("SELECT EXISTS(SELECT 1 FROM escolha_acerto)", [], |l| l.get::<_, bool>(0))? {
        return Ok(());
    }
    c.execute(
        "UPDATE vale AS v SET cancelado_em=NULL,cancelado_por=NULL,motivo_cancelamento='',escolha_acerto_id=NULL
          WHERE v.escolha_acerto_id IS NOT NULL AND v.motivo_cancelamento='Devolução repetida da ordem'
            AND NOT EXISTS (SELECT 1 FROM escolha_acerto_vigente e
                            WHERE e.id=v.escolha_acerto_id AND e.vale_id=v.id AND e.decisao='estornado')",
        [],
    )?;
    c.execute(
        "UPDATE ordem_acerto AS a SET situacao='devolvido',conferido_em=NULL,conferido_por=NULL,escolha_id=NULL
          WHERE a.escolha_id IS NOT NULL AND NOT EXISTS (
              SELECT 1 FROM escolha_acerto_vigente e WHERE e.id=a.escolha_id AND e.acerto_id=a.id)",
        [],
    )?;
    c.execute(
        "UPDATE vale AS v SET cancelado_em=e.quando,cancelado_por=e.usuario_id,
                motivo_cancelamento='Devolução repetida da ordem',escolha_acerto_id=e.id
           FROM escolha_acerto_vigente e
          WHERE e.decisao='estornado' AND e.vale_id=v.id AND v.cancelado_em IS NULL
            AND v.valor=(SELECT saldo FROM vale_saldo WHERE id=v.id)",
        [],
    )?;
    c.execute(
        "UPDATE ordem_acerto AS a SET situacao=e.decisao,conferido_em=e.quando,conferido_por=e.usuario_id,escolha_id=e.id
           FROM escolha_acerto_vigente e
          WHERE a.id=e.acerto_id AND a.escolha_id IS NULL AND a.situacao='devolvido'
            AND (a.vale_id IS NULL OR e.decisao='perda'
                 OR EXISTS (SELECT 1 FROM vale v WHERE v.id=a.vale_id AND v.escolha_acerto_id=e.id))",
        [],
    )?;
    Ok(())
}
