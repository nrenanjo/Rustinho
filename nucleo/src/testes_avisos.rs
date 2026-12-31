//! Notificações do Início pela API (auditoria da 0.9.16): o que a tela pede
//! (`avisos_do_dia`, `aviso_minimizar`, `aviso_esconder`) respeita a
//! categoria, guarda só a apresentação e sobrevive a fechar e abrir.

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

fn aviso(s: &mut crate::Servico, id: &str) -> Option<Value> {
    ok(s, "avisos_do_dia", json!({})).as_array().unwrap().iter().find(|a| a["id"] == id).cloned()
}

/// Loja em arquivo com uma notificação de cada categoria: informativa
/// (parcela vencida), atenção (backup atrasado) e crítica (outra loja).
fn loja(caminho: &std::path::Path) -> (crate::Servico, String) {
    let mut s = crate::Servico::abrir(caminho).unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
    );
    let ana: String = s.banco_para_teste().conn.query_row("SELECT id FROM usuario", [], |l| l.get(0)).unwrap();
    let mut c = ok(&mut s, "pessoa_nova", json!({ "papel": "cliente" }));
    c["nome"] = json!("Zé da Silva");
    let cliente = ok(&mut s, "pessoa_salvar", c)["id"].as_str().unwrap().to_string();
    ok(
        &mut s,
        "receber_lancar",
        json!({ "clienteId": cliente, "descricao": "caderno", "valor": "50", "parcelas": 1, "primeiroVencimento": "" }),
    );
    let conn = &s.banco_para_teste().conn;
    conn.execute("UPDATE conta_receber SET vencimento = date('now', '-3 days')", []).unwrap();
    crate::config::gravar(conn, "backup_desde", &crate::tempo::dias_atras(3)).unwrap();
    crate::config::gravar(
        conn,
        crate::loja::OUTRA_LOJA,
        &json!({ "nome": "Caixa da outra loja", "endereco": "192.168.0.9", "quando": crate::tempo::agora() })
            .to_string(),
    )
    .unwrap();
    (s, ana)
}

fn pasta() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("rustinho-avisos-{}", crate::tempo::novo_id())).join("rustinho.db")
}

/// Arrastar para a esquerda (a tela chama `aviso_esconder`): a informativa
/// some até a meia-noite; a atenção e a crítica são recusadas e continuam.
#[test]
fn n06_esconder_pela_api_respeita_a_categoria() {
    let caminho = pasta();
    let (mut s, _) = loja(&caminho);
    assert_eq!(aviso(&mut s, "receber").unwrap()["categoria"], "informativa");
    assert_eq!(aviso(&mut s, "backup").unwrap()["categoria"], "atencao");
    assert_eq!(aviso(&mut s, "outra_loja").unwrap()["categoria"], "critica");
    for id in ["backup", "outra_loja"] {
        let r = chamar(&mut s, "aviso_esconder", json!({ "id": id }));
        assert_eq!(r["ok"], false, "{id}: {r}");
        assert!(aviso(&mut s, id).is_some(), "{id} continua");
    }
    assert_eq!(chamar(&mut s, "aviso_esconder", json!({ "id": "receber" }))["ok"], true);
    assert!(aviso(&mut s, "receber").is_none(), "informativa escondida");
    // Uma que nem está aparecendo: recusa clara, nada gravado.
    let r = chamar(&mut s, "aviso_esconder", json!({ "id": "nao_existe" }));
    assert_eq!(r["ok"], false, "{r}");
    drop(s);
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
}

/// As não críticas abertas (em faixa), na ordem da tela.
fn abertas(s: &mut crate::Servico) -> Vec<String> {
    ok(s, "avisos_do_dia", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["categoria"] != "critica" && a["minimizado"] == false)
        .map(|a| a["id"].as_str().unwrap().to_string())
        .collect()
}

/// RNI-01: uma base de outra versão (ou um backup restaurado) pode ter várias
/// não críticas guardadas como abertas. Aparece aberta só a primeira; abrir
/// ou minimizar uma grava as outras como minimizadas, de uma vez, e nenhuma
/// marca antiga reabre outra depois. A crítica não entra na conta.
#[test]
fn n08_so_uma_nao_critica_aberta_mesmo_com_marcas_antigas() {
    let caminho = pasta();
    let (mut s, ana) = loja(&caminho);
    for id in ["receber", "backup", "outra_loja"] {
        crate::config::gravar(&s.banco_para_teste().conn, &format!("aviso_minimizado.{id}"), "0").unwrap();
    }
    let ordem: Vec<String> = ok(&mut s, "avisos_do_dia", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["id"] == "receber" || a["id"] == "backup")
        .map(|a| a["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ordem.len(), 2, "{ordem:?}");
    let (primeira, segunda) = (ordem[0].clone(), ordem[1].clone());
    assert_eq!(abertas(&mut s), std::slice::from_ref(&primeira), "só a primeira aberta");
    assert_eq!(aviso(&mut s, "outra_loja").unwrap()["minimizado"], false, "crítica continua aberta");
    ok(&mut s, "aviso_minimizar", json!({ "id": primeira, "minimizado": true }));
    assert!(abertas(&mut s).is_empty(), "minimizar a aberta não reabre a outra marca antiga");
    ok(&mut s, "aviso_minimizar", json!({ "id": segunda, "minimizado": false }));
    assert_eq!(abertas(&mut s), std::slice::from_ref(&segunda));
    ok(&mut s, "aviso_minimizar", json!({ "id": primeira, "minimizado": false }));
    assert_eq!(abertas(&mut s), std::slice::from_ref(&primeira), "abrir uma fecha a outra, no núcleo");
    drop(s);
    let mut s = crate::Servico::abrir(&caminho).unwrap();
    ok(&mut s, "entrar", json!({ "id": ana, "senha": "12345678" }));
    assert_eq!(abertas(&mut s), [primeira], "continua assim depois de fechar e abrir");
    assert_eq!(aviso(&mut s, "outra_loja").unwrap()["minimizado"], false);
    drop(s);
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
}

/// Minimizar e expandir (clique, arrastar para a direita) fica guardado
/// neste computador e vale depois de fechar e abrir; a atenção minimizada
/// continua lá até a condição acabar. A crítica não minimiza.
#[test]
fn n07_minimizada_continua_depois_de_fechar_e_abrir() {
    let caminho = pasta();
    let (mut s, ana) = loja(&caminho);
    assert_eq!(aviso(&mut s, "backup").unwrap()["minimizado"], true, "atenção começa minimizada (quadrado)");
    assert_eq!(aviso(&mut s, "outra_loja").unwrap()["minimizado"], false, "crítica sempre expandida");
    let r = chamar(&mut s, "aviso_minimizar", json!({ "id": "outra_loja", "minimizado": true }));
    assert_eq!(r["ok"], false, "crítica não minimiza: {r}");
    ok(&mut s, "aviso_minimizar", json!({ "id": "backup", "minimizado": false }));
    drop(s);
    let mut s = crate::Servico::abrir(&caminho).unwrap();
    ok(&mut s, "entrar", json!({ "id": ana, "senha": "12345678" }));
    let b = aviso(&mut s, "backup").expect("atenção continua depois de abrir de novo");
    assert_eq!(b["minimizado"], false, "expandida continua expandida: {b}");
    ok(&mut s, "aviso_minimizar", json!({ "id": "backup", "minimizado": true }));
    drop(s);
    let mut s = crate::Servico::abrir(&caminho).unwrap();
    ok(&mut s, "entrar", json!({ "id": ana, "senha": "12345678" }));
    assert_eq!(aviso(&mut s, "backup").unwrap()["minimizado"], true, "minimizada continua minimizada");
    assert_eq!(aviso(&mut s, "outra_loja").unwrap()["minimizado"], false);
    // Só a condição resolve: com o backup feito, a atenção sai.
    crate::config::gravar(&s.banco_para_teste().conn, "backup_ultimo", &crate::tempo::agora()).unwrap();
    assert!(aviso(&mut s, "backup").is_none(), "resolvido, saiu");
    assert!(aviso(&mut s, "outra_loja").is_some(), "a outra ocorrência continua");
    drop(s);
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
}

/// Decisão 3 do proprietário (25/11/2026): o aviso das pendências de identificação do XML é de atenção (pode ser
/// minimizado), e não mais crítico.
#[test]
fn d3_aviso_das_pendencias_do_xml_e_de_atencao_e_minimiza() {
    let caminho = pasta();
    std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
    let (mut s, _) = loja(&caminho);
    s.banco_para_teste()
        .conn
        .execute(
            "INSERT INTO xml_pendencia_identificacao (id, descricao, situacao, criado_em) VALUES ('p-d3', 'FILTRO', 'pendente', '2026-11-25T10:00:00Z')",
            [],
        )
        .unwrap();
    let a = aviso(&mut s, "xml_pendencias").expect("o aviso aparece");
    assert_eq!(a["categoria"], "atencao", "{a}");
    ok(&mut s, "aviso_minimizar", json!({ "id": "xml_pendencias", "minimizado": true }));
    assert_eq!(aviso(&mut s, "xml_pendencias").unwrap()["minimizado"], true);
}

// ------------------------------------------------------------------ 016 T035 (D7, D14, D24, P-23; N-42, N-43, T4-3)

/// Um conflito comum entre caixas (outra tabela que não a do código do fornecedor), uma pendência de identificação e
/// dois lotes feitos (gravados como o lote os grava, sem peças), e a operadora Bia.
fn loja_com_pendencias(caminho: &std::path::Path) -> crate::Servico {
    let (mut s, _) = loja(caminho);
    ok(
        &mut s,
        "usuario_salvar",
        json!({ "id": "", "nome": "Bia", "senha": "1111", "senha2": "1111", "gerente": false, "ativo": true }),
    );
    let conn = &s.banco_para_teste().conn;
    conn.execute(
        "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando) VALUES ('pessoa', 'x', '', '', 'y', '')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO xml_pendencia_identificacao (id, fornecedor_documento, fornecedor_id, codigo_fornecedor,
                codigo_compacto, gtin_comercial, gtins_json, descricao, descricao_compacta, motivo, candidatos_json,
                situacao, chave_nfe, valor_unitario, unidade, ncm, criado_em)
             VALUES ('p1', '11222333000181', NULL, 'AB-1', 'AB1', '', '[]', 'Peça', 'PECA', 'sem_vinculo', '[]', 'pendente',
                '35260000000000000000550010000000011000000011', 0, 'UN', '87083090', '2026-12-01T10:00:00Z')",
        [],
    )
    .unwrap();
    for (id, tipo, quando) in [
        ("L-velho", "certezas", "2026-12-10T09:00:00Z"),
        ("L-c", "certezas", "2026-12-11T09:00:00Z"),
        ("L-n", "novas", "2026-12-11T09:00:00Z"),
    ] {
        conn.execute(
            "INSERT INTO xml_lote (id, tipo, quando) VALUES (?1, ?2, ?3)",
            rusqlite::params![id, tipo, quando],
        )
        .unwrap();
    }
    s
}

#[test]
fn xml_pausa_de_45_minutos_e_da_pessoa_e_mantem_o_contador() {
    let caminho = pasta();
    let mut s = loja_com_pendencias(&caminho);
    entrar_como(&mut s, "Ana", "12345678");
    assert!(aviso(&mut s, "xml_pendencias").is_some());
    ok(&mut s, "aviso_esconder", json!({"id":"xml_pendencias"}));
    assert!(aviso(&mut s, "xml_pendencias").is_none());
    let menu = ok(&mut s, "menu", json!({}));
    assert!((2690..=2700).contains(&menu["pausaXmlSegundos"].as_i64().unwrap()));
    let pecas = menu["todos"].as_array().unwrap().iter().find(|x| x["id"] == "pecas").unwrap();
    assert_eq!(pecas["pendencias"], 1);
    entrar_como(&mut s, "Bia", "1111");
    assert!(aviso(&mut s, "xml_pendencias").is_some());
    assert_eq!(ok(&mut s, "menu", json!({}))["pausaXmlSegundos"], 0);
    drop(s);
    let mut s = crate::Servico::abrir(&caminho).unwrap();
    let ana: String =
        s.banco_para_teste().conn.query_row("SELECT id FROM usuario WHERE nome='Ana'", [], |r| r.get(0)).unwrap();
    ok(&mut s, "entrar", json!({"id":ana, "senha":"12345678"}));
    assert!(aviso(&mut s, "xml_pendencias").is_none());
    for (segundos, aparece) in [(2670, false), (2700, true), (-60, true)] {
        let inicio = crate::tempo::somar_segundos(&crate::tempo::agora(), -segundos).unwrap();
        crate::config::gravar(&s.banco_para_teste().conn, &format!("aviso_pausa_xml.{ana}"), &inicio).unwrap();
        assert_eq!(aviso(&mut s, "xml_pendencias").is_some(), aparece, "{segundos} s");
        assert_eq!(ok(&mut s, "menu", json!({}))["pausaXmlSegundos"] == 0, aparece);
    }
}

fn entrar_como(s: &mut crate::Servico, nome: &str, senha: &str) {
    ok(s, "sair", json!({}));
    let lista = ok(s, "usuarios_entrada", json!({}));
    let id = lista.as_array().unwrap().iter().find(|u| u["nome"] == nome).unwrap()["id"].as_str().unwrap().to_string();
    ok(s, "entrar", json!({ "id": id, "senha": senha }));
}

fn ids(s: &mut crate::Servico) -> Vec<String> {
    ok(s, "avisos_do_dia", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn n42_conflitos_so_para_quem_ve_a_simultaneidade() {
    // P-23, D7 (M-44): a operadora não vê as diferenças entre caixas; o gerente vê. O resto é igual para as duas.
    let caminho = pasta();
    let mut s = loja_com_pendencias(&caminho);
    entrar_como(&mut s, "Ana", "12345678");
    let da_ana = ids(&mut s);
    assert!(da_ana.contains(&"conflitos".to_string()), "{da_ana:?}");
    entrar_como(&mut s, "Bia", "1111");
    let da_bia = ids(&mut s);
    assert!(!da_bia.contains(&"conflitos".to_string()), "{da_bia:?}");
    for id in ["xml_pendencias", "xml_lote_feito", "xml_certezas"] {
        assert!(da_ana.contains(&id.to_string()) && da_bia.contains(&id.to_string()), "{id}");
    }
    drop(s);
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
}

#[test]
fn n43_ordem_fixa_e_uma_aberta() {
    // D14, contrato §8 (M-45): conflitos, pendências, lote feito, certezas; só uma não crítica aberta.
    let caminho = pasta();
    let mut s = loja_com_pendencias(&caminho);
    entrar_como(&mut s, "Ana", "12345678");
    let lista = ok(&mut s, "avisos_do_dia", json!({}));
    let lista = lista.as_array().unwrap();
    let pos = |id: &str| lista.iter().position(|a| a["id"] == id).unwrap_or_else(|| panic!("falta {id}"));
    assert!(pos("conflitos") < pos("xml_pendencias"));
    assert!(pos("xml_pendencias") < pos("xml_lote_feito"));
    assert!(pos("xml_lote_feito") < pos("xml_certezas"));
    let abertas = |s: &mut crate::Servico| -> Vec<String> {
        ok(s, "avisos_do_dia", json!({}))
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["categoria"] != "critica" && a["minimizado"] == false)
            .map(|a| a["id"].as_str().unwrap().to_string())
            .collect()
    };
    assert!(abertas(&mut s).len() <= 1);
    ok(&mut s, "aviso_minimizar", json!({ "id": "xml_pendencias", "minimizado": false }));
    assert_eq!(abertas(&mut s), vec!["xml_pendencias".to_string()]);
    ok(&mut s, "aviso_minimizar", json!({ "id": "xml_certezas", "minimizado": false }));
    assert_eq!(abertas(&mut s), vec!["xml_certezas".to_string()], "abrir uma fecha a outra");
    // A de certezas fala do último lote do tipo.
    assert_eq!(lista[pos("xml_certezas")]["alvo"], "lote:L-c");
    assert_eq!(lista[pos("xml_lote_feito")]["alvo"], "lote:L-n");
    drop(s);
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
}

#[test]
fn t4_3_ver_a_lista_e_entendi_marcam_o_lote_visto() {
    let caminho = pasta();
    let mut s = loja_com_pendencias(&caminho);
    entrar_como(&mut s, "Bia", "1111");
    let visto = |s: &mut crate::Servico, id: &str| -> i64 {
        s.banco_para_teste().conn.query_row("SELECT visto FROM xml_lote WHERE id = ?1", [id], |l| l.get(0)).unwrap()
    };
    // Com o alvo: aquele lote.
    assert_eq!(ok(&mut s, "aviso_resolver", json!({ "id": "xml_lote_feito", "alvo": "lote:L-n" })), json!(true));
    assert_eq!(visto(&mut s, "L-n"), 1);
    assert!(aviso(&mut s, "xml_lote_feito").is_none());
    // Sem o alvo: o que a notificação mostra agora (o último), não o mais velho.
    assert_eq!(ok(&mut s, "aviso_resolver", json!({ "id": "xml_certezas" })), json!(true));
    assert_eq!((visto(&mut s, "L-c"), visto(&mut s, "L-velho")), (1, 0));
    assert!(aviso(&mut s, "xml_certezas").is_none(), "o último visto esconde os mais velhos");
    assert!(aviso(&mut s, "xml_pendencias").is_some(), "a das pendências continua");
    // Fechar e abrir: continua visto.
    drop(s);
    let mut s = crate::Servico::abrir(&caminho).unwrap();
    entrar_como(&mut s, "Bia", "1111");
    assert!(aviso(&mut s, "xml_lote_feito").is_none() && aviso(&mut s, "xml_certezas").is_none());
    drop(s);
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
}
