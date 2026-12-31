//! O fio da troca de dados (DT-P4-12, 0.9.19-dev.2): por onde passam o pedido e
//! a resposta.
//!
//! As regras da troca (loja, classes, recomeço, lotes, faixas, resumo) falam com
//! um [`Fio`] e não sabem o que há embaixo: o canal autenticado do protocolo 4
//! (T006b, D15: o protocolo 3, cifrado com a senha da rede, saiu).

use super::*;

#[path = "bluetooth.rs"]
pub(super) mod bluetooth;

#[cfg(test)]
#[path = "testes_bt4.rs"]
mod testes_bt4;

/// A mesma rota abre uma sessão autenticada por lote, página ou pedido de faixa.
/// O endereço de um rádio serve ao adaptador, nunca ao cadastro de IPs da loja.
pub(super) enum Rota<'a> {
    Rede(SocketAddr, Option<&'a Saida>),
    Bluetooth { dono: &'a str, conectar: Box<ConectarRadio<'a>> },
}

type ConectarRadio<'a> = dyn Fn(&str, Option<&AtomicBool>) -> Resultado<Box<dyn Fio + Send>> + 'a;

impl<'a> Rota<'a> {
    pub(super) fn bluetooth<F: crate::troca::fluxo::Fluxo>(
        caminho: &'a Path,
        dono: &'a str,
        abrir: impl Fn() -> Resultado<F> + 'a,
    ) -> Self {
        let conectar = move |d: &str, parar: Option<&AtomicBool>| bluetooth::conectar(caminho, abrir()?, d, parar);
        Self::Bluetooth { dono, conectar: Box::new(conectar) }
    }

    pub(super) fn abrir(
        &self,
        conn: &Connection,
        ctx: Option<&p4::ContextoP4>,
        dono: &str,
        parar: Option<&AtomicBool>,
    ) -> Resultado<(Box<dyn Fio>, Option<rede_local::Confirmacao>)> {
        match self {
            Self::Rede(alvo, saida) => {
                let (fio, conf) = abrir_fio(conn, alvo, *saida, ctx, dono, parar)?;
                Ok((fio, Some(conf)))
            }
            Self::Bluetooth { dono: esperado, conectar } => {
                if ctx.is_none() || (!esperado.is_empty() && !dono.is_empty() && *esperado != dono) {
                    return Err(Erro::validacao(crate::troca::protocolo4::canal::TEXTO_RECUSA));
                }
                let dispositivo = if dono.is_empty() { *esperado } else { dono };
                Ok((conectar(dispositivo, parar)?, None))
            }
        }
    }

    pub(super) fn registrar(&self, conn: &Connection, dispositivo: &str, nome: &str) -> Resultado<()> {
        match self {
            Self::Rede(alvo, _) => registrar_par(conn, dispositivo, nome, &alvo.to_string()),
            Self::Bluetooth { .. } => registrar_sem_ip(conn, dispositivo, nome),
        }
    }
}

/// O cursor pertence ao caixa. Uma troca por rádio não substitui o endereço
/// de rede conhecido, nem inventa um endereço para quem nunca usou IP.
pub(super) fn registrar_sem_ip(conn: &Connection, dispositivo: &str, nome: &str) -> Resultado<()> {
    conn.execute(
        "INSERT INTO sync_par (dispositivo, nome, visto_em) VALUES (?1, ?2, ?3)
         ON CONFLICT (dispositivo) DO UPDATE SET nome = excluded.nome, visto_em = excluded.visto_em",
        params![dispositivo, nome, tempo::agora()],
    )?;
    Ok(())
}

/// Por onde vão e voltam as mensagens de uma conexão da troca.
pub(super) trait Fio {
    /// Manda uma mensagem.
    fn enviar(&mut self, v: &Value) -> Resultado<()>;
    /// Recebe uma mensagem de até `limite` bytes em até `prazo` (desiste logo se
    /// pedirem para parar).
    fn receber(&mut self, limite: usize, prazo: Duration, parar: Option<&AtomicBool>) -> Resultado<Value>;
    /// O endereço do outro lado (para guardar o par e para o aviso de outra loja).
    fn origem(&self) -> Option<SocketAddr>;
    /// A sessão de rádio confirma o dispositivo antes do primeiro pedido.
    fn dispositivo_bluetooth(&self) -> Option<&str> {
        None
    }
    /// A chave autenticada do outro caixa, quando o fio é o do protocolo 4.
    fn chave_do_par(&self) -> Option<crate::troca::protocolo4::Chave> {
        None
    }
}

/// O fio até `alvo` (DT-P4-28; T006b, D15: só o protocolo 4):
/// - o par (`dono`) com chave no registro: o canal autenticado, com a chave do canal tendo de ser a dele;
/// - o par ainda desconhecido: o canal com todas as chaves autorizadas;
/// - o par conhecido sem chave autorizada aqui (retirado ou desconhecido): a recusa da conexão segura;
/// - sem o contexto do P4: a identidade deste caixa não abriu agora (ele tem chave autorizada) ou ele ainda não foi
///   aprovado. Nunca há outro protocolo para cair.
pub(super) fn abrir_fio<'a>(
    conn: &Connection,
    alvo: &SocketAddr,
    saida: Option<&Saida>,
    ctx: Option<&p4::ContextoP4>,
    dono: &str,
    parar: Option<&AtomicBool>,
) -> Resultado<(Box<dyn Fio + 'a>, rede_local::Confirmacao)> {
    if let Some(ctx) = ctx {
        let chave_dono = if dono.is_empty() { None } else { ctx.chave_de(conn, dono)? };
        if chave_dono.is_none() && !dono.is_empty() {
            return Err(Erro::validacao(crate::troca::protocolo4::canal::TEXTO_RECUSA));
        }
        let outras = ctx.outras_autorizadas(conn)?;
        let (fluxo, conf) = rede_local::conectar(*alvo, saida, Duration::from_secs(3)).map_err(rede)?;
        let canal = crate::troca::protocolo4::canal::conectar_autorizado(
            fluxo,
            &ctx.identidade.identidade,
            &outras,
            p4::PRAZO_DO_APERTO,
            parar,
        )?;
        if chave_dono.is_some_and(|k| k != canal.chave_do_par()) {
            p4::anotar_recusa_de_identidade(dono, &canal.chave_do_par());
            return Err(Erro::validacao(p4::TEXTO_CAIXA_NAO_CONFERE));
        }
        return Ok((Box::new(p4::FioP4::novo(canal)), conf));
    }
    let minha = config::ler(conn, "p4_chave_publica")?.and_then(|h| crate::troca::protocolo4::de_hex::<32>(h.trim()));
    // T006b (P4): sem a linha-raiz, este computador ainda não é de loja nenhuma (não foi aprovado).
    let autorizado = match crate::troca::protocolo4::guardado::raiz(conn)? {
        Some(lr) => {
            let (_, reg) = crate::troca::protocolo4::guardado::registro(conn, &lr)?;
            minha.is_some_and(|k| reg.autorizada(&k))
        }
        None => false,
    };
    Err(Erro::validacao(if autorizado { p4::TEXTO_P4_INDISPONIVEL } else { p4::TEXTO_CAIXA_SEM_APROVACAO }))
}
