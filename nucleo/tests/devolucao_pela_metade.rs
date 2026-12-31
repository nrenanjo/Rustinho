//! BUG-20261224-D2VP: a devolução (e o lançamento da compra) que ainda está chegando de outro computador.
//!
//! A troca de dados leva uma operação grande em mais de um lote. Enquanto ela chega, o outro computador não a mostra pela
//! metade e não deixa devolver a mesma venda de novo; se o resto nunca chegar, o gerente resolve e a venda fica livre.
//! Computadores de mentira trocando as alterações à mão, para cortar a chegada em cada ponto possível.

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::recuperacao::{self, GuardarEntrada};
use rustinho_nucleo::sync::{self, Alteracao};
use rustinho_nucleo::{
    caixa, cheques, comissoes, compras, devolucoes, estoque, operacoes, pagar, pessoas, produtos, receber, usuarios,
    vendas,
};
use serde_json::{json, Value};

#[path = "devolucao_pela_metade/avisos.rs"]
mod avisos;
#[path = "devolucao_pela_metade/descartar.rs"]
mod descartar;
#[path = "devolucao_pela_metade/desfazer.rs"]
mod desfazer;
#[path = "devolucao_pela_metade/venda.rs"]
mod venda;

const CHEGANDO: &str = "Há uma devolução desta venda chegando do outro computador. Nada do que você preencheu se \
                        perdeu: tente de novo em instantes. Se demorar, veja se o outro computador está ligado.";
const COM_O_GERENTE: &str = "Uma devolução desta venda, feita em outro computador, ainda não entrou inteira aqui. O \
                             gerente vê o que fazer em Configurações › Simultaneidade › Caixas, nas pendências da troca de dados.";
const NAO_ENTROU: &str = "Uma devolução desta venda, feita em outro computador, não pôde entrar aqui. Nos outros \
                          computadores ela vale: o que mais for preciso nesta venda, faça por lá.";
const RECEBER_POR_LA: &str =
    "Uma devolução de uma compra deste cliente, feita em outro computador, não pôde entrar aqui, \
                              e ela muda o que ele deve. Nos outros computadores ela vale: receba esta parcela por lá.";
const COMPRA_ARQUIVADA: &str =
    "Esta compra foi lançada em outro computador, mas o lançamento parou no meio do caminho e foi arquivado. Para ela \
     não ficar diferente nos outros computadores, aqui ela não pode ser mudada nem descartada, só lançada, em Compras. \
     Se você não quer ficar com ela, lance a compra aqui e depois a estorne: as peças e as contas dela saem. Se o resto \
     do outro lançamento chegar, o gerente é avisado.";
const COMPRA_CHEGANDO: &str =
    "Esta compra já foi lançada em outro computador, e o lançamento está chegando aqui. Em instantes ela aparece lançada. \
     Se demorar, veja se o outro computador está ligado.";
const COMPRA_COM_O_GERENTE: &str =
    "Esta compra foi lançada em outro computador, e o lançamento ainda não entrou inteiro aqui. O gerente vê o que fazer \
     em Configurações › Simultaneidade › Caixas, nas pendências da troca de dados.";

struct Tudo;
impl rustinho_nucleo::despacho::Acesso for Tudo {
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

/// O comando da tela, com a chave que ela manda. A recusa volta como a pessoa a lê.
fn comandar(b: &mut Banco, u: &str, cmd: &str, chave: &str, d: Value) -> Result<Value, String> {
    let atender = [
        vendas::COMANDOS,
        compras::COMANDOS,
        devolucoes::COMANDOS,
        receber::COMANDOS,
        pagar::COMANDOS,
        cheques::COMANDOS,
    ]
    .into_iter()
    .flatten()
    .find(|c| c.nome == cmd)
    .unwrap()
    .funcao;
    let op = operacoes::identificar(cmd, chave, u, &d);
    let mut acesso = Tudo;
    let mut p = rustinho_nucleo::despacho::Pedido::novo(&mut b.conn, &b.dispositivo, u, true, false, None, &mut acesso)
        .com_operacao(Some(op));
    atender(&mut p, d).map_err(|e| e.to_string())
}

fn contar(b: &Banco, sql: &str) -> i64 {
    b.conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

fn ultima(b: &Banco) -> i64 {
    contar(b, "SELECT COALESCE(MAX(seq), 0) FROM alteracao")
}

/// Tudo o que este computador tem para mandar depois de `desde`, na ordem.
fn registro(b: &Banco, mut desde: i64) -> Vec<Alteracao> {
    let mut tudo = Vec::new();
    loop {
        let (lista, mais) = sync::alteracoes_desde(&b.conn, desde, 500).unwrap();
        desde = lista.last().map_or(desde, |a| a.seq);
        tudo.extend(lista);
        if !mais {
            return tudo;
        }
    }
}

fn levar(de: &Banco, para: &mut Banco) -> usize {
    let mut novas = 0;
    for lote in registro(de, 0).chunks(200) {
        novas += sync::aplicar(&mut para.conn, lote).unwrap();
    }
    sync::verificar_depois(&para.conn).unwrap();
    novas
}

/// Todos com todos, até ninguém ter mais nada de novo.
fn trocar(caixas: &mut [&mut Banco]) {
    for _ in 0..8 {
        let mut novas = 0;
        for i in 0..caixas.len() {
            for j in 0..caixas.len() {
                if i != j {
                    let (menor, maior) = (i.min(j), i.max(j));
                    let (e, d) = caixas.split_at_mut(maior);
                    let (de, para) = if i < j { (&*e[menor], &mut *d[0]) } else { (&*d[0], &mut *e[menor]) };
                    novas += levar(de, para);
                }
            }
        }
        if novas == 0 {
            return;
        }
    }
    panic!("os computadores não pararam de trocar");
}

/// As tabelas que viajam, iguais nos dois computadores.
fn iguais(a: &Banco, b: &Banco, onde: &str) {
    let (x, y) = (sync::resumo_das_tabelas(&a.conn).unwrap(), sync::resumo_das_tabelas(&b.conn).unwrap());
    let diferentes: Vec<&String> =
        x.as_object().unwrap().iter().filter(|(t, v)| y[t.as_str()] != **v).map(|(t, _)| t).collect();
    assert!(diferentes.is_empty(), "{onde}: diferem em {diferentes:?}");
    for t in ["pendente", "esperando"] {
        let sql = format!("SELECT COUNT(*) FROM sync_pendencia WHERE estado = '{t}'");
        assert_eq!((contar(a, &sql), contar(b, &sql)), (0, 0), "{onde}: {t}");
    }
}

/// Um computador da mesma loja, já em dia, com o caixa dele aberto.
fn outro_caixa(base: &[Alteracao], u: &str, nome: &str) -> Banco {
    let mut b = Banco::em_memoria().unwrap();
    for lote in base.chunks(200) {
        sync::aplicar(&mut b.conn, lote).unwrap();
    }
    caixa::abrir(&b.conn, &b.dispositivo, u, nome, "5000").unwrap();
    b
}

fn peca(b: &Banco, u: &str) -> String {
    let mut f = produtos::ficha_nova(&b.conn).unwrap();
    f.nome = "Correia de exemplo".into();
    f.estoque_inicial = "5".into();
    f.precos = vec![produtos::PrecoFicha { tabela: 1, preco: "30".into(), ..Default::default() }];
    produtos::salvar(&b.conn, &b.dispositivo, u, &f).unwrap()
}

/// Uma loja com uma venda de 2 unidades (R$ 30,00) de cada uma das `n` peças, que tinham 5 no estoque.
struct Loja {
    a: Banco,
    ana: String,
    bia: String,
    cliente: String,
    venda: String,
    pecas: Vec<String>,
    /// O que os outros computadores já tinham antes da devolução.
    base: Vec<Alteracao>,
}

fn loja(n: usize, destino: &str) -> Loja {
    loja_com_taxa(n, destino, None)
}

fn loja_com_taxa(n: usize, destino: &str, taxa: Option<&str>) -> Loja {
    let mut a = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    let bia = usuarios::criar(&a.conn, &a.dispositivo, "Bia", "balcao-verde-2026", true).unwrap().id;
    let mut f = pessoas::ficha_nova(&a.conn, "cliente").unwrap();
    f.nome = "Cliente de exemplo".into();
    let cliente = pessoas::salvar(&a.conn, &a.dispositivo, &ana, &f).unwrap();
    let pecas: Vec<String> = (0..n).map(|_| peca(&a, &ana)).collect();
    // DIN-16. O item conserva o percentual vigente no momento da venda.
    if let Some(taxa) = taxa {
        usuarios::definir_comissao(&a.conn, &ana, taxa).unwrap();
    }
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "50000").unwrap();
    let total = n as i64 * 60;
    // No crediário, um terço de entrada; o resto é a parcela que a devolução abate.
    let pagamentos = if destino == "crediario" {
        json!([{ "forma": "dinheiro", "valor": (total / 3).to_string() },
               { "forma": "crediario", "valor": (total - total / 3).to_string() }])
    } else {
        json!([{ "forma": "dinheiro", "valor": total.to_string() }])
    };
    let itens: Vec<Value> = pecas.iter().map(|p| json!({ "produtoId": p, "quantidade": "2" })).collect();
    let d = json!({ "trabalhoId": "", "itens": itens, "tabela": 1, "clienteId": cliente, "pagamentos": pagamentos });
    let v = comandar(&mut a, &ana, "venda_concluir", "venda", d).unwrap();
    let venda = v["id"].as_str().unwrap().to_string();
    let base = registro(&a, 0);
    Loja { a, ana, bia, cliente, venda, pecas, base }
}

/// O pedido da tela. `quanto`: as unidades de cada item (`None`: tudo o que este computador ainda deixa devolver).
fn pedido(b: &Banco, venda: &str, destino: &str, quanto: Option<&str>) -> Value {
    let itens: Vec<Value> = devolucoes::da_venda(&b.conn, venda)
        .unwrap()
        .itens
        .iter()
        .map(|i| (i, quanto.map_or(i.pode.clone(), str::to_string)))
        .filter(|(_, q)| q != "0")
        .map(|(i, q)| json!({ "vendaItemId": i.venda_item_id, "quantidade": q, "defeito": false }))
        .collect();
    let resto = if destino == "crediario" { "vale" } else { "" };
    json!({ "vendaId": venda, "itens": itens, "destino": destino, "resto": resto, "motivo": "Peça errada",
            "trabalhoId": "" })
}

/// À mão, com tudo devolvido uma vez: cada peça de volta a 5, e os R$ 60,00 de cada uma no destino certo.
fn conferir_uma_devolucao(b: &Banco, l: &Loja, destino: &str, onde: &str) {
    let n = l.pecas.len() as i64;
    let total = n * 6_000;
    let (vale, dinheiro, abatido) = match destino {
        "vale" => (total, 0, 0),
        "dinheiro" => (0, total, 0),
        _ => (total / 3, 0, total - total / 3),
    };
    assert_eq!(contar(b, "SELECT COUNT(*) FROM devolucao"), 1, "{onde}: devoluções");
    assert_eq!(contar(b, "SELECT COUNT(*) FROM devolucao_item"), n, "{onde}: itens devolvidos");
    assert_eq!(contar(b, "SELECT COALESCE(SUM(valor), 0) FROM vale"), vale, "{onde}: vales");
    assert_eq!(contar(b, "SELECT COALESCE(SUM(dinheiro), 0) FROM devolucao"), dinheiro, "{onde}: dinheiro");
    assert_eq!(contar(b, "SELECT COALESCE(SUM(valor), 0) FROM recebimento_parcela"), abatido, "{onde}: abatido");
    assert_eq!(contar(b, "SELECT COALESCE(SUM(valor - pago), 0) FROM conta_receber_saldo"), 0, "{onde}: a receber");
    for p in &l.pecas {
        assert_eq!(estoque::saldo(&b.conn, p).unwrap(), 5_000, "{onde}: estoque");
    }
    assert_eq!(contar(b, "SELECT COUNT(*) FROM trabalho_conclusao WHERE documento_id = ''"), 0, "{onde}: reservas");
    assert_eq!(contar(b, "SELECT COUNT(*) FROM sync_conflito"), 0, "{onde}: avisos");
}

/// O que a devolução em dobro deixaria, para o teste dizer em números.
fn dobrou(l: &mut Loja, b: &mut Banco, onde: &str) -> ! {
    trocar(&mut [&mut l.a, b]);
    panic!(
        "{onde}: devolveu duas vezes: {} devoluções, {} em vales, {} em dinheiro, {} abatidos; vendidas {} unidades, \
         devolvidas {}",
        contar(&l.a, "SELECT COUNT(*) FROM devolucao"),
        contar(&l.a, "SELECT COALESCE(SUM(valor), 0) FROM vale"),
        contar(&l.a, "SELECT COALESCE(SUM(dinheiro), 0) FROM devolucao"),
        contar(&l.a, "SELECT COALESCE(SUM(crediario), 0) FROM devolucao"),
        contar(&l.a, "SELECT SUM(quantidade) / 1000 FROM venda_item"),
        contar(&l.a, "SELECT SUM(quantidade) / 1000 FROM devolucao_item"),
    )
}

/// Devolver tudo de novo e devolver só o que falta, com a mesma pessoa e com outra: tudo recusado, e nada muda.
fn ninguem_devolve_de_novo(l: &mut Loja, b: &mut Banco, destino: &str, onde: &str) {
    let antes = (ultima(b), contar(b, "SELECT COUNT(*) FROM operacao_feita"));
    let venda = l.venda.clone();
    let inteira = contar(b, "SELECT COUNT(*) FROM devolucao_item") == l.pecas.len() as i64;
    let mut recusas = Vec::new();
    for u in [l.ana.clone(), l.bia.clone()] {
        for quanto in [Some("2"), None] {
            let d = pedido(b, &venda, destino, quanto);
            // A prévia da tela já diz o mesmo, antes de a pessoa confirmar.
            let previa = comandar(b, &u, "devolucao_calcular", "", d.clone()).unwrap();
            for chave in ["devolver", "outra-chave", "outra-chave"] {
                match comandar(b, &u, "devolucao_gravar", chave, d.clone()) {
                    Ok(_) => dobrou(l, b, onde),
                    // A mesma operação, repetida aqui, é reconhecida pela reserva dela, que chegou antes de tudo.
                    Err(e) if chave == "devolver" && e.starts_with("Este trabalho já foi concluído.") => {}
                    Err(e) => recusas.push((e, previa.clone())),
                }
            }
        }
    }
    for (e, previa) in recusas {
        if inteira {
            assert_ne!(e, CHEGANDO, "{onde}: já chegou toda");
        } else {
            assert_eq!((e.as_str(), previa["erro"].as_str().unwrap()), (CHEGANDO, CHEGANDO), "{onde}");
            // E o botão Devolver continua ali, para tentar de novo (`calc.itens` na TelaDevolucao).
            assert!(previa["itens"].as_i64().unwrap() > 0, "{onde}: {previa}");
        }
    }
    let r = comandar(b, &l.ana, "venda_cancelar", "cancelar", json!({ "id": venda, "motivo": "Engano" }));
    let texto = r.expect_err("a venda devolvida não se cancela");
    assert!(inteira || texto == CHEGANDO, "{onde}: {texto}");
    assert_eq!((ultima(b), contar(b, "SELECT COUNT(*) FROM operacao_feita")), antes, "{onde}: nada foi gravado");
}

/// Aqui a devolução não aparece pela metade: ou nada dela, ou tudo.
fn nada_ou_tudo(b: &Banco, l: &Loja, onde: &str) {
    let itens = contar(b, "SELECT COUNT(*) FROM devolucao_item");
    let n = l.pecas.len() as i64;
    assert!(itens == 0 || itens == n, "{onde}: apareceram {itens} de {n} itens");
    let voltou = contar(b, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'devolucao'");
    let outros = contar(b, "SELECT COUNT(*) FROM devolucao") * n;
    assert_eq!((voltou, outros), (itens, itens), "{onde}: o estoque e a devolução andam juntos");
    if itens == 0 {
        assert_eq!(contar(b, "SELECT (SELECT COUNT(*) FROM vale) + (SELECT COUNT(*) FROM recebimento)"), 0, "{onde}");
    }
}

/// O caso da revisão, com os lotes de verdade: 110 itens, e o resto que falta devolvido no outro computador.
#[test]
fn a_devolucao_de_110_itens_nao_se_repete_no_outro_computador() {
    let mut l = loja(110, "vale");
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    sync::compactar(&l.a.conn).unwrap();
    let (lote, mais) = sync::alteracoes_desde(&l.a.conn, desde, 200).unwrap();
    assert!(mais && lote.len() == 200, "a devolução precisa passar de um lote");
    sync::aplicar(&mut b.conn, &lote).unwrap();
    ninguem_devolve_de_novo(&mut l, &mut b, "vale", "110 itens");
    nada_ou_tudo(&b, &l, "110 itens");
    trocar(&mut [&mut l.a, &mut b]);
    iguais(&l.a, &b, "110 itens");
    for banco in [&l.a, &b] {
        conferir_uma_devolucao(banco, &l, "vale", "110 itens");
    }
}

/// A chegada cortada em cada ponto, com cada jeito de devolver o valor. O mesmo lote chega de novo, e a conta fecha.
#[test]
fn em_cada_ponto_da_chegada_a_venda_nao_e_devolvida_de_novo() {
    for destino in ["vale", "dinheiro", "crediario"] {
        let mut l = loja(3, destino);
        let desde = ultima(&l.a);
        let d = pedido(&l.a, &l.venda, destino, Some("2"));
        comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
        let op = registro(&l.a, desde);
        assert!(op.len() > 8, "{destino}: {}", op.len());
        let mut pela_metade = 0;
        for corte in 1..op.len() {
            let onde = format!("{destino}, {corte} de {}", op.len());
            let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
            for _ in 0..2 {
                sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
            }
            ninguem_devolve_de_novo(&mut l, &mut b, destino, &onde);
            nada_ou_tudo(&b, &l, &onde);
            pela_metade += i64::from(contar(&b, "SELECT COUNT(*) FROM devolucao") == 0);
            // O resto chega, com uma parte do começo repetida.
            sync::aplicar(&mut b.conn, &op[corte / 2..]).unwrap();
            sync::verificar_depois(&b.conn).unwrap();
            ninguem_devolve_de_novo(&mut l, &mut b, destino, &onde);
            conferir_uma_devolucao(&b, &l, destino, &onde);
        }
        assert!(pela_metade >= op.len() as i64 - 3, "{destino}: {pela_metade}");
        let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
        sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
        trocar(&mut [&mut l.a, &mut b]);
        iguais(&l.a, &b, destino);
        for banco in [&l.a, &b] {
            conferir_uma_devolucao(banco, &l, destino, destino);
        }
    }
}

/// O terceiro computador só fala com o segundo, que ainda não recebeu tudo do primeiro.
#[test]
fn o_terceiro_computador_tambem_espera_a_devolucao_que_o_segundo_ainda_recebe() {
    let mut l = loja(3, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    for corte in 1..op.len() {
        let onde = format!("três caixas, {corte} de {}", op.len());
        let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
        let mut c = outro_caixa(&l.base, &l.ana, "Caixa C");
        sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
        levar(&b, &mut c);
        ninguem_devolve_de_novo(&mut l, &mut c, "vale", &onde);
        nada_ou_tudo(&c, &l, &onde);
        // O que falta chega primeiro ao terceiro, direto; e só depois ao segundo, pelo terceiro.
        sync::aplicar(&mut c.conn, &op[corte..]).unwrap();
        nada_ou_tudo(&c, &l, &onde);
        ninguem_devolve_de_novo(&mut l, &mut c, "vale", &onde);
        trocar(&mut [&mut c, &mut b]);
        for banco in [&b, &c] {
            nada_ou_tudo(banco, &l, &onde);
        }
        trocar(&mut [&mut l.a, &mut b, &mut c]);
        iguais(&l.a, &b, &onde);
        iguais(&b, &c, &onde);
        conferir_uma_devolucao(&c, &l, "vale", &onde);
        l.a = {
            // Cada corte começa com o primeiro computador como estava: só com a devolução dele.
            let mut a = Banco::em_memoria().unwrap();
            for lote in [&l.base[..], &op[..]] {
                sync::aplicar(&mut a.conn, lote).unwrap();
            }
            a
        };
    }
}

/// Devolveu-se uma unidade de cada. Depois que tudo chega, a outra unidade pode voltar por qualquer computador.
#[test]
fn depois_que_chega_toda_o_resto_da_venda_pode_ser_devolvido() {
    let mut l = loja(3, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("1"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    let meio = op.len() / 2;
    sync::aplicar(&mut b.conn, &op[..meio]).unwrap();
    let d = pedido(&b, &l.venda, "vale", Some("1"));
    assert_eq!(comandar(&mut b, &l.bia, "devolucao_gravar", "resto", d.clone()).unwrap_err(), CHEGANDO);
    sync::aplicar(&mut b.conn, &op[meio..]).unwrap();
    // A mesma tela, com a mesma chave: agora vai.
    comandar(&mut b, &l.bia, "devolucao_gravar", "resto", d.clone()).unwrap();
    assert!(comandar(&mut b, &l.bia, "devolucao_gravar", "mais-uma", d).unwrap_err().contains("já foi devolvido todo"));
    trocar(&mut [&mut l.a, &mut b]);
    iguais(&l.a, &b, "o resto");
    for banco in [&l.a, &b] {
        assert_eq!(contar(banco, "SELECT SUM(quantidade) FROM devolucao_item"), 6_000);
        assert_eq!(contar(banco, "SELECT SUM(valor) FROM vale"), 18_000);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM sync_conflito"), 0);
    }
}

/// O programa fecha com a devolução pela metade: ao abrir, ela continua esperando o resto, e a venda continua protegida.
#[test]
fn fechar_no_meio_da_chegada_nao_solta_a_venda_nem_perde_o_que_chegou() {
    let mut l = loja(3, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    let pasta = std::env::temp_dir().join(format!("rustinho-metade-{}", rustinho_nucleo::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let arquivo = pasta.join("rustinho.db");
    {
        let mut b = Banco::abrir(&arquivo).unwrap();
        for lote in l.base.chunks(200).chain([&op[..op.len() / 2]]) {
            sync::aplicar(&mut b.conn, lote).unwrap();
        }
    }
    let mut b = Banco::abrir(&arquivo).unwrap();
    ninguem_devolve_de_novo(&mut l, &mut b, "vale", "reaberto");
    nada_ou_tudo(&b, &l, "reaberto");
    sync::aplicar(&mut b.conn, &op[op.len() / 2..]).unwrap();
    conferir_uma_devolucao(&b, &l, "vale", "reaberto");
    drop(b);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// A devolução com centenas de itens entra fora do lote, na vez dela: até lá, a venda continua protegida.
#[test]
fn a_devolucao_muito_grande_tambem_entra_inteira() {
    let mut l = loja(500, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    let partes = contar(&l.a, "SELECT MAX(grupo_total) FROM alteracao");
    assert!(partes >= 1_000, "precisa passar do limite da mudança grande: {partes}");
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    for (i, lote) in op.chunks(200).enumerate() {
        sync::aplicar(&mut b.conn, lote).unwrap();
        nada_ou_tudo(&b, &l, &format!("lote {i}"));
        ninguem_devolve_de_novo(&mut l, &mut b, "vale", &format!("lote {i}"));
    }
    conferir_uma_devolucao(&b, &l, "vale", "muito grande");
}

/// As horas passam, neste computador, para tudo o que está à espera.
fn passam_horas(b: &Banco, horas: i64) {
    b.conn
        .execute(
            "UPDATE sync_pendencia SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', criado_em, ?1),
                    atualizado_em = strftime('%Y-%m-%dT%H:%M:%SZ', atualizado_em, ?1) WHERE estado = 'esperando'",
            [format!("-{horas} hours")],
        )
        .unwrap();
}

/// O outro computador quebrou e o resto nunca chega: o gerente vê o que houve, arquiva, e a venda fica livre aqui. Nada
/// da devolução que não chegou fica valendo.
#[test]
fn se_o_resto_nunca_chega_o_gerente_resolve_e_a_venda_nao_fica_presa() {
    let mut l = loja(3, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
    let d = pedido(&b, &l.venda, "vale", Some("2"));

    // No mesmo dia ela ainda está chegando, e o gerente não tem o que arquivar.
    passam_horas(&b, 20);
    assert_eq!(comandar(&mut b, &l.bia, "devolucao_gravar", "k", d.clone()).unwrap_err(), CHEGANDO);
    assert!(sync::pendencias_da_troca(&b.conn).unwrap().is_empty());

    passam_horas(&b, 5);
    assert_eq!(comandar(&mut b, &l.bia, "devolucao_gravar", "k", d.clone()).unwrap_err(), COM_O_GERENTE);
    let lista = sync::pendencias_da_troca(&b.conn).unwrap();
    assert_eq!(lista.len(), 1);
    assert_eq!((lista[0].o_que.as_str(), lista[0].pode_arquivar), ("Devolução", true));
    let numero = contar(&b, "SELECT numero FROM venda");
    for trecho in [
        &format!("uma devolução da venda Nº {numero}"),
        "Aqui, o estoque, os vales e a conta do cliente continuam como estavam.",
        "ligue-o: o resto chega sozinho",
        "arquive esta pendência primeiro",
        "vale-troca",
    ] {
        assert!(lista[0].detalhe.contains(trecho), "{trecho}: {}", lista[0].detalhe);
    }

    sync::arquivar_pendencia(&b.conn, &lista[0].alteracao_id, "O computador quebrou", &l.ana).unwrap();
    comandar(&mut b, &l.bia, "devolucao_gravar", "k", d).unwrap();
    conferir_uma_devolucao_so_daqui(&b, &l);

    // Repetir o que já tinha chegado não muda nada.
    sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
    conferir_uma_devolucao_so_daqui(&b, &l);
    let arquivada = sync::pendencias_da_troca(&b.conn).unwrap();
    assert_eq!((arquivada.len(), arquivada[0].estado.as_str()), (1, "arquivada_manual"));
    assert!(arquivada[0].detalhe.ends_with(sync::TEXTO_SE_O_RESTO_CHEGAR), "{}", arquivada[0].detalhe);

    // Se o outro computador voltar assim mesmo, o que ele fez também aconteceu: a loja fica igual nos dois, e o gerente é
    // avisado, nos dois, de que as mesmas peças voltaram duas vezes. Desfeita a que sobrou, tudo se acerta.
    trocar(&mut [&mut l.a, &mut b]);
    iguais(&l.a, &b, "o computador voltou");
    for banco in [&l.a, &b] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM devolucao"), 2);
        let avisos = sync::conflitos(&banco.conn).unwrap();
        assert!(avisos.iter().any(|c| c.o_que == "Peças devolvidas a mais"), "{:?}", textos(&avisos));
        assert_eq!(sync::pendencias_da_troca(&banco.conn).unwrap().len(), 0, "nada mais a arquivar");
    }
    let daqui: String =
        b.conn.query_row("SELECT id FROM devolucao WHERE dispositivo = ?1", [&b.dispositivo], |l| l.get(0)).unwrap();
    let d = json!({ "id": daqui, "motivo": "Devolvida duas vezes" });
    comandar(&mut b, &l.ana, "devolucao_desfazer", "desfazer", d).unwrap();
    trocar(&mut [&mut l.a, &mut b]);
    iguais(&l.a, &b, "desfeita a que sobrou");
    for banco in [&l.a, &b] {
        for p in &l.pecas {
            assert_eq!(estoque::saldo(&banco.conn, p).unwrap(), 5_000);
        }
        assert_eq!(contar(banco, "SELECT SUM(saldo) FROM vale_saldo WHERE cancelado_em IS NULL"), 18_000);
        assert_eq!(sync::conflitos_abertos(&banco.conn).unwrap(), 0);
    }
}

/// Arquivada, a devolução volta a esperar se o outro computador manda mais um pedaço, e a venda volta a ficar protegida.
#[test]
fn a_arquivada_que_volta_a_chegar_protege_a_venda_de_novo() {
    let mut l = loja(3, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    sync::aplicar(&mut b.conn, &op[..1]).unwrap();
    passam_horas(&b, 25);
    arquivar_a_unica(&b, &l.ana, "Devolução");
    sync::aplicar(&mut b.conn, &op[..3]).unwrap();
    ninguem_devolve_de_novo(&mut l, &mut b, "vale", "voltou a chegar");
    sync::aplicar(&mut b.conn, &op[3..]).unwrap();
    conferir_uma_devolucao(&b, &l, "vale", "chegou o resto da arquivada");
    trocar(&mut [&mut l.a, &mut b]);
    iguais(&l.a, &b, "chegou o resto da arquivada");
}

const DE_NOVO: &str = "Devolução que pode ter sido feita duas vezes";

/// O que cada computador mostra ao gerente sobre a venda: (avisos abertos da devolução feita de novo, das peças a mais).
fn avisos_da_venda(b: &Banco) -> (Vec<sync::Conflito>, usize) {
    let avisos = sync::conflitos(&b.conn).unwrap();
    let a_mais = avisos.iter().filter(|c| c.o_que == "Peças devolvidas a mais" && c.resolvido.is_empty()).count();
    (avisos.into_iter().filter(|c| c.o_que == DE_NOVO).collect(), a_mais)
}

/// Uma devolução de uma peça de duas, em cada item, que parou no meio no Caixa B: o gerente a arquiva, e ali a mesma
/// devolução é feita de novo. Depois o resto da primeira chega, em qualquer ordem e em qualquer ponto em que ela parou: as
/// duas valem (não passam das vendidas), e o gerente é avisado, em todos os computadores, de que pode ser a mesma. Desfeita
/// a que sobrou, o aviso se dá por corrigido; se eram peças diferentes, "Entendi" e ele não volta.
#[test]
fn a_devolucao_que_parou_no_meio_e_foi_feita_de_novo_avisa_o_gerente() {
    let partes = {
        let mut l = loja(3, "vale");
        let desde = ultima(&l.a);
        let d = pedido(&l.a, &l.venda, "vale", Some("1"));
        comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
        registro(&l.a, desde).len()
    };
    for corte in 1..partes {
        let onde = format!("parou em {corte} de {partes}");
        let mut l = loja(3, "vale");
        let desde = ultima(&l.a);
        let d = pedido(&l.a, &l.venda, "vale", Some("1"));
        let em_a = comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
        let op = registro(&l.a, desde);
        assert_eq!(op.len(), partes);
        let mut a = std::mem::replace(&mut l.a, Banco::em_memoria().unwrap());
        let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
        let mut c = outro_caixa(&l.base, &l.ana, "Caixa C");
        sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
        passam_horas(&b, 25);
        arquivar_a_unica(&b, &l.ana, "Devolução");
        let d = pedido(&b, &l.venda, "vale", Some("1"));
        let em_b = comandar(&mut b, &l.bia, "devolucao_gravar", "de-novo", d.clone()).unwrap();
        // O mesmo pedido, repetido, não devolve de novo.
        let antes = ultima(&b);
        let repetido = comandar(&mut b, &l.bia, "devolucao_gravar", "de-novo", d).unwrap_err();
        assert!(repetido.starts_with("Este trabalho já foi concluído."), "{onde}: {repetido}");
        assert_eq!(ultima(&b), antes, "{onde}: nada foi gravado");
        sync::verificar_depois(&b.conn).unwrap();
        assert!(avisos_da_venda(&b).0.is_empty(), "{onde}: antes de a primeira chegar, nada a avisar");

        // O resto chega (duas vezes, para ver que o aviso não se repete), e os três trocam tudo.
        sync::aplicar(&mut b.conn, &op[corte..]).unwrap();
        sync::aplicar(&mut b.conn, &op).unwrap();
        sync::verificar_depois(&b.conn).unwrap();
        trocar(&mut [&mut a, &mut b, &mut c]);
        trocar(&mut [&mut a, &mut b, &mut c]);
        iguais(&a, &b, &onde);
        iguais(&a, &c, &onde);
        let numero = contar(&a, "SELECT numero FROM venda");
        for computador in [&a, &b, &c] {
            assert_eq!(contar(computador, "SELECT COUNT(*) FROM devolucao WHERE cancelado_em IS NULL"), 2, "{onde}");
            for p in &l.pecas {
                assert_eq!(estoque::saldo(&computador.conn, p).unwrap(), 5_000, "{onde}: 3 + 1 + 1");
            }
            assert_eq!(contar(computador, "SELECT SUM(valor) FROM vale"), 18_000, "{onde}: R$ 90,00 em cada vale");
            let (de_novo, a_mais) = avisos_da_venda(computador);
            assert_eq!(
                (de_novo.len(), a_mais),
                (1, 0),
                "{onde}: {:?}",
                textos(&sync::conflitos(&computador.conn).unwrap())
            );
            let aviso = &de_novo[0];
            assert!(aviso.resolvido.is_empty() && !aviso.pode_usar, "{onde}");
            for trecho in [
                &format!("venda Nº {numero}"),
                "foi arquivada",
                ": R$ 90,00, a que tinha sido arquivada, e devolução Nº 1 no ",
                ": R$ 90,00, feita depois",
                "Trocas e devoluções",
                "toque em Entendi",
                "Nada foi apagado sozinho",
            ] {
                assert!(aviso.texto.contains(trecho), "{onde}: {trecho}: {}", aviso.texto);
            }
            assert_eq!(sync::conflitos_abertos(&computador.conn).unwrap(), 1, "{onde}");
            assert_eq!(contar(computador, "SELECT COUNT(*) FROM sync_conflito"), 1, "{onde}: um aviso só");
            let par: String = computador.conn.query_row("SELECT perdeu FROM sync_conflito", [], |l| l.get(0)).unwrap();
            let esperado = format!("{},{}", em_a["id"].as_str().unwrap(), em_b["id"].as_str().unwrap());
            assert_eq!(par, esperado, "{onde}: primeiro a que foi arquivada, depois a feita por cima");
            // No Histórico de todos, a devolução feita por cima, com a frase do que houve.
            let historico: Vec<String> = computador
                .conn
                .prepare("SELECT detalhes FROM auditoria WHERE acao = 'venda.devolucao_por_cima'")
                .unwrap()
                .query_map([], |l| l.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            assert_eq!(historico.len(), 1, "{onde}: {historico:?}");
            assert!(
                historico[0].contains(&format!(
                    "da venda Nº {numero}, feita enquanto outra devolução da mesma venda tinha parado no meio do \
                     caminho e estava arquivada"
                )),
                "{onde}: {historico:?}"
            );
        }

        if corte % 2 == 1 {
            // Era a mesma devolução: desfeita a que sobrou, o aviso se corrige em todos.
            let d = json!({ "id": em_b["id"], "motivo": "Feita duas vezes" });
            comandar(&mut b, &l.ana, "devolucao_desfazer", "desfazer", d).unwrap();
            assert_eq!(sync::conflitos_abertos(&b.conn).unwrap(), 0, "{onde}: corrigido na hora");
            trocar(&mut [&mut a, &mut b, &mut c]);
            for computador in [&a, &b, &c] {
                for p in &l.pecas {
                    assert_eq!(estoque::saldo(&computador.conn, p).unwrap(), 4_000, "{onde}: desfeita");
                }
                let aviso = &avisos_da_venda(computador).0[0];
                assert_eq!(aviso.resolvido, "Corrigido: uma das duas devoluções foi desfeita", "{onde}");
                assert_eq!(sync::conflitos_abertos(&computador.conn).unwrap(), 0, "{onde}");
            }
        } else {
            // Eram peças diferentes: o gerente diz que entendeu, num computador só, e o aviso não volta em nenhum.
            sync::resolver_conflito(&c.conn, avisos_da_venda(&c).0[0].id, false, &l.ana).unwrap();
            trocar(&mut [&mut a, &mut b, &mut c]);
            for computador in [&a, &b, &c] {
                sync::verificar_depois(&computador.conn).unwrap();
                assert_eq!(sync::conflitos_abertos(&computador.conn).unwrap(), 0, "{onde}");
                assert_eq!(contar(computador, "SELECT COUNT(*) FROM sync_conflito"), 1, "{onde}: não voltou");
                assert_eq!(contar(computador, "SELECT COUNT(*) FROM devolucao WHERE cancelado_em IS NULL"), 2);
            }
        }
    }
}

/// A devolução feita de novo por cima da arquivada, e uma das duas desfeita antes de o resto da primeira chegar: só uma
/// vale, e o gerente não tem o que conferir. Todos os computadores mostram o mesmo, com as notícias em qualquer ordem: o
/// aviso já corrigido, para a história não ficar em um computador só, e nenhum em aberto. A linha do Histórico também fica
/// em todos.
#[test]
fn a_devolucao_de_novo_ja_desfeita_fica_corrigida_em_todos() {
    let partes = {
        let mut l = loja(3, "vale");
        let desde = ultima(&l.a);
        let d = pedido(&l.a, &l.venda, "vale", Some("1"));
        comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
        registro(&l.a, desde).len()
    };
    for corte in [1, partes / 2, partes - 1] {
        for desfeita_em_b in [true, false] {
            let onde = format!("parou em {corte} de {partes}, desfeita em {}", if desfeita_em_b { "B" } else { "A" });
            let mut l = loja(3, "vale");
            let desde = ultima(&l.a);
            let d = pedido(&l.a, &l.venda, "vale", Some("1"));
            let em_a = comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
            let op = registro(&l.a, desde);
            let mut a = std::mem::replace(&mut l.a, Banco::em_memoria().unwrap());
            let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
            let mut c = outro_caixa(&l.base, &l.ana, "Caixa C");
            sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
            passam_horas(&b, 25);
            arquivar_a_unica(&b, &l.ana, "Devolução");
            let d = pedido(&b, &l.venda, "vale", Some("1"));
            let em_b = comandar(&mut b, &l.bia, "devolucao_gravar", "de-novo", d).unwrap();
            let motivo = "Feita duas vezes";
            if desfeita_em_b {
                let d = json!({ "id": em_b["id"], "motivo": motivo });
                comandar(&mut b, &l.ana, "devolucao_desfazer", "desfazer", d).unwrap();
            } else {
                let d = json!({ "id": em_a["id"], "motivo": motivo });
                comandar(&mut a, &l.ana, "devolucao_desfazer", "desfazer", d).unwrap();
            }
            sync::aplicar(&mut b.conn, &op[corte..]).unwrap();
            sync::verificar_depois(&b.conn).unwrap();
            trocar(&mut [&mut a, &mut b, &mut c]);
            trocar(&mut [&mut a, &mut b, &mut c]);
            iguais(&a, &b, &onde);
            iguais(&a, &c, &onde);
            for (nome, computador) in [("A", &a), ("B", &b), ("C", &c)] {
                let onde = format!("{onde}, no {nome}");
                assert_eq!(
                    contar(computador, "SELECT COUNT(*) FROM devolucao WHERE cancelado_em IS NULL"),
                    1,
                    "{onde}"
                );
                for p in &l.pecas {
                    assert_eq!(estoque::saldo(&computador.conn, p).unwrap(), 4_000, "{onde}: 3 + 1");
                }
                let avisos = textos(&sync::conflitos(&computador.conn).unwrap());
                assert_eq!(sync::conflitos_abertos(&computador.conn).unwrap(), 0, "{onde}: {avisos:?}");
                let (de_novo, a_mais) = avisos_da_venda(computador);
                assert_eq!((de_novo.len(), a_mais), (1, 0), "{onde}: {avisos:?}");
                assert_eq!(de_novo[0].resolvido, "Corrigido: uma das duas devoluções foi desfeita", "{onde}");
                assert_eq!(contar(computador, "SELECT COUNT(*) FROM sync_conflito"), 1, "{onde}: {avisos:?}");
                let historico = "SELECT COUNT(*) FROM auditoria WHERE acao = 'venda.devolucao_por_cima'";
                assert_eq!(contar(computador, historico), 1, "{onde}");
            }
        }
    }
}

/// A devolução feita de novo depois de arquivada, quando passa das peças vendidas, já tem o aviso das peças a mais: um
/// aviso só. E duas devoluções sem nada arquivado (uma peça em cada caixa, sem rede) não são avisadas como repetidas.
#[test]
fn a_devolucao_feita_de_novo_so_tem_um_aviso() {
    let mut l = loja(3, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("1"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
    passam_horas(&b, 25);
    arquivar_a_unica(&b, &l.ana, "Devolução");
    let d = pedido(&b, &l.venda, "vale", None);
    comandar(&mut b, &l.bia, "devolucao_gravar", "tudo", d).unwrap();
    trocar(&mut [&mut l.a, &mut b]);
    for computador in [&l.a, &b] {
        let (de_novo, a_mais) = avisos_da_venda(computador);
        assert_eq!((de_novo.len(), a_mais), (0, 1), "{:?}", textos(&sync::conflitos(&computador.conn).unwrap()));
    }

    let mut l = loja(3, "vale");
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    let (da, db) = (pedido(&l.a, &l.venda, "vale", Some("1")), pedido(&b, &l.venda, "vale", Some("1")));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "em-a", da).unwrap();
    comandar(&mut b, &l.bia, "devolucao_gravar", "em-b", db).unwrap();
    trocar(&mut [&mut l.a, &mut b]);
    for computador in [&l.a, &b] {
        assert_eq!(contar(computador, "SELECT COUNT(*) FROM sync_conflito"), 0);
    }
}

fn textos(avisos: &[sync::Conflito]) -> Vec<String> {
    avisos.iter().map(|c| format!("{}: {}", c.o_que, c.texto)).collect()
}

fn conferir_uma_devolucao_so_daqui(b: &Banco, l: &Loja) {
    let n = l.pecas.len() as i64;
    assert_eq!(contar(b, "SELECT COUNT(*) FROM devolucao"), 1);
    assert_eq!(contar(b, "SELECT COUNT(*) FROM devolucao_item"), n);
    assert_eq!(contar(b, "SELECT SUM(valor) FROM vale"), n * 6_000);
    for p in &l.pecas {
        assert_eq!(estoque::saldo(&b.conn, p).unwrap(), 5_000);
    }
}

/// A devolução chegou inteira, mas uma parte dela não se lê aqui: ela já aconteceu na loja, então a venda não é liberada,
/// nem quando o gerente arquiva. Consertada a parte, tudo entra.
#[test]
fn a_que_chegou_inteira_e_nao_pode_entrar_nao_solta_a_venda() {
    let mut l = loja(3, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let mut op = registro(&l.a, desde);
    let estragadas: Vec<_> = op
        .iter_mut()
        .filter(|a| a.tabela == "estoque_movimento")
        .take(2)
        .map(|a| (a.id.clone(), a.dados.replace("[]".into())))
        .collect();
    assert_eq!(estragadas.len(), 2);
    for arquivar in [false, true] {
        let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
        sync::aplicar(&mut b.conn, &op).unwrap();
        sync::verificar_depois(&b.conn).unwrap();
        nada_ou_tudo(&b, &l, "uma parte estragada");
        let lista = sync::pendencias_da_troca(&b.conn).unwrap();
        let dela: Vec<_> = lista.iter().filter(|p| p.o_que == "Devolução").collect();
        assert_eq!(dela.len(), 1, "{lista:?}");
        let detalhe = &dela[0].detalhe;
        assert!(detalhe.ends_with("O que mais for preciso nesta venda ou nesta compra, faça por lá."), "{detalhe}");
        if arquivar {
            sync::arquivar_pendencia(&b.conn, &dela[0].alteracao_id, "Não quero ver", &l.ana).unwrap();
        }
        // Arquivada, ela continua valendo nos outros computadores: a venda não se solta, e a pessoa sabe onde fazer.
        let recusa = if arquivar { NAO_ENTROU } else { COM_O_GERENTE };
        let antes = ultima(&b);
        let d = pedido(&b, &l.venda, "vale", None);
        assert_eq!(comandar(&mut b, &l.bia, "devolucao_calcular", "", d.clone()).unwrap()["erro"], recusa);
        assert_eq!(comandar(&mut b, &l.bia, "devolucao_gravar", "k", d).unwrap_err(), recusa);
        let cancelar = json!({ "id": l.venda, "motivo": "Engano" });
        assert_eq!(comandar(&mut b, &l.ana, "venda_cancelar", "cancelar", cancelar).unwrap_err(), recusa);
        assert_eq!(ultima(&b), antes, "nada foi gravado");
        if !arquivar {
            // Enquanto falta consertar uma, continua inteira na lista: nenhuma parte dela aparece como resolvida.
            for (id, boa) in &estragadas {
                sync::reaplicar_pendencias(&mut b.conn).unwrap();
                nada_ou_tudo(&b, &l, "falta consertar uma parte");
                assert_eq!(contar(&b, "SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'resolvida'"), 0);
                b.conn
                    .execute("UPDATE sync_pendencia SET dados = ?2 WHERE alteracao_id = ?1", rusqlite::params![id, boa])
                    .unwrap();
            }
            while sync::reaplicar_pendencias(&mut b.conn).unwrap() > 0 {}
            conferir_uma_devolucao(&b, &l, "vale", "consertada");
        }
    }
}

/// O rascunho de onde ela saiu chegou estragado: ele fica à parte, e o dinheiro e o estoque entram assim mesmo.
#[test]
fn um_rascunho_que_nao_se_le_nao_segura_a_devolucao() {
    let mut l = loja(1, "vale");
    let g = GuardarEntrada {
        tipo: "devolucao".into(),
        chave_operacao: "devolver".into(),
        estado: json!({ "motivo": "Peça errada" }),
        ..Default::default()
    };
    let g = recuperacao::guardar(&l.a.conn, &l.a.dispositivo, &l.ana, g).unwrap();
    l.base = registro(&l.a, 0);
    let desde = ultima(&l.a);
    let mut d = pedido(&l.a, &l.venda, "vale", Some("2"));
    d["trabalhoId"] = json!(g.id);
    d["resumoEsperado"] = json!(g.resumo_sha256);
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let mut op = registro(&l.a, desde);
    let rascunho = op.iter_mut().find(|a| a.tabela == "trabalho").expect("a devolução acaba o rascunho");
    rascunho.dados = Some("{estragado".into());
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    sync::aplicar(&mut b.conn, &op).unwrap();
    sync::verificar_depois(&b.conn).unwrap();
    conferir_uma_devolucao(&b, &l, "vale", "rascunho estragado");
}

/// A devolução que está chegando só segura a venda dela.
#[test]
fn a_devolucao_que_chega_nao_segura_outra_venda() {
    let mut l = loja(1, "vale");
    let outra = json!({ "trabalhoId": "", "itens": [{ "produtoId": l.pecas[0], "quantidade": "1" }], "tabela": 1,
                        "clienteId": l.cliente, "pagamentos": [{ "forma": "dinheiro", "valor": "30" }] });
    let outra =
        comandar(&mut l.a, &l.ana, "venda_concluir", "outra", outra).unwrap()["id"].as_str().unwrap().to_string();
    l.base = registro(&l.a, 0);
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
    let d = pedido(&b, &l.venda, "vale", Some("2"));
    assert_eq!(comandar(&mut b, &l.bia, "devolucao_gravar", "k", d).unwrap_err(), CHEGANDO);
    let d = pedido(&b, &outra, "dinheiro", Some("1"));
    comandar(&mut b, &l.bia, "devolucao_gravar", "k2", d).unwrap();
    trocar(&mut [&mut l.a, &mut b]);
    iguais(&l.a, &b, "duas vendas");
    for banco in [&l.a, &b] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM devolucao"), 2);
        assert_eq!(estoque::saldo(&banco.conn, &l.pecas[0]).unwrap(), 5_000);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM sync_conflito"), 0);
    }
}

/// O computador que fez a operação anota a hora dele: ela pode ser de ontem (ficou sem rede), de um mês atrás, ou estar
/// errada para a frente.
fn feita_ha(op: &mut [Alteracao], horas: i64) {
    let relogio = rusqlite::Connection::open_in_memory().unwrap();
    let mudar = |quando: &str| -> String {
        relogio
            .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, ?2)", [quando, &format!("{} hours", -horas)], |l| {
                l.get(0)
            })
            .unwrap()
    };
    for a in op {
        a.quando = mudar(&a.quando);
        if a.tabela == "trabalho_conclusao" {
            let mut v: Value = serde_json::from_str(a.dados.as_deref().unwrap()).unwrap();
            v["feita_em"] = json!(mudar(v["feita_em"].as_str().unwrap()));
            a.dados = Some(v.to_string());
        }
    }
}

/// O que conta é quando a devolução começou a chegar aqui, e não a hora do computador que a fez: a de ontem, que só hoje
/// está chegando, protege a venda igual. Também no terceiro computador, que só soube dela pelo segundo.
#[test]
fn a_devolucao_feita_ontem_e_que_chega_hoje_tambem_nao_se_repete() {
    for (horas, destino) in [(25, "vale"), (25, "dinheiro"), (24 * 30, "crediario"), (-48, "vale")] {
        let mut l = loja(3, destino);
        let desde = ultima(&l.a);
        let d = pedido(&l.a, &l.venda, destino, Some("2"));
        comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
        let mut op = registro(&l.a, desde);
        assert_eq!(op[0].tabela, "trabalho_conclusao", "o aviso vai à frente");
        feita_ha(&mut op, horas);
        for corte in [1, 2, op.len() / 2, op.len() - 1] {
            let onde = format!("{destino}, feita há {horas} h, {corte} de {}", op.len());
            let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
            let mut c = outro_caixa(&l.base, &l.ana, "Caixa C");
            sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
            levar(&b, &mut c);
            for (nome, computador) in [("segundo", &mut b), ("terceiro", &mut c)] {
                let onde = format!("{onde}, no {nome}");
                ninguem_devolve_de_novo(&mut l, computador, destino, &onde);
                nada_ou_tudo(computador, &l, &onde);
            }
            sync::aplicar(&mut b.conn, &op[corte..]).unwrap();
            trocar(&mut [&mut b, &mut c]);
            iguais(&b, &c, &onde);
            for computador in [&b, &c] {
                conferir_uma_devolucao(computador, &l, destino, &onde);
            }
        }
    }
}

fn arquivar_a_unica(b: &Banco, u: &str, o_que: &str) -> sync::Pendencia {
    let lista = sync::pendencias_da_troca(&b.conn).unwrap();
    assert_eq!(lista.len(), 1, "{lista:?}");
    assert_eq!((lista[0].o_que.as_str(), lista[0].pode_arquivar), (o_que, true));
    assert_eq!(sync::unica_pendente(&b.conn).unwrap().as_ref(), Some(&lista[0].alteracao_id), "o aviso abre nela");
    sync::arquivar_pendencia(&b.conn, &lista[0].alteracao_id, "O computador quebrou", u).unwrap();
    lista[0].clone()
}

/// (A retirada, como fica no banco: a tela dela pede a assinatura do gerente.)
fn retirar(b: &Banco, dispositivo: &str) {
    let valor = json!({ "nome": "Caixa A", "motivo": "Quebrou", "por": "", "em": "" }).to_string();
    let chave = format!("caixa_retirado:{dispositivo}");
    b.conn.execute("INSERT INTO config (chave, valor) VALUES (?1, ?2)", [chave, valor]).unwrap();
}

/// O terceiro computador só soube que havia uma devolução (o aviso dela viaja à frente), e o resto nunca veio. A venda
/// não se solta sozinha, por mais que o tempo passe: outro computador pode ainda estar recebendo o resto. O gerente vê a
/// pendência também ali, e só ele solta. O mesmo no computador que a fez, se ele voltou de uma cópia de antes dela.
#[test]
fn quem_so_soube_da_devolucao_so_solta_a_venda_pelo_gerente() {
    for por_que in ["um dia", "saiu da loja", "voltou de uma cópia"] {
        let mut l = loja(3, "vale");
        let desde = ultima(&l.a);
        let d = pedido(&l.a, &l.venda, "vale", Some("2"));
        comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
        let op = registro(&l.a, desde);
        let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
        let mut c = outro_caixa(&l.base, &l.ana, "Caixa C");
        if por_que == "voltou de uma cópia" {
            c.conn.execute("UPDATE config SET valor = ?1 WHERE chave = 'dispositivo_id'", [&l.a.dispositivo]).unwrap();
            c.dispositivo.clone_from(&l.a.dispositivo);
        }
        sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
        for lote in registro(&b, 0).chunks(200) {
            sync::aplicar_de(&mut c.conn, lote, &b.dispositivo, None).unwrap();
        }
        let d = pedido(&c, &l.venda, "vale", Some("2"));
        let tentar = |c: &mut Banco| comandar(c, &l.bia, "devolucao_gravar", "k", d.clone());
        assert_eq!(tentar(&mut c).unwrap_err(), CHEGANDO, "{por_que}");
        if por_que == "saiu da loja" {
            // Quem fez a devolução saiu, mas o segundo computador ainda pode completá-la.
            retirar(&c, &l.a.dispositivo);
            assert_eq!(tentar(&mut c).unwrap_err(), CHEGANDO, "{por_que}");
            assert!(sync::pendencias_da_troca(&c.conn).unwrap().is_empty());
            retirar(&c, &b.dispositivo);
        } else {
            passam_horas(&c, 20);
            assert_eq!(tentar(&mut c).unwrap_err(), CHEGANDO, "{por_que}");
            assert!(sync::pendencias_da_troca(&c.conn).unwrap().is_empty());
            passam_horas(&c, 24 * 60);
        }
        assert_eq!(tentar(&mut c).unwrap_err(), COM_O_GERENTE, "{por_que}");
        assert_eq!(sync::pendencias_a_olhar(&c.conn).unwrap(), (1, 1), "{por_que}");
        let pendencia = arquivar_a_unica(&c, &l.ana, "Devolução");
        assert!(pendencia.detalhe.contains("uma devolução da venda Nº"), "{}", pendencia.detalhe);
        tentar(&mut c).unwrap_or_else(|e| panic!("{por_que}: {e}"));
        conferir_uma_devolucao_so_daqui(&c, &l);
    }
}

/// Enquanto a devolução que abate o crediário chega, a parcela ainda aparece em aberto: receber por ela agora cobraria o
/// cliente de novo.
#[test]
fn a_parcela_que_a_devolucao_abate_nao_e_recebida_no_meio_da_chegada() {
    let mut l = loja(3, "crediario");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "crediario", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    for corte in 1..op.len() {
        let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
        sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
        let antes = ultima(&b);
        let d = json!({ "clienteId": l.cliente, "contas": [], "valor": "", "forma": "dinheiro", "trabalhoId": "" });
        let r = comandar(&mut b, &l.bia, "receber_baixar", "receber", d.clone());
        assert!(r.is_err(), "corte {corte}: recebeu a parcela que a devolução já abateu");
        assert_eq!(ultima(&b), antes, "corte {corte}: nada foi gravado");
        sync::aplicar(&mut b.conn, &op[corte..]).unwrap();
        assert!(comandar(&mut b, &l.bia, "receber_baixar", "receber", d).is_err(), "não há mais o que receber");
        trocar(&mut [&mut l.a, &mut b]);
        assert_eq!(contar(&l.a, "SELECT COUNT(*) FROM sync_conflito"), 0, "corte {corte}");
    }
}

/// A devolução que abate a parcela parou no meio, ou chegou inteira e não pôde entrar: receber aqui cobraria de novo o que
/// ela já abateu. Parada, o gerente a arquiva e o recebimento segue; a que vale nos outros computadores, só por lá.
#[test]
fn a_parcela_da_devolucao_que_ficou_com_o_gerente_nao_e_cobrada_de_novo() {
    let mut l = loja(3, "crediario");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "crediario", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let mut op = registro(&l.a, desde);
    let com_o_gerente =
        "Uma devolução de uma compra deste cliente, feita em outro computador, ainda não entrou inteira \
                         aqui, e ela pode mudar o que ele deve. O gerente vê o que fazer em Configurações › \
                         Simultaneidade › Caixas, nas pendências da troca de dados.";
    let d = json!({ "clienteId": l.cliente, "contas": [], "valor": "", "forma": "dinheiro", "trabalhoId": "" });

    let mut parou = outro_caixa(&l.base, &l.ana, "Caixa B");
    sync::aplicar(&mut parou.conn, &op[..op.len() / 2]).unwrap();
    passam_horas(&parou, 25);
    let antes = ultima(&parou);
    assert_eq!(comandar(&mut parou, &l.bia, "receber_baixar", "receber", d.clone()).unwrap_err(), com_o_gerente);
    assert_eq!(ultima(&parou), antes, "nada foi gravado");
    arquivar_a_unica(&parou, &l.ana, "Devolução");
    comandar(&mut parou, &l.bia, "receber_baixar", "receber", d.clone()).unwrap();
    assert_eq!(contar(&parou, "SELECT SUM(valor) FROM recebimento_parcela"), 12_000);

    op.iter_mut().find(|a| a.tabela == "estoque_movimento").unwrap().dados = Some("[]".into());
    let mut inteira = outro_caixa(&l.base, &l.ana, "Caixa C");
    sync::aplicar(&mut inteira.conn, &op).unwrap();
    for arquivar in [false, true] {
        if arquivar {
            let lista = sync::pendencias_da_troca(&inteira.conn).unwrap();
            let dela = lista.iter().find(|p| p.o_que == "Devolução").unwrap();
            sync::arquivar_pendencia(&inteira.conn, &dela.alteracao_id, "Não quero ver", &l.ana).unwrap();
        }
        let recusa = if arquivar { RECEBER_POR_LA } else { com_o_gerente };
        assert_eq!(comandar(&mut inteira, &l.bia, "receber_baixar", "receber", d.clone()).unwrap_err(), recusa);
    }
}

/// DIN-01. Mesmo escolhendo vale, o pedido novo já informa o abatimento.
#[test]
fn a_devolucao_pedida_em_vale_tambem_protege_a_parcela() {
    let mut l = loja(3, "crediario");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    assert_eq!(contar(&l.a, "SELECT crediario FROM devolucao"), 12_000);
    assert_eq!(contar(&l.a, "SELECT SUM(valor) FROM vale"), 6_000);
    let op = registro(&l.a, desde);
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    let corte = op.iter().position(|a| a.tabela == "devolucao").unwrap() + 1;
    assert!(corte < op.len());
    sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
    let receber = json!({ "clienteId": l.cliente, "contas": [], "valor": "", "forma": "dinheiro", "trabalhoId": "" });
    let antes = ultima(&b);
    let erro = comandar(&mut b, &l.bia, "receber_baixar", "receber", receber).unwrap_err();
    assert!(erro.starts_with("Há uma devolução de uma compra deste cliente chegando"), "{erro}");
    assert_eq!(ultima(&b), antes);
    sync::aplicar(&mut b.conn, &op[corte..]).unwrap();
    assert_eq!(contar(&b, "SELECT SUM(valor - pago) FROM conta_receber_saldo"), 0);
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM vale"), 6_000);
}

/// Compatibilidade com uma devolução antiga só em vale, sem abatimento.
/// Enquanto ela chega, a parcela só se recebe quando já se sabe que é só vale.
#[test]
fn a_devolucao_em_vale_que_nao_entrou_nao_segura_a_parcela() {
    let mut l = loja(3, "crediario");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    // Apenas na conexão sintética do remetente, reproduzir a geração anterior
    // ao DIN-01, que ignorava a dívida se o destino escolhido fosse vale.
    l.a.conn
        .execute_batch("CREATE TEMP VIEW conta_receber_saldo AS SELECT * FROM main.conta_receber_saldo WHERE 0;")
        .unwrap();
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    l.a.conn.execute_batch("DROP VIEW temp.conta_receber_saldo;").unwrap();
    assert_eq!(contar(&l.a, "SELECT crediario FROM devolucao"), 0);
    let mut op = registro(&l.a, desde);
    let receber = json!({ "clienteId": l.cliente, "contas": [], "valor": "", "forma": "dinheiro", "trabalhoId": "" });
    let ja_diz = op.iter().position(|a| a.tabela == "devolucao").unwrap() + 1;
    assert!(ja_diz < op.len());
    let conferir = |b: &Banco, onde: &str| {
        assert_eq!(contar(b, "SELECT COUNT(*) FROM devolucao"), 1, "{onde}");
        assert_eq!(contar(b, "SELECT SUM(valor) FROM recebimento_parcela"), 12_000, "{onde}");
        assert_eq!(contar(b, "SELECT SUM(valor) FROM vale"), 18_000, "{onde}");
        assert_eq!(contar(b, "SELECT COALESCE(SUM(valor - pago), 0) FROM conta_receber_saldo"), 0, "{onde}");
        assert_eq!(contar(b, "SELECT COUNT(*) FROM sync_conflito"), 0, "{onde}");
    };
    for corte in 1..op.len() {
        let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
        sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
        let antes = ultima(&b);
        let r = comandar(&mut b, &l.bia, "receber_baixar", "receber", receber.clone());
        if corte < ja_diz {
            assert!(
                r.unwrap_err().starts_with("Há uma devolução de uma compra deste cliente chegando"),
                "corte {corte}"
            );
            assert_eq!(ultima(&b), antes, "corte {corte}: nada foi gravado");
            continue;
        }
        r.unwrap_or_else(|e| panic!("corte {corte}: {e}"));
        sync::aplicar(&mut b.conn, &op[corte..]).unwrap();
        sync::verificar_depois(&b.conn).unwrap();
        conferir(&b, &format!("corte {corte}"));
        if corte == ja_diz {
            trocar(&mut [&mut l.a, &mut b]);
            iguais(&l.a, &b, "recebida enquanto a devolução chegava");
            conferir(&l.a, "no computador que devolveu");
        }
    }
    op.iter_mut().find(|a| a.tabela == "estoque_movimento").unwrap().dados = Some("[]".into());
    for arquivar in [false, true] {
        let mut c = outro_caixa(&l.base, &l.ana, "Caixa C");
        sync::aplicar(&mut c.conn, &op).unwrap();
        sync::verificar_depois(&c.conn).unwrap();
        if arquivar {
            let lista = sync::pendencias_da_troca(&c.conn).unwrap();
            let dela = lista.iter().find(|p| p.o_que == "Devolução").unwrap();
            sync::arquivar_pendencia(&c.conn, &dela.alteracao_id, "Não quero ver", &l.ana).unwrap();
        }
        comandar(&mut c, &l.bia, "receber_baixar", "receber", receber.clone()).unwrap();
        assert_eq!(contar(&c, "SELECT SUM(valor) FROM recebimento_parcela"), 12_000, "arquivada: {arquivar}");
        assert_eq!(contar(&c, "SELECT COUNT(*) FROM devolucao"), 0, "arquivada: {arquivar}");
    }
}

/// Outra alteração do mesmo lote não pôde entrar, e o lote ficou guardado: a devolução que começava nele continua
/// protegendo a venda, aqui e no terceiro computador.
#[test]
fn o_lote_que_nao_pode_entrar_nao_solta_a_venda() {
    let mut l = loja(3, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    // (Uma OS numa situação que não existe: o banco recusa, e o lote inteiro fica guardado.)
    let ruim = json!({ "id": "o1", "numero": 1, "dispositivo": l.a.dispositivo, "caixa_nome": "Caixa A",
                       "situacao": "situacao_que_nao_existe", "criado_em": "2026-10-27", "atualizado_em": "2026-10-27" });
    let ruim = Alteracao {
        id: "estragada".into(),
        tabela: "ordem_servico".into(),
        chave: json!(["o1"]).to_string(),
        dados: Some(ruim.to_string()),
        operacao_id: Some("op-estragada".into()),
        ..l.base[0].clone()
    };
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    let mut c = outro_caixa(&l.base, &l.ana, "Caixa C");
    let mut lote = op[..op.len() / 2].to_vec();
    lote.push(ruim);
    let r = sync::aplicar_de(&mut b.conn, &lote, "", None).unwrap();
    assert!(r.suspenso, "o lote ficou guardado");
    levar(&b, &mut c);
    for computador in [&mut b, &mut c] {
        ninguem_devolve_de_novo(&mut l, computador, "vale", "lote guardado");
        nada_ou_tudo(computador, &l, "lote guardado");
        sync::aplicar(&mut computador.conn, &op[op.len() / 2..]).unwrap();
        sync::aplicar(&mut computador.conn, &op).unwrap();
        assert_eq!(contar(computador, "SELECT COUNT(*) FROM devolucao_item"), 3, "entrou inteira");
        ninguem_devolve_de_novo(&mut l, computador, "vale", "lote guardado, depois do resto");
    }
}

/// O Rustinho foi atualizado com a devolução pela metade: o que tinha chegado é pedido de novo, e ela entra inteira.
#[test]
fn atualizar_o_rustinho_no_meio_da_chegada_nao_perde_a_devolucao() {
    let mut l = loja(3, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("2"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    for corte in [1, op.len() / 2] {
        let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
        sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
        b.conn.execute("UPDATE sync_pendencia SET esquema = esquema - 1", []).unwrap();
        assert!(sync::receber_de_novo(&mut b.conn).unwrap(), "{corte}");
        ninguem_devolve_de_novo(&mut l, &mut b, "vale", "atualizado");
        sync::aplicar(&mut b.conn, &op).unwrap();
        conferir_uma_devolucao(&b, &l, "vale", "atualizado");
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'esperando'"), 0, "{corte}");
    }
}

/// Quantas instruções o banco executa, em centenas.
fn instrucoes(b: &Banco, f: impl FnOnce()) -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    let contadas = std::sync::Arc::new(AtomicU64::new(0));
    let conta = contadas.clone();
    let contar = move || {
        conta.fetch_add(1, Ordering::Relaxed);
        false
    };
    b.conn.progress_handler(100, Some(contar)).unwrap();
    f();
    b.conn.progress_handler(0, None::<fn() -> bool>).unwrap();
    contadas.load(Ordering::Relaxed)
}

/// A prévia pergunta a cada mudança na tela, e o recebimento, a cada parcela: a loja de muitos anos responde tão depressa
/// quanto a nova.
#[test]
fn saber_o_que_esta_chegando_nao_fica_mais_lento_com_os_anos() {
    let mut l = loja(3, "crediario");
    // Uma devolução já feita: há o que achar.
    let d = pedido(&l.a, &l.venda, "crediario", Some("1"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let d: devolucoes::Entrada = serde_json::from_value(pedido(&l.a, &l.venda, "crediario", Some("1"))).unwrap();
    let medir = |a: &Banco| {
        (
            instrucoes(a, || {
                assert_eq!(sync::chegada(&a.conn, &l.venda, "devolucao_gravar").unwrap(), sync::Chegada::Entrou)
            }),
            instrucoes(a, || assert_eq!(devolucoes::calcular(&a.conn, &d).unwrap().erro, "")),
        )
    };
    let nova = medir(&l.a);
    l.a.conn
        .execute(
            "WITH RECURSIVE s(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM s WHERE i < 20000)
             INSERT INTO trabalho_conclusao
             (id, trabalho_id, comando, operacao_hex, operador_id, documento_id, resumo, resultado, feita_em)
             SELECT rustinho_id(), '', 'venda_concluir', printf('%064x', i), 'u', rustinho_id(), '', 'null',
                    '2026-12-01T00:00:00Z' FROM s",
            [],
        )
        .unwrap();
    let antiga = medir(&l.a);
    assert!(antiga.0 <= nova.0 + 5 && antiga.1 <= nova.1 + 5, "centenas de instruções: {nova:?} e depois {antiga:?}");
}

/// Vendas antigas, cada uma com a sua devolução, como a troca as deixa em cada computador: a venda e o item, a devolução e
/// o item, a reserva da venda, a linha do Histórico e o registro das alterações de cada uma, na operação dela. (Direto no
/// banco: são milhares.)
fn devolucoes_antigas(b: &Banco, de: usize, ate: usize) {
    let tx = b.conn.unchecked_transaction().unwrap();
    tx.execute("UPDATE sync_estado SET aplicando = 1", []).unwrap();
    let faixa = "printf('dev-%06d', ?1) AND printf('dev-%06d', ?2)";
    for sql in [
        "WITH RECURSIVE n(i) AS (SELECT ?1 WHERE ?1 <= ?2 UNION ALL SELECT i + 1 FROM n WHERE i < ?2)
         INSERT INTO venda (id, tipo, numero, dispositivo, caixa_nome, situacao, subtotal, total, criado_em)
         SELECT printf('venda-%06d', i), 'venda', 1000 + i, 'antigo', 'Caixa antigo', 'concluida', 3000, 3000,
                '2026-01-01T00:00:00Z' FROM n"
            .to_string(),
        "WITH RECURSIVE n(i) AS (SELECT ?1 WHERE ?1 <= ?2 UNION ALL SELECT i + 1 FROM n WHERE i < ?2)
         INSERT INTO venda_item (id, venda_id, ordem, descricao, quantidade, preco, total)
         SELECT printf('vendido-dev-%06d', i), printf('venda-%06d', i), 1, 'Peça', 1000, 3000, 3000 FROM n"
            .to_string(),
        "WITH RECURSIVE n(i) AS (SELECT ?1 WHERE ?1 <= ?2 UNION ALL SELECT i + 1 FROM n WHERE i < ?2)
         INSERT INTO devolucao (id, numero, dispositivo, caixa_nome, venda_id, valor, vale, criado_em)
         SELECT printf('dev-%06d', i), 1000 + i, 'antigo', 'Caixa antigo', printf('venda-%06d', i), 3000, 3000,
                '2026-01-01T00:00:00Z' FROM n"
            .to_string(),
        format!(
            "INSERT INTO devolucao_item (id, devolucao_id, venda_item_id, descricao, quantidade, valor_item, valor)
             SELECT 'item-' || id, id, 'vendido-' || id, 'Peça', 1000, 3000, 3000 FROM devolucao WHERE id BETWEEN {faixa}"
        ),
        format!(
            "INSERT INTO trabalho_conclusao
             (id, trabalho_id, comando, operacao_hex, operador_id, documento_id, resumo, resultado, feita_em)
             SELECT 'doc-' || venda_id || '-' || rustinho_id(), '', 'devolucao_gravar', printf('%064x', numero), 'u',
                    venda_id, '', 'null', criado_em FROM devolucao WHERE id BETWEEN {faixa}
             UNION ALL
             SELECT rustinho_id(), 'carrinho-' || venda_id, 'venda_concluir', printf('%064x', -numero), 'u', venda_id, '',
                    'null', criado_em FROM devolucao WHERE id BETWEEN {faixa}"
        ),
        format!(
            "INSERT INTO auditoria (id, quando, usuario_id, dispositivo, acao, entidade, entidade_id, detalhes)
             SELECT 'hist-' || id, criado_em, NULL, 'antigo', 'venda.devolucao', 'venda', venda_id, '[]'
               FROM devolucao WHERE id BETWEEN {faixa}"
        ),
        format!(
            "INSERT INTO alteracao (id, tabela, chave, operacao, dados, dispositivo, quando, operacao_id)
             SELECT 'alt-' || t || '-' || k, t, json_array(k), 'gravar', '{{}}', 'antigo', '2026-01-01T00:00:00Z',
                    'op-' || d FROM (
                 SELECT 'venda' AS t, venda_id AS k, venda_id AS d FROM devolucao WHERE id BETWEEN {faixa}
                 UNION ALL SELECT 'venda_item', 'vendido-' || id, venda_id FROM devolucao WHERE id BETWEEN {faixa}
                 UNION ALL SELECT 'trabalho_conclusao', c.id, d.venda_id FROM devolucao d
                             JOIN trabalho_conclusao c ON c.documento_id = d.venda_id AND c.comando = 'venda_concluir'
                            WHERE d.id BETWEEN {faixa}
                 UNION ALL SELECT 'devolucao', id, id FROM devolucao WHERE id BETWEEN {faixa}
                 UNION ALL SELECT 'devolucao_item', id, devolucao_id FROM devolucao_item WHERE devolucao_id BETWEEN {faixa}
                 UNION ALL SELECT 'auditoria', 'hist-' || id, id FROM devolucao WHERE id BETWEEN {faixa}
                 UNION ALL SELECT 'trabalho_conclusao', c.id, d.id FROM devolucao d
                             JOIN trabalho_conclusao c ON c.documento_id = d.venda_id AND c.comando = 'devolucao_gravar'
                            WHERE d.id BETWEEN {faixa})"
        ),
    ] {
        tx.execute(&sql, [de as i64 + 1, ate as i64]).unwrap();
    }
    tx.execute("UPDATE sync_estado SET aplicando = 0", []).unwrap();
    tx.commit().unwrap();
    assert_eq!(contar(b, "SELECT COUNT(*) FROM devolucao WHERE dispositivo = 'antigo'"), ate as i64);
    assert_eq!(contar(b, "SELECT COUNT(*) FROM pragma_foreign_key_check"), 0, "tudo amarrado como na loja");
}

/// Toda troca de dados, em todos os computadores, termina conferindo o que só aparece quando os dados se juntam, e uma
/// das conferências é a da devolução feita de novo por cima da arquivada. A linha do Histórico que ela procura viaja e não
/// sai mais: depois da primeira, a conferência não pode ficar mais lenta a cada devolução que a loja faz (cada uma custa o
/// mesmo, e não o que já houve antes dela).
#[test]
fn conferir_a_devolucao_feita_de_novo_nao_fica_mais_lento_com_as_devolucoes_da_loja() {
    // A situação de verdade: a devolução parou no meio no Caixa B, foi arquivada e feita de novo, e o resto chegou.
    let mut l = loja(3, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("1"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    sync::aplicar(&mut b.conn, &op[..1]).unwrap();
    passam_horas(&b, 25);
    arquivar_a_unica(&b, &l.ana, "Devolução");
    let d = pedido(&b, &l.venda, "vale", Some("1"));
    comandar(&mut b, &l.bia, "devolucao_gravar", "de-novo", d).unwrap();
    sync::aplicar(&mut b.conn, &op[1..]).unwrap();
    let mut custos = Vec::new();
    let mut feitas = 0;
    for n in [0, 1_000, 2_000, 4_000] {
        devolucoes_antigas(&b, feitas, n);
        feitas = n;
        custos.push(instrucoes(&b, || sync::verificar_depois(&b.conn).unwrap()));
        // A conferência continua achando o par (e só ele), em qualquer tamanho.
        assert_eq!((avisos_da_venda(&b).0.len(), sync::conflitos_abertos(&b.conn).unwrap()), (1, 1), "{n}");
    }
    eprintln!("centenas de instruções da conferência com 0, 1.000, 2.000 e 4.000 devoluções: {custos:?}");
    // Cada devolução a mais custa o mesmo: de 2.000 para 4.000 o custo cresce o dobro do que cresceu de 1.000 para 2.000
    // (com um pouco de folga para a árvore do banco, que fica mais funda). Se cada uma custasse o que já houve antes dela,
    // cresceria o quádruplo.
    let (de_1_a_2, de_2_a_4) = (custos[2] - custos[1], custos[3] - custos[2]);
    assert!(de_2_a_4 * 10 <= de_1_a_2 * 25, "cresce mais que as devoluções: {custos:?}");
    // E pouco, por devolução: menos de 50 centenas de instruções (o que custa, aqui, uma fração de milissegundo).
    assert!(custos[3] - custos[0] <= 4_000 * 50, "{custos:?}");
}

// ---------------------------------------------------------------------------
// Dois computadores sem rede.
// ---------------------------------------------------------------------------

/// Sem rede, ninguém tem como saber da outra devolução: as duas ficam, com o dinheiro que cada caixa pagou de verdade.
/// Quando voltam a conversar, o gerente é avisado nos dois, com as duas devoluções; desfazer a que sobrou acerta tudo.
#[test]
fn dois_computadores_sem_rede_que_devolvem_o_mesmo_item_avisam_o_gerente() {
    let mut l = loja(1, "dinheiro");
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    let (da, db) = (pedido(&l.a, &l.venda, "dinheiro", Some("2")), pedido(&b, &l.venda, "vale", Some("2")));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "em-a", da).unwrap();
    let em_b = comandar(&mut b, &l.bia, "devolucao_gravar", "em-b", db).unwrap();
    trocar(&mut [&mut l.a, &mut b]);
    iguais(&l.a, &b, "sem rede");
    for banco in [&l.a, &b] {
        // O que cada caixa fez continua registrado: R$ 60,00 em dinheiro e R$ 60,00 em vale; o estoque passou a 7.
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM devolucao"), 2);
        assert_eq!(contar(banco, "SELECT SUM(dinheiro) FROM devolucao"), 6_000);
        assert_eq!(contar(banco, "SELECT SUM(valor) FROM vale"), 6_000);
        assert_eq!(estoque::saldo(&banco.conn, &l.pecas[0]).unwrap(), 7_000);
        let avisos = sync::conflitos(&banco.conn).unwrap();
        assert_eq!(avisos.len(), 1, "{:?}", textos(&avisos));
        assert_eq!(avisos[0].o_que, "Peças devolvidas a mais");
        for trecho in ["em caixas sem rede", "R$ 60,00", "Trocas e devoluções", "Nada foi apagado sozinho"] {
            assert!(avisos[0].texto.contains(trecho), "{trecho}: {}", avisos[0].texto);
        }
        assert_eq!(sync::conflitos_abertos(&banco.conn).unwrap(), 1);
    }
    // Trocar de novo não repete o aviso.
    trocar(&mut [&mut l.a, &mut b]);
    assert_eq!(contar(&l.a, "SELECT COUNT(*) FROM sync_conflito"), 1);

    let d = json!({ "id": em_b["id"], "motivo": "Devolvida duas vezes" });
    comandar(&mut b, &l.ana, "devolucao_desfazer", "desfazer", d).unwrap();
    assert_eq!(sync::conflitos_abertos(&b.conn).unwrap(), 0, "corrigido na hora");
    trocar(&mut [&mut l.a, &mut b]);
    for banco in [&l.a, &b] {
        assert_eq!(estoque::saldo(&banco.conn, &l.pecas[0]).unwrap(), 5_000);
        assert_eq!(contar(banco, "SELECT COALESCE(SUM(saldo), 0) FROM vale_saldo WHERE cancelado_em IS NULL"), 0);
        assert_eq!(sync::conflitos_abertos(&banco.conn).unwrap(), 0);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL"), 0);
        sync::verificar_depois(&banco.conn).unwrap();
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM sync_conflito"), 1, "um aviso só no histórico");
    }
}

/// O mesmo quando, sem rede, um devolve e o outro cancela a venda: as peças também voltaram duas vezes.
#[test]
fn devolver_num_computador_e_cancelar_a_venda_no_outro_tambem_avisa() {
    let mut l = loja(1, "vale");
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    let d = pedido(&l.a, &l.venda, "vale", Some("1"));
    comandar(&mut l.a, &l.ana, "devolucao_gravar", "em-a", d).unwrap();
    comandar(&mut b, &l.ana, "venda_cancelar", "em-b", json!({ "id": l.venda, "motivo": "Engano" })).unwrap();
    trocar(&mut [&mut l.a, &mut b]);
    for banco in [&l.a, &b] {
        assert_eq!(estoque::saldo(&banco.conn, &l.pecas[0]).unwrap(), 6_000, "tinha 5, e voltou uma a mais");
        let avisos = sync::conflitos(&banco.conn).unwrap();
        assert!(avisos.iter().any(|c| c.o_que == "Peças devolvidas a mais" && c.texto.contains("foi cancelada")));
    }
}

// ---------------------------------------------------------------------------
// A compra.
// ---------------------------------------------------------------------------

struct Compra {
    a: Banco,
    ana: String,
    bia: String,
    pecas: Vec<String>,
    base: Vec<Alteracao>,
}

/// Uma nota de R$ 1.100,50 em duas parcelas, com `n` itens de 2 unidades a R$ 12,00. Cada peça tinha 5 no estoque e
/// custava R$ 10,00, com 50% de lucro (R$ 15,00).
fn loja_com_nota(n: usize) -> Compra {
    let a = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    let bia = usuarios::criar(&a.conn, &a.dispositivo, "Bia", "balcao-verde-2026", true).unwrap().id;
    let mut f = pessoas::ficha_nova(&a.conn, "fornecedor").unwrap();
    f.nome = "Distribuidora Exemplo".into();
    // Compras só lança a nota com a ficha de quem a emitiu e com o CNPJ da loja salvo (o de quem a recebe).
    f.documento = "11222333000181".into();
    let fornecedor = pessoas::salvar(&a.conn, &a.dispositivo, &ana, &f).unwrap();
    a.conn.execute("INSERT OR REPLACE INTO config (chave, valor) VALUES ('loja_cnpj', '11444777000161')", []).unwrap();
    a.conn
        .execute(
            "INSERT INTO compra (id, fornecedor_id, numero, xml, autorizacao, situacao, criado_em, dispositivo)
             VALUES ('nota-1', ?1, '101', ?2, 'confirmada_gerente', 'rascunho', '2026-12-13T10:00:00Z', ?3)",
            rusqlite::params![fornecedor, include_str!("pki/xml/r13_venda.xml"), a.dispositivo],
        )
        .unwrap();
    let pecas = (0..n)
        .map(|i| {
            let mut f = produtos::ficha_nova(&a.conn).unwrap();
            f.nome = "Correia de exemplo".into();
            f.estoque_inicial = "5".into();
            f.custo = "10".into();
            f.precos = vec![produtos::PrecoFicha { tabela: 1, lucro: "50".into(), ..Default::default() }];
            let p = produtos::salvar(&a.conn, &a.dispositivo, &ana, &f).unwrap();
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
        .collect();
    let base = registro(&a, 0);
    Compra { a, ana, bia, pecas, base }
}

fn lancar() -> Value {
    json!({ "id": "nota-1", "gerarPagar": true, "atualizarPrecos": true, "itens": [], "trabalhoId": "" })
}

/// À mão: cada peça com 5 + 2 = 7, custo de R$ 12,00 e preço de R$ 18,00 (50%), e o A pagar com R$ 1.100,50 uma vez só.
fn conferir_uma_compra(b: &Banco, c: &Compra, onde: &str) {
    assert_eq!(contar(b, "SELECT COUNT(*) FROM compra WHERE situacao = 'lancada'"), 1, "{onde}: a compra lançada");
    assert_eq!(contar(b, "SELECT COUNT(*) FROM compra_item WHERE acao = 'ligar'"), c.pecas.len() as i64, "{onde}");
    let entradas = "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'compra'";
    assert_eq!(contar(b, entradas), c.pecas.len() as i64, "{onde}: entradas no estoque");
    for p in &c.pecas {
        assert_eq!(estoque::saldo(&b.conn, p).unwrap(), 7_000, "{onde}: estoque");
        let preco: (i64, i64) = b
            .conn
            .query_row(
                "SELECT p.custo, x.preco FROM produto p JOIN produto_preco x ON x.produto_id = p.id AND x.tabela = 1
                  WHERE p.id = ?1",
                [p],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .unwrap();
        assert_eq!(preco, (1_200, 1_800), "{onde}: custo e preço");
    }
    let pagar = "SELECT COALESCE(SUM(valor), 0) FROM conta_pagar WHERE cancelado_em IS NULL";
    assert_eq!(contar(b, pagar), 110_050, "{onde}: A pagar");
    assert_eq!(contar(b, "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL"), 0, "{onde}: avisos");
}

/// Aqui o lançamento não aparece pela metade: nem estoque, nem preço, nem A pagar.
fn nada_ou_tudo_da_compra(b: &Banco, c: &Compra, onde: &str) {
    if contar(b, "SELECT COUNT(*) FROM compra WHERE situacao = 'lancada'") == 1 {
        return conferir_uma_compra(b, c, onde);
    }
    let mexido = contar(
        b,
        "SELECT (SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'compra') + (SELECT COUNT(*) FROM conta_pagar)
                + (SELECT COUNT(*) FROM produto_preco WHERE preco = 1800) + (SELECT COUNT(*) FROM produto WHERE custo = 1200)",
    );
    assert_eq!(mexido, 0, "{onde}: parte do lançamento apareceu antes da hora");
}

/// O que o outro computador poderia fazer com a compra que ainda parece um rascunho.
fn mexer_na_compra(b: &mut Banco, u: &str, qual: &str) -> Result<(), String> {
    let r = match qual {
        "mudar" => {
            let d = json!({ "id": "nota-1", "freteExtra": "90", "observacoes": "Mudada aqui", "gerarPagar": false,
                            "itens": [{ "id": "item-000", "acao": "ignorar", "fator": "1" }] });
            comandar(b, u, "compra_atualizar", "mudar", d)
        }
        "descartar" => comandar(b, u, "compra_descartar", "descartar", json!({ "id": "nota-1" })),
        _ => comandar(b, u, "compra_lancar", "lancar-de-novo", lancar()),
    };
    r.map(|_| ())
}

/// Mudar, descartar ou lançar a compra no outro computador, com o lançamento cortado em cada ponto.
#[test]
fn em_cada_ponto_da_chegada_a_compra_lancada_nao_e_mexida() {
    let mut c = loja_com_nota(3);
    let desde = ultima(&c.a);
    comandar(&mut c.a, &c.ana, "compra_lancar", "lancar", lancar()).unwrap();
    conferir_uma_compra(&c.a, &c, "onde foi lançada");
    let op = registro(&c.a, desde);
    let mut estragos = std::collections::BTreeMap::new();
    for corte in 1..op.len() {
        let metade = || {
            let mut b = outro_caixa(&c.base, &c.ana, "Caixa B");
            sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
            b
        };
        let mut b = metade();
        let antes = ultima(&b);
        let inteira = contar(&b, "SELECT COUNT(*) FROM compra WHERE situacao = 'lancada'") == 1;
        let chega_o_resto = |b: &mut Banco| {
            sync::aplicar(&mut b.conn, &op[corte..]).unwrap();
            sync::verificar_depois(&b.conn).unwrap();
        };
        for qual in ["mudar", "descartar", "lancar"] {
            let onde = format!("{qual}, {corte} de {}", op.len());
            match mexer_na_compra(&mut b, &c.bia, qual) {
                Ok(()) => {
                    // Mostra o que ficaria, em vez de parar no primeiro.
                    chega_o_resto(&mut b);
                    estragos.entry(qual).or_insert_with(|| format!("{onde}: {}", como_ficou(&b)));
                    b = metade();
                }
                Err(_) if !estragos.is_empty() => {}
                Err(e) if qual == "lancar" => assert!(e.starts_with("Esta compra já foi lançada"), "{onde}: {e}"),
                Err(e) if inteira => assert_ne!(e, COMPRA_CHEGANDO, "{onde}"),
                Err(e) => assert_eq!(e, COMPRA_CHEGANDO, "{onde}"),
            }
        }
        if estragos.is_empty() {
            let onde = format!("{corte} de {}", op.len());
            assert_eq!(ultima(&b), antes, "{onde}: nada foi gravado");
            nada_ou_tudo_da_compra(&b, &c, &onde);
            chega_o_resto(&mut b);
            conferir_uma_compra(&b, &c, &onde);
        }
    }
    assert!(estragos.is_empty(), "{estragos:#?}");
    let mut b = outro_caixa(&c.base, &c.ana, "Caixa B");
    sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
    trocar(&mut [&mut c.a, &mut b]);
    iguais(&c.a, &b, "a compra");
}

/// Quem só soube do lançamento (o aviso dele viaja à frente) também não lança, não muda nem descarta a compra, por mais
/// que o tempo passe e seja qual for a hora do computador que a lançou.
#[test]
fn quem_so_soube_do_lancamento_nao_mexe_na_compra() {
    for quando in ["feito ontem", "chegou ontem", "o caixa saiu da loja"] {
        let mut c = loja_com_nota(3);
        let desde = ultima(&c.a);
        comandar(&mut c.a, &c.ana, "compra_lancar", "lancar", lancar()).unwrap();
        let mut op = registro(&c.a, desde);
        assert_eq!(op[0].tabela, "trabalho_conclusao", "o aviso vai à frente");
        if quando == "feito ontem" {
            feita_ha(&mut op, 25);
        }
        let mut b = outro_caixa(&c.base, &c.ana, "Caixa B");
        let mut x = outro_caixa(&c.base, &c.ana, "Caixa X");
        sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
        for lote in registro(&b, 0).chunks(200) {
            sync::aplicar_de(&mut x.conn, lote, &b.dispositivo, None).unwrap();
        }
        let (lancar_diz, outros_dizem) = match quando {
            "feito ontem" => ("Esta compra já foi lançada.", COMPRA_CHEGANDO),
            "chegou ontem" => {
                passam_horas(&x, 25);
                (COMPRA_COM_O_GERENTE, COMPRA_COM_O_GERENTE)
            }
            _ => {
                retirar(&x, &c.a.dispositivo);
                retirar(&x, &b.dispositivo);
                (COMPRA_COM_O_GERENTE, COMPRA_COM_O_GERENTE)
            }
        };
        let antes = ultima(&x);
        for (qual, diz) in [("lancar", lancar_diz), ("mudar", outros_dizem), ("descartar", outros_dizem)] {
            match mexer_na_compra(&mut x, &c.bia, qual) {
                Err(e) => assert_eq!(e, diz, "{quando}, {qual}"),
                Ok(()) => {
                    sync::aplicar(&mut b.conn, &op).unwrap();
                    trocar(&mut [&mut b, &mut x]);
                    panic!("{quando}: deixou {qual}. Ficou assim: {}; e aqui: {}", como_ficou(&b), como_ficou(&x));
                }
            }
        }
        assert_eq!(ultima(&x), antes, "{quando}: nada foi gravado");
        // O segundo computador recebe o resto e o passa adiante: a compra aparece lançada, uma vez só.
        sync::aplicar(&mut b.conn, &op).unwrap();
        trocar(&mut [&mut b, &mut x]);
        iguais(&b, &x, quando);
        for banco in [&b, &x] {
            conferir_uma_compra(banco, &c, quando);
        }
    }
}

fn como_ficou(b: &Banco) -> String {
    format!(
        "situação {:?}, {} itens ligados, {} entradas no estoque, {} no A pagar, {} avisos",
        b.conn.query_row("SELECT situacao FROM compra", [], |l| l.get::<_, String>(0)).ok(),
        contar(b, "SELECT COUNT(*) FROM compra_item WHERE acao = 'ligar'"),
        contar(b, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'compra'"),
        contar(b, "SELECT COALESCE(SUM(valor), 0) FROM conta_pagar WHERE cancelado_em IS NULL"),
        contar(b, "SELECT COUNT(*) FROM sync_conflito"),
    )
}

/// O resto do lançamento nunca chega: nada dele vale aqui, o gerente arquiva, e a compra pode ser lançada aqui mesmo.
#[test]
fn se_o_resto_do_lancamento_nunca_chega_a_compra_pode_ser_lancada_aqui() {
    let mut c = loja_com_nota(3);
    let desde = ultima(&c.a);
    comandar(&mut c.a, &c.ana, "compra_lancar", "lancar", lancar()).unwrap();
    let op = registro(&c.a, desde);
    let mut b = outro_caixa(&c.base, &c.ana, "Caixa B");
    sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
    passam_horas(&b, 25);
    for qual in ["mudar", "descartar", "lancar"] {
        assert_eq!(mexer_na_compra(&mut b, &c.bia, qual).unwrap_err(), COMPRA_COM_O_GERENTE, "{qual}");
    }
    let lista = sync::pendencias_da_troca(&b.conn).unwrap();
    assert_eq!((lista.len(), lista[0].o_que.as_str()), (1, "Lançamento de compra"));
    for trecho in [
        "o lançamento da nota de compra 101, de Distribuidora Exemplo,",
        "o estoque, os preços e o A pagar continuam como estavam",
        "lance-a em Compras",
    ] {
        assert!(lista[0].detalhe.contains(trecho), "{trecho}: {}", lista[0].detalhe);
    }
    nada_ou_tudo_da_compra(&b, &c, "parou");
    sync::arquivar_pendencia(&b.conn, &lista[0].alteracao_id, "O computador quebrou", &c.ana).unwrap();
    let antes = ultima(&b);
    for qual in ["mudar", "descartar"] {
        assert_eq!(mexer_na_compra(&mut b, &c.bia, qual).unwrap_err(), COMPRA_ARQUIVADA, "{qual}");
    }
    assert_eq!(ultima(&b), antes, "nada foi gravado");
    mexer_na_compra(&mut b, &c.bia, "lancar").unwrap();
    conferir_uma_compra(&b, &c, "lançada aqui");
    let de_novo = comandar(&mut b, &c.bia, "compra_lancar", "mais-uma", lancar()).unwrap_err();
    assert_eq!(de_novo, "Esta compra já foi lançada.");

    // O computador que quebrou volta: a loja fica igual nos dois, e o gerente é avisado, nos dois.
    trocar(&mut [&mut c.a, &mut b]);
    conferir_o_aviso_da_compra_repetida(&c.a, &b, &c.ana);
}

/// As duas entradas ficam (cada computador fez a sua), iguais nos dois computadores, e ninguém fica sem saber.
fn conferir_o_aviso_da_compra_repetida(a: &Banco, b: &Banco, u: &str) {
    iguais(a, b, "a compra lançada duas vezes");
    for banco in [a, b] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'compra'"), 6);
        assert_eq!(contar(banco, "SELECT SUM(valor) FROM conta_pagar WHERE cancelado_em IS NULL"), 220_100);
        let avisos = sync::conflitos(&banco.conn).unwrap();
        let dela: Vec<_> = avisos.iter().filter(|x| x.o_que == "Compra lançada mais de uma vez").collect();
        assert_eq!(dela.len(), 1, "{:?}", textos(&avisos));
        for trecho in ["nota Nº 101, de Distribuidora Exemplo,", "2 vezes", "A pagar", "Nada foi apagado sozinho"] {
            assert!(dela[0].texto.contains(trecho), "{trecho}: {}", dela[0].texto);
        }
        assert!(dela[0].resolvido.is_empty() && !dela[0].pode_usar);
        // O gerente acertou o estoque e as contas, e diz que entendeu: o aviso não volta.
        let abertos = sync::conflitos_abertos(&banco.conn).unwrap();
        sync::resolver_conflito(&banco.conn, dela[0].id, false, u).unwrap();
        sync::verificar_depois(&banco.conn).unwrap();
        assert_eq!(sync::conflitos_abertos(&banco.conn).unwrap(), abertos - 1);
    }
}

/// Sem rede, os dois computadores lançam a mesma compra: o gerente é avisado nos dois.
#[test]
fn dois_computadores_sem_rede_que_lancam_a_mesma_compra_avisam_o_gerente() {
    let mut c = loja_com_nota(3);
    let mut b = outro_caixa(&c.base, &c.ana, "Caixa B");
    comandar(&mut c.a, &c.ana, "compra_lancar", "em-a", lancar()).unwrap();
    comandar(&mut b, &c.bia, "compra_lancar", "em-b", lancar()).unwrap();
    for banco in [&c.a, &b] {
        sync::verificar_depois(&banco.conn).unwrap();
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM sync_conflito"), 0, "uma vez só não é aviso");
    }
    trocar(&mut [&mut c.a, &mut b]);
    conferir_o_aviso_da_compra_repetida(&c.a, &b, &c.ana);
}

/// A nota da entrega futura (6922), igual nos dois computadores, em rascunho.
fn loja_com_nota_da_entrega_futura() -> (Compra, Banco) {
    let mut c = loja_com_nota(3);
    c.a.conn.execute("UPDATE compra_item SET cfop = '6922'", []).unwrap();
    c.base = registro(&c.a, 0);
    let b = outro_caixa(&c.base, &c.ana, "Caixa B");
    (c, b)
}

/// O lançamento com todos os itens em "Não lançar": só as parcelas.
fn lancar_so_as_parcelas() -> Value {
    let itens: Vec<_> =
        (0..3).map(|i| json!({ "id": format!("item-{i:03}"), "acao": "ignorar", "fator": "1" })).collect();
    json!({ "id": "nota-1", "gerarPagar": true, "atualizarPrecos": true, "itens": itens, "trabalhoId": "" })
}

fn aviso_da_compra(b: &Banco, qual: &str) -> String {
    let avisos = sync::conflitos(&b.conn).unwrap();
    let dela: Vec<_> = avisos.iter().filter(|x| x.o_que == qual).collect();
    assert_eq!(dela.len(), 1, "{:?}", textos(&avisos));
    dela[0].texto.clone()
}

fn estornar_a_nota(b: &mut Banco, u: &str) {
    comandar(b, u, "compra_estornar", "estornar", json!({ "id": "nota-1", "motivo": "Engano" })).unwrap();
}

fn saldos(b: &Banco, c: &Compra) -> Vec<i64> {
    c.pecas.iter().map(|p| estoque::saldo(&b.conn, p).unwrap()).collect()
}

/// Sem rede, os dois lançam só as parcelas da mesma nota: as contas se repetem, e o estoque não mudou. O aviso não manda
/// acertar o estoque, nem depois de estornada nos dois.
#[test]
fn a_compra_repetida_so_com_as_parcelas_nao_manda_acertar_o_estoque() {
    let (mut c, mut b) = loja_com_nota_da_entrega_futura();
    comandar(&mut c.a, &c.ana, "compra_lancar", "em-a", lancar_so_as_parcelas()).unwrap();
    comandar(&mut b, &c.bia, "compra_lancar", "em-b", lancar_so_as_parcelas()).unwrap();
    trocar(&mut [&mut c.a, &mut b]);
    iguais(&c.a, &b, "as parcelas lançadas duas vezes");
    for banco in [&c.a, &b] {
        assert_eq!(contar(banco, "SELECT SUM(valor) FROM conta_pagar WHERE cancelado_em IS NULL"), 220_100);
        let texto = aviso_da_compra(banco, "Compra lançada mais de uma vez");
        assert!(texto.contains("Nenhum lançamento pôs peças no estoque: não o acerte por causa dela."), "{texto}");
        assert!(
            texto.contains("contas em A pagar ficaram repetidas") && !texto.contains("acerte o estoque"),
            "{texto}"
        );
    }
    // Sem rede de novo, os dois estornam.
    estornar_a_nota(&mut c.a, &c.ana);
    estornar_a_nota(&mut b, &c.bia);
    trocar(&mut [&mut c.a, &mut b]);
    for banco in [&c.a, &b] {
        assert_eq!(saldos(banco, &c), [5_000; 3]);
        let texto = aviso_da_compra(banco, "Compra estornada mais de uma vez");
        assert!(texto.contains("não há o que acertar") && !texto.contains("tirou as peças"), "{texto}");
    }
}

/// Decisões opostas, sem rede: um lança só as parcelas, e o outro lança com as peças. Depois da troca, a marca que fica nos
/// itens é "Não lançar", mas as peças entraram. O estorno, feito em qualquer um dos dois, tira o que entrou de verdade.
#[test]
fn o_estorno_tira_o_que_entrou_de_verdade_e_nao_o_que_a_marca_diz() {
    for estorna_em_a in [true, false] {
        let (mut c, mut b) = loja_com_nota_da_entrega_futura();
        comandar(&mut c.a, &c.ana, "compra_lancar", "em-a", lancar_so_as_parcelas()).unwrap();
        comandar(&mut b, &c.bia, "compra_lancar", "em-b", lancar()).unwrap();
        trocar(&mut [&mut c.a, &mut b]);
        iguais(&c.a, &b, "decisões opostas");
        for (banco, onde) in [(&c.a, "no outro caixa"), (&b, "(este caixa)")] {
            assert_eq!(
                contar(banco, "SELECT COUNT(*) FROM compra_item WHERE acao = 'ignorar'"),
                3,
                "a marca que ficou"
            );
            assert_eq!(saldos(banco, &c), [7_000; 3], "o que entrou");
            let ficha = json!(compras::ficha(&banco.conn, "nota-1").unwrap());
            assert_eq!(ficha["entraNoEstoque"], true);
            let aviso = ficha["avisoEstorno"].to_string();
            assert!(aviso.contains("pôs as peças no estoque: o estorno tira essas peças"), "{aviso}");
            let texto = aviso_da_compra(banco, "Compra lançada mais de uma vez");
            assert!(
                texto.contains("Só o lançamento feito ") && texto.contains(&format!("{onde} pôs as peças")),
                "{texto}"
            );
        }
        let quem = if estorna_em_a { &mut c.a } else { &mut b };
        estornar_a_nota(quem, &c.ana);
        trocar(&mut [&mut c.a, &mut b]);
        iguais(&c.a, &b, "estornada");
        for banco in [&c.a, &b] {
            assert_eq!(saldos(banco, &c), [5_000; 3], "estornada em A: {estorna_em_a}");
            assert_eq!(contar(banco, "SELECT COUNT(*) FROM conta_pagar WHERE cancelado_em IS NULL"), 0);
            let texto = aviso_da_compra(banco, "Compra lançada mais de uma vez");
            assert!(texto.contains("e depois estornada") && !texto.contains("cancele as que sobraram"), "{texto}");
        }
    }
}

/// O contrário: a marca diz que as peças entraram, e nenhum lançamento as pôs no estoque. O estorno não tira nada.
#[test]
fn o_estorno_nao_tira_a_peca_que_nunca_entrou() {
    let (mut c, _) = loja_com_nota_da_entrega_futura();
    comandar(&mut c.a, &c.ana, "compra_lancar", "em-a", lancar_so_as_parcelas()).unwrap();
    let ligar = "UPDATE compra_item SET acao = 'ligar', produto_id = ?1 WHERE id = 'item-000'";
    c.a.conn.execute(ligar, [&c.pecas[0]]).unwrap();
    assert_eq!(json!(compras::ficha(&c.a.conn, "nota-1").unwrap())["entraNoEstoque"], false);
    estornar_a_nota(&mut c.a, &c.ana);
    assert_eq!(saldos(&c.a, &c), [5_000; 3]);
}

/// Sem as alterações do lançamento no registro (a junção de duas lojas apaga as dos outros caixas), não dá para saber pelos
/// movimentos: vale a marca do item, como sempre, e as peças saem.
#[test]
fn sem_o_registro_do_lancamento_o_estorno_segue_a_marca() {
    let mut c = loja_com_nota(3);
    comandar(&mut c.a, &c.ana, "compra_lancar", "em-a", lancar()).unwrap();
    assert_eq!(saldos(&c.a, &c), [7_000; 3]);
    c.a.conn.execute("DELETE FROM alteracao", []).unwrap();
    assert_eq!(json!(compras::ficha(&c.a.conn, "nota-1").unwrap())["entraNoEstoque"], true);
    estornar_a_nota(&mut c.a, &c.ana);
    assert_eq!(saldos(&c.a, &c), [5_000; 3]);
}

/// Os dois lançaram com as peças. Estornada antes de o gerente acertar o estoque, a compra tira as peças dos dois
/// lançamentos; depois de ele acertar e tocar em "Entendi", as de um só. A tela diz qual dos dois antes de confirmar.
#[test]
fn o_estorno_da_compra_lancada_duas_vezes_acompanha_o_acerto_do_gerente() {
    for acertou in [false, true] {
        let mut c = loja_com_nota(3);
        let mut b = outro_caixa(&c.base, &c.ana, "Caixa B");
        comandar(&mut c.a, &c.ana, "compra_lancar", "em-a", lancar()).unwrap();
        comandar(&mut b, &c.bia, "compra_lancar", "em-b", lancar()).unwrap();
        trocar(&mut [&mut c.a, &mut b]);
        assert_eq!(saldos(&c.a, &c), [9_000; 3]);
        if acertou {
            for p in &c.pecas {
                estoque::ajustar(&c.a.conn, &c.a.dispositivo, &c.ana, p, "7", "Contagem").unwrap();
            }
            let aviso =
                sync::conflitos(&c.a.conn).unwrap().into_iter().find(|x| x.o_que.starts_with("Compra")).unwrap();
            sync::resolver_conflito(&c.a.conn, aviso.id, false, &c.ana).unwrap();
            trocar(&mut [&mut c.a, &mut b]);
        }
        let aviso = json!(compras::ficha(&b.conn, "nota-1").unwrap())["avisoEstorno"].to_string();
        let diz = if acertou { "as peças de um lançamento só" } else { "as peças de todos os lançamentos" };
        assert!(aviso.contains("Esta compra foi lançada 2 vezes") && aviso.contains(diz), "{aviso}");
        estornar_a_nota(&mut b, &c.bia);
        trocar(&mut [&mut c.a, &mut b]);
        iguais(&c.a, &b, "estornada");
        for banco in [&c.a, &b] {
            assert_eq!(saldos(banco, &c), [5_000; 3], "acertou antes: {acertou}");
        }
    }
}

/// O lançamento que parou no meio foi arquivado: aqui a compra não se muda nem se descarta, e quando o resto chega ela
/// entra lançada, igual nos dois computadores, sem nada esperando para sempre.
#[test]
fn a_compra_do_lancamento_arquivado_nao_se_muda_nem_se_descarta() {
    for corte in [1, 2, 3, 0] {
        let mut c = loja_com_nota(3);
        let desde = ultima(&c.a);
        comandar(&mut c.a, &c.ana, "compra_lancar", "lancar", lancar()).unwrap();
        let op = registro(&c.a, desde);
        let corte = if corte == 0 { op.len() - 1 } else { corte * op.len() / 4 };
        let onde = format!("parou em {corte} de {}", op.len());
        let mut b = outro_caixa(&c.base, &c.ana, "Caixa B");
        sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
        passam_horas(&b, 25);
        arquivar_a_unica(&b, &c.ana, "Lançamento de compra");
        let antes = ultima(&b);
        for qual in ["mudar", "descartar", "mudar"] {
            assert_eq!(mexer_na_compra(&mut b, &c.bia, qual).unwrap_err(), COMPRA_ARQUIVADA, "{onde}: {qual}");
        }
        assert_eq!(ultima(&b), antes, "{onde}: nada foi gravado");
        nada_ou_tudo_da_compra(&b, &c, &onde);
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM compra WHERE situacao = 'rascunho'"), 1, "{onde}");
        trocar(&mut [&mut c.a, &mut b]);
        iguais(&c.a, &b, &onde);
        for banco in [&c.a, &b] {
            conferir_uma_compra(banco, &c, &onde);
            assert!(sync::pendencias_da_troca(&banco.conn).unwrap().iter().all(|p| p.estado != "pendente"), "{onde}");
        }
    }
}

/// Sem rede, os dois lançam a mesma compra, e o lançamento do outro chega aos pedaços: só avisa quando ele entra inteiro.
#[test]
fn a_compra_lancada_nos_dois_so_avisa_quando_o_outro_lancamento_entra() {
    let mut c = loja_com_nota(3);
    let mut b = outro_caixa(&c.base, &c.ana, "Caixa B");
    let desde = ultima(&c.a);
    comandar(&mut c.a, &c.ana, "compra_lancar", "em-a", lancar()).unwrap();
    comandar(&mut b, &c.bia, "compra_lancar", "em-b", lancar()).unwrap();
    let op = registro(&c.a, desde);
    let lancamento = "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'lancamento'";
    for corte in 1..op.len() {
        sync::aplicar(&mut b.conn, &op[corte - 1..corte]).unwrap();
        sync::verificar_depois(&b.conn).unwrap();
        assert_eq!(contar(&b, lancamento), 0, "chegou {corte} de {}: ainda não entrou", op.len());
    }
    sync::aplicar(&mut b.conn, &op[op.len() - 1..]).unwrap();
    sync::verificar_depois(&b.conn).unwrap();
    assert_eq!(contar(&b, lancamento), 1, "entrou inteiro");
    trocar(&mut [&mut c.a, &mut b]);
    conferir_o_aviso_da_compra_repetida(&c.a, &b, &c.ana);
}

// ---------------------------------------------------------------------------
// O rascunho do trabalho que já acabou.
// ---------------------------------------------------------------------------

/// A frase de um trabalho sem frase própria.
const QUALQUER: &str = "Comece um trabalho novo.";

/// O que a pessoa lê ao guardar um trabalho deste tipo que já acabou (o próximo passo).
fn recusa_do_que_acabou(b: &Banco, u: &str, tipo: &str) -> String {
    let guardar = |id: &str| {
        let g = GuardarEntrada {
            id: id.into(),
            tipo: tipo.into(),
            estado: json!({ "nota": "digitada" }),
            chave_operacao: format!("k-{tipo}"),
            ..Default::default()
        };
        recuperacao::guardar(&b.conn, &b.dispositivo, u, g)
    };
    let id = guardar("").unwrap().id;
    b.conn
        .execute(
            "INSERT INTO trabalho_conclusao
             (id, trabalho_id, comando, operacao_hex, operador_id, documento_id, resumo, resultado, feita_em)
             VALUES (?1, ?1, 'x', ?1, ?2, 'doc', '', 'null', '2026-12-24')",
            [&id, u],
        )
        .unwrap();
    let e = guardar(&id).unwrap_err().to_string();
    e.strip_prefix("Este trabalho já foi concluído. ").unwrap_or_else(|| panic!("{tipo}: {e}")).to_string()
}

/// A recusa diz o nome do trabalho: só a venda fala em carrinho.
#[test]
fn guardar_o_que_ja_acabou_diz_o_nome_certo_do_trabalho() {
    let b = Banco::em_memoria().unwrap();
    let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    for (tipo, fim) in [
        ("venda", "Comece um carrinho novo."),
        ("devolucao", "Comece uma devolução nova."),
        ("compra", "Abra a compra de novo em Compras."),
        ("os", "Abra a ordem de serviço de novo."),
        ("receber", "Comece um recebimento novo."),
        ("caixa", "Confira o fechamento em Caixa."),
        ("peca", "Abra a peça de novo em Peças."),
        ("pessoa", "Abra o cadastro de novo."),
        ("importacao", "Comece uma importação nova."),
        ("janelinha", "Abra de novo o que você estava preenchendo."),
        ("encomenda", QUALQUER),
    ] {
        assert_eq!(recusa_do_que_acabou(&b, &u, tipo), fim, "{tipo}");
        assert_eq!(operacoes::tipos_que_se_concluem().any(|t| t == tipo), fim != QUALQUER, "{tipo}");
    }
}

/// Todo trabalho que um comando conclui tem a sua frase. A lista é a do programa: um tipo novo sem frase falha aqui.
#[test]
fn todo_trabalho_que_se_conclui_tem_a_sua_frase() {
    let b = Banco::em_memoria().unwrap();
    let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    let mut frases: Vec<String> = Vec::new();
    for tipo in operacoes::tipos_que_se_concluem() {
        let frase = recusa_do_que_acabou(&b, &u, tipo);
        assert_ne!(frase, QUALQUER, "{tipo}: falta a frase dele em recuperacao::o_que_fazer_depois");
        frases.push(frase);
    }
    let quantas = frases.len();
    assert!(quantas >= 9, "{quantas}");
    frases.sort();
    frases.dedup();
    assert_eq!(frases.len(), quantas, "cada um com a sua");
}

/// A operação passa a ser de `atras` dias atrás, também em cada mudança dela que vai na troca de dados.
fn feita_antes(b: &Banco, tabela: &str, atras: i64) {
    let quando = format!("strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-{atras} day')");
    b.conn
        .execute_batch(&format!(
            "UPDATE {tabela} SET criado_em = {quando};
             UPDATE alteracao SET dados = json_set(dados, '$.criado_em', {quando}) WHERE tabela = '{tabela}';"
        ))
        .unwrap();
}

/// A comissão não fecha sem o desconto de uma devolução que ainda está chegando, em cada ponto da chegada: a da venda do
/// período, e a de uma venda cuja comissão já fechou, que desconta no período em que foi feita.
#[test]
fn a_comissao_espera_a_devolucao_que_ainda_chega() {
    for ja_fechada in [false, true] {
        let mut l = loja_com_taxa(3, "vale", Some("5"));
        let (ana, venda) = (l.ana.clone(), l.venda.clone());
        feita_antes(&l.a, "venda", if ja_fechada { 9 } else { 1 });
        l.base = registro(&l.a, 0);
        let b0 = outro_caixa(&l.base, &ana, "Caixa B");
        let dia = |atras: i64| -> String {
            b0.conn.query_row("SELECT date('now', 'localtime', ?1)", [format!("-{atras} day")], |l| l.get(0)).unwrap()
        };
        let (ha_9, ontem) = (dia(9), dia(1));
        let desde = ultima(&l.a);
        let d = pedido(&l.a, &venda, "vale", Some("1"));
        comandar(&mut l.a, &ana, "devolucao_gravar", "dev", d).unwrap();
        let fim = ultima(&l.a);
        feita_antes(&l.a, "devolucao", 1);
        // (A mudança da data, feita só neste teste, fica de fora.)
        let novas: Vec<_> = registro(&l.a, desde).into_iter().filter(|x| x.seq <= fim).collect();
        assert!(novas.len() > 5, "{}", novas.len());
        for ate in 1..=novas.len() {
            let mut b = outro_caixa(&l.base, &ana, "Caixa B");
            if ja_fechada {
                comissoes::fechar(&b.conn, &b.dispositivo, &ana, &ana, &ha_9, &ha_9, "").unwrap();
                b.conn
                    .execute(
                        "UPDATE comissao_fechamento SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-5 day')",
                        [],
                    )
                    .unwrap();
            }
            let antes = contar(&b, "SELECT COUNT(*) FROM comissao_fechamento");
            sync::aplicar(&mut b.conn, &novas[..ate]).unwrap();
            let r = comissoes::fechar(&b.conn, &b.dispositivo, &ana, &ana, &ontem, &ontem, "");
            let onde = format!("ja fechada: {ja_fechada}, {ate} de {}", novas.len());
            if ate < novas.len() {
                let e = r.expect_err(&onde).to_string();
                assert!(
                    e.starts_with("Uma devolução da venda 1 · Caixa A, de ") && e.contains("ainda está chegando"),
                    "{onde}: {e}"
                );
                assert!(e.contains("Nada foi fechado."), "{onde}: {e}");
                assert_eq!(contar(&b, "SELECT COUNT(*) FROM comissao_fechamento"), antes, "{onde}");
            } else if ja_fechada {
                // Só há o desconto. O saldo segue para o próximo período sem gerar conta.
                assert!(r.unwrap().is_empty(), "{onde}");
                assert_eq!(contar(&b, "SELECT valor FROM comissao_fechamento WHERE conta_pagar_id IS NULL"), -450);
            } else {
                r.unwrap();
                assert_eq!(contar(&b, "SELECT valor FROM comissao_fechamento"), 450, "{onde}: 5% de R$ 90,00");
            }
        }
    }
}
