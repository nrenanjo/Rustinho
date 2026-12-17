use std::io::{self, Read, Write};
use std::num::NonZeroUsize;

type Uuid = [u8; 16];
const SERVICO: Uuid = 0x930c9a700498407b9521ff88bbf88ab9_u128.to_be_bytes();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sistema {
    Linux,
    Windows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lado {
    A,
    B,
}

impl Lado {
    fn indice(self) -> usize {
        self as usize
    }

    fn outro(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }
}

trait Fluxo: Read + Write {}
impl<T: Read + Write> Fluxo for T {}

type Duplex = (Box<dyn Fluxo>, Box<dyn Fluxo>);

trait Bancada {
    fn sistema(&self, lado: Lado) -> Sistema;
    fn anunciar(&mut self, lado: Lado, uuid: Uuid);
    fn descobrir(&self, lado: Lado, uuid: Uuid) -> Option<Lado>;
    fn conectar(
        &self,
        origem: Lado,
        uuid: Uuid,
        fragmento: NonZeroUsize,
        bytes_ate_o_corte: NonZeroUsize,
    ) -> io::Result<Duplex>;
}

#[allow(unexpected_cfgs, reason = "A rodada ativa bt1_antes só no binário ANTES")]
mod bancada {
    use super::{Bancada, Sistema};

    #[cfg(not(bt1_antes))]
    mod simulador;

    pub(super) fn montar(caixas_aprovados: [Sistema; 2]) -> Option<Box<dyn Bancada>> {
        #[cfg(bt1_antes)]
        {
            let _ = caixas_aprovados;
            None
        }
        #[cfg(not(bt1_antes))]
        {
            Some(Box::new(simulador::Radios::novo(caixas_aprovados)))
        }
    }
}

fn conferir_b0(caixas_aprovados: [Sistema; 2]) {
    use io::ErrorKind::{BrokenPipe, NotFound, WouldBlock};
    use Lado::{A, B};

    let mut bancada = bancada::montar(caixas_aprovados).expect("BT1_SIMULADOR_AUSENTE");
    let fragmento = NonZeroUsize::new(2).unwrap();
    let corte = NonZeroUsize::new(5).unwrap();
    let desconhecido = [0; 16];
    for lado in [A, B] {
        assert_eq!(bancada.sistema(lado), caixas_aprovados[lado.indice()]);
        assert_eq!(bancada.descobrir(lado, SERVICO), None);
        assert!(matches!(
            bancada.conectar(lado, SERVICO, fragmento, corte),
            Err(erro) if erro.kind() == NotFound
        ));
    }

    bancada.anunciar(A, SERVICO);
    assert_eq!(bancada.descobrir(A, SERVICO), None, "ignora o rádio local");
    assert_eq!(bancada.descobrir(B, SERVICO), Some(A));
    bancada.anunciar(B, SERVICO);

    for origem in [A, B] {
        assert_eq!(bancada.descobrir(origem, desconhecido), None);
        assert!(matches!(
            bancada.conectar(origem, desconhecido, fragmento, corte),
            Err(erro) if erro.kind() == NotFound
        ));
        assert_eq!(bancada.descobrir(origem, SERVICO), Some(origem.outro()));

        let (mut a, mut b) = bancada.conectar(origem, SERVICO, fragmento, corte).unwrap();
        let mut buf = [0; 8];
        assert_eq!(b.read(&mut buf).unwrap_err().kind(), WouldBlock);
        assert_eq!(a.write(b"abcde+").unwrap(), 2, "BT1_FRAGMENTACAO_ESCRITA");
        assert_eq!(a.write(b"cde+").unwrap(), 2);
        assert_eq!(b.read(&mut buf).unwrap(), 2, "BT1_FRAGMENTACAO_LEITURA");
        assert_eq!(&buf[..2], b"ab");

        b.write_all(b"xyz").unwrap();
        assert_eq!(a.read(&mut buf).unwrap(), 2);
        assert_eq!(&buf[..2], b"xy");

        assert_eq!(a.write(b"e+").unwrap(), 1, "BT1_CORTE_PROGRAMADO");
        assert_eq!(a.write(b"+").unwrap_err().kind(), BrokenPipe);
        assert_eq!(b.write(b"+").unwrap_err().kind(), BrokenPipe);
        let mut resto = Vec::new();
        b.read_to_end(&mut resto).unwrap();
        assert_eq!(resto, b"cde");
        resto.clear();
        a.read_to_end(&mut resto).unwrap();
        assert_eq!(resto, b"z");
        assert_eq!(b.read(&mut buf).unwrap(), 0);
        assert_eq!(a.read(&mut buf).unwrap(), 0);
    }
}

#[test]
fn linux_linux() {
    conferir_b0([Sistema::Linux, Sistema::Linux]);
}

#[test]
fn windows_windows() {
    conferir_b0([Sistema::Windows, Sistema::Windows]);
}

#[test]
fn linux_windows() {
    conferir_b0([Sistema::Linux, Sistema::Windows]);
}
