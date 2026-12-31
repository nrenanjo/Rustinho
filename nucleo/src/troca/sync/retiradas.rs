//! Retiradas de gerente. A confirmação é da identidade que respondeu no canal
//! da loja, só depois da aplicação das contas. Um terceiro não confirma por ela.
use super::*;
use crate::troca::protocolo4::contas::{EstadoDasContas, ResultadoDoPedido};
use crate::troca::protocolo4::{acao, de_hex, guardado, hex, Chave};
use std::collections::BTreeMap;

pub(super) use acao::Atualizacao;

fn resumo(estado: &EstadoDasContas) -> String {
    let aplicadas = estado.retiradas_aplicadas();
    if aplicadas.is_empty() && estado.retiradas_cruzadas.is_empty() {
        return String::new();
    }
    let mut h = Sha256::new();
    h.update(b"rustinho/p4/retiradas-aplicadas");
    for id in aplicadas {
        h.update([1]);
        h.update(id);
    }
    for id in &estado.retiradas_cruzadas {
        h.update([2]);
        h.update(id);
    }
    hex(&h.finalize())
}

pub(super) fn informar(conn: &Connection, msg: &mut Value) -> Resultado<()> {
    if let Some(e) = acao::estado_em_memoria(conn)? {
        let r = resumo(&e);
        if !r.is_empty() {
            msg["retiradasAplicadas"] = json!(r);
            // Uma retirada por conta e as junções assinadas por cada gerente.
            msg["retiradasConfirmadas"] = json!(e.retiradas_aplicadas().iter().map(|id| hex(id)).collect::<Vec<_>>());
        }
    }
    Ok(())
}

fn chave(par: &Chave) -> String {
    format!("p4_registro_visto:gerentes:{}", hex(par))
}

#[cfg(test)]
#[test]
fn senha_unica_juncao_recibos_de_mais_de_oitenta_usuarios() {
    let b = crate::banco::Banco::em_memoria().unwrap();
    let lista = (0..81).map(|n| format!("{n:064x}")).collect::<Vec<_>>();
    let par = [1; 32];
    confirmar(&b.conn, &par, &json!({"retiradasConfirmadas":lista})).unwrap();
    assert_eq!(config::ler(&b.conn, &chave(&par)).unwrap().unwrap().split(',').count(), 81);
}

pub(super) fn confirmar(conn: &Connection, par: &Chave, msg: &Value) -> Resultado<()> {
    let mut recibos = std::collections::BTreeSet::new();
    if let Some(lista) = msg["retiradasConfirmadas"].as_array() {
        use crate::troca::protocolo4::contas::{CONTAS_MAXIMAS, MUDANCAS_COMUNS};
        if lista.len() > CONTAS_MAXIMAS * (1 + MUDANCAS_COMUNS) {
            return Err(Erro::validacao("A lista de retiradas não confere."));
        }
        for r in lista.iter().filter_map(Value::as_str).filter(|r| viagem::rotulo_valido(r)) {
            recibos.insert(r);
        }
    }
    let valor = recibos.into_iter().collect::<Vec<_>>().join(",");
    let k = chave(par);
    if config::ler(conn, &k)?.as_deref().unwrap_or_default() != valor {
        config::gravar(conn, &k, &valor)?;
    }
    Ok(())
}

/// 0.9.20: o que foi pedido chegou aos outros computadores, mas não é o que vale.
const TEXTO_OUTRA_DECISAO: &str =
    "Outro gerente decidiu diferente sobre esta pessoa ao mesmo tempo. Confira o cargo dela em Usuários.";

/// Como ficou o que um gerente pediu, em `eventos`. `anulada`: nada mudou, porque os dois gerentes se retiraram ao mesmo
/// tempo ou a loja ficaria sem gerente. `aviso`: o texto que a janela mostra no lugar da confirmação. `pendentes`: os
/// computadores que ainda não receberam.
pub(crate) fn estado_da_retirada(conn: &Connection, eventos: &Value) -> Resultado<Value> {
    let invalida = || Erro::campo("eventos", "Confira a retirada na lista de usuários.");
    let ids = eventos.as_array().filter(|ids| !ids.is_empty()).ok_or_else(invalida)?;
    let raiz = guardado::raiz(conn)?.ok_or_else(invalida)?;
    let (estado, registro) = guardado::registro(conn, &raiz)?;
    let mut anulada = false;
    let mut aviso = None;
    let mut esperados = Vec::new();
    for valor in ids {
        let id = valor.as_str().and_then(de_hex::<32>).ok_or_else(invalida)?;
        match estado.resultado_do_pedido(&id).ok_or_else(invalida)? {
            ResultadoDoPedido::Anulado => {
                anulada = true;
                continue;
            }
            ResultadoDoPedido::OutraDecisao => aviso = Some(TEXTO_OUTRA_DECISAO.to_string()),
            ResultadoDoPedido::OutroCadastro(ficou) => {
                let nome = crate::usuarios::buscar(conn, &ficou)?.nome;
                aviso.get_or_insert_with(|| {
                    format!("Estes cadastros também foram juntados em outro computador. A pessoa aparece agora como {nome}.")
                });
            }
            ResultadoDoPedido::Feito => {}
        }
        // A senha de caixa que alguém deu à pessoa sem saber da gerência também põe o cargo em dúvida.
        if let Some(pessoa) = estado.mantida_gerente(&id) {
            if guardado::cargo_pendente(conn, &estado, pessoa)?.is_some() {
                aviso = Some(TEXTO_OUTRA_DECISAO.to_string());
            }
        }
        esperados.push(valor.as_str().unwrap_or_default());
    }
    let eu = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
    let mut caixas = BTreeMap::new();
    for a in registro.aprovacoes.values() {
        if a.dispositivo() == eu || !registro.autorizada(&a.chave()) {
            continue;
        }
        let recibos = config::ler(conn, &chave(&a.chave()))?.unwrap_or_default();
        if !anulada && !esperados.iter().all(|i| recibos.split(',').any(|r| *i == r)) {
            let nome = if a.nome().trim().is_empty() { a.dispositivo() } else { a.nome() };
            caixas.insert(a.dispositivo().to_owned(), nome.to_owned());
        }
    }
    Ok(json!({"pendentes":caixas.into_values().collect::<Vec<_>>(),"anulada":anulada,"aviso":aviso}))
}

/// O caixa que gravou a retirada pode iniciar a troca. O outro solicita as
/// páginas no mesmo canal, com os mesmos limites e a mesma validação da puxada.
pub(super) fn receber(conn: &mut Connection, fio: &mut dyn Fio, dono: &str, pedido: &Value) -> Resultado<()> {
    let Some(par) = fio.chave_do_par() else { return Ok(()) };
    let Some(id) = pedido["retiradasAplicadas"].as_str().filter(|s| viagem::rotulo_valido(s)) else {
        return confirmar(conn, &par, pedido);
    };
    let Some(copia) = pedido["resumoRegistro"].as_str() else { return Ok(()) };
    if let Some(e) = acao::estado_em_memoria(conn)? {
        if resumo(&e) != id && config::ler(conn, &viagem::chave_visto(dono))?.as_deref() != Some(copia) {
            let _atualizando = Atualizacao::iniciar(conn);
            let pedir = |pagina: usize, copia: &str, prazo: Duration| {
                let busca = json!({"tipo":"buscarRetiradas","protocolo":PROTOCOLO,"pagina":pagina,"copia":copia});
                fio.enviar(&busca).map_err(|e| (e, false))?;
                fio.receber(viagem::PAGINA_MAXIMA, prazo, None).map_err(|e| (e, false))
            };
            viagem::buscar_com_prioridade(conn, dono, copia, pedir, Instant::now(), true)?;
        }
    }
    confirmar(conn, &par, pedido)
}

pub(super) fn resposta(
    conn: &Connection,
    fio: &mut dyn Fio,
    pedido: &Value,
    parar: Option<&AtomicBool>,
) -> Resultado<Value> {
    let inicio = Instant::now();
    for _ in 0..=viagem::PAGINAS_MAXIMAS * 4 {
        let r = fio.receber(TAMANHO_MAXIMO, Duration::from_secs(30), parar)?;
        if r["tipo"] != "buscarRetiradas" {
            return Ok(r);
        }
        if r["protocolo"] != PROTOCOLO
            || pedido["retiradasAplicadas"].is_null()
            || fio.chave_do_par().is_none()
            || inicio.elapsed() > viagem::PRAZO_DA_PASSADA
            || pedido["raiz"].as_str() != crate::loja::resumo_da_raiz(conn)?.as_deref()
        {
            return Err(Erro::validacao("Não foi possível confirmar as alterações dos gerentes."));
        }
        fio.enviar(&viagem::responder_pagina(conn, &r)?)?;
    }
    Err(Erro::validacao(viagem::TEXTO_PASSADA_GRANDE))
}
