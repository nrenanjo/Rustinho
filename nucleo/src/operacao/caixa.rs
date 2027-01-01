//! Caixa: abertura com o troco inicial, sangrias e suprimentos, fechamento
//! com a conferência do dinheiro da gaveta.
//!
//! Cada computador tem o seu caixa. Vender só com o caixa aberto.
//!
//! 016 T076 (D-T076, pedido do proprietário de 09/12/2026): com o "caixa da loja toda" ligado, a loja tem um caixa
//! só, no computador da gaveta (chave da loja [`CHAVE_GAVETA`]). Só ele abre, fecha e faz sangria e suprimento; os
//! outros vendem e recebem no caixa aberto da gaveta, e dinheiro só entra e sai na gaveta.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::erro::{Erro, Resultado};
use crate::{auditoria, numeros, tempo, texto};

/// Formas de pagamento: (código, nome na tela, disponível nesta versão).
pub const FORMAS: &[(&str, &str, bool)] = &[
    ("dinheiro", "Dinheiro", true),
    ("pix", "Pix", true),
    ("debito", "Cartão de débito", true),
    ("credito", "Cartão de crédito", true),
    ("cheque", "Cheque", true),
    ("crediario", "Crediário", true),
    ("vale", "Vale-troca", true),
    ("outro", "Outro", true),
];

pub fn nome_forma(forma: &str) -> &'static str {
    if forma == "devolucao" {
        return "Devolução";
    }
    FORMAS.iter().find(|f| f.0 == forma).map(|f| f.1).unwrap_or("Outro")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sessao {
    pub id: String,
    pub caixa_nome: String,
    pub aberto_em: String,
    pub aberto_por: String,
    pub valor_inicial: i64,
    pub fechado_em: Option<String>,
}

/// O caixa aberto deste computador, se houver.
pub fn sessao_aberta(conn: &Connection, dispositivo: &str) -> Resultado<Option<Sessao>> {
    Ok(conn
        .query_row(
            "SELECT s.id, s.caixa_nome, s.aberto_em, COALESCE(u.nome, ''), s.valor_inicial, s.fechado_em
               FROM caixa_sessao s LEFT JOIN usuario u ON u.id = s.aberto_por
              WHERE s.dispositivo = ?1 AND s.fechado_em IS NULL
              ORDER BY s.aberto_em DESC LIMIT 1",
            [dispositivo],
            ler_sessao,
        )
        .optional()?)
}

fn ler_sessao(l: &rusqlite::Row) -> rusqlite::Result<Sessao> {
    Ok(Sessao {
        id: l.get(0)?,
        caixa_nome: l.get(1)?,
        aberto_em: l.get(2)?,
        aberto_por: l.get(3)?,
        valor_inicial: l.get(4)?,
        fechado_em: l.get(5)?,
    })
}

// ------------------------------------------------------------- caixa da loja toda (016 T076)

use crate::config::fora_da_gaveta;
pub use crate::config::{gaveta_da_loja, nome_da_gaveta, CHAVE_GAVETA};

/// O caixa onde entra o que este computador vende ou recebe: o próprio, se estiver aberto (quem já tinha o caixa
/// aberto quando a opção foi ligada termina nele); com a opção ligada, o caixa aberto da gaveta.
pub fn sessao_para_receber(conn: &Connection, dispositivo: &str) -> Resultado<Option<Sessao>> {
    if let Some(s) = sessao_aberta(conn, dispositivo)? {
        return Ok(Some(s));
    }
    match fora_da_gaveta(conn, dispositivo)? {
        Some(g) => sessao_aberta(conn, &g),
        None => Ok(None),
    }
}

/// D-T076-P4: o nome do computador que fica na venda (e no comprovante): o do próprio caixa; no caixa da loja toda,
/// fora da gaveta, o deste computador (não o da gaveta).
pub fn nome_de_quem_vende(conn: &Connection, dispositivo: &str, sessao: &Sessao) -> Resultado<String> {
    if sessao_aberta(conn, dispositivo)?.is_some_and(|s| s.id == sessao.id) {
        return Ok(sessao.caixa_nome.clone());
    }
    crate::config::nome_caixa(conn)
}

/// [`sessao_para_receber`] ou o motivo de não ter caixa (D-T076-P2: sem a abertura da gaveta, não vende). `padrao`
/// é a mensagem de sempre, com a opção desligada.
pub fn exigir_sessao_para_receber(conn: &Connection, dispositivo: &str, padrao: &str) -> Resultado<Sessao> {
    if let Some(s) = sessao_para_receber(conn, dispositivo)? {
        return Ok(s);
    }
    match fora_da_gaveta(conn, dispositivo)? {
        Some(g) => Err(Erro::validacao(format!(
            "O caixa da loja ainda não está aberto. Ele é aberto no {}; se já abriram por lá, espere um pouco: a \
             abertura ainda não chegou a este computador.",
            nome_da_gaveta(conn, &g)?
        ))),
        None => Err(Erro::validacao(padrao)),
    }
}

/// Com a opção ligada e sem caixa próprio aberto: abrir, fechar, sangria e suprimento só no computador da gaveta.
fn exigir_a_gaveta(conn: &Connection, dispositivo: &str) -> Resultado<()> {
    if let Some(g) = fora_da_gaveta(conn, dispositivo)? {
        if sessao_aberta(conn, dispositivo)?.is_none() {
            return Err(Erro::validacao(format!(
                "O caixa da loja fica no {}: abrir, fechar, sangria e suprimento são feitos por lá.",
                nome_da_gaveta(conn, &g)?
            )));
        }
    }
    Ok(())
}

/// D-T076-P1: com a opção ligada, dinheiro só entra e sai na gaveta. Fora dela (e sem caixa próprio ainda aberto),
/// recusa o que tiraria ou poria dinheiro (`o_que`: o que fazer, ex.: "cancele esta venda por lá").
pub fn exigir_gaveta_para_dinheiro(conn: &Connection, dispositivo: &str, o_que: &str) -> Resultado<()> {
    if let Some(nome) = crate::config::outra_gaveta_obrigatoria(conn, dispositivo)? {
        return Err(Erro::validacao(format!("Dinheiro só entra e sai na gaveta, que fica no {nome}: {o_que}")));
    }
    Ok(())
}

/// Um computador da loja para a escolha da gaveta.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Computador {
    pub dispositivo: String,
    pub nome: String,
    /// Este computador.
    pub eu: bool,
    /// Já está numa versão que entende o caixa da loja toda.
    pub pronto: bool,
}

/// Este computador e os outros da loja (menos os retirados), para escolher a gaveta.
pub fn computadores_para_gaveta(conn: &Connection, dispositivo: &str) -> Resultado<Vec<Computador>> {
    let mut lista = vec![Computador {
        dispositivo: dispositivo.to_string(),
        nome: crate::config::nome_caixa(conn)?,
        eu: true,
        pronto: true,
    }];
    for c in crate::sync::caixas_conhecidos(conn)? {
        if c.situacao == "retirado" || c.dispositivo == dispositivo {
            continue;
        }
        lista.push(Computador {
            pronto: c.esquema.unwrap_or(crate::sync::ESQUEMA_LEGADO) >= crate::sync::ESQUEMA_CAIXA_DA_LOJA,
            dispositivo: c.dispositivo,
            nome: c.nome,
            eu: false,
        });
    }
    Ok(lista)
}

/// D-T076: liga (`gaveta` = o dispositivo do computador da gaveta), troca ou desliga (vazio) o caixa da loja toda.
/// Devolve o texto do que mudou. A senha do gerente é pedida pelo comando.
pub fn salvar_gaveta(conn: &Connection, dispositivo: &str, usuario_id: &str, gaveta: &str) -> Resultado<String> {
    let nova = gaveta.trim();
    let atual = gaveta_da_loja(conn)?;
    if atual.as_deref().unwrap_or("") == nova {
        return Ok("Nada mudou.".into());
    }
    if let Some(a) = &atual {
        if sessao_aberta(conn, a)?.is_some() {
            return Err(Erro::validacao(format!(
                "O caixa da loja está aberto no {}. Feche-o antes de mudar o caixa da loja toda.",
                nome_da_gaveta(conn, a)?
            )));
        }
    }
    let texto = if nova.is_empty() {
        "Caixa da loja toda desligado: cada computador volta a ter o seu caixa".to_string()
    } else {
        let lista = computadores_para_gaveta(conn, dispositivo)?;
        let escolhido = lista
            .iter()
            .find(|c| c.dispositivo == nova)
            .ok_or_else(|| Erro::campo("gaveta", "Escolha o computador da gaveta."))?;
        if let Some(antigo) = lista.iter().find(|c| !c.pronto) {
            return Err(Erro::campo(
                "gaveta",
                format!(
                    "O {} ainda está numa versão antiga do Rustinho. Atualize-o antes de ligar o caixa da loja toda.",
                    antigo.nome
                ),
            ));
        }
        format!("Caixa da loja toda: a gaveta fica no {}", escolhido.nome)
    };
    crate::config::gravar(conn, CHAVE_GAVETA, nova)?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "caixa.loja_toda",
        "caixa",
        CHAVE_GAVETA,
        std::slice::from_ref(&texto),
    )?;
    Ok(texto)
}

/// Abre o caixa com o dinheiro que já está na gaveta (troco).
pub fn abrir(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    caixa_nome: &str,
    valor_inicial: &str,
) -> Resultado<String> {
    if sessao_aberta(conn, dispositivo)?.is_some() {
        return Err(Erro::validacao("O caixa deste computador já está aberto."));
    }
    exigir_a_gaveta(conn, dispositivo)?;
    let valor = numeros::ler_dinheiro(valor_inicial).map_err(|m| Erro::campo("valorInicial", m))?.unwrap_or(0);
    if valor < 0 {
        return Err(Erro::campo("valorInicial", "O valor não pode ser negativo."));
    }
    let id = tempo::novo_id();
    conn.execute(
        "INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em, aberto_por, valor_inicial)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, dispositivo, caixa_nome, tempo::agora(), usuario_id, valor],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "caixa.abrir",
        "caixa",
        &id,
        &[format!("Troco inicial: {}", numeros::escrever_dinheiro(valor))],
    )?;
    Ok(id)
}

/// Sangria (tira dinheiro da gaveta) ou suprimento (põe).
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn movimentar(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    tipo: &str,
    valor: &str,
    motivo: &str,
) -> Resultado<()> {
    movimentar_com_conta(conn, dispositivo, usuario_id, tipo, valor, motivo, None).map(|_| ())
}

/// Sangria ou suprimento ligado a uma conta da loja: a sangria entra na
/// conta (ex.: dinheiro levado para o Caixa geral) e o suprimento sai dela.
/// Devolve o id do movimento.
pub fn movimentar_com_conta(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    tipo: &str,
    valor: &str,
    motivo: &str,
    conta_loja: Option<&str>,
) -> Resultado<String> {
    movimentar_de(conn, dispositivo, usuario_id, tipo, valor, motivo, conta_loja, None)
}

/// Como [`movimentar_com_conta`], com a operação que causou o movimento
/// (`origem` = tipo e id; D-14).
#[allow(clippy::too_many_arguments)]
pub(crate) fn movimentar_de(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    tipo: &str,
    valor: &str,
    motivo: &str,
    conta_loja: Option<&str>,
    origem: Option<(&str, &str)>,
) -> Resultado<String> {
    exigir_a_gaveta(conn, dispositivo)?;
    let sessao = sessao_aberta(conn, dispositivo)?.ok_or_else(|| Erro::validacao("O caixa está fechado."))?;
    if tipo != "sangria" && tipo != "suprimento" {
        return Err(Erro::Interno(format!("movimento desconhecido: {tipo}")));
    }
    let valor = numeros::ler_dinheiro(valor)
        .map_err(|m| Erro::campo("valor", m))?
        .filter(|v| *v > 0)
        .ok_or_else(|| Erro::campo("valor", "Digite o valor."))?;
    let motivo = texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga o motivo (ex.: depósito no banco, troco do cofre)."));
    }
    if tipo == "sangria" {
        let r = resumo(conn, &sessao.id)?;
        if valor > r.esperado_dinheiro {
            return Err(Erro::campo(
                "valor",
                format!(
                    "Pelo sistema, só há {} em dinheiro na gaveta.",
                    numeros::escrever_dinheiro(r.esperado_dinheiro)
                ),
            ));
        }
    }
    let conta_loja = conta_loja.filter(|c| !c.is_empty());
    if let Some(c) = conta_loja {
        let ativa: Option<bool> =
            conn.query_row("SELECT ativo FROM conta_loja WHERE id = ?1", [c], |l| l.get(0)).optional()?;
        if ativa != Some(true) {
            return Err(Erro::campo("conta", "Conta da loja não encontrada."));
        }
    }
    let id = tempo::novo_id();
    conn.execute(
        "INSERT INTO caixa_movimento (id, sessao_id, tipo, valor, motivo, usuario_id, criado_em, conta_loja_id,
                                      origem_tipo, origem_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            sessao.id,
            tipo,
            valor,
            motivo,
            usuario_id,
            tempo::agora(),
            conta_loja,
            origem.map(|o| o.0).unwrap_or_default(),
            origem.map(|o| o.1)
        ],
    )?;
    if let Some(c) = conta_loja {
        let (sinal, de_onde) = if tipo == "sangria" { (1, "Sangria do") } else { (-1, "Suprimento para o") };
        conn.execute(
            "INSERT INTO movimento_conta (id, conta_id, data, valor, tipo, descricao, origem_id, usuario_id, criado_em, dispositivo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                tempo::novo_id(),
                c,
                crate::fiscal::hoje(conn)?,
                sinal * valor,
                tipo,
                format!("{de_onde} {} · {motivo}", sessao.caixa_nome),
                id,
                usuario_id,
                tempo::agora(),
                dispositivo
            ],
        )?;
    }
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        &format!("caixa.{tipo}"),
        "caixa",
        &sessao.id,
        &[format!(
            "{}: {} · {motivo}",
            if tipo == "sangria" { "Sangria" } else { "Suprimento" },
            numeros::escrever_dinheiro(valor)
        )],
    )?;
    Ok(id)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PorForma {
    pub forma: String,
    pub nome: String,
    pub valor: String,
    pub valor_centavos: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Movimento {
    pub tipo: String,
    pub comissao: bool,
    pub valor: String,
    pub motivo: String,
    pub usuario: String,
    pub quando: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resumo {
    pub sessao: Sessao,
    pub valor_inicial: String,
    pub vendas: i64,
    pub canceladas: i64,
    /// R14 (R-02): vendas, recebimentos e devoluções desta gaveta desfeitos em outro computador (ou depois do
    /// fechamento). Continuam contando aqui, porque o dinheiro foi acertado na gaveta de quem desfez.
    pub desfeitas_fora: i64,
    pub total_vendido: String,
    pub por_forma: Vec<PorForma>,
    /// Pagamentos de crediário recebidos neste caixa.
    pub recebimentos: i64,
    pub total_recebido: String,
    pub recebido_por_forma: Vec<PorForma>,
    pub troco: String,
    pub sangrias: String,
    pub suprimentos: String,
    /// Dinheiro devolvido a clientes (trocas e devoluções).
    pub devolvido: String,
    pub movimentos: Vec<Movimento>,
    /// Dinheiro que deve haver na gaveta.
    pub esperado: String,
    #[serde(skip)]
    pub esperado_dinheiro: i64,
    pub contado: String,
    pub diferenca: String,
    pub diferenca_centavos: i64,
    pub fechado_por: String,
    /// D-T076: as vendas da sessão por quem vendeu e em que computador (no caixa da loja toda, todos vendem nele).
    pub por_usuario: Vec<PorUsuario>,
    /// D-T076-P3: vendas que chegaram depois do fechamento feito aqui (já fora da conferência do dinheiro).
    pub chegou_depois: i64,
    pub chegou_depois_total: String,
    /// 016 T097: recebimentos do crediário que chegaram depois do fechamento feito aqui (fora da conferência).
    pub recebido_depois: i64,
    pub recebido_depois_total: String,
    /// Vendas de outro computador que ainda estão chegando (`chegou_inteira`): fora de todas as contas daqui.
    pub chegando: i64,
    pub chegando_total: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PorUsuario {
    pub usuario: String,
    /// O computador de quem vendeu (o `caixa_nome` da venda; D-T076-P4).
    pub computador: String,
    pub vendas: i64,
    pub total: String,
    pub total_centavos: i64,
}

/// No caixa da loja toda, a venda grande de outro computador pode chegar em partes, com os pagamentos por último. Enquanto
/// está pela metade ela ainda não conta no caixa, como a que não chegou: com o troco e sem os pagamentos, o fechamento
/// gravaria um esperado errado. Chegando depois de fechar, aparece como "chegou depois" (D-T076-P3). `v` é a venda.
fn chegou_inteira() -> String {
    format!(
        "NOT (v.dispositivo IS NOT (SELECT g.dispositivo FROM caixa_sessao g WHERE g.id = v.sessao_id) AND {})",
        crate::sync::VENDA_PELA_METADE
    )
}

fn por_usuario_na_sessao(conn: &Connection, sessao_id: &str) -> Resultado<Vec<PorUsuario>> {
    let mut c = conn.prepare_cached(&format!(
        "SELECT COALESCE(u.nome, ''), v.caixa_nome, COUNT(*), COALESCE(SUM(v.total), 0)
           FROM venda v LEFT JOIN usuario u ON u.id = v.vendedor_id
          WHERE v.sessao_id = ?1 AND v.tipo = 'venda' AND (v.situacao = 'concluida' OR v.cancelado_apos_fechar = 1)
            AND {}
          GROUP BY v.vendedor_id, v.caixa_nome ORDER BY 4 DESC, 1",
        chegou_inteira()
    ))?;
    let linhas = c.query_map([sessao_id], |l| {
        let total: i64 = l.get(3)?;
        Ok(PorUsuario {
            usuario: l.get(0)?,
            computador: l.get(1)?,
            vendas: l.get(2)?,
            total: numeros::escrever_dinheiro(total),
            total_centavos: total,
        })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// D-T076-P3: vendas que chegaram a este computador depois de o caixa ser fechado aqui (o fechamento guardou as que
/// já tinha na `caixa_fechamento_venda`; a linha com `venda_id` vazio marca que o fechamento foi feito aqui).
/// (quantidade, total). Sem a marca: nada (o fechamento foi em outro computador).
fn chegou_depois_na_sessao(conn: &Connection, sessao_id: &str) -> Resultado<(i64, i64)> {
    Ok(conn.query_row(
        &format!(
            "SELECT COUNT(*), COALESCE(SUM(v.total), 0) FROM venda v
              WHERE v.sessao_id = ?1 AND v.tipo = 'venda' AND (v.situacao = 'concluida' OR v.cancelado_apos_fechar = 1)
                AND {}
                AND EXISTS (SELECT 1 FROM caixa_fechamento_venda f WHERE f.sessao_id = ?1 AND f.venda_id = '')
                AND NOT EXISTS (SELECT 1 FROM caixa_fechamento_venda f WHERE f.sessao_id = ?1 AND f.venda_id = v.id)",
            chegou_inteira()
        ),
        [sessao_id],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?)
}

/// As vendas da sessão que ainda estão chegando de outro computador: (quantidade, total). Quem conta o dinheiro precisa
/// saber delas, porque ele pode já estar na gaveta.
fn chegando_na_sessao(conn: &Connection, sessao_id: &str) -> Resultado<(i64, i64)> {
    Ok(conn.query_row(
        &format!(
            "SELECT COUNT(*), COALESCE(SUM(v.total), 0) FROM venda v
              WHERE v.sessao_id = ?1 AND v.tipo = 'venda' AND (v.situacao = 'concluida' OR v.cancelado_apos_fechar = 1)
                AND NOT ({})",
            chegou_inteira()
        ),
        [sessao_id],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?)
}

/// 016 T097 (análise 37, achado 7): os recebimentos do crediário que chegaram depois do fechamento feito aqui, com a
/// mesma regra das vendas (`chegou_depois_na_sessao`). (quantidade, total).
fn recebido_depois_na_sessao(conn: &Connection, sessao_id: &str) -> Resultado<(i64, i64)> {
    Ok(conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(r.valor), 0) FROM recebimento r
          WHERE r.sessao_id = ?1 AND (r.estornado_em IS NULL OR r.estornado_apos_fechar = 1)
            AND EXISTS (SELECT 1 FROM caixa_fechamento_venda f WHERE f.sessao_id = ?1 AND f.venda_id = '')
            AND NOT EXISTS (SELECT 1 FROM caixa_fechamento_venda f WHERE f.sessao_id = ?1 AND f.venda_id = r.id)",
        [sessao_id],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?)
}

/// Resumo de uma sessão de caixa. D-14: o que foi cancelado, estornado ou
/// desfeito depois de o caixa fechar continua contando nele como estava ao
/// fechar (o dinheiro dessas operações fica onde elas foram feitas, veja
/// [`compensar_caixa_fechado`]).
pub fn resumo(conn: &Connection, sessao_id: &str) -> Resultado<Resumo> {
    resumo_de(conn, sessao_id, None)
}

pub(crate) fn resumo_de(conn: &Connection, sessao_id: &str, apenas: Option<&str>) -> Resultado<Resumo> {
    let sessao = conn
        .query_row(
            "SELECT s.id, s.caixa_nome, s.aberto_em, COALESCE(u.nome, ''), s.valor_inicial, s.fechado_em
               FROM caixa_sessao s LEFT JOIN usuario u ON u.id = s.aberto_por WHERE s.id = ?1",
            [sessao_id],
            ler_sessao,
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Caixa".into()))?;
    let (contado, fechado_por, esperado_guardado): (Option<i64>, String, Option<i64>) = conn.query_row(
        "SELECT s.contado, COALESCE(u.nome, ''), CASE WHEN s.fechado_em IS NOT NULL THEN s.esperado END
           FROM caixa_sessao s LEFT JOIN usuario u ON u.id = s.fechado_por WHERE s.id = ?1",
        [sessao_id],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
    )?;
    let inteira = chegou_inteira();
    let (vendas, total_vendido, troco): (i64, i64, i64) = conn.query_row(
        &format!(
            "SELECT COUNT(*), COALESCE(SUM(v.total), 0), COALESCE(SUM(v.troco), 0) FROM venda v
              WHERE v.sessao_id = ?1 AND v.tipo = 'venda' AND (v.situacao = 'concluida' OR v.cancelado_apos_fechar = 1)
                AND {inteira}"
        ),
        [sessao_id],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
    )?;
    let canceladas: i64 = conn.query_row(
        "SELECT COUNT(*) FROM venda
          WHERE sessao_id = ?1 AND tipo = 'venda' AND situacao = 'cancelada' AND cancelado_apos_fechar = 0",
        [sessao_id],
        |l| l.get(0),
    )?;
    let desfeitas_fora: i64 = conn.query_row(
        "SELECT (SELECT COUNT(*) FROM venda WHERE sessao_id = ?1 AND tipo = 'venda' AND situacao = 'cancelada'
                   AND cancelado_apos_fechar = 1)
              + (SELECT COUNT(*) FROM recebimento WHERE sessao_id = ?1 AND estornado_em IS NOT NULL
                   AND estornado_apos_fechar = 1)
              + (SELECT COUNT(*) FROM devolucao WHERE sessao_id = ?1 AND cancelado_em IS NOT NULL
                   AND desfeita_apos_fechar = 1)",
        [sessao_id],
        |l| l.get(0),
    )?;
    let mut c = conn.prepare_cached(&format!(
        "SELECT p.forma, SUM(p.valor) FROM venda_pagamento p JOIN venda v ON v.id = p.venda_id
          WHERE v.sessao_id = ?1 AND v.tipo = 'venda' AND (v.situacao = 'concluida' OR v.cancelado_apos_fechar = 1)
            AND {inteira}
          GROUP BY p.forma"
    ))?;
    let somas: Vec<(String, i64)> =
        c.query_map([sessao_id], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut por_forma = Vec::new();
    for (forma, nome, _) in FORMAS {
        if let Some((_, v)) = somas.iter().find(|s| s.0 == *forma) {
            // No dinheiro, mostra o que ficou na gaveta (recebido menos troco).
            let valor = if *forma == "dinheiro" { v - troco } else { *v };
            por_forma.push(PorForma {
                forma: forma.to_string(),
                nome: nome.to_string(),
                valor: numeros::escrever_dinheiro(valor),
                valor_centavos: valor,
            });
        }
    }
    let dinheiro_vendas: i64 = somas.iter().find(|s| s.0 == "dinheiro").map(|s| s.1).unwrap_or(0) - troco;
    let (recebimentos, recebido) = por_forma_na_sessao(conn, sessao_id)?;
    let mut recebido_por_forma = Vec::new();
    for (forma, nome, _) in FORMAS {
        if let Some((_, v)) = recebido.iter().find(|s| s.0 == *forma) {
            recebido_por_forma.push(PorForma {
                forma: forma.to_string(),
                nome: nome.to_string(),
                valor: numeros::escrever_dinheiro(*v),
                valor_centavos: *v,
            });
        }
    }
    let dinheiro_recebido: i64 = recebido.iter().find(|s| s.0 == "dinheiro").map(|s| s.1).unwrap_or(0);
    let total_recebido = numeros::somar(recebido.iter().map(|s| s.1)).ok_or_else(numeros::grande_demais)?;
    let mut c = conn.prepare_cached(
        "WITH movimentos AS (
            SELECT id,tipo,valor,motivo,usuario_id,criado_em,origem_tipo,origem_id,sessao_id
              FROM caixa_movimento WHERE sessao_id=?1
            UNION ALL
            SELECT 'acerto:'||m.id,'sangria',m.valor,'Acerto de entrada repetida',a.usuario_id,a.quando,
                   m.origem_tipo,m.origem_id,m.sessao_id
              FROM caixa_movimento m JOIN saida_estorno_repetido a ON a.entrada_id=m.id AND a.pagamento_id=m.origem_id
             WHERE m.sessao_id=?1 AND m.origem_tipo='pagamento_estornado' AND m.tipo='suprimento'
            UNION ALL
            SELECT 'acerto:'||m.id,'suprimento',m.valor,'Estorno da devolução repetida da ordem',
                   a.conferido_por,a.conferido_em,m.origem_tipo,m.origem_id,m.sessao_id
              FROM caixa_movimento m JOIN ordem_acerto a ON a.id=m.origem_id
             WHERE m.sessao_id=?1 AND m.origem_tipo='ordem_acerto' AND m.tipo='sangria' AND a.situacao='estornado'
        ), classificados AS MATERIALIZED (
            SELECT m.id,m.tipo,m.valor,m.motivo,COALESCE(u.nome,'') AS usuario,m.criado_em,
                   COALESCE((
                     SELECT MAX(CASE WHEN ?2 IS NOT NULL AND f.usuario_id IS NOT ?2 AND
                              f.usuario_id NOT IN (SELECT anterior FROM usuario_vinculo WHERE principal=?2)
                              THEN 2 ELSE 1 END)
                       FROM pagamento p JOIN comissao_fechamento f ON f.conta_pagar_id=p.conta_pagar_id
                       LEFT JOIN caixa_movimento original ON original.id=p.caixa_movimento_id
                      WHERE
                       (p.caixa_movimento_id=m.id OR (m.origem_tipo='pagamento_estornado' AND p.id=m.origem_id)
                        OR (m.tipo='suprimento' AND m.origem_id IS NULL AND p.sessao_id=m.sessao_id AND p.estornado_em IS NOT NULL
                            AND m.valor=p.valor+p.juros-p.desconto-p.credito AND m.usuario_id=p.estornado_por
                            AND (m.motivo='Estorno do pagamento: ' || substr(original.motivo,length('Pagamento: ')+1)
                              OR (m.motivo LIKE 'Estorno do pagamento: %' AND date(m.criado_em)=date(p.estornado_em)))))
                    ),0) AS classe
            FROM movimentos m LEFT JOIN usuario u ON u.id=m.usuario_id
        ), mov AS (
            SELECT *, classe=2 AS ocultar FROM classificados)
         SELECT tipo,SUM(valor),CASE WHEN ocultar THEN 'Comissões do dia' ELSE motivo END,
                CASE WHEN ocultar THEN '' ELSE usuario END,
                CASE WHEN ocultar THEN date(criado_em,'localtime') ELSE criado_em END AS instante, classe<>0
           FROM mov GROUP BY ocultar,tipo,CASE WHEN ocultar THEN date(criado_em,'localtime') ELSE id END
           ORDER BY instante",
    )?;
    type LinhaMovimento = (String, i64, String, String, String, bool);
    let movs: Vec<LinhaMovimento> = c
        .query_map(params![sessao_id, apenas], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?))
        })?
        .collect::<Result<_, _>>()?;
    let sangrias =
        numeros::somar(movs.iter().filter(|m| m.0 == "sangria").map(|m| m.1)).ok_or_else(numeros::grande_demais)?;
    let suprimentos =
        numeros::somar(movs.iter().filter(|m| m.0 == "suprimento").map(|m| m.1)).ok_or_else(numeros::grande_demais)?;
    let devolvido = dinheiro_na_sessao(conn, sessao_id)?;
    let esperado_agora =
        numeros::somar([sessao.valor_inicial, dinheiro_vendas, dinheiro_recebido, suprimentos, -sangrias, -devolvido])
            .ok_or_else(numeros::grande_demais)?;
    // D-T076-P3: o caixa fechado mostra o esperado do fechamento (o dinheiro foi contado contra ele); uma venda que
    // chega depois entra nas vendas, mas não muda a diferença.
    let esperado = esperado_guardado.unwrap_or(esperado_agora);
    let (chegou_depois, chegou_depois_total) = chegou_depois_na_sessao(conn, sessao_id)?;
    let (recebido_depois, recebido_depois_total) = recebido_depois_na_sessao(conn, sessao_id)?;
    let (chegando, chegando_total) = chegando_na_sessao(conn, sessao_id)?;
    let diferenca = match contado {
        Some(c) => numeros::somar([c, -esperado]).ok_or_else(numeros::grande_demais)?,
        None => 0,
    };
    Ok(Resumo {
        valor_inicial: numeros::escrever_dinheiro(sessao.valor_inicial),
        sessao,
        vendas,
        canceladas,
        desfeitas_fora,
        total_vendido: numeros::escrever_dinheiro(total_vendido),
        por_forma,
        recebimentos,
        total_recebido: numeros::escrever_dinheiro(total_recebido),
        recebido_por_forma,
        troco: numeros::escrever_dinheiro(troco),
        sangrias: numeros::escrever_dinheiro(sangrias),
        suprimentos: numeros::escrever_dinheiro(suprimentos),
        devolvido: numeros::escrever_dinheiro(devolvido),
        movimentos: movs
            .into_iter()
            .map(|m| Movimento {
                tipo: m.0,
                comissao: m.5,
                valor: numeros::escrever_dinheiro(m.1),
                motivo: m.2,
                usuario: m.3,
                quando: m.4,
            })
            .collect(),
        esperado: numeros::escrever_dinheiro(esperado),
        esperado_dinheiro: esperado,
        contado: contado.map(numeros::escrever_dinheiro).unwrap_or_default(),
        diferenca: if contado.is_some() { numeros::escrever_dinheiro(diferenca) } else { String::new() },
        diferenca_centavos: diferenca,
        fechado_por,
        por_usuario: por_usuario_na_sessao(conn, sessao_id)?,
        chegou_depois,
        chegou_depois_total: numeros::escrever_dinheiro(chegou_depois_total),
        recebido_depois,
        recebido_depois_total: numeros::escrever_dinheiro(recebido_depois_total),
        chegando,
        chegando_total: numeros::escrever_dinheiro(chegando_total),
    })
}

// As duas consultas do resumo que leem os recebimentos e as devoluções da
// sessão (vieram do `receber` e das `devolucoes` na etapa 4 da modularização,
// iguais: o caixa já lia as vendas da sessão do mesmo jeito; só leitura).

/// Recebimentos de uma sessão de caixa, por forma: (forma, soma).
fn por_forma_na_sessao(conn: &Connection, sessao_id: &str) -> Resultado<(i64, Vec<(String, i64)>)> {
    let qtd: i64 = conn.query_row(
        "SELECT COUNT(*) FROM recebimento WHERE sessao_id = ?1 AND (estornado_em IS NULL OR estornado_apos_fechar = 1)",
        [sessao_id],
        |l| l.get(0),
    )?;
    let mut c = conn.prepare_cached(
        "SELECT forma, SUM(valor) FROM recebimento
          WHERE sessao_id = ?1 AND (estornado_em IS NULL OR estornado_apos_fechar = 1) GROUP BY forma",
    )?;
    let somas = c.query_map([sessao_id], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok((qtd, somas))
}

/// Dinheiro devolvido (saiu da gaveta) numa sessão de caixa.
fn dinheiro_na_sessao(conn: &Connection, sessao_id: &str) -> Resultado<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(dinheiro), 0) FROM devolucao
          WHERE sessao_id = ?1 AND (cancelado_em IS NULL OR desfeita_apos_fechar = 1)",
        [sessao_id],
        |l| l.get(0),
    )?)
}

/// Fecha o caixa com o dinheiro contado na gaveta. Devolve o id da sessão.
/// O dinheiro contado na gaveta, como o fechamento lê.
fn ler_contado(contado: &str) -> Resultado<i64> {
    let contado = numeros::ler_dinheiro(contado)
        .map_err(|m| Erro::campo("contado", m))?
        .ok_or_else(|| Erro::campo("contado", "Conte o dinheiro da gaveta e digite o total."))?;
    if contado < 0 {
        return Err(Erro::campo("contado", "O valor não pode ser negativo."));
    }
    Ok(contado)
}

/// R8 (D-AUD-8, decisão do proprietário de 25/11/2026): o que o fechamento vai gravar, para a pergunta de
/// confirmação mostrar antes (contado, esperado e diferença), pela mesma leitura e o mesmo esperado do `fechar`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviaFechamento {
    pub contado: String,
    pub esperado: String,
    pub diferenca: String,
    pub diferenca_centavos: i64,
    /// As vendas de outro computador que ainda estão chegando e não contam no esperado (como no `Resumo`).
    pub chegando: i64,
    pub chegando_total: String,
}

pub fn previa_fechar(conn: &Connection, dispositivo: &str, contado: &str) -> Resultado<PreviaFechamento> {
    exigir_a_gaveta(conn, dispositivo)?;
    let sessao = sessao_aberta(conn, dispositivo)?.ok_or_else(|| Erro::validacao("O caixa já está fechado."))?;
    let contado = ler_contado(contado)?;
    let r = resumo(conn, &sessao.id)?;
    let diferenca = contado - r.esperado_dinheiro;
    Ok(PreviaFechamento {
        contado: numeros::escrever_dinheiro(contado),
        esperado: r.esperado,
        diferenca: numeros::escrever_dinheiro(diferenca),
        diferenca_centavos: diferenca,
        chegando: r.chegando,
        chegando_total: r.chegando_total,
    })
}

pub fn fechar(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    contado: &str,
    observacoes: &str,
) -> Resultado<String> {
    exigir_a_gaveta(conn, dispositivo)?;
    let sessao = sessao_aberta(conn, dispositivo)?.ok_or_else(|| Erro::validacao("O caixa já está fechado."))?;
    let contado = ler_contado(contado)?;
    let r = resumo(conn, &sessao.id)?;
    let observacoes = observacoes.trim().chars().take(500).collect::<String>();
    conn.execute(
        "UPDATE caixa_sessao SET fechado_em = ?2, fechado_por = ?3, contado = ?4, esperado = ?5, observacoes = ?6,
             repasses_desfeitos_em_aberto = (SELECT json_group_array(id) FROM repasse_desfeito
                                              WHERE aguarda_fechamento=?1)
           WHERE id = ?1",
        params![sessao.id, tempo::agora(), usuario_id, contado, r.esperado_dinheiro, observacoes],
    )?;
    // D-T076-P3: guarda as vendas que já estavam aqui (e a marca de que fechou aqui, `venda_id` vazio): a que chegar
    // depois (vendida em outro computador antes de a troca de dados trazê-la) aparece como "chegou depois". A que está pela
    // metade ainda não chegou.
    conn.execute("INSERT OR IGNORE INTO caixa_fechamento_venda (sessao_id, venda_id) VALUES (?1, '')", [&sessao.id])?;
    conn.execute(
        &format!(
            "INSERT OR IGNORE INTO caixa_fechamento_venda (sessao_id, venda_id)
             SELECT ?1, v.id FROM venda v WHERE v.sessao_id = ?1 AND {}",
            chegou_inteira()
        ),
        [&sessao.id],
    )?;
    // 016 T097 (análise 37, achado 7): os recebimentos do crediário que já estavam aqui também (o id do recebimento
    // vai na mesma coluna: os ids são únicos entre as tabelas). O que chegar depois fica "chegou depois", como a venda.
    conn.execute(
        "INSERT OR IGNORE INTO caixa_fechamento_venda (sessao_id, venda_id)
         SELECT ?1, id FROM recebimento WHERE sessao_id = ?1",
        [&sessao.id],
    )?;
    let diferenca = contado - r.esperado_dinheiro;
    let mut detalhes = vec![
        format!("Esperado em dinheiro: {}", r.esperado),
        format!("Contado: {}", numeros::escrever_dinheiro(contado)),
        format!("Diferença: {}", numeros::escrever_dinheiro(diferenca)),
    ];
    if r.chegando > 0 {
        // O fechamento fica gravado sem elas: o histórico diz por quê.
        detalhes.push(format!(
            "Ainda chegando de outro computador, fora do esperado: {} {} (R$ {})",
            r.chegando,
            if r.chegando == 1 { "venda" } else { "vendas" },
            r.chegando_total
        ));
    }
    auditoria::registrar(conn, dispositivo, Some(usuario_id), "caixa.fechar", "caixa", &sessao.id, &detalhes)?;
    Ok(sessao.id)
}

/// A sessão de caixa `sessao_id` já foi fechada? (Sem sessão: não.)
pub fn sessao_fechada(conn: &Connection, sessao_id: Option<&str>) -> Resultado<bool> {
    let Some(id) = sessao_id else { return Ok(false) };
    Ok(conn
        .query_row("SELECT fechado_em IS NOT NULL FROM caixa_sessao WHERE id = ?1", [id], |l| l.get(0))
        .optional()?
        .unwrap_or(false))
}

/// D-14 e R14 (R-02, DP-16, decisão do proprietário de 25/11/2026): a gaveta (sessão) de uma operação, vista deste
/// computador, é "de fora" quando já foi fechada ou quando está aberta em OUTRO computador. Uma operação feita aqui
/// (cancelar a venda, estornar o recebimento, desfazer a devolução) nunca muda essa sessão: ela continua contando a
/// operação como estava, e o dinheiro fica na gaveta aberta deste computador ou no Caixa geral
/// (`compensar_caixa_fechado`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeFora {
    Fechada,
    /// Aberta em outro computador (o nome do caixa de lá).
    OutroComputador(String),
}

impl DeFora {
    /// Para a descrição do movimento: "caixa já fechado" ou "caixa aberto em outro computador: Caixa 2".
    pub fn na_descricao(&self) -> String {
        match self {
            DeFora::Fechada => "caixa já fechado".into(),
            DeFora::OutroComputador(nome) => format!("caixa aberto em outro computador: {nome}"),
        }
    }

    /// Para o histórico: "O caixa da venda já estava fechado (o fechamento não muda)" ou "O caixa da venda está
    /// aberto em outro computador (Caixa 2); a gaveta de lá não muda".
    pub fn no_registro(&self, de_que: &str) -> String {
        match self {
            DeFora::Fechada => format!("O caixa {de_que} já estava fechado (o fechamento não muda)"),
            DeFora::OutroComputador(nome) => {
                format!("O caixa {de_que} está aberto em outro computador ({nome}); a gaveta de lá não muda")
            }
        }
    }
}

/// Veja `DeFora`. Nada: sem sessão, ou a sessão aberta deste computador (como sempre).
/// M1 da revisão R2: a sessão que ainda não chegou pela troca de dados (a operação chegou antes dela) só pode ser de
/// outro computador (a deste sempre existe aqui): vale como aberta em outro computador.
pub fn sessao_de_fora(conn: &Connection, dispositivo: &str, sessao_id: Option<&str>) -> Resultado<Option<DeFora>> {
    let Some(id) = sessao_id else { return Ok(None) };
    let s: Option<(String, String, bool)> = conn
        .query_row(
            "SELECT dispositivo, caixa_nome, fechado_em IS NOT NULL FROM caixa_sessao WHERE id = ?1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?;
    Ok(match s {
        None => Some(DeFora::OutroComputador("outro caixa".into())),
        Some((_, _, true)) => Some(DeFora::Fechada),
        // 016 T076: o caixa da loja toda, aberto na gaveta, é o caixa deste computador também (sem caixa próprio
        // ainda aberto): a operação muda o caixa da loja, como na gaveta. O dinheiro, esse, só sai na gaveta
        // (`exigir_gaveta_para_dinheiro`, chamado por quem desfaz).
        Some((d, _, false))
            if fora_da_gaveta(conn, dispositivo)?.as_deref() == Some(d.as_str())
                && sessao_aberta(conn, dispositivo)?.is_none() =>
        {
            None
        }
        Some((d, nome, false)) if d != dispositivo => Some(DeFora::OutroComputador(nome)),
        Some(_) => None,
    })
}

/// D-14: dinheiro que sai (`valor` negativo) ou volta (positivo) por causa de
/// uma operação feita depois de o caixa dela ter sido fechado (venda
/// cancelada, recebimento estornado, devolução desfeita). O caixa fechado não
/// muda: o dinheiro fica na gaveta aberta deste computador ou, sem caixa
/// aberto, no Caixa geral, ligado à operação de origem (`origem_tipo`,
/// `origem_id`). Uma operação nunca ganha dois movimentos. Devolve onde ficou
/// (para a auditoria), ou nada se não havia dinheiro.
pub fn compensar_caixa_fechado(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    valor: i64,
    origem_tipo: &str,
    origem_id: &str,
    descricao: &str,
) -> Resultado<Option<String>> {
    if valor == 0 {
        return Ok(None);
    }
    if valor < 0 {
        exigir_gaveta_para_dinheiro(conn, dispositivo, "devolva o dinheiro por lá.")?;
    }
    let ja: bool = conn
        .query_row(
            "SELECT 1 FROM caixa_movimento WHERE origem_id = ?1 AND origem_tipo = ?2
             UNION ALL SELECT 1 FROM movimento_conta WHERE origem_id = ?1 AND origem_tipo = ?2 LIMIT 1",
            params![origem_id, origem_tipo],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);
    if ja {
        return Err(Erro::Interno(format!("o dinheiro de {origem_tipo} {origem_id} já foi registrado")));
    }
    let descricao: String = texto::limpar(descricao).chars().take(200).collect();
    let dinheiro = numeros::escrever_dinheiro(valor.abs());
    if let Some(s) = sessao_aberta(conn, dispositivo)? {
        let tipo = if valor < 0 { "sangria" } else { "suprimento" };
        movimentar_de(conn, dispositivo, usuario_id, tipo, &dinheiro, &descricao, None, Some((origem_tipo, origem_id)))
            .map_err(|e| match e {
                Erro::Validacao { mensagem, .. } if valor < 0 => Erro::validacao(format!(
                    "{mensagem} Não dá para devolver R$ {dinheiro} ao cliente por esta gaveta."
                )),
                outro => outro,
            })?;
        let o_que = if valor < 0 { "saiu da gaveta" } else { "entrou na gaveta" };
        return Ok(Some(format!("R$ {dinheiro} {o_que} do {}", s.caixa_nome)));
    }
    conn.execute(
        "INSERT INTO movimento_conta (id, conta_id, data, valor, tipo, descricao, origem_id, origem_tipo, usuario_id,
                                      criado_em, dispositivo)
         VALUES (?1, 'caixa-geral', ?2, ?3, 'caixa_fechado', ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            tempo::novo_id(),
            crate::fiscal::hoje(conn)?,
            valor,
            descricao,
            origem_id,
            origem_tipo,
            usuario_id,
            tempo::agora(),
            dispositivo
        ],
    )?;
    let o_que = if valor < 0 { "saiu do" } else { "entrou no" };
    let texto = format!("R$ {dinheiro} {o_que} Caixa geral (nenhum caixa aberto neste computador)");
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "caixa.caixa_fechado",
        "conta_loja",
        "caixa-geral",
        &[format!("{texto} · {descricao}")],
    )?;
    Ok(Some(texto))
}

/// Últimos caixas deste computador.
pub fn historico(conn: &Connection, dispositivo: &str, limite: i64) -> Resultado<Vec<Sessao>> {
    let mut c = conn.prepare(
        "SELECT s.id, s.caixa_nome, s.aberto_em, COALESCE(u.nome, ''), s.valor_inicial, s.fechado_em
           FROM caixa_sessao s LEFT JOIN usuario u ON u.id = s.aberto_por
          WHERE s.dispositivo = ?1 ORDER BY s.aberto_em DESC LIMIT ?2",
    )?;
    let linhas = c.query_map(params![dispositivo, limite], ler_sessao)?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Só a tela de Caixa pede o histórico inteiro. Os demais consumidores de caixa_estado
/// continuam lendo apenas as sessões recentes.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Fechamento {
    #[serde(flatten)]
    sessao: Sessao,
    fechado_por: String,
    contado: String,
    esperado: String,
    diferenca: String,
    diferenca_centavos: Option<i64>,
    observacoes: String,
}

fn fechamentos(conn: &Connection, dispositivo: &str) -> Resultado<Vec<Fechamento>> {
    let mut c = conn.prepare(
        "SELECT s.id, s.caixa_nome, s.aberto_em, COALESCE(u.nome, ''), s.valor_inicial, s.fechado_em,
                COALESCE(f.nome, ''), s.contado, s.esperado, COALESCE(s.observacoes, '')
           FROM caixa_sessao s LEFT JOIN usuario u ON u.id = s.aberto_por
           LEFT JOIN usuario f ON f.id = s.fechado_por
          WHERE s.dispositivo = ?1 AND s.fechado_em IS NOT NULL ORDER BY s.aberto_em DESC, s.id",
    )?;
    let mut lista = Vec::new();
    let mut linhas = c.query([dispositivo])?;
    while let Some(l) = linhas.next()? {
        let contado: Option<i64> = l.get(7)?;
        let esperado: Option<i64> = l.get(8)?;
        // Sem o esperado gravado, não atribuir uma diferença ao caixa antigo.
        let diferenca = match (contado, esperado) {
            (Some(a), Some(b)) => Some(a.checked_sub(b).ok_or_else(numeros::grande_demais)?),
            _ => None,
        };
        lista.push(Fechamento {
            sessao: ler_sessao(l)?,
            fechado_por: l.get(6)?,
            contado: contado.map(numeros::escrever_dinheiro).unwrap_or_default(),
            esperado: esperado.map(numeros::escrever_dinheiro).unwrap_or_default(),
            diferenca: diferenca.map(numeros::escrever_dinheiro).unwrap_or_default(),
            diferenca_centavos: diferenca,
            observacoes: l.get(9)?,
        });
    }
    Ok(lista)
}

#[test]
fn historico_usa_so_a_conferencia_gravada_na_gaveta() {
    let b = crate::banco::Banco::em_memoria().unwrap();
    let (c, d) = (&b.conn, &b.dispositivo);
    let u = crate::usuarios::criar(c, d, "Ana", "1234", true).unwrap().id;
    abrir(c, d, &u, "Balcão", "40").unwrap();
    fechar(c, d, &u, "35", "Conferido").unwrap();
    abrir(c, d, &u, "Balcão", "50").unwrap();
    assert!(fechamentos(c, "outra").unwrap().is_empty());
    let h = fechamentos(c, d).unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].fechado_por, "Ana");
    assert_eq!(h[0].esperado, "40,00");
    assert_eq!(h[0].contado, "35,00");
    assert_eq!(h[0].diferenca_centavos, Some(-500));
    assert_eq!(h[0].observacoes, "Conferido");
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos do caixa (a gaveta deste computador) (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::despacho::{ler, marcar_feita, Classe, Comando, Id, Pedido};
    use crate::erro::{Erro, Resultado};
    use crate::{caixa, config};

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "caixa_estado", classe: Classe::Leitura, funcao: caixa_estado },
        Comando { nome: "caixa_abrir", classe: Classe::Caixa, funcao: caixa_abrir },
        Comando { nome: "caixa_movimentar", classe: Classe::Caixa, funcao: caixa_movimentar },
        Comando { nome: "caixa_fechar", classe: Classe::Caixa, funcao: caixa_fechar },
        Comando { nome: "caixa_fechar_previa", classe: Classe::Leitura, funcao: caixa_fechar_previa },
        Comando { nome: "caixa_resumo", classe: Classe::Leitura, funcao: caixa_resumo },
        Comando { nome: "formas_pagamento", classe: Classe::Leitura, funcao: formas_pagamento },
        // 016 T076 (D-T076): ligar, trocar ou desligar o caixa da loja toda, com a senha do gerente.
        Comando { nome: "caixa_loja_salvar", classe: Classe::Gerente("caixa_loja"), funcao: caixa_loja_salvar },
    ];

    fn caixa_estado(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let apenas = (!p.pode_ler("caixa_comissoes")?).then_some(p.usuario_id);
        let s = caixa::sessao_aberta(p.conn, p.disp)?;
        let resumo = match &s {
            Some(s) => Some(caixa::resumo_de(p.conn, &s.id, apenas)?),
            None => None,
        };
        // 016 T076: com o caixa da loja toda, fora da gaveta, a tela mostra o caixa da loja (aberto ou não) e o
        // histórico dele.
        let gaveta = caixa::gaveta_da_loja(p.conn)?;
        let sou_gaveta = gaveta.as_deref() == Some(p.disp);
        let outra = gaveta.as_deref().filter(|_| !sou_gaveta);
        let da_loja = outra.map(|g| caixa::sessao_aberta(p.conn, g)).transpose()?.flatten();
        let local = outra.unwrap_or(p.disp);
        let historico = if dados["historicoCompleto"] == true {
            json!(caixa::fechamentos(p.conn, local)?)
        } else {
            json!(caixa::historico(p.conn, local, 30)?)
        };
        let gaveta_json = match &gaveta {
            Some(g) => json!({ "dispositivo": g, "nome": caixa::nome_da_gaveta(p.conn, g)? }),
            None => Value::Null,
        };
        Ok(json!({
            "aberto": s.is_some(),
            "resumo": resumo,
            "caixa": config::nome_caixa(p.conn)?,
            "historico": historico,
            "lojaToda": gaveta.is_some(),
            "gaveta": gaveta_json,
            "souGaveta": sou_gaveta,
            "caixaDaLoja": da_loja,
            "computadores": caixa::computadores_para_gaveta(p.conn, p.disp)?,
        }))
    }

    // Repetir só diz "Nada mudou." (fica no `GRAVAM_TAMBEM`).
    fn caixa_loja_salvar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Gaveta = ler(dados)?;
        let tx = p.conn.transaction()?;
        let texto = caixa::salvar_gaveta(&tx, p.disp, p.usuario_id, &d.gaveta)?;
        tx.commit()?;
        Ok(json!({ "texto": texto }))
    }

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Gaveta {
        gaveta: String,
    }

    fn caixa_abrir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let nome = config::nome_caixa(p.conn)?;
        let tx = p.conn.transaction()?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "caixa_abrir", &dados)?;
        let d: Valor = ler(dados)?;
        caixa::abrir(&tx, p.disp, p.usuario_id, &nome, &d.valor)?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn caixa_movimentar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let tx = p.conn.transaction()?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "caixa_movimentar", &dados)?;
        let d: Valor = ler(dados)?;
        caixa::movimentar_com_conta(&tx, p.disp, p.usuario_id, &d.tipo, &d.valor, &d.motivo, Some(&d.conta))?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn caixa_fechar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Valor = ler(dados)?;
        let apenas = (!p.pode_ler("caixa_comissoes")?).then_some(p.usuario_id);
        let tx = p.conn.transaction()?;
        let id = caixa::fechar(&tx, p.disp, p.usuario_id, &d.valor, &d.motivo)?;
        // Uma venda pode chegar durante a confirmação. Até o commit, a recusa desfaz todo o fechamento.
        let resumo = caixa::resumo_de(&tx, &id, apenas)?;
        if d.sessao_conferida.is_some_and(|s| s != id) {
            return Err(Erro::campo("sessaoConferida", "O caixa mudou. Reabra a tela e confira a contagem."));
        }
        if d.esperado_conferido.is_some_and(|v| v != resumo.esperado) {
            return Err(Erro::campo("esperadoConferido", "O valor esperado mudou. Confira a gaveta antes de fechar."));
        }
        let resposta = json!(resumo);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    // R8: a prévia do fechamento (só lê), para a pergunta de confirmação.
    fn caixa_fechar_previa(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Valor = ler(dados)?;
        Ok(json!(caixa::previa_fechar(p.conn, p.disp, &d.valor)?))
    }

    fn caixa_resumo(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        let apenas = (!p.pode_ler("caixa_comissoes")?).then_some(p.usuario_id);
        Ok(json!(caixa::resumo_de(p.conn, &d.id, apenas)?))
    }

    // O vale-troca aparece à parte no Receber (só quando há vale).
    fn formas_pagamento(_p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        Ok(json!(caixa::FORMAS
            .iter()
            .filter(|(f, ..)| *f != "vale")
            .map(|(f, n, ok)| json!({ "forma": f, "nome": n, "disponivel": ok }))
            .collect::<Vec<_>>()))
    }

    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct Valor {
        tipo: String,
        valor: String,
        motivo: String,
        conta: String,
        sessao_conferida: Option<String>,
        esperado_conferido: Option<String>,
    }
}
