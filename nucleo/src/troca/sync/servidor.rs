//! Atender, a versão do par, retirado e `preparar_para`.
//!
//! Parte do `troca::sync` (passo 5.1: o texto veio do sync.rs sem mudança,
//! fora a visibilidade `pub(super)`, que tem o mesmo alcance de antes).

use super::*;

/// A3: este caixa está em modo seguro (banco com defeito): não troca dados.
pub(super) const TEXTO_MODO_SEGURO: &str =
    "O banco de dados deste caixa está com defeito (modo seguro): a troca de dados \
     está parada até restaurar um backup bom.";

/// Um fluxo de rádio só atende após a autorização dos dois caixas pela BT4.
/// Não há anúncio IP nem caminho de convite por este transporte.
pub fn atender_bluetooth(caminho: &Path, fluxo: impl crate::troca::fluxo::Fluxo, parar: &AtomicBool) -> Resultado<()> {
    let _trava = TRAVA.read().unwrap_or_else(|e| e.into_inner());
    let mut fio = bluetooth::aceitar(caminho, fluxo, Some(parar))?;
    let mut conn = abrir_conexao(caminho)?;
    let a = ajustes(&conn)?;
    let pedido = fio.receber(TAMANHO_PEDIDO, PRAZO_DO_PEDIDO, Some(parar))?;
    if matches!(pedido["tipo"].as_str(), Some("puxar" | "registro")) {
        let d = pedido["dispositivo"].as_str().unwrap_or_default();
        let nome = pedido["nome"].as_str().unwrap_or("");
        anotar_quem_pediu(registrar_sem_ip(&conn, d, nome).and_then(|_| registrar_versao(&conn, d, &pedido)))?;
    }
    atender_pedido(&mut conn, &a, fio.as_mut(), pedido)
}

/// Atende um pedido de outro caixa.
pub(super) fn atender(caminho: &Path, fluxo: TcpStream, parar: &AtomicBool) -> Resultado<()> {
    // Quem não manda o pedido em `PRAZO_DO_PEDIDO` é desligado.
    fluxo.set_read_timeout(Some(PRAZO_DO_PEDIDO)).ok();
    fluxo.set_write_timeout(Some(Duration::from_secs(30))).ok();
    let _trava = TRAVA.read().unwrap_or_else(|e| e.into_inner());
    // A3: banco com defeito (modo seguro): não entrega nada a ninguém.
    if estrutura::defeito(caminho).is_some() {
        return Ok(());
    }
    let mut conn = abrir_conexao(caminho)?;
    let a = ajustes(&conn)?;
    if !p4::troca_ativa(&conn, &a) {
        return Ok(());
    }
    // Banco copiado de outro computador: tem o identificador de troca do
    // caixa de onde veio e não pode trocar dados com ele até ser registrado
    // como caixa novo (veja `registrar_caixa_novo`).
    if crate::faixas::copia_detectada(&conn)? {
        return Ok(());
    }
    // DT-P4-27: o 1º byte (espiado, sem consumir) separa o P4 (TLS: 0x16) do P3 ("RST3").
    let mut primeiro = [0u8; 1];
    if matches!(fluxo.peek(&mut primeiro), Ok(1)) && primeiro[0] == 0x16 {
        return atender_p4(caminho, &mut conn, &a, fluxo, parar);
    }
    // T006b (D15): sem o protocolo 3, quem não fala o P4 (o aperto de mão TLS) não é atendido: a conexão fecha calada.
    p4::anotar_sem_repetir("troca de dados: conexão sem o protocolo 4 recusada");
    Ok(())
}

/// Atende pelo protocolo 4 (DT-P4-27): só se este caixa fala o P4; o aperto de mão
/// só aceita as chaves autorizadas agora; o `dispositivo` declarado tem de ser o da
/// aprovação da chave do canal. Depois, as mesmas regras de sempre. (010, T008: o
/// registro de caixas não vai mais em toda resposta; viaja pela `viagem`, em páginas,
/// quando o resumo é outro.)
fn atender_p4(
    caminho: &Path,
    conn: &mut Connection,
    a: &Ajustes,
    fluxo: TcpStream,
    parar: &AtomicBool,
) -> Resultado<()> {
    let Some(ctx) = p4::contexto(conn, caminho) else {
        return Ok(());
    };
    use crate::troca::protocolo4::canal;
    let outras = ctx.outras_autorizadas(conn)?;
    let id = &ctx.identidade.identidade;
    // T009: com convite ativo, uma chave desconhecida completa o aperto de mão, mas
    // só ganha o canal de entrada (o pedido do convite; nada da loja).
    let mut canal = if p4::tem_convite_ativo(conn, &ctx.loja)? {
        match canal::aceitar_com_ingresso(fluxo, id, &outras, p4::PRAZO_DO_APERTO, Some(parar))? {
            canal::Aceito::Autenticado(c) => c,
            canal::Aceito::Ingresso(mut c) => {
                let (pedido, prova) = c.receber_ingressar(TAMANHO_PEDIDO, PRAZO_DO_PEDIDO, Some(parar))?;
                let par = c.chave_do_par();
                let exportador = *c.exportador_convite();
                let resposta = p4::responder_ingresso(conn, &ctx, &par, &exportador, &pedido, &prova);
                c.responder(&resposta, Duration::from_secs(30), Some(parar))?;
                c.encerrar();
                return Ok(());
            }
        }
    } else {
        canal::aceitar_autorizado(fluxo, id, &outras, p4::PRAZO_DO_APERTO, Some(parar)).inspect_err(|e| {
            // C2-11: o aperto de mão recusado (chave fora do registro) fica no registro técnico.
            crate::registro::anotar(&format!("troca de dados (protocolo 4): conexão recusada no aperto de mão: {e}"));
        })?
    };
    #[cfg(test)]
    p4::ATENDIDAS_PELO_P4.fetch_add(1, Ordering::SeqCst);
    let par = canal.chave_do_par();
    let pedido = canal.receber_json(TAMANHO_PEDIDO, PRAZO_DO_PEDIDO, Some(parar))?;
    // A retomada da entrada (queda logo depois da aprovação): o caixa já aprovado
    // repete o pedido do convite pelo canal autenticado e recebe a mesma aprovação.
    if pedido["tipo"] == "ingressar" {
        let canal::MensagemIngresso::Ingressar { pedido, prova } = canal::MensagemIngresso::de_json(pedido)? else {
            return Ok(());
        };
        let exportador = *canal.exportador_convite();
        let resposta = p4::responder_ingresso(conn, &ctx, &par, &exportador, &pedido, &prova);
        return canal.responder_retomada(&resposta, Duration::from_secs(30), Some(parar));
    }
    let origem = canal.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let mut fio = p4::FioP4::novo(canal);
    // 010 (T006a, P7; H5, I5): a 1ª mensagem leva o resumo da linha-raiz de quem pede; outro (ou nenhum) é outra loja:
    // recusa, e o aviso do Início anota a tentativa.
    if pedido["raiz"].as_str() != Some(crate::troca::protocolo4::hex(&ctx.linha.resumo()).as_str()) {
        crate::loja::anotar_outra_loja(conn, pedido["nome"].as_str().unwrap_or(""), &origem)?;
        return fio.enviar(&json!({ "protocolo": PROTOCOLO, "dispositivo": a.dispositivo, "nome": a.nome,
                                   "esquema": estrutura::versao_da_estrutura() as i64, "recursos": RECURSOS,
                                   "recusado": crate::loja::TEXTO_COMPUTADOR_DE_OUTRA_LOJA }));
    }
    let disp = pedido["dispositivo"].as_str().unwrap_or_default().to_string();
    if ctx.chave_de(conn, &disp)? != Some(par) {
        p4::anotar_recusa_de_identidade(&disp, &par);
        return fio.enviar(&json!({ "protocolo": PROTOCOLO, "dispositivo": a.dispositivo, "nome": a.nome,
                                   "esquema": estrutura::versao_da_estrutura() as i64, "recursos": RECURSOS,
                                   "recusado": p4::TEXTO_CAIXA_NAO_CONFERE }));
    }
    atender_pedido(conn, a, &mut fio, pedido)
}

/// As regras da troca para um pedido já recebido pelo `fio` (DT-P4-12: o mesmo
/// atendimento para qualquer fio; hoje, o do protocolo 3).
pub(super) fn atender_pedido(conn: &mut Connection, a: &Ajustes, fio: &mut dyn Fio, pedido: Value) -> Resultado<()> {
    if pedido["tipo"] != "puxar" && pedido["tipo"] != "faixa" && pedido["tipo"] != "registro" {
        return Ok(());
    }
    if pedido["protocolo"].as_i64() != Some(PROTOCOLO) {
        return Err(Erro::validacao(PROTOCOLO_DIFERENTE));
    }
    // FALHA-01 (T006b, P5): a loja já foi conferida antes (o canal e a linha-raiz da 1ª mensagem); um caixa sem
    // usuários (entrando numa loja) não entrega nada (`sou_novo`, logo abaixo).
    // Pedido de faixa de códigos das peças: só o distribuidor atende, numa
    // gravação só (veja `faixas::atender_pedido`).
    if pedido["tipo"] == "faixa" {
        let resposta = responder_faixa(conn, &pedido)?;
        return fio.enviar(&resposta);
    }
    // Quem pediu também vira um par conhecido (com o endereço de onde veio).
    if let (Some(d), Some(origem)) = (pedido["dispositivo"].as_str(), fio.origem()) {
        let porta = pedido["porta"].as_u64().unwrap_or(crate::portatil::portas().0 as u64);
        if d != a.dispositivo {
            let nome = pedido["nome"].as_str().unwrap_or("");
            anotar_quem_pediu(
                registrar_par(conn, d, nome, &format!("{}:{porta}", origem.ip()))
                    .and_then(|_| registrar_versao(conn, d, &pedido)),
            )?;
        }
    }
    let quem = pedido["dispositivo"].as_str().unwrap_or_default().to_string();
    // Caixa retirado da loja: não recebe nada até o gerente readmitir. A conferência é uma leitura de agora, e não depende
    // de a anotação acima ter dado certo.
    if !quem.is_empty() && retirado(conn, &quem)? {
        return fio.enviar(&json!({ "protocolo": PROTOCOLO, "dispositivo": a.dispositivo, "nome": a.nome,
                     "esquema": estrutura::versao_da_estrutura() as i64, "recursos": RECURSOS,
                     "recusado": TEXTO_RETIRADO_LA }));
    }
    // 010 (T008): uma página do registro de caixas (quem pediu já foi conferido: o canal, a loja e a identidade).
    if pedido["tipo"] == "registro" {
        return fio.enviar(&super::viagem::responder_pagina(conn, &pedido)?);
    }
    // Passo 5.2, regra de versão homogênea (veja `RECURSO_CLASSES`): um caixa
    // de versão anterior não recebe nada, e o gerente vê o motivo aqui também.
    if !recursos_da_troca(&pedido) {
        if !quem.is_empty() {
            anotar_quem_pediu(
                conn.execute(
                    "UPDATE sync_par SET erro = ?2 WHERE dispositivo = ?1",
                    params![quem, PROTOCOLO_DIFERENTE],
                ),
            )?;
        }
        let (loja, novo) = crate::loja::campos(conn)?;
        return fio.enviar(&json!({ "protocolo": PROTOCOLO, "dispositivo": a.dispositivo, "nome": a.nome,
                     "esquema": estrutura::versao_da_estrutura() as i64, "recursos": RECURSOS,
                     "loja": loja, "novo": novo, "recusado": PROTOCOLO_DIFERENTE }));
    }
    // Etapa B da 0.9.20: só entre computadores com a mesma estrutura do banco (veja `mesma_estrutura`). Nada é lido nem
    // mandado, e os dois lados dizem à pessoa em qual computador falta atualizar o Rustinho.
    if !mesma_estrutura(&pedido) {
        let (daqui, dele) = (Some(estrutura::versao_da_estrutura() as i64), pedido["esquema"].as_i64());
        if !quem.is_empty() {
            anotar_quem_pediu(conn.execute(
                "UPDATE sync_par SET erro = ?2 WHERE dispositivo = ?1",
                params![quem, texto_da_estrutura(daqui, dele)],
            ))?;
        }
        let (loja, novo) = crate::loja::campos(conn)?;
        return fio.enviar(&json!({ "protocolo": PROTOCOLO, "dispositivo": a.dispositivo, "nome": a.nome,
                     "esquema": daqui, "recursos": RECURSOS, "loja": loja, "novo": novo,
                     "recusado": texto_da_estrutura(dele, daqui) }));
    }
    super::retiradas::receber(conn, fio, &quem, &pedido)?;
    let desde = pedido["desde"].as_i64().unwrap_or(0).max(0);
    let geracao = geracao(conn)?;
    let (minha_loja, sou_novo) = crate::loja::campos(conn)?;
    let seq_maxima = seq_maxima(conn)?;
    // O contador de quem pediu ainda vale neste banco? A alteração número
    // `desde` aqui tem de ser a mesma que ele recebeu (a "marca"). Se não é
    // (este banco voltou de um backup, é outro computador, foi copiado à
    // mão), ele recomeça do zero.
    if desde > 0 {
        let aqui: Option<String> =
            conn.query_row("SELECT id FROM alteracao WHERE seq = ?1", [desde], |l| l.get(0)).optional()?;
        if aqui.is_none() || aqui.as_deref() != pedido["marca"].as_str() {
            return fio.enviar(
                &json!({ "protocolo": PROTOCOLO, "dispositivo": a.dispositivo, "nome": a.nome, "alteracoes": [],
                         "temMais": false, "agoraMs": agora_ms(), "geracao": geracao, "seqMaxima": seq_maxima,
                         "recomecar": true, "esquema": estrutura::versao_da_estrutura() as i64, "recursos": RECURSOS,
                         "loja": minha_loja, "novo": sou_novo }),
            );
        }
    }
    // Caixa sem usuários (entrando numa loja): não tem dado próprio e não é a
    // fonte de loja nenhuma; o que recebeu de outro caixa não é repassado.
    let (mut lista, tem_mais) = if sou_novo { (Vec::new(), false) } else { alteracoes_desde(conn, desde, lote(conn))? };
    for a in &mut lista {
        a.incompativel = incompatibilidade_atual(a);
    }
    let mut resposta = json!({ "protocolo": PROTOCOLO, "dispositivo": a.dispositivo, "nome": a.nome, "alteracoes": lista,
                               "temMais": tem_mais, "agoraMs": agora_ms(), "geracao": geracao, "seqMaxima": seq_maxima,
                               "esquema": estrutura::versao_da_estrutura() as i64, "recursos": RECURSOS,
                               "loja": minha_loja, "novo": sou_novo });
    // 010 (T006a, P7; H5): numa loja da Beta, a resposta leva o resumo da linha-raiz (quem pediu confere).
    if let Some(r) = crate::loja::resumo_da_raiz(conn)? {
        resposta["raiz"] = json!(r);
    }
    // Passo 5.4: quem pediu mandou o resumo das tabelas e está em dia com
    // este caixa (já tem tudo daqui) — este também compara e devolve o seu.
    if let Some(r) = resumo_do_servidor(conn, &quem, &pedido, seq_maxima, sou_novo) {
        resposta["resumo"] = r;
    }
    // 010 (T008): o resumo do registro de caixas daqui, e se quem pediu precisa buscá-lo.
    super::viagem::campos_da_resposta(conn, &pedido, &mut resposta)?;
    fio.enviar(&resposta)
}

/// A anotação sobre quem pediu (o nome, o endereço, a versão, o motivo da recusa) é para a tela e para os caminhos: não
/// decide quem recebe nem o quê. Com o banco ocupado por outra gravação longa, ela fica para o próximo pedido, e a resposta
/// segue. Os outros erros continuam parando o atendimento.
fn anotar_quem_pediu<T>(r: Result<T, impl Into<Erro>>) -> Resultado<()> {
    match r.map_err(Into::into) {
        Ok(_) => Ok(()),
        Err(e) if erro_passageiro(&e) => {
            p4::anotar_sem_repetir(&format!("troca de dados: quem pediu não foi anotado agora: {e}"));
            Ok(())
        }
        Err(e) => Err(e),
    }
}

/// O resumo das tabelas deste caixa para a resposta (passo 5.4), comparado
/// com o de quem pediu, quando os dois estão em dia um com o outro. Erro aqui
/// não atrapalha a troca: fica no registro técnico.
fn resumo_do_servidor(conn: &Connection, quem: &str, pedido: &Value, seq_maxima: i64, sou_novo: bool) -> Option<Value> {
    let dele = &pedido["resumo"];
    if sou_novo || quem.is_empty() || !dele.is_object() || dele["cursorDoOutro"].as_i64() != Some(seq_maxima) {
        return None;
    }
    let r = resumo_agora(conn, quem).and_then(|meu| comparar_resumos(conn, quem, &meu, dele).map(|_| meu));
    match r {
        Ok(meu) => Some(meu),
        Err(e) => {
            crate::registro::anotar(&format!("troca de dados: resumo das tabelas: {e}"));
            None
        }
    }
}

pub(super) const TEXTO_RETIRADO_AQUI: &str =
    "Este caixa foi retirado da loja. Para ele voltar a trocar dados, o gerente precisa readmiti-lo em \
     Configurações › Simultaneidade › Caixas.";
pub(super) const TEXTO_RETIRADO_LA: &str =
    "Este caixa foi retirado da loja pelo gerente. Para voltar a trocar dados, o gerente \
     precisa readmiti-lo em Configurações › Simultaneidade › Caixas, num caixa da loja.";

/// Guarda a versão que o outro caixa informou (estrutura do banco e
/// recursos). Caixa que não informa é de antes da 0.9.15: fica sem
/// compatibilidade confirmada (um caixa que voltou a uma versão antiga perde
/// a confirmação na hora).
pub(crate) fn registrar_versao(conn: &Connection, dispositivo: &str, mensagem: &Value) -> Resultado<()> {
    // Uma página de registro só informa o caminho. A versão já foi
    // conferida na puxada que pediu essas páginas.
    if mensagem["tipo"] == "registro" {
        return Ok(());
    }
    let esquema = mensagem["esquema"].as_i64();
    let recursos: Vec<String> = mensagem["recursos"]
        .as_array()
        .map(|l| l.iter().filter_map(|v| v.as_str().map(str::to_string)).take(32).collect())
        .unwrap_or_default();
    // A confirmação dos rascunhos de OS tem seu próprio prazo. A troca do lote
    // exige também a estrutura atual e o suporte às pendências.
    let compativel = esquema.is_some_and(|e| e >= ESQUEMA_RASCUNHO);
    conn.execute(
        "UPDATE sync_par SET esquema = ?2, recursos = ?3,
                compativel_em = CASE WHEN ?4 THEN ?5 ELSE NULL END
          WHERE dispositivo = ?1",
        params![dispositivo, esquema, recursos.join(","), compativel, tempo::agora()],
    )?;
    if mesma_estrutura(mensagem)
        && recursos_da_troca(mensagem)
        && mensagem["recusado"].is_null()
        && !retirado(conn, dispositivo)?
    {
        // O que não ia para ele por ser de versão antiga agora vai (a
        // numeração dele ficou antes dessas alterações).
        conn.execute(
            "UPDATE sync_pendencia SET estado = 'resolvida', resolvido_em = ?2, atualizado_em = ?2
              WHERE lado = 'nao_enviada' AND par = ?1 AND estado = 'pendente'",
            params![dispositivo, tempo::agora()],
        )?;
    }
    Ok(())
}

/// O caixa foi retirado da loja (configuração da loja, vale em todos)?
pub fn retirado(conn: &Connection, dispositivo: &str) -> Resultado<bool> {
    // 010 (T006a, P5; I2): numa loja da Beta, só a retirada assinada vale (o bloqueio de antes não).
    if let Some(lr) = crate::troca::protocolo4::guardado::raiz(conn)? {
        let (_, reg) = crate::troca::protocolo4::guardado::registro(conn, &lr)?;
        return Ok(reg.dispositivo_retirado(dispositivo));
    }
    Ok(config::ler(conn, &format!("{PREFIXO_RETIRADO}{dispositivo}"))?.is_some_and(|v| !v.trim().is_empty()))
}

/// Só os testes históricos exercitam os formatos anteriores ao da loja.
#[cfg(test)]
/// Prepara o lote para o caixa `quem`:
/// - caixa que entende pendências (0.9.15+): o que a versão dele não
///   consegue gravar vai marcado ("incompativel") e ele guarda sem aplicar;
/// - caixa antigo (não informa recursos): o lote **para** na primeira
///   alteração que ele não consegue gravar com segurança (incompatível ou
///   com dados estragados). Ele não pode pular nada: a numeração dele
///   avançaria e a alteração se perderia para ele. Fica anotado aqui (lado
///   "nao_enviada") e o gerente vê o motivo.
pub(crate) fn preparar_para(
    conn: &Connection,
    quem: &str,
    pedido: &Value,
    mut lista: Vec<Alteracao>,
    tem_mais: bool,
) -> Resultado<(Vec<Alteracao>, bool)> {
    let recursos: Vec<&str> =
        pedido["recursos"].as_array().map(|l| l.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
    let esquema = pedido["esquema"].as_i64().unwrap_or(ESQUEMA_LEGADO);
    if recursos.contains(&RECURSO_PENDENCIAS) {
        for a in &mut lista {
            a.incompativel = incompatibilidade(esquema, a);
        }
        return Ok((lista, tem_mais));
    }
    let mut cache: Vec<(String, Vec<String>)> = Vec::new();
    let mut corte = None;
    for (i, a) in lista.iter().enumerate() {
        let motivo = if let Some(m) = incompatibilidade(esquema, a) {
            Some(m)
        } else if a.tabela == "config" && !config_da_loja(&a.chave) {
            None
        } else {
            if !cache.iter().any(|c| c.0 == a.tabela) {
                let (_, chave) = colunas(conn, &a.tabela)?;
                cache.push((a.tabela.clone(), chave));
            }
            let chave = &cache.iter().find(|c| c.0 == a.tabela).expect("acabou de entrar").1;
            invalida(a, chave)
        };
        if let Some(m) = motivo {
            corte = Some((i, m));
            break;
        }
    }
    let Some((i, motivo)) = corte else {
        if let Some(ultima) = lista.last() {
            conn.execute(
                "UPDATE sync_pendencia SET estado = 'resolvida', resolvido_em = ?3, atualizado_em = ?3
                  WHERE lado = 'nao_enviada' AND par = ?1 AND seq <= ?2 AND estado = 'pendente'",
                params![quem, ultima.seq, tempo::agora()],
            )?;
        }
        return Ok((lista, tem_mais));
    };
    let a = &lista[i];
    if !quem.is_empty() {
        let agora = tempo::agora();
        conn.execute(
            "INSERT INTO sync_pendencia (lado, par, alteracao_id, origem, seq, tabela, chave, operacao, dispositivo, quando,
                                         motivo, detalhe, criado_em, atualizado_em)
             VALUES ('nao_enviada', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?3, ?8, 'incompativel_esquema', ?9, ?10, ?10)
             ON CONFLICT (lado, par, alteracao_id) DO UPDATE SET atualizado_em = excluded.atualizado_em,
                 tentativas = sync_pendencia.tentativas + 1
               WHERE sync_pendencia.estado = 'pendente'",
            params![quem, a.id, a.dispositivo, a.seq, a.tabela, a.chave, a.operacao, a.quando, motivo, agora],
        )?;
    }
    lista.truncate(i);
    // `temMais` falso: ele não pede de novo na hora (pediria o mesmo).
    Ok((lista, false))
}
