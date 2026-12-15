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
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao"), 1);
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
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM trabalho_conclusao"), 1);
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
    let vb = concluir_documento(&mut b, &ana, &trabalho, &peca, "sem-rede-b", "venda_concluir", false).unwrap();
    assert_ne!(va["id"], vb["id"]);
    trocar(&mut a, &mut b);
    for banco in [&a, &b] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM trabalho_conclusao"), 2);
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
