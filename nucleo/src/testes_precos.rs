//! 0.9.20, peças e preços (etapa A; decisão do proprietário de 20/12/2026): o lucro sugerido das tabelas vale para as
//! peças e os serviços já cadastrados e para os novos, menos os de preço mudado à mão; a prévia e a senha do gerente
//! antes de mudar preços gravados; a ficha que protege, solta e religa; e quem não vê custos continua sem vê-los.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::{config, precos, produtos, usuarios, Servico};

const SENHA: &str = "12345678";

fn chamar(s: &mut Servico, cmd: &str, d: Value) -> Value {
    serde_json::from_str(&crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| {
        s.chamar(cmd, x)
    }))
    .unwrap()
}

fn ok(s: &mut Servico, cmd: &str, d: Value) -> Value {
    let r = chamar(s, cmd, d);
    assert_eq!(r["ok"], true, "{cmd}: {r}");
    r["dados"].clone()
}

/// A recusa no campo certo.
fn recusa(s: &mut Servico, cmd: &str, d: Value, campo: &str) -> String {
    let r = chamar(s, cmd, d);
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some(campo)), "{cmd}: {r}");
    r["erro"].as_str().unwrap_or_default().to_string()
}

fn liberar(s: &mut Servico, comando: &str, dados: &Value) {
    ok(s, "gerente_liberar", json!({ "senha": SENHA, "comando": comando, "dados": dados }));
}

/// A loja com a gerente Ana conectada. A Bia (caixa) entra com `entrar_bia`.
fn loja() -> Servico {
    let mut s = Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA }),
    );
    s
}

fn entrar_bia(s: &mut Servico) {
    let bia = usuarios::criar(&s.banco_para_teste().conn, "disp", "Bia", SENHA, true).unwrap().id;
    ok(s, "entrar", json!({ "id": bia, "senha": SENHA }));
}

/// Uma peça nova, com o que `mudar` fizer na ficha. Devolve o id.
fn nova(s: &mut Servico, nome: &str, mudar: impl FnOnce(&mut Value)) -> String {
    let mut f = ok(s, "produto_novo", json!({}));
    f["nome"] = json!(nome);
    mudar(&mut f);
    ok(s, "produto_salvar", f)["id"].as_str().unwrap().to_string()
}

fn com_custo(custo: &'static str) -> impl FnOnce(&mut Value) {
    move |f| f["custo"] = json!(custo)
}

fn abrir(s: &mut Servico, id: &str) -> Value {
    ok(s, "produto_abrir", json!({ "id": id }))
}

/// (preço, lucro, protegido) de cada linha gravada, na ordem das tabelas.
type Linha = (i64, Option<i64>, Option<i64>, bool);

fn linhas(s: &mut Servico, id: &str) -> Vec<Linha> {
    precos::gravados(&s.banco_para_teste().conn, id)
        .unwrap()
        .iter()
        .map(|l| (l.tabela, l.preco, l.lucro, l.protegido))
        .collect()
}

fn contar(s: &mut Servico, sql: &str) -> i64 {
    s.banco_para_teste().conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

/// As configurações com o lucro sugerido trocado: `[(tabela, "lucroPadrao" ou "lucroServico", valor)]`.
fn com_lucros(s: &mut Servico, mudar: &[(usize, &str, &str)]) -> Value {
    let mut c = ok(s, "config_ler", json!({}));
    for (tabela, campo, valor) in mudar {
        c["tabelas"][tabela - 1][*campo] = json!(valor);
    }
    c
}

/// Muda os lucros como a tela faz: a prévia, a senha do gerente e a gravação.
fn mudar_lucros(s: &mut Servico, mudar: &[(usize, &str, &str)]) -> Value {
    let mut c = com_lucros(s, mudar);
    let previa = ok(s, "precos_previa", json!({ "acao": "mudar", "tabelas": c["tabelas"] }));
    c["previaPrecos"] = previa["previa"].clone();
    liberar(s, "config_salvar", &c);
    ok(s, "config_salvar", c);
    previa
}

fn historia(s: &mut Servico, id: &str) -> String {
    abrir(s, id)["historico"].to_string()
}

/// A regra do proprietário: mudar o lucro sugerido muda as peças antigas (também as inativas) e as novas. Só não muda
/// a de preço mudado à mão. A de preço na hora da venda, a sem custo, a apagada e a outra tabela ficam como estão.
#[test]
fn a_tabela_muda_as_antigas_e_as_novas_menos_as_mudadas_a_mao() {
    let mut s = loja();
    let segue = nova(&mut s, "Filtro", com_custo("10"));
    let inativa = nova(&mut s, "Correia", com_custo("20"));
    let mut f = abrir(&mut s, &inativa);
    f["ativo"] = json!(false);
    ok(&mut s, "produto_salvar", f);
    let a_mao = nova(&mut s, "Pastilha", |f| {
        f["custo"] = json!("10");
        f["precos"][0]["lucro"] = json!("50");
        f["precos"][0]["preco"] = json!("15");
    });
    let aberta = nova(&mut s, "Serviço de rua", |f| {
        f["custo"] = json!("10");
        f["precoAberto"] = json!(true);
    });
    let sem_custo = nova(&mut s, "Óleo", |f| f["precos"][0]["preco"] = json!("30"));
    let apagada = nova(&mut s, "Vela", com_custo("10"));
    s.banco_para_teste()
        .conn
        .execute("INSERT INTO produto_apagado (produto_id, em, por) VALUES (?1, '', NULL)", [&apagada])
        .unwrap();
    assert_eq!(linhas(&mut s, &segue), [(1, Some(2000), Some(10_000), false)], "a peça nova acompanha a tabela");
    assert_eq!(abrir(&mut s, &segue)["acompanha"], true);
    assert_eq!(abrir(&mut s, &a_mao)["acompanha"], false);
    let protegidas_antes = linhas(&mut s, &a_mao);
    let (aberta_antes, sem_custo_antes, apagada_antes) =
        (linhas(&mut s, &aberta), linhas(&mut s, &sem_custo), linhas(&mut s, &apagada));

    let p = mudar_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    assert_eq!(
        (p["examinadas"].as_i64(), p["pecasComPrecoNovo"].as_i64(), p["precosNovos"].as_i64()),
        (Some(6), Some(2), Some(2)),
        "{p}"
    );
    // O óleo teve o preço escrito à mão: conta como mudado à mão, antes de contar como sem custo.
    assert_eq!(
        (&p["deFora"]["mudadasAMao"], &p["deFora"]["precoAberto"], &p["deFora"]["apagadas"]),
        (&json!(2), &json!(1), &json!(1)),
        "{p}"
    );
    assert_eq!(p["mudancas"][0]["nome"], "Correia", "em ordem de nome: {p}");
    assert_eq!((&p["mudancas"][1]["antes"], &p["mudancas"][1]["depois"]), (&json!("20,00"), &json!("18,00")), "{p}");
    assert_eq!((&p["lucros"][0]["antes"], &p["lucros"][0]["depois"]), (&json!("100"), &json!("80")), "{p}");

    assert_eq!(linhas(&mut s, &segue), [(1, Some(1800), Some(8000), false)]);
    assert_eq!(linhas(&mut s, &inativa), [(1, Some(3600), Some(8000), false)], "a inativa também");
    assert_eq!(linhas(&mut s, &a_mao), protegidas_antes, "a mudada à mão fica como está");
    assert_eq!(protegidas_antes[0], (1, Some(1500), Some(5000), true));
    assert_eq!(linhas(&mut s, &aberta), aberta_antes);
    assert_eq!(linhas(&mut s, &sem_custo), sem_custo_antes);
    assert_eq!(linhas(&mut s, &apagada), apagada_antes);
    let depois = nova(&mut s, "Anel", com_custo("10"));
    assert_eq!(linhas(&mut s, &depois), [(1, Some(1800), Some(8000), false)], "a nova já nasce com a tabela de agora");
    assert!(historia(&mut s, &segue).contains("Preço Revenda: 20,00 → 18,00"), "a história da peça conta");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM auditoria WHERE acao = 'precos.regras'"), 1);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM auditoria WHERE acao = 'precos.tabela'"), 2, "só as que mudaram");
}

/// Sem a prévia, sem a senha do gerente (também com a gerente conectada) ou com a prévia vencida, nada é gravado: nem
/// a regra, nem os preços, nem o resto das configurações.
#[test]
fn mudar_a_tabela_pede_a_previa_e_a_senha_e_nada_muda_sem_elas() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let igual = |s: &mut Servico, o_que: &str| {
        assert_eq!(linhas(s, &p)[0], (1, Some(2000), Some(10_000), false), "{o_que}");
        let c = ok(s, "config_ler", json!({}));
        assert_eq!((&c["tabelas"][0]["lucroPadrao"], &c["telefone"]), (&json!("100"), &json!("")), "{o_que}");
        assert_eq!(contar(s, "SELECT COUNT(*) FROM auditoria WHERE acao LIKE 'precos.%'"), 0, "{o_que}");
    };
    let mut c = com_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    c["telefone"] = json!("(11) 4002-8922");
    let e = recusa(&mut s, "config_salvar", c.clone(), "previaPrecos");
    assert!(e.contains("1 peça que já está no cadastro"), "{e}");
    igual(&mut s, "sem a prévia");
    // A senha sem a prévia não basta.
    liberar(&mut s, "config_salvar", &c);
    recusa(&mut s, "config_salvar", c.clone(), "previaPrecos");

    let previa = ok(&mut s, "precos_previa", json!({ "acao": "mudar", "tabelas": c["tabelas"] }));
    igual(&mut s, "a prévia só lê");
    c["previaPrecos"] = previa["previa"].clone();
    recusa(&mut s, "config_salvar", c.clone(), "precos");
    igual(&mut s, "com a gerente conectada, sem a senha");

    // Outro percentual com a mesma prévia: não é o que foi conferido.
    let mut outro = c.clone();
    outro["tabelas"][0]["lucroPadrao"] = json!("70");
    liberar(&mut s, "config_salvar", &outro);
    recusa(&mut s, "config_salvar", outro, "previaPrecos");
    igual(&mut s, "a prévia de outro percentual");

    // O custo da peça muda entre a prévia e a gravação: a prévia venceu, mesmo com a senha.
    liberar(&mut s, "config_salvar", &c);
    s.banco_para_teste().conn.execute("UPDATE produto SET custo = 1100 WHERE id = ?1", [&p]).unwrap();
    let e = recusa(&mut s, "config_salvar", c.clone(), "previaPrecos");
    assert!(e.contains("Nada foi gravado"), "{e}");
    igual(&mut s, "a prévia vencida");
    s.banco_para_teste().conn.execute("UPDATE produto SET custo = 1000 WHERE id = ?1", [&p]).unwrap();
    // De volta ao que foi conferido, a mesma senha vale, uma vez.
    ok(&mut s, "config_salvar", c);
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(1800), Some(8000), false));
    assert_eq!(ok(&mut s, "config_ler", json!({}))["telefone"], "(11) 4002-8922");
}

/// Mudar o lucro sugerido pede a prévia e a senha também quando nenhum preço gravado muda (a pessoa vê quem ficou de
/// fora). Salvar as configurações sem mudar o lucro continua como sempre: sem prévia e sem senha de novo.
#[test]
fn mudar_o_lucro_pede_a_confirmacao_tambem_quando_nenhum_preco_muda() {
    let mut s = loja();
    let a_mao = nova(&mut s, "Pastilha", |f| f["precos"][0]["preco"] = json!("15"));
    let antes = linhas(&mut s, &a_mao);
    let mut c = ok(&mut s, "config_ler", json!({}));
    c["telefone"] = json!("(11) 4002-8922");
    ok(&mut s, "config_salvar", c);
    let mudar = [(1, "lucroPadrao", "80"), (2, "lucroPadrao", "60")];
    let mut c = com_lucros(&mut s, &mudar);
    let e = recusa(&mut s, "config_salvar", c.clone(), "previaPrecos");
    assert_eq!(e, precos::TEXTO_CONFIRA_ANTES);
    let previa = ok(&mut s, "precos_previa", json!({ "acao": "mudar", "tabelas": c["tabelas"] }));
    assert_eq!(
        (&previa["precisaConfirmar"], &previa["precosNovos"], &previa["deFora"]["mudadasAMao"]),
        (&json!(true), &json!(0), &json!(1)),
        "{previa}"
    );
    c["previaPrecos"] = previa["previa"].clone();
    recusa(&mut s, "config_salvar", c.clone(), "precos");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM auditoria WHERE acao = 'precos.regras'"), 0);
    liberar(&mut s, "config_salvar", &c);
    let c = ok(&mut s, "config_salvar", c);
    assert_eq!((&c["tabelas"][0]["lucroPadrao"], &c["tabelas"][1]["lucroPadrao"]), (&json!("80"), &json!("60")));
    assert_eq!(linhas(&mut s, &a_mao), antes);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM auditoria WHERE acao = 'precos.regras'"), 1);
}

/// Tirar a sugestão não muda nenhum preço. Dar sugestão a uma tabela que não tinha dá preço nela a quem acompanha.
#[test]
fn tirar_a_sugestao_conserva_os_precos_e_por_uma_nova_cria() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let previa = mudar_lucros(&mut s, &[(1, "lucroPadrao", "")]);
    assert_eq!((&previa["precosNovos"], &previa["alcancadas"]), (&json!(0), &json!(0)), "{previa}");
    assert_eq!(linhas(&mut s, &p), [(1, Some(2000), Some(10_000), false)]);
    mudar_lucros(&mut s, &[(3, "lucroPadrao", "33,33")]);
    assert_eq!(linhas(&mut s, &p), [(1, Some(2000), Some(10_000), false), (3, Some(1333), Some(3333), false)]);
    // O mesmo preço arredondado por outro percentual: o lucro gravado passa a ser o da tabela.
    let previa = mudar_lucros(&mut s, &[(3, "lucroPadrao", "33,31")]);
    assert_eq!((&previa["precosNovos"], &previa["alcancadas"]), (&json!(0), &json!(1)), "{previa}");
    assert_eq!(linhas(&mut s, &p)[1], (3, Some(1333), Some(3331), false));
}

/// Peça e serviço têm cada um o seu lucro sugerido: mudar um não mexe no outro.
#[test]
fn o_lucro_do_servico_so_vale_para_servicos() {
    let mut s = loja();
    let peca = nova(&mut s, "Filtro", com_custo("10"));
    let servico = nova(&mut s, "Alinhamento", |f| {
        f["tipo"] = json!("servico");
        f["custo"] = json!("40");
        f["precos"][0]["lucro"] = json!("");
        f["precos"][0]["preco"] = json!("");
        f["precoAberto"] = json!(true);
    });
    // De preço aberto: fica de fora. Sem isso, o serviço que acompanha recebe o preço da tabela dele.
    let mut f = abrir(&mut s, &servico);
    assert_eq!(f["acompanha"], true);
    let p = ok(
        &mut s,
        "precos_previa",
        json!({ "acao": "mudar", "tabelas": [
        { "numero": 1, "nome": "Revenda", "lucroPadrao": "100", "lucroServico": "50" }] }),
    );
    assert_eq!((&p["examinadas"], &p["deFora"]["precoAberto"], &p["precosNovos"]), (&json!(1), &json!(1), &json!(0)));
    f["precoAberto"] = json!(false);
    s.banco_para_teste().conn.execute("UPDATE produto SET preco_aberto = 0 WHERE id = ?1", [&servico]).unwrap();
    mudar_lucros(&mut s, &[(1, "lucroServico", "50")]);
    assert_eq!(linhas(&mut s, &servico), [(1, Some(6000), Some(5000), false)]);
    assert_eq!(linhas(&mut s, &peca), [(1, Some(2000), Some(10_000), false)], "a peça não muda");
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    assert_eq!(linhas(&mut s, &servico), [(1, Some(6000), Some(5000), false)], "nem o serviço com o lucro das peças");
    assert_eq!(linhas(&mut s, &peca), [(1, Some(1800), Some(8000), false)]);
    // A tela que não conhece a coluna do serviço não a apaga.
    let mut c = ok(&mut s, "config_ler", json!({}));
    c["tabelas"][0].as_object_mut().unwrap().remove("lucroServico");
    ok(&mut s, "config_salvar", c);
    assert_eq!(ok(&mut s, "config_ler", json!({}))["tabelas"][0]["lucroServico"], "50");
}

/// Digitar um preço numa tabela protege as cinco linhas e só muda a digitada: mudar só a Tabela 2 mantém a Revenda a
/// R$ 15,00 com 50%. Depois disso, as tabelas não mexem em nenhuma.
#[test]
fn mudar_uma_tabela_a_mao_protege_as_cinco_e_so_muda_ela() {
    let mut s = loja();
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "50")]);
    let p = nova(&mut s, "Filtro", com_custo("10"));
    assert_eq!(linhas(&mut s, &p), [(1, Some(1500), Some(5000), false)]);
    let mut f = abrir(&mut s, &p);
    f["precos"][1]["preco"] = json!("13,33");
    f["precos"][1]["digitado"] = json!("preco");
    let f = ok(&mut s, "produto_salvar", f);
    assert_eq!(f["acompanha"], false);
    let esperado = [
        (1, Some(1500), Some(5000), true),
        (2, Some(1333), Some(3330), true),
        (3, None, None, true),
        (4, None, None, true),
        (5, None, None, true),
    ];
    assert_eq!(linhas(&mut s, &p), esperado);
    assert_eq!((&f["precos"][2]["preco"], &f["precos"][2]["lucro"]), (&json!(""), &json!("")), "vazio, nunca zero");
    assert!(historia(&mut s, &p).contains("Acompanhar tabela principal: sim → não"));
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "90"), (2, "lucroPadrao", "10"), (3, "lucroPadrao", "10")]);
    assert_eq!(linhas(&mut s, &p), esperado, "nem as linhas vazias recebem preço");
}

/// Digitar o lucro guarda o percentual escrito (33,33% continua 33,33%, não 33,30%) e calcula o preço uma vez.
#[test]
fn o_lucro_digitado_fica_como_foi_escrito() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["lucro"] = json!("33,33");
    f["precos"][0]["preco"] = json!("13,33");
    // Uma tela que não diz o que foi digitado (a de hoje): o núcleo vê pela diferença.
    ok(&mut s, "produto_salvar", f);
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(1333), Some(3333), true));
    // Só o percentual muda e o preço arredondado é o mesmo: grava, e a história conta.
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["lucro"] = json!("33,31");
    f["precos"][0]["digitado"] = json!("lucro");
    ok(&mut s, "produto_salvar", f);
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(1333), Some(3331), true));
    assert!(historia(&mut s, &p).contains("Lucro Revenda: 33,33% → 33,31%"));
    // O lucro e o preço da ficha não combinam: nada é gravado, e a pessoa confere.
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["lucro"] = json!("90");
    f["precos"][0]["digitado"] = json!("lucro");
    recusa(&mut s, "produto_salvar", f, "lucro1");
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(1333), Some(3331), true));
}

/// Escrever o mesmo valor de novo também protege. Mudar só a proteção pede o gerente; salvar outra coisa da peça, não.
#[test]
fn repetir_o_valor_protege_e_mudar_so_a_protecao_pede_o_gerente() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let q = nova(&mut s, "Correia", com_custo("10"));
    entrar_bia(&mut s);
    let mut f = abrir(&mut s, &p);
    f["local"] = json!("Prateleira 3");
    ok(&mut s, "produto_salvar", f);
    assert_eq!(linhas(&mut s, &p), [(1, Some(2000), Some(10_000), false)], "outra coisa da peça não protege");
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["digitado"] = json!("preco");
    recusa(&mut s, "produto_salvar", f.clone(), "precos");
    let mut g = abrir(&mut s, &q);
    g["acompanha"] = json!(false);
    recusa(&mut s, "produto_salvar", g.clone(), "precos");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_preco WHERE protegido = 1"), 0);
    for (id, dados) in [(&p, f), (&q, g)] {
        liberar(&mut s, "produto_salvar", &dados);
        ok(&mut s, "produto_salvar", dados);
        let l = linhas(&mut s, id);
        assert_eq!(l.len(), 5);
        assert!(l.iter().all(|l| l.3), "as cinco protegidas: {l:?}");
        assert_eq!(l[0], (1, Some(2000), Some(10_000), true), "os valores ficam");
        assert!(l[1..].iter().all(|l| l.1.is_none() && l.2.is_none()), "{l:?}");
        // Já protegida: o caixa salva outra coisa sem senha, e nada muda nos preços.
        let mut f = abrir(&mut s, id);
        f["local"] = json!("Prateleira 4");
        ok(&mut s, "produto_salvar", f);
        assert_eq!(linhas(&mut s, id), l);
    }
}

/// Voltar a acompanhar: só com a prévia e a senha, por comando próprio. As marcas saem, a geração sobe nas cinco
/// linhas e os preços das tabelas com sugestão entram; o resto da ficha não é gravado.
#[test]
fn religar_volta_a_seguir_a_tabela_com_previa_e_senha() {
    let mut s = loja();
    mudar_lucros(&mut s, &[(2, "lucroPadrao", "60")]);
    let p = nova(&mut s, "Filtro", |f| {
        f["custo"] = json!("10");
        f["precos"][0]["lucro"] = json!("50");
        f["precos"][0]["preco"] = json!("15");
        f["precos"][3]["preco"] = json!("12");
    });
    let gravado = linhas(&mut s, &p);
    let mut f = abrir(&mut s, &p);
    f["acompanha"] = json!(true);
    let e = recusa(&mut s, "produto_salvar", f, "acompanha");
    assert!(e.contains("confira antes"), "{e}");
    let pedido = json!({ "acao": "acompanhar", "produtoId": p });
    let previa = ok(&mut s, "precos_previa", pedido.clone());
    assert_eq!((&previa["precosNovos"], &previa["mudancas"][0]["depois"]), (&json!(1), &json!("20,00")), "{previa}");
    recusa(&mut s, "precos_aplicar", pedido.clone(), "previaPrecos");
    let mut com = pedido.clone();
    com["previa"] = previa["previa"].clone();
    recusa(&mut s, "precos_aplicar", com.clone(), "precos");
    assert_eq!(linhas(&mut s, &p), gravado);
    liberar(&mut s, "precos_aplicar", &com);
    ok(&mut s, "precos_aplicar", com.clone());
    assert_eq!(
        linhas(&mut s, &p),
        [
            (1, Some(2000), Some(10_000), false),
            (2, Some(1600), Some(6000), false),
            (3, None, None, false),
            (4, Some(1200), Some(2000), false),
            (5, None, None, false),
        ]
    );
    let geracoes = "SELECT COUNT(*) FROM produto_preco WHERE geracao = 1";
    assert_eq!(contar(&mut s, geracoes), 5);
    assert_eq!(abrir(&mut s, &p)["acompanha"], true);
    assert!(historia(&mut s, &p).contains("Acompanhar tabela principal: não → sim"));
    // Já acompanha: o pedido repetido não grava de novo.
    recusa(&mut s, "precos_aplicar", com, "acompanha");
    assert_eq!(contar(&mut s, geracoes), 5);
    // Protegida e religada outra vez: a geração sobe de novo; a edição no meio não mexe nela.
    let mut f = abrir(&mut s, &p);
    f["acompanha"] = json!(false);
    ok(&mut s, "produto_salvar", f);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_preco WHERE geracao = 1 AND protegido = 1"), 5);
    let previa = ok(&mut s, "precos_previa", pedido.clone());
    assert_eq!((&previa["precosNovos"], &previa["precisaConfirmar"]), (&json!(0), &json!(true)), "{previa}");
    let mut com = pedido;
    com["previa"] = previa["previa"].clone();
    liberar(&mut s, "precos_aplicar", &com);
    ok(&mut s, "precos_aplicar", com);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_preco WHERE geracao = 2 AND protegido = 0"), 5);
}

/// "Reaplicar a tabela": quem acompanha volta ao lucro da tabela depois de uma compra sem atualizar os preços.
#[test]
fn reaplicar_a_tabela_alinha_quem_acompanha() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let a_mao = nova(&mut s, "Pastilha", |f| {
        f["custo"] = json!("10");
        f["precos"][0]["preco"] = json!("15");
    });
    s.banco_para_teste().conn.execute("UPDATE produto SET custo = 1200", []).unwrap();
    precos::manter_com_custo_novo(&s.banco_para_teste().conn, &p, 1200).unwrap();
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(2000), Some(6667), false), "a compra manteve o preço; a peça acompanha");
    let antes = linhas(&mut s, &a_mao);
    let mut pedido = json!({ "acao": "reaplicar", "tabela": 1, "servico": false });
    let previa = ok(&mut s, "precos_previa", pedido.clone());
    assert_eq!((&previa["precosNovos"], &previa["deFora"]["mudadasAMao"]), (&json!(1), &json!(1)), "{previa}");
    pedido["previa"] = previa["previa"].clone();
    liberar(&mut s, "precos_aplicar", &pedido);
    ok(&mut s, "precos_aplicar", pedido);
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(2400), Some(10_000), false));
    assert_eq!(linhas(&mut s, &a_mao), antes);
    let r = chamar(&mut s, "precos_previa", json!({ "acao": "reaplicar", "tabela": 2, "servico": false }));
    assert!(r["erro"].as_str().unwrap().contains("não tem lucro sugerido"), "{r}");
}

/// Os preços mudaram com a ficha aberta: o que mexe em preço é recusado (nada se grava por cima do que a pessoa não
/// viu); o que não mexe é salvo, e os preços de agora ficam.
#[test]
fn a_ficha_aberta_antes_nao_grava_por_cima_dos_precos_de_agora() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let velha = abrir(&mut s, &p);
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    for (o_que, mudar) in [
        ("o preço digitado", json!({ "digitado": "preco", "preco": "25" })),
        ("o mesmo preço de antes, sem dizer o que digitou", json!({})),
    ] {
        let mut f = velha.clone();
        for (k, v) in mudar.as_object().unwrap() {
            f["precos"][0][k] = v.clone();
        }
        let e = recusa(&mut s, "produto_salvar", f, "estadoPrecos");
        assert!(e.contains("mudaram enquanto a ficha estava aberta"), "{o_que}: {e}");
    }
    let mut f = velha.clone();
    f["custo"] = json!("11");
    recusa(&mut s, "produto_salvar", f, "estadoPrecos");
    let mut f = velha;
    f["local"] = json!("Prateleira 9");
    for i in 0..5 {
        f["precos"][i]["digitado"] = json!("");
    }
    let f = ok(&mut s, "produto_salvar", f);
    assert_eq!((&f["local"], &f["precos"][0]["preco"]), (&json!("Prateleira 9"), &json!("18,00")));
    assert_eq!(linhas(&mut s, &p), [(1, Some(1800), Some(8000), false)]);
}

/// Mudar o custo na ficha não é digitar o preço: quem acompanha continua acompanhando, com o preço do lucro; a
/// protegida continua protegida.
#[test]
fn mudar_o_custo_refaz_o_preco_e_nao_protege() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let a_mao = nova(&mut s, "Pastilha", |f| {
        f["custo"] = json!("10");
        f["precos"][0]["lucro"] = json!("50");
        f["precos"][0]["preco"] = json!("15");
    });
    for (id, preco, lucro, protegido) in [(&p, 2400, 10_000, false), (&a_mao, 1800, 5000, true)] {
        let mut f = abrir(&mut s, id);
        f["custo"] = json!("12");
        // Como a tela de hoje manda: o preço refeito, sem dizer que ninguém digitou.
        f["precos"][0]["preco"] = json!(crate::numeros::escrever_dinheiro(preco));
        ok(&mut s, "produto_salvar", f);
        assert_eq!(linhas(&mut s, id)[0], (1, Some(preco), Some(lucro), protegido));
    }
    // Uma linha que a tela diz que ninguém tocou, com um preço que não é o do custo novo: a pessoa confere.
    let mut f = abrir(&mut s, &p);
    f["custo"] = json!("13");
    f["precos"][0]["digitado"] = json!("");
    recusa(&mut s, "produto_salvar", f, "preco1");
}

/// Uma tela que não diz o que foi digitado, num serviço novo: a tabela que só tem o lucro sugerido de serviço veio em
/// branco (a ficha nova vem preenchida com o das peças), então ninguém apagou nada, e o serviço acompanha as tabelas.
/// Apagar na peça o lucro que veio preenchido continua contando como mudado à mão.
#[test]
fn so_apaga_o_lucro_sugerido_quem_o_recebeu_preenchido() {
    let mut s = loja();
    mudar_lucros(&mut s, &[(2, "lucroServico", "40"), (3, "lucroPadrao", "60")]);
    let servico = nova(&mut s, "Troca de óleo", |f| {
        f["tipo"] = json!("servico");
        f["custo"] = json!("10");
    });
    let l = linhas(&mut s, &servico);
    assert!(l.iter().all(|l| !l.3), "nada foi digitado no serviço: {l:?}");
    let peca = nova(&mut s, "Filtro", |f| {
        f["custo"] = json!("10");
        f["precos"][2]["lucro"] = json!("");
    });
    let l = linhas(&mut s, &peca);
    assert!(l.len() == 5 && l.iter().all(|l| l.3), "apagou o da Tabela 3: {l:?}");
}

/// O lucro sugerido dos serviços, escrito numa peça, é um lucro escrito à mão: a tabela das peças não mexe mais nela.
#[test]
fn o_lucro_sugerido_do_servico_escrito_numa_peca_e_a_mao() {
    let mut s = loja();
    mudar_lucros(&mut s, &[(1, "lucroServico", "50")]);
    let com_lucro_50 = |tipo: &'static str| {
        move |f: &mut Value| {
            f["tipo"] = json!(tipo);
            f["custo"] = json!("10");
            f["precos"][0]["lucro"] = json!("50");
            f["precos"][0]["preco"] = json!("15");
        }
    };
    let peca = nova(&mut s, "Filtro", com_lucro_50("produto"));
    let servico = nova(&mut s, "Troca de óleo", com_lucro_50("servico"));
    assert_eq!(linhas(&mut s, &peca)[0], (1, Some(1500), Some(5000), true));
    assert_eq!(linhas(&mut s, &servico)[0], (1, Some(1500), Some(5000), false));
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    assert_eq!(linhas(&mut s, &peca)[0].1, Some(1500), "o preço escrito à mão fica");
}

/// D-09: quem não vê custos não recebe lucro (gravado ou sugerido), nem na ficha, nem na história, nem na prévia, e a
/// referência da ficha não leva um resumo deles.
#[test]
fn quem_nao_ve_custos_continua_sem_ver_lucros() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let mut f = abrir(&mut s, &p);
    let da_gerente = f["estadoPrecos"].clone();
    assert_eq!(
        (&f["precos"][0]["lucroSugerido"], &f["precos"][0]["lucroSugeridoServico"]),
        (&json!("100"), &json!(""))
    );
    f["precos"][0]["lucro"] = json!("33,33");
    f["precos"][0]["preco"] = json!("13,33");
    ok(&mut s, "produto_salvar", f);
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["lucro"] = json!("33,31");
    ok(&mut s, "produto_salvar", f);
    entrar_bia(&mut s);
    let f = abrir(&mut s, &p);
    for l in f["precos"].as_array().unwrap() {
        assert_eq!(
            (&l["lucro"], &l["lucroSugerido"], &l["lucroSugeridoServico"]),
            (&json!(""), &json!(""), &json!(""))
        );
    }
    assert!(!f["historico"].to_string().contains("Lucro"), "{}", f["historico"]);
    assert_eq!((&f["custo"], &f["acompanha"]), (&json!(""), &json!(false)));
    let referencia = f["estadoPrecos"].as_str().unwrap();
    assert!(!referencia.is_empty() && referencia != da_gerente);
    s.banco_para_teste().conn.execute("UPDATE produto SET custo = 1234 WHERE id = ?1", [&p]).unwrap();
    assert_eq!(abrir(&mut s, &p)["estadoPrecos"], referencia, "a referência do caixa não depende do custo");
    for l in ok(&mut s, "config_ler", json!({}))["tabelas"].as_array().unwrap() {
        assert_eq!((&l["lucroPadrao"], &l["lucroServico"]), (&json!(""), &json!("")));
    }
    let sugerido = ok(&mut s, "produto_novo", json!({}))["precos"].to_string();
    assert!(!sugerido.contains("100"), "{sugerido}");
    recusa(&mut s, "precos_previa", json!({ "acao": "reaplicar", "tabela": 1 }), "gerente");
    let aplicar = json!({ "acao": "reaplicar", "tabela": 1, "previa": "x" });
    recusa(&mut s, "precos_aplicar", aplicar.clone(), "precos");
    liberar(&mut s, "precos_aplicar", &aplicar);
    recusa(&mut s, "precos_aplicar", aplicar, "gerente");
    // O caixa diz que digitou um lucro que ele não vê: não vale, e nada muda.
    let antes = linhas(&mut s, &p);
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["lucro"] = json!("900");
    f["precos"][0]["digitado"] = json!("lucro");
    f["local"] = json!("Balcão");
    ok(&mut s, "produto_salvar", f);
    assert_eq!(linhas(&mut s, &p), antes);
}

/// Mais um tamanho ou cor: copia os preços e se acompanha as tabelas. A venda de uma tabela sem preço usa o de sempre.
#[test]
fn a_variacao_copia_a_protecao_e_a_venda_usa_o_preco_de_sempre() {
    let mut s = loja();
    let segue = nova(&mut s, "Camiseta", com_custo("10"));
    // Acompanha com outro lucro (uma compra manteve o preço): a cópia também acompanha.
    s.banco_para_teste().conn.execute("UPDATE produto SET custo = 1200", []).unwrap();
    precos::manter_com_custo_novo(&s.banco_para_teste().conn, &segue, 1200).unwrap();
    let a_mao = nova(&mut s, "Boné", |f| {
        f["custo"] = json!("10");
        f["precos"][0]["preco"] = json!("15");
        f["precos"][1]["preco"] = json!("14");
    });
    for id in [&segue, &a_mao] {
        let v = ok(&mut s, "produto_variacao_criar", json!({ "id": id, "atual": "P", "nova": "M" }));
        let base = linhas(&mut s, id);
        let mut copia = linhas(&mut s, v["id"].as_str().unwrap());
        // Uma linha a mais, vazia e sem proteção, é o mesmo que não ter a linha.
        copia.retain(|l| base.iter().any(|b| b.0 == l.0) || (l.1, l.2, l.3) != (None, None, false));
        assert_eq!(copia, base);
        assert_eq!(v["acompanha"], json!(!base[0].3));
    }
    let venda = |s: &mut Servico, tabela: i64| {
        let c =
            ok(s, "venda_calcular", json!({ "tabela": tabela, "itens": [{ "produtoId": a_mao, "quantidade": "1" }] }));
        c["itens"][0]["preco"].as_str().unwrap().to_string()
    };
    assert_eq!((venda(&mut s, 2), venda(&mut s, 4)), ("14,00".to_string(), "15,00".to_string()));
}

/// A peça que vem de uma nota não teve preço digitado: nasce com o lucro sugerido e acompanha as tabelas. Se a pessoa muda
/// o preço antes de gravar, aí sim fica protegida. Com a Revenda sem sugestão, ela fica sem preço de revenda (nenhum
/// percentual é inventado), com o preço na hora da venda, e as outras tabelas dão o delas.
#[test]
fn a_peca_da_nota_acompanha_as_tabelas() {
    let mut s = loja();
    mudar_lucros(&mut s, &[(2, "lucroPadrao", "60")]);
    let da_nota = |s: &mut Servico, nome: &str, preco: &str| {
        let b = s.banco_para_teste();
        let mut f = produtos::ficha_nova(&b.conn).unwrap();
        f.nome = nome.into();
        produtos::custo_da_nota(&mut f, 1000);
        f.precos[0].preco = preco.into();
        let quem: String = b.conn.query_row("SELECT id FROM usuario", [], |l| l.get(0)).unwrap();
        produtos::salvar(&b.conn, "disp", &quem, &f).unwrap()
    };
    let p = da_nota(&mut s, "Filtro", "");
    assert_eq!(linhas(&mut s, &p), [(1, Some(2000), Some(10_000), false), (2, Some(1600), Some(6000), false)]);
    let a_mao = da_nota(&mut s, "Pastilha", "15,00");
    assert_eq!(linhas(&mut s, &a_mao)[..2], [(1, Some(1500), Some(5000), true), (2, Some(1600), Some(6000), true)]);
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(1800), Some(8000), false));
    assert_eq!(linhas(&mut s, &a_mao)[0], (1, Some(1500), Some(5000), true));

    mudar_lucros(&mut s, &[(1, "lucroPadrao", "")]);
    let sem_sugestao = da_nota(&mut s, "Vela", "");
    assert_eq!(linhas(&mut s, &sem_sugestao), [(2, Some(1600), Some(6000), false)]);
    let f = abrir(&mut s, &sem_sugestao);
    assert_eq!(
        (&f["precoAberto"], &f["precos"][0]["preco"], &f["acompanha"]),
        (&json!(true), &json!(""), &json!(true))
    );
    let f = abrir(&mut s, &p);
    assert_eq!((&f["precoAberto"], &f["precos"][0]["preco"]), (&json!(false), &json!("18,00")), "a que já tinha fica");
}

/// Escrever o mesmo lucro de novo, com o mesmo custo, não refaz a conta: o lucro gravado tem duas casas, e um preço
/// escrito à mão mudaria em centavos (62% de 1.234,56 dá 1.999,99, e não os 2.000,00 dela). Outro lucro, ou outro custo,
/// faz a conta. O lucro de uma tabela ainda sem preço também.
#[test]
fn repetir_o_mesmo_lucro_nao_muda_o_preco_em_centavos() {
    let mut s = loja();
    let p = nova(&mut s, "Turbina", |f| {
        f["custo"] = json!("1.234,56");
        f["precos"][0]["preco"] = json!("2.000,00");
    });
    let digitar_lucro = |s: &mut Servico, custo: &str, lucro: &str, preco: &str| {
        let mut f = abrir(s, &p);
        f["custo"] = json!(custo);
        f["precos"][0]["lucro"] = json!(lucro);
        f["precos"][0]["preco"] = json!(preco);
        f["precos"][0]["digitado"] = json!("lucro");
        liberar(s, "produto_salvar", &f);
        ok(s, "produto_salvar", f);
        linhas(s, &p)[0]
    };
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(200_000), Some(6_200), true));
    for preco in ["2.000,00", ""] {
        assert_eq!(digitar_lucro(&mut s, "1.234,56", "62", preco), (1, Some(200_000), Some(6_200), true), "{preco:?}");
    }
    assert_eq!(digitar_lucro(&mut s, "1.234,56", "63", ""), (1, Some(201_233), Some(6_300), true));
    assert_eq!(digitar_lucro(&mut s, "1.000,00", "63", ""), (1, Some(163_000), Some(6_300), true));
    s.banco_para_teste().conn.execute("UPDATE produto_preco SET preco = NULL WHERE tabela = 1", []).unwrap();
    assert_eq!(digitar_lucro(&mut s, "1.000,00", "63", ""), (1, Some(163_000), Some(6_300), true), "ainda sem preço");
}

/// Passou do prazo: erro com a saída ("uma tabela por vez"), e a transação volta inteira.
#[test]
fn passar_do_prazo_nao_grava_nada() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let antes = linhas(&mut s, &p);
    let entrada =
        |numero: i64, lucro: &str| config::TabelaEntrada { numero, lucro_padrao: lucro.into(), ..Default::default() };
    let conn = &mut s.banco_para_teste().conn;
    let duas = config::mudancas_nos_lucros(conn, &[entrada(1, "80"), entrada(2, "70")]).unwrap();
    let plano = precos::Plano::mudar(conn, duas).unwrap();
    let ha_pouco = Instant::now() - Duration::from_millis(50);
    let tx = conn.transaction().unwrap();
    let e = plano.gravar(&tx, "disp", "u", ha_pouco, Duration::from_millis(1)).unwrap_err();
    drop(tx);
    assert_eq!((e.nome_do_campo(), e.to_string().contains("uma tabela por vez")), (Some("previaPrecos"), true), "{e}");
    assert_eq!(linhas(&mut s, &p), antes);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM auditoria WHERE acao LIKE 'precos.%'"), 0);
}

/// Medida (rodar à parte, com `--ignored`): 10 mil peças nas 5 tabelas, 50 mil preços confirmados em até 5 s. O tempo
/// é o do programa que vai para a loja: medir com a compilação otimizada (`CARGO_PROFILE_TEST_OPT_LEVEL=2` e
/// `CARGO_PROFILE_DEV_OPT_LEVEL=2`); na de depuração a conta passa um pouco do prazo.
#[test]
#[ignore = "medida de tempo: rodar à parte, com a compilação otimizada"]
fn medir_50_mil_precos() {
    let mut s = loja();
    s.banco_para_teste()
        .conn
        .execute_batch(
            "BEGIN;
             WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10000)
             INSERT INTO produto (id, codigo, nome, custo, criado_em, atualizado_em, dispositivo)
             SELECT printf('p%05d', i), 'c' || i, 'Peça ' || i, 1000 + i, '', '', 'disp' FROM n;
             INSERT INTO produto_preco (produto_id, tabela, preco, lucro)
             SELECT p.id, t.numero, p.custo * 2, 10000 FROM produto p, tabela_preco t;
             COMMIT;",
        )
        .unwrap();
    let mudar: Vec<(usize, &str, &str)> = (1..=5).map(|t| (t, "lucroPadrao", "80")).collect();
    let mut c = com_lucros(&mut s, &mudar);
    let t0 = Instant::now();
    let previa = ok(&mut s, "precos_previa", json!({ "acao": "mudar", "tabelas": c["tabelas"] }));
    let da_previa = t0.elapsed();
    assert_eq!(previa["precosNovos"], 50_000);
    c["previaPrecos"] = previa["previa"].clone();
    liberar(&mut s, "config_salvar", &c);
    let t0 = Instant::now();
    let r = chamar(&mut s, "config_salvar", c);
    let da_gravacao = t0.elapsed();
    eprintln!("50 mil preços: prévia {da_previa:?}, gravação {da_gravacao:?}");
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_preco WHERE lucro = 8000"), 50_000);
    assert!(da_gravacao <= precos::PRAZO, "{da_gravacao:?}");
}
