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
/// A conta já escolheu os 3 sucessores.
pub const TEXTO_SEM_SUCESSORES: &str = "Esta conta já escolheu os 3 sucessores que podia escolher.";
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

/// O usuário é gerente e está ativo pela `usuario`. 010 (T017): quem chama também exige uma conta que vale no estado (o
/// `abrir` só tenta as contas que valem, e o aperto confere a conta e o conjunto de cadeados). Assim um `gerente = 1`
/// forjado não abre nada sem conta. **Decisão técnica da T017, fora do desenho A** (o §7.2 previa ler só o estado;
/// parecer 77, B-10): a leitura da `usuario` fica como exigência **a mais** (nunca dá mais do que o estado), até a C
/// dar efeito à saída no estado (DA4): sem ela, quem deixou de ser gerente voltaria a agir (a guarda J1b da T019).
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
/// linha-raiz**, o caminho antigo (`usuarios::conferir_gerente_com_hash`). Com a linha-raiz ilegível, o erro sobe: nunca o
/// caminho antigo.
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

/// 010 (T017; desenho A §7.2, B-13): no máximo 4 contas tentadas por login (cada uma, uma derivação).
pub const CONTAS_NO_LOGIN: usize = 4;
/// 010 (T017; §7.2): o prefixo da chave **local** da `config` com a última conta de cada pessoa que entrou neste
/// computador (`login_ultima_conta:<usuario_id>` → o id da conta em hex).
pub const CHAVE_LEMBRADA_NO_LOGIN: &str = "login_ultima_conta:";
/// 010 (T017; §7.2, M-5 e B-22): a linha é de um gerente cuja conta (ou o primeiro conjunto de cadeados dela) ainda não
/// chegou a este computador. Não conta como senha errada.
pub const TEXTO_AINDA_NAO_CHEGOU: &str =
    "Este gerente ainda não chegou a este computador. Espere a troca de dados ou entre pelo computador onde ele foi criado.";
/// 010 (T017; §7.2, B-13, R10b): mais de 4 contas na mesma linha (só num ataque).
pub const TEXTO_CONTAS_DEMAIS: &str =
    "Há contas demais para esta pessoa. Peça a um gerente para conferir o cadastro em Usuários.";

/// 010 (T017; desenho A §7.2): o resultado do login de uma pessoa pelo cadeado. Não leva a senha nem a chave aberta.
#[derive(Debug, PartialEq, Eq)]
pub enum Login {
    /// Sem conta que vale e sem o marcador na linha: o caminho de hoje (o `senha_hash`, operador).
    PeloResumo,
    /// M-5 e B-22: a conta (ou os cadeados dela) ainda não chegou. Nunca conta como senha errada.
    AindaNaoChegou,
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

/// 010 (T017; desenho A §7.2): confere o login de `usuario_id` pelo cadeado. **Fora de qualquer transação** (as
/// derivações levam segundos). Uma linha com conta que vale nunca cai no caminho do `senha_hash`: a regra é a conta,
/// e não o marcador. Com a linha-raiz ilegível, o erro sobe (nunca o caminho antigo).
pub fn conferir_login(conn: &Connection, usuario_id: &str, senha: &str) -> Resultado<Login> {
    if !conn.is_autocommit() {
        return Err(Erro::Interno("o login não confere dentro de uma transação".into()));
    }
    let marcador: bool = conn
        .query_row(
            "SELECT senha_hash = ?2 FROM usuario WHERE id = ?1",
            rusqlite::params![usuario_id, crate::usuarios::MARCADOR_DE_GERENTE],
            |l| l.get(0),
        )
        .optional()?
        .unwrap_or(false);
    let sem_conta = if marcador { Login::AindaNaoChegou } else { Login::PeloResumo };
    let Some(raiz) = guardado::raiz(conn)? else { return Ok(sem_conta) };
    let estado = guardado::contas(conn, &raiz)?;
    let contas: Vec<_> = estado.contas_do_usuario(usuario_id).collect();
    if contas.is_empty() {
        // B-22 (6b): a criação da conta chegou e ainda não vale (o primeiro conjunto de cadeados não chegou). A linha
        // tem conta: nunca o `senha_hash`, mesmo sem o marcador (um banco da B). Só conta a criação assinada pela loja
        // (uma linha forjada sem a chave da loja não tira a entrada de um operador).
        let (criacoes, _, _) = guardado::criacoes_e_eventos(conn)?;
        if criacoes.iter().any(|c| c.usuario_id == usuario_id && c.confere_sem_o_criador(&raiz)) {
            return Ok(Login::AindaNaoChegou);
        }
        return Ok(sem_conta);
    }
    let contas_demais = contas.len() > CONTAS_NO_LOGIN;
    // Pelo id da conta, do menor para o maior (B-22: não pela data de criação, que quem cria assina).
    let mut com_cadeado: Vec<Resumo> = contas
        .iter()
        .filter(|c| c.cadeados.as_ref().is_some_and(|(_, _, cad)| cad.de(Finalidade::Senha).is_some()))
        .map(|c| c.id)
        .collect();
    if com_cadeado.is_empty() {
        return Ok(Login::AindaNaoChegou);
    }
    com_cadeado.sort();
    // A lembrada (a última que entrou neste computador) primeiro.
    let lembrada = crate::config::ler(conn, &format!("{CHAVE_LEMBRADA_NO_LOGIN}{usuario_id}"))?
        .and_then(|t| super::de_hex::<32>(&t))
        .filter(|l| com_cadeado.contains(l));
    if let Some(l) = lembrada {
        com_cadeado.retain(|c| *c != l);
        com_cadeado.insert(0, l);
    }
    com_cadeado.truncate(CONTAS_NO_LOGIN);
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
            drop(pacote);
            return Ok(Login::Abriu { conta: id, raiz: Box::new(raiz), evento: *evento, contas_demais });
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
    let mudou =
        || Erro::campo("senha", "Os dados da loja mudaram enquanto a senha era conferida. Digite a senha de novo.");
    if guardado::raiz(conn)?.as_ref() != Some(raiz) {
        return Err(mudou());
    }
    let estado = guardado::contas(conn, raiz)?;
    let vale = estado.conta(conta).filter(|c| c.usuario_id == usuario_id).and_then(|c| c.cadeados.as_ref());
    if !vale.is_some_and(|(_, e, _)| e == evento) {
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
/// o `senha_hash`, o caminho de operador).
pub fn versoes_da_senha(conn: &Connection, usuario_id: &str) -> Resultado<Option<Vec<String>>> {
    let Some(estado) = estado_em_memoria(conn)? else { return Ok(None) };
    let contas: Vec<_> = estado.contas_do_usuario(usuario_id).collect();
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
    let estado = guardado::contas(conn, &acao.raiz)?;
    conferir_tetos_em(&estado, &acao.conta, true)?;
    if ja_tem_conta_ativa(conn, &estado, usuario_id)? {
        return Err(Erro::validacao(TEXTO_JA_E_GERENTE));
    }
    let saldo = estado.saldo_da_ponta(&acao.conta).unwrap_or(0);
    if saldo == 0 {
        return Err(Erro::validacao(TEXTO_SEM_VAGAS));
    }
    criar(conn, acao, &estado, usuario_id, senha_nova, custo_da_criacao(saldo) - 1, false)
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
    let contas: Vec<Resumo> = estado.contas_do_usuario(usuario_id).map(|c| c.id).collect();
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
    let motivo = (quantos == 0).then(|| {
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
/// 010 (T017, B-5): anota, na chave local `minha_troca:<conta>`, o evento `cadeados` gravado (para o aviso "sua senha
/// nova não valeu"), na mesma transação.
pub fn trocar_senha(conn: &Connection, acao: &AcaoDeGerente, senha_nova: &str) -> Resultado<()> {
    let evento = trocar_senha_com(conn, acao, senha_nova, None, loja::fechar)?;
    crate::config::gravar(conn, &chave_minha_troca(&acao.conta), &super::hex(&evento))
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
    let Some(anotado) = crate::config::ler(conn, &chave_minha_troca(conta))?.and_then(|t| super::de_hex::<32>(&t))
    else {
        return Ok(false);
    };
    let Some(estado) = estado_em_memoria(conn)? else { return Ok(false) };
    let Some((posicao_que_vale, que_vale, _)) = estado.conta(conta).and_then(|c| c.cadeados.as_ref()) else {
        return Ok(false);
    };
    if *que_vale == anotado {
        return Ok(false);
    }
    // Parecer 111, M-1 (T023): a troca anotada aqui é uma ancestral da que vale (outro computador trocou de novo
    // depois dela, a partir dela): não "perdeu" nada, foi seguida. Sobe pela corrente da conta (`anterior`) a partir da
    // que vale; a corrente de uma conta é curta (o teto de mudanças), e o laço tem um limite.
    let alvo = super::hex(&anotado);
    let da_conta = super::hex(conta);
    let mut atual = super::hex(que_vale);
    for _ in 0..4096 {
        let anterior: Option<String> = conn
            .query_row("SELECT anterior FROM conta_evento WHERE resumo = ?1 AND conta = ?2", [&atual, &da_conta], |l| {
                l.get(0)
            })
            .optional()?;
        match anterior {
            Some(a) if a == alvo => return Ok(false),
            Some(a) if a != atual => atual = a,
            _ => break,
        }
    }
    let posicao: Option<u32> = conn
        .query_row("SELECT posicao FROM conta_evento WHERE resumo = ?1", [super::hex(&anotado)], |l| l.get(0))
        .optional()?;
    Ok(posicao.is_some_and(|p| p <= *posicao_que_vale))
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
    let [um, dois] = senhas.map(|senha| {
        let cad = loja::fechar(&acao.pacote, senha, Finalidade::Senha, &acao.raiz.loja_id, &chave).unwrap();
        let corpo = CorpoEvento::Cadeados(Cadeados::novo(vec![(Finalidade::Senha, cad)]).unwrap());
        let e = Evento::assinar(&acao.pacote.par_conta().unwrap(), acao.conta, ponta, corpo, &tempo::agora());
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
    crate::config::gravar(conn, &chave_minha_troca(conta), &super::hex(evento)).unwrap();
}

/// 010 (T017, B-5): as contas de `usuario_id` cuja troca de senha feita aqui não valeu (para o login e o Início).
pub fn senha_nova_nao_valeu_de(conn: &Connection, usuario_id: &str) -> Resultado<bool> {
    let Some(estado) = estado_em_memoria(conn)? else { return Ok(false) };
    for c in estado.contas_do_usuario(usuario_id) {
        if senha_nova_nao_valeu(conn, &c.id)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 010 (T019): o [`trocar_senha`] com o cadeado da senha fechado pelos parâmetros do programa (a loja que os testes
/// montam e o programa abre, nos roteiros de tela). Só nos testes.
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn trocar_senha_para_o_programa(conn: &Connection, acao: &AcaoDeGerente, senha_nova: &str) -> Resultado<()> {
    trocar_senha_com(conn, acao, senha_nova, None, loja::fechar_para_o_programa).map(|_| ())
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
    trocar_senha_com(conn, acao, senha, Some(codigo), loja::fechar_para_o_programa).map(|_| ())
}

fn trocar_senha_com(
    conn: &Connection,
    acao: &AcaoDeGerente,
    senha_nova: &str,
    codigo_de_novo: Option<&str>,
    fechar: fn(&Pacote, &str, Finalidade, &str, &super::Chave) -> Resultado<loja::Cadeado>,
) -> Resultado<Resumo> {
    // T015 (P6; B-12): o estado e a ponta relidos dentro da transação de quem chama.
    let estado = guardado::contas(conn, &acao.raiz)?;
    conferir_tetos_em(&estado, &acao.conta, false)?;
    let conta = estado.conta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let (_, _, atuais) =
        conta.cadeados.clone().ok_or_else(|| Erro::Interno("a conta que age não tem cadeados".into()))?;
    let senha = fechar(&acao.pacote, senha_nova, Finalidade::Senha, &acao.raiz.loja_id, &conta.chave)?;
    let mut itens = vec![(Finalidade::Senha, senha)];
    if let Some(texto) = codigo_de_novo {
        itens.push((
            Finalidade::Codigo,
            fechar(&acao.pacote, texto, Finalidade::Codigo, &acao.raiz.loja_id, &conta.chave)?,
        ));
    } else if let Some(codigo) = atuais.de(Finalidade::Codigo) {
        itens.push((Finalidade::Codigo, codigo.clone()));
    }
    let cadeados = Cadeados::novo(itens).ok_or_else(|| Erro::Interno("o conjunto novo não confere".into()))?;
    let ponta = estado.ponta(&acao.conta).ok_or_else(|| Erro::Interno("a conta que age não vale".into()))?;
    let evento =
        Evento::assinar(&acao.pacote.par_conta()?, acao.conta, ponta, CorpoEvento::Cadeados(cadeados), &tempo::agora());
    conferir_e_guardar(conn, acao, None, &evento, acao.conta)?;
    Ok(evento.resumo())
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
    // 010 (T018; desenho A §8.2): o passo único depois de toda ação local de gerente.
    guardado::refazer_usuarios(conn, &estado)?;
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

    /// 010 (T017; desenho A §7.5, item 7; B-13, B-22): 6 contas na mesma linha. O login faz no máximo 4 derivações,
    /// tenta a lembrada primeiro e depois pela ordem do id, e avisa das contas demais. A senha certa da 6ª pelo id (fora
    /// das 4) não entra.
    #[test]
    fn t017_o_login_tenta_no_maximo_4_contas() {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let bia = gerente_sem_conta(&b, "Bia", "2222");
        let ac = abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let mut contas = Vec::new();
        for n in 0..6 {
            let estado = guardado::contas(&b.conn, &ac.raiz).unwrap();
            let senha = format!("senha-da-bia-{n}");
            contas.push((criar(&b.conn, &ac, &estado, &bia, &senha, 0, false).unwrap(), senha));
        }
        contas.sort();
        derivacoes::tirar();
        assert_eq!(conferir_login(&b.conn, &bia, "errada").unwrap(), Login::Errada { contas_demais: true });
        assert_eq!(derivacoes::tirar().len(), CONTAS_NO_LOGIN, "no máximo 4 derivações");
        // Pela ordem do id: a 2ª conta abre na 2ª derivação.
        let Login::Abriu { conta, contas_demais, .. } = conferir_login(&b.conn, &bia, &contas[1].1).unwrap() else {
            panic!("a 2ª conta abre")
        };
        assert_eq!((conta, contas_demais), (contas[1].0, true));
        assert_eq!(derivacoes::tirar().len(), 2, "pela ordem do id");
        // A 6ª pelo id fica fora das 4.
        assert_eq!(conferir_login(&b.conn, &bia, &contas[5].1).unwrap(), Login::Errada { contas_demais: true });
        derivacoes::tirar();
        // A lembrada vem primeiro, mesmo sendo a 6ª pelo id.
        crate::config::gravar(&b.conn, &format!("{CHAVE_LEMBRADA_NO_LOGIN}{bia}"), &super::super::hex(&contas[5].0))
            .unwrap();
        assert!(
            matches!(conferir_login(&b.conn, &bia, &contas[5].1).unwrap(), Login::Abriu { conta, .. } if conta == contas[5].0)
        );
        assert_eq!(derivacoes::tirar().len(), 1, "a lembrada primeiro");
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
        let bia = crate::usuarios::criar_gerente_da_beta(&b.conn, &b.dispositivo, "Bia", "bia-1234", true).unwrap().id;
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
        let dani =
            crate::usuarios::criar_gerente_da_beta(&b.conn, &b.dispositivo, "Dani", "dani-1234", true).unwrap().id;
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
