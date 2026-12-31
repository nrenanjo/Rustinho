use rustinho_nucleo::corretor::{Corretor, Idioma};
use std::sync::OnceLock;

fn corretor() -> &'static Corretor {
    static CORRETOR: OnceLock<Corretor> = OnceLock::new();
    CORRETOR.get_or_init(|| Corretor::carregar().expect("dicionários incorporados válidos"))
}

#[test]
fn confere_hunspell_real_e_respeita_idiomas() {
    let c = corretor();
    assert!(c.palavra_correta("gato", &[Idioma::PtBr]));
    assert!(c.palavra_correta("automação", &[Idioma::PtBr]));
    assert!(c.palavra_correta("received", &[Idioma::EnUs]));
    assert!(!c.palavra_correta("gatoo", &[Idioma::PtBr]));
    assert!(!c.palavra_correta("recieve", &[Idioma::EnUs]));
    assert!(!c.palavra_correta("automação", &[Idioma::EnUs]));
    assert!(!c.palavra_correta("gato", &[]));
    assert!(c.palavra_correta("LAMPADA", &[Idioma::PtBr]));
}

#[test]
fn nao_completa_verbete_marcado_sem_sugestao_nem_repete_a_palavra() {
    let c = corretor();
    assert!(!c.sugerir("bullshi", &[Idioma::EnUs]).contains(&"bullshit".to_owned()));
    assert!(!c.sugerir("receive", &[Idioma::EnUs]).contains(&"receive".to_owned()));
}

#[test]
fn sugere_correcao_e_complemento_com_limite_e_caixa() {
    let c = corretor();
    assert!(c.sugerir("re", &[Idioma::EnUs]).is_empty());
    assert!(c.sugerir("123", &[Idioma::EnUs]).is_empty());
    assert!(c.sugerir("recieve", &[Idioma::EnUs]).contains(&"receive".to_owned()));
    assert!(c.sugerir("receiv", &[Idioma::EnUs]).contains(&"receive".to_owned()));
    assert!(c.sugerir("RECEIV", &[Idioma::EnUs]).contains(&"RECEIVE".to_owned()));
    assert!(c.sugerir("automaç", &[Idioma::PtBr]).contains(&"automação".to_owned()));
    let ambos = c.sugerir("receiv", &[Idioma::PtBr, Idioma::EnUs]);
    assert!(ambos.len() <= 4);
    let aut = c.sugerir("aut", &[Idioma::PtBr]);
    assert_eq!(aut.len(), 4);
    assert_eq!(aut.iter().collect::<std::collections::HashSet<_>>().len(), 4);
    assert_eq!(ambos.len(), ambos.iter().collect::<std::collections::HashSet<_>>().len());
    assert!(c.sugerir("receiv", &[]).is_empty());
}
