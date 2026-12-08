//! O relógio em milissegundos e o erro de rede da troca.
//!
//! Parte do `troca::sync`. T006b (D15): a cifra da senha da rede (as chaves tiradas da senha por Argon2id, o porteiro
//! contra os sais novos, cifrar e decifrar as mensagens e os anúncios do protocolo 3) saiu com o protocolo 3. A troca
//! fala só pelo canal autenticado do protocolo 4 (`protocolo4::canal`).

use super::*;

pub(super) fn agora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

// 010 (T024a, V7 do 26a, com a emenda E-99): o erro de rede vira uma frase pelo tipo do erro. O texto do sistema
// ("Connection refused (os error 111)") vai só ao registro.
/// O outro caixa não atendeu (desligado, fora da rede, sem o Rustinho aberto).
pub(crate) const TEXTO_REDE_NAO_RESPONDEU: &str =
    "O outro computador não respondeu. Veja se ele está ligado e na mesma rede.";
/// A conexão caiu no meio.
pub(crate) const TEXTO_REDE_CAIU: &str = "A conexão com o outro computador caiu. Veja o cabo ou o Wi-Fi dos dois.";
/// Este computador está sem rede.
pub(crate) const TEXTO_REDE_SEM_REDE: &str = "Este computador está sem rede. Veja o cabo ou o Wi-Fi.";
/// Outro erro de rede, sem causa que a pessoa resolva.
pub(crate) const TEXTO_REDE_OUTRO: &str =
    "Não deu para falar com o outro computador agora. Tente de novo; se continuar, avise o suporte.";

/// A frase de um erro de rede pelo tipo.
pub(crate) fn frase_da_rede(k: std::io::ErrorKind) -> &'static str {
    use std::io::ErrorKind as K;
    match k {
        K::ConnectionRefused | K::TimedOut | K::HostUnreachable | K::WouldBlock | K::NotConnected => {
            TEXTO_REDE_NAO_RESPONDEU
        }
        K::ConnectionReset | K::ConnectionAborted | K::BrokenPipe | K::UnexpectedEof | K::WriteZero => TEXTO_REDE_CAIU,
        K::NetworkUnreachable | K::NetworkDown | K::AddrNotAvailable => TEXTO_REDE_SEM_REDE,
        _ => TEXTO_REDE_OUTRO,
    }
}

/// O erro de rede ao conectar: o detalhe vai ao registro (uma vez por tipo enquanto ele não mudar; E-99, M-4) e a
/// tela recebe a frase.
pub(super) fn rede(e: std::io::Error) -> Erro {
    crate::registro::anotar_limitado(
        &format!("rede:{:?}", e.kind()),
        &format!("troca de dados: falha ao conectar: {e}"),
    );
    Erro::validacao(frase_da_rede(e.kind()))
}

#[cfg(test)]
mod testes {
    use super::*;

    /// 010 (T024a, T13): cada tipo de erro de rede cai na sua frase.
    #[test]
    fn t024a_frase_da_rede_por_tipo() {
        use std::io::ErrorKind as K;
        for k in [K::ConnectionRefused, K::TimedOut, K::HostUnreachable, K::WouldBlock, K::NotConnected] {
            assert_eq!(frase_da_rede(k), TEXTO_REDE_NAO_RESPONDEU, "{k:?}");
        }
        for k in [K::ConnectionReset, K::ConnectionAborted, K::BrokenPipe, K::UnexpectedEof, K::WriteZero] {
            assert_eq!(frase_da_rede(k), TEXTO_REDE_CAIU, "{k:?}");
        }
        for k in [K::NetworkUnreachable, K::NetworkDown, K::AddrNotAvailable] {
            assert_eq!(frase_da_rede(k), TEXTO_REDE_SEM_REDE, "{k:?}");
        }
        for k in [K::Other, K::PermissionDenied, K::InvalidData, K::AddrInUse, K::Interrupted] {
            assert_eq!(frase_da_rede(k), TEXTO_REDE_OUTRO, "{k:?}");
        }
    }

    /// 010 (T024a, T8; V7 do 26a com a emenda E-99): o erro de rede vira uma frase pelo tipo do erro, sem o texto do
    /// sistema ("Connection refused", "os error"); o detalhe vai ao registro ("troca de dados: falha ao conectar: {e}").
    #[test]
    fn t024a_erro_de_rede_vira_frase_pelo_tipo_e_o_detalhe_vai_ao_registro() {
        use std::io::ErrorKind as K;
        let casos = [
            (
                K::ConnectionRefused,
                "Connection refused (os error 111)",
                "O outro computador não respondeu. Veja se ele está ligado e na mesma rede.",
            ),
            (
                K::NetworkUnreachable,
                "Network is unreachable (os error 101)",
                "Este computador está sem rede. Veja o cabo ou o Wi-Fi.",
            ),
            (
                K::ConnectionReset,
                "Connection reset by peer (os error 104)",
                "A conexão com o outro computador caiu. Veja o cabo ou o Wi-Fi dos dois.",
            ),
            (
                K::Other,
                "erro estranho do sistema (os error 99)",
                "Não deu para falar com o outro computador agora. Tente de novo; se continuar, avise o suporte.",
            ),
        ];
        for (tipo, sistema, frase) in casos {
            // Um texto único por caso (B-6): a contagem do registro não se mistura com a de outros testes.
            let detalhe = format!("{sistema} {}", crate::tempo::novo_id());
            let e = rede(std::io::Error::new(tipo, detalhe.clone()));
            let na_tela = e.to_string();
            assert_eq!(na_tela, frase, "{tipo:?}");
            assert_eq!(e.para_a_tela(), frase, "{tipo:?}: é uma frase para a tela (validação)");
            assert!(!na_tela.contains("os error") && !na_tela.contains("Falha na rede"), "{tipo:?}: {na_tela}");
            assert_eq!(
                crate::registro::ler_teste_contagem(&format!("troca de dados: falha ao conectar: {detalhe}")),
                1,
                "{tipo:?}: o detalhe não foi ao registro"
            );
        }
    }
}
