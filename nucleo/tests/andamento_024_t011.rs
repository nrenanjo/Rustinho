//! 024 T011 (`02b` §9, item 6): a leitura dos XMLs da importação diz quantos já leu, de quantos. O andamento é um só no
//! programa inteiro: por isso estes testes ficam num executável à parte e um espera o outro.

#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use comum::*;
use rustinho_nucleo::erro::{Erro, Resultado};
use rustinho_nucleo::importar::{self, Andamento, Entrada, GanchoCompras, ParaCompras};
use rustinho_nucleo::nfe_xml::NotaVerificada;
use serde_json::json;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

fn uma_por_vez() -> MutexGuard<'static, ()> {
    static VEZ: Mutex<()> = Mutex::new(());
    VEZ.lock().unwrap_or_else(|e| e.into_inner())
}

/// Uma loja com o CNPJ do destinatário das notas do acervo, e uma pasta vazia para os arquivos.
fn loja(nome: &str) -> (Loja, PathBuf) {
    let l = Loja::nova(nome);
    cnpj_da_nota_de_exemplo(&l);
    let pasta = l.pasta.join("xml");
    std::fs::create_dir_all(&pasta).unwrap();
    (l, pasta)
}

fn nota(arquivo: &str) -> Vec<u8> {
    let acervo = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao/compras");
    std::fs::read(acervo.join(arquivo)).unwrap()
}

fn entrada(caminhos: &[&Path]) -> Entrada {
    Entrada { arquivos: caminhos.iter().map(|p| p.display().to_string()).collect(), compras: true, ..Entrada::todas() }
}

fn nunca_cria(_: &rusqlite::Connection, _: &str, _: &NotaVerificada) -> Resultado<()> {
    panic!("a prévia não grava")
}

fn em(lidos: usize, total: usize) -> Option<Andamento> {
    Some(Andamento { lidos, total: Some(total) })
}

#[test]
fn t011_a_leitura_diz_quantos_ja_leu_de_quantos() {
    let _vez = uma_por_vez();
    let (l, pasta) = loja("t011-andamento");
    // Quatro arquivos: três notas (duas dentro de um pacote) e um que não é nota nenhuma.
    std::fs::write(pasta.join("a.xml"), nota("nf501.xml")).unwrap();
    std::fs::write(pasta.join("b.xml"), "isto não é uma nota").unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(pasta.join("c.zip")).unwrap());
    for n in ["nf502.xml", "nf503.xml"] {
        z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut z, &nota(n)).unwrap();
    }
    z.finish().unwrap();
    // E uma pasta funda demais: ela vira um aviso, mas não é um arquivo.
    std::fs::create_dir_all(pasta.join("1/2/3/4/5/6/7/8")).unwrap();

    let visto = RefCell::new(Vec::new());
    let classificar = |_: &rusqlite::Connection, _: &str, _: &rustinho_nucleo::nfe_xml::NotaXml| {
        visto.borrow_mut().push(importar::andamento());
        Ok(ParaCompras::NaoServe)
    };
    let gancho = GanchoCompras { classificar: &classificar, criar: &nunca_cria };
    assert_eq!(importar::andamento(), None, "sem leitura, sem andamento");
    let previa = importar::previa_com_compras(&l.conexao(), &entrada(&[&pasta]), Some(&gancho)).unwrap();
    // No meio de cada nota: quantos arquivos já ficaram para trás.
    assert_eq!(visto.into_inner(), [em(0, 4), em(2, 4), em(3, 4)]);
    // O aviso da pasta aparece, mas não conta como arquivo (COM-10): os 4 de verdade, e 3 deles são notas.
    assert_eq!((previa.arquivos, previa.notas), (4, 3), "a prévia conta os mesmos arquivos do andamento");
    let da_pasta = previa.avisos.iter().filter(|a| a.contains("há subpastas com mais de 6 níveis")).count();
    assert_eq!(da_pasta, 1, "a pasta funda demais não some em silêncio: {:?}", previa.avisos);
    assert_eq!(importar::andamento(), None, "acabou: a tela não fica com um número parado");
}

#[test]
#[cfg(unix)]
fn t011_antes_de_abrir_tudo_nao_inventa_o_total() {
    let _vez = uma_por_vez();
    let (l, pasta) = loja("t011-abrindo");
    std::fs::write(pasta.join("a.xml"), nota("nf501.xml")).unwrap();
    // Um arquivo que só termina de abrir quando alguém escreve nele: a leitura espera ali.
    let lento = pasta.join("lento.xml");
    assert!(std::process::Command::new("mkfifo").arg(&lento).status().unwrap().success());
    let (a, lento_2) = (pasta.join("a.xml"), lento.clone());
    let tela = std::thread::spawn(move || {
        let ate = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while importar::andamento().is_none() && std::time::Instant::now() < ate {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let visto = importar::andamento();
        std::fs::write(&lento_2, nota("nf502.xml")).unwrap();
        visto
    });
    let previa = importar::previa_com(&l.conexao(), &entrada(&[&a, &lento])).unwrap();
    assert_eq!(tela.join().unwrap(), Some(Andamento { lidos: 0, total: None }));
    assert_eq!(previa.notas, 2);
    assert_eq!(
        serde_json::to_value(Andamento { lidos: 0, total: None }).unwrap(),
        json!({ "lidos": 0, "total": null })
    );
    assert_eq!(serde_json::to_value(em(36, 48)).unwrap(), json!({ "lidos": 36, "total": 48 }));
}

#[test]
fn t011_o_erro_ou_a_queda_no_meio_limpam_o_andamento_e_nao_gravam_nada() {
    let _vez = uma_por_vez();
    let (mut l, pasta) = loja("t011-queda");
    for n in ["nf501.xml", "nf502.xml", "nf503.xml"] {
        std::fs::write(pasta.join(n), nota(n)).unwrap();
    }
    let antes = foto_do_negocio(&l.conexao());
    let pendencias = "SELECT COUNT(*) FROM xml_pendencia_identificacao";
    let e = entrada(&[&pasta]);

    // Um erro na segunda nota.
    let falha = |_: &rusqlite::Connection, _: &str, _: &rustinho_nucleo::nfe_xml::NotaXml| match importar::andamento() {
        Some(Andamento { lidos: 1, .. }) => Err(Erro::validacao("falhou no meio")),
        _ => Ok(ParaCompras::NaoServe),
    };
    let gancho = GanchoCompras { classificar: &falha, criar: &nunca_cria };
    assert!(importar::previa_com_compras(&l.conexao(), &e, Some(&gancho)).is_err());
    assert_eq!(importar::andamento(), None, "depois do erro");

    // A queda.
    let cai = |_: &rusqlite::Connection, _: &str, _: &rustinho_nucleo::nfe_xml::NotaXml| -> Resultado<ParaCompras> {
        panic!("caiu no meio da leitura")
    };
    let gancho = GanchoCompras { classificar: &cai, criar: &nunca_cria };
    let c = l.conexao();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        importar::previa_com_compras(&c, &e, Some(&gancho)).map(|_| ())
    }));
    assert!(r.is_err());
    assert_eq!(importar::andamento(), None, "depois da queda");

    // O erro já gravando, pelo comando da tela: a última compra não entra, e nada do que veio antes fica.
    l.executar(
        "CREATE TRIGGER falha BEFORE INSERT ON compra WHEN (SELECT COUNT(*) FROM compra) = 2
           BEGIN SELECT RAISE(ABORT, 'falha no fim'); END;",
    );
    let pedido = json!({ "arquivos": e.arquivos, "clientes": true, "fornecedores": true, "pecasLoja": true,
                         "pecasFornecedor": true, "compras": true });
    l.erro("importar_cadastros", pedido.clone());
    assert_eq!(importar::andamento(), None, "depois da importação que falhou");
    assert_eq!(diferencas(&antes, &foto_do_negocio(&l.conexao())), Vec::<String>::new());
    assert_eq!(l.numero(pendencias), 0);
    l.executar("DROP TRIGGER falha");
    l.ok("importar_cadastros", pedido);
    assert_eq!((l.numero("SELECT COUNT(*) FROM compra"), importar::andamento()), (3, None));
}

/// T118: a pessoa mudou uma escolha com a prévia ainda sendo lida. A leitura para no arquivo em que está; a seguinte vai até
/// o fim; e a de quem já está cadastrando não para.
#[test]
fn t118_a_previa_largada_para_no_arquivo_em_que_esta() {
    let _vez = uma_por_vez();
    let (mut l, pasta) = loja("t118-largar");
    for n in ["nf501.xml", "nf502.xml", "nf503.xml"] {
        std::fs::write(pasta.join(n), nota(n)).unwrap();
    }
    let e = entrada(&[&pasta]);
    let visto = RefCell::new(Vec::new());
    let larga = |_: &rusqlite::Connection, _: &str, _: &rustinho_nucleo::nfe_xml::NotaXml| {
        visto.borrow_mut().push(importar::andamento());
        importar::largar_a_previa();
        Ok(ParaCompras::NaoServe)
    };
    let gancho = GanchoCompras { classificar: &larga, criar: &nunca_cria };
    assert!(importar::previa_com_compras(&l.conexao(), &e, Some(&gancho)).is_err());
    assert_eq!(visto.take(), [em(0, 3)], "leu mais do que o arquivo em que estava");
    assert_eq!(importar::andamento(), None);
    // O pedido era da leitura de antes: a próxima vai até o fim.
    importar::largar_a_previa();
    assert_eq!(importar::previa_com(&l.conexao(), &e).unwrap().notas, 3);
    // Cadastrando, nada para no meio.
    let usuario: String = l.conexao().query_row("SELECT id FROM usuario LIMIT 1", [], |x| x.get(0)).unwrap();
    let r = importar::importar_com_compras(&l.conexao(), "D1", &usuario, &e, Some(&gancho)).unwrap();
    assert_eq!(visto.take(), [em(0, 3), em(1, 3), em(2, 3)]);
    assert!(r.fornecedores > 0);
    let pedido = json!({ "arquivos": e.arquivos });
    assert_eq!(l.ok("importar_previa", pedido)["fornecedoresNovos"], json!(0));
}
