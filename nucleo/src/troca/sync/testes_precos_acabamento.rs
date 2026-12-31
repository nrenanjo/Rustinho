//! 0.9.20, peças e preços: o acabamento da troca de preços entre os caixas. A mudança grande não faz uma venda esperar
//! até ser recusada; a que parou no meio e a que não volta depois de uma atualização aparecem para o gerente, que pode
//! arquivá-las; e três caixas mexendo ao acaso terminam iguais.

use std::sync::mpsc;
use std::time::Instant;

use super::aplicacao::ganchos_de_teste;
use super::grupo::GRANDE_NO_TESTE;
use super::testes_precos_na_troca::*;
use super::*;
use crate::banco::Banco;
use crate::dados::vez;
use crate::precos::{self, Plano};
use crate::{produtos, Servico};

const SENHA: &str = "12345678";

pub(super) fn chamar(s: &mut Servico, cmd: &str, d: Value) -> Value {
    serde_json::from_str(&crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| {
        s.chamar(cmd, x)
    }))
    .unwrap()
}

pub(super) fn ok(s: &mut Servico, cmd: &str, d: Value) -> Value {
    let r = chamar(s, cmd, d);
    assert_eq!(r["ok"], true, "{cmd}: {r}");
    r["dados"].clone()
}

/// Uma pasta só deste teste, apagada no fim.
pub(super) struct Pasta(PathBuf);

impl Pasta {
    pub(super) fn nova(nome: &str) -> Pasta {
        let p = std::env::temp_dir().join(format!("rustinho-precos-{nome}-{}", tempo::novo_id()));
        std::fs::create_dir_all(&p).unwrap();
        Pasta(p)
    }

    pub(super) fn banco(&self) -> PathBuf {
        self.0.join("rustinho.db")
    }
}

impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Uma loja aberta, com uma peça à venda (R$ 18,00 na Revenda) e o caixa aberto.
pub(super) fn balcao(caminho: &Path) -> (Servico, String) {
    let mut s = Servico::abrir_para_teste(caminho, false).unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA }),
    );
    let c = &s.banco_para_teste().conn;
    c.execute("UPDATE tabela_preco SET nome = 'REVENDA', lucro_padrao = 8000 WHERE numero = 2", []).unwrap();
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Filtro");
    f["custo"] = json!("10");
    f["estoqueInicial"] = json!("9000");
    let p = ok(&mut s, "produto_salvar", f)["id"].as_str().unwrap().to_string();
    ok(&mut s, "caixa_abrir", json!({ "valor": "0" }));
    (s, p)
}

pub(super) fn vender(s: &mut Servico, p: &str) -> Value {
    let venda = json!({ "itens": [{ "produtoId": p, "quantidade": "1" }], "tabela": 1,
                        "pagamentos": [{ "forma": "dinheiro", "valor": "100" }] });
    chamar(s, "venda_concluir", venda)
}

/// Uma mudança de preços de `partes` alterações, feita em `a`: o preço de uma peça e muitas categorias (que são baratas
/// de montar).
pub(super) fn mudanca_de(a: &mut Banco, peca: &str, preco: i64, partes: i64) -> Vec<Alteracao> {
    let lista = mudanca(a, |c| {
        c.execute(
            "WITH RECURSIVE k (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM k WHERE i < ?1)
             INSERT INTO categoria (id, tipo, nome, atualizado_em)
             SELECT ?2 || '-' || i, 'despesa', 'Categoria ' || ?2 || ' ' || i, '2026' FROM k",
            params![partes - 1, preco],
        )
        .unwrap();
        c.execute("UPDATE produto_preco SET preco = ?2 WHERE produto_id = ?1 AND tabela = 2", params![peca, preco])
            .unwrap();
    });
    assert_eq!((lista.len() as i64, lista[0].marca.total), (partes, partes));
    lista
}

/// Neste teste, toda mudança com mais de uma parte entra pelo caminho das grandes.
pub(super) fn todas_sao_grandes() -> impl Drop {
    struct Volta(i64);
    impl Drop for Volta {
        fn drop(&mut self) {
            GRANDE_NO_TESTE.with(|g| g.set(self.0));
        }
    }
    Volta(GRANDE_NO_TESTE.with(|g| g.replace(2)))
}

#[test]
fn tro03_creditos_em_grupos_grandes() {
    let _limiar = todas_sao_grandes();
    crate::testes_fase6::tro03_desfazer_creditos_distintos_do_mesmo_pagamento_sem_rede();
}

#[test]
fn tro03_depositos_em_grupos_grandes() {
    let _limiar = todas_sao_grandes();
    crate::testes_fase6::tro03_decisoes_contrarias_nao_somem_com_os_dois_depositos();
}

// ------------------------------------------------------------------------------------------ a venda e a mudança grande

/// O balcão conclui a venda enquanto uma mudança grande está entrando, num computador tão lento que ela levaria muito
/// mais do que os 5 s que a venda espera pelo banco. A mudança dá a vez sem deixar nada pela metade, e entra inteira
/// depois. Quem lê o registro (um terceiro caixa) não vê parte dela em momento nenhum.
#[test]
fn a_venda_e_concluida_enquanto_chega_uma_mudanca_grande() {
    let pasta = Pasta::nova("venda");
    let (mut s, p) = balcao(&pasta.banco());
    let mut a = Banco::em_memoria().unwrap();
    levar(s.banco_para_teste(), &mut a);
    let lista = mudanca_de(&mut a, &p, 2345, 1200);
    let (avisar, comecou) = mpsc::channel();
    let caminho = pasta.banco();
    let origem = a.dispositivo.clone();
    let fundo = thread::spawn(move || {
        let mut conn = abrir_conexao(&caminho).unwrap();
        // 1200 alterações a 10 ms cada uma: 12 s gravando, se ninguém pedir a vez.
        ganchos_de_teste::DEMORA.with(|d| d.set(Duration::from_millis(10)));
        ganchos_de_teste::ANTES_DE_GRAVAR_A_GRANDE.with(|g| {
            *g.borrow_mut() = Some(Box::new(move |_| avisar.send(()).unwrap()));
        });
        for l in lista.chunks(LOTE as usize) {
            aplicar_de(&mut conn, l, &origem, None).unwrap();
        }
        ganchos_de_teste::DEMORA.with(|d| d.set(Duration::ZERO));
        conn
    });
    let _ = comecou.recv_timeout(Duration::from_secs(120));
    // A gravação já começou quando a venda é concluída.
    let livre = abrir_conexao(&pasta.banco()).unwrap();
    livre.busy_timeout(Duration::ZERO).unwrap();
    let prazo = Instant::now() + Duration::from_secs(60);
    while livre.execute_batch("BEGIN IMMEDIATE; ROLLBACK").is_ok() && Instant::now() < prazo {
        thread::yield_now();
    }
    let antes = revenda(s.banco_para_teste());
    let venda = vender(&mut s, &p);
    assert_eq!(venda["ok"], true, "a venda não pode ser recusada por um trabalho de fundo: {venda}");
    let mut conn = fundo.join().unwrap();
    let b = s.banco_para_teste();
    assert_eq!(revenda(b), antes, "deu a vez: nenhum preço mudou");
    assert_eq!(estados(b), (1200, 0), "as partes continuam guardadas");
    assert_eq!(um::<i64>(b, "SELECT COUNT(*) FROM alteracao WHERE grupo_total = 1200"), 0, "nada dela no registro");
    // A volta seguinte da troca, sem ninguém no balcão.
    assert_eq!(super::grupo::entrar_as_que_chegaram(&mut conn).unwrap(), 1200);
    let b = s.banco_para_teste();
    assert_eq!((revenda(b), estados(b)), (vec![(2345, false)], (0, 0)));
    assert_eq!(super::grupo::entrar_as_que_chegaram(&mut conn).unwrap(), 0, "só uma vez");
}

/// A mudança chega em centenas de lotes, um atrás do outro. Entre um e outro a vez fica livre por um instante só, e quem
/// está no balcão podia nunca acertar esse instante: agora cada lote deixa passar quem já estava à espera. Passo a passo,
/// sem relógio: alguém chega ao balcão, o lote diz que o encontrou, a venda é feita com o lote ainda à espera, e só depois
/// que o balcão acaba o lote grava. (Se ele não esperasse nada, gravaria sem que o balcão tivesse acabado.)
#[test]
fn a_venda_nao_fica_para_tras_dos_lotes_que_chegam() {
    #[derive(Debug, PartialEq)]
    enum Lote {
        EncontrouAlguem,
        ContinuaEsperando,
        Gravou,
    }
    const LOTES: usize = 4;
    let pasta = Pasta::nova("lotes");
    let (mut s, p) = balcao(&pasta.banco());
    let mut a = Banco::em_memoria().unwrap();
    levar(s.banco_para_teste(), &mut a);
    let lista: Vec<Alteracao> = mudanca_de(&mut a, &p, 2345, (LOTES as i64 + 1) * LOTE);
    let (caminho, origem) = (pasta.banco(), a.dispositivo.clone());
    let (vai, pode_ir) = mpsc::channel();
    let (contar, o_que_houve) = mpsc::channel();
    let fundo = thread::spawn(move || {
        let mut conn = abrir_conexao(&caminho).unwrap();
        let avisar = contar.clone();
        vez::no_teste::AO_ESPERAR.with(|g| {
            *g.borrow_mut() = Some(Box::new(move || avisar.send(Lote::EncontrouAlguem).unwrap()));
        });
        let avisar = contar.clone();
        vez::no_teste::CONTINUA.with(|g| {
            *g.borrow_mut() = Some(Box::new(move || avisar.send(Lote::ContinuaEsperando).unwrap()));
        });
        for l in lista.chunks(LOTE as usize).take(LOTES) {
            pode_ir.recv().unwrap();
            aplicar_de(&mut conn, l, &origem, None).unwrap();
            contar.send(Lote::Gravou).unwrap();
        }
    });
    for i in 0..LOTES {
        let no_balcao = vez::no_balcao(&s.banco_para_teste().conn).unwrap();
        vai.send(()).unwrap();
        assert_eq!(o_que_houve.recv(), Ok(Lote::EncontrouAlguem), "lote {i}: passou na frente de quem esperava");
        let venda = vender(&mut s, &p);
        assert_eq!(venda["ok"], true, "a venda não pode ser recusada por um trabalho de fundo: {venda}");
        let durante_a_venda: Vec<Lote> = o_que_houve.try_iter().collect();
        assert!(!durante_a_venda.contains(&Lote::Gravou), "lote {i}: não esperou a venda");
        assert_eq!(o_que_houve.recv(), Ok(Lote::ContinuaEsperando), "lote {i}: não esperou o balcão acabar");
        assert_eq!(estados(s.banco_para_teste()).0, i as i64 * LOTE, "o lote {i} ainda não gravou nada");
        drop(no_balcao);
        let depois = o_que_houve.iter().find(|x| *x != Lote::ContinuaEsperando);
        assert_eq!(depois, Some(Lote::Gravou), "lote {i}");
        assert_eq!(estados(s.banco_para_teste()).0, (i as i64 + 1) * LOTE);
    }
    fundo.join().unwrap();
}

/// A limpeza do registro, de hora em hora, procura as versões velhas em tudo o que a loja já fez, e isso demora: ela não
/// segura a gravação enquanto procura (aqui, com outro gravando e sem nada para limpar, ela termina na hora).
#[test]
fn a_limpeza_do_registro_procura_sem_segurar_a_gravacao() {
    let pasta = Pasta::nova("limpeza");
    let (a, _, ids) = loja(1);
    let mut b = Banco::abrir(&pasta.banco()).unwrap();
    levar(&a, &mut b);
    for i in 0..3 {
        b.conn.execute("UPDATE produto SET nome = ?2 WHERE id = ?1", params![ids[0], format!("Nome {i}")]).unwrap();
    }
    assert!(compactar(&b.conn).unwrap() >= 3);
    let outra = abrir_conexao(&pasta.banco()).unwrap();
    outra.busy_timeout(Duration::ZERO).unwrap();
    b.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(compactar(&outra).unwrap(), 0);
    b.conn.execute_batch("ROLLBACK").unwrap();
}

/// Quanto o balcão espera por ela: cresce a cada vez que ela dá a vez (numa loja cheia ela também precisa entrar), e
/// nunca chega perto dos 5 s da espera dele pelo banco.
#[test]
fn a_paciencia_da_mudanca_grande_cresce_e_tem_teto() {
    let quanto: Vec<Duration> = (0..40).map(super::grupo::paciencia).collect();
    assert!(quanto[0] >= Duration::from_millis(200) && quanto[0] < quanto[1], "{quanto:?}");
    assert!(quanto.windows(2).all(|p| p[0] <= p[1]), "{quanto:?}");
    assert!(*quanto.last().unwrap() <= Duration::from_secs(2), "{quanto:?}");
    // E, numa loja cheia, ela tenta cada vez mais espaçado, mas nunca deixa de tentar.
    let pausas: Vec<Duration> = (0..40).map(super::grupo::pausa).collect();
    assert_eq!(pausas[1], Duration::ZERO, "a primeira tentativa é na volta seguinte");
    assert!(pausas.windows(2).all(|p| p[0] <= p[1]) && pausas[39] == Duration::from_secs(60), "{pausas:?}");
}

/// Com o balcão à espera, o trabalho feito com a gravação presa não depende do tamanho da mudança. Contado em operações
/// do banco, que não dependem da pressa do computador.
#[test]
fn com_o_balcao_a_espera_a_gravacao_nao_cresce_com_a_mudanca() {
    let presas = |partes: i64| -> (u64, u64) {
        let pasta = Pasta::nova("operacoes");
        let (mut a, _, ids) = loja(1);
        let mut b = Banco::abrir(&pasta.banco()).unwrap();
        levar(&a, &mut b);
        (medir_presa(&pasta, &mut a, &ids[0], partes, false), medir_presa(&pasta, &mut a, &ids[0], partes, true))
    };
    let (menor, maior) = (presas(1500), presas(3000));
    assert!(menor.0 > 10 && maior.0 * 10 > menor.0 * 15, "sozinha, ela grava tudo de uma vez: {menor:?} e {maior:?}");
    assert!(maior.1 <= 2 && menor.1 <= 2, "com o balcão à espera, ela nem começa: {menor:?} e {maior:?}");
}

/// Recebe mais uma mudança e conta as operações que o banco fez enquanto segurava a gravação para ela.
fn medir_presa(pasta: &Pasta, a: &mut Banco, peca: &str, partes: i64, com_balcao: bool) -> u64 {
    let lista = mudanca_de(a, peca, if com_balcao { 2200 } else { 2100 }, partes);
    let (soltar, espera) = mpsc::channel::<()>();
    let (avisar, pronto) = mpsc::channel::<()>();
    let caminho = pasta.banco();
    let balcao = com_balcao.then(|| {
        thread::spawn(move || {
            let dele = abrir_conexao(&caminho).unwrap();
            let _guarda = crate::dados::vez::no_balcao(&dele);
            thread::sleep(super::grupo::paciencia(99) + Duration::from_millis(50));
            avisar.send(()).unwrap();
            let _ = espera.recv();
        })
    });
    if balcao.is_some() {
        pronto.recv().unwrap();
    }
    let mut conn = abrir_conexao(&pasta.banco()).unwrap();
    ganchos_de_teste::OLHADAS.with(|o| o.set(0));
    for l in lista.chunks(LOTE as usize) {
        aplicar_de(&mut conn, l, "a", None).unwrap();
    }
    drop(soltar);
    if let Some(t) = balcao {
        t.join().unwrap();
    }
    let esperam: i64 =
        conn.query_row("SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'esperando'", [], |l| l.get(0)).unwrap();
    assert_eq!(esperam, if com_balcao { partes } else { 0 });
    ganchos_de_teste::OLHADAS.with(|o| o.get())
}

/// O pedido do próprio balcão não se interrompe: "Tentar aplicar de novo", na tela, põe a mudança grande inteira.
#[test]
fn quem_esta_no_balcao_poe_a_mudanca_grande_sem_dar_a_vez_a_si_mesmo() {
    let pasta = Pasta::nova("proprio");
    let (mut a, _, ids) = loja(1);
    let mut b = Banco::abrir(&pasta.banco()).unwrap();
    levar(&a, &mut b);
    let mut lista = mudanca_de(&mut a, &ids[0], 2000, 1200);
    lista[7].incompativel = Some("teste".into());
    for l in lista.chunks(LOTE as usize) {
        aplicar_de(&mut b.conn, l, &a.dispositivo, None).unwrap();
    }
    assert_eq!(estados(&b), (0, 1200));
    let _eu = crate::dados::vez::no_balcao(&b.conn);
    thread::sleep(super::grupo::paciencia(99) + Duration::from_millis(50));
    assert_eq!(crate::dados::vez::Balcao::de(&b.conn).unwrap().espera(), None);
    assert_eq!(reaplicar_pendencias(&mut b.conn).unwrap(), 1);
    assert_eq!((retrato(&b), estados(&b)), (retrato(&a), (0, 0)));
}

/// O Rustinho fechou (ou caiu) depois de a mudança grande chegar inteira e antes de ela entrar: ao abrir, nenhum preço
/// mudou, e ela entra na primeira volta da troca.
#[test]
fn a_mudanca_grande_que_ficou_para_depois_entra_ao_reabrir() {
    let pasta = Pasta::nova("reabrir");
    let (mut a, _, ids) = loja(1);
    let mut b = Banco::abrir(&pasta.banco()).unwrap();
    levar(&a, &mut b);
    let lista = mudanca_de(&mut a, &ids[0], 2000, 1200);
    // A queda: no lugar da gravação, uma pane.
    ganchos_de_teste::ANTES_DE_GRAVAR_A_GRANDE.with(|g| *g.borrow_mut() = Some(Box::new(|_| panic!("a queda"))));
    let caiu = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for l in lista.chunks(LOTE as usize) {
            aplicar_de(&mut b.conn, l, &a.dispositivo, None).unwrap();
        }
    }));
    assert!(caiu.is_err());
    drop(b);
    let mut b = Banco::abrir(&pasta.banco()).unwrap();
    assert_eq!((revenda(&b), estados(&b)), (vec![(1800, false)], (1200, 0)));
    // Chegou toda: por mais que demore a entrar, não "parou no meio".
    b.conn.execute("UPDATE sync_pendencia SET criado_em = '2026-01-01T00:00:00Z'", []).unwrap();
    assert!(da_lista(&b).is_empty());
    // A não ser que o Rustinho daqui tenha sido atualizado antes de ela entrar: aí ela tem de vir de novo, e não veio.
    b.conn.execute("UPDATE sync_pendencia SET esquema = esquema - 1", []).unwrap();
    assert_eq!((da_lista(&b).len(), super::grupo::entrar_as_que_chegaram(&mut b.conn).unwrap()), (1, 0));
    b.conn.execute("UPDATE sync_pendencia SET esquema = esquema + 1", []).unwrap();
    assert_eq!(super::grupo::entrar_as_que_chegaram(&mut b.conn).unwrap(), 1200);
    assert_eq!((retrato(&b), estados(&b)), (retrato(&a), (0, 0)));
}

/// Entre a conferência (que não segura ninguém) e a gravação, o banco pode mudar: o gerente arquiva, ou chega outra
/// parte da mesma mudança por outro caixa. Vale o que está no banco na hora de gravar.
#[test]
fn a_mudanca_grande_confere_de_novo_se_o_banco_mudou() {
    let (mut a, _, ids) = loja(1);
    let lista = mudanca_de(&mut a, &ids[0], 2000, 1200);
    // Arquivada no intervalo: não entra.
    let mut b = {
        let (outra, _, _) = loja(0);
        outra
    };
    levar_ate(&a, &mut b, lista[0].seq - 1);
    let meio = lista[600].id.clone();
    ganchos_de_teste::ANTES_DE_GRAVAR_A_GRANDE.with(|g| {
        *g.borrow_mut() = Some(Box::new(move |c| {
            c.execute(
                "UPDATE sync_pendencia SET estado = 'arquivada_manual' WHERE operacao_id =
                   (SELECT operacao_id FROM sync_pendencia WHERE alteracao_id = ?1)",
                [&meio],
            )
            .unwrap();
        }))
    });
    for l in lista.chunks(LOTE as usize) {
        aplicar_de(&mut b.conn, l, &a.dispositivo, None).unwrap();
    }
    assert_eq!(revenda(&b), [(1800, false)], "a arquivada não entra");
    assert_eq!(um::<i64>(&b, "SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'arquivada_manual'"), 1200);
    // Uma pendência de que ela depende apareceu no intervalo: ela espera junto.
    let (mut a, _, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let lista = mudanca_de(&mut a, &ids[0], 2000, 1200);
    let mut outra = lista.last().unwrap().clone();
    outra.id = "outra".into();
    outra.operacao_id = None;
    outra.marca = Marca { posicao: 0, total: 0, ..outra.marca };
    ganchos_de_teste::ANTES_DE_GRAVAR_A_GRANDE.with(|g| {
        *g.borrow_mut() = Some(Box::new(move |c| {
            super::aplicacao::guardar_pendencia(c, "x", &outra, "invalida", "teste").unwrap();
        }))
    });
    for l in lista.chunks(LOTE as usize) {
        aplicar_de(&mut b.conn, l, &a.dispositivo, None).unwrap();
    }
    assert_eq!((revenda(&b), estados(&b)), (vec![(1800, false)], (0, 1201)));
}

/// O registro de `de` até a alteração `ate`.
fn levar_ate(de: &Banco, para: &mut Banco, ate: i64) {
    let lista: Vec<Alteracao> = registro(de, 0).into_iter().filter(|a| a.seq <= ate).collect();
    for l in lista.chunks(LOTE as usize) {
        aplicar_de(&mut para.conn, l, &de.dispositivo, None).unwrap();
    }
}

/// Dois caixas aplicaram a mesma tabela sem rede: cada peça vira uma diferença para o gerente. O dobro das peças dá o
/// dobro do trabalho, e não quatro vezes mais (senão a mudança grande nunca acabaria de entrar).
#[test]
fn a_mudanca_grande_que_disputa_cada_preco_custa_o_mesmo_por_peca() {
    let trabalho = |pecas: i64| {
        let (mut a, u, _) = loja(1);
        muitas_pecas(&a, pecas);
        aplicar_a_tabela(&mut a, &u, 9000);
        let mut b = outro_caixa(&a);
        aplicar_a_tabela(&mut b, &u, 11_000);
        let lista = aplicar_a_tabela(&mut a, &u, 10_000);
        // A loja já decidiu muitas outras diferenças antes.
        b.conn
            .execute(
                "INSERT INTO sync_resolucao (id, tabela, chave, ficou, perdeu, escolha, usuario_id, quando)
                 SELECT 'r-' || id, 'produto', json_array(id), 'x', 'y-' || id, 'manter', ?1, '2026' FROM produto",
                [&u],
            )
            .unwrap();
        // As operações do banco, contadas no caminho de sempre e no das grandes (que tem a sua própria contagem).
        let n = instrucoes(&mut b, |b| {
            for l in lista.chunks(LOTE as usize) {
                aplicar_de(&mut b.conn, l, "a", None).unwrap();
            }
        });
        assert!(conflitos_abertos(&b.conn).unwrap() >= pecas, "uma diferença por peça");
        assert_eq!(estados(&b), (0, 0));
        n
    };
    let (menor, maior) = (trabalho(600), trabalho(1200));
    assert!(maior * 10 < menor * 25, "com 600 peças: {menor}; com 1200: {maior}");
}

// ------------------------------------------------------------------------------------------- a mudança que parou no meio

/// Faz de conta que a última parte chegou (e a última mexida foi) há tantas horas.
pub(super) fn envelhecer(b: &Banco, horas: i64) {
    b.conn
        .execute(
            "UPDATE sync_pendencia SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', criado_em, ?1),
                    atualizado_em = strftime('%Y-%m-%dT%H:%M:%SZ', atualizado_em, ?1)",
            [format!("-{horas} hours")],
        )
        .unwrap();
}

pub(super) fn da_lista(b: &Banco) -> Vec<Pendencia> {
    pendencias_da_troca(&b.conn).unwrap()
}

/// O caixa que mandava a mudança foi retirado, sumiu ou voltou de uma cópia: o gerente vê o que aconteceu, que os preços
/// daqui não mudaram e o que fazer, e pode arquivar a mudança inteira. Enquanto ela só está chegando, não aparece.
#[test]
fn a_mudanca_que_parou_no_meio_aparece_e_pode_ser_arquivada_inteira() {
    let novo = || {
        let (mut a, u, _) = loja(4);
        let mut b = outro_caixa(&a);
        let partes = aplicar_a_tabela(&mut a, &u, 10_000);
        lote_com_cursor(&mut b, &a.dispositivo, &partes[..3]);
        (a, b, partes)
    };
    let conferir = |b: &mut Banco, texto: &str, partes: &[Alteracao], origem: &str| {
        let lista = da_lista(b);
        assert_eq!(lista.len(), 1, "{lista:?}");
        let p = lista[0].clone();
        assert_eq!((p.detalhe.as_str(), p.pode_arquivar, p.o_que.as_str()), (texto, true, "Mudança de preços"));
        assert_eq!((p.texto_motivo.as_str(), p.caixa.as_str()), ("Parou no meio do caminho", "Outro"));
        assert!(p.detalhe.contains("Os preços daqui não mudaram"), "{}", p.detalhe);
        assert!(p.detalhe.contains("\"Reaplicar uma tabela\", em Configurações › Tabelas de preço"), "{}", p.detalhe);
        // Arquivar primeiro: o resto que chegar depois fica arquivado, e não muda por cima o que o gerente acertou.
        assert!(
            p.detalhe.contains("arquive esta mudança primeiro e depois use \"Reaplicar uma tabela\"")
                && p.detalhe.ends_with(", ou a ficha da peça."),
            "{}",
            p.detalhe
        );
        assert_eq!(pendencias_a_olhar(&b.conn).unwrap(), (1, 1), "o aviso também conta");
        assert_eq!(unica_pendente(&b.conn).unwrap().as_deref(), Some(p.alteracao_id.as_str()));
        // Não segura nada: aplicar a tabela aqui funciona, e o preço de outro caixa entra.
        assert_eq!(reaplicar_pendencias(&mut b.conn).unwrap(), 0);
        arquivar_pendencia(&b.conn, &p.alteracao_id, "caixa saiu", "u").unwrap();
        assert_eq!(um::<i64>(b, "SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'arquivada_manual'"), 3);
        assert_eq!((estados(b), pendencias_a_olhar(&b.conn).unwrap()), ((0, 0), (0, 0)));
        assert_eq!(historico_da_troca(&b.conn, 10).unwrap().encerradas[0].caixa, "Outro");
        // O resto, se um dia chegar, fica arquivado junto: a decisão do gerente vale para a mudança inteira.
        let antes = revenda(b);
        aplicar_de(&mut b.conn, &partes[3..], origem, None).unwrap();
        assert_eq!((revenda(b), estados(b)), (antes, (0, 0)));
    };

    // Só chegando: nada para o gerente ver, e não dá para arquivar.
    let (a, mut b, partes) = novo();
    assert!(da_lista(&b).is_empty());
    assert_eq!((pendencias_a_olhar(&b.conn).unwrap(), unica_pendente(&b.conn).unwrap()), ((0, 0), None));
    assert!(arquivar_pendencia(&b.conn, &partes[0].id, "x", "u").is_err());
    let do_caixa = |b: &Banco| {
        caixas_conhecidos(&b.conn).unwrap().into_iter().find(|c| c.dispositivo == a.dispositivo).unwrap().texto
    };
    confirmar_versao_dos_pares(&b);
    assert_eq!(do_caixa(&b), TEXTO_MUDANCA_CHEGANDO);
    envelhecer(&b, 23);
    assert!(da_lista(&b).is_empty(), "o prazo ainda não passou");
    // Perdido (ou desligado): um dia sem chegar mais nada.
    envelhecer(&b, 2);
    assert_eq!(do_caixa(&b), TEXTO_MUDANCA_DESTE_PAROU);
    conferir(&mut b, super::espera::TEXTO_PAROU_SEM_NOTICIA, &partes, &a.dispositivo);

    // Retirado da loja: na hora.
    let (a, mut b, partes) = novo();
    retirar_caixa(&b.conn, &a.dispositivo, "vendido", "Ana").unwrap();
    conferir(&mut b, super::espera::TEXTO_PAROU_SAIU_DA_LOJA, &partes, &a.dispositivo);

    // Voltou de uma cópia: só depois de ele mandar de novo tudo o que tem, sem o resto dela.
    let (a, mut b, partes) = novo();
    super::grupo::recomecou(&b.conn, &a.dispositivo).unwrap();
    assert!(da_lista(&b).is_empty(), "ele ainda pode mandar o resto");
    b.conn.execute("UPDATE sync_par SET completo_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '+1 minute')", []).unwrap();
    conferir(&mut b, super::espera::TEXTO_PAROU_VOLTOU_DE_COPIA, &partes, &a.dispositivo);
}

/// A que parou no meio e não foi arquivada continua podendo entrar: o caixa voltou, e o resto chegou.
#[test]
fn a_mudanca_que_parou_no_meio_ainda_entra_se_o_resto_chegar() {
    let (mut a, u, _) = loja(4);
    let mut b = outro_caixa(&a);
    let partes = aplicar_a_tabela(&mut a, &u, 10_000);
    lote_com_cursor(&mut b, &a.dispositivo, &partes[..3]);
    envelhecer(&b, 48);
    assert_eq!(da_lista(&b).len(), 1);
    // Enquanto isso, o preço digitado em outro caixa não fica preso atrás dela.
    let mut c = outro_caixa(&b);
    let p: String = um(&c, "SELECT id FROM produto WHERE nome = 'Peça 2'");
    let digitada = digitar(&mut c, &p, 1550);
    assert!(aplicar_de(&mut b.conn, &digitada, &c.dispositivo, None).unwrap().novas > 0);
    assert_eq!(revenda(&b)[1], (1550, true));
    lote_com_cursor(&mut b, &a.dispositivo, &partes[3..]);
    assert!(da_lista(&b).is_empty());
    assert_eq!((estados(&b), revenda(&b)[0], revenda(&b)[1]), ((0, 0), (2000, false), (1550, true)));
}

// ---------------------------------------------------------------------------- a pendência de antes de atualizar o Rustinho

/// Chegou antes de atualizar o Rustinho, e o caixa que a mandou não existe mais: depois do prazo, ou da retirada dele, a
/// tela diz a verdade, e o gerente pode arquivar (também a que era de uma versão incompatível). Antes disso, não.
#[test]
fn a_pendencia_de_antes_da_atualizacao_que_nao_volta_pode_ser_arquivada() {
    let (a, _, _) = loja(1);
    let b = {
        let mut b = outro_caixa(&a);
        let mut solta = registro(&a, 0).into_iter().find(|x| x.tabela == "produto").unwrap();
        for (i, motivo) in ["incompativel_esquema", "invalida"].iter().enumerate() {
            solta.id = format!("solta-{i}");
            super::aplicacao::guardar_pendencia(&b.conn, &a.dispositivo, &solta, motivo, "teste").unwrap();
        }
        b.conn.execute("UPDATE sync_pendencia SET esquema = 1", []).unwrap();
        assert!(receber_de_novo(&mut b.conn).unwrap());
        b
    };
    let detalhes = |b: &Banco| da_lista(b).into_iter().map(|p| (p.detalhe, p.pode_arquivar)).collect::<Vec<_>>();
    let espera = super::grupo::TEXTO_PENDENCIA_DE_ANTES.to_string();
    assert_eq!(detalhes(&b), [(espera.clone(), false), (espera, true)], "ainda pode vir de novo");
    assert!(arquivar_pendencia(&b.conn, "solta-0", "x", "u").is_err());
    // As que falham ao reaplicar não empurram o prazo destas para sempre.
    envelhecer(&b, 25);
    let demora = TEXTO_NAO_VOLTA_DEMORA.to_string();
    assert_eq!(detalhes(&b), [(demora.clone(), true), (demora, true)]);
    b.conn.execute("UPDATE sync_pendencia SET atualizado_em = ?1", [tempo::agora()]).unwrap();
    b.conn
        .execute(
            "INSERT INTO sync_par (dispositivo, nome) VALUES (?1, 'Outro') ON CONFLICT DO NOTHING",
            [&a.dispositivo],
        )
        .unwrap();
    config::gravar(&b.conn, &format!("{PREFIXO_RETIRADO}{}", a.dispositivo), "{\"motivo\":\"vendido\"}").unwrap();
    let saiu = TEXTO_NAO_VOLTA_SAIU_DA_LOJA.to_string();
    assert_eq!(detalhes(&b), [(saiu.clone(), true), (saiu, true)]);
    arquivar_pendencia(&b.conn, "solta-0", "não volta", "u").unwrap();
    arquivar_pendencia(&b.conn, "solta-1", "não volta", "u").unwrap();
    assert_eq!(estados(&b), (0, 0));
    assert_eq!(um::<i64>(&b, "SELECT COUNT(*) FROM sync_pendencia WHERE dados IS NOT NULL"), 2, "nada se perde");
}

/// Uma pendência que o banco ainda recusa ganha uma tentativa a cada volta, mas as que esperam ser recebidas de novo não
/// foram tentadas: o prazo delas não recomeça.
#[test]
fn reaplicar_nao_recomeca_o_prazo_das_que_esperam_vir_de_novo() {
    let (a, _, _) = loja(1);
    let mut b = outro_caixa(&a);
    let mut x = registro(&a, 0).into_iter().find(|x| x.tabela == "produto").unwrap();
    x.id = "de-antes".into();
    super::aplicacao::guardar_pendencia(&b.conn, &a.dispositivo, &x, "invalida", "teste").unwrap();
    b.conn.execute("UPDATE sync_pendencia SET esquema = 1, atualizado_em = '2026-01-01T00:00:00Z'", []).unwrap();
    // Recusada pelo banco (o CHECK do tipo), de outro registro.
    let mut ruim = registro(&a, 0).into_iter().find(|x| x.tabela == "tabela_preco").unwrap();
    let mut dados: Value = serde_json::from_str(ruim.dados.as_deref().unwrap()).unwrap();
    dados["nome"] = Value::Null;
    (ruim.id, ruim.dados, ruim.ordem) = ("ruim".into(), Some(dados.to_string()), 99);
    super::aplicacao::guardar_pendencia(&b.conn, &a.dispositivo, &ruim, "erro_aplicacao", "teste").unwrap();
    assert_eq!(reaplicar_pendencias(&mut b.conn).unwrap(), 0);
    let quando = |id: &str| -> (String, i64) {
        b.conn
            .query_row("SELECT atualizado_em, tentativas FROM sync_pendencia WHERE alteracao_id = ?1", [id], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })
            .unwrap()
    };
    assert_eq!(quando("ruim").1, 1, "esta foi tentada");
    assert_eq!(quando("de-antes"), ("2026-01-01T00:00:00Z".to_string(), 0));
}

/// A mesma alteração chega de novo já sem o conteúdo (o outro caixa fez a limpeza do registro dele): a cópia guardada
/// aqui não perde o conteúdo, e o registro segue a cadeia de versões.
#[test]
fn a_copia_guardada_nao_perde_o_conteudo_para_uma_versao_compactada() {
    let (a, _, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let desde = seq_maxima(&a.conn).unwrap();
    a.conn.execute("UPDATE produto SET nome = 'Nome do meio' WHERE id = ?1", [&ids[0]]).unwrap();
    let meio = registro(&a, desde).pop().unwrap();
    super::aplicacao::guardar_pendencia(&b.conn, &a.dispositivo, &meio, "invalida", "teste").unwrap();
    b.conn.execute("UPDATE sync_pendencia SET esquema = 1", []).unwrap();
    receber_de_novo(&mut b.conn).unwrap();
    a.conn.execute("UPDATE produto SET nome = 'Nome novo' WHERE id = ?1", [&ids[0]]).unwrap();
    compactar(&a.conn).unwrap();
    let lista = registro(&a, desde);
    assert!(lista[0].compactada && lista[0].dados.is_none() && lista[0].id == meio.id);
    aplicar_de(&mut b.conn, &lista, &a.dispositivo, None).unwrap();
    let guardado = |b: &Banco| -> String { um(b, "SELECT COALESCE(dados, '') FROM sync_pendencia WHERE seq > 0") };
    let copia = |b: &Banco| -> String {
        b.conn
            .query_row("SELECT COALESCE(dados, '') FROM sync_pendencia WHERE alteracao_id = ?1", [&meio.id], |l| {
                l.get(0)
            })
            .unwrap()
    };
    assert!(copia(&b).contains("Nome do meio"), "{}", guardado(&b));
    while reaplicar_pendencias(&mut b.conn).unwrap() > 0 {}
    assert_eq!(estados(&b), (0, 0));
    assert_eq!(um::<String>(&b, "SELECT nome FROM produto"), "Nome novo");
    assert!(copia(&b).contains("Nome do meio"), "resolvida, com o conteúdo que chegou");
}

// ------------------------------------------------------------------------------------------------------------- as provas

/// FALHA-03 com a mudança que ainda chega: o registro que falta está guardado, à espera do resto dela. A referência a ele
/// continua esperando, mesmo com todos os caixas já tendo entregado tudo; não vira "inconsistente".
#[test]
fn a_referencia_ao_que_espera_nao_vira_inconsistente() {
    let (mut a, _, _) = loja(1);
    let mut b = outro_caixa(&a);
    let desde = seq_maxima(&a.conn).unwrap();
    // A peça nova chega numa mudança inteira; o apelido dela (ou outro registro que aponta para ela), solto.
    let d = a.dispositivo.clone();
    let mut id = String::new();
    let u: String = um(&a, "SELECT id FROM usuario");
    mudanca(&mut a, |c| {
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Peça nova".into();
        f.custo = "10,00".into();
        id = produtos::salvar(c, &d, &u, &f).unwrap();
    });
    a.conn.execute("UPDATE produto_preco SET preco = 1500 WHERE produto_id = ?1 AND tabela = 2", [&id]).unwrap();
    let lista = registro(&a, desde);
    let (grupo, solta): (Vec<_>, Vec<_>) = lista.into_iter().partition(|x| x.marca.total > 0);
    assert!(!solta.is_empty() && grupo.iter().any(|x| x.tabela == "produto"));
    lote_com_cursor(&mut b, &a.dispositivo, &grupo[..grupo.len() - 1]);
    aplicar_de(&mut b.conn, &solta, &a.dispositivo, None).unwrap();
    assert_eq!(um::<i64>(&b, "SELECT COUNT(*) FROM produto WHERE nome = 'Peça nova'"), 0);
    let esperando = |b: &Banco| (registrar_referencias(&b.conn).unwrap().quebradas, estados(b).0 > 0);
    assert_eq!(esperando(&b), (0, true));
    b.conn.execute("UPDATE sync_referencia SET desde = '2026-01-01T00:00:00Z'", []).unwrap();
    b.conn.execute("UPDATE sync_par SET completo_em = '2026-06-01T00:00:00Z'", []).unwrap();
    assert_eq!(esperando(&b), (0, true), "o registro que falta chegou, só espera o resto da mudança");
    assert_eq!(um::<String>(&b, "SELECT DISTINCT estado FROM sync_referencia"), "esperando");
    lote_com_cursor(&mut b, &a.dispositivo, &grupo[grupo.len() - 1..]);
    registrar_referencias(&b.conn).unwrap();
    assert_eq!(um::<i64>(&b, "SELECT COUNT(*) FROM sync_referencia"), 0);
}

/// As histórias da mudança que só entra inteira valem também para a grande, que entra fora do lote.
#[test]
fn a_mudanca_grande_passa_pelas_mesmas_historias() {
    let _grandes = todas_sao_grandes();
    a_mudanca_so_entra_inteira_em_qualquer_ordem_de_chegada();
    queda_no_meio_reinicio_e_o_resto_por_um_terceiro_caixa();
    a_espera_de_um_caixa_que_voltou_do_backup_nao_segura_a_troca();
    membro_invalido_no_meio_guarda_a_mudanca_toda();
    o_resto_de_uma_mudanca_arquivada_tambem_fica_arquivado();
    dependencia_pendente_segura_a_mudanca_toda();
    lote_desfeito_por_outra_alteracao_nao_perde_a_mudanca();
    a_limpeza_conserva_as_partes_e_a_versao_que_vale();
    pendencia_de_outra_estrutura_e_recebida_de_novo();
}

// O ataque do revisor independente (23/12/2026): três caixas mexem ao acaso (tabela, preço digitado, peça que volta a
// acompanhar, peça nova, diferença resolvida, limpeza do registro) e trocam aos pedaços; no fim, tudo se encontra.

/// Uma sorte que se repete: a mesma semente, a mesma história.
struct Sorte(u64);

impl Sorte {
    fn ate(&mut self, m: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % m
    }
}

/// O caixa `para` pede ao `de` o que ainda não recebeu, até `limite`. Zero: não havia nada. Nunca fica no registro (o que
/// um terceiro caixa recebe) só uma parte de uma mudança.
fn puxar(caixas: &mut [Banco], de: usize, para: usize, limite: i64) -> usize {
    let origem = caixas[de].dispositivo.clone();
    let cursor: i64 = caixas[para]
        .conn
        .query_row("SELECT COALESCE((SELECT cursor FROM sync_par WHERE dispositivo = ?1), 0)", [&origem], |l| l.get(0))
        .unwrap();
    let (lista, _) = alteracoes_desde(&caixas[de].conn, cursor, limite).unwrap();
    if lista.is_empty() {
        return 0;
    }
    let novas = lote_com_cursor(&mut caixas[para], &origem, &lista).novas;
    let pela_metade: i64 = um(
        &caixas[para],
        "SELECT COUNT(*) FROM (SELECT 1 FROM alteracao WHERE grupo_total > 0
                                GROUP BY operacao_id HAVING COUNT(*) <> MAX(grupo_total))",
    );
    assert_eq!(pela_metade, 0, "uma mudança entrou pela metade");
    novas + 1
}

/// Cada preço da tabela é o da versão que vale no registro.
fn conferir_precos_com_o_registro(b: &Banco, quem: &str) {
    let diferentes: String = um(
        b,
        "SELECT json_group_array(json_array(p.produto_id, p.tabela, p.preco, p.protegido, p.geracao, v.dados))
           FROM produto_preco p
           JOIN alteracao v ON v.id = (SELECT id FROM alteracao
                                        WHERE tabela = 'produto_preco' AND chave = json_array(p.produto_id, p.tabela)
                                          AND compactada = 0
                                        ORDER BY precedencia DESC, ordem DESC, id DESC LIMIT 1)
          WHERE v.dados IS NULL OR json_extract(v.dados, '$.preco') IS NOT p.preco
             OR COALESCE(json_extract(v.dados, '$.protegido'), 0) <> p.protegido
             OR COALESCE(json_extract(v.dados, '$.geracao'), 0) <> p.geracao",
    );
    assert_eq!(diferentes, "[]", "{quem}: o preço não é o da versão que vale");
}

fn tres_caixas_ao_acaso(semente: u64, passos: u64) {
    let mut s = Sorte(semente.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let (a, u, mut pecas) = loja(2);
    let (b, c) = (outro_caixa(&a), outro_caixa(&a));
    let mut caixas = [a, b, c];
    let mut novas = 0;
    for _ in 0..passos {
        let i = s.ate(3) as usize;
        let op = s.ate(16);
        let p = pecas[s.ate(pecas.len() as u64) as usize].clone();
        let tem: bool = caixas[i]
            .conn
            .query_row("SELECT EXISTS (SELECT 1 FROM produto WHERE id = ?1)", [&p], |l| l.get(0))
            .unwrap();
        match op {
            0 => {
                let lucro = 5000 + 1000 * s.ate(9) as i64;
                aplicar_a_tabela(&mut caixas[i], &u, lucro);
            }
            1 if tem => {
                digitar(&mut caixas[i], &p, 1000 + 100 * s.ate(50) as i64);
            }
            2 if tem => {
                let d = caixas[i].dispositivo.clone();
                mudanca(&mut caixas[i], |c| {
                    if let Ok(plano) = Plano::acompanhar(c, &p) {
                        let _ = plano.gravar(c, &d, &u, Instant::now(), precos::PRAZO);
                    }
                });
            }
            3 if tem => {
                caixas[i].conn.execute("UPDATE produto SET nome = nome || 'x' WHERE id = ?1", [&p]).unwrap();
            }
            4 if novas < 3 => {
                novas += 1;
                let d = caixas[i].dispositivo.clone();
                mudanca(&mut caixas[i], |c| {
                    let mut f = produtos::ficha_nova(c).unwrap();
                    f.nome = format!("Nova {novas}");
                    f.codigo = format!("N-{novas}{i}");
                    f.custo = "10,00".into();
                    pecas.push(produtos::salvar(c, &d, &u, &f).unwrap());
                });
            }
            5 => {
                let lista = conflitos(&caixas[i].conn).unwrap();
                let abertos: Vec<i64> = lista.iter().filter(|k| k.resolvido.is_empty()).map(|k| k.id).collect();
                if !abertos.is_empty() {
                    let id = abertos[s.ate(abertos.len() as u64) as usize];
                    let _ = resolver_conflito(&caixas[i].conn, id, s.ate(2) == 0, &u);
                }
            }
            6 => {
                compactar(&caixas[i].conn).unwrap();
            }
            7 => {
                reaplicar_pendencias(&mut caixas[i].conn).unwrap();
            }
            _ => {
                let j = (i + 1 + s.ate(2) as usize) % 3;
                puxar(&mut caixas, i, j, 1 + s.ate(9) as i64);
            }
        }
    }
    for _ in 0..60 {
        let mut n = 0;
        for (i, j) in [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)] {
            while let k @ 1.. = puxar(&mut caixas, i, j, 200) {
                n += k;
            }
        }
        for c in &mut caixas {
            n += reaplicar_pendencias(&mut c.conn).unwrap();
        }
        if n == 0 {
            break;
        }
    }
    let nomes = |b: &Banco| -> String {
        um(b, "SELECT json_group_array(json_array(id, nome, custo)) FROM (SELECT * FROM produto ORDER BY id)")
    };
    for (k, c) in caixas.iter().enumerate() {
        let quem = format!("semente {semente}, caixa {k}");
        conferir_precos_com_o_registro(c, &quem);
        assert_eq!(estados(c), (0, 0), "{quem}: alguma mudança parou");
        assert_eq!((retrato(c), nomes(c)), (retrato(&caixas[0]), nomes(&caixas[0])), "{quem}: diferente do primeiro");
    }
}

#[test]
fn tres_caixas_ao_acaso_terminam_iguais() {
    for semente in 1..=4 {
        tres_caixas_ao_acaso(semente, 80);
    }
}

#[test]
fn tres_caixas_ao_acaso_terminam_iguais_com_mudancas_grandes() {
    let _grandes = todas_sao_grandes();
    for semente in 5..=8 {
        tres_caixas_ao_acaso(semente, 80);
    }
}

// ------------------------------------------------------------------------------------------ quem faz a mudança (a origem)

/// A numeração feita por trechos: as que ficam de fora (configurações, pessoas) no começo, no meio, seguidas e no fim não
/// contam, e as outras ficam com as posições de 1 ao total, na ordem em que foram feitas. Também se as alterações da
/// mudança não estiverem seguidas no registro.
#[test]
fn a_numeracao_por_trechos_pula_so_o_que_fica_de_fora() {
    let (mut a, _, ids) = loja(1);
    let categoria = |c: &Connection, id: &str| {
        c.execute("INSERT INTO categoria (id, tipo, nome, atualizado_em) VALUES (?1, 'despesa', ?1, '2026')", [id])
            .unwrap();
    };
    for buraco in [false, true] {
        let marca = if buraco { "b" } else { "a" };
        let lista = mudanca(&mut a, |c| {
            let de_fora = |v: &str| config::gravar(c, "loja_nome", &format!("{marca}{v}")).unwrap();
            de_fora("1");
            categoria(c, &format!("{marca}-1"));
            de_fora("2");
            de_fora("3");
            categoria(c, &format!("{marca}-2"));
            c.execute("UPDATE produto_preco SET preco = preco + 100 WHERE produto_id = ?1 AND tabela = 2", [&ids[0]])
                .unwrap();
            if buraco {
                c.execute(
                    "UPDATE alteracao SET operacao_id = 'outra' WHERE chave = json_array(?1)",
                    [format!("{marca}-1")],
                )
                .unwrap();
            }
            de_fora("4");
        });
        let marcas: Vec<(&str, i64, i64)> =
            lista.iter().map(|x| (x.tabela.as_str(), x.marca.posicao, x.marca.total)).collect();
        let fora = ("config", 0, 0);
        let esperado = if buraco {
            vec![fora, ("categoria", 0, 0), fora, fora, ("categoria", 1, 2), ("produto_preco", 2, 2), fora]
        } else {
            vec![fora, ("categoria", 1, 3), fora, fora, ("categoria", 2, 3), ("produto_preco", 3, 3), fora]
        };
        assert_eq!(marcas, esperado, "buraco: {buraco}");
    }
}

/// Aplicar uma tabela em toda a loja cabe no prazo da tela. O trabalho do banco por peça, na origem (preço, registro da
/// troca, auditoria da peça e numeração) fica no que é hoje, com pouca folga (medido com 600 peças; a numeração de antes,
/// que contava e ordenava as alterações uma a uma, passava disso).
#[test]
fn aplicar_uma_tabela_na_origem_custa_pouco_por_peca() {
    let trabalho = |pecas: i64| {
        let (mut a, u, _) = loja(1);
        muitas_pecas(&a, pecas);
        aplicar_a_tabela(&mut a, &u, 9000);
        instrucoes(&mut a, |a| {
            let d = a.dispositivo.clone();
            let tx = a.conn.transaction().unwrap();
            tx.execute("UPDATE tabela_preco SET lucro_padrao = 10000 WHERE numero = 2", []).unwrap();
            Plano::reaplicar(&tx, REVENDA, false).unwrap().gravar(&tx, &d, &u, Instant::now(), precos::PRAZO).unwrap();
            crate::dados::operacao_inteira::numerar(&tx).unwrap();
            tx.commit().unwrap();
        })
    };
    let (menor, maior) = (trabalho(600), trabalho(1200));
    println!("na origem, centenas de operações do banco: 600 peças {menor}, 1200 peças {maior}");
    assert!(maior * 10 < menor * 23, "o dobro de peças, o dobro do trabalho: {menor} e {maior}");
    assert!(menor < TRABALHO_NA_ORIGEM, "600 peças: {menor}");
}

/// Centenas de operações do banco para 600 peças.
const TRABALHO_NA_ORIGEM: u64 = 4300;

/// Mais `pecas` peças de custo R$ 10,00 que acompanham as tabelas.
pub(super) fn muitas_pecas(a: &Banco, pecas: i64) {
    a.conn
        .execute(
            "WITH RECURSIVE k (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM k WHERE i < ?1)
             INSERT INTO produto (id, codigo, nome, custo, criado_em, atualizado_em, dispositivo)
             SELECT 'p' || i, CAST(1000 + i AS TEXT), 'Peça ' || i, 1000, '2026', '2026', 'd' FROM k",
            [pecas],
        )
        .unwrap();
}

/// O banco de volume (50 mil peças, 100 mil partes): a loja vende o tempo todo enquanto a mudança chega e entra.
#[test]
#[ignore = "medida: 50 mil peças"]
fn medir_a_venda_durante_50_mil_precos() {
    let pasta = Pasta::nova("volume");
    let (mut s, p) = balcao(&pasta.banco());
    let mut a = Banco::em_memoria().unwrap();
    levar(s.banco_para_teste(), &mut a);
    let u: String = um(&a, "SELECT id FROM usuario");
    muitas_pecas(&a, 50_000);
    let origem = a.dispositivo.clone();
    levar(&a, s.banco_para_teste());
    let t = Instant::now();
    let partes = mudanca(&mut a, |c| {
        c.execute("UPDATE tabela_preco SET lucro_padrao = 10000 WHERE numero = 2", []).unwrap();
        let prazo = Duration::from_secs(600);
        Plano::reaplicar(c, REVENDA, false).unwrap().gravar(c, "d", &u, Instant::now(), prazo).unwrap();
    });
    println!("na origem: {} partes em {:?}", partes.len(), t.elapsed());
    let caminho = pasta.banco();
    let entrou = Arc::new(AtomicBool::new(false));
    let acabou = entrou.clone();
    let fundo = thread::spawn(move || {
        let mut conn = abrir_conexao(&caminho).unwrap();
        ganchos_de_teste::ANTES_DE_GRAVAR_A_GRANDE
            .with(|g| *g.borrow_mut() = Some(Box::new(|_| println!("começou a gravar a mudança"))));
        let t = Instant::now();
        let (mut maior_lote, mut ultimo) = (Duration::ZERO, Duration::ZERO);
        for l in partes.chunks(LOTE as usize) {
            maior_lote = maior_lote.max(ultimo);
            let t = Instant::now();
            aplicar_de(&mut conn, l, &origem, None).unwrap();
            ultimo = t.elapsed();
        }
        println!("chegou em {:?}; maior lote de espera {maior_lote:?}; o último {ultimo:?}", t.elapsed());
        let mut voltas = 0;
        while conn
            .query_row("SELECT EXISTS (SELECT 1 FROM sync_pendencia WHERE estado = 'esperando')", [], |l| l.get(0))
            .unwrap()
        {
            thread::sleep(Duration::from_secs(4));
            let t = Instant::now();
            let n = super::grupo::entrar_as_que_chegaram(&mut conn).unwrap();
            voltas += 1;
            println!("volta {voltas}: entraram {n} em {:?}", t.elapsed());
        }
        acabou.store(true, Ordering::Relaxed);
    });
    let mut vendas: Vec<Duration> = Vec::new();
    // Uma venda a cada poucos segundos: numa das pausas, a mudança cabe.
    let mut pausa = Duration::from_secs(2);
    while !entrou.load(Ordering::Relaxed) {
        thread::sleep(pausa);
        let t = Instant::now();
        let r = vender(&mut s, &p);
        assert_eq!(r["ok"], true, "venda recusada depois de {:?}: {r}", t.elapsed());
        vendas.push(t.elapsed());
        pausa = (pausa * 11 / 10).min(Duration::from_secs(60));
    }
    fundo.join().unwrap();
    vendas.sort();
    println!(
        "{} vendas, nenhuma recusada; a do meio {:?}, a mais demorada {:?}",
        vendas.len(),
        vendas[vendas.len() / 2],
        vendas.last().unwrap()
    );
    let t = Instant::now();
    let limpas = compactar(&s.banco_para_teste().conn).unwrap();
    println!("a limpeza do registro: {limpas} versões velhas, em {:?}", t.elapsed());
    let t = Instant::now();
    compactar(&s.banco_para_teste().conn).unwrap();
    println!("a limpeza sem nada para limpar (só a procura): {:?}", t.elapsed());
    let certos: i64 = um(
        s.banco_para_teste(),
        "SELECT COUNT(*) FROM produto_preco WHERE tabela = 2 AND preco = 2000 AND produto_id LIKE 'p%'",
    );
    assert_eq!(certos, 50_000);
}
