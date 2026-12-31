//! Dono, 29/12/2026: quando falta um dado só de outra tela (o estado ou o CNPJ da loja, ou o troco do caixa), ele é
//! pedido no vão dos avisos, sem sair da tela. O que o núcleo garante:
//!
//! - `requisito_conferir` diz, sem a tela comparar frases, o que se preenche ali (`faltam`) e se a pessoa vai precisar da
//!   senha do gerente (`pedeGerente`);
//! - `loja_documentos_salvar` grava só o que veio e faltava, com a regra e a autorização do `config_salvar`, e nada fica
//!   pela metade.
//!
//! O modo seguro está na lista de `testes_modo_seguro`; o nome no aviso da queda e a marca na mesma transação, nas provas
//! geradas de `testes_r0`.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde_json::{json, Value};

use crate::banco::Banco;
use crate::Servico;

const ANA: &str = "balcao-azul-2026";
const CAIO: &str = "caixa-1111";
/// Documentos inventados, com os dígitos certos.
const CNPJ: &str = "11.444.777/0001-61";
const OUTRO_CNPJ: &str = "12.345.678/0001-95";
const CPF: &str = "123.456.789-09";

const SEM_UF: &str = "O estado (UF) da loja ainda não está salvo.";
const SEM_CNPJ: &str = "O CNPJ da loja ainda não está salvo.";
const E_CPF: &str = "O CPF da loja não identifica a empresa na importação.";
const SO_O_GERENTE: &str = "Só o gerente pode: configurações da loja. Peça para o gerente digitar a senha.";
const FRASE_SEGURA: &str = crate::erro::TEXTO_FRASE_SEGURA;

fn chamar(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let r = crate::apoio_chave::chamar(crate::api::NAO_REPETIR, comando, &dados.to_string(), |x| s.chamar(comando, x));
    serde_json::from_str(&r).unwrap()
}

#[track_caller]
fn ok(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let r = chamar(s, comando, dados);
    assert_eq!(r["ok"], true, "{comando}: {r}");
    r["dados"].clone()
}

fn conn(s: &mut Servico) -> &Connection {
    &s.banco_para_teste().conn
}

/// A loja da Ana (gerente, conectada), com a configuração toda preenchida, menos o estado e o CNPJ.
fn loja() -> Servico {
    let mut s = Servico::em_memoria().unwrap();
    let d = json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": ANA, "senha2": ANA });
    ok(&mut s, "configurar_inicio", d);
    let mut c = ok(&mut s, "config_ler", json!({}));
    for (campo, valor) in [
        ("loja", "Autopeças Modelo"),
        ("caixa", "Balcão"),
        ("endereco", "Rua das Flores, 10"),
        ("telefone", "(15) 3222-0000"),
        ("descontoPeca", "10"),
        ("descontoServico", "5"),
        ("crediarioMulta", "2"),
        ("crediarioJuros", "1"),
        ("crediarioCarencia", "3"),
        ("orcamentoValidade", "15"),
        ("rodapeVenda", "Obrigado"),
        ("rodapeOrcamento", "Preços do dia"),
        ("rodapeOs", "Garantia de 90 dias"),
    ] {
        c[campo] = json!(valor);
    }
    c["imprimirDireto"] = json!(true);
    c["imprimirLocal"] = json!(true);
    ok(&mut s, "config_salvar", c);
    s
}

/// O Caio, operador, entra no lugar da Ana.
fn entra_o_caio(s: &mut Servico) {
    let d = json!({ "nome": "Caio", "senha": CAIO, "senha2": CAIO, "ativo": true });
    let id = ok(s, "usuario_salvar", d)["id"].clone();
    ok(s, "entrar", json!({ "id": id, "senha": CAIO }));
}

fn gravar(s: &mut Servico, chave: &str, valor: &str) {
    crate::config::gravar(conn(s), chave, valor).unwrap();
}

fn salvo(s: &mut Servico, chave: &str) -> String {
    crate::config::ler(conn(s), chave).unwrap().unwrap_or_default()
}

/// A tabela inteira de configuração e as tabelas de preço, que o `config_salvar` também grava.
fn configuracao(c: &Connection) -> BTreeMap<String, String> {
    let sql = "SELECT chave, valor FROM config
               UNION ALL SELECT 'tabela ' || numero,
                                json_array(nome, lucro_padrao, lucro_servico) FROM tabela_preco";
    let mut q = c.prepare(sql).unwrap();
    let linhas = q.query_map([], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
    linhas.collect::<Result<_, _>>().unwrap()
}

/// Tudo o que este comando poderia deixar: a configuração, o que vai para os outros caixas, o histórico e a operação.
fn retrato(s: &mut Servico) -> (BTreeMap<String, String>, Vec<i64>) {
    let c = conn(s);
    let contar = |t: &str| c.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |l| l.get(0)).unwrap();
    let contas = ["alteracao", "auditoria", "operacao_feita", "operacao_em_curso"].map(contar).to_vec();
    (configuracao(c), contas)
}

fn conferir(s: &mut Servico, id: &str) -> Value {
    ok(s, "requisito_conferir", json!({ "id": id }))
}

fn pedido(requisito: &str, uf: Option<&str>, cnpj: Option<&str>) -> Value {
    let mut d = json!({ "requisito": requisito });
    for (campo, valor) in [("uf", uf), ("cnpj", cnpj)] {
        if let Some(valor) = valor {
            d[campo] = json!(valor);
        }
    }
    d
}

/// Só o que veio muda: o resto da configuração, inteira, fica como estava.
#[test]
fn grava_so_o_que_veio_e_o_resto_da_configuracao_fica_igual() {
    let casos: [(&str, &str, Option<&str>, Option<&str>, &[&str]); 6] = [
        ("loja.cnpj", "", None, Some(CNPJ), &["cnpj"]),
        ("loja.uf_cnpj", "loja_cnpj", Some("sp"), None, &["uf"]),
        ("loja.uf_cnpj", "loja_uf", None, Some(CNPJ), &["cnpj"]),
        ("loja.uf_cnpj", "", Some("SP"), Some(CNPJ), &["uf", "cnpj"]),
        // O estado também veio: é gravado, embora a importação não dependa dele.
        ("loja.cnpj", "", Some("SP"), Some(CNPJ), &["uf", "cnpj"]),
        // Em branco é o mesmo que não ter vindo.
        ("loja.cnpj", "", Some(" "), Some(CNPJ), &["cnpj"]),
    ];
    for (requisito, ja_salvo, uf, cnpj, gravados) in casos {
        let mut s = loja();
        if !ja_salvo.is_empty() {
            gravar(&mut s, ja_salvo, if ja_salvo == "loja_uf" { "RJ" } else { "12345678000195" });
        }
        let mut esperada = configuracao(conn(&mut s));
        assert_eq!(esperada["loja_nome"], "Autopeças Modelo", "o cenário tem o que perder");
        if gravados.contains(&"uf") {
            esperada.insert("loja_uf".into(), "SP".into());
        }
        if gravados.contains(&"cnpj") {
            esperada.insert("loja_cnpj".into(), "11444777000161".into());
        }
        let r = ok(&mut s, "loja_documentos_salvar", pedido(requisito, uf, cnpj));
        assert_eq!(
            r,
            json!({ "id": requisito, "satisfeito": true, "falta": "", "faltam": [], "pedeGerente": false,
                    "gravados": gravados })
        );
        assert_eq!(configuracao(conn(&mut s)), esperada, "{requisito} {gravados:?}");
        // O histórico diz o que foi informado e por quem.
        let (descricao, usuario, detalhes) = {
            let h = &crate::auditoria::recentes(conn(&mut s), 50).unwrap();
            let h = h.iter().find(|h| h.acao == "loja.documentos").expect("sem registro no histórico");
            (h.descricao.clone(), h.usuario.clone(), h.detalhes.join(" · "))
        };
        assert_eq!((descricao.as_str(), usuario.as_str()), ("informou os dados da loja", "Ana"));
        let escrito = [("uf", "Estado da loja: SP"), ("cnpj", "CNPJ da loja: 11.444.777/0001-61")];
        let escrito: Vec<_> = escrito.iter().filter(|(c, _)| gravados.contains(c)).map(|(_, t)| *t).collect();
        assert_eq!(detalhes, escrito.join(" · "));
    }
}

/// Cada recusa diz o campo e a frase, e nada fica gravado: nem a parte boa do pedido. Corrigido, o mesmo pedido (a mesma
/// chave) grava.
#[test]
fn a_recusa_diz_o_campo_e_nao_grava_nada() {
    let invalido = "CNPJ inválido. Confira os números e as letras.";
    // (o que já está salvo, o requisito, o estado e o CNPJ do pedido, o campo e a frase)
    type Caso<'a> = (&'a [(&'a str, &'a str)], &'a str, Option<&'a str>, Option<&'a str>, &'a str, &'a str);
    let casos: &[Caso] = &[
        (&[], "loja.cnpj", None, Some(CPF), "cnpj", E_CPF),
        (&[], "loja.cnpj", None, Some("11.444.777/0001-00"), "cnpj", invalido),
        (&[], "loja.cnpj", None, None, "cnpj", SEM_CNPJ),
        (&[], "loja.cnpj", None, Some("  "), "cnpj", SEM_CNPJ),
        (&[("loja_cnpj", "12345678909")], "loja.cnpj", None, None, "cnpj", E_CPF),
        (&[("loja_cnpj", "11444777000100")], "loja.cnpj", None, None, "cnpj", "O CNPJ salvo não é válido."),
        (&[], "loja.uf_cnpj", Some("ZZ"), Some(CNPJ), "uf", "Escolha o estado da loja."),
        (&[], "loja.uf_cnpj", Some("SP"), Some("123"), "cnpj", invalido),
        // Faltam os dois e vem um só: o que veio não fica sozinho.
        (&[], "loja.uf_cnpj", Some("SP"), None, "cnpj", SEM_CNPJ),
        (&[], "loja.uf_cnpj", None, Some(CNPJ), "uf", SEM_UF),
        (&[], "loja.uf_cnpj", None, None, "uf", SEM_UF),
        // Falta o estado e vem o CNPJ, que já está bom.
        (&[("loja_cnpj", "11444777000161")], "loja.uf_cnpj", None, Some(OUTRO_CNPJ), "uf", SEM_UF),
    ];
    for (salvos, requisito, uf, cnpj, campo, frase) in casos {
        let mut s = loja();
        for (chave, valor) in *salvos {
            gravar(&mut s, chave, valor);
        }
        let antes = retrato(&mut s);
        let mut d = pedido(requisito, *uf, *cnpj);
        d["chaveOperacao"] = json!("vao-1");
        let r = chamar(&mut s, "loja_documentos_salvar", d);
        assert_eq!(r, json!({ "ok": false, "campo": campo, "erro": frase }), "{requisito} {uf:?} {cnpj:?}");
        assert_eq!(retrato(&mut s), antes, "{requisito} {uf:?} {cnpj:?}: gravou");
        let mut d = pedido(requisito, Some("SP"), Some(CNPJ));
        d["chaveOperacao"] = json!("vao-1");
        let r = chamar(&mut s, "loja_documentos_salvar", d);
        assert_eq!((&r["ok"], &r["repetida"]), (&json!(true), &Value::Null), "corrigido: {r}");
    }
}

/// O que não é deste comando é erro do programa, não da pessoa: nada é gravado, nem o CNPJ bom que veio junto.
#[test]
fn campo_ou_requisito_de_fora_e_recusado() {
    let mut s = loja();
    let antes = retrato(&mut s);
    for d in [
        json!({ "requisito": "loja.cnpj", "cnpj": CNPJ, "endereco": "Rua Nova" }),
        json!({ "requisito": "loja.cnpj", "cnpj": CNPJ, "loja": "Outra" }),
        json!({ "requisito": "caixa.aberto", "cnpj": CNPJ }),
        json!({ "requisito": "nao.existe", "cnpj": CNPJ }),
        json!({ "cnpj": CNPJ }),
    ] {
        let r = chamar(&mut s, "loja_documentos_salvar", d.clone());
        assert_eq!(r, json!({ "ok": false, "campo": null, "erro": FRASE_SEGURA }), "{d}");
        assert_eq!(retrato(&mut s), antes, "{d}: gravou");
    }
    // As duas chaves que as telas mandam em todo pedido não são campos de fora.
    let d = json!({ "requisito": "loja.cnpj", "cnpj": CNPJ, "chaveOperacao": "vao-1", "chaveTela": "tela-1" });
    ok(&mut s, "loja_documentos_salvar", d);
}

fn registro(c: &Connection) -> Vec<crate::sync::Alteracao> {
    let mut tudo: Vec<crate::sync::Alteracao> = Vec::new();
    loop {
        let (lista, mais) = crate::sync::alteracoes_desde(c, tudo.last().map_or(0, |a| a.seq), 200).unwrap();
        tudo.extend(lista);
        if !mais {
            return tudo;
        }
    }
}

/// O que um caixa tem chega ao outro pela troca.
fn levar(lista: &[crate::sync::Alteracao], origem: &str, para: &mut Banco) {
    for lote in lista.chunks(200) {
        crate::sync::aplicar_de(&mut para.conn, lote, origem, None).unwrap();
    }
}

fn outro_caixa(s: &mut Servico) -> Banco {
    let mut b = Banco::em_memoria().unwrap();
    let origem = s.banco_para_teste().dispositivo.clone();
    levar(&registro(conn(s)), &origem, &mut b);
    b
}

/// O dado chegou de outro caixa enquanto a pessoa digitava: vale o que chegou, e nada é gravado aqui. Se ainda faltar o
/// outro dado, só ele é gravado.
#[test]
fn o_cnpj_que_chegou_de_outro_caixa_nao_e_trocado() {
    for (requisito, uf, gravados) in [("loja.cnpj", None, json!([])), ("loja.uf_cnpj", Some("SP"), json!(["uf"]))] {
        let mut s = loja();
        let b = outro_caixa(&mut s);
        assert_eq!(conferir(&mut s, requisito)["satisfeito"], false);
        crate::config::gravar(&b.conn, "loja_cnpj", "12345678000195").unwrap();
        levar(&registro(&b.conn), &b.dispositivo.clone(), s.banco_para_teste());
        let antes = retrato(&mut s);
        let r = ok(&mut s, "loja_documentos_salvar", pedido(requisito, uf, Some(CNPJ)));
        assert_eq!((&r["satisfeito"], &r["gravados"]), (&json!(true), &gravados), "{r}");
        assert_eq!(salvo(&mut s, "loja_cnpj"), "12345678000195", "o CNPJ bom foi trocado");
        if uf.is_none() {
            assert_eq!(retrato(&mut s), antes, "não faltava nada, e algo foi gravado");
        } else {
            assert_eq!(salvo(&mut s, "loja_uf"), "SP");
        }
    }
}

/// O estado que já está bom também não é trocado; e, sem faltar nada para a exigência, nada é gravado nem recusado: nem o
/// estado que veio a mais, numa loja ainda sem ele.
#[test]
fn ja_satisfeito_responde_sem_gravar() {
    let mut s = loja();
    gravar(&mut s, "loja_uf", "RJ");
    ok(&mut s, "loja_documentos_salvar", pedido("loja.uf_cnpj", Some("SP"), Some(CNPJ)));
    assert_eq!(salvo(&mut s, "loja_uf"), "RJ", "o estado bom foi trocado");
    for (uf_salva, requisitos) in [("RJ", &["loja.cnpj", "loja.uf_cnpj"][..]), ("", &["loja.cnpj"])] {
        gravar(&mut s, "loja_uf", uf_salva);
        let antes = retrato(&mut s);
        for requisito in requisitos {
            for (uf, cnpj) in [(Some("SP"), Some(OUTRO_CNPJ)), (Some("ZZ"), Some("123")), (None, None)] {
                let mut d = pedido(requisito, uf, cnpj);
                d["chaveOperacao"] = json!("vao-1");
                for _ in 0..2 {
                    let r = chamar(&mut s, "loja_documentos_salvar", d.clone());
                    // Nada foi gravado, então não há o que repetir: a mesma chave confere de novo.
                    assert_eq!((&r["ok"], &r["repetida"]), (&json!(true), &Value::Null), "{r}");
                    assert_eq!((&r["dados"]["satisfeito"], &r["dados"]["gravados"]), (&json!(true), &json!([])), "{r}");
                }
            }
        }
        assert_eq!(retrato(&mut s), antes, "com o estado {uf_salva:?}");
    }
}

/// A mesma autorização do `config_salvar`: o gerente conectado, quem a loja liberou, ou a senha do gerente para este
/// pedido exato.
#[test]
fn quem_pode_gravar_e_quem_pode_salvar_as_configuracoes() {
    use crate::api::classe;
    assert_eq!(classe("loja_documentos_salvar"), classe("config_salvar"));

    let mut s = loja();
    entra_o_caio(&mut s);
    let d = pedido("loja.cnpj", None, Some(CNPJ));
    let recusado = json!({ "ok": false, "campo": "gerente", "erro": SO_O_GERENTE });
    assert_eq!(chamar(&mut s, "loja_documentos_salvar", d.clone()), recusado);
    let com = |senha: &str| json!({ "senha": senha, "comando": "loja_documentos_salvar", "dados": d });
    let r = chamar(&mut s, "gerente_liberar", com("nao-e-a-senha"));
    assert_eq!((&r["ok"], &r["campo"]), (&json!(false), &json!("senha")), "{r}");
    assert_eq!(chamar(&mut s, "loja_documentos_salvar", d.clone()), recusado, "senha errada não libera");
    assert_eq!(salvo(&mut s, "loja_cnpj"), "");
    // A senha certa vale só para este pedido.
    ok(&mut s, "gerente_liberar", com(ANA));
    let outro = pedido("loja.cnpj", None, Some(OUTRO_CNPJ));
    assert_eq!(chamar(&mut s, "loja_documentos_salvar", outro), recusado, "a senha era para outro CNPJ");
    ok(&mut s, "loja_documentos_salvar", d.clone());
    assert_eq!(salvo(&mut s, "loja_cnpj"), "11444777000161");

    // A loja liberou as Configurações para todos: o operador grava sem senha.
    let mut s = loja();
    ok(&mut s, "gerente_salvar", json!({ "acoes": { "configuracoes": false }, "senha": ANA }));
    entra_o_caio(&mut s);
    ok(&mut s, "loja_documentos_salvar", d);
    assert_eq!(salvo(&mut s, "loja_cnpj"), "11444777000161");
}

/// A permissão é conferida de novo com a gravação reservada: a pessoa, ou o gerente que deu a senha, pode ter perdido o
/// acesso em outro caixa nesse meio-tempo. (O gatilho muda o usuário entre a primeira conferência e a gravação.)
#[test]
fn a_permissao_e_conferida_de_novo_na_hora_de_gravar() {
    for (quem_perde, campo) in [("Caio", "sessao"), ("Ana", "gerente")] {
        let mut s = loja();
        entra_o_caio(&mut s);
        let mut d = pedido("loja.cnpj", None, Some(CNPJ));
        d["chaveOperacao"] = json!("vao-1");
        ok(&mut s, "gerente_liberar", json!({ "senha": ANA, "comando": "loja_documentos_salvar", "dados": d }));
        conn(&mut s)
            .execute_batch(&format!(
                "CREATE TEMP TRIGGER perde_o_acesso AFTER INSERT ON main.operacao_em_curso
                 BEGIN UPDATE usuario SET ativo = 0, gerente = 0 WHERE nome = '{quem_perde}'; END;"
            ))
            .unwrap();
        let r = chamar(&mut s, "loja_documentos_salvar", d);
        assert_eq!((&r["ok"], &r["campo"]), (&json!(false), &json!(campo)), "{quem_perde}: {r}");
        assert_eq!(salvo(&mut s, "loja_cnpj"), "", "{quem_perde}: gravou");
    }
}

/// O mesmo pedido outra vez devolve a primeira resposta e não grava de novo, nem depois de o CNPJ ser apagado em
/// Configurações. A mesma chave com outro CNPJ é recusada.
#[test]
fn o_mesmo_pedido_nao_grava_duas_vezes() {
    let mut s = loja();
    let mut d = pedido("loja.cnpj", None, Some(CNPJ));
    d["chaveOperacao"] = json!("vao-1");
    let primeira = chamar(&mut s, "loja_documentos_salvar", d.clone());
    assert_eq!((&primeira["ok"], &primeira["repetida"]), (&json!(true), &Value::Null), "{primeira}");
    gravar(&mut s, "loja_cnpj", "");
    let antes = retrato(&mut s);
    let r = chamar(&mut s, "loja_documentos_salvar", d.clone());
    assert_eq!(r, json!({ "ok": true, "repetida": true, "dados": primeira["dados"] }));
    d["cnpj"] = json!(OUTRO_CNPJ);
    let r = chamar(&mut s, "loja_documentos_salvar", d);
    assert_eq!((&r["ok"], &r["campo"]), (&json!(false), &json!("chave")), "{r}");
    assert_eq!(retrato(&mut s), antes, "a repetição gravou");
}

/// Revisão de 30/12/2026: uma tela de Configurações aberta quando faltava o CNPJ ou o estado, salva depois que eles foram
/// gravados por outro caminho, não os apaga. Só apaga quem viu o valor gravado e o deixou em branco: a tela manda também o
/// que leu (`cnpjLido` e `ufLido`).
#[test]
fn a_tela_de_configuracoes_aberta_antes_nao_apaga_o_que_foi_gravado_depois() {
    // A tela que não diz o que leu (a de hoje, e a do Android) e a que diz.
    for diz_o_que_leu in [false, true] {
        let mut s = loja();
        let mut tela = ok(&mut s, "config_ler", json!({}));
        assert_eq!((&tela["cnpj"], &tela["uf"]), (&json!(""), &json!("")));
        if diz_o_que_leu {
            (tela["cnpjLido"], tela["ufLido"]) = (tela["cnpj"].clone(), tela["uf"].clone());
        }
        ok(&mut s, "loja_documentos_salvar", pedido("loja.uf_cnpj", Some("SP"), Some(CNPJ)));
        tela["telefone"] = json!("(15) 3222-1111");
        let r = ok(&mut s, "config_salvar", tela);
        assert_eq!((&r["cnpj"], &r["uf"]), (&json!(CNPJ), &json!("SP")), "diz o que leu: {diz_o_que_leu}");
        assert_eq!(salvo(&mut s, "loja_telefone"), "(15) 3222-1111", "o que a pessoa mudou é gravado");
    }
}

/// O que a pessoa faz de propósito vale: apagar o que viu e trocar o valor. O que ela não tocou fica como está agora.
#[test]
fn em_configuracoes_vale_o_que_a_pessoa_mudou_de_proposito() {
    let limpo = |doc: &str| crate::documento::limpar(doc);
    // (gravado quando a tela abriu, gravado agora, o que a tela manda, o que fica)
    let casos = [
        ((CNPJ, "SP"), (CNPJ, "SP"), ("", ""), ("", "")),
        ((CNPJ, "SP"), (CNPJ, "SP"), (OUTRO_CNPJ, "PR"), (OUTRO_CNPJ, "PR")),
        (("", ""), ("", ""), (CNPJ, "SP"), (CNPJ, "SP")),
        // Outro caixa trocou os dois com a tela aberta: intocados aqui, fica o de agora.
        ((CNPJ, "SP"), (OUTRO_CNPJ, "PR"), (CNPJ, "SP"), (OUTRO_CNPJ, "PR")),
        // Apagados aqui, sem a pessoa ter visto o de agora: também fica.
        ((CNPJ, "SP"), (OUTRO_CNPJ, "PR"), ("", ""), (OUTRO_CNPJ, "PR")),
        // Digitado aqui: vale o digitado.
        (("", ""), (OUTRO_CNPJ, "PR"), (CNPJ, "SP"), (CNPJ, "SP")),
    ];
    for (aberta, agora, manda, fica) in casos {
        let mut s = loja();
        gravar(&mut s, "loja_cnpj", &limpo(aberta.0));
        gravar(&mut s, "loja_uf", aberta.1);
        let mut tela = ok(&mut s, "config_ler", json!({}));
        (tela["cnpjLido"], tela["ufLido"]) = (tela["cnpj"].clone(), tela["uf"].clone());
        gravar(&mut s, "loja_cnpj", &limpo(agora.0));
        gravar(&mut s, "loja_uf", agora.1);
        (tela["cnpj"], tela["uf"]) = (json!(manda.0), json!(manda.1));
        ok(&mut s, "config_salvar", tela);
        let ficou = (salvo(&mut s, "loja_cnpj"), salvo(&mut s, "loja_uf"));
        assert_eq!(ficou, (limpo(fica.0), fica.1.to_string()), "{aberta:?} {agora:?} {manda:?}");
    }
}

/// O dado gravado aqui chega ao outro caixa, sozinho: o resto da configuração de lá não muda.
#[test]
fn o_dado_chega_ao_outro_caixa() {
    let mut s = loja();
    let mut b = outro_caixa(&mut s);
    let mut esperada = configuracao(&b.conn);
    let desde = registro(conn(&mut s)).last().unwrap().seq;
    ok(&mut s, "loja_documentos_salvar", pedido("loja.uf_cnpj", Some("SP"), Some(CNPJ)));
    let novas: Vec<_> = registro(conn(&mut s)).into_iter().filter(|a| a.seq > desde).collect();
    let mut tabelas: Vec<&str> = novas.iter().map(|a| a.tabela.as_str()).collect();
    tabelas.sort_unstable();
    assert_eq!(tabelas, ["auditoria", "config", "config"], "só os dois dados e o histórico deles viajam");
    let origem = s.banco_para_teste().dispositivo.clone();
    levar(&novas, &origem, &mut b);
    esperada.insert("loja_uf".into(), "SP".into());
    esperada.insert("loja_cnpj".into(), "11444777000161".into());
    assert_eq!(configuracao(&b.conn), esperada);
}

/// Os campos de antes continuam iguais; os novos dizem o que se preenche ali e se é preciso a senha do gerente.
#[test]
fn requisito_conferir_diz_o_que_falta_e_se_pede_o_gerente() {
    let salvo_invalido = "O CNPJ salvo não é válido.";
    // (o estado e o CNPJ salvos, a exigência, a frase de antes, o que falta)
    let casos: [(&str, &str, &str, String, &[&str]); 13] = [
        ("", "", "loja.cnpj", SEM_CNPJ.into(), &["cnpj"]),
        ("", "11444777000100", "loja.cnpj", salvo_invalido.into(), &["cnpj"]),
        ("", "12345678909", "loja.cnpj", E_CPF.into(), &["cnpj"]),
        ("SP", "", "loja.cnpj", SEM_CNPJ.into(), &["cnpj"]),
        ("", "11444777000161", "loja.cnpj", "".into(), &[]),
        ("", "", "loja.uf_cnpj", format!("{SEM_UF} {SEM_CNPJ}"), &["uf", "cnpj"]),
        ("ZZ", "11444777000100", "loja.uf_cnpj", format!("{SEM_UF} {salvo_invalido}"), &["uf", "cnpj"]),
        ("", "11444777000161", "loja.uf_cnpj", SEM_UF.into(), &["uf"]),
        ("ZZ", "12345678909", "loja.uf_cnpj", SEM_UF.into(), &["uf"]),
        ("SP", "", "loja.uf_cnpj", SEM_CNPJ.into(), &["cnpj"]),
        ("SP", "11444777000100", "loja.uf_cnpj", salvo_invalido.into(), &["cnpj"]),
        ("SP", "12345678909", "loja.uf_cnpj", "".into(), &[]),
        ("SP", "11444777000161", "loja.uf_cnpj", "".into(), &[]),
    ];
    // Quem está conectado: a gerente, o operador, e o operador com as Configurações liberadas para todos.
    for (quem, sem_senha) in [("gerente", true), ("operador", false), ("liberado", true)] {
        let mut s = loja();
        if quem == "liberado" {
            ok(&mut s, "gerente_salvar", json!({ "acoes": { "configuracoes": false }, "senha": ANA }));
        }
        if quem != "gerente" {
            entra_o_caio(&mut s);
        }
        for (uf, cnpj, id, falta, faltam) in &casos {
            gravar(&mut s, "loja_uf", uf);
            gravar(&mut s, "loja_cnpj", cnpj);
            let pede = !sem_senha && !faltam.is_empty();
            assert_eq!(
                conferir(&mut s, id),
                json!({ "id": id, "satisfeito": faltam.is_empty(), "falta": falta, "faltam": faltam,
                        "pedeGerente": pede }),
                "{quem}: {id} com {uf:?} e {cnpj:?}"
            );
        }
        // O que não se resolve com um campo só: nada a preencher ali.
        let r = conferir(&mut s, "caixas.rascunho");
        assert_eq!((&r["faltam"], &r["pedeGerente"]), (&json!([]), &json!(false)), "{r}");
    }
}

/// O caixa fechado pede o troco, que nunca precisa do gerente. Com a gaveta em outro computador, o caixa se abre por lá:
/// aqui não há o que preencher.
#[test]
fn requisito_do_caixa_diz_se_o_troco_se_preenche_aqui() {
    assert_eq!(crate::api::classe("caixa_abrir").and_then(|c| c.acao()), None, "abrir o caixa passou a pedir gerente");
    let mut s = loja();
    entra_o_caio(&mut s);
    let fechado = |faltam: Value| {
        json!({ "id": "caixa.aberto", "satisfeito": false, "falta": "O caixa deste computador ainda está fechado.",
                "faltam": faltam, "pedeGerente": false })
    };
    let aberto = json!({ "id": "caixa.aberto", "satisfeito": true, "falta": "", "faltam": [], "pedeGerente": false });
    assert_eq!(conferir(&mut s, "caixa.aberto"), fechado(json!(["troco"])));
    gravar(&mut s, crate::caixa::CHAVE_GAVETA, "outro-computador");
    assert_eq!(conferir(&mut s, "caixa.aberto"), fechado(json!([])), "a gaveta fica no outro");
    assert_eq!(chamar(&mut s, "caixa_abrir", json!({ "valor": "50" }))["ok"], false, "e o caixa não abre daqui");
    let este = s.banco_para_teste().dispositivo.clone();
    gravar(&mut s, crate::caixa::CHAVE_GAVETA, &este);
    assert_eq!(conferir(&mut s, "caixa.aberto"), fechado(json!(["troco"])), "a gaveta é a daqui");
    ok(&mut s, "caixa_abrir", json!({ "valor": "50" }));
    assert_eq!(conferir(&mut s, "caixa.aberto"), aberto);
    // Aberto antes de a loja escolher a gaveta: continua valendo.
    gravar(&mut s, crate::caixa::CHAVE_GAVETA, "outro-computador");
    assert_eq!(conferir(&mut s, "caixa.aberto"), aberto);
}

/// Num caixa que nunca teve o CNPJ nem o estado, salvar outra coisa em Configurações não grava os dois em branco: a linha
/// vazia iria para os outros caixas e, mais nova, poderia apagar o que um deles já tem.
#[test]
fn salvar_configuracoes_nao_grava_documento_em_branco_onde_nunca_houve() {
    let mut s = loja();
    // (O começo da loja grava as duas linhas.)
    conn(&mut s).execute("DELETE FROM config WHERE chave IN ('loja_cnpj', 'loja_uf')", []).unwrap();
    const QUANTAS: &str = "SELECT (SELECT COUNT(*) FROM config WHERE chave IN ('loja_cnpj', 'loja_uf')),
                                  (SELECT COUNT(*) FROM alteracao WHERE tabela = 'config'
                                      AND chave IN ('[\"loja_cnpj\"]', '[\"loja_uf\"]'))";
    let mut quantas = || conn(&mut s).query_row(QUANTAS, [], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
    let (_, antes): (i64, i64) = quantas();
    let mut tela = ok(&mut s, "config_ler", json!({}));
    tela["telefone"] = json!("(15) 3222-1111");
    ok(&mut s, "config_salvar", tela.clone());
    let mut quantas = || conn(&mut s).query_row(QUANTAS, [], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
    assert_eq!(quantas(), (0i64, antes), "nada novo para os outros caixas");
    assert_eq!(salvo(&mut s, "loja_telefone"), "(15) 3222-1111");
    // Preenchido, é gravado; e, já gravado, quem o viu pode apagar.
    (tela["cnpj"], tela["uf"]) = (json!(CNPJ), json!("SP"));
    ok(&mut s, "config_salvar", tela.clone());
    assert_eq!((salvo(&mut s, "loja_cnpj").len(), salvo(&mut s, "loja_uf").as_str()), (14, "SP"));
    (tela["cnpjLido"], tela["ufLido"]) = (json!(CNPJ), json!("SP"));
    (tela["cnpj"], tela["uf"]) = (json!(""), json!(""));
    ok(&mut s, "config_salvar", tela);
    assert_eq!((salvo(&mut s, "loja_cnpj"), salvo(&mut s, "loja_uf")), (String::new(), String::new()));
}
