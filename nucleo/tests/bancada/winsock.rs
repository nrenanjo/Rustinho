//! BT2b. Contrato do adaptador RFCOMM do Windows contra a API do sistema simulada.
//! O endereço de rádio localiza o aparelho. A aprovação cabe ao Protocolo 4.
use std::collections::{HashMap, VecDeque};
use std::io::{self, ErrorKind, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

pub type Aparelho = [u8; 6];
pub type Uuid = [u8; 16];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Erro {
    Indisponivel,
    Cancelado,
    PrazoVencido,
    AparelhoNaoPareado,
    Recusado,
}

use Erro::*;
pub type R<T> = Result<T, Erro>;

#[derive(Clone)]
pub struct Limite {
    pub parar: Arc<AtomicBool>,
    pub ate: Instant,
    pub agora: Arc<dyn Fn() -> Instant + Send + Sync>,
}

impl Limite {
    fn de_io() -> Self {
        Self { parar: Arc::default(), ate: Instant::now() + IO, agora: Arc::new(Instant::now) }
    }

    pub fn fatia(&self) -> R<Duration> {
        if self.parar.load(Ordering::Acquire) {
            return Err(Cancelado);
        }
        let saldo = self.ate.saturating_duration_since((self.agora)());
        if saldo.is_zero() {
            return Err(PrazoVencido);
        }
        Ok(saldo.min(Duration::from_millis(10)))
    }
}

/// O provedor consulta o saldo no instante de aguardar o sistema,
/// depois de preparar a operação. O preparo não renova o prazo.
#[derive(Clone)]
pub struct Prazos {
    pub leitura: Duration,
    pub escrita: Duration,
    pub limite: Option<Limite>,
}

impl Prazos {
    pub fn atuais(&self) -> io::Result<(Duration, Duration)> {
        match &self.limite {
            Some(l) => {
                let saldo = l.fatia().map_err(|_| ErrorKind::TimedOut)?;
                Ok((self.leitura.min(saldo), self.escrita.min(saldo)))
            }
            None => Ok((self.leitura, self.escrita)),
        }
    }
}

/// O sistema entrega um socket conectado de propriedade do adaptador.
/// Ao cortar o enlace, ainda é possível ler o que já tinha chegado.
pub trait Soquete: Read + Write + Send + Sync + 'static {
    fn prazos(&mut self, prazos: Prazos) -> io::Result<()>;
    /// Corta o enlace e libera o recurso do sistema imediatamente.
    /// A operação é idempotente e não espera a leitura em curso.
    fn interrupcao(&self) -> Box<dyn Fn() + Send + Sync>;
    /// Recolhe apenas os bytes já recebidos. A entrega deles pode demorar.
    fn desligar(&mut self) -> VecDeque<u8>;
}

/// Escuta RFCOMM em canal dinâmico, publicação do canal real no SDP e conexão
/// de saída pelo UUID. Cada chamada usa o mesmo prazo absoluto da operação.
/// Um erro de publicação deixa o canal sem anúncio. A retirada de um
/// anúncio que o sistema já esqueceu também devolve sucesso.
pub trait Winsock: Send + Sync + 'static {
    type Escuta: Send + Sync;
    /// A espera fica vinculada à fila daquela escuta. Quando a escuta
    /// sai, a espera é cancelada e nunca consulta a fila de outra.
    /// Preparar este identificador não retém o socket nem aguarda o sistema.
    type Espera: Send;
    fn espera(escuta: &Self::Escuta) -> Self::Espera;
    /// Dados de retirada no SDP, sem reter o socket da escuta.
    type Registro: Send + Sync;
    type Socket: Soquete;

    fn disponivel(&self, l: &Limite) -> R<()>;
    fn escutar(&self, autenticar: bool, l: &Limite) -> R<Self::Escuta>;
    fn publicar(&self, escuta: &Self::Escuta, nome: &str, uuid: Uuid, l: &Limite) -> R<Self::Registro>;
    fn retirar(&self, registro: &Self::Registro, uuid: Uuid, l: &Limite) -> R<()>;
    fn pareado(&self, aparelho: Aparelho, l: &Limite) -> R<bool>;
    fn conectar(&self, aparelho: Aparelho, uuid: Uuid, autenticar: bool, l: &Limite) -> R<(Aparelho, Self::Socket)>;
    fn aceitar(&self, espera: Self::Espera, l: &Limite) -> R<(Aparelho, Self::Socket)>;
}

// Mesmo UUID da BT1, em ordem canônica. A tradução para os campos do
// GUID de Winsock cabe à implementação de sistema, assim como o AF_BTH.
const UUID: Uuid = 0x930c9a700498407b9521ff88bbf88ab9_u128.to_be_bytes();
const IO: Duration = Duration::from_millis(100);
const FILA: usize = 2;

struct Ponta<S> {
    socket: Option<S>,
    sobra: VecDeque<u8>,
    autorizacao: Option<Limite>,
    corte: bool,
    fim: bool,
    falha: bool,
}

struct Ligacao<S> {
    ponta: Mutex<Ponta<S>>,
    interromper: Box<dyn Fn() + Send + Sync>,
    terminou: Condvar,
}

impl<S: Soquete> Ligacao<S> {
    fn estado(&self) -> MutexGuard<'_, Ponta<S>> {
        match self.ponta.lock() {
            Ok(p) => p,
            Err(e) => e.into_inner(),
        }
    }

    // A E/S emprestou o socket. Ao devolver uma ponta cortada, libera o
    // recurso na hora e aguarda os bytes que restam só até o prazo original.
    fn devolver(self: &Arc<Self>, socket: S, definitivo: bool, limite: &Limite) {
        let mut p = self.estado();
        if !definitivo && !p.corte {
            p.socket = Some(socket);
            return;
        }
        p.corte = true;
        drop(p);
        (self.interromper)();
        self.iniciar_coleta(socket);
        // Se vencer ou for cancelado, a leitura observa WouldBlock até
        // os últimos bytes chegarem. A autorização consulta o mesmo limite.
        let _ = self.aguardar(limite);
    }

    fn concluir_coleta(&self, mut socket: S) {
        let sobra = socket.desligar();
        drop(socket);
        let mut p = self.estado();
        p.sobra = sobra;
        p.fim = true;
        self.terminou.notify_all();
    }

    fn sinalizar(&self) {
        self.estado().corte = true;
        (self.interromper)();
    }

    fn recolher(self: &Arc<Self>) {
        let socket = self.estado().socket.take();
        if let Some(socket) = socket {
            self.iniciar_coleta(socket);
        }
    }

    // Cada socket sai de uma única origem, a ponta ociosa ou a E/S em
    // curso. Nenhuma das duas executa a coleta demorada na linha do chamador.
    fn iniciar_coleta(self: &Arc<Self>, socket: S) {
        let ligacao = self.clone();
        if std::thread::Builder::new().spawn(move || ligacao.concluir_coleta(socket)).is_err() {
            let mut p = self.estado();
            p.falha = true;
            self.terminou.notify_all();
        }
    }

    fn aguardar(&self, l: &Limite) -> R<()> {
        let mut p = self.estado();
        loop {
            let fatia = l.fatia()?;
            if p.falha {
                return Err(Indisponivel);
            }
            if p.fim {
                return Ok(());
            }
            p = self.terminou.wait_timeout(p, fatia).map_err(|_| Indisponivel)?.0;
        }
    }
}

pub struct Fluxo<S>(pub Aparelho, Arc<Ligacao<S>>);

// A API traduz prazo local para WouldBlock. TimedOut indica que o
// enlace caiu, como no adaptador Linux.
fn transitorio(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted)
}

impl<S: Soquete> Fluxo<S> {
    fn novo(aparelho: Aparelho, mut socket: S) -> R<Self> {
        socket.prazos(Prazos { leitura: IO, escrita: IO, limite: None }).map_err(|_| Recusado)?;
        let interromper = socket.interrupcao();
        let ponta = Ponta {
            socket: Some(socket),
            sobra: VecDeque::new(),
            autorizacao: None,
            corte: false,
            fim: false,
            falha: false,
        };
        Ok(Self(aparelho, Arc::new(Ligacao { ponta: Mutex::new(ponta), interromper, terminou: Condvar::new() })))
    }

    fn operar<T>(
        &self,
        operacao: impl FnOnce(&mut S) -> io::Result<T>,
        acabou: impl FnOnce(&T) -> bool,
    ) -> io::Result<T> {
        let mut p = self.1.estado();
        if p.corte {
            return Err(ErrorKind::NotConnected.into());
        }
        let mut socket = p.socket.take().ok_or(ErrorKind::NotConnected)?;
        let limite = p.autorizacao.clone();
        drop(p);
        let fim = limite.clone().unwrap_or_else(Limite::de_io);
        let resultado = (|| {
            // Na autorização, recalcule o saldo antes de cada leitura,
            // escrita e descarga. Ao entregar o fluxo, voltam os prazos de E/S.
            socket.prazos(Prazos { leitura: IO, escrita: IO, limite: limite.clone() })?;
            if let Some(l) = &limite {
                l.fatia().map_err(|_| ErrorKind::TimedOut)?;
            }
            if self.1.estado().corte {
                return Err(ErrorKind::NotConnected.into());
            }
            operacao(&mut socket)
        })();
        let definitivo = match &resultado {
            Ok(t) => acabou(t),
            Err(e) => !transitorio(e),
        };
        self.1.devolver(socket, definitivo, &fim);
        resultado
    }

    fn autorizar<T>(self, l: Limite, aprovar: impl FnOnce(Self) -> R<T>) -> R<T> {
        l.fatia()?;
        let ligacao = self.1.clone();
        {
            let mut p = ligacao.estado();
            if p.corte {
                return Err(Recusado);
            }
            p.autorizacao = Some(l.clone());
        }
        let sessao = aprovar(self);
        let resultado = l.fatia().and_then(|_| {
            let mut p = ligacao.estado();
            p.autorizacao = None;
            if p.corte {
                return Err(Recusado);
            }
            sessao
        });
        if resultado.is_err() {
            ligacao.sinalizar();
            ligacao.recolher();
        }
        resultado
    }
}

impl<S: Soquete> Read for Fluxo<S> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if b.is_empty() {
            return Ok(0);
        }
        match self.operar(|socket| socket.read(b), |&n| n == 0) {
            Ok(0) => (),
            Err(e) if !transitorio(&e) => (),
            outro => return outro,
        }
        self.1.recolher();
        let mut p = self.1.estado();
        if p.falha {
            return Err(ErrorKind::Other.into());
        }
        if !p.fim {
            // A outra linha ainda está transferindo os bytes já recebidos.
            return Err(ErrorKind::WouldBlock.into());
        }
        p.sobra.read(b)
    }
}

impl<S: Soquete> Write for Fluxo<S> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.operar(|s| s.write(b), |_| false)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.operar(|s| s.flush(), |_| false)
    }
}

type Aberto<S> = (Aparelho, Weak<Ligacao<S>>);

struct Estado<W: Winsock> {
    escuta: Option<W::Escuta>,
    // Só o anúncio pode ficar pendente de retirada quando o serviço cai.
    registro: Option<Arc<W::Registro>>,
    alterando: bool,
    encerrado: bool,
    geracao: u64,
    perdas: usize,
    fila: Option<VecDeque<Fluxo<W::Socket>>>,
    pedidos: HashMap<Aparelho, Arc<()>>,
    abertos: Vec<Aberto<W::Socket>>,
    // Uma aceitação só descobre a origem no retorno da API. Anotar o
    // corte até saírem as aceitações iniciadas antes dele.
    aceitando: usize,
    ultimo_corte: u64,
    cortes: HashMap<Aparelho, u64>,
}

impl<W: Winsock> Estado<W> {
    fn escuta(&self) -> R<&W::Escuta> {
        self.escuta.as_ref().ok_or(Indisponivel)
    }

    fn lembrar(&mut self, f: &Fluxo<W::Socket>) {
        self.abertos.retain(|(_, p)| p.strong_count() > 0);
        self.abertos.push((f.0, Arc::downgrade(&f.1)));
    }

    fn separar(&mut self, alvo: Option<Aparelho>) -> Vec<Arc<Ligacao<W::Socket>>> {
        let mut cortes = Vec::new();
        let manter = |d: Aparelho| alvo.is_some_and(|a| a != d);
        self.pedidos.retain(|d, _| manter(*d));
        self.abertos.retain(|(d, fraca)| {
            let Some(ponta) = fraca.upgrade() else { return false };
            if manter(*d) {
                return true;
            }
            // Uma nova tentativa de encerrar também deve enxergar as
            // operações cujo corte ainda não terminou.
            cortes.push(ponta);
            true
        });
        if let Some(fila) = &mut self.fila {
            fila.retain(|f| manter(f.0));
        }
        cortes
    }

    fn invalidar(&mut self) -> Vec<Arc<Ligacao<W::Socket>>> {
        self.geracao = self.geracao.wrapping_add(1);
        self.escuta = None;
        self.separar(None)
    }
}

struct Centro<W: Winsock> {
    estado: Mutex<Estado<W>>,
    avisos: Condvar,
}

impl<W: Winsock> Centro<W> {
    fn estado(&self) -> R<MutexGuard<'_, Estado<W>>> {
        self.estado.lock().map_err(|p| {
            let cortes = p.into_inner().invalidar();
            self.cortar_fora_da_trava(&cortes);
            Indisponivel
        })
    }

    fn cortar_fora_da_trava(&self, cortes: &[Arc<Ligacao<W::Socket>>]) {
        self.avisos.notify_all();
        // Sinalizar todas antes de aguardar qualquer uma.
        for ligacao in cortes {
            ligacao.sinalizar();
        }
        for ligacao in cortes {
            ligacao.recolher();
        }
    }

    fn cortar_ate(&self, cortes: Vec<Arc<Ligacao<W::Socket>>>, l: &Limite) -> R<()> {
        self.cortar_fora_da_trava(&cortes);
        for ligacao in cortes {
            ligacao.aguardar(l)?;
        }
        Ok(())
    }

    // Uma falha tardia de uma chamada anterior não derruba o serviço
    // que já voltou. Só a geração que iniciou a chamada pode cair.
    fn conferir<T>(&self, geracao: u64, resultado: R<T>) -> R<T> {
        if matches!(resultado, Err(Indisponivel)) {
            let mut e = self.estado()?;
            if e.geracao == geracao {
                let cortes = e.invalidar();
                drop(e);
                self.cortar_fora_da_trava(&cortes);
            }
        }
        resultado
    }
}

pub struct Adaptador<W: Winsock> {
    api: Arc<W>,
    centro: Arc<Centro<W>>,
}

pub struct Receptor<W: Winsock>(Arc<Centro<W>>, Arc<W>);

impl<W: Winsock> Adaptador<W> {
    pub fn novo(api: Arc<W>) -> (Self, Receptor<W>) {
        let estado = Mutex::new(Estado {
            escuta: None,
            registro: None,
            alterando: false,
            encerrado: false,
            geracao: 0,
            perdas: 0,
            fila: Some(VecDeque::new()),
            pedidos: HashMap::new(),
            abertos: Vec::new(),
            aceitando: 0,
            ultimo_corte: 0,
            cortes: HashMap::new(),
        });
        let centro = Arc::new(Centro { estado, avisos: Condvar::new() });
        (Self { api: api.clone(), centro: centro.clone() }, Receptor(centro, api))
    }

    pub fn anunciar(&self, l: Limite) -> R<()> {
        l.fatia()?;
        let mut e = self.centro.estado()?;
        if e.encerrado {
            return Err(Indisponivel);
        }
        if e.escuta.is_some() {
            let geracao = e.geracao;
            drop(e);
            self.centro.conferir(geracao, self.api.disponivel(&l))?;
            let e = self.centro.estado()?;
            return if e.geracao == geracao { Ok(()) } else { Err(Indisponivel) };
        }
        if e.alterando {
            return Err(Recusado);
        }
        e.alterando = true;
        let geracao = e.geracao;
        let mut registro = e.registro.take();
        drop(e);

        // Uma única transação de registro, sem manter a trava em chamadas
        // do sistema. Um aviso de queda neste intervalo invalida a resposta.
        let resultado = (|| {
            if let Some(anterior) = &registro {
                self.api.retirar(anterior, UUID, &l)?;
                registro = None;
            }
            let escuta = self.api.escutar(true, &l)?;
            l.fatia()?;
            registro = Some(Arc::new(self.api.publicar(&escuta, "Rustinho", UUID, &l)?));
            l.fatia()?;
            Ok(escuta)
        })();
        let mut e = self.centro.estado()?;
        e.alterando = false;
        e.registro = registro;
        let escuta = resultado?;
        if e.geracao != geracao || e.encerrado {
            return Err(Indisponivel);
        }
        e.escuta = Some(escuta);
        Ok(())
    }

    pub fn encerrar(&self, l: Limite) -> R<()> {
        let mut e = self.centro.estado()?;
        e.encerrado = true;
        let cortes = e.invalidar();
        drop(e);
        self.centro.cortar_ate(cortes, &l)?;
        let mut e = self.centro.estado()?;
        if e.alterando {
            return Err(Recusado);
        }
        let Some(registro) = e.registro.clone() else { return Ok(()) };
        e.alterando = true;
        drop(e);
        let resultado = self.api.retirar(&registro, UUID, &l);
        let mut e = self.centro.estado()?;
        e.alterando = false;
        resultado?;
        e.registro = None;
        Ok(())
    }

    pub fn conectar<T>(&self, aparelho: Aparelho, l: Limite, aprovar: impl FnOnce(Fluxo<W::Socket>) -> R<T>) -> R<T> {
        self.anunciar(l.clone())?;
        let mut e = self.centro.estado()?;
        e.escuta()?;
        if e.pedidos.contains_key(&aparelho) {
            return Err(Recusado);
        }
        let pedido = Arc::new(());
        e.pedidos.insert(aparelho, pedido.clone());
        let geracao = e.geracao;
        drop(e);

        let resultado = (|| {
            if !self.api.pareado(aparelho, &l)? {
                return Err(AparelhoNaoPareado);
            }
            l.fatia()?;
            let (destino, socket) = self.api.conectar(aparelho, UUID, true, &l)?;
            l.fatia()?;
            if destino != aparelho {
                return Err(Recusado);
            }
            Fluxo::novo(destino, socket)
        })();
        let resultado = self.centro.conferir(geracao, resultado);
        let mut e = self.centro.estado()?;
        if e.geracao != geracao {
            return Err(Indisponivel);
        }
        if !e.pedidos.get(&aparelho).is_some_and(|p| Arc::ptr_eq(p, &pedido)) {
            return Err(Recusado);
        }
        e.pedidos.remove(&aparelho);
        let fluxo = resultado?;
        e.lembrar(&fluxo);
        drop(e);
        fluxo.autorizar(l, aprovar)
    }

    pub fn aceitar(&self, l: Limite) -> R<()> {
        self.anunciar(l.clone())?;
        let mut e = self.centro.estado()?;
        let espera = W::espera(e.escuta()?);
        let geracao = e.geracao;
        let inicio = e.ultimo_corte;
        e.aceitando += 1;
        drop(e);
        let resultado = (|| {
            let (origem, socket) = self.api.aceitar(espera, &l)?;
            l.fatia()?;
            if !self.api.pareado(origem, &l)? {
                return Err(AparelhoNaoPareado);
            }
            let fluxo = Fluxo::novo(origem, socket)?;
            l.fatia()?;
            Ok(fluxo)
        })();
        let resultado = self.centro.conferir(geracao, resultado);
        let mut e = self.centro.estado()?;
        e.aceitando -= 1;
        let cortado = resultado.as_ref().is_ok_and(|f| e.cortes.get(&f.0).is_some_and(|&id| id > inicio));
        if e.aceitando == 0 {
            e.cortes.clear();
            e.ultimo_corte = 0;
        }
        if e.geracao != geracao || e.escuta.is_none() {
            return Err(Indisponivel);
        }
        let fluxo = resultado?;
        if cortado {
            return Err(Recusado);
        }
        if e.fila.as_ref().is_none_or(|fila| fila.len() >= FILA) {
            e.perdas = e.perdas.saturating_add(1);
            return Err(Recusado);
        }
        e.lembrar(&fluxo);
        e.fila.as_mut().ok_or(Recusado)?.push_back(fluxo);
        self.centro.avisos.notify_one();
        Ok(())
    }

    pub fn perdas(&self) -> R<usize> {
        Ok(self.centro.estado()?.perdas)
    }

    pub fn desligar(&self, aparelho: Aparelho) -> R<()> {
        let mut e = self.centro.estado()?;
        if e.aceitando > 0 {
            e.ultimo_corte = e.ultimo_corte.saturating_add(1);
            let id = e.ultimo_corte;
            e.cortes.insert(aparelho, id);
        }
        let cortes = e.separar(Some(aparelho));
        drop(e);
        self.centro.cortar_ate(cortes, &Limite::de_io())
    }

    pub fn queda(&self) -> R<()> {
        let cortes = self.centro.estado()?.invalidar();
        self.centro.cortar_ate(cortes, &Limite::de_io())
    }

    pub fn segurar_para_prova(&self, prova: impl FnOnce()) {
        if let Ok(_guarda) = self.centro.estado() {
            prova();
        }
    }
}

impl<W: Winsock> Drop for Adaptador<W> {
    fn drop(&mut self) {
        let l = Limite::de_io();
        let _ = self.encerrar(l);
    }
}

impl<W: Winsock> Receptor<W> {
    pub fn receber<T>(&self, l: Limite, aprovar: impl FnOnce(Fluxo<W::Socket>) -> R<T>) -> R<T> {
        let mut e = self.0.estado()?;
        let geracao = e.geracao;
        loop {
            e.escuta()?;
            drop(e);
            self.0.conferir(geracao, self.1.disponivel(&l))?;
            e = self.0.estado()?;
            e.escuta()?;
            if e.geracao != geracao {
                return Err(Indisponivel);
            }
            let fatia = l.fatia()?;
            if let Some(f) = e.fila.as_mut().ok_or(Indisponivel)?.pop_front() {
                drop(e);
                return f.autorizar(l, aprovar);
            }
            e = self.0.avisos.wait_timeout(e, fatia).map_err(|_| Indisponivel)?.0;
        }
    }
}

impl<W: Winsock> Drop for Receptor<W> {
    fn drop(&mut self) {
        if let Ok(mut e) = self.0.estado() {
            e.fila = None;
        }
    }
}
