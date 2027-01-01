//! Todo aviso passa pelo mesmo filtro (`filtrar`): minimizar, esconder e dispensar, pelos comandos das telas, em cada um dos
//! que o Rustinho sabe dar. Um aviso novo entra em `REGRAS` (`nucleo/tests/avisos_024_t003.rs` cobra) e precisa de uma
//! situação aqui: sem ela, ou se ele não obedecer, `cada_aviso_obedece_a_quem_o_ve` reprova.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{json, Value};

use super::*;
use crate::banco::Banco;
use crate::despacho::{Acesso, Pedido};

/// Os que a pessoa pode tirar do Início arrastando. O resto fica até se resolver: minimiza, e não some.
const DEIXAM_ESCONDER: &[&str] = &[
    "queda_sem_pendencia.",
    "senha.",
    "receber",
    "pagar",
    "cheques",
    "encomendas",
    "oficina_prontas",
    "oficina_atrasadas",
    "fiscal_loja",
    "fiscal_notas",
    "xml_lote_feito",
    "xml_certezas",
    "referencias_atrasadas",
    "caixa_entrou.",
    "conta_parada.",
];

/// Quem pode ver tudo.
struct Gerente;

impl Acesso for Gerente {
    fn pode_sem_senha(&mut self, _: &Connection, _: &str) -> Resultado<bool> {
        Ok(true)
    }

    fn pode_ler(&mut self, _: &Connection, _: &str) -> Resultado<bool> {
        Ok(true)
    }

    fn exigir(&mut self, _: &Connection, _: &str) -> Resultado<()> {
        Ok(())
    }
}

struct Cena {
    b: Banco,
    quem: String,
}

impl Cena {
    fn nova(b: Banco, quem: &str) -> Cena {
        b.conn.pragma_update(None, "foreign_keys", false).unwrap();
        Cena { b, quem: quem.into() }
    }

    fn sql(&self, sql: &str) {
        self.b.conn.execute_batch(sql).unwrap();
    }

    fn comando(&mut self, nome: &str, dados: Value) -> Resultado<Value> {
        let defeito = self.b.defeito.clone();
        self.comando_com(nome, dados, defeito.as_deref())
    }

    fn comando_com(&mut self, nome: &str, dados: Value, defeito: Option<&str>) -> Resultado<Value> {
        let comando = COMANDOS.iter().find(|c| c.nome == nome).unwrap();
        let mut acesso = Gerente;
        let (disp, quem) = (self.b.dispositivo.clone(), self.quem.clone());
        let mut p = Pedido::novo(&mut self.b.conn, &disp, &quem, true, defeito.is_some(), defeito, &mut acesso);
        (comando.funcao)(&mut p, dados)
    }

    fn avisos(&mut self) -> Vec<Value> {
        self.comando("avisos_do_dia", json!({})).unwrap().as_array().unwrap().clone()
    }

    fn aviso(&mut self, id: &str) -> Option<Value> {
        self.avisos().into_iter().find(|a| a["id"] == id)
    }

    /// Tudo o que foi escondido ou dispensado foi ontem.
    fn passou_um_dia(&self) {
        self.sql(
            "UPDATE config SET valor = date(valor, '-1 day') WHERE chave LIKE 'aviso_escondido.%';
             UPDATE config SET valor = strftime('%Y-%m-%dT%H:%M:%SZ', valor, '-1 day') WHERE chave LIKE 'aviso_pausa_xml.%';
             UPDATE aviso_dispensado SET dispensado_em = strftime('%Y-%m-%dT%H:%M:%SZ', dispensado_em, '-1 day');",
        );
    }

    /// Nada foi escondido nem dispensado.
    fn como_antes(&self) {
        self.sql(
            "DELETE FROM config WHERE chave LIKE 'aviso_escondido.%'; DELETE FROM aviso_dispensado;
             DELETE FROM fechamento_visto;",
        );
    }

    /// Faz com cada aviso que está aparecendo tudo o que uma pessoa pode fazer. Devolve quais eram, pela regra.
    fn percorrer(&mut self) -> BTreeSet<&'static str> {
        let mut vistos = BTreeSet::new();
        for a in self.avisos() {
            let id = a["id"].as_str().unwrap().to_string();
            let regra = regra_de(&id);
            assert!(!regra.id.is_empty(), "{id} não está em `REGRAS`");
            vistos.insert(regra.id);
            self.minimizar_um(&id, a["categoria"] == CRITICA);
            self.esconder_um(&id, regra, a["categoria"] == ATENCAO);
            self.dispensar_um(&id, regra, &a["marca"]);
        }
        vistos
    }

    fn minimizar_um(&mut self, id: &str, critica: bool) {
        let como =
            |c: &mut Cena| c.aviso(id).unwrap_or_else(|| panic!("{id} sumiu ao minimizar"))["minimizado"].clone();
        if critica {
            assert!(self.comando("aviso_minimizar", json!({ "id": id, "minimizado": true })).is_err(), "{id}");
            assert_eq!(como(self), false, "{id} é crítico: fica aberto");
            return;
        }
        for minimizado in [false, true] {
            self.comando("aviso_minimizar", json!({ "id": id, "minimizado": minimizado })).unwrap();
            assert_eq!(como(self), minimizado, "{id} não obedeceu ao minimizar");
        }
    }

    fn esconder_um(&mut self, id: &str, regra: &Regra, atencao: bool) {
        let r = self.comando("aviso_esconder", json!({ "id": id }));
        // 016. Pausa de 45 minutos só quando a contagem de pendências deu certo.
        let pausa_xml = id == "xml_pendencias" && atencao;
        if !pausa_xml && !DEIXAM_ESCONDER.contains(&regra.id) {
            assert!(r.is_err(), "{id} fica até se resolver, e o esconder aceitou");
            assert!(self.aviso(id).is_some(), "{id} sumiu sem estar resolvido");
            return;
        }
        assert!(!regra.grave && regra.classe != ESTADO, "{id}: o que é grave não se esconde");
        r.unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(self.aviso(id), None, "{id} foi escondido e continua aparecendo");
        self.passou_um_dia();
        let volta = !matches!(regra.classe, NOTICIA | INFORMA);
        assert_eq!(self.aviso(id).is_some(), volta, "{id} no dia seguinte (volta: {volta})");
        self.como_antes();
        assert!(self.aviso(id).is_some(), "{id}: esconder não resolve nem apaga nada");
    }

    fn dispensar_um(&mut self, id: &str, regra: &Regra, marca: &Value) {
        let r = self.comando("aviso_dispensar", json!({ "id": id, "marca": marca })).unwrap();
        assert_eq!(r["dispensado"], regra.classe != ESTADO, "{id}");
        let guardado = self.aviso(id).map(|a| a["guardado"] == true);
        let esperado = match regra.classe {
            NOTICIA | INFORMA => None,
            ESTADO => Some(false),
            // Continua por resolver: sai da pílula e acende a luzinha.
            _ => Some(true),
        };
        assert_eq!(guardado, esperado, "{id} dispensado");
        if self.b.defeito.is_none() {
            self.como_antes();
        }
    }
}

fn pasta(nome: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("rustinho-024-filtro-{nome}-{}", crate::tempo::novo_id()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn agora(b: &Banco, ha: &str) -> String {
    b.conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?1)", [ha], |l| l.get(0)).unwrap()
}

/// O Rustinho caiu na abertura 1 e está na 2.
const QUEDA: &str = "DELETE FROM programa_abertura;
    INSERT INTO programa_abertura (numero, aberta_em, aberta_ms, limpa) VALUES
        (1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-9 hours'), 1000, 0),
        (2, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), 2000, 0);";

fn entrou(caixa: &str, chave: &str) -> String {
    format!(
        "INSERT INTO caixa_aprovacao (resumo, chave, conta, tipo, json) VALUES ('r-{chave}', '{chave}', 'conta',
             'atendente', json_object('atendente', json_object('dispositivo', '{caixa}', 'nome', 'Caixa 3')));
         INSERT INTO auditoria (id, quando, usuario_id, dispositivo, acao, entidade, entidade_id, detalhes)
              SELECT 'a-{chave}', '2026-12-23T10:00:00Z', 'ana', valor, 'aprovar_caixa', 'caixa', '{chave}', '[]'
                FROM config WHERE chave = 'dispositivo_id';"
    )
}

fn lote(id: &str, tipo: &str, hora: u32) -> String {
    format!(
        "INSERT INTO xml_lote (id, tipo, quando) VALUES ('{id}', '{tipo}', '2026-12-20T{hora}:00:00Z');
         INSERT INTO xml_lote_item (lote_id, ordem, pendencia_id, acao, caminho)
              VALUES ('{id}', 0, 'p-{id}', 'ligar', 'codigo_fornecedor');"
    )
}

fn usuario(id: &str, nome: &str, ativo: i64) -> String {
    format!(
        "INSERT INTO usuario (id, nome, senha_hash, gerente, ativo, criado_em, atualizado_em, dispositivo)
         VALUES ('{id}', '{nome}', 'hash', 1, {ativo}, '2026-12-01', '2026-12-01', 'd1');"
    )
}

/// Uma loja com quase tudo por fazer de uma vez.
fn quase_tudo() -> Cena {
    let mut c = Cena::nova(Banco::em_memoria().unwrap(), "ana");
    let quando = agora(&c.b, "-1 minutes");
    let marcas = [
        ("codigos_bloqueio", "copia".to_string()),
        ("sync_outra_loja", json!({ "nome": "Balcão 9", "endereco": "10.0.0.9", "quando": quando }).to_string()),
        ("sync_quebradas", "1".into()),
        ("sync_ligado", "1".into()),
        (&*format!("{}:d3", crate::sync::CHAVE_P4_DESCONHECIDOS), "2".into()),
        ("backup_ultimo", agora(&c.b, "-3 days")),
        ("backup_nuvem", "1".into()),
        ("backup_nuvem_ultimo", agora(&c.b, "-3 days")),
        (backup::RESTAURACAO_INTERROMPIDA, json!({ "quando": quando }).to_string()),
        (backup::GAVETA_DA_RESTAURACAO, json!({ "quando": quando, "sessoes": ["s1"], "deOutro": ["s2"] }).to_string()),
    ]
    .map(|(chave, valor)| (chave.to_string(), valor));
    for (chave, valor) in marcas {
        config::gravar(&c.b.conn, &chave, &valor).unwrap();
    }
    let disp = c.b.dispositivo.clone();
    let contas: String = (0..80)
        .map(|i| format!("INSERT INTO conta_evento VALUES ('r{i}', 'c{i}', 1, '', 'criacao', '{{}}', '2026-12-01');"))
        .collect();
    c.sql(&format!(
        "{ana}{bruno}{QUEDA}{novas}{certezas}{entrou}{contas}
         INSERT INTO operacao_feita (chave, comando, usuario_id, pedido, resultado, feita_em, abertura, entregue)
              VALUES (x'01', 'venda_concluir', 'ana', x'01', '{{}}', strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-8 hours'),
                      1, 0);
         INSERT INTO senha_situacao (usuario_id, hash, gerente, problema, avaliada_em)
              VALUES ('ana', 'hash', 1, 'curta', '2026-12-01');
         INSERT INTO trabalho (id, usuario_id, dispositivo_origem, tipo, titulo, estado_json, resumo_sha256, criado_em,
                               atualizado_em, atualizado_ms, guardado_aqui_ms)
              VALUES ('t1', 'bruno', '{disp}', 'peca', 'Vela', '{{}}', '', '2026-12-01', '2026-12-01', 1, 1);
         INSERT INTO conta_receber (id, cliente_id, valor, vencimento, criado_em, dispositivo)
              VALUES ('cr', 'c1', 100, date('now', 'localtime'), '2026-12-01', 'd1');
         INSERT INTO conta_pagar (id, valor, vencimento, criado_em, dispositivo)
              VALUES ('cp', 100, date('now', 'localtime'), '2026-12-01', 'd1');
         INSERT INTO cheque (id, valor, bom_para, situacao, criado_em, dispositivo)
              VALUES ('q1', 100, date('now', 'localtime', '-1 days'), 'carteira', '2026-12-01', 'd1');
         INSERT INTO encomenda (id, numero, descricao, quantidade, situacao, criado_em, atualizado_em, dispositivo)
              VALUES ('e1', 12, 'Farol', 1000, 'aberta', '2026-12-01', '2026-12-01', '{disp}'),
                     ('e2', 12, 'Farol', 1000, 'aberta', '2026-12-01', '2026-12-01', 'd2');
         INSERT INTO ordem_servico (id, numero, dispositivo, caixa_nome, situacao, previsao, criado_em, atualizado_em)
              VALUES ('o1', 1, 'd1', 'Caixa 1', 'pronta', NULL, '2026-12-01', '2026-12-01'),
                     ('o2', 2, 'd1', 'Caixa 1', 'aprovada', '2026-12-01', '2026-12-01', '2026-12-01');
         INSERT INTO sync_conflito (id, tabela, chave, ficou, perdeu, dispositivo, quando)
              VALUES (7, 'pessoa', '[\"x\"]', '{{}}', '{{}}', 'd2', '2026-12-01');
         INSERT INTO vale (id, numero, dispositivo, caixa_nome, valor, criado_em, acertado)
              VALUES ('v1', 31, 'd1', 'Caixa 1', 3000, '2026-12-01', 500);
         INSERT INTO produto (id, codigo, nome, criado_em, atualizado_em, dispositivo)
              VALUES ('a', '10', 'Vela', '2026-12-01', '2026-12-01', 'd1'),
                     ('b', '10', 'Farol', '2026-12-01', '2026-12-01', 'd1'),
                     ('c', '', 'Correia', '2026-12-01', '2026-12-01', 'd1');
         INSERT INTO compra (id, situacao, xml, autorizacao, criado_em, dispositivo)
              VALUES ('n1', 'rascunho', '<nfe/>', 'pendente', '2026-12-01', 'd1');
         INSERT INTO xml_pendencia_identificacao (id, descricao) VALUES ('x', 'Vela');
         INSERT INTO sync_par (dispositivo, nome, esquema, compativel_em, sincronizado_em)
              VALUES ('d3', 'Balcão 3', 99, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                      strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-30 hours')),
                     ('d4', 'Balcão 4', 10, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                      strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
         INSERT INTO alteracao (id, tabela, chave, operacao, dispositivo, quando)
              VALUES ('m1', 'pessoa', 'x', 'gravar', '{disp}', '{ha_5_horas}');
         INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em)
              VALUES ('s1', '{disp}', 'Caixa 1', '2026-12-01');",
        ana = usuario("ana", "Ana", 1),
        bruno = usuario("bruno", "Bruno", 0),
        novas = lote("l1", "novas", 10),
        certezas = lote("l2", "certezas", 10),
        entrou = entrou("disp3", "c3"),
        ha_5_horas = agora(&c.b, "-5 hours"),
    ));
    c.b.conn
        .execute(
            "INSERT INTO sync_pendencia (lado, par, origem, alteracao_id, motivo, detalhe, criado_em, atualizado_em)
             VALUES ('nao_enviada', 'd3', 'd3', 'a0', 'erro_aplicacao', ?1, '2026-12-01', '2026-12-01'),
                    ('recebida', 'd3', 'd3', 'a1', 'erro_aplicacao', ?1, '2026-12-01', '2026-12-01')",
            ["Não coube aqui."],
        )
        .unwrap();
    let espera = crate::compras::espera::Nota::nova(
        json!({ "chave": "", "numero": "1", "destinatarioDocumento": "12345678000195" }),
        &crate::arquivos::Xml { nome: "n.xml".into(), caminho: "/nao/existe/n.xml".into(), ..Default::default() },
    );
    let (conn, arquivo) = (&c.b.conn, ["/nao/existe/a.xml".to_string()]);
    crate::compras::espera::esperar_o_cnpj(conn, &disp, "ana", &arquivo).unwrap();
    crate::compras::espera::depois_de_importar(conn, &disp, "ana", &[], vec![espera.unwrap()], &[]).unwrap();
    // Guardar o rascunho marca o caixa como em uso; a queda é a de antes.
    assert!(c.aviso("fechamento_inesperado.1").is_some());
    c
}

/// Uma loja num arquivo (a troca de dados é acompanhada pelo arquivo), com o que não cabe na de cima.
fn com_a_troca(pasta: &std::path::Path) -> Cena {
    let arquivo = pasta.join("rustinho.db");
    let c = Cena::nova(Banco::abrir(&arquivo).unwrap(), "ana");
    c.sql(&(usuario("ana", "Ana", 1) + QUEDA));
    config::gravar(&c.b.conn, "sync_atrasadas", "1").unwrap();
    c
}

/// A busca dos dados dos outros caixas caiu e voltou.
fn caiu_e_voltou(pasta: &std::path::Path, quando: &str) {
    crate::supervisao::fingir(&pasta.join("rustinho.db"), "puxada", |t| {
        (t.parada, t.esperando, t.ultima_queda) = (false, false, Some(Instant::now()));
        t.ultima_queda_em = quando.into();
    });
}

fn da_loja_sem_gerente() -> Cena {
    let (outro, b) = (Banco::em_memoria().unwrap(), Banco::em_memoria().unwrap());
    crate::faixas::para_testes::configurar_da_beta(&outro, "Caixa 1", "1234");
    let raiz = crate::troca::protocolo4::guardado::raiz(&outro.conn).unwrap().unwrap();
    let quem = crate::faixas::para_testes::configurar(&b, "Caixa 9", 0);
    crate::troca::protocolo4::guardado::fixar_raiz(&b.conn, &raiz).unwrap();
    Cena::nova(b, &quem)
}

/// Uma operadora que não entra há 170 dias.
fn com_a_conta_parada() -> Cena {
    let b = Banco::em_memoria().unwrap();
    let (quem, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let c = Cena::nova(b, &quem);
    c.sql(&usuario("bia", "Bia", 1));
    c.sql(
        "UPDATE usuario SET gerente = 0 WHERE id = 'bia';
         INSERT INTO conta_uso (usuario_id, tipo, dia) VALUES ('bia', 'uso', date('now', 'localtime', '-170 days')),
                                                              ('bia', 'aviso', date('now', 'localtime'));",
    );
    c
}

fn do_caixa_por_aprovar(pasta: &std::path::Path) -> Cena {
    let arquivo = pasta.join("aprovar.db");
    let (b, quem) = crate::sync::apoio_beta::loja_beta_em_arquivo(&arquivo, "Caixa 2");
    crate::sync::apoio_beta::ficar_por_aprovar(&arquivo, &b);
    Cena::nova(b, &quem)
}

fn em_modo_seguro(pasta: &std::path::Path) -> Cena {
    let arquivo = pasta.join("defeito.db");
    drop(Banco::abrir(&arquivo).unwrap());
    crate::testes_modo_seguro::estragar_lista_livre(&arquivo);
    let b = Banco::abrir(&arquivo).unwrap();
    assert!(b.em_modo_seguro());
    Cena { b, quem: "ana".into() }
}

#[test]
fn cada_aviso_obedece_a_quem_o_ve() {
    let pasta = pasta("todos");
    let mut vistos = quase_tudo().percorrer();
    let mut da_troca = com_a_troca(&pasta);
    caiu_e_voltou(&pasta, "2026-12-23T10:00:00Z");
    vistos.extend(da_troca.percorrer());
    for parada in [false, true] {
        crate::supervisao::fingir(&pasta.join("rustinho.db"), "puxada", |t| {
            (t.parada, t.esperando) = (parada, !parada);
        });
        vistos.extend(da_troca.percorrer());
    }
    vistos.extend(da_loja_sem_gerente().percorrer());
    vistos.extend(com_a_conta_parada().percorrer());
    let mut relogio = com_a_conta_parada();
    let conn = &relogio.b.conn;
    sem_uso::relogio::anotar(conn).unwrap();
    conn.execute("UPDATE config SET valor=json_set(valor,'$.maior.ms',json_extract(valor,'$.maior.ms')+2*86400000) WHERE chave=?1", [sem_uso::relogio::CHAVE]).unwrap();
    assert!(sem_uso::relogio::anotar(conn).unwrap());
    vistos.extend(relogio.percorrer());
    assert!(sem_uso::relogio::em_pausa(&relogio.b.conn).unwrap());
    vistos.extend(do_caixa_por_aprovar(&pasta).percorrer());
    vistos.extend(em_modo_seguro(&pasta).percorrer());
    let todos: BTreeSet<&str> = REGRAS.iter().map(|r| r.id).collect();
    assert_eq!(vistos, todos, "todo aviso de `REGRAS` precisa de uma situação neste teste");
    drop(da_troca);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// A notícia escondida sai para quem a escondeu, e só naquela ocorrência: outra pessoa ainda a vê, e outro lote aparece. A
/// tela que diz a marca do que mostrava não leva junto a notícia que chegou depois.
#[test]
fn a_noticia_escondida_e_de_quem_escondeu_e_daquela_ocorrencia() {
    let mut c = Cena::nova(Banco::em_memoria().unwrap(), "ana");
    c.sql(&(usuario("ana", "Ana", 1) + &usuario("caio", "Caio", 1) + &lote("l1", "certezas", 10)));
    c.comando("aviso_esconder", json!({ "id": "xml_certezas" })).unwrap();
    assert_eq!(c.aviso("xml_certezas"), None);
    c.quem = "caio".into();
    assert!(c.aviso("xml_certezas").is_some(), "o Caio ainda não viu");
    c.quem = "ana".into();
    c.sql(&lote("l2", "certezas", 11));
    assert_eq!(c.aviso("xml_certezas").expect("outro lote, outra notícia")["marca"], "lote:l2");
    c.comando("aviso_esconder", json!({ "id": "xml_certezas", "marca": "lote:l1" })).unwrap();
    assert!(c.aviso("xml_certezas").is_some(), "o que ela escondeu foi o lote de antes");
}

/// A troca que caiu e voltou de novo, depois, é outra notícia: a dispensa da primeira não cala a segunda.
#[test]
fn a_troca_que_voltou_outra_vez_e_outra_noticia() {
    let pasta = pasta("voltou");
    let mut c = com_a_troca(&pasta);
    caiu_e_voltou(&pasta, "2026-12-23T10:00:00Z");
    c.comando("aviso_dispensar", json!({ "id": "troca_voltou" })).unwrap();
    assert_eq!(c.aviso("troca_voltou"), None);
    caiu_e_voltou(&pasta, "2026-12-23T15:00:00Z");
    assert!(c.aviso("troca_voltou").is_some(), "caiu e voltou outra vez");
    drop(c);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// O mesmo computador aprovado duas vezes pela mesma pessoa é uma notícia só, a mais nova: escondida, não sobra a de antes.
#[test]
fn o_computador_aprovado_de_novo_e_uma_noticia_so() {
    let mut c = Cena::nova(Banco::em_memoria().unwrap(), "ana");
    c.sql(&(usuario("ana", "Ana", 1) + &entrou("disp3", "c3") + &entrou("disp3", "c6")));
    let novos = c.avisos().into_iter().filter(|a| a["id"] == "caixa_entrou.disp3").collect::<Vec<_>>();
    assert_eq!(novos.iter().map(|a| a["marca"].clone()).collect::<Vec<_>>(), [json!("c6")]);
    assert_eq!(novos[0]["juntos"], Value::Null, "é um caixa só");
    c.comando("aviso_esconder", json!({ "id": "caixa_entrou.disp3" })).unwrap();
    assert_eq!(c.aviso("caixa_entrou.disp3"), None);
}

/// No modo seguro, uma marca que não se lê não cala o aviso do defeito.
#[test]
fn no_modo_seguro_a_marca_ilegivel_nao_cala_o_aviso() {
    let mut c = Cena::nova(Banco::em_memoria().unwrap(), "ana");
    config::gravar(&c.b.conn, "backup_ultimo", &agora(&c.b, "-3 days")).unwrap();
    // Ler o valor desta marca dá erro.
    c.sql(
        "ALTER TABLE config RENAME TO config_de_verdade;
         CREATE VIEW config AS SELECT chave, CASE WHEN chave = 'aviso_minimizado.backup'
             THEN abs(-9223372036854775807 - 1) ELSE valor END AS valor FROM config_de_verdade;
         INSERT INTO config_de_verdade (chave, valor) VALUES ('aviso_minimizado.backup', '1');",
    );
    assert!(c.comando("avisos_do_dia", json!({})).is_err(), "a marca não se lê");
    let avisos = c.comando_com("avisos_do_dia", json!({}), Some("defeito")).unwrap();
    let ids: Vec<&Value> = avisos.as_array().unwrap().iter().map(|a| &a["id"]).collect();
    assert_eq!(ids, ["banco_defeito"]);
}

/// Uma origem para gravar e medir os 45 minutos, inclusive na troca de
/// segundo. O relógio da conexão de teste anda só quando o teste manda.
#[test]
fn a_dispensa_usa_o_mesmo_relogio_do_inicio_ao_fim() {
    use rusqlite::functions::FunctionFlags;
    use std::sync::{
        atomic::{AtomicI64, Ordering},
        Arc,
    };

    let mut cena = quase_tudo();
    let id = "nao_enviadas.d3";
    let aviso = cena.aviso(id).unwrap();
    let segundos = Arc::new(AtomicI64::new(0));
    let leitura = Arc::clone(&segundos);
    let sqlite = Connection::open_in_memory().unwrap();
    cena.b
        .conn
        .create_scalar_function("strftime", 2, FunctionFlags::SQLITE_UTF8, move |args| {
            let formato = args.get::<String>(0)?;
            let valor = args.get::<Option<String>>(1)?;
            let deslocamento = format!("{} seconds", leitura.load(Ordering::SeqCst));
            sqlite.query_row(
                "SELECT CASE WHEN ?2='now' THEN strftime(?1, '2027-01-01T08:44:18.999Z', ?3)
                         ELSE strftime(?1, ?2) END",
                rusqlite::params![formato, valor, deslocamento],
                |r| r.get::<_, Option<String>>(0),
            )
        })
        .unwrap();
    let r = cena.comando("aviso_dispensar", json!({"id":id,"marca":aviso["marca"]})).unwrap();
    assert_eq!(r["dispensado"], true);
    for (tempo, esperado) in [(0, true), (1, true), (2699, true), (2700, false), (-1, false)] {
        segundos.store(tempo, Ordering::SeqCst);
        assert_eq!(cena.aviso(id).unwrap()["guardado"], esperado, "{id} após {tempo} s");
    }
}
