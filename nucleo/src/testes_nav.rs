//! Navegação contextual guiada (piloto: Peças › Importar XML › Configurações ›
//! Loja › volta a Peças). O que o núcleo garante:
//!
//! - a falta do CNPJ da loja na importação vem com o requisito que falta
//!   (`campo` = "requisito:loja.cnpj"), para a tela levar ao lugar certo sem
//!   depender do texto da mensagem;
//! - `requisito_conferir` diz, pelo banco, se o requisito foi satisfeito
//!   (CNPJ salvo e válido pela mesma regra de `config_salvar`); a tela só
//!   volta à origem quando ele diz que sim;
//! - `arquivos_conferir` diz quais arquivos escolhidos continuam no lugar,
//!   para a importação seguir sem perder as outras escolhas.
//!
//! Nada disso grava: os três comandos estão em `SO_LEITURA`.

use serde_json::{json, Value};

fn chamar(s: &mut crate::Servico, cmd: &str, d: Value) -> Value {
    serde_json::from_str(&crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| {
        s.chamar(cmd, x)
    }))
    .unwrap()
}

fn ok(s: &mut crate::Servico, cmd: &str, d: Value) -> Value {
    let r = chamar(s, cmd, d);
    assert_eq!(r["ok"], true, "{cmd}: {r}");
    r["dados"].clone()
}

/// Loja nova sem CNPJ (gerente Ana conectada), e uma pasta com um XML.
fn loja() -> (crate::Servico, std::path::PathBuf) {
    let mut s = crate::Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
    );
    let pasta = std::env::temp_dir().join(format!("rustinho-nav-{}", crate::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::write(pasta.join("compra.xml"), crate::nfe_xml::EXEMPLO).unwrap();
    (s, pasta)
}

/// O que a tela Configurações manda ao salvar: o que leu, com o CNPJ trocado.
fn salvar_cnpj(s: &mut crate::Servico, cnpj: &str) -> Value {
    let c = ok(s, "config_ler", json!({}));
    let tabelas: Vec<Value> = c["tabelas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| json!({ "numero": t["numero"], "nome": t["nome"], "lucroPadrao": t["lucroPadrao"] }))
        .collect();
    chamar(
        s,
        "config_salvar",
        json!({ "loja": c["loja"], "caixa": c["caixa"], "cnpj": cnpj, "uf": c["uf"], "endereco": c["endereco"],
                "telefone": c["telefone"], "imprimirDireto": c["imprimirDireto"], "tabelas": tabelas,
                "crediarioMulta": c["crediarioMulta"], "crediarioJuros": c["crediarioJuros"],
                "crediarioCarencia": c["crediarioCarencia"], "orcamentoValidade": c["orcamentoValidade"],
                "rodapeVenda": c["rodapeVenda"], "rodapeOrcamento": c["rodapeOrcamento"], "rodapeOs": c["rodapeOs"],
                "imprimirLocal": c["imprimirLocal"] }),
    )
}

fn satisfeito(s: &mut crate::Servico) -> bool {
    ok(s, "requisito_conferir", json!({ "id": "loja.cnpj" }))["satisfeito"].as_bool().unwrap()
}

/// Sem CNPJ, a prévia da importação recusa (como antes) e diz qual requisito
/// falta. Com o CNPJ salvo, a mesma prévia passa.
#[test]
fn nav01_previa_sem_cnpj_diz_o_requisito() {
    let (mut s, pasta) = loja();
    let arquivos = json!([pasta.display().to_string()]);
    let r = chamar(&mut s, "importar_previa", json!({ "arquivos": arquivos }));
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["campo"], "requisito:loja.cnpj", "{r}");
    assert!(r["erro"].as_str().unwrap().contains("CNPJ da loja"), "{r}");
    assert_eq!(salvar_cnpj(&mut s, "11.444.777/0001-61")["ok"], true);
    let p = ok(&mut s, "importar_previa", json!({ "arquivos": arquivos }));
    assert_eq!(p["notas"], 1, "{p}");
}

/// O requisito só fica satisfeito com o CNPJ salvo e válido pela regra de
/// `config_salvar`. Campo inválido é recusado ao salvar e o requisito
/// continua pendente; vazio também.
#[test]
fn nav01_requisito_cnpj_so_com_o_salvamento_valido() {
    let (mut s, _) = loja();
    assert!(!satisfeito(&mut s), "loja nova sem CNPJ");
    let r = salvar_cnpj(&mut s, "11.444.777/0001-00");
    assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("cnpj")), "{r}");
    assert!(!satisfeito(&mut s), "CNPJ inválido não foi salvo: continua pendente");
    assert_eq!(salvar_cnpj(&mut s, "")["ok"], true, "vazio é aceito ao salvar (regra de hoje)");
    assert!(!satisfeito(&mut s), "mas não satisfaz o requisito");
    assert_eq!(salvar_cnpj(&mut s, "11.444.777/0001-61")["ok"], true);
    assert!(satisfeito(&mut s), "CNPJ válido salvo");
    // Requisito que o Rustinho não conhece: recusa clara (nada de "satisfeito").
    let r = chamar(&mut s, "requisito_conferir", json!({ "id": "nao.existe" }));
    assert_eq!(r["ok"], false, "{r}");
}

/// RNI-02: um CNPJ gravado mas inválido (de outra versão, de um backup
/// restaurado; `config_salvar` não deixa gravar assim) não passa pela
/// importação: a prévia recusa com o requisito, como sem CNPJ, em vez de
/// tratar as notas da loja como notas de fornecedores.
#[test]
fn nav02_cnpj_gravado_invalido_tambem_e_requisito() {
    let (mut s, pasta) = loja();
    crate::config::gravar(&s.banco_para_teste().conn, "loja_cnpj", "11.444.777/0001-00").unwrap();
    let arquivos = json!([pasta.display().to_string()]);
    let r = chamar(&mut s, "importar_previa", json!({ "arquivos": arquivos }));
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["campo"], "requisito:loja.cnpj", "{r}");
    assert!(r["erro"].as_str().unwrap().contains("não é válido"), "{r}");
    let c = ok(&mut s, "requisito_conferir", json!({ "id": "loja.cnpj" }));
    assert_eq!((c["satisfeito"].clone(), c["falta"].clone()), (json!(false), json!("O CNPJ salvo não é válido.")));
    assert_eq!(salvar_cnpj(&mut s, "11.444.777/0001-61")["ok"], true);
    assert_eq!(ok(&mut s, "importar_previa", json!({ "arquivos": arquivos }))["notas"], 1);
}

fn contar(s: &mut crate::Servico, tabela: &str) -> i64 {
    s.banco_para_teste().conn.query_row(&format!("SELECT COUNT(*) FROM {tabela}"), [], |l| l.get(0)).unwrap()
}

#[test]
fn pec03_escolha_da_compra_e_da_pasta_chega_as_parcelas_sem_reativar_ninguem() {
    use crate::compras::{self, CompraEntrada, ItemEntrada};
    for via_pasta in [false, true] {
        let (mut s, pasta) = loja();
        let nota = crate::nfe_xml::ler(crate::nfe_xml::EXEMPLO).unwrap();
        let doc = crate::documento::limpar(&nota.emitente.documento);
        assert_eq!(salvar_cnpj(&mut s, &nota.destinatario)["ok"], true);
        let b = s.banco_para_teste();
        for (id, ativo, documento) in
            [("antiga", false, &doc[..]), ("primeira", true, &doc), ("outra", true, &doc), ("alheia", true, "")]
        {
            b.conn.execute(
                "INSERT INTO pessoa(id,codigo,fornecedor,tipo,nome,documento,ativo,criado_em,atualizado_em,dispositivo)
                 VALUES (?1,'',1,'J',?1,?2,?3,?4,?4,?5)",
                rusqlite::params![id, documento, ativo, crate::tempo::agora(), b.dispositivo],
            ).unwrap();
            if id != "antiga" {
                crate::auditoria::registrar(&b.conn, &b.dispositivo, None, "pessoa.criar", "pessoa", id, &[]).unwrap();
            }
        }
        // A última edição pode vir de outro computador. Ela não muda a origem.
        assert!(crate::pessoas::definir_codigo(&b.conn, "outro", "primeira", "P-01").unwrap());
        assert_eq!(contar(&mut s, "pessoa WHERE id='primeira' AND dispositivo='outro'"), 1);
        let mut pedido = if via_pasta {
            json!({"arquivos":[pasta],"fornecedores":true,"compras":true,"pecasFornecedor":true})
        } else {
            json!({"caminhos":[pasta.join("compra.xml")]})
        };
        let consulta = if via_pasta { "importar_previa" } else { "compra_importar" };
        let inicial = ok(&mut s, consulta, pedido.clone());
        assert_eq!(inicial["fornecedoresConferir"][0]["fichas"].as_array().map(Vec::len), Some(3));
        let fichas = inicial["fornecedoresConferir"][0]["fichas"].as_array().unwrap();
        let editada = fichas.iter().find(|f| f["id"] == "primeira").unwrap();
        assert!(editada["caixa"].as_str().unwrap().contains("Caixa 1"), "a edição trocou a origem");
        for f in fichas {
            if f["id"] == "antiga" {
                assert_eq!(f["caixa"], "", "sem registro de criação não se deve inventar uma origem");
            } else {
                assert!(f["caixa"].as_str().is_some_and(|n| n.contains("Caixa 1")), "faltou o caixa de origem");
            }
            assert!(f["criadoEm"].as_str().is_some_and(|t| !t.is_empty()), "faltou a data da ficha");
        }
        assert_eq!(contar(&mut s, "operacao_feita WHERE comando='compra_importar'"), 0, "escolha não é uma compra");
        assert_eq!(contar(&mut s, "operacao_em_curso WHERE comando='compra_importar'"), 0);
        for recusada in ["antiga", "alheia", "ausente"] {
            pedido["fornecedoresEscolhidos"] = json!({(doc.clone()):recusada});
            let cmd = if via_pasta { "importar_cadastros" } else { consulta };
            let r = chamar(&mut s, cmd, pedido.clone());
            assert!(r["ok"] == false || r["dados"]["fornecedoresConferir"][0]["documento"] == doc);
            assert_eq!(contar(&mut s, "compra"), 0);
            assert_eq!(contar(&mut s, "produto"), 0);
        }
        pedido["fornecedoresEscolhidos"] = json!({(doc.clone()):"outra"});
        if via_pasta {
            let previa = ok(&mut s, consulta, pedido.clone());
            pedido["carimbo"] = previa["carimbo"].clone();
            let mut trocado = pedido.clone();
            trocado["fornecedoresEscolhidos"][&doc] = json!("primeira");
            assert_eq!(chamar(&mut s, "importar_cadastros", trocado)["ok"], false);
            assert_eq!(contar(&mut s, "compra"), 0);
            ok(&mut s, "importar_cadastros", pedido);
        } else {
            assert_eq!(contar(&mut s, "operacao_feita WHERE comando='compra_importar'"), 0);
            ok(&mut s, consulta, pedido);
            assert_eq!(contar(&mut s, "operacao_feita WHERE comando='compra_importar'"), 1);
        }
        let b = s.banco_para_teste();
        let c = &b.conn;
        let (id, usuario): (String, String) = c
            .query_row("SELECT id,criado_por FROM compra WHERE fornecedor_id='outra'", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        let itens = compras::ficha(c, &id)
            .unwrap()
            .itens
            .into_iter()
            .map(|i| ItemEntrada {
                id: i.id,
                fator: "1".into(),
                acao: if i.acao.is_empty() { "nova".into() } else { i.acao },
                produto_id: i.peca.map(|p| p.id).unwrap_or_default(),
                ..Default::default()
            })
            .collect();
        compras::atualizar(c, &CompraEntrada { id: id.clone(), gerar_pagar: true, itens, ..Default::default() })
            .unwrap();
        compras::liberar_para_teste(c, &b.dispositivo, &id);
        assert_eq!(compras::lancar(c, &b.dispositivo, &usuario, &id).unwrap().parcelas_pagar, 2);
        assert_eq!(contar(&mut s, "conta_pagar WHERE fornecedor_id='outra'"), 2);
        assert_eq!(contar(&mut s, "pessoa WHERE id='antiga' AND ativo=0"), 1);
        assert_eq!(contar(&mut s, "pessoa"), 4);
        assert_eq!(contar(&mut s, "produto_fornecedor WHERE fornecedor_id!='outra'"), 0);
    }
}

/// Etapa 1 (0.9.17): Compras sem o CNPJ da loja, ou com um inválido gravado,
/// não importa: recusa com o requisito (a tela leva a Configurações › Loja),
/// sem gravar nada. Salvo o CNPJ válido, o mesmo arquivo importa — quando a
/// tela mandar de novo (nada é importado sozinho).
#[test]
fn nav03_compras_sem_cnpj_e_requisito() {
    let (mut s, pasta) = loja();
    let caminho = pasta.join("compra.xml").display().to_string();
    let antes = (contar(&mut s, "compra"), contar(&mut s, "pessoa"));
    let r = chamar(&mut s, "compra_importar", json!({ "caminho": caminho }));
    assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("requisito:loja.cnpj")), "{r}");
    assert!(r["erro"].as_str().unwrap().contains("nota de compra"), "{r}");
    crate::config::gravar(&s.banco_para_teste().conn, "loja_cnpj", "11.444.777/0001-00").unwrap();
    let r = chamar(&mut s, "compra_importar", json!({ "caminho": caminho }));
    assert_eq!(r["campo"], "requisito:loja.cnpj", "inválido gravado também: {r}");
    assert!(r["erro"].as_str().unwrap().contains("não é válido"), "{r}");
    assert_eq!((contar(&mut s, "compra"), contar(&mut s, "pessoa")), antes, "nada gravado");
    // Inválido digitado na tela: recusado ao salvar, continua pendente.
    assert_eq!(salvar_cnpj(&mut s, "11.444.777/0001-99")["campo"], "cnpj");
    assert!(!satisfeito(&mut s));
    assert_eq!(salvar_cnpj(&mut s, "11.444.777/0001-61")["ok"], true);
    assert!(satisfeito(&mut s));
    assert_eq!(contar(&mut s, "compra"), antes.0, "salvar o CNPJ não importa nada");
    let r = ok(&mut s, "compra_importar", json!({ "caminho": caminho }));
    assert_eq!(r["compras"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!(r["conflitos"], json!([]), "{r}");
}

#[test]
fn r13_cpf_permitido_no_cadastro_nao_substitui_o_cnpj_para_importar_xml() {
    let (mut s, pasta) = loja();
    let cpf = "12345678909"; // exemplo sintético dos testes de documento
    assert_eq!(salvar_cnpj(&mut s, cpf)["ok"], true);
    assert!(!satisfeito(&mut s), "o requisito da importação exige empresa");
    for comando in ["compra_importar", "importar_previa"] {
        let caminho = pasta.join("compra.xml");
        let r = chamar(&mut s, comando, json!({ "caminhos": [caminho], "arquivos": [caminho] }));
        assert_eq!(r["campo"], "requisito:loja.cnpj", "{comando}");
    }
    assert_eq!(contar(&mut s, "compra"), 0);
    let doc = crate::config::ler(&s.banco_para_teste().conn, "loja_cnpj").unwrap().unwrap();
    assert_eq!(crate::documento::limpar(&doc), cpf);
}

#[test]
fn r13_venda_da_loja_nao_vai_para_a_fila_de_outro_documento() {
    let (mut s, pasta) = loja();
    let propria = crate::nfe_xml::ler(crate::nfe_xml::EXEMPLO).unwrap().emitente.documento;
    assert_eq!(salvar_cnpj(&mut s, &propria)["ok"], true);
    let antes = (contar(&mut s, "compra"), contar(&mut s, "pessoa"), contar(&mut s, "produto"));
    for caminho in [pasta.join("compra.xml"), pasta.clone()] {
        let r = ok(&mut s, "compra_importar", json!({ "caminho": caminho, "guardarEspera": true }));
        assert_eq!(r["compras"], json!([]));
        assert_eq!(r["conflitos"], json!([]), "não é um conflito de destinatário");
        assert!(r["erros"][0].as_str().unwrap().contains("própria loja"));
        let espera = ok(&mut s, "compras_espera", json!({}));
        assert_eq!(espera["notas"], json!([]));
        assert_eq!(espera["arquivos"], json!([]));
    }
    assert_eq!((contar(&mut s, "compra"), contar(&mut s, "pessoa"), contar(&mut s, "produto")), antes);
}

#[test]
fn r13_conferir_de_novo_o_emitente_depois_de_corrigir_o_documento_da_loja() {
    let (mut s, pasta) = loja();
    let outra = "12.345.678/0001-95";
    let propria = crate::nfe_xml::ler(crate::nfe_xml::EXEMPLO).unwrap().emitente.documento;
    assert_eq!(salvar_cnpj(&mut s, outra)["ok"], true);
    let entrada = json!({ "caminho": pasta.join("compra.xml"), "guardarEspera": true });
    let r = ok(&mut s, "compra_importar", entrada);
    assert_eq!(r["conflitos"].as_array().unwrap().len(), 1);
    let fila = |s: &mut crate::Servico| ok(s, "compras_espera", json!({}));
    assert_eq!(fila(&mut s)["notas"].as_array().unwrap().len(), 1);
    assert_eq!(salvar_cnpj(&mut s, &propria)["ok"], true);
    let espera = fila(&mut s);
    assert_eq!(espera["notas"], json!([]));
    assert_eq!(espera["arquivos"], json!([]));
    assert_eq!(salvar_cnpj(&mut s, outra)["ok"], true);
    assert_eq!(fila(&mut s)["notas"].as_array().unwrap().len(), 1, "sem apagar a espera");
}

/// Etapa 1: nota emitida para outro CNPJ. Não entra (regra de hoje) e não é
/// só um erro de texto: vem em `conflitos`, com os dois documentos e a nota
/// para conferir. Nada é gravado e o CNPJ da loja não muda.
#[test]
fn nav04_nota_de_outro_cnpj_vem_como_conflito() {
    let (mut s, pasta) = loja();
    // Terceira empresa, diferente tanto da emitente quanto da destinatária do exemplo.
    assert_eq!(salvar_cnpj(&mut s, "12.345.678/0001-95")["ok"], true);
    let antes = (contar(&mut s, "compra"), contar(&mut s, "pessoa"));
    let r = ok(&mut s, "compra_importar", json!({ "caminho": pasta.join("compra.xml").display().to_string() }));
    assert_eq!((r["compras"].clone(), r["erros"].clone()), (json!([]), json!([])), "{r}");
    let c = &r["conflitos"][0];
    assert_eq!(r["conflitos"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!(c["arquivo"], "compra.xml");
    assert_eq!(c["lojaDocumento"], "12.345.678/0001-95");
    assert_eq!(c["destinatarioDocumento"], "11.444.777/0001-61");
    assert_ne!(c["emitenteDocumento"], "", "{c}");
    assert!(!c["itens"].as_array().unwrap().is_empty(), "a nota para conferir: {c}");
    for campo in ["numero", "emissao", "total", "lojaNome", "emitenteNome", "destinatarioNome"] {
        assert!(c[campo].is_string(), "{campo}: {c}");
    }
    assert_eq!((contar(&mut s, "compra"), contar(&mut s, "pessoa")), antes, "nada gravado");
    let loja: String = crate::config::ler(&s.banco_para_teste().conn, "loja_cnpj").unwrap().unwrap();
    assert_eq!(crate::documento::limpar(&loja), "12345678000195", "o CNPJ da loja não muda");
}

/// Etapa 1: o requisito do Fiscal (estado e CNPJ da loja), conferido pelo
/// banco, com o que falta dito; só satisfeito com os dois salvos e válidos.
#[test]
fn nav05_requisito_do_fiscal_uf_e_cnpj() {
    let (mut s, _) = loja();
    let conferir = |s: &mut crate::Servico| ok(s, "requisito_conferir", json!({ "id": "loja.uf_cnpj" }));
    let c = conferir(&mut s);
    assert_eq!(c["satisfeito"], false);
    let falta = c["falta"].as_str().unwrap().to_string();
    assert!(falta.contains("UF") && falta.contains("CNPJ"), "{falta}");
    assert_eq!(salvar_cnpj(&mut s, "11.444.777/0001-61")["ok"], true);
    let c = conferir(&mut s);
    assert_eq!(
        (c["satisfeito"].clone(), c["falta"].clone()),
        (json!(false), json!("O estado (UF) da loja ainda não está salvo."))
    );
    crate::config::gravar(&s.banco_para_teste().conn, "loja_uf", "ZZ").unwrap();
    assert_eq!(conferir(&mut s)["satisfeito"], false, "UF que não existe");
    crate::config::gravar(&s.banco_para_teste().conn, "loja_uf", "SP").unwrap();
    assert_eq!(conferir(&mut s)["satisfeito"], true);
    crate::config::gravar(&s.banco_para_teste().conn, "loja_cnpj", "").unwrap();
    let c = conferir(&mut s);
    assert_eq!(
        (c["satisfeito"].clone(), c["falta"].clone()),
        (json!(false), json!("O CNPJ da loja ainda não está salvo."))
    );
}

/// Arquivos que sumiram enquanto o usuário estava nas Configurações: a
/// conferência separa os que continuam dos que faltam, sem recusar tudo.
#[test]
fn nav01_arquivos_conferir_separa_os_que_faltam() {
    let (mut s, pasta) = loja();
    let um = pasta.join("compra.xml").display().to_string();
    let dois = pasta.join("sumiu.xml").display().to_string();
    let r = ok(&mut s, "arquivos_conferir", json!({ "arquivos": [um, dois, pasta.display().to_string()] }));
    assert_eq!(r["existem"], json!([um, pasta.display().to_string()]), "{r}");
    assert_eq!(r["faltam"], json!([dois]), "{r}");
}

/// 010 (T006a): a gerente Ana aprova o "Caixa 2" (aprovação (a), com uma chave de mentira), como se ele tivesse entrado.
fn aprovar_caixa_2(s: &mut crate::Servico) {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::guardado;
    use crate::troca::protocolo4::registro_plano::{Aprovacao, AprovacaoLoja, Computador};
    let conn = &s.banco_para_teste().conn;
    let ana: String = conn.query_row("SELECT id FROM usuario WHERE nome = 'Ana'", [], |l| l.get(0)).unwrap();
    let ac = acao::abrir(conn, "12345678", Quem::SoDoUsuario(&ana)).unwrap();
    let a = Aprovacao::Loja(AprovacaoLoja::assinar(
        &ac.par_loja().unwrap(),
        &ac.par_conta().unwrap(),
        ac.conta,
        &ac.raiz.loja_id,
        &Computador { chave: [2; 32], chave_troca: [2; 32], dispositivo: "caixa-2", nome: "Caixa 2" },
        &crate::tempo::agora(),
    ));
    assert!(guardado::guardar_aprovacao(conn, &a).unwrap());
}

/// Os comandos novos são só de leitura (o teste geral `so_leitura_nao_grava`
/// também passa por eles) e não precisam de gerente.
#[test]
fn nav01_comandos_novos_sao_so_leitura() {
    for c in ["requisito_conferir", "arquivos_conferir"] {
        assert!(crate::api::so_leitura(c), "{c} não é só leitura");
    }
}

/// 016 T086 (dono, 10/12): o "Receber" com o caixa fechado leva ao Caixa; `requisito_conferir` só diz satisfeito
/// quando o caixa DESTE computador está aberto (o de outro computador não conta) e nada grava.
#[test]
fn t086_requisito_do_caixa_aberto_e_deste_computador() {
    let (mut s, _) = loja();
    let conferir = |s: &mut crate::Servico| ok(s, "requisito_conferir", json!({ "id": "caixa.aberto" }));
    let antes = conferir(&mut s);
    assert_eq!(
        (antes["satisfeito"].clone(), antes["falta"].clone()),
        (json!(false), json!("O caixa deste computador ainda está fechado.")),
        "{antes}"
    );
    s.banco_para_teste()
        .conn
        .execute(
            "INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em) VALUES ('s-outro', 'caixa-2', 'Caixa 2', '2026-12-10T08:00:00Z')",
            [],
        )
        .unwrap();
    assert_eq!(conferir(&mut s)["satisfeito"], false, "o caixa aberto de outro computador não conta");
    ok(&mut s, "caixa_abrir", json!({ "valor": "0", "chaveOperacao": "abrir-t086" }));
    let depois = conferir(&mut s);
    assert_eq!((depois["satisfeito"].clone(), depois["falta"].clone()), (json!(true), json!("")), "{depois}");
}

/// Caso 6 (C8, 0.9.18): o rascunho de OS novo bloqueado por um caixa sem
/// versão confirmada vem com o requisito (a tela oferece "Ver caixas", sem
/// desviar sozinha); `requisito_conferir` só diz satisfeito quando nenhum
/// caixa bloqueia (aqui: o gerente retirou o caixa da loja). Conferir não
/// grava nada e o rascunho não é salvo sozinho.
#[test]
fn nav06_rascunho_bloqueado_e_requisito_dos_caixas() {
    let (mut s, _) = loja();
    let conferir = |s: &mut crate::Servico| ok(s, "requisito_conferir", json!({ "id": "caixas.rascunho" }));
    assert_eq!(conferir(&mut s)["satisfeito"], true, "sozinho, pode");
    s.banco_para_teste()
        .conn
        .execute(
            "INSERT INTO sync_par (dispositivo, nome, endereco) VALUES ('caixa-2', 'Caixa 2', '10.0.0.2:47810')",
            [],
        )
        .unwrap();
    // 010 (T006a): na loja da Beta, o caixa 2 tem a aprovação dele no registro (a retirada é a assinada).
    aprovar_caixa_2(&mut s);
    let os = json!({ "id": "", "clienteNome": "Carlos", "placa": "ABC1", "defeito": "Barulho",
                     "itens": [{ "tipo": "servico", "descricao": "Revisão", "preco": "50", "quantidade": "1" }] });
    let r = chamar(&mut s, "os_rascunho_salvar", os.clone());
    assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("requisito:caixas.rascunho")), "{r}");
    assert!(r["erro"].as_str().unwrap().contains("Simultaneidade › Caixas"), "{r}");
    let c = conferir(&mut s);
    assert_eq!(c["satisfeito"], false);
    assert!(c["falta"].as_str().unwrap().contains("Caixa 2"), "{c}");
    let rascunhos = |s: &mut crate::Servico| -> i64 {
        s.banco_para_teste()
            .conn
            .query_row("SELECT COUNT(*) FROM ordem_servico WHERE situacao = 'rascunho'", [], |l| l.get(0))
            .unwrap()
    };
    assert_eq!(rascunhos(&mut s), 0);
    let r = chamar(&mut s, "caixa_retirar", json!({ "dispositivo": "caixa-2", "motivo": "Computador vendido" }));
    assert_eq!(r["campo"], "senha", "na Beta, a retirada pede a senha do gerente: {r}");
    ok(
        &mut s,
        "caixa_retirar",
        json!({ "dispositivo": "caixa-2", "motivo": "Computador vendido", "senha": "12345678" }),
    );
    assert_eq!(conferir(&mut s)["satisfeito"], true);
    assert_eq!(rascunhos(&mut s), 0, "conferir não salva o rascunho sozinho");
    assert_eq!(ok(&mut s, "os_rascunho_salvar", os)["situacao"], "rascunho", "com o clique, salva");
    assert_eq!(rascunhos(&mut s), 1);
}

/// Caso 7 (C8, dev3.3): a operação com dinheiro de um registro comprovadamente inconsistente é recusada com o
/// requisito do registro EXATO (para a tela destacá-lo em Simultaneidade › Caixas); `requisito_conferir` diz, pelo
/// banco, quando ele deixou de bloquear (decisão do gerente); conferir não refaz a operação, só o clique refaz.
#[test]
fn nav07_registro_inconsistente_e_requisito_com_o_registro_exato() {
    let (mut s, _) = loja();
    let mut f = ok(&mut s, "pessoa_nova", json!({ "papel": "cliente" }));
    f["nome"] = json!("Oficina do Zé");
    let cliente = ok(&mut s, "pessoa_salvar", f)["id"].as_str().unwrap().to_string();
    ok(
        &mut s,
        "receber_lancar",
        json!({ "clienteId": cliente, "descricao": "caderno", "valor": "200", "parcelas": 2, "primeiroVencimento": "" }),
    );
    let ids: Vec<String> = ok(&mut s, "receber_cliente", json!({ "id": cliente, "todas": false }))["parcelas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_string())
        .collect();
    ok(&mut s, "caixa_abrir", json!({ "valor": "50" }));
    let plantar = |s: &mut crate::Servico, id: &str| {
        s.banco_para_teste()
            .conn
            .execute(
                "INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde, motivo)
                 VALUES ('conta_receber', json_array(?1), 'pessoa', '[\"sumiu\"]', 'inconsistente', '2026-01-01T00:00:00Z', 'log')",
                [id],
            )
            .unwrap();
    };
    plantar(&mut s, &ids[0]);
    plantar(&mut s, "outra-parcela-de-outro-cliente");
    let recebimentos = |s: &mut crate::Servico| -> i64 {
        s.banco_para_teste().conn.query_row("SELECT COUNT(*) FROM recebimento", [], |l| l.get(0)).unwrap()
    };
    let baixar = json!({ "clienteId": cliente, "contas": [ids[0]], "valor": "100", "forma": "dinheiro" });
    let r = chamar(&mut s, "receber_baixar", baixar.clone());
    let esperado = format!("requisito:caixas.referencia|conta_receber|[\"{}\"]", ids[0]);
    assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!(esperado)), "{r}");
    assert!(r["erro"].as_str().unwrap().contains("Simultaneidade › Caixas"), "o texto de antes continua: {r}");
    assert_eq!(recebimentos(&mut s), 0, "nada recebido");

    let id = esperado.trim_start_matches("requisito:").to_string();
    let conferir = |s: &mut crate::Servico| ok(s, "requisito_conferir", json!({ "id": id }));
    let c = conferir(&mut s);
    assert_eq!(c["satisfeito"], false, "{c}");
    assert!(c["falta"].as_str().unwrap().contains("gerente"), "{c}");

    // A decisão do gerente: aceitar como está (o outro registro inconsistente continua, e não segura este).
    ok(
        &mut s,
        "referencia_aceitar",
        json!({ "tabela": "conta_receber", "chave": format!("[\"{}\"]", ids[0]), "motivo": "Caixa de origem perdido" }),
    );
    assert_eq!(conferir(&mut s)["satisfeito"], true, "o registro exato deixou de bloquear");
    assert_eq!(recebimentos(&mut s), 0, "conferir não recebe sozinho");
    ok(&mut s, "receber_baixar", baixar);
    assert_eq!(recebimentos(&mut s), 1, "com o clique, recebe");

    // Ids malformados não passam por satisfeitos.
    for ruim in ["caixas.referencia|", "caixas.referencia|conta_receber", "caixas.referencia||[\"x\"]"] {
        assert_eq!(chamar(&mut s, "requisito_conferir", json!({ "id": ruim }))["ok"], false, "{ruim}");
    }
}

/// Caso 7: toda operação que exige registro editável recusa com o requisito (não só o recebimento): o campo
/// vem de um lugar só (`exigir_sem_inconsistencia`), também para os itens (filhos).
#[test]
fn nav07_o_requisito_vem_do_bloqueio_comum() {
    let b = crate::banco::Banco::em_memoria().unwrap();
    b.conn
        .execute(
            "INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde, motivo)
             VALUES ('cheque', '[\"ch1\"]', 'pessoa', '[\"p\"]', 'inconsistente', '2026-01-01T00:00:00Z', 'pares')",
            [],
        )
        .unwrap();
    let e = crate::sync::exigir_editavel(&b.conn, "cheque", "ch1").unwrap_err();
    assert_eq!(e.nome_do_campo(), Some("requisito:caixas.referencia|cheque|[\"ch1\"]"));
    assert!(crate::sync::exigir_editavel(&b.conn, "cheque", "ch2").is_ok());
    assert!(crate::requisitos::conferir(&b.conn, "caixas.referencia|cheque|[\"ch1\"]").map(|s| !s.satisfeito).unwrap());
    assert!(crate::requisitos::conferir(&b.conn, "caixas.referencia|cheque|[\"ch2\"]").map(|s| s.satisfeito).unwrap());
}

/// 9a, 9c e 10a (C8, dev3.3): a notificação sobre UM registro leva o registro exato (`alvo`), para a tela
/// destacá-lo; com mais de um, leva só à lista (alvo vazio). Ler as notificações não muda nada.
#[test]
fn nav09_notificacao_de_um_registro_leva_o_registro_exato() {
    let (mut s, _) = loja();
    let alvo_de = |s: &mut crate::Servico, id: &str| -> Option<String> {
        crate::avisos::do_dia(&s.banco_para_teste().conn).unwrap().into_iter().find(|a| a.id == id).map(|a| a.alvo)
    };
    let sql = |s: &mut crate::Servico, q: &str| s.banco_para_teste().conn.execute_batch(q).unwrap();
    let conflito = "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando)
                    VALUES ('produto', '[\"p1\"]', 'v1', 'v2', 'caixa-2', datetime('now'));";

    // 9a: um conflito → o conflito; dois → a lista.
    sql(&mut s, conflito);
    let id: i64 = s.banco_para_teste().conn.last_insert_rowid();
    assert_eq!(alvo_de(&mut s, "conflitos"), Some(format!("conflito:{id}")));
    sql(&mut s, conflito);
    assert_eq!(alvo_de(&mut s, "conflitos"), Some(String::new()), "dois: a lista");

    // 9c: um registro incompleto → ele; dois → a lista.
    let referencia = |chave: &str| {
        format!(
            "INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde, motivo)
             VALUES ('conta_receber', '[\"{chave}\"]', 'pessoa', '[\"p\"]', 'apagado', '2026-01-01T00:00:00Z', '');
             INSERT OR REPLACE INTO config (chave, valor) VALUES ('sync_quebradas', '1');"
        )
    };
    sql(&mut s, &referencia("c1"));
    assert_eq!(alvo_de(&mut s, "referencias"), Some("referencia:conta_receber|[\"c1\"]".to_string()));
    sql(&mut s, &referencia("c2"));
    assert_eq!(alvo_de(&mut s, "referencias"), Some(String::new()));

    // 9c: o aviso de um caixa leva o caixa (o que bloqueia o rascunho de OS).
    sql(&mut s, "INSERT INTO sync_par (dispositivo, nome, endereco) VALUES ('caixa-2', 'Caixa 2', '10.0.0.2:47810')");
    let avisos = crate::avisos::do_dia(&s.banco_para_teste().conn).unwrap();
    assert!(
        avisos.iter().any(|a| a.alvo == "caixa:caixa-2" && a.secao == "caixas"),
        "{:?}",
        avisos.iter().map(|a| (&a.id, &a.alvo)).collect::<Vec<_>>()
    );

    // 10a: uma encomenda → a linha dela; duas → a lista.
    let encomenda = |s: &mut crate::Servico, d: &str| {
        ok(
            s,
            "encomenda_criar",
            json!({ "clienteNome": "Maria Souza", "telefone": "(15) 99808-0000", "descricao": d, "quantidade": "1" }),
        )
    };
    let e = encomenda(&mut s, "Pastilha dianteira");
    let id = e["id"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| s.banco_para_teste().conn.query_row("SELECT id FROM encomenda", [], |l| l.get(0)).unwrap());
    assert_eq!(alvo_de(&mut s, "encomendas"), Some(format!("encomenda:{id}")));
    encomenda(&mut s, "Filtro de óleo");
    assert_eq!(alvo_de(&mut s, "encomendas"), Some(String::new()));
}

/// 9e (C8, dev3.3): notificações do fiscal. UF/CNPJ faltando numa loja que já tem nota de compra pelo XML (Auto
/// na tela, pela guia `loja.uf_cnpj`); notas de compra aguardando a conferência da autorização (Opções: a lista
/// de compras). Nenhuma diz que o Rustinho emite nota; ler não grava nada.
#[test]
fn nav10_notificacoes_do_fiscal() {
    let (mut s, pasta) = loja();
    let avisos = |s: &mut crate::Servico| crate::avisos::do_dia(&s.banco_para_teste().conn).unwrap();
    let ids = |s: &mut crate::Servico| avisos(s).into_iter().map(|a| a.id).collect::<Vec<_>>();
    assert!(!ids(&mut s).iter().any(|i| i.starts_with("fiscal_")), "loja sem notas: nada de fiscal");
    // Com o CNPJ (sem a UF), uma nota importada.
    assert_eq!(salvar_cnpj(&mut s, "11.444.777/0001-61")["ok"], true);
    let caminho = pasta.join("compra.xml").display().to_string();
    ok(&mut s, "compra_importar", json!({ "caminho": caminho }));
    let todos = avisos(&mut s);
    let loja = todos.iter().find(|a| a.id == "fiscal_loja").expect("falta a UF: avisa");
    assert_eq!(
        (loja.funcao.as_str(), loja.secao.as_str(), loja.acao.as_str()),
        ("configuracoes", "loja", "Informar UF e CNPJ")
    );
    assert!(loja.descricao.contains("estado (UF)"), "{}", loja.descricao);
    let notas = todos.iter().find(|a| a.id == "fiscal_notas").expect("a nota aguarda a conferência");
    assert_eq!((notas.funcao.as_str(), notas.acao.as_str()), ("compras", "Ver compras"));
    assert!(!notas.alvo.is_empty(), "com 1 nota aguardando, o aviso traz o id dela para abrir a conferência");
    let filtradas =
        ok(&mut s, "compras_listar", json!({ "texto": "", "filtro": "aguardando_autorizacao", "limite": 300 }));
    assert_eq!(filtradas.as_array().unwrap().len(), 1);
    assert_eq!(filtradas[0]["id"].as_str(), Some(notas.alvo.as_str()));
    assert_eq!(filtradas[0]["autorizacao"].as_str(), Some("aguardando"));
    assert_eq!(filtradas[0]["podeLancar"].as_bool(), Some(false));
    for a in todos.iter().filter(|a| a.id.starts_with("fiscal_")) {
        let tudo = format!("{} {} {}", a.texto, a.atraso, a.descricao).to_lowercase();
        assert!(!tudo.contains("emitir") && !tudo.contains("emissão"), "não sugere emissão: {tudo}");
    }
    // A UF salva: a do fiscal da loja some (a das notas continua até a conferência).
    crate::config::gravar(&s.banco_para_teste().conn, "loja_uf", "SP").unwrap();
    let agora = ids(&mut s);
    assert!(!agora.contains(&"fiscal_loja".to_string()) && agora.contains(&"fiscal_notas".to_string()), "{agora:?}");
    // Segunda nota aguardando: o alvo volta a vazio para abrir a lista filtrada de Compras.
    s.banco_para_teste()
        .conn
        .execute(
            "INSERT INTO compra (id, fornecedor_id, chave, numero, serie, emissao, natureza, total_produtos, frete,
                                 seguro, desconto, outras, ipi, icms_st, total, destinatario, xml, criado_em,
                                 criado_por, dispositivo, xml_verificacao, xml_prova, autorizacao, situacao)
             SELECT 'cp-nav10-2', fornecedor_id, '35261011222333000181550010000123461000000022', '12346', serie,
                    emissao, natureza, total_produtos, frete, seguro, desconto, outras, ipi, icms_st, total,
                    destinatario, xml, criado_em, criado_por, dispositivo, xml_verificacao, xml_prova, 'aguardando',
                    'rascunho'
               FROM compra WHERE id = ?1",
            [&notas.alvo],
        )
        .unwrap();
    let notas2 = avisos(&mut s).into_iter().find(|a| a.id == "fiscal_notas").unwrap();
    assert_eq!(notas2.alvo, "", "com 2+ notas aguardando, abre a lista filtrada de Compras");
    let filtradas2 =
        ok(&mut s, "compras_listar", json!({ "texto": "", "filtro": "aguardando_autorizacao", "limite": 300 }));
    assert_eq!(filtradas2.as_array().unwrap().len(), 2);
}

/// R3 (decisão do proprietário de 25/11/2026): a comissão fecha só até ontem. Passa as vendas do teste para ontem
/// e devolve ontem ("dd/mm/aaaa").
fn venda_para_ontem(s: &mut crate::Servico) -> String {
    let c = &s.banco_para_teste().conn;
    c.execute("UPDATE venda SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', criado_em, '-1 day')", []).unwrap();
    c.query_row("SELECT strftime('%d/%m/%Y', 'now', 'localtime', '-1 day')", [], |l| l.get(0)).unwrap()
}

/// 10b (C8, dev3.3): comissão e conta finalizada. Fechar de novo um período já fechado é recusado com o
/// fechamento exato (a tela o destaca); desfazer o fechamento de uma comissão já paga é recusado com a conta
/// exata (a tela oferece "Ver no A pagar"). Nenhuma das duas mexe em valor.
#[test]
fn nav11_comissao_fechada_e_conta_paga_dizem_o_registro() {
    let (mut s, _) = loja();
    s.banco_para_teste().conn.execute("UPDATE usuario SET comissao = 1000 WHERE nome = 'Ana'", []).unwrap();
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Filtro");
    f["custo"] = json!("10");
    f["estoqueInicial"] = json!("10");
    let p = ok(&mut s, "produto_salvar", f)["id"].as_str().unwrap().to_string();
    ok(&mut s, "caixa_abrir", json!({ "valor": "100" }));
    ok(
        &mut s,
        "venda_concluir",
        json!({ "itens": [{ "produtoId": p, "quantidade": "1" }], "tabela": 1,
                "pagamentos": [{ "forma": "dinheiro", "valor": "100" }] }),
    );
    let ana: String =
        s.banco_para_teste().conn.query_row("SELECT id FROM usuario WHERE nome = 'Ana'", [], |l| l.get(0)).unwrap();
    // R3 (decisão de 25/11/2026): a comissão fecha só até ontem; a venda do teste passa para ontem.
    let ontem = venda_para_ontem(&mut s);
    let periodo = json!({ "usuarioId": ana, "de": ontem, "ate": ontem, "vencimento": "" });
    let r = ok(&mut s, "comissao_fechar", periodo.clone());
    let fech = r["fechamentos"][0].clone();
    let (fid, conta) = (fech["id"].as_str().unwrap().to_string(), fech["contaPagarId"].as_str().unwrap().to_string());
    assert!(!conta.is_empty() && fech["pago"] == false, "{fech}");

    let r = chamar(&mut s, "comissao_fechar", periodo);
    assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!(format!("fechamento:{fid}"))), "{r}");
    assert!(r["erro"].as_str().unwrap().contains("já foi fechada"), "{r}");

    ok(
        &mut s,
        "pagar_pagar",
        json!({ "contaId": conta, "valor": "", "juros": "", "desconto": "", "data": "", "forma": "dinheiro",
                "origem": "gaveta", "chequeNumero": "", "observacoes": "" }),
    );
    let valores = |s: &mut crate::Servico| -> (i64, i64) {
        s.banco_para_teste()
            .conn
            .query_row("SELECT valor, pago FROM conta_pagar_saldo WHERE id = ?1", [&conta], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })
            .unwrap()
    };
    let antes = valores(&mut s);
    let r = chamar(&mut s, "comissao_reabrir", json!({ "id": fid }));
    assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!(format!("conta_paga:{conta}"))), "{r}");
    assert_eq!(valores(&mut s), antes, "nada mudou de valor");
    let lista = ok(&mut s, "comissoes", json!({ "de": "", "ate": "" }));
    assert_eq!(
        (lista["fechamentos"][0]["pago"].clone(), lista["fechamentos"][0]["cancelado"].clone()),
        (json!(true), json!(false))
    );
}

/// 9b (C8, dev3.3): o conflito em Duplicatas leva a tabela e o id do registro (só quando a chave é de um id
/// só), e cada evento do Histórico leva a entidade e o id dele: a tela filtra pelo registro exato quando a
/// ligação é inequívoca. Só consulta.
#[test]
fn nav12_conflito_e_historico_ligados_pelo_registro() {
    let (mut s, _) = loja();
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Filtro");
    f["custo"] = json!("10");
    let p = ok(&mut s, "produto_salvar", f)["id"].as_str().unwrap().to_string();
    s.banco_para_teste()
        .conn
        .execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando)
             VALUES ('produto', json_array(?1), 'v1', 'v2', 'caixa-2', datetime('now')),
                    ('produto_aplicacao', '[\"a\",\"b\"]', 'v3', 'v4', 'caixa-2', datetime('now'))",
            [&p],
        )
        .unwrap();
    let conflitos = ok(&mut s, "conflitos_listar", json!({}));
    let do_produto = conflitos.as_array().unwrap().iter().find(|c| c["tabela"] == "produto").unwrap();
    assert_eq!(do_produto["registroId"], json!(p), "{do_produto}");
    let composto = conflitos.as_array().unwrap().iter().find(|c| c["tabela"] == "produto_aplicacao").unwrap();
    assert_eq!(composto["registroId"], "", "chave de mais de um id: a lista inteira");
    let historico = ok(&mut s, "auditoria_listar", json!({}));
    assert!(
        historico.as_array().unwrap().iter().any(|r| r["entidade"] == "produto" && r["entidadeId"] == json!(p)),
        "o cadastro da peça aparece ligado a ela: {historico}"
    );
}

/// M-1 da revisão do Fable (C8): desfazer o fechamento de uma comissão cuja conta está INCONSISTENTE (não paga) não
/// pode dizer "já foi paga": a recusa é a do caso 7, com o registro exato.
#[test]
fn rev_m1_comissao_com_conta_inconsistente_recusa_pelo_caso_7() {
    let (mut s, _) = loja();
    s.banco_para_teste().conn.execute("UPDATE usuario SET comissao = 1000 WHERE nome = 'Ana'", []).unwrap();
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Filtro");
    f["custo"] = json!("10");
    f["estoqueInicial"] = json!("10");
    let p = ok(&mut s, "produto_salvar", f)["id"].as_str().unwrap().to_string();
    ok(&mut s, "caixa_abrir", json!({ "valor": "100" }));
    ok(
        &mut s,
        "venda_concluir",
        json!({ "itens": [{ "produtoId": p, "quantidade": "1" }], "tabela": 1,
                "pagamentos": [{ "forma": "dinheiro", "valor": "100" }] }),
    );
    let ana: String =
        s.banco_para_teste().conn.query_row("SELECT id FROM usuario WHERE nome = 'Ana'", [], |l| l.get(0)).unwrap();
    let ontem = venda_para_ontem(&mut s);
    let r = ok(&mut s, "comissao_fechar", json!({ "usuarioId": ana, "de": ontem, "ate": ontem, "vencimento": "" }));
    let (fid, conta) = (
        r["fechamentos"][0]["id"].as_str().unwrap().to_string(),
        r["fechamentos"][0]["contaPagarId"].as_str().unwrap().to_string(),
    );
    s.banco_para_teste()
        .conn
        .execute(
            "INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde, motivo)
             VALUES ('conta_pagar', json_array(?1), 'pessoa', '[\"p\"]', 'inconsistente', '2026-01-01T00:00:00Z', 'log')",
            [&conta],
        )
        .unwrap();
    let r = chamar(&mut s, "comissao_reabrir", json!({ "id": fid }));
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["campo"], json!(format!("requisito:caixas.referencia|conta_pagar|[\"{conta}\"]")), "M-1: {r}");
    assert!(!r["erro"].as_str().unwrap().contains("já foi paga"), "M-1: mensagem falsa: {r}");
}

/// B-6 da revisão do Fable (C8): a notificação das notas aguardando a conferência não conta compra já lançada.
#[test]
fn rev_b6_fiscal_notas_nao_conta_compra_lancada() {
    let (mut s, pasta) = loja();
    assert_eq!(salvar_cnpj(&mut s, "11.444.777/0001-61")["ok"], true);
    let caminho = pasta.join("compra.xml").display().to_string();
    ok(&mut s, "compra_importar", json!({ "caminho": caminho }));
    // A compra importada passa a "lançada" (por fora), ainda com a autorização aguardando.
    s.banco_para_teste().conn.execute("UPDATE compra SET situacao = 'lancada'", []).unwrap();
    let ids = crate::avisos::do_dia(&s.banco_para_teste().conn).unwrap().into_iter().map(|a| a.id).collect::<Vec<_>>();
    assert!(!ids.contains(&"fiscal_notas".to_string()), "B-6: compra lançada contada: {ids:?}");
}

/// I1 (decisão do proprietário, 15/11; 0915-M): o mesmo número de encomenda em caixas diferentes vira um aviso de
/// atenção próprio, que leva à encomenda do OUTRO caixa (destacada em Estoque › Encomendas). Um caixa só, nada;
/// cancelada a outra, o aviso sai.
#[test]
fn nav13_encomenda_com_o_mesmo_numero_em_caixas_diferentes() {
    let (mut s, _pasta) = loja();
    let sql = |s: &mut crate::Servico, q: &str| s.banco_para_teste().conn.execute_batch(q).unwrap();
    let criar = |s: &mut crate::Servico, d: &str| {
        ok(
            s,
            "encomenda_criar",
            json!({ "clienteNome": "Maria Souza", "telefone": "(15) 99808-0000", "descricao": d, "quantidade": "1" }),
        )
    };
    let repetido = |s: &mut crate::Servico| {
        crate::avisos::do_dia(&s.banco_para_teste().conn)
            .unwrap()
            .into_iter()
            .find(|a| a.id == "encomendas_numero_repetido")
    };
    criar(&mut s, "Pastilha dianteira");
    criar(&mut s, "Filtro de óleo");
    assert!(repetido(&mut s).is_none(), "números diferentes, um caixa só: nada");
    // A segunda veio de outro caixa com o mesmo número (como a troca de dados traria).
    sql(&mut s, "UPDATE encomenda SET numero = 1, dispositivo = 'caixa-2' WHERE numero = 2");
    let outra: String = s
        .banco_para_teste()
        .conn
        .query_row("SELECT id FROM encomenda WHERE dispositivo = 'caixa-2'", [], |l| l.get(0))
        .unwrap();
    let a = repetido(&mut s).expect("o mesmo número em dois caixas: avisa");
    assert_eq!(a.categoria, crate::avisos::ATENCAO);
    assert_eq!(a.alvo, format!("encomenda:{outra}"), "leva à encomenda do outro caixa");
    assert_eq!((a.funcao.as_str(), a.acao.as_str()), ("estoque", "Ver encomendas"));
    assert!(a.texto.contains("nº 1"), "{}", a.texto);
    sql(&mut s, "UPDATE encomenda SET situacao = 'cancelada' WHERE dispositivo = 'caixa-2'");
    assert!(repetido(&mut s).is_none(), "cancelada: não conta");
}

// ---------------------------------------------------------------------------------------------------------------
// S-5 da 2ª re-revisão da C8 (Fable, 15-16/11/2026): os testes do revisor para o I1, levados para o projeto (os
// nomes trocados de fable2 para rerev2), mais o do mesmo caixa (a mutação I1g, que nenhum teste matava).
// ---------------------------------------------------------------------------------------------------------------
#[cfg(test)]
mod rerev2 {
    use super::{loja, ok};
    use serde_json::json;

    fn sql(s: &mut crate::Servico, q: &str) {
        s.banco_para_teste().conn.execute_batch(q).unwrap()
    }
    fn criar(s: &mut crate::Servico, d: &str) {
        ok(
            s,
            "encomenda_criar",
            json!({ "clienteNome": "Maria Souza", "telefone": "(15) 99808-0000", "descricao": d, "quantidade": "1" }),
        );
    }
    fn repetido(s: &mut crate::Servico) -> Option<crate::avisos::Aviso> {
        crate::avisos::do_dia(&s.banco_para_teste().conn)
            .unwrap()
            .into_iter()
            .find(|a| a.id == "encomendas_numero_repetido")
    }
    fn id_de(s: &mut crate::Servico, dispositivo: &str) -> String {
        s.banco_para_teste()
            .conn
            .query_row("SELECT id FROM encomenda WHERE dispositivo = ?1", [dispositivo], |l| l.get(0))
            .unwrap()
    }

    /// Entregue ou cancelada não conta, de nenhum dos dois lados; pedida e chegou contam.
    #[test]
    fn rerev2_i1_so_as_que_estao_andando() {
        let (mut s, _pasta) = loja();
        criar(&mut s, "Pastilha dianteira");
        criar(&mut s, "Filtro de óleo");
        sql(&mut s, "UPDATE encomenda SET numero = 1, dispositivo = 'caixa-2' WHERE numero = 2");
        assert!(repetido(&mut s).is_some(), "abertas nos dois caixas: avisa");
        for situacao in ["pedida", "chegou"] {
            sql(&mut s, &format!("UPDATE encomenda SET situacao = '{situacao}' WHERE dispositivo = 'caixa-2'"));
            assert!(repetido(&mut s).is_some(), "{situacao} no outro caixa: ainda avisa");
            sql(&mut s, &format!("UPDATE encomenda SET situacao = '{situacao}' WHERE dispositivo <> 'caixa-2'"));
            assert!(repetido(&mut s).is_some(), "{situacao} nos dois: ainda avisa");
            sql(&mut s, "UPDATE encomenda SET situacao = 'aberta'");
        }
        for situacao in ["entregue", "cancelada"] {
            sql(&mut s, &format!("UPDATE encomenda SET situacao = '{situacao}' WHERE dispositivo = 'caixa-2'"));
            assert!(repetido(&mut s).is_none(), "{situacao} no outro caixa: não avisa");
            sql(&mut s, "UPDATE encomenda SET situacao = 'aberta'");
            sql(&mut s, &format!("UPDATE encomenda SET situacao = '{situacao}' WHERE dispositivo <> 'caixa-2'"));
            assert!(repetido(&mut s).is_none(), "{situacao} neste caixa: não avisa");
            sql(&mut s, &format!("UPDATE encomenda SET situacao = '{situacao}'"));
            assert!(repetido(&mut s).is_none(), "{situacao} nos dois: não avisa");
            sql(&mut s, "UPDATE encomenda SET situacao = 'aberta'");
        }
        assert!(repetido(&mut s).is_some(), "de volta a abertas: avisa");
    }

    /// Três caixas com o mesmo número: um aviso, o número uma vez, e o alvo é de OUTRO caixa em qualquer ordem.
    #[test]
    fn rerev2_i1_tres_caixas_e_a_ordem() {
        let (mut s, _pasta) = loja();
        criar(&mut s, "Pastilha dianteira");
        criar(&mut s, "Filtro de óleo");
        criar(&mut s, "Correia dentada");
        // A do caixa 2 é a mais antiga; a do caixa 3, a mais nova.
        sql(
            &mut s,
            "UPDATE encomenda SET numero = 1, dispositivo = 'caixa-2', criado_em = '2026-01-01T00:00:00Z' WHERE numero = 2;
             UPDATE encomenda SET numero = 1, dispositivo = 'caixa-3', criado_em = '2027-01-01T00:00:00Z' WHERE numero = 3;",
        );
        let (c2, c3) = (id_de(&mut s, "caixa-2"), id_de(&mut s, "caixa-3"));
        let este: String = s
            .banco_para_teste()
            .conn
            .query_row("SELECT id FROM encomenda WHERE dispositivo NOT IN ('caixa-2', 'caixa-3')", [], |l| l.get(0))
            .unwrap();
        let avisos: Vec<_> = crate::avisos::do_dia(&s.banco_para_teste().conn)
            .unwrap()
            .into_iter()
            .filter(|a| a.id == "encomendas_numero_repetido")
            .collect();
        assert_eq!(avisos.len(), 1, "um aviso só");
        let a = &avisos[0];
        assert_eq!(a.texto.matches("nº 1").count(), 1, "o número aparece uma vez: {}", a.texto);
        assert_eq!(a.alvo, format!("encomenda:{c2}"), "a mais antiga dos outros caixas");
        // A deste caixa passa a ser a mais antiga de todas: o alvo continua sendo de outro caixa.
        sql(
            &mut s,
            "UPDATE encomenda SET criado_em = '2025-01-01T00:00:00Z' WHERE dispositivo NOT IN ('caixa-2', 'caixa-3')",
        );
        let a = repetido(&mut s).unwrap();
        assert_ne!(a.alvo, format!("encomenda:{este}"), "o alvo nunca é a deste caixa");
        assert_eq!(a.alvo, format!("encomenda:{c2}"));
        // A do caixa 2 cancelada: sobram este e o caixa 3; o alvo passa a ser a do caixa 3.
        sql(&mut s, "UPDATE encomenda SET situacao = 'cancelada' WHERE dispositivo = 'caixa-2'");
        let a = repetido(&mut s).expect("este e o caixa 3 ainda repetem");
        assert_eq!(a.alvo, format!("encomenda:{c3}"));
        // A deste caixa entregue, a do caixa 2 de volta: repetem os caixas 2 e 3 (nenhuma é deste).
        sql(
            &mut s,
            "UPDATE encomenda SET situacao = 'aberta' WHERE dispositivo = 'caixa-2';
             UPDATE encomenda SET situacao = 'entregue' WHERE dispositivo NOT IN ('caixa-2', 'caixa-3');",
        );
        let a = repetido(&mut s).expect("os caixas 2 e 3 repetem, mesmo sem este");
        assert_eq!(a.alvo, format!("encomenda:{c2}"));
        assert_eq!(a.texto.matches("nº 1").count(), 1, "{}", a.texto);
    }

    /// Dois números repetidos: os dois no texto, em ordem; o alvo é a do outro caixa do primeiro número.
    #[test]
    fn rerev2_i1_dois_numeros() {
        let (mut s, _pasta) = loja();
        for d in ["Pastilha", "Filtro", "Correia", "Vela"] {
            criar(&mut s, d);
        }
        sql(
            &mut s,
            "UPDATE encomenda SET numero = 1, dispositivo = 'caixa-2' WHERE numero = 3;
             UPDATE encomenda SET numero = 2, dispositivo = 'caixa-2' WHERE numero = 4;",
        );
        let a = repetido(&mut s).expect("dois números repetidos");
        assert!(a.texto.contains("nº 1, nº 2"), "{}", a.texto);
        let alvo: String = s
            .banco_para_teste()
            .conn
            .query_row("SELECT id FROM encomenda WHERE dispositivo = 'caixa-2' AND numero = 1", [], |l| l.get(0))
            .unwrap();
        assert_eq!(a.alvo, format!("encomenda:{alvo}"));
        // O aviso das encomendas pendentes continua separado, e sem alvo (são quatro).
        let pend = crate::avisos::do_dia(&s.banco_para_teste().conn)
            .unwrap()
            .into_iter()
            .find(|a| a.id == "encomendas")
            .unwrap();
        assert_eq!(pend.alvo, "");
    }

    /// I1g (mutação que sobrevivia a todos): o mesmo número duas vezes NO MESMO caixa não é "caixas diferentes"
    /// (pode acontecer depois de restaurar um backup; OS-3 da 2ª re-revisão: fica fora do aviso, por desenho).
    #[test]
    fn rerev2_i1_mesmo_caixa_nao_avisa() {
        let (mut s, _pasta) = loja();
        criar(&mut s, "Pastilha dianteira");
        criar(&mut s, "Filtro de óleo");
        sql(&mut s, "UPDATE encomenda SET numero = 1 WHERE numero = 2");
        assert!(repetido(&mut s).is_none(), "o mesmo número no mesmo caixa: não avisa");
        sql(&mut s, "UPDATE encomenda SET dispositivo = 'caixa-2' WHERE descricao = 'Filtro de óleo'");
        assert!(repetido(&mut s).is_some(), "em caixas diferentes: avisa");
    }
}
