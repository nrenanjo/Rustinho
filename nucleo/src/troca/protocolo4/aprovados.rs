//! O pedido de entrada de um computador novo (protocolo 4, D1 e I3): as duas chaves públicas dele, o identificador
//! `dispositivo` e a prova de posse das chaves privadas.
//!
//! T006b (P4): o registro assinado de antes (as tabelas `caixa_aprovado` e `caixa_retirado`, a raiz-caixa, a cadeia de
//! aprovações, o teto do registro e os dominadores) saiu com o modelo de cadeia. As tabelas ficam na estrutura, sem
//! escritor. O registro da Beta (as aprovações (a) e (b) e as retiradas assinadas pela loja e pela conta do gerente) é
//! o `registro_plano`, guardado pelo `guardado`.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{de_hex, hex, verificar, Assinatura, Chave, Dominio, Identidade};
use crate::erro::{Erro, Resultado};

mod serde_hex_32 {
    use super::*;
    pub fn serialize<S: Serializer>(v: &[u8; 32], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&hex(v))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 32], D::Error> {
        let t = String::deserialize(d)?;
        de_hex::<32>(&t).ok_or_else(|| serde::de::Error::custom("chave hex inválida (esperados 64 caracteres)"))
    }
}

mod serde_hex_64 {
    use super::*;
    pub fn serialize<S: Serializer>(v: &[u8; 64], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&hex(v))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 64], D::Error> {
        let t = String::deserialize(d)?;
        de_hex::<64>(&t).ok_or_else(|| serde::de::Error::custom("assinatura hex inválida (esperados 128 caracteres)"))
    }
}

/// Tamanho máximo do `dispositivo` (I3).
pub const DISPOSITIVO_MAXIMO: usize = 64;

/// Valida `dispositivo` (decisão I3): obrigatório no ingresso P4, forma canônica
/// (sem espaços nas pontas), até 64 caracteres ASCII seguros (`A-Z`, `a-z`, `0-9`, `-`, `_`).
pub fn validar_dispositivo(dispositivo: &str) -> Resultado<()> {
    if dispositivo.is_empty() {
        return Err(Erro::validacao("O pedido do caixa novo precisa informar o identificador deste caixa."));
    }
    if dispositivo != dispositivo.trim() || dispositivo.len() > DISPOSITIVO_MAXIMO {
        return Err(Erro::validacao("Identificador de dispositivo inválido no pedido do caixa."));
    }
    if !dispositivo.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(Erro::validacao("Identificador de dispositivo com caracteres inválidos no pedido do caixa."));
    }
    Ok(())
}

/// Valida forma canônica de `dispositivo` opcional (vazio aceito em linhas legadas 24–28).
fn dispositivo_canonico(dispositivo: &str) -> bool {
    dispositivo.is_empty()
        || (dispositivo == dispositivo.trim()
            && dispositivo.len() <= DISPOSITIVO_MAXIMO
            && dispositivo.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
}

/// O pedido de entrada de um caixa novo: as duas chaves públicas dele, o
/// identificador `dispositivo` (I3) e a prova de que ele tem as partes privadas
/// (assinatura Ed25519 no contexto [`Dominio::Pedido`]). O gerente confere o
/// [`Pedido::codigo`] na tela do caixa novo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pedido {
    #[serde(with = "serde_hex_32")]
    pub chave: Chave,
    #[serde(with = "serde_hex_32")]
    pub chave_troca: Chave,
    /// UUID do dispositivo (`dispositivo_id`, decisão I3). Vazio em pedidos legados.
    #[serde(default)]
    pub dispositivo: String,
    #[serde(with = "serde_hex_64")]
    pub assinatura: Assinatura,
}

impl Pedido {
    fn corpo(chave: &Chave, chave_troca: &Chave, dispositivo: &str) -> Vec<u8> {
        let mut v = Vec::with_capacity(64 + dispositivo.len() + 10);
        v.extend_from_slice(chave);
        v.extend_from_slice(chave_troca);
        if !dispositivo.is_empty() {
            v.extend_from_slice(b"\x01disp\0");
            campo(&mut v, dispositivo);
        }
        v
    }

    /// O pedido deste caixa vinculando criptograficamente `dispositivo` (I3).
    pub fn com_dispositivo(id: &Identidade, dispositivo: &str) -> Pedido {
        let (chave, chave_troca) = (id.publica(), id.publica_troca());
        let disp = dispositivo.trim().to_string();
        let corpo = Pedido::corpo(&chave, &chave_troca, &disp);
        Pedido { chave, chave_troca, dispositivo: disp, assinatura: id.assinar(Dominio::Pedido, &corpo) }
    }

    /// A assinatura confere (quem pediu tem a chave privada Ed25519 e ligou a
    /// ela esta chave X25519 e o `dispositivo` em forma canônica)?
    pub fn confere(&self) -> bool {
        dispositivo_canonico(&self.dispositivo)
            && verificar(
                Dominio::Pedido,
                &self.chave,
                &Pedido::corpo(&self.chave, &self.chave_troca, &self.dispositivo),
                &self.assinatura,
            )
    }

    /// 010 (T006a, G11): o código que o gerente confere, que cobre também o `dispositivo`. (T006b, P4: o código de
    /// antes, só das chaves, saiu.)
    pub fn codigo_beta(&self) -> String {
        super::registro_plano::codigo_do_pedido(&self.chave, &self.chave_troca, &self.dispositivo)
    }
}

fn campo(v: &mut Vec<u8>, texto: &str) {
    v.extend_from_slice(&(texto.len() as u32).to_be_bytes());
    v.extend_from_slice(texto.as_bytes());
}

#[cfg(test)]
mod testes {
    use super::*;

    /// O pedido exige a prova de posse: trocar a chave do canal, a chave de outro caixa com a prova de um terceiro ou o
    /// `dispositivo` amarrado derruba a prova; o código que o gerente confere muda com qualquer uma das três.
    #[test]
    fn pedido_exige_prova_de_posse_da_chave() {
        let c2 = Identidade::gerar().unwrap();
        let bom = Pedido::com_dispositivo(&c2, "disp-caixa-2");
        assert!(bom.confere());
        assert_eq!(bom.codigo_beta(), c2.codigo_de_pedido_beta("disp-caixa-2"));
        let mut trocado = bom.clone();
        trocado.chave_troca = Identidade::gerar().unwrap().publica_troca();
        assert!(!trocado.confere());
        assert_ne!(trocado.codigo_beta(), bom.codigo_beta());
        let mut alheio = Pedido::com_dispositivo(&Identidade::gerar().unwrap(), "disp-caixa-2");
        alheio.chave = c2.publica();
        assert!(!alheio.confere());
        let mut outro_disp = bom.clone();
        outro_disp.dispositivo = "disp-outro".into();
        assert!(!outro_disp.confere(), "o dispositivo vai assinado");
        assert_ne!(outro_disp.codigo_beta(), bom.codigo_beta());
        let ida = serde_json::to_value(&bom).unwrap();
        assert_eq!(serde_json::from_value::<Pedido>(ida).unwrap(), bom, "ida e volta em JSON");
    }

    /// I3: o `dispositivo` do pedido na forma canônica.
    #[test]
    fn dispositivo_na_forma_canonica() {
        assert!(validar_dispositivo("disp-caixa_2").is_ok());
        assert!(validar_dispositivo("").is_err());
        assert!(validar_dispositivo(" disp").is_err());
        assert!(validar_dispositivo(&"x".repeat(DISPOSITIVO_MAXIMO + 1)).is_err());
        assert!(validar_dispositivo("disp/2").is_err());
        let c = Identidade::gerar().unwrap();
        let mut p = Pedido::com_dispositivo(&c, "disp");
        p.dispositivo = "disp com espaço".into();
        assert!(!p.confere());
    }
}
