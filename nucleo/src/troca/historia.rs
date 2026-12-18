//! História e linhagem das versões de um registro.

/// Quantas versões anteriores cada alteração leva na história. É só um
/// atalho: a relação certa entre versões vem da cadeia de bases no log (as
/// versões compactadas continuam lá). Pouca coisa para não pesar no banco
/// (medido no teste `volume_do_historico`).
pub const HISTORIA_MAXIMA: usize = 8;
/// Marca no fim da história: ela não chega até o começo do registro.
pub(super) const INCOMPLETA: &str = "+";

/// História de uma alteração nova feita sobre `base`: a base e o que a base
/// conhecia, até [`HISTORIA_MAXIMA`]; "+" no fim se não chega ao começo. Sem
/// base (registro novo): `[]`. Usada pelos gatilhos (`rustinho_historia`).
pub fn historia_nova(base: Option<&str>, historia_base: Option<&str>, base_da_base: Option<&str>) -> String {
    let Some(base) = base else { return "[]".into() };
    let anterior = linhagem(base_da_base, historia_base);
    let mut ids = vec![base.to_string()];
    ids.extend(anterior.ids);
    let mut completa = anterior.completa;
    if ids.len() > HISTORIA_MAXIMA {
        ids.truncate(HISTORIA_MAXIMA);
        completa = false;
    }
    if !completa {
        ids.push(INCOMPLETA.into());
    }
    serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into())
}

/// As versões anteriores de uma versão, e se a lista chega ao começo.
pub(super) struct Linhagem {
    pub(super) ids: Vec<String>,
    pub(super) completa: bool,
}

pub(super) fn linhagem(base: Option<&str>, historia: Option<&str>) -> Linhagem {
    match historia.and_then(|h| serde_json::from_str::<Vec<String>>(h).ok()) {
        Some(lista) => {
            let completa = !lista.iter().any(|x| x == INCOMPLETA);
            let mut ids: Vec<String> = lista.into_iter().filter(|x| x != INCOMPLETA).collect();
            if let Some(b) = base {
                if !ids.iter().any(|x| x == b) {
                    ids.insert(0, b.to_string());
                }
            }
            Linhagem { ids, completa }
        }
        // Sem história: registro novo (sem base) ou alteração de antes do
        // protocolo 3 (só a base; o resto não se sabe).
        None => match base {
            None => Linhagem { ids: Vec::new(), completa: true },
            Some(b) => Linhagem { ids: vec![b.to_string()], completa: false },
        },
    }
}
