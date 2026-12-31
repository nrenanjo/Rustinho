//! 0.9.19 Beta, fase B (010, T003; doc 23 v15 §4.1, §4.5; desenho da fase B v6 §3.1, §3.2, E1, E11, F2, F9, G2, H9):
//! a chave da loja, a linha-raiz, o pacote e os cadeados, e o código de recuperação.
//!
//! - **A linha-raiz** ([`LinhaRaiz`]): a chave da loja, o `loja_id`, a conta do primeiro gerente e a chave pública das
//!   cópias, assinados pela chave da loja. A primeira que um computador fixa vale para sempre ([`comparar_raiz`]).
//! - **O pacote** ([`Pacote`], 96 bytes): a semente da chave da loja, a semente da chave própria da conta e o segredo das
//!   cópias. Só existe na memória, durante uma ação de gerente, e é zerado ao sair de cena.
//! - **Um cadeado** ([`Cadeado`], 141 bytes): o pacote cifrado com ChaCha20-Poly1305, com a chave tirada da senha (ou do
//!   código) pelo Argon2id de 64 MiB, 3 passadas e 1 linha ([`PARAMETROS_DO_CADEADO`]). O dado associado amarra o
//!   cadeado à loja, à conta (pela `chave_nova`, a pública própria; E1) e à finalidade ([`dado_associado`], H9).
//! - **"Abrir"** ([`abrir`]) confere as três chaves públicas do pacote contra a linha-raiz e a `chave_nova`.
//! - **O conjunto de cadeados** de uma conta ([`Cadeados`]) e o resumo dele ([`Cadeados::resumo`], F2 e G2).
//! - **O código de recuperação** ([`gerar_codigo`], [`normalizar_codigo`]): 20 caracteres de um alfabeto de 32 (100
//!   bits).

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::ChaCha20Poly1305;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::formato::{self, hex_fixo, Corpo, DominioBeta, Resumo, NENHUM};
use super::{aleatorio, apagar, Assinatura, Chave};
use crate::erro::{Erro, Resultado};

// ---------------------------------------------------------------------------
// A linha-raiz.
// ---------------------------------------------------------------------------

/// A versão da linha-raiz que este programa escreve e aceita.
pub const VERSAO_LINHA_RAIZ: u32 = 1;

/// A linha-raiz da loja (§3.1): uma por loja, assinada pela chave da loja.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinhaRaiz {
    pub versao: u32,
    #[serde(with = "hex_fixo")]
    pub chave_loja: Chave,
    pub loja_id: String,
    /// O id da conta do primeiro gerente: a única conta sem criador (D3).
    #[serde(with = "hex_fixo")]
    pub conta_primeira: Resumo,
    /// A chave pública (X25519) para a qual as cópias de segurança são cifradas (D5).
    #[serde(with = "hex_fixo")]
    pub publica_copias: Chave,
    pub criada_em: String,
    #[serde(with = "hex_fixo")]
    pub assinatura: Assinatura,
}

impl LinhaRaiz {
    /// Monta e assina a linha-raiz com a chave da loja.
    pub fn assinar(
        par_loja: &Ed25519KeyPair,
        loja_id: &str,
        conta_primeira: Resumo,
        publica_copias: Chave,
        criada_em: &str,
    ) -> LinhaRaiz {
        let mut l = LinhaRaiz {
            versao: VERSAO_LINHA_RAIZ,
            chave_loja: publica_de(par_loja),
            loja_id: loja_id.to_string(),
            conta_primeira,
            publica_copias,
            criada_em: criada_em.to_string(),
            assinatura: [0; 64],
        };
        l.assinatura = formato::assinar(par_loja, DominioBeta::LojaRaiz, &l.corpo());
        l
    }

    /// Os bytes canônicos (sem a assinatura).
    pub fn corpo(&self) -> Vec<u8> {
        Corpo::novo()
            .numero(self.versao)
            .fixo(&self.chave_loja)
            .texto(&self.loja_id)
            .fixo(&self.conta_primeira)
            .fixo(&self.publica_copias)
            .texto(&self.criada_em)
            .fim()
    }

    pub fn resumo(&self) -> Resumo {
        formato::resumo(DominioBeta::LojaRaiz, &self.corpo())
    }

    /// O formato e a assinatura conferem? Uma linha-raiz que não confere é descartada.
    pub fn valida(&self) -> bool {
        self.versao == VERSAO_LINHA_RAIZ
            && formato::uuid_valido(&self.loja_id)
            && formato::data_valida(&self.criada_em)
            && self.conta_primeira != NENHUM
            && formato::conferir(DominioBeta::LojaRaiz, &self.chave_loja, &self.corpo(), &self.assinatura)
    }
}

/// Uma linha-raiz que chegou, comparada com a fixada neste computador (§3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparacaoRaiz {
    /// A mesma: ignorada.
    Igual,
    /// A mesma chave da loja com outro conteúdo (outra chave das cópias, outra data): descartada e contada.
    MesmaChaveOutroConteudo,
    /// Outra chave da loja: é outra loja.
    OutraLoja,
}

/// Compara a linha-raiz que chegou com a fixada. A fixada vale para sempre.
pub fn comparar_raiz(fixada: &LinhaRaiz, chegou: &LinhaRaiz) -> ComparacaoRaiz {
    if fixada.chave_loja != chegou.chave_loja {
        ComparacaoRaiz::OutraLoja
    } else if fixada == chegou {
        ComparacaoRaiz::Igual
    } else {
        ComparacaoRaiz::MesmaChaveOutroConteudo
    }
}

/// A chave pública de um par Ed25519.
pub fn publica_de(par: &Ed25519KeyPair) -> Chave {
    let mut p = [0u8; 32];
    p.copy_from_slice(par.public_key().as_ref());
    p
}

// ---------------------------------------------------------------------------
// O pacote.
// ---------------------------------------------------------------------------

/// O tamanho do pacote: três segredos de 32 bytes.
pub const TAMANHO_PACOTE: usize = 96;

/// O pacote de uma conta (§3.2): a semente da chave da loja, a semente da chave própria e o segredo das cópias. Zerado
/// ao sair de cena (`Drop`); o par da `ring` que sai dele é largado no fim da ação.
pub struct Pacote([u8; TAMANHO_PACOTE]);

impl Drop for Pacote {
    fn drop(&mut self) {
        apagar(&mut self.0);
        #[cfg(test)]
        PACOTES_VIVOS.with(|c| c.set(c.get() - 1));
    }
}

// 010 (T017, desenho A §7.5 item 11): os pacotes vivos nesta linha de execução (todo pacote nasce pelo `Pacote::de`).
// Só nos testes.
#[cfg(test)]
thread_local!(static PACOTES_VIVOS: std::cell::Cell<i64> = const { std::cell::Cell::new(0) });

/// 010 (T017): quantos pacotes estão vivos nesta linha de execução. Só nos testes.
#[cfg(test)]
pub fn pacotes_vivos() -> i64 {
    PACOTES_VIVOS.with(|c| c.get())
}

impl std::fmt::Debug for Pacote {
    /// Nunca mostra os segredos.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pacote(…)")
    }
}

impl Pacote {
    /// O pacote do primeiro gerente, na criação da loja: as três partes sorteadas.
    pub fn novo() -> Resultado<Pacote> {
        Ok(Pacote::de(aleatorio::<TAMANHO_PACOTE>()?))
    }

    /// O único jeito de fazer um pacote (para a contagem dos vivos nos testes).
    fn de(bytes: [u8; TAMANHO_PACOTE]) -> Pacote {
        #[cfg(test)]
        PACOTES_VIVOS.with(|c| c.set(c.get() + 1));
        Pacote(bytes)
    }

    /// O pacote de uma conta nova da mesma loja: a mesma semente da loja e o mesmo segredo das cópias, e uma semente
    /// própria sorteada.
    pub fn para_conta_nova(&self) -> Resultado<Pacote> {
        let mut p = Pacote::de(self.0);
        let mut propria = aleatorio::<32>()?;
        p.0[32..64].copy_from_slice(&propria);
        apagar(&mut propria);
        Ok(p)
    }

    fn parte(&self, i: usize) -> &[u8] {
        &self.0[32 * i..32 * (i + 1)]
    }

    /// O par da chave da loja.
    pub fn par_loja(&self) -> Resultado<Ed25519KeyPair> {
        Ed25519KeyPair::from_seed_unchecked(self.parte(0))
            .map_err(|_| Erro::Interno("a chave da loja está estragada".into()))
    }

    /// O par da chave própria da conta.
    pub fn par_conta(&self) -> Resultado<Ed25519KeyPair> {
        Ed25519KeyPair::from_seed_unchecked(self.parte(1))
            .map_err(|_| Erro::Interno("a chave do gerente está estragada".into()))
    }

    /// O segredo das cópias (X25519).
    pub fn segredo_copias(&self) -> x25519_dalek::StaticSecret {
        let mut b = [0u8; 32];
        b.copy_from_slice(self.parte(2));
        let s = x25519_dalek::StaticSecret::from(b);
        apagar(&mut b);
        s
    }

    /// A chave pública das cópias (a da linha-raiz).
    pub fn publica_copias(&self) -> Chave {
        x25519_dalek::PublicKey::from(&self.segredo_copias()).to_bytes()
    }
}

// ---------------------------------------------------------------------------
// Os cadeados.
// ---------------------------------------------------------------------------

/// A versão do cadeado (o primeiro byte). A versão diz os parâmetros da derivação e da cifra.
pub const VERSAO_CADEADO: u8 = 1;
const TAMANHO_SAL: usize = 16;
/// O sal da derivação de um cadeado.
pub(super) type Sal = [u8; TAMANHO_SAL];
const TAMANHO_NONCE: usize = 12;
/// A versão (1), o sal (16), o nonce (12) e o pacote cifrado com a marca da cifra (96 + 16).
pub const TAMANHO_CADEADO: usize = 1 + TAMANHO_SAL + TAMANHO_NONCE + TAMANHO_PACOTE + 16;

/// Os parâmetros do Argon2id de um cadeado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParametrosArgon {
    pub memoria_kib: u32,
    pub passadas: u32,
    pub linhas: u32,
}

/// Os parâmetros de produção do cadeado da versão 1 (§3.2): **m = 64 MiB, t = 3, p = 1, fixos**. Ficam fora de qualquer
/// `cfg` (E11): mudar um número deixa todo cadeado já feito sem abrir.
pub const PARAMETROS_DO_CADEADO: ParametrosArgon = ParametrosArgon { memoria_kib: 64 * 1024, passadas: 3, linhas: 1 };

/// Nos testes (o recurso `ancoras-de-teste`, que todo teste liga, ou `cfg(test)`), a derivação é leve, para os testes
/// não levarem minutos. O programa se recusa a abrir compilado com o recurso.
#[cfg(any(test, feature = "ancoras-de-teste"))]
const PARAMETROS_EM_USO: ParametrosArgon = ParametrosArgon { memoria_kib: 8, passadas: 1, linhas: 1 };
#[cfg(not(any(test, feature = "ancoras-de-teste")))]
const PARAMETROS_EM_USO: ParametrosArgon = PARAMETROS_DO_CADEADO;

/// A finalidade de um cadeado: a senha do gerente ou o código de recuperação dele. A ordem (`Codigo` antes de `Senha`)
/// é a do resumo dos cadeados (F2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Finalidade {
    Codigo,
    Senha,
}

impl Finalidade {
    pub fn texto(self) -> &'static str {
        match self {
            Finalidade::Codigo => "codigo",
            Finalidade::Senha => "senha",
        }
    }
}

/// Um cadeado: 141 bytes (a versão, o sal, o nonce e o pacote cifrado).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Cadeado(#[serde(with = "hex_fixo")] pub [u8; TAMANHO_CADEADO]);

impl std::fmt::Debug for Cadeado {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cadeado(v{})", self.0[0])
    }
}

impl Cadeado {
    /// O sal (em claro: não é segredo).
    pub(super) fn sal(&self) -> &[u8] {
        &self.0[1..1 + TAMANHO_SAL]
    }
}

/// O dado associado da cifra (H9): `"rustinho/cadeado\0" || u8(versão) || campo(loja_id) || chave_nova ||
/// campo(finalidade)`. Um cadeado de outra loja, de outra conta ou de outra finalidade não abre.
pub fn dado_associado(versao: u8, loja_id: &str, chave_nova: &Chave, finalidade: Finalidade) -> Vec<u8> {
    let mut v = b"rustinho/cadeado\0".to_vec();
    v.push(versao);
    formato::campo(&mut v, loja_id.as_bytes());
    v.extend_from_slice(chave_nova);
    formato::campo(&mut v, finalidade.texto().as_bytes());
    v
}

/// A chave de 32 bytes tirada de `segredo` pelo Argon2id com os parâmetros `p`.
pub fn derivar_com(segredo: &[u8], sal: &[u8], p: ParametrosArgon) -> Resultado<[u8; 32]> {
    let parametros = argon2::Params::new(p.memoria_kib, p.passadas, p.linhas, Some(32))
        .map_err(|e| Erro::Interno(format!("parâmetros do cadeado inválidos: {e}")))?;
    #[cfg(test)]
    let numeros = [p.memoria_kib, p.passadas, p.linhas].map(u32::to_be_bytes).concat();
    #[cfg(test)]
    if let Some(k) = formato::conta_ja_feita(&[segredo, sal, &numeros]) {
        return Ok(k);
    }
    let a = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, parametros);
    let mut k = [0u8; 32];
    a.hash_password_into(segredo, sal, &mut k)
        .map_err(|e| Erro::Interno(format!("não foi possível derivar a chave do cadeado: {e}")))?;
    #[cfg(test)]
    formato::guardar_conta(&[segredo, sal, &numeros], k);
    Ok(k)
}

/// O segredo que vira chave: a senha como foi digitada, ou o código normalizado (H9).
fn segredo_de(texto: &str, finalidade: Finalidade) -> Vec<u8> {
    match finalidade {
        Finalidade::Senha => texto.as_bytes().to_vec(),
        Finalidade::Codigo => normalizar_codigo(texto).into_bytes(),
    }
}

/// Fecha o `pacote` num cadeado aberto por `texto` (a senha ou o código), para a conta de `chave_nova` na loja
/// `loja_id`. A derivação é demorada: quem chama roda fora da linha da tela.
pub fn fechar(
    pacote: &Pacote,
    texto: &str,
    finalidade: Finalidade,
    loja_id: &str,
    chave_nova: &Chave,
) -> Resultado<Cadeado> {
    fechar_com(pacote, texto, finalidade, loja_id, chave_nova, PARAMETROS_EM_USO, None)
}

/// 017 (T007): o [`fechar`] que aceita um `sal` já feito: o de um código de recuperação novo diz o que ele substituiu
/// ([`super::conjuntos`]). Sem ele, um sorteado.
pub(super) fn fechar_com_sal(
    pacote: &Pacote,
    texto: &str,
    finalidade: Finalidade,
    loja_id: &str,
    chave_nova: &Chave,
    sal: Option<Sal>,
) -> Resultado<Cadeado> {
    fechar_com(pacote, texto, finalidade, loja_id, chave_nova, PARAMETROS_EM_USO, sal)
}

/// 010 (T019): o [`fechar`] com os parâmetros do programa, mesmo nos testes. Só para a loja que os testes montam e o
/// programa abre (os roteiros de tela): com a derivação leve dos testes, o cadeado não abriria no programa.
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn fechar_para_o_programa(
    pacote: &Pacote,
    texto: &str,
    finalidade: Finalidade,
    loja_id: &str,
    chave_nova: &Chave,
) -> Resultado<Cadeado> {
    fechar_com(pacote, texto, finalidade, loja_id, chave_nova, PARAMETROS_DO_CADEADO, None)
}

/// 010 (T019): o [`abrir`] com os parâmetros do programa, mesmo nos testes (o teste do [`fechar_para_o_programa`]).
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn abrir_no_programa(
    cadeado: &Cadeado,
    texto: &str,
    finalidade: Finalidade,
    raiz: &LinhaRaiz,
    chave_nova: &Chave,
) -> Resultado<Pacote> {
    abrir_com(cadeado, texto, finalidade, raiz, chave_nova, PARAMETROS_DO_CADEADO)
}

fn fechar_com(
    pacote: &Pacote,
    texto: &str,
    finalidade: Finalidade,
    loja_id: &str,
    chave_nova: &Chave,
    parametros: ParametrosArgon,
    sal: Option<Sal>,
) -> Resultado<Cadeado> {
    let sal = sal.map_or_else(aleatorio::<TAMANHO_SAL>, Ok)?;
    let nonce = aleatorio::<TAMANHO_NONCE>()?;
    let mut segredo = segredo_de(texto, finalidade);
    let chave = derivar_com(&segredo, &sal, parametros);
    apagar(&mut segredo);
    let mut chave = chave?;
    let aad = dado_associado(VERSAO_CADEADO, loja_id, chave_nova, finalidade);
    let cifrado = ChaCha20Poly1305::new_from_slice(&chave)
        .map_err(|_| Erro::Interno("chave inválida".into()))
        .and_then(|cifra| {
            cifra
                .encrypt(&nonce.into(), Payload { msg: &pacote.0, aad: &aad })
                .map_err(|_| Erro::Interno("não foi possível fechar o cadeado".into()))
        });
    apagar(&mut chave);
    let cifrado = cifrado?;
    let mut c = [0u8; TAMANHO_CADEADO];
    c[0] = VERSAO_CADEADO;
    c[1..1 + TAMANHO_SAL].copy_from_slice(&sal);
    c[1 + TAMANHO_SAL..1 + TAMANHO_SAL + TAMANHO_NONCE].copy_from_slice(&nonce);
    c[1 + TAMANHO_SAL + TAMANHO_NONCE..].copy_from_slice(&cifrado);
    Ok(Cadeado(c))
}

/// O texto quando o cadeado não abre (a senha errada, ou um cadeado de outra conta).
pub const TEXTO_NAO_ABRE: &str = "A senha não confere.";

/// Abre o cadeado com `texto` e confere as três chaves públicas do pacote: a da loja contra `chave_loja` (a da
/// linha-raiz), a própria contra `chave_nova` (a da conta) e a das cópias contra `publica_copias` (a da linha-raiz).
/// Se não baterem, recusa (§3.2).
pub fn abrir(
    cadeado: &Cadeado,
    texto: &str,
    finalidade: Finalidade,
    raiz: &LinhaRaiz,
    chave_nova: &Chave,
) -> Resultado<Pacote> {
    abrir_com(cadeado, texto, finalidade, raiz, chave_nova, PARAMETROS_EM_USO)
}

fn abrir_com(
    cadeado: &Cadeado,
    texto: &str,
    finalidade: Finalidade,
    raiz: &LinhaRaiz,
    chave_nova: &Chave,
    parametros: ParametrosArgon,
) -> Resultado<Pacote> {
    let c = &cadeado.0;
    if c[0] != VERSAO_CADEADO {
        return Err(Erro::validacao(TEXTO_NAO_ABRE));
    }
    let sal = &c[1..1 + TAMANHO_SAL];
    let mut nonce = [0u8; TAMANHO_NONCE];
    nonce.copy_from_slice(&c[1 + TAMANHO_SAL..1 + TAMANHO_SAL + TAMANHO_NONCE]);
    let cifrado = &c[1 + TAMANHO_SAL + TAMANHO_NONCE..];
    let mut segredo = segredo_de(texto, finalidade);
    let chave = derivar_com(&segredo, sal, parametros);
    apagar(&mut segredo);
    let mut chave = chave?;
    let aad = dado_associado(VERSAO_CADEADO, &raiz.loja_id, chave_nova, finalidade);
    let aberto = ChaCha20Poly1305::new_from_slice(&chave)
        .ok()
        .and_then(|cifra| cifra.decrypt(&nonce.into(), Payload { msg: cifrado, aad: &aad }).ok());
    apagar(&mut chave);
    let Some(mut aberto) = aberto else {
        return Err(Erro::validacao(TEXTO_NAO_ABRE));
    };
    if aberto.len() != TAMANHO_PACOTE {
        apagar(&mut aberto);
        return Err(Erro::validacao(TEXTO_NAO_ABRE));
    }
    let mut p = Pacote::de([0; TAMANHO_PACOTE]);
    p.0.copy_from_slice(&aberto);
    apagar(&mut aberto);
    let confere = publica_de(&p.par_loja()?) == raiz.chave_loja
        && publica_de(&p.par_conta()?) == *chave_nova
        && p.publica_copias() == raiz.publica_copias;
    if !confere {
        return Err(Erro::Interno("o cadeado abriu, mas as chaves dele não são as desta loja".into()));
    }
    Ok(p)
}

/// 017 (T007; desenho v2 §4.1): o mesmo trabalho de tentar abrir um cadeado, quando não há nenhum para tentar. Assim o tempo
/// da resposta não diz que o nome digitado não existe.
pub(super) fn tentar_sem_cadeado(texto: &str, finalidade: Finalidade) -> Resultado<()> {
    let mut segredo = segredo_de(texto, finalidade);
    let chave = derivar_com(&segredo, &aleatorio::<TAMANHO_SAL>()?, PARAMETROS_EM_USO);
    apagar(&mut segredo);
    apagar(&mut chave?);
    Ok(())
}

/// O máximo de cadeados num conjunto (o da senha e o do código).
pub const CADEADOS_MAXIMOS: usize = 2;

/// Um conjunto de cadeados válido (F2): de 1 a 2, finalidades únicas, a `senha` obrigatória, cada um da versão 1, em
/// ordem de finalidade (o código antes da senha).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<ItemCadeado>", into = "Vec<ItemCadeado>")]
pub struct Cadeados(Vec<(Finalidade, Cadeado)>);

/// Um cadeado com a finalidade, como viaja no JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemCadeado {
    pub finalidade: Finalidade,
    pub cadeado: Cadeado,
}

impl Cadeados {
    /// O conjunto, se ele for válido (F2). A ordem de entrada não importa; a saída fica em ordem de finalidade.
    pub fn novo(mut itens: Vec<(Finalidade, Cadeado)>) -> Option<Cadeados> {
        itens.sort_by_key(|(f, _)| *f);
        let finalidades_unicas = itens.windows(2).all(|w| w[0].0 < w[1].0);
        let ok = !itens.is_empty()
            && itens.len() <= CADEADOS_MAXIMOS
            && finalidades_unicas
            && itens.iter().any(|(f, _)| *f == Finalidade::Senha)
            && itens.iter().all(|(_, c)| c.0[0] == VERSAO_CADEADO);
        ok.then_some(Cadeados(itens))
    }

    pub fn itens(&self) -> &[(Finalidade, Cadeado)] {
        &self.0
    }

    /// O cadeado de uma finalidade.
    pub fn de(&self, finalidade: Finalidade) -> Option<&Cadeado> {
        self.0.iter().find(|(f, _)| *f == finalidade).map(|(_, c)| c)
    }

    /// Os bytes canônicos do conjunto, como entram no corpo de um evento `cadeados`.
    pub fn corpo(&self) -> Vec<u8> {
        let mut v = (self.0.len() as u32).to_be_bytes().to_vec();
        for (f, c) in &self.0 {
            formato::campo(&mut v, f.texto().as_bytes());
            v.extend_from_slice(&c.0);
        }
        v
    }

    /// O `resumo_cadeados` da criação (F2, G2, H9): SHA-256 de `rustinho/conta/cadeados\0 || u32(quantidade) || para
    /// cada cadeado, em ordem de finalidade: campo(finalidade) || os 141 bytes`, **sem** o prefixo `rustinho/resumo\0`.
    pub fn resumo(&self) -> Resumo {
        let mut h = Sha256::new();
        h.update(formato::DOMINIO_CADEADOS);
        h.update(self.corpo());
        h.finalize().into()
    }
}

impl TryFrom<Vec<ItemCadeado>> for Cadeados {
    type Error = &'static str;
    fn try_from(v: Vec<ItemCadeado>) -> Result<Self, Self::Error> {
        // Uma lista fora de ordem é descartada (§3.0): a ordem que chega tem de ser a canônica.
        if !v.windows(2).all(|w| w[0].finalidade < w[1].finalidade) {
            return Err("cadeados fora de ordem");
        }
        Cadeados::novo(v.into_iter().map(|i| (i.finalidade, i.cadeado)).collect())
            .ok_or("conjunto de cadeados inválido")
    }
}

impl From<Cadeados> for Vec<ItemCadeado> {
    fn from(c: Cadeados) -> Self {
        c.0.into_iter().map(|(finalidade, cadeado)| ItemCadeado { finalidade, cadeado }).collect()
    }
}

// ---------------------------------------------------------------------------
// O código de recuperação.
// ---------------------------------------------------------------------------

/// O alfabeto do código (32 símbolos, 5 bits cada): os algarismos e as letras sem I, L, O e U, que se confundem com 1,
/// 0 e V.
pub const ALFABETO_CODIGO: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// O tamanho do código: 20 caracteres, 100 bits (doc 23 §4.5).
pub const TAMANHO_CODIGO: usize = 20;

/// Um código de recuperação novo (só o próprio gerente o vê).
pub fn gerar_codigo() -> Resultado<String> {
    let sorteio = aleatorio::<TAMANHO_CODIGO>()?;
    // 256 é múltiplo de 32: o resto da divisão não favorece nenhum símbolo.
    Ok(sorteio.iter().map(|b| ALFABETO_CODIGO[usize::from(b % 32)] as char).collect())
}

/// O código como a pessoa digitou, na forma que vira chave (H9): maiúsculas, sem espaços nem hífens. As letras que não
/// existem no alfabeto e se confundem com algarismos (O, I, L) viram o algarismo (0, 1, 1): quem lê o código no papel
/// e digita "O" no lugar de "0" não fica de fora.
pub fn normalizar_codigo(texto: &str) -> String {
    texto
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            m => m,
        })
        .collect()
}

/// O texto tem a forma do código (20 caracteres do alfabeto, depois de normalizado)? Só nesse caso o cadeado do código
/// é tentado (G4).
pub fn parece_codigo(texto: &str) -> bool {
    let n = normalizar_codigo(texto);
    n.len() == TAMANHO_CODIGO && n.bytes().all(|b| ALFABETO_CODIGO.contains(&b))
}

/// T024c (S2-g, D34 da 016): o tamanho de cada grupo do código mostrado. A janelinha não pede para digitar o código,
/// então ele aparece em grupos de 4, mais fáceis de anotar à mão.
pub const GRUPO_DO_CODIGO: usize = 4;
const _: () = assert!(TAMANHO_CODIGO.is_multiple_of(GRUPO_DO_CODIGO), "o código se divide em grupos inteiros");

/// O código em 5 grupos de 4, para mostrar ("XXXX-XXXX-XXXX-XXXX-XXXX"). Quem anotou em grupos de 5 (as devs de antes)
/// continua entrando: o `normalizar_codigo` tira os hífens.
pub fn formatar_codigo(codigo: &str) -> String {
    let n = normalizar_codigo(codigo);
    n.as_bytes().chunks(GRUPO_DO_CODIGO).map(|g| String::from_utf8_lossy(g).into_owned()).collect::<Vec<_>>().join("-")
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;

    pub(crate) const LOJA: &str = "0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
    pub(crate) const DATA: &str = "2026-11-28T12:00:00-03:00";

    /// Uma loja de teste: o pacote do primeiro gerente e a linha-raiz (com uma conta primeira qualquer).
    pub(crate) fn loja_de_teste(conta_primeira: Resumo) -> (Pacote, LinhaRaiz) {
        let p = Pacote::novo().unwrap();
        let raiz = LinhaRaiz::assinar(&p.par_loja().unwrap(), LOJA, conta_primeira, p.publica_copias(), DATA);
        (p, raiz)
    }

    #[test]
    fn a_linha_raiz_confere_e_qualquer_mudanca_a_derruba() {
        let (_p, raiz) = loja_de_teste([5; 32]);
        assert!(raiz.valida());
        let json = serde_json::to_string(&raiz).unwrap();
        let volta: LinhaRaiz = serde_json::from_str(&json).unwrap();
        assert_eq!(volta, raiz);
        let mudancas: [fn(&mut LinhaRaiz); 7] = [
            |r| r.versao = 2,
            |r| r.loja_id = "0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5c".into(),
            |r| r.conta_primeira = [6; 32],
            |r| r.publica_copias = [7; 32],
            |r| r.criada_em = "2027-11-28T12:00:00-03:00".into(),
            |r| r.assinatura[0] ^= 1,
            |r| r.chave_loja = [8; 32],
        ];
        for m in mudancas {
            let mut r = raiz.clone();
            m(&mut r);
            assert!(!r.valida(), "uma linha-raiz mudada não confere: {r:?}");
        }
        // Sem a conta primeira, com o `loja_id` fora da forma ou a data inválida: não vale, mesmo assinada.
        let p = Pacote::novo().unwrap();
        for (loja, conta, data) in [(LOJA, NENHUM, DATA), ("loja", [5; 32], DATA), (LOJA, [5; 32], "ontem")] {
            assert!(!LinhaRaiz::assinar(&p.par_loja().unwrap(), loja, conta, [1; 32], data).valida());
        }
        // Um campo a mais no JSON é recusado (o corpo não o cobriria).
        let mais = json.replacen('{', "{\"extra\":1,", 1);
        assert!(serde_json::from_str::<LinhaRaiz>(&mais).is_err());
    }

    /// §3.1 e D3: a primeira linha-raiz vale para sempre; a de mesma chave com outro conteúdo (uma data futura) é
    /// descartada; outra chave é outra loja.
    #[test]
    fn a_linha_raiz_fixada_vale_para_sempre() {
        let (p, raiz) = loja_de_teste([5; 32]);
        assert_eq!(comparar_raiz(&raiz, &raiz.clone()), ComparacaoRaiz::Igual);
        let futura =
            LinhaRaiz::assinar(&p.par_loja().unwrap(), LOJA, [5; 32], p.publica_copias(), "2099-01-01T00:00:00Z");
        assert!(futura.valida());
        assert_eq!(comparar_raiz(&raiz, &futura), ComparacaoRaiz::MesmaChaveOutroConteudo);
        let (_q, outra) = loja_de_teste([5; 32]);
        assert_eq!(comparar_raiz(&raiz, &outra), ComparacaoRaiz::OutraLoja);
    }

    #[test]
    fn o_cadeado_tem_141_bytes_e_abre_so_com_o_que_o_fechou() {
        assert_eq!(TAMANHO_CADEADO, 141);
        let (p, raiz) = loja_de_teste([5; 32]);
        let chave_nova = publica_de(&p.par_conta().unwrap());
        let c = fechar(&p, "senha boa", Finalidade::Senha, LOJA, &chave_nova).unwrap();
        assert_eq!(c.0[0], VERSAO_CADEADO);
        let aberto = abrir(&c, "senha boa", Finalidade::Senha, &raiz, &chave_nova).unwrap();
        assert_eq!(aberto.0, p.0);
        let recusa = |r: Resultado<Pacote>| r.err().map(|e| e.to_string()).unwrap_or_default();
        assert_eq!(recusa(abrir(&c, "senha ruim", Finalidade::Senha, &raiz, &chave_nova)), TEXTO_NAO_ABRE);
        assert_eq!(
            recusa(abrir(&c, "senha boa", Finalidade::Codigo, &raiz, &chave_nova)),
            TEXTO_NAO_ABRE,
            "outra finalidade"
        );
        assert_eq!(recusa(abrir(&c, "senha boa", Finalidade::Senha, &raiz, &[3; 32])), TEXTO_NAO_ABRE, "outra conta");
        let mut outra_loja = raiz.clone();
        outra_loja.loja_id = "0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5c".into();
        assert_eq!(recusa(abrir(&c, "senha boa", Finalidade::Senha, &outra_loja, &chave_nova)), TEXTO_NAO_ABRE);
        let mut mexido = c.clone();
        mexido.0[140] ^= 1;
        assert_eq!(recusa(abrir(&mexido, "senha boa", Finalidade::Senha, &raiz, &chave_nova)), TEXTO_NAO_ABRE);
        let mut versao = c.clone();
        versao.0[0] = 2;
        assert_eq!(recusa(abrir(&versao, "senha boa", Finalidade::Senha, &raiz, &chave_nova)), TEXTO_NAO_ABRE);
    }

    /// §3.2: o "abrir" confere as três públicas do pacote. Um pacote de outra loja (fechado com o `loja_id` e a
    /// `chave_nova` desta, por quem não tem a chave da loja) abre a cifra, mas é recusado.
    #[test]
    fn abrir_confere_as_tres_chaves_do_pacote() {
        let (p, raiz) = loja_de_teste([5; 32]);
        let chave_nova = publica_de(&p.par_conta().unwrap());
        let falso = Pacote::novo().unwrap();
        let c = fechar(&falso, "s", Finalidade::Senha, LOJA, &chave_nova).unwrap();
        assert!(abrir(&c, "s", Finalidade::Senha, &raiz, &chave_nova).is_err());
        // Só a semente própria trocada (a loja e as cópias certas): recusado também.
        let mut meio = Pacote::de(p.0);
        meio.0[40] ^= 1;
        let c = fechar(&meio, "s", Finalidade::Senha, LOJA, &chave_nova).unwrap();
        assert!(abrir(&c, "s", Finalidade::Senha, &raiz, &chave_nova).is_err());
        // B10 da revisão intermediária: só a semente da loja trocada (a própria e as cópias certas): recusado.
        let mut loja_trocada = Pacote::de(p.0);
        loja_trocada.0[5] ^= 1;
        let c = fechar(&loja_trocada, "s", Finalidade::Senha, LOJA, &chave_nova).unwrap();
        assert!(abrir(&c, "s", Finalidade::Senha, &raiz, &chave_nova).is_err());
        // Só o segredo das cópias trocado: recusado.
        let mut copias = Pacote::de(p.0);
        copias.0[80] ^= 1;
        let c = fechar(&copias, "s", Finalidade::Senha, LOJA, &chave_nova).unwrap();
        assert!(abrir(&c, "s", Finalidade::Senha, &raiz, &chave_nova).is_err());
    }

    /// A conta nova da mesma loja leva a mesma chave da loja e o mesmo segredo das cópias, e outra chave própria.
    #[test]
    fn o_pacote_da_conta_nova() {
        let (p, raiz) = loja_de_teste([5; 32]);
        let n = p.para_conta_nova().unwrap();
        assert_eq!(publica_de(&n.par_loja().unwrap()), raiz.chave_loja);
        assert_eq!(n.publica_copias(), raiz.publica_copias);
        assert_ne!(publica_de(&n.par_conta().unwrap()), publica_de(&p.par_conta().unwrap()));
        assert_eq!(format!("{n:?}"), "Pacote(…)");
    }

    /// F2, G2 e H9: o resumo dos cadeados, com resposta conhecida (bytes fixos de entrada; o resumo esperado foi
    /// calculado à parte, com o `hashlib` do Python, no domínio só de resumo e sem o prefixo `rustinho/resumo\0`).
    #[test]
    fn o_resumo_dos_cadeados_resposta_conhecida() {
        let codigo = Cadeado([1; TAMANHO_CADEADO]);
        let mut s = [2u8; TAMANHO_CADEADO];
        s[0] = 1;
        let senha = Cadeado(s);
        // A ordem de entrada não importa: o código vem antes da senha.
        let dois = Cadeados::novo(vec![(Finalidade::Senha, senha.clone()), (Finalidade::Codigo, codigo)]).unwrap();
        assert_eq!(
            crate::troca::protocolo4::hex(&dois.resumo()),
            "c00b1b7986a4f2703a6e4be16e77e09f9f61cad1a1383a5b632bec89103b8717"
        );
        let um = Cadeados::novo(vec![(Finalidade::Senha, senha)]).unwrap();
        assert_eq!(
            crate::troca::protocolo4::hex(&um.resumo()),
            "a99a99367cff586fc16891e7f24f92b979637ab730836104b27b1102a5daf60c"
        );
    }

    /// F2: o validador do conjunto: versão 1, no máximo 2, finalidades únicas, a senha obrigatória; no JSON, a lista
    /// fora de ordem é descartada.
    #[test]
    fn o_conjunto_de_cadeados_valido() {
        let c = |v: u8| {
            let mut b = [9u8; TAMANHO_CADEADO];
            b[0] = v;
            Cadeado(b)
        };
        assert!(Cadeados::novo(vec![]).is_none(), "vazio");
        assert!(Cadeados::novo(vec![(Finalidade::Codigo, c(1))]).is_none(), "sem a senha");
        assert!(Cadeados::novo(vec![(Finalidade::Senha, c(1)), (Finalidade::Senha, c(1))]).is_none(), "repetida");
        assert!(Cadeados::novo(vec![(Finalidade::Senha, c(2))]).is_none(), "versão 2");
        let bom = Cadeados::novo(vec![(Finalidade::Senha, c(1)), (Finalidade::Codigo, c(1))]).unwrap();
        let json = serde_json::to_string(&bom).unwrap();
        assert!(json.find("codigo").unwrap() < json.find("senha").unwrap());
        assert_eq!(serde_json::from_str::<Cadeados>(&json).unwrap(), bom);
        let invertido = format!(
            "[{{\"finalidade\":\"senha\",\"cadeado\":\"{0}\"}},{{\"finalidade\":\"codigo\",\"cadeado\":\"{0}\"}}]",
            crate::troca::protocolo4::hex(&c(1).0)
        );
        assert!(serde_json::from_str::<Cadeados>(&invertido).is_err(), "fora de ordem");
        let curto = "[{\"finalidade\":\"senha\",\"cadeado\":\"01\"}]";
        assert!(serde_json::from_str::<Cadeados>(curto).is_err(), "não tem 141 bytes");
        let tres = format!(
            "[{{\"finalidade\":\"codigo\",\"cadeado\":\"{0}\"}},{{\"finalidade\":\"senha\",\"cadeado\":\"{0}\"}},\
             {{\"finalidade\":\"senha\",\"cadeado\":\"{0}\"}}]",
            crate::troca::protocolo4::hex(&c(1).0)
        );
        assert!(serde_json::from_str::<Cadeados>(&tres).is_err(), "três");
    }

    /// E11: os parâmetros de produção estão fora do `cfg` e são os do desenho; a derivação com eles dá a resposta
    /// conhecida, calculada à parte com o programa de referência do Argon2 (`argon2 'sal-de-teste-16b' -id -t 3
    /// -m 16 -p 1 -l 32`, com a senha "senha de teste").
    #[test]
    fn a_derivacao_de_producao_resposta_conhecida() {
        assert_eq!(PARAMETROS_DO_CADEADO, ParametrosArgon { memoria_kib: 65536, passadas: 3, linhas: 1 });
        assert_ne!(PARAMETROS_EM_USO, PARAMETROS_DO_CADEADO, "nos testes a derivação é a leve");
        let k = derivar_com(b"senha de teste", b"sal-de-teste-16b", PARAMETROS_DO_CADEADO).unwrap();
        assert_eq!(
            crate::troca::protocolo4::hex(&k),
            "df516b58531327a612eb81b0ef5ea9ef8f28425fd1cbb94a88c6f00a3f66ebc6"
        );
    }

    /// H9: o código digitado (minúsculo, com espaços e hífens, com O no lugar de 0) e o gerado abrem o mesmo cadeado.
    #[test]
    fn o_codigo_normalizado_abre_o_cadeado() {
        let codigo = gerar_codigo().unwrap();
        assert_eq!(codigo.len(), TAMANHO_CODIGO);
        assert!(codigo.bytes().all(|b| ALFABETO_CODIGO.contains(&b)));
        assert!(parece_codigo(&codigo));
        let mostrado = formatar_codigo(&codigo);
        assert_eq!(mostrado.len(), 24, "5 grupos de 4 com 4 hífens (T024c)");
        let digitado = format!(" {} ", mostrado.to_lowercase().replace('-', " - ").replace('0', "o"));
        assert_eq!(normalizar_codigo(&digitado), codigo);
        assert!(parece_codigo(&digitado));
        assert!(!parece_codigo("senha"));
        // Casos fixos (o código sorteado nem sempre tem um 0): O vira 0; I e L viram 1; espaços e hífens saem.
        assert_eq!(normalizar_codigo("ab0o-O c"), "AB000C");
        assert_eq!(normalizar_codigo("i l\tL-I"), "1111");
        assert!(parece_codigo("0000o-OOOOO-iiiii-LLLLL"));
        assert!(!parece_codigo(&format!("{codigo}0")), "21 caracteres");
        assert!(!parece_codigo("UUUUUUUUUUUUUUUUUUUU"), "fora do alfabeto");
        let (p, raiz) = loja_de_teste([5; 32]);
        let chave_nova = publica_de(&p.par_conta().unwrap());
        let c = fechar(&p, &codigo, Finalidade::Codigo, LOJA, &chave_nova).unwrap();
        assert!(abrir(&c, &digitado, Finalidade::Codigo, &raiz, &chave_nova).is_ok());
        // A senha não é normalizada: "Senha" e "senha" são diferentes.
        let s = fechar(&p, "Senha", Finalidade::Senha, LOJA, &chave_nova).unwrap();
        assert!(abrir(&s, "senha", Finalidade::Senha, &raiz, &chave_nova).is_err());
    }

    /// H9: o dado associado tem a forma do desenho.
    #[test]
    fn o_dado_associado() {
        let a = dado_associado(1, "ab", &[7; 32], Finalidade::Senha);
        let mut e = b"rustinho/cadeado\0".to_vec();
        e.push(1);
        e.extend_from_slice(&[0, 0, 0, 2]);
        e.extend_from_slice(b"ab");
        e.extend_from_slice(&[7; 32]);
        e.extend_from_slice(&[0, 0, 0, 5]);
        e.extend_from_slice(b"senha");
        assert_eq!(a, e);
    }
}
