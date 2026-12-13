//! T023 (016, N-53): o QR do cartão do código de recuperação é lido de volta pelo mesmo leitor do programa (rxing,
//! `codigo::ler_imagem`) e dá o código, com os hífens, igual ao `ver`.
//!
//! Os dois testes são `#[ignore]`: só o roteiro da T023 os chama, nesta ordem:
//! 1. `t023_entrada_do_cartao` grava em `RUSTINHO_T023_ENTRADA` o JSON que o cartão recebe (código e matriz do QR no
//!    nível Q, como o `codigo_de_recuperacao_ver`);
//! 2. o `app/testes/telas_t023_cartao.py` desenha os cartões com o build de teste e grava cada um em PGM (cinza);
//! 3. `t023_n53_qr_do_cartao_lido` lê cada PGM de `RUSTINHO_T023_PGM` (uma pasta) e confere o texto do QR.
//!
//! Dados de mentira: o código é de teste e nenhum dado da loja é lido.

use std::path::PathBuf;

use rustinho_nucleo::codigo::{ler_imagem, ler_pnm};

/// Um código de teste no alfabeto do código de recuperação (sem I, L, O e U), já com os hífens, como o `ver` devolve.
const CODIGO: &str = "MQ7K-2DRH-9TWB-4NXC-6ZFP";

/// A mesma matriz do `matriz_do_qr` do núcleo (T022): rxing, nível Q, zona silenciosa de 4 módulos.
fn matriz(texto: &str) -> Vec<String> {
    use rxing::{BarcodeFormat, EncodeHints, Writer};
    let dicas = EncodeHints { ErrorCorrection: Some("Q".to_string()), ..Default::default() };
    let m = rxing::MultiFormatWriter.encode_with_hints(texto, &BarcodeFormat::QR_CODE, 0, 0, &dicas).expect("QR");
    (0..m.getHeight()).map(|y| (0..m.getWidth()).map(|x| if m.get(x, y) { '1' } else { '0' }).collect()).collect()
}

fn caminho(variavel: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(variavel).unwrap_or_else(|| panic!("falta {variavel} (rode pelo roteiro da T023)")))
}

#[test]
#[ignore = "só pelo roteiro da T023"]
fn t023_entrada_do_cartao() {
    let m = matriz(CODIGO);
    assert_eq!(m.len(), 33, "o código de hoje cabe na versão 2 do QR (25 módulos + 8 da zona silenciosa)");
    let entrada = serde_json::json!({
        "codigo": CODIGO,
        "matriz": m,
        "loja": "Auto Peças Rustan",
        "computador": "Caixa da Frente",
        "geradoEm": "2026-12-09 14:05",
    });
    std::fs::write(caminho("RUSTINHO_T023_ENTRADA"), serde_json::to_vec_pretty(&entrada).unwrap()).unwrap();
}

#[test]
#[ignore = "só pelo roteiro da T023"]
fn t023_n53_qr_do_cartao_lido() {
    let pasta = caminho("RUSTINHO_T023_PGM");
    let mut lidos = 0;
    let mut arquivos: Vec<PathBuf> = std::fs::read_dir(&pasta)
        .unwrap_or_else(|e| panic!("sem a pasta dos cartões {}: {e}", pasta.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "pgm"))
        .collect();
    arquivos.sort();
    for p in &arquivos {
        let (l, a, cinza) = ler_pnm(&std::fs::read(p).unwrap()).expect("PGM");
        assert_eq!((l, a), (2400, 1500), "{}: o cartão é de 2400 × 1500", p.display());
        let lido = ler_imagem(l, a, cinza);
        assert_eq!(lido.as_deref(), Some(CODIGO), "{}: o QR do cartão não deu o código", p.display());
        lidos += 1;
    }
    assert!(lidos >= 3, "esperava ao menos 3 cartões (curto, médio e comprido); achei {lidos} em {}", pasta.display());
}
