//! 024 T004 (`04` §2.2 e §2.3): dispensar um aviso, pelos comandos que as telas usam. O tempo passa mudando a hora
//! gravada na dispensa. O modo seguro está em `src/servico/avisos/testes_dispensa.rs`.

use std::path::PathBuf;

use rustinho_nucleo::Servico;
use serde_json::{json, Value};

const SENHA: &str = "balcao-azul-2026";

struct Loja {
    s: Option<Servico>,
    pasta: PathBuf,
}

impl Drop for Loja {
    fn drop(&mut self) {
        self.s.take();
        let _ = std::fs::remove_dir_all(&self.pasta);
    }
}

impl Loja {
    /// Ana (gerente) e Bruno; quem fica conectada é a Ana.
    fn nova() -> Loja {
        let pasta = std::env::temp_dir().join(format!("rustinho-024-t004-{}", rustinho_nucleo::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let mut l = Loja { s: None, pasta };
        l.abrir();
        let inicio = json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA });
        l.ok("configurar_inicio", inicio);
        l.ok("entrega_confirmar", json!({}));
        let bruno = json!({ "nome": "Bruno", "senha": SENHA, "senha2": SENHA, "gerente": false, "ativo": true,
                            "chaveOperacao": "bruno" });
        l.ok("usuario_salvar", bruno);
        l.ok("entrega_confirmar", json!({}));
        l
    }

    fn abrir(&mut self) {
        self.s = Some(Servico::abrir(&self.pasta.join("rustinho.db")).unwrap());
    }

    /// Fecha e abre o Rustinho, e a pessoa entra de novo.
    fn reabrir(&mut self, nome: &str) {
        self.s.take();
        self.abrir();
        self.entrar(nome);
    }

    fn entrar(&mut self, nome: &str) {
        let lista = self.ok("usuarios_entrada", json!({}));
        let quem = lista.as_array().unwrap().iter().find(|u| u["nome"] == nome).unwrap()["id"].clone();
        self.ok("sair", json!({}));
        self.ok("entrar", json!({ "id": quem, "senha": SENHA }));
    }

    fn chamar(&mut self, comando: &str, dados: Value) -> Value {
        serde_json::from_str(&self.s.as_mut().unwrap().chamar(comando, &dados.to_string())).unwrap()
    }

    fn ok(&mut self, comando: &str, dados: Value) -> Value {
        let r = self.chamar(comando, dados);
        assert_eq!(r["ok"], true, "{comando}: {r}");
        r["dados"].clone()
    }

    fn sql(&self, sql: &str) {
        let c = rusqlite::Connection::open(self.pasta.join("rustinho.db")).unwrap();
        c.busy_timeout(std::time::Duration::from_secs(10)).unwrap();
        rustinho_nucleo::banco::registrar_funcoes(&c).unwrap();
        c.pragma_update(None, "foreign_keys", false).unwrap();
        c.execute_batch(sql).unwrap();
    }

    /// Todas as dispensas foram há `ha` ("-44 minutes").
    fn passou(&self, ha: &str) {
        self.sql(&format!(
            "UPDATE aviso_dispensado SET dispensado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '{ha}');"
        ));
    }

    fn avisos(&mut self) -> Vec<Value> {
        self.ok("avisos_do_dia", json!({})).as_array().expect("a lista, como as telas de hoje leem").clone()
    }

    fn aviso(&mut self, id: &str) -> Option<Value> {
        self.avisos().into_iter().find(|a| a["id"] == id)
    }

    /// "na tela", "guardado" (dispensado e por resolver) ou "fora".
    fn onde(&mut self, id: &str) -> &'static str {
        match self.aviso(id).map(|a| a["guardado"].clone()) {
            Some(Value::Bool(false)) => "na tela",
            Some(Value::Bool(true)) => "guardado",
            None => "fora",
            outro => panic!("{outro:?}"),
        }
    }

    /// Dispensa do jeito que a tela faz: o `id` e a `marca` do aviso que está nela.
    fn dispensar(&mut self, id: &str) -> Value {
        let marca = self.aviso(id).unwrap_or_else(|| panic!("falta {id}"))["marca"].clone();
        self.ok("aviso_dispensar", json!({ "id": id, "marca": marca }))["dispensado"].clone()
    }

    fn dispensados(&mut self) -> Value {
        let r = self.ok("avisos_do_dia", json!({ "comDispensados": true }));
        assert!(r["avisos"].is_array(), "{r}");
        r["dispensados"].clone()
    }
}

/// Um aviso de cada classe: pede ação, do dia, notícia (dois lotes) e só informa.
const ACAO: &str = "encomendas_numero_repetido";
const DIA: &str = "encomendas";
const NOTICIA: &str = "xml_certezas";
const INFORMA: &str = "referencias_atrasadas";

fn encomenda(id: &str) -> String {
    format!(
        "INSERT INTO encomenda (id, numero, descricao, quantidade, situacao, criado_em, atualizado_em, dispositivo)
         VALUES ('{id}', 12, 'Farol', 1000, 'aberta', '2026-12-01', '2026-12-01', '{id}');"
    )
}

fn lote(id: &str, hora: u32) -> String {
    format!(
        "INSERT INTO xml_lote (id, tipo, quando) VALUES ('{id}', 'certezas', '2026-12-20T{hora}:00:00Z');
         INSERT INTO xml_lote_item (lote_id, ordem, pendencia_id, acao, caminho)
              VALUES ('{id}', 0, 'p-{id}', 'ligar', 'codigo_fornecedor');"
    )
}

fn loja_com_avisos() -> Loja {
    let mut l = Loja::nova();
    l.sql(&format!(
        "{}{}{}
         UPDATE encomenda SET dispositivo = (SELECT valor FROM config WHERE chave = 'dispositivo_id') WHERE id = 'e1';
         INSERT OR REPLACE INTO config (chave, valor) VALUES ('sync_atrasadas', '1');",
        encomenda("e1"),
        encomenda("e2"),
        lote("l1", 10)
    ));
    for (id, classe) in [(ACAO, "acao"), (DIA, "dia"), (NOTICIA, "noticia"), (INFORMA, "informa")] {
        let a = l.aviso(id).unwrap_or_else(|| panic!("falta {id}"));
        assert_eq!((&a["classe"], &a["guardado"]), (&json!(classe), &json!(false)), "{id}");
    }
    l
}

#[test]
fn t004_o_que_pede_acao_volta_em_45_minutos() {
    let mut l = loja_com_avisos();
    assert_eq!(l.dispensar(ACAO), true);
    assert_eq!(l.onde(ACAO), "guardado", "sai da tela, mas não está resolvido: acende a luzinha");
    l.passou("-44 minutes");
    assert_eq!(l.onde(ACAO), "guardado", "44 minutos: ainda não volta");
    l.passou("-45 minutes");
    assert_eq!(l.onde(ACAO), "na tela", "45 minutos: volta");
    // Dispensado de novo, conta de novo.
    assert_eq!(l.dispensar(ACAO), true);
    assert_eq!(l.onde(ACAO), "guardado");
    // Resolvido, some das duas.
    l.sql("UPDATE encomenda SET situacao = 'cancelada' WHERE id = 'e2';");
    assert_eq!(l.onde(ACAO), "fora");
}

/// Decisão do dono (25/12/2026, T161): o lembrete do dia volta em 45 minutos, como tudo o que continua por resolver. A
/// virada do dia não encurta nem alonga esse tempo.
#[test]
fn t161_o_do_dia_volta_em_45_minutos() {
    let mut l = loja_com_avisos();
    assert_eq!(l.dispensar(DIA), true);
    assert_eq!(l.onde(DIA), "guardado");
    l.passou("-44 minutes");
    assert_eq!(l.onde(DIA), "guardado", "44 minutos: ainda não volta");
    l.passou("-45 minutes");
    assert_eq!(l.onde(DIA), "na tela", "45 minutos: volta, sem esperar o dia seguinte");
    // Dispensado antes da meia-noite: a ocorrência é a de ontem, e o prazo continua o mesmo.
    assert_eq!(l.dispensar(DIA), true);
    l.sql("UPDATE aviso_dispensado SET marca = date(marca, '-1 day');");
    l.passou("-44 minutes");
    assert_eq!(l.onde(DIA), "guardado", "a meia-noite não o traz antes da hora");
    l.passou("-45 minutes");
    assert_eq!(l.onde(DIA), "na tela", "e não o segura depois dela");
    // Fechar e abrir não muda a conta.
    l.dispensar(DIA);
    l.passou("-10 minutes");
    l.reabrir("Ana");
    assert_eq!(l.onde(DIA), "guardado");
    l.passou("-45 minutes");
    assert_eq!(l.onde(DIA), "na tela");
}

/// A notícia (no clique) e a que só informa (quando os 5 segundos passam) não voltam naquela ocorrência: nem em 45
/// minutos, nem no dia seguinte, nem fechando e abrindo. Outra ocorrência aparece.
#[test]
fn t004_a_noticia_nao_volta_naquela_ocorrencia() {
    let mut l = loja_com_avisos();
    for id in [NOTICIA, INFORMA] {
        assert_eq!(l.dispensar(id), true);
        for ha in ["-1 seconds", "-46 minutes", "-1 days", "-400 days"] {
            l.passou(ha);
            assert_eq!(l.onde(id), "fora", "{id} {ha}");
        }
    }
    l.reabrir("Ana");
    assert_eq!((l.onde(NOTICIA), l.onde(INFORMA)), ("fora", "fora"));

    // Um lote novo é outra notícia.
    l.sql(&lote("l2", 11));
    let nova = l.aviso(NOTICIA).expect("outro lote, outra notícia");
    assert_eq!(nova["marca"], "lote:l2");
    // O clique na pílula do lote de antes, que ainda estava na tela, não leva a nova junto.
    l.ok("aviso_dispensar", json!({ "id": NOTICIA, "marca": "lote:l1" }));
    assert_eq!(l.onde(NOTICIA), "na tela");
    assert_eq!(l.dispensar(NOTICIA), true);
    assert_eq!(l.onde(NOTICIA), "fora");
    // O lote novo saiu do banco: o de antes já tinha sido dispensado, e continua assim.
    l.sql("DELETE FROM xml_lote_item WHERE lote_id = 'l2'; DELETE FROM xml_lote WHERE id = 'l2';");
    assert_eq!(l.onde(NOTICIA), "fora", "a dispensa do lote de antes não se perdeu");
}

#[test]
fn t004_a_dispensa_e_de_quem_clicou() {
    let mut l = loja_com_avisos();
    for id in [ACAO, DIA, NOTICIA, INFORMA] {
        l.dispensar(id);
    }
    l.ok("aviso_dispensar", json!({ "id": "tela.entrega_atrasada" }));
    l.entrar("Bruno");
    for id in [ACAO, DIA, NOTICIA, INFORMA] {
        assert_eq!(l.onde(id), "na tela", "o Bruno vê o que a Ana dispensou: {id}");
    }
    assert_eq!(l.dispensados(), json!([]));
    // A Ana fecha e abre: continua dispensado, até completar o tempo.
    l.reabrir("Ana");
    assert_eq!([ACAO, DIA, NOTICIA, INFORMA].map(|id| l.onde(id)), ["guardado", "guardado", "fora", "fora"]);
    assert_eq!(l.dispensados(), json!(["tela.entrega_atrasada"]));
}

/// A `venda` do `caixa` espera há `minutos` um registro que não chegou. Sem caixa: ninguém sabe de quem ela é.
fn esperando(l: &Loja, venda: &str, caixa: &str, minutos: i64) {
    l.sql(&format!(
        "INSERT INTO alteracao (id, tabela, chave, operacao, dados, dispositivo, quando)
         SELECT 'alt-{venda}', 'venda', json_array('{venda}'), 'gravar', '{{}}', '{caixa}', '2026-12-01T10:00:00Z'
          WHERE '{caixa}' <> '';
         INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde)
         VALUES ('venda', json_array('{venda}'), 'pessoa', '[\"p\"]', 'esperando',
                 strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-{minutos} minutes'));"
    ));
}

/// Um registro que nunca chega não esconde os outros para sempre: do mesmo caixa, só fica calado o que já esperava quando a
/// pessoa dispensou. O que começou a esperar depois do gesto aparece ao completar as 24 horas.
#[test]
fn o_atraso_que_comeca_depois_do_gesto_aparece_mesmo_com_um_antigo_parado() {
    const DIA_EM_MINUTOS: i64 = 24 * 60;
    let mut l = loja_com_avisos();
    esperando(&l, "preso", "caixa-2", 30 * DIA_EM_MINUTOS);
    assert_eq!(l.dispensar(INFORMA), true);
    // A pessoa dispensou há 25 horas. Meia hora antes, outra venda do mesmo caixa já esperava: no mesmo dia não volta.
    l.passou("-25 hours");
    esperando(&l, "ja-esperava", "caixa-2", 25 * 60 + 30);
    assert_eq!(l.onde(INFORMA), "fora", "já esperava na hora do gesto");
    // Esta começou meia hora depois do gesto: a pessoa nunca a viu.
    esperando(&l, "nova", "caixa-2", 24 * 60 + 30);
    assert_eq!(l.onde(INFORMA), "na tela", "um atraso que começou depois do gesto");
    // Dispensado de novo, vale para as três, e a próxima aparece de novo.
    assert_eq!(l.dispensar(INFORMA), true);
    assert_eq!(l.onde(INFORMA), "fora");
    l.sql(
        "UPDATE sync_referencia SET desde = strftime('%Y-%m-%dT%H:%M:%SZ', desde, '-10 days');
         UPDATE aviso_dispensado SET marca = strftime('%Y-%m-%dT%H:%M:%SZ', marca, '-10 days'),
             dispensado_em = strftime('%Y-%m-%dT%H:%M:%SZ', dispensado_em, '-10 days')
          WHERE aviso = 'referencias_atrasadas';",
    );
    assert_eq!(l.onde(INFORMA), "fora", "dez dias depois, sem nada novo, continua dispensado");
    esperando(&l, "outra", "caixa-2", 25 * 60);
    assert_eq!(l.onde(INFORMA), "na tela", "dez dias depois, outro atraso");
}

/// Sem saber de qual caixa é, aparece, ainda que já houvesse um registro sem origem no aviso dispensado. E se o relógio
/// voltou para antes do gesto, não dá para dizer o que já esperava: só ficam calados os que estavam no aviso.
#[test]
fn na_duvida_o_atraso_aparece() {
    let mut l = loja_com_avisos();
    esperando(&l, "s1", "", 60 * 60);
    assert_eq!(l.dispensar(INFORMA), true);
    assert_eq!(l.onde(INFORMA), "fora");
    esperando(&l, "s2", "", 50 * 60);
    assert_eq!(l.onde(INFORMA), "na tela", "pode ser de outro caixa");

    let mut l = loja_com_avisos();
    esperando(&l, "v1", "caixa-2", 60 * 60);
    assert_eq!(l.dispensar(INFORMA), true);
    esperando(&l, "v2", "caixa-2", 50 * 60);
    assert_eq!(l.onde(INFORMA), "fora");
    l.passou("+30 days");
    assert_eq!(l.onde(INFORMA), "na tela", "o relógio voltou");
}

/// Os registros atrasados na troca: a dispensa vale para o conjunto que a pessoa viu. Um registro a mais do mesmo caixa, que
/// já esperava e completa as 24 horas depois, não traz o aviso de volta; o atraso de outro caixa traz; e, resolvidos os vistos, um atraso
/// novo do mesmo caixa também.
#[test]
fn os_atrasos_do_mesmo_caixa_nao_trazem_o_aviso_de_volta() {
    let mut l = loja_com_avisos();
    let atraso = |l: &Loja, venda: &str, caixa: &str, horas: i64| esperando(l, venda, caixa, horas * 60);
    atraso(&l, "v1", "caixa-2", 60);
    atraso(&l, "v2", "caixa-2", 50);
    assert_eq!(l.onde(INFORMA), "na tela");
    assert_eq!(l.dispensar(INFORMA), true);
    assert_eq!(l.onde(INFORMA), "fora");

    // Mais um do mesmo caixa completou as 24 horas: é o mesmo caso.
    atraso(&l, "v3", "caixa-2", 40);
    assert_eq!(l.onde(INFORMA), "fora", "o mesmo caixa não traz o aviso de volta");
    // Outro caixa: aparece, e dispensado de novo vale para os dois.
    atraso(&l, "v4", "caixa-3", 35);
    assert_eq!(l.onde(INFORMA), "na tela", "o atraso de outro caixa não fica escondido");
    assert_eq!(l.dispensar(INFORMA), true);
    atraso(&l, "v5", "caixa-2", 30);
    atraso(&l, "v6", "caixa-3", 29);
    assert_eq!(l.onde(INFORMA), "fora");
    // De quem não se sabe a origem: na dúvida, aparece.
    atraso(&l, "v7", "", 28);
    assert_eq!(l.onde(INFORMA), "na tela", "sem saber de qual caixa é, aparece");
    assert_eq!(l.dispensar(INFORMA), true);
    assert_eq!(l.onde(INFORMA), "fora");

    // Os vistos se resolveram; o atraso que vier depois, até do mesmo caixa, é outro caso.
    l.sql("DELETE FROM sync_referencia;");
    atraso(&l, "v8", "caixa-2", 25);
    assert_eq!(l.onde(INFORMA), "na tela", "outro atraso, depois de o primeiro acabar");
    // A outra pessoa não dispensou nada.
    l.entrar("Bruno");
    assert_eq!(l.onde(INFORMA), "na tela");
}

/// O relógio do computador voltou para antes da dispensa: não se sabe quanto tempo passou, e o aviso aparece.
#[test]
fn t004_com_o_relogio_recuado_o_aviso_aparece() {
    let mut l = loja_com_avisos();
    for id in [ACAO, DIA] {
        l.dispensar(id);
    }
    l.ok("aviso_dispensar", json!({ "id": "tela.entrega_atrasada" }));
    l.passou("+10 minutes");
    assert_eq!((l.onde(ACAO), l.onde(DIA)), ("na tela", "na tela"));
    assert_eq!(l.dispensados(), json!([]));
    // Uma hora que não se lê também não esconde nada.
    l.sql("UPDATE aviso_dispensado SET dispensado_em = 'ontem';");
    assert_eq!((l.onde(ACAO), l.onde(DIA)), ("na tela", "na tela"));
    assert_eq!(l.dispensados(), json!([]));
}

/// O que só a tela conhece (`tela.<assunto>`): o núcleo conta os mesmos 45 minutos e diz quais ainda estão no prazo.
#[test]
fn t004_os_assuntos_da_tela() {
    let mut l = loja_com_avisos();
    assert_eq!(l.dispensados(), json!([]));
    for id in ["tela.um_gerente_so", "tela.resultado_incompleto"] {
        assert_eq!(l.ok("aviso_dispensar", json!({ "id": id, "marca": "" }))["dispensado"], true);
    }
    l.dispensar(ACAO);
    let os_dois = json!(["tela.resultado_incompleto", "tela.um_gerente_so"]);
    assert_eq!(l.dispensados(), os_dois, "só os da tela: os do núcleo já vêm marcados na lista");
    l.passou("-44 minutes");
    l.reabrir("Ana");
    assert_eq!(l.dispensados(), os_dois, "também depois de fechar e abrir");
    l.passou("-45 minutes");
    assert_eq!(l.dispensados(), json!([]), "45 minutos, nunca até amanhã");
    assert!(l.avisos().iter().all(|a| !a["id"].as_str().unwrap().starts_with("tela.")), "o núcleo não inventa aviso");
}

/// A mesma situação piorou: volta na hora, mesmo dispensada.
#[test]
fn t004_o_que_piorou_de_grau_volta_na_hora() {
    let mut l = loja_com_avisos();
    let outra_loja = |origem: &str| {
        format!(
            "INSERT OR REPLACE INTO config (chave, valor) VALUES ('sync_outra_loja',
                 json_object('nome', 'Balcão 3', 'endereco', '10.0.0.4', 'origem', '{origem}',
                             'quando', strftime('%Y-%m-%dT%H:%M:%SZ', 'now')));"
        )
    };
    l.sql(&outra_loja("anuncio"));
    assert_eq!(l.aviso("outra_loja").unwrap()["categoria"], "atencao");
    assert_eq!(l.dispensar("outra_loja"), true);
    assert_eq!(l.onde("outra_loja"), "guardado");
    l.sql(&outra_loja("troca"));
    assert_eq!(l.aviso("outra_loja").unwrap()["categoria"], "critica");
    assert_eq!(l.onde("outra_loja"), "na tela", "agora tentou trocar dados: piorou");
    // Dispensada assim, e melhorou: continua guardada.
    l.dispensar("outra_loja");
    l.sql(&outra_loja("anuncio"));
    assert_eq!(l.onde("outra_loja"), "guardado");
}

/// Dispensar é só do recado: o que estava bloqueado continua bloqueado.
#[test]
fn t004_dispensar_nao_libera_bloqueio() {
    let mut l = loja_com_avisos();
    l.sql(
        "INSERT INTO sync_par (dispositivo, nome, esquema, compativel_em, sincronizado_em)
         VALUES ('d3', 'Balcão 3', 10, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));",
    );
    let antes = l.ok("os_rascunho_pode", json!({}));
    assert!(antes.to_string().contains("Balcão 3"), "um caixa desatualizado bloqueia o rascunho de OS: {antes}");
    assert_eq!(l.dispensar("compatibilidade.d3"), true);
    assert_eq!(l.onde("compatibilidade.d3"), "guardado");
    assert_eq!(l.ok("os_rascunho_pode", json!({})), antes, "continua bloqueado, com o mesmo motivo");
}

/// O Android e as telas de hoje continuam como estavam.
#[test]
fn t004_minimizar_e_esconder_continuam() {
    let mut l = loja_com_avisos();
    l.dispensar(ACAO);
    l.dispensar(DIA);
    l.ok("aviso_minimizar", json!({ "id": ACAO, "minimizado": false }));
    assert_eq!(l.aviso(ACAO).unwrap()["minimizado"], false, "abriu, mesmo dispensado");
    l.ok("aviso_minimizar", json!({ "id": ACAO, "minimizado": true }));
    assert_eq!(l.aviso(ACAO).unwrap()["minimizado"], true);
    let r = l.chamar("aviso_esconder", json!({ "id": ACAO }));
    assert_eq!(l.onde(ACAO), "guardado", "{r}");
    l.ok("aviso_esconder", json!({ "id": DIA }));
    assert_eq!(l.onde(DIA), "fora", "escondido até a meia-noite, para o computador todo");
    l.entrar("Bruno");
    assert_eq!(l.onde(DIA), "fora");
}

#[test]
fn t004_o_que_nao_esta_na_tela_nao_se_dispensa() {
    let mut l = loja_com_avisos();
    // O problema acabou enquanto a pílula saía: nada a gravar e nada a dizer.
    for id in ["troca_parada", "nao_existe"] {
        assert_eq!(l.ok("aviso_dispensar", json!({ "id": id, "marca": "" })), json!({ "dispensado": false }), "{id}");
    }
    let r = l.chamar("aviso_dispensar", json!({ "marca": "x" }));
    assert_eq!(r["ok"], false, "{r}");
    let r = l.chamar("aviso_dispensar", json!({ "id": "tela." }));
    assert_eq!(r["ok"], false, "um assunto sem nome: {r}");
    // Sem a marca, vale a do aviso que está na tela agora.
    assert_eq!(l.ok("aviso_dispensar", json!({ "id": NOTICIA })), json!({ "dispensado": true }));
    assert_eq!(l.onde(NOTICIA), "fora");
}
