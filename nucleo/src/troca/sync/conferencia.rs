//! A hora da conferência entre caixas (passo 5.4): quando o resumo das tabelas vai no pedido a cada outro caixa.
//!
//! O resumo lê inteiras as tabelas que viajam, e numa loja grande isso demora. Ele só acompanha o pedido quando a troca
//! com aquele caixa está funcionando, e a conferência só conta como feita quando os dois resumos foram comparados. A que
//! não se completa volta a ser tentada, cada vez mais espaçada, e a troca segue sem ela enquanto isso.

use super::*;

/// De quanto em quanto tempo um caixa confere as tabelas com cada outro (o cálculo lê inteiras as tabelas que viajam:
/// medido em 0,37 s na loja de 20 mil peças, em release, sem segurar a escrita; frente F54).
pub(super) const INTERVALO: Duration = Duration::from_secs(10 * 60);
/// A espera depois da primeira conferência que não se completou; dobra a cada uma, até o [`INTERVALO`].
pub(super) const PRIMEIRA_ESPERA: Duration = Duration::from_secs(2 * 60);
/// Sem nenhuma conferência completa por este tempo, com a troca funcionando, fica no registro técnico.
pub(super) const MUITO_TEMPO: Duration = Duration::from_secs(2 * 60 * 60);

/// Por que a última conferência não se completou (vai ao registro técnico).
pub(super) const A_TROCA_NAO_TERMINOU: &str = "a troca que levava o resumo das tabelas não terminou";
pub(super) const SEM_RESUMO_DAQUI: &str = "o resumo das tabelas deste caixa não saiu";
pub(super) const SEM_RESUMO_DELE: &str = "o outro caixa não devolveu o resumo dele";
pub(super) const AINDA_DIFERENTES: &str =
    "os dois caixas ainda não estavam em dia um com o outro, ou há alterações guardadas sem aplicar";

/// A conferência de um banco com um outro caixa.
struct Andamento {
    banco: PathBuf,
    outro: String,
    /// A última conferência completa (ou, sem nenhuma, a primeira troca que funcionou).
    desde: Instant,
    /// A última troca que funcionou.
    trocou: Instant,
    /// Quando a última conferência começou, e quantas seguidas não se completaram.
    tentou: Option<Instant>,
    incompletas: u32,
    motivo: &'static str,
}

static ANDAMENTO: Mutex<Vec<Andamento>> = Mutex::new(Vec::new());

/// As referências e os avisos pertencem ao banco inteiro, mesmo quando
/// vários caixas fazem contato com ele. Não gravar a dispensa no próprio banco.
pub(super) struct ConferenciaLocal(Arc<ConferenciaReservada>);

struct ConferenciaReservada {
    concluida: AtomicBool,
    banco: PathBuf,
    geracao: String,
    seq: i64,
    instante: Instant,
}

static LOCAIS: Mutex<Vec<Arc<ConferenciaReservada>>> = Mutex::new(Vec::new());

pub(super) fn planejar_local(conn: &Connection, banco: &Path, recebeu: bool) -> Resultado<Option<ConferenciaLocal>> {
    let agora = relogio();
    let geracao = config::ler(conn, "sync_geracao")?.unwrap_or_default();
    let seq = seq_maxima(conn)?;
    let pendente = recebeu
        || conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sync_referencia WHERE estado <> 'aceito')
             OR EXISTS(SELECT 1 FROM sync_pendencia WHERE estado = 'pendente')
             OR EXISTS(SELECT 1 FROM sync_conflito WHERE resolvido_em IS NULL)",
            [],
            |l| l.get::<_, bool>(0),
        )?
        || super::espera::esperando(conn, None)? != 0;
    let mut lista = LOCAIS.lock().unwrap_or_else(|e| e.into_inner());
    // Durante a execução o banco e a chamada partilham a reserva. Se o
    // trabalho falhou só a lista ainda a guarda e a próxima chamada pode repetir.
    // O relógio adiantado de uma conferência de teste só vale para o seu banco.
    let outros = Instant::now();
    lista.retain(|v| {
        let instante = if v.banco == banco { agora } else { outros };
        (v.concluida.load(Ordering::Acquire) || Arc::strong_count(v) > 1)
            && instante.saturating_duration_since(v.instante) < INTERVALO
    });
    // Uma pendência exige nova leitura depois da conclusão. Enquanto a mesma
    // conferência já está em curso basta uma, salvo chegada de dados novos.
    if !recebeu
        && lista.iter().any(|v| {
            v.banco == banco
                && v.geracao == geracao
                && v.seq == seq
                && (!pendente || !v.concluida.load(Ordering::Acquire))
        })
    {
        return Ok(None);
    }
    // Uma falha ou queda entre as duas etapas não conta como conferência.
    lista.retain(|v| v.banco != banco);
    let reserva = Arc::new(ConferenciaReservada {
        concluida: AtomicBool::new(false),
        banco: banco.to_owned(),
        geracao,
        seq,
        instante: agora,
    });
    lista.push(reserva.clone());
    Ok(Some(ConferenciaLocal(reserva)))
}

impl ConferenciaLocal {
    pub(super) fn concluir(self) {
        // Outra chegada pode ter reservado uma sequência mais nova nesse meio-tempo.
        // Concluir a antiga nunca substitui a nova.
        self.0.concluida.store(true, Ordering::Release);
    }
}

fn com<T>(banco: &Path, outro: &str, uso: impl FnOnce(Option<&mut Andamento>) -> T) -> T {
    let mut lista = ANDAMENTO.lock().unwrap_or_else(|e| e.into_inner());
    uso(lista.iter_mut().find(|a| a.banco == banco && a.outro == outro))
}

/// A troca com este outro caixa funcionou agora.
pub(super) fn trocou(banco: &Path, outro: &str, agora: Instant) {
    let mut lista = ANDAMENTO.lock().unwrap_or_else(|e| e.into_inner());
    match lista.iter_mut().find(|a| a.banco == banco && a.outro == outro) {
        Some(a) => a.trocou = agora,
        None => lista.push(Andamento {
            banco: banco.to_path_buf(),
            outro: outro.to_string(),
            desde: agora,
            trocou: agora,
            tentou: None,
            incompletas: 0,
            motivo: "",
        }),
    }
}

/// Está na hora de conferir as tabelas com este outro caixa? Só com a troca funcionando (com ele desligado, o resumo
/// seria calculado à toa).
pub(super) fn esta_na_hora(banco: &Path, outro: &str, agora: Instant) -> bool {
    com(banco, outro, |a| {
        a.is_some_and(|a| {
            let espera = match a.incompletas {
                0 => INTERVALO,
                n => PRIMEIRA_ESPERA.saturating_mul(1 << (n - 1).min(8)).min(INTERVALO),
            };
            agora.saturating_duration_since(a.trocou) < INTERVALO
                && a.tentou.is_none_or(|t| agora.saturating_duration_since(t) >= espera)
        })
    })
}

/// A conferência começa agora. Conta como incompleta até o [`completou`], seja qual for o jeito de a troca acabar.
pub(super) fn comecou(banco: &Path, outro: &str, agora: Instant) {
    let demora = com(banco, outro, |a| {
        let a = a?;
        let demora = (a.incompletas > 0 && agora.saturating_duration_since(a.desde) >= MUITO_TEMPO).then_some(a.motivo);
        a.tentou = Some(agora);
        a.incompletas = a.incompletas.saturating_add(1);
        a.motivo = A_TROCA_NAO_TERMINOU;
        demora
    });
    if let Some(motivo) = demora {
        // Uma linha enquanto o motivo não muda (e de novo a cada 6 h).
        crate::registro::anotar_limitado(
            &format!("conferencia:{}:{outro}", banco.display()),
            &format!("troca de dados: há mais de 2 horas sem uma conferência completa com o caixa {outro}: {motivo}"),
        );
    }
}

/// A conferência que está em andamento não vai se completar, por este `motivo`.
pub(super) fn nao_completou(banco: &Path, outro: &str, motivo: &'static str) {
    com(banco, outro, |a| {
        if let Some(a) = a {
            a.motivo = motivo;
        }
    });
}

/// Os dois resumos foram comparados.
pub(super) fn completou(banco: &Path, outro: &str, agora: Instant) {
    com(banco, outro, |a| {
        if let Some(a) = a {
            (a.desde, a.tentou, a.incompletas, a.motivo) = (agora, Some(agora), 0, "");
        }
    });
}

/// O resumo das tabelas para o pedido ao caixa `outro`, se está na hora (só nos testes, `sync_resumo_teste` = "sempre"
/// manda em todas). Um erro aqui não atrapalha a troca: fica no registro técnico.
pub(super) fn resumo_do_pedido(conn: &Connection, banco: &Path, outro: &str) -> Option<Value> {
    #[cfg(any(test, feature = "ancoras-de-teste"))]
    let sempre = config::ler(conn, "sync_resumo_teste").ok().flatten().as_deref() == Some("sempre");
    #[cfg(not(any(test, feature = "ancoras-de-teste")))]
    let sempre = false;
    if !sempre && !esta_na_hora(banco, outro, relogio()) {
        return None;
    }
    comecou(banco, outro, relogio());
    #[cfg(test)]
    ganchos_de_teste::ao_calcular();
    match resumo_agora(conn, outro) {
        Ok(r) => Some(r),
        Err(e) => {
            nao_completou(banco, outro, SEM_RESUMO_DAQUI);
            crate::registro::anotar(&format!("troca de dados: resumo das tabelas: {e}"));
            None
        }
    }
}

/// O outro caixa respondeu ao pedido que levou o resumo `meu`: compara com o dele, se veio e se dá.
pub(super) fn conferir(conn: &Connection, banco: &Path, outro: &str, meu: &Value, dele: &Value) {
    if !dele.is_object() {
        nao_completou(banco, outro, SEM_RESUMO_DELE);
    } else if !resumos_comparaveis(meu, dele) {
        nao_completou(banco, outro, AINDA_DIFERENTES);
    } else {
        match comparar_resumos(conn, outro, meu, dele) {
            Ok(_) => completou(banco, outro, relogio()),
            Err(e) => {
                nao_completou(banco, outro, SEM_RESUMO_DAQUI);
                crate::registro::anotar(&format!("troca de dados: resumo das tabelas: {e}"));
            }
        }
    }
}

/// Agora (nos testes, com o adiantamento pedido).
pub(super) fn relogio() -> Instant {
    #[cfg(test)]
    let inicio = ganchos_de_teste::INICIO_FIXO.get().unwrap_or_else(Instant::now);
    #[cfg(test)]
    let adiantado = ganchos_de_teste::ADIANTADO.get();
    #[cfg(not(test))]
    let (inicio, adiantado) = (Instant::now(), Duration::ZERO);
    inicio + adiantado
}

#[cfg(test)]
pub(super) mod ganchos_de_teste {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        /// Quanto o próximo resumo desta linha de execução demora a mais (uma loja grande num computador lento).
        pub(in crate::troca::sync) static DEMORA: Cell<Duration> = const { Cell::new(Duration::ZERO) };
        /// Quantos resumos esta linha de execução calculou para um pedido.
        pub(in crate::troca::sync) static CALCULADOS: Cell<u32> = const { Cell::new(0) };
        /// Só nos ensaios de intervalo exato, o tempo de abrir a conexão não soma ao tempo simulado.
        pub(in crate::troca::sync) static INICIO_FIXO: Cell<Option<Instant>> = const { Cell::new(None) };
        /// Quanto o relógio desta linha de execução está adiantado.
        pub(in crate::troca::sync) static ADIANTADO: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    }

    pub(super) fn ao_calcular() {
        CALCULADOS.set(CALCULADOS.get() + 1);
        thread::sleep(DEMORA.take());
    }

    /// (as conferências seguidas que não se completaram, o motivo da última).
    pub(in crate::troca::sync) fn incompletas(banco: &Path, outro: &str) -> (u32, &'static str) {
        com(banco, outro, |a| a.map(|a| (a.incompletas, a.motivo))).expect("sem troca com este caixa")
    }
}
