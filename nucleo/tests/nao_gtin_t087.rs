//! T087 (D-T087, dono 10/12: "Aceitar e marcar"): o código de barras que não é GTIN é aceito e guardado como foi
//! digitado. Itens da revisão independente de 10/12:
//! - a importação de cadastros guarda o código não-GTIN na peça nova e recusa, com o caminho certo, ao ligar a uma
//!   peça existente (lá ele seria perdido sem aviso);
//! - o mesmo código escrito diferente ("AB-123" e "ab123") em duas peças é recusado, porque o leitor acharia as duas;
//! - salvar de novo não cria um segundo código sem o traço ("ABC12345").

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::{busca, config, importar, produtos, usuarios};

const NFE_EXEMPLO: &str = include_str!("pki/xml/r13_venda.xml");

fn loja() -> (Banco, String) {
    let b = Banco::em_memoria().unwrap();
    let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    usuarios::definir_gerente(&b.conn, &u.id, true).unwrap();
    config::gravar(&b.conn, "loja_nome", "Loja de Teste").unwrap();
    config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
    (b, u.id)
}

/// A nota de exemplo trazida só com o fornecedor: os itens viram pendências.
fn pendencia(b: &Banco, u: &str, nome: &str, codigo: &str) -> String {
    let p = std::env::temp_dir().join(format!("rustinho-t087-{nome}-{}", rustinho_nucleo::tempo::novo_id()));
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(p.join("nota.xml"), NFE_EXEMPLO).unwrap();
    let e = importar::Entrada { arquivos: vec![p.display().to_string()], fornecedores: true, ..Default::default() };
    importar::importar(&b.conn, &b.dispositivo, u, &e).unwrap();
    std::fs::remove_dir_all(&p).ok();
    let lista = importar::listar_pendencias(&b.conn).unwrap();
    lista.into_iter().find(|x| x.codigo_fornecedor == codigo).unwrap_or_else(|| panic!("sem pendência de {codigo}")).id
}

fn peca(b: &Banco, u: &str, nome: &str, barras: &str) -> Result<String, rustinho_nucleo::erro::Erro> {
    let mut f = produtos::ficha_nova(&b.conn).unwrap();
    f.nome = nome.into();
    f.codigo_barras = barras.into();
    f.preco_aberto = true;
    produtos::salvar(&b.conn, &b.dispositivo, u, &f)
}

#[test]
fn t087_importacao_peca_nova_guarda_o_codigo_nao_gtin() {
    let (b, u) = loja();
    let id = pendencia(&b, &u, "nova", "N1100");
    let d = importar::ResolverPendencia {
        id,
        acao: "nova".into(),
        corrigir: true,
        nome: "Pastilha Cobreq N-1100".into(),
        codigo_fornecedor: "N1100".into(),
        codigo_barras: " ABC-123 ".into(),
        ..Default::default()
    };
    let r = importar::resolver_pendencia(&b.conn, &b.dispositivo, &u, &d).expect("o código não-GTIN é aceito");
    let ficha = produtos::ficha(&b.conn, &r.produto_id).unwrap();
    assert_eq!(ficha.codigo_barras, "ABC-123", "guardado sem os espaços e com o traço");
    let achadas = busca::pelo_codigo_exato(&b.conn, "ABC-123").unwrap();
    assert_eq!(achadas.len(), 1, "o leitor acha a peça pelo código");
    assert_eq!(achadas[0].id, r.produto_id);
    assert!(achadas[0].nao_gtin, "a lista a marca Cód.não-GTIN");
}

#[test]
fn t087_importacao_ligar_recusa_o_nao_gtin_em_vez_de_perder() {
    let (b, u) = loja();
    let existente = peca(&b, &u, "Pastilha existente", "").unwrap();
    let id = pendencia(&b, &u, "ligar", "N1100");
    let d = importar::ResolverPendencia {
        id,
        acao: "ligar".into(),
        produto_id: existente.clone(),
        codigo_barras: "ABC-123".into(),
        ..Default::default()
    };
    let erro = importar::resolver_pendencia(&b.conn, &b.dispositivo, &u, &d)
        .expect_err("ligar com código não-GTIN não pode passar perdendo o código");
    assert!(format!("{erro}").contains("não é um GTIN"), "a mensagem diz o caminho: {erro}");
    assert_eq!(produtos::ficha(&b.conn, &existente).unwrap().codigo_barras, "", "nada mudou na peça");
}

#[test]
fn t087_mesmo_codigo_escrito_diferente_em_outra_peca_e_recusado() {
    let (b, u) = loja();
    peca(&b, &u, "Junta A", "AB-123").unwrap();
    let erro = peca(&b, &u, "Junta B", "ab123").expect_err("o leitor acharia as duas peças");
    assert!(format!("{erro}").contains("Junta A"), "diz de quem é: {erro}");
    let erro = peca(&b, &u, "Junta C", "A B.1-23").expect_err("espaços e sinais não fazem outro código");
    assert!(format!("{erro}").contains("Junta A"), "{erro}");
    // Um código de verdade diferente continua aceito.
    peca(&b, &u, "Junta D", "AB-124").unwrap();
}

#[test]
fn t087_salvar_de_novo_nao_cria_codigo_sem_o_traco() {
    let (b, u) = loja();
    let id = peca(&b, &u, "Filtro", "ABC-12345").unwrap();
    // A tela reenvia a ficha inteira, com os GTINs que leu.
    let ficha = produtos::ficha(&b.conn, &id).unwrap();
    produtos::salvar(&b.conn, &b.dispositivo, &u, &ficha).unwrap();
    let ficha = produtos::ficha(&b.conn, &id).unwrap();
    produtos::salvar(&b.conn, &b.dispositivo, &u, &ficha).unwrap();
    let gtins: Vec<String> = produtos::ficha(&b.conn, &id).unwrap().gtins.into_iter().map(|g| g.gtin).collect();
    assert_eq!(gtins, vec!["ABC-12345".to_string()], "um código só, como foi digitado");
}
