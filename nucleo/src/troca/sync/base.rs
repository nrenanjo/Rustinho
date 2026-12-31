//! Constantes do protocolo, a trava da troca (pausar/travar) e os lotes.
//!
//! Parte do `troca::sync` (passo 5.1: o texto veio do sync.rs sem mudança,
//! fora a visibilidade `pub(super)`, que tem o mesmo alcance de antes).

use super::*;

pub const PORTA_TCP: u16 = crate::portatil::PORTA_TCP_DE_SEMPRE;
pub const PORTA_UDP: u16 = crate::portatil::PORTA_UDP_DE_SEMPRE;
/// Alterações em cada resposta da troca. O caixa que recebe aplica cada
/// resposta numa transação só (tudo ou nada), segurando a escrita do banco
/// enquanto isso, e o balcão espera a vez por 5 s (`Banco::preparar`, D-05).
/// Com 2000, num computador carregado, a escrita ficou presa de 7 a 9 s e a
/// venda do balcão falhou (achado do t2_5, frente F89). Com 200, a mesma
/// troca vem em mais respostas, cada uma curta; o protocolo não muda.
pub(super) const LOTE: i64 = 200;
/// Resposta com um lote de alterações.
pub(super) const TAMANHO_MAXIMO: usize = 64 * 1024 * 1024;
/// T088 (OPUS-D-7): o lote também para neste tamanho de dados (os registros grandes, como o XML de uma compra,
/// vão em mais respostas; uma resposta nunca chega perto do `TAMANHO_MAXIMO`, que quem recebe recusa). Um
/// registro sozinho maior vai sozinho.
pub(super) const BYTES_DO_LOTE: usize = 16 * 1024 * 1024;
/// Pedido de outro caixa (é sempre pequeno).
pub(super) const TAMANHO_PEDIDO: usize = 64 * 1024;
/// Conexões atendidas ao mesmo tempo (as outras esperam a próxima rodada).
pub(super) const CONEXOES_MAXIMAS: usize = 8;
/// Diferença de relógio entre caixas que já vira aviso.
pub(super) const RELOGIO_TOLERANCIA_MS: i64 = 2 * 60 * 1000;
/// Versão do protocolo, também dentro de cada pedido e resposta.
pub const PROTOCOLO: i64 = 3;
pub(super) const PROTOCOLO_DIFERENTE: &str =
    "O outro caixa está com outra versão do Rustinho. Atualize todos os caixas para a mesma versão.";
/// Recursos da troca de dados que este Rustinho entende. Vão no pedido e na
/// resposta (campo novo: um caixa de antes da 0.9.15 não manda e ignora).
/// "pendencias-v1": o caixa guarda inteira, em `sync_pendencia`, a alteração
/// que não consegue aplicar, e a numeração dele avança sem perdê-la.
/// "loja-v1" (FALHA-01): o caixa manda a identidade da loja e confere a do
/// outro antes de entregar ou aplicar qualquer coisa (veja `loja`).
/// "classes-v1" (passo 5.2): veja [`RECURSO_CLASSES`].
/// "saidas_com_efeito" (017): veja [`RECURSO_SAIDAS`].
pub const RECURSOS: &[&str] = &[RECURSO_PENDENCIAS, crate::loja::RECURSO, RECURSO_CLASSES, RECURSO_SAIDAS];
/// 017 (T009; desenho v2 §1.3.5): neste computador, a saída de um gerente tem efeito. Um da versão anterior guarda a saída
/// e a repassa, mas a pessoa ainda entra nele como gerente: a lista de computadores pede para atualizá-lo. Só informa: a
/// troca de dados não muda.
pub const RECURSO_SAIDAS: &str = "saidas_com_efeito";
pub const RECURSO_PENDENCIAS: &str = "pendencias-v1";
/// Passo 5.2 da dev.3.3 (DP-15): o caixa troca dados com as classes do
/// `dados::esquema` — o `produto_gtin` viaja; o índice de busca da peça
/// (`busca`, `codigos` e, com a 7.5, `nome_normalizado`) e o último acesso
/// do usuário não viajam, e quem recebe refaz o índice.
///
/// Regra de versão homogênea (`ARQUITETURA_ALVO_RUSTINHO.md` §5.3.4: "mudar
/// a classe de uma tabela exige todos os caixas na mesma versão"): com um
/// caixa que não diz este recurso (versão anterior), não há troca de dados
/// em nenhum sentido. Ele não refaria o índice das peças que recebe (ficariam
/// sem busca lá) e não guardaria os GTINs. Os dois lados mostram o aviso de
/// versão ([`PROTOCOLO_DIFERENTE`]); nada se perde: o log de cada caixa
/// continua guardado e vai inteiro depois que todos forem atualizados.
pub const RECURSO_CLASSES: &str = "classes-v1";

/// Só se avança a numeração se o outro caixa também souber guardar uma
/// alteração que não conseguiu aplicar, mesmo com a mesma estrutura.
pub(super) fn recursos_da_troca(mensagem: &Value) -> bool {
    mensagem["recursos"].as_array().is_some_and(|lista| recursos_obrigatorios(lista.iter().filter_map(Value::as_str)))
}

pub(super) fn recursos_obrigatorios<'a>(lista: impl Iterator<Item = &'a str> + Clone) -> bool {
    [RECURSO_CLASSES, RECURSO_PENDENCIAS].iter().all(|r| lista.clone().any(|v| v == *r))
}

/// 0.9.20 (projeto de peças e preços, etapa B): o outro computador usa a mesma estrutura do banco que este? Sem isso não
/// há troca de dados em nenhum sentido, nem pedido de códigos: o preço mudado à mão e a mudança que só entra inteira
/// dependem de os dois gravarem as mesmas coisas. A numeração não anda e nada se perde: o registro de cada caixa espera
/// guardado e vai inteiro quando os dois tiverem a mesma versão.
pub fn mesma_estrutura(mensagem: &Value) -> bool {
    mensagem["esquema"].as_i64() == Some(estrutura::versao_da_estrutura() as i64)
}

/// Quem lê isto está no computador que tem a versão mais antiga.
pub const TEXTO_ATUALIZAR_ESTE: &str =
    "O outro computador está com uma versão mais nova do Rustinho, e a troca de dados \
     espera os dois ficarem iguais. Nada se perdeu: atualize o Rustinho neste computador, e ela continua sozinha.";
/// Quem lê isto está no computador que tem a versão mais nova.
pub const TEXTO_ATUALIZAR_O_OUTRO: &str = "O outro computador está com uma versão mais antiga do Rustinho, e a troca de \
     dados espera os dois ficarem iguais. Nada se perdeu: atualize o Rustinho no outro computador, e ela continua sozinha.";

/// O que dizer a quem está no computador de estrutura `de_quem_le` sobre o outro, de estrutura `do_outro` (quem não
/// informa a estrutura é de uma versão antiga).
pub(super) fn texto_da_estrutura(de_quem_le: Option<i64>, do_outro: Option<i64>) -> &'static str {
    if de_quem_le.unwrap_or(0) < do_outro.unwrap_or(0) {
        TEXTO_ATUALIZAR_ESTE
    } else {
        TEXTO_ATUALIZAR_O_OUTRO
    }
}
/// Estrutura do banco (user_version) que entende o rascunho de OS (0.9.15).
pub const ESQUEMA_RASCUNHO: i64 = 23;
/// Estrutura do banco que tem os GTINs da peça (`produto_gtin`, 0024, 0.9.18).
/// Antes dela a tabela não existe (matriz de compatibilidade; passo 5.2).
pub const ESQUEMA_GTINS: i64 = 24;
/// Estrutura que tem o acerto do vale usado além do valor (`vale.acertado`, 0030, 0.9.19).
pub const ESQUEMA_VALE_ACERTADO: i64 = 30;
/// Estrutura que tem as peças juntadas (`produto_juncao`, 0031, 0.9.19).
pub const ESQUEMA_JUNCAO: i64 = 31;
/// Estrutura que tem a marca da peça apagada (`produto_apagado`, 0037, 0.9.20; 016 T075).
pub const ESQUEMA_PECA_APAGADA: i64 = 37;
/// Estrutura em que o rascunho viaja (`trabalho` com `pela_troca`, 0037, 0.9.20; 016 T081 F4). Antes dela a tabela é
/// só do computador e não tem como guardar o rascunho de outro.
pub const ESQUEMA_RASCUNHOS: i64 = 37;
/// Estrutura que entende o "caixa da loja toda" (a gaveta num computador só; 0037, 0.9.20; 016 T076). Antes dela, um
/// computador ignora a chave da gaveta e continuaria abrindo o próprio caixa: a opção só liga com todos nela.
pub const ESQUEMA_CAIXA_DA_LOJA: i64 = 37;
/// Estrutura que tem o vocabulário e as escolhas do corretor (`vocabulario_uso`, `vocabulario_esquecido`,
/// `usuario_preferencia`; 0041, 0.9.20; T079). Antes dela as tabelas não existem.
pub const ESQUEMA_CORRETOR: i64 = 41;
/// Estrutura que tem o uso das contas de operador (`conta_uso`, 0048, 0.9.20). Antes dela a tabela não existe.
pub const ESQUEMA_USO_DAS_CONTAS: i64 = 48;
/// O histórico de repasses de cheques desfeitos só existe a partir da estrutura 55.
pub const ESQUEMA_REPASSE_DESFEITO: i64 = 55;
/// Caixa que não informa a estrutura é de antes da 0.9.15: tratado como a
/// 0.9.14 (estrutura 22).
pub const ESQUEMA_LEGADO: i64 = 22;
/// Depois de quantos dias sem confirmar a versão um caixa deixa de contar como
/// compatível (bloqueia rascunhos de OS novos até confirmar de novo).
pub const PRAZO_COMPATIBILIDADE_DIAS: i64 = 7;
/// Pendências recebidas guardadas de um mesmo caixa, no máximo. Passou disso,
/// a troca com ele para (sem avançar a numeração) até alguém olhar.
pub const PENDENCIAS_MAXIMAS: i64 = 1000;
/// Prefixo da configuração que diz que um caixa foi retirado da loja (vai
/// para todos os caixas; um caixa antigo ignora).
pub const PREFIXO_RETIRADO: &str = "caixa_retirado:";
/// C-M4 da R1 (0.9.19, etapa 3): o computador que emite numa série fiscal ("fiscal_estacao:<modelo>:<série>"). Vai
/// para todos os caixas: dois computadores na mesma série dariam o mesmo número de nota.
pub const PREFIXO_ESTACAO_FISCAL: &str = "fiscal_estacao:";

/// Confirmações de último número independentes da posse da série.
pub const PREFIXO_PISO_CONFIRMADO: &str = "fiscal_piso_confirmado:";

/// Enquanto um backup é restaurado, a troca de dados espera (e vice-versa).
pub(super) static TRAVA: RwLock<()> = RwLock::new(());

/// Uma vaga de atendimento. Ao sair de cena (fim normal, erro ou pânico da
/// tarefa) a vaga volta (C-01): o contador nunca fica preso.
pub(super) struct Vaga(pub(super) Arc<AtomicUsize>);

impl Vaga {
    pub(super) fn pegar_de(contador: &Arc<AtomicUsize>) -> Option<Vaga> {
        let mut atual = contador.load(Ordering::SeqCst);
        loop {
            if atual >= CONEXOES_MAXIMAS {
                return None;
            }
            match contador.compare_exchange(atual, atual + 1, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => return Some(Vaga(contador.clone())),
                Err(outro) => atual = outro,
            }
        }
    }
}

/// Conexões atendidas ao mesmo tempo vindas de um mesmo endereço.
pub(super) const VAGAS_POR_ORIGEM: usize = 2;
/// Prazo para quem conectou mandar o pedido (um caixa de verdade manda na
/// hora; o pedido é pequeno).
pub(super) const PRAZO_DO_PEDIDO: Duration = Duration::from_secs(2);
/// Conexões que chegaram e ainda não mandaram nada (esperam numa fila, sem
/// tarefa e sem vaga; a mais antiga sai quando a fila enche).
pub(super) const NA_FILA_MAXIMO: usize = 64;

/// Uma conexão sendo atendida pelo servidor.
pub(super) struct Atendimento {
    pub(super) ip: std::net::IpAddr,
    pub(super) tarefa: thread::JoinHandle<()>,
}

/// Uma conexão na fila, esperando o pedido chegar.
pub(super) struct NaFila {
    pub(super) fluxo: TcpStream,
    pub(super) ip: std::net::IpAddr,
    pub(super) desde: Instant,
}

impl Drop for Vaga {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Para a troca de dados enquanto a guarda existir (restaurar backup).
pub fn pausar() -> RwLockWriteGuard<'static, ()> {
    #[cfg(test)]
    return pausar_nos_testes();
    #[cfg(not(test))]
    TRAVA.write().unwrap_or_else(|e| e.into_inner())
}

/// Só nos testes (0.9.18, C1): no programa há um banco por processo e o
/// outro caixa é outro processo. Nos testes, um teste que restaura backup e
/// outro que troca dados com um servidor do MESMO processo dividem esta
/// trava. A `RwLock` dá a vez a quem espera para escrever: com a restauração
/// esperando, o servidor do próprio processo não consegue ler, o cliente que
/// segura a leitura espera por ele, e os dois ficam parados até o prazo de
/// 30 s do cliente (os "os error 11" dos testes em paralelo). Aqui a
/// restauração tenta sem bloquear quem lê; ela entra no primeiro intervalo
/// sem leitores. Depois de pegar a trava, o efeito é o mesmo do programa:
/// ninguém troca dados até a restauração terminar.
#[cfg(test)]
pub(super) fn pausar_nos_testes() -> RwLockWriteGuard<'static, ()> {
    loop {
        match TRAVA.try_write() {
            Ok(g) => return g,
            Err(std::sync::TryLockError::Poisoned(e)) => return e.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(5)),
        }
    }
}

/// T075 (OPUS-D-2): os bancos que alguém vai mudar por fora da troca (desistir de entrar numa loja). A puxada
/// desse banco para no fim do lote que está aplicando, sem pedir o seguinte.
static PARAR_EM: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn mesmo_banco(caminho: &Path) -> PathBuf {
    std::fs::canonicalize(caminho).unwrap_or_else(|_| caminho.to_path_buf())
}

/// A troca deste banco parada enquanto a guarda existir: o pedido de parar (a puxada em andamento termina o lote
/// e sai) e a pausa (a vez da troca), na ordem. Na saída, o pedido sai antes da vez voltar.
pub struct Interrupcao {
    banco: Option<PathBuf>,
    _pausa: RwLockWriteGuard<'static, ()>,
}

impl Drop for Interrupcao {
    fn drop(&mut self) {
        if let Some(b) = &self.banco {
            let mut lista = PARAR_EM.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(i) = lista.iter().position(|p| p == b) {
                lista.remove(i);
            }
        }
    }
}

/// Para a troca de dados deste banco (`None` ou vazio: banco em memória, só a pausa) e espera a vez dela.
pub fn interromper(caminho: Option<&Path>) -> Interrupcao {
    let banco = caminho.filter(|p| !p.as_os_str().is_empty()).map(mesmo_banco);
    if let Some(b) = &banco {
        PARAR_EM.lock().unwrap_or_else(|e| e.into_inner()).push(b.clone());
    }
    Interrupcao { banco, _pausa: pausar() }
}

/// Só nos testes (T095): o pedido de parar a troca deste banco, sem a pausa (para provar que a puxada em
/// andamento sai no fim do lote, sem a desistência inteira).
#[cfg(test)]
pub(crate) struct PedidoDeParadaDeTeste(PathBuf);

#[cfg(test)]
impl Drop for PedidoDeParadaDeTeste {
    fn drop(&mut self) {
        PARAR_EM.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| p != &self.0);
    }
}

#[cfg(test)]
pub(crate) fn pedir_parada_para_teste(caminho: &Path) -> PedidoDeParadaDeTeste {
    let b = mesmo_banco(caminho);
    PARAR_EM.lock().unwrap_or_else(|e| e.into_inner()).push(b.clone());
    PedidoDeParadaDeTeste(b)
}

/// Alguém pediu para a troca deste banco parar?
pub(super) fn interrompida(caminho: &Path) -> bool {
    let lista = PARAR_EM.lock().unwrap_or_else(|e| e.into_inner());
    !lista.is_empty() && lista.contains(&mesmo_banco(caminho))
}

/// Só nos testes: a troca de dados está parada (alguém segura a pausa)?
#[cfg(test)]
pub(crate) fn pausada_para_teste() -> bool {
    matches!(TRAVA.try_read(), Err(std::sync::TryLockError::WouldBlock))
}

/// Para quem grava no meio da troca de dados (as tarefas deste módulo e o
/// ciclo de caminhos): respeita a pausa da restauração de backup.
pub(crate) fn travar() -> RwLockReadGuard<'static, ()> {
    TRAVA.read().unwrap_or_else(|e| e.into_inner())
}

/// Quantas alterações vão em cada resposta. Só os testes mudam isso, por banco
/// (chave `sync_lote_teste`), para provar a troca de caminho entre lotes.
/// Só nos testes: no máximo N lotes por puxada (a troca que para no meio e
/// continua depois, inclusive com outra origem no intervalo). O programa
/// final nunca tem isso.
pub(super) fn lotes_maximos(_conn: &Connection) -> Option<usize> {
    #[cfg(any(test, feature = "ancoras-de-teste"))]
    if let Ok(Some(v)) = config::ler(_conn, "sync_lotes_teste") {
        if let Ok(n) = v.parse::<usize>() {
            return Some(n.max(1));
        }
    }
    None
}

pub(super) fn lote(_conn: &Connection) -> i64 {
    // Também nos testes de fora do núcleo (tests/estavel, T8), que ligam o
    // recurso de teste; o programa final nunca tem isso.
    #[cfg(any(test, feature = "ancoras-de-teste"))]
    if let Ok(Some(v)) = config::ler(_conn, "sync_lote_teste") {
        if let Ok(n) = v.parse::<i64>() {
            return n.max(1);
        }
    }
    LOTE
}
