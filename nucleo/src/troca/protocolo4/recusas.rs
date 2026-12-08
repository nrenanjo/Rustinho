//! 0.9.19 Beta, fase B (010, T007, P3; doc 23 §4.2 v15, V9-B5, V10-B3, V11-B6): a memória das recusas **definitivas**.
//!
//! - Guarda, **na memória do processo**, a marca de até [`MEMORIA_MAXIMA`] itens recusados de vez (teto, tamanho,
//!   forma ou assinatura), para não conferi-los de novo a cada troca. Passando do máximo, sai a mais antiga.
//! - **A marca é o SHA-256 do item inteiro como viaja (com as assinaturas), e não o resumo do corpo:** uma cópia com
//!   a assinatura estragada tem o mesmo resumo da boa; marcar pelo resumo faria a cópia ruim barrar a boa (T006a).
//! - O que só **espera** o anterior (ou a conta) **não** entra: pode valer quando o que falta chegar.
//! - Não é guardada em disco: depois de reabrir o programa, tudo é conferido de novo (e recusado de novo).

use std::collections::{HashSet, VecDeque};
use std::sync::Mutex;

use sha2::{Digest, Sha256};

/// O máximo de marcas guardadas (doc 23 §4.2 v15: 10 mil).
pub const MEMORIA_MAXIMA: usize = 10_000;

/// A marca de um item: o SHA-256 do JSON inteiro dele.
pub type Marca = [u8; 32];

/// A marca do JSON de um item, como ele viaja.
pub fn marca(json: &str) -> Marca {
    Sha256::digest(json.as_bytes()).into()
}

/// Uma memória de recusas com teto: a mais antiga sai primeiro. T023 (parecer 112, B-5): o `Default` tem o teto
/// padrão ([`MEMORIA_MAXIMA`]), e não 0 (que não lembraria nada).
pub struct Memoria {
    ordem: VecDeque<Marca>,
    conjunto: HashSet<Marca>,
    maximo: usize,
}

impl Default for Memoria {
    fn default() -> Memoria {
        Memoria::nova(MEMORIA_MAXIMA)
    }
}

impl Memoria {
    pub fn nova(maximo: usize) -> Memoria {
        Memoria { ordem: VecDeque::new(), conjunto: HashSet::new(), maximo }
    }

    /// Lembra uma recusa definitiva (uma vez; passando do máximo, esquece a mais antiga).
    pub fn lembrar(&mut self, m: Marca) {
        if self.maximo == 0 || !self.conjunto.insert(m) {
            return;
        }
        self.ordem.push_back(m);
        while self.ordem.len() > self.maximo {
            if let Some(velha) = self.ordem.pop_front() {
                self.conjunto.remove(&velha);
            }
        }
    }

    /// Este item já foi recusado de vez?
    pub fn recusado(&self, m: &Marca) -> bool {
        self.conjunto.contains(m)
    }

    pub fn len(&self) -> usize {
        self.ordem.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ordem.is_empty()
    }
}

/// A memória do processo (uma só: o serviço é o único dono do banco).
static MEMORIA: Mutex<Option<Memoria>> = Mutex::new(None);

fn com<R>(f: impl FnOnce(&mut Memoria) -> R) -> R {
    let mut g = MEMORIA.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(g.get_or_insert_with(|| Memoria::nova(MEMORIA_MAXIMA)))
}

/// 010 (T008, revisão 24, B9): a marca de um item recusado **contra a linha-raiz de resumo `raiz`**. Uma recusa vale
/// só para a loja contra a qual foi conferida: depois de sair da loja e entrar noutra (ou numa falsa com o mesmo id),
/// as marcas da de antes não barram nada, sem precisar esvaziar a memória.
pub fn marca_da(raiz: &super::formato::Resumo, json: &str) -> Marca {
    let mut h = Sha256::new();
    h.update(b"rustinho/p4/recusa\0");
    h.update(raiz);
    h.update(json.as_bytes());
    h.finalize().into()
}

/// Lembra, na memória do processo, a recusa definitiva do item de JSON `json`, conferido contra a linha-raiz de resumo
/// `raiz`.
pub fn lembrar(raiz: &super::formato::Resumo, json: &str) {
    let m = marca_da(raiz, json);
    com(|mem| mem.lembrar(m));
}

/// O item de JSON `json` já foi recusado de vez neste processo, contra a linha-raiz de resumo `raiz`?
pub fn recusado(raiz: &super::formato::Resumo, json: &str) -> bool {
    let m = marca_da(raiz, json);
    com(|mem| mem.recusado(&m))
}

#[cfg(test)]
mod testes {
    use super::*;

    /// A memória lembra uma vez, responde pela marca e, passando do máximo, esquece a mais antiga.
    #[test]
    fn t007_a_memoria_tem_teto_e_esquece_a_mais_antiga() {
        let mut m = Memoria::nova(MEMORIA_MAXIMA);
        for i in 0..MEMORIA_MAXIMA {
            m.lembrar(marca(&format!("item {i}")));
        }
        m.lembrar(marca("item 0")); // repetida: não muda nada
        assert_eq!(m.len(), MEMORIA_MAXIMA);
        assert!(m.recusado(&marca("item 0")));
        m.lembrar(marca("item novo"));
        assert_eq!(m.len(), MEMORIA_MAXIMA, "nunca passa do máximo");
        assert!(!m.recusado(&marca("item 0")), "a mais antiga saiu");
        assert!(m.recusado(&marca("item 1")) && m.recusado(&marca("item novo")));
    }

    /// T023 (parecer 112, B-5): a memória padrão tem o teto padrão e lembra.
    #[test]
    fn t023_a_memoria_padrao_lembra() {
        let mut m = Memoria::default();
        assert_eq!(m.maximo, MEMORIA_MAXIMA);
        m.lembrar(marca("x"));
        assert!(m.recusado(&marca("x")));
    }

    /// A marca é do item inteiro: o mesmo corpo com outra assinatura é outra marca.
    #[test]
    fn t007_a_marca_e_do_item_inteiro() {
        let ruim = r#"{"corpo":1,"assinatura":"00"}"#;
        let boa = r#"{"corpo":1,"assinatura":"ff"}"#;
        let loja = [0x70; 32];
        lembrar(&loja, ruim);
        assert!(recusado(&loja, ruim));
        assert!(!recusado(&loja, boa), "a cópia estragada não barra a boa");
    }

    /// 010 (revisão 24, B9): a recusa vale só para a linha-raiz contra a qual o item foi conferido.
    #[test]
    fn r24_a_recusa_e_da_loja() {
        let item = r#"{"corpo":2,"assinatura":"00"}"#;
        let (uma, outra) = ([0x71; 32], [0x72; 32]);
        lembrar(&uma, item);
        assert!(recusado(&uma, item));
        assert!(!recusado(&outra, item), "noutra loja (ou numa falsa), a marca de antes não barra nada");
    }
}
