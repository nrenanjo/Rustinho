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

use super::contas::{AceitarVagas, CorpoEvento, Criacao, Criador, EstadoDasContas, Evento, PassarVagas, VAGAS_PADRAO};
use super::formato::{Resumo, NENHUM};
use super::guardado;
use super::loja::{self, publica_de, Cadeados, Finalidade, LinhaRaiz, Pacote};
use crate::erro::{Erro, Resultado};
use crate::tempo;

/// Quando o gerente que digitou não tem a chave da loja (G10).
pub const TEXTO_SEM_CONTA: &str =
    "Este gerente ainda não tem a chave da loja. Peça a outro gerente para recriá-lo como gerente.";
/// Quando a loja ainda não tem a chave da Beta (uma loja de teste pelo caminho de antes).
pub const TEXTO_SEM_CHAVE_DA_LOJA: &str = "Esta loja ainda não tem a chave da loja.";
/// Quando há gerentes demais para tentar todos: a tela pede o nome (H8).
pub const TEXTO_ESCOLHA_O_GERENTE: &str = "Escolha o seu nome na lista de gerentes e digite a sua senha.";
/// Quantos gerentes, no máximo, são tentados sem a tela pedir o nome (H8). É também o teto de derivações de um aperto
/// (cada conta tentada é uma derivação; parecer 71, M-2 e B-5).
pub const GERENTES_SEM_ESCOLHER: usize = 8;
/// 010 (T015, P6; desenho A §5.5; os textos finais são da T021): a conta não tem vagas para criar um gerente.
pub const TEXTO_SEM_VAGAS: &str =
    "Você não pode criar mais gerentes. Peça a outro gerente para criar, ou para deixar essa permissão com você.";
/// A linha da pessoa já tem uma conta de gerente (B-8).
pub const TEXTO_JA_E_GERENTE: &str = "Esta pessoa já é gerente.";
/// A conta já escolheu os 3 sucessores.
pub const TEXTO_SEM_SUCESSORES: &str = "Esta conta já escolheu os 3 sucessores que podia escolher.";
/// Passar: o número de vagas.
pub const TEXTO_PASSAR_QUANTAS: &str = "Escolha quantas permissões de criar gerentes você quer deixar.";
/// Passar: mais do que tem.
pub const TEXTO_PASSAR_DEMAIS: &str = "Você não tem tantas permissões de criar gerentes para deixar.";
/// Passar: para quem não é gerente desta loja, ou para si.
pub const TEXTO_PASSAR_PARA_QUEM: &str = "Escolha outro gerente da loja para deixar as permissões.";
/// Aceitar: nada para aceitar.
pub const TEXTO_SEM_OFERTAS: &str = "Não há permissões de criar gerentes esperando por você.";
/// Aceitar: só o titular aceita (B-7).
pub const TEXTO_SO_O_TITULAR: &str = "Só o próprio gerente pode aceitar, com a senha dele.";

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
    pub(super) fn anotar(em_transacao: bool) {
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
    pub estado: EstadoDasContas,
    /// 010 (T015, P6; B-7): a ação foi aberta com a senha do próprio usuário da tela ([`Quem::SoDoUsuario`]). Só assim
    /// ela aceita vagas. Parecer 48, B-3: privado (quem tem a ação não pode se declarar titular).
    titular: bool,
}

impl AcaoDeGerente {
    /// 010 (T015, parecer 48, B-3): a ação foi aberta com a senha do próprio usuário da tela.
    pub fn titular(&self) -> bool {
        self.titular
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

/// Parecer 71, M-2: as contas, da que teve a senha definida por último (a data do evento do cadeado vigente) para a
/// mais antiga; no empate, a posição maior e depois o menor id. A data é a que o evento declara: serve só para a ordem
/// das tentativas, nunca de prova. As datas são lidas uma vez só por chamada de [`abrir`] (`datas`; parecer 73, N-9).
fn por_recencia(
    conn: &Connection,
    estado: &EstadoDasContas,
    datas: &mut Option<std::collections::BTreeMap<Resumo, String>>,
    ids: Vec<Resumo>,
) -> Resultado<Vec<Resumo>> {
    if ids.len() < 2 {
        return Ok(ids);
    }
    if datas.is_none() {
        let (_, eventos, _) = guardado::criacoes_e_eventos(conn)?;
        *datas = Some(eventos.into_iter().map(|e| (e.resumo(), e.assinado_em)).collect());
    }
    let quando = datas.as_ref().expect("lidas logo acima");
    let mut com_data: Vec<(String, u32, Resumo)> = ids
        .into_iter()
        .map(|id| {
            let cad = estado.conta(&id).and_then(|c| c.cadeados.as_ref());
            let data = cad.and_then(|(_, r, _)| quando.get(r)).cloned().unwrap_or_default();
            (data, cad.map_or(0, |(p, _, _)| *p), id)
        })
        .collect();
    com_data.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    Ok(com_data.into_iter().map(|(_, _, id)| id).collect())
}

/// O usuário é gerente e está ativo (pela `usuario`, como o login da B).
fn gerente_ativo(conn: &Connection, usuario_id: &str) -> Resultado<bool> {
    Ok(conn
        .query_row("SELECT gerente = 1 AND ativo = 1 FROM usuario WHERE id = ?1", [usuario_id], |l| l.get(0))
        .optional()?
        .unwrap_or(false))
}

/// Abre a ação de gerente com a senha digitada (G10, H8). A senha errada é um erro do campo `senha` (para o contador
/// de tentativas de quem chama).
pub fn abrir(conn: &Connection, senha: &str, quem: Quem) -> Resultado<AcaoDeGerente> {
    let raiz = guardado::raiz(conn)?.ok_or_else(|| Erro::validacao(TEXTO_SEM_CHAVE_DA_LOJA))?;
    let estado = guardado::contas(conn, &raiz)?;
    let com_cadeado = |usuario: &str| -> Vec<Resumo> {
        estado
            .contas_do_usuario(usuario)
            .filter(|c| c.cadeados.as_ref().is_some_and(|(_, _, cad)| cad.de(Finalidade::Senha).is_some()))
            .map(|c| c.id)
            .collect()
    };
    let mut datas = None;
    let candidatos: Vec<Resumo> = match quem {
        Quem::ContaGerente { usuario, conta } => {
            if !gerente_ativo(conn, usuario)? || !com_cadeado(usuario).contains(&conta) {
                return Err(Erro::validacao(TEXTO_SEM_CONTA));
            }
            vec![conta]
        }
        // Parecer 71, M-2: uma pessoa pode ter mais de uma conta (rebaixada e promovida de novo). Tenta as dela, da
        // senha definida por último para a mais antiga, até o teto de derivações.
        Quem::SoDoUsuario(u) | Quem::Gerente(u) => {
            if !gerente_ativo(conn, u)? {
                return Err(Erro::validacao(TEXTO_SEM_CONTA));
            }
            let mut c = por_recencia(conn, &estado, &mut datas, com_cadeado(u))?;
            c.truncate(GERENTES_SEM_ESCOLHER);
            c
        }
        Quem::DaTela(u) if gerente_ativo(conn, u)? => {
            let mut c = por_recencia(conn, &estado, &mut datas, com_cadeado(u))?;
            c.truncate(GERENTES_SEM_ESCOLHER);
            c
        }
        Quem::DaTela(_) | Quem::QualquerGerente { .. } => {
            let mut st = conn.prepare("SELECT id FROM usuario WHERE gerente = 1 AND ativo = 1 ORDER BY id")?;
            let gerentes: Vec<String> = st.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
            if gerentes.len() > GERENTES_SEM_ESCOLHER {
                return Err(Erro::campo("gerente", TEXTO_ESCOLHA_O_GERENTE));
            }
            // T019 (§10.2): no aperto, o lembrado (se ainda é um gerente ativo) vem primeiro.
            let lembrado = match quem {
                Quem::QualquerGerente { lembrado: Some(l) } if gerentes.iter().any(|g| g == l) => Some(l),
                _ => None,
            };
            let ordem =
                lembrado.into_iter().chain(gerentes.iter().map(String::as_str).filter(|g| Some(*g) != lembrado));
            // Parecer 71, M-2: com até 8 gerentes, todos são tentados pela conta de senha mais recente de cada um;
            // as contas antigas entram depois, em rodadas, até o teto de 8 derivações (nunca recusa por contas).
            let mut por_gerente = Vec::new();
            for g in ordem {
                por_gerente.push(por_recencia(conn, &estado, &mut datas, com_cadeado(g))?);
            }
            let mut candidatos = Vec::new();
            let mut rodada = 0;
            while candidatos.len() < GERENTES_SEM_ESCOLHER && por_gerente.iter().any(|c| c.len() > rodada) {
                for c in &por_gerente {
                    if let Some(id) = c.get(rodada) {
                        if candidatos.len() < GERENTES_SEM_ESCOLHER {
                            candidatos.push(*id);
                        }
                    }
                }
                rodada += 1;
            }
            candidatos
        }
    };
    if candidatos.is_empty() {
        return Err(Erro::validacao(TEXTO_SEM_CONTA));
    }
    // A senha longa demais nem é derivada (como o `usuarios::conferir_gerente`).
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
            return Ok(AcaoDeGerente { pacote, conta: id, usuario_id, raiz, estado, titular });
        }
    }
    Err(Erro::campo("senha", loja::TEXTO_NAO_ABRE))
}

/// 010 (T019; desenho A §10.2, B-14 e B-26): o aperto **só confere**: abre o cadeado, larga o pacote (a chave da loja
/// não fica aberta) e devolve quem abriu (o `usuario_id` e a conta). Deve ser chamado **fora de qualquer transação**:
/// as derivações levam segundos, e a gravação (o contador de tentativas, a auditoria, a liberação) vem depois.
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

/// 010 (T019; §10.2): o aperto dos chamadores (`gerente_liberar`, a compra e o fiscal). Numa loja da Beta, pelo
/// [`conferir_gerente`] com [`Quem::QualquerGerente`] e o lembrado, que é gravado depois de abrir; a senha que não
/// abre devolve `None` (o chamador conta a falha). Acima de 8 gerentes, o erro do campo `gerente` sobe. **Sem a
/// linha-raiz**, o caminho antigo (`usuarios::conferir_gerente`). Com a linha-raiz ilegível, o erro sobe: nunca o
/// caminho antigo.
pub fn aperto(conn: &Connection, senha: &str) -> Resultado<Option<Aperto>> {
    let verificado = VerificacaoDoAperto::conferir(conn, senha)?;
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
            None => Self::conferir(conn, senha),
        }
    }

    pub(crate) fn conferir(conn: &Connection, senha: &str) -> Resultado<Self> {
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
        match abrir(conn, senha, Quem::QualquerGerente { lembrado: lembrado.as_deref() }) {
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
                if guardado::raiz(conn)?.as_ref() != Some(&**raiz) || !gerente_ativo(conn, usuario)? {
                    return Err(mudou());
                }
                let estado = guardado::contas(conn, &**raiz)?;
                let atual = estado.conta(conta).filter(|c| &c.usuario_id == usuario).and_then(|c| c.cadeados.as_ref());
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

/// Cria a conta de gerente de `usuario_id` (P5): a conta da ação cria, e a pessoa nova digitou `senha_nova`. Devolve
/// o id da conta nova.
///
/// 010 (T015, P6; desenho A §5.3): entrega `min(2, saldo − 1)` vagas; com saldo 0, recusa com texto. Recusa criar para
/// uma linha que já tem conta (B-8). O estado é relido dentro da transação de quem chama (B-12).
pub fn criar_conta(conn: &Connection, acao: &AcaoDeGerente, usuario_id: &str, senha_nova: &str) -> Resultado<Resumo> {
    let estado = guardado::contas(conn, &acao.raiz)?;
    conferir_tetos_em(&estado, &acao.conta, true)?;
    if ja_tem_conta_ativa(conn, &estado, usuario_id)? {
        return Err(Erro::validacao(TEXTO_JA_E_GERENTE));
    }
    let saldo = estado.saldo_da_ponta(&acao.conta).unwrap_or(0);
    if saldo == 0 {
        return Err(Erro::validacao(TEXTO_SEM_VAGAS));
    }
    criar(conn, acao, &estado, usuario_id, senha_nova, VAGAS_PADRAO.min(saldo - 1), false)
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
        return Err(Erro::validacao(super::contas::TEXTO_LIMITE_DE_CONTAS));
    }
    let conta = estado.conta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    if conta.sucessores.len() >= super::contas::SUCESSORES_MAXIMOS {
        return Err(Erro::validacao(TEXTO_SEM_SUCESSORES));
    }
    if ja_tem_conta_ativa(conn, &estado, usuario_id)? {
        return Err(Erro::validacao(TEXTO_JA_E_GERENTE));
    }
    // Parecer 48, B-2: o saldo pode passar de 63 (duas passagens aceitas), mas uma criação entrega no máximo 63.
    let saldo = estado.saldo_da_ponta(&acao.conta).unwrap_or(0).min(super::contas::VAGAS_MAXIMAS);
    criar(conn, acao, &estado, usuario_id, senha_nova, saldo, true)
}

/// 010 (T015, P6; B-8, doc 23 §4.3: "o caminho normal nunca põe duas contas na mesma linha"): a linha já tem uma conta
/// **ativa**. Na A, enquanto a saída não tem efeito no estado (DA4, a C), "ativa" é a conta que vale de uma linha que é
/// de um gerente ativo na `usuario`. Quem foi rebaixado e é promovido de novo ganha uma conta nova, que convive com a
/// antiga (M1 da revisão intermediária da B, V7-B7).
fn ja_tem_conta_ativa(conn: &Connection, estado: &EstadoDasContas, usuario_id: &str) -> Resultado<bool> {
    Ok(estado.contas_do_usuario(usuario_id).next().is_some() && gerente_ativo(conn, usuario_id)?)
}

/// A criação (comum ou sucessora) sobre a ponta do `estado` relido.
#[allow(clippy::too_many_arguments)]
fn criar(
    conn: &Connection,
    acao: &AcaoDeGerente,
    estado: &EstadoDasContas,
    usuario_id: &str,
    senha_nova: &str,
    vagas: u32,
    sucessor: bool,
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
    let agora = tempo::agora();
    let criacao = Criacao::assinar(
        &novo.par_loja()?,
        &par_novo,
        Some(&criador),
        &raiz.loja_id,
        usuario_id,
        vagas,
        sucessor,
        NENHUM,
        cadeados.resumo(),
        &agora,
    );
    let id = criacao.id();
    let evento = Evento::assinar(&par_novo, id, (0, id), CorpoEvento::Cadeados(cadeados), &agora);
    conferir_e_guardar(conn, acao, Some(&criacao), &evento, id)?;
    Ok(id)
}

/// Troca a senha da conta da ação (P5, E8): o cadeado da senha é refeito com `senha_nova`, e o do código é copiado.
pub fn trocar_senha(conn: &Connection, acao: &AcaoDeGerente, senha_nova: &str) -> Resultado<()> {
    trocar_senha_com(conn, acao, senha_nova, loja::fechar)
}

/// 010 (T019): o [`trocar_senha`] com o cadeado da senha fechado pelos parâmetros do programa (a loja que os testes
/// montam e o programa abre, nos roteiros de tela). Só nos testes.
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn trocar_senha_para_o_programa(conn: &Connection, acao: &AcaoDeGerente, senha_nova: &str) -> Resultado<()> {
    trocar_senha_com(conn, acao, senha_nova, loja::fechar_para_o_programa)
}

fn trocar_senha_com(
    conn: &Connection,
    acao: &AcaoDeGerente,
    senha_nova: &str,
    fechar: fn(&Pacote, &str, Finalidade, &str, &super::Chave) -> Resultado<loja::Cadeado>,
) -> Resultado<()> {
    // T015 (P6; B-12): o estado e a ponta relidos dentro da transação de quem chama.
    let estado = guardado::contas(conn, &acao.raiz)?;
    conferir_tetos_em(&estado, &acao.conta, false)?;
    let conta = estado.conta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let (_, _, atuais) =
        conta.cadeados.clone().ok_or_else(|| Erro::Interno("a conta que age não tem cadeados".into()))?;
    let senha = fechar(&acao.pacote, senha_nova, Finalidade::Senha, &acao.raiz.loja_id, &conta.chave)?;
    let mut itens = vec![(Finalidade::Senha, senha)];
    if let Some(codigo) = atuais.de(Finalidade::Codigo) {
        itens.push((Finalidade::Codigo, codigo.clone()));
    }
    let cadeados = Cadeados::novo(itens).ok_or_else(|| Erro::Interno("o conjunto novo não confere".into()))?;
    let ponta = estado.ponta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let evento =
        Evento::assinar(&acao.pacote.par_conta()?, acao.conta, ponta, CorpoEvento::Cadeados(cadeados), &tempo::agora());
    conferir_e_guardar(conn, acao, None, &evento, acao.conta)
}

/// 010 (T015, P6; desenho A §5.3): a conta da ação deixa `vagas` permissões de criar gerentes com a conta `para`. Recusa
/// com texto 0 vagas, mais do que o saldo, uma conta que não é desta loja e a própria conta.
pub fn passar_vagas(conn: &Connection, acao: &AcaoDeGerente, para: Resumo, vagas: u32) -> Resultado<Resumo> {
    let estado = guardado::contas(conn, &acao.raiz)?;
    conferir_tetos_em(&estado, &acao.conta, false)?;
    // Parecer 48, B-2: uma passagem leva no máximo 63 (a forma), mesmo com o saldo maior.
    if vagas == 0 || vagas > super::contas::VAGAS_MAXIMAS {
        return Err(Erro::campo("vagas", TEXTO_PASSAR_QUANTAS));
    }
    if para == acao.conta || estado.conta(&para).is_none() {
        return Err(Erro::campo("para", TEXTO_PASSAR_PARA_QUEM));
    }
    if estado.saldo_da_ponta(&acao.conta).unwrap_or(0) < vagas {
        return Err(Erro::campo("vagas", TEXTO_PASSAR_DEMAIS));
    }
    let ponta = estado.ponta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let corpo = CorpoEvento::PassarVagas(PassarVagas { para, vagas });
    let evento = Evento::assinar(&acao.pacote.par_conta()?, acao.conta, ponta, corpo, &tempo::agora());
    conferir_e_guardar(conn, acao, None, &evento, acao.conta)?;
    Ok(evento.resumo())
}

/// 010 (T015, P6; desenho A §5.3, B-7, V13-B4): aceita as ofertas para a conta da ação, que tem de ter sido aberta com a
/// senha do próprio titular. Cita, em ordem, até 8: as maiores primeiro (no empate, a de menor resumo); o resto fica
/// para o próximo aceitar. Devolve quantas vagas a conta recebeu.
pub fn aceitar_vagas(conn: &Connection, acao: &AcaoDeGerente) -> Resultado<u32> {
    if !acao.titular {
        return Err(Erro::validacao(TEXTO_SO_O_TITULAR));
    }
    let estado = guardado::contas(conn, &acao.raiz)?;
    conferir_tetos_em(&estado, &acao.conta, false)?;
    let mut ofertas = estado.ofertas(&acao.conta);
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
    conferir_e_guardar(conn, acao, None, &evento, acao.conta)?;
    Ok(recebe)
}

/// 010 (T007, P4; doc 23 §4.2 v15, V11-B6): a origem recusa antes, com texto, o que a chegada recusaria por teto: a
/// conta sem mudanças comuns ("ela só pode sair") e, numa criação, a loja com 80 contas. Pelo estado de quando a ação
/// abriu; as gravações conferem de novo pelo estado relido ([`conferir_tetos_em`]).
pub fn conferir_tetos(acao: &AcaoDeGerente, cria: bool) -> Resultado<()> {
    conferir_tetos_em(&acao.estado, &acao.conta, cria)
}

/// 010 (T015, P6; B-12): os tetos pelo `estado` dado (o relido dentro da transação de gravação).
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
fn conferir_e_guardar(
    conn: &Connection,
    acao: &AcaoDeGerente,
    criacao: Option<&Criacao>,
    evento: &Evento,
    alvo: Resumo,
) -> Resultado<()> {
    let (mut criacoes, mut eventos, _) = guardado::criacoes_e_eventos(conn)?;
    criacoes.extend(criacao.cloned());
    eventos.push(evento.clone());
    let estado = EstadoDasContas::calcular(&acao.raiz, &criacoes, &eventos);
    let resumo = evento.resumo();
    let vale = match &evento.corpo {
        CorpoEvento::Cadeados(_) => {
            estado.conta(&alvo).and_then(|c| c.cadeados.as_ref()).is_some_and(|(_, r, _)| *r == resumo)
        }
        _ => estado.conta(&alvo).is_some_and(|c| c.nos.contains_key(&resumo)),
    };
    if !vale {
        return Err(Erro::Interno("a mudança da conta não confere".into()));
    }
    if let Some(c) = criacao {
        guardado::guardar_criacao(conn, c)?;
    }
    guardado::guardar_evento(conn, evento)?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;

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
        assert!(conferir_e_guardar(&b.conn, &acao, None, &solto, acao.conta).is_err());
        assert_eq!(guardado::criacoes_e_eventos(&b.conn).unwrap().1.len(), antes, "nada foi gravado");
    }

    /// A loja da Beta com a Ana (senha 1234) e a Bia (gerente com conta, senha `senha_bia`). Devolve (ana, bia).
    fn ana_e_bia(b: &Banco, senha_bia: &str) -> (String, String) {
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(b, "Caixa 1", "1234");
        let bia = crate::usuarios::criar(&b.conn, &b.dispositivo, "Bia", senha_bia, true).unwrap().id;
        crate::usuarios::definir_gerente(&b.conn, &bia, true).unwrap();
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        criar_conta(&b.conn, &ac, &bia, senha_bia).unwrap();
        (ana, bia)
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
        assert!(crate::usuarios::conferir_gerente(&b.conn, "9999").unwrap().is_some(), "o caminho antigo aceitaria");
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
        crate::usuarios::definir_gerente(&b.conn, &bia, false).unwrap();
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
            contas.push(criar(&b.conn, &ac, &estado, &bia, &format!("senha-{n}"), 0, false).unwrap());
        }
        derivacoes::tirar();
        assert!(aperto(&b.conn, "senha-incorreta").unwrap().is_none());
        assert_eq!(derivacoes::tirar().len(), 8);
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        criar(&b.conn, &ac, &estado, &bia, "outra-senha", 0, false).unwrap();
        // Parecer 71, M-2: 9 contas de 2 gerentes não travam o aperto. A senha errada gasta no máximo 8 derivações,
        // e a Ana (a conta mais recente dela entra na primeira rodada) continua abrindo.
        assert!(aperto(&b.conn, "senha-incorreta").unwrap().is_none());
        assert_eq!(derivacoes::tirar().len(), GERENTES_SEM_ESCOLHER);
        assert_eq!(aperto(&b.conn, "1234").unwrap().unwrap().usuario.id, ana);
        assert!(derivacoes::tirar().len() <= 2, "a Ana está na primeira rodada");
        // Escolhida pelo nome, a Bia tenta as contas dela (até 8) e acha a da senha digitada.
        assert_eq!(conferir_gerente(&b.conn, "outra-senha", Quem::Gerente(&bia)).unwrap().0, bia);
        assert!(derivacoes::tirar().len() <= GERENTES_SEM_ESCOLHER);
        let alvo = Quem::ContaGerente { usuario: &bia, conta: contas[6] };
        assert_eq!(conferir_gerente(&b.conn, "senha-6", alvo).unwrap().1, contas[6]);
        assert_eq!(derivacoes::tirar().len(), 1);
        let de_outra = Quem::ContaGerente { usuario: &ana, conta: contas[6] };
        assert!(conferir_gerente(&b.conn, "senha-6", de_outra).is_err());
        assert!(derivacoes::tirar().is_empty());
        // Parecer 73 (M-4): com 9 contas da mesma pessoa, a escolha pelo nome também para em 8 derivações.
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        criar(&b.conn, &ac, &estado, &bia, "mais-uma", 0, false).unwrap();
        assert!(conferir_gerente(&b.conn, "senha-incorreta", Quem::Gerente(&bia)).is_err());
        assert_eq!(derivacoes::tirar().len(), GERENTES_SEM_ESCOLHER, "o corte em 8 vale para uma pessoa só");
        // Mutante T2 da campanha `opus_0412_mut3`: a gerente que está na tela também tem o corte em 8.
        assert!(conferir_gerente(&b.conn, "senha-incorreta", Quem::DaTela(&bia)).is_err());
        assert_eq!(derivacoes::tirar().len(), GERENTES_SEM_ESCOLHER, "o corte em 8 vale para quem está na tela");
    }

    /// Parecer 73 (M-4, mutante N7b da campanha `opus_0412_mut3`): o teto vale também no meio de uma rodada. A Ana com
    /// uma conta, a Bia e a Cris com quatro cada: as rodadas somam 3, 5 e 7 candidatos, e a quarta traria 2 (9). A senha
    /// errada gasta 8 derivações, não 9.
    #[test]
    fn t019_o_teto_corta_no_meio_da_rodada() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let bia = gerente_sem_conta(&b, "Bia", "2222");
        let cris = gerente_sem_conta(&b, "Cris", "3333");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        for n in 0..4 {
            for quem in [&bia, &cris] {
                let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
                criar(&b.conn, &ac, &estado, quem, &format!("senha-{quem}-{n}"), 0, false).unwrap();
            }
        }
        derivacoes::tirar();
        assert!(aperto(&b.conn, "senha-incorreta").unwrap().is_none());
        assert_eq!(derivacoes::tirar().len(), GERENTES_SEM_ESCOLHER, "o corte em 8 no meio da quarta rodada");
        assert_eq!(aperto(&b.conn, "1234").unwrap().unwrap().usuario.id, ana);
    }

    /// Mutante N6b da campanha `opus_0412_mut3`: a data manda antes da posição (no mesmo segundo, a posição maior vem
    /// antes). As datas vêm prontas (a função só lê as do banco quando o mapa chega vazio), para a data e a posição
    /// discordarem de propósito.
    #[test]
    fn t019_a_data_manda_antes_da_posicao() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let bia = gerente_sem_conta(&b, "Bia", "2222");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let mut ids = Vec::new();
        for n in 0..2 {
            let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
            ids.push(criar(&b.conn, &ac, &estado, &bia, &format!("senha-{n}"), 0, false).unwrap());
        }
        let (trocou, nao_trocou) = (ids[0], ids[1]);
        let a = abrir(&b.conn, "senha-0", Quem::ContaGerente { usuario: &bia, conta: trocou }).unwrap();
        trocar_senha(&b.conn, &a, "senha-0b").unwrap();
        drop(a);
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        let cad = |id: &Resumo| estado.conta(id).and_then(|c| c.cadeados.clone()).unwrap();
        let ((pt, rt, _), (pn, rn, _)) = (cad(&trocou), cad(&nao_trocou));
        assert!(pt > pn, "quem trocou a senha tem a posição maior");
        let datas =
            |t: &str, n: &str| Some(std::collections::BTreeMap::from([(rt, t.to_string()), (rn, n.to_string())]));
        let ordem = |mut d| por_recencia(&b.conn, &estado, &mut d, vec![trocou, nao_trocou]).unwrap();
        assert_eq!(ordem(datas("2026-12-01T10:00:00Z", "2026-12-02T10:00:00Z")), [nao_trocou, trocou], "a data manda");
        assert_eq!(ordem(datas("2026-12-02T10:00:00Z", "2026-12-01T10:00:00Z")), [trocou, nao_trocou], "a data manda");
        assert_eq!(
            ordem(datas("2026-12-01T10:00:00Z", "2026-12-01T10:00:00Z")),
            [trocou, nao_trocou],
            "no empate, a posição"
        );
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
        let x = criar(&b.conn, &ac, &estado, &bia, "senha-x", 0, false).unwrap();
        let a = abrir(&b.conn, "senha-x", Quem::ContaGerente { usuario: &bia, conta: x }).unwrap();
        trocar_senha(&b.conn, &a, "senha-x2").unwrap();
        drop(a);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
        let y = criar(&b.conn, &ac, &estado, &bia, "senha-y", 0, false).unwrap();
        derivacoes::tirar();
        assert_eq!(conferir_gerente(&b.conn, "senha-y", Quem::Gerente(&bia)).unwrap().1, y);
        assert_eq!(derivacoes::tirar().len(), 1, "a conta de data mais nova é a primeira tentada");
        assert_eq!(conferir_gerente(&b.conn, "senha-x2", Quem::Gerente(&bia)).unwrap().1, x);
        assert_eq!(derivacoes::tirar().len(), 2, "a de posição maior, mas data mais velha, vem depois");
    }

    /// Parecer 73 (M-4, N6): as contas de uma pessoa são tentadas da senha definida por último para a mais antiga (no
    /// empate, pelo menor id). A conta de maior id que trocou a senha é a primeira; as outras seguem pelo id.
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
            contas.push((criar(&b.conn, &ac, &estado, &bia, &senha, 0, false).unwrap(), senha));
        }
        contas.sort();
        let (ultima, senha_da_ultima) = contas[2].clone();
        let da_ultima = abrir(&b.conn, &senha_da_ultima, Quem::ContaGerente { usuario: &bia, conta: ultima }).unwrap();
        trocar_senha(&b.conn, &da_ultima, "nova-da-ultima").unwrap();
        drop(da_ultima);
        derivacoes::tirar();
        assert_eq!(conferir_gerente(&b.conn, "nova-da-ultima", Quem::Gerente(&bia)).unwrap().1, ultima);
        assert_eq!(derivacoes::tirar().len(), 1, "a senha definida por último é a primeira tentada");
        assert_eq!(conferir_gerente(&b.conn, &contas[0].1, Quem::Gerente(&bia)).unwrap().1, contas[0].0);
        assert_eq!(derivacoes::tirar().len(), 2, "depois dela, a de menor id");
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
        assert!(detalhes.contains(&super::super::hex(&ap.conta.unwrap())), "a auditoria grava a conta: {detalhes}");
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
