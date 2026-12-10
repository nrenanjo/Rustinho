//! 016 T081 F4 (pedido do proprietário de 09/12/2026: "cada usuário tem os seus" e "nada se perde"): o rascunho segue
//! a pessoa. A troca de dados leva a tabela `trabalho` aos outros computadores da loja; lá o rascunho aparece só para a
//! mesma pessoa, abre normal e continua de onde parou. O de backup de outro computador (DR-6) continua sem viajar e
//! marcado. E uma segunda "Nova peça" nunca mais sobrescreve nem apaga o rascunho de outra. Dois computadores trocando
//! dados sem rede de verdade (como em `caixas.rs`), com dados de mentira.

use std::thread::sleep;
use std::time::Duration;

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::recuperacao::{self, GuardarEntrada};
use rustinho_nucleo::{sync, usuarios};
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
    let g2 = recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca(&g.id, "", "Correia dentada 5PK", true)).unwrap();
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
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana, peca(&g.id, "", "Amortecedor B", true)).unwrap();
    trocar(&mut a, &mut b);
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM sync_conflito WHERE tabela = 'trabalho'"), 0);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM sync_conflito WHERE tabela = 'trabalho'"), 0);
    let ta = painel(&a, &ana).meus[0].titulo.clone();
    let tb = painel(&b, &ana).meus[0].titulo.clone();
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

fn sha256_de(texto: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(texto.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
