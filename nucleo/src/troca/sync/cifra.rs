//! O relógio em milissegundos e o erro de rede da troca.
//!
//! Parte do `troca::sync`. T006b (D15): a cifra da senha da rede (as chaves tiradas da senha por Argon2id, o porteiro
//! contra os sais novos, cifrar e decifrar as mensagens e os anúncios do protocolo 3) saiu com o protocolo 3. A troca
//! fala só pelo canal autenticado do protocolo 4 (`protocolo4::canal`).

use super::*;

pub(super) fn agora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub(super) fn rede(e: std::io::Error) -> Erro {
    Erro::validacao(format!("Falha na rede: {e}"))
}
