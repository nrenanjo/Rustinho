#![allow(unexpected_cfgs, reason = "A rodada ativa bt1_antes só no binário ANTES")]
use std::io::{self, Read, Write};
use std::num::NonZeroUsize;

pub(super) type Uuid = [u8; 16];
pub(super) const SERVICO: Uuid = 0x930c9a700498407b9521ff88bbf88ab9_u128.to_be_bytes();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sistema {
    Linux,
    Windows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lado {
    A,
    B,
}

impl Lado {
    pub(super) fn indice(self) -> usize {
        self as usize
    }

    pub(super) fn outro(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }
}

pub(super) trait Fluxo: Read + Write + Send + Sync {}
impl<T: Read + Write + Send + Sync> Fluxo for T {}

pub(super) type Duplex = (Box<dyn Fluxo>, Box<dyn Fluxo>);

pub(super) trait Bancada {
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
