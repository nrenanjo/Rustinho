//! 016 T081 F4 (pedido do proprietário de 09/12/2026: "cada usuário tem os seus" e "nada se perde"): o rascunho segue
//! a pessoa. A troca de dados leva a tabela `trabalho` aos outros computadores da loja; lá o rascunho aparece só para a
//! mesma pessoa, abre normal e continua de onde parou. O de backup de outro computador (DR-6) continua sem viajar e
//! marcado. E uma segunda "Nova peça" nunca mais sobrescreve nem apaga o rascunho de outra. Dois computadores trocando
//! dados sem rede de verdade (como em `caixas.rs`), com dados de mentira.

use std::thread::sleep;
use std::time::Duration;

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::recuperacao::{self, GuardarEntrada};
use rustinho_nucleo::{produtos, sync, usuarios};
use serde_json::json;

fn levar(de: &Banco, para: &mut Banco) -> usize {
    let mut desde = 0;
    let mut total = 0;
    loop {
        let (lista, mais) = sync::alteracoes_desde(&de.conn, desde, 50).unwrap();
        if let Some(u) = lista.last() {
            desde = u.seq;
        }
        total += sync::aplicar(&mut para.conn, &lista).unwrap();
        if !mais {
            break;
        }
    }
    sync::verificar_depois(&para.conn).unwrap();
    total
}

fn trocar(a: &mut Banco, b: &mut Banco) {
    for _ in 0..5 {
        if levar(a, b) + levar(b, a) == 0 {
            return;
        }
    }
    panic!("os computadores não pararam de trocar");
}

fn contar(b: &Banco, sql: &str) -> i64 {
    b.conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

/// As marcas de tempo são em milissegundos: um passo de espera separa a sessão do rascunho.
fn passo() {
    sleep(Duration::from_millis(8));
}

fn peca(id: &str, alvo: &str, nome: &str, anotar: bool) -> GuardarEntrada {
    GuardarEntrada {
        id: id.into(),
        tipo: "peca".into(),
        alvo_id: alvo.into(),
        titulo: nome.into(),
        estado: json!({ "nome": nome }),
        anotar,
        ..Default::default()
    }
}

fn peca_cadastrada(b: &Banco, usuario: &str) -> String {
    let mut f = produtos::ficha_nova(&b.conn).unwrap();
    f.nome = "Correia".into();
    f.precos = vec![produtos::PrecoFicha { tabela: 1, preco: "30".into(), ..Default::default() }];
    produtos::salvar(&b.conn, &b.dispositivo, usuario, &f).unwrap()
}

fn painel(b: &Banco, usuario: &str) -> recuperacao::PainelTrabalhos {
    recuperacao::listar(&b.conn, &b.dispositivo, usuario, false).unwrap()
}

/// A loja com dois computadores (A e B) e duas pessoas, Ana e Bia, criadas em A e já conhecidas em B.
fn loja() -> (Banco, Banco, String, String) {
    let mut a = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    let bia = usuarios::criar(&a.conn, &a.dispositivo, "Bia", "balcao-verde-2026", true).unwrap();
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut a, &mut b);
    (a, b, ana.id, bia.id)
}

#[test]
fn t081_f4_o_rascunho_segue_a_pessoa_e_so_ela_ve() {
    let (mut a, mut b, ana, bia) = loja();
    recuperacao::registrar_entrada(&a.conn, &a.dispositivo, &ana).unwrap();
    let g = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Correia dentada", true)).unwrap();
    trocar(&mut a, &mut b);

    // No outro computador, a Ana vê o rascunho dela como dela (não como "de outro caixa"), e ele abre.
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana).unwrap();
    let p = painel(&b, &ana);
    assert!(p.de_outro_caixa.is_empty(), "o rascunho que veio pela troca não é de backup: {:?}", p.de_outro_caixa);
    let r = p.meus.iter().find(|r| r.id == g.id).expect("o rascunho da Ana chega ao computador B");
    assert!(!r.conflito_origem && r.anotado && !r.em_andamento);
    let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &g.id, "", "").unwrap().expect("abre em B");
    assert_eq!(aberto.estado["nome"], "Correia dentada");

    // A Bia, no mesmo computador, não vê nada da Ana.
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &bia).unwrap();
    let pb = painel(&b, &bia);
    assert!(pb.meus.is_empty() && pb.de_outro_caixa.is_empty(), "cada usuário tem os seus");
    assert!(recuperacao::abrir_meu(&b.conn, &b.dispositivo, &bia, &g.id, "", "").is_err(), "a Bia não abre");

    // A Ana continua em B: o mesmo rascunho muda (sem duplicar) e a mudança volta para A.
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana).unwrap();
    let g2 = recuperacao::guardar(
        &b.conn,
        &b.dispositivo,
        &ana,
        conferida(&b, peca(&g.id, "", "Correia dentada 5PK", true)),
    )
    .unwrap();
    assert_eq!(g2.id, g.id, "continua o mesmo rascunho");
    assert_eq!(painel(&b, &ana).meus.len(), 1, "um rascunho só em B");
    trocar(&mut a, &mut b);
    let pa = painel(&a, &ana);
    assert_eq!(pa.meus.len(), 1, "um rascunho só em A");
    assert_eq!(pa.meus[0].titulo, "Correia dentada 5PK", "a mudança feita em B chega a A");

    // Salvou a ficha em B: o rascunho sai dos dois.
    assert!(recuperacao::concluir_meu(&b.conn, &b.dispositivo, &ana, &g.id, "", "").unwrap());
    trocar(&mut a, &mut b);
    assert!(painel(&a, &ana).meus.is_empty(), "concluído em B, sai de A também");
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM trabalho"), 0);
}

#[test]
fn t081_f4_descartar_no_outro_computador_tira_dos_dois() {
    let (mut a, mut b, ana, _) = loja();
    let g = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Filtro de ar", true)).unwrap();
    trocar(&mut a, &mut b);
    recuperacao::descartar_meu(&b.conn, &b.dispositivo, &ana, &g.id, "Descartado no teste").unwrap();
    trocar(&mut a, &mut b);
    assert!(painel(&a, &ana).meus.is_empty(), "descartado em B, sai de A");
}

/// O motivo do descarte que a pessoa escreveu neste computador, sem confirmar, e o rascunho de cada um.
fn motivos(b: &Banco, usuario: &str) -> Vec<(String, String)> {
    painel(b, usuario).meus.into_iter().map(|r| (r.titulo, r.motivo_descarte)).collect()
}

/// Depois da troca, nenhum motivo sem rascunho, nenhum registro incompleto e nenhum aviso para o gerente.
fn nada_incompleto(b: &Banco, caso: &str) {
    let soltos = "SELECT COUNT(*) FROM trabalho_motivo WHERE trabalho_id NOT IN (SELECT id FROM trabalho)";
    assert_eq!(contar(b, soltos), 0, "{caso}: o motivo saiu com o rascunho");
    sync::registrar_referencias(&b.conn).unwrap();
    assert_eq!(sync::pendencias(&b.conn).unwrap(), 0, "{caso}");
    assert_eq!(sync::referencias(&b.conn).unwrap().len(), 0, "{caso}: nada a corrigir");
    let avisos = rustinho_nucleo::avisos::do_dia(&b.conn).unwrap();
    assert!(avisos.iter().all(|a| a.id != "referencias"), "{caso}: nenhum registro incompleto");
}

/// 024 T005: o motivo por confirmar é só deste computador. Quando o rascunho sai pelo outro, ele sai junto, também com a
/// troca, que grava com as chaves estrangeiras desligadas.
#[test]
fn t005_o_motivo_sai_com_o_rascunho_retirado_no_outro_computador() {
    for acao in ["trabalho_descartar", "trabalho_concluir"] {
        let (mut a, mut b, ana, _) = loja();
        let sai = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Correia", true)).unwrap();
        let fica = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Vela", true)).unwrap();
        trocar(&mut a, &mut b);
        passo();
        recuperacao::motivo::guardar(&b.conn, &b.dispositivo, &ana, &sai.id, "A cliente desistiu").unwrap();
        recuperacao::motivo::guardar(&b.conn, &b.dispositivo, &ana, &fica.id, "Vela repetida").unwrap();
        trocar(&mut a, &mut b);
        assert!(motivos(&a, &ana).iter().all(|(_, m)| m.is_empty()), "não vai para o outro computador");

        // O que fica muda em A: em B, o motivo dele continua lá.
        recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca(&fica.id, "", "Vela de ignição", true)).unwrap();
        chamar_trabalho(&mut a, &ana, acao, json!({ "id": sai.id, "motivo": "Cliente desistiu" })).unwrap();
        trocar(&mut a, &mut b);
        assert_eq!(motivos(&b, &ana), [("Vela de ignição".to_string(), "Vela repetida".to_string())], "{acao}");
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_motivo"), 1, "{acao}");
        for banco in [&a, &b] {
            nada_incompleto(banco, acao);
        }
    }
}

/// O rascunho saiu em A enquanto era mudado em B: o que B escreveu fica como outra versão, com o motivo escrito lá.
#[test]
fn t005_o_motivo_acompanha_a_versao_que_sobrou() {
    let (mut a, mut b, ana, _) = loja();
    let original = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Correia", true)).unwrap();
    trocar(&mut a, &mut b);
    passo();
    let em_b = conferida(&b, peca(&original.id, "", "Correia de B", true));
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana, em_b).unwrap();
    recuperacao::motivo::guardar(&b.conn, &b.dispositivo, &ana, &original.id, "A cliente desistiu").unwrap();
    passo();
    chamar_trabalho(&mut a, &ana, "trabalho_descartar", json!({ "id": original.id, "motivo": "Não precisa" })).unwrap();
    trocar(&mut a, &mut b);
    let em_b = motivos(&b, &ana);
    let copia = em_b.iter().find(|(titulo, _)| titulo.starts_with("Outra versão · "));
    assert_eq!(copia.map(|(_, m)| m.as_str()), Some("A cliente desistiu"), "{em_b:?}");
    for banco in [&a, &b] {
        nada_incompleto(banco, "outra versão");
    }
}

/// 024 T005 (N14): a anotação do gerente só leva junto a versão do original que ele viu. O Bruno escreveu outra versão no
/// computador B antes de ser desativado, e ela chegou a A depois da anotação: ao concluir ou descartar a anotação, essa
/// versão fica nos dois computadores. Sem versão nova, o original sai dos dois.
#[test]
fn t005_a_versao_que_chega_depois_da_anotacao_fica() {
    for acao in ["trabalho_concluir", "trabalho_descartar"] {
        for chega_outra in [true, false] {
            let caso = format!("{acao}, chega outra versão: {chega_outra}");
            let (mut a, mut b, ana, _) = loja();
            let bruno = usuarios::criar(&a.conn, &a.dispositivo, "Bruno", "balcao-cinza-2026", true).unwrap().id;
            a.conn.execute("UPDATE usuario SET gerente = 1 WHERE id = ?1", [&ana]).unwrap();
            trocar(&mut a, &mut b);
            let x = recuperacao::guardar(&b.conn, &b.dispositivo, &bruno, peca("", "", "Versao 1", true)).unwrap();
            trocar(&mut a, &mut b);
            if chega_outra {
                // O Bruno continua digitando no computador B, que ainda não mandou nada.
                passo();
                let e = conferida(&b, peca(&x.id, "", "Versao 2 escrita pelo Bruno", true));
                recuperacao::guardar(&b.conn, &b.dispositivo, &bruno, e).unwrap();
            }
            passo();
            usuarios::alterar(&a.conn, &bruno, "Bruno", false, None).unwrap();
            let anotar = json!({ "tipo": "peca", "titulo": "Nota da Ana", "estado": { "nome": "Ana mexeu na versao 1" },
                                 "anotacaoDe": x.id, "anotar": true });
            let nota = chamar_trabalho(&mut a, &ana, "trabalho_guardar", anotar).unwrap();
            trocar(&mut a, &mut b); // a versão 2 chega agora, e a Ana não a viu
            let fim = json!({ "id": nota["id"], "tipo": "peca", "concluido": true, "motivo": "Resolvido" });
            chamar_trabalho(&mut a, &ana, acao, fim).unwrap();
            trocar(&mut a, &mut b);
            for (nome, banco) in [("A", &a), ("B", &b)] {
                let ficou = "SELECT COUNT(*) FROM trabalho WHERE instr(estado_json, 'escrita pelo Bruno')";
                assert_eq!(contar(banco, ficou), i64::from(chega_outra), "{caso}: a versão que a Ana não viu ({nome})");
                let do_bruno = format!("SELECT COUNT(*) FROM trabalho WHERE usuario_id = '{bruno}'");
                assert_eq!(contar(banco, &do_bruno), i64::from(chega_outra), "{caso}: o original ({nome})");
                let da_ana = format!("SELECT COUNT(*) FROM trabalho WHERE usuario_id = '{ana}'");
                assert_eq!(contar(banco, &da_ana), 0, "{caso}: a anotação saiu ({nome})");
            }
        }
    }
}

#[test]
fn t081_f4_em_andamento_e_queda_sao_de_cada_computador() {
    let (mut a, mut b, ana, _) = loja();
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana).unwrap();
    passo();
    recuperacao::registrar_entrada(&a.conn, &a.dispositivo, &ana).unwrap();
    passo();
    // Aberto (não anotado) em A, depois do começo da sessão de B.
    let g = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Pastilha de freio", false)).unwrap();
    trocar(&mut a, &mut b);
    let r = painel(&b, &ana).meus.into_iter().find(|r| r.id == g.id).expect("chega a B");
    assert!(!r.em_andamento, "a ficha está aberta em A, não em B");
    // B cai e a Ana entra de novo em B: o rascunho de A não entra no aviso de B.
    passo();
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana).unwrap();
    assert!(painel(&b, &ana).deixados_na_queda.is_empty(), "a queda de B não conta o rascunho aberto em A");
}

#[test]
fn t081_f4_o_de_backup_de_outro_computador_nao_viaja_e_continua_marcado() {
    let (mut a, mut b, ana, _) = loja();
    // Um rascunho do computador antigo, que veio num backup restaurado em A (DR-6).
    a.conn
        .execute(
            "INSERT INTO trabalho (id, usuario_id, dispositivo_origem, tipo, alvo_id, titulo, estado_json, resumo_sha256,
                                   criado_em, atualizado_em, atualizado_ms)
             VALUES ('do-backup', ?1, 'computador-antigo', 'peca', '', 'Do backup', '{}', ?2, datetime('now'),
                     datetime('now'), 1)",
            rusqlite::params![ana, sha256_de("{}")],
        )
        .unwrap();
    recuperacao::registrar_entrada(&a.conn, &a.dispositivo, &ana).unwrap();
    let p = painel(&a, &ana);
    assert_eq!(p.de_outro_caixa.len(), 1, "em A, continua marcado como de outro computador");
    trocar(&mut a, &mut b);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho WHERE id = 'do-backup'"), 0, "não passa sozinho para B");
    assert!(recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, "do-backup", "", "").is_err(), "nem abre em A");
}

#[test]
fn t081_f4_o_estrago_de_um_computador_nao_viaja() {
    let (mut a, mut b, ana, _) = loja();
    let g = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Vela de ignição", true)).unwrap();
    trocar(&mut a, &mut b);
    // O disco de A estragou o rascunho (as duas versões), por fora do programa.
    a.conn.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", []).unwrap();
    a.conn
        .execute("UPDATE trabalho SET estado_json = '{x', estado_anterior_json = NULL WHERE id = ?1", [&g.id])
        .unwrap();
    a.conn.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", []).unwrap();
    recuperacao::registrar_entrada(&a.conn, &a.dispositivo, &ana).unwrap();
    let sit: String = a.conn.query_row("SELECT situacao FROM trabalho WHERE id = ?1", [&g.id], |l| l.get(0)).unwrap();
    assert_eq!(sit, "sem_conserto");
    trocar(&mut a, &mut b);
    let sit_b: String = b.conn.query_row("SELECT situacao FROM trabalho WHERE id = ?1", [&g.id], |l| l.get(0)).unwrap();
    assert_eq!(sit_b, "aberto", "a marca do estrago de A não vai para B");
    let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &g.id, "", "").unwrap().unwrap();
    assert_eq!(aberto.estado["nome"], "Vela de ignição", "em B o rascunho continua inteiro");
}

#[test]
fn t081_f4_editado_nos_dois_nao_vira_conflito_para_o_gerente() {
    let (mut a, mut b, ana, _) = loja();
    let g = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Amortecedor", true)).unwrap();
    trocar(&mut a, &mut b);
    recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca(&g.id, "", "Amortecedor A", true)).unwrap();
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana, conferida(&b, peca(&g.id, "", "Amortecedor B", true))).unwrap();
    trocar(&mut a, &mut b);
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM sync_conflito WHERE tabela = 'trabalho'"), 0);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM sync_conflito WHERE tabela = 'trabalho'"), 0);
    let ta = painel(&a, &ana).meus.iter().find(|r| r.id == g.id).unwrap().titulo.clone();
    let tb = painel(&b, &ana).meus.iter().find(|r| r.id == g.id).unwrap().titulo.clone();
    assert_eq!(ta, tb, "os dois computadores ficam com a mesma versão");
}

#[test]
fn t081_f4_computador_de_versao_antiga_nao_recebe_rascunho() {
    let (a, _b, ana, _) = loja();
    recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Bomba d'água", true)).unwrap();
    let (lista, _) = sync::alteracoes_desde(&a.conn, 0, 500).unwrap();
    let alt = lista.iter().find(|x| x.tabela == "trabalho").expect("o rascunho vira alteração da troca");
    assert!(sync::incompatibilidade(36, alt).is_some(), "a 0.9.19 não tem como guardar o rascunho");
    assert!(sync::incompatibilidade(37, alt).is_none());
}

#[test]
fn t081_segunda_nova_peca_nao_sobrescreve_nem_apaga_a_primeira() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    let g1 = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca("", "", "Correia dentada", true)).unwrap();
    // Outra "Nova peça": a tela ainda não tem rascunho (id vazio).
    let g2 = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca("", "", "Filtro de óleo", false)).unwrap();
    assert_ne!(g1.id, g2.id, "a segunda Nova peça é outro rascunho");
    let p = painel(&b, &ana);
    assert_eq!(p.meus.len(), 2, "os dois rascunhos ficam");
    assert!(p.meus.iter().any(|r| r.titulo == "Correia dentada"), "o anotado não foi sobrescrito");

    // Uma terceira Nova peça salva (ou largada) antes do primeiro guardar pede o fim pela chave, sem id: não apaga
    // os rascunhos das outras.
    assert!(!recuperacao::concluir_meu(&b.conn, &b.dispositivo, &ana, "", "peca", "").unwrap());
    assert_eq!(painel(&b, &ana).meus.len(), 2, "nada se perde");
}

/// 016 T096 (análise 37, achado 6): abrir a peça pelo caminho normal (a tela ainda sem o id do rascunho) não
/// sobrescreve o rascunho anotado da mesma peça, nem o apaga ao salvar a ficha. Duas gravações automáticas bastavam
/// para a anotação sumir.
#[test]
fn t096_abrir_a_peca_nao_sobrescreve_nem_apaga_o_anotado() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    let anotado = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca("", "P1", "Correia anotada", true)).unwrap();
    // A Ana abre a mesma peça pela lista e mexe: a tela guarda sem id, duas vezes.
    let novo = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca("", "P1", "Correia mexida", false)).unwrap();
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca(&novo.id, "P1", "Correia mexida 2", false)).unwrap();
    assert_ne!(novo.id, anotado.id, "o caminho normal não reaproveita o rascunho anotado");
    let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &anotado.id, "", "").unwrap().unwrap();
    assert_eq!(aberto.estado["nome"], "Correia anotada", "a anotação continua inteira");
    assert!(painel(&b, &ana).meus.iter().any(|r| r.id == anotado.id && r.anotado), "e continua anotada");

    // Salvar a ficha antes do primeiro guardar (sem id) não apaga o anotado.
    recuperacao::concluir_meu(&b.conn, &b.dispositivo, &ana, "", "peca", "P1").unwrap();
    assert!(painel(&b, &ana).meus.iter().any(|r| r.id == anotado.id), "salvar a ficha não leva a anotação");
}

/// 016 T096: o mesmo para o rascunho começado no outro computador (chegou pela troca, não anotado).
#[test]
fn t096_abrir_a_peca_nao_sobrescreve_o_rascunho_vindo_do_outro_computador() {
    let (mut a, mut b, ana, _) = loja();
    let de_a = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "P1", "Correia de A", false)).unwrap();
    trocar(&mut a, &mut b);
    let em_b = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca("", "P1", "Correia de B", false)).unwrap();
    assert_ne!(em_b.id, de_a.id, "em B o caminho normal começa outro rascunho");
    recuperacao::concluir_meu(&b.conn, &b.dispositivo, &ana, "", "peca", "P1").unwrap();
    let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &de_a.id, "", "").unwrap().unwrap();
    assert_eq!(aberto.estado["nome"], "Correia de A", "o rascunho de A continua inteiro em B");
    trocar(&mut a, &mut b);
    assert!(painel(&a, &ana).meus.iter().any(|r| r.id == de_a.id), "e continua em A");
}

#[test]
fn t096_anotacao_e_outro_trabalho_sobrevivem_ao_descarte_sem_id() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    let alvo = peca_cadastrada(&b, &ana);
    let anotado = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca("", &alvo, "Edição A", true)).unwrap();
    let outro = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca("", &alvo, "Edição B", false)).unwrap();
    assert_ne!(anotado.id, outro.id);

    recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca(&anotado.id, &alvo, "Edição A retomada", false)).unwrap();
    assert!(painel(&b, &ana).meus.iter().any(|r| r.id == anotado.id && !r.anotado));
    assert!(!recuperacao::concluir_meu(&b.conn, &b.dispositivo, &ana, "", "peca", &alvo).unwrap());
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho"), 2);
    let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &outro.id, "", "").unwrap().unwrap();
    assert_eq!(aberto.estado["nome"], "Edição B");
}

#[test]
fn t096_id_desaparecido_nao_sobrescreve_outro_trabalho() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    let alvo = peca_cadastrada(&b, &ana);
    let antigo = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca("", &alvo, "Antigo", true)).unwrap();
    let outro = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca("", &alvo, "Outro", false)).unwrap();
    recuperacao::concluir_meu(&b.conn, &b.dispositivo, &ana, &antigo.id, "", "").unwrap();

    let novo = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca(&antigo.id, &alvo, "Novo", false)).unwrap();
    assert_ne!(novo.id, antigo.id);
    assert_ne!(novo.id, outro.id);
    let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &outro.id, "", "").unwrap().unwrap();
    assert_eq!(aberto.estado["nome"], "Outro");
}

#[test]
fn t096_volta_de_b_para_a_nao_reaproveita_trabalho_sem_id() {
    let (mut a, mut b, ana, _) = loja();
    let alvo = peca_cadastrada(&a, &ana);
    trocar(&mut a, &mut b);
    let original = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", &alvo, "Edição A", false)).unwrap();
    trocar(&mut a, &mut b);
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana, conferida(&b, peca(&original.id, &alvo, "Edição B", false)))
        .unwrap();
    trocar(&mut a, &mut b);

    let novo = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", &alvo, "Nova edição A", false)).unwrap();
    assert_ne!(novo.id, original.id);
    let aberto = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &original.id, "", "").unwrap().unwrap();
    assert_eq!(aberto.estado["nome"], "Edição B");
}

/// 016 T092 (análise 37, achado 1): A concluiu a venda e caiu antes de encerrar o rascunho. A marca de operação feita
/// é só de A; o rascunho chegava a B sem ela, e o "Continuar" em B deixava fazer a mesma venda de novo. Agora a
/// conclusão marca o rascunho na mesma transação, e a marca viaja com ele.
#[test]
fn t092_venda_concluida_em_a_nao_se_repete_em_b() {
    use rustinho_nucleo::{despacho, operacoes};
    let (mut a, mut b, ana, _) = loja();
    let venda = |chave: &str| GuardarEntrada {
        tipo: "venda".into(),
        titulo: "Venda no balcão".into(),
        estado: json!({ "itens": [{ "nome": "Correia", "qtd": "1" }] }),
        chave_operacao: chave.into(),
        ..Default::default()
    };
    let g = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, venda("chave-venda-t092")).unwrap();
    trocar(&mut a, &mut b);
    let antes = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &g.id, "", "").unwrap().unwrap();
    assert!(!antes.resumo.ja_concluida, "a venda ainda não foi feita");

    // Em A, a venda é concluída (a mesma chamada de todo comando que não se repete) e o programa cai antes do
    // `trabalho_concluir`.
    let op = operacoes::identificar("venda_concluir", "chave-venda-t092", &ana, &json!({}));
    despacho::marcar_feita(&a.conn, Some(&op), &json!({ "numero": 7 })).unwrap();
    trocar(&mut a, &mut b);

    assert_eq!(contar(&b, "SELECT COUNT(*) FROM operacao_feita"), 0, "a marca de operação feita não viaja");
    let em_b = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &g.id, "", "").unwrap().unwrap();
    assert!(em_b.resumo.ja_concluida, "B reconhece a venda feita em A: o Continuar não a faz de novo");
    assert_eq!(em_b.estado, serde_json::Value::Null, "sem formulário para reenviar");
    assert_eq!(em_b.resultado_concluida["numero"], 7, "o Ver conclusão mostra a venda de A");
    let outra_op = operacoes::identificar("venda_concluir", "outra-chave", &ana, &json!({}));
    assert!(operacoes::exigir_trabalho_livre(&b.conn, &g.id, &ana, false, Some(&outra_op)).is_err());
    let em_a = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &g.id, "", "").unwrap().unwrap();
    assert!(em_a.resumo.ja_concluida);

    // O mesmo rascunho guardado com outra chave (uma venda nova na mesma tela) deixa de estar concluído.
    let mut nova = venda("chave-venda-t092-b");
    nova.id = g.id.clone();
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana, conferida(&b, nova)).unwrap();
    let outra = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &g.id, "", "").unwrap().unwrap();
    assert!(!outra.resumo.ja_concluida, "a chave nova é outra venda");
    assert_eq!(outra.estado["itens"][0]["nome"], "Correia");
}

/// T092/B1: os testes abaixo usam venda real (pagamento e baixa) pelo atendente do comando.
struct AcessoVenda;
impl rustinho_nucleo::despacho::Acesso for AcessoVenda {
    fn pode_sem_senha(&mut self, _: &rusqlite::Connection, _: &str) -> rustinho_nucleo::erro::Resultado<bool> {
        Ok(true)
    }
    fn pode_ler(&mut self, _: &rusqlite::Connection, _: &str) -> rustinho_nucleo::erro::Resultado<bool> {
        Ok(true)
    }
    fn exigir(&mut self, _: &rusqlite::Connection, _: &str) -> rustinho_nucleo::erro::Resultado<()> {
        Ok(())
    }
}

fn peca_para_venda(b: &Banco, usuario: &str) -> String {
    let mut f = produtos::ficha_nova(&b.conn).unwrap();
    f.nome = "Correia de venda".into();
    f.estoque_inicial = "5".into();
    f.precos = vec![produtos::PrecoFicha { tabela: 1, preco: "30".into(), ..Default::default() }];
    produtos::salvar(&b.conn, &b.dispositivo, usuario, &f).unwrap()
}

fn guardar_venda(b: &Banco, usuario: &str, peca: &str, chave: &str) -> String {
    let g = GuardarEntrada {
        tipo: "venda".into(),
        titulo: "Carrinho".into(),
        estado: json!({ "itens": [{ "produtoId": peca, "quantidade": "1" }],
                        "chaveVenda": chave, "chaveOrcamento": format!("{chave}-orc") }),
        chave_operacao: chave.into(),
        ..Default::default()
    };
    recuperacao::guardar(&b.conn, &b.dispositivo, usuario, g).unwrap().id
}

/// Venda, pagamento, baixa e marca entram na mesma transação.
fn concluir_documento(
    b: &mut Banco,
    usuario: &str,
    trabalho: &str,
    peca: &str,
    chave: &str,
    comando: &str,
    gerente: bool,
) -> rustinho_nucleo::erro::Resultado<serde_json::Value> {
    let pagamentos =
        if comando == "venda_concluir" { json!([{ "forma": "dinheiro", "valor": "30" }]) } else { json!([]) };
    let dados = json!({
        "trabalhoId": trabalho,
        "itens": [{ "produtoId": peca, "quantidade": "1" }],
        "tabela": 1,
        "pagamentos": pagamentos
    });
    chamar_documento(b, usuario, chave, comando, gerente, dados)
}

fn chamar_documento(
    b: &mut Banco,
    usuario: &str,
    chave: &str,
    comando: &str,
    gerente: bool,
    dados: serde_json::Value,
) -> rustinho_nucleo::erro::Resultado<serde_json::Value> {
    use rustinho_nucleo::{despacho::Pedido, operacoes};
    let op = operacoes::identificar(comando, chave, usuario, &dados);
    let mut acesso = AcessoVenda;
    let disp = b.dispositivo.clone();
    let mut pedido =
        Pedido::novo(&mut b.conn, &disp, usuario, gerente, false, None, &mut acesso).com_operacao(Some(op));
    let atender = rustinho_nucleo::vendas::COMANDOS.iter().find(|c| c.nome == comando).unwrap().funcao;
    atender(&mut pedido, dados)
}

/// Revisão 11 (c7): o recebimento real pelo atendente do comando, com a chave da tela.
fn chamar_recebimento(
    b: &mut Banco,
    usuario: &str,
    chave: &str,
    dados: serde_json::Value,
) -> rustinho_nucleo::erro::Resultado<serde_json::Value> {
    use rustinho_nucleo::{despacho::Pedido, operacoes, receber};
    let op = operacoes::identificar("receber_baixar", chave, usuario, &dados);
    let mut acesso = AcessoVenda;
    let disp = b.dispositivo.clone();
    let mut pedido = Pedido::novo(&mut b.conn, &disp, usuario, false, false, None, &mut acesso).com_operacao(Some(op));
    let atender = receber::COMANDOS.iter().find(|c| c.nome == "receber_baixar").unwrap().funcao;
    atender(&mut pedido, dados)
}

/// O resumo atual do trabalho neste computador (o que a tela atual manda como `resumoEsperado`).
fn resumo_de(b: &Banco, id: &str) -> String {
    b.conn.query_row("SELECT resumo_sha256 FROM trabalho WHERE id = ?1", [id], |l| l.get(0)).unwrap()
}

/// 016 c7: quem altera um trabalho recebido manda a versão que abriu, como a tela faz (`Api.qml`).
fn conferida(b: &Banco, mut e: GuardarEntrada) -> GuardarEntrada {
    e.resumo_esperado = Some(resumo_de(b, &e.id));
    e
}

/// Um cliente com uma parcela de 100 em aberto, lançada em `b`.
fn cliente_com_parcela(b: &Banco, usuario: &str) -> (String, String) {
    use rustinho_nucleo::{pessoas, receber};
    let mut ficha = pessoas::ficha_nova(&b.conn, "cliente").unwrap();
    ficha.nome = "Cliente da parcela".into();
    let cliente = pessoas::salvar(&b.conn, &b.dispositivo, usuario, &ficha).unwrap();
    let parcelas = receber::lancar(
        &b.conn,
        &b.dispositivo,
        usuario,
        &receber::LancamentoEntrada {
            cliente_id: cliente.clone(),
            descricao: "Parcela de teste".into(),
            valor: "100".into(),
            parcelas: 1,
            primeiro_vencimento: String::new(),
        },
    )
    .unwrap();
    (cliente, parcelas[0].clone())
}

fn conferir_uma_venda(b: &Banco, peca: &str) {
    use rustinho_nucleo::estoque;
    assert_eq!(contar(b, "SELECT COUNT(*) FROM venda WHERE tipo = 'venda'"), 1);
    assert_eq!(contar(b, "SELECT COUNT(*) FROM venda_pagamento"), 1);
    assert_eq!(contar(b, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'venda'"), 1);
    assert_eq!(estoque::saldo(&b.conn, peca).unwrap(), 4_000);
}

#[test]
fn t092_venda_real_nao_se_repete_apos_troca_queda_limpeza_e_edicao_concorrente() {
    use rustinho_nucleo::caixa;
    for variante in ["queda", "limpeza", "edicao"] {
        let (mut a, mut b, ana, _) = loja();
        let peca = peca_para_venda(&a, &ana);
        caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
        trocar(&mut a, &mut b);
        caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
        let trabalho = guardar_venda(&a, &ana, &peca, "chave-venda-t092");
        trocar(&mut a, &mut b);
        let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &trabalho, "", "").unwrap().unwrap();
        assert!(!aberto.resumo.ja_concluida);
        if variante == "edicao" {
            let edicao = GuardarEntrada {
                id: trabalho.clone(),
                tipo: "venda".into(),
                titulo: "Carrinho editado".into(),
                estado: json!({ "itens": [{ "produtoId": peca, "quantidade": "1" }], "nota": "editado em B" }),
                chave_operacao: "chave-venda-t092".into(),
                ..Default::default()
            };
            recuperacao::guardar(&b.conn, &b.dispositivo, &ana, conferida(&b, edicao)).unwrap();
        }
        let venda =
            concluir_documento(&mut a, &ana, &trabalho, &peca, "chave-venda-t092", "venda_concluir", false).unwrap();
        assert_eq!(venda["tipo"], "venda");
        conferir_uma_venda(&a, &peca);
        if variante == "limpeza" {
            assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &trabalho, "", "").unwrap());
        }
        trocar(&mut a, &mut b);
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM operacao_feita"), 0);
        assert!(concluir_documento(&mut b, &ana, &trabalho, &peca, "chave-b", "venda_concluir", false).is_err());
        conferir_uma_venda(&b, &peca);
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao WHERE id NOT LIKE '%-chave'"), 1);
        if variante != "limpeza" {
            let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &trabalho, "", "").unwrap().unwrap();
            assert!(aberto.resumo.ja_concluida);
            assert_eq!(aberto.estado, serde_json::Value::Null);
            assert_eq!(aberto.resultado_concluida["id"], venda["id"]);
            let de_novo = GuardarEntrada {
                id: trabalho,
                tipo: "venda".into(),
                estado: json!({ "itens": [] }),
                ..Default::default()
            };
            assert!(recuperacao::guardar(&b.conn, &b.dispositivo, &ana, de_novo).is_err());
        }
    }
}

#[test]
fn t092_contrato_antigo_publica_a_conclusao_do_carrinho() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let trabalho = guardar_venda(&a, &ana, &peca, "chave-antiga");
    trocar(&mut a, &mut b);
    let dados = json!({
        "itens": [{ "produtoId": peca, "quantidade": "1" }],
        "tabela": 1,
        "pagamentos": [{ "forma": "dinheiro", "valor": "30" }]
    });
    let venda = chamar_documento(&mut a, &ana, "chave-antiga", "venda_concluir", false, dados).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM trabalho_conclusao WHERE id NOT LIKE '%-chave'"), 1);
    trocar(&mut a, &mut b);
    assert!(concluir_documento(&mut b, &ana, &trabalho, &peca, "outra-chave", "venda_concluir", false).is_err());
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM venda WHERE tipo = 'venda'"), 1);
    let (_, resposta) = rustinho_nucleo::operacoes::conclusao_do_trabalho(&b.conn, &trabalho).unwrap().unwrap();
    assert_eq!(resposta["id"], venda["id"]);
}

#[test]
fn t092_primeiro_lote_da_venda_grande_ja_protege_o_carrinho() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let pecas: Vec<String> = (0..99).map(|_| peca_para_venda(&a, &ana)).collect();
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let trabalho = guardar_venda(&a, &ana, &pecas[0], "chave-grande");
    trocar(&mut a, &mut b);
    let desde: i64 = a.conn.query_row("SELECT COALESCE(MAX(seq), 0) FROM alteracao", [], |l| l.get(0)).unwrap();
    let itens: Vec<_> = pecas.iter().map(|id| json!({"produtoId": id, "quantidade": "1"})).collect();
    let dados = json!({
        "trabalhoId": trabalho, "itens": itens, "tabela": 1,
        "pagamentos": [{"forma": "dinheiro", "valor": "2970"}]
    });
    chamar_documento(&mut a, &ana, "chave-grande", "venda_concluir", false, dados).unwrap();
    // A compactação periódica pode rodar antes de o outro caixa pedir.
    sync::compactar(&a.conn).unwrap();
    let (primeiro, mais) = sync::alteracoes_desde(&a.conn, desde, 200).unwrap();
    assert!(mais, "a conclusão precisa atravessar mais de um lote");
    assert!(primeiro.iter().any(|x| x.tabela == "trabalho_conclusao"));
    sync::aplicar(&mut b.conn, &primeiro).unwrap();
    assert!(concluir_documento(&mut b, &ana, &trabalho, &pecas[0], "outra-chave", "venda_concluir", false).is_err());
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM venda WHERE tipo = 'venda'"), 1);
}

#[test]
fn t092_aviso_de_duplicidade_nasce_com_o_lote_recebido() {
    let (a, mut b, _, _) = loja();
    let desde: i64 = a.conn.query_row("SELECT COALESCE(MAX(seq), 0) FROM alteracao", [], |l| l.get(0)).unwrap();
    for (banco, id, documento) in [(&a, "conclusao-a", "venda-a"), (&b, "conclusao-b", "venda-b")] {
        banco
            .conn
            .execute(
                "INSERT INTO trabalho_conclusao
                 (id, trabalho_id, comando, operacao_hex, operador_id, documento_id, resumo, resultado, feita_em)
                 VALUES (?1, 'mesmo-carrinho', 'venda_concluir', ?1, 'ana', ?2, '', '{}', '2026-12-14')",
                rusqlite::params![id, documento],
            )
            .unwrap();
    }
    let (lista, _) = sync::alteracoes_desde(&a.conn, desde, 200).unwrap();
    sync::aplicar(&mut b.conn, &lista).unwrap();
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao"), 2);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'trabalho_conclusao'"), 1);
    assert_eq!(contar(&b, "SELECT COUNT(DISTINCT documento_id) FROM trabalho_conclusao"), 2);
}

/// rev016-codigo-4: a cópia restaurada tem a venda feita e já não tem o rascunho; o outro computador ainda o tem.
#[test]
fn t092_venda_antiga_sem_rascunho_impede_repetir_no_outro_computador() {
    use rustinho_nucleo::{caixa, operacoes};
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let trabalho = guardar_venda(&b, &ana, &peca, "chave-restaurada");
    let op = operacoes::identificar("venda_concluir", "chave-restaurada", &ana, &json!({}));
    operacoes::marcar(&a.conn, &op, &json!({ "id": "v-antiga" })).unwrap();
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 1);
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);
    trocar(&mut a, &mut b);
    assert!(concluir_documento(&mut b, &ana, &trabalho, &peca, "chave-restaurada", "venda_concluir", false).is_err());
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM venda WHERE tipo = 'venda'"), 0);
    let g = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &trabalho, "", "").unwrap().unwrap();

    assert!(
        g.resumo.ja_concluida
            && g.estado.is_null()
            && !g.resumo.versao_preservada
            && g.resultado_concluida == json!({"id":"v-antiga"}),
        "R15_recuperar"
    );

    assert!(painel(&b, &ana).meus.iter().any(|x| x.id == trabalho && x.ja_concluida));
}

/// rev016-codigo-5 2.3: o gerente retoma o carrinho de Ana, desativada; a venda antiga dela continua valendo.
#[test]
fn t092_gerente_nao_repete_a_venda_antiga_do_autor() {
    use rustinho_nucleo::{caixa, operacoes};
    let (mut a, mut b, ana, bruno) = loja();
    usuarios::definir_gerente(&a.conn, &bruno, true).unwrap();
    let peca = peca_para_venda(&a, &ana);
    trocar(&mut a, &mut b);
    let trabalho = guardar_venda(&b, &ana, &peca, "chave-da-ana");
    let op = operacoes::identificar("venda_concluir", "chave-da-ana", &ana, &json!({}));
    operacoes::marcar(&a.conn, &op, &json!({ "id": "v-antiga" })).unwrap();
    operacoes::reconciliar_antigas(&a.conn).unwrap();
    trocar(&mut a, &mut b);
    usuarios::alterar(&b.conn, &ana, "Ana", false, None).unwrap();
    caixa::abrir(&b.conn, &b.dispositivo, &bruno, "Caixa 2", "0").unwrap();
    assert!(concluir_documento(&mut b, &bruno, &trabalho, &peca, "chave-da-ana", "venda_concluir", true).is_err());
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM venda WHERE tipo = 'venda'"), 0);
}

/// rev016-codigo-5 2.3.1: vendido de novo antes de a venda antiga chegar (pela autora ou pelo gerente): o aviso nasce.
#[test]
fn t092_venda_repetida_antes_de_a_antiga_chegar_gera_aviso() {
    use rustinho_nucleo::{caixa, operacoes};
    for pelo_gerente in [false, true] {
        let (mut a, mut b, ana, bruno) = loja();
        usuarios::definir_gerente(&a.conn, &bruno, true).unwrap();
        let peca = peca_para_venda(&a, &ana);
        trocar(&mut a, &mut b);
        let trabalho = guardar_venda(&b, &ana, &peca, "chave-dupla");
        let op = operacoes::identificar("venda_concluir", "chave-dupla", &ana, &json!({}));
        operacoes::marcar(&a.conn, &op, &json!({ "id": "v-antiga" })).unwrap();
        operacoes::reconciliar_antigas(&a.conn).unwrap();
        let quem = if pelo_gerente { &bruno } else { &ana };
        if pelo_gerente {
            usuarios::alterar(&b.conn, &ana, "Ana", false, None).unwrap();
        }
        caixa::abrir(&b.conn, &b.dispositivo, quem, "Caixa 2", "0").unwrap();
        concluir_documento(&mut b, quem, &trabalho, &peca, "chave-dupla", "venda_concluir", pelo_gerente).unwrap();
        trocar(&mut a, &mut b);
        for banco in [&a, &b] {
            assert_eq!(
                contar(banco, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'trabalho_conclusao'"),
                1,
                "pelo gerente: {pelo_gerente}"
            );
        }
    }
}

#[test]
fn t092_gerente_e_orcamento_preservam_autoria_e_bloqueiam_repeticao() {
    use rustinho_nucleo::{caixa, estoque};
    let (mut a, _, ana, bruno) = loja();
    usuarios::definir_gerente(&a.conn, &bruno, true).unwrap();
    let carla = usuarios::criar(&a.conn, &a.dispositivo, "Carla", "balcao-roxo-2026", true).unwrap().id;
    usuarios::definir_gerente(&a.conn, &carla, true).unwrap();
    let peca = peca_para_venda(&a, &ana);
    let venda = guardar_venda(&a, &ana, &peca, "venda-ana");
    let orcamento = guardar_venda(&a, &ana, &peca, "orcamento-ana");
    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    caixa::abrir(&a.conn, &a.dispositivo, &bruno, "Caixa 1", "0").unwrap();
    recuperacao::gerente_abrir_desativado(&a.conn, &a.dispositivo, &bruno, &venda, "Terminar venda").unwrap();
    let feita = concluir_documento(&mut a, &bruno, &venda, &peca, "venda-ana", "venda_concluir", true).unwrap();
    assert_eq!(feita["tipo"], "venda");
    let autor = |b: &Banco, id: &str| -> (String, String) {
        b.conn
            .query_row(
                "SELECT t.usuario_id, c.operador_id FROM trabalho t JOIN trabalho_conclusao c ON c.trabalho_id = t.id
                  WHERE t.id = ?1",
                [id],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .unwrap()
    };
    assert_eq!(autor(&a, &venda), (ana.clone(), bruno.clone()));
    recuperacao::gerente_concluir_desativado(&a.conn, &a.dispositivo, &bruno, &venda, "Venda concluída").unwrap();
    assert!(concluir_documento(&mut a, &carla, &venda, &peca, "venda-ana", "venda_concluir", true).is_err());
    conferir_uma_venda(&a, &peca);

    recuperacao::gerente_abrir_desativado(&a.conn, &a.dispositivo, &bruno, &orcamento, "Terminar orçamento").unwrap();
    let salvo =
        concluir_documento(&mut a, &bruno, &orcamento, &peca, "orcamento-ana-orc", "orcamento_salvar", true).unwrap();
    assert_eq!(salvo["tipo"], "orcamento");
    assert_eq!(autor(&a, &orcamento), (ana.clone(), bruno.clone()));
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM venda WHERE tipo = 'orcamento'"), 1);
    assert_eq!(estoque::saldo(&a.conn, &peca).unwrap(), 4_000);
    let aberto =
        recuperacao::gerente_abrir_desativado(&a.conn, &a.dispositivo, &bruno, &orcamento, "Ver conclusão").unwrap();
    assert!(aberto.resumo.ja_concluida);
    assert_eq!(aberto.resultado_concluida["id"], salvo["id"]);
    recuperacao::gerente_concluir_desativado(&a.conn, &a.dispositivo, &bruno, &orcamento, "Orçamento salvo").unwrap();
    assert!(
        concluir_documento(&mut a, &carla, &orcamento, &peca, "orcamento-ana-orc", "orcamento_salvar", true).is_err()
    );
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM venda WHERE tipo = 'orcamento'"), 1);
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM venda_pagamento"), 1);
}

#[test]
fn p1_fila_de_compras_fica_no_caixa_e_o_rascunho_comum_chega_ao_outro() {
    use rustinho_nucleo::compras::espera;
    let (mut a, mut b, ana, _) = loja();
    let caminho = |nome: &str| std::env::temp_dir().join(nome).to_string_lossy().into_owned();
    let (um, dois) = (caminho("fila-local-um.xml"), caminho("fila-local-dois.xml"));
    let local = |b: &Banco| {
        b.conn
            .query_row("SELECT id FROM trabalho WHERE tipo='importacao' AND alvo_id='compras'", [], |l| {
                l.get::<_, String>(0)
            })
            .unwrap()
    };
    let fila = |b: &Banco| espera::para_a_tela(&b.conn, &b.dispositivo, &ana).unwrap()["arquivos"].clone();
    espera::esperar_o_cnpj(&a.conn, &a.dispositivo, &ana, std::slice::from_ref(&um)).unwrap();
    espera::esperar_o_cnpj(&b.conn, &b.dispositivo, &ana, std::slice::from_ref(&dois)).unwrap();
    let (id_a, id_b) = (local(&a), local(&b));
    let g = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Teste", true)).unwrap();
    trocar(&mut a, &mut b);
    assert!(recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &g.id, "", "").unwrap().is_some());
    assert_eq!(fila(&a)[0]["caminho"], um);
    assert_eq!(fila(&b)[0]["caminho"], dois);
    for banco in [&a, &b] {
        assert_eq!(contar(banco, "SELECT count(*) FROM trabalho WHERE tipo='importacao' AND alvo_id='compras'"), 1);
    }
    let escolha = serde_json::from_value(json!({"arquivos":[um]})).unwrap();
    espera::tirar(&a.conn, &a.dispositivo, &ana, &escolha).unwrap();
    sync::compactar(&a.conn).unwrap();
    trocar(&mut b, &mut a);
    assert_eq!(fila(&a), json!([]));
    assert_eq!(fila(&b)[0]["caminho"], dois);
    for banco in [&a, &b] {
        let (pagina, mais) = sync::alteracoes_desde(&banco.conn, 0, 1000).unwrap();
        assert!(!mais);
        let enviado = serde_json::to_string(&pagina).unwrap();
        assert!(!enviado.contains("fila-local-") && !enviado.contains(&id_a) && !enviado.contains(&id_b));
    }
}

#[test]
fn p1_metas_em_dois_caixas_nao_geram_conflito_de_venda() {
    use rustinho_nucleo::{despacho::Pedido, dre};
    let (mut a, mut b, ana, _) = loja();
    let salvar = dre::COMANDOS.iter().find(|c| c.nome == "dre_meta_salvar").unwrap().funcao;
    for (i, chave_b) in ["b", "comum"].into_iter().enumerate() {
        let mut d = GuardarEntrada {
            tipo: "janelinha".into(),
            alvo_id: "dre_meta_salvar".into(),
            estado: json!({"periodo":0,"indicador":0,"vendedorId":"","valor":"50"}),
            ..Default::default()
        };
        let g = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, d.clone()).unwrap();
        trocar(&mut a, &mut b);
        d.id = g.id.clone();
        d.resumo_esperado = Some(g.resumo_sha256.clone());
        d.estado["periodo"] = json!(1);
        let h = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, d).unwrap();
        let chave_a = if i == 0 { "a" } else { "comum" };
        for (banco, periodo, chave, r) in [(&mut a, "mes", chave_a, g), (&mut b, "semana", chave_b, h)] {
            let mut acesso = AcessoVenda;
            let mut p = Pedido::novo(&mut banco.conn, &banco.dispositivo, &ana, true, false, None, &mut acesso);
            salvar(
                &mut p,
                json!({
                    "trabalhoId":r.id,"resumoEsperado":r.resumo_sha256,"chaveOperacao":chave,
                    "periodo":periodo,"indicador":"vendas","vendedorId":"","valor":"50"
                }),
            )
            .unwrap();
        }
        trocar(&mut a, &mut b);
        for banco in [&a, &b] {
            assert_eq!(contar(banco, "SELECT count(*) FROM meta WHERE ativo AND valor=5000"), 2);
            let avisos = sync::conflitos(&banco.conn).unwrap();
            let metas: Vec<_> = avisos.iter().filter(|c| c.tipo == "trabalho_conclusao").collect();
            assert_eq!(metas.len(), i + 1);
            assert!(metas.iter().all(|c| c.tabela == "meta" && c.texto.contains("Metas") && !c.pode_usar));
        }
    }
}

#[test]
fn t092_duas_conclusoes_sem_rede_ficam_visiveis_sem_apagar_documentos() {
    use rustinho_nucleo::{caixa, estoque};
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let trabalho = guardar_venda(&a, &ana, &peca, "chave-base");
    trocar(&mut a, &mut b);
    let va = concluir_documento(&mut a, &ana, &trabalho, &peca, "sem-rede-a", "venda_concluir", false).unwrap();
    let mut pedido = pedido_r15(&peca);
    pedido["trabalhoId"] = json!(trabalho);
    pedido["resumoEsperado"] = json!(resumo_de(&b, &trabalho));
    let vb = chamar_documento(&mut b, &ana, "sem-rede-b", "venda_concluir", false, pedido).unwrap();
    assert_ne!(va["id"], vb["id"]);
    trocar(&mut a, &mut b);
    for banco in [&a, &b] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM trabalho_conclusao WHERE id NOT LIKE '%-chave'"), 2);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM venda WHERE tipo = 'venda'"), 2);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM venda_pagamento"), 2);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'venda'"), 2);
        assert_eq!(estoque::saldo(&banco.conn, &peca).unwrap(), 3_000);
        let abertos = "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'trabalho_conclusao' AND resolvido_em IS NULL";
        assert_eq!(contar(banco, abertos), 1);
        let lista = rustinho_nucleo::sync::conflitos(&banco.conn).unwrap();
        assert!(lista
            .iter()
            .any(|c| c.tipo == "trabalho_conclusao" && c.texto.contains("nº") && c.texto.contains("pagamentos")));
        assert!(rustinho_nucleo::sync::conflitos_abertos(&banco.conn).unwrap() > 0);
    }
}

/// 016 T095 (análise 37, achado 5): a contagem do fechamento começada em A chega a B pela troca. Em B, o caixa aberto
/// não é o dela (ou nenhum está aberto); a tela tomava isso por "já fechado" e tirava a contagem dos Rascunhos (e a
/// exclusão voltava para A). Agora o núcleo diz se o caixa dela foi de fato fechado; só então ela sai.
#[test]
fn t095_contagem_do_caixa_aberto_em_outro_computador_nao_sai_dos_rascunhos() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let sessao = caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "50").unwrap();
    let contagem = GuardarEntrada {
        tipo: "caixa".into(),
        alvo_id: sessao.clone(),
        titulo: "Fechamento do Caixa 1".into(),
        estado: json!({ "contado": "123,45", "obs": "" }),
        ..Default::default()
    };
    let g = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, contagem).unwrap();
    trocar(&mut a, &mut b);
    let em_b = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &g.id, "", "").unwrap().unwrap();
    assert!(!em_b.resumo.caixa_fechado, "o Caixa 1 continua aberto em A: a contagem fica");
    assert_eq!(em_b.estado["contado"], "123,45");

    caixa::fechar(&a.conn, &a.dispositivo, &ana, "123,45", "").unwrap();
    trocar(&mut a, &mut b);
    let depois = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &g.id, "", "").unwrap().unwrap();
    assert!(depois.resumo.caixa_fechado, "fechado em A: em B a contagem não serve mais");
}

#[test]
fn t095_fechar_y_nao_apaga_contagem_de_x_da_ana() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, bruno) = loja();
    let x = caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "50").unwrap();
    let contagem = GuardarEntrada {
        tipo: "caixa".into(),
        alvo_id: x,
        titulo: "Fechamento do Caixa 1".into(),
        estado: json!({ "contado": "123,45", "obs": "Conferir notas" }),
        ..Default::default()
    };
    let guardado = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, contagem).unwrap();
    usuarios::definir_gerente(&a.conn, &bruno, true).unwrap();
    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    trocar(&mut a, &mut b);

    let y = caixa::abrir(&b.conn, &b.dispositivo, &bruno, "Caixa 2", "50").unwrap();
    let aberto =
        recuperacao::gerente_abrir_desativado(&b.conn, &b.dispositivo, &bruno, &guardado.id, "Conferir contagem")
            .unwrap();
    assert_ne!(aberto.resumo.alvo_id, y);
    assert_eq!(aberto.estado["contado"], "123,45");

    caixa::fechar(&b.conn, &b.dispositivo, &bruno, "50", "").unwrap();
    assert!(
        recuperacao::gerente_concluir_desativado(&b.conn, &b.dispositivo, &bruno, &guardado.id, "Fechamento").is_err()
    );
    trocar(&mut a, &mut b);
    let preservado = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &guardado.id, "", "").unwrap().unwrap();
    assert_eq!(preservado.estado["contado"], "123,45");
    assert_eq!(preservado.estado["obs"], "Conferir notas");
}

/// A 0040 marca os carrinhos antigos; guardar de novo e trocar de caixa não retiram a exigência.
#[test]
fn t092_carrinho_antigo_exige_conferencia_para_venda_e_orcamento() {
    use rustinho_nucleo::{caixa, estoque};
    for comando in ["venda_concluir", "orcamento_salvar"] {
        let (mut a, mut b, ana, _) = loja();
        let peca = peca_para_venda(&a, &ana);
        caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
        trocar(&mut a, &mut b);
        caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
        let chave = format!("carrinho-{comando}");
        let trabalho = guardar_venda(&a, &ana, &peca, &chave);
        let marcado =
            |banco: &Banco| painel(banco, &ana).meus.iter().find(|r| r.id == trabalho).unwrap().exige_conferencia;
        assert!(!marcado(&a), "um carrinho novo não é marcado");
        // Equivale à marca que a 0040 põe nas linhas de venda da estrutura 36.
        a.conn.execute("UPDATE trabalho SET exige_conferencia = 1 WHERE id = ?1", [&trabalho]).unwrap();
        trocar(&mut a, &mut b);
        assert!(marcado(&b));
        let edicao = GuardarEntrada {
            id: trabalho.clone(),
            tipo: "venda".into(),
            titulo: "Carrinho editado".into(),
            estado: json!({ "itens": [{ "produtoId": peca, "quantidade": "1" }],
                            "chaveVenda": chave, "chaveOrcamento": format!("{chave}-orc") }),
            chave_operacao: chave.clone(),
            ..Default::default()
        };
        recuperacao::guardar(&b.conn, &b.dispositivo, &ana, conferida(&b, edicao)).unwrap();
        trocar(&mut a, &mut b);
        assert!(marcado(&a));
        let chave_documento = if comando == "orcamento_salvar" { format!("{chave}-orc") } else { chave.clone() };
        let erro = concluir_documento(&mut b, &ana, &trabalho, &peca, &chave_documento, comando, false).unwrap_err();
        assert!(erro.to_string().contains("Confira em Trocas"), "{erro}");
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM venda"), 0);
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM venda_pagamento"), 0);
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'venda'"), 0);

        let pagamentos =
            if comando == "venda_concluir" { json!([{ "forma": "dinheiro", "valor": "30" }]) } else { json!([]) };
        let dados = json!({
            "trabalhoId": trabalho,
            "conferido": true,
        "resumoEsperado": resumo_de(&b,&trabalho),
            "itens": [{ "produtoId": peca, "quantidade": "1" }],
            "tabela": 1,
            "pagamentos": pagamentos
        });
        let feito = chamar_documento(&mut b, &ana, &chave_documento, comando, false, dados).unwrap();
        assert_eq!(feito["tipo"], if comando == "venda_concluir" { "venda" } else { "orcamento" });
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM venda"), 1);
        let saldo = if comando == "venda_concluir" { 4_000 } else { 5_000 };
        assert_eq!(estoque::saldo(&b.conn, &peca).unwrap(), saldo);
    }
}

/// rev016-codigo-7 2.1: apagado em outro caixa e salvo de novo, o carrinho continua pedindo a conferência.
#[test]
fn t092_carrinho_recriado_depois_de_apagado_pede_conferencia() {
    use rustinho_nucleo::caixa;
    let (mut a, _, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    let trabalho = guardar_venda(&a, &ana, &peca, "recriado");
    a.conn.execute("DELETE FROM trabalho WHERE id = ?1", [&trabalho]).unwrap();
    let de_novo = GuardarEntrada {
        id: trabalho,
        tipo: "venda".into(),
        titulo: "Carrinho".into(),
        estado: json!({ "itens": [{ "produtoId": peca, "quantidade": "1" }], "chaveVenda": "recriado" }),
        chave_operacao: "recriado".into(),
        ..Default::default()
    };
    let g = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, de_novo).unwrap();
    assert!(g.exige_conferencia);
    assert!(concluir_documento(&mut a, &ana, &g.id, &peca, "recriado", "venda_concluir", false).is_err());
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM venda"), 0);
}

/// rev016-codigo-8 2.1: a tela que esvaziou o carrinho antigo guarda o novo, sem id, ainda pedindo a conferência.
#[test]
fn t092_carrinho_antigo_montado_de_novo_continua_marcado() {
    let (a, _, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    let g = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        serde_json::from_value(json!({
            "tipo": "venda",
            "titulo": "Carrinho",
            "estado": { "itens": [{ "produtoId": peca, "quantidade": "1" }] },
            "chaveOperacao": "montado-de-novo",
            "exigeConferencia": true
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(g.exige_conferencia);
}

#[test]
fn t092_aviso_de_trabalho_cobre_subconjunto_da_mesma_operacao() {
    let (mut a, mut b, _, _) = loja();
    for (id, operacao, documento) in
        [("c-a", "operacao-um", "v-a"), ("c-b", "operacao-um", "v-b"), ("c-c", "operacao-dois", "v-c")]
    {
        a.conn
            .execute(
                "INSERT INTO trabalho_conclusao
                 (id, trabalho_id, comando, operacao_hex, operador_id, documento_id, resumo, resultado, feita_em)
                 VALUES (?1, 'mesmo-carrinho', 'venda_concluir', ?2, 'ana', ?3, '', '{}', '2026-12-14')",
                rusqlite::params![id, operacao, documento],
            )
            .unwrap();
    }
    trocar(&mut a, &mut b);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'trabalho_conclusao'"), 1);
}

#[test]
fn t092_conclusoes_historicas_com_documentos_distintos_viajam_ambas() {
    use rustinho_nucleo::operacoes;
    let (mut a, mut b, ana, _) = loja();
    let op = operacoes::identificar("venda_concluir", "chave-historica", &ana, &json!({}));
    operacoes::marcar(&a.conn, &op, &json!({ "id": "v-a" })).unwrap();
    operacoes::marcar(&b.conn, &op, &json!({ "id": "v-b" })).unwrap();
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 1);
    assert_eq!(operacoes::reconciliar_antigas(&b.conn).unwrap(), 1);
    trocar(&mut a, &mut b);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao"), 2);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'trabalho_conclusao'"), 1);
}

#[test]
fn conclusoes_atomicas_compartilham_a_mesma_trava_duravel() {
    use rustinho_nucleo::{despacho, operacoes};

    let (mut a, mut b, ana, _) = loja();
    let casos = [
        ("peca", "produto_salvar"),
        ("pessoa", "pessoa_salvar"),
        ("receber", "receber_baixar"),
        ("receber", "receber_lancar"),
        ("os", "os_salvar"),
        ("os", "os_rascunho_salvar"),
        ("compra", "compra_lancar"),
        ("devolucao", "devolucao_gravar"),
        ("caixa", "caixa_fechar"),
    ];
    let mut trabalhos = Vec::new();
    for (tipo, comando) in casos {
        let chave = format!("compartilhado-{comando}");
        let guardado = recuperacao::guardar(
            &a.conn,
            &a.dispositivo,
            &ana,
            GuardarEntrada {
                tipo: tipo.into(),
                titulo: format!("Trabalho {tipo}"),
                estado: json!({ "etapa": "aberta" }),
                chave_operacao: chave.clone(),
                ..Default::default()
            },
        )
        .unwrap();
        trabalhos.push((guardado.id, comando, chave));
    }
    trocar(&mut a, &mut b);

    for (_, comando, chave) in &trabalhos {
        let op = operacoes::identificar(comando, chave, &ana, &json!({}));
        let tx = a.conn.transaction().unwrap();
        despacho::marcar_feita(&tx, Some(&op), &json!({ "id": format!("efeito-{comando}") })).unwrap();
        tx.commit().unwrap();
    }
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM trabalho_conclusao"), casos.len() as i64);
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);
    trocar(&mut a, &mut b);

    for (_, comando, chave) in &trabalhos {
        let op = operacoes::identificar(comando, chave, &ana, &json!({}));
        let tx = b.conn.transaction().unwrap();
        let erro = despacho::marcar_feita(&tx, Some(&op), &json!({ "id": "segunda" })).unwrap_err();
        assert!(erro.to_string().contains("já foi concluído"), "{comando}: {erro}");
        // Sem commit: nem a chave local da tentativa fica gravada.
    }
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM operacao_feita"), 0);
}

#[test]
fn duas_conclusoes_de_recebimento_sem_rede_geram_aviso_legivel() {
    use rustinho_nucleo::{despacho, operacoes};

    let (mut a, mut b, ana, _) = loja();
    let guardado = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            titulo: "Recebimento".into(),
            estado: json!({ "valor": "30" }),
            chave_operacao: "receber-sem-rede".into(),
            ..Default::default()
        },
    )
    .unwrap();
    trocar(&mut a, &mut b);

    // Cada caixa abriu a sua versão antes de ficar sem comunicação.
    let preparar = |banco: &Banco| {
        let aberto =
            recuperacao::abrir_meu(&banco.conn, &banco.dispositivo, &ana, &guardado.id, "", "").unwrap().unwrap();
        assert!(!aberto.resumo.resumo_sha256.is_empty());
        let dados = json!({
            "trabalhoId": guardado.id.as_str(),
            "resumoEsperado": aberto.resumo.resumo_sha256
        });
        operacoes::identificar("receber_baixar", "receber-sem-rede", &ana, &dados)
    };
    let op_a = preparar(&a);
    let op_b = preparar(&b);
    assert_eq!(op_a.chave, op_b.chave);
    assert_eq!(op_a.trabalho_id, op_b.trabalho_id);
    let tx = a.conn.transaction().unwrap();
    despacho::marcar_feita(&tx, Some(&op_a), &serde_json::Value::Null).unwrap();
    tx.commit().unwrap();
    let tx = b.conn.transaction().unwrap();
    despacho::marcar_feita(&tx, Some(&op_b), &serde_json::Value::Null).unwrap();
    tx.commit().unwrap();

    trocar(&mut a, &mut b);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao"), 2);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'trabalho_conclusao'"), 1);
    assert!(sync::conflitos(&b.conn)
        .unwrap()
        .iter()
        .any(|c| c.tipo == "trabalho_conclusao" && c.texto.contains("Confira os registros")));
}

#[test]
fn conclusao_explicita_sobrevive_a_retirada_e_a_chave_renovada() {
    use rustinho_nucleo::{despacho, operacoes};
    let casos = [
        ("peca", "produto_salvar"),
        ("pessoa", "pessoa_salvar"),
        ("receber", "receber_baixar"),
        ("receber", "receber_lancar"),
        ("os", "os_salvar"),
        ("os", "os_rascunho_salvar"),
        ("compra", "compra_lancar"),
        ("devolucao", "devolucao_gravar"),
        ("caixa", "caixa_fechar"),
    ];
    for (tipo, comando) in casos {
        let (mut a, mut b, ana, _) = loja();
        let guardado = recuperacao::guardar(
            &a.conn,
            &a.dispositivo,
            &ana,
            GuardarEntrada {
                tipo: tipo.into(),
                titulo: comando.into(),
                estado: json!({ "etapa": "selecionada" }),
                // TelaReceber pode ter seleção guardada antes de existir chave.
                chave_operacao: String::new(),
                ..Default::default()
            },
        )
        .unwrap();
        trocar(&mut a, &mut b);
        let dados = json!({ "trabalhoId": guardado.id });
        let primeira = operacoes::identificar(comando, "primeira", &ana, &dados);
        let tx = a.conn.transaction().unwrap();
        despacho::marcar_feita(&tx, Some(&primeira), &json!({ "id": "efeito-primeiro" })).unwrap();
        tx.commit().unwrap();
        assert_eq!(contar(&a, "SELECT COUNT(*) FROM trabalho_conclusao"), 1, "{comando}");
        // A tela retira o rascunho em outra chamada, depois do sucesso.
        chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({ "id": guardado.id })).unwrap();
        trocar(&mut a, &mut b);
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho"), 0, "{comando}");
        let segunda = operacoes::identificar(comando, "chave-renovada", &ana, &dados);
        let tx = b.conn.transaction().unwrap();
        let erro = despacho::marcar_feita(&tx, Some(&segunda), &json!({ "id": "efeito-segundo" })).unwrap_err();
        assert!(erro.to_string().contains("já foi concluído"), "{comando}: {erro}");
    }
}

#[test]
fn gerentes_distintos_concluem_o_trabalho_do_autor_uma_vez() {
    use rustinho_nucleo::{despacho, operacoes};
    let (mut a, mut b, ana, bia) = loja();
    let caio = usuarios::criar(&a.conn, &a.dispositivo, "Caio", "balcao-roxo-2026", true).unwrap().id;
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    usuarios::definir_gerente(&a.conn, &caio, true).unwrap();
    let guardado = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            titulo: "Dívida da Ana".into(),
            estado: json!({ "valor": "30" }),
            chave_operacao: "chave-da-ana".into(),
            ..Default::default()
        },
    )
    .unwrap();
    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    trocar(&mut a, &mut b);
    let dados = json!({ "trabalhoId": guardado.id });
    let primeira = operacoes::identificar("receber_lancar", "chave-da-bia", &bia, &dados);
    let tx = a.conn.transaction().unwrap();
    despacho::marcar_feita(&tx, Some(&primeira), &json!({ "id": "divida-1" })).unwrap();
    tx.commit().unwrap();
    // A retirada normal pelo gerente também elimina a linha.
    recuperacao::gerente_concluir_desativado(&a.conn, &a.dispositivo, &bia, &guardado.id, "Dívida lançada").unwrap();
    trocar(&mut a, &mut b);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho"), 0);
    let segunda = operacoes::identificar("receber_lancar", "chave-do-caio", &caio, &dados);
    let tx = b.conn.transaction().unwrap();
    assert!(despacho::marcar_feita(&tx, Some(&segunda), &json!({ "id": "divida-2" }))
        .unwrap_err()
        .to_string()
        .contains("já foi concluído"));
}

#[test]
fn carrinho_remontado_conserva_origem_entre_venda_e_orcamento() {
    use rustinho_nucleo::caixa;
    for (primeiro, segundo) in [("venda_concluir", "orcamento_salvar"), ("orcamento_salvar", "venda_concluir")] {
        let (mut a, mut b, ana, _) = loja();
        let peca = peca_para_venda(&a, &ana);
        caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
        trocar(&mut a, &mut b);
        caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
        let origem = guardar_venda(&a, &ana, &peca, "chave-a");
        trocar(&mut a, &mut b);
        let chave_a = if primeiro == "venda_concluir" { "chave-a" } else { "chave-a-orc" };
        concluir_documento(&mut a, &ana, &origem, &peca, chave_a, primeiro, false).unwrap();
        chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({ "id": origem })).unwrap();
        // B esvazia como a tela, antes de receber a conclusão de A (a tela manda a versão que abriu).
        let aberta_em_b = resumo_de(&b, &origem);
        chamar_trabalho(&mut b, &ana, "trabalho_concluir", json!({ "id": origem, "resumoEsperado": aberta_em_b }))
            .unwrap();
        let remontado = recuperacao::guardar(
            &b.conn,
            &b.dispositivo,
            &ana,
            GuardarEntrada {
                tipo: "venda".into(),
                titulo: "Carrinho remontado".into(),
                estado: json!({
                    "origemTrabalhoId": origem,
                    "itens": [{ "produtoId": peca, "quantidade": "1" }],
                    "chaveVenda": "chave-b",
                    "chaveOrcamento": "chave-b-orc"
                }),
                chave_operacao: "chave-b".into(),
                ..Default::default()
            },
        )
        .unwrap()
        .id;
        let chave_b = if segundo == "venda_concluir" { "chave-b" } else { "chave-b-orc" };
        concluir_documento(&mut b, &ana, &remontado, &peca, chave_b, segundo, false).unwrap();
        trocar(&mut a, &mut b);
        assert_eq!(contar(&b, "SELECT COUNT(DISTINCT trabalho_id) FROM trabalho_conclusao"), 1);
        assert_eq!(
            contar(&b, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'trabalho_conclusao'"),
            1,
            "{primeiro} / {segundo}"
        );
    }
}

fn chamar_trabalho(
    b: &mut Banco,
    usuario: &str,
    comando: &str,
    dados: serde_json::Value,
) -> rustinho_nucleo::erro::Resultado<serde_json::Value> {
    use rustinho_nucleo::despacho::Pedido;
    let mut acesso = AcessoVenda;
    let disp = b.dispositivo.clone();
    let mut pedido = Pedido::novo(&mut b.conn, &disp, usuario, false, false, None, &mut acesso);
    let atender = recuperacao::COMANDOS.iter().find(|c| c.nome == comando).unwrap().funcao;
    atender(&mut pedido, dados)
}

#[test]
fn c2_guardar_e_apagar_com_revisao_antiga_preservam_edicao_recebida() {
    let (mut a, mut b, ana, _) = loja();
    let original = chamar_trabalho(
        &mut a,
        &ana,
        "trabalho_guardar",
        json!({
            "tipo": "venda", "titulo": "No caixa A", "estado": { "nota": "A" },
            "chaveOperacao": "c2-carrinho"
        }),
    )
    .unwrap();
    let id = original["id"].as_str().unwrap().to_string();
    let antiga = original["resumoSha256"].as_str().unwrap().to_string();
    trocar(&mut a, &mut b);
    let recebida = chamar_trabalho(
        &mut b,
        &ana,
        "trabalho_guardar",
        json!({
            "id": id, "tipo": "venda", "titulo": "No caixa B", "estado": { "nota": "B" },
            "chaveOperacao": "c2-carrinho", "resumoEsperado": antiga
        }),
    )
    .unwrap();
    trocar(&mut a, &mut b);
    let antes = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &id, "", "").unwrap().unwrap();
    assert_eq!(antes.estado["nota"], "B");
    for comando in ["trabalho_guardar", "trabalho_concluir", "trabalho_descartar"] {
        let dados = match comando {
            "trabalho_guardar" => json!({
                "id": id, "tipo": "venda", "titulo": "Temporizador A",
                "estado": { "nota": "A atrasado" }, "resumoEsperado": antiga
            }),
            "trabalho_concluir" => json!({ "id": id, "resumoEsperado": antiga }),
            _ => json!({ "id": id, "motivo": "Excluir", "resumoEsperado": antiga }),
        };
        let erro = chamar_trabalho(&mut a, &ana, comando, dados).unwrap_err();
        assert_eq!(erro.nome_do_campo(), Some("resumoEsperado"), "{comando}");
        let preservado = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &id, "", "").unwrap().unwrap();
        assert_eq!(preservado.estado["nota"], "B");
    }
    assert_ne!(recebida["resumoSha256"], antiga);
    assert!(chamar_trabalho(
        &mut a,
        &ana,
        "trabalho_descartar",
        json!({
            "id": id, "motivo": "Exclusão escolhida após conferir",
            "resumoEsperado": recebida["resumoSha256"]
        })
    )
    .is_ok());
}

#[test]
fn c2_venda_e_orcamento_recusam_edicao_recebida_antes_da_conclusao() {
    use rustinho_nucleo::caixa;
    for comando in ["venda_concluir", "orcamento_salvar"] {
        let (mut a, mut b, ana, _) = loja();
        let peca = peca_para_venda(&a, &ana);
        caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
        trocar(&mut a, &mut b);
        caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
        let chave = format!("c2-fechar-{comando}");
        let id = guardar_venda(&a, &ana, &peca, &chave);
        let antiga: String =
            a.conn.query_row("SELECT resumo_sha256 FROM trabalho WHERE id = ?1", [&id], |l| l.get(0)).unwrap();
        trocar(&mut a, &mut b);
        chamar_trabalho(
            &mut b,
            &ana,
            "trabalho_guardar",
            json!({
                "id": id, "tipo": "venda", "titulo": "Editado no caixa B",
                "estado": { "itens": [{ "produtoId": peca, "quantidade": "2" }],
                            "chaveVenda": chave, "chaveOrcamento": format!("{chave}-orc") },
                "chaveOperacao": chave, "resumoEsperado": antiga
            }),
        )
        .unwrap();
        trocar(&mut a, &mut b);
        let documento_chave = if comando == "orcamento_salvar" { format!("{chave}-orc") } else { chave.clone() };
        let dados = json!({
            "trabalhoId": id, "resumoEsperado": antiga, "conferido": true,
            "itens": [{ "produtoId": peca, "quantidade": "1" }], "tabela": 1,
            "pagamentos": if comando == "venda_concluir" {
                json!([{ "forma": "dinheiro", "valor": "30" }])
            } else {
                json!([])
            }
        });
        let erro = chamar_documento(&mut a, &ana, &documento_chave, comando, false, dados).unwrap_err();
        assert_eq!(erro.nome_do_campo(), Some("resumoEsperado"), "{comando}");
        assert_eq!(contar(&a, "SELECT COUNT(*) FROM venda"), 0);
        assert_eq!(contar(&a, "SELECT COUNT(*) FROM trabalho_conclusao"), 0);
    }
}

#[test]
fn c2_edicoes_offline_e_retiradas_guardam_copia_so_para_o_autor() {
    for acao in ["editar", "trabalho_descartar", "trabalho_concluir"] {
        let (mut a, mut b, ana, bia) = loja();
        let original = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Original", true)).unwrap();
        trocar(&mut a, &mut b);
        // Só campos que já existiam: o teste também compila contra o código antigo.
        recuperacao::guardar(&b.conn, &b.dispositivo, &ana, conferida(&b, peca(&original.id, "", "Edição de B", true)))
            .unwrap();
        if acao == "editar" {
            recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca(&original.id, "", "Edição de A", true)).unwrap();
        } else {
            chamar_trabalho(&mut a, &ana, acao, json!({ "id": original.id, "motivo": "Retirada escolhida" })).unwrap();
        }
        sync::compactar(&a.conn).unwrap();
        sync::compactar(&b.conn).unwrap();
        trocar(&mut a, &mut b);
        for banco in [&a, &b] {
            let meus = painel(banco, &ana).meus;
            // A que perdeu fica como cópia; contra uma retirada, é a edição que sobra.
            let conteudos: Vec<String> = meus
                .iter()
                .map(|r| {
                    let aberto =
                        recuperacao::abrir_meu(&banco.conn, &banco.dispositivo, &ana, &r.id, "", "").unwrap().unwrap();
                    aberto.estado["nome"].as_str().unwrap_or("").to_string()
                })
                .collect();
            assert!(meus.iter().any(|r| r.titulo.starts_with("Outra versão · ")), "{acao}: {conteudos:?}");
            assert!(conteudos.iter().any(|c| c == "Edição de B"), "{acao}: {conteudos:?}");
            if acao == "editar" {
                assert!(conteudos.iter().any(|c| c == "Edição de A"), "{acao}: {conteudos:?}");
            }
            assert!(painel(banco, &bia).meus.is_empty(), "o conteúdo é só do autor");
        }
    }
}

#[test]
fn c2_gerente_nao_retira_versao_mudada_de_usuario_desativado() {
    let (mut a, _, ana, gerente) = loja();
    usuarios::definir_gerente(&a.conn, &gerente, true).unwrap();
    let original = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Primeira", true)).unwrap();
    let antiga: String =
        a.conn.query_row("SELECT resumo_sha256 FROM trabalho WHERE id = ?1", [&original.id], |l| l.get(0)).unwrap();
    recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca(&original.id, "", "Versão recebida", true)).unwrap();
    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    for comando in ["trabalho_gerente_concluir", "trabalho_gerente_descartar"] {
        let erro = chamar_trabalho(
            &mut a,
            &gerente,
            comando,
            json!({
                "id": original.id, "motivo": "Conferência do gerente", "resumoEsperado": antiga
            }),
        )
        .unwrap_err();
        assert_eq!(erro.nome_do_campo(), Some("resumoEsperado"), "{comando}");
        assert_eq!(contar(&a, "SELECT COUNT(*) FROM trabalho"), 1);
    }
}

fn sha256_de(texto: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(texto.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Revisão 11, 2.3.A: a cópia ("Outra versão") e o original são o mesmo recebimento. Concluído por um deles, o outro
/// não recebe de novo em outro caixa, em qualquer ordem, mesmo com outra chave e com a versão certa. A parcela tem
/// saldo para a segunda tentativa: quem impede é a trava, não a falta do que receber. A cópia concluída continua
/// abrindo para conferência (3.1).
#[test]
fn c7_recebimento_da_copia_e_do_original_so_acontece_uma_vez() {
    use rustinho_nucleo::caixa;
    for copia_primeiro in [false, true] {
        let (mut a, mut b, ana, _) = loja();
        let (cliente, parcela) = cliente_com_parcela(&a, &ana);
        caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
        trocar(&mut a, &mut b);
        caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
        let original = recuperacao::guardar(
            &a.conn,
            &a.dispositivo,
            &ana,
            GuardarEntrada {
                tipo: "receber".into(),
                alvo_id: cliente.clone(),
                titulo: "Recebimento".into(),
                estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
                ..Default::default()
            },
        )
        .unwrap()
        .id;
        trocar(&mut a, &mut b);
        // A cópia que o Api.qml guarda quando a versão mudou: outro id, com a identidade do original no retrato.
        let copia = recuperacao::guardar(
            &b.conn,
            &b.dispositivo,
            &ana,
            GuardarEntrada {
                tipo: "receber".into(),
                alvo_id: cliente.clone(),
                titulo: "Outra versão · Recebimento".into(),
                estado: json!({ "origemTrabalhoId": original, "clienteId": cliente, "marcadas": [parcela],
                            "nota": "edição divergente" }),
                ..Default::default()
            },
        )
        .unwrap()
        .id;
        trocar(&mut a, &mut b);
        let (primeiro, segundo) =
            if copia_primeiro { (copia.clone(), original.clone()) } else { (original.clone(), copia.clone()) };
        let entrada = |banco: &Banco, id: &str| {
            json!({ "trabalhoId": id, "resumoEsperado": resumo_de(banco, id), "clienteId": cliente,
                    "contas": [parcela], "valor": "30", "forma": "dinheiro" })
        };
        let dados = entrada(&a, &primeiro);
        chamar_recebimento(&mut a, &ana, "c7-primeira", dados).unwrap();
        let resumo = resumo_de(&a, &primeiro);
        chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({ "id": primeiro, "resumoEsperado": resumo }))
            .unwrap();
        trocar(&mut a, &mut b);

        let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &segundo, "", "").unwrap().unwrap();
        assert!(aberto.resumo.ja_concluida, "copia_primeiro={copia_primeiro}");
        if !copia_primeiro {
            let resumo = serde_json::to_value(&aberto.resumo).unwrap();
            assert_eq!(resumo["versaoPreservada"], true, "a cópia é reconhecida pela identidade");
            assert_eq!(aberto.estado["nota"], "edição divergente", "a cópia concluída continua abrindo");
        }
        let dados = entrada(&b, &segundo);
        let erro = chamar_recebimento(&mut b, &ana, "c7-outra", dados).unwrap_err();
        assert!(erro.to_string().contains("já foi concluído"), "copia_primeiro={copia_primeiro}: {erro}");
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 1, "copia_primeiro={copia_primeiro}");
    }
}

/// Revisão 11, 2.2: o pedido sem o campo `trabalhoId` (contrato antigo) depois de a linha do rascunho ser retirada
/// não recebe de novo às cegas: a recusa é clara e nada é gravado.
#[test]
fn c7_pedido_sem_trabalho_apos_retirada_recebe_recusa_clara() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
    let trabalho = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    trocar(&mut a, &mut b);
    let dados = json!({ "trabalhoId": trabalho, "clienteId": cliente, "contas": [parcela], "valor": "30",
                        "forma": "dinheiro" });
    chamar_recebimento(&mut a, &ana, "c7-inicial", dados).unwrap();
    chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({ "id": trabalho })).unwrap();
    trocar(&mut a, &mut b);
    let antigo = json!({ "clienteId": cliente, "contas": [parcela], "valor": "30", "forma": "dinheiro" });
    let erro = chamar_recebimento(&mut b, &ana, "c7-sem-trabalho", antigo).unwrap_err();
    assert_eq!(erro.nome_do_campo(), Some("trabalhoId"), "{erro}");
    assert!(erro.to_string().contains("Atualize o aplicativo"), "{erro}");
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 1);
}

/// Revisão 11, 3.7: sem dizer qual versão viu, ninguém sobrescreve, retira nem conclui o trabalho que veio de outro
/// caixa. O retrato recebido fica intacto; com a versão certa, segue normal.
#[test]
fn c7_sem_resumo_nao_mexe_no_trabalho_recebido() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let original = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "A", true)).unwrap();
    trocar(&mut a, &mut b);
    let pedidos = [
        ("trabalho_guardar", json!({ "id": original.id, "tipo": "peca", "titulo": "B", "estado": { "nome": "B" } })),
        ("trabalho_concluir", json!({ "id": original.id })),
        ("trabalho_descartar", json!({ "id": original.id, "motivo": "Retirada às cegas" })),
    ];
    for (comando, dados) in pedidos {
        let erro = chamar_trabalho(&mut b, &ana, comando, dados).unwrap_err();
        assert_eq!(erro.nome_do_campo(), Some("resumoEsperado"), "{comando}: {erro}");
        let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &original.id, "", "").unwrap().unwrap();
        assert_eq!(aberto.estado["nome"], "A", "{comando}");
    }
    let resumo = resumo_de(&b, &original.id);
    chamar_trabalho(
        &mut b,
        &ana,
        "trabalho_guardar",
        json!({
            "id": original.id, "tipo": "peca", "titulo": "B", "estado": { "nome": "B" }, "resumoEsperado": resumo
        }),
    )
    .unwrap();

    // O recebimento real também: o trabalho de recebimento que veio de A só se conclui em B com a versão vista.
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
    let trabalho = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    trocar(&mut a, &mut b);
    let sem_resumo = json!({ "trabalhoId": trabalho, "clienteId": cliente, "contas": [parcela], "valor": "30",
                             "forma": "dinheiro" });
    let erro = chamar_recebimento(&mut b, &ana, "c7-cego", sem_resumo).unwrap_err();
    assert_eq!(erro.nome_do_campo(), Some("resumoEsperado"), "{erro}");
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 0);
    let com_resumo = json!({ "trabalhoId": trabalho, "resumoEsperado": resumo_de(&b, &trabalho),
                             "clienteId": cliente, "contas": [parcela], "valor": "30", "forma": "dinheiro" });
    chamar_recebimento(&mut b, &ana, "c7-visto", com_resumo).unwrap();
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 1);
}

/// Revisão 12: o trabalho começado aqui e alterado em outro caixa também só muda dizendo qual versão a tela viu. A
/// linha daqui continua com `pela_troca = 0`; quem mostra que ela passou por outro caixa é o log.
#[test]
fn c7_trabalho_daqui_alterado_no_outro_caixa_tambem_pede_a_versao() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let original = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "A", true)).unwrap();
    trocar(&mut a, &mut b);
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana, conferida(&b, peca(&original.id, "", "B", true))).unwrap();
    trocar(&mut a, &mut b);
    let pela_troca: i64 =
        a.conn.query_row("SELECT pela_troca FROM trabalho WHERE id = ?1", [&original.id], |l| l.get(0)).unwrap();
    assert_eq!(pela_troca, 0, "o trabalho começado em A continua marcado como daqui");
    let pedidos = [
        ("trabalho_guardar", json!({ "id": original.id, "tipo": "peca", "titulo": "A2", "estado": { "nome": "A2" } })),
        ("trabalho_concluir", json!({ "id": original.id })),
        ("trabalho_descartar", json!({ "id": original.id, "motivo": "Retirada às cegas" })),
    ];
    for (comando, dados) in pedidos {
        let erro = chamar_trabalho(&mut a, &ana, comando, dados).unwrap_err();
        assert_eq!(erro.nome_do_campo(), Some("resumoEsperado"), "{comando}: {erro}");
        let aberto = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &original.id, "", "").unwrap().unwrap();
        assert_eq!(aberto.estado["nome"], "B", "{comando}: a edição de B continua");
    }
    let resumo = resumo_de(&a, &original.id);
    chamar_trabalho(
        &mut a,
        &ana,
        "trabalho_guardar",
        json!({
            "id": original.id, "tipo": "peca", "titulo": "A2", "estado": { "nome": "A2" }, "resumoEsperado": resumo
        }),
    )
    .unwrap();

    // O recebimento real: começado em A, alterado em B; em A só se conclui com a versão vista.
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    let trabalho = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    trocar(&mut a, &mut b);
    recuperacao::guardar(
        &b.conn,
        &b.dispositivo,
        &ana,
        conferida(
            &b,
            GuardarEntrada {
                id: trabalho.clone(),
                tipo: "receber".into(),
                alvo_id: cliente.clone(),
                estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
                ..Default::default()
            },
        ),
    )
    .unwrap();
    trocar(&mut a, &mut b);
    let sem_resumo = json!({ "trabalhoId": trabalho, "clienteId": cliente, "contas": [parcela], "valor": "30",
                             "forma": "dinheiro" });
    let erro = chamar_recebimento(&mut a, &ana, "c7-daqui-cego", sem_resumo).unwrap_err();
    assert_eq!(erro.nome_do_campo(), Some("resumoEsperado"), "{erro}");
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM recebimento"), 0);
    let com_resumo = json!({ "trabalhoId": trabalho, "resumoEsperado": resumo_de(&a, &trabalho),
                             "clienteId": cliente, "contas": [parcela], "valor": "30", "forma": "dinheiro" });
    chamar_recebimento(&mut a, &ana, "c7-daqui-visto", com_resumo).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM recebimento"), 1);
}

/// Quantas versões deste trabalho ainda guardam conteúdo no log deste computador.
fn versoes_com_conteudo(b: &Banco, id: &str) -> i64 {
    b.conn
        .query_row(
            "SELECT COUNT(*) FROM alteracao WHERE tabela = 'trabalho' AND chave = json_array(?1) AND dados IS NOT NULL",
            [id],
            |l| l.get(0),
        )
        .unwrap()
}

/// 016 (revisão 11, 3.5): o rascunho guardado muitas vezes não faz o log crescer para sempre. Depois da compactação
/// fica só a versão que vale (nenhuma, se ele saiu). A edição feita sem comunicação continua com a pessoa, como outra
/// versão, mesmo com os dois computadores compactando antes e depois da troca.
#[test]
fn c7_versoes_velhas_do_trabalho_saem_do_log_sem_perder_a_edicao_concorrente() {
    let (mut a, mut b, ana, _) = loja();
    let retirado = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Retirado 0", true)).unwrap();
    let aberto = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Aberto 0", true)).unwrap();
    for i in 1..=40 {
        recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca(&retirado.id, "", &format!("Retirado {i}"), true))
            .unwrap();
        recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca(&aberto.id, "", &format!("Aberto {i}"), true))
            .unwrap();
    }
    chamar_trabalho(&mut a, &ana, "trabalho_descartar", json!({ "id": retirado.id, "motivo": "Não precisa mais" }))
        .unwrap();
    sync::compactar(&a.conn).unwrap();
    assert_eq!(versoes_com_conteudo(&a, &retirado.id), 0, "o rascunho que saiu não deixa conteúdo no log");
    assert_eq!(versoes_com_conteudo(&a, &aberto.id), 1, "do rascunho aberto fica só a versão que vale");

    // Os dois computadores partem da mesma versão e editam sem comunicação.
    trocar(&mut a, &mut b);
    recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca(&aberto.id, "", "Edição de A", true)).unwrap();
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana, conferida(&b, peca(&aberto.id, "", "Edição de B", true)))
        .unwrap();
    sync::compactar(&a.conn).unwrap();
    sync::compactar(&b.conn).unwrap();
    trocar(&mut a, &mut b);
    sync::compactar(&a.conn).unwrap();
    sync::compactar(&b.conn).unwrap();
    trocar(&mut a, &mut b);
    sync::compactar(&a.conn).unwrap();
    sync::compactar(&b.conn).unwrap();
    for (nome, banco) in [("A", &a), ("B", &b)] {
        let meus = painel(banco, &ana).meus;
        let conteudos: Vec<String> = meus
            .iter()
            .map(|r| {
                let aberto =
                    recuperacao::abrir_meu(&banco.conn, &banco.dispositivo, &ana, &r.id, "", "").unwrap().unwrap();
                aberto.estado["nome"].as_str().unwrap_or("").to_string()
            })
            .collect();
        assert!(conteudos.iter().any(|c| c == "Edição de A"), "{nome}: {conteudos:?}");
        assert!(conteudos.iter().any(|c| c == "Edição de B"), "{nome}: {conteudos:?}");
        assert!(versoes_com_conteudo(banco, &aberto.id) <= 1, "{nome}: o log não guarda as versões velhas");
        assert_eq!(versoes_com_conteudo(banco, &retirado.id), 0, "{nome}");
    }
}

/// Revisão 12, 2.3.A.1: a cópia leva a origem no próprio ID ("versao:<origem>:<id>"), também em cópia de cópia.
#[test]
fn c9_raiz_do_trabalho_reconhece_a_origem_pelo_id() {
    use rustinho_nucleo::operacoes::raiz_do_trabalho;
    assert_eq!(raiz_do_trabalho("abc"), "abc");
    assert_eq!(raiz_do_trabalho("versao:abc:v1"), "abc");
    assert_eq!(raiz_do_trabalho("versao:versao:abc:v1:v2"), "abc");
    assert_eq!(raiz_do_trabalho("versao:abc"), "abc");
    assert_eq!(raiz_do_trabalho("versao:"), "versao:");
    assert_eq!(raiz_do_trabalho(""), "");
}

/// Revisão 12, 2.3.A.1: recebida pela cópia e retirada a linha, a cópia some dos dois computadores. Repetir o pedido
/// com o ID da cópia, em outro caixa, sem o resumo e com outra chave, ainda acha a conclusão do trabalho de origem
/// (pelo ID) e não recebe de novo. A parcela tem saldo: quem impede é a trava, não a falta do que receber.
#[test]
fn c9_a_propria_copia_retirada_nao_recebe_de_novo() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, GuardarEntrada {
        tipo: "receber".into(),
        alvo_id: cliente.clone(),
        titulo: "Outra versão · Recebimento".into(),
        estado: json!({ "origemTrabalhoId": original, "clienteId": cliente, "marcadas": [parcela], "nota": "cópia" }),
        ..Default::default()
    })
    .unwrap()
    .id;
    assert!(copia.starts_with(&format!("versao:{original}:")), "{copia}");
    trocar(&mut a, &mut b);

    let dados = json!({ "trabalhoId": copia, "resumoEsperado": resumo_de(&a, &copia), "clienteId": cliente,
                        "contas": [parcela], "valor": "30", "forma": "dinheiro" });
    chamar_recebimento(&mut a, &ana, "c9-copia-1", dados).unwrap();
    let resumo = resumo_de(&a, &copia);
    chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({ "id": copia, "resumoEsperado": resumo })).unwrap();
    trocar(&mut a, &mut b);
    assert!(recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &copia, "", "").unwrap().is_none());

    let novamente = json!({ "trabalhoId": copia, "clienteId": cliente, "contas": [parcela], "valor": "30",
                            "forma": "dinheiro" });
    let erro = chamar_recebimento(&mut b, &ana, "c9-copia-2", novamente).unwrap_err();
    assert!(erro.to_string().contains("já foi concluído"), "{erro}");
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 1);
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 3000);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao"), 1);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM operacao_feita"), 0);
    let raiz: String = b.conn.query_row("SELECT trabalho_id FROM trabalho_conclusao", [], |l| l.get(0)).unwrap();
    assert_eq!(raiz, original);
}

/// Revisão 12, 2.3.A.2: a tela que remonta o formulário regrava só os campos que conhece. A origem é do trabalho: em
/// toda modalidade ela continua no retrato (sem o campo, vazia ou trocada), e o resumo bate com o que foi gravado.
#[test]
fn c9_regravar_conserva_origem_em_todas_as_modalidades() {
    let (a, _, ana, _) = loja();
    for tipo in ["devolucao", "compra", "os", "peca", "pessoa", "caixa", "receber", "venda"] {
        let original = recuperacao::guardar(
            &a.conn,
            &a.dispositivo,
            &ana,
            GuardarEntrada { tipo: tipo.into(), estado: json!({ "etapa": "original" }), ..Default::default() },
        )
        .unwrap()
        .id;
        let copia = recuperacao::guardar(
            &a.conn,
            &a.dispositivo,
            &ana,
            GuardarEntrada {
                tipo: tipo.into(),
                estado: json!({ "origemTrabalhoId": original, "etapa": "cópia" }),
                ..Default::default()
            },
        )
        .unwrap()
        .id;
        for novo in [
            json!({ "etapa": "sem campo" }),
            json!({ "etapa": "vazio", "origemTrabalhoId": "" }),
            json!({ "etapa": "trocado", "origemTrabalhoId": "outra" }),
        ] {
            let g = recuperacao::guardar(
                &a.conn,
                &a.dispositivo,
                &ana,
                conferida(
                    &a,
                    GuardarEntrada { id: copia.clone(), tipo: tipo.into(), estado: novo.clone(), ..Default::default() },
                ),
            )
            .unwrap();
            assert_eq!(g.id, copia, "{tipo}");
            let aberto = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &copia, "", "").unwrap().unwrap();
            assert_eq!(aberto.estado["origemTrabalhoId"], original, "{tipo}");
            assert_eq!(aberto.estado["etapa"], novo["etapa"], "{tipo}");
            let texto: String =
                a.conn.query_row("SELECT estado_json FROM trabalho WHERE id = ?1", [&copia], |l| l.get(0)).unwrap();
            assert_eq!(g.resumo_sha256, sha256_de(&texto), "{tipo}");
            assert_eq!(g.resumo_sha256, resumo_de(&a, &copia), "{tipo}");
        }
    }
}

/// Revisão 12, 2.3.A.2, com o efeito real: a cópia de uma devolução, regravada pela tela sem a origem e concluída por
/// um gerente no caixa A, impede o original no caixa B. Um vale só, uma unidade de volta ao estoque.
#[test]
fn c9_devolucao_regravada_emite_um_vale_e_devolve_uma_unidade() {
    use rustinho_nucleo::{caixa, despacho::Pedido, devolucoes, estoque, operacoes};

    let (mut a, mut b, ana, bia) = loja();
    let caio = usuarios::criar(&a.conn, &a.dispositivo, "Caio", "balcao-roxo-2026", true).unwrap().id;
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    usuarios::definir_gerente(&a.conn, &caio, true).unwrap();
    let produto = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    let venda = chamar_documento(
        &mut a,
        &ana,
        "c9-venda-3",
        "venda_concluir",
        false,
        json!({
            "trabalhoId": "",
            "itens": [{ "produtoId": produto, "quantidade": "3" }],
            "tabela": 1,
            "pagamentos": [{ "forma": "dinheiro", "valor": "90" }]
        }),
    )
    .unwrap();
    let venda_id = venda["id"].as_str().unwrap().to_string();
    let item = devolucoes::da_venda(&a.conn, &venda_id).unwrap().itens[0].venda_item_id.clone();
    assert_eq!(estoque::saldo(&a.conn, &produto).unwrap(), 2_000);

    let estado = json!({
        "escolha": { (item.clone()): { "quantidade": "1", "defeito": false } },
        "destino": "vale",
        "resto": "",
        "motivo": "Peça errada",
        "chave": "c9-devolver"
    });
    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "devolucao".into(),
            alvo_id: venda_id.clone(),
            chave_operacao: "c9-devolver".into(),
            estado: estado.clone(),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let mut estado_copia = estado.clone();
    estado_copia["origemTrabalhoId"] = json!(original);
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "devolucao".into(),
            alvo_id: venda_id.clone(),
            titulo: "Outra versão · Devolução".into(),
            chave_operacao: "c9-devolver".into(),
            estado: estado_copia,
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    // A tela regrava somente os campos que conhece (TelaDevolucao.qml não manda a origem).
    recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        conferida(
            &a,
            GuardarEntrada {
                id: copia.clone(),
                tipo: "devolucao".into(),
                alvo_id: venda_id.clone(),
                chave_operacao: "c9-devolver".into(),
                estado,
                ..Default::default()
            },
        ),
    )
    .unwrap();

    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &caio, "Caixa B", "0").unwrap();
    let vista_a =
        recuperacao::gerente_abrir_desativado(&a.conn, &a.dispositivo, &bia, &copia, "Conferir devolução").unwrap();
    let vista_b =
        recuperacao::gerente_abrir_desativado(&b.conn, &b.dispositivo, &caio, &original, "Conferir devolução").unwrap();

    let atender = devolucoes::COMANDOS.iter().find(|c| c.nome == "devolucao_gravar").unwrap().funcao;
    let devolver = |banco: &mut Banco, gerente: &str, id: &str, resumo: &str| {
        let dados = json!({
            "trabalhoId": id,
            "resumoEsperado": resumo,
            "vendaId": venda_id,
            "itens": [{ "vendaItemId": item, "quantidade": "1", "defeito": false }],
            "destino": "vale",
            "resto": "",
            "motivo": "Peça errada"
        });
        let op = operacoes::identificar("devolucao_gravar", "c9-devolver", gerente, &dados);
        let mut acesso = AcessoVenda;
        let disp = banco.dispositivo.clone();
        let mut pedido =
            Pedido::novo(&mut banco.conn, &disp, gerente, true, false, None, &mut acesso).com_operacao(Some(op));
        atender(&mut pedido, dados)
    };

    let feita = devolver(&mut a, &bia, &copia, &vista_a.resumo.resumo_sha256).unwrap();
    assert!(feita["valeId"].is_string(), "{feita}");
    recuperacao::gerente_concluir_desativado(&a.conn, &a.dispositivo, &bia, &copia, "Devolução concluída").unwrap();
    trocar(&mut a, &mut b);

    let erro = devolver(&mut b, &caio, &original, &vista_b.resumo.resumo_sha256).unwrap_err();
    assert!(erro.to_string().contains("já foi concluído"), "{erro}");
    trocar(&mut a, &mut b);
    for banco in [&a, &b] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM devolucao"), 1);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM devolucao_item"), 1);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM vale"), 1);
        assert_eq!(contar(banco, "SELECT SUM(valor) FROM vale"), 3000);
        assert_eq!(estoque::saldo(&banco.conn, &produto).unwrap(), 3_000);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM trabalho_conclusao WHERE comando = 'devolucao_gravar'"), 1);
    }
}

/// Revisão 12, 3.1: recebido pela cópia, o original de Receber (que nunca teve a origem no retrato) continua abrindo
/// para conferência no outro computador, com o resultado da primeira vez; regravar continua recusado.
#[test]
fn c9_original_de_receber_sem_origem_abre_para_conferencia() {
    use rustinho_nucleo::{despacho, operacoes};

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela], "nota": "preenchimento original" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela], "origemTrabalhoId": original,
                        "nota": "preenchimento da cópia" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    trocar(&mut a, &mut b);
    let dados = json!({ "trabalhoId": copia, "resumoEsperado": resumo_de(&a, &copia) });
    let op = operacoes::identificar("receber_baixar", "c9-primeira", &ana, &dados);
    let tx = a.conn.transaction().unwrap();
    despacho::marcar_feita(&tx, Some(&op), &json!({ "id": "recibo-1" })).unwrap();
    tx.commit().unwrap();
    let resumo = resumo_de(&a, &copia);
    chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({ "id": copia, "resumoEsperado": resumo })).unwrap();
    trocar(&mut a, &mut b);

    let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &original, "", "").unwrap().unwrap();
    assert!(aberto.resumo.ja_concluida);
    assert!(aberto.resumo.versao_preservada);
    assert_eq!(aberto.estado["nota"], "preenchimento original");
    assert_eq!(aberto.estado["marcadas"], json!([parcela]));
    assert_eq!(aberto.resultado_concluida["id"], "recibo-1");
    assert!(recuperacao::guardar(
        &b.conn,
        &b.dispositivo,
        &ana,
        conferida(
            &b,
            GuardarEntrada {
                id: original,
                tipo: "receber".into(),
                estado: json!({ "nota": "tentativa de regravação" }),
                ..Default::default()
            }
        )
    )
    .is_err());
}

#[test]
fn r13_uuid() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            titulo: "Outra versão · Recebimento".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela], "nota": "cópia" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    assert!(!copia.starts_with("versao:"));
    let salvo = json!({"clienteId":cliente,"marcadas":[parcela],"origemTrabalhoId":original}).to_string();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_json=?1,resumo_sha256=?2 WHERE id=?3",
            rusqlite::params![salvo, sha256_de(&salvo), copia],
        )
        .unwrap();
    trocar(&mut a, &mut b);

    let dados = json!({ "trabalhoId": copia, "resumoEsperado": resumo_de(&a, &copia), "clienteId": cliente,
                        "contas": [parcela], "valor": "30", "forma": "dinheiro" });
    chamar_recebimento(&mut a, &ana, "c9-copia-1", dados).unwrap();
    let resumo = resumo_de(&a, &copia);
    chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({ "id": copia, "resumoEsperado": resumo })).unwrap();
    trocar(&mut a, &mut b);
    assert!(recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &copia, "", "").unwrap().is_none());

    let novamente = json!({ "trabalhoId": copia, "clienteId": cliente, "contas": [parcela], "valor": "30",
                            "forma": "dinheiro" });
    let erro = chamar_recebimento(&mut b, &ana, "c9-copia-2", novamente).unwrap_err();
    assert_eq!(erro.nome_do_campo(), Some("trabalhoId"));
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 1);
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 3000);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao"), 1);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM operacao_feita"), 0);
    let raiz: String = b.conn.query_row("SELECT trabalho_id FROM trabalho_conclusao", [], |l| l.get(0)).unwrap();
    assert_eq!(raiz, original);
}

#[test]
fn r13_anterior() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            titulo: "Outra versão · Recebimento".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela], "nota": "cópia" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    assert!(!copia.starts_with("versao:"));
    let salvo = json!({"clienteId":cliente,"marcadas":[parcela],"origemTrabalhoId":original}).to_string();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_json=?1,resumo_sha256=?2 WHERE id=?3",
            rusqlite::params![salvo, sha256_de(&salvo), copia],
        )
        .unwrap();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_anterior_json=estado_json,
        resumo_anterior_sha256=resumo_sha256, estado_json='{}',resumo_sha256=?1 WHERE id=?2",
            rusqlite::params![sha256_de("{}"), copia],
        )
        .unwrap();
    trocar(&mut a, &mut b);

    let dados = json!({ "trabalhoId": copia, "resumoEsperado": resumo_de(&a, &copia), "clienteId": cliente,
                        "contas": [parcela], "valor": "30", "forma": "dinheiro" });
    chamar_recebimento(&mut a, &ana, "c9-copia-1", dados).unwrap();
    let resumo = resumo_de(&a, &copia);
    chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({ "id": copia, "resumoEsperado": resumo })).unwrap();
    trocar(&mut a, &mut b);
    let novamente = json!({ "trabalhoId": original, "resumoEsperado": resumo_de(&b, &original), "clienteId": cliente, "contas": [parcela], "valor": "30",
                            "forma": "dinheiro" });
    let erro = chamar_recebimento(&mut b, &ana, "c9-copia-2", novamente).unwrap_err();
    assert!(erro.to_string().contains("já foi concluído"), "{erro}");
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 1);
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 3000);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao"), 1);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM operacao_feita"), 0);
    let raiz: String = b.conn.query_row("SELECT trabalho_id FROM trabalho_conclusao", [], |l| l.get(0)).unwrap();
    assert_eq!(raiz, original);
}

#[test]
fn r13_gerentes() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, bia) = loja();
    let caio = usuarios::criar(&a.conn, &a.dispositivo, "Caio", "balcao-roxo-2026", true).unwrap().id;
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    usuarios::definir_gerente(&a.conn, &caio, true).unwrap();

    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &bia, "Caixa A", "0").unwrap();

    let trabalho = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            chave_operacao: "chave-da-ana".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;

    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &caio, "Caixa B", "0").unwrap();

    recuperacao::gerente_abrir_desativado(&a.conn, &a.dispositivo, &bia, &trabalho, "Conferir recebimento").unwrap();
    recuperacao::gerente_abrir_desativado(&b.conn, &b.dispositivo, &caio, &trabalho, "Conferir recebimento").unwrap();

    let primeiro = json!({
        "trabalhoId": trabalho,
        "resumoEsperado": resumo_de(&a, &trabalho),
        "clienteId": cliente,
        "contas": [parcela],
        "valor": "30",
        "forma": "dinheiro"
    });
    chamar_recebimento(&mut a, &bia, "chave-da-bia", primeiro).unwrap();
    recuperacao::gerente_concluir_desativado(&a.conn, &a.dispositivo, &bia, &trabalho, "Recebido").unwrap();
    trocar(&mut a, &mut b);

    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho"), 0);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 1);

    let antigo = json!({
        "clienteId": cliente,
        "contas": [parcela],
        "valor": "30",
        "forma": "dinheiro"
    });
    assert!(antigo.get("trabalhoId").is_none());

    let erro = chamar_recebimento(&mut b, &caio, "chave-do-caio", antigo).unwrap_err();

    assert_eq!(erro.nome_do_campo(), Some("trabalhoId"), "{erro}");
    assert!(erro.to_string().contains("Atualize o aplicativo"));
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 1);
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 3000);

    // Uma operação nova, no contrato atual, continua possível.
    let nova = json!({
        "trabalhoId": "",
        "clienteId": cliente,
        "contas": [parcela],
        "valor": "10",
        "forma": "dinheiro"
    });
    chamar_recebimento(&mut b, &caio, "operacao-nova", nova).unwrap();
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 4000);
}

#[test]
fn r13_avisos() {
    let (mut a, mut b, _, _) = loja();

    for (id, documento) in [("c-a", "doc-a"), ("c-b", "doc-b"), ("c-c", "doc-c")] {
        a.conn
            .execute(
                "INSERT INTO trabalho_conclusao
             (id, trabalho_id, comando, operacao_hex, operador_id,
              documento_id, resumo, resultado, feita_em)
             VALUES (?1, 'trab-unico', 'receber_baixar', ?1, 'ana',
                     ?2, '', '{}', '2026-12-14')",
                rusqlite::params![id, documento],
            )
            .unwrap();

        trocar(&mut a, &mut b);

        let esperado = if id == "c-a" { 0 } else { 1 };
        assert_eq!(
            contar(
                &b,
                "SELECT COUNT(*) FROM sync_conflito
              WHERE tipo = 'trabalho_conclusao' AND resolvido_em IS NULL"
            ),
            esperado,
            "{id}"
        );
    }

    let conjunto: String = b
        .conn
        .query_row(
            "SELECT perdeu FROM sync_conflito
          WHERE tipo = 'trabalho_conclusao' AND resolvido_em IS NULL",
            [],
            |l| l.get(0),
        )
        .unwrap();
    assert_eq!(conjunto, "doc-a,doc-b,doc-c");

    sync::verificar_depois(&b.conn).unwrap();
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'trabalho_conclusao'"), 2);
    assert_eq!(
        contar(
            &b,
            "SELECT COUNT(*) FROM sync_conflito WHERE tipo='trabalho_conclusao'
        AND perdeu='doc-a,doc-b' AND resolvido_em IS NOT NULL"
        ),
        1
    );
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao"), 3);
}

#[test]
fn r13_recibos() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();

    let trabalho = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;

    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let entrada = |banco: &Banco| {
        json!({
            "trabalhoId": trabalho,
            "resumoEsperado": resumo_de(banco, &trabalho),
            "clienteId": cliente,
            "contas": [parcela],
            "valor": "30",
            "forma": "dinheiro"
        })
    };

    let da = entrada(&a);
    let db = entrada(&b);
    let ra = chamar_recebimento(&mut a, &ana, "c9-recibo-a", da).unwrap();
    let rb = chamar_recebimento(&mut b, &ana, "c9-recibo-b", db).unwrap();
    assert_ne!(ra["id"], rb["id"]);

    trocar(&mut a, &mut b);
    let avisos = sync::conflitos(&b.conn).unwrap();
    let aviso = avisos.iter().find(|c| c.tipo == "trabalho_conclusao" && c.resolvido.is_empty()).unwrap();

    assert!(aviso.texto.contains("Recebimento nº"), "{}", aviso.texto);
    assert!(aviso.texto.contains("Caixa A"), "{}", aviso.texto);
    assert!(aviso.texto.contains("Caixa B"), "{}", aviso.texto);
    assert!(aviso.texto.contains("Confira os registros"));
    assert!(!aviso.texto.contains("receber_baixar"));
    assert!(!aviso.texto.contains(ra["id"].as_str().unwrap()));
    assert!(!aviso.texto.contains(rb["id"].as_str().unwrap()));
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 2);
}

#[test]
fn t092_divida_pela_copia_com_resultado_nulo_preserva_original() {
    use rustinho_nucleo::{despacho, operacoes};

    let (mut a, _, ana, _) = loja();
    let guardar = |estado| {
        recuperacao::guardar(
            &a.conn,
            &a.dispositivo,
            &ana,
            GuardarEntrada { tipo: "receber".into(), estado, ..Default::default() },
        )
        .unwrap()
        .id
    };

    let original = guardar(json!({ "descricao": "Original" }));
    let copia = guardar(json!({
        "descricao": "Outra versão",
        "origemTrabalhoId": original
    }));

    let dados = json!({
        "trabalhoId": copia,
        "resumoEsperado": resumo_de(&a, &copia)
    });
    let op = operacoes::identificar("receber_lancar", "t092-null", &ana, &dados);
    let tx = a.conn.transaction().unwrap();
    despacho::marcar_feita(&tx, Some(&op), &json!(null)).unwrap();
    tx.commit().unwrap();

    let aberto = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &original, "", "").unwrap().unwrap();

    assert!(aberto.resumo.ja_concluida);
    assert!(aberto.resumo.versao_preservada);
    assert_eq!(aberto.estado["descricao"], "Original");
    assert!(aberto.resultado_concluida.is_null());
}

#[test]
fn r13_divida() {
    use rustinho_nucleo::{despacho::Pedido, operacoes, receber};

    let (mut a, _, ana, _) = loja();
    let (cliente, _) = cliente_com_parcela(&a, &ana);
    let trabalho = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "descricao": "Caderno c9" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;

    let dados = json!({
        "trabalhoId": trabalho,
        "clienteId": cliente,
        "descricao": "Caderno c9",
        "valor": "90",
        "parcelas": 3,
        "primeiroVencimento": ""
    });
    let op = operacoes::identificar("receber_lancar", "c9-divida", &ana, &dados);
    let mut acesso = AcessoVenda;
    let disp = a.dispositivo.clone();
    let mut pedido = Pedido::novo(&mut a.conn, &disp, &ana, false, false, None, &mut acesso).com_operacao(Some(op));
    let atender = receber::COMANDOS.iter().find(|c| c.nome == "receber_lancar").unwrap().funcao;
    assert!(atender(&mut pedido, dados).unwrap().is_null());
    drop(pedido);

    assert_eq!(
        contar(
            &a,
            "SELECT COUNT(*) FROM trabalho_conclusao t
         JOIN conta_receber c ON c.id = t.documento_id
         WHERE t.comando = 'receber_lancar'
           AND c.descricao = 'Caderno c9' AND c.parcela = 1"
        ),
        1
    );
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM conta_receber WHERE descricao = 'Caderno c9'"), 3);
}

#[test]
fn r13_original() {
    use rustinho_nucleo::{despacho, operacoes};

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "peca".into(),
            alvo_id: String::new(),
            estado: json!({ "nome": cliente, "marcadas": [parcela], "nota": "preenchimento original" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "peca".into(),
            alvo_id: String::new(),
            estado: json!({ "nome": cliente, "marcadas": [parcela], "origemTrabalhoId": original,
                        "nota": "preenchimento da cópia" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    trocar(&mut a, &mut b);
    let dados = json!({ "trabalhoId": copia, "resumoEsperado": resumo_de(&a, &copia) });
    let op = operacoes::identificar("produto_salvar", "c9-primeira", &ana, &dados);
    let tx = a.conn.transaction().unwrap();
    despacho::marcar_feita(&tx, Some(&op), &json!({ "id": "recibo-1" })).unwrap();
    tx.commit().unwrap();
    let resumo = resumo_de(&a, &copia);
    chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({ "id": copia, "resumoEsperado": resumo })).unwrap();
    trocar(&mut a, &mut b);

    let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &original, "", "").unwrap().unwrap();
    assert!(aberto.resumo.ja_concluida);
    assert!(aberto.resumo.versao_preservada);
    assert_eq!(aberto.estado["nota"], "preenchimento original");
    assert_eq!(aberto.estado["marcadas"], json!([parcela]));
    assert_eq!(aberto.resultado_concluida["id"], "recibo-1");
    assert!(recuperacao::guardar(
        &b.conn,
        &b.dispositivo,
        &ana,
        conferida(
            &b,
            GuardarEntrada {
                id: original,
                tipo: "peca".into(),
                estado: json!({ "nota": "tentativa de regravação" }),
                ..Default::default()
            }
        )
    )
    .is_err());
}

#[test]
fn r13_alvo() {
    use rustinho_nucleo::{caixa, pessoas};
    let (mut a, _, ana, bia) = loja();
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    let (y, py) = cliente_com_parcela(&a, &ana);
    let mut ficha = pessoas::ficha_nova(&a.conn, "cliente").unwrap();
    ficha.nome = "Cliente X".into();
    let x = pessoas::salvar(&a.conn, &a.dispositivo, &ana, &ficha).unwrap();
    let id = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: x.clone(),
            estado: json!({"clienteId":x}),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    caixa::abrir(&a.conn, &a.dispositivo, &bia, "Caixa B", "0").unwrap();
    let dados = json!({"trabalhoId":id,"resumoEsperado":resumo_de(&a,&id),
        "clienteId":y,"contas":[py],"valor":"30","forma":"dinheiro"});
    let erro = chamar_recebimento(&mut a, &bia, "outro-cliente", dados).unwrap_err();
    assert_eq!(erro.nome_do_campo(), Some("clienteId"));
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM recebimento"), 0);
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM trabalho_conclusao"), 0);
}

#[test]
fn r13_sessao() {
    use rustinho_nucleo::{caixa, despacho::Pedido, operacoes};
    let (mut a, _, ana, _) = loja();
    let cx = caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "30").unwrap();
    let id = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "caixa".into(),
            alvo_id: cx.clone(),
            estado: json!({"contado":"30"}),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let dados = json!({"trabalhoId":id,"valor":"30"});
    let op = operacoes::identificar("caixa_fechar", "r13", &ana, &dados);
    let mut acesso = AcessoVenda;
    let mut p = Pedido::novo(&mut a.conn, &a.dispositivo, &ana, false, false, None, &mut acesso).com_operacao(Some(op));
    let fechar = caixa::COMANDOS.iter().find(|c| c.nome == "caixa_fechar").unwrap().funcao;
    assert_eq!(fechar(&mut p, dados).unwrap()["sessao"]["id"], cx);
    drop(p);
    assert_eq!(
        contar(
            &a,
            "SELECT COUNT(*) FROM trabalho_conclusao t JOIN caixa_sessao c
        ON c.id=t.documento_id WHERE c.fechado_em IS NOT NULL"
        ),
        1
    );
}

#[test]
fn r14_retirada() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            titulo: "Outra versão · Recebimento".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela], "nota": "cópia" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    assert!(!copia.starts_with("versao:"));
    let salvo = json!({"clienteId":cliente,"marcadas":[parcela],"origemTrabalhoId":original}).to_string();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_json=?1,resumo_sha256=?2 WHERE id=?3",
            rusqlite::params![salvo, sha256_de(&salvo), copia],
        )
        .unwrap();
    trocar(&mut a, &mut b);

    let dados = json!({ "trabalhoId": copia, "resumoEsperado": resumo_de(&a, &copia), "clienteId": cliente,
                        "contas": [parcela], "valor": "30", "forma": "dinheiro" });
    chamar_recebimento(&mut a, &ana, "c9-copia-1", dados).unwrap();
    let resumo = resumo_de(&a, &copia);
    chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({ "id": copia, "resumoEsperado": resumo })).unwrap();
    trocar(&mut a, &mut b);
    assert!(recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &copia, "", "").unwrap().is_none());

    let r = recuperacao::guardar(
        &b.conn,
        &b.dispositivo,
        &ana,
        GuardarEntrada {
            id: copia,
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({"clienteId":cliente,"marcadas":[parcela]}),
            ..Default::default()
        },
    );
    if let Ok(g) = &r {
        let p = json!({"trabalhoId":g.id,"resumoEsperado":g.resumo_sha256,
                      "clienteId":cliente,"contas":[parcela],"valor":"30","forma":"dinheiro"});
        chamar_recebimento(&mut b, &ana, "nova-apos-retirada", p).unwrap();
        assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 6000);
    }
    assert!(r.is_err(), "R14_retirada");
    assert_eq!(r.err().unwrap().nome_do_campo(), Some("trabalhoId"));
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 3000);
}

#[test]
fn r14_cadeia() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            titulo: "Outra versão · Recebimento".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela], "nota": "cópia" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    assert!(!copia.starts_with("versao:"));
    let salvo = json!({"clienteId":cliente,"marcadas":[parcela],"origemTrabalhoId":original}).to_string();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_json=?1,resumo_sha256=?2 WHERE id=?3",
            rusqlite::params![salvo, sha256_de(&salvo), copia],
        )
        .unwrap();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_anterior_json=estado_json,
        resumo_anterior_sha256=resumo_sha256, estado_json='{}',resumo_sha256=?1 WHERE id=?2",
            rusqlite::params![sha256_de("{}"), copia],
        )
        .unwrap();
    trocar(&mut a, &mut b);

    let nova = recuperacao::guardar(
        &b.conn,
        &b.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            estado: json!({"origemTrabalhoId":copia,"clienteId":cliente}),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(rustinho_nucleo::operacoes::raiz_do_trabalho(&nova.id), original.as_str(), "R14_cadeia");
    let r = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &nova.id, "", "").unwrap().unwrap();
    assert_eq!(r.estado["origemTrabalhoId"], original);
}

#[test]
fn r14_elo() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            titulo: "Outra versão · Recebimento".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela], "nota": "cópia" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    assert!(!copia.starts_with("versao:"));
    let salvo = json!({"clienteId":cliente,"marcadas":[parcela],"origemTrabalhoId":original}).to_string();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_json=?1,resumo_sha256=?2 WHERE id=?3",
            rusqlite::params![salvo, sha256_de(&salvo), copia],
        )
        .unwrap();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_anterior_json=estado_json,
        resumo_anterior_sha256=resumo_sha256, estado_json='{}',resumo_sha256=?1 WHERE id=?2",
            rusqlite::params![sha256_de("{}"), copia],
        )
        .unwrap();
    trocar(&mut a, &mut b);

    let nova = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada { tipo: "receber".into(), estado: json!({"clienteId":cliente}), ..Default::default() },
    )
    .unwrap()
    .id;
    let est = json!({"origemTrabalhoId":copia,"clienteId":cliente}).to_string();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_json=?1,resumo_sha256=?2 WHERE id=?3",
            rusqlite::params![est, sha256_de(&est), nova],
        )
        .unwrap();
    let d = |b: &Banco, id: &str| {
        json!({"trabalhoId":id,"resumoEsperado":resumo_de(b,id),
        "clienteId":cliente,"contas":[parcela],"valor":"30","forma":"dinheiro"})
    };
    let p = d(&a, &nova);
    chamar_recebimento(&mut a, &ana, "elo-a", p).unwrap();
    trocar(&mut a, &mut b);
    let p = d(&b, &original);
    let r = chamar_recebimento(&mut b, &ana, "elo-b", p);
    assert!(r.is_err(), "R14_elo");
    assert!(r.unwrap_err().to_string().contains("já foi concluído"));
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 3000);
}

#[test]
fn r14_retorno() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, bia) = loja();
    let caio = usuarios::criar(&a.conn, &a.dispositivo, "Caio", "balcao-roxo-2026", true).unwrap().id;
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    usuarios::definir_gerente(&a.conn, &caio, true).unwrap();

    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &bia, "Caixa A", "0").unwrap();

    let trabalho = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            chave_operacao: "chave-da-ana".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;

    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &caio, "Caixa B", "0").unwrap();

    recuperacao::gerente_abrir_desativado(&a.conn, &a.dispositivo, &bia, &trabalho, "Conferir recebimento").unwrap();
    recuperacao::gerente_abrir_desativado(&b.conn, &b.dispositivo, &caio, &trabalho, "Conferir recebimento").unwrap();

    let primeiro = json!({
        "trabalhoId": trabalho,
        "resumoEsperado": resumo_de(&a, &trabalho),
        "clienteId": cliente,
        "contas": [parcela],
        "valor": "30",
        "forma": "dinheiro"
    });
    chamar_recebimento(&mut a, &bia, "chave-da-bia", primeiro).unwrap();
    recuperacao::gerente_concluir_desativado(&a.conn, &a.dispositivo, &bia, &trabalho, "Recebido").unwrap();
    trocar(&mut a, &mut b);

    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho"), 0);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 1);

    let antigo = json!({
        "clienteId": cliente,
        "contas": [parcela],
        "valor": "30",
        "forma": "dinheiro"
    });
    assert!(antigo.get("trabalhoId").is_none());

    usuarios::alterar(&b.conn, &ana, "Ana", true, None).unwrap();
    let r = chamar_recebimento(&mut b, &ana, "outra", antigo.clone());
    assert!(r.is_err(), "R14_retorno");
    let erro = r.unwrap_err();
    assert_eq!(erro.nome_do_campo(), Some("trabalhoId"));
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 3000);
    let mut novo = antigo;
    novo["trabalhoId"] = json!("");
    novo["valor"] = json!("10");
    chamar_recebimento(&mut b, &ana, "nova-r14", novo).unwrap();
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 4000);
}

#[test]
fn r14_invalido() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, bia) = loja();
    let caio = usuarios::criar(&a.conn, &a.dispositivo, "Caio", "balcao-roxo-2026", true).unwrap().id;
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    usuarios::definir_gerente(&a.conn, &caio, true).unwrap();

    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &bia, "Caixa A", "0").unwrap();

    let trabalho = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            chave_operacao: "chave-da-ana".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;

    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &caio, "Caixa B", "0").unwrap();

    recuperacao::gerente_abrir_desativado(&a.conn, &a.dispositivo, &bia, &trabalho, "Conferir recebimento").unwrap();
    recuperacao::gerente_abrir_desativado(&b.conn, &b.dispositivo, &caio, &trabalho, "Conferir recebimento").unwrap();

    let primeiro = json!({
        "trabalhoId": trabalho,
        "resumoEsperado": resumo_de(&a, &trabalho),
        "clienteId": cliente,
        "contas": [parcela],
        "valor": "30",
        "forma": "dinheiro"
    });
    chamar_recebimento(&mut a, &bia, "chave-da-bia", primeiro).unwrap();
    recuperacao::gerente_concluir_desativado(&a.conn, &a.dispositivo, &bia, &trabalho, "Recebido").unwrap();
    trocar(&mut a, &mut b);

    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho"), 0);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 1);

    let antigo = json!({
        "clienteId": cliente,
        "contas": [parcela],
        "valor": "30",
        "forma": "dinheiro"
    });
    assert!(antigo.get("trabalhoId").is_none());

    let mut antigo = antigo;
    antigo["trabalhoId"] = json!(null);
    let r = chamar_recebimento(&mut b, &caio, "outra", antigo.clone());
    assert!(r.is_err(), "R14_invalido");
    let erro = r.unwrap_err();
    assert_eq!(erro.nome_do_campo(), Some("trabalhoId"));
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 3000);
    let mut novo = antigo;
    novo["trabalhoId"] = json!("");
    novo["valor"] = json!("10");
    chamar_recebimento(&mut b, &caio, "nova-r14", novo).unwrap();
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 4000);
}

#[test]
fn r14_reenvio() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, bia) = loja();
    let caio = usuarios::criar(&a.conn, &a.dispositivo, "Caio", "balcao-roxo-2026", true).unwrap().id;
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    usuarios::definir_gerente(&a.conn, &caio, true).unwrap();

    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &bia, "Caixa A", "0").unwrap();

    let trabalho = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            chave_operacao: "chave-da-ana".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;

    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &caio, "Caixa B", "0").unwrap();

    recuperacao::gerente_abrir_desativado(&a.conn, &a.dispositivo, &bia, &trabalho, "Conferir recebimento").unwrap();
    recuperacao::gerente_abrir_desativado(&b.conn, &b.dispositivo, &caio, &trabalho, "Conferir recebimento").unwrap();

    let primeiro = json!({
        "trabalhoId": trabalho,
        "resumoEsperado": resumo_de(&a, &trabalho),
        "clienteId": cliente,
        "contas": [parcela],
        "valor": "30",
        "forma": "dinheiro"
    });
    chamar_recebimento(&mut a, &bia, "chave-da-bia", primeiro).unwrap();
    recuperacao::gerente_concluir_desativado(&a.conn, &a.dispositivo, &bia, &trabalho, "Recebido").unwrap();
    trocar(&mut a, &mut b);

    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho"), 0);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 1);

    let antigo = json!({
        "clienteId": cliente,
        "contas": [parcela],
        "valor": "30",
        "forma": "dinheiro"
    });
    assert!(antigo.get("trabalhoId").is_none());

    let mut antigo = antigo;
    antigo["trabalhoId"] = json!("");
    let r = chamar_recebimento(&mut b, &bia, "chave-da-bia", antigo.clone());
    assert!(r.is_err(), "R14_reenvio");
    let erro = r.unwrap_err();
    assert!(erro.to_string().contains("já foi concluído"));
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 3000);
    let mut novo = antigo;
    novo["trabalhoId"] = json!("");
    novo["valor"] = json!("10");
    chamar_recebimento(&mut b, &bia, "nova-r14", novo).unwrap();
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM recebimento"), 4000);
}

#[test]
fn r14_cega() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
    let trabalho = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            chave_operacao: "k-cega".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    trocar(&mut a, &mut b);

    let mut d = json!({"clienteId":cliente,"contas":[parcela],"valor":"30","forma":"dinheiro"});
    let r = chamar_recebimento(&mut b, &ana, "k-cega", d.clone());
    assert!(r.is_err(), "R14_cega");
    assert_eq!(r.unwrap_err().nome_do_campo(), Some("resumoEsperado"));
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM recebimento"), 0);
    d["trabalhoId"] = json!(trabalho);
    d["resumoEsperado"] = json!(resumo_de(&b, &trabalho));
    chamar_recebimento(&mut b, &ana, "k-cega", d).unwrap();
}

#[test]
fn r14_integro() {
    use rustinho_nucleo::{caixa, pessoas};
    let (mut a, _, ana, bia) = loja();
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    let (y, py) = cliente_com_parcela(&a, &ana);
    let mut ficha = pessoas::ficha_nova(&a.conn, "cliente").unwrap();
    ficha.nome = "Cliente X".into();
    let x = pessoas::salvar(&a.conn, &a.dispositivo, &ana, &ficha).unwrap();
    let id = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: x.clone(),
            estado: json!({"clienteId":x}),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    caixa::abrir(&a.conn, &a.dispositivo, &bia, "Caixa B", "0").unwrap();

    let ruim = json!({"clienteId":y}).to_string();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_anterior_json=estado_json,
        resumo_anterior_sha256=resumo_sha256,estado_json=?1 WHERE id=?2",
            rusqlite::params![ruim, id],
        )
        .unwrap();
    let g = recuperacao::gerente_abrir_desativado(&a.conn, &a.dispositivo, &bia, &id, "Conferir").unwrap();
    assert!(g.resumo.usou_versao_anterior);
    assert_eq!(g.estado["clienteId"], x);
    let d = json!({"trabalhoId":id,"resumoEsperado":g.resumo.resumo_sha256,
        "clienteId":y,"contas":[py],"valor":"30","forma":"dinheiro"});
    let r = chamar_recebimento(&mut a, &bia, "sha-y", d);
    assert!(r.is_err(), "R14_integro");
    assert_eq!(r.unwrap_err().nome_do_campo(), Some("clienteId"));
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM recebimento"), 0);
}

#[test]
fn r14_sessao() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, bruno) = loja();
    let x = caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "50").unwrap();
    let contagem = GuardarEntrada {
        tipo: "caixa".into(),
        alvo_id: x,
        titulo: "Fechamento do Caixa 1".into(),
        estado: json!({ "contado": "123,45", "obs": "Conferir notas" }),
        ..Default::default()
    };
    let guardado = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, contagem).unwrap();
    usuarios::definir_gerente(&a.conn, &bruno, true).unwrap();
    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();
    trocar(&mut a, &mut b);

    let y = caixa::abrir(&b.conn, &b.dispositivo, &bruno, "Caixa 2", "50").unwrap();
    let aberto =
        recuperacao::gerente_abrir_desativado(&b.conn, &b.dispositivo, &bruno, &guardado.id, "Conferir contagem")
            .unwrap();
    assert_ne!(aberto.resumo.alvo_id, y);
    assert_eq!(aberto.estado["contado"], "123,45");

    use rustinho_nucleo::{despacho::Pedido, operacoes};
    let d = json!({"trabalhoId":guardado.id,"resumoEsperado":aberto.resumo.resumo_sha256,"valor":"50"});
    let op = operacoes::identificar("caixa_fechar", "cx-y", &bruno, &d);
    let mut acesso = AcessoVenda;
    let mut p =
        Pedido::novo(&mut b.conn, &b.dispositivo, &bruno, true, false, None, &mut acesso).com_operacao(Some(op));
    let f = caixa::COMANDOS.iter().find(|c| c.nome == "caixa_fechar").unwrap().funcao;
    let r = f(&mut p, d);
    drop(p);
    assert!(r.is_err(), "R14_sessao");
    assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));
    assert_eq!(caixa::sessao_aberta(&b.conn, &b.dispositivo).unwrap().unwrap().id, y);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao"), 0);
}

#[test]
fn r14_conferencia() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let trabalho = guardar_venda(&a, &ana, &peca, "chave-antiga");
    trocar(&mut a, &mut b);
    let dados = json!({
        "itens": [{ "produtoId": peca, "quantidade": "1" }],
        "tabela": 1,
        "pagamentos": [{ "forma": "dinheiro", "valor": "30" }]
    });

    a.conn.execute("UPDATE trabalho SET exige_conferencia=1 WHERE id=?1", [&trabalho]).unwrap();
    let r = chamar_documento(&mut a, &ana, "chave-antiga", "venda_concluir", false, dados);
    assert!(r.is_err(), "R14_conferencia");
    assert!(r.unwrap_err().to_string().contains("Confira em Trocas"));
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM venda"), 0);
}

#[test]
fn r14_balcao() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let trabalho = guardar_venda(&a, &ana, &peca, "chave-antiga");
    trocar(&mut a, &mut b);
    let dados = json!({
        "itens": [{ "produtoId": peca, "quantidade": "1" }],
        "tabela": 1,
        "pagamentos": [{ "forma": "dinheiro", "valor": "30" }]
    });

    concluir_documento(&mut a, &ana, &trabalho, &peca, "chave-antiga", "venda_concluir", false).unwrap();
    chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({"id":trabalho})).unwrap();
    trocar(&mut a, &mut b);
    let r = chamar_documento(&mut b, &ana, "renovada", "venda_concluir", false, dados);
    assert!(r.is_err(), "R14_balcao");
    assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));
    conferir_uma_venda(&b, &peca);
}

#[test]
fn r14_original() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let trabalho = guardar_venda(&a, &ana, &peca, "chave-antiga");
    trocar(&mut a, &mut b);

    let c = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "venda".into(),
            chave_operacao: "chave-antiga".into(),
            estado: json!({"origemTrabalhoId":trabalho,"nota":"edição local"}),
            ..Default::default()
        },
    )
    .unwrap();
    concluir_documento(&mut a, &ana, &c.id, &peca, "chave-antiga", "venda_concluir", false).unwrap();
    chamar_trabalho(&mut a, &ana, "trabalho_concluir", json!({"id":c.id})).unwrap();
    trocar(&mut a, &mut b);
    let g = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &trabalho, "", "").unwrap().unwrap();
    assert!(g.resumo.ja_concluida);
    assert!(g.resumo.versao_preservada, "R14_original");
    assert_eq!(g.estado["itens"][0]["produtoId"], peca);
    assert!(concluir_documento(&mut b, &ana, &trabalho, &peca, "outra", "venda_concluir", false).is_err());
    conferir_uma_venda(&b, &peca);
}

fn pedido_r15(p: &str) -> serde_json::Value {
    json!({"itens":[{"produtoId":p,"quantidade":"1"}],"tabela":1,
 "pagamentos":[{"forma":"dinheiro","valor":"30"}]})
}

#[test]
fn r15_chave() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");

    let c = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "venda".into(),
            chave_operacao: "outra".into(),
            estado: json!({"origemTrabalhoId":o,"chaveVenda":"outra","chaveOrcamento":"orc-copia"}),
            ..Default::default()
        },
    )
    .unwrap();

    concluir_documento(&mut a, &ana, &c.id, &peca, "outra", "venda_concluir", false).unwrap();
    let r = chamar_documento(&mut a, &ana, "original", "venda_concluir", false, pedido_r15(&peca));
    if r.is_ok() {
        assert_eq!(contar(&a, "SELECT count(*) FROM venda_pagamento"), 2);
    }
    assert!(r.is_err(), "R15_chave");
    assert!(r.unwrap_err().to_string().contains("já foi concluído"));
    conferir_uma_venda(&a, &peca);
}

#[test]
fn r15_origemorc() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");

    let c = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "venda".into(),
            chave_operacao: "outra".into(),
            estado: json!({"origemTrabalhoId":o,"chaveVenda":"outra","chaveOrcamento":"orc-copia"}),
            ..Default::default()
        },
    )
    .unwrap();

    use rustinho_nucleo::operacoes;
    let op = operacoes::identificar("orcamento_salvar", "orc-copia", &ana, &json!({}));
    operacoes::marcar(&a.conn, &op, &json!({"id":"orc-historico"})).unwrap();
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 1);
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);
    assert!(
        a.conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM trabalho_conclusao
                   WHERE trabalho_id=?1 AND id LIKE 'copia-%')",
                [&o],
                |r| r.get::<_, bool>(0)
            )
            .unwrap(),
        "R15_origemorc"
    );

    assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &c.id, "", "").unwrap());
    trocar(&mut a, &mut b);
    let mut d = pedido_r15(&peca);
    d["trabalhoId"] = json!(o);
    d["resumoEsperado"] = json!(resumo_de(&b, &o));
    d["conferido"] = json!(true);
    let r = chamar_documento(&mut b, &ana, "renovada", "venda_concluir", false, d);
    if r.is_ok() {
        conferir_uma_venda(&b, &peca);
    }
    assert!(r.is_err(), "R15_origemorc");
    assert!(r.unwrap_err().to_string().contains("já foi concluído"));
    assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 0);
    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho_conclusao WHERE trabalho_id<>'' AND id LIKE 'copia-%'"), 1);
}

#[test]
fn r15_legado() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, bia) = loja();
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &bia, "Caixa A", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");
    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();

    concluir_documento(&mut a, &bia, &o, &peca, "gerente", "venda_concluir", true).unwrap();

    recuperacao::gerente_concluir_desativado(&a.conn, &a.dispositivo, &bia, &o, "Venda concluída").unwrap();

    trocar(&mut a, &mut b);
    usuarios::alterar(&b.conn, &ana, "Ana", true, None).unwrap();

    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho"), 0);
    assert_eq!(
        contar(&b, "SELECT count(DISTINCT operacao_hex) FROM trabalho_conclusao WHERE id NOT LIKE '%-chave'"),
        2
    );
    conferir_uma_venda(&b, &peca);
    for cmd in ["venda_concluir", "orcamento_salvar"] {
        let mut d = pedido_r15(&peca);
        if cmd == "orcamento_salvar" {
            d["pagamentos"] = json!([]);
        }
        let r = chamar_documento(&mut b, &ana, "renovada", cmd, false, d);
        if r.is_ok() {
            assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 2);
            if cmd == "venda_concluir" {
                assert_eq!(contar(&b, "SELECT count(*) FROM venda_pagamento"), 2);
                assert_eq!(rustinho_nucleo::estoque::saldo(&b.conn, &peca).unwrap(), 3000);
            }
        }
        assert!(r.is_err(), "R15_legado");
        assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));
        conferir_uma_venda(&b, &peca);
        assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 1);
        assert_eq!(contar(&b, "SELECT count(*) FROM trabalho_conclusao WHERE id NOT LIKE '%-chave'"), 2);
    }

    let mut orc = pedido_r15(&peca);
    orc["pagamentos"] = json!([]);
    let r = chamar_documento(&mut b, &bia, "orc", "orcamento_salvar", true, orc);
    assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));

    let mut nova = pedido_r15(&peca);
    nova["trabalhoId"] = json!("");
    chamar_documento(&mut b, &ana, "nova", "venda_concluir", false, nova).unwrap();
    assert_eq!(contar(&b, "SELECT count(*) FROM venda_pagamento"), 2);
}

#[test]
fn r15_semchave() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, bia) = loja();
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &bia, "Caixa A", "0").unwrap();

    let o = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "venda".into(),
            estado: json!({"itens":[{"produtoId":peca,"quantidade":"1"}]}),
            ..Default::default()
        },
    )
    .unwrap()
    .id;

    assert_eq!(
        contar(
            &a,
            "SELECT count(*) FROM trabalho WHERE chave_operacao=''
            AND json_type(estado_json,'$.chaveVenda') IS NULL
            AND json_type(estado_json,'$.chaveOrcamento') IS NULL"
        ),
        1
    );

    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();

    concluir_documento(&mut a, &bia, &o, &peca, "gerente", "venda_concluir", true).unwrap();
    usuarios::alterar(&a.conn, &ana, "Ana", true, None).unwrap();

    assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &o, "", "").unwrap());
    trocar(&mut a, &mut b);

    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho"), 0);
    assert_eq!(
        contar(&b, "SELECT count(DISTINCT operacao_hex) FROM trabalho_conclusao WHERE id NOT LIKE '%-chave'"),
        1
    );
    conferir_uma_venda(&b, &peca);
    for cmd in ["venda_concluir", "orcamento_salvar"] {
        let mut d = pedido_r15(&peca);
        if cmd == "orcamento_salvar" {
            d["pagamentos"] = json!([]);
        }
        let r = chamar_documento(&mut b, &ana, "renovada", cmd, false, d);
        if r.is_ok() {
            assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 2);
            if cmd == "venda_concluir" {
                assert_eq!(contar(&b, "SELECT count(*) FROM venda_pagamento"), 2);
                assert_eq!(rustinho_nucleo::estoque::saldo(&b.conn, &peca).unwrap(), 3000);
            }
        }
        assert!(r.is_err(), "R15_semchave");
        assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));
        conferir_uma_venda(&b, &peca);
        assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 1);
        assert_eq!(contar(&b, "SELECT count(*) FROM trabalho_conclusao WHERE id NOT LIKE '%-chave'"), 1);
    }

    let mut nova = pedido_r15(&peca);
    nova["trabalhoId"] = json!("");
    chamar_documento(&mut b, &ana, "nova", "venda_concluir", false, nova).unwrap();
    assert_eq!(contar(&b, "SELECT count(*) FROM venda_pagamento"), 2);
}

#[test]
fn r15_retro() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, bia) = loja();
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &bia, "Caixa A", "0").unwrap();

    venda_historica(&mut a, &bia, &peca);
    assert_eq!(contar(&a, "SELECT count(*) FROM trabalho_conclusao"), 0);
    let o = guardar_venda(&a, &ana, &peca, "original");
    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();

    use rustinho_nucleo::operacoes;
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 1);
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);
    usuarios::alterar(&a.conn, &ana, "Ana", true, None).unwrap();

    assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &o, "", "").unwrap());
    trocar(&mut a, &mut b);

    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho"), 0);
    assert_eq!(contar(&b, "SELECT count(DISTINCT operacao_hex) FROM trabalho_conclusao"), 1);
    conferir_uma_venda(&b, &peca);
    for cmd in ["venda_concluir", "orcamento_salvar"] {
        let mut d = pedido_r15(&peca);
        if cmd == "orcamento_salvar" {
            d["pagamentos"] = json!([]);
        }
        let r = chamar_documento(&mut b, &ana, "renovada", cmd, false, d);
        if r.is_ok() {
            assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 2);
            if cmd == "venda_concluir" {
                assert_eq!(contar(&b, "SELECT count(*) FROM venda_pagamento"), 2);
                assert_eq!(rustinho_nucleo::estoque::saldo(&b.conn, &peca).unwrap(), 3000);
            }
        }
        assert!(r.is_err(), "R15_retro");
        assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));
        conferir_uma_venda(&b, &peca);
        assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 1);
        assert_eq!(contar(&b, "SELECT count(*) FROM trabalho_conclusao"), 1);
    }

    let mut nova = pedido_r15(&peca);
    nova["trabalhoId"] = json!("");
    chamar_documento(&mut b, &ana, "nova", "venda_concluir", false, nova).unwrap();
    assert_eq!(contar(&b, "SELECT count(*) FROM venda_pagamento"), 2);
}

#[test]
fn r15_auditoria() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, bia) = loja();
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &bia, "Caixa A", "0").unwrap();

    venda_historica(&mut a, &bia, &peca);
    assert_eq!(contar(&a, "SELECT count(*) FROM trabalho_conclusao"), 0);
    let o = guardar_venda(&a, &ana, &peca, "original");
    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();

    assert_eq!(
        a.conn
            .execute(
                "INSERT INTO trabalho_conclusao
 (id,trabalho_id,comando,operacao_hex,operador_id,documento_id,resumo,resultado,feita_em)
 SELECT 'autor-anterior',?1,comando,lower(hex(chave)),usuario_id,
 json_extract(resultado,'$.id'),resumo,resultado,feita_em
 FROM operacao_feita WHERE comando='venda_concluir'",
                [&o]
            )
            .unwrap(),
        1
    );

    recuperacao::gerente_concluir_desativado(&a.conn, &a.dispositivo, &bia, &o, "Venda concluída").unwrap();
    usuarios::alterar(&a.conn, &ana, "Ana", true, None).unwrap();
    trocar(&mut a, &mut b);

    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho"), 0);
    assert_eq!(contar(&b, "SELECT count(DISTINCT operacao_hex) FROM trabalho_conclusao"), 1);
    conferir_uma_venda(&b, &peca);
    for cmd in ["venda_concluir", "orcamento_salvar"] {
        let mut d = pedido_r15(&peca);
        if cmd == "orcamento_salvar" {
            d["pagamentos"] = json!([]);
        }
        let r = chamar_documento(&mut b, &ana, "renovada", cmd, false, d);
        if r.is_ok() {
            assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 2);
            if cmd == "venda_concluir" {
                assert_eq!(contar(&b, "SELECT count(*) FROM venda_pagamento"), 2);
                assert_eq!(rustinho_nucleo::estoque::saldo(&b.conn, &peca).unwrap(), 3000);
            }
        }
        assert!(r.is_err(), "R15_auditoria");
        assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));
        conferir_uma_venda(&b, &peca);
        assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 1);
        assert_eq!(contar(&b, "SELECT count(*) FROM trabalho_conclusao"), 1);
    }

    let mut nova = pedido_r15(&peca);
    nova["trabalhoId"] = json!("");
    chamar_documento(&mut b, &ana, "nova", "venda_concluir", false, nova).unwrap();
    assert_eq!(contar(&b, "SELECT count(*) FROM venda_pagamento"), 2);
}

#[test]
fn r15_publicada() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, bia) = loja();
    usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &bia, "Caixa A", "0").unwrap();

    venda_historica(&mut a, &bia, &peca);
    assert_eq!(contar(&a, "SELECT count(*) FROM trabalho_conclusao"), 0);
    let o = guardar_venda(&a, &ana, &peca, "original");
    usuarios::alterar(&a.conn, &ana, "Ana", false, None).unwrap();

    assert_eq!(
        a.conn
            .execute(
                "INSERT INTO trabalho_conclusao
 (id,trabalho_id,comando,operacao_hex,operador_id,documento_id,resumo,resultado,feita_em)
 SELECT 'anterior',?1,comando,lower(hex(chave)),usuario_id,
 json_extract(resultado,'$.id'),resumo,resultado,feita_em
 FROM operacao_feita WHERE comando='venda_concluir'",
                [&o]
            )
            .unwrap(),
        1
    );
    usuarios::alterar(&a.conn, &ana, "Ana", true, None).unwrap();

    assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &o, "", "").unwrap());
    trocar(&mut a, &mut b);

    assert_eq!(contar(&b, "SELECT count(*) FROM auditoria WHERE acao='trabalho.gerente_concluir'"), 0);

    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho"), 0);
    assert_eq!(contar(&b, "SELECT count(DISTINCT operacao_hex) FROM trabalho_conclusao"), 1);
    conferir_uma_venda(&b, &peca);
    for cmd in ["venda_concluir", "orcamento_salvar"] {
        let mut d = pedido_r15(&peca);
        if cmd == "orcamento_salvar" {
            d["pagamentos"] = json!([]);
        }
        let r = chamar_documento(&mut b, &ana, "renovada", cmd, false, d);
        if r.is_ok() {
            assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 2);
            if cmd == "venda_concluir" {
                assert_eq!(contar(&b, "SELECT count(*) FROM venda_pagamento"), 2);
                assert_eq!(rustinho_nucleo::estoque::saldo(&b.conn, &peca).unwrap(), 3000);
            }
        }
        assert!(r.is_err(), "R15_publicada");
        assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));
        conferir_uma_venda(&b, &peca);
        assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 1);
        assert_eq!(contar(&b, "SELECT count(*) FROM trabalho_conclusao"), 1);
    }

    let mut nova = pedido_r15(&peca);
    nova["trabalhoId"] = json!("");
    chamar_documento(&mut b, &ana, "nova", "venda_concluir", false, nova).unwrap();
    assert_eq!(contar(&b, "SELECT count(*) FROM venda_pagamento"), 2);
}

#[test]
fn r15_versao() {
    use rustinho_nucleo::caixa;
    for comando in ["venda_concluir", "orcamento_salvar"] {
        let (mut a, mut b, ana, _) = loja();
        let peca = peca_para_venda(&a, &ana);
        caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
        trocar(&mut a, &mut b);
        caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();
        let chave = format!("c2-fechar-{comando}");
        let id = guardar_venda(&a, &ana, &peca, &chave);
        let antiga: String =
            a.conn.query_row("SELECT resumo_sha256 FROM trabalho WHERE id = ?1", [&id], |l| l.get(0)).unwrap();
        trocar(&mut a, &mut b);
        chamar_trabalho(
            &mut b,
            &ana,
            "trabalho_guardar",
            json!({
                "id": id, "tipo": "venda", "titulo": "Editado no caixa B",
                "estado": { "itens": [{ "produtoId": peca, "quantidade": "2" }],
                            "chaveVenda": chave, "chaveOrcamento": format!("{chave}-orc") },
                "chaveOperacao": chave, "resumoEsperado": antiga
            }),
        )
        .unwrap();
        trocar(&mut a, &mut b);
        let documento_chave = if comando == "orcamento_salvar" { format!("{chave}-orc") } else { chave.clone() };
        let dados = json!({
            "trabalhoId": id,  "conferido": true,
            "itens": [{ "produtoId": peca, "quantidade": "1" }], "tabela": 1,
            "pagamentos": if comando == "venda_concluir" {
                json!([{ "forma": "dinheiro", "valor": "30" }])
            } else {
                json!([])
            }
        });

        let r = chamar_documento(&mut a, &ana, &documento_chave, comando, false, dados);
        assert!(r.is_err(), "R15_versao");
        assert_eq!(r.unwrap_err().nome_do_campo(), Some("resumoEsperado"));
        assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 0);
        assert_eq!(contar(&a, "SELECT count(*) FROM trabalho_conclusao"), 0);
    }
}

#[test]
fn r15_heranca() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");
    a.conn.execute("UPDATE trabalho SET exige_conferencia=1 WHERE id=?1", [&o]).unwrap();

    let e = GuardarEntrada {
        tipo: "venda".into(),
        chave_operacao: "outra".into(),
        estado: json!({"origemTrabalhoId":o,"chaveVenda":"outra","itens":[{"produtoId":peca,"quantidade":"1"}]}),
        ..Default::default()
    };

    let c = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, e).unwrap();

    let aberta = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &c.id, "", "").unwrap().unwrap();
    assert_eq!(aberta.estado["origemTrabalhoId"], o);
    for cmd in ["venda_concluir", "orcamento_salvar"] {
        let r = concluir_documento(&mut a, &ana, &c.id, &peca, "outra", cmd, false);
        if r.is_ok() {
            assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 1);
        }
        assert!(r.is_err() && c.exige_conferencia && aberta.resumo.exige_conferencia, "R15_heranca");
        assert!(r.unwrap_err().to_string().contains("Confira em Trocas"));
    }
    assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 0);
    assert_eq!(contar(&a, "SELECT count(*) FROM trabalho_conclusao"), 0);
    assert_eq!(rustinho_nucleo::estoque::saldo(&a.conn, &peca).unwrap(), 5000);
}

#[test]
fn r15_regravada() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");
    a.conn.execute("UPDATE trabalho SET exige_conferencia=1 WHERE id=?1", [&o]).unwrap();
    let id = guardar_venda(&a, &ana, &peca, "outra");

    let mut e = GuardarEntrada {
        tipo: "venda".into(),
        chave_operacao: "outra".into(),
        estado: json!({"origemTrabalhoId":o,"chaveVenda":"outra","itens":[{"produtoId":peca,"quantidade":"1"}]}),
        ..Default::default()
    };
    e.id = id.clone();
    e.resumo_esperado = Some(resumo_de(&a, &id));

    let c = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, e).unwrap();
    assert_eq!(id, c.id);

    let aberta = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &c.id, "", "").unwrap().unwrap();
    assert_eq!(aberta.estado["origemTrabalhoId"], o);
    for cmd in ["venda_concluir", "orcamento_salvar"] {
        let r = concluir_documento(&mut a, &ana, &c.id, &peca, "outra", cmd, false);
        if r.is_ok() {
            assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 1);
        }
        assert!(r.is_err() && c.exige_conferencia && aberta.resumo.exige_conferencia, "R15_regravada");
        assert!(r.unwrap_err().to_string().contains("Confira em Trocas"));
    }
    assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 0);
    assert_eq!(contar(&a, "SELECT count(*) FROM trabalho_conclusao"), 0);
    assert_eq!(rustinho_nucleo::estoque::saldo(&a.conn, &peca).unwrap(), 5000);
}

#[test]
fn r15_tardia() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");

    let e = GuardarEntrada {
        tipo: "venda".into(),
        chave_operacao: "outra".into(),
        estado: json!({"origemTrabalhoId":o,"chaveVenda":"outra","itens":[{"produtoId":peca,"quantidade":"1"}]}),
        ..Default::default()
    };

    let c = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, e).unwrap();

    assert!(!c.exige_conferencia);
    let marcada = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            id: o.clone(),
            tipo: "venda".into(),
            exige_conferencia: true,
            chave_operacao: "original".into(),
            estado: json!({"chaveVenda":"original"}),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(marcada.exige_conferencia);

    let aberta = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &c.id, "", "").unwrap().unwrap();
    assert_eq!(aberta.estado["origemTrabalhoId"], o);
    for cmd in ["venda_concluir", "orcamento_salvar"] {
        let r = concluir_documento(&mut a, &ana, &c.id, &peca, "outra", cmd, false);
        if r.is_ok() {
            assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 1);
        }
        assert!(r.is_err(), "R15_tardia");
        assert!(r.unwrap_err().to_string().contains("Confira em Trocas"));
    }
    assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 0);
    assert_eq!(contar(&a, "SELECT count(*) FROM trabalho_conclusao"), 0);
    assert_eq!(rustinho_nucleo::estoque::saldo(&a.conn, &peca).unwrap(), 5000);
}

#[test]
fn r15_ausente() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");
    a.conn.execute("UPDATE trabalho SET exige_conferencia=1 WHERE id=?1", [&o]).unwrap();

    let mut e = GuardarEntrada {
        tipo: "venda".into(),
        chave_operacao: "outra".into(),
        estado: json!({"origemTrabalhoId":o,"chaveVenda":"outra","itens":[{"produtoId":peca,"quantidade":"1"}]}),
        ..Default::default()
    };

    e.id = o.clone();
    e.resumo_esperado = Some(resumo_de(&a, &o));
    assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &o, "", "").unwrap());
    assert_eq!(
        recuperacao::guardar(&a.conn, &a.dispositivo, &ana, e.clone()).unwrap_err().nome_do_campo(),
        Some("resumoEsperado")
    );
    e.id.clear();
    e.resumo_esperado = None;

    let c = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, e).unwrap();

    let aberta = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &c.id, "", "").unwrap().unwrap();
    assert_eq!(aberta.estado["origemTrabalhoId"], o);
    for cmd in ["venda_concluir", "orcamento_salvar"] {
        let r = concluir_documento(&mut a, &ana, &c.id, &peca, "outra", cmd, false);
        if r.is_ok() {
            assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 1);
        }
        assert!(r.is_err() && c.exige_conferencia && aberta.resumo.exige_conferencia, "R15_ausente");
        assert!(r.unwrap_err().to_string().contains("Confira em Trocas"));
    }
    assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 0);
    assert_eq!(contar(&a, "SELECT count(*) FROM trabalho_conclusao"), 0);
    assert_eq!(rustinho_nucleo::estoque::saldo(&a.conn, &peca).unwrap(), 5000);
}

#[test]
fn r15_proprio() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");

    recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            id: o.clone(),
            tipo: "venda".into(),
            chave_operacao: "original".into(),
            estado: json!({"origemTrabalhoId":o,"chaveVenda":"original"}),
            ..Default::default()
        },
    )
    .unwrap();
    concluir_documento(&mut a, &ana, &o, &peca, "original", "venda_concluir", false).unwrap();
    let g = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &ana, &o, "", "").unwrap().unwrap();
    assert!(g.resumo.ja_concluida);
    assert!(!g.resumo.versao_preservada && g.estado.is_null(), "R15_proprio");
    assert!(g.resultado_concluida["id"].is_string());
}

#[test]
fn r15_venda() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();

    let mut d = pedido_r15(&peca);
    d["trabalhoId"] = json!("");
    chamar_documento(&mut a, &ana, "rapida", "venda_concluir", false, d.clone()).unwrap();
    trocar(&mut a, &mut b);
    let r = chamar_documento(&mut b, &ana, "rapida", "venda_concluir", false, d);
    assert!(r.is_err(), "R15_venda");
    assert!(r.unwrap_err().to_string().contains("já foi concluído"));
    conferir_uma_venda(&b, &peca);
}

#[test]
fn r15_baixa() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let mut d = json!({"trabalhoId":"","clienteId":cliente,"contas":[parcela],"valor":"30","forma":"dinheiro"});
    chamar_recebimento(&mut a, &ana, "rapida", d.clone()).unwrap();
    trocar(&mut a, &mut b);
    let r = chamar_recebimento(&mut b, &ana, "rapida", d.clone());
    if r.is_ok() {
        assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 6000);
    }
    assert!(r.is_err(), "R15_baixa");
    assert!(r.unwrap_err().to_string().contains("já foi concluído"));
    assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 3000);
    d["valor"] = json!("10");
    chamar_recebimento(&mut b, &ana, "nova", d).unwrap();
    assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 4000);
}

#[test]
fn r15_copia() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            titulo: "Outra versão · Recebimento".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela], "nota": "cópia" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    assert!(!copia.starts_with("versao:"));
    let salvo = json!({"clienteId":cliente,"marcadas":[parcela],"origemTrabalhoId":original}).to_string();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_json=?1,resumo_sha256=?2 WHERE id=?3",
            rusqlite::params![salvo, sha256_de(&salvo), copia],
        )
        .unwrap();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_anterior_json=estado_json,
        resumo_anterior_sha256=resumo_sha256, estado_json='{}',resumo_sha256=?1 WHERE id=?2",
            rusqlite::params![sha256_de("{}"), copia],
        )
        .unwrap();
    trocar(&mut a, &mut b);

    let tela = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana, &copia, "", "").unwrap().unwrap();
    assert!(tela.estado.get("origemTrabalhoId").is_none());
    let d = json!({"trabalhoId":copia,"resumoEsperado":resumo_de(&a,&copia),
 "clienteId":cliente,"contas":[parcela],"valor":"30","forma":"dinheiro"});
    chamar_recebimento(&mut a, &ana, "primeira", d).unwrap();
    recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &copia, "", "").unwrap();
    trocar(&mut a, &mut b);
    let mut g = GuardarEntrada {
        id: copia.clone(),
        tipo: "receber".into(),
        resumo_esperado: Some(tela.resumo.resumo_sha256),
        estado: json!({"clienteId":cliente}),
        ..Default::default()
    };
    let erro = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, g.clone()).unwrap_err();
    assert_eq!(erro.nome_do_campo(), Some("resumoEsperado"));
    g.id.clear();
    g.resumo_esperado = None;
    g.estado["origemTrabalhoId"] = json!(copia);
    let r = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, g);
    if let Ok(n) = &r {
        let d = json!({"trabalhoId":n.id,"resumoEsperado":n.resumo_sha256,"clienteId":cliente,
 "contas":[parcela],"valor":"30","forma":"dinheiro"});
        chamar_recebimento(&mut b, &ana, "segunda", d).unwrap();
        assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 6000);
    }
    assert!(r.is_err(), "R15_copia");
    assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));
    assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 3000);
}

#[test]
fn r15_historia() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            titulo: "Outra versão · Recebimento".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela], "nota": "cópia" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    assert!(!copia.starts_with("versao:"));
    let salvo = json!({"clienteId":cliente,"marcadas":[parcela],"origemTrabalhoId":original}).to_string();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_json=?1,resumo_sha256=?2 WHERE id=?3",
            rusqlite::params![salvo, sha256_de(&salvo), copia],
        )
        .unwrap();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_anterior_json=estado_json,
        resumo_anterior_sha256=resumo_sha256, estado_json='{}',resumo_sha256=?1 WHERE id=?2",
            rusqlite::params![sha256_de("{}"), copia],
        )
        .unwrap();
    trocar(&mut a, &mut b);

    use rustinho_nucleo::operacoes;
    a.conn.execute("UPDATE trabalho SET chave_operacao='antiga' WHERE id=?1", [&copia]).unwrap();
    let op = operacoes::identificar("receber_baixar", "antiga", &ana, &json!({}));
    operacoes::marcar(&a.conn, &op, &json!({"id":"recibo-antigo"})).unwrap();
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 1);
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);
    recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &copia, "", "").unwrap();
    trocar(&mut a, &mut b);
    let d = json!({"trabalhoId":original,"resumoEsperado":resumo_de(&b,&original),
 "clienteId":cliente,"contas":[parcela],"valor":"30","forma":"dinheiro"});
    let r = chamar_recebimento(&mut b, &ana, "outra", d);
    assert!(r.is_err(), "R15_historia");
    assert!(r.unwrap_err().to_string().contains("já foi concluído"));
    assert_eq!(contar(&b, "SELECT count(*) FROM recebimento"), 0);
}

#[test]
fn r15_tipo() {
    let (a, _, ana, _) = loja();
    let gravar = |id: &str| {
        recuperacao::guardar(
            &a.conn,
            &a.dispositivo,
            &ana,
            GuardarEntrada {
                id: id.into(),
                tipo: "pendencias_xml".into(),
                estado: json!({"nomes":{"p":"privado"}}),
                ..Default::default()
            },
        )
    };

    let g = recuperacao::guardar(&a.conn, &a.dispositivo, &ana, peca("", "", "Correia", true)).unwrap();
    let n = contar(&a, "SELECT count(*) FROM alteracao");
    let r = gravar(&g.id);
    assert!(r.is_err(), "R15_tipo");
    assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));
    assert_eq!(resumo_de(&a, &g.id), g.resumo_sha256);
    assert_eq!(contar(&a, "SELECT count(*) FROM alteracao"), n);
}

#[test]
fn r15_unico() {
    let (a, _, ana, _) = loja();
    let gravar = |id: &str| {
        recuperacao::guardar(
            &a.conn,
            &a.dispositivo,
            &ana,
            GuardarEntrada {
                id: id.into(),
                tipo: "pendencias_xml".into(),
                estado: json!({"nomes":{"p":"privado"}}),
                ..Default::default()
            },
        )
    };

    let g = gravar("").unwrap();
    assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &g.id, "", "").unwrap());
    let novo = gravar("").unwrap();
    let r = gravar(&g.id);
    assert!(r.is_err(), "R15_unico");
    assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));
    assert_eq!(contar(&a, "SELECT count(*) FROM trabalho"), 1);
    assert_eq!(resumo_de(&a, &novo.id), novo.resumo_sha256);
}

#[test]
fn r15_anterior() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");

    let c = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "venda".into(),
            chave_operacao: "outra".into(),
            estado: json!({"origemTrabalhoId":o,"chaveVenda":"outra","chaveOrcamento":"orc-copia"}),
            ..Default::default()
        },
    )
    .unwrap();

    let e = GuardarEntrada {
        id: c.id.clone(),
        tipo: "venda".into(),
        chave_operacao: "outra".into(),
        estado: json!({"chaveVenda":"outra","origemTrabalhoId":o}),
        resumo_esperado: Some(resumo_de(&a, &c.id)),
        ..Default::default()
    };
    recuperacao::guardar(&a.conn, &a.dispositivo, &ana, e).unwrap();
    assert_eq!(
        contar(
            &a,
            "SELECT count(*) FROM trabalho WHERE
 json_extract(estado_anterior_json,'$.chaveOrcamento')='orc-copia'
 AND json_extract(estado_json,'$.chaveOrcamento') IS NULL"
        ),
        1
    );
    use rustinho_nucleo::operacoes;
    let op = operacoes::identificar("orcamento_salvar", "orc-copia", &ana, &json!({}));
    operacoes::marcar(&a.conn, &op, &json!({"id":"orc-historico"})).unwrap();
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 1);
    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);
    assert!(
        a.conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM trabalho_conclusao
                   WHERE trabalho_id=?1 AND id LIKE 'copia-%')",
                [&o],
                |r| r.get::<_, bool>(0)
            )
            .unwrap(),
        "R15_anterior"
    );

    assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &c.id, "", "").unwrap());
    trocar(&mut a, &mut b);
    let mut d = pedido_r15(&peca);
    d["trabalhoId"] = json!(o);
    d["resumoEsperado"] = json!(resumo_de(&b, &o));
    d["conferido"] = json!(true);
    let r = chamar_documento(&mut b, &ana, "renovada", "venda_concluir", false, d);
    if r.is_ok() {
        conferir_uma_venda(&b, &peca);
    }
    assert!(r.is_err(), "R15_anterior");
    assert!(r.unwrap_err().to_string().contains("já foi concluído"));
    assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 0);
    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho_conclusao WHERE trabalho_id<>'' AND id LIKE 'copia-%'"), 1);
}

#[test]
fn r15_orcsemid() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");

    let c = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "venda".into(),
            chave_operacao: "outra".into(),
            estado: json!({"origemTrabalhoId":o,"chaveVenda":"outra","chaveOrcamento":"orc-copia"}),
            ..Default::default()
        },
    )
    .unwrap();

    concluir_documento(&mut a, &ana, &c.id, &peca, "outra", "venda_concluir", false).unwrap();
    let mut d = pedido_r15(&peca);
    d["pagamentos"] = json!([]);
    d["trabalhoId"] = json!("");
    let r = chamar_documento(&mut a, &ana, "original-orc", "orcamento_salvar", false, d);
    if r.is_ok() {
        assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 2);
    }
    assert!(r.is_err(), "R15_orcsemid");
    assert!(r.unwrap_err().to_string().contains("já foi concluído"));
    assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 1);
    conferir_uma_venda(&a, &peca);
}

#[test]
fn r15_intermediaria() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");

    let c = guardar_venda(&a, &ana, &peca, "meio");
    let meio = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            id: c.clone(),
            tipo: "venda".into(),
            chave_operacao: "meio".into(),
            estado: json!({"origemTrabalhoId":o,"chaveVenda":"meio"}),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!meio.exige_conferencia && meio.id == c && !c.starts_with("versao:"));
    assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &c, "", "").unwrap());
    a.conn.execute("UPDATE trabalho SET exige_conferencia=1 WHERE id=?1", [&o]).unwrap();

    let nova = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "venda".into(),
            chave_operacao: "nova".into(),
            estado: json!({"origemTrabalhoId":c,"chaveVenda":"nova"}),
            ..Default::default()
        },
    )
    .unwrap();
    for cmd in ["venda_concluir", "orcamento_salvar"] {
        let r = concluir_documento(&mut a, &ana, &nova.id, &peca, "nova", cmd, false);
        if r.is_ok() {
            assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 1);
        }
        assert!(r.is_err() && nova.exige_conferencia, "R15_intermediaria");
        assert!(r.unwrap_err().to_string().contains("Confira em Trocas"));
    }
    assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 0);
    assert_eq!(rustinho_nucleo::estoque::saldo(&a.conn, &peca).unwrap(), 5000);
}

#[test]
fn r15_ponte() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            titulo: "Outra versão · Recebimento".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela], "nota": "cópia" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    assert!(!copia.starts_with("versao:"));
    let salvo = json!({"clienteId":cliente,"marcadas":[parcela],"origemTrabalhoId":original}).to_string();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_json=?1,resumo_sha256=?2 WHERE id=?3",
            rusqlite::params![salvo, sha256_de(&salvo), copia],
        )
        .unwrap();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_anterior_json=estado_json,
        resumo_anterior_sha256=resumo_sha256, estado_json='{}',resumo_sha256=?1 WHERE id=?2",
            rusqlite::params![sha256_de("{}"), copia],
        )
        .unwrap();
    trocar(&mut a, &mut b);

    let ponte = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada { tipo: "receber".into(), estado: json!({"clienteId":cliente}), ..Default::default() },
    )
    .unwrap()
    .id;
    recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            id: ponte.clone(),
            tipo: "receber".into(),
            estado: json!({"origemTrabalhoId":copia,"clienteId":cliente}),
            ..Default::default()
        },
    )
    .unwrap();
    let d = json!({"trabalhoId":copia,"resumoEsperado":resumo_de(&a,&copia),
 "clienteId":cliente,"contas":[parcela],"valor":"30","forma":"dinheiro"});
    chamar_recebimento(&mut a, &ana, "primeira", d).unwrap();
    assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &copia, "", "").unwrap());
    trocar(&mut a, &mut b);

    let r = recuperacao::guardar(
        &b.conn,
        &b.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            estado: json!({"origemTrabalhoId":ponte,"clienteId":cliente}),
            ..Default::default()
        },
    );
    if let Ok(n) = &r {
        let d = json!({"trabalhoId":n.id,"resumoEsperado":n.resumo_sha256,"clienteId":cliente,
 "contas":[parcela],"valor":"30","forma":"dinheiro"});
        chamar_recebimento(&mut b, &ana, "segunda", d).unwrap();
        assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 6000);
    }
    assert!(r.is_err(), "R15_ponte");
    assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 3000);
}

#[test]
fn r15_direta() {
    use rustinho_nucleo::caixa;

    let (mut a, mut b, ana, _) = loja();
    let (cliente, parcela) = cliente_com_parcela(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa B", "0").unwrap();

    let original = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela] }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let copia = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            tipo: "receber".into(),
            alvo_id: cliente.clone(),
            titulo: "Outra versão · Recebimento".into(),
            estado: json!({ "clienteId": cliente, "marcadas": [parcela], "nota": "cópia" }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    assert!(!copia.starts_with("versao:"));
    let salvo = json!({"clienteId":cliente,"marcadas":[parcela],"origemTrabalhoId":original}).to_string();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_json=?1,resumo_sha256=?2 WHERE id=?3",
            rusqlite::params![salvo, sha256_de(&salvo), copia],
        )
        .unwrap();
    a.conn
        .execute(
            "UPDATE trabalho SET estado_anterior_json=estado_json,
        resumo_anterior_sha256=resumo_sha256, estado_json='{}',resumo_sha256=?1 WHERE id=?2",
            rusqlite::params![sha256_de("{}"), copia],
        )
        .unwrap();
    trocar(&mut a, &mut b);

    let ponte = recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada { tipo: "receber".into(), estado: json!({"clienteId":cliente}), ..Default::default() },
    )
    .unwrap()
    .id;
    recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        &ana,
        GuardarEntrada {
            id: ponte.clone(),
            tipo: "receber".into(),
            estado: json!({"origemTrabalhoId":copia,"clienteId":cliente}),
            ..Default::default()
        },
    )
    .unwrap();
    let d = json!({"trabalhoId":copia,"resumoEsperado":resumo_de(&a,&copia),
 "clienteId":cliente,"contas":[parcela],"valor":"30","forma":"dinheiro"});
    chamar_recebimento(&mut a, &ana, "primeira", d).unwrap();
    assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &ana, &copia, "", "").unwrap());
    trocar(&mut a, &mut b);

    let d = json!({"trabalhoId":ponte,"resumoEsperado":resumo_de(&b,&ponte),"clienteId":cliente,
 "contas":[parcela],"valor":"30","forma":"dinheiro"});
    let r = chamar_recebimento(&mut b, &ana, "segunda", d);
    if r.is_ok() {
        assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 6000);
    }
    assert!(r.is_err(), "R15_direta");
    assert_eq!(r.unwrap_err().nome_do_campo(), Some("trabalhoId"));
    assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 3000);
}

#[test]
fn r15_orccomp() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, ana, _) = loja();
    let peca = peca_para_venda(&a, &ana);
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &ana, "Caixa 2", "0").unwrap();
    let o = guardar_venda(&a, &ana, &peca, "original");

    trocar(&mut a, &mut b);
    let mut d = pedido_r15(&peca);
    d["pagamentos"] = json!([]);
    d["trabalhoId"] = json!("");
    let r = chamar_documento(&mut b, &ana, "original-orc", "orcamento_salvar", false, d.clone());
    if r.is_ok() {
        assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 1);
    }
    assert!(r.is_err(), "R15_orccomp");
    assert_eq!(r.unwrap_err().nome_do_campo(), Some("resumoEsperado"));
    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho_conclusao"), 0);
    d["trabalhoId"] = json!(o);
    d["resumoEsperado"] = json!(resumo_de(&b, &o));
    chamar_documento(&mut b, &ana, "original-orc", "orcamento_salvar", false, d).unwrap();
    assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 1);
}

// Banco anterior à publicação automática, com o efeito e a operação local.
fn venda_historica(a: &mut Banco, u: &str, p: &str) {
    use rustinho_nucleo::{operacoes, vendas};
    let dados = pedido_r15(p);
    let op = operacoes::identificar("venda_concluir", "original", u, &dados);
    let tx = a.conn.transaction().unwrap();
    let id = vendas::concluir(&tx, &a.dispositivo, u, &serde_json::from_value(dados).unwrap()).unwrap();
    operacoes::marcar(&tx, &op, &json!(vendas::ficha(&tx, &id).unwrap())).unwrap();
    tx.commit().unwrap();
}

fn marca_r45(b: &Banco, u: &str, cmd: &str, k: &str, doc: &str, origem: &str) {
    let op = rustinho_nucleo::operacoes::identificar(cmd, k, u, &json!({}));
    let n: i64 = b
        .conn
        .query_row(
            "SELECT count(*) FROM trabalho_conclusao WHERE operacao_hex=lower(hex(?1))
        AND documento_id=?2 AND trabalho_id=?3 AND json_extract(resultado,'$.id')=?2",
            rusqlite::params![&op.chave[..], doc, origem],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
    assert_eq!(contar(b, "SELECT count(DISTINCT documento_id) FROM trabalho_conclusao"), 1);
    assert_eq!(contar(b, "SELECT count(*) FROM trabalho_conclusao WHERE documento_id=''"), 0);
    assert_eq!(contar(b, "SELECT count(*) FROM sync_conflito WHERE tipo='trabalho_conclusao'"), 0);
    assert_eq!(contar(b, "SELECT count(*) FROM operacao_feita"), 0);
}

fn antiga16(cmd: &str, marca: &str) {
    use rustinho_nucleo::caixa;
    {
        let (mut a, mut b, u, _) = loja();
        let p = peca_para_venda(&a, &u);
        caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa A", "0").unwrap();
        trocar(&mut a, &mut b);
        caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa B", "0").unwrap();

        let mut d = pedido_r15(&p);
        if cmd == "orcamento_salvar" {
            d["pagamentos"] = json!([]);
        }
        assert!(d.get("trabalhoId").is_none());

        let v = chamar_documento(&mut a, &u, "k", cmd, false, d.clone()).unwrap();
        trocar(&mut a, &mut b);

        assert_eq!(contar(&b, "SELECT count(*) FROM trabalho"), 0);
        assert_eq!(contar(&b, "SELECT count(*) FROM operacao_feita"), 0);

        let r = chamar_documento(&mut b, &u, "k", cmd, false, d.clone());
        if r.is_ok() {
            assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 2);
        }

        assert!(r.is_err(), "{marca}");
        assert!(r.unwrap_err().to_string().contains("já foi concluído"));

        marca_r45(&b, &u, cmd, "k", v["id"].as_str().unwrap(), "");
        efeito_r45(&b, &p, cmd);

        // Uma operação legítima, com outra chave, continua possível.
        chamar_documento(&mut b, &u, "nova", cmd, false, d).unwrap();
        assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 2);
    }
}

#[test]
fn r15_baixaantiga() {
    use rustinho_nucleo::caixa;
    let (mut a, mut b, u, _) = loja();
    let (c, p) = cliente_com_parcela(&a, &u);
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa B", "0").unwrap();

    let mut d = json!({"clienteId":c,"contas":[p],"valor":"30","forma":"dinheiro"});
    assert!(d.get("trabalhoId").is_none());

    let v = chamar_recebimento(&mut a, &u, "k", d.clone()).unwrap();
    trocar(&mut a, &mut b);

    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho"), 0);
    assert_eq!(contar(&b, "SELECT count(*) FROM operacao_feita"), 0);

    let r = chamar_recebimento(&mut b, &u, "k", d.clone());
    if r.is_ok() {
        assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 6000);
    }

    assert!(r.is_err(), "R15_baixaantiga");
    assert!(r.unwrap_err().to_string().contains("já foi concluído"));

    marca_r45(&b, &u, "receber_baixar", "k", v["id"].as_str().unwrap(), "");
    assert_eq!(contar(&b, "SELECT count(*) FROM recebimento"), 1);
    assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 3000);

    d["valor"] = json!("10");
    chamar_recebimento(&mut b, &u, "nova", d).unwrap();
    assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 4000);
}

fn efeito_r45(b: &Banco, p: &str, cmd: &str) {
    assert_eq!(contar(b, "SELECT count(*) FROM venda"), 1);
    if cmd == "venda_concluir" {
        conferir_uma_venda(b, p);
    } else {
        assert_eq!(contar(b, "SELECT count(*) FROM venda WHERE tipo='orcamento'"), 1);
        assert_eq!(contar(b, "SELECT count(*) FROM venda_pagamento"), 0);
        assert_eq!(contar(b, "SELECT count(*) FROM estoque_movimento WHERE tipo='venda'"), 0);
        assert_eq!(rustinho_nucleo::estoque::saldo(&b.conn, p).unwrap(), 5000);
    }
}

fn retirada_r45(primeiro: &str, copia: bool, cmd: &str, k: &str, marca: &str) {
    use rustinho_nucleo::caixa;

    // Cobre o mesmo comando com chave renovada, o comando complementar,
    // o carrinho original e a conclusão de uma cópia.
    {
        {
            let (mut a, mut b, u, _) = loja();
            let p = peca_para_venda(&a, &u);
            caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa A", "0").unwrap();
            trocar(&mut a, &mut b);
            caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa B", "0").unwrap();

            let o = guardar_venda(&a, &u, &p, "base");

            let id = if copia {
                recuperacao::guardar(
                    &a.conn,
                    &a.dispositivo,
                    &u,
                    GuardarEntrada {
                        tipo: "venda".into(),
                        chave_operacao: "copia".into(),
                        estado: json!({
                            "origemTrabalhoId":o,
                            "chaveVenda":"copia",
                            "chaveOrcamento":"copia-orc"
                        }),
                        ..Default::default()
                    },
                )
                .unwrap()
                .id
            } else {
                o.clone()
            };

            let primeira = if primeiro == cmd || copia {
                "renovada"
            } else if primeiro == "venda_concluir" {
                "base"
            } else {
                "base-orc"
            };

            let v = concluir_documento(&mut a, &u, &id, &p, primeira, primeiro, false).unwrap();

            assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &u, &id, "", "").unwrap());

            if copia {
                assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &u, &o, "", "").unwrap());
            }

            // B recebe a conclusão depois da retirada e da compactação.
            sync::compactar(&a.conn).unwrap();
            trocar(&mut a, &mut b);

            assert_eq!(contar(&b, "SELECT count(*) FROM trabalho"), 0);
            assert_eq!(contar(&b, "SELECT count(*) FROM operacao_feita"), 0);
            efeito_r45(&b, &p, primeiro);

            let mut d = pedido_r15(&p);
            d["trabalhoId"] = json!("");
            if cmd == "orcamento_salvar" {
                d["pagamentos"] = json!([]);
            }

            let n = contar(&b, "SELECT count(*) FROM trabalho_conclusao");

            let r = chamar_documento(&mut b, &u, k, cmd, false, d.clone());

            if r.is_ok() {
                assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 2);
            }

            assert!(r.is_err(), "{marca}");
            assert!(r.unwrap_err().to_string().contains("já foi concluído"));

            assert_eq!(contar(&b, "SELECT count(*) FROM trabalho_conclusao"), n);
            efeito_r45(&b, &p, primeiro);

            let doc = v["id"].as_str().unwrap();
            marca_r45(&b, &u, cmd, k, doc, &o);
            marca_r45(&b, &u, primeiro, primeira, doc, &o);

            // A trava não deve bloquear um carrinho realmente novo.
            chamar_documento(&mut b, &u, "nova", cmd, false, d).unwrap();
            assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 2);
        }
    }
}

#[test]
fn r15_vendaantiga() {
    antiga16("venda_concluir", "R15_vendaantiga");
}

#[test]
fn r15_retvenda() {
    retirada_r45("venda_concluir", false, "venda_concluir", "base", "R15_retvenda");
}

#[test]
fn r15_retvenda_v_true() {
    retirada_r45("venda_concluir", true, "venda_concluir", "base", "R15_retvenda_v_true");
}

#[test]
fn r15_retvenda_o_false() {
    retirada_r45("orcamento_salvar", false, "venda_concluir", "base", "R15_retvenda_o_false");
}

#[test]
fn r15_retvenda_o_true() {
    retirada_r45("orcamento_salvar", true, "venda_concluir", "base", "R15_retvenda_o_true");
}

#[test]
fn r15_orcantiga() {
    antiga16("orcamento_salvar", "R15_orcantiga");
}

#[test]
fn r15_retorc() {
    retirada_r45("venda_concluir", false, "orcamento_salvar", "base-orc", "R15_retorc");
}

#[test]
fn r15_retorc_v_true() {
    retirada_r45("venda_concluir", true, "orcamento_salvar", "base-orc", "R15_retorc_v_true");
}

#[test]
fn r15_retorc_o_false() {
    retirada_r45("orcamento_salvar", false, "orcamento_salvar", "base-orc", "R15_retorc_o_false");
}

#[test]
fn r15_retorc_o_true() {
    retirada_r45("orcamento_salvar", true, "orcamento_salvar", "base-orc", "R15_retorc_o_true");
}

use rustinho_nucleo::{caixa, operacoes, receber};
use serde_json::Value;

fn par16() -> (Banco, Banco, String, String) {
    let (mut a, mut b, u, _) = loja();
    let p = peca_para_venda(&a, &u);

    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa A", "0").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa B", "0").unwrap();

    (a, b, u, p)
}

fn copia16(a: &Banco, u: &str, o: &str, k: &str) -> String {
    recuperacao::guardar(
        &a.conn,
        &a.dispositivo,
        u,
        GuardarEntrada {
            tipo: "venda".into(),
            chave_operacao: k.into(),
            estado: json!({
                "origemTrabalhoId":o,
                "chaveVenda":k,
                "chaveOrcamento":format!("{k}-orc")
            }),
            ..Default::default()
        },
    )
    .unwrap()
    .id
}

fn recusa16(r: rustinho_nucleo::erro::Resultado<Value>, m: &str) {
    assert!(r.is_err(), "{m}");
    let e = r.unwrap_err();
    assert!(e.to_string().contains("já foi concluído"), "{e}");
}

fn dados16(p: &str, id: &str, cmd: &str) -> Value {
    let mut d = pedido_r15(p);
    d["trabalhoId"] = json!(id);
    d["conferido"] = json!(true);

    if cmd == "orcamento_salvar" {
        d["pagamentos"] = json!([]);
    }

    d
}

#[test]
fn r15_copia_com_venda_historica_na_raiz() {
    let (mut a, mut b, u, p) = par16();

    let o = guardar_venda(&b, &u, &p, "original");
    let c = copia16(&b, &u, &o, "nova");

    venda_historica(&mut a, &u, &p);

    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 1);

    trocar(&mut a, &mut b);

    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho_conclusao WHERE trabalho_id=''"), 1);

    let mut d = dados16(&p, &c, "venda_concluir");
    d["resumoEsperado"] = json!(resumo_de(&b, &c));

    let r = chamar_documento(&mut b, &u, "nova", "venda_concluir", false, d);

    if r.is_ok() {
        assert_eq!(contar(&b, "SELECT count(*) FROM venda_pagamento"), 2);
    }

    recusa16(r, "R15_copia_com_venda_historica_na_raiz");

    conferir_uma_venda(&b, &p);

    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho_conclusao"), 1);
}

fn raiz16(comp: bool, inversa: bool, primeiro: &str, segundo: &str, m: &str) {
    let (mut a, mut b, u, p) = par16();

    let o = guardar_venda(&a, &u, &p, "orig");
    let x = copia16(&a, &u, &o, "x");
    let y = copia16(&a, &u, &o, "y");

    let (sai, fica, k) = if inversa { (&x, &o, "x") } else { (&o, &x, "orig") };

    // Há duas cópias independentes. A segunda também sai
    // antes da conclusão da versão que permanecerá.
    for id in [sai, &y] {
        assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &u, id, "", "").unwrap());
    }

    if comp {
        sync::compactar(&a.conn).unwrap();

        assert_eq!(versoes_com_conteudo(&a, sai), 0);
        assert_eq!(versoes_com_conteudo(&a, &y), 0);
    }

    let mut d = dados16(&p, fica, primeiro);
    d["resumoEsperado"] = json!(resumo_de(&a, fica));

    let feito = chamar_documento(&mut a, &u, "renovada", primeiro, false, d).unwrap();

    assert!(recuperacao::concluir_meu(&a.conn, &a.dispositivo, &u, fica, "", "").unwrap());

    sync::compactar(&a.conn).unwrap();
    trocar(&mut a, &mut b);

    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho"), 0);

    efeito_r45(&b, &p, primeiro);

    for base in [k, "y"] {
        let chave = if segundo == "venda_concluir" { base.into() } else { format!("{base}-orc") };

        let r = chamar_documento(&mut b, &u, &chave, segundo, false, dados16(&p, "", segundo));

        if r.is_ok() {
            assert_eq!(contar(&b, "SELECT count(*) FROM venda"), 2);
        }

        recusa16(r, m);

        marca_r45(&b, &u, segundo, &chave, feito["id"].as_str().unwrap(), &o);

        efeito_r45(&b, &p, primeiro);
    }
}

fn outro16(b: &mut Banco, u: &str, cmd: &str, d: Value) -> rustinho_nucleo::erro::Resultado<Value> {
    use rustinho_nucleo::{despacho::Pedido, devolucoes};

    let f = match cmd {
        "caixa_fechar" => caixa::COMANDOS.iter().find(|c| c.nome == cmd).unwrap().funcao,
        "devolucao_gravar" => devolucoes::COMANDOS.iter().find(|c| c.nome == cmd).unwrap().funcao,
        _ => receber::COMANDOS.iter().find(|c| c.nome == cmd).unwrap().funcao,
    };

    let mut acesso = AcessoVenda;
    let op = operacoes::identificar(cmd, "k", u, &d);

    let mut p = Pedido::novo(&mut b.conn, &b.dispositivo, u, true, false, None, &mut acesso).com_operacao(Some(op));

    f(&mut p, d)
}

fn sem16(dev: bool, vazio: bool, m: &str) {
    let (mut a, mut b, u, p) = par16();

    let (cmd, mut d) = if dev {
        let mut venda = dados16(&p, "", "venda_concluir");
        venda["itens"][0]["quantidade"] = json!("3");
        venda["pagamentos"][0]["valor"] = json!("90");

        let v = chamar_documento(&mut a, &u, "v", "venda_concluir", false, venda).unwrap();

        let it = rustinho_nucleo::devolucoes::da_venda(&a.conn, v["id"].as_str().unwrap()).unwrap();

        (
            "devolucao_gravar",
            json!({
                "vendaId":v["id"],
                "itens":[{
                    "vendaItemId":it.itens[0].venda_item_id,
                    "quantidade":"1",
                    "defeito":false
                }],
                "destino":"vale",
                "resto":"",
                "motivo":"Peça errada"
            }),
        )
    } else {
        ("caixa_fechar", json!({"valor":"0"}))
    };

    if vazio {
        d["trabalhoId"] = json!("");
    }

    let v = outro16(&mut a, &u, cmd, d.clone()).unwrap();

    trocar(&mut a, &mut b);

    assert_eq!(contar(&b, "SELECT count(*) FROM trabalho"), 0);
    assert_eq!(contar(&b, "SELECT count(*) FROM operacao_feita"), 0);

    let r = outro16(&mut b, &u, cmd, d);

    if r.is_ok() {
        assert_eq!(
            contar(
                &b,
                if dev {
                    "SELECT count(*) FROM vale"
                } else {
                    "SELECT count(*) FROM caixa_sessao WHERE fechado_em IS NOT NULL"
                }
            ),
            2
        );
    }

    recusa16(r, m);
    trocar(&mut a, &mut b);

    for banco in [&a, &b] {
        if dev {
            assert!(v["valeId"].is_string());

            assert_eq!(contar(banco, "SELECT count(*) FROM devolucao"), 1);
            assert_eq!(contar(banco, "SELECT count(*) FROM devolucao_item"), 1);

            assert_eq!(contar(banco, "SELECT sum(quantidade) FROM devolucao_item"), 1000);

            assert_eq!(contar(banco, "SELECT count(*) FROM vale"), 1);
            assert_eq!(contar(banco, "SELECT sum(valor) FROM vale"), 3000);

            assert_eq!(rustinho_nucleo::estoque::saldo(&banco.conn, &p).unwrap(), 3000);
        } else {
            assert_eq!(contar(banco, "SELECT count(*) FROM caixa_sessao WHERE fechado_em IS NOT NULL"), 1);

            assert_eq!(
                banco
                    .conn
                    .query_row("SELECT dispositivo FROM caixa_sessao WHERE fechado_em IS NULL", [], |r| r
                        .get::<_, String>(0))
                    .unwrap(),
                b.dispositivo
            );
        }

        assert_eq!(
            banco
                .conn
                .query_row(
                    "SELECT count(*) FROM trabalho_conclusao
                  WHERE comando=?1 AND trabalho_id=''",
                    [cmd],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            1
        );
    }
}

#[test]
fn r15_raiz_compactada_antes_da_copia() {
    raiz16(true, false, "venda_concluir", "venda_concluir", "R15_raiz_compactada_antes_da_copia");
}

#[test]
fn r15_raiz_compactada_antes_da_copia_false_vo() {
    raiz16(true, false, "venda_concluir", "orcamento_salvar", "R15_raiz_compactada_antes_da_copia_false_vo");
}

#[test]
fn r15_raiz_compactada_antes_da_copia_false_ov() {
    raiz16(true, false, "orcamento_salvar", "venda_concluir", "R15_raiz_compactada_antes_da_copia_false_ov");
}

#[test]
fn r15_raiz_compactada_antes_da_copia_false_oo() {
    raiz16(true, false, "orcamento_salvar", "orcamento_salvar", "R15_raiz_compactada_antes_da_copia_false_oo");
}

#[test]
fn r15_raiz_compactada_antes_da_copia_true_vv() {
    raiz16(true, true, "venda_concluir", "venda_concluir", "R15_raiz_compactada_antes_da_copia_true_vv");
}

#[test]
fn r15_raiz_compactada_antes_da_copia_true_vo() {
    raiz16(true, true, "venda_concluir", "orcamento_salvar", "R15_raiz_compactada_antes_da_copia_true_vo");
}

#[test]
fn r15_raiz_compactada_antes_da_copia_true_ov() {
    raiz16(true, true, "orcamento_salvar", "venda_concluir", "R15_raiz_compactada_antes_da_copia_true_ov");
}

#[test]
fn r15_raiz_compactada_antes_da_copia_true_oo() {
    raiz16(true, true, "orcamento_salvar", "orcamento_salvar", "R15_raiz_compactada_antes_da_copia_true_oo");
}

#[test]
fn r15_raiz_retirada_antes_da_copia() {
    raiz16(false, false, "venda_concluir", "venda_concluir", "R15_raiz_retirada_antes_da_copia");
}

#[test]
fn r15_raiz_retirada_antes_da_copia_false_vo() {
    raiz16(false, false, "venda_concluir", "orcamento_salvar", "R15_raiz_retirada_antes_da_copia_false_vo");
}

#[test]
fn r15_raiz_retirada_antes_da_copia_false_ov() {
    raiz16(false, false, "orcamento_salvar", "venda_concluir", "R15_raiz_retirada_antes_da_copia_false_ov");
}

#[test]
fn r15_raiz_retirada_antes_da_copia_false_oo() {
    raiz16(false, false, "orcamento_salvar", "orcamento_salvar", "R15_raiz_retirada_antes_da_copia_false_oo");
}

#[test]
fn r15_raiz_retirada_antes_da_copia_true_vv() {
    raiz16(false, true, "venda_concluir", "venda_concluir", "R15_raiz_retirada_antes_da_copia_true_vv");
}

#[test]
fn r15_raiz_retirada_antes_da_copia_true_vo() {
    raiz16(false, true, "venda_concluir", "orcamento_salvar", "R15_raiz_retirada_antes_da_copia_true_vo");
}

#[test]
fn r15_raiz_retirada_antes_da_copia_true_ov() {
    raiz16(false, true, "orcamento_salvar", "venda_concluir", "R15_raiz_retirada_antes_da_copia_true_ov");
}

#[test]
fn r15_raiz_retirada_antes_da_copia_true_oo() {
    raiz16(false, true, "orcamento_salvar", "orcamento_salvar", "R15_raiz_retirada_antes_da_copia_true_oo");
}

#[test]
fn r15_devolucao_antiga_sem_trabalho_vazio() {
    sem16(true, true, "R15_devolucao_antiga_sem_trabalho_vazio");
}

#[test]
fn r15_devolucao_antiga_sem_trabalho() {
    sem16(true, false, "R15_devolucao_antiga_sem_trabalho");
}

#[test]
fn r15_fechamento_antigo_sem_trabalho_vazio() {
    sem16(false, true, "R15_fechamento_antigo_sem_trabalho_vazio");
}

#[test]
fn r15_fechamento_antigo_sem_trabalho() {
    sem16(false, false, "R15_fechamento_antigo_sem_trabalho");
}

fn historica16(divida: bool, m: &str) {
    let (mut a, mut b, u, _) = par16();
    let (c, p) = cliente_com_parcela(&a, &u);

    let (cmd, d) = if divida {
        (
            "receber_lancar",
            json!({
                "clienteId":c,
                "descricao":"Histórica",
                "parcelas":1,
                "valor":"30"
            }),
        )
    } else {
        (
            "receber_baixar",
            json!({
                "clienteId":c,
                "contas":[p],
                "valor":"30",
                "forma":"dinheiro"
            }),
        )
    };

    let op = operacoes::identificar(cmd, "k", &u, &d);

    // Banco antigo. Grava o efeito e a operação local sem atravessar
    // a publicação nova que está sendo testada.
    let tx = a.conn.transaction().unwrap();

    let res = if divida {
        receber::lancar(&tx, &a.dispositivo, &u, &serde_json::from_value(d.clone()).unwrap()).unwrap();

        Value::Null
    } else {
        let id = receber::receber(&tx, &a.dispositivo, &u, &serde_json::from_value(d.clone()).unwrap()).unwrap();

        json!(receber::recibo(&tx, &id).unwrap())
    };

    operacoes::marcar(&tx, &op, &res).unwrap();

    tx.execute("UPDATE operacao_feita SET feita_em='2020-01-01',entregue=1", []).unwrap();

    tx.commit().unwrap();

    let n = operacoes::reconciliar_antigas(&a.conn).unwrap();

    assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);
    assert_eq!(operacoes::limpar_antigas(&a.conn, 30).unwrap(), 1);

    trocar(&mut a, &mut b);

    assert_eq!(contar(&b, "SELECT count(*) FROM operacao_feita"), 0);

    let r = outro16(&mut b, &u, cmd, d);

    let saldo = "SELECT sum(valor-pago) FROM conta_receber_saldo";

    if r.is_ok() {
        assert_eq!(contar(&b, saldo), if divida { 16000 } else { 4000 });
    }

    recusa16(r, m);

    assert_eq!(n, 1);
    assert_eq!(contar(&b, saldo), if divida { 13000 } else { 7000 });

    if divida {
        assert_eq!(
            contar(
                &b,
                "SELECT count(*) FROM trabalho_conclusao
                        WHERE resultado='null' AND documento_id=''"
            ),
            1
        );

        assert_eq!(
            contar(
                &b,
                "SELECT count(*) FROM conta_receber
                        WHERE descricao='Histórica'"
            ),
            1
        );
    } else {
        marca_r45(&b, &u, cmd, "k", res["id"].as_str().unwrap(), "");

        assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 3000);
    }
}

#[test]
fn r15_baixa_historica_sem_rascunho() {
    historica16(false, "R15_baixa_historica_sem_rascunho")
}

#[test]
fn r15_divida_historica_sem_rascunho() {
    historica16(true, "R15_divida_historica_sem_rascunho")
}

#[test]
fn r15_primeiro_lote_do_recebimento_grande() {
    let (mut a, mut b, u, _) = par16();

    let mut f = rustinho_nucleo::pessoas::ficha_nova(&a.conn, "cliente").unwrap();

    f.nome = "Cliente do lote".into();

    let c = rustinho_nucleo::pessoas::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();

    // Vinte lançamentos de vinte parcelas respeitam o limite público
    // de parcelas por lançamento e produzem 400 parcelas de R$ 1.
    for i in 0..20 {
        receber::lancar(
            &a.conn,
            &a.dispositivo,
            &u,
            &receber::LancamentoEntrada {
                cliente_id: c.clone(),
                descricao: format!("Lote {i}"),
                valor: "20".into(),
                parcelas: 20,
                ..Default::default()
            },
        )
        .unwrap();
    }

    trocar(&mut a, &mut b);

    let saldo = "SELECT sum(valor-pago) FROM conta_receber_saldo";

    assert_eq!(contar(&b, saldo), 40000);

    let desde = contar(&a, "SELECT max(seq) FROM alteracao");

    let d = json!({
        "clienteId":c,
        "contas":[],
        "valor":"200",
        "forma":"dinheiro",
        "trabalhoId":""
    });

    let v = chamar_recebimento(&mut a, &u, "grande", d.clone()).unwrap();

    sync::compactar(&a.conn).unwrap();

    let (l, mais) = sync::alteracoes_desde(&a.conn, desde, 200).unwrap();

    assert!(mais && l.len() == 200);

    sync::aplicar(&mut b.conn, &l).unwrap();

    assert_eq!(contar(&b, "SELECT count(*) FROM recebimento"), 1);

    let n = contar(&b, "SELECT count(*) FROM recebimento_parcela");

    assert!(n > 0 && n < 200);
    assert_eq!(contar(&b, saldo), 40000 - n * 100);

    // O pedido segue válido pelo saldo intermediário.
    // Só a identidade publicada antes dos efeitos deve impedi-lo.
    let r = chamar_recebimento(&mut b, &u, "grande", d);

    if r.is_ok() {
        assert_eq!(contar(&b, "SELECT sum(valor) FROM recebimento"), 40000);
    }

    recusa16(r, "R15_primeiro_lote_do_recebimento_grande");

    assert_eq!(l[0].tabela, "trabalho_conclusao");

    assert_eq!(
        contar(
            &b,
            "SELECT count(*) FROM trabalho_conclusao
                    WHERE documento_id='' AND resultado='null'"
        ),
        1
    );

    assert_eq!(contar(&b, saldo), 40000 - n * 100);

    trocar(&mut a, &mut b);

    marca_r45(&b, &u, "receber_baixar", "grande", v["id"].as_str().unwrap(), "");

    for b in [&a, &b] {
        assert_eq!(contar(b, saldo), 20000);
        assert_eq!(contar(b, "SELECT count(*) FROM recebimento"), 1);
        assert_eq!(contar(b, "SELECT count(*) FROM recebimento_parcela"), 200);
    }
}

#[test]
fn r15_atomica_produto_salvar() {
    let (mut a, mut b, u, _) = loja();

    let op = operacoes::identificar("produto_salvar", "k", &u, &json!({}));

    let t = a.conn.transaction().unwrap();

    rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"id":"doc"})).unwrap();

    t.commit().unwrap();

    trocar(&mut a, &mut b);

    let t = b.conn.transaction().unwrap();

    let r = rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"id":"novo"}));

    recusa16(r.map(|_| Value::Null), "R15_atomica_produto_salvar");

    t.rollback().unwrap();

    marca_r45(&b, &u, "produto_salvar", "k", "doc", "");

    if "produto_salvar" == "compra_lancar" {
        let op = operacoes::identificar("compra_importar", "lote", &u, &json!({}));

        let t = a.conn.transaction().unwrap();

        rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"compras":[]})).unwrap();

        t.commit().unwrap();

        assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);

        assert_eq!(
            contar(
                &a,
                "SELECT count(*) FROM trabalho_conclusao
                            WHERE comando='compra_importar'"
            ),
            0
        );
    }
}

#[test]
fn r15_atomica_pessoa_salvar() {
    let (mut a, mut b, u, _) = loja();

    let op = operacoes::identificar("pessoa_salvar", "k", &u, &json!({}));

    let t = a.conn.transaction().unwrap();

    rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"id":"doc"})).unwrap();

    t.commit().unwrap();

    trocar(&mut a, &mut b);

    let t = b.conn.transaction().unwrap();

    let r = rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"id":"novo"}));

    recusa16(r.map(|_| Value::Null), "R15_atomica_pessoa_salvar");

    t.rollback().unwrap();

    marca_r45(&b, &u, "pessoa_salvar", "k", "doc", "");

    if "pessoa_salvar" == "compra_lancar" {
        let op = operacoes::identificar("compra_importar", "lote", &u, &json!({}));

        let t = a.conn.transaction().unwrap();

        rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"compras":[]})).unwrap();

        t.commit().unwrap();

        assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);

        assert_eq!(
            contar(
                &a,
                "SELECT count(*) FROM trabalho_conclusao
                            WHERE comando='compra_importar'"
            ),
            0
        );
    }
}

#[test]
fn r15_atomica_os_salvar() {
    let (mut a, mut b, u, _) = loja();

    let op = operacoes::identificar("os_salvar", "k", &u, &json!({}));

    let t = a.conn.transaction().unwrap();

    rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"id":"doc"})).unwrap();

    t.commit().unwrap();

    trocar(&mut a, &mut b);

    let t = b.conn.transaction().unwrap();

    let r = rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"id":"novo"}));

    recusa16(r.map(|_| Value::Null), "R15_atomica_os_salvar");

    t.rollback().unwrap();

    marca_r45(&b, &u, "os_salvar", "k", "doc", "");

    if "os_salvar" == "compra_lancar" {
        let op = operacoes::identificar("compra_importar", "lote", &u, &json!({}));

        let t = a.conn.transaction().unwrap();

        rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"compras":[]})).unwrap();

        t.commit().unwrap();

        assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);

        assert_eq!(
            contar(
                &a,
                "SELECT count(*) FROM trabalho_conclusao
                            WHERE comando='compra_importar'"
            ),
            0
        );
    }
}

#[test]
fn r15_atomica_os_rascunho_salvar() {
    let (mut a, mut b, u, _) = loja();

    let op = operacoes::identificar("os_rascunho_salvar", "k", &u, &json!({}));

    let t = a.conn.transaction().unwrap();

    rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"id":"doc"})).unwrap();

    t.commit().unwrap();

    trocar(&mut a, &mut b);

    let t = b.conn.transaction().unwrap();

    let r = rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"id":"novo"}));

    recusa16(r.map(|_| Value::Null), "R15_atomica_os_rascunho_salvar");

    t.rollback().unwrap();

    marca_r45(&b, &u, "os_rascunho_salvar", "k", "doc", "");

    if "os_rascunho_salvar" == "compra_lancar" {
        let op = operacoes::identificar("compra_importar", "lote", &u, &json!({}));

        let t = a.conn.transaction().unwrap();

        rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"compras":[]})).unwrap();

        t.commit().unwrap();

        assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);

        assert_eq!(
            contar(
                &a,
                "SELECT count(*) FROM trabalho_conclusao
                            WHERE comando='compra_importar'"
            ),
            0
        );
    }
}

#[test]
fn r15_atomica_compra_lancar() {
    let (mut a, mut b, u, _) = loja();

    let op = operacoes::identificar("compra_lancar", "k", &u, &json!({}));

    let t = a.conn.transaction().unwrap();

    rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"id":"doc"})).unwrap();

    t.commit().unwrap();

    trocar(&mut a, &mut b);

    let t = b.conn.transaction().unwrap();

    let r = rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"id":"novo"}));

    recusa16(r.map(|_| Value::Null), "R15_atomica_compra_lancar");

    t.rollback().unwrap();

    marca_r45(&b, &u, "compra_lancar", "k", "doc", "");

    if "compra_lancar" == "compra_lancar" {
        let op = operacoes::identificar("compra_importar", "lote", &u, &json!({}));

        let t = a.conn.transaction().unwrap();

        rustinho_nucleo::despacho::marcar_feita(&t, Some(&op), &json!({"compras":[]})).unwrap();

        t.commit().unwrap();

        assert_eq!(operacoes::reconciliar_antigas(&a.conn).unwrap(), 0);

        assert_eq!(
            contar(
                &a,
                "SELECT count(*) FROM trabalho_conclusao
                            WHERE comando='compra_importar'"
            ),
            0
        );
    }
}

fn gravar17(b: &mut Banco, u: &str, d: Value) -> Value {
    chamar_trabalho(b, u, "trabalho_guardar", d).unwrap()
}

fn tirar17(b: &mut Banco, u: &str, id: &str, cmd: &str) {
    let d = json!({
        "id":id,
        "motivo":"Conferi as versões",
        "resumoEsperado":resumo_de(b,id)
    });
    let v = chamar_trabalho(b, u, cmd, d).unwrap();
    assert!(v["removido"] == true || v["descartado"] == true);
}

fn vender17(b: &mut Banco, u: &str, p: &str, id: &str, k: &str) -> rustinho_nucleo::erro::Resultado<Value> {
    let mut d = dados16(p, id, "venda_concluir");
    d["conferido"] = json!(false);
    if !id.is_empty() {
        d["resumoEsperado"] = json!(resumo_de(b, id));
    }
    chamar_documento(b, u, k, "venda_concluir", false, d)
}

#[test]
fn r15_n1_retrato() {
    let (mut a, _, u, p) = par16();

    let o = guardar_venda(&a, &u, &p, "v");
    let e = json!({
        "origemTrabalhoId":o,
        "chaveVenda":"v",
        "chaveOrcamento":"orc"
    });

    let mut sujo = e.clone();
    sujo["_linhagem16"] = json!({"raiz":"injetada"});

    let h = resumo_de(&a, &o);

    let g = gravar17(
        &mut a,
        &u,
        json!({
            "id":o,
            "tipo":"venda",
            "estado":sujo,
            "resumoEsperado":h,
            "chaveOperacao":"v"
        }),
    );

    let t = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &u, &o, "", "").unwrap().unwrap();

    assert!(t.estado == e && g["resumoSha256"] == sha256_de(&e.to_string()), "R15_n1_retrato");

    let c = copia16(&a, &u, &o, "c");

    let t = recuperacao::abrir_meu(&a.conn, &a.dispositivo, &u, &c, "", "").unwrap().unwrap();

    assert!(t.estado.get("_linhagem16").is_none());
}

#[test]
fn r15_n2_irma() {
    let (mut a, mut b, u, p) = par16();

    let o = guardar_venda(&a, &u, &p, "inicial");
    let c = copia16(&a, &u, &o, "c");
    let h = resumo_de(&a, &c);

    trocar(&mut a, &mut b);

    let ho = resumo_de(&b, &o);

    gravar17(
        &mut b,
        &u,
        json!({
            "id":o,
            "tipo":"venda",
            "resumoEsperado":ho,
            "chaveOperacao":"ultima",
            "estado":{"chaveVenda":"ultima"}
        }),
    );

    tirar17(&mut b, &u, &o, "trabalho_descartar");

    sync::compactar(&b.conn).unwrap();
    trocar(&mut a, &mut b);

    assert_eq!(contar(&a, "SELECT count(*) FROM trabalho"), 1);

    let salvo = chamar_trabalho(
        &mut a,
        &u,
        "trabalho_guardar",
        json!({
            "id":c,
            "tipo":"venda",
            "resumoEsperado":h,
            "chaveOperacao":"c",
            "estado":{
                "origemTrabalhoId":o,
                "chaveVenda":"c",
                "nota":"nova"
            }
        }),
    );

    assert!(salvo.is_ok(), "R15_n2_irma");

    vender17(&mut a, &u, &p, &c, "confirmada").unwrap();

    trocar(&mut a, &mut b);

    recusa16(vender17(&mut b, &u, &p, "", "ultima"), "R15_n2_irma");

    conferir_uma_venda(&b, &p);
}

#[test]
fn r15_n3_montagem() {
    for marca in [false, true] {
        let (mut a, _, u, p) = par16();

        let o = gravar17(
            &mut a,
            &u,
            json!({
                "tipo":"venda",
                "chaveOperacao":"o",
                "exigeConferencia":marca,
                "estado":{"chaveVenda":"o"}
            }),
        );

        let id = o["id"].as_str().unwrap();

        tirar17(&mut a, &u, id, "trabalho_concluir");
        sync::compactar(&a.conn).unwrap();

        assert_eq!(versoes_com_conteudo(&a, id), 0);

        // Compatibilidade com uma tela que ainda manda a origem.
        let c = gravar17(
            &mut a,
            &u,
            json!({
                "tipo":"venda",
                "chaveOperacao":"c",
                "estado":{
                    "origemTrabalhoId":id,
                    "chaveVenda":"c"
                }
            }),
        );

        let r = vender17(&mut a, &u, &p, c["id"].as_str().unwrap(), "c");

        assert!(c["exigeConferencia"] == marca && r.is_err() == marca, "R15_n3_montagem");

        if marca {
            assert!(r.unwrap_err().to_string().contains("Confira em Trocas"));
            assert_eq!(contar(&a, "SELECT count(*) FROM venda"), 0);
        } else {
            conferir_uma_venda(&a, &p);
        }
    }

    // Caminho da nova TelaVender depois de esvaziar.
    let (mut a, _, u, p) = par16();

    let o = guardar_venda(&a, &u, &p, "antiga");
    tirar17(&mut a, &u, &o, "trabalho_concluir");
    sync::compactar(&a.conn).unwrap();

    let g = gravar17(
        &mut a,
        &u,
        json!({
            "tipo":"venda",
            "chaveOperacao":"nova",
            "estado":{
                "chaveVenda":"nova",
                "origemTrabalhoId":""
            }
        }),
    );

    assert_eq!(g["exigeConferencia"], false);

    vender17(&mut a, &u, &p, g["id"].as_str().unwrap(), "nova").unwrap();

    conferir_uma_venda(&a, &p);
}

#[test]
fn r15_n4_orfa() {
    for tardia in [false, true] {
        let (mut a, mut b, u, _) = par16();
        let (cli, p) = cliente_com_parcela(&a, &u);

        // A ausência sem prova jamais deve liberar uma operação.
        let falsa = chamar_trabalho(
            &mut a,
            &u,
            "trabalho_guardar",
            json!({
                "tipo":"receber",
                "estado":{
                    "clienteId":cli,
                    "origemTrabalhoId":"nao-existe"
                }
            }),
        );

        assert!(falsa.is_err(), "R15_n4_orfa");

        let g = gravar17(
            &mut a,
            &u,
            json!({
                "tipo":"receber",
                "alvoId":cli,
                "estado":{
                    "clienteId":cli,
                    "marcadas":[p]
                }
            }),
        );

        let o = g["id"].as_str().unwrap();

        let mut d = json!({
            "tipo":"receber",
            "alvoId":cli,
            "anotar":true,
            "estado":{
                "origemTrabalhoId":o,
                "clienteId":cli,
                "marcadas":[p],
                "nota":"outra"
            }
        });

        let c = if tardia { Value::Null } else { gravar17(&mut a, &u, d.clone()) };

        trocar(&mut a, &mut b);

        tirar17(&mut b, &u, o, "trabalho_descartar");
        sync::compactar(&b.conn).unwrap();

        trocar(&mut a, &mut b);

        if !tardia {
            d["id"] = c["id"].clone();
            d["resumoEsperado"] = c["resumoSha256"].clone();
            d["estado"]["nota"] = json!("editada");
        } else {
            // Outra estação retirou o original com a tela aberta.
            let mut velha = d.clone();
            velha["id"] = g["id"].clone();
            velha["resumoEsperado"] = g["resumoSha256"].clone();

            let e = chamar_trabalho(&mut a, &u, "trabalho_guardar", velha).unwrap_err();

            assert_eq!(e.nome_do_campo(), Some("resumoEsperado"));
        }

        let r = chamar_trabalho(&mut a, &u, "trabalho_guardar", d);

        assert!(r.is_ok(), "R15_n4_orfa");

        let c = r.unwrap();

        let pedido = json!({
            "trabalhoId":c["id"],
            "resumoEsperado":c["resumoSha256"],
            "clienteId":cli,
            "contas":[p],
            "valor":"30",
            "forma":"dinheiro"
        });

        let r = chamar_recebimento(&mut a, &u, "primeira", pedido.clone());

        assert!(r.is_ok(), "R15_n4_orfa");

        trocar(&mut a, &mut b);

        recusa16(chamar_recebimento(&mut b, &u, "segunda", pedido), "R15_n4_orfa");

        assert_eq!(contar(&b, "SELECT sum(valor-pago) FROM conta_receber_saldo"), 7000);

        assert_eq!(contar(&b, "SELECT count(*) FROM recebimento"), 1);
    }
}

#[test]
fn r15_n5_bytes() {
    let (mut a, mut b, u, p) = par16();

    let o = guardar_venda(&a, &u, &p, "v");

    let v = vender17(&mut a, &u, &p, &o, "v").unwrap();

    sync::compactar(&a.conn).unwrap();
    trocar(&mut a, &mut b);

    let minimo = json!({"id":v["id"]}).to_string();
    let esperado = v.to_string().len() + 2 * minimo.len();

    for banco in [&a, &b] {
        let n = contar(banco, "SELECT count(*) FROM trabalho_conclusao");

        let bytes = contar(banco, "SELECT sum(length(CAST(resultado AS BLOB))) FROM trabalho_conclusao");

        let enxutas: i64 = banco
            .conn
            .query_row(
                "SELECT count(*) FROM trabalho_conclusao
              WHERE id LIKE '%-chave' AND resultado=?1",
                [&minimo],
                |r| r.get(0),
            )
            .unwrap();

        println!("RESULTADO17 {n} {bytes} {esperado}");

        assert!(n == 3 && enxutas == 2 && bytes == esperado as i64, "R15_n5_bytes");

        assert_eq!(operacoes::conclusao_do_trabalho(&banco.conn, &o).unwrap().unwrap().1, v);
    }
}

#[test]
fn r15_n6_concorrente() {
    let (mut a, mut b, u, p) = par16();

    let o = guardar_venda(&a, &u, &p, "o");

    trocar(&mut a, &mut b);

    for (banco, k) in [(&mut a, "perdida"), (&mut b, "outra")] {
        let h = resumo_de(banco, &o);

        gravar17(
            banco,
            &u,
            json!({
                "id":o,
                "tipo":"venda",
                "resumoEsperado":h,
                "estado":{"chaveVenda":k},
                "chaveOperacao":k
            }),
        );
    }

    tirar17(&mut a, &u, &o, "trabalho_descartar");

    sync::compactar(&a.conn).unwrap();
    sync::compactar(&b.conn).unwrap();

    trocar(&mut a, &mut b);

    // A própria troca cria a versão concorrente.
    let c = painel(&b, &u).meus.into_iter().find(|x| x.id.starts_with("versao:")).unwrap();

    assert!(c.exige_conferencia);

    // Esta é a exceção deliberada. A cópia produzida pela troca
    // é marcada pelo núcleo e precisa da conferência humana.
    let mut d = dados16(&p, &c.id, "venda_concluir");

    d["resumoEsperado"] = json!(c.resumo_sha256);

    chamar_documento(&mut b, &u, "final", "venda_concluir", false, d).unwrap();

    trocar(&mut a, &mut b);

    recusa16(vender17(&mut a, &u, &p, "", "perdida"), "R15_n6_concorrente");

    conferir_uma_venda(&a, &p);
}

#[test]
fn r15_n7_texto() {
    let (mut a, _, u, _) = loja();

    for tipo in ["receber", "caixa", "devolucao", "compra"] {
        let g = gravar17(&mut a, &u, json!({"tipo":tipo,"estado":{}}));

        let c = gravar17(
            &mut a,
            &u,
            json!({
                "tipo":tipo,
                "estado":{"origemTrabalhoId":g["id"]}
            }),
        );

        tirar17(&mut a, &u, g["id"].as_str().unwrap(), "trabalho_descartar");

        let s = chamar_trabalho(
            &mut a,
            &u,
            "trabalho_guardar",
            json!({
                "tipo":tipo,
                "id":c["id"],
                "estado":{"nota":"nova"},
                "resumoEsperado":c["resumoSha256"]
            }),
        );

        assert!(s.is_ok(), "R15_n7_texto");

        let r = chamar_trabalho(
            &mut a,
            &u,
            "trabalho_guardar",
            json!({
                "tipo":tipo,
                "estado":{"origemTrabalhoId":"ausente"}
            }),
        );

        assert!(
            r.is_err_and(|e| e.nome_do_campo() == Some("trabalhoId") && e.to_string().contains("Abra Rascunhos")),
            "R15_n7_texto"
        );
    }
}

#[test]
fn r15_n42_troca() {
    let (mut a, _, u, p) = par16();

    let o = guardar_venda(&a, &u, &p, "v");

    tirar17(&mut a, &u, &o, "trabalho_descartar");
    sync::compactar(&a.conn).unwrap();

    let (lista, _) = sync::alteracoes_desde(&a.conn, 0, 5000).unwrap();

    let alt = lista.iter().find(|x| {
        x.tabela == "trabalho_linhagem"
            && x.dados.as_ref().is_some_and(|s| serde_json::from_str::<Value>(s).unwrap()["retirada"] == 1)
    });

    assert!(
        alt.is_some_and(|x| sync::incompatibilidade(36, x).is_some()
            && sync::incompatibilidade(41, x).is_some()
            && sync::incompatibilidade(42, x).is_none()),
        "R15_n42_troca"
    );

    // O banco está na estrutura desta versão, e ela já tem a linhagem (a 42).
    let estrutura = rustinho_nucleo::banco::versao_da_estrutura() as i64;
    assert!(estrutura >= 42, "{estrutura}");
    assert_eq!(contar(&a, "PRAGMA user_version"), estrutura);
    assert_eq!(versoes_com_conteudo(&a, &o), 0);
}

// ------------------------------------------------------------- a reserva vem antes de gravar, em toda operação grande
//
// Quem recebe aplica a troca em lotes de 200 alterações. Uma operação maior que isso chega em pedaços, e entre um
// pedaço e outro só a reserva, que viaja na frente, diz que ela já foi feita. Aqui, cada operação grande é interrompida
// depois do primeiro lote, e o outro computador tenta concluir o mesmo rascunho.

/// O comando real, com a chave da tela.
fn comandar(b: &mut Banco, u: &str, cmd: &str, k: &str, d: Value) -> rustinho_nucleo::erro::Resultado<Value> {
    use rustinho_nucleo::{compras, despacho::Pedido, devolucoes, oficina, pessoas};
    let atender = [compras::COMANDOS, devolucoes::COMANDOS, oficina::COMANDOS, pessoas::COMANDOS, caixa::COMANDOS]
        .into_iter()
        .flatten()
        .find(|c| c.nome == cmd)
        .unwrap()
        .funcao;
    let op = operacoes::identificar(cmd, k, u, &d);
    let mut acesso = AcessoVenda;
    let mut p = Pedido::novo(&mut b.conn, &b.dispositivo, u, true, false, None, &mut acesso).com_operacao(Some(op));
    atender(&mut p, d)
}

fn ultima(b: &Banco) -> i64 {
    contar(b, "SELECT COALESCE(MAX(seq), 0) FROM alteracao")
}

/// Leva só o primeiro lote do que foi feito em `a` depois de `desde`, já compactado, e confere que faltou uma parte.
fn levar_so_o_primeiro_lote(a: &Banco, b: &mut Banco, desde: i64) {
    sync::compactar(&a.conn).unwrap();
    let (lote, mais) = sync::alteracoes_desde(&a.conn, desde, 200).unwrap();
    assert!(mais && lote.len() == 200, "a operação precisa passar de um lote: {} alterações", ultima(a) - desde);
    sync::aplicar(&mut b.conn, &lote).unwrap();
}

/// O rascunho da pessoa, já conhecido nos dois computadores.
fn rascunho_nos_dois(a: &mut Banco, b: &mut Banco, u: &str, tipo: &str, alvo: &str, k: &str, estado: Value) -> String {
    let g = GuardarEntrada {
        tipo: tipo.into(),
        alvo_id: alvo.into(),
        chave_operacao: k.into(),
        estado,
        ..Default::default()
    };
    let id = recuperacao::guardar(&a.conn, &a.dispositivo, u, g).unwrap().id;
    trocar(a, b);
    id
}

/// O que foi digitado continua no rascunho de quem recebeu a recusa.
fn digitado(b: &Banco, u: &str, id: &str) -> Value {
    recuperacao::abrir_meu(&b.conn, &b.dispositivo, u, id, "", "").unwrap().expect("o rascunho continua lá").estado
}

/// Uma venda à vista, em A, de `cada` unidades de cada uma das `n` peças de R$ 30,00 com 5 no estoque.
fn venda_de_muitas_pecas(a: &mut Banco, u: &str, n: usize, cada: i64) -> (String, Vec<String>) {
    let pecas: Vec<String> = (0..n).map(|_| peca_para_venda(a, u)).collect();
    let itens: Vec<Value> = pecas.iter().map(|p| json!({ "produtoId": p, "quantidade": cada.to_string() })).collect();
    let total = (n as i64 * cada * 30).to_string();
    let d = json!({
        "trabalhoId": "", "itens": itens, "tabela": 1, "pagamentos": [{ "forma": "dinheiro", "valor": total }]
    });
    let v = chamar_documento(a, u, "venda-grande", "venda_concluir", false, d).unwrap();
    (v["id"].as_str().unwrap().to_string(), pecas)
}

/// O pedido da tela que devolve uma unidade de cada item da venda.
fn devolver_uma_de_cada(a: &Banco, venda: &str, trabalho: &str) -> Value {
    let itens: Vec<Value> = rustinho_nucleo::devolucoes::da_venda(&a.conn, venda)
        .unwrap()
        .itens
        .iter()
        .map(|i| json!({ "vendaItemId": i.venda_item_id, "quantidade": "1", "defeito": false }))
        .collect();
    json!({
        "vendaId": venda, "itens": itens, "destino": "vale", "resto": "", "motivo": "Peça errada", "trabalhoId": trabalho
    })
}

#[test]
fn reserva_a_devolucao_grande_so_grava_uma_vez() {
    use rustinho_nucleo::estoque;
    let (mut a, mut b, u, _) = par16();
    let (venda, pecas) = venda_de_muitas_pecas(&mut a, &u, 110, 3);
    let g = rascunho_nos_dois(&mut a, &mut b, &u, "devolucao", &venda, "devolver", json!({ "motivo": "Peça errada" }));
    let mut d = devolver_uma_de_cada(&a, &venda, &g);
    d["resumoEsperado"] = json!(resumo_de(&a, &g));
    let desde = ultima(&a);
    let feita = comandar(&mut a, &u, "devolucao_gravar", "devolver", d.clone()).unwrap();
    levar_so_o_primeiro_lote(&a, &mut b, desde);

    // Em B só chegou uma parte. A Ana conclui lá o mesmo rascunho: pela mesma tela e, depois, por uma tela reaberta.
    for chave in ["devolver", "outra-chave"] {
        let r = comandar(&mut b, &u, "devolucao_gravar", chave, d.clone());
        if r.is_ok() {
            trocar(&mut a, &mut b);
            panic!(
                "gravou duas vezes: {} devoluções, {} em vales",
                contar(&a, "SELECT COUNT(*) FROM devolucao"),
                contar(&a, "SELECT SUM(valor) FROM vale")
            );
        }
        recusa16(r, "a segunda devolução");
    }
    assert_eq!(digitado(&b, &u, &g)["motivo"], "Peça errada", "a recusa não perde o que foi digitado");

    trocar(&mut a, &mut b);
    for banco in [&a, &b] {
        // À mão: 110 peças de R$ 30,00 devolvidas uma vez = R$ 3.300,00; de cada uma, 5 - 3 vendidas + 1 = 3.
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM devolucao"), 1);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM devolucao_item"), 110);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM vale"), 1);
        assert_eq!(contar(banco, "SELECT SUM(valor) FROM vale"), 330_000);
        for p in &pecas {
            assert_eq!(estoque::saldo(&banco.conn, p).unwrap(), 3_000);
        }
        let feitas = "SELECT COUNT(*) FROM trabalho_conclusao WHERE comando = 'devolucao_gravar'";
        assert_eq!(contar(banco, feitas), 1);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'trabalho_conclusao'"), 0);
    }
    // O fim que B mostra é o da devolução de A.
    let (_, fim) = operacoes::conclusao_do_trabalho(&b.conn, &g).unwrap().unwrap();
    assert_eq!(fim["id"], feita["id"]);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao WHERE documento_id = ''"), 0);
}

#[test]
fn reserva_a_queda_no_meio_da_devolucao_nao_prende_o_rascunho() {
    let (mut a, mut b, u, _) = par16();
    let (venda, _) = venda_de_muitas_pecas(&mut a, &u, 3, 3);
    let g = rascunho_nos_dois(&mut a, &mut b, &u, "devolucao", &venda, "devolver", json!({ "motivo": "Peça errada" }));
    let mut d = devolver_uma_de_cada(&a, &venda, &g);
    d["resumoEsperado"] = json!(resumo_de(&a, &g));
    let desde = ultima(&a);
    // A gravação cai no estoque, depois da reserva: o banco desfaz tudo, como numa queda de energia.
    a.conn
        .execute_batch(
            "CREATE TEMP TRIGGER queda BEFORE INSERT ON estoque_movimento
             BEGIN SELECT RAISE(ROLLBACK, 'queda'); END",
        )
        .unwrap();
    assert!(comandar(&mut a, &u, "devolucao_gravar", "devolver", d.clone()).is_err());
    a.conn.execute_batch("DROP TRIGGER queda").unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM trabalho_conclusao WHERE comando = 'devolucao_gravar'"), 0);
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM devolucao"), 0);
    assert_eq!(ultima(&a), desde, "nada para mandar aos outros computadores");
    assert_eq!(digitado(&a, &u, &g)["motivo"], "Peça errada");

    // De novo, com a mesma chave: agora grava, e uma vez só, aqui e no outro computador.
    comandar(&mut a, &u, "devolucao_gravar", "devolver", d.clone()).unwrap();
    assert!(comandar(&mut a, &u, "devolucao_gravar", "devolver", d.clone()).is_err(), "o segundo clique");
    trocar(&mut a, &mut b);
    recusa16(comandar(&mut b, &u, "devolucao_gravar", "devolver", d), "o outro computador");
    for banco in [&a, &b] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM devolucao"), 1);
        assert_eq!(contar(banco, "SELECT SUM(valor) FROM vale"), 9_000);
    }
}

/// A reserva do outro computador chega pela troca no mesmo instante em que a pessoa confirma aqui: quem confirma espera
/// a troca acabar de gravar e recebe a recusa simples, e não um erro do banco.
#[test]
fn reserva_que_chega_no_mesmo_instante_vira_a_recusa_simples() {
    let casos = [
        ("devolucao", "devolucao_gravar"),
        ("compra", "compra_lancar"),
        ("os", "os_salvar"),
        ("os", "os_rascunho_salvar"),
    ];
    for (tipo, cmd) in casos {
        let pasta = std::env::temp_dir().join(format!("rustinho-reserva-{}", rustinho_nucleo::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("rustinho.db");
        let mut b = Banco::abrir(&caminho).unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
        let g = gravar17(&mut b, &u, json!({ "tipo": tipo, "estado": { "nota": "digitada" }, "chaveOperacao": "k" }));
        let g = g["id"].as_str().unwrap().to_string();

        let (gravando, esperar) = std::sync::mpsc::channel();
        let (arquivo, trabalho) = (caminho.clone(), g.clone());
        let troca = std::thread::spawn(move || {
            let mut outra = Banco::abrir(&arquivo).unwrap();
            let tx = outra.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();
            tx.execute(
                "INSERT INTO trabalho_conclusao
                 (id, trabalho_id, comando, operacao_hex, operador_id, documento_id, resumo, resultado, feita_em)
                 VALUES ('de-a', ?1, ?2, 'de-a', 'ana', '', '', 'null', '2026-12-24')",
                rusqlite::params![trabalho, cmd],
            )
            .unwrap();
            gravando.send(()).unwrap();
            sleep(Duration::from_millis(300));
            tx.commit().unwrap();
        });
        esperar.recv().unwrap();
        let r = comandar(&mut b, &u, cmd, "k", json!({ "id": "", "trabalhoId": g }));
        troca.join().unwrap();
        recusa16(r, cmd);
        assert_eq!(digitado(&b, &u, &g)["nota"], "digitada");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }
}

/// Uma nota de R$ 1.100,50 em duas parcelas no A pagar, com `n` itens de 2 unidades a R$ 12,00, cada um ligado a uma peça
/// que já tem 5 no estoque.
fn compra_de_muitos_itens(a: &Banco, u: &str, n: usize) -> Vec<String> {
    let mut f = rustinho_nucleo::pessoas::ficha_nova(&a.conn, "fornecedor").unwrap();
    f.nome = "Distribuidora Exemplo".into();
    // Compras só lança a nota com a ficha de quem a emitiu e com o CNPJ da loja salvo (o de quem a recebe).
    f.documento = "11222333000181".into();
    let fornecedor = rustinho_nucleo::pessoas::salvar(&a.conn, &a.dispositivo, u, &f).unwrap();
    a.conn.execute("INSERT OR REPLACE INTO config (chave, valor) VALUES ('loja_cnpj', '11444777000161')", []).unwrap();
    a.conn
        .execute(
            "INSERT INTO compra (id, fornecedor_id, numero, xml, autorizacao, situacao, criado_em, dispositivo)
             VALUES ('nota-1', ?1, '101', ?2, 'confirmada_gerente', 'rascunho', '2026-12-13T10:00:00Z', ?3)",
            rusqlite::params![fornecedor, include_str!("pki/xml/r13_venda.xml"), a.dispositivo],
        )
        .unwrap();
    (0..n)
        .map(|i| {
            let p = peca_para_venda(a, u);
            a.conn
                .execute(
                    "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, quantidade,
                            valor_produtos, acao, produto_id)
                     VALUES (?1, 'nota-1', ?2, ?3, 'Correia', 2000, 2400, 'ligar', ?4)",
                    rusqlite::params![format!("item-{i:03}"), i as i64, format!("COD-{i:03}"), p],
                )
                .unwrap();
            p
        })
        .collect()
}

fn lancar_nota(trabalho: &str) -> Value {
    json!({ "id": "nota-1", "gerarPagar": true, "atualizarPrecos": false, "itens": [], "trabalhoId": trabalho })
}

/// À mão, nos dois computadores: cada peça com 5 + 2 = 7, e o A pagar com as duas parcelas de R$ 550,25.
fn conferir_uma_compra(a: &Banco, b: &Banco, pecas: &[String]) {
    for banco in [a, b] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM compra WHERE situacao = 'lancada'"), 1);
        let entradas = "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'compra'";
        assert_eq!(contar(banco, entradas), pecas.len() as i64);
        for p in pecas {
            assert_eq!(rustinho_nucleo::estoque::saldo(&banco.conn, p).unwrap(), 7_000);
        }
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM conta_pagar WHERE cancelado_em IS NULL"), 2);
        assert_eq!(contar(banco, "SELECT SUM(valor) FROM conta_pagar WHERE cancelado_em IS NULL"), 110_050);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM trabalho_conclusao WHERE comando = 'compra_lancar'"), 1);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM trabalho_conclusao WHERE documento_id = ''"), 0);
    }
}

fn a_compra_dobrou(a: &mut Banco, b: &mut Banco) -> ! {
    trocar(a, b);
    panic!(
        "gravou duas vezes: {} entradas no estoque, {} no A pagar",
        contar(a, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'compra'"),
        contar(a, "SELECT SUM(valor) FROM conta_pagar WHERE cancelado_em IS NULL")
    )
}

#[test]
fn reserva_a_compra_grande_so_entra_uma_vez() {
    let (mut a, mut b, u, _) = par16();
    let pecas = compra_de_muitos_itens(&a, &u, 70);
    let g = rascunho_nos_dois(&mut a, &mut b, &u, "compra", "nota-1", "lancar", json!({ "observacoes": "Conferida" }));
    let mut d = lancar_nota(&g);
    d["resumoEsperado"] = json!(resumo_de(&a, &g));
    let desde = ultima(&a);
    comandar(&mut a, &u, "compra_lancar", "lancar", d.clone()).unwrap();
    levar_so_o_primeiro_lote(&a, &mut b, desde);

    let em_b = contar(&b, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'compra'");
    // BUG-20261224-D2VP: o que chegou espera o resto, e o estoque de B não anda pela metade.
    assert_eq!(em_b, 0, "nada da nota entrou pela metade");
    let esperando = contar(&b, "SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'esperando'");
    let partes = contar(&a, "SELECT MAX(grupo_total) FROM alteracao");
    assert!(esperando > 0 && esperando < partes, "parte da nota já chegou: {esperando} de {partes}");
    for chave in ["lancar", "outra-chave"] {
        let r = comandar(&mut b, &u, "compra_lancar", chave, d.clone());
        if r.is_ok() {
            a_compra_dobrou(&mut a, &mut b);
        }
        recusa16(r, "o segundo lançamento");
    }
    assert_eq!(digitado(&b, &u, &g)["observacoes"], "Conferida", "a recusa não perde o que foi digitado");
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'compra'"), em_b);
    trocar(&mut a, &mut b);
    conferir_uma_compra(&a, &b, &pecas);
    // O fim que os dois mostram é o desta compra, já completo.
    for banco in [&a, &b] {
        let (_, fim) = operacoes::conclusao_do_trabalho(&banco.conn, &g).unwrap().unwrap();
        assert_eq!(fim["compra"]["id"], "nota-1");
    }
}

/// A mesma compra está na lista de todos: no outro computador, outra pessoa a lança sem o rascunho de quem começou.
#[test]
fn reserva_a_compra_grande_vale_para_outra_pessoa() {
    let (mut a, mut b, u, _) = par16();
    let bia = b.conn.query_row("SELECT id FROM usuario WHERE nome = 'Bia'", [], |l| l.get::<_, String>(0)).unwrap();
    let pecas = compra_de_muitos_itens(&a, &u, 70);
    let g = rascunho_nos_dois(&mut a, &mut b, &u, "compra", "nota-1", "lancar", json!({}));
    let desde = ultima(&a);
    comandar(&mut a, &u, "compra_lancar", "lancar", lancar_nota(&g)).unwrap();
    levar_so_o_primeiro_lote(&a, &mut b, desde);

    let dela = GuardarEntrada {
        tipo: "compra".into(),
        alvo_id: "nota-1".into(),
        chave_operacao: "da-bia".into(),
        estado: json!({ "observacoes": "Da Bia" }),
        ..Default::default()
    };
    let dela = recuperacao::guardar(&b.conn, &b.dispositivo, &bia, dela).unwrap().id;
    for trabalho in ["", dela.as_str()] {
        match comandar(&mut b, &bia, "compra_lancar", "da-bia", lancar_nota(trabalho)) {
            Ok(_) => a_compra_dobrou(&mut a, &mut b),
            Err(e) => assert_eq!(e.to_string(), "Esta compra já foi lançada."),
        }
    }
    assert_eq!(digitado(&b, &bia, &dela)["observacoes"], "Da Bia");
    trocar(&mut a, &mut b);
    conferir_uma_compra(&a, &b, &pecas);
}

#[test]
fn reserva_a_queda_no_meio_da_compra_deixa_lancar_de_novo() {
    let (mut a, mut b, u, _) = par16();
    let pecas = compra_de_muitos_itens(&a, &u, 3);
    let g = rascunho_nos_dois(&mut a, &mut b, &u, "compra", "nota-1", "lancar", json!({}));
    a.conn
        .execute_batch(
            "CREATE TEMP TRIGGER queda BEFORE INSERT ON conta_pagar
             BEGIN SELECT RAISE(ROLLBACK, 'queda'); END",
        )
        .unwrap();
    let mut d = lancar_nota(&g);
    d["resumoEsperado"] = json!(resumo_de(&a, &g));
    let desde = ultima(&a);
    assert!(comandar(&mut a, &u, "compra_lancar", "lancar", d.clone()).is_err());
    a.conn.execute_batch("DROP TRIGGER queda").unwrap();
    assert_eq!(ultima(&a), desde, "nada ficou gravado");
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM trabalho_conclusao WHERE comando = 'compra_lancar'"), 0);

    comandar(&mut a, &u, "compra_lancar", "lancar", d.clone()).unwrap();
    assert!(comandar(&mut a, &u, "compra_lancar", "lancar", d.clone()).is_err(), "o segundo clique");
    trocar(&mut a, &mut b);
    recusa16(comandar(&mut b, &u, "compra_lancar", "lancar", d), "o outro computador");
    conferir_uma_compra(&a, &b, &pecas);
}

/// O fechamento do caixa não tem essa janela: as vendas que ele guarda são só deste computador, e ele manda sempre as
/// mesmas poucas alterações, que cabem num lote e nunca são cortadas.
#[test]
fn reserva_o_fechamento_do_caixa_viaja_inteiro_com_qualquer_movimento() {
    let mut mandadas = Vec::new();
    for vendas in [1, 230] {
        let (mut a, mut b, u, p) = par16();
        a.conn.execute("UPDATE estoque_movimento SET quantidade = 300000 WHERE produto_id = ?1", [&p]).unwrap();
        for i in 0..vendas {
            let d = json!({
                "trabalhoId": "", "itens": [{ "produtoId": p, "quantidade": "1" }], "tabela": 1,
                "pagamentos": [{ "forma": "dinheiro", "valor": "30" }]
            });
            chamar_documento(&mut a, &u, &format!("v{i}"), "venda_concluir", false, d).unwrap();
        }
        let contado = (vendas * 30).to_string();
        let g = rascunho_nos_dois(&mut a, &mut b, &u, "caixa", "", "fechar", json!({ "contado": contado }));
        let d = json!({ "valor": contado, "trabalhoId": g, "resumoEsperado": resumo_de(&a, &g) });

        let desde = ultima(&a);
        // Outra alteração na frente: o corte de um lote cairia no meio do fechamento.
        a.conn.execute("UPDATE produto SET local = 'A1' WHERE id = ?1", [&p]).unwrap();
        let antes = ultima(&a);
        comandar(&mut a, &u, "caixa_fechar", "fechar", d.clone()).unwrap();
        mandadas.push(ultima(&a) - antes);
        for limite in antes - desde + 1..antes - desde + ultima(&a) - antes {
            let (lote, mais) = sync::alteracoes_desde(&a.conn, desde, limite).unwrap();
            assert!(mais && lote.last().unwrap().seq == antes, "o fechamento não vai pela metade (lote de {limite})");
        }
        let (lote, mais) = sync::alteracoes_desde(&a.conn, desde, 200).unwrap();
        assert!(!mais, "o fechamento cabe no primeiro lote");
        sync::aplicar(&mut b.conn, &lote).unwrap();
        for chave in ["fechar", "outra-chave"] {
            recusa16(comandar(&mut b, &u, "caixa_fechar", chave, d.clone()), "o segundo fechamento");
        }
        trocar(&mut a, &mut b);
        for banco in [&a, &b] {
            assert_eq!(contar(banco, "SELECT COUNT(*) FROM caixa_sessao WHERE fechado_em IS NOT NULL"), 1);
            let conta = "SELECT contado FROM caixa_sessao WHERE fechado_em IS NOT NULL AND contado = esperado";
            assert_eq!(contar(banco, conta), vendas * 3_000);
        }
    }
    assert_eq!(mandadas[0], mandadas[1], "o número de vendas não aumenta o que o fechamento manda");
}

fn os_de_muitos_itens(id: &str, itens: usize, trabalho: &str) -> Value {
    let itens: Vec<Value> = (0..itens)
        .map(|i| json!({ "tipo": "servico", "descricao": format!("Serviço {i}"), "quantidade": "1", "preco": "10" }))
        .collect();
    json!({
        "id": id, "clienteNome": "João do Uno", "veiculo": "Uno", "defeito": "Revisão", "itens": itens,
        "trabalhoId": trabalho
    })
}

/// O outro computador da loja, já com a versão que entende o rascunho de OS.
fn em_dia_com(a: &Banco, b: &Banco) {
    a.conn
        .execute(
            "INSERT INTO sync_par (dispositivo, nome, esquema, compativel_em) VALUES (?1, 'Caixa B', ?2, datetime('now'))",
            rusqlite::params![b.dispositivo, contar(a, "PRAGMA user_version")],
        )
        .unwrap();
}

/// A OS aberta duas vezes seria cobrada, e tiraria as peças do estoque, duas vezes.
#[test]
fn reserva_a_os_grande_so_e_aberta_uma_vez() {
    for cmd in ["os_salvar", "os_rascunho_salvar"] {
        let (mut a, mut b, u, _) = par16();
        em_dia_com(&a, &b);
        em_dia_com(&b, &a);
        let g = rascunho_nos_dois(&mut a, &mut b, &u, "os", "", "abrir-os", json!({ "defeito": "Revisão" }));
        let mut d = os_de_muitos_itens("", 200, &g);
        d["resumoEsperado"] = json!(resumo_de(&a, &g));
        let desde = ultima(&a);
        comandar(&mut a, &u, cmd, "abrir-os", d.clone()).unwrap();
        levar_so_o_primeiro_lote(&a, &mut b, desde);
        let r = comandar(&mut b, &u, cmd, "outra-chave", d);
        if r.is_ok() {
            trocar(&mut a, &mut b);
            panic!("{cmd} gravou duas vezes: {} OS", contar(&a, "SELECT COUNT(*) FROM ordem_servico"));
        }
        recusa16(r, cmd);
        assert_eq!(digitado(&b, &u, &g)["defeito"], "Revisão");
        trocar(&mut a, &mut b);
        for banco in [&a, &b] {
            assert_eq!(contar(banco, "SELECT COUNT(*) FROM ordem_servico"), 1);
            assert_eq!(contar(banco, "SELECT COUNT(*) FROM ordem_servico_item"), 200);
            assert_eq!(contar(banco, "SELECT COUNT(*) FROM trabalho_conclusao"), 1);
        }
    }
}

/// A OS que já existe, mudada pelo rascunho: a segunda gravação somaria os itens das duas.
#[test]
fn reserva_a_mudanca_grande_da_os_nao_repete_os_itens() {
    let (mut a, mut b, u, _) = par16();
    let os = comandar(&mut a, &u, "os_salvar", "abrir", os_de_muitos_itens("", 120, "")).unwrap();
    let os = os["id"].as_str().unwrap().to_string();
    let g = rascunho_nos_dois(&mut a, &mut b, &u, "os", &os, "mudar-os", json!({ "defeito": "Revisão" }));
    let mut d = os_de_muitos_itens(&os, 121, &g);
    d["resumoEsperado"] = json!(resumo_de(&a, &g));
    let desde = ultima(&a);
    comandar(&mut a, &u, "os_salvar", "mudar-os", d.clone()).unwrap();
    levar_so_o_primeiro_lote(&a, &mut b, desde);
    let r = comandar(&mut b, &u, "os_salvar", "outra-chave", d);
    if r.is_ok() {
        trocar(&mut a, &mut b);
        panic!("a OS de 121 itens ficou com {}", contar(&a, "SELECT COUNT(*) FROM ordem_servico_item"));
    }
    recusa16(r, "a segunda mudança da OS");
    trocar(&mut a, &mut b);
    for banco in [&a, &b] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM ordem_servico_item"), 121);
    }
}

fn conclusoes(b: &Banco) -> i64 {
    // A abertura do banco reconstrói as conclusões que faltam: a gravação sem mudança não pode voltar por ali.
    operacoes::reconciliar_antigas(&b.conn).unwrap();
    contar(b, "SELECT COUNT(*) FROM trabalho_conclusao")
}

#[test]
fn salvar_a_pessoa_sem_mudar_nada_nao_cria_conclusao() {
    let (mut a, mut b, u, _) = par16();
    let mut ficha = serde_json::to_value(rustinho_nucleo::pessoas::ficha_nova(&a.conn, "cliente").unwrap()).unwrap();
    ficha["nome"] = json!("João do Uno");
    ficha["trabalhoId"] = json!("");
    let salva = comandar(&mut a, &u, "pessoa_salvar", "criar", ficha).unwrap();
    assert_eq!(conclusoes(&a), 1, "o cadastro novo é uma conclusão");

    let mut igual = salva.clone();
    igual["trabalhoId"] = json!("");
    let desde = ultima(&a);
    for k in ["igual-1", "igual-2"] {
        assert_eq!(comandar(&mut a, &u, "pessoa_salvar", k, igual.clone()).unwrap()["id"], salva["id"]);
    }
    assert_eq!(conclusoes(&a), 1, "salvar sem mudar nada não aumenta a lista");
    assert_eq!(ultima(&a), desde, "nem manda nada aos outros computadores");
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM operacao_feita WHERE sem_efeito = 1"), 2, "a chave continua guardada");

    let mut mudada = igual.clone();
    mudada["telefone"] = json!("(11) 4002-8922");
    comandar(&mut a, &u, "pessoa_salvar", "mudar", mudada).unwrap();
    assert_eq!(conclusoes(&a), 2, "com mudança, conclui");

    // Com um rascunho, a conclusão existe: é ela que diz ao outro computador que o rascunho acabou.
    let id = salva["id"].as_str().unwrap();
    let g = rascunho_nos_dois(&mut a, &mut b, &u, "pessoa", id, "do-rascunho", json!({ "nome": "João do Uno" }));
    let mut do_rascunho = rustinho_nucleo::pessoas::ficha(&a.conn, id).map(|f| json!(f)).unwrap();
    do_rascunho["trabalhoId"] = json!(g);
    do_rascunho["resumoEsperado"] = json!(resumo_de(&a, &g));
    comandar(&mut a, &u, "pessoa_salvar", "do-rascunho", do_rascunho.clone()).unwrap();
    assert_eq!(conclusoes(&a), 3);
    trocar(&mut a, &mut b);
    recusa16(comandar(&mut b, &u, "pessoa_salvar", "outra-chave", do_rascunho), "o rascunho já concluído");
}

#[test]
fn salvar_a_os_sem_mudar_nada_nao_cria_conclusao() {
    let (mut a, mut b, u, _) = par16();
    // O rascunho de OS, a mesma regra.
    em_dia_com(&a, &b);
    let r = comandar(&mut a, &u, "os_rascunho_salvar", "guardar", os_de_muitos_itens("", 2, "")).unwrap();
    let r = r["id"].as_str().unwrap().to_string();
    assert_eq!(conclusoes(&a), 1);
    comandar(&mut a, &u, "os_rascunho_salvar", "guardar-igual", os_de_muitos_itens(&r, 2, "")).unwrap();
    assert_eq!(conclusoes(&a), 1, "guardar o rascunho sem mudar nada não aumenta a lista");
    comandar(&mut a, &u, "os_rascunho_salvar", "guardar-outro", os_de_muitos_itens(&r, 1, "")).unwrap();
    assert_eq!(conclusoes(&a), 2);
    a.conn.execute("DELETE FROM trabalho_conclusao", []).unwrap();
    a.conn.execute("DELETE FROM operacao_feita", []).unwrap();

    let os = comandar(&mut a, &u, "os_salvar", "abrir", os_de_muitos_itens("", 2, "")).unwrap();
    let id = os["id"].as_str().unwrap().to_string();
    assert_eq!(conclusoes(&a), 1, "a OS nova é uma conclusão");

    let igual = os_de_muitos_itens(&id, 2, "");
    for k in ["igual-1", "igual-2"] {
        assert_eq!(comandar(&mut a, &u, "os_salvar", k, igual.clone()).unwrap()["numero"], os["numero"]);
    }
    assert_eq!(conclusoes(&a), 1, "salvar sem mudar nada não aumenta a lista");
    let itens = format!("SELECT COUNT(*) FROM ordem_servico_item WHERE ordem_id = '{id}'");
    assert_eq!(contar(&a, &itens), 2);

    // Cada mudança conta: um campo, a quantidade, o preço e o desconto de um item, e um item a mais.
    let mut feitas = 1;
    for (campo, valor) in [("defeito", "Barulho na frente"), ("desconto", "1"), ("previsao", "24/12/2027")] {
        let mut d = igual.clone();
        d[campo] = json!(valor);
        comandar(&mut a, &u, "os_salvar", &format!("muda-{campo}"), d).unwrap();
        feitas += 1;
        assert_eq!(conclusoes(&a), feitas, "{campo}");
        comandar(&mut a, &u, "os_salvar", &format!("volta-{campo}"), igual.clone()).unwrap();
        feitas += 1;
        assert_eq!(conclusoes(&a), feitas, "a volta também é mudança: {campo}");
    }
    for (campo, valor) in [("quantidade", "2"), ("preco", "11"), ("desconto", "1"), ("descricao", "Outro serviço")] {
        let mut d = igual.clone();
        d["itens"][1][campo] = json!(valor);
        comandar(&mut a, &u, "os_salvar", &format!("item-{campo}"), d).unwrap();
        comandar(&mut a, &u, "os_salvar", &format!("item-volta-{campo}"), igual.clone()).unwrap();
        feitas += 2;
        assert_eq!(conclusoes(&a), feitas, "{campo} do item");
    }
    comandar(&mut a, &u, "os_salvar", "mais-um", os_de_muitos_itens(&id, 3, "")).unwrap();
    assert_eq!(conclusoes(&a), feitas + 1);

    // Com um rascunho, a conclusão existe mesmo sem mudança.
    let g = rascunho_nos_dois(&mut a, &mut b, &u, "os", &id, "do-rascunho", json!({ "defeito": "Revisão" }));
    let mut d = os_de_muitos_itens(&id, 3, &g);
    d["resumoEsperado"] = json!(resumo_de(&a, &g));
    comandar(&mut a, &u, "os_salvar", "do-rascunho", d.clone()).unwrap();
    assert_eq!(conclusoes(&a), feitas + 2);
    trocar(&mut a, &mut b);
    recusa16(comandar(&mut b, &u, "os_salvar", "outra-chave", d), "o rascunho já concluído");
}
