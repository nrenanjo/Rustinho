//! O operador que passa 180 dias sem entrar em nenhum computador, como as telas chamam. As regras estão em
//! `cadastros::sem_uso`. Os computadores aqui trocam dados sem rede; a troca de verdade está em
//! `troca/sync/testes_p4_beta.rs`.

use super::testes_saida::{chamar, chega_a_saida, e, entrar, erro, loja, ok, operador, promover, ANA, BIA, CAIXA};
use super::testes_substituta::{conflitos, na_lista, outro_computador, recebe, substituir, trocar, NOVA};
use super::*;
use crate::cadastros::sem_uso::{self, Marca, DIA_MS, HOJE_DE_TESTE};
use crate::servico::contas_paradas::{TEXTO_JA_NAO_E_OPERADOR, TEXTO_SO_GERENTE_MANTEM};
use crate::troca::protocolo4::{acao, guardado};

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

/// O que o temporizador da tela faz de cinco em cinco minutos.
fn passa_o_tempo(s: &mut Servico) {
    ok(s, "backup_automatico", json!({}));
}

/// O programa fica aberto em cada um destes dias.
fn dias(s: &mut Servico, de: i64, ate: i64) {
    for n in de..=ate {
        no_dia(n);
        passa_o_tempo(s);
    }
}

/// A loja com a Ana (gerente) dentro e a Bia (operadora), no dia 0.
fn loja_com_bia() -> (Servico, String, String) {
    no_dia(0);
    let (mut s, ana) = loja();
    let bia = operador(&mut s, "Bia");
    (s, ana, bia)
}

/// Outro computador da loja, com os dados de `s`, sem ninguém dentro.
fn computador(s: &Servico) -> Servico {
    let mut outro = Servico::em_memoria().unwrap();
    outro.banco = outro_computador(s);
    outro
}

/// As frases dos avisos de conta parada que quem está dentro vê.
#[track_caller]
fn avisos(s: &mut Servico) -> Vec<String> {
    let lista = ok(s, "avisos_do_dia", json!({}));
    let das_contas =
        lista.as_array().unwrap().iter().filter(|a| a["id"].as_str().unwrap().starts_with("conta_parada."));
    das_contas.map(|a| a["frase"].as_str().unwrap().to_string()).collect()
}

fn aviso_do_relogio(s: &mut Servico) -> Value {
    let lista = ok(s, "avisos_do_dia", json!({}));
    lista.as_array().unwrap().iter().find(|a| a["id"] == "relogio_contas").cloned().unwrap_or(Value::Null)
}

fn confirmar_hora(s: &mut Servico) {
    let a = aviso_do_relogio(s);
    assert!(!a["alvo"].as_str().unwrap_or("").is_empty(), "{a}");
    ok(s, "aviso_resolver", json!({"id":"relogio_contas", "alvo":a["alvo"]}));
    assert_eq!(aviso_do_relogio(s), Value::Null);
}

#[test]
fn t102_recuo_direto_e_acumulado_nao_devolvem_acesso() {
    for acumulado in [true, false] {
        let (mut s, _, bia) = loja_com_bia();
        dias(&mut s, 165, 180);
        assert!(!ativo(&s, &bia));
        if acumulado {
            dias(&mut s, 179, 179);
            assert!(aviso_do_relogio(&mut s).is_null());
        }
        dias(&mut s, 178, 178);
        assert!(!ativo(&s, &bia), "a conta voltou só pelo recuo");
        let conn = &s.banco.conn;
        let estado = acao::estado_em_memoria(conn).unwrap().unwrap();
        // A linha local já está inativa. Simule a chegada da versão ativa antes
        // da reconstrução, para que o teste dependa da saída retida na pausa.
        let tx = conn.unchecked_transaction().unwrap();
        assert_eq!(tx.execute("UPDATE usuario SET ativo=1 WHERE id=?1", [&bia]).unwrap(), 1);
        assert!(ativo(&s, &bia));
        guardado::refazer_usuarios(&tx, &estado).unwrap();
        assert!(!ativo(&s, &bia), "a reconstrução devolveu o acesso durante o recuo");
        tx.rollback().unwrap();
        assert_eq!(entram(&mut s), ["Ana"]);
        assert!(!aviso_do_relogio(&mut s).is_null());
        dias(&mut s, 180, 180);
        confirmar_hora(&mut s);
        assert!(!ativo(&s, &bia));
    }
}

#[test]
fn t102_recuo_antes_de_restaurar_copia_anterior_a_saida() {
    for anotado in [false, true] {
        let (mut s, ana, bia) = loja_com_bia();
        let mut copia = computador(&s);
        assert!(ativo(&copia, &bia));
        dias(&mut s, 165, 180);
        assert!(!ativo(&s, &bia));
        no_dia(175);
        if anotado {
            s.conferir_contas_paradas();
        }
        crate::backup::testes::restaurar_contas_em_memoria(&s.banco.conn, &mut copia.banco.conn);
        copia.banco.dispositivo = s.banco.dispositivo.clone();
        assert_eq!(entram(&mut copia), ["Ana"], "a restauração reativou a pessoa");
        no_dia(180);
        entrar(&mut copia, &ana, ANA);
        confirmar_hora(&mut copia);
        assert!(!ativo(&copia, &bia), "confirmar o relógio concedeu acesso");
        dias(&mut copia, 181, 182);
        assert!(!ativo(&copia, &bia));
        manter(&mut copia, &bia);
        assert!(ativo(&copia, &bia), "o gerente decidiu manter");
    }
}

#[test]
fn t102_acao_no_aviso_antes_do_temporizador_conserva_a_pausa() {
    let mut perdidas = Vec::new();
    for cmd in ["aviso_dispensar", "aviso_minimizar", "aviso_esconder", "aviso_resolver"] {
        let (mut s, _, _) = loja_com_bia();
        dias(&mut s, 50, 50);
        no_dia(45);
        let aviso = aviso_do_relogio(&mut s);
        assert!(!aviso.is_null());
        let r = chamar(
            &mut s,
            cmd,
            json!({"id":"relogio_contas","minimizado":true,
            "alvo":aviso["alvo"],"marca":aviso["marca"]}),
        );
        assert_eq!(r["ok"], matches!(cmd, "aviso_dispensar" | "aviso_minimizar"), "{cmd} {r}");
        no_dia(50);
        if !sem_uso::relogio::em_pausa(&s.banco.conn).unwrap() {
            perdidas.push(cmd);
        } else {
            no_dia(51);
            confirmar_hora(&mut s);
        }
    }
    assert!(perdidas.is_empty(), "A suspensão não foi registrada em {perdidas:?}");
}

#[test]
fn t102_confere_troca_e_fatos_futuros_antes_de_retomar() {
    let (mut s, ana, bia) = loja_com_bia();
    let trocou = com_vizinho(&s, &ana);
    dias(&mut s, 50, 50);
    dias(&mut s, 45, 45);
    no_dia(50);
    let alvo = aviso_do_relogio(&mut s)["alvo"].clone();
    for (atraso, completa) in [(0, false), (DIA_MS + 1, true), (-DIA_MS - 1, true)] {
        trocou(&s, 50, atraso, completa);
        erro(&mut s, "aviso_resolver", json!({"id":"relogio_contas","alvo":alvo}));
        assert_eq!(aviso_do_relogio(&mut s)["alvo"], alvo);
    }
    trocou(&s, 50, 0, true);
    let mut b = computador(&s);
    no_dia(54);
    entrar(&mut b, &bia, CAIXA);
    no_dia(50);
    recebe(&b.banco, &mut s.banco, true);
    assert!(fatos(&s).contains(&"Bia uso 54".to_string()));
    erro(&mut s, "aviso_resolver", json!({"id":"relogio_contas","alvo":alvo}));
    no_dia(54);
    trocou(&s, 54, 0, true);
    confirmar_hora(&mut s);
}

#[test]
fn t102_protege_a_primeira_amostra_antes_do_acerto_do_sistema() {
    let (mut a, _, _) = loja_com_bia();
    dias(&mut a, 50, 50);
    sem_uso::relogio::PROXIMA_LEITURA_MS.with(|d| d.set(Some(-DIA_MS - 1)));
    sem_uso::relogio::proteger_recuo(&a.banco.conn).unwrap();
    assert!(sem_uso::relogio::em_pausa(&a.banco.conn).unwrap(), "perdeu a leitura inicial");
    confirmar_hora(&mut a);
}

#[test]
fn t102_troca_em_outra_conexao_antes_do_registro_do_recuo() {
    troca_antes_do_registro_do_recuo(std::ffi::OsStr::new("caixa.db"));
}

#[cfg(unix)]
#[test]
fn t102_troca_em_arquivo_com_nome_fora_de_utf8() {
    use std::os::unix::ffi::OsStrExt;
    troca_antes_do_registro_do_recuo(std::ffi::OsStr::from_bytes(b"caixa-\xff.db"));
}

fn troca_antes_do_registro_do_recuo(nome: &std::ffi::OsStr) {
    let pasta = std::env::temp_dir().join(format!("recuo-{}", crate::tempo::novo_id()));
    let db = pasta.join(nome);
    let (mut b, ana, bia) = loja_com_bia();
    let mut a = computador(&b);
    std::fs::create_dir_all(&pasta).unwrap();
    a.banco.conn.backup(rusqlite::MAIN_DB, &db, None).unwrap();
    a.banco = Banco::abrir(&db).unwrap();
    dias(&mut b, 165, 180);
    assert!(!ativo(&b, &bia));
    entrar(&mut a, &ana, ANA);
    dias(&mut a, 180, 180);
    assert!(ativo(&a, &bia));
    let mut outra = Banco::abrir(&db).unwrap();
    let independente = Banco::abrir(&pasta.join("independente.db")).unwrap();
    sem_uso::relogio::anotar(&independente.conn).unwrap();
    no_dia(177);
    let antes = a.banco.conn.total_changes();
    assert_eq!(aviso_do_relogio(&mut a)["alvo"], "");
    assert_eq!(antes, a.banco.conn.total_changes());
    no_dia(180);
    recebe(&b.banco, &mut outra, true);
    assert!(ativo(&a, &bia), "a troca desativou uma conta antes de registrar a ocorrência");
    assert!(!sem_uso::relogio::em_pausa(&independente.conn).unwrap());
    let texto = crate::config::ler(&outra.conn, sem_uso::relogio::CHAVE).unwrap().unwrap();
    let dados: Value = serde_json::from_str(&texto).unwrap();
    assert_eq!(dados["pausa"]["observado"]["local"], format!("{} 14:23", dia(177)));
    ok(&mut a, "aviso_relogio_observado", json!({}));
    assert!(ativo(&a, &bia));
    assert!(sem_uso::relogio::em_pausa(&outra.conn).unwrap());
}

#[test]
fn t102_sistema_acerta_entre_ler_e_registrar() {
    for cmd in ["aviso_relogio_observado", "backup_automatico"] {
        let (mut s, _, _) = loja_com_bia();
        dias(&mut s, 50, 50);
        no_dia(45);
        let antes = s.banco.conn.total_changes();
        let inicial = aviso_do_relogio(&mut s);
        assert_eq!(inicial["alvo"], "");
        assert_eq!(s.banco.conn.total_changes(), antes, "a leitura escreveu no banco");
        no_dia(50);
        ok(&mut s, cmd, json!({}));
        assert!(sem_uso::relogio::em_pausa(&s.banco.conn).unwrap(), "{cmd} perdeu o recuo");
        let gravado = crate::config::ler(&s.banco.conn, sem_uso::relogio::CHAVE).unwrap().unwrap();
        let dados: Value = serde_json::from_str(&gravado).unwrap();
        assert_eq!(dados["pausa"]["observado"]["local"], format!("{} 14:23", dia(45)));
        confirmar_hora(&mut s);
    }
}

#[test]
fn t102_acertar_antes_do_primeiro_clique_nao_dispensa_a_confirmacao() {
    let (mut s, _, _) = loja_com_bia();
    dias(&mut s, 50, 50);
    no_dia(45);
    let inicial = aviso_do_relogio(&mut s);
    assert_eq!(inicial["alvo"], "", "não oferecer confirmação sem registrar");
    assert_eq!(inicial["resolver"], "");
    ok(&mut s, "aviso_relogio_observado", json!({}));
    let a = aviso_do_relogio(&mut s);
    assert!(!a["alvo"].as_str().unwrap().starts_with('/'));
    assert_eq!(a["resolver"], "Confirmar");
    no_dia(50);
    erro(&mut s, "aviso_resolver", json!({"id":"relogio_contas","alvo":a["alvo"]}));
    assert!(sem_uso::relogio::em_pausa(&s.banco.conn).unwrap());
    confirmar_hora(&mut s);
    let n: i64 =
        s.banco.conn.query_row("SELECT COUNT(*) FROM auditoria WHERE acao='relogio.recuo'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
}

#[test]
fn t102_manter_de_outro_caixa_no_mesmo_dia_do_uso_conta_depois_do_acerto() {
    let (mut a, ana, bia) = loja_com_bia();
    let mut b = computador(&a);
    dias(&mut a, 165, 180);
    dias(&mut a, 177, 177);
    entrar(&mut b, &bia, CAIXA);
    recebe(&b.banco, &mut a.banco, true);
    assert!(fatos(&a).contains(&"Bia uso 177".to_string()));
    no_dia(180);
    confirmar_hora(&mut a);
    dias(&mut a, 180, 180);
    assert!(!ativo(&a, &bia), "o uso já era conhecido");
    no_dia(177);
    entrar(&mut b, &ana, ANA);
    manter(&mut b, &bia);
    no_dia(180);
    recebe(&b.banco, &mut a.banco, true);
    assert!(fatos(&a).contains(&"Bia manter 177".to_string()));
    assert!(ativo(&a, &bia), "a decisão do gerente não é a repetição de um uso");
}

#[test]
fn t102_reabrir_e_confirmar_nao_reativam_quem_saiu() {
    let (mut s, ana, bia) = loja_com_bia();
    dias(&mut s, 165, 180);
    assert!(!ativo(&s, &bia));
    let db = std::env::temp_dir().join(format!("reinicio-{}.db", crate::tempo::novo_id()));
    s.banco.conn.backup(rusqlite::MAIN_DB, &db, None).unwrap();
    drop(s);
    no_dia(177);
    let b = Banco::abrir(&db).unwrap();
    assert!(!crate::usuarios::buscar(&b.conn, &bia).unwrap().ativo, "a reabertura devolveu o acesso");
    drop(b);
    no_dia(180);
    let mut outra = Servico::abrir_para_teste(&db, false).unwrap();
    entrar(&mut outra, &ana, ANA);
    assert!(!ativo(&outra, &bia), "o reinício perdeu a pausa");
    confirmar_hora(&mut outra);
    assert!(!ativo(&outra, &bia), "a confirmação devolveu o acesso");
}

#[test]
fn t102_operador_nao_confirma_mesmo_com_hora_certa_e_alvo_atual() {
    let (mut s, _, bia) = loja_com_bia();
    dias(&mut s, 50, 50);
    dias(&mut s, 45, 45);
    no_dia(50);
    let alvo = aviso_do_relogio(&mut s)["alvo"].clone();
    assert!(!alvo.as_str().unwrap().is_empty());
    entrar(&mut s, &bia, CAIXA);
    let r = chamar(&mut s, "aviso_resolver", json!({"id":"relogio_contas", "alvo":alvo}));
    assert_eq!(r["ok"], false, "o operador confirmou o relógio");
    assert!(sem_uso::relogio::em_pausa(&s.banco.conn).unwrap());
    let tx = s.banco.conn.transaction().unwrap();
    let r = crate::servico::contas_paradas::confirmar_relogio(&tx, &s.banco.dispositivo, &bia, alvo.as_str().unwrap());
    assert!(r.is_err(), "a gravação aceitou a confirmação do operador");
    assert!(sem_uso::relogio::em_pausa(&tx).unwrap());
}

#[test]
fn t102_pausa_registra_uso_e_so_gerente_confirma() {
    let (mut s, ana, bia) = loja_com_bia();
    dias(&mut s, 50, 50);
    dias(&mut s, 45, 45);
    let aviso = aviso_do_relogio(&mut s);
    assert!(aviso["descricao"].as_str().unwrap_or("").contains("não reativa"), "{aviso}");
    let alvo = json!({"id":"relogio_contas","alvo":aviso["alvo"]});
    erro(&mut s, "aviso_resolver", alvo.clone());
    entrar(&mut s, &bia, CAIXA);
    assert!(aviso_do_relogio(&mut s).is_null());
    erro(&mut s, "aviso_resolver", alvo.clone());
    assert!(fatos(&s).contains(&"Bia uso 45".to_string()));
    no_dia(50);
    entrar(&mut s, &ana, ANA);
    erro(&mut s, "aviso_resolver", alvo.clone());
    let atual = aviso_do_relogio(&mut s);
    confirmar_hora(&mut s);
    erro(&mut s, "aviso_resolver", json!({"id":"relogio_contas","alvo":atual["alvo"]}));
    for acao in ["relogio.recuo", "relogio.confirmar"] {
        let n: i64 =
            s.banco.conn.query_row("SELECT COUNT(*) FROM auditoria WHERE acao=?1", [acao], |l| l.get(0)).unwrap();
        assert_eq!(n, 1, "{acao}");
    }
}

#[test]
fn t102_um_dia_exato_e_um_milissegundo_a_mais() {
    let (mut s, _, bia) = loja_com_bia();
    dias(&mut s, 165, 180);
    no_dia(179);
    s.conferir_contas_paradas();
    assert!(aviso_do_relogio(&mut s).is_null());
    sem_uso::relogio::AJUSTE_MS.with(|ms| ms.set(-1));
    s.conferir_contas_paradas();
    let texto = config::ler(&s.banco.conn, sem_uso::relogio::CHAVE).unwrap().unwrap();
    let estado: Value = serde_json::from_str(&texto).unwrap();
    assert!(estado["pausa"]["id"].is_string(), "faltou gravar a pausa no primeiro milissegundo");
    assert!(!aviso_do_relogio(&mut s).is_null());
    assert!(!ativo(&s, &bia));
    sem_uso::relogio::AJUSTE_MS.with(|ms| ms.set(0));
}

#[test]
fn t102_confirmar_falha_sem_gravacao_e_nao_suspende_o_registro_de_uso() {
    let (mut s, _, bia) = loja_com_bia();
    dias(&mut s, 165, 179);
    dias(&mut s, 170, 170);
    dias(&mut s, 181, 181);
    let a = aviso_do_relogio(&mut s);
    assert!(!a.is_null());
    s.banco
        .conn
        .execute_batch(
            "CREATE TEMP TRIGGER falha_relogio BEFORE INSERT ON auditoria
        WHEN NEW.acao='relogio.confirmar' BEGIN SELECT RAISE(ABORT,'teste'); END;",
        )
        .unwrap();
    assert_eq!(chamar(&mut s, "aviso_resolver", json!({"id":"relogio_contas","alvo":a["alvo"]}))["ok"], false);
    assert_eq!(aviso_do_relogio(&mut s)["alvo"], a["alvo"]);
    assert!(ativo(&s, &bia));
    entrar(&mut s, &bia, CAIXA);
    assert!(fatos(&s).contains(&"Bia uso 181".to_string()));
}

#[test]
fn t102_em_pausa_anterior_a_troca_nenhum_acesso_muda_por_tempo() {
    let (mut a, ana, bia) = loja_com_bia();
    let mut b = computador(&a);
    dias(&mut a, 165, 180);
    assert!(!ativo(&a, &bia));
    entrar(&mut b, &ana, ANA);
    dias(&mut b, 180, 180);
    assert!(ativo(&b, &bia));
    no_dia(178);
    recebe(&a.banco, &mut b.banco, true);
    assert!(ativo(&b, &bia), "a suspensão deve preceder a reconstrução");
    assert!(!ativo(&a, &bia));
    entrar(&mut b, &bia, CAIXA);
    // Conferir também entre a aplicação do lote e a reconstrução final.
    // A segunda etapa não pode mascarar uma liberação indevida na primeira.
    let (linhas, mais) = crate::sync::alteracoes_desde(&b.banco.conn, 0, 10_000).unwrap();
    assert!(!mais && linhas.iter().any(|l| l.tabela == "conta_uso"));
    crate::sync::aplicar(&mut a.banco.conn, &linhas).unwrap();
    assert!(!ativo(&a, &bia), "a chegada do lote reativou a conta antes de acabar a troca");
    recebe(&b.banco, &mut a.banco, true);
    assert!(!ativo(&a, &bia), "a notícia de uso não pode reativar durante a pausa");
    assert!(fatos(&a).contains(&"Bia uso 178".to_string()));
    no_dia(181);
    confirmar_hora(&mut a);
    assert!(!ativo(&a, &bia));
    assert!(ativo(&b, &bia));
}

#[test]
fn t102_uso_remoto_recebido_apos_confirmar_volta_a_valer() {
    let (mut a, _, bia) = loja_com_bia();
    let mut b = computador(&a);
    no_dia(177);
    entrar(&mut b, &bia, CAIXA);
    dias(&mut a, 165, 180);
    assert!(!ativo(&a, &bia));
    dias(&mut a, 175, 175);
    no_dia(181);
    confirmar_hora(&mut a);
    dias(&mut a, 181, 181);
    assert!(!ativo(&a, &bia), "só o acerto não dá acesso");
    recebe(&b.banco, &mut a.banco, true);
    assert!(fatos(&a).contains(&"Bia uso 177".to_string()));
    assert!(ativo(&a, &bia), "uso remoto recebido depois do acerto");
    dias(&mut a, 182, 182);
    assert!(ativo(&a, &bia));
}

#[test]
fn t102_aviso_antigo_com_data_de_amanha_nao_conta_sem_nova_conferencia() {
    for novo in [false, true] {
        let (mut s, _, _) = loja_com_bia();
        dias(&mut s, 178, 179);
        dias(&mut s, 160, 160);
        no_dia(178);
        confirmar_hora(&mut s);
        assert!(avisos(&mut s).is_empty(), "aviso antigo de hoje");
        no_dia(179);
        assert!(avisos(&mut s).is_empty(), "aviso antigo de amanhã");
        if novo {
            passa_o_tempo(&mut s);
            assert_eq!(avisos(&mut s), [frase("Bia", 179, 15)]);
        }
        dias(&mut s, 180, 180);
        assert_eq!(avisos(&mut s), [frase("Bia", 180, if novo { 14 } else { 15 })]);
        assert!(fatos(&s).contains(&"Bia aviso 178".to_string()));
    }
}

#[test]
fn t102_a_pausa_nao_deixa_usar_carencia_com_data_duvidosa() {
    let (mut s, _, bia) = loja_com_bia();
    dias(&mut s, 165, 179);
    dias(&mut s, 81, 81);
    dias(&mut s, 181, 181);
    confirmar_hora(&mut s);
    dias(&mut s, 181, 181);
    assert!(ativo(&s, &bia), "não teve quinze avisos confiáveis");
    assert_eq!(avisos(&mut s), [frase("Bia", 181, 15)]);
    dias(&mut s, 182, 195);
    assert!(ativo(&s, &bia));
    dias(&mut s, 196, 196);
    assert!(!ativo(&s, &bia));
}
fn frase(nome: &str, sem_uso: i64, faltam: i64) -> String {
    let prazo = if faltam == 1 { "Falta 1 dia".to_string() } else { format!("Faltam {faltam} dias") };
    format!("{nome} não entra há {sem_uso} dias. {prazo} para a conta sair da loja.")
}

fn ativo(s: &Servico, id: &str) -> bool {
    usuarios::buscar(&s.banco.conn, id).unwrap().ativo
}

/// Quem a tela de entrada mostra.
fn entram(s: &mut Servico) -> Vec<String> {
    let lista = ok(s, "usuarios_entrada", json!({}));
    lista.as_array().unwrap().iter().map(|u| u["nome"].as_str().unwrap().to_string()).collect()
}

/// Os fatos guardados, na forma "Nome tipo dia" (o dia contado do dia 0).
fn fatos(s: &Servico) -> Vec<String> {
    let sql = "SELECT u.nome, c.tipo, CAST(julianday(c.dia) - julianday(?1) AS INTEGER) FROM conta_uso c
                 JOIN usuario u ON u.id = c.usuario_id ORDER BY 1, 3, 2, c.conhecido";
    let mut st = s.banco.conn.prepare(sql).unwrap();
    let r = st.query_map([dia(0)], |l| {
        Ok(format!("{} {} {}", l.get::<_, String>(0)?, l.get::<_, String>(1)?, l.get::<_, i64>(2)?))
    });
    r.unwrap().collect::<Result<_, _>>().unwrap()
}

fn manter(s: &mut Servico, id: &str) {
    ok(s, "aviso_resolver", json!({ "id": format!("conta_parada.{id}"), "alvo": "" }));
}

fn detalhes(s: &Servico, id: &str) -> Vec<String> {
    let mut st = s.banco.conn.prepare("SELECT detalhes FROM auditoria WHERE entidade_id = ?1 ORDER BY rowid").unwrap();
    let r = st.query_map([id], |l| l.get(0)).unwrap();
    r.collect::<Result<_, _>>().unwrap()
}

/// Pedido, itens 1, 3 e 4. Até o dia 164, nada. Do 165 ao 179, um aviso por dia, com o nome e quantos dias faltam. No 180 a
/// conta sai: some da entrada, não entra mais, e o cadastro continua lá, com o nome.
#[test]
fn quinze_dias_de_aviso_e_a_conta_sai_no_dia_180() {
    let (mut s, ana, bia) = loja_com_bia();
    dias(&mut s, 150, 164);
    assert_eq!(avisos(&mut s), Vec::<String>::new(), "164 dias: ainda não");
    for n in 165..180 {
        dias(&mut s, n, n);
        assert_eq!(avisos(&mut s), [frase("Bia", n, 180 - n)]);
        assert!(ativo(&s, &bia), "{n}");
        assert_eq!(entram(&mut s), ["Ana", "Bia"], "{n}");
    }
    assert_eq!(detalhes(&s, &bia).len(), 1, "só o cadastro");
    dias(&mut s, 180, 180);
    for n in [180, 181, 500] {
        dias(&mut s, n, n);
        assert!(!ativo(&s, &bia), "{n}");
        assert_eq!(avisos(&mut s), Vec::<String>::new(), "{n}");
        assert_eq!(entram(&mut s), ["Ana"], "{n}");
    }
    let historico = detalhes(&s, &bia);
    assert_eq!(historico.len(), 2, "uma saída, um registro: {historico:?}");
    assert!(historico[1].contains("Saiu da loja: 180 dias sem entrar em nenhum computador"), "{historico:?}");
    assert_eq!(
        erro(&mut s, "entrar", json!({ "id": bia, "senha": CAIXA })),
        e("senha", acao::TEXTO_CONTA_SAIU_SEM_USO)
    );
    let u = na_lista(&mut s, &bia);
    assert_eq!((&u["nome"], &u["nomeNaLista"], &u["saiuDaLoja"]), (&json!("Bia"), &json!("Bia (saiu)"), &json!(true)));
    assert_eq!(na_lista(&mut s, &ana)["saiuDaLoja"], false);
    // Fechar e abrir não muda nada: o passo único da abertura chega ao mesmo resultado.
    let raiz = guardado::raiz(&s.banco.conn).unwrap().unwrap();
    let estado = guardado::contas(&s.banco.conn, &raiz).unwrap();
    assert_eq!(guardado::refazer_usuarios(&s.banco.conn, &estado).unwrap(), 0);
}

/// O aviso inteiro, como as telas o recebem: os dois botões, e o do gerente na faixa de hoje.
#[test]
fn o_aviso_tem_manter_a_conta_e_ver_usuarios() {
    let (mut s, _, bia) = loja_com_bia();
    dias(&mut s, 170, 170);
    let lista = ok(&mut s, "avisos_do_dia", json!({}));
    let id = format!("conta_parada.{bia}");
    let a = lista.as_array().unwrap().iter().find(|a| a["id"] == *id).unwrap();
    assert_eq!((&a["classe"], &a["categoria"], &a["dia"]), (&json!("dia"), &json!("informativa"), &json!(dia(170))));
    assert_eq!(
        (&a["resolver"], &a["acao"], &a["funcao"]),
        (&json!("Manter a conta"), &json!("Ver usuários"), &json!("usuarios"))
    );
    assert_eq!((&a["titulo"], &a["texto"]), (&json!("Conta sem uso"), &json!("Bia não entra há 170 dias")));
    assert_eq!(a["atraso"], "15 dias para a conta sair");
    let botoes: Vec<_> = a["botoes"].as_array().unwrap().iter().map(|b| b["nome"].as_str().unwrap()).collect();
    assert_eq!(botoes, ["Manter a conta", "Ver usuários"]);
    assert_eq!(a["assunto"], *id, "cada pessoa é um aviso");
    let menu = ok(&mut s, "menu", json!({}));
    let todos = menu["todos"].as_array().unwrap();
    assert!(todos.iter().any(|f| f["id"] == "usuarios" && f["disponivel"] == true), "a faixa só mostra o que se abre");
}

/// Pedido, item 1: gerente nunca sai, nem com anos sem entrar. Nem quem é gerente só para outro computador.
#[test]
fn gerente_nunca_sai_por_falta_de_uso() {
    let (mut s, ana, bia) = loja_com_bia();
    let caio = operador(&mut s, "Caio");
    let mut b = computador(&s);
    promover(&mut s, &bia, "Bia", BIA);
    dias(&mut s, 160, 179);
    assert_eq!(avisos(&mut s), [frase("Caio", 179, 1)], "o aviso é só do operador");
    dias(&mut s, 180, 185);
    dias(&mut s, 2000, 2030);
    assert_eq!((ativo(&s, &ana), ativo(&s, &bia), ativo(&s, &caio)), (true, true, false));
    let de_gerente: Vec<_> = fatos(&s).into_iter().filter(|f| !f.starts_with("Caio")).collect();
    assert_eq!(de_gerente, ["Bia inicio 0"], "nada é gravado para quem é gerente");
    // O outro computador, onde a Bia ainda é operadora, a deu por parada.
    no_dia(0);
    entrar(&mut b, &ana, ANA);
    dias(&mut b, 165, 180);
    assert!(!ativo(&b, &bia));
    for linhas_primeiro in [true, false] {
        let mut com_a_saida = outro_computador(&b);
        recebe(&s.banco, &mut com_a_saida, linhas_primeiro);
        assert!(usuarios::buscar(&com_a_saida.conn, &bia).unwrap().ativo, "chega a promoção ({linhas_primeiro})");
        let mut com_a_promocao = outro_computador(&s);
        recebe(&b.banco, &mut com_a_promocao, linhas_primeiro);
        assert!(usuarios::buscar(&com_a_promocao.conn, &bia).unwrap().ativo, "chega a saída ({linhas_primeiro})");
    }
    trocar(&mut s.banco, &mut b.banco, true);
    entrar(&mut b, &bia, BIA);
    // Com a saída guardada, ela continua sendo da loja em tudo, e o nome continua sendo dela.
    for x in [&mut s, &mut b] {
        entrar(x, &ana, ANA);
        let l = na_lista(x, &bia);
        assert_eq!((&l["saiuDaLoja"], &l["ativo"], &l["gerente"]), (&json!(false), &json!(true), &json!(true)));
        let outra = json!({ "nome": "Bia", "senha": CAIXA, "senha2": CAIXA, "ativo": true });
        assert_eq!(erro(x, "usuario_salvar", outra).0, "nome");
    }
}

/// Pedido, item 1: quem deixou de ser gerente conta a partir daí. O uso de antes, e o tempo de gerente, não contam.
#[test]
fn quem_deixou_de_ser_gerente_conta_a_partir_da_mudanca() {
    // No dia 0 (hoje) a Bia, cadastrada e usada há muito tempo, deixa de ser gerente.
    no_dia(-900);
    let (mut s, _) = loja();
    let bia = operador(&mut s, "Bia");
    no_dia(-800);
    promover(&mut s, &bia, "Bia", BIA);
    chega_a_saida(&s, &bia, BIA, Some("escada-2727"));
    dias(&mut s, 0, 0);
    assert!(ativo(&s, &bia) && !na_lista(&mut s, &bia)["gerente"].as_bool().unwrap());
    dias(&mut s, 150, 164);
    assert_eq!(avisos(&mut s), Vec::<String>::new());
    dias(&mut s, 165, 165);
    assert_eq!(avisos(&mut s), [frase("Bia", 165, 15)]);
    dias(&mut s, 166, 179);
    assert!(ativo(&s, &bia));
    dias(&mut s, 180, 180);
    assert!(!ativo(&s, &bia));
}

/// O mesmo para quem nasceu gerente e nunca foi cadastrado como operador: o primeiro gerente da loja, e a conta que entrou no
/// lugar de outra. Do dia em que deixa de ser gerente em diante, é um operador como os outros, em todos os computadores.
#[test]
fn quem_nasceu_gerente_tambem_conta_a_partir_da_mudanca() {
    for da_substituta in [false, true] {
        let (mut s, ana, bia) = loja_com_bia();
        promover(&mut s, &bia, "Bia", BIA);
        let (saiu, nome, senha) =
            if da_substituta { (substituir(&mut s, &bia, "Bia"), "Bia", NOVA) } else { (ana.clone(), "Ana", ANA) };
        entrar(&mut s, &saiu, senha);
        let d = json!({ "senha": senha });
        ok(&mut s, "conta_deixar_de_ser_gerente", d);
        let (quem_fica, senha_dele) = if da_substituta { (&ana, ANA) } else { (&bia, BIA) };
        entrar(&mut s, quem_fica, senha_dele);
        assert!(!na_lista(&mut s, &saiu)["gerente"].as_bool().unwrap());
        let sql = "SELECT COUNT(*) FROM conta_uso WHERE usuario_id = ?1";
        let linhas: i64 = s.banco.conn.query_row(sql, [&saiu], |l| l.get(0)).unwrap();
        assert_eq!(linhas, i64::from(da_substituta), "a recuperação mantém o uso anterior da Bia");
        let mut b = computador(&s);
        dias(&mut s, 150, 164);
        assert_eq!(avisos(&mut s), Vec::<String>::new(), "164 dias");
        for n in 165..180 {
            dias(&mut s, n, n);
            assert_eq!((avisos(&mut s), ativo(&s, &saiu)), (vec![frase(nome, n, 180 - n)], true));
        }
        dias(&mut s, 180, 180);
        assert_eq!((avisos(&mut s), ativo(&s, &saiu)), (vec![], false), "substituta: {da_substituta}");
        assert!(ativo(&s, quem_fica), "o gerente que ficou segue ativo");
        let fora = erro(&mut s, "entrar", json!({ "id": saiu, "senha": senha }));
        assert_eq!(fora, e("senha", acao::TEXTO_CONTA_SAIU_SEM_USO));
        // No outro computador, que não a deu por parada, a saída chega. E a senha de operador dela, usada lá, desfaz tudo.
        let mut c = computador(&b);
        recebe(&s.banco, &mut b.banco, true);
        assert!(!ativo(&b, &saiu));
        no_dia(180);
        entrar(&mut c, &saiu, senha);
        trocar(&mut s.banco, &mut c.banco, true);
        trocar(&mut s.banco, &mut b.banco, true);
        assert_eq!([&s, &b, &c].map(|x| ativo(x, &saiu)), [true; 3]);
    }
}

/// Pedido, itens 1 e 8: deixou de ser gerente com o relógio mais de um ano adiantado. A data vale o dia em que apareceu, e não
/// segura a conta até lá. A saída vale também nos outros computadores, e continua valendo quando aquela data chega.
#[test]
fn deixar_de_ser_gerente_com_o_relogio_adiantado_e_limitado() {
    // (A assinatura leva o relógio de verdade: o dia 0. Aqui ainda é o dia -400.)
    no_dia(-400);
    let (mut s, ana) = loja();
    let bia = operador(&mut s, "Bia");
    promover(&mut s, &bia, "Bia", BIA);
    chega_a_saida(&s, &ana, ANA, Some("escada-2727"));
    entrar(&mut s, &bia, BIA);
    let mut b = computador(&s);
    dias(&mut s, -399, -236);
    assert_eq!((avisos(&mut s), ativo(&s, &ana)), (vec![], true), "164 dias");
    dias(&mut s, -235, -235);
    assert_eq!(avisos(&mut s), [frase("Ana", 165, 15)]);
    dias(&mut s, -234, -221);
    assert!(ativo(&s, &ana));
    dias(&mut s, -220, -220);
    assert!(!ativo(&s, &ana));
    recebe(&s.banco, &mut b.banco, true);
    for x in [&mut s, &mut b] {
        for n in [-220, -8, -7, 0, 1, 200] {
            dias(x, n, n);
            assert!(!ativo(x, &ana), "{n}");
        }
    }
}

/// O cadastro de um operador que chegou antes do começo dele: não se sabe nada, e a conta fica, sem aviso.
#[test]
fn sem_o_comeco_do_operador_a_conta_fica() {
    let (mut s, _, bia) = loja_com_bia();
    s.banco.conn.execute("DELETE FROM conta_uso", []).unwrap();
    dias(&mut s, 165, 200);
    assert_eq!((avisos(&mut s), ativo(&s, &bia), fatos(&s)), (vec![], true, vec![]));
}

/// Se não dá para ler quando a pessoa deixou de ser gerente, é dúvida, e a conta fica.
#[test]
fn sem_saber_quando_deixou_de_ser_gerente_a_conta_fica() {
    let (mut s, _, bia) = loja_com_bia();
    dias(&mut s, 165, 179);
    no_dia(180);
    let conn = &s.banco.conn;
    let deixou = |quando: &str| [(bia.clone(), quando.to_string())].into_iter().collect();
    let sairam = |deixaram: &sem_uso::DeixaramDeSerGerente| {
        let certo =
            sem_uso::Loja { deixaram, gerente_aqui: true, relogio_em_duvida: false, em_contato: true, em_dia: true };
        sem_uso::conferir(conn, &certo).unwrap().len()
    };
    assert_eq!((sairam(&deixou("ontem")), sairam(&deixou(""))), (0, 0));
    assert_eq!(sairam(&Default::default()), 1);
    let vale = |deixaram| sem_uso::saidas(conn, &deixaram).unwrap()[&bia];
    assert_eq!((vale(Default::default()), vale(deixou("ontem"))), (true, false), "nem a saída já guardada");
}

/// O passo único só devolve à loja quem tem uma saída por falta de uso desfeita. Nos outros, ele não mexe.
#[test]
fn so_volta_quem_tinha_saido_por_falta_de_uso() {
    let (s, _, bia) = loja_com_bia();
    let conn = &s.banco.conn;
    let estado = acao::estado_em_memoria(conn).unwrap().unwrap();
    // A ficha da Ana recebe a data da senha de gerente dela.
    guardado::refazer_usuarios(conn, &estado).unwrap();
    let tirar = |c: &rusqlite::Connection| Ok(c.execute("UPDATE usuario SET ativo = 0 WHERE id = ?1", [&bia])?);
    guardado::sem_registrar_mantendo(conn, tirar).unwrap();
    assert_eq!((guardado::refazer_usuarios(conn, &estado).unwrap(), ativo(&s, &bia)), (0, false));
}

/// Uma saída por falta de uso de quando a pessoa era operadora não vale para quem foi gerente depois dela.
#[test]
fn a_saida_de_antes_nao_alcanca_quem_foi_gerente_depois() {
    no_dia(-400);
    let (mut s, ana) = loja();
    let bia = operador(&mut s, "Bia");
    let mut b = computador(&s);
    entrar(&mut b, &ana, ANA);
    dias(&mut b, -235, -220);
    assert!(!ativo(&b, &bia), "o outro computador a deu por parada");
    // Aqui ela é gerente, e deixa de ser no dia 0.
    promover(&mut s, &bia, "Bia", BIA);
    chega_a_saida(&s, &bia, BIA, Some("escada-2727"));
    no_dia(1);
    trocar(&mut s.banco, &mut b.banco, true);
    assert_eq!((ativo(&s, &bia), ativo(&b, &bia)), (true, true));
}

/// Pedido, item 2: a Bia só usa o computador B. No A, ela nunca aparece como parada, desde que ele receba o uso.
#[test]
fn usada_em_um_computador_a_conta_fica_em_todos() {
    let (mut a, ana, bia) = loja_com_bia();
    let mut b = computador(&a);
    no_dia(100);
    entrar(&mut b, &bia, CAIXA);
    trocar(&mut a.banco, &mut b.banco, true);
    dias(&mut a, 101, 264);
    assert_eq!((avisos(&mut a), ativo(&a, &bia)), (vec![], true), "164 dias depois do uso em B");
    dias(&mut a, 265, 265);
    assert_eq!(avisos(&mut a), [frase("Bia", 165, 15)]);
    // Vale o mais novo: o uso de antes que chega depois não faz a contagem voltar.
    let mut c = computador(&b);
    no_dia(50);
    entrar(&mut c, &bia, CAIXA);
    // A recebe no dia 265. Só C registrou o uso no dia 50.
    no_dia(265);
    trocar(&mut a.banco, &mut c.banco, true);
    assert_eq!(avisos(&mut a), [frase("Bia", 165, 15)]);
    entrar(&mut b, &ana, ANA);
}

/// Pedido, item 4: dispensado hoje, o aviso volta amanhã. Some quando a pessoa entra. Operador não o vê, nem o resolve.
#[test]
fn o_aviso_volta_amanha_e_some_quando_a_pessoa_entra() {
    let (mut s, ana, bia) = loja_com_bia();
    operador(&mut s, "Caio");
    dias(&mut s, 170, 170);
    assert_eq!(avisos(&mut s), [frase("Bia", 170, 15), frase("Caio", 170, 15)], "um aviso para cada pessoa");
    let id = format!("conta_parada.{bia}");
    ok(&mut s, "aviso_esconder", json!({ "id": id, "marca": dia(170) }));
    assert_eq!(avisos(&mut s), [frase("Caio", 170, 15)], "só o dela");
    dias(&mut s, 171, 171);
    assert_eq!(avisos(&mut s), [frase("Bia", 171, 14), frase("Caio", 171, 14)]);
    entrar(&mut s, &bia, CAIXA);
    passa_o_tempo(&mut s);
    assert_eq!(avisos(&mut s), Vec::<String>::new(), "operador não vê");
    let antes = fatos(&s);
    assert_eq!(erro(&mut s, "aviso_resolver", json!({ "id": id })), e("", TEXTO_SO_GERENTE_MANTEM));
    assert_eq!(fatos(&s), antes);
    entrar(&mut s, &ana, ANA);
    assert_eq!(avisos(&mut s), [frase("Caio", 171, 14)], "a Bia entrou");
}

/// Pedido, item 5: "Manter a conta" recomeça os 180 dias em todos os computadores.
#[test]
fn manter_a_conta_recomeca_a_contagem_em_todos() {
    let (mut a, ana, bia) = loja_com_bia();
    let mut b = computador(&a);
    dias(&mut a, 165, 175);
    assert_eq!(avisos(&mut a), [frase("Bia", 175, 5)]);
    manter(&mut a, &bia);
    manter(&mut a, &bia);
    assert_eq!(avisos(&mut a), Vec::<String>::new());
    let historico = detalhes(&a, &bia);
    assert_eq!(historico.len(), 2, "dois cliques, um registro: {historico:?}");
    assert!(historico[1].contains("Conta mantida"), "{historico:?}");
    trocar(&mut a.banco, &mut b.banco, true);
    no_dia(175);
    entrar(&mut b, &ana, ANA);
    for s in [&mut a, &mut b] {
        dias(s, 176, 339);
        assert_eq!((avisos(s), ativo(s, &bia)), (vec![], true), "164 dias depois");
        dias(s, 340, 340);
        assert_eq!(avisos(s), [frase("Bia", 165, 15)]);
        dias(s, 341, 355);
        assert!(!ativo(s, &bia), "e no fim ela sai, como qualquer uma");
    }
}

/// O botão tocado no momento em que a conta saía: ela volta. Para quem virou gerente, não há o que manter.
#[test]
fn manter_vale_tambem_para_quem_acabou_de_sair() {
    let (mut s, _, bia) = loja_com_bia();
    dias(&mut s, 165, 180);
    assert!(!ativo(&s, &bia));
    let nova = operador(&mut s, "Bia");
    manter(&mut s, &bia);
    assert!(ativo(&s, &bia));
    let nome = |id: &str| usuarios::buscar(&s.banco.conn, id).unwrap().nome;
    assert_eq!(
        (nome(&bia), nome(&nova)),
        ("Bia1".into(), "Bia2".into()),
        "nunca duas pessoas com o mesmo nome na entrada"
    );
    promover(&mut s, &nova, "Bia2", BIA);
    let d = json!({ "id": format!("conta_parada.{nova}") });
    assert_eq!(erro(&mut s, "aviso_resolver", d), e("", TEXTO_JA_NAO_E_OPERADOR));
    assert_eq!(chamar(&mut s, "aviso_resolver", json!({ "id": "conta_parada.ninguem" }))["ok"], false);
}

/// Pedido, item 6: na primeira abertura de uma loja que ficou parada, ninguém sai. São 15 dias com aviso, a partir dali, e
/// só contam os dias em que havia um gerente para ver.
#[test]
fn loja_parada_avisa_quinze_dias_antes_de_tirar_alguem() {
    let (mut s, ana, bia) = loja_com_bia();
    let caio = operador(&mut s, "Caio");
    dias(&mut s, 400, 400);
    assert_eq!(avisos(&mut s), [frase("Bia", 400, 15), frase("Caio", 400, 15)]);
    dias(&mut s, 401, 410);
    assert_eq!(avisos(&mut s)[0], frase("Bia", 410, 5));
    // Uma semana fechada não conta como aviso, mas também não faz recomeçar.
    dias(&mut s, 417, 417);
    assert_eq!(avisos(&mut s)[0], frase("Bia", 417, 4));
    // Mais do que isso, sim.
    dias(&mut s, 425, 425);
    assert_eq!(avisos(&mut s)[0], frase("Bia", 425, 15));
    // Só o Caio usa a loja: ninguém viu aviso nenhum, e ninguém sai.
    entrar(&mut s, &caio, CAIXA);
    dias(&mut s, 426, 428);
    ok(&mut s, "sair", json!({}));
    dias(&mut s, 429, 429);
    assert!(ativo(&s, &bia));
    entrar(&mut s, &ana, ANA);
    assert_eq!(avisos(&mut s), [frase("Bia", 429, 14)]);
    dias(&mut s, 430, 442);
    assert!(ativo(&s, &bia));
    assert_eq!(avisos(&mut s), [frase("Bia", 442, 1)]);
    dias(&mut s, 443, 443);
    assert_eq!((ativo(&s, &bia), ativo(&s, &caio)), (false, true));
}

/// Outro computador na loja, aprovado de verdade.
fn aprovar(s: &Servico, ana: &str, dispositivo: &str, chave: u8) {
    use crate::troca::sync::apoio_beta::aprovacao_com_senha;
    let a = aprovacao_com_senha(&s.banco, ana, ANA, [chave; 32], dispositivo, "Caixa");
    assert!(guardado::guardar_aprovacao(&s.banco.conn, &a).unwrap());
    s.banco.conn.execute("INSERT INTO sync_par (dispositivo, nome) VALUES (?1, 'Caixa')", [dispositivo]).unwrap();
}

/// No dia `n`, a troca com o `dispositivo`. `completa`: ele entregou tudo o que tinha.
fn trocou_com(s: &Servico, dispositivo: &str, n: i64, relogio_ms: i64, completa: bool) {
    let sql = "UPDATE sync_par SET sincronizado_em = ?2, completo_em = CASE WHEN ?4 THEN ?2 ELSE completo_em END,
                      relogio_ms = ?3 WHERE dispositivo = ?1";
    let quando = format!("{}T15:00:00Z", dia(n));
    assert_eq!(s.banco.conn.execute(sql, rusqlite::params![dispositivo, quando, relogio_ms, completa]).unwrap(), 1);
}

/// A loja com mais um computador, e a troca com ele.
fn com_vizinho(s: &Servico, ana: &str) -> impl Fn(&Servico, i64, i64, bool) {
    aprovar(s, ana, "vizinho", 7);
    |s: &Servico, n: i64, relogio_ms: i64, completa: bool| trocou_com(s, "vizinho", n, relogio_ms, completa)
}

/// Pedido, item 6: num computador que ficou longe dos outros, ninguém é avisado nem sai. Primeiro se troca os dados.
#[test]
fn sem_trocar_dados_com_os_outros_ninguem_sai() {
    let (mut s, ana, bia) = loja_com_bia();
    let trocou = com_vizinho(&s, &ana);
    dias(&mut s, 165, 200);
    assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![], true), "nunca trocou dados com o outro");
    // Uma troca com a data adiante da de hoje foi com outro relógio: não diz nada.
    trocou(&s, 209, 0, true);
    dias(&mut s, 201, 201);
    assert_eq!(avisos(&mut s), Vec::<String>::new());
    trocou(&s, 200, 0, true);
    dias(&mut s, 208, 208);
    assert_eq!(avisos(&mut s), Vec::<String>::new(), "há oito dias");
    dias(&mut s, 207, 207);
    assert_eq!(avisos(&mut s), [frase("Bia", 207, 15)], "há sete");
    for n in 208..=221 {
        trocou(&s, n, 0, true);
        dias(&mut s, n, n);
    }
    assert_eq!(avisos(&mut s), [frase("Bia", 221, 1)]);
    // Chegou o dia, mas a troca de hoje ainda não terminou.
    trocou(&s, 222, 0, false);
    dias(&mut s, 222, 222);
    assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![frase("Bia", 222, 1)], true));
    trocou(&s, 222, 0, true);
    dias(&mut s, 222, 222);
    assert!(!ativo(&s, &bia));
}

/// O computador que voltou de uma cópia de segurança esquece com quem trocava dados, mas sabe que a loja tem outro. O que saiu
/// da loja não segura ninguém.
#[test]
fn os_outros_computadores_sao_os_do_registro_da_loja() {
    let (mut s, ana, bia) = loja_com_bia();
    let _ = com_vizinho(&s, &ana);
    s.banco.conn.execute("DELETE FROM sync_par", []).unwrap();
    dias(&mut s, 165, 185);
    assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![], true));
    let d = json!({ "dispositivo": "vizinho", "motivo": "vendido", "senha": ANA });
    ok(&mut s, "caixa_retirar", d);
    // Um computador de outra loja, ouvido na rede, não é daqui.
    s.banco.conn.execute("INSERT INTO sync_par (dispositivo, nome) VALUES ('de-outra-loja', 'Caixa')", []).unwrap();
    dias(&mut s, 186, 186);
    assert_eq!(avisos(&mut s), [frase("Bia", 186, 15)]);
}

/// Pedido, item 8: com o relógio daqui e o do outro computador em desacordo por mais de um dia, ninguém é avisado nem sai.
#[test]
fn relogios_que_nao_batem_nao_tiram_ninguem() {
    let (mut s, ana, bia) = loja_com_bia();
    let trocou = com_vizinho(&s, &ana);
    let mut n = 165;
    for diferenca in [DIA_MS + 1, -DIA_MS - 1, 200 * DIA_MS, -200 * DIA_MS] {
        for _ in 0..20 {
            trocou(&s, n, diferenca, true);
            dias(&mut s, n, n);
            n += 1;
        }
        assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![], true), "{diferenca}");
    }
    // A diferença de sempre (um fuso, uns minutos) não atrapalha.
    trocou(&s, n, DIA_MS, true);
    dias(&mut s, n, n);
    assert_eq!(avisos(&mut s), [frase("Bia", n, 15)]);
}

/// O computador que tinha o relógio errado sumiu da loja sem ninguém o retirar: depois de uma semana, a notícia velha dele não
/// segura mais nada. A dos outros é que vale.
#[test]
fn a_noticia_velha_de_um_relogio_errado_nao_segura_para_sempre() {
    let (mut s, ana, bia) = loja_com_bia();
    let trocou = com_vizinho(&s, &ana);
    aprovar(&s, &ana, "sumiu", 8);
    trocou_com(&s, "sumiu", 160, 40 * DIA_MS, true);
    for n in 165..=167 {
        trocou(&s, n, 0, true);
        dias(&mut s, n, n);
    }
    assert_eq!(avisos(&mut s), Vec::<String>::new(), "há sete dias, ainda é dúvida");
    for n in 168..=183 {
        assert!(ativo(&s, &bia), "{n}");
        trocou(&s, n, 0, true);
        dias(&mut s, n, n);
    }
    assert!(!ativo(&s, &bia));
}

/// Pedido, item 6: antes de tirar alguém, recebe-se tudo de cada computador que está em contato, e não só de um deles. O que
/// não dá notícia há mais de uma semana não segura; se a pessoa trabalhou nele, ela volta quando o uso chegar.
#[test]
fn com_tres_computadores_espera_se_por_cada_um_em_contato() {
    let (mut a, ana, bia) = loja_com_bia();
    let trocou = com_vizinho(&a, &ana);
    aprovar(&a, &ana, "terceiro", 8);
    let mut terceiro = computador(&a);
    no_dia(178);
    entrar(&mut terceiro, &bia, CAIXA);
    for n in 165..=184 {
        trocou(&a, n, 0, true);
        // O terceiro foi desligado no dia 177, antes de a Bia entrar nele.
        if n <= 177 {
            trocou_com(&a, "terceiro", n, 0, true);
        }
        dias(&mut a, n, n);
    }
    assert_eq!((avisos(&mut a), ativo(&a, &bia)), (vec![frase("Bia", 184, 1)], true), "há sete dias");
    trocou(&a, 185, 0, true);
    dias(&mut a, 185, 185);
    assert!(!ativo(&a, &bia), "há oito");
    // Ele liga de novo: o uso do dia 178 traz a Bia de volta.
    recebe(&terceiro.banco, &mut a.banco, true);
    assert!(ativo(&a, &bia));
}

/// Com o relógio daqui atrasado, o uso também fica marcado no dia que é hoje para os outros.
#[test]
fn o_uso_com_o_relogio_atrasado_vale_para_os_outros() {
    let (mut s, ana, bia) = loja_com_bia();
    let trocou = com_vizinho(&s, &ana);
    let mut outro = computador(&s);
    // Aqui o relógio parou 200 dias atrás. No outro computador é o dia 210.
    trocou(&s, 10, 199 * DIA_MS + 3_600_000, true);
    no_dia(10);
    entrar(&mut s, &bia, CAIXA);
    assert_eq!(fatos(&s), ["Bia inicio 0", "Bia uso 10", "Bia uso 210"]);
    recebe(&s.banco, &mut outro.banco, true);
    no_dia(210);
    entrar(&mut outro, &ana, ANA);
    trocou(&outro, 374, 0, true);
    dias(&mut outro, 374, 374);
    assert_eq!((avisos(&mut outro), ativo(&outro, &bia)), (vec![], true));
    dias(&mut outro, 375, 375);
    assert_eq!(avisos(&mut outro), [frase("Bia", 165, 15)]);
}

/// Só a notícia da última semana diz que dia é nos outros. A de antes pode ser de um relógio que já foi acertado, e marcaria
/// um uso que não houve.
#[test]
fn a_noticia_velha_do_relogio_dos_outros_nao_marca_uso() {
    let (s, ana, bia) = loja_com_bia();
    let trocou = com_vizinho(&s, &ana);
    trocou(&s, 10, 200 * DIA_MS, true);
    no_dia(18);
    assert!(sem_uso::marcar(&s.banco.conn, &bia, Marca::Uso).unwrap());
    assert_eq!(fatos(&s), ["Bia inicio 0", "Bia uso 18"], "há oito dias");
    no_dia(17);
    assert!(sem_uso::marcar(&s.banco.conn, &bia, Marca::Uso).unwrap());
    assert_eq!(fatos(&s), ["Bia inicio 0", "Bia uso 17", "Bia uso 18", "Bia uso 217"], "há sete");
}

/// Pedido, item 8: o relógio que pula para a frente não tira ninguém, nem quem já estava sendo avisado.
#[test]
fn relogio_que_pula_para_a_frente_nao_tira_ninguem() {
    let (mut s, _, bia) = loja_com_bia();
    dias(&mut s, 100, 100);
    for pulo in [181, 365, 3650] {
        dias(&mut s, 100 + pulo, 100 + pulo);
        assert!(ativo(&s, &bia), "{pulo}");
    }
    // A segunda parte começa em outro caixa para o relógio não recuar de 3750 para 165.
    let (mut s, _, bia) = loja_com_bia();
    dias(&mut s, 165, 176);
    for pulo in [1, 3, 7, 8, 200] {
        dias(&mut s, 176 + pulo, 176 + pulo);
        assert!(ativo(&s, &bia), "faltavam 4 dias, e o relógio pulou {pulo}");
        s.banco.conn.execute("DELETE FROM conta_uso WHERE tipo = 'aviso' AND dia > ?1", [dia(176)]).unwrap();
    }
    // T102. Corrigir o relógio não é uma ordem de reativação.
    dias(&mut s, 1000, 1015);
    assert!(!ativo(&s, &bia), "quinze dias inteiros de aviso");
    dias(&mut s, 177, 177);
    assert!(!ativo(&s, &bia));
    assert!(!aviso_do_relogio(&mut s).is_null());
}

/// Pedido, item 8: a data adiantada demais vale o dia em que apareceu aqui, e não segura a conta para sempre. A saída que a
/// levou em conta vale também onde ela apareceu depois.
#[test]
fn o_uso_com_data_no_futuro_e_limitado() {
    let (mut s, ana, bia) = loja_com_bia();
    let mut outro = computador(&s);
    let mut perto = computador(&s);
    no_dia(20);
    entrar(&mut s, &ana, ANA);
    let futuro = |b: &Banco, n: i64| {
        let sql = "INSERT INTO conta_uso (usuario_id, tipo, dia) VALUES (?1, 'uso', ?2)";
        b.conn.execute(sql, [&bia, &dia(n)]).unwrap();
    };
    futuro(&s.banco, 4000);
    // Na folga de uma semana, a data vale como está.
    futuro(&perto.banco, 27);
    entrar(&mut perto, &ana, ANA);
    dias(&mut perto, 191, 192);
    assert_eq!(avisos(&mut perto), [frase("Bia", 165, 15)]);
    dias(&mut s, 20, 184);
    assert_eq!(avisos(&mut s), Vec::<String>::new());
    dias(&mut s, 185, 185);
    assert_eq!(avisos(&mut s), [frase("Bia", 165, 15)]);
    dias(&mut s, 186, 200);
    assert!(!ativo(&s, &bia), "ela conta do dia 20");
    recebe(&s.banco, &mut outro.banco, true);
    assert!(!ativo(&outro, &bia), "o outro computador chega ao mesmo resultado");
    // Uma data adiantada que a saída não conhecia é dúvida: a conta volta.
    futuro(&outro.banco, 5000);
    passa_o_tempo(&mut outro);
    trocar(&mut s.banco, &mut outro.banco, true);
    assert_eq!((ativo(&s, &bia), ativo(&outro, &bia)), (true, true));
}

/// O dia em que uma data adiantada "apareceu aqui" só é anotado quando ela passa da folga. Com o relógio daqui um ano adiantado,
/// a data de outro computador parecia certa; acertado o relógio, a conta começa daí, e não do ano seguinte.
#[test]
fn a_data_dentro_da_folga_nao_ganha_dia_em_que_apareceu() {
    let (mut s, ana, bia) = loja_com_bia();
    let sql = "INSERT INTO conta_uso (usuario_id, tipo, dia) VALUES (?1, 'uso', ?2)";
    for n in [366, 372] {
        s.banco.conn.execute(sql, [&bia, &dia(n)]).unwrap();
    }
    let mut outro = computador(&s);
    dias(&mut s, 365, 365);
    dias(&mut s, 10, 10);
    assert!(!aviso_do_relogio(&mut s).is_null());
    no_dia(10);
    entrar(&mut outro, &ana, ANA);
    let mut s = outro;
    dias(&mut s, 10, 174);
    assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![], true));
    dias(&mut s, 175, 175);
    assert_eq!(avisos(&mut s), [frase("Bia", 165, 15)]);
    dias(&mut s, 176, 190);
    assert!(!ativo(&s, &bia));
}

/// Pedido, item 7: a saída num computador e o uso no outro, nas duas ordens de chegada: a pessoa fica nos dois, e entra.
#[test]
fn o_uso_que_chega_depois_desfaz_a_saida_nas_duas_ordens() {
    for linhas_primeiro in [true, false] {
        for (primeiro_a_saida, usou) in [(true, 180), (false, 180), (true, 1), (false, 1)] {
            let (mut a, ana, bia) = loja_com_bia();
            let mut b = computador(&a);
            dias(&mut a, 165, 180);
            assert!(!ativo(&a, &bia));
            no_dia(usou);
            entrar(&mut b, &bia, CAIXA);
            no_dia(180);
            if primeiro_a_saida {
                recebe(&a.banco, &mut b.banco, linhas_primeiro);
                assert!(ativo(&b, &bia), "quem tem o uso não a dá por parada");
                recebe(&b.banco, &mut a.banco, linhas_primeiro);
            } else {
                recebe(&b.banco, &mut a.banco, linhas_primeiro);
                assert!(ativo(&a, &bia), "o uso desfaz a saída");
                recebe(&a.banco, &mut b.banco, linhas_primeiro);
            }
            trocar(&mut a.banco, &mut b.banco, linhas_primeiro);
            for s in [&mut a, &mut b] {
                assert!(ativo(s, &bia));
                assert_eq!(conflitos(&s.banco), [], "nada para o gerente escolher");
                entrar(s, &bia, CAIXA);
                entrar(s, &ana, ANA);
            }
        }
    }
}

/// Três computadores, cada um com um pedaço da história, em várias ordens: terminam iguais, linha por linha.
#[test]
fn tres_computadores_chegam_ao_mesmo_estado() {
    let mut resultados = std::collections::BTreeSet::new();
    let ordens: [[(usize, usize); 6]; 4] = [
        [(0, 1), (1, 2), (2, 0), (0, 2), (2, 1), (1, 0)],
        [(2, 1), (1, 0), (0, 2), (2, 0), (0, 1), (1, 2)],
        [(1, 0), (2, 0), (0, 1), (0, 2), (1, 2), (2, 1)],
        [(0, 2), (0, 1), (1, 2), (2, 1), (2, 0), (1, 0)],
    ];
    for ordem in ordens {
        let (mut a, ana, bia) = loja_com_bia();
        let ids = ["Caio", "Davi", "Eva"].map(|n| operador(&mut a, n));
        let mut b = computador(&a);
        let mut c = computador(&a);
        no_dia(10);
        entrar(&mut b, &ana, ANA);
        // Em A e em B, quase todos parados saem ao mesmo tempo. O Caio usou o C, que ninguém ouviu ainda. O Davi foi mantido
        // em B depois de já ter saído em A.
        dias(&mut a, 165, 180);
        dias(&mut b, 165, 178);
        manter(&mut b, &ids[1]);
        dias(&mut b, 179, 180);
        no_dia(120);
        entrar(&mut c, &ids[0], CAIXA);
        no_dia(181);
        assert_eq!(
            [&bia, &ids[0], &ids[1], &ids[2]].map(|id| (ativo(&a, id), ativo(&b, id))),
            [(false, false), (false, false), (false, true), (false, false)]
        );
        let mut todos = [a, b, c].map(Some);
        for _ in 0..3 {
            for (de, para) in ordem {
                let origem = todos[de].take().unwrap();
                recebe(&origem.banco, &mut todos[para].as_mut().unwrap().banco, true);
                todos[de] = Some(origem);
            }
        }
        for s in todos.iter().flatten() {
            let quem = [&bia, &ids[0], &ids[1], &ids[2]].map(|id| ativo(s, id));
            assert_eq!(quem, [false, true, true, false], "{ordem:?}");
            assert_eq!(conflitos(&s.banco), []);
            resultados.insert(fatos(s));
        }
    }
    assert_eq!(resultados.len(), 1, "{resultados:#?}");
}

/// O computador que volta depois de meses: não tira ninguém por conta própria, e aceita o que os outros sabem.
#[test]
fn o_computador_que_volta_depois_de_meses_nao_tira_ninguem() {
    let (mut a, ana, bia) = loja_com_bia();
    let caio = operador(&mut a, "Caio");
    let trocou = com_vizinho(&a, &ana);
    let mut b = computador(&a);
    // Em A, a Bia continua usando a loja; o Caio, não.
    for n in [90, 180, 270] {
        no_dia(n);
        entrar(&mut a, &bia, CAIXA);
    }
    entrar(&mut a, &ana, ANA);
    for n in 271..=290 {
        trocou(&a, n, 0, true);
        dias(&mut a, n, n);
    }
    assert_eq!((ativo(&a, &bia), ativo(&a, &caio)), (true, false));
    // B abre no dia 300, sozinho por um tempo.
    no_dia(300);
    entrar(&mut b, &ana, ANA);
    dias(&mut b, 300, 330);
    assert_eq!((avisos(&mut b), ativo(&b, &bia), ativo(&b, &caio)), (vec![], true, true));
    trocar(&mut a.banco, &mut b.banco, true);
    trocou(&b, 330, 0, true);
    dias(&mut b, 330, 330);
    assert_eq!((avisos(&mut b), ativo(&b, &bia), ativo(&b, &caio)), (vec![], true, false));
}

/// Pedido, item 9: a pessoa que está dentro nunca é cortada. A saída que outro computador decidiu sem saber dela é desfeita.
#[test]
fn quem_esta_com_a_sessao_aberta_nao_e_cortado() {
    let (mut a, _, bia) = loja_com_bia();
    let mut b = computador(&a);
    entrar(&mut b, &bia, CAIXA);
    trocar(&mut a.banco, &mut b.banco, true);
    dias(&mut a, 165, 180);
    assert!(!ativo(&a, &bia));
    // O computador B dormiu com a Bia dentro, e acorda recebendo a saída antes de qualquer outra coisa.
    recebe(&a.banco, &mut b.banco, true);
    assert!(!ativo(&b, &bia), "a pré-condição");
    ok(&mut b, "produto_novo", json!({}));
    ok(&mut b, "caixa_abrir", json!({ "valor": "50" }));
    assert!(ativo(&b, &bia));
    assert_eq!(ok(&mut b, "estado", json!({}))["usuario"]["id"], json!(bia));
    trocar(&mut a.banco, &mut b.banco, true);
    assert!(ativo(&a, &bia), "e a saída é desfeita nos outros");
    // Quem um gerente desativou continua saindo na hora.
    let d = json!({ "id": bia, "nome": "Bia", "ativo": false });
    ok(&mut a, "usuario_salvar", d);
    recebe(&a.banco, &mut b.banco, true);
    assert_eq!(erro(&mut b, "produto_novo", json!({})).0, "sessao");
}

/// Quem deixa a sessão aberta por meses está usando: um registro por dia, e a conta nunca é dada por parada.
#[test]
fn a_sessao_aberta_conta_como_uso_todo_dia() {
    let (mut a, ana, bia) = loja_com_bia();
    let mut b = computador(&a);
    entrar(&mut b, &bia, CAIXA);
    dias(&mut b, 1, 400);
    assert!(ativo(&b, &bia));
    assert_eq!(fatos(&b).len(), 402, "o cadastro e um uso por dia");
    trocar(&mut a.banco, &mut b.banco, true);
    dias(&mut a, 401, 401);
    assert_eq!(avisos(&mut a), Vec::<String>::new());
    // O gerente não precisa de registro nenhum.
    entrar(&mut b, &ana, ANA);
    dias(&mut b, 402, 420);
    assert_eq!(fatos(&b).len(), 402);
}

/// Como na C07: a segunda entrada do dia não grava nada que viaje para os outros caixas, além do histórico de sempre. A
/// primeira grava uma linha, e a do gerente, nenhuma.
#[test]
fn a_segunda_entrada_do_dia_nao_gera_alteracao() {
    let (mut s, ana, bia) = loja_com_bia();
    let alteracoes = |s: &Servico| -> i64 {
        let sql = "SELECT COUNT(*) FROM alteracao WHERE tabela <> 'auditoria'";
        s.banco.conn.query_row(sql, [], |l| l.get(0)).unwrap()
    };
    let antes = alteracoes(&s);
    entrar(&mut s, &bia, CAIXA);
    assert_eq!(alteracoes(&s), antes + 1, "a primeira do dia");
    for _ in 0..3 {
        entrar(&mut s, &ana, ANA);
        entrar(&mut s, &bia, CAIXA);
        passa_o_tempo(&mut s);
    }
    assert_eq!(alteracoes(&s), antes + 1);
    assert_eq!(fatos(&s), ["Bia inicio 0", "Bia uso 0"]);
    no_dia(1);
    entrar(&mut s, &bia, CAIXA);
    assert_eq!(alteracoes(&s), antes + 2, "a primeira do dia seguinte");
}

/// Um computador que ainda não atualizou não conhece a tabela: nada dela vai para ele.
#[test]
fn o_uso_so_vai_para_quem_tem_a_tabela() {
    let (s, _, _) = loja_com_bia();
    let (lista, _) = crate::sync::alteracoes_desde(&s.banco.conn, 0, 10_000).unwrap();
    let do_uso: Vec<_> = lista.iter().filter(|a| a.tabela == "conta_uso").collect();
    assert_eq!(do_uso.len(), 1);
    assert!(crate::sync::incompatibilidade(47, do_uso[0]).is_some());
    assert_eq!(crate::sync::incompatibilidade(48, do_uso[0]), None);
}

/// Pedido, item 3: o que a pessoa vendeu continua com o nome dela, e quem usar o mesmo nome depois é outra pessoa.
#[test]
fn as_vendas_antigas_ficam_com_o_nome_e_o_nome_fica_livre() {
    let (mut s, ana, bia) = loja_com_bia();
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Pastilha");
    f["custo"] = json!("40");
    f["estoqueInicial"] = json!("5");
    let peca = ok(&mut s, "produto_salvar", f)["id"].as_str().unwrap().to_string();
    entrar(&mut s, &bia, CAIXA);
    ok(&mut s, "caixa_abrir", json!({ "valor": "50" }));
    let venda = json!({ "itens": [{ "produtoId": peca, "quantidade": "1" }], "tabela": 1,
                        "pagamentos": [{ "forma": "dinheiro", "valor": "100" }] });
    ok(&mut s, "venda_concluir", venda);
    let foto = |s: &Servico| -> Vec<i64> {
        ["venda", "venda_item", "venda_pagamento", "caixa_sessao", "caixa_movimento", "comissao_fechamento"]
            .map(|t| s.banco.conn.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |l| l.get(0)).unwrap())
            .to_vec()
    };
    let (antes, historico) = (foto(&s), detalhes(&s, &bia).len());
    entrar(&mut s, &ana, ANA);
    dias(&mut s, 165, 180);
    assert!(!ativo(&s, &bia));
    assert_eq!((foto(&s), detalhes(&s, &bia).len()), (antes, historico + 1), "nada do passado saiu");
    let nova = operador(&mut s, "Bia");
    assert_ne!(nova, bia);
    let hoje = crate::fiscal::hoje(&s.banco.conn).unwrap();
    let r = json!(crate::comissoes::relatorio(&s.banco.conn, &hoje, &hoje).unwrap());
    let vendas = |nome: &str| -> Vec<Value> {
        r["vendedores"].as_array().unwrap().iter().filter(|v| v["nome"] == nome).cloned().collect()
    };
    assert_eq!((vendas("Bia (saiu)").len(), vendas("Bia").len()), (1, 1), "{r}");
    let da_venda: String = s.banco.conn.query_row("SELECT vendedor_id FROM venda", [], |l| l.get(0)).unwrap();
    assert_eq!(da_venda, bia, "a venda continua sendo de quem vendeu");
    entrar(&mut s, &nova, CAIXA);
    assert_eq!(entram(&mut s), ["Ana", "Bia"]);
    // Se um uso da antiga chegar depois, as duas ficam, com nomes diferentes.
    let sql = "INSERT INTO conta_uso (usuario_id, tipo, dia) VALUES (?1, 'uso', ?2)";
    s.banco.conn.execute(sql, [&bia, &dia(30)]).unwrap();
    entrar(&mut s, &ana, ANA);
    assert_eq!(entram(&mut s), ["Ana", "Bia1", "Bia2"]);
}

/// A ficha de quem saiu não muda mais, e quem quiser voltar ganha um cadastro novo. Sem isso, a mudança iria para os outros
/// computadores como "desativado", e um uso que ainda não chegou não traria a pessoa de volta.
#[test]
fn a_ficha_de_quem_saiu_nao_muda() {
    let (mut s, _, bia) = loja_com_bia();
    let mut b = computador(&s);
    dias(&mut s, 165, 180);
    let versoes = |s: &Servico| -> i64 {
        let sql = "SELECT COUNT(*) FROM alteracao WHERE tabela = 'usuario'";
        s.banco.conn.query_row(sql, [], |l| l.get(0)).unwrap()
    };
    let antes = versoes(&s);
    for (d, campo) in [
        (json!({ "id": bia, "nome": "Beatriz", "ativo": false }), "nome"),
        (json!({ "id": bia, "nome": "Bia", "ativo": true }), "ativo"),
        (
            json!({ "id": bia, "nome": "Bia", "ativo": true, "gerente": true, "senha": BIA, "senha2": BIA,
                 "senha_gerente": ANA }),
            "ativo",
        ),
    ] {
        assert_eq!(erro(&mut s, "usuario_salvar", d), e(campo, acao::TEXTO_PESSOA_SAIU_DA_LOJA));
    }
    assert_eq!(versoes(&s), antes);
    no_dia(180);
    entrar(&mut b, &bia, CAIXA);
    trocar(&mut s.banco, &mut b.banco, true);
    assert!(ativo(&s, &bia));
}

/// Quem um gerente desativou não é avisado nem "sai"; trazido de volta, recomeça a contagem. E a mudança que um gerente fez
/// na ficha, em outro computador, não traz de volta quem saiu por falta de uso.
#[test]
fn desativar_e_reativar() {
    let (mut s, _, bia) = loja_com_bia();
    let mut b = computador(&s);
    ok(&mut s, "usuario_salvar", json!({ "id": bia, "nome": "Bia", "ativo": false }));
    dias(&mut s, 165, 200);
    assert_eq!(avisos(&mut s), Vec::<String>::new());
    assert_eq!(fatos(&s), ["Bia inicio 0"]);
    assert_eq!(erro(&mut s, "entrar", json!({ "id": bia, "senha": CAIXA })).1, "Este usuário está desativado.");
    ok(&mut s, "usuario_salvar", json!({ "id": bia, "nome": "Bia", "ativo": true }));
    trocar(&mut s.banco, &mut b.banco, true);
    dias(&mut s, 201, 364);
    assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![], true));
    dias(&mut s, 365, 380);
    assert_eq!((ativo(&s, &bia), ativo(&b, &bia)), (false, true));
    // Em B, que ainda não sabe da saída, a ficha mudou sem ela ter entrado.
    usuarios::definir_comissao(&b.banco.conn, &bia, "5").unwrap();
    trocar(&mut s.banco, &mut b.banco, true);
    for (qual, x) in [("A", &s), ("B", &b)] {
        assert!(!ativo(x, &bia), "{qual}");
        assert_eq!(usuarios::buscar(&x.banco.conn, &bia).unwrap().comissao, "5", "a mudança chegou a {qual}");
    }
}

/// No modo seguro nada é gravado, e uma falha da conferência nunca vira erro na tela.
#[test]
fn a_conferencia_nunca_atrapalha() {
    let (mut s, ana, bia) = loja_com_bia();
    no_dia(170);
    s.banco.conn.execute_batch("ALTER TABLE conta_uso RENAME TO guardada").unwrap();
    passa_o_tempo(&mut s);
    entrar(&mut s, &ana, ANA);
    // (Assim abre, no modo seguro, um banco de antes da 0048 com defeito.)
    assert_eq!((&na_lista(&mut s, &bia)["ativo"], entram(&mut s).len()), (&json!(true), 2));
    s.banco.conn.execute_batch("ALTER TABLE guardada RENAME TO conta_uso").unwrap();
    passa_o_tempo(&mut s);
    assert_eq!(avisos(&mut s), [frase("Bia", 170, 15)]);
    assert!(sem_uso::marcar(&s.banco.conn, &bia, Marca::Uso).unwrap());
    assert!(!sem_uso::marcar(&s.banco.conn, &bia, Marca::Uso).unwrap(), "a segunda vez do dia não grava");
    // Sem poder gravar: no modo seguro, ou depois de um erro grave.
    let antes = fatos(&s);
    no_dia(340);
    s.banco.defeito = Some("estragado".into());
    s.conferir_contas_paradas();
    assert_eq!(fatos(&s), antes, "no modo seguro");
    s.banco.defeito = None;
    s.comprometido = true;
    s.conferir_contas_paradas();
    assert_eq!(fatos(&s), antes, "depois de um erro grave");
    s.comprometido = false;
    s.conferir_contas_paradas();
    assert_eq!(fatos(&s).len(), antes.len() + 1);
}

/// Cenários B2 com os dois relógios separados. Um deles volta e pausa,
/// o outro continua com a data correta e recebe os fatos adiantados.
fn fatos_adiantados(ultimo: i64, retorno: i64) -> (Servico, String) {
    let (mut origem, ana, bia) = loja_com_bia();
    let mut outro = computador(&origem);
    dias(&mut origem, 165, ultimo);
    let antes = ativo(&origem, &bia);
    let historico = fatos(&origem);
    dias(&mut origem, retorno, retorno);
    assert_eq!(ativo(&origem, &bia), antes);
    assert!(!aviso_do_relogio(&mut origem).is_null());
    assert_eq!(fatos(&origem), historico);
    recebe(&origem.banco, &mut outro.banco, true);
    entrar(&mut outro, &ana, ANA);
    assert!(aviso_do_relogio(&mut outro).is_null());
    (outro, bia)
}

// ---- Pedido, itens 6 e 8: o relógio adiantado que depois é acertado. Os quatro primeiros são do revisor da volta 2 (B2). ----

/// Relógio 100 dias adiantado por algumas semanas, depois acertado. A saída gravada não pode voltar a valer sem aviso.
#[test]
fn rev2_saida_de_relogio_errado_nao_volta_na_loja_parada() {
    let (mut s, bia) = fatos_adiantados(180, 81);
    dias(&mut s, 81, 81);
    assert!(ativo(&s, &bia), "o relógio foi acertado");
    // A loja fica parada até o dia 173. Nenhum aviso de verdade existiu.
    dias(&mut s, 173, 173);
    eprintln!("REV2 fatos={:?}", fatos(&s));
    assert!(ativo(&s, &bia), "saiu na primeira abertura, sem os 15 dias de aviso e antes dos 180 (173)");
}

/// O mesmo, com a loja aberta todo dia: a Bia não pode sair antes do prazo que o aviso está dizendo.
#[test]
fn rev2_saida_de_relogio_errado_nao_volta_com_a_loja_aberta() {
    let (mut s, bia) = fatos_adiantados(180, 81);
    dias(&mut s, 81, 81);
    assert!(ativo(&s, &bia));
    for n in 82..180 {
        dias(&mut s, n, n);
        let a = avisos(&mut s);
        if !ativo(&s, &bia) {
            panic!("saiu no dia {n}; o último aviso dizia o contrário (avisos de agora: {a:?})");
        }
    }
}

/// Avisos gravados com o relógio adiantado não podem valer, depois, como o aviso de verdade.
#[test]
fn rev2_avisos_de_relogio_errado_nao_contam_como_carencia() {
    let (mut s, bia) = fatos_adiantados(179, 81);
    dias(&mut s, 81, 81);
    dias(&mut s, 181, 181);
    let a = avisos(&mut s);
    eprintln!("REV2 parada no dia 181: ativo={} avisos={a:?}", ativo(&s, &bia));
    assert!(ativo(&s, &bia), "saiu na primeira abertura, sem nenhum dia de aviso de verdade");
    assert_eq!(a, [frase("Bia", 181, 15)], "carência de 15 dias contada a partir daqui");
}

/// Só um mês adiantado (o mês errado no relógio), acertado em seguida.
#[test]
fn rev2_um_mes_adiantado_tambem() {
    let (mut s, bia) = fatos_adiantados(180, 151);
    dias(&mut s, 151, 151);
    assert!(ativo(&s, &bia), "acertado: ela volta");
    let mut ultimo = vec![];
    for n in 152..180 {
        dias(&mut s, n, n);
        if !ativo(&s, &bia) {
            panic!("saiu no dia {n}; o aviso da véspera era {ultimo:?}");
        }
        ultimo = avisos(&mut s);
    }
}

/// Um dia de diferença é aceito, como entre dois relógios: a saída de amanhã vale. Dois dias, não: ela é desfeita, e não volta a
/// valer quando a data chega. A saída de verdade, no dia dela, é gravada de novo, e vale.
#[test]
fn a_saida_de_amanha_vale_a_de_depois_de_amanha_e_desfeita() {
    let (mut s, ana, bia) = loja_com_bia();
    let mut outro = computador(&s);
    dias(&mut s, 165, 180);
    assert!(!ativo(&s, &bia));
    // O relógio estava um dia adiantado.
    dias(&mut s, 179, 179);
    assert!(!ativo(&s, &bia), "um dia de diferença");
    // Estava dois.
    dias(&mut s, 178, 178);
    assert!(!ativo(&s, &bia), "o recuo acumulado suspende a reativação");
    assert!(!aviso_do_relogio(&mut s).is_null());
    // No caixa que não recuou continua valendo a proteção contra saídas vindas do futuro.
    recebe(&s.banco, &mut outro.banco, true);
    entrar(&mut outro, &ana, ANA);
    let mut s = outro;
    dias(&mut s, 178, 178);
    assert!(ativo(&s, &bia), "dois dias");
    dias(&mut s, 179, 179);
    assert_eq!((ativo(&s, &bia), avisos(&mut s)), (true, vec![frase("Bia", 179, 1)]), "desfeita, não volta a valer");
    dias(&mut s, 180, 180);
    assert!(!ativo(&s, &bia), "no dia de verdade");
    let do_180: Vec<String> = fatos(&s).into_iter().filter(|f| f.ends_with(" 180")).collect();
    assert_eq!(do_180, ["Bia desfeito 180", "Bia saida 180", "Bia saida 180"]);
    let saiu = format!("Saiu da loja: {} dias sem entrar em nenhum computador", sem_uso::DIAS_SEM_USO);
    assert_eq!(detalhes(&s, &bia).iter().filter(|d| d.contains(&saiu)).count(), 2);
}

/// Acertado o relógio, os avisos de verdade aparecem nos mesmos dias dos que foram desfeitos, um por dia, e contam: a conta
/// sai no dia 180 de verdade, nem antes nem depois.
#[test]
fn os_avisos_de_verdade_voltam_nos_dias_dos_desfeitos() {
    let (mut s, bia) = fatos_adiantados(180, 151);
    dias(&mut s, 151, 151);
    dias(&mut s, 151, 164);
    assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![], true));
    for n in 165..180 {
        dias(&mut s, n, n);
        assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![frase("Bia", n, 180 - n)], true), "{n}");
    }
    dias(&mut s, 180, 180);
    assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![], false));
}

/// Acertado o relógio, ninguém abre o Rustinho até perto daquelas datas: o aviso e a saída com a data além de amanhã são
/// desfeitos na primeira abertura, e a conta só sai no dia 180 de verdade.
#[test]
fn acertado_sem_abrir_a_saida_adiantada_nao_vale_antes_do_dia() {
    let (mut s, bia) = fatos_adiantados(180, 173);
    dias(&mut s, 173, 173);
    dias(&mut s, 173, 173);
    assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![frase("Bia", 173, 7)], true));
    for n in 174..180 {
        dias(&mut s, n, n);
        assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![frase("Bia", n, 180 - n)], true), "{n}");
    }
    dias(&mut s, 180, 180);
    assert!(!ativo(&s, &bia));
}

/// O que desfaz um aviso ou uma saída viaja. O computador que recebe a história depois daquelas datas, e por isso nunca as viu
/// à frente, chega ao mesmo resultado: a conta fica, e os avisos desfeitos não contam como carência.
#[test]
fn o_que_foi_desfeito_vale_tambem_nos_outros_computadores() {
    let (mut a, ana, bia) = loja_com_bia();
    let mut b = computador(&a);
    let mut certo = computador(&a);
    dias(&mut a, 165, 180); // A, com o relógio cem dias adiantado
    dias(&mut a, 81, 81);
    assert!(!ativo(&a, &bia));
    recebe(&a.banco, &mut certo.banco, true);
    entrar(&mut certo, &ana, ANA);
    dias(&mut certo, 81, 81);
    assert!(fatos(&certo).contains(&"Bia desfeito 180".to_string()));
    let mut a = certo;
    no_dia(190);
    recebe(&a.banco, &mut b.banco, true);
    assert!(ativo(&b, &bia));
    entrar(&mut b, &ana, ANA);
    dias(&mut b, 190, 190);
    assert_eq!((avisos(&mut b), ativo(&b, &bia)), (vec![frase("Bia", 190, 15)], true));
    dias(&mut a, 190, 190);
    trocar(&mut a.banco, &mut b.banco, true);
    assert_eq!(fatos(&a), fatos(&b));
    assert_eq!(conflitos(&b.banco), []);
}

/// Com o relógio em dúvida, nada é desfeito: o atrasado pode ser este computador. A saída com a data à frente de amanhã não vale
/// enquanto isso (a conta fica), e volta a valer quando o relógio é acertado.
#[test]
fn com_o_relogio_em_duvida_nada_e_desfeito() {
    let (mut s, ana, bia) = loja_com_bia();
    let trocou = com_vizinho(&s, &ana);
    for n in 165..=180 {
        trocou(&s, n, 0, true);
        dias(&mut s, n, n);
    }
    assert!(!ativo(&s, &bia));
    for (n, atras) in [(178, 2), (80, 100)] {
        trocou(&s, n, atras * DIA_MS, true);
        dias(&mut s, n, n);
        assert!(!ativo(&s, &bia), "{atras} dias atrasado: sem reativar");
        assert!(!aviso_do_relogio(&mut s).is_null());
    }
    trocou(&s, 181, 0, true);
    dias(&mut s, 181, 181);
    assert!(!ativo(&s, &bia), "acertado, a saída de verdade continua valendo");
    assert!(!fatos(&s).iter().any(|f| f.contains("desfeito")), "{:?}", fatos(&s));
}

/// Um relógio que vai e volta dois dias, sem parar (o fuso errado de um computador faz o mesmo): o aviso de cada data é
/// desfeito e gravado de novo só duas vezes, e não sem fim. Passado isso, aquele dia não conta, e a conta fica.
#[test]
fn o_relogio_que_vai_e_volta_nao_enche_a_tabela() {
    let (mut s, ana, bia) = loja_com_bia();
    dias(&mut s, 160, 170);
    let mut dois = computador(&s);
    entrar(&mut dois, &ana, ANA);
    for _ in 0..6 {
        dias(&mut s, 172, 172);
        no_dia(170);
        recebe(&s.banco, &mut dois.banco, true);
        dias(&mut dois, 170, 170);
        no_dia(172);
        recebe(&dois.banco, &mut s.banco, true);
    }
    let do_172 = |s: &Servico| fatos(s).into_iter().filter(|f| f.ends_with(" 172")).collect::<Vec<_>>();
    assert_eq!(
        do_172(&s),
        ["Bia aviso 172", "Bia aviso 172", "Bia aviso 172", "Bia desfeito 172", "Bia desfeito 172", "Bia desfeito 172"]
    );
    dias(&mut s, 172, 172);
    assert_eq!((avisos(&mut s), ativo(&s, &bia)), (vec![], true), "o dia 172 não tem mais aviso");
    assert_eq!(do_172(&s).len(), 6);
}

/// O mesmo no dia da saída: depois de gravada de novo duas vezes, aquele dia não tira ninguém, e a auditoria nunca diz que a
/// pessoa saiu sem que tenha saído.
#[test]
fn o_relogio_que_vai_e_volta_no_dia_da_saida() {
    let (mut s, ana, bia) = loja_com_bia();
    let mut dois = computador(&s);
    no_dia(178);
    entrar(&mut dois, &ana, ANA);
    dias(&mut s, 165, 180);
    assert!(!ativo(&s, &bia));
    for _ in 0..4 {
        no_dia(178);
        recebe(&s.banco, &mut dois.banco, true);
        dias(&mut dois, 178, 178);
        no_dia(180);
        recebe(&dois.banco, &mut s.banco, true);
        assert!(ativo(&s, &bia), "a saída do dia 180 foi desfeita");
        dias(&mut s, 180, 180);
    }
    assert!(ativo(&s, &bia), "passado o limite, a conta fica");
    let saiu = format!("Saiu da loja: {} dias sem entrar em nenhum computador", sem_uso::DIAS_SEM_USO);
    assert_eq!(detalhes(&s, &bia).iter().filter(|d| d.contains(&saiu)).count(), 3, "saiu três vezes");
}
