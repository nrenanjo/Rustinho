//! A mudança que só entra inteira (0.9.20, projeto de peças e preços, etapa B).
//!
//! Quem aplica uma tabela, religa uma peça, salva a ficha, importa as notas, lança uma compra ou devolve uma venda (e quem
//! desfaz a devolução, a venda ou a compra) numera as alterações antes de confirmar (`dados::operacao_inteira`). A troca
//! as manda aos poucos, e a rede pode cair no meio.
//! Aqui, no caixa que recebe:
//! - cada parte espera em `sync_pendencia` (`estado` 'esperando'), gravada na mesma transação que avança a numeração do
//!   outro caixa: não importa de qual caixa ela veio, nem em que ordem;
//! - quando chegam todas (as posições de 1 ao total, uma alteração em cada), elas entram juntas, na ordem em que foram
//!   feitas. Se uma não puder entrar, nenhuma entra: a mudança toda fica guardada, com o motivo, e é tentada de novo ou
//!   arquivada também inteira. Só o preço de uma peça que o gerente arquivou não segura os das outras: ele fica guardado
//!   com a peça, e vem com ela se ela voltar (veja `aplicacao::Lote`);
//! - só depois de entrar ela vai para o registro (`alteracao`), que é o que um terceiro caixa recebe. Menos a reserva, a
//!   primeira parte da devolução, do lançamento de compra e do que os desfaz: ela espera com as outras e também entra
//!   logo, para este caixa e os que só falam com ele saberem que há algo a caminho (veja `espera::chegada`).
//!
//! A espera não é um defeito: não conta no limite de pendências nem segura as outras alterações, mas a troca só está em
//! dia quando ela acaba.

use super::aplicacao::{
    acertar_derivados_e_ligacoes, guardar_pendencia, ja_pendente, ja_vista, Falha, Lote, Modo, Pendentes, Pronta,
    Recusa, TEXTO_LOTE_FALTA_DEPENDENCIA,
};
use super::espera::{self, chegou_inteira, TEXTO_ARQUIVADA_NO_MEIO};
use super::*;
use crate::dados::vez::Balcao;

/// Para contar as linhas da `sync_pendencia`: uma mudança inteira é uma só.
pub(crate) const UMA_POR_MUDANCA: &str =
    "COUNT(DISTINCT CASE WHEN grupo_total > 0 THEN COALESCE(operacao_id, alteracao_id) ELSE alteracao_id END)";

/// A parte de uma mudança que ainda não chegou inteira.
pub const TEXTO_MUDANCA_ESPERANDO: &str =
    "Parte de uma mudança que ainda não chegou inteira. Ela entra de uma vez, quando chegar toda.";
/// As outras partes da mudança em que uma não pôde entrar.
pub const TEXTO_MUDANCA_GUARDADA: &str =
    "Faz parte de uma mudança que só entra inteira. Uma parte dela não pôde entrar, e nada dela mudou aqui.";
/// As partes não formam uma mudança (posição repetida ou fora da conta).
pub const TEXTO_MUDANCA_INVALIDA: &str =
    "Esta mudança chegou com uma parte trocada. Ela ficou guardada inteira, e nada mudou aqui.";
/// O que ficou guardado antes de atualizar o Rustinho.
pub const TEXTO_PENDENCIA_DE_ANTES: &str =
    "Chegou antes de o Rustinho ser atualizado neste computador. Vai ser recebida de novo, sozinha, na próxima troca.";
/// A mesma, depois de recebida de novo.
pub const TEXTO_PENDENCIA_RENOVADA: &str = "Recebida de novo depois da atualização do Rustinho.";

/// As posições, no lote, da última alteração de cada mudança: é quando se confere se ela chegou inteira.
pub(super) fn ultimas_do_lote(lista: &[Alteracao]) -> std::collections::HashSet<usize> {
    let mut ultima: HashMap<&str, usize> = HashMap::new();
    for (i, a) in lista.iter().enumerate().filter(|(_, a)| a.marca.do_grupo()) {
        ultima.insert(a.operacao_id.as_deref().unwrap_or(&a.id), i);
    }
    ultima.into_values().collect()
}

/// A parte não serve para juntar: sem a operação, com a posição fora da conta, sem o conteúdo, ou de uma tabela que
/// nunca faz parte (a origem não as numera). Ou não combina com as que já esperam: outro total, ou a posição de outra.
fn nao_junta(conn: &Connection, a: &Alteracao) -> Resultado<bool> {
    let m = a.marca;
    let Some(op) = a.operacao_id.as_deref().filter(|o| !o.is_empty()) else { return Ok(true) };
    if m.total < 1
        || m.posicao < 1
        || m.posicao > m.total
        || a.compactada
        || crate::dados::operacao_inteira::fica_de_fora(&a.tabela)
    {
        return Ok(true);
    }
    let outro_total: Option<i64> = conn
        .prepare_cached("SELECT grupo_total FROM sync_pendencia WHERE operacao_id = ?1 AND grupo_total > 0 LIMIT 1")?
        .query_row([op], |l| l.get(0))
        .optional()?;
    if outro_total.is_some_and(|t| t != m.total) {
        return Ok(true);
    }
    Ok(conn
        .prepare_cached(
            "SELECT 1 FROM sync_pendencia
              WHERE operacao_id = ?1 AND grupo_posicao = ?2 AND grupo_total > 0 AND alteracao_id <> ?3",
        )?
        .exists(params![op, m.posicao, a.id])?)
}

/// A reserva de um documento da loja, como a operação a fez: a primeira parte da devolução de uma venda, do lançamento de
/// uma compra ou do que os desfaz. (Se a última parte completa a mesma linha, essa espera como as outras.)
fn e_a_reserva(a: &Alteracao) -> bool {
    a.tabela == "trabalho_conclusao" && a.base.is_none() && crate::operacoes::chave_de_reserva(&a.chave)
}

/// A reserva entra logo, sem esperar as outras partes. A que não puder só espera com elas.
fn por_a_reserva(lote: &mut Lote, a: &Alteracao) -> Resultado<()> {
    let em_grupo = std::mem::replace(&mut lote.em_grupo, true);
    lote.tx.execute_batch("SAVEPOINT a_reserva")?;
    let feito = lote.conferir(a).and_then(|pronta| pronta.map_or(Ok(()), |p| lote.gravar(&p, 0)));
    lote.em_grupo = em_grupo;
    lote.recusa = None;
    match feito {
        Ok(()) => lote.tx.execute_batch("RELEASE a_reserva")?,
        Err(Falha::Lote { .. }) => lote.tx.execute_batch("ROLLBACK TO a_reserva; RELEASE a_reserva")?,
        Err(Falha::Outra(e)) => return Err(e),
    }
    Ok(())
}

/// A parte ainda espera, ou está pendente com as outras.
fn ainda_guardada(conn: &Connection, id: &str) -> Resultado<bool> {
    Ok(conn
        .prepare_cached(
            "SELECT 1 FROM sync_pendencia
              WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1 AND estado IN ('pendente', 'esperando')",
        )?
        .exists([id])?)
}

/// A operação que começa por uma reserva (a devolução, o lançamento de compra, o que os desfaz) e que o gerente arquivou no
/// meio, e de que só agora chega mais uma parte: o caixa que a fez voltou, ou outro a tem inteira. Ela aconteceu na loja,
/// então volta a esperar e, completa, entra: os caixas ficam iguais, e o gerente é avisado se por isso alguma coisa
/// aconteceu duas vezes. (Uma mudança de preços arquivada continua arquivada: os preços daqui já são os que o gerente quis.)
fn volta_a_esperar(conn: &Connection, op: Option<&str>) -> Resultado<()> {
    conn.prepare_cached(
        "UPDATE sync_pendencia SET estado = 'esperando', arquivada_por = NULL, arquivada_motivo = '', detalhe = ?2,
                atualizado_em = ?3
          WHERE operacao_id = ?1 AND grupo_total > 0 AND estado = 'arquivada_manual' AND detalhe = ?4
            AND EXISTS (SELECT 1 FROM sync_pendencia r
                         WHERE r.operacao_id = ?1 AND r.grupo_total > 0 AND r.grupo_posicao = 1
                           AND r.tabela = 'trabalho_conclusao' AND substr(r.chave, 1, 6) = '[\"doc-')",
    )?
    .execute(params![op, TEXTO_MUDANCA_ESPERANDO, tempo::agora(), TEXTO_ARQUIVADA_NO_MEIO])?;
    Ok(())
}

/// Guarda a parte à espera das outras. Se a mudança já está pendente (ou foi arquivada), a parte segue o mesmo caminho.
/// A que já estava guardada não muda, a não ser que tenha chegado em outra estrutura do banco: aí a cópia é trocada.
/// `true`: a mudança já estava arquivada, e a parte foi arquivada também.
fn esperar(conn: &Connection, origem: &str, a: &Alteracao, pendente: bool) -> Resultado<bool> {
    let esquema = estrutura::versao_da_estrutura() as i64;
    let agora = tempo::agora();
    let nova = conn.execute(
        "INSERT INTO sync_pendencia (lado, par, alteracao_id, origem, seq, tabela, chave, operacao, dados, dispositivo,
                                     quando, base, ordem, historia, operacao_id, motivo, detalhe, estado, criado_em,
                                     atualizado_em, precedencia, grupo_posicao, grupo_total, esquema, compactada)
         VALUES ('recebida', '', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'dependencia_suspensa', ?14, ?15,
                 ?16, ?16, ?17, ?18, ?19, ?20, ?21)
         ON CONFLICT (lado, par, alteracao_id) DO UPDATE SET
             dados = COALESCE(excluded.dados, dados), base = excluded.base, ordem = excluded.ordem,
             historia = COALESCE(excluded.historia, historia),
             operacao_id = excluded.operacao_id, detalhe = excluded.detalhe, estado = excluded.estado,
             atualizado_em = excluded.atualizado_em, precedencia = excluded.precedencia,
             grupo_posicao = excluded.grupo_posicao, grupo_total = excluded.grupo_total, esquema = excluded.esquema,
             tentativas = 0
           WHERE sync_pendencia.estado <> 'arquivada_manual' AND sync_pendencia.esquema <> excluded.esquema",
        params![
            a.id,
            origem,
            a.seq,
            a.tabela,
            a.chave,
            a.operacao,
            a.dados,
            a.dispositivo,
            a.quando,
            a.base,
            a.ordem,
            a.historia,
            a.operacao_id,
            if pendente { TEXTO_MUDANCA_GUARDADA } else { TEXTO_MUDANCA_ESPERANDO },
            if pendente { "pendente" } else { "esperando" },
            agora,
            a.marca.precedencia,
            a.marca.posicao,
            a.marca.total,
            esquema,
            a.compactada as i64
        ],
    )?;
    if nova > 0 {
        volta_a_esperar(conn, a.operacao_id.as_deref())?;
    }
    // O gerente já arquivou esta mudança, e só agora chegou o resto dela.
    let arquivada = conn.prepare_cached(
        "UPDATE sync_pendencia SET estado = 'arquivada_manual', arquivada_por = o.por, arquivada_motivo = o.motivo_dele,
                detalhe = CASE WHEN o.dizia = ?3 THEN ?3 ELSE ?4 END
           FROM (SELECT arquivada_por AS por, arquivada_motivo AS motivo_dele, detalhe AS dizia FROM sync_pendencia
                  WHERE operacao_id = ?2 AND grupo_total > 0 AND estado = 'arquivada_manual' LIMIT 1) AS o
          WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1 AND estado <> 'arquivada_manual'",
    )?
    .execute(params![a.id, a.operacao_id, TEXTO_ARQUIVADA_NO_MEIO, TEXTO_MUDANCA_GUARDADA])?;
    Ok(arquivada > 0)
}

/// Uma parte que chegou (`fim`: é a última dela neste lote). Ao reaplicar, uma parte representa a mudança toda, que já
/// está guardada.
pub(super) fn receber(lote: &mut Lote, a: &Alteracao, fim: bool, indice: usize) -> Result<(), Falha> {
    // Configuração nunca é parte numerada. A parte inválida deve impedir
    // a aplicação parcial, sem levar credenciais à fila de conferência.
    let mut sem_conteudo;
    let a = if a.tabela == "config" && !super::aplicacao::config_da_loja(&a.chave) {
        sem_conteudo = a.clone();
        sem_conteudo.dados = None;
        sem_conteudo.historia = None;
        &sem_conteudo
    } else {
        a
    };
    let op = a.operacao_id.as_deref().filter(|o| !o.is_empty());
    let reserva = e_a_reserva(a);
    // (Enquanto a operação espera, a reserva já está no registro e, com as outras partes, aqui.)
    if lote.modo == Modo::Normal && (!ja_vista(lote.tx, &a.id)? || (reserva && ainda_guardada(lote.tx, &a.id)?)) {
        let recusa = if nao_junta(lote.tx, a)? {
            Some(("invalida", TEXTO_MUDANCA_INVALIDA.to_string()))
        } else {
            a.incompativel.clone().map(|m| ("incompativel_esquema", m))
        };
        match recusa {
            // Com uma parte assim ela nunca se completa: a mudança toda fica guardada, à vista do gerente.
            Some((motivo, detalhe)) if !ja_pendente(lote.tx, &a.id)? => match op {
                Some(op) => {
                    if esperar(lote.tx, lote.origem, a, false)? {
                        lote.arquivadas.juntar(a);
                    }
                    suspender(lote, op, Recusa { id: a.id.clone(), motivo, detalhe }, "")?;
                }
                None => {
                    lote.contar_pendencia()?;
                    guardar_pendencia(lote.tx, lote.origem, a, motivo, &detalhe)?;
                    lote.pend.juntar(a);
                }
            },
            Some(_) => {}
            None => {
                let pendente = op.is_some_and(|o| lote.pend.operacoes.contains(o));
                if esperar(lote.tx, lote.origem, a, pendente)? {
                    lote.arquivadas.juntar(a);
                }
                if reserva {
                    por_a_reserva(lote, a)?;
                }
            }
        }
    }
    match op {
        Some(op) if fim => tentar(lote, op, a.marca.total, indice),
        _ => Ok(()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Conta {
    /// Ainda falta parte (a que chegou antes de atualizar o Rustinho também falta: vem de novo).
    Falta,
    /// As posições de 1 ao total, com uma alteração em cada.
    Inteira,
    /// As partes não formam uma mudança: nunca vão formar.
    Errada,
}

/// A mudança chegou inteira? Conta o que está guardado e o que porventura já esteja no registro.
pub(super) fn conferir_conta(conn: &Connection, op: &str, total: i64) -> Resultado<Conta> {
    // As duas pontas primeiro: chegando na ordem, a última só aparece no fim, e a conta toda é feita uma vez só.
    let mut ponta = conn.prepare_cached(
        "SELECT EXISTS (SELECT 1 FROM sync_pendencia WHERE operacao_id = ?1 AND grupo_posicao = ?2 AND grupo_total > 0)
             OR EXISTS (SELECT 1 FROM alteracao WHERE operacao_id = ?1 AND grupo_posicao = ?2)",
    )?;
    if !ponta.query_row(params![op, total], |l| l.get(0))? || !ponta.query_row(params![op, 1], |l| l.get(0))? {
        return Ok(Conta::Falta);
    }
    let (n, posicoes, menor_total, maior_total, primeira, ultima, desta): (i64, i64, i64, i64, i64, i64, bool) = conn
        .query_row(
        "WITH parte (id, posicao, total, desta) AS (
                 SELECT alteracao_id, grupo_posicao, grupo_total, esquema = ?2 FROM sync_pendencia
                  WHERE operacao_id = ?1 AND grupo_total > 0 AND lado = 'recebida'
                    AND estado IN ('pendente', 'esperando')
                 UNION
                 SELECT id, grupo_posicao, grupo_total, 1 FROM alteracao WHERE operacao_id = ?1 AND grupo_total > 0)
             SELECT COUNT(*), COUNT(DISTINCT posicao), COALESCE(MIN(total), 0), COALESCE(MAX(total), 0),
                    COALESCE(MIN(posicao), 0), COALESCE(MAX(posicao), 0), COALESCE(MIN(desta), 0) FROM parte",
        params![op, estrutura::versao_da_estrutura() as i64],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?)),
    )?;
    if n == 0 || !desta {
        return Ok(Conta::Falta);
    }
    if menor_total != maior_total || n != posicoes || primeira < 1 || ultima > maior_total {
        return Ok(Conta::Errada);
    }
    Ok(if n == maior_total { Conta::Inteira } else { Conta::Falta })
}

/// As partes guardadas da mudança, na ordem em que foram feitas (`so_com_motivo`: só as que não puderam entrar da última
/// vez, também a que espera um registro arquivado). `None` se alguma é de outra estrutura do banco (vai ser recebida de
/// novo).
fn partes(conn: &Connection, op: &str, so_com_motivo: bool) -> Resultado<Option<Vec<Alteracao>>> {
    let mut c = conn.prepare(&format!(
        "SELECT alteracao_id, {} FROM sync_pendencia
          WHERE operacao_id = ?1 AND grupo_total > 0 AND lado = 'recebida' AND estado IN ('pendente', 'esperando')
            AND (NOT ?2 OR motivo <> 'dependencia_suspensa' OR detalhe = ?3)
          ORDER BY grupo_posicao",
        super::aplicacao::COPIA_GUARDADA
    ))?;
    let esquema = estrutura::versao_da_estrutura() as i64;
    let mut linhas = c.query(params![op, so_com_motivo, espera::TEXTO_DEPENDE_DE_ARQUIVADA])?;
    let mut partes = Vec::new();
    while let Some(l) = linhas.next()? {
        let (_, a, esquema_dela) = super::aplicacao::ler_guardada(l)?;
        if esquema_dela != esquema {
            return Ok(None);
        }
        partes.push(a);
    }
    #[cfg(test)]
    super::aplicacao::ganchos_de_teste::PARTES_LIDAS.with(|n| n.set(n.get() + partes.len()));
    Ok(Some(partes))
}

/// Se a mudança chegou inteira, ela entra: todas as partes, ou nenhuma.
fn tentar(lote: &mut Lote, op: &str, total: i64, indice: usize) -> Result<(), Falha> {
    let tx = lote.tx;
    // Já pendente: quem tenta de novo é a reaplicação, com as pendências de que ela depende.
    if lote.modo == Modo::Normal && lote.pend.operacoes.contains(op) {
        return Ok(());
    }
    // Nenhuma parte espera: ela já entrou, e outro caixa a mandou também.
    if lote.modo == Modo::Normal
        && !tx
            .prepare_cached(
                "SELECT 1 FROM sync_pendencia WHERE operacao_id = ?1 AND grupo_total > 0 AND estado = 'esperando' LIMIT 1",
            )?
            .exists([op])?
    {
        return Ok(());
    }
    let conta = conferir_conta(tx, op, total)?;
    if lote.modo == Modo::Reaplicar && conta != Conta::Inteira {
        // Continua guardada, com o motivo que já tem.
        lote.pend.juntar_operacao(tx, op)?;
        return Ok(());
    }
    if conta == Conta::Falta {
        return Ok(());
    }
    // A que já não pôde entrar é conferida primeiro, sozinha: tentada a cada minuto, uma mudança grande não é lida toda
    // enquanto essa parte continua igual.
    if lote.modo == Modo::Reaplicar {
        if let Some(recusa) = conferir_todas(lote, &partes(tx, op, true)?.unwrap_or_default())? {
            return suspender(lote, op, recusa, "");
        }
    }
    if conta == Conta::Inteira && total >= a_partir_de() {
        let pendentes = if lote.modo == Modo::Reaplicar {
            let antes = lote.pend.clone();
            // O que depende dela espera também: ela ainda não entrou.
            lote.pend.juntar_operacao(tx, op)?;
            Some(antes)
        } else {
            chegou_inteira(tx, op)?;
            None
        };
        lote.grandes.push(Grande { op: op.to_string(), total, pendentes });
        return Ok(());
    }
    let Some(partes) = partes(tx, op, false)? else {
        return if lote.modo == Modo::Reaplicar { Ok(lote.pend.juntar_operacao(tx, op)?) } else { Ok(()) };
    };
    let Some(primeira) = partes.first() else { return Ok(()) };
    if conta == Conta::Errada {
        let recusa =
            Recusa { id: primeira.id.clone(), motivo: "invalida", detalhe: TEXTO_MUDANCA_INVALIDA.to_string() };
        return suspender(lote, op, recusa, "");
    }
    // Primeiro só a conferência de todas (não grava nada), para não gravar e desfazer.
    if let Some(recusa) = conferir_todas(lote, &partes)? {
        return suspender(lote, op, recusa, "");
    }
    lote.em_grupo = true;
    tx.execute_batch("SAVEPOINT mudanca_inteira")?;
    let antes = std::mem::take(&mut lote.mudou);
    let r = gravar_todas(lote, &partes, indice);
    lote.em_grupo = false;
    let feito = std::mem::replace(&mut lote.mudou, antes);
    match r {
        Ok(()) => {
            tx.execute_batch("RELEASE mudanca_inteira")?;
            lote.mudou.juntar(feito);
            encerrar(tx, op)?;
            Ok(())
        }
        Err((id, Falha::Lote { erro, tela, .. })) => {
            tx.execute_batch("ROLLBACK TO mudanca_inteira; RELEASE mudanca_inteira")?;
            crate::registro::anotar_limitado(
                &format!("pendencia:{id}"),
                &format!("troca de dados: mudança de {} partes guardada: a {id} foi recusada: {erro}", partes.len()),
            );
            let recusa = Recusa { id, motivo: "erro_aplicacao", detalhe: tela.to_string() };
            suspender(lote, op, recusa, tela)
        }
        Err((_, outra)) => Err(outra),
    }
}

// ---------------------------------------------------------------------------
// A mudança grande: entra fora do lote, e dá a vez ao balcão.
//
// Gravar os preços de 50 mil peças de uma vez segura a gravação do banco por segundos, e uma venda feita nesse instante
// não pode ser recusada por isso. Então ela é lida e conferida sem segurar nada, e só depois é gravada, numa transação
// só dela: continua entrando inteira ou não entrando. Enquanto grava, olha se o balcão está à espera; se está há mais
// do que a paciência dela, desfaz e deixa passar. As partes continuam guardadas, e a troca tenta de novo em segundos
// (também depois de uma queda). A paciência cresce a cada vez, para ela não ficar para sempre na fila de uma loja cheia,
// mas nunca passa do que o balcão pode esperar.
// ---------------------------------------------------------------------------

/// Com quantas partes a mudança é grande: as de preços, e a compra ou a devolução de centenas de itens. As menores
/// entram no lote em que chegam, em milésimos de segundo.
const GRANDE: i64 = 1000;

/// Quanto o balcão espera pela mudança grande, da primeira vez e no máximo. A espera dele pelo banco é de 5 s.
const PACIENCIA: Duration = Duration::from_millis(400);
const PACIENCIA_MAXIMA: Duration = Duration::from_millis(1600);

/// A paciência de uma mudança que já deu a vez tantas vezes.
pub(super) fn paciencia(vezes: u32) -> Duration {
    (PACIENCIA * 2u32.pow(vezes.min(8))).min(PACIENCIA_MAXIMA)
}

/// Quanto ela espera para tentar de novo, além da volta da troca (segundos): numa loja cheia, não fica tentando e
/// atrasando um pouco cada venda.
pub(super) fn pausa(vezes: u32) -> Duration {
    Duration::from_secs(if vezes < 2 { 0 } else { (4 << vezes.min(6)).min(60) })
}

/// De quantas em quantas partes ela olha para o balcão. E o próprio banco olha, no meio de uma instrução demorada (a
/// conferência das ligações de uma tabela inteira, por exemplo), de tantas em tantas operações dele: poucos milésimos.
const OLHAR_A_CADA: usize = 64;
const OPERACOES_ENTRE_OLHADAS: i32 = 10_000;

/// Quantas vezes cada mudança já deu a vez, e quando foi a última.
static DEU_A_VEZ: Mutex<Vec<(String, u32, Instant)>> = Mutex::new(Vec::new());

fn ja_deu_a_vez(op: &str) -> Option<(u32, Instant)> {
    let lista = DEU_A_VEZ.lock().unwrap_or_else(|e| e.into_inner());
    lista.iter().find(|(o, ..)| o == op).map(|(_, vezes, quando)| (*vezes, *quando))
}

fn anotar_a_vez(op: &str, vezes: u32) {
    let mut lista = DEU_A_VEZ.lock().unwrap_or_else(|e| e.into_inner());
    lista.retain(|(o, ..)| o != op);
    if vezes > 0 {
        lista.push((op.to_string(), vezes, Instant::now()));
    }
}

/// Uma mudança grande que chegou inteira.
pub(super) struct Grande {
    op: String,
    total: i64,
    /// Ao reaplicar, o que continua pendente antes dela (`None`: o que estiver pendente na hora).
    pendentes: Option<Pendentes>,
}

#[cfg(test)]
thread_local! {
    /// Nos testes, com quantas partes a mudança é grande.
    pub(super) static GRANDE_NO_TESTE: std::cell::Cell<i64> = const { std::cell::Cell::new(GRANDE) };
}

fn a_partir_de() -> i64 {
    #[cfg(test)]
    return GRANDE_NO_TESTE.with(|c| c.get());
    #[cfg(not(test))]
    GRANDE
}

/// O balcão já esperou o que podia por esta mudança (ou alguém pediu para a troca parar)?
///
/// Enquanto existe, o banco também pergunta isso no meio de cada instrução, e a interrompe: o erro que ela dá então não é
/// um defeito da mudança (veja `tentar_a_grande`).
struct Vez<'a> {
    conn: &'a Connection,
    balcao: Option<Balcao>,
    paciencia: Duration,
    interrompeu: Arc<AtomicBool>,
}

impl<'a> Vez<'a> {
    fn olhar(conn: &'a Connection, paciencia: Duration) -> Resultado<Vez<'a>> {
        let vez = Vez { conn, balcao: Balcao::de(conn), paciencia, interrompeu: Arc::default() };
        if let Some(balcao) = vez.balcao.clone() {
            let interrompeu = vez.interrompeu.clone();
            let olhar = move || {
                #[cfg(test)]
                super::aplicacao::ganchos_de_teste::OLHADAS.with(|o| o.set(o.get() + 1));
                let passou = Self::esperou_demais(&balcao, paciencia);
                if passou {
                    interrompeu.store(true, Ordering::Relaxed);
                }
                passou
            };
            conn.progress_handler(OPERACOES_ENTRE_OLHADAS, Some(olhar))?;
        }
        Ok(vez)
    }

    fn esperou_demais(balcao: &Balcao, paciencia: Duration) -> bool {
        balcao.espera().is_some_and(|e| e > paciencia) || interrompida(Path::new(&balcao.banco))
    }

    fn passou(&self) -> bool {
        self.interrompeu.load(Ordering::Relaxed)
            || self.balcao.as_ref().is_some_and(|b| Self::esperou_demais(b, self.paciencia))
    }
}

impl Drop for Vez<'_> {
    fn drop(&mut self) {
        if self.balcao.is_some() {
            let _ = self.conn.progress_handler(0, None::<fn() -> bool>);
        }
    }
}

/// Uma mudança grande já lida e conferida. Fica na memória enquanto espera uma folga do balcão (minutos, numa loja cheia):
/// cada nova tentativa só grava, sem ler nem conferir de novo as suas dezenas de milhares de partes.
struct Lida {
    banco: String,
    op: String,
    /// Como foi pedida: ao reaplicar, o que estava pendente antes dela.
    pedida_com: Option<Pendentes>,
    /// O que estava pendente quando ela foi conferida.
    conferida_com: Pendentes,
    /// Quantas partes estavam guardadas.
    partes: usize,
    prontas: Vec<Pronta<'static>>,
    /// Ela não pode entrar: por causa de qual parte, e o que o banco disse.
    recusa: Option<(Recusa, &'static str)>,
}

static LIDAS: Mutex<Vec<Lida>> = Mutex::new(Vec::new());

/// Quantas partes ficam na memória, somando as mudanças que esperam num banco. Uma sozinha fica sempre, seja qual for o
/// tamanho dela; a que já não cabe junto com as outras é lida de novo a cada tentativa.
const PARTES_NA_MEMORIA: usize = 120_000;

pub(super) fn cabe_na_memoria(ja: usize, mais: usize) -> bool {
    ja == 0 || ja + mais <= PARTES_NA_MEMORIA
}

fn banco_de(conn: &Connection) -> &str {
    conn.path().unwrap_or_default()
}

/// A que ficou na memória da última tentativa, se ainda é a mesma pergunta. (Se o banco mudou desde então, quem grava
/// percebe: veja `gravar_a_grande`.)
fn lembrar_a_lida(conn: &Connection, grande: &Grande) -> Option<Lida> {
    let mut lidas = LIDAS.lock().unwrap_or_else(|e| e.into_inner());
    let i = lidas.iter().position(|l| l.banco == banco_de(conn) && l.op == grande.op)?;
    let l = lidas.swap_remove(i);
    (l.pedida_com == grande.pendentes).then_some(l)
}

fn guardar_a_lida(lida: Lida) {
    let mut lidas = LIDAS.lock().unwrap_or_else(|e| e.into_inner());
    let ja = lidas.iter().filter(|l| l.banco == lida.banco).map(|l| l.partes).sum();
    if cabe_na_memoria(ja, lida.partes) {
        lidas.push(lida);
    }
}

/// A memória só fica ocupada enquanto a mudança espera: a que entrou por outro caminho, ou foi arquivada, sai.
fn esquecer_as_que_nao_esperam(conn: &Connection) -> Resultado<()> {
    let ops: Vec<String> = {
        let lidas = LIDAS.lock().unwrap_or_else(|e| e.into_inner());
        lidas.iter().filter(|l| l.banco == banco_de(conn)).map(|l| l.op.clone()).collect()
    };
    for op in ops {
        let espera = conn
            .prepare_cached(
                "SELECT 1 FROM sync_pendencia
                  WHERE operacao_id = ?1 AND grupo_total > 0 AND estado IN ('pendente', 'esperando') LIMIT 1",
            )?
            .exists([&op])?;
        if !espera {
            LIDAS.lock().unwrap_or_else(|e| e.into_inner()).retain(|l| l.banco != banco_de(conn) || l.op != op);
        }
    }
    Ok(())
}

/// Quantas mudanças deste banco estão na memória.
#[cfg(test)]
pub(super) fn na_memoria(conn: &Connection) -> usize {
    LIDAS.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|l| l.banco == banco_de(conn)).count()
}

/// Como acabou uma tentativa de gravar a mudança grande.
enum Fim {
    Entrou(usize),
    /// Uma parte não pode entrar: ela fica guardada, à vista do gerente.
    Recusada(Recusa, &'static str),
    /// O balcão precisou da vez.
    DeuAVez,
    /// O banco mudou depois da conferência: confere de novo.
    DeNovo,
}

/// O que aconteceu com uma mudança grande.
pub(super) enum Entrada {
    /// Entrou inteira (quantas alterações).
    Entrou(usize),
    /// Não pode entrar: ficou guardada, à vista do gerente.
    Guardada,
    /// Fica para a próxima volta da troca (ou não havia mais o que pôr).
    Depois,
}

/// Põe uma mudança grande que chegou inteira.
pub(super) fn entrar(conn: &mut Connection, grande: Grande) -> Resultado<Entrada> {
    let deu = ja_deu_a_vez(&grande.op).map_or(0, |(vezes, _)| vezes);
    for _ in 0..3 {
        let lida = match lembrar_a_lida(conn, &grande) {
            Some(l) => Some(l),
            None => ler_a_grande(conn, &grande)?,
        };
        // Não é mais com ela: já entrou, foi arquivada ou é de outra estrutura.
        let Some(mut lida) = lida else { return Ok(Entrada::Depois) };
        #[cfg(test)]
        super::aplicacao::ganchos_de_teste::rodar(&super::aplicacao::ganchos_de_teste::ANTES_DE_GRAVAR_A_GRANDE, conn);
        if lida.recusa.is_none() {
            match gravar_dando_a_vez(conn, &grande, &lida, paciencia(deu))? {
                Fim::Entrou(n) => {
                    anotar_a_vez(&grande.op, 0);
                    return Ok(Entrada::Entrou(n));
                }
                Fim::DeuAVez => {
                    anotar_a_vez(&grande.op, deu + 1);
                    guardar_a_lida(lida);
                    return Ok(Entrada::Depois);
                }
                Fim::DeNovo => continue,
                Fim::Recusada(recusa, ultimo_erro) => lida.recusa = Some((recusa, ultimo_erro)),
            }
        }
        if let Some((recusa, ultimo_erro)) = &lida.recusa {
            guardar_a_grande(conn, &grande.op, recusa, ultimo_erro)?;
            return Ok(Entrada::Guardada);
        }
    }
    Ok(Entrada::Depois)
}

/// Lê e confere, sem segurar a gravação de ninguém: a leitura vê o banco como ele estava quando começou. `None`: não há
/// (mais) uma mudança inteira para entrar.
fn ler_a_grande(conn: &mut Connection, grande: &Grande) -> Resultado<Option<Lida>> {
    let op = grande.op.as_str();
    let banco = banco_de(conn).to_string();
    let leitura = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Deferred)?;
    if conferir_conta(&leitura, op, grande.total)? != Conta::Inteira {
        return Ok(None);
    }
    let Some(partes) = partes(&leitura, op, false)?.filter(|p| !p.is_empty()) else { return Ok(None) };
    let conferida_com = match &grande.pendentes {
        Some(p) => p.clone(),
        None => Pendentes::carregar(&leitura)?,
    };
    let mut lida = Lida {
        banco,
        op: op.to_string(),
        pedida_com: grande.pendentes.clone(),
        conferida_com: Pendentes::default(),
        partes: partes.len(),
        prontas: Vec::with_capacity(partes.len()),
        recusa: None,
    };
    let mut lote = Lote::da_mudanca(&leitura, conferida_com);
    for a in partes {
        match lote.conferir(&a) {
            Ok(Some(pronta)) => lida.prontas.push(pronta.dona()),
            Ok(None) if ja_vista(&leitura, &a.id)? => {}
            Ok(None) => {
                let recusa = lote.recusa.take().unwrap_or(Recusa {
                    id: a.id.clone(),
                    motivo: "invalida",
                    detalhe: TEXTO_MUDANCA_INVALIDA.to_string(),
                });
                lida.recusa = Some((recusa, ""));
                break;
            }
            Err(Falha::Outra(e)) => return Err(e),
            Err(Falha::Lote { erro, .. }) => return Err(Erro::Interno(erro)),
        }
    }
    lida.conferida_com = lote.pend;
    leitura.commit()?;
    Ok(Some(lida))
}

fn gravar_dando_a_vez(conn: &mut Connection, grande: &Grande, lida: &Lida, paciencia: Duration) -> Resultado<Fim> {
    if let Some(balcao) = Balcao::de(conn) {
        balcao.deixar_passar();
    }
    let tx = conn.transaction()?;
    let vez = Vez::olhar(&tx, paciencia)?;
    let feito = gravar_a_grande(&tx, grande, lida, &vez);
    if vez.interrompeu.load(Ordering::Relaxed) {
        // O erro, se houve, é o da instrução interrompida: a transação é desfeita, e nada mudou.
        return Ok(Fim::DeuAVez);
    }
    drop(vez);
    let fim = feito?;
    if matches!(fim, Fim::Entrou(_)) {
        tx.commit()?;
    }
    Ok(fim)
}

/// A gravação, dentro da transação dela. Quem chama confirma ou desfaz.
fn gravar_a_grande(tx: &Connection, grande: &Grande, lida: &Lida, vez: &Vez) -> Resultado<Fim> {
    let op = grande.op.as_str();
    let prontas = &lida.prontas;
    let (guardadas, no_registro): (i64, i64) = tx.query_row(
        "SELECT (SELECT COUNT(*) FROM sync_pendencia
                  WHERE operacao_id = ?1 AND grupo_total > 0 AND estado IN ('pendente', 'esperando')),
                (SELECT COUNT(*) FROM alteracao WHERE operacao_id = ?1 AND grupo_total > 0)",
        [op],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?;
    if guardadas != lida.partes as i64
        || no_registro != grande.total - prontas.len() as i64
        || (grande.pendentes.is_none() && Pendentes::carregar(tx)? != lida.conferida_com)
    {
        return Ok(Fim::DeNovo);
    }
    tx.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", [])?;
    let mut lote = Lote::da_mudanca(tx, Pendentes::default());
    let recusada = |id: &str, erro: String, tela: &'static str| {
        crate::registro::anotar_limitado(
            &format!("pendencia:{id}"),
            &format!("troca de dados: mudança de {} partes guardada: a {id} foi recusada: {erro}", lida.partes),
        );
        Ok(Fim::Recusada(Recusa { id: id.to_string(), motivo: "erro_aplicacao", detalhe: tela.to_string() }, tela))
    };
    for (i, pronta) in prontas.iter().enumerate() {
        if i % OLHAR_A_CADA == 0 && vez.passou() {
            return Ok(Fim::DeuAVez);
        }
        match lote.gravar(pronta, 0) {
            Ok(()) => {}
            Err(Falha::Lote { erro, tela, .. }) => return recusada(pronta.id(), erro, tela),
            Err(Falha::Outra(e)) => return Err(e),
        }
    }
    match lote.concluir_precos(0) {
        Ok(()) => {}
        Err((id, Falha::Lote { erro, tela, .. })) => return recusada(&id, erro, tela),
        Err((_, Falha::Outra(e))) => return Err(e),
    }
    let mudou = std::mem::take(&mut lote.mudou);
    if let Some((tabela, chave, erro)) = acertar_derivados_e_ligacoes(tx, &mudou)? {
        let da_tabela = prontas.iter().find(|p| p.tabela() == tabela && p.chave() == chave).or(prontas.first());
        return recusada(da_tabela.map_or("", |p| p.id()), erro, TEXTO_LOTE_FALTA_DEPENDENCIA);
    }
    encerrar(tx, op)?;
    limpar_conflitos(tx)?;
    tx.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", [])?;
    Ok(Fim::Entrou(mudou.novas))
}

/// Ela entrou: as partes que esperavam saem, e as que estavam pendentes ficam no histórico como resolvidas.
fn encerrar(tx: &Connection, op: &str) -> Resultado<()> {
    tx.execute(
        "DELETE FROM sync_pendencia
          WHERE operacao_id = ?1 AND grupo_total > 0 AND lado = 'recebida' AND estado = 'esperando'",
        [op],
    )?;
    tx.execute(
        "UPDATE sync_pendencia SET estado = 'resolvida', resolvido_em = ?2, atualizado_em = ?2
          WHERE operacao_id = ?1 AND grupo_total > 0 AND lado = 'recebida' AND estado = 'pendente'",
        params![op, tempo::agora()],
    )?;
    Ok(())
}

/// As mudanças grandes que já chegaram inteiras e ainda não entraram: deram a vez ao balcão, ou o Rustinho fechou no
/// meio. Chamada a cada volta da troca; no comum, só lê, e pouco. Devolve quantas alterações entraram.
pub fn entrar_as_que_chegaram(conn: &mut Connection) -> Resultado<usize> {
    // A que não pôde entrar, e o Rustinho fechou antes de guardar todas as partes dela como pendência.
    for op in espera::guardadas_pela_metade(conn)? {
        terminar_de_guardar(conn, &op)?;
    }
    esquecer_as_que_nao_esperam(conn)?;
    let mut novas = 0;
    for e in espera::as_que_esperam(conn)?.into_iter().filter(|e| e.total >= a_partir_de()) {
        if ja_deu_a_vez(&e.op).is_some_and(|(vezes, quando)| quando.elapsed() < pausa(vezes)) {
            continue;
        }
        if !e.chegou {
            // Quem recebeu a última parte já a contou. Por segurança, conta-se de novo uma vez, ao abrir o Rustinho.
            if ja_contada(conn, &e.op) || conferir_conta(conn, &e.op, e.total)? != Conta::Inteira {
                continue;
            }
            chegou_inteira(conn, &e.op)?;
        }
        let grande = Grande { op: e.op, total: e.total, pendentes: None };
        if let Entrada::Entrou(n) = super::aplicacao::sem_chaves_estrangeiras(conn, |conn| entrar(conn, grande))? {
            novas += n;
        }
    }
    Ok(novas)
}

/// A mudança já foi contada uma vez neste banco, desde que o Rustinho abriu? (A resposta seguinte é sim.)
fn ja_contada(conn: &Connection, op: &str) -> bool {
    static CONTADAS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    let esta = (banco_de(conn).to_string(), op.to_string());
    let mut contadas = CONTADAS.lock().unwrap_or_else(|e| e.into_inner());
    let ja = contadas.contains(&esta);
    if !ja && !esta.0.is_empty() {
        contadas.push(esta);
    }
    ja
}

/// A primeira que não pode entrar, e por quê (`None`: todas podem).
fn conferir_todas(lote: &mut Lote, partes: &[Alteracao]) -> Result<Option<Recusa>, Falha> {
    lote.em_grupo = true;
    let mut r = Ok(None);
    for a in partes {
        match lote.conferir(a) {
            Ok(Some(_)) => continue,
            Ok(None) if ja_vista(lote.tx, &a.id)? => continue,
            Ok(None) => {
                r = Ok(Some(lote.recusa.take().unwrap_or(Recusa {
                    id: a.id.clone(),
                    motivo: "invalida",
                    detalhe: TEXTO_MUDANCA_INVALIDA.to_string(),
                })))
            }
            Err(e) => r = Err(e),
        }
        break;
    }
    lote.em_grupo = false;
    r
}

fn gravar_todas(lote: &mut Lote, partes: &[Alteracao], indice: usize) -> Result<(), (String, Falha)> {
    for a in partes {
        let com_id = |f: Falha| (a.id.clone(), f);
        if let Some(pronta) = lote.conferir(a).map_err(com_id)? {
            lote.gravar(&pronta, indice).map_err(com_id)?;
        }
    }
    lote.concluir_precos(indice)
}

/// Uma parte não pôde entrar: a mudança toda fica pendente, com o motivo na parte que falhou, e o que depende dela também
/// espera.
fn suspender(lote: &mut Lote, op: &str, recusa: Recusa, ultimo_erro: &str) -> Result<(), Falha> {
    if !lote.pend.operacoes.contains(op) {
        lote.contar_pendencia()?;
    }
    if !guardar_inteira(lote.tx, op, &recusa, ultimo_erro)? {
        lote.a_guardar.push(op.to_string());
    }
    lote.pend.juntar_operacao(lote.tx, op)?;
    Ok(())
}

/// Quantas partes passam a pendentes de cada vez: poucos milésimos de segundo com a gravação presa.
const GUARDAR_DE_CADA_VEZ: usize = 1000;

/// Põe a mudança toda como pendente. Só grava o que muda: ela é tentada de novo a cada minuto. A parte que falhou vai
/// primeiro, com o motivo: daí em diante a mudança já é uma pendência, para o gerente e para o que ainda chegar dela. As
/// outras vão logo atrás; `false`: são muitas, e faltam algumas (veja [`terminar_de_guardar`]).
fn guardar_inteira(conn: &Connection, op: &str, recusa: &Recusa, ultimo_erro: &str) -> Resultado<bool> {
    guardar_a_que_falhou(conn, &com_outro_motivo(conn, op, &recusa.id)?, recusa, ultimo_erro)?;
    guardar_mais(conn, op)
}

/// As partes já pendentes, fora esta, que ainda têm um motivo delas (o da vez anterior).
fn com_outro_motivo(conn: &Connection, op: &str, menos: &str) -> Resultado<Vec<String>> {
    Ok(conn
        .prepare_cached(
            "SELECT alteracao_id FROM sync_pendencia
              WHERE operacao_id = ?1 AND estado = 'pendente' AND grupo_total > 0 AND lado = 'recebida'
                AND alteracao_id <> ?2 AND (motivo <> 'dependencia_suspensa' OR ultimo_erro <> '')",
        )?
        .query_map([op, menos], |l| l.get(0))?
        .collect::<Result<_, _>>()?)
}

fn guardar_a_que_falhou(conn: &Connection, antes: &[String], recusa: &Recusa, ultimo_erro: &str) -> Resultado<()> {
    // A que espera um registro arquivado guarda o motivo também como o último erro: é ela que a tela mostra pela mudança
    // (veja `caixas::uma_linha_por_mudanca`), e a próxima tentativa a confere primeiro, sozinha (`partes`).
    let ultimo_erro = if recusa.detalhe == espera::TEXTO_DEPENDE_DE_ARQUIVADA {
        espera::TEXTO_DEPENDE_DE_ARQUIVADA
    } else {
        ultimo_erro
    };
    let agora = tempo::agora();
    for id in antes {
        conn.execute(
            "UPDATE sync_pendencia SET motivo = 'dependencia_suspensa', detalhe = ?2, ultimo_erro = ?3, atualizado_em = ?4
              WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1 AND estado = 'pendente'",
            params![id, TEXTO_MUDANCA_GUARDADA, "", agora],
        )?;
    }
    conn.execute(
        "UPDATE sync_pendencia SET tentativas = CASE WHEN estado = 'pendente' THEN tentativas + 1 ELSE 0 END,
                estado = 'pendente', motivo = ?2, detalhe = ?3, ultimo_erro = ?4, atualizado_em = ?5
          WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1 AND estado IN ('pendente', 'esperando')",
        params![recusa.id, recusa.motivo, recusa.detalhe, ultimo_erro, agora],
    )?;
    Ok(())
}

/// Mais um tanto das partes que ainda esperam passa a pendente. `true`: não falta nenhuma.
fn guardar_mais(conn: &Connection, op: &str) -> Resultado<bool> {
    let n = conn
        .prepare_cached(
            "UPDATE sync_pendencia SET estado = 'pendente', motivo = 'dependencia_suspensa', detalhe = ?2, tentativas = 0,
                    atualizado_em = ?3
              WHERE rowid IN (SELECT rowid FROM sync_pendencia
                               WHERE operacao_id = ?1 AND estado = 'esperando' AND grupo_total > 0 AND lado = 'recebida'
                               LIMIT ?4)",
        )?
        .execute(params![op, TEXTO_MUDANCA_GUARDADA, tempo::agora(), GUARDAR_DE_CADA_VEZ as i64])?;
    Ok(n < GUARDAR_DE_CADA_VEZ)
}

/// O resto das partes de uma mudança que já é uma pendência, aos poucos, fora de qualquer transação: entre um tanto e
/// outro, quem está no balcão passa. Se o Rustinho fechar no meio, a próxima volta da troca continua daqui.
pub(super) fn terminar_de_guardar(conn: &Connection, op: &str) -> Resultado<()> {
    loop {
        #[cfg(test)]
        super::aplicacao::ganchos_de_teste::entre_pedacos(conn);
        if let Some(balcao) = Balcao::de(conn) {
            balcao.deixar_passar();
        }
        if guardar_mais(conn, op)? {
            return Ok(());
        }
    }
}

/// A mudança grande que não pode entrar: guardada como as outras, mas sem prender a gravação enquanto a lê nem enquanto
/// guarda as partes todas.
fn guardar_a_grande(conn: &mut Connection, op: &str, recusa: &Recusa, ultimo_erro: &str) -> Resultado<()> {
    let antes = com_outro_motivo(conn, op, &recusa.id)?;
    if let Some(balcao) = Balcao::de(conn) {
        balcao.deixar_passar();
    }
    let tx = conn.transaction()?;
    guardar_a_que_falhou(&tx, &antes, recusa, ultimo_erro)?;
    tx.commit()?;
    terminar_de_guardar(conn, op)
}

/// O lote em que veio esta parte foi desfeito (veja `suspender_lote`): ela espera guardada. (A reserva entra assim mesmo.)
pub(super) fn esperar_do_lote_suspenso(conn: &Connection, origem: &str, a: &Alteracao) -> Resultado<()> {
    esperar(conn, origem, a, false)?;
    if e_a_reserva(a) {
        conn.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", [])?;
        por_a_reserva(&mut Lote::da_mudanca(conn, Pendentes::default()), a)?;
        conn.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", [])?;
    }
    Ok(())
}

/// Depois de um lote desfeito: as mudanças dele que já tinham chegado inteiras (e a que falhou) ficam pendentes, para a
/// reaplicação. Devolve quantas; `a_guardar` recebe as que ainda têm partes por guardar.
pub(super) fn suspender_as_do_lote(
    conn: &Connection,
    lista: &[Alteracao],
    culpada: Option<&Alteracao>,
    tela: &str,
    a_guardar: &mut Vec<String>,
) -> Resultado<usize> {
    let mut n = 0;
    for i in ultimas_do_lote(lista) {
        let a = &lista[i];
        let Some(op) = a.operacao_id.as_deref().filter(|o| !o.is_empty()) else { continue };
        let falhou = culpada.filter(|c| c.operacao_id.as_deref() == Some(op));
        if falhou.is_none() && conferir_conta(conn, op, a.marca.total)? == Conta::Falta {
            continue;
        }
        let recusa = match falhou {
            Some(c) => Recusa { id: c.id.clone(), motivo: "erro_aplicacao", detalhe: tela.to_string() },
            None => {
                Recusa { id: a.id.clone(), motivo: "dependencia_suspensa", detalhe: TEXTO_MUDANCA_GUARDADA.to_string() }
            }
        };
        if !guardar_inteira(conn, op, &recusa, if falhou.is_some() { tela } else { "" })? {
            a_guardar.push(op.to_string());
        }
        n += 1;
    }
    Ok(n)
}

/// A troca com este caixa recomeça do zero porque ele voltou de um backup: ele pode não ter mais o resto de uma mudança
/// que estava mandando. O que chegou continua guardado (ele, ou outro caixa que a tenha, ainda pode completá-la), mas a
/// troca com ele não fica à espera dela.
pub(super) fn recomecou(conn: &Connection, dispositivo: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE sync_pendencia SET origem = '', atualizado_em = ?2
          WHERE lado = 'recebida' AND estado = 'esperando' AND origem = ?1",
        params![dispositivo, tempo::agora()],
    )?;
    Ok(())
}
