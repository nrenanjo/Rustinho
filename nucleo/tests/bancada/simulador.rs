use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};

use super::super::{Bancada, Duplex, Lado, Sistema, Uuid};

struct Radio {
    sistema: Sistema,
    anuncio: Option<Uuid>,
}

pub(super) struct Radios([Radio; 2]);

impl Radios {
    pub(super) fn novo(sistemas: [Sistema; 2]) -> Self {
        Self(sistemas.map(|sistema| Radio { sistema, anuncio: None }))
    }
}

impl Bancada for Radios {
    fn sistema(&self, lado: Lado) -> Sistema {
        self.0[lado.indice()].sistema
    }

    fn anunciar(&mut self, lado: Lado, uuid: Uuid) {
        self.0[lado.indice()].anuncio = Some(uuid);
    }

    fn descobrir(&self, lado: Lado, uuid: Uuid) -> Option<Lado> {
        let outro = lado.outro();
        (self.0[outro.indice()].anuncio == Some(uuid)).then_some(outro)
    }

    fn conectar(
        &self,
        origem: Lado,
        uuid: Uuid,
        fragmento: NonZeroUsize,
        bytes_ate_o_corte: NonZeroUsize,
    ) -> io::Result<Duplex> {
        let destino = self.descobrir(origem, uuid).ok_or(io::ErrorKind::NotFound)?;
        let enlace = Arc::new(Mutex::new(Enlace {
            filas: Default::default(),
            origem,
            restantes: bytes_ate_o_corte.get(),
            fechado: false,
        }));
        Ok((
            Box::new(Ponta { lado: origem, fragmento, enlace: Arc::clone(&enlace) }),
            Box::new(Ponta { lado: destino, fragmento, enlace }),
        ))
    }
}

struct Enlace {
    filas: [VecDeque<u8>; 2],
    origem: Lado,
    restantes: usize,
    fechado: bool,
}

struct Ponta {
    lado: Lado,
    fragmento: NonZeroUsize,
    enlace: Arc<Mutex<Enlace>>,
}

impl Read for Ponta {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut enlace = self.enlace.lock().unwrap();
        let fechado = enlace.fechado;
        let fila = &mut enlace.filas[self.lado.indice()];
        let n = buf.len().min(self.fragmento.get()).min(fila.len());
        if n == 0 && !fechado {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        for (destino, byte) in buf.iter_mut().zip(fila.drain(..n)) {
            *destino = byte;
        }
        Ok(n)
    }
}

impl Write for Ponta {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut enlace = self.enlace.lock().unwrap();
        if enlace.fechado {
            return Err(io::ErrorKind::BrokenPipe.into());
        }

        let mut n = buf.len().min(self.fragmento.get());
        if self.lado == enlace.origem {
            n = n.min(enlace.restantes);
            enlace.restantes -= n;
            enlace.fechado = enlace.restantes == 0;
        }
        enlace.filas[self.lado.outro().indice()].extend(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Ponta {
    fn drop(&mut self) {
        if let Ok(mut enlace) = self.enlace.lock() {
            enlace.fechado = true;
        }
    }
}
