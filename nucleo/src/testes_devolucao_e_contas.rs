//! A devolução que chega pela metade de outro computador, junto com o uso das contas (o operador que passa 180 dias sem
//! entrar em nenhum computador): as linhas do uso viajam no mesmo envio e não se prendem à devolução, e a pessoa pode sair da
//! loja com a devolução dela ainda a caminho. (Do revisor da junção das duas regras.)

use std::collections::BTreeSet;

use serde_json::{json, Value};

use crate::banco::Banco;
use crate::cadastros::sem_uso::HOJE_DE_TESTE;
use crate::sync::Alteracao;
use crate::troca::protocolo4::guardado;
use crate::troca::sync::apoio_beta::aprovacao_com_senha;
use crate::{config, usuarios, Servico};

const ANA: &str = "balcao-azul-2026";
const CAIXA: &str = "caixa-1111";
const CHEGANDO: &str = "Há uma devolução desta venda chegando";
const COM_O_GERENTE: &str = "Uma devolução desta venda, feita em outro computador, ainda não entrou inteira aqui.";
/// O nome do aviso das duas devoluções em Diferenças entre caixas.
const DE_NOVO: &str = "Devolução que pode ter sido feita duas vezes";

/// O dia `n` depois do dia em que a loja destes testes nasceu (hoje).
fn dia(n: i64) -> String {
    thread_local!(static ZERO: time::Date = crate::tempo::ler_iso(
        &Banco::em_memoria().unwrap().conn.query_row("SELECT date('now', 'localtime')", [], |l| l.get::<_, String>(0)).unwrap(),
    ).unwrap());
    crate::tempo::iso(ZERO.with(|z| *z) + time::Duration::days(n))
}

fn no_dia(n: i64) {
    HOJE_DE_TESTE.with(|h| *h.borrow_mut() = Some(dia(n)));
}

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

/// O texto da recusa.
#[track_caller]
fn erro(s: &mut Servico, comando: &str, dados: Value) -> String {
    let r = chamar(s, comando, dados);
    assert_eq!(r["ok"], false, "{comando}: {r}");
    r["erro"].as_str().unwrap_or_default().to_string()
}

fn entrar(s: &mut Servico, id: &str, senha: &str) {
    ok(s, "entrar", json!({ "id": id, "senha": senha }));
}

fn operador(s: &mut Servico, nome: &str) -> String {
    let d = json!({ "nome": nome, "senha": CAIXA, "senha2": CAIXA, "ativo": true });
    ok(s, "usuario_salvar", d)["id"].as_str().unwrap().to_string()
}

/// O que o temporizador da tela faz de cinco em cinco minutos.
fn passa_o_tempo(s: &mut Servico) {
    ok(s, "backup_automatico", json!({}));
}

/// Outro computador da loja, com os dados de `s` e a identidade dele, sem ninguém dentro.
fn computador(s: &mut Servico) -> Servico {
    let mut b = Banco::em_memoria().unwrap();
    let copia = rusqlite::backup::Backup::new(&s.banco_para_teste().conn, &mut b.conn).unwrap();
    copia.run_to_completion(1000, std::time::Duration::ZERO, None).unwrap();
    drop(copia);
    config::gravar(&b.conn, "dispositivo_id", &b.dispositivo).unwrap();
    let mut outro = Servico::em_memoria().unwrap();
    *outro.banco_para_teste() = b;
    outro
}

fn ativo(s: &mut Servico, id: &str) -> bool {
    usuarios::buscar(&s.banco_para_teste().conn, id).unwrap().ativo
}

/// Quem a tela de entrada mostra.
fn entram(s: &mut Servico) -> Vec<String> {
    let lista = ok(s, "usuarios_entrada", json!({}));
    lista.as_array().unwrap().iter().map(|u| u["nome"].as_str().unwrap().to_string()).collect()
}

/// O gerente diz que a pessoa continua na loja.
fn manter(s: &mut Servico, id: &str) {
    ok(s, "aviso_resolver", json!({ "id": format!("conta_parada.{id}"), "alvo": "" }));
}

/// O outro computador, na lista dos que são da loja.
fn conhece(s: &mut Servico, dispositivo: &str) {
    let sql = "INSERT OR IGNORE INTO sync_par (dispositivo, nome) VALUES (?1, 'Caixa 1')";
    s.banco_para_teste().conn.execute(sql, [dispositivo]).unwrap();
}

/// No dia `n`, a troca com o `dispositivo`. `completa`: ele entregou tudo o que tinha.
fn trocou_com(s: &mut Servico, dispositivo: &str, n: i64, completa: bool) {
    let sql = "UPDATE sync_par SET sincronizado_em = ?2, completo_em = CASE WHEN ?3 THEN ?2 ELSE completo_em END,
                      relogio_ms = 0 WHERE dispositivo = ?1";
    let quando = format!("{}T15:00:00Z", dia(n));
    let conn = &s.banco_para_teste().conn;
    assert_eq!(conn.execute(sql, rusqlite::params![dispositivo, quando, completa]).unwrap(), 1);
}

/// Um terceiro computador, aprovado de verdade pela Ana.
fn aprovar_vizinho(s: &mut Servico, ana: &str) {
    let b = s.banco_para_teste();
    let a = aprovacao_com_senha(b, ana, ANA, [7; 32], "vizinho", "Caixa");
    assert!(guardado::guardar_aprovacao(&b.conn, &a).unwrap());
    b.conn.execute("INSERT INTO sync_par (dispositivo, nome) VALUES ('vizinho', 'Caixa')", []).unwrap();
}

fn um(s: &mut Servico, sql: &str) -> i64 {
    s.banco_para_teste().conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

fn ultima(s: &mut Servico) -> i64 {
    um(s, "SELECT COALESCE(MAX(seq), 0) FROM alteracao")
}

fn registro(s: &mut Servico, mut desde: i64) -> Vec<Alteracao> {
    let mut tudo = Vec::new();
    loop {
        let (lista, mais) = crate::sync::alteracoes_desde(&s.banco_para_teste().conn, desde, 500).unwrap();
        desde = lista.last().map_or(desde, |a| a.seq);
        tudo.extend(lista);
        if !mais {
            return tudo;
        }
    }
}

fn aplicar(s: &mut Servico, lista: &[Alteracao]) {
    let conn = &mut s.banco_para_teste().conn;
    for lote in lista.chunks(200) {
        crate::sync::aplicar(conn, lote).unwrap();
    }
    crate::sync::verificar_depois(conn).unwrap();
}

/// As linhas de `conta_uso` guardadas.
fn usos(s: &mut Servico) -> BTreeSet<String> {
    let mut st = s
        .banco_para_teste()
        .conn
        .prepare("SELECT usuario_id || '|' || tipo || '|' || dia || '|' || conhecido FROM conta_uso")
        .unwrap();
    st.query_map([], |l| l.get(0)).unwrap().map(|x| x.unwrap()).collect()
}

/// As linhas de `conta_uso` que vão num envio.
fn usos_do_envio(envio: &[Alteracao]) -> BTreeSet<String> {
    envio
        .iter()
        .filter(|a| a.tabela == "conta_uso")
        .map(|a| {
            let d: Value = serde_json::from_str(a.dados.as_deref().unwrap()).unwrap();
            let t = |c: &str| d[c].as_str().unwrap_or("").to_string();
            format!("{}|{}|{}|{}", t("usuario_id"), t("tipo"), t("dia"), t("conhecido"))
        })
        .collect()
}

struct Cena {
    a: Servico,
    ana: String,
    bia: String,
    caio: String,
    venda: String,
    /// O computador B como estava antes de qualquer coisa do envio.
    base: Servico,
    desde: i64,
}

fn cena(n: usize) -> Cena {
    montar_cena(n, false)
}

fn montar_cena(n: usize, comissao: bool) -> Cena {
    no_dia(0);
    let mut a = Servico::em_memoria().unwrap();
    let d = json!({ "loja": "Loja Teste", "caixa": "Caixa 1", "nome": "Ana", "senha": ANA, "senha2": ANA });
    let ana = ok(&mut a, "configurar_inicio", d)["usuario"]["id"].as_str().unwrap().to_string();
    let bia = operador(&mut a, "Bia");
    let caio = operador(&mut a, "Caio");
    if comissao {
        usuarios::definir_comissao(&a.banco_para_teste().conn, &ana, "5").unwrap();
    }
    let mut itens = Vec::new();
    for i in 0..n {
        let d = json!({ "nome": format!("Peça de teste {i}"), "unidade": "UN", "custo": "20", "ativo": true,
                        "precos": [{ "tabela": 1, "lucro": "", "preco": "30,00" }], "estoqueInicial": "5" });
        let p = ok(&mut a, "produto_salvar", d)["id"].as_str().unwrap().to_string();
        itens.push(json!({ "produtoId": p, "quantidade": "2" }));
    }
    ok(&mut a, "caixa_abrir", json!({ "valor": "90000" }));
    let v = json!({ "trabalhoId": "", "itens": itens, "tabela": 1,
                    "pagamentos": [{ "forma": "dinheiro", "valor": (60 * n).to_string() }] });
    let venda = ok(&mut a, "venda_concluir", v)["id"].as_str().unwrap().to_string();
    let base = computador(&mut a);
    let desde = ultima(&mut a);
    Cena { a, ana, bia, caio, venda, base, desde }
}

/// Outro computador B, como o `base`, com a Ana dentro e o caixa aberto.
fn caixa_b(c: &mut Cena) -> Servico {
    let mut b = computador(&mut c.base);
    entrar(&mut b, &c.ana, ANA);
    ok(&mut b, "caixa_abrir", json!({ "valor": "90000" }));
    b
}

/// 016, serviço N7. A comissão de ontem deve usar a taxa registrada na venda.
/// Em B a venda já existe. As mudanças seguintes podem chegar em qualquer ordem.
fn comissao_de_ontem(n: usize, segunda: bool) -> (Cena, Value) {
    let mut c = montar_cena(n, true);
    if segunda {
        let id: String =
            c.a.banco_para_teste().conn.query_row("SELECT id FROM produto LIMIT 1", [], |l| l.get(0)).unwrap();
        ok(
            &mut c.a,
            "venda_concluir",
            json!({
                "trabalhoId": "", "itens": [{"produtoId":id,"quantidade":"2"}], "tabela":1,
                "pagamentos":[{"forma":"dinheiro","valor":"60"}]
            }),
        );
    }
    let conn = &c.a.banco_para_teste().conn;
    conn.execute("UPDATE venda SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', ?1, '+12 hours', 'utc')", [dia(-1)])
        .unwrap();
    c.base = computador(&mut c.a);
    c.desde = ultima(&mut c.a);
    let dados = json!({"usuarioId": c.ana, "de": dia(-1), "ate": dia(-1), "vencimento": ""});
    (c, dados)
}

#[test]
fn n7_recusa_da_comissao_indica_a_pendencia_que_o_gerente_pode_conferir() {
    let (mut c, d) = comissao_de_ontem(3, false);
    let envio = devolve_em_a(&mut c, "1", false);
    let (p, u, _) = partes(&envio);
    let mut b = caixa_b(&mut c);
    aplicar(&mut b, &envio[..(p + u) / 2]);
    let conn = &b.banco_para_teste().conn;
    conn.execute(
        "UPDATE sync_pendencia SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-25 hours'),
                atualizado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-25 hours') WHERE estado = 'esperando'",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO sync_par (dispositivo, nome) VALUES (?1, 'Caixa A')
                  ON CONFLICT(dispositivo) DO UPDATE SET nome = excluded.nome",
        [&c.a.banco_para_teste().dispositivo],
    )
    .unwrap();
    ok(&mut b, "comissoes", d.clone());
    let recusa = erro(&mut b, "comissao_fechar", d);
    assert!(recusa.contains("ainda não entrou inteira aqui"), "{recusa}");
    assert_eq!(um(&mut b, "SELECT COUNT(*) FROM comissao_fechamento"), 0);
    let pendencias = ok(&mut b, "pendencias_listar", json!({}));
    assert_eq!(pendencias[0]["oQue"], "Devolução");
    assert_eq!(pendencias[0]["caixa"], "Caixa A");
    assert_eq!(pendencias[0]["podeArquivar"], true);
    assert!(
        recusa.contains("Configurações › Simultaneidade › Caixas") && recusa.contains("Pendências da troca de dados"),
        "{recusa}"
    );
}

#[test]
fn n7_cancelamentos_concorrentes_esperam_decisao_antes_de_reabrir_a_comissao() {
    let (mut c, periodo) = comissao_de_ontem(1, true);
    let mut b = caixa_b(&mut c);
    let versao = |s: &mut Servico, motivo: &str| -> (i64, String) {
        let x = s.banco_para_teste();
        crate::vendas::cancelar(&x.conn, &x.dispositivo, &c.ana, &c.venda, motivo).unwrap();
        x.conn
            .query_row(
                "SELECT ordem, id FROM alteracao WHERE tabela = 'venda' AND chave = json_array(?1)
            ORDER BY ordem DESC, id DESC LIMIT 1",
                [&c.venda],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .unwrap()
    };
    let va = versao(&mut c.a, "Engano");
    let vb = versao(&mut b, "Desistiu");
    let (mut a, mut b) = if va < vb { (c.a, b) } else { (b, c.a) };
    let f = ok(&mut a, "comissao_fechar", periodo.clone());
    let alvo = json!({"id": f["fechamentos"][0]["id"]});
    aplicar(&mut b, &registro(&mut a, 0));
    aplicar(&mut a, &registro(&mut b, 0));
    let sql = "SELECT id FROM sync_conflito WHERE tabela = 'venda' AND tipo = 'registro' AND resolvido_em IS NULL";
    let total = "SELECT SUM(valor) FROM conta_pagar WHERE cancelado_em IS NULL";
    let recusa = |x: &mut Servico| {
        assert!(um(x, sql) > 0);
        assert_eq!(um(x, total), 300);
        let aviso = erro(x, "comissao_reabrir", alvo.clone());
        assert!(aviso.contains("cancelamento") && aviso.contains("venda"), "{aviso}");
        assert_eq!(um(x, total), 300);
        assert_eq!(um(x, "SELECT COUNT(*) FROM comissao_fechamento WHERE cancelado_em IS NULL"), 1);
    };
    recusa(&mut a);
    recusa(&mut b);
    let id = um(&mut b, sql);
    crate::sync::resolver_conflito(&b.banco_para_teste().conn, id, false, &c.ana).unwrap();
    recusa(&mut a);
    aplicar(&mut a, &registro(&mut b, 0));
    for x in [&mut a, &mut b] {
        crate::sync::compactar(&x.banco_para_teste().conn).unwrap();
        ok(x, "comissao_reabrir", alvo.clone());
        ok(x, "comissao_fechar", periodo.clone());
        assert_eq!(um(x, total), 300);
    }
}

#[test]
fn n7_o_aviso_da_operacao_repetida_so_segura_a_comissao_atingida() {
    for (desvio, deve_recusar) in [("venda", true), ("outro vendedor", false), ("outro dia", false), ("acerto", true)] {
        let (mut c, periodo) = comissao_de_ontem(1, true);
        let f = ok(&mut c.a, "comissao_fechar", periodo);
        let alvo = json!({"id": f["fechamentos"][0]["id"]});
        let x = c.a.banco_para_teste();
        crate::vendas::cancelar(&x.conn, &x.dispositivo, &c.ana, &c.venda, "Engano").unwrap();
        // Reproduz a chave simples do aviso detectado na troca. O caso do registro usa json_array.
        x.conn
            .execute(
                "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo)
            VALUES('venda',?1,'','a,b','',datetime('now'),'cancelamento_repetido')",
                [&c.venda],
            )
            .unwrap();
        if desvio == "outro vendedor" {
            x.conn.execute("UPDATE venda SET vendedor_id=?1 WHERE id=?2", [&c.bia, &c.venda]).unwrap();
        }
        if desvio == "outro dia" || desvio == "acerto" {
            x.conn.execute("UPDATE venda SET criado_em=datetime(criado_em,'-1 day') WHERE id=?1", [&c.venda]).unwrap();
        }
        if desvio == "acerto" {
            // O desconto do cancelamento entrou no segundo período. O primeiro ficou fechado.
            x.conn
                .execute("UPDATE venda SET cancelado_em=datetime(criado_em,'+1 day') WHERE id=?1", [&c.venda])
                .unwrap();
            x.conn
                .execute(
                    "INSERT INTO comissao_fechamento(id,usuario_id,de,ate,valor,criado_em,criado_por,dispositivo)
                SELECT 'anterior', vendedor_id, date(criado_em,'localtime'), date(criado_em,'localtime'),300,
                datetime(criado_em,'+1 hour'),vendedor_id, 'teste' FROM venda WHERE id=?1",
                    [&c.venda],
                )
                .unwrap();
        }
        if deve_recusar {
            let aviso = erro(&mut c.a, "comissao_reabrir", alvo);
            assert!(aviso.contains("Assistente de XML › Duplicatas"), "{desvio}: {aviso}");
            assert_eq!(um(&mut c.a, "SELECT SUM(valor) FROM conta_pagar WHERE cancelado_em IS NULL"), 600);
        } else {
            ok(&mut c.a, "comissao_reabrir", alvo);
        }
    }
}

#[test]
fn n7_reabrir_com_devolucao_a_caminho_mantem_o_fechamento() {
    let (mut c, periodo) = comissao_de_ontem(1, false);
    let mut b = caixa_b(&mut c);
    let f = ok(&mut b, "comissao_fechar", periodo);
    let alvo = json!({"id": f["fechamentos"][0]["id"]});
    let envio = devolve_em_a(&mut c, "1", false);
    let (p, u, _) = partes(&envio);
    let meio = (p + u) / 2;
    aplicar(&mut b, &envio[..meio]);
    let aviso = erro(&mut b, "comissao_reabrir", alvo.clone());
    assert!(aviso.contains("devolução") && aviso.contains("O fechamento continua ativo."), "{aviso}");
    assert!(!aviso.contains("Nada foi fechado"), "{aviso}");
    assert_eq!(um(&mut b, "SELECT SUM(valor) FROM conta_pagar WHERE cancelado_em IS NULL"), 300);
    aplicar(&mut b, &envio[meio..]);
    ok(&mut b, "comissao_reabrir", alvo);
}

#[test]
fn n7_reabrir_no_caixa_que_recebeu_o_fechamento_apos_retirar_a_origem() {
    let (mut c, periodo) = comissao_de_ontem(1, false);
    let origem = c.a.banco_para_teste().dispositivo.clone();
    let mut b = caixa_b(&mut c);
    let f = ok(&mut c.a, "comissao_fechar", periodo.clone());
    let alvo = json!({"id": f["fechamentos"][0]["id"]});
    aplicar(&mut b, &registro(&mut c.a, c.desde));
    assert_eq!(um(&mut b, "SELECT SUM(valor) FROM conta_pagar WHERE cancelado_em IS NULL"), 300);
    let banco = b.banco_para_teste();
    let aprovacao = aprovacao_com_senha(banco, &c.ana, ANA, [7; 32], &origem, "Caixa 1");
    assert!(guardado::guardar_aprovacao(&banco.conn, &aprovacao).unwrap());
    ok(&mut b, "caixa_retirar", json!({"dispositivo":origem,"motivo":"desativado","senha":ANA}));
    assert!(crate::sync::caixas_conhecidos(&b.banco_para_teste().conn)
        .unwrap()
        .iter()
        .any(|x| x.dispositivo == origem && x.situacao == "retirado"));
    crate::sync::compactar(&b.banco_para_teste().conn).unwrap();
    // Uma parte do pagamento ainda não chegou. Não desfazer a conta pelo valor parcial.
    let mut parcial = computador(&mut b);
    entrar(&mut parcial, &c.ana, ANA);
    parcial.banco_para_teste().conn.execute("UPDATE venda_pagamento SET valor=valor-1", []).unwrap();
    let aviso = erro(&mut parcial, "comissao_reabrir", alvo.clone());
    assert!(aviso.contains("venda") && aviso.contains("O fechamento continua ativo."), "{aviso}");
    assert_eq!(um(&mut parcial, "SELECT SUM(valor) FROM conta_pagar WHERE cancelado_em IS NULL"), 300);
    // Os registros completos da mesma Beta permitem refazer a conta sem depender da origem.
    ok(&mut b, "comissao_reabrir", alvo);
    ok(&mut b, "comissao_fechar", periodo);
    assert_eq!(um(&mut b, "SELECT SUM(valor) FROM conta_pagar WHERE cancelado_em IS NULL"), 300);
}

/// Reproduz o fim do envio cortado depois da reserva, que usa o id da devolução.
fn desfazimento_pendente(venda_anterior: bool) -> (Servico, Value, Vec<Alteracao>) {
    let (mut c, periodo) = comissao_de_ontem(1, false);
    if venda_anterior {
        let anterior = json!({"usuarioId":c.ana,"de":dia(-2),"ate":dia(-2),"vencimento":""});
        c.a.banco_para_teste().conn.execute("UPDATE venda SET criado_em=datetime(criado_em,'-1 day')", []).unwrap();
        ok(&mut c.a, "comissao_fechar", anterior);
        c.a.banco_para_teste()
            .conn
            .execute("UPDATE comissao_fechamento SET criado_em=(SELECT datetime(criado_em,'+1 hour') FROM venda)", [])
            .unwrap();
    }
    let dados = pedido(&mut c.a, &c.venda, "1");
    let d = ok(&mut c.a, "devolucao_gravar", dados);
    c.a.banco_para_teste()
        .conn
        .execute("UPDATE devolucao SET criado_em=strftime('%Y-%m-%dT%H:%M:%SZ',?1,'+12 hours','utc')", [dia(-1)])
        .unwrap();
    c.base = computador(&mut c.a);
    let b = caixa_b(&mut c);
    let desde = ultima(&mut c.a);
    ok(&mut c.a, "devolucao_desfazer", json!({"id":d["id"],"motivo":"Engano"}));
    let envio = registro(&mut c.a, desde);
    let (p, u, _) = partes(&envio);
    assert!(u > p);
    (b, periodo, envio)
}

#[test]
fn n7_desfazer_devolucao_da_venda_anterior_impede_refazer_o_acerto_pela_metade() {
    let (mut b, periodo, envio) = desfazimento_pendente(true);
    let f = ok(&mut b, "comissao_fechar", periodo.clone());
    let alvo = json!({"id": f["fechamentos"][0]["id"]});
    assert_eq!(um(&mut b, "SELECT MIN(valor) FROM comissao_fechamento WHERE cancelado_em IS NULL"), -150);
    let (p, _, _) = partes(&envio);
    aplicar(&mut b, &envio[..=p]);
    let aviso = erro(&mut b, "comissao_reabrir", alvo.clone());
    assert!(aviso.contains("devolução") && aviso.contains("continua ativo"), "{aviso}");
    assert_eq!(um(&mut b, "SELECT COUNT(*) FROM comissao_fechamento WHERE cancelado_em IS NULL"), 2);
    aplicar(&mut b, &envio[p + 1..]);
    ok(&mut b, "comissao_reabrir", alvo);
}

#[test]
fn n7_desfazimento_parado_indica_o_caminho_atual() {
    let (mut b, periodo, envio) = desfazimento_pendente(false);
    let (p, _, _) = partes(&envio);
    aplicar(&mut b, &envio[..=p]);
    let conn = &b.banco_para_teste().conn;
    conn.execute("UPDATE sync_pendencia SET criado_em=datetime('now','-25 hours'), atualizado_em=datetime('now','-25 hours') WHERE estado='esperando'",[]).unwrap();
    let aviso = erro(&mut b, "comissao_fechar", periodo);
    assert!(
        aviso.contains("Configurações › Simultaneidade › Caixas") && aviso.contains("Pendências da troca de dados"),
        "{aviso}"
    );
}

#[test]
fn n7_desfazimento_da_devolucao_anterior_impede_fechar_com_o_desconto_errado() {
    let (mut b, periodo, envio) = desfazimento_pendente(true);
    let (p, _, _) = partes(&envio);
    aplicar(&mut b, &envio[..=p]);
    let aviso = erro(&mut b, "comissao_fechar", periodo);
    assert!(aviso.contains("devolução") && aviso.contains("Nada foi fechado"), "{aviso}");
    assert_eq!(um(&mut b, "SELECT COUNT(*) FROM comissao_fechamento WHERE cancelado_em IS NULL"), 1);
}

fn pedido(s: &mut Servico, venda: &str, quanto: &str) -> Value {
    let v = ok(s, "devolucao_venda", json!({ "id": venda }));
    let itens: Vec<Value> = v["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| json!({ "vendaItemId": i["vendaItemId"], "quantidade": quanto, "defeito": false }))
        .collect();
    json!({ "vendaId": venda, "itens": itens, "destino": "dinheiro", "resto": "", "motivo": "Peça errada",
            "trabalhoId": "" })
}

/// No dia 1, a Bia entra em A e devolve. Depois, mais linhas de `conta_uso` em A (o `manter` do Caio e um cadastro
/// novo). Com `uso_depois`, a Bia ainda entra em A no dia 2.
fn devolve_em_a(c: &mut Cena, quanto: &str, uso_depois: bool) -> Vec<Alteracao> {
    no_dia(1);
    entrar(&mut c.a, &c.bia, CAIXA);
    let d = pedido(&mut c.a, &c.venda, quanto);
    ok(&mut c.a, "devolucao_gravar", d);
    entrar(&mut c.a, &c.ana, ANA);
    manter(&mut c.a, &c.caio);
    operador(&mut c.a, "Duda");
    if uso_depois {
        no_dia(2);
        entrar(&mut c.a, &c.bia, CAIXA);
        entrar(&mut c.a, &c.ana, ANA);
    }
    registro(&mut c.a, c.desde)
}

/// (primeira, última) posição, no envio, das partes da devolução.
fn partes(envio: &[Alteracao]) -> (usize, usize, usize) {
    let i: Vec<usize> = (0..envio.len()).filter(|&i| envio[i].marca.total > 0).collect();
    assert!(i.iter().all(|&x| envio[x].tabela != "conta_uso" && envio[x].tabela != "usuario"), "conta_uso numerada");
    (i[0], *i.last().unwrap(), i.len())
}

/// As `devolucoes` entraram inteiras, uma vez cada uma: `quanto` de cada uma das `n` peças, a R$ 30,00.
fn inteira_uma_vez(b: &mut Servico, n: usize, quanto: i64, devolucoes: i64, onde: &str) {
    let n = n as i64;
    assert_eq!(um(b, "SELECT COUNT(*) FROM devolucao WHERE cancelado_em IS NULL"), devolucoes, "{onde}");
    assert_eq!(um(b, "SELECT COUNT(*) FROM devolucao_item"), n * devolucoes, "{onde}");
    assert_eq!(um(b, "SELECT COALESCE(SUM(dinheiro), 0) FROM devolucao"), n * quanto * devolucoes * 3000, "{onde}");
    assert_eq!(um(b, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'devolucao'"), n * devolucoes, "{onde}");
    let sql = "SELECT COUNT(*) FROM sync_pendencia WHERE estado IN ('pendente', 'esperando')";
    assert_eq!(um(b, sql), 0, "{onde}: sobrou parte guardada");
}

/// Cortada no meio, com `conta_uso` antes e depois no mesmo envio: o uso entra sempre, e a devolução só inteira.
fn cortada_no_meio(n: usize, cortes: Option<Vec<usize>>) {
    let mut c = cena(n);
    let envio = devolve_em_a(&mut c, "2", true);
    let (primeira, ultima_parte, quantas) = partes(&envio);
    let antes = envio[..primeira].iter().filter(|a| a.tabela == "conta_uso").count();
    let depois = envio[ultima_parte + 1..].iter().filter(|a| a.tabela == "conta_uso").count();
    assert!(antes >= 1 && depois >= 3, "conta_uso antes {antes} depois {depois}");
    let cortes = cortes.unwrap_or_else(|| (primeira + 1..ultima_parte + 1).collect());
    let mut feitos = 0;
    for &k in &cortes {
        // 1) corte simples (o começo do envio); 2) tudo menos uma parte do meio: o `conta_uso` de depois já chegou.
        for sem_uma in [false, true] {
            let onde = format!("corte {k}/{} sem_uma={sem_uma}", envio.len());
            let parte: Vec<Alteracao> = if sem_uma {
                if envio[k].marca.total == 0 || k == primeira {
                    continue;
                }
                envio.iter().enumerate().filter(|(i, _)| *i != k).map(|(_, a)| a.clone()).collect()
            } else {
                envio[..k].to_vec()
            };
            let mut b = caixa_b(&mut c);
            aplicar(&mut b, &parte);
            let chegaram = usos_do_envio(&parte);
            let ha = usos(&mut b);
            assert!(chegaram.is_subset(&ha), "{onde}: faltou conta_uso {:?}", chegaram.difference(&ha));
            let presas = um(&mut b, "SELECT COUNT(*) FROM sync_pendencia WHERE tabela = 'conta_uso'");
            assert_eq!(presas, 0, "{onde}: conta_uso preso");
            assert_eq!(um(&mut b, "SELECT COUNT(*) FROM devolucao"), 0, "{onde}: apareceu pela metade");
            let d = pedido(&mut b, &c.venda, "2");
            let texto = erro(&mut b, "devolucao_gravar", d.clone());
            assert!(texto.starts_with(CHEGANDO), "{onde}: {texto}");
            // O resto (e o envio inteiro de novo).
            aplicar(&mut b, &envio);
            inteira_uma_vez(&mut b, n, 2, 1, &onde);
            assert!(usos_do_envio(&envio).is_subset(&usos(&mut b)), "{onde}");
            let texto = erro(&mut b, "devolucao_gravar", d);
            assert!(!texto.starts_with(CHEGANDO) && texto.contains("devolvid"), "{onde}: {texto}");
            assert_eq!(um(&mut b, "SELECT COUNT(*) FROM sync_conflito"), 0, "{onde}");
            feitos += 1;
        }
    }
    assert!(feitos >= 2 * cortes.len() - 1, "{quantas} partes, {} cortes e só {feitos} conferidos", cortes.len());
}

/// Em todos os pontos do envio.
#[test]
fn o_uso_das_contas_nao_se_prende_a_devolucao_que_chega_pela_metade() {
    cortada_no_meio(3, None);
}

/// A que não cabe num envio só.
#[test]
fn o_uso_das_contas_nao_se_prende_a_devolucao_grande() {
    let mut c = cena(110);
    let envio = devolve_em_a(&mut c, "2", true);
    let (p, u, q) = partes(&envio);
    assert!(q > 200, "{q}");
    drop(c);
    // Os cortes: logo depois da reserva, no meio, na divisa do lote de 200 e antes da última.
    cortada_no_meio(110, Some(vec![p + 1, p + 200, (p + u) / 2, u]));
}

/// A Bia sai por falta de uso em B com a devolução dela ainda pela metade.
fn sai_com_a_devolucao_a_caminho(n: usize, uso_depois: bool, por_outro: bool) {
    let mut c = cena(n);
    let envio = devolve_em_a(&mut c, "2", uso_depois);
    let (p, u, q) = partes(&envio);
    let k = (p + u) / 2;
    let a_disp = c.a.banco_para_teste().dispositivo.clone();
    let mut b = caixa_b(&mut c);
    aplicar(&mut b, &envio[..k]);
    conhece(&mut b, &a_disp);
    // `por_outro`: o A se calou no dia 1 e um terceiro computador mantém o B em dia (o caminho que o programa permite).
    // Senão, à força: a troca com o próprio A dada por completa, com a devolução ainda pela metade.
    let com_quem = if por_outro {
        trocou_com(&mut b, &a_disp, 1, false);
        aprovar_vizinho(&mut b, &c.ana);
        "vizinho".to_string()
    } else {
        a_disp.clone()
    };
    for dia_n in 166..=181 {
        trocou_com(&mut b, &com_quem, dia_n, true);
        no_dia(dia_n);
        passa_o_tempo(&mut b);
        if dia_n < 181 {
            assert!(ativo(&mut b, &c.bia), "dia {dia_n}");
        }
    }
    assert!(!ativo(&mut b, &c.bia), "a Bia devia ter saído em B");
    assert!(!entram(&mut b).contains(&"Bia".to_string()));
    assert_eq!(um(&mut b, "SELECT COUNT(*) FROM devolucao"), 0);
    let esperando = um(&mut b, "SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'esperando'");
    assert!(esperando > 0, "{q} partes, cortada em {k}");
    let d = pedido(&mut b, &c.venda, "2");
    let recusa = erro(&mut b, "devolucao_gravar", d.clone());
    if por_outro {
        assert!(recusa.starts_with(CHEGANDO), "{recusa}");
    } else {
        assert!(recusa.starts_with(CHEGANDO) || recusa.starts_with(COM_O_GERENTE), "{recusa}");
    }
    // O resto chega, e chega repetido.
    aplicar(&mut b, &envio[k..]);
    aplicar(&mut b, &envio);
    inteira_uma_vez(&mut b, n, 2, 1, "no outro computador, depois de chegar");
    let texto = erro(&mut b, "devolucao_gravar", d);
    assert!(!texto.starts_with(CHEGANDO) && texto.contains("devolvid"), "{texto}");
    passa_o_tempo(&mut b);
    assert_eq!(ativo(&mut b, &c.bia), uso_depois, "o uso do dia 2, que chegou depois, é o que traz a Bia de volta");
    // De volta para A: os dois ficam iguais.
    let volta = registro(&mut b, ultima(&mut c.base));
    aplicar(&mut c.a, &volta);
    passa_o_tempo(&mut c.a);
    aplicar(&mut b, &registro(&mut c.a, c.desde));
    assert_eq!(usos(&mut c.a), usos(&mut b), "conta_uso diferente");
    assert_eq!(ativo(&mut c.a, &c.bia), ativo(&mut b, &c.bia));
    inteira_uma_vez(&mut c.a, n, 2, 1, "no primeiro, depois da volta");
    for s in [&mut c.a, &mut b] {
        let ha = crate::sync::conflitos(&s.banco_para_teste().conn).unwrap();
        assert_eq!(um(s, "SELECT COUNT(*) FROM sync_conflito"), 0, "{ha:?}");
    }
}

#[test]
fn o_operador_sai_por_falta_de_uso_com_a_devolucao_dele_pela_metade() {
    sai_com_a_devolucao_a_caminho(3, false, false);
    sai_com_a_devolucao_a_caminho(3, false, true);
}

#[test]
fn o_uso_que_chega_depois_traz_o_operador_de_volta_sem_dobrar_a_devolucao() {
    sai_com_a_devolucao_a_caminho(3, true, false);
    sai_com_a_devolucao_a_caminho(3, true, true);
}

#[test]
fn o_operador_sai_por_falta_de_uso_com_uma_devolucao_grande_pela_metade() {
    sai_com_a_devolucao_a_caminho(110, false, false);
    sai_com_a_devolucao_a_caminho(110, false, true);
}

/// "Devolução que pode ter sido feita duas vezes" e "Conta sem uso" na mesma lista: mexer em um não tira o outro.
#[test]
fn o_aviso_das_duas_devolucoes_e_o_da_conta_sem_uso_nao_se_atrapalham() {
    let mut c = cena(3);
    let envio = devolve_em_a(&mut c, "1", false);
    let (p, u, _) = partes(&envio);
    let k = (p + u) / 2;
    let a_disp = c.a.banco_para_teste().dispositivo.clone();
    let mut b = caixa_b(&mut c);
    aplicar(&mut b, &envio[..k]);
    // Parada há mais de um dia; o gerente arquiva e faz de novo.
    let conn = &b.banco_para_teste().conn;
    conn.execute(
            "UPDATE sync_pendencia SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', criado_em, '-25 hours'),
                    atualizado_em = strftime('%Y-%m-%dT%H:%M:%SZ', atualizado_em, '-25 hours') WHERE estado = 'esperando'",
            [],
        )
        .unwrap();
    let lista = crate::sync::pendencias_da_troca(conn).unwrap();
    assert_eq!(lista.len(), 1, "{lista:?}");
    crate::sync::arquivar_pendencia(conn, &lista[0].alteracao_id, "O computador quebrou", &c.ana).unwrap();
    let d = pedido(&mut b, &c.venda, "1");
    ok(&mut b, "devolucao_gravar", d);
    conhece(&mut b, &a_disp);
    for dia_n in 165..=170 {
        trocou_com(&mut b, &a_disp, dia_n, true);
        no_dia(dia_n);
        passa_o_tempo(&mut b);
    }
    aplicar(&mut b, &envio[k..]);
    aplicar(&mut b, &envio);
    inteira_uma_vez(&mut b, 3, 1, 2, "as duas valem");
    let itens: Vec<String> =
        crate::sync::conflitos(&b.banco_para_teste().conn).unwrap().into_iter().map(|i| i.o_que).collect();
    assert_eq!(itens, [DE_NOVO]);
    let lista = |b: &mut Servico| ok(b, "avisos_do_dia", json!({})).as_array().unwrap().clone();
    let ids = |l: &[Value]| l.iter().map(|a| a["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let l = lista(&mut b);
    let caio = format!("conta_parada.{}", c.caio);
    assert!(ids(&l).contains(&"conflitos".to_string()) && ids(&l).contains(&caio), "{:?}", ids(&l));
    // Abrir um não tira o outro.
    ok(&mut b, "aviso_minimizar", json!({ "id": caio, "minimizado": false }));
    let l = lista(&mut b);
    assert!(ids(&l).contains(&"conflitos".to_string()) && ids(&l).contains(&caio));
    ok(&mut b, "aviso_minimizar", json!({ "id": "conflitos", "minimizado": false }));
    let l = lista(&mut b);
    assert!(ids(&l).contains(&"conflitos".to_string()) && ids(&l).contains(&caio));
    // O das diferenças não se esconde; o da conta se esconde até amanhã, e o outro fica.
    erro(&mut b, "aviso_esconder", json!({ "id": "conflitos" }));
    ok(&mut b, "aviso_esconder", json!({ "id": caio }));
    let l = lista(&mut b);
    assert!(ids(&l).contains(&"conflitos".to_string()) && !ids(&l).contains(&caio), "{:?}", ids(&l));
}
