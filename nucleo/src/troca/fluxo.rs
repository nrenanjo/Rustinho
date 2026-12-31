//! Transporte de bytes da troca. Quem abre o canal entrega a propriedade do
//! fluxo, que fecha ao sair, inclusive por erro ou cancelamento.
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// Calcular no transporte, depois de prepará-lo, sem renovar o prazo do quadro.
pub fn esperas_ate(fim: Instant) -> io::Result<(Duration, Duration)> {
    let saldo = fim.saturating_duration_since(Instant::now());
    if saldo.is_zero() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    Ok((saldo.min(Duration::from_millis(200)), saldo.min(Duration::from_millis(500))))
}

pub trait Fluxo: Read + Write + Send + Sync + 'static {
    /// Cada operação retorna dentro do intervalo para que o canal possa
    /// consultar a parada e o prazo. Um transporte não bloqueante devolve
    /// WouldBlock quando ainda não pode prosseguir. Os limites são
    /// atualizados antes de cada tentativa, inclusive no flush. Ao
    /// abandonar o fluxo, não tentar enviar uma escrita incompleta.
    /// A preparação não espera dados. O transporte que bloqueia deve usar
    /// [esperas_ate] ao configurar a espera, respeitando o prazo absoluto.
    fn preparar(&mut self, fim: Instant) -> io::Result<()>;

    /// Só um transporte IP informa um endereço de rede.
    fn peer_addr(&self) -> io::Result<SocketAddr> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

impl Fluxo for TcpStream {
    fn preparar(&mut self, fim: Instant) -> io::Result<()> {
        self.set_nonblocking(false)?;
        let (leitura, escrita) = esperas_ate(fim)?;
        self.set_read_timeout(Some(leitura))?;
        self.set_write_timeout(Some(escrita))
    }

    fn peer_addr(&self) -> io::Result<SocketAddr> {
        TcpStream::peer_addr(self)
    }
}
