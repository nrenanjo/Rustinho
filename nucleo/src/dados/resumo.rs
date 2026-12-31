//! A soma de conferência dos textos guardados. Não depende de nenhum outro módulo: a ficha da peça, os rascunhos e o
//! backup usam a mesma.

use sha2::{Digest, Sha256};

/// Calcula o SHA-256 em hexadecimal minúsculo.
pub fn sha256_hex(texto: &str) -> String {
    Sha256::digest(texto.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}
