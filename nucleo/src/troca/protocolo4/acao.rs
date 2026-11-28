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
//! Tudo o que é assinado aqui é conferido pelas regras da chegada antes de ser guardado.

use ring::signature::Ed25519KeyPair;
use rusqlite::{Connection, OptionalExtension};

use super::contas::{CorpoEvento, Criacao, Criador, EstadoDasContas, Evento, VAGAS_PADRAO};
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
/// Quantos gerentes, no máximo, são tentados sem a tela pedir o nome (H8).
pub const GERENTES_SEM_ESCOLHER: usize = 8;

/// De quem é a senha digitada.
#[derive(Clone, Copy, Debug)]
pub enum Quem<'a> {
    /// Do próprio usuário da tela (trocar a minha senha).
    SoDoUsuario(&'a str),
    /// Do usuário da tela, ou, se ele não é gerente, de um dos outros gerentes ativos (H8).
    DaTela(&'a str),
    /// De um gerente escolhido pelo nome, na tela (acima de 8 gerentes).
    Gerente(&'a str),
}

/// Uma ação de gerente aberta: o pacote da conta que agiu, a linha-raiz e o estado das contas de quando abriu.
pub struct AcaoDeGerente {
    pacote: Pacote,
    pub conta: Resumo,
    pub usuario_id: String,
    pub raiz: LinhaRaiz,
    pub estado: EstadoDasContas,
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
        estado.contas_do_usuario(usuario).filter(|c| c.cadeados.is_some()).map(|c| c.id).collect()
    };
    let candidatos: Vec<Resumo> = match quem {
        Quem::SoDoUsuario(u) | Quem::Gerente(u) => {
            if !gerente_ativo(conn, u)? {
                return Err(Erro::validacao(TEXTO_SEM_CONTA));
            }
            com_cadeado(u)
        }
        Quem::DaTela(u) if gerente_ativo(conn, u)? => com_cadeado(u),
        Quem::DaTela(_) => {
            let mut st = conn.prepare("SELECT id FROM usuario WHERE gerente = 1 AND ativo = 1 ORDER BY id")?;
            let gerentes: Vec<String> = st.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
            if gerentes.len() > GERENTES_SEM_ESCOLHER {
                return Err(Erro::campo("gerente", TEXTO_ESCOLHA_O_GERENTE));
            }
            gerentes.iter().flat_map(|g| com_cadeado(g)).collect()
        }
    };
    if candidatos.is_empty() {
        return Err(Erro::validacao(TEXTO_SEM_CONTA));
    }
    for id in candidatos {
        let Some(conta) = estado.conta(&id) else { continue };
        let Some((_, _, cadeados)) = &conta.cadeados else { continue };
        let Some(cadeado) = cadeados.de(Finalidade::Senha) else { continue };
        if let Ok(pacote) = loja::abrir(cadeado, senha, Finalidade::Senha, &raiz, &conta.chave) {
            let usuario_id = conta.usuario_id.clone();
            return Ok(AcaoDeGerente { pacote, conta: id, usuario_id, raiz, estado });
        }
    }
    Err(Erro::campo("senha", loja::TEXTO_NAO_ABRE))
}

/// Cria a conta de gerente de `usuario_id` (P5): a conta da ação cria, e a pessoa nova digitou `senha_nova`. Devolve
/// o id da conta nova.
pub fn criar_conta(conn: &Connection, acao: &AcaoDeGerente, usuario_id: &str, senha_nova: &str) -> Resultado<Resumo> {
    let raiz = &acao.raiz;
    let novo = acao.pacote.para_conta_nova()?;
    let par_novo = novo.par_conta()?;
    let chave_nova = publica_de(&par_novo);
    let cadeados = Cadeados::novo(vec![(
        Finalidade::Senha,
        loja::fechar(&novo, senha_nova, Finalidade::Senha, &raiz.loja_id, &chave_nova)?,
    )])
    .ok_or_else(|| Erro::Interno("o conjunto de cadeados da conta nova não confere".into()))?;
    let ponta = acao.estado.ponta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let par_criador = acao.pacote.par_conta()?;
    let criador = Criador { par: &par_criador, conta: acao.conta, ponta };
    let agora = tempo::agora();
    let criacao = Criacao::assinar(
        &novo.par_loja()?,
        &par_novo,
        Some(&criador),
        &raiz.loja_id,
        usuario_id,
        VAGAS_PADRAO,
        false,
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
    let conta = acao.estado.conta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let (_, _, atuais) =
        conta.cadeados.clone().ok_or_else(|| Erro::Interno("a conta que age não tem cadeados".into()))?;
    let senha = loja::fechar(&acao.pacote, senha_nova, Finalidade::Senha, &acao.raiz.loja_id, &conta.chave)?;
    let mut itens = vec![(Finalidade::Senha, senha)];
    if let Some(codigo) = atuais.de(Finalidade::Codigo) {
        itens.push((Finalidade::Codigo, codigo.clone()));
    }
    let cadeados = Cadeados::novo(itens).ok_or_else(|| Erro::Interno("o conjunto novo não confere".into()))?;
    let ponta = acao.estado.ponta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let evento =
        Evento::assinar(&acao.pacote.par_conta()?, acao.conta, ponta, CorpoEvento::Cadeados(cadeados), &tempo::agora());
    conferir_e_guardar(conn, acao, None, &evento, acao.conta)
}

/// Confere, pelas regras da chegada, que a conta `alvo` passa a valer com o conjunto do `evento` (e com a `criacao`,
/// se houver), e só então guarda.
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
    let vale = estado.conta(&alvo).and_then(|c| c.cadeados.as_ref()).is_some_and(|(_, r, _)| *r == evento.resumo());
    if !vale {
        return Err(Erro::Interno("a mudança da conta não confere".into()));
    }
    if let Some(c) = criacao {
        guardado::guardar_criacao(conn, c)?;
    }
    guardado::guardar_evento(conn, evento)?;
    Ok(())
}
