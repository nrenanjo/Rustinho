//! T108 / T111 (Decisão D-T108 — Opção C do proprietário, 22/11/2026):
//! a importação de XML compartilhada entre Peças e Compras com registro garantido de produtos.
//!
//! Princípio inegociável da Opção C:
//! "Nenhum produto deve ficar fora do sistema por falta de cadastro manual. A automação deve fazer
//! o trabalho pesado; o usuário intervém somente nas exceções."
//!
//! Comportamento verificado ponta a ponta:
//! 1. Produto existente: identificado automaticamente (fornecedor, GTIN ou código original) e vinculado.
//! 2. Produto novo com identidade forte (GTIN válido livre ou código do fornecedor ≥ 3 alfanuméricos,
//!    sem ambiguidade no lote nem descrição idêntica já cadastrada): cadastrado automaticamente em Compras
//!    com todos os dados do XML e estoque 0.
//! 3. Identificação duvidosa (código fraco sem GTIN, só símbolos, repetido na nota/lote, ambíguo, conflito
//!    GTIN × fornecedor, peça desativada ou possível duplicata por descrição): vira registro provisório em
//!    `xml_pendencia_identificacao` preservando todos os dados do XML; o usuário confirma, associa ou corrige
//!    a identificação sem redigitar, religando todas as notas em rascunho (R9).
//! 4. Antiduplicidade: nunca cria 2ª peça ao lançar múltiplas notas em qualquer ordem (A1), nunca funde
//!    produtos distintos por semelhança de descrição, limpa peças provisórias órfãs ao trocar/ignorar/descartar
//!    preservando as usadas ou editadas (A5).
//! 5. Importação compartilhada nos dois sentidos (Peças ↔ Compras) sem duplicar.
//! 6. Integridade comercial: estoque, custo efetivo, contas a pagar e regra de preços do gerente (D-09 / A6)
//!    permanecem sujeitos ao lançamento definitivo da compra.

#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use std::path::Path;

use comum::*;
use serde_json::{json, Value};

/// CNPJ da loja de teste: o destinatário das notas de exemplo e do acervo.
const LOJA_CNPJ: &str = "11444777000161";
/// Um CNPJ válido que não é o destinatário da nota de exemplo.
const OUTRO_CNPJ: &str = "12345678000195";
/// Emitente da nota de exemplo.
const FORNECEDOR: &str = "11222333000181";
const EXEMPLO: &str = include_str!("pki/xml/r13_venda.xml");

fn acervo_compras(arquivo: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao/compras").join(arquivo);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn fixture_codigos(arquivo: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/codigos").join(arquivo);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn loja(nome: &str, cnpj: &str) -> Loja {
    let l = Loja::nova(nome);
    l.executar(&format!("INSERT INTO config (chave, valor) VALUES ('loja_cnpj', '{cnpj}')"));
    l
}

/// Uma pasta com a nota de exemplo numa subpasta (`copias` arquivos com a mesma nota).
fn pasta(l: &Loja, nome: &str, copias: usize) -> String {
    let p = l.pasta.join(nome);
    let sub = p.join("notas").join("2026");
    std::fs::create_dir_all(&sub).unwrap();
    for i in 0..copias {
        std::fs::write(sub.join(format!("compra-{i}.xml")), EXEMPLO).unwrap();
    }
    p.display().to_string()
}

/// Uma pasta com os XMLs fornecidos `(nome_arquivo, conteudo)`.
fn pasta_com(l: &Loja, nome: &str, arquivos: &[(&str, &str)]) -> String {
    let p = l.pasta.join(nome);
    std::fs::create_dir_all(&p).unwrap();
    for (arq, conteudo) in arquivos {
        std::fs::write(p.join(arq), conteudo).unwrap();
    }
    p.display().to_string()
}

/// O arquivo sozinho da nota de exemplo.
fn arquivo(l: &Loja, nome: &str) -> String {
    let p = l.pasta.join(nome);
    std::fs::create_dir_all(&p).unwrap();
    let a = p.join("compra.xml");
    std::fs::write(&a, EXEMPLO).unwrap();
    a.display().to_string()
}

/// O "Cadastrar" do "Trazer cadastros" com todas as opções; `compras` é a opção nova.
fn cadastrar(l: &mut Loja, caminho: &str, compras: bool) -> Value {
    l.ok(
        "importar_cadastros",
        json!({ "arquivos": [caminho], "clientes": true, "fornecedores": true, "pecasLoja": true,
                "pecasFornecedor": true, "compras": compras }),
    )
}

fn conferir_autorizacao(l: &mut Loja, compra_id: &str, protocolo: &str) {
    l.ok(
        "compra_conferir_autorizacao",
        json!({ "id": compra_id, "situacao": "autorizada", "protocolo": protocolo,
                "conferidoEm": "08/10/2026 11:00", "senha": SENHA_ANA }),
    );
}

fn n(l: &Loja, sql: &str) -> i64 {
    l.numero(sql)
}

/// O que a compra não pode ter feito antes do lançar: estoque, custo lançado e A pagar.
fn nada_no_estoque_nem_no_financeiro(l: &Loja) {
    assert_eq!(n(l, "SELECT COUNT(*) FROM estoque_movimento"), 0, "a importação mexeu no estoque");
    assert_eq!(n(l, "SELECT COUNT(*) FROM conta_pagar"), 0, "a importação criou contas a pagar");
    assert_eq!(n(l, "SELECT COUNT(*) FROM compra WHERE situacao <> 'rascunho'"), 0, "a compra não ficou em rascunho");
}

/// Os itens da compra e como cada um foi ligado (acao, achado_por, com peça?).
fn itens(l: &Loja) -> Vec<(String, String, bool)> {
    let c = l.conexao();
    let mut s = c.prepare("SELECT acao, achado_por, produto_id IS NOT NULL FROM compra_item ORDER BY ordem").unwrap();
    s.query_map([], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?))).unwrap().collect::<Result<_, _>>().unwrap()
}

fn escolhas_atuais(compra: &Value) -> Vec<Value> {
    compra["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|it| {
            json!({
                "id": it["id"],
                "acao": it["acao"],
                "produtoId": it["peca"]["id"].as_str().unwrap_or(""),
                "fator": it["fator"],
                "baixarPreco": false
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Por Peças
// ---------------------------------------------------------------------------

/// R7 (D-AUD-6, decisão do proprietário de 25/11/2026): a prévia do "Trazer cadastros" só vence quando mudam
/// peças, pessoas ou códigos. Antes, qualquer venda entre a prévia e o "Cadastrar" vencia a prévia ("os cadastros
/// mudaram") e era preciso refazer.
#[test]
fn r7_previa_so_vence_com_mudanca_de_pecas_pessoas_ou_codigos() {
    let mut l = loja("r7-previa", LOJA_CNPJ);
    let peca = l.peca("Filtro R7", "10", "20", "5");
    l.ok("caixa_abrir", json!({ "valor": "0" }));
    let pasta = pasta(&l, "xml", 1);
    let previa = |l: &mut Loja| l.ok("importar_previa", json!({ "arquivos": [pasta.clone()] }))["carimbo"].clone();
    let cadastrar_com = |l: &mut Loja, carimbo: &Value| {
        l.chamar(
            "importar_cadastros",
            json!({ "arquivos": [pasta.clone()], "clientes": true, "fornecedores": true, "pecasLoja": true,
                    "pecasFornecedor": true, "compras": true, "carimbo": carimbo }),
        )
    };
    let antes = previa(&mut l);
    // Uma venda entre a prévia e o "Cadastrar": a prévia continua valendo.
    l.vender(&[(&peca, "1")], &[("dinheiro", "20")]);
    assert_eq!(previa(&mut l), antes, "a venda venceu a prévia");
    // Uma pessoa nova: a prévia vence (o "Cadastrar" com ela é recusado, sem gravar nada).
    let mut f = l.ok("pessoa_nova", json!({ "papel": "cliente" }));
    f["nome"] = json!("Oficina R7");
    l.ok("pessoa_salvar", f);
    let depois = previa(&mut l);
    assert_ne!(depois, antes, "a pessoa nova não venceu a prévia");
    let r = cadastrar_com(&mut l, &antes);
    assert!(r["ok"] == false && r["erro"].as_str().unwrap_or_default().contains("mudaram desde a prévia"), "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 0, "nada gravado");
    // Com a prévia nova, cadastra.
    let r = cadastrar_com(&mut l, &depois);
    assert_eq!(r["ok"], true, "{r}");
}

#[test]
fn r13_mesma_chave_valida_e_remessa_nas_duas_ordens() {
    for remessa_antes in [true, false] {
        let mut l = loja(&format!("r13-ordem-{remessa_antes}"), LOJA_CNPJ);
        let arq = |tipo| Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/pki/xml/r13_{tipo}.xml"));
        let mut arquivos = [arq("venda"), arq("remessa"), arq("remessa")];
        if remessa_antes {
            arquivos.reverse();
        }
        let p = l.ok("importar_previa", json!({ "arquivos": arquivos }));
        assert_eq!(p["notasFornecedor"], 1);
        assert_eq!(p["comprasNovas"], 1);
        assert_eq!(p["comprasNaoServe"], 0);
        assert_eq!(p["pecasFornecedorNovas"], 3);
        assert_eq!(n(&l, "SELECT COUNT(*) FROM pessoa"), 0);
        let r = l.ok(
            "importar_cadastros",
            json!({ "arquivos": arquivos, "fornecedores":true, "pecasFornecedor":true, "compras":true }),
        );
        assert_eq!(r["compras"], 1);
        assert_eq!(r["pecas"], 3);
        assert_eq!(n(&l, "SELECT COUNT(*) FROM compra_item WHERE cfop='6102'"), 3);
        nada_no_estoque_nem_no_financeiro(&l);
    }
}

#[test]
fn r13_conserto_em_pacote_nao_altera_pendencia_nem_linha_de_venda() {
    let mista = include_str!("pki/xml/r13_mista_exata.xml");
    let remessa = include_str!("pki/xml/r13_remessa.xml");
    for inversa in [false, true] {
        let mut l = loja(&format!("r13-pacote-{inversa}"), LOJA_CNPJ);
        let mut xmls = [mista, remessa];
        if inversa {
            xmls.reverse();
        }
        let pasta = pasta_com(&l, "lote", &[("a.xml", xmls[0]), ("b.xml", xmls[1])]);
        let r = l.ok("compra_importar", json!({"caminho":pasta}));
        assert_eq!(r["compras"].as_array().unwrap().len(), 1);
        assert_eq!(r["pecasCadastradas"], 2);
        let id = r["compras"][0]["id"].as_str().unwrap();
        conferir_autorizacao(&mut l, id, "135260000000001");
        assert_eq!(l.ok("compras_listar", json!({"texto":"", "filtro":"prontas"}))[0]["id"], id);
        // O mesmo fornecedor, código e GTIN também aparecem numa peça comprada.
        // Uma pendência anterior da linha para conserto continua intocada.
        l.executar("INSERT INTO xml_pendencia_identificacao
              (id, fornecedor_id, chave_nfe, codigo_fornecedor, codigo_compacto, descricao, descricao_compacta, gtin_comercial, motivo)
              SELECT 'pendente-teste', c.fornecedor_id, c.chave, i.codigo_fornecedor, 'fag32206', i.descricao,
                     'oleomotor5w30sintetico1l', i.gtin, 'gtin_ambiguo'
              FROM compra_item i JOIN compra c ON c.id=i.compra_id WHERE i.cfop='6915'");
        let original = |l: &Loja| {
            assert_eq!(n(l, "SELECT COUNT(*) FROM xml_pendencia_identificacao p JOIN compra c ON p.chave_nfe=c.chave
                    WHERE p.id='pendente-teste' AND p.situacao='pendente' AND p.produto_id IS NULL AND p.fornecedor_id=c.fornecedor_id
                    AND p.codigo_compacto='fag32206' AND p.gtin_comercial='7891234567895' AND p.motivo='gtin_ambiguo'"), 1);
            assert_eq!(
                n(
                    l,
                    "SELECT COUNT(*) FROM compra_item WHERE cfop='6915' AND acao='ignorar'
                    AND produto_id IS NULL AND fator=1000 AND gtin='7891234567895'"
                ),
                1
            );
        };
        original(&l);
        let c = l.ok("compra_abrir", json!({"id":id}));
        let r = l.ok("compra_lancar", json!({"id":id,"itens":escolhas_atuais(&c),"gerarPagar":true}));
        assert_eq!(r["resumo"]["itensEstoque"], 2);
        assert_eq!(n(&l, "SELECT COUNT(*) FROM estoque_movimento"), 2);
        assert_eq!(n(&l, "SELECT COUNT(*) FROM produto_fornecedor"), 2);
        original(&l);
        l.ok("compra_estornar", json!({"id":id, "motivo":"Conferência de teste"}));
        original(&l);
        assert_eq!(n(&l, "SELECT COUNT(*) FROM estoque_movimento"), 4);
        assert_eq!(n(&l, "SELECT COUNT(*) FROM conta_pagar WHERE cancelado_em IS NULL"), 0);
    }
}

#[test]
fn r13_conserto_em_pecas_sem_criar_rascunho() {
    let mut l = loja("r13-so-pecas", LOJA_CNPJ);
    let pasta = pasta_com(&l, "lote", &[("mista.xml", include_str!("pki/xml/r13_mista.xml"))]);
    let r = cadastrar(&mut l, &pasta, false);
    assert_eq!(r["pecas"], 2);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto_fornecedor"), 2);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 0);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM xml_pendencia_identificacao"), 0);
    nada_no_estoque_nem_no_financeiro(&l);
}

#[test]
fn r13_conserto_separado_nos_dois_caminhos_e_parcelas_originais_na_divida() {
    for (caso, por_pecas, divergente) in
        [("mista", true, true), ("mista", false, true), ("mista_exata", true, false), ("mista_exata", false, false)]
    {
        let mut l = loja(&format!("r13-{caso}-{por_pecas}"), LOJA_CNPJ);
        l.usuario_caixa("Bia", SENHA_BIA);
        let arq =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/pki/xml/r13_{caso}.xml")).display().to_string();
        if por_pecas {
            let p = l.ok("importar_previa", json!({"arquivos": [arq]}));
            assert_eq!(p["pecasFornecedorNovas"], 2);
            assert_eq!(p["comprasNovas"], 1);
            let r = cadastrar(&mut l, &arq, true);
            assert_eq!(r["pecas"], 2);
        } else {
            let r = l.ok("compra_importar", json!({"caminho": arq}));
            assert_eq!(r["pecasCadastradas"], 2);
        }
        nada_no_estoque_nem_no_financeiro(&l);
        for tabela in ["produto", "produto_fornecedor"] {
            assert_eq!(n(&l, &format!("SELECT COUNT(*) FROM {tabela}")), 2);
        }
        assert_eq!(n(&l, "SELECT COUNT(*) FROM xml_pendencia_identificacao"), 0);
        let id: String = l.conexao().query_row("SELECT id FROM compra", [], |x| x.get(0)).unwrap();
        conferir_autorizacao(&mut l, &id, "135260000000001");
        l.entrar("Bia", SENHA_BIA);
        let c = l.ok("compra_abrir", json!({"id":id}));
        assert_eq!(c["itens"].as_array().unwrap().len(), 3);
        assert_eq!(c["itens"][2]["conserto"], true);
        assert_eq!(c["itens"][2]["acao"], "ignorar");
        assert!(c["itens"][2]["peca"].is_null());
        assert_eq!(c["totalComprado"], "725,50");
        assert_eq!(c["parcelasDivergentes"], divergente);
        assert_eq!(c["diferencaParcelas"], if divergente { "370,00" } else { "" });
        l.ok(
            "compra_atualizar",
            json!({"id":id, "itens":escolhas_atuais(&c), "freteExtra":"20,00", "gerarPagar":true}),
        );
        let reaberta = l.ok("compra_abrir", json!({"id":id}));
        assert_eq!(reaberta["itens"][2]["conserto"], true);
        assert_eq!(reaberta["totalComprado"], c["totalComprado"]);
        assert_eq!(reaberta["diferencaParcelas"], c["diferencaParcelas"]);
        assert_eq!(reaberta["freteExtra"], "20,00");
        let mut adulteradas = escolhas_atuais(&c);
        adulteradas[2]["acao"] = json!("nova");
        for cmd in ["compra_atualizar", "compra_lancar"] {
            assert!(l.erro(cmd, json!({"id":id, "itens":adulteradas})).contains("conserto"));
        }
        l.entrar("Ana", SENHA_ANA);
        adulteradas[2]["acao"] = json!("ligar");
        adulteradas[2]["produtoId"] = c["itens"][0]["peca"]["id"].clone();
        for cmd in ["compra_atualizar", "compra_lancar"] {
            assert!(l.erro(cmd, json!({"id":id, "itens":adulteradas})).contains("conserto"));
        }
        l.entrar("Bia", SENHA_BIA);
        let pedido = json!({"id":id, "itens":escolhas_atuais(&c), "freteExtra":"20,00", "gerarPagar":true, "atualizarPrecos":false});
        if divergente {
            let negada = l.chamar("compra_lancar", pedido.clone());
            assert_eq!(negada["campo"], "gerente", "{negada}");
            nada_no_estoque_nem_no_financeiro(&l);
            l.entrar("Ana", SENHA_ANA);
        }
        let r = l.ok("compra_lancar", pedido);
        assert_eq!(r["resumo"]["itensEstoque"], 2);
        assert_eq!(r["resumo"]["parcelasPagar"], 2);
        assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 2);
        assert_eq!(n(&l, "SELECT SUM(valor) FROM conta_pagar"), if divergente { 109550 } else { 72550 });
        for (i, vencimento) in [(1, "2026-11-07"), (2, "2026-12-07")] {
            assert_eq!(
                n(&l, &format!("SELECT valor FROM conta_pagar WHERE parcela={i} AND vencimento='{vencimento}'")),
                if divergente { 54775 } else { 36275 }
            );
        }
        assert_eq!(n(&l, "SELECT COUNT(*) FROM compra_item WHERE cfop='6915' AND produto_id IS NULL"), 1);
        assert_eq!(l.ok("compra_abrir", json!({"id":id}))["itens"][2]["conserto"], true);
        if !divergente {
            l.entrar("Ana", SENHA_ANA);
        }
        let painel = l.ok("painel_fornecedores", json!({"dias":30}));
        assert_eq!(painel["total"], "745,50", "Só a compra mais o frete à parte: {painel}");
        assert_eq!(painel["itens"][0]["total"], "745,50");
        assert_eq!(painel["itens"][0]["pecas"], 2);
    }
}

#[test]
fn r13_operacao_de_terceiro_sem_compra_nao_alimenta_cadastros_nem_compras() {
    let mut l = loja("r13-operacao", LOJA_CNPJ);
    for (arquivo, motivo) in [
        ("sem_finalidade", "finalidade"),
        ("entrada", "entrada"),
        ("ajuste", "ajuste"),
        ("sem_natureza", "natureza"),
        ("remessa", "remessa"),
        ("duas_naturezas", "repetid"),
    ] {
        let arq = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(if arquivo == "sem_finalidade" {
                "tests/nfe_exemplo.xml".to_owned()
            } else {
                format!("tests/pki/xml/r13_{arquivo}.xml")
            })
            .display()
            .to_string();
        let p = l.ok("importar_previa", json!({ "arquivos": [arq] }));
        for k in ["fornecedoresNovos", "pecasFornecedorNovas", "comprasNovas"] {
            assert_eq!(p[k], 0, "{arquivo} {k}");
        }
        assert!(p["avisos"].to_string().to_lowercase().contains(motivo), "{arquivo}");
        let r = cadastrar(&mut l, &arq, true);
        assert_eq!(r["pecas"], 0);
        assert_eq!(r["fornecedores"], 0);
        let r = l.ok("compra_importar", json!({ "caminho": arq, "guardarEspera": true }));
        assert!(r["compras"].as_array().unwrap().is_empty());
        assert!(r["erros"].to_string().to_lowercase().contains(motivo), "{arquivo}");
        for tabela in ["pessoa", "produto", "produto_fornecedor", "xml_pendencia_identificacao", "compra"] {
            assert_eq!(n(&l, &format!("SELECT COUNT(*) FROM {tabela}")), 0, "{arquivo} {tabela}");
        }
        nada_no_estoque_nem_no_financeiro(&l);
    }
    // Uma nota válida pode usar a mesma chave das amostras recusadas.
    let caminho = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/r13_venda.xml");
    let r = l.ok("compra_importar", json!({ "caminho": caminho }));
    assert_eq!(r["compras"].as_array().unwrap().len(), 1);
    nada_no_estoque_nem_no_financeiro(&l);
}

/// A prévia conta a nota de compra que vai para Compras (e a que já está lá), com a categoria do resumo.
#[test]
fn a_previa_de_pecas_conta_as_notas_de_compra() {
    let mut l = loja("t108-previa", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 1);
    let p = l.ok("importar_previa", json!({ "arquivos": [pasta.clone()] }));
    assert_eq!((p["comprasNovas"].as_i64(), p["comprasJa"].as_i64()), (Some(1), Some(0)), "{p}");
    assert_eq!(p["opcoes"]["compras"], true, "a prévia sem opções supõe todas (P-5): {p}");
    let cat = |p: &Value, c: &str| {
        p["categorias"].as_array().unwrap().iter().find(|x| x["codigo"] == c).map(|x| x["quantidade"].clone())
    };
    assert_eq!(cat(&p, "compra.nova"), Some(json!(1)), "{p}");
    // Desmarcada: a nota não vai, e o resumo diz.
    let p2 = l.ok(
        "importar_previa",
        json!({ "arquivos": [pasta], "clientes": true, "fornecedores": true, "pecasLoja": true,
                "pecasFornecedor": true, "compras": false }),
    );
    assert_eq!(cat(&p2, "compra.nao_importada"), Some(json!(1)), "{p2}");
    assert_eq!(cat(&p2, "compra.nova"), None, "{p2}");
    assert_ne!(p["carimbo"], p2["carimbo"], "a opção muda o carimbo (P-4)");
    // A prévia não grava nada.
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 0);
}

/// Importou por Peças: a nota de compra vira o rascunho em Compras, com os itens já ligados às peças que a mesma
/// importação cadastrou. O estoque e o A pagar não mudam.
#[test]
fn importou_por_pecas_a_nota_vai_para_compras_em_rascunho() {
    let mut l = loja("t108-pecas", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 1);
    let r = cadastrar(&mut l, &pasta, true);
    assert_eq!(r["compras"], 1, "{r}");
    assert_eq!(r["pecas"], 3, "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra WHERE situacao = 'rascunho' AND autorizacao = 'aguardando'"), 1);
    let chave: String = l.conexao().query_row("SELECT chave FROM compra", [], |x| x.get(0)).unwrap();
    assert!(EXEMPLO.contains(&chave), "a compra é a da nota");
    assert_eq!(
        itens(&l),
        vec![
            ("ligar".to_string(), "fornecedor".to_string(), true),
            ("ligar".to_string(), "fornecedor".to_string(), true),
            ("ligar".to_string(), "fornecedor".to_string(), true),
        ],
        "os itens nascem ligados às peças cadastradas"
    );
    nada_no_estoque_nem_no_financeiro(&l);
    // A compra abre e se lança como qualquer outra (a regra de Compras: a conferência do gerente antes).
    let id: String = l.conexao().query_row("SELECT id FROM compra", [], |x| x.get(0)).unwrap();
    let c = l.ok("compra_abrir", json!({ "id": id }));
    assert_eq!(c["situacao"], "rascunho", "{c}");
    assert!(
        l.erro("compra_lancar", json!({ "id": id, "itens": [] })).contains("SEFAZ"),
        "sem a conferência, não lança"
    );
}

/// Sem a opção (e para quem não manda a opção, como antes): nada vai para Compras, e a resposta é a de antes.
#[test]
fn pecas_sem_a_opcao_nao_mexe_em_compras() {
    let mut l = loja("t108-sem-opcao", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 1);
    let r = l.ok(
        "importar_cadastros",
        json!({ "arquivos": [pasta.clone()], "clientes": true, "fornecedores": true, "pecasLoja": true,
                "pecasFornecedor": true }),
    );
    assert_eq!(r, json!({ "clientes": 0, "fornecedores": 1, "pecas": 3, "codigosLigados": 0 }), "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 0);
    let r2 = cadastrar(&mut l, &pasta, false);
    assert_eq!(r2, json!({ "clientes": 0, "fornecedores": 0, "pecas": 0, "codigosLigados": 0 }), "{r2}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 0);
}

/// A mesma nota de novo (e duas cópias dela na pasta): uma compra só, e as peças não se repetem.
#[test]
fn pecas_de_novo_nao_duplica_nada() {
    let mut l = loja("t108-pecas-de-novo", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 2);
    let r = cadastrar(&mut l, &pasta, true);
    assert_eq!(r["compras"], 1, "duas cópias da mesma nota: uma compra: {r}");
    let p = l.ok("importar_previa", json!({ "arquivos": [pasta.clone()] }));
    assert_eq!((p["comprasNovas"].as_i64(), p["comprasJa"].as_i64()), (Some(0), Some(1)), "{p}");
    let r2 = cadastrar(&mut l, &pasta, true);
    assert_eq!(r2, json!({ "clientes": 0, "fornecedores": 0, "pecas": 0, "codigosLigados": 0 }), "{r2}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 1);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3);
}

/// A nota para outro CNPJ não serve para Compras (a regra de Compras): só os cadastros, como antes; nenhuma compra
/// e nenhum conflito.
#[test]
fn pecas_nao_leva_para_compras_a_nota_de_outro_cnpj() {
    let mut l = loja("t108-outro-cnpj", OUTRO_CNPJ);
    let pasta = pasta(&l, "xml", 1);
    let p = l.ok("importar_previa", json!({ "arquivos": [pasta.clone()] }));
    assert_eq!((p["comprasNovas"].as_i64(), p["comprasJa"].as_i64()), (Some(0), Some(0)), "{p}");
    // A8 da revisão da T108: a que não serve para Compras não some sem aviso.
    assert_eq!(p["comprasNaoServe"].as_i64(), Some(1), "{p}");
    let cat = p["categorias"].as_array().unwrap().iter().find(|x| x["codigo"] == "compra.nao_serve").cloned();
    assert_eq!(cat.map(|c| c["quantidade"].clone()), Some(json!(1)), "{p}");
    let r = cadastrar(&mut l, &pasta, true);
    assert_eq!(r, json!({ "clientes": 0, "fornecedores": 0, "pecas": 0, "codigosLigados": 0 }), "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM pessoa"), 0);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 0);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 0);
    // COM-12. Incluir os cadastros dessa nota exige nova prévia e confirmação.
    let mut pedido = json!({"arquivos":[pasta],"fornecedores":true,"pecasFornecedor":true,
                            "compras":true,"incluirOutroDestinatario":true});
    let confirmada = l.ok("importar_previa", pedido.clone());
    assert_ne!(confirmada["carimbo"], p["carimbo"]);
    assert_eq!(confirmada["comprasNovas"], 0);
    assert_eq!(confirmada["pecasFornecedorNovas"], 3);
    pedido["carimbo"] = confirmada["carimbo"].clone();
    let r = l.ok("importar_cadastros", pedido);
    assert_eq!(r, json!({ "clientes": 0, "fornecedores": 1, "pecas": 3, "codigosLigados": 0 }), "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 0);
    nada_no_estoque_nem_no_financeiro(&l);
}

// ---------------------------------------------------------------------------
// Por Compras — Decisão D-T108 Opção C
// ---------------------------------------------------------------------------

/// Opção C (Regras 2, 5 e 6): ao importar por Compras uma nota cujos itens novos têm identidade forte,
/// o fornecedor e as peças são cadastrados automaticamente (com dados completos do XML e vínculo do fornecedor),
/// sem mexer no estoque nem no A pagar até o lançamento definitivo da compra.
#[test]
fn importou_por_compras_cadastra_pecas_novas_automaticamente_sem_mexer_em_estoque() {
    let mut l = loja("t111-compras-auto", LOJA_CNPJ);
    let a = arquivo(&l, "compra");
    let r = l.ok("compra_importar", json!({ "caminho": a }));
    assert_eq!(r["compras"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!(r["pecasCadastradas"], 3, "as 3 peças com identidade forte nascem automaticamente: {r}");
    assert!(r.get("pendenciasIdentificacao").is_none(), "nenhuma pendência para itens inequívocos: {r}");
    assert_eq!(n(&l, &format!("SELECT COUNT(*) FROM pessoa WHERE documento = '{FORNECEDOR}'")), 1);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3, "as 3 peças foram cadastradas automaticamente");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto_fornecedor"), 3, "os 3 vínculos de fornecedor foram gravados");
    assert_eq!(
        n(&l, "SELECT COUNT(*) FROM auditoria WHERE acao = 'produto.importar_compra'"),
        3,
        "cada peça automática tem trilha de auditoria própria"
    );
    assert_eq!(n(&l, "SELECT COUNT(*) FROM xml_pendencia_identificacao"), 0);
    assert_eq!(
        itens(&l),
        vec![
            ("nova".to_string(), "importacao".to_string(), true),
            ("nova".to_string(), "importacao".to_string(), true),
            ("nova".to_string(), "importacao".to_string(), true),
        ],
        "os itens ficam marcados como peça nova criada pela importação"
    );
    // Dados do XML preservados (ex.: NCM, CEST e GTIN do rolamento).
    let (ncm, cest, gtin): (String, String, String) = l
        .conexao()
        .query_row("SELECT ncm, cest, codigo_barras FROM produto WHERE nome LIKE 'ROLAMENTO%'", [], |x| {
            Ok((x.get(0)?, x.get(1)?, x.get(2)?))
        })
        .unwrap();
    assert_eq!((ncm.as_str(), cest.as_str(), gtin.as_str()), ("84822010", "0100100", "7891234567895"));
    nada_no_estoque_nem_no_financeiro(&l);

    // Lançar a compra entra estoque nas mesmas 3 peças sem duplicar nenhuma.
    let id = r["compras"][0]["id"].as_str().unwrap().to_string();
    let c = l.ok("compra_abrir", json!({ "id": id }));
    conferir_autorizacao(&mut l, &id, "135260000000001");
    let lanc = l.ok("compra_lancar", json!({ "id": id, "itens": escolhas_atuais(&c), "gerarPagar": true }));
    assert_eq!(lanc["resumo"]["pecasNovas"], 3, "{lanc}");
    assert_eq!(lanc["resumo"]["itensEstoque"], 3, "{lanc}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3, "nenhuma peça duplicada no lançar");
    assert_eq!(n(&l, "SELECT COUNT(DISTINCT produto_id) FROM estoque_movimento"), 3);
    assert!(n(&l, "SELECT COUNT(*) FROM conta_pagar") >= 1, "contas a pagar nascem somente no lançar");
}

#[test]
fn t094_ficha_antiga_nao_cadastra_substituta_ao_lancar() {
    let mut l = loja("t094-ficha-antiga", LOJA_CNPJ);
    let arquivo = arquivo(&l, "compra");
    let importada = l.ok("compra_importar", json!({ "caminho": arquivo }));
    let id = importada["compras"][0]["id"].as_str().unwrap().to_string();
    conferir_autorizacao(&mut l, &id, "135260000000001");

    // A entrada é a que a ficha montou enquanto a provisória ainda existia.
    let ficha_antiga = l.ok("compra_abrir", json!({ "id": id }));
    let escolhas_antigas = escolhas_atuais(&ficha_antiga);
    let pid = ficha_antiga["itens"][0]["peca"]["id"].as_str().unwrap().to_string();
    assert_eq!(escolhas_antigas[0]["acao"], "nova");
    assert_eq!(escolhas_antigas[0]["produtoId"], pid);
    l.ok("produto_apagar", json!({ "id": pid }));

    let pecas = n(&l, "SELECT COUNT(*) FROM produto");
    let movimentos = n(&l, "SELECT COUNT(*) FROM estoque_movimento");
    let resposta = l.chamar("compra_lancar", json!({ "id": id, "itens": escolhas_antigas, "gerarPagar": true }));
    assert_eq!(resposta["ok"], false, "{resposta}");
    assert_eq!(resposta["campo"], "pecaApagada", "{resposta}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), pecas, "nenhuma substituta foi cadastrada");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM estoque_movimento"), movimentos);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra WHERE situacao = 'rascunho'"), 1);
}

#[test]
fn t094_ficha_antiga_nao_desfaz_decisao_de_outro_caixa() {
    let mut l = loja("t094-decisao-antiga", LOJA_CNPJ);
    let arquivo = arquivo(&l, "compra");
    let importada = l.ok("compra_importar", json!({ "caminho": arquivo }));
    let id = importada["compras"][0]["id"].as_str().unwrap().to_string();
    conferir_autorizacao(&mut l, &id, "135260000000001");

    let antiga = escolhas_atuais(&l.ok("compra_abrir", json!({ "id": id })));
    let pid = antiga[0]["produtoId"].as_str().unwrap().to_string();
    assert_eq!(antiga[0]["acao"], "nova");
    l.ok("produto_apagar", json!({ "id": pid }));
    let mut outra_decisao = escolhas_atuais(&l.ok("compra_abrir", json!({ "id": id })));
    outra_decisao[0]["acao"] = json!("ignorar");
    outra_decisao[0]["produtoId"] = json!("");
    l.ok("compra_atualizar", json!({ "id": id, "itens": outra_decisao }));
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra_item WHERE acao = 'ignorar'"), 1);

    let pecas = n(&l, "SELECT COUNT(*) FROM produto");
    let movimentos = n(&l, "SELECT COUNT(*) FROM estoque_movimento");
    let pagar = n(&l, "SELECT COUNT(*) FROM conta_pagar");
    for comando in ["compra_atualizar", "compra_lancar"] {
        let resposta = l.chamar(comando, json!({ "id": id, "itens": antiga.clone(), "gerarPagar": true }));
        assert_eq!(resposta["ok"], false, "{comando}: {resposta}");
        assert_eq!(resposta["campo"], "pecaApagada", "{comando}: {resposta}");
    }
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra_item WHERE acao = 'ignorar'"), 1);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra WHERE situacao = 'rascunho'"), 1);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), pecas);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM estoque_movimento"), movimentos);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM conta_pagar"), pagar);
}

/// Opção C + A6 (D-09): o caixa importa a compra e as peças novas nascem automaticamente sem expor custo/lucro;
/// porém, se o gerente já editou o preço de uma peça provisória antes do lançamento, o caixa NÃO pode
/// sobrescrever esse preço ao lançar (D-09 exige senha do gerente).
#[test]
fn o_caixa_importa_por_compras_e_regra_d09_continua_protegida() {
    let mut l = loja("t111-caixa-d09", LOJA_CNPJ);
    l.usuario_caixa("Bia", SENHA_BIA);
    l.entrar("Bia", SENHA_BIA);
    let pasta = pasta(&l, "xml", 1);
    let r = l.ok("compra_importar", json!({ "caminho": pasta }));
    assert_eq!(r["compras"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!(r["pecasCadastradas"], 3, "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3);
    let compra_id = r["compras"][0]["id"].as_str().unwrap().to_string();
    let c = l.ok("compra_abrir", json!({ "id": compra_id }));
    let pid0 = c["itens"][0]["peca"]["id"].as_str().unwrap().to_string();
    // Caixa não vê custo na ficha da peça.
    let ficha_caixa = l.ok("produto_abrir", json!({ "id": pid0 }));
    assert_eq!(ficha_caixa["custo"], "", "D-09: custo escondido para o caixa");

    // Gerente Ana edita o preço da 1ª peça antes do lançamento.
    l.entrar("Ana", SENHA_ANA);
    let mut ficha_ana = l.ok("produto_abrir", json!({ "id": pid0 }));
    ficha_ana["precos"][0]["preco"] = json!("150,00");
    ficha_ana["precos"][0]["lucro"] = json!("100");
    l.ok("produto_salvar", ficha_ana);
    conferir_autorizacao(&mut l, &compra_id, "135260000000001");

    // Volta para a caixa Bia: tentar lançar com frete extra e atualizarPrecos = true tem de pedir D-09!
    l.entrar("Bia", SENHA_BIA);
    let tentar = l.chamar(
        "compra_lancar",
        json!({
            "id": compra_id,
            "itens": escolhas_atuais(&c),
            "freteExtra": "90,00",
            "atualizarPrecos": true
        }),
    );
    assert_eq!(tentar["ok"], false, "A6/D-09: caixa alterou preço editado pelo gerente sem senha: {tentar}");
    assert_eq!(tentar["campo"], "precos", "{tentar}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM estoque_movimento"), 0, "nada foi lançado sem D-09");

    // Com atualizarPrecos = false, a caixa lança normalmente preservando o preço editado pelo gerente.
    l.ok(
        "compra_lancar",
        json!({
            "id": compra_id,
            "itens": escolhas_atuais(&c),
            "freteExtra": "90,00",
            "atualizarPrecos": false
        }),
    );
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3, "sem duplicatas no lançar");
    let preco_final: i64 = l
        .conexao()
        .query_row("SELECT preco FROM produto_preco WHERE produto_id = ?1 AND tabela = 1", [&pid0], |x| x.get(0))
        .unwrap();
    assert_eq!(preco_final, 15_000, "preço definido pelo gerente foi preservado");
}

/// Opção C + A1 (antiduplicidade multi-nota e inversão de ordem de lançamento):
/// pasta com nf501 (F1-100, F1-200) e nf502 (F1-100, F1-300).
/// F1-100 nasce em nf501 e já liga automaticamente em nf502.
/// Lançar nf502 ANTES de nf501 e depois lançar nf501 gera 1 única peça F1-100 com estoque somado.
#[test]
fn opcao_c_a1_duas_notas_mesmo_item_lancar_segunda_antes_da_primeira() {
    let mut l = loja("t111-a1-multi", LOJA_CNPJ);
    let nf501 = acervo_compras("nf501.xml");
    let nf502 = acervo_compras("nf502.xml");
    let p = pasta_com(&l, "lote", &[("01_nf501.xml", &nf501), ("02_nf502.xml", &nf502)]);
    let r = l.ok("compra_importar", json!({ "caminho": p }));
    let compras = r["compras"].as_array().unwrap();
    assert_eq!(compras.len(), 2, "{r}");
    assert_eq!(r["pecasCadastradas"], 3, "F1-100 (1x), F1-200, F1-300 = 3 peças: {r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3, "F1-100 não duplicou entre nf501 e nf502");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto_fornecedor"), 3);

    let id501 = compras.iter().find(|c| c["numero"] == "501").unwrap()["id"].as_str().unwrap().to_string();
    let id502 = compras.iter().find(|c| c["numero"] == "502").unwrap()["id"].as_str().unwrap().to_string();
    let c501 = l.ok("compra_abrir", json!({ "id": id501 }));
    let c502 = l.ok("compra_abrir", json!({ "id": id502 }));

    let it501_f100 = c501["itens"].as_array().unwrap().iter().find(|i| i["codigoFornecedor"] == "F1-100").unwrap();
    let it502_f100 = c502["itens"].as_array().unwrap().iter().find(|i| i["codigoFornecedor"] == "F1-100").unwrap();
    assert_eq!(it501_f100["acao"], "nova", "{it501_f100}");
    assert_eq!(it501_f100["achadoPor"], "importacao", "{it501_f100}");
    assert_eq!(it502_f100["acao"], "ligar", "{it502_f100}");
    assert_eq!(it502_f100["achadoPor"], "fornecedor", "{it502_f100}");
    let pid_f100 = it501_f100["peca"]["id"].as_str().unwrap().to_string();
    assert_eq!(it502_f100["peca"]["id"].as_str(), Some(pid_f100.as_str()), "mesma peça nas duas notas");

    // Lança NF 502 PRIMEIRO, depois NF 501!
    conferir_autorizacao(&mut l, &id502, "135260000000502");
    l.ok("compra_lancar", json!({ "id": id502, "itens": escolhas_atuais(&c502) }));
    let saldo_apos_502 = l.estoque_pelos_movimentos(&pid_f100);
    assert!(saldo_apos_502 > 0, "estoque da nf502 entrou em F1-100");

    conferir_autorizacao(&mut l, &id501, "135260000000501");
    l.ok("compra_lancar", json!({ "id": id501, "itens": escolhas_atuais(&c501) }));
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3, "A1: nenhuma 2ª peça criada ao lançar nf501 depois");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto_fornecedor WHERE codigo = 'F1-100'"), 1);
    let saldo_final = l.estoque_pelos_movimentos(&pid_f100);
    assert!(saldo_final > saldo_apos_502, "estoque da nf501 somou na mesma peça F1-100");
}

/// Opção C (Regras 3 e 4 + A4): identificações duvidosas NÃO cadastram peça automática nem fundem por descrição;
/// todas criam registro provisório em `xml_pendencia_identificacao` preservando os dados do XML.
#[test]
fn opcao_c_identificacao_duvidosa_vira_registro_provisorio_sem_duplicar_nem_fundir() {
    // 1) Código fraco (< 3 caracteres alfanuméricos) sem GTIN: nf900 tem B-1 e B-2.
    let mut l = loja("t111-fraco", LOJA_CNPJ);
    let nf900 = acervo_compras("nf900.xml");
    let p = pasta_com(&l, "nf900", &[("nf900.xml", &nf900)]);
    let r = l.ok("compra_importar", json!({ "caminho": p }));
    assert_eq!(r["compras"].as_array().unwrap().len(), 1, "{r}");
    assert!(r.get("pecasCadastradas").is_none(), "código fraco sem GTIN não cadastra sozinho: {r}");
    assert_eq!(r["pendenciasIdentificacao"], 2, "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 0);
    let pends = l.ok("xml_pendencias_listar", json!({}));
    assert_eq!(pends.as_array().unwrap().len(), 2, "{pends}");
    assert!(pends.as_array().unwrap().iter().all(|x| x["motivo"] == "codigo_fraco_sem_gtin"), "{pends}");

    // 2) Código repetido entre notas diferentes do mesmo pacote (A4): nf501 + nf503 com F1-200 em 2 descrições.
    let mut l2 = loja("t111-lote-amb", LOJA_CNPJ);
    let nf501 = acervo_compras("nf501.xml");
    let nf503 = acervo_compras("nf503.xml");
    let p2 = pasta_com(&l2, "lote", &[("01_nf501.xml", &nf501), ("02_nf503.xml", &nf503)]);
    let r2 = l2.ok("compra_importar", json!({ "caminho": p2 }));
    assert_eq!(r2["compras"].as_array().unwrap().len(), 2, "{r2}");
    // Só F1-100 tem identidade inequívoca; F1-200 está em 2 descrições diferentes no lote!
    assert_eq!(n(&l2, "SELECT COUNT(*) FROM produto"), 1, "só F1-100 nasce sozinho; F1-200 é ambíguo no lote");
    assert_eq!(
        n(&l2, "SELECT COUNT(*) FROM produto_fornecedor WHERE codigo = 'F1-200'"),
        0,
        "F1-200 não pode ser vinculado automaticamente"
    );
    let pends2 = l2.ok("xml_pendencias_listar", json!({}));
    assert_eq!(pends2.as_array().unwrap().len(), 2, "as 2 descrições de F1-200 em pendência: {pends2}");
    assert!(pends2.as_array().unwrap().iter().all(|x| x["motivo"] == "codigo_repetido"), "{pends2}");

    // 3) Possível duplicata por descrição idêntica (Regra 4): nf601 (00008373) já cadastrada, depois nf602 (8373,
    //    sem GTIN, mesma descrição) → NÃO duplica nem funde; vira registro provisório com a peça de nf601 como candidata.
    let mut l3 = loja("t111-dup-desc", LOJA_CNPJ);
    let nf601 = fixture_codigos("nf601_patral_00008373.xml");
    let nf602 = fixture_codigos("nf602_patral_8373.xml");
    let p601 = pasta_com(&l3, "n1", &[("nf601.xml", &nf601)]);
    let r601 = l3.ok("compra_importar", json!({ "caminho": p601 }));
    assert_eq!(r601["pecasCadastradas"], 1, "{r601}");
    let id601 = r601["compras"][0]["id"].as_str().unwrap().to_string();
    let f601 = l3.ok("compra_abrir", json!({ "id": id601 }));
    let peca601 = f601["itens"][0]["peca"]["id"].as_str().unwrap().to_string();

    let p602 = pasta_com(&l3, "n2", &[("nf602.xml", &nf602)]);
    let r602 = l3.ok("compra_importar", json!({ "caminho": p602 }));
    assert!(r602.get("pecasCadastradas").is_none(), "não pode duplicar peça com descrição idêntica: {r602}");
    assert_eq!(r602["pendenciasIdentificacao"], 1, "{r602}");
    assert_eq!(n(&l3, "SELECT COUNT(*) FROM produto"), 1, "zero duplicatas por descrição");
    let pends3 = l3.ok("xml_pendencias_listar", json!({}));
    assert_eq!(pends3.as_array().unwrap().len(), 1, "{pends3}");
    assert_eq!(pends3[0]["motivo"], "possivel_duplicata_descricao", "{pends3}");
    assert_eq!(pends3[0]["candidatos"][0]["id"], peca601, "traz a peça existente como candidata: {pends3}");
}

/// Opção C (Regra 3) + R9: o usuário corrige apenas a identificação do registro provisório sem redigitar
/// NCM/CEST/origem/custo, e TODAS as compras em rascunho que aguardavam aquele item religam automaticamente.
#[test]
fn opcao_c_corrigir_identificacao_sem_redigitar_e_religar_multiplas_notas() {
    let mut l = loja("t111-corrigir-r9", LOJA_CNPJ);
    let nf501 = acervo_compras("nf501.xml");
    let nf503 = acervo_compras("nf503.xml");
    let p = pasta_com(&l, "lote", &[("01_nf501.xml", &nf501), ("02_nf503.xml", &nf503)]);
    let r = l.ok("compra_importar", json!({ "caminho": p }));
    let compras = r["compras"].as_array().unwrap();
    let id501 = compras.iter().find(|c| c["numero"] == "501").unwrap()["id"].as_str().unwrap().to_string();
    let id503 = compras.iter().find(|c| c["numero"] == "503").unwrap()["id"].as_str().unwrap().to_string();

    let pends = l.ok("xml_pendencias_listar", json!({}));
    let pend_correia = pends
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["descricao"] == "CORREIA DENTADA TESTE")
        .expect("pendência da correia");
    let ncm_xml = pend_correia["ncm"].as_str().unwrap().to_string();
    let id_pend = pend_correia["id"].as_str().unwrap().to_string();

    // Corrige só o nome e a unidade (sem redigitar NCM/custo/origem).
    let res = l.ok(
        "xml_pendencia_resolver",
        json!({
            "id": id_pend,
            "acao": "nova",
            "produtoId": "",
            "nome": "CORREIA DENTADA GATES CORRIGIDA",
            "codigoFornecedor": "F1-200-A",
            "codigoBarras": "",
            "unidade": "PC"
        }),
    );
    let nova_id = res["produtoId"].as_str().unwrap().to_string();
    let ficha = l.ok("produto_abrir", json!({ "id": nova_id }));
    assert_eq!(ficha["nome"], "CORREIA DENTADA GATES CORRIGIDA");
    assert_eq!(ficha["unidade"], "PC");
    assert_eq!(ficha["ncm"], ncm_xml, "dados fiscais do XML preservados sem redigitar");

    // R9: AMBAS as notas em rascunho (nf501 e nf503) religaram o item "CORREIA DENTADA TESTE",
    // enquanto "CORREIA DENTADA TESTE REFORCADA" em nf503 continuou pendente.
    let c501 = l.ok("compra_abrir", json!({ "id": id501 }));
    let it501 = c501["itens"].as_array().unwrap().iter().find(|i| i["descricao"] == "CORREIA DENTADA TESTE").unwrap();
    assert_eq!(it501["acao"], "ligar", "nf501 religou após resolver pendência: {it501}");
    assert_eq!(it501["peca"]["id"].as_str(), Some(nova_id.as_str()));

    let c503 = l.ok("compra_abrir", json!({ "id": id503 }));
    let it503_normal =
        c503["itens"].as_array().unwrap().iter().find(|i| i["descricao"] == "CORREIA DENTADA TESTE").unwrap();
    let it503_reforcada =
        c503["itens"].as_array().unwrap().iter().find(|i| i["descricao"] == "CORREIA DENTADA TESTE REFORCADA").unwrap();
    assert_eq!(it503_normal["acao"], "ligar", "nf503 também religou: {it503_normal}");
    assert_eq!(it503_normal["peca"]["id"].as_str(), Some(nova_id.as_str()));
    assert_eq!(it503_reforcada["acao"], "", "a outra descrição NÃO pode ser fundida: {it503_reforcada}");
}

/// Opção C + A5 (limpeza anti-órfão):
/// - descartar rascunho remove peças provisórias nunca usadas nem editadas (e seus vínculos);
/// - trocar peça ou marcar "ignorar" remove a peça provisória órfã daquele item;
/// - peças editadas manualmente ou referenciadas por outro rascunho são preservadas.
#[test]
fn opcao_c_a5_limpa_peca_provisoria_orfa_e_preserva_usadas_ou_editadas() {
    // 1) Descartar rascunho inteiro remove as 3 peças provisórias e vínculos.
    let mut l = loja("t111-a5-desc", LOJA_CNPJ);
    let a = arquivo(&l, "compra");
    let r = l.ok("compra_importar", json!({ "caminho": a }));
    let id = r["compras"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto_fornecedor"), 3);
    l.ok("compra_descartar", json!({ "id": id }));
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 0, "A5: descarte removeu peças provisórias órfãs");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto_fornecedor"), 0, "A5: vínculos órfãos removidos");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM auditoria WHERE acao = 'produto.desfazer_provisorio'"), 3);

    // 2) Trocar peça e ignorar item via compra_atualizar remove apenas as órfãs trocadas/ignoradas.
    let mut l2 = loja("t111-a5-troca", LOJA_CNPJ);
    let manual = l2.peca("PECA MANUAL EXISTENTE", "10,00", "20,00", "5");
    let a2 = arquivo(&l2, "compra");
    let r2 = l2.ok("compra_importar", json!({ "caminho": a2 }));
    let id2 = r2["compras"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(n(&l2, "SELECT COUNT(*) FROM produto"), 4, "1 manual + 3 provisórias");
    let c2 = l2.ok("compra_abrir", json!({ "id": id2 }));
    let its = c2["itens"].as_array().unwrap();
    let pid_mantida = its[2]["peca"]["id"].as_str().unwrap().to_string();
    l2.ok(
        "compra_atualizar",
        json!({
            "id": id2,
            "freteExtra": "",
            "atualizarPrecos": false,
            "observacoes": "",
            "gerarPagar": false,
            "itens": [
                { "id": its[0]["id"], "acao": "ligar", "produtoId": manual, "fator": "1", "baixarPreco": false },
                { "id": its[1]["id"], "acao": "ignorar", "produtoId": "", "fator": "1", "baixarPreco": false },
                { "id": its[2]["id"], "acao": "nova", "produtoId": "", "fator": "1", "baixarPreco": false }
            ]
        }),
    );
    assert_eq!(n(&l2, "SELECT COUNT(*) FROM produto"), 2, "sobram só a manual e a 3ª mantida");
    assert_eq!(n(&l2, &format!("SELECT COUNT(*) FROM produto WHERE id = '{pid_mantida}'")), 1);
    assert_eq!(n(&l2, &format!("SELECT COUNT(*) FROM produto WHERE id = '{manual}'")), 1);

    // 3) Preserva peça usada por outro rascunho ou editada manualmente; limpa ao descartar o último rascunho.
    let mut l3 = loja("t111-a5-preserva", LOJA_CNPJ);
    let nf501 = acervo_compras("nf501.xml");
    let nf502 = acervo_compras("nf502.xml");
    let p3 = pasta_com(&l3, "lote", &[("01_nf501.xml", &nf501), ("02_nf502.xml", &nf502)]);
    let r3 = l3.ok("compra_importar", json!({ "caminho": p3 }));
    let compras = r3["compras"].as_array().unwrap();
    let id501 = compras.iter().find(|c| c["numero"] == "501").unwrap()["id"].as_str().unwrap().to_string();
    let id502 = compras.iter().find(|c| c["numero"] == "502").unwrap()["id"].as_str().unwrap().to_string();
    let c501 = l3.ok("compra_abrir", json!({ "id": id501 }));
    let pid_f200 = c501["itens"].as_array().unwrap().iter().find(|i| i["codigoFornecedor"] == "F1-200").unwrap()
        ["peca"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    // Edita F1-200 manualmente antes de descartar nf501.
    let mut f200 = l3.ok("produto_abrir", json!({ "id": pid_f200 }));
    f200["observacoes"] = json!("Editada pelo gerente");
    l3.ok("produto_salvar", f200);
    l3.ok("compra_descartar", json!({ "id": id501 }));
    // F1-100 ainda está em nf502, F1-200 foi editada, F1-300 está em nf502 → todas 3 preservadas!
    assert_eq!(n(&l3, "SELECT COUNT(*) FROM produto"), 3, "F1-100 (em nf502) e F1-200 (editada) preservadas");
    // Agora descarta nf502 → F1-100 e F1-300 viram órfãs e saem; só F1-200 (editada) fica!
    l3.ok("compra_descartar", json!({ "id": id502 }));
    assert_eq!(n(&l3, "SELECT COUNT(*) FROM produto"), 1, "só a peça editada permanece");
    assert_eq!(n(&l3, &format!("SELECT COUNT(*) FROM produto WHERE id = '{pid_f200}'")), 1);
}

/// A mesma pasta de novo: num pacote, a nota que já estava em Compras é contada, não é erro; nada se repete.
#[test]
fn compras_pasta_de_novo_conta_a_nota_que_ja_estava() {
    let mut l = loja("t108-compras-de-novo", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 1);
    let r = l.ok("compra_importar", json!({ "caminho": pasta.clone() }));
    assert_eq!(r["compras"].as_array().unwrap().len(), 1, "{r}");
    let r2 = l.ok("compra_importar", json!({ "caminho": pasta }));
    assert_eq!(r2["erros"], json!([]), "a nota repetida no pacote não é erro: {r2}");
    assert_eq!(r2["jaEmCompras"], 1, "{r2}");
    assert_eq!(r2["compras"], json!([]), "{r2}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 1);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3, "as peças não se repetem");
}

/// Duas cópias da mesma nota na mesma pasta: uma compra só; a outra é contada como já em Compras.
#[test]
fn compras_duas_copias_na_pasta_uma_compra() {
    let mut l = loja("t108-compras-copias", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 2);
    let r = l.ok("compra_importar", json!({ "caminho": pasta }));
    assert_eq!(r["compras"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!((r["jaEmCompras"].clone(), r["erros"].clone()), (json!(1), json!([])), "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 1);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3);
}

/// O XML sozinho repetido continua recusado com a data em que entrou (como antes).
#[test]
fn compras_xml_sozinho_repetido_continua_recusado() {
    let mut l = loja("t108-compras-sozinho", LOJA_CNPJ);
    let a = arquivo(&l, "compra");
    l.ok("compra_importar", json!({ "caminho": a.clone() }));
    let r = l.ok("compra_importar", json!({ "caminho": a }));
    assert!(r["erros"][0].as_str().unwrap_or_default().contains("já foi importada"), "{r}");
    assert!(r.get("jaEmCompras").is_none(), "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 1);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3);
}

/// A nota para outro CNPJ continua na janela de conflito, e nada dela é cadastrado.
#[test]
fn compras_nota_de_outro_cnpj_nao_cadastra_nada() {
    let mut l = loja("t108-compras-outro", OUTRO_CNPJ);
    let a = arquivo(&l, "compra");
    let r = l.ok("compra_importar", json!({ "caminho": a }));
    assert_eq!(r["conflitos"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 0);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM pessoa WHERE documento = '11222333000181'"), 0);
}

// ---------------------------------------------------------------------------
// Uma depois da outra
// ---------------------------------------------------------------------------

/// Por Compras e depois por Peças (a mesma pasta): a nota e as 3 peças já entraram em Compras;
/// o "Trazer cadastros" em Peças reconhece tudo como já existente sem duplicar nada.
#[test]
fn compras_e_depois_pecas_nao_duplica() {
    let mut l = loja("t108-compras-pecas", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 1);
    l.ok("compra_importar", json!({ "caminho": pasta.clone() }));
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3);
    let p = l.ok("importar_previa", json!({ "arquivos": [pasta.clone()] }));
    assert_eq!((p["comprasNovas"].as_i64(), p["comprasJa"].as_i64()), (Some(0), Some(1)), "{p}");
    assert_eq!(p["pecasFornecedorNovas"].as_i64(), Some(0), "as 3 peças já existem: {p}");
    let r = cadastrar(&mut l, &pasta, true);
    assert_eq!(r, json!({ "clientes": 0, "fornecedores": 0, "pecas": 0, "codigosLigados": 0 }), "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 1);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente'"), 0);
}

/// Por Peças e depois por Compras (a mesma pasta): nada se repete; a nota é contada como já em Compras.
#[test]
fn pecas_e_depois_compras_nao_duplica() {
    let mut l = loja("t108-pecas-compras", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 1);
    cadastrar(&mut l, &pasta, true);
    let r = l.ok("compra_importar", json!({ "caminho": pasta }));
    assert_eq!((r["jaEmCompras"].clone(), r["erros"].clone()), (json!(1), json!([])), "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 1);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3);
}

/// A compra que veio por Peças se lança como as outras: o estoque entra nas peças que a importação cadastrou (sem
/// peça repetida), e o A pagar nasce no lançar.
#[test]
fn a_compra_que_veio_por_pecas_se_lanca_nas_mesmas_pecas() {
    let mut l = loja("t108-lancar", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 1);
    cadastrar(&mut l, &pasta, true);
    let id: String = l.conexao().query_row("SELECT id FROM compra", [], |x| x.get(0)).unwrap();
    let c = l.ok("compra_abrir", json!({ "id": id }));
    conferir_autorizacao(&mut l, &id, "135260000000001");
    // Como a tela manda (o "Gerar contas a pagar" vem marcado).
    l.ok("compra_lancar", json!({ "id": id, "itens": escolhas_atuais(&c), "gerarPagar": true }));
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 3, "nenhuma peça repetida no lançar");
    assert_eq!(n(&l, "SELECT COUNT(DISTINCT produto_id) FROM estoque_movimento"), 3);
    assert!(n(&l, "SELECT COUNT(*) FROM conta_pagar") >= 1, "o A pagar nasce no lançar");
}

/// 0.9.20 (peças e preços): a peça cadastrada pela nota da loja entra com o preço da nota, como um preço digitado. Cada
/// peça é uma mudança com os preços dela: a troca os leva juntos, e outro caixa não a vende por outro preço enquanto o
/// resto não chega. E uma mudança só dela: nenhum cadastro da nota espera pelos outros.
#[test]
fn a_peca_da_nota_da_loja_vai_inteira_para_os_outros_caixas() {
    let mut l = loja("precos-nota-da-loja", LOJA_CNPJ);
    let nota = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao/vendas/nf13.xml");
    let antes = n(&l, "SELECT COALESCE(MAX(seq), 0) FROM alteracao");
    let r = cadastrar(&mut l, &nota.display().to_string(), false);
    let novas = r["pecas"].as_i64().unwrap();
    assert!(novas > 0, "{r}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto_preco WHERE tabela = 1 AND protegido = 1 AND preco > 0"), novas);
    let desta = format!("FROM alteracao WHERE seq > {antes} AND tabela NOT IN ('config', 'usuario')");
    let das_pecas = format!("{desta} AND tabela IN ('produto', 'produto_preco', 'produto_gtin')");
    let partes = n(&l, &format!("SELECT COUNT(*) {das_pecas}"));
    assert!(partes > novas * 2, "a peça e os preços dela: {partes}");
    assert_eq!(n(&l, &format!("SELECT COUNT(DISTINCT operacao_id) {das_pecas}")), novas, "uma mudança por peça");
    // Em cada mudança: uma peça só, os preços e o registro só dela (nem o cliente da nota, nem o que mais ela trouxe), e
    // todas as partes, da primeira à última, cada uma na sua posição.
    let de_quem = "CASE WHEN tabela = 'produto' THEN json_extract(chave, '$[0]')
                        WHEN tabela IN ('produto_preco', 'produto_gtin') THEN json_extract(dados, '$.produto_id')
                        WHEN tabela = 'auditoria' THEN json_extract(dados, '$.entidade_id')
                        ELSE tabela || chave END";
    let inteiras = format!(
        "SELECT COUNT(*) FROM (SELECT operacao_id {desta} AND operacao_id IN (SELECT operacao_id {das_pecas})
          GROUP BY operacao_id
         HAVING COUNT(DISTINCT {de_quem}) = 1 AND SUM(tabela = 'produto_preco') > 0
            AND COUNT(DISTINCT grupo_posicao) = COUNT(*) AND MIN(grupo_posicao) = 1 AND MAX(grupo_posicao) = COUNT(*)
            AND MIN(grupo_total) = COUNT(*) AND MAX(grupo_total) = COUNT(*))"
    );
    assert_eq!(n(&l, &inteiras), novas);
    // E só as peças: os outros cadastros da nota chegam um a um, sem esperar ninguém.
    let grupos = format!("SELECT COUNT(DISTINCT operacao_id) {desta} AND grupo_total > 0");
    assert_eq!(n(&l, &grupos), novas);
    assert!(n(&l, &format!("SELECT COUNT(*) {desta} AND tabela = 'pessoa' AND grupo_total = 0")) > 0);
}

/// A3 da revisão da T108 (FI-1): "Notas de compra em Compras" exige "Fornecedores"; sem ela, nada é gravado.
#[test]
fn compras_sem_fornecedores_e_recusada() {
    let mut l = loja("t108-fi1", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 1);
    let e = l.erro(
        "importar_cadastros",
        json!({ "arquivos": [pasta], "clientes": false, "fornecedores": false, "pecasLoja": false,
                "pecasFornecedor": false, "compras": true }),
    );
    assert!(e.contains("Fornecedores"), "{e}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 0);
    assert_eq!(n(&l, &format!("SELECT COUNT(*) FROM pessoa WHERE documento = '{FORNECEDOR}'")), 0);
}

/// A11 da revisão da T108: se a compra cair no meio do "Trazer cadastros", nada é gravado (nem os cadastros).
#[test]
fn queda_na_compra_desfaz_o_trazer_cadastros_inteiro() {
    let mut l = loja("t108-queda", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 1);
    l.executar(
        "CREATE TRIGGER falha_de_teste BEFORE INSERT ON compra_item
           BEGIN SELECT RAISE(ABORT, 'falha de teste no meio'); END",
    );
    l.erro(
        "importar_cadastros",
        json!({ "arquivos": [pasta.clone()], "clientes": true, "fornecedores": true, "pecasLoja": true,
                "pecasFornecedor": true, "compras": true }),
    );
    assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 0);
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 0, "os cadastros voltaram junto");
    assert_eq!(n(&l, &format!("SELECT COUNT(*) FROM pessoa WHERE documento = '{FORNECEDOR}'")), 0);
    l.executar("DROP TRIGGER falha_de_teste");
    let r = cadastrar(&mut l, &pasta, true);
    assert_eq!((r["compras"].clone(), r["pecas"].clone()), (json!(1), json!(3)), "de novo, tudo entra: {r}");
}

/// N3 da 2ª conferência da T108: a mesma nota em dois arquivos, um sem o protocolo de autorização (a NF-e sozinha,
/// que serve para os cadastros e não para Compras) e outro com ele (a procNFe). Para Compras vale a cópia que serve,
/// venha ela antes ou depois.
#[test]
fn a_copia_com_protocolo_vale_para_compras() {
    let ini = EXEMPLO.find("<NFe xmlns").unwrap();
    let fim = EXEMPLO.find("</NFe>").unwrap() + "</NFe>".len();
    let sem_protocolo = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}\n", &EXEMPLO[ini..fim]);
    for (nome, primeiro, segundo) in
        [("sem-antes", &sem_protocolo, EXEMPLO), ("com-antes", &EXEMPLO.to_string(), sem_protocolo.as_str())]
    {
        let mut l = loja(&format!("t108-copias-{nome}"), LOJA_CNPJ);
        let p = l.pasta.join("xml");
        std::fs::create_dir_all(&p).unwrap();
        // A pasta é lida na ordem dos nomes.
        std::fs::write(p.join("a.xml"), primeiro).unwrap();
        std::fs::write(p.join("b.xml"), segundo).unwrap();
        let pasta = p.display().to_string();
        let prev = l.ok("importar_previa", json!({ "arquivos": [pasta.clone()] }));
        assert_eq!(prev["notas"].as_i64(), Some(1), "a mesma nota: {nome} {prev}");
        assert_eq!(
            (prev["comprasNovas"].as_i64(), prev["comprasNaoServe"].as_i64()),
            (Some(1), Some(0)),
            "{nome}: {prev}"
        );
        let r = cadastrar(&mut l, &pasta, true);
        assert_eq!(r["compras"], 1, "{nome}: {r}");
        assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 1, "{nome}");
    }
}

/// N4 da 2ª conferência da T108: a pasta que chega como endereço (`file://...`) também é um pacote: a nota que já
/// está em Compras é contada, não é erro.
#[test]
fn compras_pasta_por_endereco_tambem_e_pacote() {
    let mut l = loja("t108-pasta-endereco", LOJA_CNPJ);
    let pasta = pasta(&l, "xml", 1);
    let endereco = format!("file://{pasta}");
    let r = l.ok("compra_importar", json!({ "caminho": endereco.clone() }));
    assert_eq!(r["compras"].as_array().unwrap().len(), 1, "{r}");
    let r2 = l.ok("compra_importar", json!({ "caminho": endereco }));
    assert_eq!((r2["jaEmCompras"].clone(), r2["erros"].clone()), (json!(1), json!([])), "{r2}");
}

// ---------------------------------------------------------------------------
// Rodada v2 — Provas dos achados da 1ª revisão independente (Hydrogen)
// ---------------------------------------------------------------------------

/// Achado 2 (Hydrogen): seleção múltipla de arquivos avulsos (`caminhos: [...]`)
/// analisa todo o lote em `analisar_lote` e trata o conjunto como pacote (`jaEmCompras`, sem erro).
#[test]
fn opcao_c_h2_selecao_multipla_caminhos_usa_analisar_lote_e_pacote() {
    let mut l = loja("t111-h2-multi", LOJA_CNPJ);
    let nf501 = acervo_compras("nf501.xml");
    let nf503 = acervo_compras("nf503.xml");
    let dir = l.pasta.join("avulsos");
    std::fs::create_dir_all(&dir).unwrap();
    let p501 = dir.join("nf501.xml");
    let p503 = dir.join("nf503.xml");
    std::fs::write(&p501, &nf501).unwrap();
    std::fs::write(&p503, &nf503).unwrap();
    let caminhos = json!([p501.display().to_string(), p503.display().to_string()]);

    let r = l.ok("compra_importar", json!({ "caminhos": caminhos }));
    assert_eq!(r["compras"].as_array().unwrap().len(), 2, "{r}");
    // Só F1-100 tem identidade inequívoca; F1-200 é ambíguo entre nf501 e nf503!
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 1, "F1-200 não pode nascer automático no lote multi-arquivo");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto_fornecedor WHERE codigo = 'F1-200'"), 0);
    // Reimportar os mesmos 2 arquivos juntos: pacote conta 2 em jaEmCompras e 0 erros.
    let r2 = l.ok("compra_importar", json!({ "caminhos": caminhos }));
    assert_eq!((r2["jaEmCompras"].clone(), r2["erros"].clone()), (json!(2), json!([])), "{r2}");
}

/// Achado 3 (Hydrogen): fluxo "Corrigir identificação":
/// 3a) lançar a compra após corrigir o código do fornecedor grava o código NOVO e NUNCA regrava o código velho;
/// 3b) limpar GTIN e código do fornecedor (com `corrigir: true`) respeita o vazio (não restaura XML/gtins_json);
/// 3c) informar código de fornecedor que já pertence a outra peça é recusado (sem `PassarPeca` silencioso).
#[test]
fn opcao_c_h3_corrigir_identificacao_nao_regrava_antigo_limpa_campos_e_nao_rouba_vinculo() {
    // 3a) Corrigir B-1 -> F2-B100 em nf900 e lançar: produto_fornecedor fica só com F2-B100, nunca B-1.
    let mut l = loja("t111-h3a", LOJA_CNPJ);
    let nf900 = acervo_compras("nf900.xml");
    let p = pasta_com(&l, "n900", &[("nf900.xml", &nf900)]);
    let r = l.ok("compra_importar", json!({ "caminho": p }));
    let compra_id = r["compras"][0]["id"].as_str().unwrap().to_string();
    let pends = l.ok("xml_pendencias_listar", json!({}));
    let p_b1 = pends.as_array().unwrap().iter().find(|x| x["codigoFornecedor"] == "B-1").unwrap();
    let p_b2 = pends.as_array().unwrap().iter().find(|x| x["codigoFornecedor"] == "B-2").unwrap();

    l.ok(
        "xml_pendencia_resolver",
        json!({
            "id": p_b1["id"],
            "acao": "nova",
            "produtoId": "",
            "corrigir": true,
            "nome": "LAMPADA H4 CORRIGIDA",
            "codigoFornecedor": "F2-B100",
            "codigoBarras": "",
            "unidade": "UN"
        }),
    );
    // 3b) Na 2ª pendência (B-2), usuário limpa o código do fornecedor (""): não pode voltar a gravar B-2!
    l.ok(
        "xml_pendencia_resolver",
        json!({
            "id": p_b2["id"],
            "acao": "nova",
            "produtoId": "",
            "corrigir": true,
            "nome": "FUSIVEL 10A SEM CODIGO",
            "codigoFornecedor": "",
            "codigoBarras": "",
            "unidade": "PC"
        }),
    );
    let c = l.ok("compra_abrir", json!({ "id": compra_id }));
    conferir_autorizacao(&mut l, &compra_id, "135260000000900");
    l.ok("compra_lancar", json!({ "id": compra_id, "itens": escolhas_atuais(&c) }));

    assert_eq!(
        n(&l, "SELECT COUNT(*) FROM produto_fornecedor WHERE codigo = 'B-1'"),
        0,
        "H3a: lancar() regravou o código antigo B-1!"
    );
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto_fornecedor WHERE codigo = 'F2-B100'"), 1);
    assert_eq!(
        n(&l, "SELECT COUNT(*) FROM produto_fornecedor WHERE codigo = 'B-2'"),
        0,
        "H3b: código apagado pelo usuário voltou a ser gravado!"
    );

    // 3b-gtin) Pendência cujo XML trouxe GTIN conflitante/indesejado: limpar codigoBarras com corrigir: true
    // não pode re-injetar o GTIN antigo de gtins_json.
    let mut l2 = loja("t111-h3b-gtin", LOJA_CNPJ);
    let nf604 = fixture_codigos("nf604_patral_gtin_tributavel.xml");
    // Cria peça existente com mesmo GTIN comercial de nf604 para provocar conflito/ambiguidade ou pré-existência.
    let mut f_dup = l2.ok("produto_novo", json!({}));
    f_dup["nome"] = json!("PECA JA COM GTIN");
    f_dup["codigoBarras"] = json!("7891000000113");
    f_dup["precos"][0]["preco"] = json!("10,00");
    let pid_dona = l2.ok("produto_salvar", f_dup)["id"].as_str().unwrap().to_string();
    // Desativa a peça dona para que nf604 vire pendência peca_desativada preservando gtins_json!
    l2.executar(&format!("UPDATE produto SET ativo = 0 WHERE id = '{pid_dona}'"));
    let p604 = pasta_com(&l2, "n604", &[("nf604.xml", &nf604)]);
    l2.ok("compra_importar", json!({ "caminho": p604 }));
    let pends2 = l2.ok("xml_pendencias_listar", json!({}));
    assert_eq!(pends2.as_array().unwrap().len(), 1, "{pends2}");
    // Usuário decide cadastrar nova peça limpando o GTIN (conforme dica da tela) e com código próprio.
    let res2 = l2.ok(
        "xml_pendencia_resolver",
        json!({
            "id": pends2[0]["id"],
            "acao": "nova",
            "produtoId": "",
            "corrigir": true,
            "nome": "LAMPADA H7 SEM GTIN",
            "codigoFornecedor": "PT-9-ALT",
            "codigoBarras": "",
            "unidade": "CX"
        }),
    );
    let nova_id = res2["produtoId"].as_str().unwrap().to_string();
    assert_eq!(
        n(&l2, &format!("SELECT COUNT(*) FROM produto_gtin WHERE produto_id = '{nova_id}'")),
        0,
        "H3b: GTINs antigos de gtins_json foram re-injetados mesmo após usuário limpar o campo!"
    );

    // 3c) Corrigir codigoFornecedor para um código que já pertence a outra peça do mesmo fornecedor: recusa!
    let mut l3 = loja("t111-h3c-roubo", LOJA_CNPJ);
    let nf501 = acervo_compras("nf501.xml");
    let nf503 = acervo_compras("nf503.xml");
    let p3 = pasta_com(&l3, "lote", &[("01_nf501.xml", &nf501), ("02_nf503.xml", &nf503)]);
    l3.ok("compra_importar", json!({ "caminho": p3 }));
    // F1-100 já está vinculado à peça criada automaticamente.
    let dono_antes: String = l3
        .conexao()
        .query_row("SELECT produto_id FROM produto_fornecedor WHERE codigo = 'F1-100'", [], |x| x.get(0))
        .unwrap();
    let pends3 = l3.ok("xml_pendencias_listar", json!({}));
    let err_roubo = l3.chamar(
        "xml_pendencia_resolver",
        json!({
            "id": pends3[0]["id"],
            "acao": "nova",
            "produtoId": "",
            "corrigir": true,
            "nome": "OUTRA PECA",
            "codigoFornecedor": "F1-100",
            "codigoBarras": "",
            "unidade": "UN"
        }),
    );
    assert_eq!(err_roubo["ok"], false, "H3c: permitiu roubar código F1-100 de outra peça: {err_roubo}");
    assert_eq!(err_roubo["campo"], "codigoFornecedor", "{err_roubo}");
    let dono_depois: String = l3
        .conexao()
        .query_row("SELECT produto_id FROM produto_fornecedor WHERE codigo = 'F1-100'", [], |x| x.get(0))
        .unwrap();
    assert_eq!(dono_depois, dono_antes, "vínculo original de F1-100 preservado");
}

/// Achado 4 (Hydrogen): Peças (`importar_cadastros`) também bloqueia duplicata por descrição compacta idêntica
/// (ex.: NF601 `00008373` já cadastrada, depois NF602 `8373` sem GTIN com mesma descrição → pendência, sem duplicar).
#[test]
fn opcao_c_h4_pecas_trazer_cadastros_bloqueia_duplicata_por_descricao() {
    let mut l = loja("t111-h4-pecas-dup", LOJA_CNPJ);
    let nf601 = fixture_codigos("nf601_patral_00008373.xml");
    let nf602 = fixture_codigos("nf602_patral_8373.xml");
    let p1 = pasta_com(&l, "n1", &[("nf601.xml", &nf601)]);
    let p2 = pasta_com(&l, "n2", &[("nf602.xml", &nf602)]);
    let r1 = cadastrar(&mut l, &p1, true);
    assert_eq!(r1["pecas"], 1, "{r1}");
    let prev2 = l.ok("importar_previa", json!({ "arquivos": [p2.clone()] }));
    assert_eq!(prev2["pecasFornecedorNovas"].as_i64(), Some(0), "prévia não propõe duplicar: {prev2}");
    assert_eq!(prev2["vaoParaPendencias"].as_i64(), Some(1), "prévia manda para pendência: {prev2}");
    let r2 = cadastrar(&mut l, &p2, true);
    assert_eq!(r2["pecas"], 0, "não duplicou peça em Peças: {r2}");
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 1);
    let pends = l.ok("xml_pendencias_listar", json!({}));
    assert_eq!(pends.as_array().unwrap().len(), 1, "{pends}");
    assert_eq!(pends[0]["motivo"], "possivel_duplicata_descricao", "{pends}");
}

/// Achado 5 (Hydrogen): atribuir código interno pendente (`definir_codigo`) não quebra a limpeza anti-órfão (A5)
/// nem dispara falso-positivo de D-09 (A6) no primeiro lançamento pelo caixa.
#[test]
fn opcao_c_h5_definir_codigo_interno_nao_quebra_limpeza_nem_d09() {
    // 1) Descarte após definir_codigo continua limpando a peça provisória órfã.
    let mut l = loja("t111-h5-desc", LOJA_CNPJ);
    let a = arquivo(&l, "compra");
    let r = l.ok("compra_importar", json!({ "caminho": a }));
    let compra_id = r["compras"][0]["id"].as_str().unwrap().to_string();
    let pid0 = r["compras"][0]["itens"][0]["peca"]["id"].as_str().unwrap().to_string();
    // Simula peça que nasceu sem faixa (no passado) e recebeu código interno via `definir_codigo` depois,
    // na mesma transação para que a manutenção de códigos não veja a peça entre as duas escritas.
    {
        let mut conn = l.conexao();
        let c = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();
        c.execute(
            "UPDATE produto SET codigo = '', criado_em = '2026-01-01T00:00:00Z', atualizado_em = '2026-01-01T00:00:00Z' WHERE id = ?1",
            [&pid0],
        )
        .unwrap();
        let disp: String =
            c.query_row("SELECT valor FROM config WHERE chave = 'dispositivo_id'", [], |x| x.get(0)).unwrap();
        assert!(rustinho_nucleo::produtos::definir_codigo(&c, &disp, &pid0, "990001").unwrap());
        c.commit().unwrap();
    }
    l.ok("compra_descartar", json!({ "id": compra_id }));
    assert_eq!(n(&l, "SELECT COUNT(*) FROM produto"), 0, "H5: definir_codigo travou a limpeza anti-órfão!");

    // 2) Primeiro lançamento pelo caixa com frete extra após definir_codigo não dispara falso-positivo D-09.
    let mut l2 = loja("t111-h5-d09", LOJA_CNPJ);
    l2.usuario_caixa("Bia", SENHA_BIA);
    l2.entrar("Bia", SENHA_BIA);
    let a2 = arquivo(&l2, "compra2");
    let r2 = l2.ok("compra_importar", json!({ "caminho": a2 }));
    let compra_id2 = r2["compras"][0]["id"].as_str().unwrap().to_string();
    let pid2 = r2["compras"][0]["itens"][0]["peca"]["id"].as_str().unwrap().to_string();
    {
        let mut conn = l2.conexao();
        let c = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();
        c.execute(
            "UPDATE produto SET codigo = '', criado_em = '2026-01-01T00:00:00Z', atualizado_em = '2026-01-01T00:00:00Z' WHERE id = ?1",
            [&pid2],
        )
        .unwrap();
        let disp: String =
            c.query_row("SELECT valor FROM config WHERE chave = 'dispositivo_id'", [], |x| x.get(0)).unwrap();
        assert!(rustinho_nucleo::produtos::definir_codigo(&c, &disp, &pid2, "990002").unwrap());
        c.commit().unwrap();
    }
    conferir_autorizacao(&mut l2, &compra_id2, "135260000000001");
    let c2 = l2.ok("compra_abrir", json!({ "id": compra_id2 }));
    let lanc = l2.ok(
        "compra_lancar",
        json!({ "id": compra_id2, "itens": escolhas_atuais(&c2), "freteExtra": "30,00", "atualizarPrecos": true }),
    );
    assert_eq!(lanc["resumo"]["precosAtualizados"], 0, "H5: falso-positivo D-09 após definir_codigo: {lanc}");
}

/// Achado 8 (Hydrogen): descartar rascunho ou lançar com item ignorado fecha pendências exclusivas da nota;
/// e uma pendência antiga `"sem_vinculo"` não trava o cadastro automático na Opção C.
#[test]
fn opcao_c_h8_descartar_ou_ignorar_limpa_pendencia_e_sem_vinculo_antiga_nao_trava() {
    // 1) Descartar rascunho fecha pendências exclusivas daquela nota.
    let mut l = loja("t111-h8-desc", LOJA_CNPJ);
    let nf900 = acervo_compras("nf900.xml");
    let p = pasta_com(&l, "n900", &[("nf900.xml", &nf900)]);
    let r = l.ok("compra_importar", json!({ "caminho": p }));
    let id = r["compras"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(n(&l, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente'"), 2);
    l.ok("compra_descartar", json!({ "id": id }));
    assert_eq!(
        n(&l, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente'"),
        0,
        "H8: pendências do rascunho descartado ficaram órfãs!"
    );

    // 2) Lançar marcando item pendente como "ignorar" encerra a pendência daquele item.
    let mut l2 = loja("t111-h8-ign", LOJA_CNPJ);
    let nf503 = acervo_compras("nf503.xml");
    let p2 = pasta_com(&l2, "n503", &[("nf503.xml", &nf503)]);
    let r2 = l2.ok("compra_importar", json!({ "caminho": p2 }));
    let id2 = r2["compras"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(n(&l2, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente'"), 2);
    let c2 = l2.ok("compra_abrir", json!({ "id": id2 }));
    let its = c2["itens"].as_array().unwrap();
    conferir_autorizacao(&mut l2, &id2, "135260000000503");
    l2.ok(
        "compra_lancar",
        json!({
            "id": id2,
            "itens": [
                { "id": its[0]["id"], "acao": "nova", "produtoId": "", "fator": "1", "baixarPreco": false },
                { "id": its[1]["id"], "acao": "ignorar", "produtoId": "", "fator": "1", "baixarPreco": false }
            ]
        }),
    );
    assert_eq!(
        n(&l2, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente'"),
        0,
        "H8: pendência do item ignorado no lançar ficou aberta!"
    );

    // 3) Pendência antiga `sem_vinculo` (vinda de Peças sem "Peças do fornecedor") não trava o cadastro automático
    //    na Opção C ao importar por Compras, e é resolvida automaticamente!
    let mut l3 = loja("t111-h8-antiga", LOJA_CNPJ);
    let a = arquivo(&l3, "compra");
    l3.ok(
        "importar_cadastros",
        json!({ "arquivos": [a.clone()], "clientes": false, "fornecedores": true, "pecasLoja": false,
                "pecasFornecedor": false, "compras": false }),
    );
    assert_eq!(
        n(
            &l3,
            "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente' AND motivo = 'sem_vinculo'"
        ),
        3
    );
    let r3 = l3.ok("compra_importar", json!({ "caminho": a }));
    assert_eq!(r3["pecasCadastradas"], 3, "H8: pendência antiga sem_vinculo travou a Opção C: {r3}");
    assert_eq!(n(&l3, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente'"), 0);
}

/// Achado 9 (Hydrogen): `compra_abrir` expõe `motivoPendencia` legível nos itens pendentes,
/// `temProvisoriasDescartaveis` correto inclusive na 2ª nota após descarte da 1ª, e prévia de `precoNovo`
/// coerente com o preço gravado no lançamento com `freteExtra`.
#[test]
fn opcao_c_h9_ficha_motivo_pendencia_provisorias_e_previa_coerente() {
    // 1) motivoPendencia no item pendente.
    let mut l = loja("t111-h9-motivo", LOJA_CNPJ);
    let nf900 = acervo_compras("nf900.xml");
    let p = pasta_com(&l, "n900", &[("nf900.xml", &nf900)]);
    let r = l.ok("compra_importar", json!({ "caminho": p }));
    let id900 = r["compras"][0]["id"].as_str().unwrap().to_string();
    let c900 = l.ok("compra_abrir", json!({ "id": id900 }));
    let it0 = &c900["itens"][0];
    assert!(
        it0["motivoPendencia"].as_str().unwrap_or("").contains("muito curto"),
        "H9: falta motivoPendencia legível no item: {it0}"
    );

    // 2) temProvisoriasDescartaveis na 2ª nota após descartar a 1ª.
    let mut l2 = loja("t111-h9-desc2", LOJA_CNPJ);
    let nf501 = acervo_compras("nf501.xml");
    let nf502 = acervo_compras("nf502.xml");
    let p2 = pasta_com(&l2, "lote", &[("01_nf501.xml", &nf501), ("02_nf502.xml", &nf502)]);
    let r2 = l2.ok("compra_importar", json!({ "caminho": p2 }));
    let compras = r2["compras"].as_array().unwrap();
    let id501 = compras.iter().find(|c| c["numero"] == "501").unwrap()["id"].as_str().unwrap().to_string();
    let id502 = compras.iter().find(|c| c["numero"] == "502").unwrap()["id"].as_str().unwrap().to_string();
    l2.ok("compra_descartar", json!({ "id": id501 }));
    let c502 = l2.ok("compra_abrir", json!({ "id": id502 }));
    assert_eq!(c502["temProvisoriasDescartaveis"], true, "H9: 2ª nota não sinalizou provisórias descartáveis: {c502}");

    // 3) Prévia `precoNovo` com freteExtra bate exatamente com `precoAtual` após lançar.
    let mut l3 = loja("t111-h9-previa", LOJA_CNPJ);
    let a = arquivo(&l3, "compra");
    let r3 = l3.ok("compra_importar", json!({ "caminho": a }));
    let id3 = r3["compras"][0]["id"].as_str().unwrap().to_string();
    let c3 = l3.ok("compra_abrir", json!({ "id": id3 }));
    let c3_frete = l3.ok(
        "compra_atualizar",
        json!({ "id": id3, "freteExtra": "104,00", "atualizarPrecos": true, "observacoes": "", "gerarPagar": false,
                "itens": escolhas_atuais(&c3) }),
    );
    let preco_previsto = c3_frete["itens"][0]["peca"]["precoNovo"].as_str().unwrap().to_string();
    conferir_autorizacao(&mut l3, &id3, "135260000000001");
    let lanc = l3.ok(
        "compra_lancar",
        json!({ "id": id3, "freteExtra": "104,00", "atualizarPrecos": true, "observacoes": "", "gerarPagar": false,
                "itens": escolhas_atuais(&c3_frete) }),
    );
    let preco_lancado = lanc["compra"]["itens"][0]["peca"]["precoAtual"].as_str().unwrap().to_string();
    assert_eq!(preco_previsto, preco_lancado, "H9: prévia precoNovo divergiu do preço gravado no lançar!");
}

// ---------------------------------------------------------------------------
// Rodada v3 — Provas das ressalvas da 2ª conferência independente (Hydrogen)
// ---------------------------------------------------------------------------

/// V2-1 (Médio — Hydrogen 2ª conferência): em peça provisória virgem (`acao == "nova"`,
/// `achadoPor == "importacao"`), mudar `fator = 2` NÃO deve mostrar `custoBaixou: true`
/// (falso rádio "fica / baixa" que voltava sozinho) e a prévia `precoNovo` deve bater
/// exatamente com o preço gravado em `lancar()`. Já em peça editada manualmente antes do
/// lançamento, `custoBaixou` e `baixarPreco: false` são respeitados tanto na prévia quanto no lançar.
#[test]
fn opcao_c_v3_v2_1_peca_virgem_fator_sem_falso_custo_baixou_e_editada_respeita_escolha() {
    // 1) Peça virgem com fator = 2 e baixarPreco = false.
    let mut l = loja("t111-v3-v21-virgem", LOJA_CNPJ);
    let a = arquivo(&l, "compra");
    let r = l.ok("compra_importar", json!({ "caminho": a }));
    let id = r["compras"][0]["id"].as_str().unwrap().to_string();
    let c0 = l.ok("compra_abrir", json!({ "id": id }));
    let mut escolhas = escolhas_atuais(&c0);
    escolhas[0]["fator"] = json!("2");
    escolhas[0]["baixarPreco"] = json!(false);
    let c1 = l.ok(
        "compra_atualizar",
        json!({ "id": id, "freteExtra": "", "atualizarPrecos": false, "observacoes": "", "gerarPagar": false,
                "itens": escolhas }),
    );
    let p0 = &c1["itens"][0]["peca"];
    assert_eq!(
        p0["custoBaixou"], false,
        "V2-1: peça virgem da importação não tem custo anterior consolidado e não pode exibir caixa custoBaixou: {p0}"
    );
    assert_eq!(p0["custoAtual"], "", "V2-1: peça virgem não deve exibir falso 'antes R$ ...': {p0}");
    let preco_previsto = p0["precoNovo"].as_str().unwrap().to_string();
    assert_eq!(p0["precoAtual"], preco_previsto, "V2-1: peça virgem não deve exibir falso 'era R$ ...': {p0}");
    conferir_autorizacao(&mut l, &id, "135260000000001");
    let lanc = l.ok(
        "compra_lancar",
        json!({ "id": id, "freteExtra": "", "atualizarPrecos": false, "observacoes": "", "gerarPagar": false,
                "itens": escolhas_atuais(&c1) }),
    );
    assert_eq!(
        lanc["compra"]["itens"][0]["peca"]["precoAtual"].as_str().unwrap(),
        preco_previsto,
        "V2-1: preço gravado no lançar deve bater 100% com a prévia"
    );

    // 2) Peça já editada manualmente pelo gerente: fator = 2 com baixarPreco = false mantém o preço editado.
    let mut l2 = loja("t111-v3-v21-editada", LOJA_CNPJ);
    let a2 = arquivo(&l2, "compra2");
    let r2 = l2.ok("compra_importar", json!({ "caminho": a2 }));
    let id2 = r2["compras"][0]["id"].as_str().unwrap().to_string();
    let pid0 = r2["compras"][0]["itens"][0]["peca"]["id"].as_str().unwrap().to_string();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let mut fp = l2.ok("produto_abrir", json!({ "id": pid0 }));
    fp["precos"][0]["preco"] = json!("150,00");
    fp["precos"][0]["lucro"] = json!("");
    l2.ok("produto_salvar", fp);

    let c2 = l2.ok("compra_abrir", json!({ "id": id2 }));
    let mut esc2 = escolhas_atuais(&c2);
    esc2[0]["fator"] = json!("2");
    esc2[0]["baixarPreco"] = json!(false);
    let c2_upd = l2.ok(
        "compra_atualizar",
        json!({ "id": id2, "freteExtra": "", "atualizarPrecos": true, "observacoes": "", "gerarPagar": false,
                "itens": esc2 }),
    );
    assert_eq!(c2_upd["itens"][0]["peca"]["custoBaixou"], true, "peça já editada mostra redução de custo");
    assert_eq!(c2_upd["itens"][0]["peca"]["precoNovo"], "150,00", "baixarPreco=false mantém preço na prévia");
    conferir_autorizacao(&mut l2, &id2, "135260000000001");
    let lanc2 = l2.ok(
        "compra_lancar",
        json!({ "id": id2, "freteExtra": "", "atualizarPrecos": true, "observacoes": "", "gerarPagar": false,
                "itens": escolhas_atuais(&c2_upd) }),
    );
    assert_eq!(lanc2["compra"]["itens"][0]["peca"]["precoAtual"], "150,00");
}

/// V2-3 e V2-4 (Baixos — Hydrogen 2ª conferência):
/// - V2-3: no modo `corrigir: true`, manter o GTIN comercial inalterado preserva GTINs
///   tributáveis/extras do XML; alterar o GTIN grava `origem = "manual"`;
/// - V2-4: `acao: "nova"` mesmo sem `corrigir: true` não rouba código de fornecedor já ligado a outra peça.
#[test]
fn opcao_c_v3_v2_3_preserva_gtin_extra_e_v2_4_bloqueia_roubo_sem_corrigir() {
    // V2-3a: pendência com GTIN comercial + GTIN tributável (`nf604`):
    // provoca pendência `possivel_duplicata_descricao` (sem conflito de GTIN), depois corrige só o nome.
    let mut l = loja("t111-v3-v23a", LOJA_CNPJ);
    let nf604 = fixture_codigos("nf604_patral_gtin_tributavel.xml");
    // Cria pendência diretamente para o XML da nf604 com ambos GTINs livres no catálogo:
    // cadastrando primeiro uma peça sem GTIN com descrição igual → `possivel_duplicata_descricao`?
    // Como nf604 tem GTIN livre e código forte, o bloqueio por descrição pega na 1ª importação!
    let mut f_dup = l.ok("produto_novo", json!({}));
    f_dup["nome"] = json!("LAMPADA H7 TESTE CAIXA COM 10");
    f_dup["precos"][0]["preco"] = json!("30,00");
    l.ok("produto_salvar", f_dup);
    let p604 = pasta_com(&l, "n604", &[("nf604.xml", &nf604)]);
    l.ok("compra_importar", json!({ "caminho": p604 }));
    let pends = l.ok("xml_pendencias_listar", json!({}));
    assert_eq!(pends.as_array().unwrap().len(), 1, "{pends}");
    let gtin_com = pends[0]["gtinComercial"].as_str().unwrap().to_string();
    assert!(!gtin_com.is_empty(), "{pends}");
    let res = l.ok(
        "xml_pendencia_resolver",
        json!({
            "id": pends[0]["id"],
            "acao": "nova",
            "produtoId": "",
            "corrigir": true,
            "nome": "LAMPADA H7 PATRAL CAIXA",
            "codigoFornecedor": pends[0]["codigoFornecedor"],
            "codigoBarras": gtin_com,
            "unidade": "CX"
        }),
    );
    let pid = res["produtoId"].as_str().unwrap().to_string();
    assert!(
        n(&l, &format!("SELECT COUNT(*) FROM produto_gtin WHERE produto_id = '{pid}'")) >= 2,
        "V2-3: corrigir apenas o nome apagou o GTIN tributável/extra do XML!"
    );

    // V2-3b: alterar o GTIN manualmente grava origem = "manual" em produto_gtin e gtins_json.
    let mut l2 = loja("t111-v3-v23b", LOJA_CNPJ);
    let nf900 = acervo_compras("nf900.xml");
    let p900 = pasta_com(&l2, "n900", &[("nf900.xml", &nf900)]);
    l2.ok("compra_importar", json!({ "caminho": p900 }));
    let pends2 = l2.ok("xml_pendencias_listar", json!({}));
    let pid_pend = pends2[0]["id"].as_str().unwrap().to_string();
    let res2 = l2.ok(
        "xml_pendencia_resolver",
        json!({
            "id": pid_pend,
            "acao": "nova",
            "produtoId": "",
            "corrigir": true,
            "nome": "LAMPADA H4 MANUAL",
            "codigoFornecedor": "F2-H4",
            "codigoBarras": "7891000000014",
            "unidade": "UN"
        }),
    );
    let pid2 = res2["produtoId"].as_str().unwrap().to_string();
    let origem_gtin: String = l2
        .conexao()
        .query_row("SELECT origem FROM produto_gtin WHERE produto_id = ?1 LIMIT 1", [&pid2], |x| x.get(0))
        .unwrap();
    let gtins_pend: String = l2
        .conexao()
        .query_row("SELECT gtins_json FROM xml_pendencia_identificacao WHERE id = ?1", [&pid_pend], |x| x.get(0))
        .unwrap();
    assert_eq!(origem_gtin, "manual");
    assert!(gtins_pend.contains("\"manual\""), "V2-3: gtins_json gravou origem falsa de cEAN: {gtins_pend}");

    // V2-4: `acao: "nova"` SEM `corrigir: true` numa pendência cujo código já pertence a outra peça é recusado!
    let mut l3 = loja("t111-v3-v24", LOJA_CNPJ);
    let nf501 = acervo_compras("nf501.xml");
    let p501 = pasta_com(&l3, "n501", &[("nf501.xml", &nf501)]);
    l3.ok("compra_importar", json!({ "caminho": p501 }));
    let dono_antes: String = l3
        .conexao()
        .query_row("SELECT produto_id FROM produto_fornecedor WHERE codigo = 'F1-200'", [], |x| x.get(0))
        .unwrap();
    // Importa nf503: F1-200 com 2 correias diferentes gera pendência (codigo_repetido) com codigo_fornecedor = 'F1-200'.
    let nf503 = acervo_compras("nf503.xml");
    let p503 = pasta_com(&l3, "n503", &[("nf503.xml", &nf503)]);
    l3.ok("compra_importar", json!({ "caminho": p503 }));
    let pends3 = l3.ok("xml_pendencias_listar", json!({}));
    assert!(!pends3.as_array().unwrap().is_empty());
    let err = l3.chamar("xml_pendencia_resolver", json!({ "id": pends3[0]["id"], "acao": "nova", "produtoId": "" }));
    assert_eq!(err["ok"], false, "V2-4: acao nova sem corrigir roubou código F1-200 de outra peça: {err}");
    assert_eq!(err["campo"], "codigoFornecedor", "{err}");
    let dono_depois: String = l3
        .conexao()
        .query_row("SELECT produto_id FROM produto_fornecedor WHERE codigo = 'F1-200'", [], |x| x.get(0))
        .unwrap();
    assert_eq!(dono_depois, dono_antes, "V2-4: vínculo original preservado");
}

// ---------------------------------------------------------------------------
// 0.9.19-dev.1 (Pacote 1): T110/P1, T110/N8, T059-R9
// ---------------------------------------------------------------------------

/// T110/P1: N3 com 3 cópias da mesma chave (sem protocolo + sem protocolo + autorizada,
/// e sem protocolo + autorizada + autorizada): escolhe exatamente uma vez a cópia autorizada,
/// sem contar duplicado nem deixar sobrando em `comprasNaoServe`.
#[test]
fn t110_p1_tres_copias_mesma_chave_prefere_autorizada() {
    let ini = EXEMPLO.find("<NFe xmlns").unwrap();
    let fim = EXEMPLO.find("</NFe>").unwrap() + "</NFe>".len();
    let sem_protocolo = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}\n", &EXEMPLO[ini..fim]);

    for (caso, arquivos) in [
        ("sem-sem-com", [sem_protocolo.as_str(), sem_protocolo.as_str(), EXEMPLO]),
        ("sem-com-com", [sem_protocolo.as_str(), EXEMPLO, EXEMPLO]),
        ("sem-com-sem", [sem_protocolo.as_str(), EXEMPLO, sem_protocolo.as_str()]),
        ("com-sem-sem", [EXEMPLO, sem_protocolo.as_str(), sem_protocolo.as_str()]),
    ] {
        let mut l = loja(&format!("t110-p1-{caso}"), LOJA_CNPJ);
        let p = pasta_com(&l, "tres", &[("01.xml", arquivos[0]), ("02.xml", arquivos[1]), ("03.xml", arquivos[2])]);
        let prev = l.ok("importar_previa", json!({ "arquivos": [p.clone()] }));
        assert_eq!(prev["notas"].as_i64(), Some(1), "{caso}: {prev}");
        assert_eq!(prev["comprasNovas"].as_i64(), Some(1), "{caso}: {prev}");
        assert_eq!(prev["comprasNaoServe"].as_i64(), Some(0), "{caso}: {prev}");
        let r = cadastrar(&mut l, &p, true);
        assert_eq!(r["compras"], 1, "{caso}: {r}");
        assert_eq!(n(&l, "SELECT COUNT(*) FROM compra"), 1, "{caso}");
    }
}

/// T110/N8: em pacote (pasta, .zip/.rar ou seleção múltipla), `compra_importar` devolve resumo enxuto
/// (`id` + `numero`, sem `itens` pesados); em arquivo único, continua devolvendo a ficha completa.
#[test]
fn t110_n8_pacote_devolve_resumo_enxuto_e_sozinho_ficha_completa() {
    let mut l = loja("t110-n8-pacote", LOJA_CNPJ);
    let nf501 = acervo_compras("nf501.xml");
    let nf502 = acervo_compras("nf502.xml");
    let p = pasta_com(&l, "lote", &[("01_nf501.xml", &nf501), ("02_nf502.xml", &nf502)]);
    let r = l.ok("compra_importar", json!({ "caminho": p }));
    let compras = r["compras"].as_array().unwrap();
    assert_eq!(compras.len(), 2, "{r}");
    for c in compras {
        assert!(!c["id"].as_str().unwrap_or("").is_empty(), "{c}");
        assert!(!c["numero"].as_str().unwrap_or("").is_empty(), "{c}");
        assert!(c.get("itens").is_none(), "T110/N8: pacote não deve carregar ficha pesada `itens`: {c}");
    }

    let mut l2 = loja("t110-n8-sozinho", LOJA_CNPJ);
    let arq = arquivo(&l2, "unico");
    let r2 = l2.ok("compra_importar", json!({ "caminho": arq }));
    assert!(r2["compras"][0].get("itens").is_some(), "arquivo único mantém ficha completa: {r2}");
}

/// T059-R9: notas recusadas por CNPJ diferente nunca gravam seus dados em `operacao_feita`,
/// nem quando vêm sozinhas nem em lote misto com notas válidas.
#[test]
fn t059_r9_conflito_cnpj_nunca_e_gravado_em_operacao_feita() {
    // 1) Só conflito: nenhuma linha em `operacao_feita`.
    let mut l1 = loja("t059-r9-so-conflito", OUTRO_CNPJ);
    let a = arquivo(&l1, "conflito");
    let r1 = l1.ok("compra_importar", json!({ "caminho": a, "chaveOperacao": "op-r9-so-conflito" }));
    assert_eq!(r1["conflitos"].as_array().unwrap().len(), 1, "{r1}");
    assert!(!r1["conflitos"][0]["chave"].as_str().unwrap_or("").is_empty(), "D-IMG-1: conflito leva chave: {r1}");
    assert_eq!(
        n(&l1, "SELECT COUNT(*) FROM operacao_feita WHERE comando = 'compra_importar'"),
        0,
        "T059-R9: conflito puro não pode gravar linha em operacao_feita"
    );

    // 2) Pacote misto (1 nota válida + 1 nota de outro CNPJ): usando `loja_cnpj = 77888999000181`,
    // `vendas/nf13.xml` envolta no `<nfeProc>` com seu próprio DigestValue (dest=77888999000181) é compra válida
    // e `compras/nf501.xml` (dest=11444777000161) é conflito real assinado.
    // A resposta ao vivo devolve ambos, mas `operacao_feita` grava sempre `conflitos: []` (sem vazar CNPJ de terceiro).
    let mut l2 = loja("t059-r9-misto", "77888999000181");
    let nf13 = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao/vendas/nf13.xml"),
    )
    .unwrap();
    let nfe_ini = nf13.find("<NFe").unwrap();
    let nf_valida = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <nfeProc xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"4.00\">{}\
         <protNFe versao=\"4.00\"><infProt><chNFe>35260911444777000161550010000000131000000941</chNFe>\
         <cStat>100</cStat><dhRecbto>2026-09-25T10:01:00-03:00</dhRecbto><nProt>135260000000013</nProt>\
         <digVal>HJzpHvrwjWQVVxmlf7ThyPuXoNQ=</digVal></infProt></protNFe></nfeProc>",
        &nf13[nfe_ini..]
    );
    let nf_outro = acervo_compras("nf501.xml");
    let p_misto = pasta_com(&l2, "misto", &[("01_valida.xml", &nf_valida), ("02_outro_cnpj.xml", &nf_outro)]);
    let r2 = l2.ok("compra_importar", json!({ "caminho": p_misto, "chaveOperacao": "op-r9-misto" }));
    assert_eq!(r2["compras"].as_array().unwrap().len(), 1, "{r2}");
    assert_eq!(r2["conflitos"].as_array().unwrap().len(), 1, "{r2}");
    let salvo: String = l2
        .conexao()
        .query_row(
            "SELECT resultado FROM operacao_feita WHERE comando = 'compra_importar' ORDER BY feita_ms DESC LIMIT 1",
            [],
            |x| x.get(0),
        )
        .unwrap();
    let v: Value = serde_json::from_str(&salvo).unwrap();
    assert_eq!(v["conflitos"], json!([]), "T059-R9: operacao_feita não deve armazenar conflitos: {salvo}");
    assert!(!salvo.contains(LOJA_CNPJ), "T059-R9: CNPJ de terceiro não pode aparecer em operacao_feita: {salvo}");
}

/// T110/N6 (benchmark sob demanda): pasta com 3.000 arquivos XML assinados em 10 subpastas
/// (simulando exportação real com compras, repetições e outros documentos) medindo tempo,
/// tamanho da resposta JSON (N8 enxuto) e pico de memória (VmHWM no Linux).
/// Execute com: `cargo test --release -p rustinho-nucleo --test importacao_compartilhada t110_n6_benchmark_3000_xmls -- --ignored --nocapture`
#[test]
#[ignore]
fn t110_n6_benchmark_3000_xmls() {
    fn rss_hwm_kib() -> u64 {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("VmHWM:"))
                    .and_then(|l| l.split_whitespace().nth(1))
                    .and_then(|n| n.parse().ok())
            })
            .unwrap_or(0)
    }

    let mut l = loja("t110-n6-bench", LOJA_CNPJ);
    let raiz = l.pasta.join("lote_3000");
    let amostras = [
        acervo_compras("nf501.xml"),
        acervo_compras("nf502.xml"),
        acervo_compras("nf503.xml"),
        acervo_compras("nf900.xml"),
        fixture_codigos("nf604_patral_gtin_tributavel.xml"),
        EXEMPLO.to_string(),
    ];
    for i in 0..3000usize {
        let sub = raiz.join(format!("sub_{:02}", i / 300));
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join(format!("nota_{i:04}.xml")), &amostras[i % amostras.len()]).unwrap();
    }
    let caminho = raiz.display().to_string();

    let hwm0 = rss_hwm_kib();
    let t0 = std::time::Instant::now();
    let prev = l.ok("importar_previa", json!({ "arquivos": [caminho.clone()] }));
    let dt_prev = t0.elapsed();
    let hwm1 = rss_hwm_kib();
    assert_eq!(prev["notas"].as_i64(), Some(amostras.len() as i64), "{prev}");

    let t1 = std::time::Instant::now();
    let imp = l.ok("compra_importar", json!({ "caminho": caminho, "chaveOperacao": "bench-t110-n6" }));
    let dt_imp = t1.elapsed();
    let hwm2 = rss_hwm_kib();
    let compras = imp["compras"].as_array().unwrap();
    let json_bytes = serde_json::to_vec(&imp).unwrap().len();
    assert_eq!(compras.len(), amostras.len(), "{imp}");
    assert!(compras[0].get("itens").is_none(), "T110/N8 enxuto");
    println!(
        "T110/N6 (3000 XMLs assinados em 10 subpastas): previa={:.2}s | compra_importar={:.2}s | json_resp={:.1} KiB | VmHWM={:.1}->{:.1}->{:.1} MiB",
        dt_prev.as_secs_f64(),
        dt_imp.as_secs_f64(),
        json_bytes as f64 / 1024.0,
        hwm0 as f64 / 1024.0,
        hwm1 as f64 / 1024.0,
        hwm2 as f64 / 1024.0,
    );
    assert!(dt_prev.as_secs_f64() < 15.0, "prévia lenta: {dt_prev:?}");
    assert!(dt_imp.as_secs_f64() < 20.0, "importação lenta: {dt_imp:?}");
    assert!(hwm2.saturating_sub(hwm0) < 64 * 1024, "delta VmHWM alto: {} KiB", hwm2.saturating_sub(hwm0));
}
