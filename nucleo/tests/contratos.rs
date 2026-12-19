//! Contratos entre o núcleo e as telas (C-14): o envelope de toda resposta
//! e os campos que as telas leem dos comandos mais importantes. Se um campo
//! mudar de nome ou de tipo, este teste falha antes de a tela quebrar.
//!
//! Envelope: `{"ok": true, "dados": ...}` ou
//!           `{"ok": false, "erro": "texto", "campo": "nome" | null}`.

use rustinho_nucleo::Servico;
#[path = "apoio/chave.rs"]
mod apoio_chave;
use serde_json::{json, Value};

fn chamar(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let texto =
        apoio_chave::chamar(rustinho_nucleo::api::NAO_REPETIR, comando, &dados.to_string(), |d| s.chamar(comando, d));
    let v: Value = serde_json::from_str(&texto).expect("a resposta é JSON");
    // Envelope sempre igual.
    let ok = v["ok"].as_bool().expect("ok é verdadeiro/falso");
    if ok {
        assert!(v.get("dados").is_some(), "{comando}: sucesso sem 'dados': {v}");
        assert!(v.get("erro").is_none(), "{comando}: sucesso com 'erro': {v}");
    } else {
        assert!(v["erro"].as_str().is_some_and(|e| !e.is_empty()), "{comando}: erro sem mensagem: {v}");
        assert!(v["campo"].is_null() || v["campo"].is_string(), "{comando}: 'campo' inválido: {v}");
    }
    v
}

fn ok(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let v = chamar(s, comando, dados.clone());
    assert_eq!(v["ok"], true, "{comando} {dados}: {v}");
    v["dados"].clone()
}

fn erro(s: &mut Servico, comando: &str, dados: Value) -> (String, Option<String>) {
    let v = chamar(s, comando, dados.clone());
    assert_eq!(v["ok"], false, "{comando} {dados} deveria dar erro: {v}");
    (v["erro"].as_str().unwrap().to_string(), v["campo"].as_str().map(String::from))
}

/// Os campos existem e têm o tipo que a tela espera.
fn tem(v: &Value, campos: &[(&str, &str)]) {
    for (nome, tipo) in campos {
        let c = v.get(*nome).unwrap_or_else(|| panic!("falta '{nome}' em {v}"));
        let certo = match *tipo {
            "texto" => c.is_string(),
            "numero" => c.is_number(),
            "sim/nao" => c.is_boolean(),
            "lista" => c.is_array(),
            "objeto" => c.is_object(),
            "objeto|nada" => c.is_object() || c.is_null(),
            outro => panic!("tipo desconhecido {outro}"),
        };
        assert!(certo, "'{nome}' devia ser {tipo}: {c}");
    }
}

fn loja() -> Servico {
    let mut s = Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja Teste", "caixa": "Caixa 1", "nome": "Ana", "senha": "balcao-azul-2026", "senha2": "balcao-azul-2026" }),
    );
    s
}

#[test]
fn envelope_e_entradas_ruins() {
    let mut s = Servico::em_memoria().unwrap();
    // Comando que não existe, sem ninguém conectado.
    let (e, _) = erro(&mut s, "nao_existe", json!({}));
    assert!(!e.is_empty());
    // JSON quebrado na entrada.
    let v: Value = serde_json::from_str(&s.chamar("configurar_inicio", "{ isto não é json")).unwrap();
    assert_eq!(v["ok"], false);
    // Entrada vazia vale como {}.
    let v: Value = serde_json::from_str(&s.chamar("estado", "")).unwrap();
    assert_eq!(v["ok"], true);
    // Sem sessão: comando do caixa recusado.
    erro(&mut s, "produtos_buscar", json!({ "texto": "" }));

    let mut s = loja();
    // Tipo errado num campo.
    erro(&mut s, "venda_calcular", json!({ "itens": "não é lista" }));
    // Campo a mais é aceito (e ignorado).
    ok(&mut s, "produtos_buscar", json!({ "texto": "", "campoQueNaoExiste": 1 }));
    // Validação aponta o campo.
    let (_, campo) = erro(&mut s, "produto_salvar", json!({ "nome": "" }));
    assert_eq!(campo.as_deref(), Some("nome"));
    // Senha errada aponta "senha".
    let id = ok(&mut s, "estado", json!({}))["usuario"]["id"].as_str().unwrap().to_string();
    ok(&mut s, "sair", json!({}));
    let (_, campo) = erro(&mut s, "entrar", json!({ "id": id, "senha": "errada" }));
    assert_eq!(campo.as_deref(), Some("senha"));
    // Faltou um campo obrigatório.
    erro(&mut s, "entrar", json!({ "id": id }));
}

#[test]
fn estado_e_entrar() {
    let mut s = loja();
    let e = ok(&mut s, "estado", json!({}));
    tem(
        &e,
        &[
            ("primeiraVez", "sim/nao"),
            ("loja", "texto"),
            ("caixa", "texto"),
            ("usuario", "objeto|nada"),
            ("versao", "texto"),
            ("etapa", "numero"),
            ("validadeOrcamento", "numero"),
            // 0.9.18: o tema da tela (Dely e Cerejeira, diurno e noturno) e o `escuro` de antes.
            ("tema", "texto"),
            ("escuro", "sim/nao"),
        ],
    );
    tem(&e["usuario"], &[("id", "texto"), ("nome", "texto"), ("gerente", "sim/nao")]);
    let lista = ok(&mut s, "usuarios_entrada", json!({}));
    tem(&lista[0], &[("id", "texto"), ("nome", "texto")]);
}

#[test]
fn venda_e_caixa() {
    let mut s = loja();
    // A tela pede a ficha nova, preenche e salva.
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Pastilha");
    f["custo"] = json!("40");
    f["estoqueInicial"] = json!("5");
    let p = ok(&mut s, "produto_salvar", f);
    tem(&p, &[("id", "texto"), ("nome", "texto"), ("precos", "lista")]);
    let pid = p["id"].as_str().unwrap();
    let c = ok(&mut s, "venda_calcular", json!({ "itens": [{ "produtoId": pid, "quantidade": "2" }], "tabela": 1 }));
    tem(
        &c,
        &[
            ("itens", "lista"),
            ("subtotal", "texto"),
            ("descontoItens", "texto"),
            ("total", "texto"),
            ("falta", "texto"),
            ("troco", "texto"),
            ("quantidadeItens", "texto"),
            ("erroDesconto", "texto"),
            ("erroEncomenda", "texto"),
            ("encomendas", "numero"),
            ("cliente", "texto"),
            ("crediario", "objeto"),
            ("cheques", "objeto"),
        ],
    );
    tem(
        &c["itens"][0],
        &[("descricao", "texto"), ("quantidade", "texto"), ("preco", "texto"), ("total", "texto"), ("erro", "texto")],
    );
    // Valores internos (centavos) não vão para a tela.
    assert!(c["itens"][0].get("vTotal").is_none() && c["itens"][0].get("v_total").is_none());
    // Sem caixa aberto, concluir dá erro.
    erro(&mut s, "venda_concluir", json!({ "itens": [{ "produtoId": pid, "quantidade": "1" }], "tabela": 1 }));
    let estado = ok(&mut s, "caixa_estado", json!({}));
    tem(&estado, &[("aberto", "sim/nao")]);
    ok(&mut s, "caixa_abrir", json!({ "valor": "50" }));
    // Pago a menos: aponta "pagamentos".
    let (_, campo) = erro(
        &mut s,
        "venda_concluir",
        json!({ "itens": [{ "produtoId": pid, "quantidade": "1" }], "tabela": 1,
                "pagamentos": [{ "forma": "pix", "valor": "1" }] }),
    );
    assert_eq!(campo.as_deref(), Some("pagamentos"));
    let v = ok(
        &mut s,
        "venda_concluir",
        json!({ "itens": [{ "produtoId": pid, "quantidade": "1" }], "tabela": 1,
                "pagamentos": [{ "forma": "dinheiro", "valor": "100" }] }),
    );
    assert!(v.is_object() || v.is_string(), "{v}");
    let estado = ok(&mut s, "caixa_estado", json!({}));
    assert_eq!(estado["aberto"], true);
}

#[test]
fn gerente_backup_e_caixas() {
    let mut s = loja();
    let g = ok(&mut s, "gerente_ler", json!({}));
    tem(&g, &[("acoes", "lista"), ("usuarios", "lista")]);
    tem(&g["acoes"][0], &[("id", "texto"), ("nome", "texto"), ("soGerente", "sim/nao")]);
    let p = ok(&mut s, "permissao", json!({ "acao": "backup" }));
    tem(&p, &[("pode", "sim/nao"), ("gerente", "sim/nao")]);
    let k = ok(&mut s, "conflitos_listar", json!({}));
    assert!(k.is_array());
    let b = ok(&mut s, "backup_ler", json!({}));
    tem(
        &b,
        &[
            ("pasta", "texto"),
            ("dias", "texto"),
            ("hora", "texto"),
            ("temSenha", "sim/nao"),
            ("nuvem", "sim/nao"),
            ("situacao", "objeto"),
            ("ocupado", "sim/nao"),
            ("lista", "lista"),
        ],
    );
    // O gerente entrou: a chave do backup existe (backup sai trancado).
    assert_eq!(b["temSenha"], true);
    let y = ok(&mut s, "sync_ler", json!({}));
    tem(
        &y,
        &[("ligado", "sim/nao"), ("pares", "lista"), ("pendencias", "numero"), ("porta", "numero"), ("p4", "objeto")],
    );
    // T013 (protocolo 4): o que Configurações › Caixas da loja e Juntar leem.
    tem(&y["p4"], &[("temRaiz", "sim/nao"), ("aprovado", "sim/nao"), ("convitesAtivos", "numero")]);
    // T006b (D15): a senha da rede e a convivência com os caixas antigos saíram (a tela não as recebe mais).
    assert!(y.get("temSenha").is_none() && y.get("senhaFraca").is_none(), "{y}");
    assert!(y["p4"].get("convivenciaAte").is_none() && y["p4"].get("convivenciaMaximaDias").is_none(), "{y}");
    // T006b (P4): a raiz-caixa saiu (não há "este caixa é a raiz").
    assert!(y["p4"].get("raiz").is_none(), "{y}");
    let a = ok(&mut s, "avisos_do_dia", json!({}));
    assert!(a.is_array());
    // Resolver conflito que não existe: erro, não sucesso.
    erro(&mut s, "conflito_resolver", json!({ "id": 999, "usar": true }));
}

/// DRV-BETA (decisão do proprietário de 27/11/2026): a 0.9.19 Beta sai sem o Google Drive. Aqui, fora da biblioteca, o
/// núcleo é compilado como no programa (sem os testes ligando o Drive): ligar o Drive é recusado, a lista da nuvem vem
/// vazia e a tela é avisada.
#[test]
fn drv_beta_o_programa_sai_sem_o_google_drive() {
    assert!(!rustinho_nucleo::backup::DRIVE_NESTA_VERSAO);
    assert!(!rustinho_nucleo::backup::drive_disponivel());
    let pasta = std::env::temp_dir().join(format!("rustinho-drv-beta-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let texto = rustinho_nucleo::backup::conectar_drive(pasta.join("rustinho.db")).unwrap_err().to_string();
    assert!(texto.contains("volta na versão 0.9.20"), "{texto}");
    let b = rustinho_nucleo::banco::Banco::em_memoria().unwrap();
    // Mesmo com o ajuste ligado numa versão anterior, nada vai para o Drive.
    rustinho_nucleo::config::gravar(&b.conn, "backup_nuvem", "1").unwrap();
    let r = rustinho_nucleo::backup::resumo(&b.conn, None, true).unwrap();
    assert_eq!(r["driveNaVersao"], json!(false), "{r}");
    assert_eq!(r["nuvem"], json!(false), "{r}");
    assert_eq!(r["drive"], json!(false), "{r}");
    assert!(rustinho_nucleo::backup::listar_nuvem(&b.conn).unwrap().is_empty());
    // M1 da R3: o caixa que mandava ao Drive numa versão anterior, há dias sem envio, não recebe aviso do Drive no Início.
    rustinho_nucleo::config::gravar(&b.conn, "backup_nuvem_desde", "2026-01-01T00:00:00Z").unwrap();
    rustinho_nucleo::config::gravar(&b.conn, "backup_nuvem_ultimo", "2026-01-02T00:00:00Z").unwrap();
    let ids: Vec<String> = rustinho_nucleo::avisos::do_dia(&b.conn).unwrap().into_iter().map(|a| a.id).collect();
    assert!(!ids.iter().any(|i| i.starts_with("backup_nuvem") || i == "backup_protecao"), "{ids:?}");
    let _ = std::fs::remove_dir_all(&pasta);
}

/// B3 da R4 da 008 (o B5 da R3): sem o Google Drive nesta versão, a tela de Backup (o resumo) nunca chama o rclone, nem
/// o `rclone version`. Um rclone falso anota cada chamada.
#[cfg(unix)]
#[test]
fn drv_beta_o_resumo_nao_chama_o_rclone() {
    use std::os::unix::fs::PermissionsExt;
    let pasta = std::env::temp_dir().join(format!("rustinho-drv-beta-rclone-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let registro = pasta.join("chamadas.txt");
    let falso = pasta.join("rclone-falso.sh");
    std::fs::write(&falso, format!("#!/bin/sh\necho \"$@\" >> '{}'\nexit 0\n", registro.display())).unwrap();
    std::fs::set_permissions(&falso, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("RUSTINHO_RCLONE", &falso);
    let b = rustinho_nucleo::banco::Banco::em_memoria().unwrap();
    rustinho_nucleo::config::gravar(&b.conn, "backup_nuvem", "1").unwrap();
    let r = rustinho_nucleo::backup::resumo(&b.conn, None, true).unwrap();
    std::env::remove_var("RUSTINHO_RCLONE");
    assert_eq!(r["rclone"], json!(false), "{r}");
    assert!(!registro.exists(), "o rclone foi chamado: {:?}", std::fs::read_to_string(&registro));
    let _ = std::fs::remove_dir_all(&pasta);
}
