//! 0.9.19 Beta, fase B (010, T005 P4 e P5; desenho da fase B v6 §3.2, §5, E8, G10, H8): a ação de gerente e as
//! mudanças de conta que ela faz.
//!
//! - **A ação de gerente** ([`abrir`]): a senha digitada abre o cadeado de uma conta de gerente, e a conta que abre é a
//!   que age e assina. Ela vale só durante a ação: o pacote é zerado quando a [`AcaoDeGerente`] sai de cena (o par da
//!   `ring` que sai dele é largado no fim de cada uso).
//!   - **Qual conta (G10, H8):** primeiro as contas ligadas ao usuário da tela; se quem está na tela não é gerente (um
//!     gerente digitando a senha por um operador), as contas dos outros gerentes ativos, até 8 deles. Acima de 8, a
//!     tela pede o nome do gerente ([`Quem::Gerente`]).
//!   - **Sem conta:** recusa com o texto [`TEXTO_SEM_CONTA`] (um gerente que chegou pela troca, sem a chave da loja,
//!     não assina nada).
//! - **Criar a conta de um gerente** ([`criar_conta`]): a conta que age cria; a pessoa nova digita a senha dela. Nasce
//!   a criação com as três assinaturas (com `vagas = 2`, `sucessor = falso` e `substitui = zeros`; E14) e o primeiro
//!   conjunto de cadeados (só a senha; o código dos outros gerentes nasce na C).
//! - **Trocar a senha** ([`trocar_senha`]): a ação aberta com a senha antiga grava o conjunto novo, com o cadeado da
//!   senha refeito e **o do código copiado** (E8: o código continua abrindo).
//!
//! - **010 (T015; desenho A §5.3):**
//!   - o orçamento: [`criar_conta`] entrega `min(2, saldo − 1)` vagas e recusa sem saldo e na linha que já tem conta
//!     (B-8);
//!   - [`criar_sucessor`] entrega o saldo inteiro (até 63), até 3 por conta;
//!   - [`passar_vagas`] e [`aceitar_vagas`]; o aceitar só pela ação aberta com a senha do próprio titular (B-7);
//!   - toda gravação **relê o estado e a ponta** dentro da transação de quem chama (B-12), e não usa o estado de quando
//!     a ação abriu.
//!
//! Tudo o que é assinado aqui é conferido pelas regras da chegada antes de ser guardado.

use ring::signature::Ed25519KeyPair;
use rusqlite::{Connection, OptionalExtension};

use super::conjuntos::{sal_do_codigo, Conjuntos, Origem};
use super::contas::{
    AceitarVagas, CorpoEvento, Criacao, Criador, DeixarDeSerGerente, EstadoDasContas, Evento, PassarVagas, SairDaLoja,
    SituacaoDaLinha, TaxaEscolhida, TIPO_DEIXAR_DE_SER_GERENTE, TIPO_SAIR_DA_LOJA, VAGAS_PADRAO,
};
use super::formato::{Resumo, NENHUM};
use super::guardado;
use super::loja::{self, publica_de, Cadeados, Finalidade, LinhaRaiz, Pacote};
use crate::erro::{Erro, Resultado};
use crate::tempo;
use std::{collections::BTreeMap, sync::Mutex};

// Apenas durante uma atualização já anunciada no canal autenticado. Não há
// trava persistente, prazo de ausência, dependência do Drive ou de outro caixa.
static APLICANDO: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());

pub(crate) struct Atualizacao(String);

impl Atualizacao {
    pub(crate) fn iniciar(conn: &Connection) -> Self {
        let nome = conn.path().unwrap_or_default().to_owned();
        *APLICANDO.lock().unwrap_or_else(|e| e.into_inner()).entry(nome.clone()).or_default() += 1;
        Self(nome)
    }
}

impl Drop for Atualizacao {
    fn drop(&mut self) {
        let mut m = APLICANDO.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = m.get_mut(&self.0) {
            *n -= 1;
            if *n == 0 {
                m.remove(&self.0);
            }
        }
    }
}

fn conferir_retiradas(conn: &Connection) -> Resultado<()> {
    if APLICANDO.lock().unwrap_or_else(|e| e.into_inner()).contains_key(conn.path().unwrap_or_default()) {
        return Err(Erro::validacao("Atualizando a lista de gerentes. Tente de novo em instantes."));
    }
    Ok(())
}

/// Quando o gerente que digitou não tem a chave da loja (G10), ou ela ainda não chegou a este computador. T021 (B-9,
/// B-22): o texto não usa o termo técnico; parecer 81, B-2: não promete o que a fase A não tem (recriar um gerente).
pub const TEXTO_SEM_CONTA: &str = "Este gerente ainda não pode usar a senha de gerente neste computador. Espere a \
                                   próxima troca de dados com os outros computadores da loja, ou peça a outro gerente.";
/// Quando a loja ainda não tem a chave da Beta (uma loja de teste pelo caminho de antes). T021: diz o que fazer.
pub const TEXTO_SEM_CHAVE_DA_LOJA: &str =
    "Esta loja ainda não está preparada para gerentes nesta versão do Rustinho. Fale com o suporte do Rustinho.";
/// Quando há gerentes demais para tentar todos: a tela pede o nome (H8).
pub const TEXTO_ESCOLHA_O_GERENTE: &str = "Escolha o seu nome na lista de gerentes e digite a sua senha.";
/// Quantos gerentes, no máximo, são tentados sem a tela pedir o nome (H8). É também o teto de derivações de um aperto
/// (cada conta tentada é uma derivação; parecer 71, M-2 e B-5).
pub const GERENTES_SEM_ESCOLHER: usize = 8;
/// 010 (T015, P6; desenho A §5.5; os textos finais são da T021): a conta não tem vagas para criar um gerente.
/// T023 (plano §3.1; parecer 110, M-1): sem a ação da fase C ("deixar essa permissão") e sem prometer ajuda a quem é o
/// único gerente.
pub const TEXTO_SEM_VAGAS: &str =
    "Esta conta não pode criar mais gerentes. Se a loja tiver outro gerente que ainda possa criar, peça a ele.";
/// A linha da pessoa já tem uma conta de gerente (B-8).
pub const TEXTO_JA_E_GERENTE: &str = "Esta pessoa já é gerente.";
/// A conta já usou as 3 vezes de escolher quem cuida da loja (017, T000; desenho v2 §1.1).
pub const TEXTO_SEM_SUCESSORES: &str =
    "Esta conta já escolheu 3 vezes quem cuida da loja. Para sair, crie antes outro gerente em Usuários.";
/// Passar: o número de vagas. T021 (pareceres 48 B-2 e 50 B-7): diz o limite, o `contas::VAGAS_MAXIMAS` (o teste
/// `t021_o_texto_do_passar_diz_o_limite` confere que os dois andam juntos).
pub const TEXTO_PASSAR_QUANTAS: &str = "Escolha de 1 a 63 permissões de criar gerentes para deixar.";
/// Passar: mais do que tem.
pub const TEXTO_PASSAR_DEMAIS: &str = "Você não tem tantas permissões de criar gerentes para deixar.";
/// Passar: para quem não é gerente desta loja, ou para si.
pub const TEXTO_PASSAR_PARA_QUEM: &str = "Escolha outro gerente da loja para deixar as permissões.";
/// Aceitar: nada para aceitar.
pub const TEXTO_SEM_OFERTAS: &str = "Não há permissões de criar gerentes esperando por você.";
/// Aceitar: só o titular aceita (B-7).
pub const TEXTO_SO_O_TITULAR: &str = "Só o próprio gerente pode aceitar, com a senha dele.";
/// 017 (T004; desenho v2 §1.1): as saídas são do próprio gerente, com a senha dele.
pub const TEXTO_SAIDA_SO_DO_TITULAR: &str = "Só o próprio gerente pode sair, com a senha dele.";
/// 017 (T007, K4): o código de recuperação é de cada um.
pub const TEXTO_SO_O_TITULAR_TEM_CODIGO: &str = "Só o próprio gerente pode gerar o código dele, com a senha dele.";
/// A saída do último gerente, sem dizer quem passa a cuidar da loja.
pub const TEXTO_ULTIMO_GERENTE: &str = "Você é o último gerente. Antes de sair, escolha quem vai cuidar da loja.";
/// O mesmo, quando a loja não tem ninguém para escolher.
pub const TEXTO_NINGUEM_PARA_CUIDAR: &str = "Para sair, cadastre antes a pessoa que vai cuidar da loja.";
/// A pessoa escolhida não tem uma senha de operador para confirmar que está presente.
pub const TEXTO_QUEM_CUIDA_SEM_SENHA: &str = "Esta pessoa ainda não tem senha. Defina a senha dela em Usuários antes.";
/// A pessoa escolhida está desativada (ou não existe mais).
pub const TEXTO_QUEM_CUIDA_INATIVO: &str = "Escolha uma pessoa ativa para cuidar da loja.";
/// A senha de operador de quem vai cuidar da loja não confere.
pub const TEXTO_QUEM_CUIDA_SENHA_ERRADA: &str = "A senha de operador desta pessoa não confere.";
/// A senha de gerente nova de quem vai cuidar da loja é a de operador dela (010, B-25).
pub const TEXTO_QUEM_CUIDA_SENHAS_IGUAIS: &str =
    "A senha de gerente precisa ser diferente da senha de operador desta pessoa.";
/// 017 (desenho v2.1, N-10): a loja com 80 contas não aceita a de quem passaria a cuidar dela.
pub const TEXTO_SAIDA_LIMITE_DE_CONTAS: &str = "A loja chegou ao limite de contas de gerente e não aceita mais uma. \
     Por isso você não pode sair agora.";
/// 017 (desenho v2 §2.1): a saída já pedida, que espera a loja ter outro gerente. Pedir de novo não muda nada.
pub const TEXTO_SAIDA_ESPERANDO: &str = "Sua saída está esperando e vale quando a loja tiver outro gerente. Você pode \
     escolher agora quem vai cuidar da loja.";
/// 017: a saída que espera é "sair da loja", e a pessoa pede só para deixar de ser gerente.
pub const TEXTO_ESPERA_SAIR_DA_LOJA: &str =
    "Você já pediu para sair da loja, e o pedido vale quando a loja tiver outro \
     gerente. Para continuar aqui, peça depois a ele para cadastrar você de novo.";
/// 017: a saída que espera é "deixar de ser gerente", e a pessoa pede para sair da loja.
pub const TEXTO_ESPERA_DEIXAR_DE_SER: &str = "Você já pediu para deixar de ser gerente, e o pedido vale quando a loja \
     tiver outro gerente. Depois disso, ele pode desativar o seu cadastro em Usuários.";
/// 017 (desenho v2 §2.1): a saída que esperava passou a valer (aparece uma vez, na entrada como operador).
pub const TEXTO_SAIDA_VALEU: &str = "Sua saída valeu: a loja já tem outro gerente. Agora você entra como operador.";
/// 0.9.20: a dev.3 mostrava a pessoa como gerente, mas a saída dela tem hora mais nova que a promoção, e nada nos registros
/// prova que veio antes ([`EstadoDasContas::perdeu_a_promocao_da_dev3`]). Aparece uma vez, na entrada como caixa.
pub const TEXTO_PEDIDO_ANTIGO_VALEU: &str =
    "Você entrou como caixa. O pedido para deixar a gerência ficou registrado com horário posterior ao da sua \
     volta ao cargo. Se você deve continuar como gerente, peça a outro gerente que corrija seu cargo em Usuários.";
/// 0.9.20: o mesmo, a quem ainda digita a senha de gerente.
pub const TEXTO_PEDIDO_ANTIGO_NA_SENHA: &str = "Seu pedido para deixar a gerência passou a valer. Entre com a \
     senha de caixa que escolheu naquele pedido. Se você deve continuar como gerente, peça a outro gerente que \
     corrija seu cargo em Usuários.";
/// 017: a saída da loja que esperava passou a valer com a pessoa ainda dentro (aqui, ou por outro computador).
pub const TEXTO_SAIDA_DA_LOJA_VALEU: &str = "Sua saída valeu: a loja já tem outro gerente. O que você estava \
     preenchendo ficou guardado. Na maior parte dos casos, um gerente da loja pode recuperar.";
/// 017 (desenho v2.1, N-15; RC8): a pessoa saiu com uma das duas contas de gerente do mesmo cadastro.
pub const TEXTO_OUTRA_CONTA_NA_LINHA: &str =
    "Você tem outra conta de gerente neste cadastro. Ela continua valendo: para \
     deixar de ser gerente de vez, saia também com ela. Se não foi você quem criou essa conta, avise os outros \
     gerentes. A loja pode cadastrar você de novo como operador.";
/// 017: a pessoa já saiu da loja com a outra conta deste cadastro: deixar de ser gerente com esta não a faria continuar (o
/// cadastro é de quem saiu; desenho v2, S13).
pub const TEXTO_JA_SAIU_COM_A_OUTRA: &str =
    "Você já saiu da loja com a sua outra conta de gerente. Com esta, só dá para sair da loja também. Para continuar \
     trabalhando aqui, peça depois a um gerente para cadastrar você de novo.";
/// 017 (desenho v2.1, N-14): os dados da loja mudaram duas vezes enquanto as senhas eram conferidas.
pub const TEXTO_OUTRA_MUDANCA: &str = "Outra mudança chegou agora. Tente de novo.";

/// De quem é a senha digitada.
#[derive(Clone, Copy, Debug)]
pub enum Quem<'a> {
    /// Do próprio usuário da tela (trocar a minha senha).
    SoDoUsuario(&'a str),
    /// Do usuário da tela, ou, se ele não é gerente, de um dos outros gerentes ativos (H8).
    DaTela(&'a str),
    /// De um gerente escolhido pelo nome, na tela (acima de 8 gerentes).
    Gerente(&'a str),
    /// A identidade escolhida quando mais de uma conta pertence à pessoa indicada.
    #[cfg(test)]
    ContaGerente { usuario: &'a str, conta: Resumo },
    /// 010 (T019; desenho A §10.2): o aperto. De qualquer gerente ativo, sem trocar de usuário: primeiro o último que
    /// abriu neste computador (o lembrado), depois os outros pela ordem do id. Acima de 8, a tela pede o nome
    /// ([`Quem::Gerente`]).
    QualquerGerente {
        /// O último gerente que abriu o aperto neste computador ([`CHAVE_LEMBRADO`]).
        lembrado: Option<&'a str>,
    },
}

/// 010 (T019; §10.2): a chave **local** da `config` (fora do `CONFIG_DA_LOJA`) com o último gerente que abriu o aperto
/// neste computador.
pub const CHAVE_LEMBRADO: &str = "aperto_ultimo_gerente";

/// 010 (T019; §10.6, itens 2 e 6): só nos testes, cada derivação (abrir um cadeado com a senha) anota se a conexão
/// estava dentro de uma transação. O aperto nunca deriva dentro de uma (B-14).
#[cfg(test)]
pub mod derivacoes {
    use std::cell::RefCell;
    thread_local! {
        static OBSERVAR: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) };
        static ANOTADAS: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    }
    pub(in crate::troca::protocolo4) fn anotar(em_transacao: bool) {
        ANOTADAS.with(|a| a.borrow_mut().push(em_transacao));
        OBSERVAR.with(|o| {
            if let Some(f) = o.borrow_mut().as_mut() {
                f();
            }
        });
    }

    pub(crate) fn observar(f: impl FnMut() + 'static) {
        OBSERVAR.with(|o| *o.borrow_mut() = Some(Box::new(f)));
    }
    /// Devolve as anotadas (em transação ou não) e zera.
    pub fn tirar() -> Vec<bool> {
        ANOTADAS.with(|a| std::mem::take(&mut *a.borrow_mut()))
    }
}

/// Uma ação de gerente aberta: o pacote da conta que agiu, a linha-raiz e o estado das contas de quando abriu.
pub struct AcaoDeGerente {
    pacote: Pacote,
    pub conta: Resumo,
    pub usuario_id: String,
    pub raiz: LinhaRaiz,
    /// T023 (parecer 111, B-2): só dentro do `protocolo4` (fora dele, ninguém troca o estado de uma ação aberta).
    pub(super) estado: EstadoDasContas,
    /// 010 (T015, P6; B-7): a ação foi aberta com a senha do próprio usuário da tela ([`Quem::SoDoUsuario`]). Só assim
    /// ela aceita vagas. Parecer 48, B-3: privado (quem tem a ação não pode se declarar titular).
    titular: bool,
}

impl AcaoDeGerente {
    /// 010 (T015, parecer 48, B-3): a ação foi aberta com a senha do próprio usuário da tela.
    pub fn titular(&self) -> bool {
        self.titular
    }

    /// 017 (T007): a ação do próprio gerente, com a conta que o código de recuperação dele abriu.
    pub(super) fn do_proprio(
        pacote: Pacote,
        conta: Resumo,
        usuario_id: String,
        raiz: LinhaRaiz,
        estado: EstadoDasContas,
    ) -> AcaoDeGerente {
        AcaoDeGerente { pacote, conta, usuario_id, raiz, estado, titular: true }
    }
}

impl std::fmt::Debug for AcaoDeGerente {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AcaoDeGerente").field("usuario_id", &self.usuario_id).finish_non_exhaustive()
    }
}

impl AcaoDeGerente {
    /// O par da chave da loja (largado no fim de cada uso).
    pub fn par_loja(&self) -> Resultado<Ed25519KeyPair> {
        self.pacote.par_loja()
    }

    /// O par da chave própria da conta que age.
    pub fn par_conta(&self) -> Resultado<Ed25519KeyPair> {
        self.pacote.par_conta()
    }

    /// O segredo das cópias (para a restauração).
    pub fn segredo_copias(&self) -> x25519_dalek::StaticSecret {
        self.pacote.segredo_copias()
    }
}

/// O usuário é gerente e está ativo pela `usuario`. 010 (T017): quem chama também exige uma conta que vale no estado (o
/// `abrir` só tenta as contas que valem, e o aperto confere a conta e o conjunto de cadeados). Assim um `gerente = 1`
/// forjado não abre nada sem conta. **Decisão técnica da T017, fora do desenho A** (o §7.2 previa ler só o estado;
/// parecer 77, B-10): a leitura da `usuario` fica como exigência **a mais** (nunca dá mais do que o estado). 017 (T003;
/// desenho v2, B-1): continua assim depois de a saída valer no estado, e protege contra um estado lido antes da junção; o
/// `abrir` já só tenta as contas que não saíram.
fn gerente_ativo(conn: &Connection, usuario_id: &str) -> Resultado<bool> {
    Ok(conn
        .query_row("SELECT gerente = 1 AND ativo = 1 FROM usuario WHERE id = ?1", [usuario_id], |l| l.get(0))
        .optional()?
        .unwrap_or(false))
}

/// Abre a ação de gerente com a senha digitada (G10, H8). A senha errada é um erro do campo `senha` (para o contador
/// de tentativas de quem chama).
pub fn abrir(conn: &Connection, senha: &str, quem: Quem) -> Resultado<AcaoDeGerente> {
    conferir_retiradas(conn)?;
    let raiz = guardado::raiz(conn)?.ok_or_else(|| Erro::validacao(TEXTO_SEM_CHAVE_DA_LOJA))?;
    abrir_com_raiz(conn, senha, quem, raiz)
}

/// Só para a restauração. A raiz conferida na cópia permite ler as contas
/// assinadas deste computador, inclusive retiradas e mudanças de senha.
/// Nenhuma permissão de sessão ou chave sai desta função.
pub(crate) fn gerente_do_reparo(
    conn: &Connection,
    senha: &str,
    raiz: &LinhaRaiz,
    escolhido: Option<&str>,
) -> Resultado<String> {
    conferir_retiradas(conn)?;
    if !guardado::raiz(conn).is_err_and(|e| guardado::e_registro_ilegivel(&e)) {
        return Err(Erro::validacao(TEXTO_OUTRA_MUDANCA));
    }
    let quem = escolhido.map(Quem::Gerente).unwrap_or(Quem::QualquerGerente { lembrado: None });
    let gerente = abrir_com_raiz(conn, senha, quem, raiz.clone()).map_err(|e| {
        if e.nome_do_campo() == Some("gerente") || (escolhido.is_some() && e.to_string() == TEXTO_SEM_CONTA) {
            Erro::campo("gerenteReparo", TEXTO_ESCOLHA_O_GERENTE)
        } else {
            e
        }
    })?;
    Ok(gerente.usuario_id)
}

fn abrir_com_raiz(conn: &Connection, senha: &str, quem: Quem, raiz: LinhaRaiz) -> Resultado<AcaoDeGerente> {
    let estado = guardado::contas(conn, &raiz)?;
    let candidatos: Vec<Resumo> = match quem {
        #[cfg(test)]
        Quem::ContaGerente { usuario, conta } => {
            if !gerente_ativo(conn, usuario)? || estado.conta_da_senha(usuario) != Some(conta) {
                return Err(Erro::validacao(TEXTO_SEM_CONTA));
            }
            vec![conta]
        }
        Quem::SoDoUsuario(u) | Quem::Gerente(u) => {
            if !gerente_ativo(conn, u)? {
                return Err(Erro::validacao(TEXTO_SEM_CONTA));
            }
            estado.conta_da_senha(u).into_iter().collect()
        }
        Quem::DaTela(u) if gerente_ativo(conn, u)? => estado.conta_da_senha(u).into_iter().collect(),
        Quem::DaTela(_) | Quem::QualquerGerente { .. } => {
            let mut st = conn.prepare("SELECT id FROM usuario WHERE gerente = 1 AND ativo = 1 ORDER BY id")?;
            let gerentes: Vec<String> = st.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
            if gerentes.len() > GERENTES_SEM_ESCOLHER {
                return Err(Erro::campo("gerente", TEXTO_ESCOLHA_O_GERENTE));
            }
            let lembrado = match quem {
                Quem::QualquerGerente { lembrado: Some(l) } if gerentes.iter().any(|g| g == l) => Some(l),
                _ => None,
            };
            lembrado
                .into_iter()
                .chain(gerentes.iter().map(String::as_str).filter(|g| Some(*g) != lembrado))
                .filter_map(|g| estado.conta_da_senha(g))
                .collect()
        }
    };
    if candidatos.is_empty() {
        return Err(Erro::validacao(TEXTO_SEM_CONTA));
    }
    // A senha longa demais nem é derivada (como no `usuarios::conferir_gerente_com_hash`).
    if senha.chars().count() > crate::senhas::MAXIMO {
        return Err(Erro::campo("senha", loja::TEXTO_NAO_ABRE));
    }
    for id in candidatos {
        let Some(conta) = estado.conta(&id) else { continue };
        let Some((_, _, cadeados)) = &conta.cadeados else { continue };
        let Some(cadeado) = cadeados.de(Finalidade::Senha) else { continue };
        #[cfg(test)]
        derivacoes::anotar(!conn.is_autocommit());
        if let Ok(pacote) = loja::abrir(cadeado, senha, Finalidade::Senha, &raiz, &conta.chave) {
            let usuario_id = conta.usuario_id.clone();
            let titular = matches!(quem, Quem::SoDoUsuario(_));
            conferir_retiradas(conn)?;
            return Ok(AcaoDeGerente { pacote, conta: id, usuario_id, raiz, estado, titular });
        }
    }
    Err(Erro::campo("senha", loja::TEXTO_NAO_ABRE))
}

/// 010 (T019; desenho A §10.2, B-14 e B-26): o aperto **só confere**: abre o cadeado, larga o pacote (a chave da loja
/// não fica aberta) e devolve quem abriu (o `usuario_id` e a conta). Deve ser chamado **fora de qualquer transação**:
/// as derivações levam segundos, e a gravação (o contador de tentativas, a auditoria, a liberação) vem depois.
#[cfg(test)]
pub fn conferir_gerente(conn: &Connection, senha: &str, quem: Quem) -> Resultado<(String, Resumo)> {
    if !conn.is_autocommit() {
        return Err(Erro::Interno("o aperto não confere dentro de uma transação".into()));
    }
    let acao = abrir(conn, senha, quem)?;
    Ok((acao.usuario_id.clone(), acao.conta))
}

/// 010 (T019): quem abriu o aperto. A conta é `None` só numa loja sem a linha-raiz (as lojas de teste de antes da
/// Beta, pelo caminho antigo).
#[derive(Debug)]
pub struct Aperto {
    pub usuario: crate::usuarios::Usuario,
    pub conta: Option<Resumo>,
}

/// 010 T019 §10.2. Atalho dos testes para verificar e aplicar de uma vez. Numa loja da Beta, pelo
/// [`VerificacaoDoAperto::conferir`] e o lembrado, que é gravado depois de abrir. A senha que não
/// abre devolve `None` (o chamador conta a falha). Acima de 8 gerentes, o erro do campo `gerente` sobe. **Sem a
/// linha-raiz**, o caminho antigo (`usuarios::conferir_gerente_com_hash`). Com a linha-raiz ilegível, o erro sobe: nunca o
/// caminho antigo.
#[cfg(test)]
pub fn aperto(conn: &Connection, senha: &str) -> Resultado<Option<Aperto>> {
    let verificado = VerificacaoDoAperto::conferir(conn, senha, None)?;
    verificado.aplicar(conn)
}

/// Resultado interno de uma só chamada. Não leva a senha nem as chaves abertas.
pub(crate) enum VerificacaoDoAperto {
    Dispensada,
    NaoDigitada,
    Errada,
    Legado { usuario: String, hash: String },
    // A linha-raiz vai numa caixa: é a maior parte da variante (parecer 71, B-6, clippy `large_enum_variant`).
    Conta { usuario: String, conta: Resumo, raiz: Box<LinhaRaiz>, evento: Resumo },
}

impl VerificacaoDoAperto {
    pub(crate) fn da_chamada(previa: Option<Self>, conn: &Connection, senha: &str) -> Resultado<Self> {
        match previa {
            Some(v) => Ok(v),
            None => Self::conferir(conn, senha, None),
        }
    }

    /// Com `gerente` (T021, P5: o nome escolhido na tela, acima de 8 gerentes), só as contas dele são tentadas
    /// ([`Quem::Gerente`]); sem, qualquer gerente ativo, o lembrado primeiro ([`Quem::QualquerGerente`]).
    pub(crate) fn conferir(conn: &Connection, senha: &str, gerente: Option<&str>) -> Resultado<Self> {
        if !conn.is_autocommit() {
            return Err(Erro::Interno("o aperto não confere dentro de uma transação".into()));
        }
        if !guardado::tem_linha_raiz(conn)? {
            return Ok(match crate::usuarios::conferir_gerente_com_hash(conn, senha)? {
                Some((usuario, hash)) => Self::Legado { usuario, hash },
                None => Self::Errada,
            });
        }
        let lembrado = crate::config::ler(conn, CHAVE_LEMBRADO)?;
        let quem = match gerente {
            Some(g) => Quem::Gerente(g),
            None => Quem::QualquerGerente { lembrado: lembrado.as_deref() },
        };
        match abrir(conn, senha, quem) {
            Ok(a) => {
                let (_, evento, _) = a
                    .estado
                    .conta(&a.conta)
                    .and_then(|c| c.cadeados.as_ref())
                    .ok_or_else(|| Erro::validacao(TEXTO_SEM_CONTA))?;
                Ok(Self::Conta { usuario: a.usuario_id, conta: a.conta, raiz: Box::new(a.raiz), evento: *evento })
            }
            Err(Erro::Validacao { campo: Some(c), .. }) if c == "senha" => Ok(Self::Errada),
            Err(e) => Err(e),
        }
    }

    /// Relê a autorização sem derivar, inclusive sob a reserva da gravação.
    pub(crate) fn atual(&self, conn: &Connection) -> Resultado<Option<Aperto>> {
        let mudou = || Erro::campo("senha", "A autorização mudou. Digite a senha do gerente de novo.");
        let (usuario, conta) = match self {
            Self::Dispensada => return Err(Erro::campo("senha", "O ambiente fiscal mudou. Confira e tente de novo.")),
            Self::NaoDigitada | Self::Errada => return Ok(None),
            Self::Legado { usuario, hash } => {
                let vigente: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM usuario WHERE id=?1 AND ativo=1 AND gerente=1 AND senha_hash=?2)",
                    [usuario, hash],
                    |l| l.get(0),
                )?;
                if !vigente || guardado::tem_linha_raiz(conn)? {
                    return Err(mudou());
                }
                (usuario, None)
            }
            Self::Conta { usuario, conta, raiz, evento } => {
                conferir_retiradas(conn)?;
                if guardado::raiz(conn)?.as_ref() != Some(&**raiz) || !gerente_ativo(conn, usuario)? {
                    return Err(mudou());
                }
                let estado = guardado::contas(conn, raiz)?;
                // 017 (S14): a conta que saiu no meio não autoriza mais, mesmo que a pessoa tenha outra.
                let atual = estado
                    .conta(conta)
                    .filter(|c| &c.usuario_id == usuario && estado.senha_vigente(conta))
                    .and_then(|c| c.cadeados.as_ref());
                if !atual.is_some_and(|(_, h, _)| h == evento) {
                    return Err(mudou());
                }
                (usuario, Some(*conta))
            }
        };
        Ok(Some(Aperto { usuario: crate::usuarios::buscar(conn, usuario)?, conta }))
    }

    pub(crate) fn aplicar(&self, conn: &Connection) -> Resultado<Option<Aperto>> {
        let aberto = self.atual(conn)?;
        if let Some(Aperto { usuario, conta: Some(_) }) = &aberto {
            if crate::config::ler(conn, CHAVE_LEMBRADO)?.as_deref() != Some(usuario.id.as_str()) {
                crate::config::gravar(conn, CHAVE_LEMBRADO, &usuario.id)?;
            }
        }
        Ok(aberto)
    }
}

/// 010 (T017; desenho A §7.2, B-13): no máximo 4 contas tentadas por login (cada uma, uma derivação).
pub const CONTAS_NO_LOGIN: usize = 4;
/// 010 (T017; §7.2): o prefixo da chave **local** da `config` com a última conta de cada pessoa que entrou neste
/// computador (`login_ultima_conta:<usuario_id>` → o id da conta em hex).
pub const CHAVE_LEMBRADA_NO_LOGIN: &str = "login_ultima_conta:";
/// 010 (T017; §7.2, M-5 e B-22): a linha é de um gerente cuja conta (ou o primeiro conjunto de cadeados dela) ainda não
/// chegou a este computador. Não conta como senha errada.
pub const TEXTO_AINDA_NAO_CHEGOU: &str =
    "Este gerente ainda não chegou a este computador. Espere a troca de dados ou entre pelo computador onde ele foi criado.";
/// 0.9.20: o cadastro "Nome (antiga)" que a dev.3 deixava ao criar outra conta para quem perdeu a senha. A conta dele não
/// entra mais. Não conta como senha errada.
pub const TEXTO_CONTA_TROCADA: &str =
    "Esta conta de gerente foi trocada por outra. Entre pelo seu outro cadastro, com a senha dele. Para ficar com um \
     cadastro só, peça a um gerente para juntar os dois em Usuários.";
/// 017 (T005; desenho v2.2, A4): a linha de um operador (quem deixou de ser gerente, por exemplo) ainda não tem neste
/// computador uma senha que se leia. Não conta como senha errada.
pub const TEXTO_SENHA_AINDA_NAO_VALE: &str = "A senha desta pessoa ainda não vale neste computador. Espere a troca de \
     dados ou peça a um gerente para definir a senha em Usuários.";
/// 017 (T005; desenho v2, B-3): quem saiu da loja tenta entrar. Não conta como senha errada.
pub const TEXTO_CONTA_SAIU_DA_LOJA: &str =
    "Esta conta saiu da loja. Se você voltou a trabalhar aqui, peça a um gerente \
     para cadastrar você de novo.";
/// 0.9.20: o mesmo, para quem saiu por falta de uso (`cadastros::sem_uso`).
pub const TEXTO_CONTA_SAIU_SEM_USO: &str = "Esta conta ficou muito tempo sem uso e saiu da loja. Se você voltou a \
     trabalhar aqui, peça a um gerente para cadastrar você de novo.";
/// 017 (T004; desenho v2.1, N-1): reativar, promover ou dar outra senha a quem saiu da loja. Sem a recusa, a próxima troca
/// de dados desfaria a mudança em silêncio.
pub const TEXTO_PESSOA_SAIU_DA_LOJA: &str =
    "Esta pessoa saiu da loja. Para ela voltar, cadastre-a de novo em Usuários.";
/// 0.9.20: a promoção que não teria efeito. Nada foi gravado.
pub const TEXTO_PROMOCAO_NAO_VALEU: &str =
    "Esta pessoa ainda não virou gerente, e nada foi mudado. Abra Usuários de novo, confira o cargo dela e tente \
     outra vez. Se não der, faça um cadastro novo para ela.";
/// 0.9.20: as saídas conhecidas da pessoa não cabem mais no registro da promoção (umas 40).
pub const TEXTO_SAIDAS_DEMAIS: &str =
    "Esta pessoa já deixou de ser gerente muitas vezes neste cadastro. Para ela ser gerente, faça um cadastro novo \
     para ela em Usuários.";
/// 017 (T005; desenho v2.2, A3, com o texto da revisão 04): a sessão aberta de quem saiu da loja por outro computador.
pub const TEXTO_SESSAO_DE_QUEM_SAIU: &str =
    "Sua conta saiu da loja por outro computador. O que você estava preenchendo \
     ficou guardado. Na maior parte dos casos, um gerente da loja pode recuperar.";
/// 017 (T005; desenho v2.1, N-5): a próxima ação de gerente de quem deixou de ser.
pub const TEXTO_DEIXOU_DE_SER_GERENTE: &str = "Você deixou de ser gerente. Continue como operador.";
/// 010 (T017; §7.2, B-13, R10b): mais de 4 contas na mesma linha (só num ataque).
pub const TEXTO_CONTAS_DEMAIS: &str =
    "Há contas demais para esta pessoa. Peça a um gerente para conferir o cadastro em Usuários.";

/// 010 (T017; desenho A §7.2): o resultado do login de uma pessoa pelo cadeado. Não leva a senha nem a chave aberta.
#[derive(Debug, PartialEq, Eq)]
pub enum Login {
    /// A senha continua sendo a mesma de antes da retirada, sem conceder uma ação de gerente.
    CaixaPorRetirada { conta: Resumo, evento: Resumo },
    /// Sem conta que vale e sem o marcador na linha: o caminho de hoje (o `senha_hash`, operador).
    PeloResumo,
    /// M-5 e B-22: a conta (ou os cadeados dela) ainda não chegou. Nunca conta como senha errada.
    AindaNaoChegou,
    /// 0.9.20: a dev.3 criou outra conta, em outro cadastro, no lugar da deste. Nunca conta como senha errada.
    ContaTrocada,
    /// 017 (T005; desenho v2.2, A4): um operador sem uma senha que se leia neste computador. Nunca conta como senha errada.
    SenhaAindaNaoVale,
    /// 017 (T005; desenho v2, B-3): a pessoa saiu da loja. Nunca conta como senha errada.
    SaiuDaLoja,
    /// Nenhuma das contas tentadas abriu.
    Errada {
        /// Mais de [`CONTAS_NO_LOGIN`] contas na linha (B-13).
        contas_demais: bool,
    },
    /// Uma conta abriu. O pacote já foi largado (o login não deixa a chave aberta, doc 23 §4.1).
    Abriu {
        conta: Resumo,
        /// A linha-raiz e o evento `cadeados` que valiam ao abrir (para conferir de novo sob a trava, sem derivar).
        raiz: Box<LinhaRaiz>,
        evento: Resumo,
        contas_demais: bool,
    },
}

/// O login de uma linha sem conta que entre: pela senha de operador que ela guarda. Sem uma que se leia, a explicação (e
/// nunca um erro técnico).
fn pela_senha_da_linha(conn: &Connection, usuario_id: &str) -> Resultado<Login> {
    Ok(if crate::usuarios::tem_senha_de_operador(conn, usuario_id)? {
        Login::PeloResumo
    } else {
        Login::SenhaAindaNaoVale
    })
}

/// 010 (T017; desenho A §7.2): confere o login de `usuario_id` pelo cadeado. **Fora de qualquer transação** (as
/// derivações levam segundos). Uma linha com conta que vale nunca cai no caminho do `senha_hash`: a regra é a conta,
/// e não o marcador. Com a linha-raiz ilegível, o erro sobe (nunca o caminho antigo).
///
/// 017 (T005; desenho v2, S13 e S14; v2.2, A4): quem decide é a situação da linha pelo estado das contas. Quem saiu da
/// loja não entra; quem deixou de ser gerente entra com a senha de operador; e só as contas que não saíram são tentadas.
pub fn conferir_login(conn: &Connection, usuario_id: &str, senha: &str) -> Resultado<Login> {
    conferir_login_com(conn, usuario_id, senha, |_| ())
}

/// O [`conferir_login`], com o que fazer com a conta aberta antes de ela ser largada (017, T007: preparar o código de
/// recuperação sem pedir a senha de novo nem derivar outra vez).
pub(super) fn conferir_login_com(
    conn: &Connection,
    usuario_id: &str,
    senha: &str,
    ao_abrir: impl FnOnce(&AcaoDeGerente),
) -> Resultado<Login> {
    if !conn.is_autocommit() {
        return Err(Erro::Interno("o login não confere dentro de uma transação".into()));
    }
    let sem_conta = || -> Resultado<Login> {
        if crate::usuarios::tem_conta_de_gerente(conn, usuario_id)? {
            return Ok(Login::AindaNaoChegou);
        }
        pela_senha_da_linha(conn, usuario_id)
    };
    let Some(raiz) = guardado::raiz(conn)? else { return sem_conta() };
    let estado = guardado::contas(conn, &raiz)?;
    let situacao = estado.situacao_da_linha(usuario_id);
    match situacao {
        SituacaoDaLinha::Gerente => {
            if guardado::cargo_pendente(conn, &estado, usuario_id)?.is_some() {
                return pela_senha_da_linha(conn, usuario_id);
            }
        }
        SituacaoDaLinha::SaiuDaLoja => return Ok(Login::SaiuDaLoja),
        SituacaoDaLinha::SemConta | SituacaoDaLinha::OperadorPorSaida { .. } => {
            // B-22 (6b): a criação da conta chegou e ainda não vale (o primeiro conjunto de cadeados não chegou). A linha
            // tem conta: nunca o `senha_hash`, mesmo sem o marcador (um banco da B). Só conta a criação assinada pela loja
            // (uma linha forjada sem a chave da loja não tira a entrada de um operador). 017: a criação de uma conta que já
            // saiu não conta (é a de quem deixou de ser gerente).
            let (criacoes, _, _) = guardado::criacoes_e_eventos(conn)?;
            let nova = |c: &Criacao| estado.a_vista(&c.usuario_id) == usuario_id && estado.conta(&c.id()).is_none();
            if criacoes.iter().any(|c| nova(c) && c.confere_sem_o_criador(&raiz)) {
                return Ok(Login::AindaNaoChegou);
            }
            if matches!(situacao, SituacaoDaLinha::OperadorPorSaida { .. }) {
                let marca = senha_hash_de(conn, usuario_id)?;
                if marca.starts_with(crate::usuarios::MARCADOR_DE_CAIXA_POR_RETIRADA) {
                    let Some(id) = conta_do_caixa(&estado, usuario_id, &marca) else {
                        return Ok(Login::SenhaAindaNaoVale);
                    };
                    let Some(alvo) = estado.conta(&id) else { return Ok(Login::AindaNaoChegou) };
                    let Some((_, evento, cadeados)) = &alvo.cadeados else { return Ok(Login::AindaNaoChegou) };
                    let Some(c) = cadeados.de(Finalidade::Senha) else { return Ok(Login::AindaNaoChegou) };
                    // Nunca encaminhar o pacote ao fluxo de gerente ou à recuperação.
                    return if senha.chars().count() <= crate::senhas::MAXIMO
                        && loja::abrir(c, senha, Finalidade::Senha, &raiz, &alvo.chave).is_ok()
                    {
                        Ok(Login::CaixaPorRetirada { conta: id, evento: *evento })
                    } else {
                        Ok(Login::Errada { contas_demais: false })
                    };
                }
            }
            return if situacao == SituacaoDaLinha::SemConta {
                sem_conta()
            } else {
                pela_senha_da_linha(conn, usuario_id)
            };
        }
    }
    let Some(unica) = estado.conta_da_senha(usuario_id) else {
        let trocada = estado.contas_que_entram(usuario_id).any(|c| estado.substituidas.contains(&c.id));
        return Ok(if trocada { Login::ContaTrocada } else { Login::AindaNaoChegou });
    };
    let contas_demais = false;
    let com_cadeado = [unica];
    if senha.chars().count() > crate::senhas::MAXIMO {
        return Ok(Login::Errada { contas_demais });
    }
    for id in com_cadeado {
        let Some(conta) = estado.conta(&id) else { continue };
        let Some((_, evento, cadeados)) = &conta.cadeados else { continue };
        let Some(cadeado) = cadeados.de(Finalidade::Senha) else { continue };
        #[cfg(test)]
        derivacoes::anotar(!conn.is_autocommit());
        if let Ok(pacote) = loja::abrir(cadeado, senha, Finalidade::Senha, &raiz, &conta.chave) {
            let evento = *evento;
            let aberta = AcaoDeGerente::do_proprio(pacote, id, usuario_id.to_string(), raiz, estado);
            ao_abrir(&aberta);
            return Ok(Login::Abriu { conta: id, raiz: Box::new(aberta.raiz), evento, contas_demais });
        }
    }
    Ok(Login::Errada { contas_demais })
}

/// 010 (T017): sob a trava, sem derivar, a conta que abriu no login ainda vale com o mesmo conjunto de cadeados e a
/// mesma linha-raiz. Grava a lembrada. Se algo mudou no meio, a tela pede a senha de novo.
pub fn concluir_login(
    conn: &Connection,
    usuario_id: &str,
    conta: &Resumo,
    raiz: &LinhaRaiz,
    evento: &Resumo,
) -> Resultado<()> {
    conferir_retiradas(conn)?;
    let mudou =
        || Erro::campo("senha", "Os dados da loja mudaram enquanto a senha era conferida. Digite a senha de novo.");
    if guardado::raiz(conn)?.as_ref() != Some(raiz) {
        return Err(mudou());
    }
    let estado = guardado::contas(conn, raiz)?;
    // 017 (S14): a saída que chegou no meio também muda tudo.
    let vale = estado
        .conta(conta)
        .filter(|c| c.usuario_id == usuario_id && estado.senha_vigente(conta))
        .and_then(|c| c.cadeados.as_ref());
    if !vale.is_some_and(|(_, e, _)| e == evento) || guardado::cargo_pendente(conn, &estado, usuario_id)?.is_some() {
        return Err(mudou());
    }
    let chave = format!("{CHAVE_LEMBRADA_NO_LOGIN}{usuario_id}");
    let hex = super::hex(conta);
    if crate::config::ler(conn, &chave)?.as_deref() != Some(hex.as_str()) {
        crate::config::gravar(conn, &chave, &hex)?;
    }
    // B-5: entrou com a senha que vale; o aviso "sua senha nova não valeu" some (a anotação passa a ser a que vale).
    let minha = chave_minha_troca(conta);
    let que_vale = super::hex(evento);
    if crate::config::ler(conn, &minha)?.is_some_and(|a| a != que_vale) {
        crate::config::gravar(conn, &minha, &que_vale)?;
    }
    Ok(())
}

/// 010 (T017, B-4): a memória do estado das contas, presa ao resumo do registro e ao texto da linha-raiz guardados.
type MemoriaDoEstado = (Resumo, String, std::sync::Arc<EstadoDasContas>);

#[cfg(not(test))]
static ESTADO_EM_MEMORIA: std::sync::Mutex<Option<MemoriaDoEstado>> = std::sync::Mutex::new(None);

// Nos testes, uma memória por linha de execução: os testes rodam em paralelo, cada um com o banco dele, e a contagem
// dos recálculos (o teste 9) não pode ver os dos outros.
#[cfg(test)]
thread_local! {
    static ESTADO_EM_MEMORIA_TESTE: std::cell::RefCell<Option<MemoriaDoEstado>> = const { std::cell::RefCell::new(None) };
    static RECALCULOS_DO_ESTADO: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn com_a_memoria<T>(f: impl FnOnce(&mut Option<MemoriaDoEstado>) -> T) -> T {
    #[cfg(not(test))]
    {
        f(&mut ESTADO_EM_MEMORIA.lock().unwrap_or_else(|e| e.into_inner()))
    }
    #[cfg(test)]
    {
        ESTADO_EM_MEMORIA_TESTE.with(|m| f(&mut m.borrow_mut()))
    }
}

/// 010 (T017, B-4): quantas vezes o estado das contas foi recalculado para a memória nesta linha. Só nos testes.
#[cfg(test)]
pub fn recalculos_do_estado() -> u64 {
    RECALCULOS_DO_ESTADO.with(|c| c.get())
}

/// 010 (T017, B-4; desenho A §7.2): o estado das contas para as leituras de aviso (a situação da senha do gerente e o
/// "sua senha nova não valeu"), sem recalcular enquanto o registro e a linha-raiz guardados não mudam. Sem linha-raiz
/// (ou com uma que não se lê): `None`. **Não é para autorizar nada:** a ação, o login e as gravações releem o estado.
pub fn estado_em_memoria(conn: &Connection) -> Resultado<Option<std::sync::Arc<EstadoDasContas>>> {
    Ok(estado_e_resumo(conn)?.map(|(e, _)| e))
}

/// 010 (T018; desenho A §8.2, B-20 e B-30): o mesmo que o [`estado_em_memoria`], com o resumo do registro de onde o
/// estado veio (quem guarda o estado para usar depois confere se o registro mudou no meio).
pub fn estado_e_resumo(conn: &Connection) -> Resultado<Option<(std::sync::Arc<EstadoDasContas>, Resumo)>> {
    if !guardado::tem_linha_raiz(conn)? {
        return Ok(None);
    }
    let Some(texto_raiz) =
        conn.query_row("SELECT json FROM loja_raiz WHERE id = 1", [], |l| l.get::<_, String>(0)).optional()?
    else {
        return Ok(None);
    };
    let resumo = guardado::resumo_do_registro(conn)?;
    let guardado_na_memoria =
        com_a_memoria(|m| m.as_ref().filter(|(r, t, _)| *r == resumo && *t == texto_raiz).map(|(_, _, e)| e.clone()));
    if let Some(e) = guardado_na_memoria {
        return Ok(Some((e, resumo)));
    }
    let raiz = match guardado::raiz(conn) {
        Ok(Some(r)) => r,
        Ok(None) => return Ok(None),
        Err(e) if guardado::e_registro_ilegivel(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    let estado = std::sync::Arc::new(guardado::contas(conn, &raiz)?);
    #[cfg(test)]
    RECALCULOS_DO_ESTADO.with(|c| c.set(c.get() + 1));
    com_a_memoria(|m| *m = Some((resumo, texto_raiz, estado.clone())));
    Ok(Some((estado, resumo)))
}

/// 010 (T017, B-4; §7.2): a "versão" da senha de uma linha, para a avaliação do login (`senha_situacao.hash`): numa
/// linha com conta que vale, os conjuntos de cadeados que valem nas contas dela (em hex); sem conta, `None` (a versão é
/// o `senha_hash`, o caminho de operador). 017 (T003): a conta que saiu não entra.
pub fn versoes_da_senha(conn: &Connection, usuario_id: &str) -> Resultado<Option<Vec<String>>> {
    let Some(estado) = estado_em_memoria(conn)? else { return Ok(None) };
    let contas: Vec<_> = estado.conta_da_senha(usuario_id).and_then(|id| estado.conta(&id)).into_iter().collect();
    if contas.is_empty() {
        return Ok(None);
    }
    Ok(Some(contas.iter().filter_map(|c| c.cadeados.as_ref().map(|(_, e, _)| super::hex(e))).collect()))
}

/// 010 (T017, §7.2 e B-4): a situação conhecida da senha (`usuarios::situacao_senha_com`) com as versões que valem
/// agora: numa linha com conta, a avaliação só vale se foi feita com um conjunto de cadeados que ainda vale nas contas
/// dela (uma troca de senha, aqui ou em outro computador, zera); sem conta, pelo `senha_hash`.
pub fn situacao_senha(conn: &Connection, usuario_id: &str) -> Resultado<Option<Option<crate::senhas::Problema>>> {
    let versoes = versoes_da_senha(conn, usuario_id)?;
    crate::usuarios::situacao_senha_com(conn, usuario_id, versoes.as_deref())
}

/// Cria a conta de gerente de `usuario_id` (P5): a conta da ação cria, e a pessoa nova digitou `senha_nova`. Devolve
/// o id da conta nova.
///
/// 010 (T015, P6; desenho A §5.3): entrega `min(2, saldo − 1)` vagas; com saldo 0, recusa com texto. Recusa criar para
/// uma linha que já tem conta (B-8). O estado é relido dentro da transação de quem chama (B-12).
pub fn criar_conta(conn: &Connection, acao: &AcaoDeGerente, usuario_id: &str, senha_nova: &str) -> Resultado<Resumo> {
    criar_conta_no_lugar(conn, acao, usuario_id, senha_nova, NENHUM, None)
}

/// 0.9.20: o [`criar_conta`] de quem continua com a senha de caixa que já usava (conferida por quem chama): a conta diz desde
/// quando ela existe, para não parecer mais nova que a escolhida depois em outro cadastro.
pub(crate) fn criar_conta_com_a_senha_de_caixa(
    conn: &Connection,
    acao: &AcaoDeGerente,
    usuario_id: &str,
    senha: &str,
) -> Resultado<Resumo> {
    let estado = guardado::contas(conn, &acao.raiz)?;
    let desde = data_da_senha(conn, &estado, usuario_id)? / 1000;
    // Com o cargo por confirmar, a conta de antes ainda vale, e a nova fica no lugar dela.
    let substitui = estado.conta_da_senha(usuario_id).unwrap_or(NENHUM);
    criar_conta_no_lugar(conn, acao, usuario_id, senha, substitui, i64::try_from(desde).ok().filter(|em| *em > 0))
}

/// A conta que abriu a ação ainda age, com os mesmos cadeados?
fn conferir_se_ainda_vale(estado: &EstadoDasContas, acao: &AcaoDeGerente) -> Resultado<()> {
    if !estado.senha_vigente(&acao.conta)
        || cadeados_atuais(estado, &acao.conta) != cadeados_atuais(&acao.estado, &acao.conta)
    {
        return Err(Erro::campo("senha", TEXTO_OUTRA_MUDANCA));
    }
    Ok(())
}

/// 017 (T008): o [`criar_conta`] que diz qual conta a nova substitui ([`NENHUM`] quando nenhuma). Quem confere se pode é o
/// [`super::substituta`]. `senha_em`: desde quando a pessoa já usava a senha, se ela não é nova.
pub(super) fn criar_conta_no_lugar(
    conn: &Connection,
    acao: &AcaoDeGerente,
    usuario_id: &str,
    senha_nova: &str,
    substitui: Resumo,
    senha_em: Option<i64>,
) -> Resultado<Resumo> {
    let estado = guardado::contas(conn, &acao.raiz)?;
    conferir_tetos_em(&estado, &acao.conta, true)?;
    conferir_se_ainda_vale(&estado, acao)?;
    if substitui == NENHUM {
        conferir_quem_vira_gerente(&estado, usuario_id)?;
    } else if estado.conta_da_senha(usuario_id) != Some(substitui) || !estado.conta_ativa(&substitui) {
        return Err(Erro::campo("contaAntiga", super::substituta::TEXTO_JA_SUBSTITUIDA));
    }
    let saldo = estado.saldo_da_ponta(&acao.conta).unwrap_or(0);
    if saldo == 0 {
        return Err(Erro::validacao(TEXTO_SEM_VAGAS));
    }
    let vagas = custo_da_criacao(saldo) - 1;
    criar(conn, acao, &estado, usuario_id, senha_nova, vagas, false, substitui, senha_em)
}

/// 010 (T021, P2; PD1): o que uma criação comum gasta do saldo: 1 pela conta nova e as que ela recebe (o padrão, ou
/// menos se não sobrar). Fonte única: o [`criar_conta`] entrega `custo − 1` vagas (parecer 81, B-3d); o teste
/// `t021_a_tela_diz_quantos_gerentes` confere o gasto de verdade.
pub fn custo_da_criacao(saldo: u32) -> u32 {
    1 + VAGAS_PADRAO.min(saldo.saturating_sub(1))
}

/// 010 (T021, P2): a contagem da ficha de usuários e, quando é 0, o texto com o porquê e o que fazer (parecer 81, B-3b:
/// sem mudanças, passar permissões não resolve).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PodeCriar {
    pub quantos: u32,
    pub motivo: Option<&'static str>,
}

/// 010 (T021, P2; desenho A §5.5): quantos gerentes ainda dá para criar com o saldo, um depois do outro. Cada criação
/// gasta `1 + VAGAS_PADRAO` enquanto sobra, e a última leva o resto: dá a divisão arredondada para cima.
pub fn gerentes_que_pode_criar(saldo: u32) -> u32 {
    saldo.div_ceil(1 + VAGAS_PADRAO)
}

/// 010 (T021, P2): para a tela de usuários, quantos gerentes a pessoa da sessão ainda pode criar. `None` fora da Beta
/// ou quando não dá para saber qual conta age (sem conta na linha, ou mais de uma e nenhuma lembrada do login): a
/// tela não mostra a contagem, e o núcleo continua recusando na hora de criar (`TEXTO_SEM_VAGAS`).
/// Limite aceito (parecer 81, B-3c): com duas contas na mesma linha, a contada (a lembrada) pode não ser a que a
/// criação abre (`Quem::DaTela`, pela senha digitada); na fase A isso só acontece por ataque ou conta antiga, e o
/// `p4_mudancas_restantes` tem o mesmo limite.
pub fn gerentes_que_a_sessao_pode_criar(conn: &Connection, usuario_id: &str) -> Resultado<Option<PodeCriar>> {
    let Some(estado) = estado_em_memoria(conn)? else { return Ok(None) };
    let contas: Vec<Resumo> = estado.conta_da_senha(usuario_id).into_iter().collect();
    let lembrada = crate::config::ler(conn, &format!("{CHAVE_LEMBRADA_NO_LOGIN}{usuario_id}"))?
        .and_then(|t| super::de_hex::<32>(&t))
        .filter(|l| contas.contains(l));
    let conta = match (lembrada, contas.as_slice()) {
        (Some(l), _) => l,
        (None, [unica]) => *unica,
        _ => return Ok(None),
    };
    // Cada criação comum também gasta uma mudança da conta e acrescenta uma conta à loja (o `conferir_tetos_em` recusa
    // sem mudanças e com 80 contas): a conta é o menor dos três limites (parecer 81, B-3a).
    let (Some(saldo), Some(mudancas)) = (estado.saldo_da_ponta(&conta), estado.mudancas_restantes(&conta)) else {
        return Ok(None);
    };
    Ok(Some(pode_criar(saldo, mudancas, estado.contas.len())))
}

/// 010 (T021, P2; parecer 81, B-3a e B-3b): a contagem pelos três limites da criação comum (o saldo, as mudanças da
/// conta e as contas da loja) e, com 0, o porquê na ordem em que o núcleo recusaria (`conferir_tetos_em`, depois o
/// saldo).
pub fn pode_criar(saldo: u32, mudancas: usize, contas_na_loja: usize) -> PodeCriar {
    let pelas_mudancas = u32::try_from(mudancas).unwrap_or(u32::MAX);
    let pelas_contas = u32::try_from(super::contas::CONTAS_MAXIMAS.saturating_sub(contas_na_loja)).unwrap_or(u32::MAX);
    let quantos = gerentes_que_pode_criar(saldo).min(pelas_mudancas).min(pelas_contas);
    let motivo = (quantos == 0).then_some({
        if pelas_mudancas == 0 {
            super::contas::TEXTO_SEM_MUDANCAS
        } else if pelas_contas == 0 {
            super::contas::TEXTO_LIMITE_DE_CONTAS
        } else {
            TEXTO_SEM_VAGAS
        }
    });
    PodeCriar { quantos, motivo }
}

/// 010 (T015, P6; desenho A §5.3; a tela é da C): cria a conta sucessora, que entrega todo o saldo (até 63, parecer
/// 48 B-2) e não gasta vaga.
/// Recusa a 4ª com texto, e a linha que já tem conta (B-8).
pub fn criar_sucessor(
    conn: &Connection,
    acao: &AcaoDeGerente,
    usuario_id: &str,
    senha_nova: &str,
) -> Resultado<Resumo> {
    let estado = guardado::contas(conn, &acao.raiz)?;
    if estado.contas.len() >= super::contas::CONTAS_MAXIMAS {
        return Err(Erro::validacao(TEXTO_SAIDA_LIMITE_DE_CONTAS));
    }
    let conta = estado.conta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    if conta.sucessores.len() >= super::contas::SUCESSORES_MAXIMOS {
        return Err(Erro::validacao(TEXTO_SEM_SUCESSORES));
    }
    conferir_quem_vira_gerente(&estado, usuario_id)?;
    // Parecer 48, B-2: o saldo pode passar de 63 (duas passagens aceitas), mas uma criação entrega no máximo 63.
    let saldo = estado.saldo_da_ponta(&acao.conta).unwrap_or(0).min(super::contas::VAGAS_MAXIMAS);
    criar(conn, acao, &estado, usuario_id, senha_nova, saldo, true, NENHUM, None)
}

/// 010 (T015, P6; B-8, doc 23 §4.3: "o caminho normal nunca põe duas contas na mesma linha"): recusa a linha que já tem
/// uma conta que não saiu. 017 (T003, S11 e S14): a regra é a do estado; quem deixou de ser gerente e é promovido de novo
/// ganha uma conta nova, que convive com a antiga (V7-B7). 017 (T004; desenho v2 §1.3.1): quem saiu da loja, não: volta com
/// um cadastro novo.
fn conferir_quem_vira_gerente(estado: &EstadoDasContas, usuario_id: &str) -> Resultado<()> {
    match estado.situacao_da_linha(usuario_id) {
        SituacaoDaLinha::Gerente => Err(Erro::validacao(TEXTO_JA_E_GERENTE)),
        SituacaoDaLinha::SaiuDaLoja => Err(Erro::campo("gerente", TEXTO_PESSOA_SAIU_DA_LOJA)),
        SituacaoDaLinha::SemConta | SituacaoDaLinha::OperadorPorSaida { .. } => Ok(()),
    }
}

/// Quantas saídas conhecidas cabem na criação e na junção, com folga para as outras partes delas.
const SAIDAS_CONHECIDAS: usize = 40;

/// A criação (comum ou sucessora) sobre a ponta do `estado` relido. Devolve o id da conta nova.
#[allow(clippy::too_many_arguments)]
fn criar(
    conn: &Connection,
    acao: &AcaoDeGerente,
    estado: &EstadoDasContas,
    usuario_id: &str,
    senha_nova: &str,
    vagas: u32,
    sucessor: bool,
    substitui: Resumo,
    senha_em: Option<i64>,
) -> Resultado<Resumo> {
    let raiz = &acao.raiz;
    let novo = acao.pacote.para_conta_nova()?;
    let par_novo = novo.par_conta()?;
    let chave_nova = publica_de(&par_novo);
    let cadeados = Cadeados::novo(vec![(
        Finalidade::Senha,
        loja::fechar(&novo, senha_nova, Finalidade::Senha, &raiz.loja_id, &chave_nova)?,
    )])
    .ok_or_else(|| Erro::Interno("o conjunto de cadeados da conta nova não confere".into()))?;
    let ponta = estado.ponta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let par_criador = acao.pacote.par_conta()?;
    let criador = Criador { par: &par_criador, conta: acao.conta, ponta };
    let ultimo = estado
        .contas_do_usuario(usuario_id)
        .flat_map(|c| estado.conjuntos(&c.id))
        .map(|c| c.instante)
        .max()
        .unwrap_or(i128::MIN);
    let agora = tempo::instante_depois_de(ultimo);
    let senha_caixa_em = conn
        .query_row("SELECT senha_em FROM usuario WHERE id=?1 AND gerente=0 AND senha_em>0", [usuario_id], |l| l.get(0))
        .optional()?
        // A que entra no lugar de outra sabe o que ela sabia.
        .or_else(|| estado.conta(&substitui)?.senha_caixa_em);
    let criacao = Criacao::assinar_apos(
        &novo.par_loja()?,
        &par_novo,
        Some(&criador),
        &raiz.loja_id,
        usuario_id,
        vagas,
        sucessor,
        substitui,
        cadeados.resumo(),
        &agora,
        // Em ordem e sem repetir, como a lista assinada pede.
        Some(estado.saidas_conhecidas(&[usuario_id], SAIDAS_CONHECIDAS).into_iter().collect()),
        senha_caixa_em,
        senha_em,
    );
    // Só a lista das saídas varia de tamanho.
    if criacao.para_json().is_err() {
        return Err(Erro::campo("gerente", TEXTO_SAIDAS_DEMAIS));
    }
    let id = criacao.id();
    let evento = Evento::assinar(&par_novo, id, (0, id), CorpoEvento::Cadeados(cadeados), &agora);
    conferir_e_guardar(conn, raiz, Some(&criacao), &evento, id)?;
    Ok(id)
}

/// 017: só nos testes, uma segunda conta de gerente na mesma linha (o que só um programa antigo ou estragado faz, ou dois
/// computadores promovendo a pessoa ao mesmo tempo).
#[cfg(test)]
pub(crate) fn segunda_conta(conn: &Connection, acao: &AcaoDeGerente, usuario_id: &str, senha: &str) -> Resumo {
    let estado = guardado::contas(conn, &acao.raiz).unwrap();
    criar(conn, acao, &estado, usuario_id, senha, 0, false, NENHUM, None).unwrap()
}

/// Troca a senha da conta da ação (P5, E8): o cadeado da senha é refeito com `senha_nova`, e o do código é copiado.
/// 010 (T017, B-5): anota, na chave local `minha_troca:<conta>`, o evento `cadeados` gravado (para o aviso "sua senha
/// nova não valeu"), na mesma transação.
pub fn trocar_senha(conn: &Connection, acao: &AcaoDeGerente, senha_nova: &str) -> Resultado<()> {
    let evento = trocar_senha_com(conn, acao, senha_nova, None, loja::fechar_com_sal)?;
    anotar_troca(conn, &acao.conta, &evento)
}

/// 010 (T017, B-5): a última troca de senha da `conta` feita neste computador é a do `evento`.
pub(super) fn anotar_troca(conn: &Connection, conta: &Resumo, evento: &Resumo) -> Resultado<()> {
    crate::config::gravar(conn, &chave_minha_troca(conta), &super::hex(evento))
}

/// 010 (T017, B-5; desenho A §7.2): o prefixo da chave **local** da `config` com o evento `cadeados` da última troca de
/// senha feita neste computador, por conta (`minha_troca:<conta em hex>` → o resumo do evento em hex). Não viaja: só as
/// chaves da loja (`registro::CONFIG_DA_LOJA`) viajam.
pub const CHAVE_MINHA_TROCA: &str = "minha_troca:";
/// 010 (T017, B-5): o aviso ao titular cuja troca de senha perdeu no empate (ou ficou para trás numa bifurcação).
pub const TEXTO_SENHA_NOVA_NAO_VALEU: &str = "A senha nova que você criou neste computador não valeu, porque outra \
     troca chegou ao mesmo tempo. Use a outra senha, ou troque de novo em Minha senha.";

fn chave_minha_troca(conta: &Resumo) -> String {
    format!("{CHAVE_MINHA_TROCA}{}", super::hex(conta))
}

/// 010 (T017, B-5; §7.2): a troca de senha da `conta` feita neste computador não valeu? Sim quando o conjunto que vale
/// não é o anotado, e o anotado está guardado com posição menor ou igual à do que vale. Calculado do estado (a memória
/// do B-4) e da chave local: nada é guardado na troca comum.
pub fn senha_nova_nao_valeu(conn: &Connection, conta: &Resumo) -> Resultado<bool> {
    match crate::config::ler(conn, &chave_minha_troca(conta))?.and_then(|t| super::de_hex::<32>(&t)) {
        Some(anotado) => senha_nova_perdeu(conn, conta, &anotado),
        None => Ok(false),
    }
}

/// O [`senha_nova_nao_valeu`], com o conjunto que a pessoa gravou aqui (`anotado`).
fn senha_nova_perdeu(conn: &Connection, conta: &Resumo, anotado: &Resumo) -> Resultado<bool> {
    let Some(estado) = estado_em_memoria(conn)? else { return Ok(false) };
    let Some((posicao_que_vale, _, vale)) = estado.conta(conta).and_then(|c| c.cadeados.as_ref()) else {
        return Ok(false);
    };
    let conjuntos = Conjuntos::novo(estado.conjuntos(conta));
    let senha = vale.de(Finalidade::Senha);
    let Some(criou) = senha.and_then(|s| conjuntos.criador(Finalidade::Senha, s)) else { return Ok(false) };
    // 017 (T007, R2): a senha é a mesma. O conjunto que vale é outro porque o código mudou depois.
    let minha = estado.conjuntos(conta).iter().find(|c| c.resumo == *anotado);
    if minha.is_some_and(|c| c.cadeados.de(Finalidade::Senha) == senha) {
        return Ok(false);
    }
    // Parecer 111, M-1 (T023): a troca anotada aqui vem antes, na corrente, da que criou a senha que vale (outro
    // computador trocou de novo depois dela, a partir dela): não "perdeu" nada, foi seguida.
    if vieram_antes(conn, conta, &criou.resumo)?.contains(anotado) {
        return Ok(false);
    }
    let posicao: Option<u32> = conn
        .query_row("SELECT posicao FROM conta_evento WHERE resumo = ?1", [super::hex(anotado)], |l| l.get(0))
        .optional()?;
    Ok(posicao.is_some_and(|p| p <= *posicao_que_vale))
}

/// Tudo o que vem antes do nó `de` na corrente da `conta`. A corrente é curta (o teto de mudanças), e o laço tem um limite.
pub(super) fn vieram_antes(
    conn: &Connection,
    conta: &Resumo,
    de: &Resumo,
) -> Resultado<std::collections::BTreeSet<Resumo>> {
    let mut q = conn.prepare("SELECT anterior FROM conta_evento WHERE resumo = ?1 AND conta = ?2")?;
    let da_conta = super::hex(conta);
    let mut antes = std::collections::BTreeSet::new();
    let mut atual = *de;
    for _ in 0..4096 {
        let anterior = q
            .query_row([&super::hex(&atual), &da_conta], |l| l.get::<_, String>(0))
            .optional()?
            .and_then(|a| super::de_hex::<32>(&a));
        match anterior {
            Some(a) if antes.insert(a) => atual = a,
            _ => break,
        }
    }
    Ok(antes)
}

/// 010 (T017, B-5): só nos testes, duas trocas de senha da conta da ação no mesmo lugar da corrente (como em dois
/// computadores ao mesmo tempo), guardadas. Devolve `(a senha que vale, a que perdeu, o resumo da que perdeu)`: no
/// empate, vale o de menor resumo.
#[cfg(test)]
pub(crate) fn trocas_empatadas(
    conn: &Connection,
    acao: &AcaoDeGerente,
    senhas: [&'static str; 2],
) -> (&'static str, &'static str, Resumo) {
    let estado = guardado::contas(conn, &acao.raiz).unwrap();
    let ponta = estado.ponta(&acao.conta).unwrap();
    let chave = estado.conta(&acao.conta).unwrap().chave;
    let agora = tempo::instante_da_senha();
    let [um, dois] = senhas.map(|senha| {
        let cad = loja::fechar(&acao.pacote, senha, Finalidade::Senha, &acao.raiz.loja_id, &chave).unwrap();
        let corpo = CorpoEvento::Cadeados(Cadeados::novo(vec![(Finalidade::Senha, cad)]).unwrap());
        let e = Evento::assinar(&acao.pacote.par_conta().unwrap(), acao.conta, ponta, corpo, &agora);
        assert!(guardado::guardar_evento(conn, &e).unwrap());
        (senha, e.resumo())
    });
    if um.1 < dois.1 {
        (um.0, dois.0, dois.1)
    } else {
        (dois.0, um.0, um.1)
    }
}

/// 010 (T017, B-5): só nos testes, anota como "minha troca" (deste computador) o evento `cadeados` dado.
#[cfg(test)]
pub(crate) fn anotar_minha_troca(conn: &Connection, conta: &Resumo, evento: &Resumo) {
    anotar_troca(conn, conta, evento).unwrap();
}

/// 010 (T017, B-5): as contas de `usuario_id` cuja troca de senha feita aqui não valeu (para o login e o Início).
pub fn senha_nova_nao_valeu_de(conn: &Connection, usuario_id: &str) -> Resultado<bool> {
    let Some(estado) = estado_em_memoria(conn)? else { return Ok(false) };
    for c in estado.contas_que_entram(usuario_id) {
        if senha_nova_nao_valeu(conn, &c.id)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 0.9.20: o mesmo, para quem entra como caixa e ainda digita a senha de gerente que a dev.3 aceitava.
pub fn aviso_do_pedido_antigo(conn: &Connection, usuario_id: &str) -> Resultado<Option<&'static str>> {
    let perdeu = estado_em_memoria(conn)?.is_some_and(|e| e.perdeu_a_promocao_da_dev3(usuario_id).is_some());
    Ok(perdeu.then_some(TEXTO_PEDIDO_ANTIGO_NA_SENHA))
}

/// 010 (T019): o [`trocar_senha`] com o cadeado da senha fechado pelos parâmetros do programa (a loja que os testes
/// montam e o programa abre, nos roteiros de tela). Só nos testes.
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn trocar_senha_para_o_programa(conn: &Connection, acao: &AcaoDeGerente, senha_nova: &str) -> Resultado<()> {
    trocar_senha_com(conn, acao, senha_nova, None, FECHAR_PARA_O_PROGRAMA).map(|_| ())
}

/// 010 (T009b P2): como o [`trocar_senha_para_o_programa`], e o cadeado do código de recuperação também fechado de novo
/// (com o mesmo `codigo`) pelos parâmetros do programa: o roteiro que restaura a cópia pelo código, na tela. Só nos
/// testes.
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn trocar_senha_e_codigo_para_o_programa(
    conn: &Connection,
    acao: &AcaoDeGerente,
    senha: &str,
    codigo: &str,
) -> Resultado<()> {
    trocar_senha_com(conn, acao, senha, Some(codigo), FECHAR_PARA_O_PROGRAMA).map(|_| ())
}

#[cfg(any(test, feature = "ancoras-de-teste"))]
const FECHAR_PARA_O_PROGRAMA: Fechar = |p, t, f, l, c, _| loja::fechar_para_o_programa(p, t, f, l, c);

/// Como um cadeado é fechado: o do código de recuperação novo leva o sal que diz o que ele substituiu (017, T007).
type Fechar = fn(&Pacote, &str, Finalidade, &str, &super::Chave, Option<loja::Sal>) -> Resultado<loja::Cadeado>;

fn trocar_senha_com(
    conn: &Connection,
    acao: &AcaoDeGerente,
    senha_nova: &str,
    codigo_de_novo: Option<&str>,
    fechar: Fechar,
) -> Resultado<Resumo> {
    // T015 (P6; B-12): o estado e a ponta relidos dentro da transação de quem chama.
    let estado = guardado::contas(conn, &acao.raiz)?;
    conferir_tetos_em(&estado, &acao.conta, false)?;
    let codigo = codigo_de_novo.map(|c| (c, &[][..], Origem::Pessoa));
    let evento = assinar_cadeados(acao, &estado, Some(senha_nova), codigo, fechar)?;
    conferir_e_guardar(conn, &acao.raiz, None, &evento, acao.conta)?;
    Ok(evento.resumo())
}

/// O conjunto de cadeados novo da conta da ação, assinado sobre a ponta do `estado`: a senha e o código dados, e o cadeado
/// de agora no lugar do que não veio (E8: trocar a senha não muda o código; 017, T007: nem o contrário). O código vem com
/// os perdidos que quem o fez já tinha visto e com quem o fez: o do programa nunca vence uma mudança da pessoa
/// ([`super::conjuntos`]). Não grava nada.
pub(super) fn assinar_cadeados(
    acao: &AcaoDeGerente,
    estado: &EstadoDasContas,
    senha: Option<&str>,
    codigo: Option<(&str, &[Resumo], Origem)>,
    fechar: Fechar,
) -> Resultado<Evento> {
    let conta = estado.conta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let (_, vale, atuais) =
        conta.cadeados.as_ref().ok_or_else(|| Erro::Interno("a conta que age não tem cadeados".into()))?;
    let sal = match codigo {
        Some((_, visto, origem)) => Some(sal_do_codigo(super::aleatorio()?, vale, visto, origem)),
        None => None,
    };
    let mut itens = Vec::new();
    for (finalidade, texto, sal) in
        [(Finalidade::Senha, senha, None), (Finalidade::Codigo, codigo.map(|(c, ..)| c), sal)]
    {
        let cadeado = match texto {
            Some(t) => Some(fechar(&acao.pacote, t, finalidade, &acao.raiz.loja_id, &conta.chave, sal)?),
            None => atuais.de(finalidade).cloned(),
        };
        itens.extend(cadeado.map(|c| (finalidade, c)));
    }
    let cadeados = Cadeados::novo(itens).ok_or_else(|| Erro::Interno("o conjunto novo não confere".into()))?;
    let ponta = estado.ponta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let corpo = CorpoEvento::Cadeados(cadeados);
    let anterior = estado.conjuntos(&acao.conta).iter().map(|c| c.instante).max().unwrap_or(i128::MIN);
    Ok(Evento::assinar(&acao.pacote.par_conta()?, acao.conta, ponta, corpo, &tempo::instante_depois_de(anterior)))
}

/// 010 (T015, P6; desenho A §5.3): a conta da ação deixa `vagas` permissões de criar gerentes com a conta `para`. Recusa
/// com texto 0 vagas, mais do que o saldo, uma conta que não é de um gerente desta loja (017: a que saiu não é mais, e as
/// permissões se perderiam com ela) e a própria conta.
pub fn passar_vagas(conn: &Connection, acao: &AcaoDeGerente, para: Resumo, vagas: u32) -> Resultado<Resumo> {
    let estado = guardado::contas(conn, &acao.raiz)?;
    conferir_tetos_em(&estado, &acao.conta, false)?;
    // Parecer 48, B-2: uma passagem leva no máximo 63 (a forma), mesmo com o saldo maior.
    if vagas == 0 || vagas > super::contas::VAGAS_MAXIMAS {
        return Err(Erro::campo("vagas", TEXTO_PASSAR_QUANTAS));
    }
    // 017 (T008): nem com a conta que outra já substituiu: a senha dela se perdeu, e as permissões iriam junto.
    // Uma promoção recebida desde a prévia pode manter a conta no histórico,
    // mas só a conta da senha vigente recebe as ofertas da pessoa.
    if para == acao.conta || !estado.senha_vigente(&para) {
        return Err(Erro::campo("para", TEXTO_PASSAR_PARA_QUEM));
    }
    if estado.saldo_da_ponta(&acao.conta).unwrap_or(0) < vagas {
        return Err(Erro::campo("vagas", TEXTO_PASSAR_DEMAIS));
    }
    let ponta = estado.ponta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let corpo = CorpoEvento::PassarVagas(PassarVagas { para, vagas });
    let evento = Evento::assinar(&acao.pacote.par_conta()?, acao.conta, ponta, corpo, &tempo::agora());
    conferir_e_guardar(conn, &acao.raiz, None, &evento, acao.conta)?;
    Ok(evento.resumo())
}

/// 010 (T015, P6; desenho A §5.3, B-7, V13-B4): aceita as ofertas para a conta da ação, que tem de ter sido aberta com a
/// senha do próprio titular. Cita, em ordem, até 8: as maiores primeiro (no empate, a de menor resumo); o resto fica
/// para o próximo aceitar. Devolve quantas vagas a conta recebeu. 017 (desenho v2.2, A6): com `de`, só as que essa conta
/// deixou.
pub fn aceitar_vagas(conn: &Connection, acao: &AcaoDeGerente, de: Option<Resumo>) -> Resultado<u32> {
    if !acao.titular {
        return Err(Erro::validacao(TEXTO_SO_O_TITULAR));
    }
    let estado = guardado::contas(conn, &acao.raiz)?;
    aceitar_ofertas(conn, acao, &estado, de)
}

/// O [`aceitar_vagas`] sobre o `estado` relido, de quem já se sabe que é a própria pessoa.
fn aceitar_ofertas(
    conn: &Connection,
    acao: &AcaoDeGerente,
    estado: &EstadoDasContas,
    de: Option<Resumo>,
) -> Resultado<u32> {
    conferir_tetos_em(estado, &acao.conta, false)?;
    let mut ofertas = estado.ofertas(&acao.conta);
    ofertas.retain(|(_, quem, _)| de.is_none_or(|de| *quem == de));
    if ofertas.is_empty() {
        return Err(Erro::validacao(TEXTO_SEM_OFERTAS));
    }
    ofertas.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    ofertas.truncate(super::contas::PASSAGENS_MAXIMAS);
    let recebe: u32 = ofertas.iter().map(|o| o.2).sum();
    let mut passagens: Vec<Resumo> = ofertas.into_iter().map(|o| o.0).collect();
    passagens.sort_unstable();
    let ponta = estado.ponta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let corpo = CorpoEvento::AceitarVagas(AceitarVagas { passagens });
    let evento = Evento::assinar(&acao.pacote.par_conta()?, acao.conta, ponta, corpo, &tempo::agora());
    conferir_e_guardar(conn, &acao.raiz, None, &evento, acao.conta)?;
    Ok(recebe)
}

/// 010 (T007, P4; T015, P6; B-12; doc 23 §4.2 v15, V11-B6): a origem recusa antes, com texto, o que a chegada
/// recusaria por teto: a conta sem mudanças comuns (ela continua entrando, mas não muda mais nada) e, numa criação, a
/// loja com 80 contas. Pelo `estado` dado (o relido dentro da transação de gravação). O `conferir_tetos`, pelo estado de
/// quando a ação abriu, não tinha chamador e saiu (T023, parecer 111 B-1).
pub fn conferir_tetos_em(estado: &EstadoDasContas, conta: &Resumo, cria: bool) -> Resultado<()> {
    if estado.mudancas_restantes(conta) == Some(0) {
        return Err(Erro::validacao(super::contas::TEXTO_SEM_MUDANCAS));
    }
    if cria && estado.contas.len() >= super::contas::CONTAS_MAXIMAS {
        return Err(Erro::validacao(super::contas::TEXTO_LIMITE_DE_CONTAS));
    }
    Ok(())
}

/// Confere, pelas regras da chegada, que o `evento` (e a `criacao`, se houver) passa a valer na conta `alvo`, e só
/// então guarda. T015 (P6): para o conjunto de cadeados, ele tem de ser o que vale na conta; para os outros tipos, um
/// nó da corrente dela.
pub(super) fn conferir_e_guardar(
    conn: &Connection,
    raiz: &LinhaRaiz,
    criacao: Option<&Criacao>,
    evento: &Evento,
    alvo: Resumo,
) -> Resultado<()> {
    let estado = simular(conn, raiz, criacao, evento)?;
    guardar_conferido(conn, criacao, evento, alvo, &estado)
}

/// O estado das contas com a `criacao` e o `evento` novos, pelas regras da chegada. Não grava nada.
fn simular(
    conn: &Connection,
    raiz: &LinhaRaiz,
    criacao: Option<&Criacao>,
    evento: &Evento,
) -> Resultado<EstadoDasContas> {
    let (mut criacoes, mut eventos, _) = guardado::criacoes_e_eventos(conn)?;
    criacoes.extend(criacao.cloned());
    eventos.push(evento.clone());
    Ok(EstadoDasContas::calcular(raiz, &criacoes, &eventos))
}

/// A segunda metade do [`conferir_e_guardar`], com o `estado` já simulado.
fn guardar_conferido(
    conn: &Connection,
    criacao: Option<&Criacao>,
    evento: &Evento,
    alvo: Resumo,
    estado: &EstadoDasContas,
) -> Resultado<()> {
    let resumo = evento.resumo();
    let vale = match &evento.corpo {
        CorpoEvento::Cadeados(_) => {
            estado.conta(&alvo).and_then(|c| c.cadeados.as_ref()).is_some_and(|(_, r, _)| *r == resumo)
        }
        // 017 (T004; M-1 d): a saída não é nó da corrente. Ela só é guardada aqui se já vale na conta.
        CorpoEvento::DeixarDeSerGerente(_) | CorpoEvento::SairDaLoja(_) => {
            estado.efeito_saidas.efetiva.get(&alvo).is_some_and(|s| s.resumo == resumo)
        }
        _ => estado.conta(&alvo).is_some_and(|c| c.nos.contains_key(&resumo)),
    };
    if !vale {
        return Err(Erro::Interno("a mudança da conta não confere".into()));
    }
    if let Some(c) = criacao {
        // 0.9.20: a promoção só responde que deu certo se a pessoa já entra como gerente, com a senha escolhida agora.
        if !estado.senha_vigente(&alvo) || guardado::cargo_pendente(conn, estado, &c.usuario_id)?.is_some() {
            return Err(Erro::campo("gerente", TEXTO_PROMOCAO_NAO_VALEU));
        }
        guardado::guardar_criacao(conn, c)?;
        // 017 (v2.1, N-2, passo 2): toda criação de conta para uma linha que já existe passa por aqui.
        crate::usuarios::marcar_gerente(conn, &c.usuario_id)?;
    }
    guardado::guardar_evento(conn, evento)?;
    if let CorpoEvento::DeixarDeSerGerente(d) = &evento.corpo {
        voltar_a_operador(conn, estado, &alvo, &d.senha_operador)?;
    }
    // 010 (T018; desenho A §8.2): o passo único depois de toda ação local de gerente.
    guardado::refazer_usuarios(conn, estado)?;
    Ok(())
}

/// 0.9.20: antes do [`confirmar_gerencia`], fora da gravação (a senha de quem já foi gerente abre um cadeado): a senha de caixa
/// da pessoa confere? Devolve a versão dela que foi conferida.
pub(crate) fn conferir_caixa_pendente(
    conn: &Connection,
    autor: &AcaoDeGerente,
    id: &str,
    senha: &str,
) -> Resultado<String> {
    let estado = guardado::contas(conn, &autor.raiz)?;
    if guardado::cargo_pendente(conn, &estado, id)?.is_none() {
        return Err(Erro::campo("id", "Confira a lista de cargos pendentes."));
    }
    let versao = senha_hash_de(conn, id)?;
    if senha.is_empty() || !senha_de_caixa_confere(conn, id, senha)? {
        return Err(Erro::campo("senhaCaixa", "Confira a senha atual do caixa."));
    }
    Ok(versao)
}

/// 0.9.20: a pessoa com o cargo por confirmar fica gerente, com a senha de caixa que já usa: a que o
/// [`conferir_caixa_pendente`] conferiu, se ela ainda é a mesma (`versao`).
pub(crate) fn confirmar_gerencia(
    conn: &Connection,
    autor: &AcaoDeGerente,
    id: &str,
    senha: &str,
    versao: &str,
) -> Resultado<()> {
    conferir_retiradas(conn)?;
    let estado = guardado::contas(conn, &autor.raiz)?;
    if !gerente_ativo(conn, &autor.usuario_id)?
        || id == autor.usuario_id
        || guardado::cargo_pendente(conn, &estado, id)?.is_none()
        || !crate::usuarios::buscar(conn, id)?.ativo
    {
        return Err(Erro::campo("id", "Confira a lista de cargos pendentes."));
    }
    if senha_hash_de(conn, id)? != versao {
        return Err(Erro::campo("id", TEXTO_OUTRA_MUDANCA));
    }
    criar_conta_com_a_senha_de_caixa(conn, autor, id, senha)?;
    if !gerente_ativo(conn, id)? {
        return Err(Erro::campo("id", TEXTO_OUTRA_MUDANCA));
    }
    Ok(())
}

/// 0.9.20: quando a pessoa criou a senha que usa hoje (em nanossegundos). Zero para quem não tem uma que entre.
pub(crate) fn data_da_senha(conn: &Connection, estado: &EstadoDasContas, id: &str) -> Resultado<i128> {
    if let Some(pendente) = guardado::cargo_pendente(conn, estado, id)? {
        return Ok(pendente.quando);
    }
    if let Some(data) = estado.data_da_senha(id) {
        return Ok(data);
    }
    // O cadastro "Nome (antiga)", da dev.3: a conta dele foi trocada por outra, e a senha de caixa de antes não volta.
    if matches!(estado.situacao_da_linha(id), SituacaoDaLinha::Gerente) {
        return Ok(0);
    }
    let senha = guardado::senha_de_caixa(conn, estado, id)?;
    Ok(senha.filter(|s| s.hash != crate::usuarios::SEM_SENHA_DEFINIDA).map_or(0, |s| s.quando))
}

/// 0.9.20: o que o gerente teve de escolher ao juntar dois cadastros diferentes.
#[derive(Clone, Copy, Default)]
pub(crate) struct EscolhasDaJuncao {
    /// Só um era de gerente, e a pessoa continua gerente.
    pub gerente: bool,
    /// A taxa de comissão que fica (`Some(None)`: sem taxa).
    pub taxa: Option<Option<i64>>,
}

/// 0.9.20: assina que os dois cadastros são da mesma pessoa. Se ela é gerente em um deles, continua: o registro diz quais
/// contas ficam e o que já se sabia delas. Para ficar como caixa, a gerência é retirada antes ([`retirar_gerencia`]). A data
/// é a da senha que a pessoa usa: a maior, entre as junções dela, diz qual cadastro fica à vista.
pub(crate) fn vincular_usuarios(
    conn: &Connection,
    autor: &AcaoDeGerente,
    anterior: &str,
    principal: &str,
    escolhas: EscolhasDaJuncao,
) -> Resultado<Resumo> {
    conferir_retiradas(conn)?;
    let estado = guardado::contas(conn, &autor.raiz)?;
    conferir_tetos_em(&estado, &autor.conta, false)?;
    let dois = [anterior, principal];
    if !gerente_ativo(conn, &autor.usuario_id)?
        || !estado.senha_vigente(&autor.conta)
        || cadeados_atuais(&estado, &autor.conta) != cadeados_atuais(&autor.estado, &autor.conta)
        || dois.iter().any(|id| estado.vinculos.contains_key(*id))
    {
        return Err(Erro::campo("senha", TEXTO_OUTRA_MUDANCA));
    }
    let ponta = estado.ponta(&autor.conta).ok_or_else(|| Erro::campo("senha", TEXTO_SEM_CONTA))?;
    let continuam: std::collections::BTreeSet<_> =
        dois.iter().flat_map(|id| estado.contas_que_entram(id)).map(|c| super::contas::id_curto(&c.id)).collect();
    let conhecidas =
        if continuam.is_empty() { Default::default() } else { estado.saidas_conhecidas(&dois, SAIDAS_CONHECIDAS) };
    let data = data_da_senha(conn, &estado, anterior)?.max(data_da_senha(conn, &estado, principal)?);
    let ultima = dois.iter().filter_map(|id| estado.data_das_juncoes(id)).max();
    let gerente = !continuam.is_empty();
    let corpo = CorpoEvento::JuntarUsuarios(super::contas::JuntarUsuarios {
        anterior: anterior.into(),
        principal: principal.into(),
        data: ultima.map_or(data, |u| data.max(u + 1)).to_string(),
        contas: continuam.into_iter().collect(),
        apos: conhecidas.into_iter().collect(),
        gerente: escolhas.gerente,
        taxa: match escolhas.taxa {
            Some(valor) => Some(TaxaEscolhida { em: crate::usuarios::instante_da_taxa(conn, &dois)?, valor }),
            None => None,
        },
    });
    let evento = Evento::assinar(&autor.par_conta()?, autor.conta, ponta, corpo, &tempo::instante_da_senha());
    let depois = simular(conn, &autor.raiz, None, &evento)?;
    if depois.vinculos.get(anterior).map(String::as_str) != Some(principal)
        || depois.conta_da_senha(principal).is_some() != gerente
        || !depois.conta_pode_entrar(&autor.conta)
    {
        return Err(Erro::campo("id", TEXTO_OUTRA_MUDANCA));
    }
    guardar_conferido(conn, None, &evento, autor.conta, &depois)?;
    Ok(evento.resumo())
}

/// Retira a gerência da pessoa (ou o acesso à loja), em todas as contas dela, de uma vez.
pub(crate) fn retirar_gerencia(
    conn: &rusqlite::Transaction<'_>,
    autor: &AcaoDeGerente,
    id: &str,
    excluir: bool,
    manter_caixa: bool,
) -> Resultado<Resumo> {
    conferir_retiradas(conn)?;
    let atual = guardado::contas(conn, &autor.raiz)?;
    let pendente = guardado::cargo_pendente(conn, &atual, id)?;
    if id == autor.usuario_id
        || (manter_caixa && (pendente.is_none() || excluir))
        || (!manter_caixa && !gerente_ativo(conn, id)?)
    {
        return Err(Erro::campo("id", "Escolha outro gerente ativo. A loja precisa manter ao menos um gerente."));
    }
    if !gerente_ativo(conn, &autor.usuario_id)?
        || !atual.senha_vigente(&autor.conta)
        || cadeados_atuais(&atual, &autor.conta) != cadeados_atuais(&autor.estado, &autor.conta)
    {
        return Err(Erro::campo("senha", "A autorização mudou. Peça a senha de um gerente ativo."));
    }
    // Sem conta da senha: o cadastro "Nome (antiga)" da dev.3 (a conta dele foi trocada por outra, de outro cadastro, e a ficha
    // continua de gerente até alguém a rebaixar, excluir ou juntar) ou o cargo que outra retirada já tirou e falta confirmar.
    let alvo = atual
        .conta_da_senha(id)
        .or_else(|| atual.contas_que_entram(id).map(|c| c.id).next())
        .or_else(|| atual.senha_depois_da_retirada(id).map(|(_, conta, _)| conta));
    let outro_gerente = atual
        .contas
        .values()
        .any(|c| c.usuario_id != id && atual.conta_ativa(&c.id) && gerente_ativo(conn, &c.usuario_id).unwrap_or(false));
    let Some(alvo) = alvo.filter(|_| outro_gerente) else {
        return Err(Erro::campo("id", "Mantenha pelo menos um gerente ativo na loja."));
    };
    if !excluir {
        recusar_quem_ja_saiu_da_loja(&atual, id)?;
    }
    conferir_tetos_em(&atual, &autor.conta, false)?;
    let ponta = atual.ponta(&autor.conta).ok_or_else(|| Erro::campo("senha", TEXTO_SEM_CONTA))?;
    let corpo = CorpoEvento::RetirarGerencia(super::contas::RetirarGerencia {
        alvo,
        excluir,
        tentativa: atual.proxima_tentativa(&autor.conta, &alvo),
        vistas: atual.vistas(&alvo),
        juncoes: atual.juncoes_da_pessoa(id).map(|(r, _)| *r).collect(),
        manter_senha: manter_caixa,
    });
    let evento = Evento::assinar(&autor.par_conta()?, autor.conta, ponta, corpo, &tempo::instante_da_senha());
    let depois = simular(conn, &autor.raiz, None, &evento)?;
    let como_pedida = match depois.situacao_da_linha(id) {
        SituacaoDaLinha::SaiuDaLoja => excluir,
        SituacaoDaLinha::OperadorPorSaida { .. } => !excluir && !depois.cargo_a_confirmar(id),
        _ => false,
    };
    if !como_pedida || !depois.retiradas_aplicadas().contains(&evento.resumo()) {
        return Err(Erro::campo("id", "A mudança não pôde ser confirmada. Confira quem continua como gerente."));
    }
    // Quem estava com o cargo por confirmar já tem na ficha a senha de caixa que usa.
    if let (false, Some((_, _, marca))) = (manter_caixa, depois.senha_depois_da_retirada(id)) {
        voltar_a_operador(conn, &depois, &alvo, &marca)?;
    }
    if !excluir {
        guardado::religar(conn, &depois, id)?;
    }
    guardar_conferido(conn, None, &evento, autor.conta, &depois)?;
    let u = crate::usuarios::buscar(conn, id)?;
    if u.gerente || u.ativo == excluir || !depois.conta_pode_entrar(&autor.conta) {
        return Err(Erro::campo("id", "A lista de gerentes mudou. Confira de novo."));
    }
    Ok(evento.resumo())
}

/// 017 (desenho v2.1, N-2, passo 4b): quem deixou de ser gerente fica com a senha de operador da saída na própria linha,
/// **com log** e antes do passo único (que escreve fora do log). Com outra conta de gerente na mesma linha, nada muda.
fn voltar_a_operador(conn: &Connection, estado: &EstadoDasContas, conta: &Resumo, senha_hash: &str) -> Resultado<()> {
    let Some(usuario_id) = estado.conta(conta).map(|c| c.usuario_id.as_str()) else { return Ok(()) };
    if matches!(estado.situacao_da_linha(usuario_id), SituacaoDaLinha::OperadorPorSaida { .. }) {
        let atual = estado.senha_depois_da_retirada(usuario_id);
        let hash = if senha_hash.starts_with(crate::usuarios::MARCADOR_DE_CAIXA_POR_RETIRADA) {
            atual.as_ref().map_or(senha_hash, |(_, _, marca)| marca.as_str())
        } else {
            senha_hash
        };
        crate::usuarios::voltar_a_operador(conn, usuario_id, hash)?;
    }
    Ok(())
}

/// 017 (T004; desenho v2 §1.3.4): a saída que um gerente pede.
#[derive(Clone, Copy)]
pub enum PedidoDeSaida {
    /// Continua como caixa, com a senha atual.
    DeixarDeSerGerente,
    /// Não entra mais.
    SairDaLoja,
}

/// 017 (T004; desenho v2 §1.3.4, M-10): quem passa a cuidar da loja: o usuário, a senha de operador que ele usa hoje
/// (confirma que está presente) e a de gerente que ele cria.
#[derive(Clone, Copy)]
pub struct QuemCuida<'a> {
    pub usuario_id: &'a str,
    pub senha_de_operador: &'a str,
    pub senha_de_gerente: &'a str,
}

/// 017 (desenho v2.1, N-14): o que a [`conferir_saida`] conferiu fora da transação, e o que ela leu para conferir.
pub struct SaidaConferida {
    /// O resumo da senha de operador (`None` em "sair da loja").
    senha_operador: Option<String>,
    /// O conjunto de cadeados da conta que sai.
    cadeados: Resumo,
    quem_cuida: Option<QuemCuidaConferido>,
    deixar: Option<(Resumo, u32)>,
}

struct QuemCuidaConferido {
    usuario_id: String,
    senha_hash: String,
    senha_de_gerente: String,
}

impl SaidaConferida {
    pub(crate) fn deixando(mut self, para: Resumo, quantas: u32) -> Self {
        self.deixar = Some((para, quantas));
        self
    }

    fn tipo(&self) -> &'static str {
        if self.senha_operador.is_some() {
            TIPO_DEIXAR_DE_SER_GERENTE
        } else {
            TIPO_SAIR_DA_LOJA
        }
    }
}

/// 017 (T004): a saída gravada.
#[derive(Debug, PartialEq, Eq)]
pub struct SaidaFeita {
    /// RC8: a pessoa ainda tem outra conta de gerente no mesmo cadastro ([`TEXTO_OUTRA_CONTA_NA_LINHA`]).
    pub outra_conta: bool,
    /// O usuário que passou a cuidar da loja.
    pub quem_cuida: Option<String>,
}

/// O evento do conjunto de cadeados que vale na `conta`.
pub(super) fn cadeados_atuais(estado: &EstadoDasContas, conta: &Resumo) -> Option<Resumo> {
    estado.conta(conta)?.cadeados.as_ref().map(|(_, evento, _)| *evento)
}

fn conta_do_caixa(estado: &EstadoDasContas, id: &str, marca: &str) -> Option<Resumo> {
    if !matches!(estado.situacao_da_linha(id), SituacaoDaLinha::OperadorPorSaida { .. }) {
        return None;
    }
    estado.senha_depois_da_retirada(id).filter(|(_, _, m)| m == marca).map(|(_, c, _)| c)
}

pub(crate) fn confirmar_caixa_por_retirada(
    conn: &Connection,
    id: &str,
    conta: &Resumo,
    evento: &Resumo,
) -> Resultado<crate::usuarios::Usuario> {
    let u = crate::usuarios::buscar(conn, id)?;
    let marca = senha_hash_de(conn, id)?;
    if u.ativo
        && !u.gerente
        && estado_em_memoria(conn)?.is_some_and(|e| {
            conta_do_caixa(&e, id, &marca) == Some(*conta) && cadeados_atuais(&e, conta) == Some(*evento)
        })
    {
        return Ok(u);
    }
    Err(Erro::campo("senha", "O cadastro mudou. Entre de novo."))
}

pub(crate) fn senha_de_caixa_confere(conn: &Connection, id: &str, senha: &str) -> Resultado<bool> {
    if senha_hash_de(conn, id)?.starts_with(crate::usuarios::MARCADOR_DE_CAIXA_POR_RETIRADA) {
        return Ok(matches!(conferir_login(conn, id, senha)?, Login::CaixaPorRetirada { .. }));
    }
    crate::usuarios::senha_igual_a_de_operador(conn, id, senha)
}

fn senha_hash_de(conn: &Connection, usuario_id: &str) -> Resultado<String> {
    Ok(conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [usuario_id], |l| l.get(0))?)
}

/// 017 (T004; desenho v2 §1.3.4; v2.1, N-14): confere as senhas da saída **fora de qualquer transação** (cada uma é uma
/// derivação). A ação tem de ter sido aberta com a senha do próprio gerente (S1). Não grava nada: a
/// [`concluir_saida`] confere de novo, sob a trava, que nada do que foi lido aqui mudou.
pub fn conferir_saida(
    conn: &Connection,
    acao: &AcaoDeGerente,
    pedido: PedidoDeSaida,
    quem_cuida: Option<QuemCuida>,
) -> Resultado<SaidaConferida> {
    if !conn.is_autocommit() {
        return Err(Erro::Interno("a saída não confere as senhas dentro de uma transação".into()));
    }
    if !acao.titular {
        return Err(Erro::validacao(TEXTO_SAIDA_SO_DO_TITULAR));
    }
    let estado = guardado::contas(conn, &acao.raiz)?;
    let cadeados = cadeados_atuais(&estado, &acao.conta).ok_or_else(|| Erro::validacao(TEXTO_SEM_CONTA))?;
    if matches!(pedido, PedidoDeSaida::DeixarDeSerGerente) {
        recusar_quem_ja_saiu_da_loja(&estado, &acao.usuario_id)?;
    }
    let quem_cuida = quem_cuida.map(|q| conferir_quem_cuida(conn, &estado, q)).transpose()?;
    let senha_operador = match pedido {
        PedidoDeSaida::SairDaLoja => None,
        PedidoDeSaida::DeixarDeSerGerente => Some(crate::usuarios::MARCADOR_DE_CAIXA_POR_RETIRADA.to_owned()),
    };
    Ok(SaidaConferida { senha_operador, cadeados, quem_cuida, deixar: None })
}

/// 017: com a outra conta deste cadastro, a pessoa já saiu da loja: ela não continuaria como operador.
fn recusar_quem_ja_saiu_da_loja(estado: &EstadoDasContas, usuario_id: &str) -> Resultado<()> {
    if estado.alguma_saiu_da_loja(usuario_id) {
        return Err(Erro::validacao(TEXTO_JA_SAIU_COM_A_OUTRA));
    }
    Ok(())
}

/// 017 (M-10): a pessoa que vai cuidar da loja está ativa, confirma com a senha de operador dela e cria uma senha de
/// gerente diferente.
fn conferir_quem_cuida(conn: &Connection, estado: &EstadoDasContas, q: QuemCuida) -> Resultado<QuemCuidaConferido> {
    let pessoa = pessoa_ativa(conn, q.usuario_id)?;
    // Antes da senha: a linha de um gerente não guarda uma de operador, e a frase seria a de quem não tem senha.
    if estado.situacao_da_linha(q.usuario_id) == SituacaoDaLinha::Gerente {
        return Err(Erro::campo("quemCuida", TEXTO_JA_E_GERENTE));
    }
    if !crate::usuarios::tem_senha_de_operador(conn, q.usuario_id)? {
        return Err(Erro::campo("quemCuida", TEXTO_QUEM_CUIDA_SEM_SENHA));
    }
    let senha_hash = senha_hash_de(conn, q.usuario_id)?;
    if !senha_de_caixa_confere(conn, q.usuario_id, q.senha_de_operador)? {
        return Err(Erro::campo("quemCuidaSenha", TEXTO_QUEM_CUIDA_SENHA_ERRADA));
    }
    crate::usuarios::exigir_politica(conn, q.senha_de_gerente, &pessoa.nome, true, "quemCuidaSenhaNova")?;
    if q.senha_de_gerente == q.senha_de_operador {
        return Err(Erro::campo("quemCuidaSenhaNova", TEXTO_QUEM_CUIDA_SENHAS_IGUAIS));
    }
    Ok(QuemCuidaConferido {
        usuario_id: q.usuario_id.to_string(),
        senha_hash,
        senha_de_gerente: q.senha_de_gerente.to_string(),
    })
}

fn pessoa_ativa(conn: &Connection, usuario_id: &str) -> Resultado<crate::usuarios::Usuario> {
    match crate::usuarios::buscar(conn, usuario_id) {
        Ok(u) if u.ativo => Ok(u),
        Ok(_) | Err(Erro::NaoEncontrado(_)) => Err(Erro::campo("quemCuida", TEXTO_QUEM_CUIDA_INATIVO)),
        Err(e) => Err(e),
    }
}

/// 017 (T004; desenho v2 §1.3.4): grava a saída conferida, dentro da transação de quem chama. Primeiro nasce a conta de
/// quem passa a cuidar da loja (se veio), depois a saída, que cita as contas que este computador já vê fora. A saída só é
/// gravada se já vale: a loja nunca fica sem gerente. `None`: algo do que foi conferido mudou no meio, e nada foi
/// gravado (quem chama confere de novo uma vez; N-14).
///
/// A saída não gasta mudança da conta (R10g): quem não pode mudar mais nada ainda pode sair.
pub fn concluir_saida(
    conn: &Connection,
    acao: &AcaoDeGerente,
    conferida: &SaidaConferida,
) -> Resultado<Option<SaidaFeita>> {
    let estado = guardado::contas(conn, &acao.raiz)?;
    if !estado.senha_vigente(&acao.conta) || cadeados_atuais(&estado, &acao.conta) != Some(conferida.cadeados) {
        return Ok(None);
    }
    if conferida.senha_operador.is_some() {
        recusar_quem_ja_saiu_da_loja(&estado, &acao.usuario_id)?;
    }
    if let Some(q) = &conferida.quem_cuida {
        if senha_hash_de(conn, &q.usuario_id)? != q.senha_hash {
            return Ok(None);
        }
        pessoa_ativa(conn, &q.usuario_id)?;
    }
    // §2.1: a saída já pedida, que espera. Outra igual não muda nada (nem se repete no registro); a de outro tipo não a
    // troca. Com quem cuide da loja, a que esperava passa a valer.
    let esperava = estado.saida_esperando(&acao.conta);
    if let Some(tipo) = esperava {
        if tipo != conferida.tipo() {
            let texto = if tipo == TIPO_SAIR_DA_LOJA { TEXTO_ESPERA_SAIR_DA_LOJA } else { TEXTO_ESPERA_DEIXAR_DE_SER };
            return Err(Erro::validacao(texto));
        }
        if conferida.quem_cuida.is_none() {
            return Err(Erro::campo("quemCuida", TEXTO_SAIDA_ESPERANDO));
        }
    }
    // Dentro da mesma transação da saída, antes de passar a gerência.
    if let Some((para, quantas)) = conferida.deixar {
        passar_vagas(conn, acao, para, quantas)?;
        #[cfg(test)]
        ponto_da_saida();
    }
    if let Some(q) = &conferida.quem_cuida {
        criar_sucessor(conn, acao, &q.usuario_id, &q.senha_de_gerente)?;
    }
    if esperava.is_none() {
        gravar_saida(conn, acao, conferida)?;
    } else if let Some(senha_hash) = &conferida.senha_operador {
        // A saída que esperava já vale (o passo único da conta nova a aplicou), com a senha de operador escolhida agora.
        let estado = guardado::contas(conn, &acao.raiz)?;
        voltar_a_operador(conn, &estado, &acao.conta, senha_hash)?;
        guardado::refazer_usuarios(conn, &estado)?;
    }
    let depois = guardado::contas(conn, &acao.raiz)?;
    if depois.conta_pode_entrar(&acao.conta) {
        return Err(Erro::Interno("a saída gravada não vale".into()));
    }
    Ok(Some(SaidaFeita {
        outra_conta: depois.contas_ativas_na_linha(&acao.usuario_id) > 0,
        quem_cuida: conferida.quem_cuida.as_ref().map(|q| q.usuario_id.clone()),
    }))
}

#[cfg(test)]
thread_local! {
    /// 017: só nos testes, o que acontece depois de cada passo da gravação de uma saída (a queda em cada ponto).
    pub(crate) static NO_PONTO_DA_SAIDA: std::cell::RefCell<Option<Box<dyn FnMut()>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn ponto_da_saida() {
    NO_PONTO_DA_SAIDA.with(|f| {
        if let Some(f) = f.borrow_mut().as_mut() {
            f();
        }
    });
}

/// O evento da saída, sobre a ponta de agora. Recusa, com o que fazer, a que deixaria a loja sem gerente.
fn gravar_saida(conn: &Connection, acao: &AcaoDeGerente, conferida: &SaidaConferida) -> Resultado<()> {
    let estado = guardado::contas(conn, &acao.raiz)?;
    let vistas = estado.vistas(&acao.conta);
    let mut outras: Vec<_> =
        estado.contas_que_entram(&acao.usuario_id).map(|c| c.id).filter(|id| *id != acao.conta).collect();
    outras.sort_unstable();
    let corpo = match &conferida.senha_operador {
        Some(phc) => {
            CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente { outras, vistas, senha_operador: phc.clone() })
        }
        None => CorpoEvento::SairDaLoja(SairDaLoja { outras, vistas }),
    };
    let ponta = estado.ponta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let evento = Evento::assinar(&acao.pacote.par_conta()?, acao.conta, ponta, corpo, &tempo::instante_da_senha());
    let simulado = simular(conn, &acao.raiz, None, &evento)?;
    let outro_valido = simulado.contas.values().any(|c| {
        c.usuario_id != acao.usuario_id
            && simulado.senha_vigente(&c.id)
            && gerente_ativo(conn, &c.usuario_id).unwrap_or(false)
    });
    if !outro_valido || simulado.efeito_saidas.anuladas.contains(&evento.resumo()) {
        let texto =
            if quem_pode_cuidar(conn, &estado)?.is_empty() { TEXTO_NINGUEM_PARA_CUIDAR } else { TEXTO_ULTIMO_GERENTE };
        return Err(Erro::campo("quemCuida", texto));
    }
    guardar_conferido(conn, None, &evento, acao.conta, &simulado)
}

/// 017 (T006 e T009; desenho v2 §1.1): uma pessoa que pode passar a cuidar da loja.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidato {
    pub usuario_id: String,
    pub nome: String,
    /// Tem uma senha de operador para confirmar que está presente ([`TEXTO_QUEM_CUIDA_SEM_SENHA`]).
    pub tem_senha: bool,
}

/// Os usuários ativos que ainda não são gerentes, pelo nome.
fn quem_pode_cuidar(conn: &Connection, estado: &EstadoDasContas) -> Resultado<Vec<Candidato>> {
    let mut lista = Vec::new();
    for u in crate::usuarios::listar(conn, true)? {
        if conferir_quem_vira_gerente(estado, &u.id).is_ok() {
            let tem_senha = crate::usuarios::tem_senha_de_operador(conn, &u.id)?;
            lista.push(Candidato { usuario_id: u.id, nome: u.nome, tem_senha });
        }
    }
    Ok(lista)
}

/// 017 (T009; desenho v2 §1.3.6): o que a tela mostra antes de a pessoa sair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviaDaSaida {
    /// Sem escolher quem cuida da loja, a saída é recusada.
    pub ultimo_gerente: bool,
    /// Quantas permissões de criar gerentes dá para deixar com outro gerente antes de sair (0 também quando a conta não
    /// pode mais mudar nada: v2.2, A14).
    pub permissoes_para_deixar: u32,
    /// Os outros gerentes da loja, por (conta, nome), para receber as permissões.
    pub gerentes: Vec<(Resumo, String)>,
    pub candidatos: Vec<Candidato>,
    /// Quantas vezes a conta ainda pode escolher quem cuida da loja.
    pub escolhas_restantes: usize,
    /// RC8: a pessoa tem outra conta de gerente no mesmo cadastro.
    pub outra_conta: bool,
    /// Com a outra conta, a pessoa já saiu da loja: só dá para sair com esta também ([`TEXTO_JA_SAIU_COM_A_OUTRA`]).
    pub so_sair_da_loja: bool,
    /// O tipo da saída já pedida, que espera.
    pub esperando: Option<&'static str>,
    /// Por que ninguém pode ser escolhido agora para cuidar da loja, com o que fazer (vazio quando dá para escolher).
    pub sem_escolha: &'static str,
    /// A loja chegou ao limite de contas de gerente: nem cadastrar uma pessoa nem criar outro gerente resolve.
    pub loja_cheia: bool,
    /// O que explicar antes (vazio quando não há nada).
    pub texto: &'static str,
}

/// A prévia da saída da `conta`. `None` quando ela não é mais de um gerente. Só lê.
pub fn previa_da_saida(conn: &Connection, conta: &Resumo) -> Resultado<Option<PreviaDaSaida>> {
    let Some(raiz) = guardado::raiz(conn)? else { return Ok(None) };
    let estado = guardado::contas(conn, &raiz)?;
    let Some(minha) = estado.conta(conta).filter(|_| estado.conta_pode_entrar(conta)) else { return Ok(None) };
    let mut gerentes = Vec::new();
    for u in crate::usuarios::listar(conn, true)? {
        if !u.gerente {
            continue;
        }
        // 017 (T008): nunca para a conta que outra já substituiu, que ninguém deve voltar a usar.
        let outras = estado
            .contas_que_entram(&u.id)
            .filter(|c| c.usuario_id != minha.usuario_id && estado.conta_ativa(&c.id) && estado.senha_vigente(&c.id));
        gerentes.extend(outras.map(|c| (c.id, u.nome.clone())));
    }
    let candidatos = quem_pode_cuidar(conn, &estado)?;
    let ultimo_gerente = gerentes.is_empty();
    let esperando = estado.saida_esperando(conta);
    let pode_passar = conferir_tetos_em(&estado, conta, false).is_ok() && !gerentes.is_empty();
    let escolhas_restantes = super::contas::SUCESSORES_MAXIMOS.saturating_sub(minha.sucessores.len());
    // Na ordem em que o `criar_sucessor` recusaria.
    let loja_cheia = estado.contas.len() >= super::contas::CONTAS_MAXIMAS;
    let sem_escolha = if loja_cheia {
        TEXTO_SAIDA_LIMITE_DE_CONTAS
    } else if escolhas_restantes == 0 {
        TEXTO_SEM_SUCESSORES
    } else if candidatos.is_empty() {
        TEXTO_NINGUEM_PARA_CUIDAR
    } else {
        ""
    };
    let texto = match (esperando, ultimo_gerente) {
        (Some(_), _) => TEXTO_SAIDA_ESPERANDO,
        (None, true) if sem_escolha.is_empty() => TEXTO_ULTIMO_GERENTE,
        (None, true) => sem_escolha,
        (None, false) => "",
    };
    Ok(Some(PreviaDaSaida {
        ultimo_gerente,
        permissoes_para_deixar: if pode_passar {
            estado.saldo_da_ponta(conta).unwrap_or(0).min(super::contas::VAGAS_MAXIMAS)
        } else {
            0
        },
        gerentes,
        candidatos,
        escolhas_restantes,
        outra_conta: false,
        so_sair_da_loja: estado.alguma_saiu_da_loja(&minha.usuario_id),
        esperando,
        sem_escolha,
        loja_cheia,
        texto,
    }))
}

/// 017 (T009; desenho v2.1, N-6): as permissões de criar gerentes deixadas para a `conta`, por (quem deixou, o nome dele,
/// quantas), da maior para a menor. Só lê.
pub fn ofertas_de(conn: &Connection, conta: &Resumo) -> Resultado<Vec<(Resumo, String, u32)>> {
    let Some(raiz) = guardado::raiz(conn)? else { return Ok(Vec::new()) };
    let estado = guardado::contas(conn, &raiz)?;
    if !estado.conta_pode_entrar(conta) {
        return Ok(Vec::new());
    }
    let mut por_conta: std::collections::BTreeMap<Resumo, u32> = std::collections::BTreeMap::new();
    for (_, de, vagas) in estado.ofertas(conta) {
        let soma = por_conta.entry(de).or_default();
        *soma = soma.saturating_add(vagas);
    }
    let mut lista = Vec::new();
    for (de, quantas) in por_conta {
        let usuario_id = estado.conta(&de).map(|c| c.usuario_id.clone()).unwrap_or_default();
        let nome: Option<String> =
            conn.query_row("SELECT nome FROM usuario WHERE id = ?1", [&usuario_id], |l| l.get(0)).optional()?;
        lista.push((de, nome.unwrap_or_default(), quantas));
    }
    lista.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    Ok(lista)
}

/// 017 (T004; N-1): esta pessoa saiu da loja? Pelo estado na memória: serve para a frase e para a recusa na tela (as
/// gravações de conta releem o estado).
pub fn saiu_da_loja(conn: &Connection, usuario_id: &str) -> Resultado<bool> {
    Ok(estado_em_memoria(conn)?.is_some_and(|e| e.situacao_da_linha(usuario_id) == SituacaoDaLinha::SaiuDaLoja))
}

/// 0.9.20: os operadores que saíram da loja por falta de uso, pelo que está guardado agora. A mesma regra do passo único
/// (`guardado::refazer_usuarios`): gerente nunca, nem quem já saiu pela própria vontade.
pub fn quem_saiu_sem_uso(conn: &Connection, estado: &EstadoDasContas) -> Resultado<std::collections::BTreeSet<String>> {
    let saidas = crate::cadastros::sem_uso::saidas(conn, &estado.deixaram_de_ser_gerente())?;
    let operador = |id: &String| {
        matches!(estado.situacao_da_linha(id), SituacaoDaLinha::SemConta | SituacaoDaLinha::OperadorPorSaida { .. })
    };
    Ok(saidas.into_iter().filter(|(id, vale)| *vale && operador(id)).map(|(id, _)| id).collect())
}

/// 0.9.20: esta pessoa saiu da loja por falta de uso?
pub fn saiu_sem_uso(conn: &Connection, usuario_id: &str) -> Resultado<bool> {
    let Some(estado) = estado_em_memoria(conn)? else { return Ok(false) };
    Ok(quem_saiu_sem_uso(conn, &estado)?.contains(usuario_id))
}

/// 017 (T005): como está a saída da conta que entrou neste computador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaidaDaConta {
    Nenhuma,
    /// Já foi pedida, e espera a loja ter outro gerente.
    Esperando,
    /// A conta não age mais.
    Valeu,
}

/// Uma sessão perde os poderes se a conta saiu ou deixou de ter a senha vigente.
pub fn saida_da_conta(conn: &Connection, conta: &Resumo) -> Resultado<SaidaDaConta> {
    Ok(match estado_em_memoria(conn)? {
        None => SaidaDaConta::Nenhuma,
        Some(e)
            if !e.senha_vigente(conta)
                || e.conta(conta).is_some_and(|c| !gerente_ativo(conn, &c.usuario_id).unwrap_or(false)) =>
        {
            SaidaDaConta::Valeu
        }
        Some(e) if e.saida_esperando(conta).is_some() => SaidaDaConta::Esperando,
        Some(_) => SaidaDaConta::Nenhuma,
    })
}

/// 017 (T006; desenho v2 §2.1): o prefixo da chave **local** da `config` que lembra que a pessoa já soube que a saída dela
/// espera (`minha_saida:<conta em hex>`). Só serve para dizer, uma vez, que a saída passou a valer. Não viaja.
pub const CHAVE_MINHA_SAIDA: &str = "minha_saida:";

/// 0.9.20: o prefixo da chave **local** da `config` que lembra que a pessoa já leu o [`TEXTO_PEDIDO_ANTIGO_VALEU`]
/// (`pedido_antigo:<a conta promovida em hex>`). Não viaja.
const CHAVE_PEDIDO_ANTIGO: &str = "pedido_antigo:";

fn chave_minha_saida(conta: &Resumo) -> String {
    format!("{CHAVE_MINHA_SAIDA}{}", super::hex(conta))
}

/// 017 (desenho v2 §2.1): o aviso à dona da conta que entrou: a saída que ela pediu espera a loja ter outro gerente.
/// Calculado do estado (a memória do B-4). Só lê.
pub fn aviso_de_espera(conn: &Connection, conta: &Resumo) -> Resultado<Option<&'static str>> {
    let espera = estado_em_memoria(conn)?.is_some_and(|e| e.saida_esperando(conta).is_some());
    Ok(espera.then_some(TEXTO_SAIDA_ESPERANDO))
}

/// 017 (desenho v2 §2.1): na entrada, anota que a pessoa viu que a saída espera; e, quando ela já vale, devolve o aviso
/// uma vez só.
pub fn aviso_na_entrada(
    conn: &Connection,
    usuario_id: &str,
    conta: Option<&Resumo>,
) -> Resultado<Option<&'static str>> {
    if let Some(conta) = conta {
        if aviso_de_espera(conn, conta)?.is_some() {
            crate::config::gravar(conn, &chave_minha_saida(conta), "espera")?;
        }
        return Ok(None);
    }
    let Some(estado) = estado_em_memoria(conn)? else { return Ok(None) };
    let mut valeu = false;
    for c in estado.contas_do_usuario(usuario_id).filter(|c| !estado.conta_pode_entrar(&c.id)) {
        valeu |= conn.execute("DELETE FROM config WHERE chave = ?1", [chave_minha_saida(&c.id)])? > 0;
    }
    if valeu {
        return Ok(Some(TEXTO_SAIDA_VALEU));
    }
    let Some(perdida) = estado.perdeu_a_promocao_da_dev3(usuario_id) else { return Ok(None) };
    let chave = format!("{CHAVE_PEDIDO_ANTIGO}{}", super::hex(&perdida));
    if crate::config::ler(conn, &chave)?.is_some() {
        return Ok(None);
    }
    // Sem gravar (o modo seguro, por exemplo), a pessoa lê assim mesmo, e outra vez na próxima entrada.
    if let Err(e) = crate::config::gravar(conn, &chave, "soube") {
        crate::registro::anotar(&format!("o pedido antigo que valeu, na entrada: {e}"));
    }
    Ok(Some(TEXTO_PEDIDO_ANTIGO_VALEU))
}

/// Só nos testes: uma conta nova para `usuario`, gravada como a dev.3 gravava: a criação sem as saídas conhecidas nem a data da senha
/// de caixa, e a linha já gerente.
#[cfg(test)]
pub(crate) fn conta_como_na_dev3(
    conn: &Connection,
    ac: &AcaoDeGerente,
    usuario: &str,
    senha: &str,
    quando: &str,
    substitui: Resumo,
) -> Resumo {
    let raiz = &ac.raiz;
    let novo = ac.pacote.para_conta_nova().unwrap();
    let par_novo = novo.par_conta().unwrap();
    let cad = loja::fechar(&novo, senha, Finalidade::Senha, &raiz.loja_id, &publica_de(&par_novo)).unwrap();
    let cadeados = Cadeados::novo(vec![(Finalidade::Senha, cad)]).unwrap();
    let ponta = guardado::contas(conn, raiz).unwrap().ponta(&ac.conta).unwrap();
    let par_criador = ac.pacote.par_conta().unwrap();
    let criador = Criador { par: &par_criador, conta: ac.conta, ponta };
    let par_loja = novo.par_loja().unwrap();
    let resumo = cadeados.resumo();
    let criacao = Criacao::assinar(
        &par_loja,
        &par_novo,
        Some(&criador),
        &raiz.loja_id,
        usuario,
        0,
        false,
        substitui,
        resumo,
        quando,
    );
    let json = criacao.para_json().unwrap();
    assert!(!json.contains("aposSaidas") && !json.contains("senhaCaixaEm"), "a dev.3 não tinha estes campos: {json}");
    let id = criacao.id();
    guardado::guardar_criacao(conn, &criacao).unwrap();
    crate::usuarios::marcar_gerente(conn, usuario).unwrap();
    let evento = Evento::assinar(&par_novo, id, (0, id), CorpoEvento::Cadeados(cadeados), quando);
    guardado::guardar_evento(conn, &evento).unwrap();
    conn.execute("UPDATE usuario SET gerente = 1, ativo = 1 WHERE id = ?1", [usuario]).unwrap();
    id
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;

    /// [`super::criar`] com uma senha nova. Devolve a conta nova.
    #[allow(clippy::too_many_arguments)]
    fn criar(
        conn: &Connection,
        acao: &AcaoDeGerente,
        estado: &EstadoDasContas,
        usuario_id: &str,
        senha: &str,
        vagas: u32,
        sucessor: bool,
        substitui: Resumo,
    ) -> Resultado<Resumo> {
        super::criar(conn, acao, estado, usuario_id, senha, vagas, sucessor, substitui, None)
    }

    /// 010 (T015, parecer 48, M-3; a mutação P14): o `conferir_e_guardar` é a última guarda da origem. Um evento que não
    /// vira nó da corrente (aqui, sobre uma ponta que não existe) é recusado e não é gravado, mesmo que as conferências
    /// de antes tenham deixado passar.
    #[test]
    fn t015_o_conferir_e_guardar_recusa_o_que_nao_vira_no() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let acao = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let corpo = CorpoEvento::PassarVagas(PassarVagas { para: acao.conta, vagas: 1 });
        let solto =
            Evento::assinar(&acao.par_conta().unwrap(), acao.conta, (7, [7; 32]), corpo, "2026-12-02T14:00:00Z");
        let antes = guardado::criacoes_e_eventos(&b.conn).unwrap().1.len();
        assert!(conferir_e_guardar(&b.conn, &acao.raiz, None, &solto, acao.conta).is_err());
        assert_eq!(guardado::criacoes_e_eventos(&b.conn).unwrap().1.len(), antes, "nada foi gravado");
    }

    /// A loja da Beta com a Ana (senha 1234) e a Bia (gerente com conta, senha `senha_bia`). Devolve (ana, bia).
    fn gerente_da_beta(b: &Banco, nome: &str, senha: &str) -> String {
        let nomes = crate::usuarios::NomesDasContas::default();
        crate::usuarios::criar_gerente_da_beta(&b.conn, &b.dispositivo, nome, senha, true, &nomes).unwrap().id
    }

    fn ana_e_bia(b: &Banco, senha_bia: &str) -> (String, String) {
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(b, "Caixa 1", "1234");
        let bia = crate::usuarios::criar(&b.conn, &b.dispositivo, "Bia", senha_bia, true).unwrap().id;
        crate::usuarios::definir_gerente(&b.conn, &bia, true).unwrap();
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        criar_conta(&b.conn, &ac, &bia, senha_bia).unwrap();
        (ana, bia)
    }

    /// 017: o registro recebe a saída da conta de `usuario` que abre com `senha` ("sair da loja", ou "deixar de ser gerente"
    /// com o resumo dado).
    fn sai(b: &Banco, usuario: &str, senha: &str, deixar_com: Option<String>) -> Resumo {
        use super::super::contas::{DeixarDeSerGerente, SairDaLoja};
        let ac = abrir(&b.conn, senha, Quem::SoDoUsuario(usuario)).unwrap();
        let corpo = match deixar_com {
            Some(senha_operador) => {
                CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente { outras: vec![], vistas: vec![], senha_operador })
            }
            None => CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] }),
        };
        let ponta = ac.estado.ponta(&ac.conta).unwrap();
        let evento = Evento::assinar(&ac.par_conta().unwrap(), ac.conta, ponta, corpo, &tempo::agora());
        guardado::aplicar(&b.conn, &ac.raiz, &[], &[evento], &[], &[]).unwrap();
        ac.conta
    }

    /// 017 (T003; desenho v2, S11 e S14): quem deixou de ser gerente pode ser promovido de novo na mesma linha, com uma conta
    /// nova. A regra é a do estado das contas, mesmo com a tabela estragada por fora. A conta antiga não age mais: só a
    /// senha da conta nova abre uma ação de gerente.
    #[test]
    fn f017_a_repromocao_na_mesma_linha_e_a_conta_que_saiu_nao_age() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let antiga = sai(&b, &bia, "2222", Some(crate::usuarios::argon2_hash_para_teste("balcao-1")));
        let texto = |r: Resultado<AcaoDeGerente>| r.unwrap_err().to_string();
        assert_eq!(texto(abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia))), TEXTO_SEM_CONTA, "não é mais gerente");
        // Uma linha com `gerente = 1` por fora não devolve a conta nem impede a promoção.
        b.conn.execute("UPDATE usuario SET gerente = 1 WHERE id = ?1", [&bia]).unwrap();
        for quem in [
            Quem::SoDoUsuario(&bia),
            Quem::Gerente(&bia),
            Quem::DaTela(&bia),
            Quem::ContaGerente { usuario: &bia, conta: antiga },
        ] {
            assert_eq!(texto(abrir(&b.conn, "2222", quem)), TEXTO_SEM_CONTA, "a conta que saiu não age");
        }
        assert!(abrir(&b.conn, "2222", Quem::QualquerGerente { lembrado: Some(&bia) }).is_err());
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let recusa = passar_vagas(&b.conn, &ac, antiga, 1).unwrap_err().to_string();
        assert_eq!(recusa, TEXTO_PASSAR_PARA_QUEM, "as permissões se perderiam com a conta que saiu");
        let nova = criar_conta(&b.conn, &ac, &bia, "nova-2222").unwrap();
        let e = guardado::contas(&b.conn, &ac.raiz).unwrap();
        assert_eq!(e.contas_do_usuario(&bia).count(), 2, "a antiga fica guardada");
        assert_eq!(e.contas_ativas_na_linha(&bia), 1);
        let recusa = criar_conta(&b.conn, &ac, &bia, "outra-3333").unwrap_err().to_string();
        assert_eq!(recusa, TEXTO_JA_E_GERENTE, "nunca duas contas que entram na mesma linha");
        // Com as duas contas na linha, a senha da antiga não abre mais nada.
        assert_eq!(abrir(&b.conn, "nova-2222", Quem::SoDoUsuario(&bia)).unwrap().conta, nova);
        assert_eq!(texto(abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia))), loja::TEXTO_NAO_ABRE);
        let direto = Quem::ContaGerente { usuario: &bia, conta: antiga };
        assert_eq!(texto(abrir(&b.conn, "2222", direto)), TEXTO_SEM_CONTA);
    }

    /// [`conta_como_na_dev3`], sem substituir outra conta.
    fn promove_como_na_dev3(b: &Banco, ac: &AcaoDeGerente, usuario: &str, senha: &str, quando: &str) -> Resumo {
        conta_como_na_dev3(&b.conn, ac, usuario, senha, quando, NENHUM)
    }

    /// Quem deixou de ser gerente e foi promovido de novo na dev.3 continua gerente ao abrir o banco atualizado, com a
    /// senha da conta nova. A saída seguinte vale.
    #[test]
    fn a_repromocao_da_dev3_continua_ao_abrir_o_banco() {
        let pasta = std::env::temp_dir().join(format!("rustinho-repromocao-dev3-{}", tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let antiga = sai(&b, &bia, "2222", Some(crate::usuarios::argon2_hash_para_teste("balcao-1")));
        assert!(!crate::usuarios::buscar(&b.conn, &bia).unwrap().gerente, "a pré-condição: deixou de ser gerente");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let nova = promove_como_na_dev3(&b, &ac, &bia, "nova-2222", &tempo::agora());
        drop(b);

        for vez in 1..=2 {
            let b = Banco::abrir(&caminho).unwrap();
            let u = crate::usuarios::buscar(&b.conn, &bia).unwrap();
            assert!(u.gerente && u.ativo, "abertura {vez}: a Bia continua gerente");
            assert_eq!(abrir(&b.conn, "nova-2222", Quem::SoDoUsuario(&bia)).unwrap().conta, nova);
            assert!(abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).is_err(), "a senha da conta antiga não volta");
            let e = guardado::contas(&b.conn, &ac.raiz).unwrap();
            assert_eq!(e.situacao_da_linha(&bia), SituacaoDaLinha::Gerente);
            assert!(!e.conta_pode_entrar(&antiga) && e.conta_pode_entrar(&nova));
        }

        // Já atualizada, ela deixa de ser gerente de novo: vale, e continua valendo ao abrir.
        let b = Banco::abrir(&caminho).unwrap();
        let da_bia = abrir(&b.conn, "nova-2222", Quem::SoDoUsuario(&bia)).unwrap();
        sai_pela_tela(&b, &da_bia, PedidoDeSaida::DeixarDeSerGerente);
        drop(b);
        let b = Banco::abrir(&caminho).unwrap();
        assert!(!crate::usuarios::buscar(&b.conn, &bia).unwrap().gerente, "a nova saída vale");
        assert!(crate::usuarios::buscar(&b.conn, &ana).unwrap().gerente);
        // Promovida mais uma vez, já aqui: a criação sempre diz as saídas que conhecia.
        criar_conta(&b.conn, &ac, &bia, "outra-3333").unwrap();
        drop(b);
        let b = Banco::abrir(&caminho).unwrap();
        assert!(crate::usuarios::buscar(&b.conn, &bia).unwrap().gerente);
        assert!(abrir(&b.conn, "outra-3333", Quem::SoDoUsuario(&bia)).is_ok());
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// A saída e a promoção da dev.3 chegam em ordens diferentes a dois caixas que estavam sem rede: os dois terminam iguais.
    #[test]
    fn a_repromocao_da_dev3_em_dois_caixas_nas_duas_ordens() {
        let pasta = std::env::temp_dir().join(format!("rustinho-repromocao-ordens-{}", tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let [origem, um, dois] = ["origem.db", "um.db", "dois.db"].map(|n| pasta.join(n));
        let b = Banco::abrir(&origem).unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        for copia in [&um, &dois] {
            b.conn.execute("VACUUM INTO ?1", [copia.to_str().unwrap()]).unwrap();
        }
        let (criacoes, eventos, _) = guardado::criacoes_e_eventos(&b.conn).unwrap();
        sai(&b, &bia, "2222", Some(crate::usuarios::argon2_hash_para_teste("balcao-1")));
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        promove_como_na_dev3(&b, &ac, &bia, "nova-2222", &tempo::agora());
        let (cs, es, _) = guardado::criacoes_e_eventos(&b.conn).unwrap();
        let cs: Vec<Criacao> = cs.into_iter().filter(|c| !criacoes.contains(c)).collect();
        let es: Vec<Evento> = es.into_iter().filter(|e| !eventos.contains(e)).collect();
        let (saida, promocao): (Vec<Evento>, Vec<Evento>) = es.into_iter().partition(|e| e.corpo.saida());
        assert_eq!((cs.len(), saida.len(), promocao.len()), (1, 1, 1));
        let linha = |b: &Banco| -> (bool, bool, String) {
            let sql = "SELECT gerente, ativo, senha_hash FROM usuario WHERE id = ?1";
            b.conn.query_row(sql, [&bia], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?))).unwrap()
        };
        let mut fim = Vec::new();
        for (caminho, saida_primeiro) in [(&um, true), (&dois, false)] {
            let b = Banco::abrir(caminho).unwrap();
            let chegar =
                |cs: &[Criacao], es: &[Evento]| guardado::aplicar(&b.conn, &ac.raiz, cs, es, &[], &[]).unwrap();
            if saida_primeiro {
                chegar(&[], &saida);
                assert!(!linha(&b).0, "só a saída chegou");
                chegar(&cs, &promocao);
            } else {
                chegar(&cs, &promocao);
                chegar(&[], &saida);
            }
            assert!(abrir(&b.conn, "nova-2222", Quem::SoDoUsuario(&bia)).is_ok());
            fim.push((linha(&b), guardado::contas(&b.conn, &ac.raiz).unwrap()));
        }
        assert_eq!(fim[0].0, (true, true, crate::usuarios::MARCADOR_DE_GERENTE.to_string()));
        assert!(fim[0] == fim[1], "os dois caixas terminam iguais");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Dois caixas da mesma loja, sem rede entre eles, com a Ana (senha 1234) e a Bia (2222) gerentes.
    fn dois_caixas() -> (std::path::PathBuf, [Banco; 2], String, String) {
        dois_caixas_com(|_, _, _| ())
    }

    /// Os [`dois_caixas`], com o que `antes` faz na loja (o banco, a Ana e a Bia) antes de eles ficarem sem rede.
    fn dois_caixas_com(antes: impl FnOnce(&Banco, &str, &str)) -> (std::path::PathBuf, [Banco; 2], String, String) {
        let pasta = std::env::temp_dir().join(format!("rustinho-duas-saidas-{}", tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let b = Banco::abrir(&pasta.join("origem.db")).unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        antes(&b, &ana, &bia);
        let caixas = ["um.db", "dois.db"].map(|nome| {
            let copia = pasta.join(nome);
            b.conn.execute("VACUUM INTO ?1", [copia.to_str().unwrap()]).unwrap();
            Banco::abrir(&copia).unwrap()
        });
        (pasta, caixas, ana, bia)
    }

    /// Os dois caixas voltam a se falar: cada um recebe as contas que o outro tem, e os dois terminam com o mesmo estado.
    fn trocar_contas(um: &Banco, dois: &Banco) -> EstadoDasContas {
        let raiz = guardado::raiz(&um.conn).unwrap().unwrap();
        for (de, para) in [(um, dois), (dois, um)] {
            let (cs, es, _) = guardado::criacoes_e_eventos(&de.conn).unwrap();
            guardado::aplicar(&para.conn, &raiz, &cs, &es, &[], &[]).unwrap();
        }
        let [a, b] = [um, dois].map(|c| guardado::contas(&c.conn, &raiz).unwrap());
        assert!(a == b, "os dois caixas têm o mesmo estado");
        a
    }

    fn e_gerente(b: &Banco, id: &str) -> bool {
        let u = crate::usuarios::buscar(&b.conn, id).unwrap();
        assert!(u.ativo);
        u.gerente
    }

    /// A Bia perde a gerência nos dois caixas sem rede: sai no primeiro e, no segundo, sai de novo ou a Ana a retira.
    fn perde_nos_dois(caixas: &[Banco; 2], ana: &str, bia: &str, com_retirada: bool) {
        for (i, b) in caixas.iter().enumerate() {
            if i == 1 && com_retirada {
                let autor = abrir(&b.conn, "1234", Quem::SoDoUsuario(ana)).unwrap();
                let tx = b.conn.unchecked_transaction().unwrap();
                retirar_gerencia(&tx, &autor, bia, false, false).unwrap();
                tx.commit().unwrap();
            } else {
                let da_bia = abrir(&b.conn, "2222", Quem::SoDoUsuario(bia)).unwrap();
                sai_pela_tela(b, &da_bia, PedidoDeSaida::DeixarDeSerGerente);
            }
            assert!(!e_gerente(b, bia));
        }
    }

    /// A mesma conta saiu duas vezes, em dois caixas sem rede (ou saiu num e foi retirada no outro). Quem promove depois
    /// conhece as duas: a promoção vale nos dois caixas, feita em qualquer um deles.
    #[test]
    fn a_promocao_vale_depois_de_duas_saidas_da_mesma_conta() {
        for (com_retirada, onde) in [(false, 0), (false, 1), (true, 0), (true, 1)] {
            let caso = format!("com retirada: {com_retirada}; promovida no caixa {onde}");
            let (pasta, caixas, ana, bia) = dois_caixas();
            perde_nos_dois(&caixas, &ana, &bia, com_retirada);
            // Cada caixa recebe as duas numa ordem: a dele primeiro.
            trocar_contas(&caixas[0], &caixas[1]);
            assert!(caixas.iter().all(|b| !e_gerente(b, &bia)), "{caso}");
            let ac = abrir(&caixas[onde].conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
            let nova = criar_conta(&caixas[onde].conn, &ac, &bia, "nova-2222").unwrap();
            assert!(e_gerente(&caixas[onde], &bia), "a promoção respondeu que deu certo; {caso}");
            trocar_contas(&caixas[0], &caixas[1]);
            drop(caixas);
            for nome in ["um.db", "dois.db"] {
                let b = Banco::abrir(&pasta.join(nome)).unwrap();
                assert!(e_gerente(&b, &bia), "{nome}; {caso}");
                assert_eq!(abrir(&b.conn, "nova-2222", Quem::SoDoUsuario(&bia)).unwrap().conta, nova);
                assert!(abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).is_err(), "a senha antiga não volta");
            }
            let _ = std::fs::remove_dir_all(&pasta);
        }
    }

    /// A segunda saída só chega depois da promoção, que não a conhecia: ela vale, e a pessoa volta a ser caixa nos dois
    /// caixas. Promovida de novo, com as duas conhecidas, continua gerente.
    #[test]
    fn a_saida_que_so_chega_depois_da_promocao_vale_nos_dois_caixas() {
        for (com_retirada, onde) in [(false, 0), (false, 1), (true, 0), (true, 1)] {
            let caso = format!("com retirada: {com_retirada}; promovida no caixa {onde}");
            let (pasta, caixas, ana, bia) = dois_caixas();
            perde_nos_dois(&caixas, &ana, &bia, com_retirada);
            let promover = |b: &Banco, senha: &str| {
                let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
                criar_conta(&b.conn, &ac, &bia, senha).unwrap();
                assert!(e_gerente(b, &bia), "a promoção respondeu que deu certo; {caso}");
            };
            promover(&caixas[onde], "nova-2222");
            let e = trocar_contas(&caixas[0], &caixas[1]);
            assert!(matches!(e.situacao_da_linha(&bia), SituacaoDaLinha::OperadorPorSaida { .. }), "{caso}");
            for b in &caixas {
                assert!(!e_gerente(b, &bia), "{caso}");
                assert!(abrir(&b.conn, "nova-2222", Quem::SoDoUsuario(&bia)).is_err());
            }
            promover(&caixas[1 - onde], "outra-3333");
            trocar_contas(&caixas[0], &caixas[1]);
            for b in &caixas {
                assert!(e_gerente(b, &bia), "{caso}");
                assert!(abrir(&b.conn, "outra-3333", Quem::SoDoUsuario(&bia)).is_ok());
            }
            drop(caixas);
            let _ = std::fs::remove_dir_all(&pasta);
        }
    }

    /// O cadastro antigo, que deixou de ser gerente, foi reunido ao atual, que é de caixa. A saída de lá também é conhecida
    /// de quem promove o atual.
    #[test]
    fn a_promocao_vale_depois_de_reunir_o_cadastro_de_quem_saiu() {
        let b = Banco::em_memoria().unwrap();
        let (ana, antiga) = ana_e_bia(&b, "2222");
        let da_antiga = abrir(&b.conn, "2222", Quem::SoDoUsuario(&antiga)).unwrap();
        sai_pela_tela(&b, &da_antiga, PedidoDeSaida::DeixarDeSerGerente);
        let bia = crate::usuarios::criar(&b.conn, &b.dispositivo, "Bia Souza", "caixa-1111", true).unwrap().id;
        let ac = || abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        vincular_usuarios(&b.conn, &ac(), &antiga, &bia, EscolhasDaJuncao::default()).unwrap();
        criar_conta(&b.conn, &ac(), &bia, "nova-2222").unwrap();
        assert!(e_gerente(&b, &bia), "a promoção respondeu que deu certo");
        assert!(abrir(&b.conn, "nova-2222", Quem::SoDoUsuario(&bia)).is_ok());
    }

    /// Um cadastro antigo da Bia, que já deixou de ser gerente neste caixa. `voltou`: foi promovido de novo.
    fn cadastro_antigo(b: &Banco, ana: &str, voltou: bool) -> String {
        let quantos: i64 = b.conn.query_row("SELECT COUNT(*) FROM usuario", [], |l| l.get(0)).unwrap();
        let nome = format!("Bia {quantos}");
        let id = crate::usuarios::criar(&b.conn, &b.dispositivo, &nome, "caixa-1111", true).unwrap().id;
        let promover = |senha: &str| {
            let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(ana)).unwrap();
            criar_conta(&b.conn, &ac, &id, senha).unwrap();
        };
        promover("antes-1111");
        sai_pela_tela(
            b,
            &abrir(&b.conn, "antes-1111", Quem::SoDoUsuario(&id)).unwrap(),
            PedidoDeSaida::DeixarDeSerGerente,
        );
        if voltou {
            promover("voltou-1111");
        }
        id
    }

    /// A gerente `quem` (`senha`) recebe o cadastro `anterior`, como a tela faz. Devolve a conta com que ela entra depois.
    fn junta(b: &Banco, quem: &str, senha: &str, anterior: &str) -> Resumo {
        let tx = b.conn.unchecked_transaction().unwrap();
        let dela = abrir(&tx, senha, Quem::SoDoUsuario(quem)).unwrap();
        vincular_usuarios(&tx, &dela, anterior, quem, EscolhasDaJuncao::default()).unwrap();
        tx.commit().unwrap();
        assert!(e_gerente(b, quem), "a junção respondeu que deu certo");
        guardado::contas(&b.conn, &dela.raiz).unwrap().conta_da_senha(quem).unwrap()
    }

    /// Receber o cadastro antigo não mexe na conta da gerente, tenha ele deixado a gerência sozinho, perdido por outro gerente
    /// ou nunca sido dela.
    #[test]
    fn juntar_nao_muda_a_conta_de_quem_continua_gerente() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let da_bia = abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).unwrap();
        let ana_abre = || abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let mut antigos = vec![cadastro_antigo(&b, &ana, false), cadastro_antigo(&b, &ana, true)];
        for retirado in [false, true] {
            let id = crate::usuarios::criar(&b.conn, &b.dispositivo, &format!("Bia {retirado}"), "caixa-1111", true);
            let id = id.unwrap().id;
            if retirado {
                criar_conta(&b.conn, &ana_abre(), &id, "outra-4444").unwrap();
                let tx = b.conn.unchecked_transaction().unwrap();
                retirar_gerencia(&tx, &ana_abre(), &id, false, false).unwrap();
                tx.commit().unwrap();
            }
            antigos.push(id);
        }
        // A senha da Bia é a mais nova.
        trocar_senha(&b.conn, &da_bia, "da-bia-3333").unwrap();
        for (n, antigo) in antigos.iter().enumerate() {
            assert_eq!(junta(&b, &bia, "da-bia-3333", antigo), da_bia.conta, "o cadastro {n}");
            assert!(!crate::usuarios::buscar(&b.conn, antigo).unwrap().ativo);
        }
    }

    /// Ela juntou os cadastros num caixa. No outro, sem rede, trocou a senha: vale a que ela criou por último, nos dois.
    #[test]
    fn a_senha_trocada_em_outro_caixa_durante_a_juncao_vale() {
        let mut antigos = Vec::new();
        let (pasta, caixas, _, bia) = dois_caixas_com(|b, ana, _| {
            antigos = vec![cadastro_antigo(b, ana, false), cadastro_antigo(b, ana, false)];
        });
        let dela = abrir(&caixas[1].conn, "2222", Quem::SoDoUsuario(&bia)).unwrap();
        trocar_senha(&caixas[1].conn, &dela, "trocada-2222").unwrap();
        for antigo in &antigos {
            junta(&caixas[0], &bia, "2222", antigo);
        }
        trocar_contas(&caixas[0], &caixas[1]);
        for b in &caixas {
            assert!(abrir(&b.conn, "trocada-2222", Quem::SoDoUsuario(&bia)).is_ok());
            assert!(abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).is_err());
        }
        drop(caixas);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// O cadastro "(antiga)" da dev.3 com duas contas trocadas por outras: um pedido só tira a gerência das duas.
    #[test]
    fn a_retirada_alcanca_todas_as_contas_trocadas_da_dev3() {
        for excluir in [false, true] {
            let b = Banco::em_memoria().unwrap();
            let (ana, bia) = ana_e_bia(&b, "2222");
            let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
            promove_como_na_dev3(&b, &ac, &bia, "outra-2222", &tempo::agora());
            let nova = crate::usuarios::criar(&b.conn, &b.dispositivo, "Bia nova", "caixa-1111", true).unwrap().id;
            let e = guardado::contas(&b.conn, &ac.raiz).unwrap();
            for antiga in e.contas_que_entram(&bia).map(|c| c.id) {
                conta_como_na_dev3(&b.conn, &ac, &nova, "nova-2222", &tempo::agora(), antiga);
            }
            let e = guardado::contas(&b.conn, &ac.raiz).unwrap();
            assert_eq!((e.contas_que_entram(&bia).count(), e.conta_da_senha(&bia)), (2, None), "a pré-condição");
            let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
            let tx = b.conn.unchecked_transaction().unwrap();
            retirar_gerencia(&tx, &ac, &bia, excluir, false).unwrap();
            tx.commit().unwrap();
            let u = crate::usuarios::buscar(&b.conn, &bia).unwrap();
            assert_eq!((u.gerente, u.ativo), (false, !excluir));
            assert!(e_gerente(&b, &nova));
        }
    }

    /// As duas gerentes deixam a gerência em caixas sem rede: uma das saídas espera a loja ter outro gerente. Quem ficou junta
    /// os cadastros dela, e o pedido continua: vale nos dois caixas assim que outra pessoa vira gerente.
    #[test]
    fn juntar_nao_cancela_a_saida_que_espera() {
        let mut antigo = String::new();
        let (pasta, caixas, ana, bia) = dois_caixas_com(|b, ana, _| antigo = cadastro_antigo(b, ana, false));
        for (b, id, senha) in [(&caixas[0], &ana, "1234"), (&caixas[1], &bia, "2222")] {
            let dela = abrir(&b.conn, senha, Quem::SoDoUsuario(id)).unwrap();
            sai_pela_tela(b, &dela, PedidoDeSaida::DeixarDeSerGerente);
        }
        let e = trocar_contas(&caixas[0], &caixas[1]);
        let (fica, senha, outra) =
            if e.conta_da_senha(&bia).is_some() { (&bia, "2222", &ana) } else { (&ana, "1234", &bia) };
        let esperando = |e: &EstadoDasContas| e.conta_da_senha(fica).and_then(|c| e.saida_esperando(&c));
        assert_eq!(esperando(&e), Some(TIPO_DEIXAR_DE_SER_GERENTE), "a pré-condição");
        let nova = junta(&caixas[0], fica, senha, &antigo);
        let e = trocar_contas(&caixas[0], &caixas[1]);
        assert_eq!((e.conta_da_senha(fica), esperando(&e)), (Some(nova), Some(TIPO_DEIXAR_DE_SER_GERENTE)));
        let ac = abrir(&caixas[1].conn, senha, Quem::SoDoUsuario(fica)).unwrap();
        criar_conta(&caixas[1].conn, &ac, outra, "outra-3333").unwrap();
        trocar_contas(&caixas[0], &caixas[1]);
        assert!(caixas.iter().all(|b| !e_gerente(b, fica) && e_gerente(b, outra)));
        drop(caixas);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Três cadastros da mesma pessoa, e os dois mais antigos já deixaram a gerência. Reunidos os antigos entre si, e depois ao
    /// de hoje, ou cada um ao de hoje, ela continua gerente.
    #[test]
    fn juntar_mais_de_um_cadastro_antigo() {
        for antes_entre_si in [true, false] {
            let b = Banco::em_memoria().unwrap();
            let (ana, bia) = ana_e_bia(&b, "2222");
            let (um, dois) = (cadastro_antigo(&b, &ana, false), cadastro_antigo(&b, &ana, false));
            if antes_entre_si {
                let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
                vincular_usuarios(&b.conn, &ac, &um, &dois, EscolhasDaJuncao::default()).unwrap();
            } else {
                junta(&b, &bia, "2222", &um);
            }
            junta(&b, &bia, "2222", &dois);
            assert!([um, dois].iter().all(|id| !crate::usuarios::buscar(&b.conn, id).unwrap().ativo));
        }
    }

    /// Sem rede, ela junta os mesmos cadastros nos dois caixas. Depois de trocar, os dois ficam com a mesma conta, e ela
    /// continua gerente com a senha criada por último, de qualquer dos dois cadastros.
    #[test]
    fn juntar_nos_dois_caixas_sem_rede_termina_igual() {
        for voltou in [false, true] {
            let mut antigo = String::new();
            let (pasta, caixas, _, bia) = dois_caixas_com(|b, ana, _| antigo = cadastro_antigo(b, ana, voltou));
            let contas = [junta(&caixas[0], &bia, "2222", &antigo), junta(&caixas[1], &bia, "2222", &antigo)];
            let e = trocar_contas(&caixas[0], &caixas[1]);
            assert!(contas.contains(&e.conta_da_senha(&bia).unwrap()));
            for b in &caixas {
                assert!(e_gerente(b, &bia), "o antigo voltou: {voltou}");
                assert!(!crate::usuarios::buscar(&b.conn, &antigo).unwrap().ativo);
                let (vale, nao_vale) = if voltou { ("voltou-1111", "2222") } else { ("2222", "voltou-1111") };
                let ac = abrir(&b.conn, vale, Quem::SoDoUsuario(&bia)).unwrap();
                assert_eq!(Some(ac.conta), e.conta_da_senha(&bia));
                assert!(abrir(&b.conn, nao_vale, Quem::SoDoUsuario(&bia)).is_err());
            }
            drop(caixas);
            let _ = std::fs::remove_dir_all(&pasta);
        }
    }

    /// Quem promoveu a pessoa de novo já conhecia uma saída que ainda não chegou ao caixa onde os cadastros são reunidos.
    /// Quando ela chega, a gerência continua: a do próprio cadastro e a do antigo.
    #[test]
    fn juntar_conhece_a_saida_que_ainda_nao_chegou() {
        for do_antigo in [false, true] {
            let mut antigo = String::new();
            let (pasta, caixas, ana, bia) = dois_caixas_com(|b, ana, _| antigo = cadastro_antigo(b, ana, true));
            let (id, senha) = if do_antigo { (&antigo, "voltou-1111") } else { (&bia, "2222") };
            let dela = abrir(&caixas[0].conn, senha, Quem::SoDoUsuario(id)).unwrap();
            sai_pela_tela(&caixas[0], &dela, PedidoDeSaida::DeixarDeSerGerente);
            let ac = abrir(&caixas[0].conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
            criar_conta(&caixas[0].conn, &ac, id, "volta-3333").unwrap();
            // O outro caixa recebe a promoção, e a saída ainda não.
            let (cs, mut es, _) = guardado::criacoes_e_eventos(&caixas[0].conn).unwrap();
            es.retain(|e| !(e.corpo.saida() && e.conta == dela.conta));
            guardado::aplicar(&caixas[1].conn, &ac.raiz, &cs, &es, &[], &[]).unwrap();
            let senha = if do_antigo { "2222" } else { "volta-3333" };
            let nova = junta(&caixas[1], &bia, senha, &antigo);
            let e = trocar_contas(&caixas[0], &caixas[1]);
            assert!(!e.conta_pode_entrar(&dela.conta), "a saída chegou");
            for b in &caixas {
                assert!(e_gerente(b, &bia), "do cadastro antigo: {do_antigo}");
                // A da promoção mais nova, seja de qual cadastro for.
                assert_eq!(abrir(&b.conn, "volta-3333", Quem::SoDoUsuario(&bia)).unwrap().conta, nova);
            }
            drop(caixas);
            let _ = std::fs::remove_dir_all(&pasta);
        }
    }

    /// Os dois cadastros vieram da dev.3, e o outro caixa ficou nela até depois da junção (as versões diferentes não trocam
    /// dados). Atualizado, ele termina igual ao primeiro. `sai_la`: enquanto isso, naquele caixa, a pessoa deixou a gerência
    /// pelo cadastro antigo; a junção não sabia, e a saída vale nos dois.
    #[test]
    fn juntar_os_cadastros_da_dev3_termina_igual_nos_dois_caixas() {
        let caixa = |senha: &str| Some(crate::usuarios::argon2_hash_para_teste(senha));
        for sai_la in [false, true] {
            let mut antigo = String::new();
            let (pasta, caixas, _, bia) = dois_caixas_com(|b, ana, bia| {
                let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(ana)).unwrap();
                antigo = crate::usuarios::criar(&b.conn, &b.dispositivo, "Bia Souza", "caixa-1111", true).unwrap().id;
                promove_como_na_dev3(b, &ac, &antigo, "antes-1111", &tempo::agora());
                sai(b, &antigo, "antes-1111", caixa("balcao-1"));
                if sai_la {
                    promove_como_na_dev3(b, &ac, &antigo, "voltou-1111", &tempo::agora());
                }
                sai(b, bia, "2222", caixa("balcao-2"));
                // A dev.3 só dizia o segundo: a senha nova é a criada por último.
                std::thread::sleep(std::time::Duration::from_millis(1100));
                promove_como_na_dev3(b, &ac, bia, "nova-2222", &tempo::agora());
            });
            assert!(caixas.iter().all(|b| e_gerente(b, &bia) && e_gerente(b, &antigo) == sai_la), "a pré-condição");
            junta(&caixas[0], &bia, "nova-2222", &antigo);
            if sai_la {
                // A hora da saída só vai até o segundo.
                std::thread::sleep(std::time::Duration::from_millis(1100));
                sai(&caixas[1], &antigo, "voltou-1111", caixa("balcao-3"));
            }
            trocar_contas(&caixas[0], &caixas[1]);
            let linha = |b: &Banco| -> (bool, bool, String) {
                let sql = "SELECT gerente, ativo, senha_hash FROM usuario WHERE id = ?1";
                b.conn.query_row(sql, [&bia], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?))).unwrap()
            };
            assert_eq!(linha(&caixas[0]), linha(&caixas[1]));
            for b in &caixas {
                assert_eq!(e_gerente(b, &bia), !sai_la);
                assert_eq!(abrir(&b.conn, "nova-2222", Quem::SoDoUsuario(&bia)).is_ok(), !sai_la);
                assert!(!crate::usuarios::buscar(&b.conn, &antigo).unwrap().ativo);
                if sai_la {
                    // A senha de caixa que ela escolheu ao sair, a mais recente das duas.
                    assert!(senha_de_caixa_confere(&b.conn, &bia, "balcao-3").unwrap());
                }
            }
            drop(caixas);
            let _ = std::fs::remove_dir_all(&pasta);
        }
    }

    /// A promoção que não teria efeito diz isso, com o que fazer, e não grava nada.
    #[test]
    fn a_promocao_que_nao_vale_nao_responde_que_deu_certo() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let sem_a_saida = guardado::contas(&b.conn, &ac.raiz).unwrap();
        sai_pela_tela(&b, &abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).unwrap(), PedidoDeSaida::DeixarDeSerGerente);
        let recusada = |b: &Banco, ac: &AcaoDeGerente, estado: &EstadoDasContas, id: &str, texto: &str| {
            let antes = (contas_guardadas(b), crate::usuarios::buscar(&b.conn, id).unwrap());
            let r = criar(&b.conn, ac, estado, id, "nova-2222", 0, false, NENHUM).err().unwrap();
            assert_eq!((r.nome_do_campo(), r.to_string().as_str()), (Some("gerente"), texto));
            let depois = (contas_guardadas(b), crate::usuarios::buscar(&b.conn, id).unwrap());
            assert_eq!(format!("{antes:?}"), format!("{depois:?}"), "nada mudou");
        };
        // A promoção preparada com um retrato de antes da saída não a conhece, e ela a alcança.
        recusada(&b, &ac, &sem_a_saida, &bia, TEXTO_PROMOCAO_NAO_VALEU);

        // Tantas retiradas que a lista não cabe no registro da promoção. Antes disso, cabem todas.
        for (quantas, cabe) in [(40, true), (45, false)] {
            let b = Banco::em_memoria().unwrap();
            let (ana, bia) = ana_e_bia(&b, "2222");
            let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
            let alvo = abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).unwrap().conta;
            let mut ponta = ac.estado.ponta(&ac.conta).unwrap();
            for _ in 0..quantas {
                let corpo = CorpoEvento::RetirarGerencia(super::super::contas::RetirarGerencia {
                    alvo,
                    excluir: false,
                    tentativa: 0,
                    vistas: vec![],
                    juncoes: vec![],
                    manter_senha: false,
                });
                let e = Evento::assinar(&ac.par_conta().unwrap(), ac.conta, ponta, corpo, &tempo::agora());
                guardado::guardar_evento(&b.conn, &e).unwrap();
                ponta = (e.posicao, e.resumo());
            }
            let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
            assert_eq!(estado.saidas_que_alcancam(&bia).len(), quantas);
            guardado::refazer_usuarios(&b.conn, &estado).unwrap();
            if cabe {
                criar(&b.conn, &ac, &estado, &bia, "nova-2222", 0, false, NENHUM).unwrap();
                assert!(e_gerente(&b, &bia));
            } else {
                recusada(&b, &ac, &estado, &bia, TEXTO_SAIDAS_DEMAIS);
            }
        }
    }

    /// 017 (T003; desenho v2, S14): a senha foi conferida, e a saída daquela conta chegou antes de a ação ser gravada: a
    /// autorização não vale mais, nem quando a pessoa já voltou a ser gerente com uma conta nova.
    #[test]
    fn f017_a_autorizacao_da_conta_que_saiu_no_meio_nao_vale() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let conferir = |senha: &str| VerificacaoDoAperto::conferir(&b.conn, senha, Some(&bia)).unwrap();
        let conferida = conferir("2222");
        assert!(conferida.atual(&b.conn).unwrap().is_some(), "a pré-condição: valia");
        sai(&b, &bia, "2222", Some(crate::usuarios::argon2_hash_para_teste("balcao-1")));
        assert!(conferida.atual(&b.conn).is_err(), "não é mais gerente");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        criar_conta(&b.conn, &ac, &bia, "nova-2222").unwrap();
        assert!(conferida.atual(&b.conn).is_err(), "a autorização era da conta que saiu");
        assert!(conferir("nova-2222").atual(&b.conn).unwrap().is_some(), "a conta nova autoriza");
    }

    /// 017 (T003; desenho v2 §1.3.2): o que a tela pergunta sobre a senha e as permissões de uma pessoa também só olha as
    /// contas que não saíram: a de quem deixou de ser gerente não conta, nem quando a pessoa volta a ser gerente.
    #[test]
    fn senha_unica_troca_do_gerente_com_relogio_que_voltou() {
        let b = Banco::em_memoria().unwrap();
        let (_, bia) = ana_e_bia(&b, "2222");
        let a = abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).unwrap();
        let c = a.estado.conta(&a.conta).unwrap();
        let cad = loja::fechar(&a.pacote, "antes-2222", Finalidade::Senha, &a.raiz.loja_id, &c.chave).unwrap();
        let corpo = CorpoEvento::Cadeados(Cadeados::novo(vec![(Finalidade::Senha, cad)]).unwrap());
        let e = Evento::assinar(
            &a.pacote.par_conta().unwrap(),
            a.conta,
            a.estado.ponta(&a.conta).unwrap(),
            corpo,
            "2040-01-01T01:00:00Z",
        );
        assert!(guardado::guardar_evento(&b.conn, &e).unwrap());
        let a = abrir(&b.conn, "antes-2222", Quem::SoDoUsuario(&bia)).unwrap();
        trocar_senha(&b.conn, &a, "depois-1234").unwrap();
        assert!(abrir(&b.conn, "depois-1234", Quem::SoDoUsuario(&bia)).is_ok());
        assert!(abrir(&b.conn, "antes-2222", Quem::SoDoUsuario(&bia)).is_err());
    }

    #[test]
    fn f017_as_perguntas_da_tela_nao_olham_a_conta_que_saiu() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let versao = |conta: &Resumo| -> String {
            let e = estado_em_memoria(&b.conn).unwrap().unwrap();
            super::super::hex(&e.conta(conta).unwrap().cadeados.as_ref().unwrap().1)
        };
        let ac = abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).unwrap();
        let antiga = ac.conta;
        // Uma troca de senha feita aqui que não valeu, e a conta lembrada do último login.
        let (senha, _, perdeu) = trocas_empatadas(&b.conn, &ac, ["senha-um-1", "senha-dois-2"]);
        anotar_minha_troca(&b.conn, &antiga, &perdeu);
        let lembrar = |conta: &Resumo| {
            crate::config::gravar(&b.conn, &format!("{CHAVE_LEMBRADA_NO_LOGIN}{bia}"), &super::super::hex(conta))
                .unwrap()
        };
        lembrar(&antiga);
        assert_eq!(versoes_da_senha(&b.conn, &bia).unwrap(), Some(vec![versao(&antiga)]));
        assert!(gerentes_que_a_sessao_pode_criar(&b.conn, &bia).unwrap().is_some());
        assert!(senha_nova_nao_valeu_de(&b.conn, &bia).unwrap());

        sai(&b, &bia, senha, Some(crate::usuarios::argon2_hash_para_teste("balcao-1")));
        assert_eq!(versoes_da_senha(&b.conn, &bia).unwrap(), None, "a senha dela é a de operador");
        assert_eq!(gerentes_que_a_sessao_pode_criar(&b.conn, &bia).unwrap(), None, "não cria mais gerentes");
        assert!(!senha_nova_nao_valeu_de(&b.conn, &bia).unwrap(), "o aviso é da conta que saiu");

        // De novo gerente: só a conta nova responde, mesmo com a antiga lembrada.
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let da_ana = ac.conta;
        let nova = criar_conta(&b.conn, &ac, &bia, "nova-2222").unwrap();
        assert_eq!(versoes_da_senha(&b.conn, &bia).unwrap(), Some(vec![versao(&nova)]), "só a senha da conta nova");
        assert!(!senha_nova_nao_valeu_de(&b.conn, &bia).unwrap());
        let ac = abrir(&b.conn, "nova-2222", Quem::SoDoUsuario(&bia)).unwrap();
        passar_vagas(&b.conn, &ac, da_ana, 1).unwrap();
        let estado = estado_em_memoria(&b.conn).unwrap().unwrap();
        let (saldo, mudancas) = (estado.saldo_da_ponta(&nova).unwrap(), estado.mudancas_restantes(&nova).unwrap());
        assert_ne!(Some(saldo), estado.saldo_da_ponta(&antiga), "a pré-condição: as duas têm saldos diferentes");
        let esperado = Some(pode_criar(saldo, mudancas, estado.contas.len()));
        assert_eq!(
            gerentes_que_a_sessao_pode_criar(&b.conn, &bia).unwrap(),
            esperado,
            "a conta nova, e não a lembrada"
        );
    }

    /// 017 (v2.1, N-2, passo 2): a promoção (comum, de quem passa a cuidar da loja ou de novo) deixa o marcador na versão da
    /// linha que vale no log, uma vez só. Assim, quem deixa de ser gerente entra com a senha de operador que escolheu ao
    /// sair, e não com a de antes da promoção.
    #[test]
    fn f017_a_senha_de_operador_de_antes_da_promocao_nao_volta() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let versoes = |id: &str| -> Vec<String> {
            let sql = "SELECT json_extract(dados, '$.senha_hash') FROM alteracao
                        WHERE tabela = 'usuario' AND chave = json_array(?1) ORDER BY ordem DESC, id DESC";
            b.conn.prepare(sql).unwrap().query_map([id], |l| l.get(0)).unwrap().map(Result::unwrap).collect()
        };
        let senha = |id: &str| -> String {
            b.conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [id], |l| l.get(0)).unwrap()
        };
        let marcador = crate::usuarios::MARCADOR_DE_GERENTE;
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        for (nome, sucessor) in [("Bia", false), ("Caio", true)] {
            let id = crate::usuarios::criar(&b.conn, &b.dispositivo, nome, "velha-1111", true).unwrap().id;
            let velha = senha(&id);
            assert!(velha.starts_with("$argon2id$"));
            let criar = if sucessor { criar_sucessor } else { criar_conta };
            criar(&b.conn, &ac, &id, "gerente-2222").unwrap();
            assert_eq!(versoes(&id), [marcador, velha.as_str()], "{nome}: uma versão nova, com o marcador");
            let escolhida = crate::usuarios::argon2_hash_para_teste("balcao-1");
            sai(&b, &id, "gerente-2222", Some(escolhida.clone()));
            assert_eq!(senha(&id), escolhida, "{nome}: a senha que escolheu ao sair");
            // De novo (a Ana só tem permissões até escolher quem cuida da loja, que leva todas).
            if !sucessor {
                criar_conta(&b.conn, &ac, &id, "gerente-3333").unwrap();
                assert_eq!(senha(&id), marcador, "{nome}: gerente de novo");
                assert_eq!(versoes(&id), [marcador, marcador, velha.as_str()], "{nome}: outra versão, com o marcador");
            }
        }
    }

    /// Quantas saídas o registro tem.
    fn saidas(b: &Banco) -> usize {
        let (_, eventos, _) = guardado::criacoes_e_eventos(&b.conn).unwrap();
        eventos
            .iter()
            .filter(|e| matches!(e.corpo, CorpoEvento::DeixarDeSerGerente(_) | CorpoEvento::SairDaLoja(_)))
            .count()
    }

    fn contas_guardadas(b: &Banco) -> usize {
        guardado::criacoes_e_eventos(&b.conn).unwrap().0.len()
    }

    /// Uma saída inteira, como a janela pede: confere e grava.
    fn sai_pela_tela(b: &Banco, ac: &AcaoDeGerente, pedido: PedidoDeSaida) -> SaidaFeita {
        let conferida = conferir_saida(&b.conn, ac, pedido, None).unwrap();
        concluir_saida(&b.conn, ac, &conferida).unwrap().expect("nada mudou no meio")
    }

    /// 017 (T004; S1): a saída é só do próprio gerente, com a senha dele: nem um gerente tira outro, nem quem digita a senha
    /// de outro na tela sai por ele. E as senhas nunca são conferidas com o banco travado.
    #[test]
    fn f017_a_saida_e_so_do_proprio_gerente() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let caio = crate::usuarios::criar(&b.conn, &b.dispositivo, "Caio", "caixa-1111", true).unwrap().id;
        for quem in [Quem::DaTela(&caio), Quem::Gerente(&bia), Quem::QualquerGerente { lembrado: None }] {
            let ac = abrir(&b.conn, "2222", quem).unwrap();
            let r = conferir_saida(&b.conn, &ac, PedidoDeSaida::SairDaLoja, None).err().unwrap();
            assert_eq!(r.to_string(), TEXTO_SAIDA_SO_DO_TITULAR, "{quem:?}");
        }
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        b.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        assert!(conferir_saida(&b.conn, &ac, PedidoDeSaida::SairDaLoja, None).is_err(), "com o banco travado");
        b.conn.execute_batch("ROLLBACK").unwrap();
        assert_eq!(saidas(&b), 0);
    }

    /// 017 (T004; doc 23 §4.4): a saída cita as contas que este computador já vê fora, e só elas.
    #[test]
    fn f017_a_saida_cita_quem_ja_saiu() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let caio = crate::usuarios::criar(&b.conn, &b.dispositivo, "Caio", "caixa-1111", true).unwrap().id;
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        criar_conta(&b.conn, &ac, &caio, "3333-gerente").unwrap();
        let da_bia = abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).unwrap();
        sai_pela_tela(&b, &da_bia, PedidoDeSaida::SairDaLoja);
        let do_caio = abrir(&b.conn, "3333-gerente", Quem::SoDoUsuario(&caio)).unwrap();
        sai_pela_tela(&b, &do_caio, PedidoDeSaida::DeixarDeSerGerente);
        let (_, eventos, _) = guardado::criacoes_e_eventos(&b.conn).unwrap();
        let vistas = |conta: &Resumo| {
            let da_conta = eventos.iter().filter(|e| e.conta == *conta);
            let mut v = da_conta.filter_map(|e| match &e.corpo {
                CorpoEvento::DeixarDeSerGerente(d) => Some(d.vistas.clone()),
                CorpoEvento::SairDaLoja(d) => Some(d.vistas.clone()),
                _ => None,
            });
            (v.next().unwrap(), v.next())
        };
        assert_eq!(vistas(&da_bia.conta), (vec![], None));
        assert_eq!(vistas(&do_caio.conta), (vec![super::super::contas::id_curto(&da_bia.conta)], None));
    }

    /// 017 (T004; R10g; desenho v2.2, A14): a saída não gasta uma mudança da conta: quem não pode mudar mais nada (nem deixar
    /// permissões) ainda sai.
    #[test]
    fn f017_quem_gastou_as_mudancas_ainda_sai() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let da_bia = abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).unwrap().conta;
        let previa = |b: &Banco| previa_da_saida(&b.conn, &ac.conta).unwrap().unwrap();
        assert!(previa(&b).permissoes_para_deixar > 0);
        assert_eq!(previa(&b).gerentes, [(da_bia, "Bia".to_string())]);
        while passar_vagas(&b.conn, &ac, da_bia, 1).is_ok() {}
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        assert_eq!(estado.mudancas_restantes(&ac.conta), Some(0), "a pré-condição");
        assert!(estado.saldo_da_ponta(&ac.conta).unwrap() > 0);
        assert_eq!(previa(&b).permissoes_para_deixar, 0, "não dá mais para deixar");
        let feita = sai_pela_tela(&b, &ac, PedidoDeSaida::DeixarDeSerGerente);
        assert_eq!(feita, SaidaFeita { outra_conta: false, quem_cuida: None });
        assert_eq!(previa_da_saida(&b.conn, &ac.conta).unwrap(), None, "não é mais gerente");
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        assert_eq!(estado.saida_esperando(&ac.conta), None, "a saída que já vale não espera mais nada");
    }

    /// 017 (T004; desenho v2.1, N-14): o que foi conferido fora da transação mudou antes de gravar: nada é gravado, e quem
    /// chama confere de novo. A saída pedida duas vezes ao mesmo tempo vira uma só.
    #[test]
    fn f017_a_saida_conferida_antes_de_uma_mudanca_nao_e_gravada() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let caio = crate::usuarios::criar(&b.conn, &b.dispositivo, "Caio", "caixa-1111", true).unwrap().id;
        let cuida = QuemCuida { usuario_id: &caio, senha_de_operador: "caixa-1111", senha_de_gerente: "martelo-9090" };
        let da_bia = abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).unwrap();
        let conferir =
            |ac: &AcaoDeGerente| conferir_saida(&b.conn, ac, PedidoDeSaida::SairDaLoja, Some(cuida)).unwrap();
        let antes = (saidas(&b), contas_guardadas(&b));
        // A senha de gerente de quem sai mudou no meio.
        let conferida = conferir(&da_bia);
        trocar_senha(&b.conn, &da_bia, "nova-2222").unwrap();
        assert_eq!(concluir_saida(&b.conn, &da_bia, &conferida).unwrap(), None);
        // A senha de operador de quem cuida mudou; depois, a pessoa foi desativada.
        let da_bia = abrir(&b.conn, "nova-2222", Quem::SoDoUsuario(&bia)).unwrap();
        let conferida = conferir(&da_bia);
        crate::usuarios::alterar(&b.conn, &caio, "Caio", true, Some("outra-1111")).unwrap();
        assert_eq!(concluir_saida(&b.conn, &da_bia, &conferida).unwrap(), None);
        crate::usuarios::alterar(&b.conn, &caio, "Caio", true, Some("caixa-1111")).unwrap();
        let conferida = conferir(&da_bia);
        crate::usuarios::alterar(&b.conn, &caio, "Caio", false, None).unwrap();
        assert_eq!(concluir_saida(&b.conn, &da_bia, &conferida).unwrap_err().to_string(), TEXTO_QUEM_CUIDA_INATIVO);
        assert_eq!((saidas(&b), contas_guardadas(&b)), antes, "nada foi gravado");
        // Duas vezes a mesma saída: a segunda já não encontra a conta.
        let conferida = conferir_saida(&b.conn, &da_bia, PedidoDeSaida::SairDaLoja, None).unwrap();
        assert!(concluir_saida(&b.conn, &da_bia, &conferida).unwrap().is_some());
        assert_eq!(concluir_saida(&b.conn, &da_bia, &conferida).unwrap(), None);
        assert_eq!(saidas(&b), 1);
        assert!(abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).is_ok(), "quem ficou age");
    }

    /// 017 (T005; S14): a saída que chega enquanto a senha é conferida: o login não termina, e a pessoa tenta de novo.
    #[test]
    fn f017_a_saida_que_chega_no_meio_do_login() {
        let b = Banco::em_memoria().unwrap();
        let (_, bia) = ana_e_bia(&b, "2222");
        let Login::Abriu { conta, raiz, evento, .. } = conferir_login(&b.conn, &bia, "2222").unwrap() else {
            panic!("a pré-condição: a senha abre");
        };
        concluir_login(&b.conn, &bia, &conta, &raiz, &evento).unwrap();
        sai(&b, &bia, "2222", None);
        let r = concluir_login(&b.conn, &bia, &conta, &raiz, &evento).unwrap_err();
        assert_eq!(r.nome_do_campo(), Some("senha"));
        assert!(matches!(conferir_login(&b.conn, &bia, "2222").unwrap(), Login::SaiuDaLoja));
    }

    /// 017 (T004; desenho v2 §1.3.1): quem saiu da loja não vira gerente pelo cadastro antigo, por nenhum dos dois caminhos.
    #[test]
    fn f017_quem_saiu_da_loja_volta_com_um_cadastro_novo() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        sai(&b, &bia, "2222", None);
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let antes = contas_guardadas(&b);
        for criar in [criar_conta, criar_sucessor] {
            let r = criar(&b.conn, &ac, &bia, "nova-2222").unwrap_err();
            assert_eq!((r.nome_do_campo(), r.to_string().as_str()), (Some("gerente"), TEXTO_PESSOA_SAIU_DA_LOJA));
        }
        assert_eq!(contas_guardadas(&b), antes);
    }

    /// Duas promoções do mesmo cadastro não mantêm uma senha reserva depois da saída.
    #[test]
    fn f017_quem_tem_duas_contas_sai_uma_vez() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        criar(&b.conn, &ac, &estado, &bia, "segunda-3333", 0, false, NENHUM).unwrap();
        assert!(abrir(&b.conn, "2222", Quem::SoDoUsuario(&bia)).is_err());
        let uma = abrir(&b.conn, "segunda-3333", Quem::SoDoUsuario(&bia)).unwrap();
        assert!(!previa_da_saida(&b.conn, &uma.conta).unwrap().unwrap().outra_conta);
        let deixar = PedidoDeSaida::DeixarDeSerGerente;
        let versoes = || -> i64 {
            let sql = "SELECT COUNT(*) FROM alteracao WHERE tabela = 'usuario' AND chave = json_array(?1)";
            b.conn.query_row(sql, [&bia], |l| l.get(0)).unwrap()
        };
        let antes = versoes();
        assert!(!sai_pela_tela(&b, &uma, deixar).outra_conta);
        assert_eq!(versoes(), antes + 1);
        for antiga in ["2222", "segunda-3333"] {
            assert!(abrir(&b.conn, antiga, Quem::SoDoUsuario(&bia)).is_err());
        }
        assert!(matches!(conferir_login(&b.conn, &bia, "segunda-3333").unwrap(), Login::CaixaPorRetirada { .. }));
        assert!(!senha_de_caixa_confere(&b.conn, &bia, "2222").unwrap());
    }

    /// 017 (A7 e A8): a saída da única gerente espera: ela continua entrando e agindo, e a linha dela não muda.
    #[test]
    fn f017_a_unica_gerente_que_sai_continua_gerente() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        sai(&b, &bia, "2222", None);
        sai(&b, &ana, "1234", None);
        let linha: (bool, bool, String) = b
            .conn
            .query_row("SELECT gerente, ativo, senha_hash FROM usuario WHERE id = ?1", [&ana], |l| {
                Ok((l.get(0)?, l.get(1)?, l.get(2)?))
            })
            .unwrap();
        let estado = estado_em_memoria(&b.conn).unwrap().unwrap();
        // As duas saíram sem se ver: a de menor resumo espera, e é ela que continua.
        let (fica, saiu) = if estado.contas_ativas_na_linha(&ana) == 1 { (&ana, &bia) } else { (&bia, &ana) };
        assert_eq!((estado.contas_ativas_na_linha(fica), estado.contas_ativas_na_linha(saiu)), (1, 0));
        assert_eq!(linha.0, fica == &ana);
        let senha = |quem: &String| if quem == &ana { "1234" } else { "2222" };
        assert!(abrir(&b.conn, senha(fica), Quem::SoDoUsuario(fica)).is_ok(), "quem ficou age");
        assert!(abrir(&b.conn, senha(saiu), Quem::SoDoUsuario(saiu)).is_err(), "quem saiu, não");
        assert!(!crate::servico::avisos::loja_sem_gerente(&b.conn).unwrap());
    }

    /// Um gerente só da tabela `usuario` (a linha forjada, ou que chegou pela troca sem a conta).
    fn gerente_sem_conta(b: &Banco, nome: &str, senha: &str) -> String {
        let id = crate::usuarios::criar(&b.conn, &b.dispositivo, nome, senha, true).unwrap().id;
        crate::usuarios::definir_gerente(&b.conn, &id, true).unwrap();
        id
    }

    /// 010 (T019; §10.6, item 1): numa loja da Beta, o aperto é pelo cadeado. Um gerente sem conta (a linha `usuario`
    /// com `gerente = 1` e a senha, que o caminho antigo aceitava) não libera; a Ana, com a conta, libera, e o aperto
    /// devolve a conta que abriu.
    #[test]
    fn t019_o_aperto_abre_o_cadeado() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        gerente_sem_conta(&b, "Forjado", "9999");
        // T017: o `usuarios::conferir_gerente` saiu; a mesma conferência pelo `senha_hash` (a do caminho antigo).
        assert!(
            crate::usuarios::conferir_gerente_com_hash(&b.conn, "9999").unwrap().is_some(),
            "o caminho antigo aceitaria"
        );
        assert!(aperto(&b.conn, "9999").unwrap().is_none(), "sem conta, não libera");
        // A senha longa demais nem é derivada.
        derivacoes::tirar();
        assert!(aperto(&b.conn, &"x".repeat(crate::senhas::MAXIMO + 1)).unwrap().is_none());
        assert!(derivacoes::tirar().is_empty(), "nenhuma derivação");
        let ap = aperto(&b.conn, "1234").unwrap().expect("a Ana libera");
        assert_eq!(ap.usuario.id, ana);
        let estado = guardado::contas(&b.conn, &guardado::raiz(&b.conn).unwrap().unwrap()).unwrap();
        assert_eq!(ap.conta, estado.contas_do_usuario(&ana).next().map(|c| c.id), "a conta da Ana");
    }

    /// 010 (T019): a loja que os testes montam para os roteiros de tela. Com a derivação leve, o cadeado da senha não
    /// abre pelos parâmetros do programa (o aperto recusava a senha certa na tela); depois do
    /// `cadeado_para_o_programa`, abre, e o código de recuperação continua o mesmo.
    #[test]
    fn t019_o_cadeado_da_loja_dos_roteiros_abre_no_programa() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let raiz = guardado::raiz(&b.conn).unwrap().unwrap();
        let cadeados = |b: &Banco| {
            let estado = guardado::contas(&b.conn, &raiz).unwrap();
            let c = estado.contas_do_usuario(&ana).next().unwrap();
            (c.chave, c.cadeados.clone().unwrap().2)
        };
        let (chave, antes) = cadeados(&b);
        let senha = antes.de(Finalidade::Senha).unwrap();
        assert!(loja::abrir_no_programa(senha, "1234", Finalidade::Senha, &raiz, &chave).is_err(), "a leve não abre");
        crate::sync::para_testes_beta::cadeado_para_o_programa(&b.conn, &ana, "1234").unwrap();
        let (_, depois) = cadeados(&b);
        let senha = depois.de(Finalidade::Senha).unwrap();
        assert!(loja::abrir_no_programa(senha, "1234", Finalidade::Senha, &raiz, &chave).is_ok(), "abre no programa");
        assert_eq!(depois.de(Finalidade::Codigo), antes.de(Finalidade::Codigo), "o código fica");
    }

    /// 010 (T009b P2): o apoio do roteiro que restaura pelo código. Depois dele, a senha e o código (o mesmo de antes,
    /// também como a pessoa o digita) abrem pelos parâmetros do programa; sem ele, o código não abria.
    #[test]
    fn t009b_o_codigo_da_loja_dos_roteiros_abre_no_programa() {
        let b = Banco::em_memoria().unwrap();
        let (ana, codigo) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let raiz = guardado::raiz(&b.conn).unwrap().unwrap();
        let cadeados = |b: &Banco| {
            let estado = guardado::contas(&b.conn, &raiz).unwrap();
            let c = estado.contas_do_usuario(&ana).next().unwrap();
            (c.chave, c.cadeados.clone().unwrap().2)
        };
        let (chave, antes) = cadeados(&b);
        let c = antes.de(Finalidade::Codigo).unwrap();
        assert!(loja::abrir_no_programa(c, &codigo, Finalidade::Codigo, &raiz, &chave).is_err(), "a leve não abre");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let tx = b.conn.unchecked_transaction().unwrap();
        trocar_senha_e_codigo_para_o_programa(&tx, &ac, "1234", &codigo).unwrap();
        tx.commit().unwrap();
        let (_, depois) = cadeados(&b);
        let senha = depois.de(Finalidade::Senha).unwrap();
        assert!(loja::abrir_no_programa(senha, "1234", Finalidade::Senha, &raiz, &chave).is_ok(), "a senha abre");
        let c = depois.de(Finalidade::Codigo).unwrap();
        let digitado = loja::formatar_codigo(&codigo).to_lowercase();
        assert!(loja::abrir_no_programa(c, &digitado, Finalidade::Codigo, &raiz, &chave).is_ok(), "o código abre");
    }

    /// 010 (T019; §10.6, item 2): o lembrado vem primeiro. Com o lembrado no último da ordem do id, a senha dele abre
    /// na primeira derivação; e quem abre passa a ser o lembrado.
    #[test]
    fn t019_o_aperto_tenta_o_lembrado_primeiro() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "2222");
        let (primeiro, ultimo) = if ana < bia { (&ana, &bia) } else { (&bia, &ana) };
        let senha = |u: &String| if *u == ana { "1234" } else { "2222" };
        derivacoes::tirar();
        assert_eq!(aperto(&b.conn, senha(ultimo)).unwrap().unwrap().usuario.id, *ultimo);
        assert_eq!(derivacoes::tirar().len(), 2, "sem o lembrado, o último do id é a segunda derivação");
        assert_eq!(
            crate::config::ler(&b.conn, CHAVE_LEMBRADO).unwrap().as_ref(),
            Some(ultimo),
            "passou a ser o lembrado"
        );
        assert_eq!(aperto(&b.conn, senha(ultimo)).unwrap().unwrap().usuario.id, *ultimo);
        assert_eq!(derivacoes::tirar().len(), 1, "com o lembrado, a primeira derivação");
        // O outro abre (na segunda) e passa a ser o lembrado.
        assert_eq!(aperto(&b.conn, senha(primeiro)).unwrap().unwrap().usuario.id, *primeiro);
        assert_eq!(derivacoes::tirar().len(), 2);
        assert_eq!(crate::config::ler(&b.conn, CHAVE_LEMBRADO).unwrap().as_ref(), Some(primeiro));
        // Um lembrado que não é mais gerente ativo é ignorado.
        crate::config::gravar(&b.conn, CHAVE_LEMBRADO, "nao-existe").unwrap();
        assert_eq!(aperto(&b.conn, senha(primeiro)).unwrap().unwrap().usuario.id, *primeiro);
        assert_eq!(derivacoes::tirar().len(), 1);
        // A mutação J1b: o lembrado que deixou de ser gerente (a conta e o cadeado continuam no registro) não abre,
        // nem sendo o lembrado.
        // Desde a T018 o cadastro recusa rebaixar quem tem o marcador: a linha perde o papel direto (como na saída).
        b.conn.execute("UPDATE usuario SET gerente = 0 WHERE id = ?1", [&bia]).unwrap();
        crate::config::gravar(&b.conn, CHAVE_LEMBRADO, &bia).unwrap();
        assert!(aperto(&b.conn, "2222").unwrap().is_none(), "quem deixou de ser gerente não libera");
    }

    #[test]
    fn t019_teto_conta_as_derivacoes_de_uma_mesma_linha() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let bia = gerente_sem_conta(&b, "Bia", "2222");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let mut contas = Vec::new();
        for n in 0..7 {
            let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
            contas.push(criar(&b.conn, &ac, &estado, &bia, &format!("senha-{n}"), 0, false, NENHUM).unwrap());
        }
        derivacoes::tirar();
        assert!(aperto(&b.conn, "senha-incorreta").unwrap().is_none());
        assert_eq!(derivacoes::tirar().len(), 2);
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        criar(&b.conn, &ac, &estado, &bia, "outra-senha", 0, false, NENHUM).unwrap();
        assert!(aperto(&b.conn, "senha-incorreta").unwrap().is_none());
        assert_eq!(derivacoes::tirar().len(), 2);
        assert_eq!(aperto(&b.conn, "1234").unwrap().unwrap().usuario.id, ana);
        assert!(derivacoes::tirar().len() <= 2, "a Ana está na primeira rodada");
        assert_eq!(conferir_gerente(&b.conn, "outra-senha", Quem::Gerente(&bia)).unwrap().0, bia);
        assert_eq!(derivacoes::tirar().len(), 1);
        let alvo = Quem::ContaGerente { usuario: &bia, conta: contas[6] };
        assert!(conferir_gerente(&b.conn, "senha-6", alvo).is_err());
        assert!(derivacoes::tirar().is_empty());
        let de_outra = Quem::ContaGerente { usuario: &ana, conta: contas[6] };
        assert!(conferir_gerente(&b.conn, "senha-6", de_outra).is_err());
        assert!(derivacoes::tirar().is_empty());
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        criar(&b.conn, &ac, &estado, &bia, "mais-uma", 0, false, NENHUM).unwrap();
        assert!(conferir_gerente(&b.conn, "senha-incorreta", Quem::Gerente(&bia)).is_err());
        assert_eq!(derivacoes::tirar().len(), 1);
        assert!(conferir_gerente(&b.conn, "senha-incorreta", Quem::DaTela(&bia)).is_err());
        assert_eq!(derivacoes::tirar().len(), 1);
    }

    /// Nove contas de três pessoas ainda exigem só três conferências.
    #[test]
    fn t019_uma_conferencia_por_pessoa() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let bia = gerente_sem_conta(&b, "Bia", "2222");
        let cris = gerente_sem_conta(&b, "Cris", "3333");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        for n in 0..4 {
            for quem in [&bia, &cris] {
                let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
                criar(&b.conn, &ac, &estado, quem, &format!("senha-{quem}-{n}"), 0, false, NENHUM).unwrap();
            }
        }
        derivacoes::tirar();
        assert!(aperto(&b.conn, "senha-incorreta").unwrap().is_none());
        assert_eq!(derivacoes::tirar().len(), 3);
        assert_eq!(aperto(&b.conn, "1234").unwrap().unwrap().usuario.id, ana);
    }

    #[test]
    fn t017_o_login_so_tenta_a_senha_atual_mesmo_com_outra_lembrada() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let bia = gerente_sem_conta(&b, "Bia", "2222");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let mut contas = Vec::new();
        for n in 0..6 {
            let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
            let senha = format!("senha-da-bia-{n}");
            contas.push((criar(&b.conn, &ac, &estado, &bia, &senha, 0, false, NENHUM).unwrap(), senha));
        }
        crate::config::gravar(&b.conn, &format!("{CHAVE_LEMBRADA_NO_LOGIN}{bia}"), &super::super::hex(&contas[0].0))
            .unwrap();
        derivacoes::tirar();
        for (_, senha) in &contas[..5] {
            assert_eq!(conferir_login(&b.conn, &bia, senha).unwrap(), Login::Errada { contas_demais: false });
            assert_eq!(derivacoes::tirar().len(), 1);
        }
        assert!(
            matches!(conferir_login(&b.conn, &bia, &contas[5].1).unwrap(), Login::Abriu { conta, .. } if conta == contas[5].0)
        );
        assert_eq!(derivacoes::tirar().len(), 1);
    }

    /// 010 (T017; §7.2): a conta que abriu fica lembrada (só no `concluir_login`, sob a trava), e o login nunca deriva
    /// dentro de uma transação.
    #[test]
    fn t017_o_login_lembra_a_conta_e_nao_deriva_em_transacao() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let Login::Abriu { conta, raiz, evento, contas_demais } = conferir_login(&b.conn, &ana, "1234").unwrap() else {
            panic!("a Ana abre")
        };
        assert!(!contas_demais);
        let chave = format!("{CHAVE_LEMBRADA_NO_LOGIN}{ana}");
        assert_eq!(crate::config::ler(&b.conn, &chave).unwrap(), None, "conferir não grava nada");
        concluir_login(&b.conn, &ana, &conta, &raiz, &evento).unwrap();
        assert_eq!(crate::config::ler(&b.conn, &chave).unwrap(), Some(super::super::hex(&conta)));
        assert!(concluir_login(&b.conn, &ana, &conta, &raiz, &[7; 32]).is_err(), "outro conjunto de cadeados: mudou");
        b.conn.execute_batch("BEGIN").unwrap();
        assert!(matches!(conferir_login(&b.conn, &ana, "1234"), Err(Erro::Interno(_))));
        b.conn.execute_batch("ROLLBACK").unwrap();
    }

    /// 010 (T017; desenho A §7.5, item 12; B-7, DA1 d): um banco montado pelo caminho da B (o resumo do gerente na
    /// `usuario`, sem o marcador) abre na A: o gerente entra pelo cadeado, e o login não usa o resumo da linha (a linha
    /// tem conta). Desde a T018, a ação local (a troca) roda o passo único, que põe o marcador no lugar do resumo.
    #[test]
    fn t017_o_banco_da_b_abre_na_a() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let resumo: String =
            b.conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [&ana], |l| l.get(0)).unwrap();
        assert!(resumo.starts_with("$argon2"), "a linha da B tem o resumo");
        assert!(matches!(conferir_login(&b.conn, &ana, "1234").unwrap(), Login::Abriu { .. }), "pelo cadeado");
        // O cadeado muda (como numa troca feita em outro computador); o resumo da linha fica o da B.
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        trocar_senha(&b.conn, &ac, "nova-da-a").unwrap();
        drop(ac);
        let linha: String =
            b.conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [&ana], |l| l.get(0)).unwrap();
        assert_eq!(linha, crate::usuarios::MARCADOR_DE_GERENTE, "T018: o passo único da ação trocou o resumo");
        assert!(matches!(conferir_login(&b.conn, &ana, "1234").unwrap(), Login::Errada { .. }), "o resumo não entra");
        assert!(matches!(conferir_login(&b.conn, &ana, "nova-da-a").unwrap(), Login::Abriu { .. }));
    }

    /// 010 (T017; desenho A §7.5, item 3): os furos da B. Com duas trocas da mesma conta (dois computadores, o mesmo
    /// lugar na corrente), o login e a ação de gerente (que o convite e o aperto usam) aceitam a mesma senha, a que vale,
    /// e recusam a mesma, a que perdeu: o login e o cadeado são a mesma coisa.
    #[test]
    fn t017_os_furos_da_b() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        let ponta = estado.ponta(&ac.conta).unwrap();
        let chave_da_conta = estado.conta(&ac.conta).unwrap().chave;
        let troca = |senha: &'static str| {
            let cad = loja::fechar(&ac.pacote, senha, Finalidade::Senha, &ac.raiz.loja_id, &chave_da_conta).unwrap();
            let cadeados = Cadeados::novo(vec![(Finalidade::Senha, cad)]).unwrap();
            let corpo = CorpoEvento::Cadeados(cadeados);
            (Evento::assinar(&ac.pacote.par_conta().unwrap(), ac.conta, ponta, corpo, &tempo::agora()), senha)
        };
        let (um, dois) = (troca("senha-do-caixa-1"), troca("senha-do-caixa-2"));
        assert!(guardado::guardar_evento(&b.conn, &um.0).unwrap());
        assert!(guardado::guardar_evento(&b.conn, &dois.0).unwrap());
        drop(ac);
        let (vale, perdeu) = if um.0.resumo() < dois.0.resumo() { (um.1, dois.1) } else { (dois.1, um.1) };
        assert!(matches!(conferir_login(&b.conn, &ana, vale).unwrap(), Login::Abriu { .. }));
        assert!(abrir(&b.conn, vale, Quem::SoDoUsuario(&ana)).is_ok());
        assert!(matches!(conferir_login(&b.conn, &ana, perdeu).unwrap(), Login::Errada { .. }));
        assert!(abrir(&b.conn, perdeu, Quem::SoDoUsuario(&ana)).is_err());
        assert!(matches!(conferir_login(&b.conn, &ana, "1234").unwrap(), Login::Errada { .. }), "nem a de antes");
    }

    /// 010 (T018; desenho A §8.5, teste 10; doc 23 §5): um evento assinado pela chave da loja na corrente de uma conta
    /// (aqui, cadeados novos com outra senha) não muda a conta: a viagem o recusa e, guardado por fora, o estado o
    /// ignora. A senha da Ana continua a de antes.
    #[test]
    fn t018_a_chave_da_loja_nao_muda_conta_existente() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        let ponta = estado.ponta(&ac.conta).unwrap();
        let chave_da_conta = estado.conta(&ac.conta).unwrap().chave;
        let cad =
            loja::fechar(&ac.pacote, "senha-da-loja", Finalidade::Senha, &ac.raiz.loja_id, &chave_da_conta).unwrap();
        let corpo = CorpoEvento::Cadeados(Cadeados::novo(vec![(Finalidade::Senha, cad)]).unwrap());
        let pela_loja = Evento::assinar(&ac.par_loja().unwrap(), ac.conta, ponta, corpo, &tempo::agora());
        let (_, sobrou, _, _) =
            guardado::sem_os_recusados(&b.conn, &ac.raiz, &[], &[pela_loja.clone()], &[], &[]).unwrap();
        assert!(sobrou.is_empty(), "a viagem recusa o evento");
        drop(ac);
        assert!(guardado::guardar_evento(&b.conn, &pela_loja).unwrap(), "gravado por fora (sem conferir)");
        let depois = guardado::contas(&b.conn, &guardado::raiz(&b.conn).unwrap().unwrap()).unwrap();
        assert_eq!(depois.ponta(&estado.contas.keys().next().copied().unwrap()), Some(ponta), "a corrente não andou");
        assert!(matches!(conferir_login(&b.conn, &ana, "1234").unwrap(), Login::Abriu { .. }), "a senha de antes");
        assert!(matches!(conferir_login(&b.conn, &ana, "senha-da-loja").unwrap(), Login::Errada { .. }));
    }

    /// 010 (T017; desenho A §7.5, item 6b; B-22): a criação da conta da Bia chegou e o primeiro conjunto de cadeados
    /// não. O login responde "ainda não chegou" e não cai no `senha_hash`: nem com o marcador, nem com um resumo de
    /// verdade na linha (um banco da B). Depois que os cadeados chegam, a senha entra.
    #[test]
    fn t017_a_conta_sem_cadeados_ainda() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let bia = gerente_da_beta(&b, "Bia", "bia-1234");
        crate::usuarios::definir_gerente(&b.conn, &bia, true).unwrap();
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        // O mesmo que o `criar`, guardando só a criação.
        let novo = ac.pacote.para_conta_nova().unwrap();
        let par_novo = novo.par_conta().unwrap();
        let chave_nova = publica_de(&par_novo);
        let cad = loja::fechar(&novo, "bia-1234", Finalidade::Senha, &ac.raiz.loja_id, &chave_nova).unwrap();
        let cadeados = Cadeados::novo(vec![(Finalidade::Senha, cad)]).unwrap();
        let par_criador = ac.pacote.par_conta().unwrap();
        let criador = Criador { par: &par_criador, conta: ac.conta, ponta: estado.ponta(&ac.conta).unwrap() };
        let agora = tempo::agora();
        let criacao = Criacao::assinar(
            &novo.par_loja().unwrap(),
            &par_novo,
            Some(&criador),
            &ac.raiz.loja_id,
            &bia,
            0,
            false,
            NENHUM,
            cadeados.resumo(),
            &agora,
        );
        assert!(guardado::guardar_criacao(&b.conn, &criacao).unwrap());
        assert_eq!(conferir_login(&b.conn, &bia, "bia-1234").unwrap(), Login::AindaNaoChegou, "com o marcador");
        // Um banco da B: o resumo de verdade na linha, com a mesma senha. Mesmo assim, não entra pelo resumo.
        let resumo = crate::usuarios::argon2_hash_para_teste("bia-1234");
        b.conn.execute("UPDATE usuario SET senha_hash = ?2 WHERE id = ?1", rusqlite::params![bia, resumo]).unwrap();
        assert_eq!(conferir_login(&b.conn, &bia, "bia-1234").unwrap(), Login::AindaNaoChegou, "com um resumo");
        // Uma criação que não é da loja (sem a chave dela) não conta: a linha volta ao caminho de operador.
        let c = Banco::em_memoria().unwrap();
        crate::faixas::para_testes::configurar_da_beta(&c, "Caixa 1", "1234");
        let caio = crate::usuarios::criar(&c.conn, &c.dispositivo, "Caio", "caio-1234", true).unwrap().id;
        let mut de_outra = criacao.clone();
        de_outra.usuario_id = caio.clone();
        guardado::guardar_criacao(&c.conn, &de_outra).unwrap();
        assert_eq!(conferir_login(&c.conn, &caio, "caio-1234").unwrap(), Login::PeloResumo);
        // A criação chegou, mas a corrente de quem criou ainda não (ela cita uma ponta que este banco não tem): o estado
        // ainda não tem a conta; a criação guardada basta para não entrar pelo resumo da linha.
        let dani = gerente_da_beta(&b, "Dani", "dani-1234");
        let resumo_dani = crate::usuarios::argon2_hash_para_teste("dani-1234");
        b.conn
            .execute("UPDATE usuario SET senha_hash = ?2 WHERE id = ?1", rusqlite::params![dani, resumo_dani])
            .unwrap();
        let ponta_que_nao_chegou = (estado.ponta(&ac.conta).unwrap().0 + 5, criacao.id());
        let criador_adiante = Criador { par: &par_criador, conta: ac.conta, ponta: ponta_que_nao_chegou };
        let outra = ac.pacote.para_conta_nova().unwrap();
        let par_outra = outra.par_conta().unwrap();
        let cad_dani = loja::fechar(&outra, "dani-1234", Finalidade::Senha, &ac.raiz.loja_id, &publica_de(&par_outra));
        let cad_dani = Cadeados::novo(vec![(Finalidade::Senha, cad_dani.unwrap())]).unwrap();
        let criacao_dani = Criacao::assinar(
            &outra.par_loja().unwrap(),
            &par_outra,
            Some(&criador_adiante),
            &ac.raiz.loja_id,
            &dani,
            0,
            false,
            NENHUM,
            cad_dani.resumo(),
            &agora,
        );
        assert!(criacao_dani.confere_sem_o_criador(&ac.raiz));
        assert!(guardado::guardar_criacao(&b.conn, &criacao_dani).unwrap());
        let estado_b = guardado::contas(&b.conn, &ac.raiz).unwrap();
        assert_eq!(estado_b.contas_do_usuario(&dani).count(), 0, "a conta ainda não vale");
        assert_eq!(conferir_login(&b.conn, &dani, "dani-1234").unwrap(), Login::AindaNaoChegou, "criador adiante");
        // Os cadeados chegam: a senha entra.
        let id = criacao.id();
        let evento = Evento::assinar(&par_novo, id, (0, id), CorpoEvento::Cadeados(cadeados), &agora);
        assert!(guardado::guardar_evento(&b.conn, &evento).unwrap());
        assert!(matches!(conferir_login(&b.conn, &bia, "bia-1234").unwrap(), Login::Abriu { .. }));
    }

    /// Parecer 111, M-1 (T023): trocas em sequência. Este computador trocou a senha (e5); outro computador trocou de
    /// novo a partir dela (e6), e a e6 chegou. A troca daqui não "perdeu": foi seguida. Nada de "a sua senha nova não
    /// valeu".
    #[test]
    fn t023_troca_em_sequencia_nao_avisa_que_a_senha_nao_valeu() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        trocar_senha(&b.conn, &ac, "senha-cinco").unwrap();
        let e5 =
            crate::config::ler(&b.conn, &chave_minha_troca(&ac.conta)).unwrap().expect("a troca daqui foi anotada");
        let ac2 = abrir(&b.conn, "senha-cinco", Quem::SoDoUsuario(&ana)).unwrap();
        trocar_senha(&b.conn, &ac2, "senha-seis").unwrap();
        let e6 = crate::config::ler(&b.conn, &chave_minha_troca(&ac.conta)).unwrap().unwrap();
        assert_ne!(e5, e6);
        // Como no computador A: ele anotou a e5; a e6 veio do B.
        crate::config::gravar(&b.conn, &chave_minha_troca(&ac.conta), &e5).unwrap();
        assert!(!senha_nova_nao_valeu(&b.conn, &ac.conta).unwrap(), "a troca daqui foi seguida, não perdeu");
        assert!(!senha_nova_nao_valeu_de(&b.conn, &ana).unwrap());
        assert!(matches!(conferir_login(&b.conn, &ana, "senha-seis").unwrap(), Login::Abriu { .. }));
    }

    /// 010 (T017; desenho A §7.5, item 4; B-5): duas trocas da mesma conta na mesma posição (como em dois computadores
    /// ao mesmo tempo). O computador cuja troca perdeu no empate (a de maior resumo) vê o aviso; o outro não. Entrar com
    /// a senha que vale apaga o aviso, e uma troca nova também.
    #[test]
    fn t017_a_senha_nova_que_nao_valeu() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        let ponta = estado.ponta(&ac.conta).unwrap();
        let chave_da_conta = estado.conta(&ac.conta).unwrap().chave;
        let troca = |senha: &str| {
            let cad = loja::fechar(&ac.pacote, senha, Finalidade::Senha, &ac.raiz.loja_id, &chave_da_conta).unwrap();
            let cadeados = Cadeados::novo(vec![(Finalidade::Senha, cad)]).unwrap();
            let e = Evento::assinar(
                &ac.pacote.par_conta().unwrap(),
                ac.conta,
                ponta,
                CorpoEvento::Cadeados(cadeados),
                &tempo::agora(),
            );
            (e, senha.to_string())
        };
        let (um, dois) = (troca("senha-um"), troca("senha-dois"));
        // No empate, vale o de menor resumo.
        let ((perde, senha_perdida), (ganha, senha_que_vale)) =
            if um.0.resumo() < dois.0.resumo() { (dois, um) } else { (um, dois) };
        let anotar = |e: &Evento| {
            crate::config::gravar(&b.conn, &chave_minha_troca(&ac.conta), &super::super::hex(&e.resumo())).unwrap()
        };
        // Este computador gravou a troca que vai perder.
        assert!(guardado::guardar_evento(&b.conn, &perde).unwrap());
        anotar(&perde);
        assert!(!senha_nova_nao_valeu(&b.conn, &ac.conta).unwrap(), "sozinha, ela vale");
        // A outra chega pela troca de dados.
        assert!(guardado::guardar_evento(&b.conn, &ganha).unwrap());
        assert!(senha_nova_nao_valeu(&b.conn, &ac.conta).unwrap(), "perdeu no empate");
        assert!(senha_nova_nao_valeu_de(&b.conn, &ana).unwrap());
        assert!(matches!(conferir_login(&b.conn, &ana, &senha_perdida).unwrap(), Login::Errada { .. }));
        // O outro computador (anotou a que ganhou) não vê o aviso.
        anotar(&ganha);
        assert!(!senha_nova_nao_valeu(&b.conn, &ac.conta).unwrap(), "quem ganhou não vê");
        // Entrar com a senha que vale apaga o aviso.
        anotar(&perde);
        let Login::Abriu { conta, raiz, evento, .. } = conferir_login(&b.conn, &ana, &senha_que_vale).unwrap() else {
            panic!("a senha que vale abre")
        };
        assert_eq!(evento, ganha.resumo());
        concluir_login(&b.conn, &ana, &conta, &raiz, &evento).unwrap();
        assert!(!senha_nova_nao_valeu(&b.conn, &ac.conta).unwrap(), "entrou com a que vale");
        // Uma troca nova também apaga o aviso.
        anotar(&perde);
        assert!(senha_nova_nao_valeu(&b.conn, &ac.conta).unwrap());
        let ac2 = abrir(&b.conn, &senha_que_vale, Quem::SoDoUsuario(&ana)).unwrap();
        trocar_senha(&b.conn, &ac2, "senha-tres").unwrap();
        assert!(!senha_nova_nao_valeu(&b.conn, &ac.conta).unwrap(), "a troca nova regrava a anotação");
        assert!(matches!(conferir_login(&b.conn, &ana, "senha-tres").unwrap(), Login::Abriu { .. }));
    }

    /// Parecer 75, N-15: as datas lidas do banco (a via real, sem datas prontas). A conta X troca a senha (posição 1);
    /// um segundo depois a Bia ganha a conta Y (posição 0, data mais nova). A Y é tentada primeiro; sem as datas do
    /// banco (todas iguais), a posição de X a poria na frente.
    #[test]
    fn t019_as_datas_do_banco_mandam_na_ordem() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let bia = gerente_sem_conta(&b, "Bia", "2222");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        let x = criar(&b.conn, &ac, &estado, &bia, "senha-x", 0, false, NENHUM).unwrap();
        let a = abrir(&b.conn, "senha-x", Quem::ContaGerente { usuario: &bia, conta: x }).unwrap();
        trocar_senha(&b.conn, &a, "senha-x2").unwrap();
        drop(a);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        let y = criar(&b.conn, &ac, &estado, &bia, "senha-y", 0, false, NENHUM).unwrap();
        derivacoes::tirar();
        assert_eq!(conferir_gerente(&b.conn, "senha-y", Quem::Gerente(&bia)).unwrap().1, y);
        assert_eq!(derivacoes::tirar().len(), 1, "a conta de data mais nova é a primeira tentada");
        assert!(conferir_gerente(&b.conn, "senha-x2", Quem::Gerente(&bia)).is_err());
        assert_eq!(derivacoes::tirar().len(), 1);
    }

    #[test]
    fn t019_as_contas_de_uma_pessoa_pela_senha_mais_recente() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let bia = gerente_sem_conta(&b, "Bia", "2222");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let mut contas = Vec::new();
        for n in 0..3 {
            let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
            let senha = format!("senha-{n}");
            contas.push((criar(&b.conn, &ac, &estado, &bia, &senha, 0, false, NENHUM).unwrap(), senha));
        }
        let (ultima, senha_da_ultima) = contas[2].clone();
        let da_ultima = abrir(&b.conn, &senha_da_ultima, Quem::ContaGerente { usuario: &bia, conta: ultima }).unwrap();
        trocar_senha(&b.conn, &da_ultima, "nova-da-ultima").unwrap();
        drop(da_ultima);
        derivacoes::tirar();
        assert_eq!(conferir_gerente(&b.conn, "nova-da-ultima", Quem::Gerente(&bia)).unwrap().1, ultima);
        assert_eq!(derivacoes::tirar().len(), 1, "a senha definida por último é a primeira tentada");
        assert!(conferir_gerente(&b.conn, &contas[0].1, Quem::Gerente(&bia)).is_err());
        assert_eq!(derivacoes::tirar().len(), 1);
    }

    /// 010 (T019; §10.6, item 3): acima de 8 gerentes ativos, o aperto não tenta: pede o nome (o erro do campo
    /// `gerente`), sem nenhuma derivação.
    #[test]
    fn t019_o_aperto_acima_de_8_pede_o_nome() {
        let b = Banco::em_memoria().unwrap();
        crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        for i in 0..GERENTES_SEM_ESCOLHER {
            gerente_sem_conta(&b, &format!("Gerente {i}"), "9999");
        }
        derivacoes::tirar();
        match aperto(&b.conn, "1234").unwrap_err() {
            Erro::Validacao { campo: Some(c), mensagem } => {
                assert_eq!(c, "gerente");
                assert_eq!(mensagem, TEXTO_ESCOLHA_O_GERENTE);
            }
            e => panic!("outro erro: {e}"),
        }
        assert!(derivacoes::tirar().is_empty(), "nenhuma derivação");
    }

    /// 010 (T019; §10.6, item 4): duas pessoas com a mesma senha: vale a primeira que abre (na ordem: o lembrado, depois
    /// o id), e a auditoria grava a conta dela.
    #[test]
    fn t019_a_mesma_senha_em_dois_gerentes() {
        let b = Banco::em_memoria().unwrap();
        let (ana, bia) = ana_e_bia(&b, "1234");
        let primeiro = if ana < bia { &ana } else { &bia };
        let ap = aperto(&b.conn, "1234").unwrap().unwrap();
        assert_eq!(ap.usuario.id, *primeiro, "sem lembrado, a primeira pelo id");
        let ap2 = aperto(&b.conn, "1234").unwrap().unwrap();
        assert_eq!(ap2.usuario.id, *primeiro, "e ela fica lembrada");
        let nome =
            crate::fiscal_porta::conferir_senha_do_gerente(&b.conn, &b.dispositivo, &ana, "1234", "o teste").unwrap();
        assert_eq!(nome, ap.usuario.nome);
        let detalhes: String = b
            .conn
            .query_row(
                "SELECT detalhes FROM auditoria WHERE acao = 'gerente.aperto' ORDER BY quando DESC LIMIT 1",
                [],
                |l| l.get(0),
            )
            .unwrap();
        // Parecer 114, M-3 (T023): a conta vai abreviada (8 caracteres), nunca o resumo inteiro de 64.
        let conta = ap.conta.unwrap();
        assert!(
            detalhes.contains(&format!("(conta {})", super::super::hex_curto(&conta))),
            "a auditoria grava a conta abreviada: {detalhes}"
        );
        assert!(!detalhes.contains(&super::super::hex(&conta)), "sem o resumo inteiro: {detalhes}");
        assert!(!tem_64_hex(&detalhes), "nenhum resumo de 64 caracteres: {detalhes}");
    }

    /// Parecer 114, M-3 (T023): um texto com 64 caracteres hexadecimais seguidos (um resumo inteiro).
    fn tem_64_hex(texto: &str) -> bool {
        texto.split(|c: char| !c.is_ascii_hexdigit()).any(|pedaco| pedaco.len() >= 64)
    }

    /// 010 (T019; §10.6, item 6; B-14 e B-26): o aperto não segura as vendas. Com 8 senhas erradas, nenhuma derivação
    /// roda dentro de uma transação; e o `conferir_gerente` chamado dentro de uma recusa sem derivar.
    #[test]
    fn t019_o_aperto_nao_segura_as_vendas() {
        let mut b = Banco::em_memoria().unwrap();
        ana_e_bia(&b, "2222");
        derivacoes::tirar();
        for i in 0..8 {
            assert!(aperto(&b.conn, &format!("errada-{i}")).unwrap().is_none());
        }
        let anotadas = derivacoes::tirar();
        assert_eq!(anotadas.len(), 16, "as duas contas, 8 vezes");
        assert!(anotadas.iter().all(|em_tx| !em_tx), "nenhuma dentro de transação");
        let tx = b.conn.transaction().unwrap();
        assert!(conferir_gerente(&tx, "1234", Quem::QualquerGerente { lembrado: None }).is_err());
        drop(tx);
        assert!(derivacoes::tirar().is_empty(), "dentro da transação, nem deriva");
    }

    /// 010 (T019; §10.6, item 7; PD4): mede 8 derivações com a senha errada (o pior caso do aperto com 8 gerentes).
    /// Roda à parte (`--ignored`); o tempo vai na evidência. Acima de 8 s na máquina limitada, o
    /// `GERENTES_SEM_ESCOLHER` baixa.
    #[test]
    #[ignore]
    fn t019_o_aperto_mede_8_derivacoes() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let raiz = guardado::raiz(&b.conn).unwrap().unwrap();
        let estado = guardado::contas(&b.conn, &raiz).unwrap();
        let conta = estado.contas_do_usuario(&ana).next().unwrap();
        let cadeado = conta.cadeados.as_ref().unwrap().2.de(Finalidade::Senha).unwrap();
        let pacote = loja::abrir(cadeado, "1234", Finalidade::Senha, &raiz, &conta.chave).unwrap();
        let real =
            loja::fechar_para_o_programa(&pacote, "1234", Finalidade::Senha, &raiz.loja_id, &conta.chave).unwrap();
        loja::abrir_no_programa(&real, "1234", Finalidade::Senha, &raiz, &conta.chave).unwrap();
        let inicio = std::time::Instant::now();
        for i in 0..8 {
            assert!(
                loja::abrir_no_programa(&real, &format!("errada-{i}"), Finalidade::Senha, &raiz, &conta.chave).is_err()
            );
        }
        let ms = inicio.elapsed().as_millis();
        println!("MEDIDA T019: 8 derivações com a senha errada em {ms} ms");
    }
}
