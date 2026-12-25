//! 024, o que faltou da revisão da primeira parte (T001 a T003): a queda de outro computador, a hora do fechamento com
//! mais de uma operação e o que o filtro dos segredos tira de um texto comum. A leitura da lembrança que falha está em
//! `app/testes/qml_024_lembranca.py`.

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::troca::protocolo4::cofre;
use rustinho_nucleo::{avisos, recuperacao, usuarios, Servico};
use serde_json::{json, Value};

const SENHA: &str = "balcao-azul-2026";

fn banco(sql: &str) -> Banco {
    let b = Banco::em_memoria().unwrap();
    b.conn.pragma_update(None, "foreign_keys", false).unwrap();
    b.conn.execute_batch(sql).unwrap();
    b
}

/// A primeira abertura do programa caiu; a segunda é a de agora.
const QUEDA: &str = "DELETE FROM programa_abertura;
    INSERT INTO programa_abertura (numero, aberta_em, aberta_ms, limpa) VALUES
      (1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-9 hours'), 1000, 0),
      (2, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), 2000, 0);";

fn sessao(dispositivo: &str, aberta_ms: i64, limpa: i64) -> String {
    format!(
        "INSERT INTO sessao_local (dispositivo_id, usuario_id, aberta_em, aberta_ms, limpa)
         VALUES ('{dispositivo}', 'ana', '2026-12-22T10:00:00Z', {aberta_ms}, {limpa});"
    )
}

/// O "Continuar" que a Ana já viu no computador antigo (as sessões vieram no backup restaurado) não esconde o aviso da
/// queda deste computador.
#[test]
fn a_queda_de_outro_computador_nao_esconde_o_aviso_deste() {
    let id = "queda_sem_pendencia.1";
    let b = banco(&(QUEDA.to_string() + &sessao("computador-antigo", 5000, 2)));
    assert!(!avisos::queda_oferece_continuar(&b.conn, "este", "ana", id).unwrap(), "é de outro computador");
    let b = banco(&(QUEDA.to_string() + &sessao("este", 5000, 2)));
    assert!(avisos::queda_oferece_continuar(&b.conn, "este", "ana", id).unwrap(), "é deste: já foi dito");
}

/// Com mais de uma operação naquela abertura, a hora do fechamento é a da última, em qualquer ordem no banco.
#[test]
fn a_hora_do_fechamento_e_a_da_ultima_operacao() {
    let operacao = |chave: &str, ha: &str| {
        format!(
            "INSERT INTO operacao_feita (chave, comando, usuario_id, pedido, resultado, feita_em, abertura, entregue)
             VALUES (x'{chave}', 'venda_concluir', 'ana', x'{chave}', '{{}}',
                     strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '{ha}'), 1, 0);"
        )
    };
    let dia_hora = |b: &Banco, ha: &str| -> [String; 2] {
        ["+0 minutes", "-1 minutes"].map(|folga| {
            let sql = "SELECT strftime('%d/%m, às %H:%M', datetime('now', ?1, ?2), 'localtime')";
            b.conn.query_row(sql, [ha, folga], |l| l.get(0)).unwrap()
        })
    };
    for ordem in [["-8 hours", "-5 hours", "-2 hours"], ["-2 hours", "-8 hours", "-5 hours"]] {
        let sql: String = ordem.iter().enumerate().map(|(i, ha)| operacao(&format!("0{}", i + 1), ha)).collect();
        let b = banco(&(QUEDA.to_string() + &sql));
        let a = avisos::do_fechamento(&b.conn, "ana", false).unwrap().expect("o aviso do fechamento");
        let a = serde_json::to_value(a).unwrap();
        assert_eq!(a["detalhes"].as_array().unwrap().len(), 3);
        let frase = a["frase"].as_str().unwrap();
        assert!(dia_hora(&b, "-2 hours").iter().any(|q| frase.contains(q)), "a última foi há 2 horas: {frase}");
    }
}

fn chamar(s: &mut Servico, comando: &str, dados: Value) -> Value {
    serde_json::from_str(&s.chamar(comando, &dados.to_string())).unwrap()
}

fn ok(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let r = chamar(s, comando, dados);
    assert_eq!(r["ok"], true, "{comando}: {r}");
    r["dados"].clone()
}

/// A loja com a Ana conectada.
fn loja() -> Servico {
    let mut s = Servico::em_memoria().unwrap();
    let inicio = json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA });
    ok(&mut s, "configurar_inicio", inicio);
    s
}

/// O número de série de uma peça pode ter a forma de um convite. O filtro o tira do disco (na dúvida, é segredo), mas o
/// núcleo diz de qual campo tirou, sem repetir o texto: a tela pode avisar a pessoa, e nada some calado.
#[test]
fn o_que_o_filtro_tira_e_dito_pelo_campo() {
    let serie = "KX7QD-9M2TR-WW4LP-ZC83N-HH6YA-5";
    let mut s = loja();
    let estado = json!({
        "descricao": "Módulo de injeção", "observacao": format!("série {serie}, do Zé"),
        "itens": [{ "codigo": "0142" }, { "codigo": "FR-0142", "serie": serie }], "senha": SENHA
    });
    let g = ok(&mut s, "trabalho_guardar", json!({ "tipo": "peca", "titulo": "Módulo", "estado": estado }));
    assert_eq!(g["retirados"], json!(["itens.1.serie", "observacao"]), "{g}");
    assert!(!g.to_string().contains(serie), "sem repetir o texto");
    let aberto = ok(&mut s, "trabalho_abrir", json!({ "id": g["id"] }));
    assert_eq!(aberto["estado"]["observacao"], "série , do Zé", "o resto fica");
    assert_eq!(aberto["estado"]["itens"][1]["codigo"], "FR-0142");

    // No título também, e na tela por onde a pessoa passou.
    let com_titulo = json!({ "tipo": "peca", "titulo": format!("Módulo {serie}"), "estado": { "descricao": "Módulo" },
                             "percurso": [{ "tela": "pecas", "busca": serie }] });
    let g = ok(&mut s, "trabalho_guardar", com_titulo);
    assert_eq!(g["retirados"], json!(["percurso.0.busca", "titulo"]), "{g}");

    // Nada saiu: nada a dizer. O campo de senha nunca entra no retrato, e a tela já sabe disso.
    let comum = json!({ "descricao": "Vela", "serie": "AAAA-1111-BBBB", "senha": SENHA });
    let g = ok(&mut s, "trabalho_guardar", json!({ "tipo": "peca", "titulo": "Vela", "estado": comum }));
    assert_eq!(g["retirados"], json!([]), "{g}");

    // A lembrança da tela diz o mesmo.
    let busca = json!({ "tela": "TelaPecas", "de": Value::Null, "estado": { "busca": serie, "aba": "Todas" } });
    let g = ok(&mut s, "lembranca_guardar", busca);
    assert_eq!((&g["guardado"], &g["retirados"]), (&json!(true), &json!(["busca"])), "{g}");
    let g = ok(&mut s, "lembranca_guardar", json!({ "tela": "TelaPecas", "estado": { "busca": "vela" } }));
    assert_eq!(g, json!({ "guardado": true }), "nada saiu: nada a dizer");
}

/// O rascunho guardado por uma versão sem o filtro ainda tem o texto: ao abrir, ele sai e a resposta diz de onde.
#[test]
fn o_rascunho_antigo_tambem_diz_o_que_saiu() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", SENHA, true).unwrap();
    let convite = cofre::formatar_segredo_convite(&[0x5a; 16]);
    let estado = json!({ "observacao": format!("série {convite}") }).to_string();
    let resumo = recuperacao::sha256_hex(&estado);
    b.conn
        .execute(
            "INSERT INTO trabalho (id, usuario_id, dispositivo_origem, tipo, titulo, estado_json, resumo_sha256,
                 criado_em, atualizado_em, atualizado_ms, guardado_aqui_ms)
             VALUES ('t1', ?1, ?2, 'peca', 'Módulo', ?3, ?4, '2026-12-22T10:00:00Z', '2026-12-22T10:00:00Z', 1, 1)",
            [&ana.id, &b.dispositivo, &estado, &resumo],
        )
        .unwrap();
    let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana.id, "t1", "", "").unwrap().unwrap();
    let aberto = serde_json::to_value(aberto).unwrap();
    assert_eq!(aberto["estado"]["observacao"], "série ");
    assert_eq!(aberto["resumo"]["retirados"], json!(["observacao"]), "{aberto}");
    assert!(!aberto.to_string().contains(&convite));
}
