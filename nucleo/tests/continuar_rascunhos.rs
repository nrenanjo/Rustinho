//! 016 T081 (pedido do proprietário de 09/12/2026, "nada se perde"): o rascunho guardado e ainda aberto aparece "em
//! andamento"; o "Anotar" o deixa para depois; e, depois de um travamento ou de uma queda de energia, a entrada
//! seguinte da mesma pessoa no mesmo computador sabe quais rascunhos ficaram abertos (o aviso "Você tinha N
//! rascunho(s) em andamento", com Continuar), uma vez só. Dados de mentira.

use std::thread::sleep;
use std::time::Duration;

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::recuperacao::{self, GuardarEntrada};
use rustinho_nucleo::usuarios;
use serde_json::json;

/// As marcas de tempo são em milissegundos: um passo de espera separa a sessão do rascunho.
fn passo() {
    sleep(Duration::from_millis(8));
}

fn peca(alvo: &str, nome: &str, anotar: bool) -> GuardarEntrada {
    GuardarEntrada {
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

#[test]
fn t081_a_queda_deixa_o_aviso_uma_vez_e_o_rascunho_fica() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana.id).unwrap();
    passo();
    let g = recuperacao::guardar(&b.conn, &b.dispositivo, &ana.id, peca("", "Correia dentada", false)).unwrap();
    passo();
    // A energia acabou: a sessão não foi encerrada. A Ana entra de novo.
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana.id).unwrap();
    let p = painel(&b, &ana.id);
    assert_eq!(p.deixados_na_queda, vec![g.id.clone()], "o rascunho aberto na queda volta no aviso");
    let r = p.meus.iter().find(|r| r.id == g.id).expect("o rascunho fica nos Rascunhos");
    assert!(!r.em_andamento, "na sessão nova a ficha não está aberta");

    // O aviso foi mostrado: não volta, e o rascunho continua lá.
    assert_eq!(recuperacao::queda_vista(&b.conn, &b.dispositivo, &ana.id).unwrap(), 1);
    let p = painel(&b, &ana.id);
    assert!(p.deixados_na_queda.is_empty(), "o aviso aparece uma vez só");
    assert!(p.meus.iter().any(|r| r.id == g.id), "o rascunho continua nos Rascunhos");
}

#[test]
fn t081_saida_limpa_nao_avisa_e_o_anotado_nao_entra_no_aviso() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();

    // Saiu direito: nada de aviso.
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana.id).unwrap();
    passo();
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana.id, peca("", "Filtro de óleo", false)).unwrap();
    passo();
    recuperacao::encerrar_sessao(&b.conn, &b.dispositivo).unwrap();
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana.id).unwrap();
    assert!(painel(&b, &ana.id).deixados_na_queda.is_empty(), "saída limpa não é queda");

    // Caiu, mas o rascunho tinha sido anotado (deixado para depois de propósito): não é "em andamento".
    passo();
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana.id, peca("", "Vela de ignição", true)).unwrap();
    passo();
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana.id).unwrap();
    assert!(painel(&b, &ana.id).deixados_na_queda.is_empty(), "o anotado fica nos Rascunhos, sem aviso");
}

#[test]
fn t081_a_queda_de_uma_pessoa_nao_aparece_para_outra() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    let bia = usuarios::criar(&b.conn, &b.dispositivo, "Bia", "balcao-verde-2026", true).unwrap();
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana.id).unwrap();
    passo();
    let g = recuperacao::guardar(&b.conn, &b.dispositivo, &ana.id, peca("", "Pastilha de freio", false)).unwrap();
    passo();
    // Caiu com a Ana; quem entra primeiro é a Bia.
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &bia.id).unwrap();
    let pb = painel(&b, &bia.id);
    assert!(pb.deixados_na_queda.is_empty(), "a Bia não recebe o aviso da Ana");
    assert!(pb.meus.is_empty(), "nem vê o rascunho dela");
    assert_eq!(recuperacao::queda_vista(&b.conn, &b.dispositivo, &bia.id).unwrap(), 0, "nem apaga o aviso dela");
    passo();
    recuperacao::encerrar_sessao(&b.conn, &b.dispositivo).unwrap();
    // A Ana volta: o aviso é dela.
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana.id).unwrap();
    assert_eq!(painel(&b, &ana.id).deixados_na_queda, vec![g.id]);
}

#[test]
fn t081_em_andamento_anotar_e_concluir() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    recuperacao::registrar_entrada(&b.conn, &b.dispositivo, &ana.id).unwrap();
    passo();
    let g = recuperacao::guardar(&b.conn, &b.dispositivo, &ana.id, peca("", "Amortecedor", false)).unwrap();
    let achar = |b: &Banco| painel(b, &ana.id).meus.into_iter().find(|r| r.id == g.id);
    let r = achar(&b).unwrap();
    assert!(r.em_andamento && !r.anotado, "a ficha aberta está em andamento");

    // A tela guarda de novo com o id do rascunho (016 T081 F4: ficha nova só casa pelo id).
    let mesmo = |nome: &str, anotar: bool| GuardarEntrada { id: g.id.clone(), ..peca("", nome, anotar) };

    // Anotar: deixado para depois.
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana.id, mesmo("Amortecedor", true)).unwrap();
    let r = achar(&b).unwrap();
    assert!(r.anotado && !r.em_andamento, "o anotado não está em andamento");

    // Reaberto e mexido: volta a estar em andamento (o mesmo rascunho, sem duplicar).
    recuperacao::guardar(&b.conn, &b.dispositivo, &ana.id, mesmo("Amortecedor dianteiro", false)).unwrap();
    let p = painel(&b, &ana.id);
    assert_eq!(p.meus.len(), 1, "um rascunho só");
    assert!(p.meus[0].em_andamento && !p.meus[0].anotado);

    // Salvou a ficha: o rascunho sai.
    assert!(recuperacao::concluir_meu(&b.conn, &b.dispositivo, &ana.id, &g.id, "", "").unwrap());
    assert!(achar(&b).is_none(), "salva, a ficha sai dos Rascunhos");
}
