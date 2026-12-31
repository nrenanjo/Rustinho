//! BT4. O pareamento só fornece o fluxo. A sessão depende dos dois caixas
//! aprovados pela mesma loja e não oferece entrada nem retomada por convite.

use super::*;
use crate::troca::fluxo::Fluxo;
use crate::troca::protocolo4::{canal, cofre, guardado, hex, registro_plano::RegistroPlano, Chave};
use std::collections::HashSet;

fn recusa() -> Erro {
    Erro::validacao(canal::TEXTO_RECUSA)
}

fn chave_unica(registro: &RegistroPlano, dispositivo: &str) -> Resultado<Chave> {
    let (autorizadas, _) = registro.chaves_do_dispositivo(dispositivo);
    if dispositivo.is_empty() || autorizadas.len() != 1 {
        return Err(recusa());
    }
    autorizadas.into_iter().next().ok_or_else(recusa)
}

struct Cadastro {
    eu: Arc<cofre::IdentidadeLocal>,
    dispositivo: String,
    raiz: String,
    registro: RegistroPlano,
}

impl Cadastro {
    /// Uma leitura independente por conferência. Não reaproveitar uma transação
    /// antiga de quem está montando o lote, nem manter o banco preso no rádio.
    fn atual(caminho: &Path) -> Resultado<Self> {
        if estrutura::defeito(caminho).is_some() || estrutura::restauracao_pela_metade(caminho) {
            return Err(recusa());
        }
        let mut conn = Connection::open_with_flags(caminho, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let tx = conn.transaction()?;
        let a = ajustes(&tx)?;
        if !a.ligado || crate::faixas::copia_detectada(&tx)? {
            return Err(recusa());
        }
        let linha = guardado::raiz(&tx)?.ok_or_else(recusa)?;
        let (_, registro) = guardado::registro(&tx, &linha)?;
        #[cfg(test)]
        super::testes_bt4::durante_consulta();
        let chave = chave_unica(&registro, &a.dispositivo)?;
        tx.commit()?;
        let eu = identidade_deste_caixa(caminho)?;
        if chave != eu.identidade.publica() {
            return Err(recusa());
        }
        Ok(Self { eu, dispositivo: a.dispositivo, raiz: hex(&linha.resumo()), registro })
    }

    fn outras(&self, dono: &str) -> Resultado<HashSet<Chave>> {
        let mut chaves = if dono.is_empty() {
            self.registro.autorizadas().into_iter().collect()
        } else {
            HashSet::from([chave_unica(&self.registro, dono)?])
        };
        chaves.remove(&self.eu.identidade.publica());
        if chaves.is_empty() {
            return Err(recusa());
        }
        Ok(chaves)
    }
}

/// Apenas para orientar a descoberta. A sessão sempre confere o vínculo
/// atual, inclusive quando uma aprovação muda durante o ciclo.
pub(in crate::troca::sync) fn outros_aprovados(caminho: &Path) -> Resultado<HashSet<String>> {
    let local = Cadastro::atual(caminho)?;
    Ok(local
        .registro
        .aprovacoes
        .values()
        .filter(|a| a.dispositivo() != local.dispositivo && local.registro.autorizada(&a.chave()))
        .map(|a| a.dispositivo().to_owned())
        .collect())
}

/// O endereço do rádio nunca é usado como identidade nem como endereço IP.
pub(in crate::troca::sync) fn conectar(
    caminho: &Path,
    fluxo: impl Fluxo,
    dono: &str,
    parar: Option<&AtomicBool>,
) -> Resultado<Box<dyn Fio + Send>> {
    let local = Cadastro::atual(caminho)?;
    let chaves = local.outras(dono)?;
    let fim = Instant::now() + p4::PRAZO_DO_APERTO;
    let canal = canal::conectar_autorizado(fluxo, &local.eu.identidade, &chaves, p4::PRAZO_DO_APERTO, parar)?;
    identificar(caminho, local, canal, Some(dono), fim, parar)
}

pub(in crate::troca::sync) fn aceitar(
    caminho: &Path,
    fluxo: impl Fluxo,
    parar: Option<&AtomicBool>,
) -> Resultado<Box<dyn Fio + Send>> {
    let local = Cadastro::atual(caminho)?;
    let chaves = local.outras("")?;
    let fim = Instant::now() + p4::PRAZO_DO_APERTO;
    let canal = canal::aceitar_autorizado(fluxo, &local.eu.identidade, &chaves, p4::PRAZO_DO_APERTO, parar)?;
    identificar(caminho, local, canal, None, fim, parar)
}

/// Na abertura pelo rádio, confirmar nos dois sentidos o vínculo da chave TLS
/// com o dispositivo e a linha-raiz antes de qualquer dado da loja. O primeiro
/// quadro só identifica a ponta. O servidor só responde depois de conferir.
fn identificar<C, D>(
    caminho: &Path,
    local: Cadastro,
    mut canal: canal::CanalAutenticado<C>,
    destino: Option<&str>,
    fim: Instant,
    parar: Option<&AtomicBool>,
) -> Resultado<Box<dyn Fio + Send>>
where
    D: rustls::SideData,
    C: std::ops::DerefMut<Target = rustls::ConnectionCommon<D>> + Send + 'static,
{
    let saldo = || fim.saturating_duration_since(Instant::now());
    let apresentacao = |dispositivo: &str| {
        json!({
            "tipo":"identificar","protocolo":PROTOCOLO,"dispositivo":dispositivo,"raiz":local.raiz
        })
    };
    if destino.is_some() {
        canal.enviar_json(&apresentacao(&local.dispositivo), saldo(), parar)?;
    }
    let resposta = canal.receber_json(TAMANHO_PEDIDO, saldo(), parar)?;
    let outro = resposta["dispositivo"].as_str().ok_or_else(recusa)?;
    if resposta != apresentacao(outro) || destino.is_some_and(|d| !d.is_empty() && outro != d) {
        return Err(recusa());
    }
    let vinculo = Vinculo {
        caminho: caminho.to_owned(),
        raiz: local.raiz.clone(),
        eu: local.dispositivo.clone(),
        minha_chave: local.eu.identidade.publica(),
        outro: outro.to_owned(),
        chave: canal.chave_do_par(),
    };
    vinculo.conferir()?;
    if destino.is_none() {
        canal.enviar_json(&apresentacao(&local.dispositivo), saldo(), parar)?;
    }
    conferir_limite(saldo(), parar)?;
    Ok(Box::new(Sessao { vinculo, fio: Some(Box::new(p4::FioP4::novo(canal))) }))
}

fn conferir_limite(saldo: Duration, parar: Option<&AtomicBool>) -> Resultado<()> {
    if parar.is_some_and(|p| p.load(Ordering::SeqCst)) {
        return Err(Erro::validacao(canal::TEXTO_TROCA_PAROU));
    }
    if saldo.is_zero() {
        return Err(Erro::validacao(canal::TEXTO_CONEXAO_NAO_TERMINOU));
    }
    Ok(())
}

struct Vinculo {
    caminho: PathBuf,
    raiz: String,
    eu: String,
    minha_chave: Chave,
    outro: String,
    chave: Chave,
}

impl Vinculo {
    fn conferir(&self) -> Resultado<()> {
        let atual = Cadastro::atual(&self.caminho)?;
        if atual.raiz != self.raiz
            || atual.dispositivo != self.eu
            || atual.eu.identidade.publica() != self.minha_chave
            || chave_unica(&atual.registro, &self.outro)? != self.chave
        {
            return Err(recusa());
        }
        Ok(())
    }

    /// As páginas de registro e o pedido de retiradas já usam o vínculo
    /// da sessão. Os pedidos iniciais sempre declaram a raiz e o dispositivo.
    fn mensagem(&self, v: &Value, origem: &str) -> Resultado<()> {
        if v["protocolo"] != PROTOCOLO {
            return Err(Erro::validacao(PROTOCOLO_DIFERENTE));
        }
        let requer_identidade = match v.get("tipo") {
            None => false,
            Some(tipo) => match tipo.as_str() {
                Some("puxar" | "registro" | "faixa") => true,
                Some("buscarRetiradas") => false,
                _ => return Err(recusa()),
            },
        };
        if ((requer_identidade || v.get("dispositivo").is_some()) && v["dispositivo"] != origem)
            || ((requer_identidade || v.get("raiz").is_some()) && v["raiz"] != self.raiz)
        {
            return Err(recusa());
        }
        Ok(())
    }
}

struct Sessao {
    vinculo: Vinculo,
    fio: Option<Box<dyn Fio + Send>>,
}

impl Fio for Sessao {
    fn enviar(&mut self, v: &Value) -> Resultado<()> {
        // Toda recusa abandona o fluxo, mesmo se conservarem a sessão.
        let mut fio = self.fio.take().ok_or_else(recusa)?;
        self.vinculo.mensagem(v, &self.vinculo.eu)?;
        self.vinculo.conferir()?;
        fio.enviar(v)?;
        self.fio = Some(fio);
        Ok(())
    }

    fn receber(&mut self, limite: usize, prazo: Duration, parar: Option<&AtomicBool>) -> Resultado<Value> {
        let inicio = Instant::now();
        let saldo = || prazo.saturating_sub(inicio.elapsed());
        let mut fio = self.fio.take().ok_or_else(recusa)?;
        self.vinculo.conferir()?;
        let v = fio.receber(limite, saldo(), parar)?;
        // Uma retirada pode chegar por outro caminho enquanto o rádio espera.
        self.vinculo.conferir()?;
        self.vinculo.mensagem(&v, &self.vinculo.outro)?;
        // As consultas também consomem o prazo do quadro.
        conferir_limite(saldo(), parar)?;
        self.fio = Some(fio);
        Ok(v)
    }

    fn origem(&self) -> Option<SocketAddr> {
        None
    }

    fn dispositivo_bluetooth(&self) -> Option<&str> {
        self.fio.as_ref().map(|_| self.vinculo.outro.as_str())
    }

    fn chave_do_par(&self) -> Option<Chave> {
        self.fio.as_ref().map(|_| self.vinculo.chave)
    }
}
