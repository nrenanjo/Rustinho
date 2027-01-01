//! Cheques recebidos (na venda ou no crediário).
//!
//! O cheque fica "em carteira" até ser depositado numa conta da loja,
//! repassado (para um fornecedor, por exemplo) ou devolvido pelo banco.
//! Cheque devolvido pode virar dívida do cliente no Receber.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::crediario::{self, LancamentoEntrada};
use crate::erro::{Erro, Resultado};
use crate::tempo::{dias_entre, iso, ler_iso, mais_meses};
use crate::{auditoria, fiscal, numeros, tempo, texto};

mod conferencia;
use crate::dados::baixas::{self, movimento};

/// Máximo de cheques de uma vez.
pub const MAX_CHEQUES: i64 = 12;

/// Os cheques que vêm junto de uma venda ou recebimento.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChequesEntrada {
    /// Quantos cheques (vazio = 1).
    pub quantidade: i64,
    /// Bom para do 1º (vazio = hoje). Os outros, um mês depois do outro.
    pub primeiro_bom_para: String,
    pub banco: String,
    /// Número do 1º cheque; os seguintes vão em sequência.
    pub numero: String,
    /// Quem assinou (vazio = o cliente).
    pub emitente: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChequePrevia {
    pub numero: String,
    pub bom_para: String,
    pub valor: String,
    #[serde(skip)]
    pub v_bom_para: String,
    #[serde(skip)]
    pub v_valor: i64,
}

/// Próximo número de cheque: "000123" → "000124" (mantém os zeros).
fn seguinte(numero: &str, passos: i64) -> String {
    if passos == 0 || numero.is_empty() || !numero.chars().all(|c| c.is_ascii_digit()) {
        return numero.to_string();
    }
    match numero.parse::<u128>() {
        Ok(n) => format!("{:0largura$}", n + passos as u128, largura = numero.len()),
        Err(_) => numero.to_string(),
    }
}

/// Divide o valor nos cheques. Erro com o campo, para a tela destacar.
pub fn previa(conn: &Connection, valor: i64, e: &ChequesEntrada) -> Resultado<Vec<ChequePrevia>> {
    let n = if e.quantidade <= 0 { 1 } else { e.quantidade };
    if n > MAX_CHEQUES {
        return Err(Erro::campo("chequeQuantidade", format!("Use no máximo {MAX_CHEQUES} cheques.")));
    }
    if valor <= 0 {
        return Ok(vec![]);
    }
    if valor < n {
        return Err(Erro::campo("chequeQuantidade", "Use menos cheques. Cada um precisa ter pelo menos um centavo."));
    }
    let hoje = fiscal::hoje(conn)?;
    let primeiro = fiscal::ler_data(&e.primeiro_bom_para).map_err(|m| Erro::campo("chequeBomPara", m))?.unwrap_or(hoje);
    let inicio = ler_iso(&primeiro)?;
    let numero: String = texto::limpar(&e.numero).chars().filter(|c| !c.is_whitespace()).take(20).collect();
    Ok(tempo::parcelar(inicio, inicio.day(), valor, n)
        .into_iter()
        .enumerate()
        .map(|(i, (data, v))| ChequePrevia {
            numero: seguinte(&numero, i as i64),
            bom_para: fiscal::data_br(&data),
            valor: numeros::escrever_dinheiro(v),
            v_bom_para: data,
            v_valor: v,
        })
        .collect())
}

/// Confere os dados antes de gravar (número é obrigatório).
pub fn conferir(e: &ChequesEntrada) -> Resultado<()> {
    if texto::limpar(&e.numero).is_empty() {
        return Err(Erro::campo("chequeNumero", "Digite o número do cheque."));
    }
    Ok(())
}

/// Grava os cheques de uma venda ou recebimento.
#[allow(clippy::too_many_arguments)]
pub fn criar(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    cliente_id: Option<&str>,
    venda_id: Option<&str>,
    recebimento_id: Option<&str>,
    valor: i64,
    e: &ChequesEntrada,
) -> Resultado<usize> {
    conferir(e)?;
    let lista = previa(conn, valor, e)?;
    let mut emitente: String = texto::limpar(&e.emitente).chars().take(80).collect();
    if emitente.is_empty() {
        if let Some(c) = cliente_id {
            emitente = conn
                .query_row("SELECT nome FROM pessoa WHERE id = ?1", [c], |l| l.get(0))
                .optional()?
                .unwrap_or_default();
        }
    }
    let banco: String = texto::limpar(&e.banco).chars().take(40).collect();
    let agora = tempo::agora();
    for c in &lista {
        conn.execute(
            "INSERT INTO cheque (id, cliente_id, emitente, banco, numero, valor, bom_para, venda_id, recebimento_id,
                                 criado_em, criado_por, dispositivo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                tempo::novo_id(),
                cliente_id,
                emitente,
                banco,
                c.numero,
                c.v_valor,
                c.v_bom_para,
                venda_id,
                recebimento_id,
                agora,
                usuario_id,
                dispositivo
            ],
        )?;
    }
    Ok(lista.len())
}

/// Cancela os cheques de uma venda ou recebimento desfeito. Se algum já
/// saiu da carteira (depositado, repassado), não deixa.
pub fn cancelar_de(conn: &Connection, usuario_id: &str, coluna: &str, id: &str) -> Resultado<()> {
    debug_assert!(coluna == "venda_id" || coluna == "recebimento_id");
    let fora: Option<(String, String)> = conn
        .query_row(
            &format!("SELECT numero, situacao FROM cheque WHERE {coluna} = ?1 AND situacao NOT IN ('carteira', 'cancelado') LIMIT 1"),
            [id],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )
        .optional()?;
    if let Some((numero, situacao)) = fora {
        if situacao == "entregue" {
            return Err(Erro::validacao(format!(
                "O cheque nº {numero} já voltou ao cliente. Desfaça a devolução das peças antes."
            )));
        }
        return Err(Erro::validacao(format!(
            "O cheque nº {numero} já foi {}. Desfaça isso no Financeiro (Cheques) antes.",
            nome_situacao(&situacao).to_lowercase()
        )));
    }
    let mut cheques = conn.prepare(&format!("SELECT id FROM cheque WHERE {coluna}=?1 AND situacao='carteira'"))?;
    for cheque in cheques.query_map([id], |l| l.get::<_, String>(0))? {
        conferencia::exigir_escolha(conn, &cheque?)?;
    }
    conn.execute(
        &format!("UPDATE cheque SET situacao = 'cancelado', situacao_em = ?2, situacao_por = ?3 WHERE {coluna} = ?1 AND situacao = 'carteira'"),
        params![id, tempo::agora(), usuario_id],
    )?;
    Ok(())
}

pub fn nome_situacao(s: &str) -> &'static str {
    match s {
        "carteira" => "Em carteira",
        "depositado" => "Depositado",
        "devolvido" => "Devolvido",
        "repassado" => "Repassado",
        "entregue" => "Entregue ao cliente",
        "cancelado" => "Cancelado",
        _ => "",
    }
}

// ---------------------------------------------------------------------------
// Lista.
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cheque {
    pub id: String,
    pub cliente: String,
    pub cliente_id: String,
    pub emitente: String,
    pub banco: String,
    pub numero: String,
    pub valor: String,
    pub bom_para: String,
    pub situacao: String,
    pub nome_situacao: String,
    /// Em carteira e já pode depositar.
    pub pode_depositar: bool,
    /// Em carteira e passou do "bom para" há mais de 5 dias.
    pub atrasado: bool,
    pub dias_para: i64,
    pub conta: String,
    pub situacao_em: String,
    pub observacoes: String,
    pub venda_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Painel {
    pub em_carteira: String,
    pub quantos_em_carteira: i64,
    pub bons_ate_hoje: String,
    pub proximos_30_dias: String,
    pub devolvidos: String,
    pub cheques: Vec<Cheque>,
}

/// Cheques: "carteira" (padrão, por bom para) ou "todos" (mais novos antes).
pub fn painel(conn: &Connection, busca: &str, quais: &str) -> Resultado<Painel> {
    painel_com_acesso(conn, busca, quais, true)
}

fn painel_com_acesso(conn: &Connection, busca: &str, quais: &str, revelar_numero: bool) -> Resultado<Painel> {
    let hoje = fiscal::hoje(conn)?;
    let mes = iso(mais_meses(ler_iso(&hoje)?, 1, ler_iso(&hoje)?.day()));
    let (carteira, quantos, ate_hoje, prox, devolvidos): (i64, i64, i64, i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN situacao = 'carteira' THEN valor END), 0),
                COUNT(CASE WHEN situacao = 'carteira' THEN 1 END),
                COALESCE(SUM(CASE WHEN situacao = 'carteira' AND bom_para <= ?1 THEN valor END), 0),
                COALESCE(SUM(CASE WHEN situacao = 'carteira' AND bom_para > ?1 AND bom_para <= ?2 THEN valor END), 0),
                COALESCE(SUM(CASE WHEN situacao = 'devolvido' THEN valor END), 0)
           FROM cheque",
        params![hoje, mes],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
    )?;
    let filtro = texto::palavras_json(busca);
    let (onde, ordem) = match quais {
        "todos" => ("ch.situacao <> 'cancelado'", "ch.criado_em DESC"),
        _ => ("ch.situacao = 'carteira'", "ch.bom_para, ch.numero"),
    };
    let sql = format!(
        "SELECT ch.id, COALESCE(p.nome, ''), COALESCE(ch.cliente_id, ''), ch.emitente, ch.banco, ch.numero, ch.valor,
                ch.bom_para, ch.situacao, COALESCE(l.nome, ''), COALESCE(ch.situacao_em, ''), ch.observacoes,
                COALESCE(ch.venda_id, '')
           FROM cheque ch
           LEFT JOIN pessoa p ON p.id = ch.cliente_id
           LEFT JOIN conta_loja l ON l.id = ch.conta_loja_id
          WHERE {onde}
            AND NOT EXISTS (SELECT 1 FROM json_each(?1) AS t WHERE instr(normalizar(
                ch.emitente || ' ' || COALESCE(p.nome, '') || ' ' ||
                CASE WHEN ?2 THEN ch.numero ELSE '' END || ' ' || ch.banco),t.value)=0)
          ORDER BY {ordem} LIMIT 500"
    );
    let mut c = conn.prepare(&sql)?;
    let linhas = c.query_map(params![filtro, revelar_numero], |l| {
        Ok((
            l.get::<_, String>(0)?,
            l.get::<_, String>(1)?,
            l.get::<_, String>(2)?,
            l.get::<_, String>(3)?,
            l.get::<_, String>(4)?,
            l.get::<_, String>(5)?,
            l.get::<_, i64>(6)?,
            l.get::<_, String>(7)?,
            l.get::<_, String>(8)?,
            l.get::<_, String>(9)?,
            l.get::<_, String>(10)?,
            l.get::<_, String>(11)?,
            l.get::<_, String>(12)?,
        ))
    })?;
    let mut cheques = Vec::new();
    for linha in linhas {
        let (
            id,
            cliente,
            cliente_id,
            emitente,
            banco,
            numero,
            valor,
            bom_para,
            situacao,
            conta,
            situacao_em,
            observacoes,
            venda_id,
        ) = linha?;
        let dias = dias_entre(&hoje, &bom_para);
        let quando = if situacao_em.is_empty() { String::new() } else { fiscal::data_local_br(conn, &situacao_em)? };
        cheques.push(Cheque {
            id,
            cliente,
            cliente_id,
            emitente,
            banco,
            numero,
            valor: numeros::escrever_dinheiro(valor),
            bom_para: fiscal::data_br(&bom_para),
            nome_situacao: nome_situacao(&situacao).into(),
            pode_depositar: situacao == "carteira" && dias <= 0,
            atrasado: situacao == "carteira" && dias < -5,
            situacao,
            dias_para: dias,
            conta,
            situacao_em: quando,
            observacoes,
            venda_id,
        });
    }
    Ok(Painel {
        em_carteira: numeros::escrever_dinheiro(carteira),
        quantos_em_carteira: quantos,
        bons_ate_hoje: numeros::escrever_dinheiro(ate_hoje),
        proximos_30_dias: numeros::escrever_dinheiro(prox),
        devolvidos: numeros::escrever_dinheiro(devolvidos),
        cheques,
    })
}

// ---------------------------------------------------------------------------
// Depositar, repassar, devolver, desfazer.
// ---------------------------------------------------------------------------

struct Dados {
    numero: String,
    valor: i64,
    situacao: String,
    cliente_id: Option<String>,
    conta_loja_id: Option<String>,
}

fn dados(conn: &Connection, id: &str) -> Resultado<Dados> {
    conn.query_row("SELECT numero, valor, situacao, cliente_id, conta_loja_id FROM cheque WHERE id = ?1", [id], |l| {
        Ok(Dados {
            numero: l.get(0)?,
            valor: l.get(1)?,
            situacao: l.get(2)?,
            cliente_id: l.get(3)?,
            conta_loja_id: l.get(4)?,
        })
    })
    .optional()?
    .ok_or_else(|| Erro::NaoEncontrado("Cheque".into()))
}

fn mudar(
    conn: &Connection,
    usuario_id: &str,
    id: &str,
    situacao: &str,
    conta: Option<&str>,
    observacoes: Option<&str>,
) -> Resultado<()> {
    conn.execute(
        "UPDATE cheque SET situacao = ?2, situacao_em = ?3, situacao_por = ?4, conta_loja_id = ?5,
                observacoes = COALESCE(?6, observacoes),
                retorno_carteira = CASE WHEN situacao='devolvido' THEN ?7
                    WHEN ?2='devolvido' AND retorno_carteira='' THEN id ELSE retorno_carteira END
          WHERE id = ?1",
        params![id, situacao, tempo::agora(), usuario_id, conta, observacoes, tempo::novo_id()],
    )?;
    Ok(())
}

/// O cheque de uma venda já cancelada em outro computador, que aqui ainda está em carteira: depositado ou repassado agora, a
/// loja ficaria com o dinheiro de uma venda que não vale mais.
const VENDA_CANCELADA: crate::sync::Desfeito = crate::sync::Desfeito {
    comando: crate::operacoes::CANCELAR_VENDA,
    fato: "A venda deste cheque foi cancelada",
    em_instantes: "Em instantes ele aparece cancelado aqui.",
    por_la: "Nos outros computadores ele já está cancelado: confira por lá.",
    aqui_tambem: "Cancele a venda aqui também, e o cheque sai da carteira.",
};

fn exigir_venda_valendo(conn: &Connection, cheque_id: &str) -> Resultado<()> {
    let venda: Option<String> =
        conn.query_row("SELECT venda_id FROM cheque WHERE id = ?1", [cheque_id], |l| l.get(0))?;
    venda.map_or(Ok(()), |venda| VENDA_CANCELADA.exigir(conn, &venda))
}

/// Deposita o cheque numa conta da loja (o valor entra nela).
pub fn depositar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, conta: &str) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "cheque", id)?;
    let d = dados(conn, id)?;
    if d.situacao != "carteira" {
        return Err(Erro::validacao("Só dá para depositar cheque em carteira."));
    }
    conferencia::exigir_escolha(conn, id)?;
    exigir_venda_valendo(conn, id)?;
    let ativa: Option<bool> =
        conn.query_row("SELECT ativo FROM conta_loja WHERE id = ?1", [conta], |l| l.get(0)).optional()?;
    if ativa != Some(true) {
        return Err(Erro::campo("conta", "Escolha em qual conta depositou."));
    }
    movimento(
        conn,
        dispositivo,
        usuario_id,
        conta,
        d.valor,
        "deposito_cheque",
        &format!("Depósito do cheque nº {}", d.numero),
        id,
    )?;
    mudar(conn, usuario_id, id, "depositado", Some(conta), None)?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "cheque.depositar",
        "cheque",
        id,
        &[format!("Cheque nº {} · R$ {}", d.numero, numeros::escrever_dinheiro(d.valor))],
    )?;
    Ok(())
}

/// Repassa o cheque (para um fornecedor, por exemplo).
pub fn repassar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, para_quem: &str) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "cheque", id)?;
    let d = dados(conn, id)?;
    if d.situacao != "carteira" {
        return Err(Erro::validacao("Só dá para repassar cheque em carteira."));
    }
    conferencia::exigir_escolha(conn, id)?;
    exigir_venda_valendo(conn, id)?;
    let para_quem = texto::limpar(para_quem);
    if para_quem.is_empty() {
        return Err(Erro::campo("motivo", "Diga para quem foi o cheque."));
    }
    let sessao = crate::caixa::sessao_para_receber(conn, dispositivo)?.map(|s| s.id);
    let uso = tempo::novo_id();
    conn.execute(
        "UPDATE cheque SET situacao='repassado',situacao_em=?2,situacao_por=?3,conta_loja_id=NULL,
                observacoes=?4,sessao_repasse=?5,caixa_repasse=?6,uso_repasse=?7 WHERE id=?1",
        params![id, tempo::agora(), usuario_id, format!("Repassado para {para_quem}"), sessao, dispositivo, uso],
    )?;
    crate::dados::baixas::registrar_repasse(conn, id)?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "cheque.repassar",
        "cheque",
        id,
        &[format!("Cheque nº {} para {para_quem}", d.numero)],
    )?;
    Ok(())
}

fn conferir_conta_do_cheque(conn: &Connection, id: &str) -> Resultado<()> {
    let inativa: Option<String> =
        conn.query_row("SELECT nome FROM conta_loja WHERE id=?1 AND ativo=0", [id], |l| l.get(0)).optional()?;
    if let Some(nome) = inativa {
        return Err(Erro::validacao(format!("Reative a conta {nome} antes de movimentar o cheque.")));
    }
    Ok(())
}

/// O banco devolveu o cheque. Se tinha sido depositado, o valor sai da
/// conta. Se `divida`, vira dívida do cliente no Receber (vence hoje).
pub fn devolver(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    id: &str,
    motivo: &str,
    divida: bool,
) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "cheque", id)?;
    let d = dados(conn, id)?;
    if d.situacao != "carteira" && d.situacao != "depositado" {
        return Err(Erro::validacao("Este cheque não está em carteira nem depositado."));
    }
    conferencia::exigir_escolha(conn, id)?;
    exigir_venda_valendo(conn, id)?;
    let motivo = texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga o motivo (ex.: sem fundos)."));
    }
    if d.situacao == "depositado" {
        if let Some(conta) = &d.conta_loja_id {
            conferir_conta_do_cheque(conn, conta)?;
            movimento(
                conn,
                dispositivo,
                usuario_id,
                conta,
                -d.valor,
                "cheque_devolvido",
                &format!("Cheque nº {} devolvido · {motivo}", d.numero),
                id,
            )?;
        }
    }
    if divida {
        let cliente = d
            .cliente_id
            .clone()
            .ok_or_else(|| Erro::validacao("O cheque não tem cliente; não dá para lançar como dívida."))?;
        // O mesmo cheque em dois caixas gera a mesma dívida. Desfazer abre um novo ciclo.
        let ciclo: String =
            conn.query_row("SELECT COALESCE(NULLIF(retorno_carteira,''),id) FROM cheque WHERE id=?1", [id], |l| {
                l.get(0)
            })?;
        crediario::lancar_com_id(
            conn,
            dispositivo,
            usuario_id,
            &LancamentoEntrada {
                cliente_id: cliente,
                descricao: format!("Cheque nº {} devolvido", d.numero),
                valor: numeros::escrever_dinheiro(d.valor),
                parcelas: 1,
                primeiro_vencimento: fiscal::data_br(&fiscal::hoje(conn)?),
            },
            Some(&format!("cheque:{id}:{ciclo}")),
        )?;
    }
    mudar(conn, usuario_id, id, "devolvido", d.conta_loja_id.as_deref(), Some(&format!("Devolvido: {motivo}")))?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "cheque.devolver",
        "cheque",
        id,
        &[format!("Cheque nº {} · {motivo}", d.numero)],
    )?;
    Ok(())
}

/// O cheque está devolvido? (R19: desfazer a devolução é sempre do gerente; o comando confere antes.)
pub fn devolvido(conn: &Connection, id: &str) -> Resultado<bool> {
    Ok(dados(conn, id)?.situacao == "devolvido")
}

// O fechamento registra os estornos que a gaveta conhecia naquele momento.
// O repasse que não prevaleceu na troca pode ter vindo de outra gaveta.
fn registrar_estorno_simples(
    c: &Connection,
    id: &str,
    origem: &str,
    quando: &str,
    sessao: Option<&str>,
    agora: &str,
    escolha: Option<&str>,
) -> Resultado<()> {
    c.execute(
        "INSERT INTO repasse_desfeito(id,cheque_id,valor,repassado_em,desfeito_em,aguarda_fechamento,escolha_deposito_id)
         SELECT id || ':' || retorno_carteira || ':' || ?2,id,valor,?3,?5,
                CASE WHEN date(?3,'localtime') = date(?5,'localtime') THEN ?4 END,?6
           FROM cheque WHERE id=?1 AND (date(?3,'localtime') < date(?5,'localtime') OR ?4 IS NOT NULL)",
        params![id, origem, quando, sessao, agora, escolha],
    )?;
    Ok(())
}

/// Volta para a carteira (depositou ou repassou por engano). Num cheque devolvido, desfaz a devolução (R19).
pub fn desfazer(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "cheque", id)?;
    conferencia::exigir_escolha(conn, id)?;
    let d = dados(conn, id)?;
    if matches!(d.situacao.as_str(), "depositado" | "devolvido") {
        if let Some(conta) = &d.conta_loja_id {
            conferir_conta_do_cheque(conn, conta)?;
        }
    }
    let agora = tempo::agora();
    match d.situacao.as_str() {
        "devolvido" => return desfazer_devolucao(conn, dispositivo, usuario_id, id, &d),
        "depositado" => {
            crate::dados::baixas::estornar_deposito(conn, id, usuario_id)?;
        }
        "repassado" => {
            crate::pagar::desfazer_repasse(conn, dispositivo, usuario_id, id)?;
            let simples: Option<(String, String, Option<String>)> = conn
                .query_row(
                    "SELECT COALESCE(caixa_repasse,dispositivo),situacao_em,sessao_repasse FROM cheque
                 WHERE id=?1 AND repasse_id IS NULL AND situacao_em IS NOT NULL",
                    [id],
                    |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
                )
                .optional()?;
            if let Some((origem, quando, sessao)) = simples {
                registrar_estorno_simples(conn, id, &origem, &quando, sessao.as_deref(), &agora, None)?;
            }
            crate::dados::baixas::estornar_repasse(conn, id, &agora)?;
        }
        _ => return Err(Erro::validacao("Só dá para desfazer depósito, repasse ou devolução.")),
    }
    conn.execute(
        "UPDATE cheque SET situacao = 'carteira', situacao_em = ?2, situacao_por = ?3, conta_loja_id = NULL, observacoes = '',
            repasse_id=NULL,fornecedor_repasse=NULL,valor_aplicado=0,retorno_carteira=?4,sessao_repasse=NULL,caixa_repasse=NULL,uso_repasse=NULL
          WHERE id = ?1",
        params![id, agora, usuario_id, tempo::novo_id()],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "cheque.desfazer",
        "cheque",
        id,
        &[format!("Cheque nº {} voltou para a carteira", d.numero)],
    )?;
    Ok(())
}

/// R19 (DP-18, decisão do proprietário de 25/11/2026: só o gerente desfaz a devolução de um cheque, com registro; a
/// permissão é conferida no comando). Desfaz o que a devolução fez:
/// - a saída da conta (`cheque_devolvido`), se o cheque estava depositado: o movimento é estornado;
/// - só a dívida deste ciclo, se não recebeu nenhum pagamento. Data e descrição servem para avisar
///   sobre cheques iguais ou antigos, nunca para cancelar um lançamento feito à mão;
/// - a situação: volta a "depositado" (na mesma conta) ou a "carteira".
fn desfazer_devolucao(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, d: &Dados) -> Resultado<()> {
    let descricao = format!("Cheque nº {} devolvido", d.numero);
    let divida: Option<(String, i64)> = conn
        .query_row(
            "SELECT s.id,s.pago FROM cheque ch JOIN conta_receber_saldo s
            ON s.id='cheque:'||ch.id||':'||ch.retorno_carteira||':1'
          WHERE ch.id=?1 AND s.cliente_id=ch.cliente_id AND s.cancelado_em IS NULL",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )
        .optional()?;
    let gemeos: i64 = conn.query_row(
        "SELECT COUNT(*) FROM cheque o, cheque ch
          WHERE ch.id = ?1 AND o.id <> ch.id AND o.situacao = 'devolvido' AND o.cliente_id IS ch.cliente_id
            AND o.numero = ch.numero AND o.valor = ch.valor
            AND ABS(julianday(o.situacao_em) - julianday(ch.situacao_em)) * 86400 <= 2",
        [id],
        |l| l.get(0),
    )?;
    let (antigo, parecida): (bool, bool) = conn.query_row(
        "SELECT ch.retorno_carteira='', EXISTS(
            SELECT 1 FROM conta_receber s WHERE s.cliente_id=ch.cliente_id AND s.venda_id IS NULL
              AND s.cancelado_em IS NULL AND s.descricao=?2 AND s.valor=ch.valor
              AND ABS(julianday(s.criado_em)-julianday(ch.situacao_em))*86400<=2)
           FROM cheque ch WHERE ch.id=?1",
        params![id, descricao],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?;
    if gemeos > 0 && (parecida || divida.is_some()) {
        return Err(Erro::validacao(format!(
            "Há outro cheque nº {} de R$ {} do mesmo cliente devolvido no mesmo instante: o Rustinho não sabe qual \
             dívida do Receber é deste. Nada foi feito. Cancele no Receber a dívida destes cheques (\"Cheque nº {} \
             devolvido\") e desfaça de novo.",
            d.numero,
            numeros::escrever_dinheiro(d.valor),
            d.numero
        )));
    }
    if antigo && parecida {
        return Err(Erro::validacao("Confira a dívida deste cheque antigo no Receber antes de desfazer a devolução."));
    }
    if let Some((_, pago)) = &divida {
        if *pago > 0 {
            return Err(Erro::validacao(format!(
                "A dívida do cheque nº {} no Receber já tem pagamento. Estorne o recebimento antes de desfazer a devolução.",
                d.numero
            )));
        }
    }
    let estornados = crate::dados::baixas::estornar_devolucao(conn, id, usuario_id)?;
    let mut detalhes = vec![format!("Devolução do cheque nº {} desfeita", d.numero)];
    if let Some((conta, _)) = &divida {
        crediario::cancelar_conta(
            conn,
            dispositivo,
            usuario_id,
            conta,
            &format!("Devolução do cheque nº {} desfeita", d.numero),
        )?;
        detalhes.push(format!("A dívida de R$ {} no Receber foi cancelada", numeros::escrever_dinheiro(d.valor)));
    }
    if estornados > 0 {
        detalhes.push(format!("Os R$ {} voltaram para a conta", numeros::escrever_dinheiro(d.valor)));
    }
    let volta = if d.conta_loja_id.is_some() { "depositado" } else { "carteira" };
    mudar(conn, usuario_id, id, volta, d.conta_loja_id.as_deref(), Some(""))?;
    auditoria::registrar(conn, dispositivo, Some(usuario_id), "cheque.desfazer_devolucao", "cheque", id, &detalhes)?;
    Ok(())
}

/// Cheques em carteira bons até hoje: (quantos, valor).
pub fn do_dia(conn: &Connection) -> Resultado<(i64, i64)> {
    let hoje = fiscal::hoje(conn)?;
    Ok(conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(valor), 0) FROM cheque WHERE situacao = 'carteira' AND bom_para <= ?1",
        [hoje],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?)
}

// Cálculo dos cheques de uma venda ou recebimento (veio de `vendas` na etapa 4
// da modularização: o crediário também calcula e não precisa depender da venda).

/// O que vai em cheque nesta venda (ou recebimento).
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChequesCalculo {
    pub valor: String,
    pub cheques: Vec<ChequePrevia>,
    pub erro: String,
    pub campo: String,
    #[serde(skip)]
    pub v_valor: i64,
}

pub fn calcular_cheques(conn: &Connection, valor: i64, e: &ChequesEntrada) -> Resultado<ChequesCalculo> {
    let mut c = ChequesCalculo { valor: numeros::escrever_dinheiro(valor), v_valor: valor, ..Default::default() };
    if valor == 0 {
        return Ok(c);
    }
    match previa(conn, valor, e).and_then(|l| conferir(e).map(|_| l)) {
        Ok(l) => c.cheques = l,
        Err(Erro::Validacao { campo, mensagem }) => {
            if let Ok(l) = previa(conn, valor, e) {
                c.cheques = l;
            }
            c.erro = mensagem;
            c.campo = campo.unwrap_or_default();
        }
        Err(outro) => return Err(outro),
    }
    Ok(c)
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

pub(crate) fn entregar_na_devolucao(
    conn: &Connection,
    cheque: &str,
    id: &str,
    usuario_id: &str,
    agora: &str,
) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "cheque", cheque)?;
    conferencia::exigir_escolha(conn, cheque)?;
    if conn.execute("UPDATE cheque SET situacao='entregue', situacao_em=?2, situacao_por=?3, devolucao_id=?4 WHERE id=?1 AND situacao='carteira'",
        params![cheque, agora, usuario_id, id])? != 1 {
        return Err(Erro::validacao("Confira a carteira de cheques antes de continuar."));
    }
    Ok(())
}

pub(crate) fn recolher_da_devolucao(conn: &Connection, id: &str, usuario_id: &str, agora: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE cheque SET situacao='carteira', devolucao_id=NULL, situacao_em=?2, situacao_por=?3, retorno_carteira=?4
        WHERE devolucao_id=?1 AND situacao='entregue'",
        params![id, agora, usuario_id, tempo::novo_id()],
    )?;
    Ok(())
}

/// Os comandos dos cheques (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::despacho::{ler, marcar_feita, Classe, Comando, Filtro, Pedido};
    use crate::erro::{Erro, Resultado};
    use crate::{cheques, numeros};

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "cheques_painel", classe: Classe::ConsultaDoGerente("financeiro"), funcao: cheques_painel },
        Comando { nome: "cheques_previa", classe: Classe::Leitura, funcao: cheques_previa },
        Comando { nome: "cheque_depositar", classe: Classe::Gerente("financeiro"), funcao: cheque_depositar },
        Comando { nome: "cheque_repassar", classe: Classe::Gerente("financeiro"), funcao: cheque_repassar },
        Comando { nome: "cheque_devolver", classe: Classe::Gerente("financeiro"), funcao: cheque_devolver },
        Comando { nome: "cheque_desfazer", classe: Classe::Gerente("estornar"), funcao: cheque_desfazer },
    ];

    fn cheques_painel(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        if let Some(id) = dados.get("conferirId").and_then(Value::as_str) {
            return super::conferencia::previa(p.conn, id);
        }
        let revelar = p.financeiro_visivel && dados["cobrirNumero"] != true;
        let d: Filtro = ler(dados)?;
        let resultado = if revelar {
            cheques::painel(p.conn, &d.texto, &d.quais)?
        } else {
            cheques::painel_com_acesso(p.conn, &d.texto, &d.quais, false)?
        };
        Ok(json!(resultado))
    }

    fn cheques_previa(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: ChequesPrevia = ler(dados)?;
        let valor = numeros::ler_dinheiro(&d.valor).map_err(|m| Erro::campo("valor", m))?.unwrap_or(0);
        Ok(json!(cheques::previa(p.conn, valor, &d.cheques)?))
    }

    fn cheque_depositar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: ChequeAcao = ler(dados)?;
        let tx = p.conn.transaction()?;
        cheques::depositar(&tx, p.disp, p.usuario_id, &d.id, &d.conta)?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn cheque_repassar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "cheque_repassar", &dados)?;
        let d: ChequeAcao = ler(dados)?;
        p.acesso.exigir(&tx, "financeiro")?;
        if d.contas.is_empty() && d.fornecedor_id.is_empty() {
            cheques::repassar(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        } else {
            if d.contas.is_empty() || d.fornecedor_id.is_empty() {
                return Err(crate::erro::Erro::campo("contas", "Selecione as contas de um fornecedor."));
            }
            let nome: String =
                tx.query_row("SELECT COALESCE((SELECT nome FROM pessoa WHERE id=?1),'')", [&d.fornecedor_id], |l| {
                    l.get(0)
                })?;
            let ch = cheques::dados(&tx, &d.id)?;
            cheques::repassar(&tx, p.disp, p.usuario_id, &d.id, &nome)?;
            let repasse: String = tx.query_row("SELECT uso_repasse FROM cheque WHERE id=?1", [&d.id], |r| r.get(0))?;
            let aplicado = crate::pagar::aplicar_repasse(
                &tx,
                p.disp,
                p.usuario_id,
                &repasse,
                &d.fornecedor_id,
                (&ch.numero, ch.valor),
                &d.contas,
            )?;
            tx.execute(
                "UPDATE cheque SET repasse_id=?2,fornecedor_repasse=?3,valor_aplicado=?4 WHERE id=?1",
                rusqlite::params![d.id, repasse, d.fornecedor_id, aplicado],
            )?;
            crate::dados::baixas::vincular_fornecedor(&tx, &repasse, &d.fornecedor_id, aplicado)?;
            // O repasse ao fornecedor só pode aparecer junto das contas e do crédito dele.
            crate::dados::operacao_inteira::separar_inteira(&tx)?;
        }
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn cheque_devolver(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let tx = p.conn.transaction()?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "cheque_devolver", &dados)?;
        let d: ChequeAcao = ler(dados)?;
        cheques::devolver(&tx, p.disp, p.usuario_id, &d.id, &d.motivo, d.divida)?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn cheque_desfazer(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: ChequeAcao = ler(dados)?;
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        p.acesso.exigir(&tx, "estornar")?;
        // R19 (DP-18): desfazer a devolução é sempre do gerente, mesmo com "estornar" liberado na pílula Gerente.
        if cheques::devolvido(&tx, &d.id)? {
            p.acesso.exigir(&tx, "cheque_devolucao")?;
        }
        if !d.manter_uso.is_empty() || !d.versao.is_empty() || d.confirmado {
            p.acesso.exigir(&tx, "financeiro")?;
            p.acesso.exigir(&tx, "cheque_conferencia")?;
            super::conferencia::acertar(&tx, p.disp, p.usuario_id, &d.id, &d.manter_uso, &d.versao, d.confirmado)?;
            // A escolha do gerente e os estornos que ela gerou precisam chegar juntos.
            crate::dados::operacao_inteira::separar_inteira(&tx)?;
        } else {
            cheques::desfazer(&tx, p.disp, p.usuario_id, &d.id)?;
        }
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct ChequeAcao {
        id: String,
        manter_uso: String,
        versao: String,
        confirmado: bool,
        fornecedor_id: String,
        contas: Vec<crate::pagar::ContaRepasse>,
        conta: String,
        motivo: String,
        divida: bool,
    }

    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct ChequesPrevia {
        valor: String,
        #[serde(flatten)]
        cheques: crate::cheques::ChequesEntrada,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn numeros_em_sequencia() {
        assert_eq!(seguinte("000123", 2), "000125");
        assert_eq!(seguinte("99", 1), "100");
        assert_eq!(seguinte("AB12", 1), "AB12");
        assert_eq!(seguinte("", 3), "");
    }
}
