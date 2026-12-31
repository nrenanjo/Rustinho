//! 017 (T007; desenho v2 §4, v2.1 N-17, v2.2 A2): o código de recuperação de cada gerente, que pode ser trocado e serve
//! para entrar.
//!
//! - **Trocar** ([`preparar`] e [`gravar`]): o conjunto de cadeados novo traz o cadeado do código novo no lugar do antigo,
//!   num evento só. Quando ele chega a um computador, o código antigo deixa de valer ali; nunca valem dois. As cópias de
//!   segurança feitas antes continuam abrindo com o código da época.
//! - **Entrar** ([`abrir`]): o nome e o código abrem a conta do próprio gerente, que cria uma senha nova e recebe outro
//!   código. O nome que não existe, o código errado, quem saiu e o operador recebem a mesma resposta, com o mesmo trabalho.
//! - **Em mais de um computador ao mesmo tempo** ([`aviso`]): a regra do [`super::conjuntos`] escolhe o que vale. O código
//!   que perdeu nunca morre calado: a pessoa recebe outro na próxima entrada ou, quando o que vale já é um código novo
//!   (recebido em outro computador, e talvez já guardado), lê que vale aquele. Só não há aviso quando o código que vale foi
//!   criado por quem já conhecia o que perdeu: a tela dele disse que os de antes deixaram de valer.
//! - **Na entrada com a senha** ([`conferir_login`]): o gerente que ainda não tem código recebe o dele; e quem não chegou a
//!   anotar o último (o programa caiu com ele na tela) recebe outro, porque o código em claro não fica guardado.
//!
//! As senhas e o código são conferidos fora de qualquer transação (cada um é uma derivação), e a mudança já sai de lá
//! assinada: a [`gravar`] não abre chave nenhuma, só confere que nada mudou no meio.
//!
//! As marcas deste arquivo são chaves **locais** da `config` (fora do `registro::CONFIG_DA_LOJA`): não viajam, e nenhuma
//! leva o código nem o nome digitado.

use std::collections::BTreeSet;

use rusqlite::Connection;
use sha2::{Digest, Sha256};

use super::acao::{self, AcaoDeGerente, Login};
use super::conjuntos::{Conjunto, Conjuntos, Origem};
use super::contas::{EstadoDasContas, Evento};
use super::formato::Resumo;
use super::loja::{self, Cadeado, Finalidade, LinhaRaiz};
use super::{guardado, hex};
use crate::config;
use crate::erro::{Erro, Resultado};
use crate::{texto, usuarios};

/// O prefixo da marca do código que ainda não foi anotado (`codigo_mostrado:<conta em hex>` → o evento que o criou, em
/// hex). Sai com o "Anotei" ([`anotado`]).
pub const CHAVE_CODIGO_MOSTRADO: &str = "codigo_mostrado:";
/// O prefixo da marca do último código criado neste computador (`meu_codigo:<conta em hex>` → o evento, em hex), para
/// avisar quando ele não valeu ([`aviso`]). Depois que a pessoa entrou com o aviso na tela, leva também [`AVISADO`].
pub const CHAVE_MEU_CODIGO: &str = "meu_codigo:";
/// No fim da marca [`CHAVE_MEU_CODIGO`]: a pessoa já entrou uma vez com o aviso de que vale outro código.
const AVISADO: &str = "|avisado";
/// O prefixo do contador de erros do "entrar com o código", por nome digitado (`codigo_erros:<SHA-256 do nome>` →
/// `<erros>|<segundos do último>`). O nome vai embaralhado: quem trocar os campos digitaria o código ali.
pub const CHAVE_ERROS_DO_CODIGO: &str = "codigo_erros:";

/// Depois de tantos erros seguidos com o mesmo nome, a pessoa espera; cada erro a mais dobra a espera, até o teto.
pub const ERROS_SEM_ESPERA: u32 = 5;
/// O teto da espera, em segundos.
pub const ESPERA_MAXIMA: i64 = 300;
/// Um dia sem errar também recomeça a conta (e as marcas dos nomes que ninguém digita mais saem do banco).
const VALIDADE_DOS_ERROS: i64 = 24 * 60 * 60;

/// O que aparece junto do primeiro código de um gerente.
pub const TEXTO_PRIMEIRO_CODIGO: &str =
    "Este é o seu código de recuperação. Se um dia você esquecer a senha, ele deixa \
     você entrar e criar outra. Anote e guarde num lugar seguro:";
/// N-17: o programa caiu, ou foi fechado, com o código anterior na tela.
pub const TEXTO_CODIGO_NAO_ANOTADO: &str =
    "O último código não foi anotado, e todos os anteriores deixaram de valer. Anote este:";
/// M-6: a troca do código perdeu para outra mudança da mesma conta, e a pessoa entrou de novo.
pub const TEXTO_CODIGO_NO_LUGAR: &str =
    "Todos os seus códigos anteriores deixaram de valer, porque outra mudança desta \
     conta chegou junto. Anote este:";
/// R3: os mesmos, para quem tem outra conta de gerente no mesmo cadastro, com um código que continua valendo.
pub const TEXTO_CODIGO_NAO_ANOTADO_COM_OUTRA: &str =
    "O último código não foi anotado, e todos os anteriores desta conta deixaram de valer. O código da sua outra conta \
     de gerente continua valendo. Anote este:";
pub const TEXTO_CODIGO_NO_LUGAR_COM_OUTRA: &str =
    "Nesta conta, todos os códigos anteriores deixaram de valer, porque outra mudança dela chegou junto. O código da sua \
     outra conta de gerente continua valendo. Anote este:";
/// R1: o código que a pessoa pediu tira também um que ela recebeu em outro computador, e que a tela não chama de "anterior".
pub const TEXTO_CODIGO_PEDIDO_TIRA_TODOS: &str = "Todos os seus códigos anteriores deixaram de valer. Anote este:";
pub const TEXTO_CODIGO_PEDIDO_COM_OUTRA: &str =
    "Os códigos anteriores desta conta deixaram de valer. O código da sua outra conta de gerente continua valendo. \
     Anote este:";
/// M-6: a troca do código perdeu para outra mudança da mesma conta, com a sessão ainda aberta.
pub const TEXTO_CODIGO_NAO_VALEU: &str =
    "Seu código não valeu, porque outra mudança desta conta chegou junto. Entre de \
     novo para receber outro.";
/// O mesmo, para a conta que não recebe outro sozinha.
pub const TEXTO_CODIGO_NAO_VALEU_GERE_OUTRO: &str =
    "Seu código não valeu, porque outra mudança desta conta chegou junto. Se \
     precisar de um, gere um código novo em Minha senha.";
/// R1: o código criado neste computador perdeu para outro código novo, recebido em outro computador (pedido, ou gerado pelo
/// programa na entrada). A pessoa pode já ter guardado aquele: aqui o programa não o troca sozinho.
pub const TEXTO_VALE_O_OUTRO_CODIGO: &str =
    "O seu código criado neste computador e todos os de antes dele deixaram de valer. Vale o que você recebeu em outro \
     computador. Se você não o guardou, gere um código novo em Minha senha.";
/// O que a pessoa lê antes de pedir um código novo.
pub const TEXTO_ANTES_DE_GERAR: &str =
    "O código anterior deixa de valer neste programa. Mas quem tiver uma cópia antiga dos dados da loja ainda consegue \
     entrar nela com o código anterior. Se você acha que alguém viu o seu código, avise os outros gerentes.";
/// R3: o mesmo, para quem tem outra conta de gerente no mesmo cadastro, com um código que continua valendo.
pub const TEXTO_ANTES_DE_GERAR_COM_OUTRA: &str =
    "Você tem outra conta de gerente neste cadastro, e o código dela continua valendo: para trocar aquele também, entre \
     com a senha da outra conta e gere um código novo. O código anterior desta conta deixa de valer neste programa. Mas \
     quem tiver uma cópia antiga dos dados da loja ainda consegue entrar nela com o código anterior. Se você acha que \
     alguém viu o seu código, avise os outros gerentes.";
/// Junto do código novo de quem entrou com o anterior. R1: diz também que os de antes deixaram de valer.
pub const TEXTO_SENHA_NOVA_VALE: &str =
    "Pronto. Sua senha nova já vale, e todos os seus códigos anteriores deixaram de valer. Anote o seu código novo:";
pub const TEXTO_SENHA_NOVA_VALE_COM_OUTRA: &str =
    "Pronto. Sua senha nova já vale, e todos os códigos anteriores desta conta deixaram de valer. O código da sua outra \
     conta de gerente continua valendo. Anote o seu código novo:";
/// A senha nova já foi gravada, e só a entrada não terminou.
pub const TEXTO_ENTRE_COM_A_SENHA_NOVA: &str = "Pronto. Sua senha nova já vale. Entre com ela para continuar.";
/// K9: a mesma resposta para o nome que não existe, o código errado, quem saiu, quem está inativo e o operador.
pub const TEXTO_NOME_E_CODIGO: &str = "Esse nome e esse código não conferem. Confira as letras e tente de novo.";
/// O código confere, mas a conta não aceita mais mudanças. [morre com o doc 24]
pub const TEXTO_CODIGO_SEM_MUDANCAS: &str =
    "O código confere, mas esta conta já usou todas as mudanças e não aceita uma \
     senha nova. Fale com outro gerente da loja.";

/// Por que um código novo aparece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motivo {
    /// O primeiro desta conta.
    Primeiro,
    /// O anterior não chegou a ser anotado (N-17).
    NaoAnotado,
    /// O anterior perdeu para outra mudança da conta (M-6).
    NaoValeu,
    /// A pessoa pediu.
    Pedido,
    /// A pessoa entrou com o anterior e criou uma senha.
    SenhaNova,
}

impl Motivo {
    /// O que a janela do código diz antes dele. `outro_codigo`: a pessoa tem outra conta de gerente no mesmo cadastro, com
    /// um código que continua valendo. `tira_perdidos`: além do anterior, há códigos que perderam em outro computador e que
    /// ninguém lhe disse que não valem.
    fn texto(self, outro_codigo: bool, tira_perdidos: bool) -> &'static str {
        match (self, outro_codigo) {
            (Motivo::Primeiro, _) => TEXTO_PRIMEIRO_CODIGO,
            (Motivo::NaoAnotado, false) => TEXTO_CODIGO_NAO_ANOTADO,
            (Motivo::NaoAnotado, true) => TEXTO_CODIGO_NAO_ANOTADO_COM_OUTRA,
            (Motivo::NaoValeu, false) => TEXTO_CODIGO_NO_LUGAR,
            (Motivo::NaoValeu, true) => TEXTO_CODIGO_NO_LUGAR_COM_OUTRA,
            (Motivo::Pedido, false) if tira_perdidos => TEXTO_CODIGO_PEDIDO_TIRA_TODOS,
            (Motivo::Pedido, false) => "",
            (Motivo::Pedido, true) => TEXTO_CODIGO_PEDIDO_COM_OUTRA,
            (Motivo::SenhaNova, false) => TEXTO_SENHA_NOVA_VALE,
            (Motivo::SenhaNova, true) => TEXTO_SENHA_NOVA_VALE_COM_OUTRA,
        }
    }

    /// Só o que a pessoa pediu conta como mudança dela: o resto é o programa que gera, na entrada.
    fn origem(self) -> Origem {
        match self {
            Motivo::Pedido | Motivo::SenhaNova => Origem::Pessoa,
            Motivo::Primeiro | Motivo::NaoAnotado | Motivo::NaoValeu => Origem::Programa,
        }
    }
}

/// Um código novo pronto para gravar: a mudança já assinada e o código em claro, que só existe aqui até a tela mostrá-lo
/// uma vez. Sem `Debug`, para o código nunca ir parar num registro.
pub struct CodigoNovo {
    codigo: String,
    pub motivo: Motivo,
    pub usuario_id: String,
    pub conta: Resumo,
    outro_codigo: bool,
    tira_perdidos: bool,
    raiz: Box<LinhaRaiz>,
    /// O conjunto de cadeados que valia quando o novo foi feito.
    antes: Resumo,
    evento: Evento,
}

impl CodigoNovo {
    /// O código como a janela mostra.
    pub fn para_mostrar(&self) -> String {
        loja::formatar_codigo(&self.codigo)
    }

    /// O que a janela diz antes do código.
    pub fn texto(&self) -> &'static str {
        self.motivo.texto(self.outro_codigo, self.tira_perdidos)
    }

    /// O conjunto de cadeados novo (a "versão" da senha, para a avaliação dela).
    pub fn cadeados(&self) -> Resumo {
        self.evento.resumo()
    }

    fn troca_a_senha(&self) -> bool {
        self.motivo == Motivo::SenhaNova
    }
}

/// O cadeado do código que vale na `conta`.
fn codigo_que_vale<'a>(estado: &'a EstadoDasContas, conta: &Resumo) -> Option<&'a Cadeado> {
    let (_, _, cadeados) = estado.conta(conta)?.cadeados.as_ref()?;
    cadeados.de(Finalidade::Codigo)
}

/// A `conta` tem um código de recuperação valendo?
pub(crate) fn tem_codigo(estado: &EstadoDasContas, conta: &Resumo) -> bool {
    codigo_que_vale(estado, conta).is_some()
}

/// K1 (M-25, M-6): a conta é de um gerente que entra, nenhuma outra a substitui, e ela ainda não tem código.
pub fn precisa_de_codigo(estado: &EstadoDasContas, conta: &Resumo) -> bool {
    estado.conta_ativa(conta) && estado.senha_vigente(conta) && codigo_que_vale(estado, conta).is_none()
}

/// R3: a pessoa tem, no mesmo cadastro, outra conta de gerente que ainda entra e tem um código? Trocar o desta não cancela
/// aquele: só a senha da outra conta o troca.
fn outra_conta_com_codigo(estado: &EstadoDasContas, conta: &Resumo) -> bool {
    estado.conta(conta).is_some_and(|minha| {
        let mut outras =
            estado.contas_que_entram(&minha.usuario_id).filter(|c| c.id != *conta && estado.senha_vigente(&c.id));
        outras.any(|c| codigo_que_vale(estado, &c.id).is_some())
    })
}

pub const TEXTO_ULTIMA_MUDANCA: &str =
    "Esta é a última mudança da sua conta. Depois dela você não poderá trocar a senha nem gerar outro código. \
     Anote o novo código antes de fechar. Ele não aparecerá de novo.";

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Previa {
    texto: &'static str,
    outro_codigo: bool,
    pub ultima: &'static str,
    sem_mudancas: &'static str,
    pub revisao: String,
}

pub fn antes_de_gerar(estado: &EstadoDasContas, conta: &Resumo) -> Resultado<Previa> {
    let outro = outra_conta_com_codigo(estado, conta);
    let restantes = estado.mudancas_restantes(conta).ok_or_else(|| Erro::validacao(acao::TEXTO_OUTRA_MUDANCA))?;
    let (_, ponta) = estado.ponta(conta).ok_or_else(|| Erro::validacao(acao::TEXTO_OUTRA_MUDANCA))?;
    Ok(Previa {
        texto: if outro { TEXTO_ANTES_DE_GERAR_COM_OUTRA } else { TEXTO_ANTES_DE_GERAR },
        outro_codigo: outro,
        ultima: if restantes == 1 { TEXTO_ULTIMA_MUDANCA } else { "" },
        sem_mudancas: if restantes == 0 { super::contas::TEXTO_SEM_MUDANCAS } else { "" },
        revisao: hex(&ponta),
    })
}

pub fn antes_da_acao(acao: &AcaoDeGerente) -> Resultado<Previa> {
    antes_de_gerar(&acao.estado, &acao.conta)
}

/// O identificador público da alteração, sem o conteúdo do cartão.
pub fn versao_do_cartao(conn: &Connection, conta: &Resumo) -> Resultado<Option<Resumo>> {
    Ok(acao::estado_em_memoria(conn)?.and_then(|estado| acao::cadeados_atuais(&estado, conta)))
}

fn chave(prefixo: &str, conta: &Resumo) -> String {
    format!("{prefixo}{}", hex(conta))
}

/// Como ficaram os códigos de uma conta mudada em mais de um computador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Perda {
    /// Nada a dizer: o último código é o que vale.
    Nenhuma,
    /// O último código não vale, e o que vale (se há um) é de antes dele: a pessoa já tinha sido avisada de que aquele
    /// deixou de valer. Precisa de outro.
    PrecisaDeOutro,
    /// O código criado neste computador perdeu para um que a pessoa recebeu em outro, que não conhecia este. Ela pode já ter
    /// guardado aquele (o "Anotei" fica no computador onde ela o deu): ele nunca é trocado sozinho.
    ValeOOutro,
}

/// Tudo o que já tinha visto quem fez a mudança `de` da conta: o que vem antes dela na corrente e o que cada conjunto dali já
/// mostrava ter visto (depois que a conta mudou em mais de um computador, uma parte está no outro ramo).
fn conhecidos(conn: &Connection, conta: &Resumo, todos: &Conjuntos, de: &[Resumo]) -> Resultado<BTreeSet<Resumo>> {
    let mut conhece = BTreeSet::new();
    let mut abrir = de.to_vec();
    while let Some(r) = abrir.pop() {
        if conhece.contains(&r) {
            continue;
        }
        let mut ate_ele = acao::vieram_antes(conn, conta, &r)?;
        ate_ele.insert(r);
        abrir.extend(todos.com_resumo(&ate_ele).flat_map(|c| todos.vistos_por(c)));
        conhece.extend(ate_ele);
    }
    Ok(conhece)
}

/// Os conjuntos que criaram um código que não vale e que quem criou o que vale (`criou`) não tinha visto: ninguém disse à
/// pessoa que ele deixou de valer.
fn perdidos_sem_aviso<'a>(
    conn: &Connection,
    conta: &Resumo,
    todos: &Conjuntos<'a>,
    criou: Option<&Conjunto>,
) -> Resultado<Vec<&'a Conjunto>> {
    let mut perdidos: Vec<&Conjunto> = todos.com_codigo_novo().into_iter().map(|(c, _)| c).collect();
    if let Some(criou) = criou {
        perdidos.retain(|c| c.resumo != criou.resumo);
        if !perdidos.is_empty() {
            let conhece = conhecidos(conn, conta, todos, &[criou.resumo])?;
            perdidos.retain(|c| !conhece.contains(&c.resumo));
        }
    }
    Ok(perdidos)
}

/// O conjunto que criou o código que vale na `conta`.
fn criador_do_que_vale<'a>(estado: &EstadoDasContas, conta: &Resumo, todos: &Conjuntos<'a>) -> Option<&'a Conjunto> {
    codigo_que_vale(estado, conta).and_then(|c| todos.criador(Finalidade::Codigo, c))
}

/// M-6, R1 e R2: algum código desta conta perdeu para outra mudança? Olha todos, e não só os deste computador: quem recebeu
/// um código que não vale recebe outro em qualquer lugar onde entrar. Só não conta o que já tinha sido visto por quem criou o
/// que vale: aí a pessoa leu, junto do novo, que os de antes deixaram de valer. O lugar na corrente e a hora não dizem isso.
fn perda(conn: &Connection, conta: &Resumo, meu: Option<Resumo>) -> Resultado<Perda> {
    let Some(estado) = acao::estado_em_memoria(conn)? else { return Ok(Perda::Nenhuma) };
    let todos = Conjuntos::novo(estado.conjuntos(conta));
    let criou = criador_do_que_vale(&estado, conta, &todos);
    let mut perda = Perda::Nenhuma;
    for perdeu in perdidos_sem_aviso(conn, conta, &todos, criou)? {
        let Some(criou) = criou else { return Ok(Perda::PrecisaDeOutro) };
        if conhecidos(conn, conta, &todos, &[perdeu.resumo])?.contains(&criou.resumo) {
            return Ok(Perda::PrecisaDeOutro);
        }
        if meu == Some(perdeu.resumo) {
            perda = Perda::ValeOOutro;
        }
    }
    Ok(perda)
}

/// A marca do último código criado neste computador: (o evento dele, a pessoa já entrou uma vez com o aviso na tela).
fn meu_codigo(conn: &Connection, conta: &Resumo) -> Resultado<Option<(Resumo, bool)>> {
    let Some(marca) = config::ler(conn, &chave(CHAVE_MEU_CODIGO, conta))? else { return Ok(None) };
    let (evento, avisado) = marca.strip_suffix(AVISADO).map_or((marca.as_str(), false), |e| (e, true));
    Ok(super::de_hex::<32>(evento).map(|e| (e, avisado)))
}

/// A entrada gera outro código para esta conta sozinha, se ela precisar? Não para a que outra substituiu, nem quando só
/// resta uma mudança: sem outra, o código não criaria mais uma senha. [a parte das mudanças morre com o doc 24]
fn recebe_sozinha(estado: &EstadoDasContas, conta: &Resumo) -> bool {
    estado.conta_ativa(conta) && estado.mudancas_restantes(conta).unwrap_or(0) >= 2
}

/// O aviso a quem está com a sessão aberta: o código que a pessoa criou não vale. Só lê.
pub fn aviso(conn: &Connection, conta: &Resumo) -> Resultado<Option<&'static str>> {
    Ok(match perda(conn, conta, meu_codigo(conn, conta)?.map(|(e, _)| e))? {
        Perda::Nenhuma => None,
        Perda::ValeOOutro => Some(TEXTO_VALE_O_OUTRO_CODIGO),
        Perda::PrecisaDeOutro => {
            let sozinha = acao::estado_em_memoria(conn)?.is_some_and(|e| recebe_sozinha(&e, conta));
            Some(if sozinha { TEXTO_CODIGO_NAO_VALEU } else { TEXTO_CODIGO_NAO_VALEU_GERE_OUTRO })
        }
    })
}

/// A pessoa entrou com a `conta`, por uma tela que mostra o aviso de que vale o código de outro computador: ele fica nesta
/// sessão inteira e não volta na próxima entrada.
pub fn entrou(conn: &Connection, conta: &Resumo) -> Resultado<()> {
    let Some((meu, avisado)) = meu_codigo(conn, conta)? else { return Ok(()) };
    if perda(conn, conta, Some(meu))? != Perda::ValeOOutro {
        return Ok(());
    }
    let marca = chave(CHAVE_MEU_CODIGO, conta);
    if avisado {
        conn.execute("DELETE FROM config WHERE chave = ?1", [marca])?;
        return Ok(());
    }
    config::gravar(conn, &marca, &format!("{}{AVISADO}", hex(&meu)))
}

/// O gerente que acabou de abrir a conta com a senha precisa de um código novo?
fn motivo_na_entrada(conn: &Connection, acao: &AcaoDeGerente) -> Resultado<Option<Motivo>> {
    let (estado, conta) = (&acao.estado, &acao.conta);
    if !recebe_sozinha(estado, conta) {
        return Ok(None);
    }
    if perda(conn, conta, meu_codigo(conn, conta)?.map(|(e, _)| e))? == Perda::PrecisaDeOutro {
        return Ok(Some(Motivo::NaoValeu));
    }
    if precisa_de_codigo(estado, conta) {
        return Ok(Some(Motivo::Primeiro));
    }
    // A marca só fala do código que ainda vale: um trocado depois, em outro computador, já foi mostrado lá.
    let Some(mostrado) = config::ler(conn, &chave(CHAVE_CODIGO_MOSTRADO, conta))? else { return Ok(None) };
    let vale = codigo_que_vale(estado, conta);
    let nao_anotado =
        estado.conjuntos(conta).iter().any(|c| hex(&c.resumo) == mostrado && c.cadeados.de(Finalidade::Codigo) == vale);
    Ok(nao_anotado.then_some(Motivo::NaoAnotado))
}

/// O [`acao::conferir_login`] de uma tela que sabe mostrar o código: quando a senha abre uma conta que precisa de um, ele já
/// sai pronto para gravar. O código é um acréscimo: se não der para prepará-lo, a pessoa entra assim mesmo e o recebe na
/// próxima vez.
pub fn conferir_login(conn: &Connection, usuario_id: &str, senha: &str) -> Resultado<(Login, Option<CodigoNovo>)> {
    let mut novo = None;
    let login = acao::conferir_login_com(conn, usuario_id, senha, |aberta| {
        let feito = motivo_na_entrada(conn, aberta).and_then(|m| m.map(|m| assinar(conn, aberta, None, m)).transpose());
        novo = feito.unwrap_or_else(|e| {
            crate::registro::anotar(&format!("código de recuperação na entrada: {e}"));
            None
        });
    })?;
    Ok((login, novo))
}

/// Um código novo para a conta da ação (K2 e K3), com a `senha_nova` quando a pessoa entrou com o código anterior. Só o
/// próprio gerente (K4). Fora de qualquer transação: são uma ou duas derivações.
pub fn preparar(conn: &Connection, acao: &AcaoDeGerente, senha_nova: Option<&str>) -> Resultado<CodigoNovo> {
    if !acao.titular() {
        return Err(Erro::validacao(acao::TEXTO_SO_O_TITULAR_TEM_CODIGO));
    }
    acao::conferir_tetos_em(&acao.estado, &acao.conta, false)?;
    assinar(conn, acao, senha_nova, if senha_nova.is_some() { Motivo::SenhaNova } else { Motivo::Pedido })
}

/// Os códigos perdidos que quem faz um novo em cima do conjunto `antes` já viu, e que a corrente dele não mostra: o último de
/// cada ramo, a começar pelos mais adiante.
fn a_citar(conn: &Connection, acao: &AcaoDeGerente, todos: &Conjuntos, antes: Resumo) -> Resultado<Vec<Resumo>> {
    let ponta = acao.estado.ponta(&acao.conta).map(|(_, r)| r);
    let de: Vec<Resumo> = ponta.into_iter().chain([antes]).collect();
    let mut conhece = conhecidos(conn, &acao.conta, todos, &de)?;
    let mut citar = Vec::new();
    for (criou, _) in todos.com_codigo_novo().into_iter().rev() {
        if !conhece.contains(&criou.resumo) {
            conhece.extend(conhecidos(conn, &acao.conta, todos, &[criou.resumo])?);
            citar.push(criou.resumo);
        }
    }
    Ok(citar)
}

fn assinar(conn: &Connection, acao: &AcaoDeGerente, senha_nova: Option<&str>, motivo: Motivo) -> Resultado<CodigoNovo> {
    let codigo = loja::gerar_codigo()?;
    let antes = acao::cadeados_atuais(&acao.estado, &acao.conta)
        .ok_or_else(|| Erro::Interno("a conta que age não tem cadeados".into()))?;
    let todos = Conjuntos::novo(acao.estado.conjuntos(&acao.conta));
    let visto = a_citar(conn, acao, &todos, antes)?;
    let criou = criador_do_que_vale(&acao.estado, &acao.conta, &todos);
    let tira_perdidos = !perdidos_sem_aviso(conn, &acao.conta, &todos, criou)?.is_empty();
    let novo = Some((codigo.as_str(), visto.as_slice(), motivo.origem()));
    let evento = acao::assinar_cadeados(acao, &acao.estado, senha_nova, novo, loja::fechar_com_sal)?;
    Ok(CodigoNovo {
        codigo,
        motivo,
        usuario_id: acao.usuario_id.clone(),
        conta: acao.conta,
        outro_codigo: outra_conta_com_codigo(&acao.estado, &acao.conta),
        tira_perdidos,
        raiz: Box::new(acao.raiz.clone()),
        antes,
        evento,
    })
}

/// Grava o código novo, dentro da transação de quem chama. `false`: a conta mudou desde que ele foi preparado, e nada foi
/// gravado (quem chama confere de novo).
pub fn gravar(conn: &Connection, novo: &CodigoNovo) -> Resultado<bool> {
    if guardado::raiz(conn)?.as_ref() != Some(&*novo.raiz) {
        return Ok(false);
    }
    let estado = guardado::contas(conn, &novo.raiz)?;
    let ponta = (novo.evento.posicao - 1, novo.evento.anterior);
    if !estado.senha_vigente(&novo.conta)
        || acao::cadeados_atuais(&estado, &novo.conta) != Some(novo.antes)
        || estado.ponta(&novo.conta) != Some(ponta)
    {
        return Ok(false);
    }
    acao::conferir_tetos_em(&estado, &novo.conta, false)?;
    acao::conferir_e_guardar(conn, &novo.raiz, None, &novo.evento, novo.conta)?;
    let evento = hex(&novo.cadeados());
    config::gravar(conn, &chave(CHAVE_CODIGO_MOSTRADO, &novo.conta), &evento)?;
    config::gravar(conn, &chave(CHAVE_MEU_CODIGO, &novo.conta), &evento)?;
    if novo.troca_a_senha() {
        acao::anotar_troca(conn, &novo.conta, &novo.cadeados())?;
    }
    Ok(true)
}

/// O código que nasceu com a loja vai ser mostrado agora: até o "Anotei", vale a mesma regra dos outros (N-17).
pub fn vai_mostrar_o_da_criacao(conn: &Connection, conta: &Resumo) -> Resultado<()> {
    let Some(raiz) = guardado::raiz(conn)? else { return Ok(()) };
    match acao::cadeados_atuais(&guardado::contas(conn, &raiz)?, conta) {
        Some(evento) => config::gravar(conn, &chave(CHAVE_CODIGO_MOSTRADO, conta), &hex(&evento)),
        None => Ok(()),
    }
}

/// O "Anotei" (N-17): a pessoa guardou o código da `conta` que estava na tela.
pub fn anotado(conn: &Connection, conta: &Resumo) -> Resultado<()> {
    conn.execute("DELETE FROM config WHERE chave = ?1", [chave(CHAVE_CODIGO_MOSTRADO, conta)])?;
    Ok(())
}

/// As contas que o `nome` digitado pode abrir com o código: as de gerente que ainda entram, de uma pessoa ativa (K9; v2.2,
/// A2: nem a de quem saiu, nem o operador, que não tem conta). No máximo as do login (B-13).
fn contas_do_nome(conn: &Connection, estado: &EstadoDasContas, nome: &str) -> Resultado<Vec<Resumo>> {
    let nome = texto::normalizar(&texto::limpar(nome));
    let mut contas = Vec::new();
    for u in usuarios::listar(conn, true)? {
        if u.gerente && texto::normalizar(&u.nome) == nome {
            let com_codigo = |id: &Resumo| codigo_que_vale(estado, id).is_some();
            contas.extend(estado.conta_da_senha(&u.id).filter(com_codigo));
        }
    }
    contas.truncate(acao::CONTAS_NO_LOGIN);
    Ok(contas)
}

/// Confere o nome e o código (K3 e K9), **fora de qualquer transação**. `None` quando não conferem, seja qual for a causa:
/// sem nenhuma conta para tentar, o mesmo trabalho é feito com um cadeado que não abre, para o tempo da resposta não dizer
/// que o nome não existe.
pub fn abrir(conn: &Connection, nome: &str, codigo: &str) -> Resultado<Option<AcaoDeGerente>> {
    if !conn.is_autocommit() {
        return Err(Erro::Interno("o código não confere dentro de uma transação".into()));
    }
    // Um texto que não tem a forma do código nunca abre, mas dá o mesmo trabalho.
    let codigo = if loja::parece_codigo(codigo) { codigo } else { "" };
    let mut tentadas = 0;
    if let Some(raiz) = guardado::raiz(conn)? {
        let estado = guardado::contas(conn, &raiz)?;
        for id in contas_do_nome(conn, &estado, nome)? {
            let (Some(conta), Some(cadeado)) = (estado.conta(&id), codigo_que_vale(&estado, &id)) else { continue };
            tentadas += 1;
            #[cfg(test)]
            acao::derivacoes::anotar(!conn.is_autocommit());
            if let Ok(pacote) = loja::abrir(cadeado, codigo, Finalidade::Codigo, &raiz, &conta.chave) {
                let usuario_id = conta.usuario_id.clone();
                return Ok(Some(AcaoDeGerente::do_proprio(pacote, id, usuario_id, raiz, estado)));
            }
        }
    }
    if tentadas == 0 {
        #[cfg(test)]
        acao::derivacoes::anotar(!conn.is_autocommit());
        loja::tentar_sem_cadeado(codigo, Finalidade::Codigo)?;
    }
    Ok(None)
}

fn chave_dos_erros(nome: &str) -> String {
    let nome = texto::normalizar(&texto::limpar(nome));
    format!("{CHAVE_ERROS_DO_CODIGO}{}", hex(&Sha256::digest(nome.as_bytes())))
}

/// (os erros seguidos com este nome, há quantos segundos foi o último). O relógio que voltou não prende ninguém.
fn erros(conn: &Connection, nome: &str) -> Resultado<(u32, i64)> {
    let Some(valor) = config::ler(conn, &chave_dos_erros(nome))? else { return Ok((0, 0)) };
    let mut partes = valor.split('|').map(|p| p.parse::<i64>().unwrap_or(0));
    let (quantos, ultimo) = (partes.next().unwrap_or(0), partes.next().unwrap_or(0));
    let passou = usuarios::segundos_agora() - ultimo;
    if !(0..VALIDADE_DOS_ERROS).contains(&passou) {
        return Ok((0, 0));
    }
    Ok((u32::try_from(quantos).unwrap_or(0), passou))
}

/// A espera, em segundos, depois de tantos erros seguidos.
pub fn espera_depois_de(erros: u32) -> i64 {
    match erros.checked_sub(ERROS_SEM_ESPERA) {
        None => 0,
        Some(a_mais) => 2i64.checked_pow(a_mais).unwrap_or(ESPERA_MAXIMA).min(ESPERA_MAXIMA),
    }
}

/// Quantos segundos faltam para este nome tentar de novo (fica no banco: fechar o programa não zera).
pub fn falta_esperar(conn: &Connection, nome: &str) -> Resultado<i64> {
    let (quantos, passou) = erros(conn, nome)?;
    Ok((espera_depois_de(quantos) - passou).max(0))
}

/// A espera como a tela diz.
pub fn texto_da_espera(segundos: i64) -> String {
    let tempo = match segundos {
        1 => "1 segundo".to_string(),
        s if s < 60 => format!("{s} segundos"),
        60 => "1 minuto".to_string(),
        s => format!("{} minutos", (s + 59) / 60),
    };
    format!("Espere {tempo}, confira o nome e o código, e tente de novo.")
}

/// Mais um erro com este nome (exista ele ou não).
pub fn anotar_erro(conn: &Connection, nome: &str) -> Resultado<()> {
    let (quantos, _) = erros(conn, nome)?;
    let agora = usuarios::segundos_agora();
    conn.execute(
        "DELETE FROM config WHERE chave LIKE ?1 || '%' AND CAST(substr(valor, instr(valor, '|') + 1) AS INTEGER) <= ?2",
        rusqlite::params![CHAVE_ERROS_DO_CODIGO, agora - VALIDADE_DOS_ERROS],
    )?;
    config::gravar(conn, &chave_dos_erros(nome), &format!("{}|{agora}", quantos.saturating_add(1)))
}

/// O código conferiu: a conta dos erros deste nome recomeça.
pub fn limpar_erros(conn: &Connection, nome: &str) -> Resultado<()> {
    conn.execute("DELETE FROM config WHERE chave = ?1", [chave_dos_erros(nome)])?;
    Ok(())
}
