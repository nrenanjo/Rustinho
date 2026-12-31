//! A compra em rascunho que dois computadores descartam, e a que não se descarta aqui porque já foi lançada em outro.

use super::*;

/// O que a compra deixou no computador: (compras, itens, entradas no estoque, contas a pagar, avisos, à espera).
fn sobrou(b: &Banco) -> [i64; 6] {
    [
        "SELECT COUNT(*) FROM compra",
        "SELECT COUNT(*) FROM compra_item",
        "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'compra'",
        "SELECT COUNT(*) FROM conta_pagar",
        "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL",
        "SELECT COUNT(*) FROM sync_pendencia WHERE estado <> 'resolvida'",
    ]
    .map(|sql| contar(b, sql))
}

/// Sem rede, dois computadores descartam a mesma compra: ela some dos dois (e do terceiro), nada foi para o estoque nem
/// para o A pagar, e não sobra aviso nem pendência.
#[test]
fn dois_computadores_sem_rede_que_descartam_a_mesma_compra() {
    for n in [3, 110] {
        let mut c = loja_com_nota(n);
        let mut b = outro_caixa(&c.base, &c.ana, "Caixa B");
        let mut t = outro_caixa(&c.base, &c.ana, "Caixa C");
        mexer_na_compra(&mut c.a, &c.ana, "descartar").unwrap();
        mexer_na_compra(&mut b, &c.bia, "descartar").unwrap();
        let de_novo = mexer_na_compra(&mut b, &c.bia, "descartar").unwrap_err();
        assert!(!de_novo.is_empty());
        trocar(&mut [&mut c.a, &mut b, &mut t]);
        iguais(&c.a, &b, "descartada nos dois");
        iguais(&c.a, &t, "descartada nos dois");
        for banco in [&c.a, &b, &t] {
            assert_eq!(sobrou(banco), [0; 6], "{n} itens");
            for p in &c.pecas {
                assert_eq!(estoque::saldo(&banco.conn, p).unwrap(), 5_000, "{n} itens");
            }
        }
    }
}

/// O mesmo com a nota importada do XML, que cadastrou as peças: elas saem com a nota nos dois computadores, e o XML pode
/// ser importado de novo depois.
#[test]
fn dois_computadores_que_descartam_a_nota_importada_tiram_as_pecas_dela() {
    let mut a = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    a.conn.execute("INSERT OR REPLACE INTO config (chave, valor) VALUES ('loja_cnpj', '11444777000161')", []).unwrap();
    let arquivo = std::env::temp_dir().join(format!("rustinho-nota-{}.xml", rustinho_nucleo::tempo::novo_id()));
    std::fs::write(&arquivo, include_str!("../pki/xml/r13_venda.xml")).unwrap();
    let importar = |b: &mut Banco, chave: &str| {
        comandar(b, &ana, "compra_importar", chave, json!({ "caminho": arquivo.display().to_string() }))
    };
    let feita = importar(&mut a, "importar").unwrap();
    let nota = feita["compras"][0]["id"].as_str().unwrap_or_else(|| panic!("{feita}")).to_string();
    let ativas = "SELECT COUNT(*) FROM produto WHERE ativo = 1";
    let pecas = contar(&a, ativas);
    assert!(pecas > 0, "a nota cadastrou as peças dela");
    let mut b = outro_caixa(&registro(&a, 0), &ana, "Caixa B");
    // Os dois já trocaram dados pela rede: cada um tem o outro na lista de computadores da loja.
    for (daqui, outro) in [(&a, &b.dispositivo), (&b, &a.dispositivo)] {
        daqui.conn.execute("INSERT INTO sync_par (dispositivo, nome) VALUES (?1, 'Outro')", [outro]).unwrap();
    }
    for (banco, chave) in [(&mut a, "em-a"), (&mut b, "em-b")] {
        comandar(banco, &ana, "compra_descartar", chave, json!({ "id": nota })).unwrap();
    }
    trocar(&mut [&mut a, &mut b]);
    iguais(&a, &b, "descartada nos dois");
    for banco in [&a, &b] {
        assert_eq!(sobrou(banco), [0; 6], "{:?}", textos(&sync::conflitos(&banco.conn).unwrap()));
        assert_eq!(contar(banco, ativas), 0, "nenhuma peça sem a nota dela");
    }
    importar(&mut b, "de-novo").unwrap();
    trocar(&mut [&mut a, &mut b]);
    iguais(&a, &b, "importada de novo");
    for banco in [&a, &b] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM compra"), 1);
        assert_eq!(contar(banco, ativas), pecas);
        assert_eq!(sync::conflitos_abertos(&banco.conn).unwrap(), 0);
    }
    let _ = std::fs::remove_file(&arquivo);
}

/// A compra lançada em outro computador, cujo lançamento parou no meio e foi arquivado, não se descarta aqui, e a recusa
/// diz a saída para quem não quer ficar com ela: lançar e estornar. Feito assim, nada sobra, e se o outro computador volta,
/// a compra continua estornada e o gerente sabe que ela tinha sido lançada nos dois.
#[test]
fn a_compra_arquivada_que_nao_se_quer_e_lancada_e_estornada() {
    let mut c = loja_com_nota(3);
    let desde = ultima(&c.a);
    comandar(&mut c.a, &c.ana, "compra_lancar", "lancar", lancar()).unwrap();
    let op = registro(&c.a, desde);
    let mut b = outro_caixa(&c.base, &c.ana, "Caixa B");
    sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
    passam_horas(&b, 25);
    arquivar_a_unica(&b, &c.ana, "Lançamento de compra");
    let recusa = mexer_na_compra(&mut b, &c.bia, "descartar").unwrap_err();
    assert!(recusa.contains("lance a compra aqui e depois a estorne"), "{recusa}");
    mexer_na_compra(&mut b, &c.bia, "lancar").unwrap();
    comandar(&mut b, &c.bia, "compra_estornar", "estornar", json!({ "id": "nota-1", "motivo": "Não veio" })).unwrap();
    let a_pagar = "SELECT COALESCE(SUM(valor), 0) FROM conta_pagar WHERE cancelado_em IS NULL";
    assert_eq!(contar(&b, a_pagar), 0);
    for p in &c.pecas {
        assert_eq!(estoque::saldo(&b.conn, p).unwrap(), 5_000);
    }
    // O outro volta: o que ele lançou também aconteceu, e os dois ficam iguais, com o aviso.
    trocar(&mut [&mut c.a, &mut b]);
    iguais(&c.a, &b, "o outro voltou");
    for banco in [&c.a, &b] {
        for p in &c.pecas {
            assert_eq!(estoque::saldo(&banco.conn, p).unwrap(), 7_000, "lançada duas vezes, estornada uma");
        }
        let avisos = sync::conflitos(&banco.conn).unwrap();
        assert!(avisos.iter().any(|x| x.o_que == "Compra lançada mais de uma vez"), "{:?}", textos(&avisos));
    }
}
