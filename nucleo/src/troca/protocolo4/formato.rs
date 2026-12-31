//! 0.9.19 Beta, fase B (010, T003; doc 23 v15, desenho da fase B v6 §3.0, E11, G2, F9): a codificação canônica, o
//! resumo e os domínios dos itens assinados da loja (a linha-raiz, as contas de gerente, o registro plano).
//!
//! **Os bytes canônicos** (§3.0):
//! - os inteiros em `u32` big-endian; os bool num byte (0 ou 1);
//! - o texto com o tamanho `u32` na frente (o [`Corpo::texto`]); as datas são texto RFC 3339;
//! - as chaves, os ids e os resumos com 32 bytes fixos ("nenhum" são 32 zeros, [`NENHUM`]); o `loja_id` é texto (F9);
//! - as listas com a contagem `u32` na frente, os itens em ordem crescente e sem repetição. Uma lista fora disso é
//!   descartada ([`lista_canonica`]).
//!
//! **O resumo** de qualquer item é o SHA-256 de `"rustinho/resumo\0" || domínio || corpo`, sem as assinaturas
//! ([`resumo`]). **A assinatura** é Ed25519 sobre `domínio || corpo` ([`assinar`], [`conferir`]); ela é determinística
//! (o mesmo corpo da mesma chave dá a mesma assinatura).
//!
//! **Os 9 domínios** (G2; 010, T014: o `LivresLoja` da fase A, desenho A §4.3): os 8 de assinatura ([`DominioBeta`]) e
//! o `rustinho/conta/cadeados\0`, só de resumo, nunca assinado ([`DOMINIO_CADEADOS`]; H9: ele não leva o prefixo
//! `rustinho/resumo\0` de propósito: o domínio próprio já começa diferente de todos os outros resumos). Todos terminam
//! em `\0`, então nenhum é começo de outro.

use ring::signature::{self, Ed25519KeyPair};
use sha2::{Digest, Sha256};

use super::{Assinatura, Chave};

/// Um resumo (SHA-256) ou um id de conta: 32 bytes.
pub type Resumo = [u8; 32];

/// "Nenhum" (sem criador, sem conta substituída): 32 zeros.
pub const NENHUM: [u8; 32] = [0; 32];

/// O prefixo de todo resumo de item (§3.0).
pub const PREFIXO_RESUMO: &[u8] = b"rustinho/resumo\0";

/// O domínio só de resumo do conjunto de cadeados de uma criação (G2, H9). Nunca é assinado.
pub const DOMINIO_CADEADOS: &[u8] = b"rustinho/conta/cadeados\0";

/// Os 8 domínios de assinatura da Beta (E11; o `LivresLoja` entra na fase A). Os nomes são fixos: mudar um muda todos
/// os resumos e assinaturas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DominioBeta {
    /// A linha-raiz da loja (assinada pela chave da loja).
    LojaRaiz,
    /// A criação de uma conta de gerente (a loja, o criador e a chave nova).
    ContaCriacao,
    /// Um evento da corrente de uma conta (a chave própria dela).
    ContaEvento,
    /// A autorização da loja para um caixa atender um convite.
    Autorizacao,
    /// A aprovação (a): a loja aprova um computador.
    AprovacaoLoja,
    /// A aprovação (b): o caixa que atendeu aprova o computador novo, com a autorização.
    AprovacaoAtendente,
    /// A retirada em lista, pela loja.
    RetiradaLoja,
    /// 010 (T014; desenho A §4.3, M-1, DA6): a lista de ações liberadas para todos (o item `livres` do registro plano),
    /// assinada pela loja e pela conta que agiu.
    LivresLoja,
}

impl DominioBeta {
    /// Todos, na ordem da declaração.
    pub const TODOS: [DominioBeta; 8] = [
        DominioBeta::LojaRaiz,
        DominioBeta::ContaCriacao,
        DominioBeta::ContaEvento,
        DominioBeta::Autorizacao,
        DominioBeta::AprovacaoLoja,
        DominioBeta::AprovacaoAtendente,
        DominioBeta::RetiradaLoja,
        DominioBeta::LivresLoja,
    ];

    /// A marca do domínio (com o `\0` no fim).
    pub fn marca(self) -> &'static [u8] {
        match self {
            DominioBeta::LojaRaiz => b"rustinho/loja/raiz\0",
            DominioBeta::ContaCriacao => b"rustinho/conta/criacao\0",
            DominioBeta::ContaEvento => b"rustinho/conta/evento\0",
            DominioBeta::Autorizacao => b"rustinho/autorizacao\0",
            DominioBeta::AprovacaoLoja => b"rustinho/aprovacao/loja\0",
            DominioBeta::AprovacaoAtendente => b"rustinho/aprovacao/atendente\0",
            DominioBeta::RetiradaLoja => b"rustinho/retirada/loja\0",
            DominioBeta::LivresLoja => b"rustinho/loja/livres\0",
        }
    }
}

/// O resumo de um item: SHA-256 de `PREFIXO_RESUMO || domínio || corpo` (o corpo é sem as assinaturas).
pub fn resumo(dominio: DominioBeta, corpo: &[u8]) -> Resumo {
    let mut h = Sha256::new();
    h.update(PREFIXO_RESUMO);
    h.update(dominio.marca());
    h.update(corpo);
    h.finalize().into()
}

/// Assina `domínio || corpo` com `par`.
pub fn assinar(par: &Ed25519KeyPair, dominio: DominioBeta, corpo: &[u8]) -> Assinatura {
    let mut mensagem = Vec::with_capacity(dominio.marca().len() + corpo.len());
    mensagem.extend_from_slice(dominio.marca());
    mensagem.extend_from_slice(corpo);
    let mut saida = [0u8; 64];
    saida.copy_from_slice(par.sign(&mensagem).as_ref());
    saida
}

#[cfg(test)]
thread_local!(static CONFERENCIAS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });

/// Só nos testes: quantas assinaturas esta thread já conferiu (revisão 24, A2: medir o que se confere com a gravação
/// reservada).
#[cfg(test)]
pub(crate) fn conferencias() -> u64 {
    CONFERENCIAS.with(|c| c.get())
}

#[cfg(test)]
thread_local! {
    /// As contas já feitas, pelo resumo de tudo o que entrou nelas. Só quem chama [`lembrar_contas`] usa.
    static JA_FEITAS: std::cell::RefCell<Option<std::collections::HashMap<Resumo, Resumo>>> =
        const { std::cell::RefCell::new(None) };
}

/// Só no sorteio dos cadastros, que recalcula o mesmo registro centenas de vezes: nesta thread, uma assinatura já conferida e
/// uma chave já derivada não são refeitas.
#[cfg(test)]
pub(crate) fn lembrar_contas() {
    JA_FEITAS.set(Some(Default::default()));
}

#[cfg(test)]
fn da_conta(partes: &[&[u8]]) -> Resumo {
    let mut h = Sha256::new();
    for p in partes {
        h.update((p.len() as u64).to_be_bytes());
        h.update(p);
    }
    h.finalize().into()
}

#[cfg(test)]
pub(crate) fn conta_ja_feita(partes: &[&[u8]]) -> Option<Resumo> {
    JA_FEITAS.with_borrow(|m| m.as_ref()?.get(&da_conta(partes)).copied())
}

#[cfg(test)]
pub(crate) fn guardar_conta(partes: &[&[u8]], resultado: Resumo) {
    JA_FEITAS.with_borrow_mut(|m| m.as_mut().map(|m| m.insert(da_conta(partes), resultado)));
}

/// A assinatura de `domínio || corpo` pela chave pública `publica` confere?
pub fn conferir(dominio: DominioBeta, publica: &Chave, corpo: &[u8], assinatura: &Assinatura) -> bool {
    #[cfg(test)]
    CONFERENCIAS.with(|c| c.set(c.get() + 1));
    let mut mensagem = Vec::with_capacity(dominio.marca().len() + corpo.len());
    mensagem.extend_from_slice(dominio.marca());
    mensagem.extend_from_slice(corpo);
    #[cfg(test)]
    if let Some(r) = conta_ja_feita(&[publica, &mensagem, assinatura]) {
        return r[0] == 1;
    }
    let confere = signature::UnparsedPublicKey::new(&signature::ED25519, publica).verify(&mensagem, assinatura).is_ok();
    #[cfg(test)]
    guardar_conta(&[publica, &mensagem, assinatura], [u8::from(confere); 32]);
    confere
}

/// T023 (parecer 112, B-2): a frase da tela quando um item passa do tamanho máximo na origem (os números vão só ao
/// registro de falhas).
pub const TEXTO_ITEM_GRANDE_DEMAIS: &str =
    "O que foi digitado ficou grande demais para ser guardado. Use um nome ou um motivo mais curto e tente de novo.";

/// A recusa de um item acima de `maximo` bytes na origem: a frase segura na tela e os números no registro.
pub fn recusa_por_tamanho(o_que: &str, bytes: usize, maximo: usize) -> crate::erro::Erro {
    crate::registro::anotar(&format!("{o_que}: {bytes} bytes; o máximo é {maximo}"));
    crate::erro::Erro::validacao(TEXTO_ITEM_GRANDE_DEMAIS)
}

/// Os tamanhos máximos de cada item, em bytes do JSON como ele viaja (doc 23 §4.2 v15, V10-A1, V11-B1, B2, V12-B2). Acima
/// deles, o item é recusado na origem e descartado (e contado) na chegada. Os números do doc 23 já têm 25% de folga
/// sobre os campos; os testes da T003 (as contas) e da T004 (o registro plano) medem o pior caso de cada um.
pub mod tamanho {
    /// A criação de uma conta: 4 KB.
    pub const CRIACAO: usize = 4_000;
    /// Um evento com o conjunto de cadeados: 2,5 KB.
    pub const CADEADOS: usize = 2_500;
    /// 010 (T014; desenho A §4.1, doc 23 §4.2): "passar vagas", 1 KB.
    pub const PASSAR_VAGAS: usize = 1_000;
    /// "Aceitar vagas", 1,5 KB.
    pub const ACEITAR_VAGAS: usize = 1_500;
    /// Cada uma das saídas ("deixar de ser gerente" e "sair da loja"), 8 KB.
    pub const SAIDA: usize = 8_000;
    /// O maior dos tipos de evento que este programa conhece (a saída, desde a fase A). Acima dele, um evento nem é
    /// lido; abaixo, vale o máximo do tipo.
    pub const EVENTO_MAIOR: usize = SAIDA;
    /// O item `livres` do registro plano (desenho A §4.3): 2 KB.
    pub const LIVRES: usize = 2_000;
    /// Uma aprovação (com a autorização e o nome): 2 KB (I10: a T004 mede o pior caso com o nome em UTF-8).
    pub const APROVACAO: usize = 2_000;
    /// Uma retirada: 0,6 KB mais 0,1 KB por chave (no máximo 32 chaves, 3,8 KB).
    pub const RETIRADA_BASE: usize = 600;
    pub const RETIRADA_POR_CHAVE: usize = 100;
    pub const RETIRADA_CHAVES_MAXIMAS: usize = 32;
    /// O motivo de uma retirada: até 200 bytes (e não caracteres; V12-B2).
    pub const MOTIVO_BYTES: usize = 200;
}

/// A lista está em ordem estritamente crescente (sem repetição)? Uma lista fora disso é descartada (§3.0).
pub fn lista_canonica<T: Ord>(itens: &[T]) -> bool {
    itens.windows(2).all(|w| w[0] < w[1])
}

/// Os bytes canônicos de um corpo, campo a campo, na ordem.
#[derive(Default)]
pub struct Corpo(Vec<u8>);

impl Corpo {
    pub fn novo() -> Corpo {
        Corpo(Vec::with_capacity(256))
    }

    /// Um inteiro `u32` big-endian.
    pub fn numero(mut self, n: u32) -> Corpo {
        self.0.extend_from_slice(&n.to_be_bytes());
        self
    }

    /// Um bool num byte (0 ou 1).
    pub fn booleano(mut self, b: bool) -> Corpo {
        self.0.push(u8::from(b));
        self
    }

    /// Um texto com o tamanho `u32` na frente.
    pub fn texto(mut self, t: &str) -> Corpo {
        campo(&mut self.0, t.as_bytes());
        self
    }

    /// 32 bytes fixos (uma chave, um id, um resumo; "nenhum" são 32 zeros).
    pub fn fixo(mut self, b: &[u8; 32]) -> Corpo {
        self.0.extend_from_slice(b);
        self
    }

    /// Bytes de tamanho variável com o tamanho `u32` na frente (um cadeado).
    pub fn bytes(mut self, b: &[u8]) -> Corpo {
        campo(&mut self.0, b);
        self
    }

    /// Uma lista de itens de tamanho fixo (32 bytes; 16 nas `vistas` das saídas, T014), com a contagem `u32` na frente.
    /// Quem chama confere antes que ela é canônica ([`lista_canonica`]).
    pub fn lista<const N: usize>(mut self, itens: &[[u8; N]]) -> Corpo {
        self.0.extend_from_slice(&(itens.len() as u32).to_be_bytes());
        for i in itens {
            self.0.extend_from_slice(i);
        }
        self
    }

    pub fn fim(self) -> Vec<u8> {
        self.0
    }
}

/// `u32(tamanho) || bytes`: o `campo` de hoje (aprovados.rs), para bytes quaisquer.
pub fn campo(v: &mut Vec<u8>, b: &[u8]) {
    v.extend_from_slice(&(b.len() as u32).to_be_bytes());
    v.extend_from_slice(b);
}

/// O texto é uma data RFC 3339?
pub fn data_valida(t: &str) -> bool {
    time::OffsetDateTime::parse(t, &time::format_description::well_known::Rfc3339).is_ok()
}

/// O texto é um UUID na forma de hoje (36 caracteres, minúsculo, com os hífens)? O `loja_id` e o `usuario_id`
/// (doc 23 §4.2: "o `usuario_id` só no formato UUID").
pub fn uuid_valido(t: &str) -> bool {
    t.len() == 36 && uuid::Uuid::try_parse(t).is_ok_and(|u| u.hyphenated().to_string() == t)
}

/// Os campos de 32 e de 64 bytes (e de tamanho fixo `N`) em hexadecimal minúsculo no JSON.
pub mod hex_fixo {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer, const N: usize>(v: &[u8; N], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&super::super::hex(v))
    }

    pub fn deserialize<'de, D: Deserializer<'de>, const N: usize>(d: D) -> Result<[u8; N], D::Error> {
        let t = String::deserialize(d)?;
        super::super::de_hex::<N>(&t)
            .ok_or_else(|| serde::de::Error::custom("campo em hexadecimal com o tamanho errado"))
    }
}

/// 010 (T014): uma lista de campos de tamanho fixo `N` em hexadecimal minúsculo no JSON (as passagens de um "aceitar
/// vagas", as `vistas` das saídas). A ordem e a repetição são conferidas na forma do item, não aqui.
pub mod hex_lista {
    use serde::{Deserialize, Deserializer, Serializer};

    #[allow(clippy::ptr_arg)]
    pub fn serialize<S: Serializer, const N: usize>(v: &Vec<[u8; N]>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(v.iter().map(|b| super::super::hex(b)))
    }

    pub fn deserialize<'de, D: Deserializer<'de>, const N: usize>(d: D) -> Result<Vec<[u8; N]>, D::Error> {
        Vec::<String>::deserialize(d)?
            .iter()
            .map(|t| {
                super::super::de_hex::<N>(t)
                    .ok_or_else(|| serde::de::Error::custom("item em hexadecimal com o tamanho errado"))
            })
            .collect()
    }
}

/// O mesmo, num campo que pode faltar (`None`). A lista vazia é um campo presente, e não a falta dele.
pub mod hex_lista_opcional {
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer, const N: usize>(v: &Option<Vec<[u8; N]>>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => super::hex_lista::serialize(v, s),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>, const N: usize>(d: D) -> Result<Option<Vec<[u8; N]>>, D::Error> {
        super::hex_lista::deserialize(d).map(Some)
    }
}

/// Um campo opcional de 64 bytes (a assinatura do criador, que a primeira criação não tem).
pub mod hex_64_opcional {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<[u8; 64]>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(b) => s.serialize_some(&super::super::hex(b)),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<[u8; 64]>, D::Error> {
        match Option::<String>::deserialize(d)? {
            None => Ok(None),
            Some(t) => super::super::de_hex::<64>(&t)
                .map(Some)
                .ok_or_else(|| serde::de::Error::custom("assinatura em hexadecimal com o tamanho errado")),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// E11 e G2 (e T014, o `LivresLoja`): os 9 nomes são fixos, distintos, terminam em `\0` e nenhum é começo de outro.
    #[test]
    fn os_nove_dominios_sao_fixos_e_separados() {
        let nomes: Vec<&[u8]> = DominioBeta::TODOS.iter().map(|d| d.marca()).chain([DOMINIO_CADEADOS]).collect();
        assert_eq!(
            nomes,
            [
                &b"rustinho/loja/raiz\0"[..],
                b"rustinho/conta/criacao\0",
                b"rustinho/conta/evento\0",
                b"rustinho/autorizacao\0",
                b"rustinho/aprovacao/loja\0",
                b"rustinho/aprovacao/atendente\0",
                b"rustinho/retirada/loja\0",
                b"rustinho/loja/livres\0",
                b"rustinho/conta/cadeados\0",
            ]
        );
        for (i, a) in nomes.iter().enumerate() {
            assert!(a.ends_with(b"\0") && a.iter().filter(|&&c| c == 0).count() == 1);
            for (j, b) in nomes.iter().enumerate() {
                assert!(i == j || !b.starts_with(a), "um domínio é começo de outro");
            }
            // Nenhum domínio da Beta é começo do prefixo dos resumos (e vice-versa).
            assert!(!a.starts_with(PREFIXO_RESUMO) && !PREFIXO_RESUMO.starts_with(a));
        }
        // E os de hoje (protocolo 4) são outros.
        for d in DominioBeta::TODOS {
            assert!(!d.marca().starts_with(b"rustinho/p4/"));
        }
    }

    /// §3.0: os bytes canônicos, campo a campo.
    #[test]
    fn a_codificacao_canonica() {
        let c = Corpo::novo().numero(0x0102_0304).booleano(true).booleano(false).texto("ação").fixo(&[7; 32]).fim();
        let mut esperado = vec![1, 2, 3, 4, 1, 0, 0, 0, 0, 6];
        esperado.extend_from_slice("ação".as_bytes());
        esperado.extend_from_slice(&[7; 32]);
        assert_eq!(c, esperado);
        let l = Corpo::novo().lista(&[[1; 32], [2; 32]]).fim();
        assert_eq!(&l[..4], &[0, 0, 0, 2]);
        assert_eq!(l.len(), 4 + 64);
        // T014: a lista de 16 bytes (as `vistas`) tem a mesma forma.
        let v = Corpo::novo().lista(&[[3u8; 16]]).fim();
        assert_eq!(&v[..4], &[0, 0, 0, 1]);
        assert_eq!(v.len(), 4 + 16);
        assert!(lista_canonica(&[[1u8; 32], [2; 32]]));
        assert!(!lista_canonica(&[[2u8; 32], [1; 32]]), "fora de ordem");
        assert!(!lista_canonica(&[[1u8; 32], [1; 32]]), "repetida");
        assert!(lista_canonica::<[u8; 32]>(&[]));
    }

    /// O resumo leva o prefixo e o domínio: o mesmo corpo em dois domínios dá dois resumos. Resposta conhecida: o
    /// SHA-256 de `"rustinho/resumo\0rustinho/loja/raiz\0abc"` (calculado à parte, com o `hashlib` do Python).
    #[test]
    fn o_resumo_leva_o_prefixo_e_o_dominio() {
        assert_ne!(resumo(DominioBeta::LojaRaiz, b"abc"), resumo(DominioBeta::ContaCriacao, b"abc"));
        assert_eq!(
            super::super::hex(&resumo(DominioBeta::LojaRaiz, b"abc")),
            "289166870a2eb3de8260e84bfdb5d4486447d529c326264b0b69f2eda51b7f11"
        );
    }

    /// A assinatura é determinística e vale só no domínio e no corpo dela.
    #[test]
    fn a_assinatura_vale_so_no_dominio_e_no_corpo_dela() {
        let par = Ed25519KeyPair::from_seed_unchecked(&[9; 32]).unwrap();
        let mut publica = [0u8; 32];
        publica.copy_from_slice(ring::signature::KeyPair::public_key(&par).as_ref());
        let a = assinar(&par, DominioBeta::LojaRaiz, b"corpo");
        assert_eq!(a, assinar(&par, DominioBeta::LojaRaiz, b"corpo"), "determinística");
        assert!(conferir(DominioBeta::LojaRaiz, &publica, b"corpo", &a));
        assert!(!conferir(DominioBeta::ContaCriacao, &publica, b"corpo", &a), "outro domínio");
        assert!(!conferir(DominioBeta::LojaRaiz, &publica, b"corpo!", &a), "outro corpo");
        assert!(!conferir(DominioBeta::LojaRaiz, &[1; 32], b"corpo", &a), "outra chave");
    }

    #[test]
    fn datas_e_uuids() {
        assert!(data_valida("2026-11-28T12:00:00-03:00"));
        assert!(data_valida("2026-11-28T15:00:00Z"));
        assert!(!data_valida("28/11/2026"));
        assert!(uuid_valido("0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"));
        assert!(!uuid_valido("0193A1B2-C3D4-7E5F-8A9B-0C1D2E3F4A5B"), "maiúsculo não é a forma de hoje");
        assert!(!uuid_valido("0193a1b2c3d47e5f8a9b0c1d2e3f4a5b"), "sem os hífens");
        assert!(!uuid_valido("{0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b}"));
        assert!(!uuid_valido(""));
    }
}
