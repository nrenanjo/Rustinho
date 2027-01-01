//! 0.9.19 Beta, fase B (010, T004; doc 23 v15 §4.2; desenho da fase B v6 §3.4, D2, D4, D9, E5, E6, G11, I10): o
//! registro plano dos computadores da loja. Mora aqui da T004 à T006; na T006b passa para o `aprovados.rs`.
//!
//! - **A aprovação (a)** ([`AprovacaoLoja`]): a loja aprova um computador; assinada pela chave da loja e pela conta do
//!   gerente que agiu ("quem agiu", V4-B9).
//! - **A autorização** ([`Autorizacao`]): a loja deixa um caixa (o atendente) aprovar o computador do pedido de código
//!   `codigo_pedido`, com o nome dado e até `valida_ate`; assinada pela loja e pela conta.
//! - **A aprovação (b)** ([`AprovacaoAtendente`]): o atendente aprova o computador novo, com a autorização inteira;
//!   assinada pela chave do atendente, sem data livre (D2). Vale se a autorização confere, o código do pedido de
//!   (`chave`, `chave_troca`, `dispositivo`) é o dela e o nome é o dela (E6). **Não depende de o atendente estar
//!   aprovado (D4):** retirar o atendente não derruba quem ele atendeu.
//! - **A identidade de uma aprovação (D2)** é (`chave`, `conta`): de duas com a mesma identidade, fica a de menor resumo.
//! - **A retirada** ([`RetiradaLoja`]): uma lista de 1 a 32 chaves, assinada pela loja e pela conta. **O conjunto
//!   guardado é canônico:** para cada chave conhecida, vale a retirada válida de menor resumo que a lista; uma retirada
//!   fica se for a escolhida de pelo menos uma chave conhecida.
//! - **"Quem agiu" vale se existe a criação válida daquela conta**, em qualquer estado (V5-M4): o que um gerente fez
//!   continua valendo depois que ele sai. O que vem de uma conta desconhecida não é guardado (V11-M1).
//! - **Quem está autorizado:** uma chave com uma aprovação válida e sem retirada válida que a liste.
//!
//! O cálculo ([`RegistroPlano::calcular`]) é um ponto fixo simples: as contas (já calculadas), depois as aprovações,
//! depois as retiradas canônicas. Ele não depende da ordem das listas. Os tetos (32 por conta, 2.048 na loja) entram na
//! T007; a viagem e a fila da passada, na T008.

use std::collections::{BTreeMap, BTreeSet};

use ring::signature::Ed25519KeyPair;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::contas::EstadoDasContas;
use super::formato::{self, hex_fixo, tamanho, Corpo, DominioBeta, Resumo};
use super::loja::LinhaRaiz;
use super::{Assinatura, Chave};
use crate::erro::{Erro, Resultado};

/// O nome de um caixa: até 80 caracteres (como hoje) e, no máximo, 240 bytes em UTF-8 (I10: assim a aprovação (b), que
/// leva o nome duas vezes, cabe nos 2 KB no pior caso; o teste `o_pior_caso_cabe` mede).
pub const NOME_MAXIMO_CARACTERES: usize = 80;
pub const NOME_MAXIMO_BYTES: usize = 240;
/// O identificador do dispositivo: até 64 caracteres ASCII seguros (I3, como hoje).
pub const DISPOSITIVO_MAXIMO: usize = 64;
/// 010 (T007; doc 23 §4.2 v15): as aprovações guardadas na vida da loja.
pub const APROVACOES_MAXIMAS: usize = 2_048;

/// O nome está na forma canônica (sem espaços sobrando, sem caracteres de controle) e dentro dos limites?
pub fn nome_valido(nome: &str) -> bool {
    !nome.is_empty()
        && nome == crate::texto::limpar(nome)
        && !nome.chars().any(char::is_control)
        && nome.chars().count() <= NOME_MAXIMO_CARACTERES
        && nome.len() <= NOME_MAXIMO_BYTES
}

/// O motivo de uma retirada: até 200 bytes (V12-B2), na forma canônica; pode ser vazio.
pub fn motivo_valido(motivo: &str) -> bool {
    motivo.len() <= tamanho::MOTIVO_BYTES
        && motivo == crate::texto::limpar(motivo)
        && !motivo.chars().any(char::is_control)
}

/// O dispositivo (o `dispositivo_id` do caixa, I3): obrigatório, até 64 caracteres `A-Z a-z 0-9 - _`.
pub fn dispositivo_valido(d: &str) -> bool {
    !d.is_empty()
        && d.len() <= DISPOSITIVO_MAXIMO
        && d.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// O código do pedido (G11): o SHA-256 de `rustinho/p4/codigo-de-pedido\0 || chave || chave_troca ||
/// campo(dispositivo)`, nos 12 caracteres de hoje (`XXXX-XXXX-XXXX`). Ele passa a cobrir o dispositivo (V4-M1).
pub fn codigo_do_pedido(chave: &Chave, chave_troca: &Chave, dispositivo: &str) -> String {
    const ALFABETO: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut h = Sha256::new();
    h.update(b"rustinho/p4/codigo-de-pedido\0");
    h.update(chave);
    h.update(chave_troca);
    let mut d = Vec::new();
    formato::campo(&mut d, dispositivo.as_bytes());
    h.update(&d);
    let resumo: [u8; 32] = h.finalize().into();
    let mut texto = String::with_capacity(14);
    for (i, b) in resumo.iter().take(12).enumerate() {
        if i > 0 && i % 4 == 0 {
            texto.push('-');
        }
        // 256 é múltiplo de 32: cada caractere é uniforme.
        texto.push(ALFABETO[usize::from(*b) % 32] as char);
    }
    texto
}

// ---------------------------------------------------------------------------
// A autorização.
// ---------------------------------------------------------------------------

/// A autorização da loja para um caixa atender um convite (§3.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Autorizacao {
    pub loja_id: String,
    pub codigo_pedido: String,
    pub nome: String,
    /// Só quem atende confere (os outros computadores não têm como conferir a hora).
    pub valida_ate: String,
    #[serde(with = "hex_fixo")]
    pub chave_atendente: Chave,
    /// A conta do gerente que agiu.
    #[serde(with = "hex_fixo")]
    pub conta: Resumo,
    #[serde(with = "hex_fixo")]
    pub assinatura_loja: Assinatura,
    #[serde(with = "hex_fixo")]
    pub assinatura_conta: Assinatura,
}

impl Autorizacao {
    #[allow(clippy::too_many_arguments)]
    pub fn assinar(
        par_loja: &Ed25519KeyPair,
        par_conta: &Ed25519KeyPair,
        conta: Resumo,
        loja_id: &str,
        codigo_pedido: &str,
        nome: &str,
        valida_ate: &str,
        chave_atendente: Chave,
    ) -> Autorizacao {
        let mut a = Autorizacao {
            loja_id: loja_id.into(),
            codigo_pedido: codigo_pedido.into(),
            nome: nome.into(),
            valida_ate: valida_ate.into(),
            chave_atendente,
            conta,
            assinatura_loja: [0; 64],
            assinatura_conta: [0; 64],
        };
        let corpo = a.corpo();
        a.assinatura_loja = formato::assinar(par_loja, DominioBeta::Autorizacao, &corpo);
        a.assinatura_conta = formato::assinar(par_conta, DominioBeta::Autorizacao, &corpo);
        a
    }

    pub fn corpo(&self) -> Vec<u8> {
        Corpo::novo()
            .texto(&self.loja_id)
            .texto(&self.codigo_pedido)
            .texto(&self.nome)
            .texto(&self.valida_ate)
            .fixo(&self.chave_atendente)
            .fixo(&self.conta)
            .fim()
    }

    pub fn resumo(&self) -> Resumo {
        formato::resumo(DominioBeta::Autorizacao, &self.corpo())
    }

    /// A autorização confere: a forma, a loja e a conta que agiu (que tem de existir em `contas`).
    pub fn confere(&self, raiz: &LinhaRaiz, contas: &EstadoDasContas) -> Confere {
        if self.loja_id != raiz.loja_id
            || !nome_valido(&self.nome)
            || !formato::data_valida(&self.valida_ate)
            || self.codigo_pedido.len() != 14
        {
            return Confere::Nao;
        }
        let corpo = self.corpo();
        if !formato::conferir(DominioBeta::Autorizacao, &raiz.chave_loja, &corpo, &self.assinatura_loja) {
            return Confere::Nao;
        }
        let Some(conta) = contas.conta(&self.conta) else { return Confere::ContaDesconhecida };
        if formato::conferir(DominioBeta::Autorizacao, &conta.chave, &corpo, &self.assinatura_conta) {
            Confere::Sim
        } else {
            Confere::Nao
        }
    }
}

/// O resultado da conferência de um item assinado por "quem agiu".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confere {
    Sim,
    /// A forma ou uma assinatura não confere: descartado.
    Nao,
    /// A conta que agiu não é conhecida aqui: não é guardado (e a tela avisa, na T008).
    ContaDesconhecida,
}

// ---------------------------------------------------------------------------
// As aprovações.
// ---------------------------------------------------------------------------

/// A aprovação (a): a loja aprova um computador (§3.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AprovacaoLoja {
    pub loja_id: String,
    #[serde(with = "hex_fixo")]
    pub chave: Chave,
    #[serde(with = "hex_fixo")]
    pub chave_troca: Chave,
    pub dispositivo: String,
    pub nome: String,
    #[serde(with = "hex_fixo")]
    pub conta: Resumo,
    pub aprovado_em: String,
    #[serde(with = "hex_fixo")]
    pub assinatura_loja: Assinatura,
    #[serde(with = "hex_fixo")]
    pub assinatura_conta: Assinatura,
}

/// A aprovação (b): o caixa que atendeu aprova o computador novo, com a autorização (§3.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AprovacaoAtendente {
    pub loja_id: String,
    #[serde(with = "hex_fixo")]
    pub chave: Chave,
    #[serde(with = "hex_fixo")]
    pub chave_troca: Chave,
    pub dispositivo: String,
    pub nome: String,
    pub autorizacao: Autorizacao,
    #[serde(with = "hex_fixo")]
    pub assinatura_atendente: Assinatura,
}

/// Uma aprovação, (a) ou (b).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Aprovacao {
    Loja(AprovacaoLoja),
    Atendente(AprovacaoAtendente),
}

/// O computador aprovado: as duas chaves, o dispositivo e o nome.
pub struct Computador<'a> {
    pub chave: Chave,
    pub chave_troca: Chave,
    pub dispositivo: &'a str,
    pub nome: &'a str,
}

impl AprovacaoLoja {
    pub fn assinar(
        par_loja: &Ed25519KeyPair,
        par_conta: &Ed25519KeyPair,
        conta: Resumo,
        loja_id: &str,
        computador: &Computador,
        aprovado_em: &str,
    ) -> AprovacaoLoja {
        let mut a = AprovacaoLoja {
            loja_id: loja_id.into(),
            chave: computador.chave,
            chave_troca: computador.chave_troca,
            dispositivo: computador.dispositivo.into(),
            nome: computador.nome.into(),
            conta,
            aprovado_em: aprovado_em.into(),
            assinatura_loja: [0; 64],
            assinatura_conta: [0; 64],
        };
        let corpo = a.corpo();
        a.assinatura_loja = formato::assinar(par_loja, DominioBeta::AprovacaoLoja, &corpo);
        a.assinatura_conta = formato::assinar(par_conta, DominioBeta::AprovacaoLoja, &corpo);
        a
    }

    pub fn corpo(&self) -> Vec<u8> {
        Corpo::novo()
            .texto(&self.loja_id)
            .fixo(&self.chave)
            .fixo(&self.chave_troca)
            .texto(&self.dispositivo)
            .texto(&self.nome)
            .fixo(&self.conta)
            .texto(&self.aprovado_em)
            .fim()
    }

    fn confere(&self, raiz: &LinhaRaiz, contas: &EstadoDasContas) -> Confere {
        if self.loja_id != raiz.loja_id
            || !dispositivo_valido(&self.dispositivo)
            || !nome_valido(&self.nome)
            || !formato::data_valida(&self.aprovado_em)
        {
            return Confere::Nao;
        }
        let corpo = self.corpo();
        if !formato::conferir(DominioBeta::AprovacaoLoja, &raiz.chave_loja, &corpo, &self.assinatura_loja) {
            return Confere::Nao;
        }
        let Some(conta) = contas.conta(&self.conta) else { return Confere::ContaDesconhecida };
        if formato::conferir(DominioBeta::AprovacaoLoja, &conta.chave, &corpo, &self.assinatura_conta) {
            Confere::Sim
        } else {
            Confere::Nao
        }
    }
}

impl AprovacaoAtendente {
    /// O atendente (com a chave da autorização) aprova o computador do pedido. O nome é o da autorização (E6).
    pub fn assinar(
        par_atendente: &Ed25519KeyPair,
        autorizacao: Autorizacao,
        chave: Chave,
        chave_troca: Chave,
        dispositivo: &str,
    ) -> AprovacaoAtendente {
        let mut b = AprovacaoAtendente {
            loja_id: autorizacao.loja_id.clone(),
            chave,
            chave_troca,
            dispositivo: dispositivo.into(),
            nome: autorizacao.nome.clone(),
            autorizacao,
            assinatura_atendente: [0; 64],
        };
        b.assinatura_atendente = formato::assinar(par_atendente, DominioBeta::AprovacaoAtendente, &b.corpo());
        b
    }

    /// O corpo cobre a autorização pelo resumo dela (as assinaturas dela cobrem o resto).
    pub fn corpo(&self) -> Vec<u8> {
        Corpo::novo()
            .texto(&self.loja_id)
            .fixo(&self.chave)
            .fixo(&self.chave_troca)
            .texto(&self.dispositivo)
            .texto(&self.nome)
            .fixo(&self.autorizacao.resumo())
            .fim()
    }

    fn confere(&self, raiz: &LinhaRaiz, contas: &EstadoDasContas) -> Confere {
        let a = &self.autorizacao;
        if self.loja_id != raiz.loja_id
            || !dispositivo_valido(&self.dispositivo)
            || self.nome != a.nome
            || codigo_do_pedido(&self.chave, &self.chave_troca, &self.dispositivo) != a.codigo_pedido
        {
            return Confere::Nao;
        }
        match a.confere(raiz, contas) {
            Confere::Sim => {}
            outro => return outro,
        }
        if formato::conferir(
            DominioBeta::AprovacaoAtendente,
            &a.chave_atendente,
            &self.corpo(),
            &self.assinatura_atendente,
        ) {
            Confere::Sim
        } else {
            Confere::Nao
        }
    }
}

impl Aprovacao {
    pub fn resumo(&self) -> Resumo {
        match self {
            Aprovacao::Loja(a) => formato::resumo(DominioBeta::AprovacaoLoja, &a.corpo()),
            Aprovacao::Atendente(b) => formato::resumo(DominioBeta::AprovacaoAtendente, &b.corpo()),
        }
    }

    /// A chave aprovada.
    pub fn chave(&self) -> Chave {
        match self {
            Aprovacao::Loja(a) => a.chave,
            Aprovacao::Atendente(b) => b.chave,
        }
    }

    /// A conta que agiu: a da (a), ou a da autorização na (b).
    pub fn conta(&self) -> Resumo {
        match self {
            Aprovacao::Loja(a) => a.conta,
            Aprovacao::Atendente(b) => b.autorizacao.conta,
        }
    }

    /// A identidade (D2): (`chave`, `conta`).
    pub fn identidade(&self) -> (Chave, Resumo) {
        (self.chave(), self.conta())
    }

    pub fn dispositivo(&self) -> &str {
        match self {
            Aprovacao::Loja(a) => &a.dispositivo,
            Aprovacao::Atendente(b) => &b.dispositivo,
        }
    }

    /// A chave de troca (X25519) aprovada.
    pub fn chave_troca(&self) -> Chave {
        match self {
            Aprovacao::Loja(a) => a.chave_troca,
            Aprovacao::Atendente(b) => b.chave_troca,
        }
    }

    /// O nome que o gerente deu ao computador.
    pub fn nome(&self) -> &str {
        match self {
            Aprovacao::Loja(a) => &a.nome,
            Aprovacao::Atendente(b) => &b.nome,
        }
    }

    pub fn confere(&self, raiz: &LinhaRaiz, contas: &EstadoDasContas) -> Confere {
        match self {
            Aprovacao::Loja(a) => a.confere(raiz, contas),
            Aprovacao::Atendente(b) => b.confere(raiz, contas),
        }
    }

    /// O JSON como viaja, se couber em 2 KB (na origem).
    pub fn para_json(&self) -> Resultado<String> {
        json_limitado(self, tamanho::APROVACAO)
    }

    /// Lê uma aprovação que chegou: acima de 2 KB, ou com o formato errado, é descartada.
    pub fn de_json(texto: &str) -> Option<Aprovacao> {
        (texto.len() <= tamanho::APROVACAO).then(|| serde_json::from_str(texto).ok()).flatten()
    }
}

// ---------------------------------------------------------------------------
// A retirada.
// ---------------------------------------------------------------------------

/// A retirada em lista, pela loja (§3.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RetiradaLoja {
    pub loja_id: String,
    /// De 1 a 32 chaves, em ordem crescente e sem repetição.
    #[serde(with = "lista_hex")]
    pub chaves: Vec<Chave>,
    pub motivo: String,
    #[serde(with = "hex_fixo")]
    pub conta: Resumo,
    pub retirado_em: String,
    #[serde(with = "hex_fixo")]
    pub assinatura_loja: Assinatura,
    #[serde(with = "hex_fixo")]
    pub assinatura_conta: Assinatura,
}

/// O texto quando a lista de uma retirada tem a chave deste computador (D9, E5: só na origem).
pub const TEXTO_RETIRAR_A_SI_MESMO: &str =
    "Este computador não pode retirar a si mesmo. Para isso, use outro computador da loja.";

impl RetiradaLoja {
    /// Monta e assina a retirada **na origem**: a lista é posta em ordem e sem repetição, tem de ter de 1 a 32 chaves e
    /// **nunca tem a chave deste computador** (`propria`; D9, E5). O motivo é limpo e limitado a 200 bytes.
    #[allow(clippy::too_many_arguments)]
    pub fn assinar(
        par_loja: &Ed25519KeyPair,
        par_conta: &Ed25519KeyPair,
        conta: Resumo,
        loja_id: &str,
        chaves: &[Chave],
        motivo: &str,
        retirado_em: &str,
        propria: &Chave,
    ) -> Resultado<RetiradaLoja> {
        let lista: BTreeSet<Chave> = chaves.iter().copied().collect();
        if lista.contains(propria) {
            return Err(Erro::validacao(TEXTO_RETIRAR_A_SI_MESMO));
        }
        if lista.is_empty() || lista.len() > tamanho::RETIRADA_CHAVES_MAXIMAS {
            return Err(Erro::validacao(format!(
                "Uma retirada tem de 1 a {} computadores.",
                tamanho::RETIRADA_CHAVES_MAXIMAS
            )));
        }
        let motivo = crate::texto::limpar(motivo);
        if !motivo_valido(&motivo) {
            return Err(Erro::campo("motivo", "O motivo está longo demais."));
        }
        let mut r = RetiradaLoja {
            loja_id: loja_id.into(),
            chaves: lista.into_iter().collect(),
            motivo,
            conta,
            retirado_em: retirado_em.into(),
            assinatura_loja: [0; 64],
            assinatura_conta: [0; 64],
        };
        let corpo = r.corpo();
        r.assinatura_loja = formato::assinar(par_loja, DominioBeta::RetiradaLoja, &corpo);
        r.assinatura_conta = formato::assinar(par_conta, DominioBeta::RetiradaLoja, &corpo);
        Ok(r)
    }

    pub fn corpo(&self) -> Vec<u8> {
        Corpo::novo()
            .texto(&self.loja_id)
            .lista(&self.chaves)
            .texto(&self.motivo)
            .fixo(&self.conta)
            .texto(&self.retirado_em)
            .fim()
    }

    pub fn resumo(&self) -> Resumo {
        formato::resumo(DominioBeta::RetiradaLoja, &self.corpo())
    }

    /// Na chegada, a lista é tratada como qualquer outra (E5): a chave do próprio computador não é conferida aqui.
    pub fn confere(&self, raiz: &LinhaRaiz, contas: &EstadoDasContas) -> Confere {
        if self.loja_id != raiz.loja_id
            || self.chaves.is_empty()
            || self.chaves.len() > tamanho::RETIRADA_CHAVES_MAXIMAS
            || !formato::lista_canonica(&self.chaves)
            || !motivo_valido(&self.motivo)
            || !formato::data_valida(&self.retirado_em)
        {
            return Confere::Nao;
        }
        let corpo = self.corpo();
        if !formato::conferir(DominioBeta::RetiradaLoja, &raiz.chave_loja, &corpo, &self.assinatura_loja) {
            return Confere::Nao;
        }
        let Some(conta) = contas.conta(&self.conta) else { return Confere::ContaDesconhecida };
        if formato::conferir(DominioBeta::RetiradaLoja, &conta.chave, &corpo, &self.assinatura_conta) {
            Confere::Sim
        } else {
            Confere::Nao
        }
    }

    /// O tamanho máximo desta retirada: 0,6 KB mais 0,1 KB por chave.
    fn maximo(quantas: usize) -> usize {
        tamanho::RETIRADA_BASE + tamanho::RETIRADA_POR_CHAVE * quantas
    }

    pub fn para_json(&self) -> Resultado<String> {
        json_limitado(self, Self::maximo(self.chaves.len()))
    }

    /// Lê uma retirada que chegou: acima do máximo para as chaves dela (ou de 32 chaves), é descartada.
    pub fn de_json(texto: &str) -> Option<RetiradaLoja> {
        if texto.len() > Self::maximo(tamanho::RETIRADA_CHAVES_MAXIMAS) {
            return None;
        }
        let r: RetiradaLoja = serde_json::from_str(texto).ok()?;
        (texto.len() <= Self::maximo(r.chaves.len())).then_some(r)
    }
}

/// Uma lista de chaves em hexadecimal no JSON.
mod lista_hex {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::Chave;

    pub fn serialize<S: Serializer>(v: &[Chave], s: S) -> Result<S::Ok, S::Error> {
        v.iter().map(|c| super::super::hex(c)).collect::<Vec<_>>().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Chave>, D::Error> {
        Vec::<String>::deserialize(d)?
            .iter()
            .map(|t| {
                super::super::de_hex::<32>(t).ok_or_else(|| serde::de::Error::custom("chave com o tamanho errado"))
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------
// O item `livres` (010, T014; desenho A §4.3, M-1, DA6). Só o formato: a tabela `loja_livres`, a escolha canônica, a
// viagem e o uso são da T020.
// ---------------------------------------------------------------------------

/// A maior geração do item `livres` (desenho A §4.3).
pub const GERACAO_MAXIMA: u32 = 1_000_000;

/// A lista de ações liberadas para todos (o `gerente_livres` de hoje), assinada pela loja e pela conta que agiu (V4-B9).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Livres {
    pub loja_id: String,
    /// De 1 a 1.000.000.
    pub geracao: u32,
    /// Só nomes de `ACOES_DO_GERENTE`, em ordem crescente e sem repetição (de nenhuma a todas).
    pub acoes: Vec<String>,
    #[serde(with = "hex_fixo")]
    pub conta: Resumo,
    pub assinado_em: String,
    #[serde(with = "hex_fixo")]
    pub assinatura_loja: Assinatura,
    #[serde(with = "hex_fixo")]
    pub assinatura_conta: Assinatura,
}

impl Livres {
    /// Monta e assina o item. A forma (as ações conhecidas, em lista canônica; a geração) é conferida por quem chama, na
    /// origem, com [`Livres::forma_valida`].
    pub fn assinar(
        par_loja: &Ed25519KeyPair,
        par_conta: &Ed25519KeyPair,
        conta: Resumo,
        loja_id: &str,
        geracao: u32,
        acoes: Vec<String>,
        assinado_em: &str,
    ) -> Livres {
        let mut l = Livres {
            loja_id: loja_id.into(),
            geracao,
            acoes,
            conta,
            assinado_em: assinado_em.into(),
            assinatura_loja: [0; 64],
            assinatura_conta: [0; 64],
        };
        let corpo = l.corpo();
        l.assinatura_loja = formato::assinar(par_loja, DominioBeta::LivresLoja, &corpo);
        l.assinatura_conta = formato::assinar(par_conta, DominioBeta::LivresLoja, &corpo);
        l
    }

    /// `texto(loja_id) || numero(geracao) || numero(quantas) || texto(acao)… || fixo(conta) || texto(assinado_em)`.
    pub fn corpo(&self) -> Vec<u8> {
        let mut c = Corpo::novo().texto(&self.loja_id).numero(self.geracao).numero(self.acoes.len() as u32);
        for a in &self.acoes {
            c = c.texto(a);
        }
        c.fixo(&self.conta).texto(&self.assinado_em).fim()
    }

    pub fn resumo(&self) -> Resumo {
        formato::resumo(DominioBeta::LivresLoja, &self.corpo())
    }

    /// A forma (desenho A §4.3): a loja, a geração de 1 a 1.000.000, as ações conhecidas em lista canônica e a data.
    pub fn forma_valida(&self, raiz: &LinhaRaiz) -> bool {
        let conhecida = |a: &String| ACOES_DO_GERENTE.iter().any(|(id, _)| id == a);
        self.loja_id == raiz.loja_id
            && (1..=GERACAO_MAXIMA).contains(&self.geracao)
            && formato::lista_canonica(&self.acoes)
            && self.acoes.iter().all(conhecida)
            && self.conta != formato::NENHUM
            && formato::data_valida(&self.assinado_em)
    }

    /// 010 (T020, parecer 58, M-3): só a forma e a assinatura da loja, que não dependem do estado das contas. A viagem
    /// confere isso na fase 1, fora da gravação reservada; o que não passa é recusado de vez.
    pub fn confere_a_loja(&self, raiz: &LinhaRaiz) -> bool {
        self.forma_valida(raiz)
            && formato::conferir(DominioBeta::LivresLoja, &raiz.chave_loja, &self.corpo(), &self.assinatura_loja)
    }

    /// A forma, a assinatura da loja e a da conta que agiu (que tem de existir em `contas`).
    pub fn confere(&self, raiz: &LinhaRaiz, contas: &EstadoDasContas) -> Confere {
        if !self.confere_a_loja(raiz) {
            return Confere::Nao;
        }
        self.confere_a_conta(contas)
    }

    fn confere_a_conta(&self, contas: &EstadoDasContas) -> Confere {
        let Some(conta) = contas.conta(&self.conta) else { return Confere::ContaDesconhecida };
        if self.assinatura_da_conta_confere(&conta.chave) {
            Confere::Sim
        } else {
            Confere::Nao
        }
    }

    pub(super) fn assinatura_da_conta_confere(&self, chave: &Chave) -> bool {
        formato::conferir(DominioBeta::LivresLoja, chave, &self.corpo(), &self.assinatura_conta)
    }

    pub fn para_json(&self) -> Resultado<String> {
        json_limitado(self, tamanho::LIVRES)
    }

    /// Lê um item que chegou: acima de 2 KB, ou com o formato errado, é descartado.
    pub fn de_json(texto: &str) -> Option<Livres> {
        if texto.len() > tamanho::LIVRES {
            return None;
        }
        serde_json::from_str(texto).ok()
    }
}

/// O que pode ficar só para o gerente (o serviço a reexporta como `api::ACOES_DO_GERENTE`): (o nome que o item `livres`
/// guarda, o texto da tela). 010 (T020): mora aqui para o protocolo 4 não depender do serviço (o teste de dependências).
pub const ACOES_DO_GERENTE: &[(&str, &str)] = &[
    ("cancelar_venda", "Cancelar venda"),
    ("estornar", "Estornar recebimentos, pagamentos, compras e trocas"),
    ("ajustar_estoque", "Ajustar o estoque"),
    ("backup", "Backup e restaurar"),
    ("configuracoes", "Configurações da loja"),
    ("comissao", "Acessar a aba Comissão em Configurações"),
    ("usuarios", "Usuários"),
    ("financeiro", "Financeiro: contas a pagar, contas da loja, cheques e comissões"),
    ("custos_ficha", "Ver e preencher Custo e % sobre o custo na ficha de peças e serviços"),
    ("resultados", "Resultados da loja, despesas, DRE gerencial e metas"),
];

/// 010 (T020, P2; desenho A §10.3, M-1, DA6): a escolha canônica do item `livres` entre os que este computador conhece.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EscolhaLivres {
    /// O escolhido: entre os válidos, o de maior geração e, no empate, o de menor resumo.
    pub escolhido: Option<Livres>,
    /// As posições (na lista dada) dos recusados de vez: a forma, as assinaturas, outra loja, a geração acima do
    /// máximo, e os válidos que perderam a escolha. Quem guarda os põe na memória de recusas.
    pub recusados: BTreeSet<usize>,
    /// As posições dos que esperam a criação da conta (de conta desconhecida): não são guardados nem lembrados, e
    /// entram no número dos desconhecidos (B-19).
    pub esperando: BTreeSet<usize>,
}

impl EscolhaLivres {
    /// Escolhe entre `itens`, pela linha-raiz e pelas contas já calculadas. Não depende da ordem.
    pub fn calcular(raiz: &LinhaRaiz, contas: &EstadoDasContas, itens: &[Livres]) -> EscolhaLivres {
        Self::calcular_com(raiz, contas, itens, itens.len(), None)
    }

    // Os primeiros itens são guardados e exigem conferência completa. O restante veio
    // do lote que já passou pelo teste de forma e assinatura desta loja.
    pub(super) fn calcular_com(
        raiz: &LinhaRaiz,
        contas: &EstadoDasContas,
        itens: &[Livres],
        completos: usize,
        conferidas: Option<&BTreeMap<Resumo, Chave>>,
    ) -> EscolhaLivres {
        let mut e = EscolhaLivres::default();
        let mut melhor: Option<(u32, std::cmp::Reverse<Resumo>, usize)> = None;
        let mut validos = Vec::new();
        for (i, l) in itens.iter().enumerate() {
            let validade = if i < completos {
                l.confere(raiz, contas)
            } else {
                match contas.conta(&l.conta) {
                    None => Confere::ContaDesconhecida,
                    Some(c) if conferidas.and_then(|m| m.get(&l.conta)) == Some(&c.chave) => Confere::Sim,
                    Some(_) => Confere::Nao,
                }
            };
            match validade {
                Confere::Nao => {
                    e.recusados.insert(i);
                }
                Confere::ContaDesconhecida => {
                    e.esperando.insert(i);
                }
                Confere::Sim => {
                    validos.push(i);
                    let chave = (l.geracao, std::cmp::Reverse(l.resumo()), i);
                    if melhor.as_ref().is_none_or(|m| (chave.0, chave.1) > (m.0, m.1)) {
                        melhor = Some(chave);
                    }
                }
            }
        }
        if let Some((_, std::cmp::Reverse(r), i)) = melhor {
            e.escolhido = Some(itens[i].clone());
            // Os válidos que perderam (o mesmo resumo do escolhido é a mesma escolha, numa cópia repetida).
            e.recusados.extend(validos.into_iter().filter(|&j| itens[j].resumo() != r));
        }
        e
    }
}

fn json_limitado<T: Serialize>(item: &T, maximo: usize) -> Resultado<String> {
    let t = serde_json::to_string(item).map_err(|e| Erro::Interno(format!("não foi possível escrever o item: {e}")))?;
    if t.len() > maximo {
        return Err(super::formato::recusa_por_tamanho("um item do registro passou do tamanho", t.len(), maximo));
    }
    Ok(t)
}

// ---------------------------------------------------------------------------
// O registro calculado.
// ---------------------------------------------------------------------------

/// O registro plano calculado.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegistroPlano {
    /// As aprovações guardadas: uma por identidade (`chave`, `conta`), a de menor resumo, pelo resumo.
    pub aprovacoes: BTreeMap<Resumo, Aprovacao>,
    /// As retiradas guardadas (o conjunto canônico), pelo resumo.
    pub retiradas: BTreeMap<Resumo, RetiradaLoja>,
    /// As chaves com uma aprovação guardada.
    pub conhecidas: BTreeSet<Chave>,
    /// As chaves que alguma retirada guardada lista (e que são conhecidas).
    pub retiradas_chaves: BTreeSet<Chave>,
    /// Descartados de vez (forma ou assinatura).
    pub descartados: usize,
    /// De uma conta que este computador não conhece: não guardados (V11-M1).
    pub de_conta_desconhecida: usize,
    /// 010 (T007, P2): as aprovações novas recusadas por teto (32 por conta, 2.048 na loja; recusa definitiva).
    pub recusados_teto: Vec<Resumo>,
    /// Aprovações válidas que saíram para a de menor resumo com a mesma identidade, e retiradas válidas que não são
    /// a escolhida de nenhuma chave conhecida.
    pub fora_do_canonico: usize,
    /// 010 (T008, revisão 24, A2): as posições das aprovações descartadas de vez (forma ou assinatura) na lista
    /// `novas` de [`RegistroPlano::calcular_com_novas`] (na lista inteira, em [`RegistroPlano::calcular`]): quem guarda
    /// as põe na memória de recusas sem conferir de novo.
    pub aprovacoes_recusadas: BTreeSet<usize>,
    /// As posições, na lista de retiradas recebida, das retiradas descartadas de vez.
    pub retiradas_recusadas: BTreeSet<usize>,
}

impl RegistroPlano {
    /// O registro a partir da linha-raiz, das contas (já calculadas) e das aprovações e retiradas. Não depende da ordem.
    pub fn calcular(
        raiz: &LinhaRaiz,
        contas: &EstadoDasContas,
        aprovacoes: &[Aprovacao],
        retiradas: &[RetiradaLoja],
    ) -> RegistroPlano {
        Self::calcular_com_guardadas(raiz, contas, aprovacoes, retiradas, None)
    }

    /// 010 (T007, P2; doc 23 §4.2 v15): o registro do que está guardado mais o que chegou, com os tetos das
    /// aprovações: uma identidade **nova** (que não estava entre as guardadas que conferem) só entra se quem aprovou
    /// (a conta; na (b), o gerente da autorização) tiver menos de 32 chaves e a loja menos de 2.048 aprovações. As
    /// novas são vistas em ordem de resumo; a recusa é definitiva (`recusados_teto`); o guardado nunca sai. A
    /// retirada nunca é recusada por falta de lugar.
    pub fn calcular_com_novas(
        raiz: &LinhaRaiz,
        contas: &EstadoDasContas,
        guardadas: &[Aprovacao],
        novas: &[Aprovacao],
        retiradas: &[RetiradaLoja],
    ) -> RegistroPlano {
        let base: BTreeSet<(Chave, Resumo)> =
            guardadas.iter().filter(|a| a.confere(raiz, contas) == Confere::Sim).map(Aprovacao::identidade).collect();
        let mut todas = guardadas.to_vec();
        todas.extend(novas.iter().cloned());
        let mut r = Self::calcular_com_guardadas(raiz, contas, &todas, retiradas, Some(&base));
        let g = guardadas.len();
        r.aprovacoes_recusadas = r.aprovacoes_recusadas.iter().filter(|i| **i >= g).map(|i| i - g).collect();
        r
    }

    fn calcular_com_guardadas(
        raiz: &LinhaRaiz,
        contas: &EstadoDasContas,
        aprovacoes: &[Aprovacao],
        retiradas: &[RetiradaLoja],
        base: Option<&BTreeSet<(Chave, Resumo)>>,
    ) -> RegistroPlano {
        let mut r = RegistroPlano::default();
        // As aprovações: uma por identidade, a de menor resumo.
        // Cada item é conferido antes de qualquer escolha: uma cópia com o mesmo corpo (o mesmo resumo) e a assinatura
        // estragada, chegando antes, nunca toma o lugar da boa.
        let mut por_identidade: BTreeMap<(Chave, Resumo), (Resumo, &Aprovacao)> = BTreeMap::new();
        for (i, a) in aprovacoes.iter().enumerate() {
            match a.confere(raiz, contas) {
                Confere::Sim => {
                    let resumo = a.resumo();
                    match por_identidade.get(&a.identidade()) {
                        // O mesmo item outra vez.
                        Some((outro, _)) if *outro == resumo => {}
                        Some((outro, _)) if *outro < resumo => r.fora_do_canonico += 1,
                        Some(_) => {
                            r.fora_do_canonico += 1;
                            por_identidade.insert(a.identidade(), (resumo, a));
                        }
                        None => {
                            por_identidade.insert(a.identidade(), (resumo, a));
                        }
                    }
                }
                Confere::Nao => {
                    r.descartados += 1;
                    r.aprovacoes_recusadas.insert(i);
                }
                Confere::ContaDesconhecida => r.de_conta_desconhecida += 1,
            }
        }
        // 010 (T007, P2): os tetos das aprovações novas.
        if let Some(base) = base {
            let mut por_conta: BTreeMap<Resumo, BTreeSet<Chave>> = BTreeMap::new();
            let mut total = 0usize;
            for (id, (_, a)) in &por_identidade {
                if base.contains(id) {
                    por_conta.entry(a.conta()).or_default().insert(a.chave());
                    total += 1;
                }
            }
            let mut novas: Vec<(Resumo, (Chave, Resumo))> =
                por_identidade.iter().filter(|(id, _)| !base.contains(*id)).map(|(id, (res, _))| (*res, *id)).collect();
            novas.sort();
            for (resumo, id) in novas {
                let a = por_identidade[&id].1;
                let chaves = por_conta.entry(a.conta()).or_default();
                let cabe_na_conta = chaves.contains(&a.chave()) || chaves.len() < super::ingresso::TETO_POR_CONTA;
                if cabe_na_conta && total < APROVACOES_MAXIMAS {
                    chaves.insert(a.chave());
                    total += 1;
                } else {
                    por_identidade.remove(&id);
                    r.recusados_teto.push(resumo);
                }
            }
        }
        for (resumo, a) in por_identidade.into_values() {
            r.conhecidas.insert(a.chave());
            r.aprovacoes.insert(resumo, a.clone());
        }
        // As retiradas: para cada chave conhecida, a válida de menor resumo que a lista.
        let mut validas: BTreeMap<Resumo, &RetiradaLoja> = BTreeMap::new();
        for (i, x) in retiradas.iter().enumerate() {
            match x.confere(raiz, contas) {
                Confere::Sim => {
                    validas.insert(x.resumo(), x);
                }
                Confere::Nao => {
                    r.descartados += 1;
                    r.retiradas_recusadas.insert(i);
                }
                Confere::ContaDesconhecida => r.de_conta_desconhecida += 1,
            }
        }
        let mut escolhida: BTreeMap<Chave, Resumo> = BTreeMap::new();
        // Em ordem de resumo: a primeira que lista uma chave é a de menor resumo para ela.
        for (resumo, x) in &validas {
            for k in x.chaves.iter().filter(|k| r.conhecidas.contains(*k)) {
                escolhida.entry(*k).or_insert(*resumo);
            }
        }
        let guardadas: BTreeSet<Resumo> = escolhida.values().copied().collect();
        for (resumo, x) in validas {
            if guardadas.contains(&resumo) {
                r.retiradas.insert(resumo, x.clone());
            } else {
                r.fora_do_canonico += 1;
            }
        }
        r.retiradas_chaves = escolhida.into_keys().collect();
        r
    }

    /// A chave está autorizada: tem uma aprovação guardada e nenhuma retirada guardada a lista.
    pub fn autorizada(&self, chave: &Chave) -> bool {
        self.conhecidas.contains(chave) && !self.retiradas_chaves.contains(chave)
    }

    /// As chaves autorizadas.
    pub fn autorizadas(&self) -> BTreeSet<Chave> {
        self.conhecidas.difference(&self.retiradas_chaves).copied().collect()
    }

    /// 010 (T006a, P5): as chaves conhecidas do dispositivo `d`: (as autorizadas, as retiradas).
    pub fn chaves_do_dispositivo(&self, d: &str) -> (BTreeSet<Chave>, BTreeSet<Chave>) {
        let mut autorizadas = BTreeSet::new();
        let mut retiradas = BTreeSet::new();
        for a in self.aprovacoes.values().filter(|a| a.dispositivo() == d) {
            let k = a.chave();
            if self.autorizada(&k) {
                autorizadas.insert(k);
            } else {
                retiradas.insert(k);
            }
        }
        (autorizadas, retiradas)
    }

    /// 010 (T006a, P5; I2): o dispositivo vale como retirado se tem chave retirada e nenhuma autorizada.
    pub fn dispositivo_retirado(&self, d: &str) -> bool {
        let (autorizadas, retiradas) = self.chaves_do_dispositivo(d);
        autorizadas.is_empty() && !retiradas.is_empty()
    }

    /// As chaves que a conta `conta` aprovou (a (a) dela, ou a (b) com a autorização dela), como este computador
    /// conhece agora ("retirar tudo o que a conta X aprovou", na origem).
    pub fn aprovadas_por(&self, conta: &Resumo) -> BTreeSet<Chave> {
        self.aprovacoes.values().filter(|a| a.conta() == *conta).map(Aprovacao::chave).collect()
    }

    /// 010 (revisão 24, B10): a aprovação da `chave` pela `conta` não cabe mais na loja (as 2.048 da vida dela; a que só
    /// repete uma identidade já guardada cabe). A origem recusa antes, com texto, o que a chegada recusaria.
    pub fn loja_sem_lugar_para(&self, chave: Option<&Chave>, conta: &Resumo) -> bool {
        self.aprovacoes.len() >= APROVACOES_MAXIMAS
            && !chave.is_some_and(|k| self.aprovacoes.values().any(|a| a.chave() == *k && a.conta() == *conta))
    }
}

/// 010 (revisão 24, B10): o texto na origem quando a loja já tem as 2.048 aprovações da vida dela.
pub const TEXTO_LIMITE_DE_APROVACOES: &str =
    "A loja chegou ao limite de computadores aprovados. Os computadores que já estão na loja continuam funcionando. \
     Para aprovar um computador novo, fale com o suporte do Rustinho.";

#[cfg(test)]
mod testes_t023 {
    /// T023 (parecer 112, B-2): o mesmo no registro plano.
    #[test]
    fn t023_o_item_do_registro_grande_demais_sem_numeros_na_tela() {
        let e = super::json_limitado(&"x".repeat(100), 10).unwrap_err().to_string();
        assert_eq!(e, super::super::formato::TEXTO_ITEM_GRANDE_DEMAIS);
    }
}

#[cfg(test)]
mod testes {
    use super::super::contas::{CorpoEvento, Criacao, Criador, Evento, VAGAS_PADRAO};
    use super::super::formato::NENHUM;
    use super::super::loja::{self, publica_de, Cadeados, Finalidade, Pacote};
    use super::*;

    const LOJA: &str = loja::testes::LOJA;
    const DATA: &str = loja::testes::DATA;
    const ANA: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000001";
    const BIA: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000002";
    const DISPOSITIVO: &str = "0193a1b2-c3d4-7e5f-8a9b-0000000000aa";

    /// Uma loja com dois gerentes (Ana, a primeira, e Bia), e o estado das contas.
    struct Loja {
        raiz: LinhaRaiz,
        contas: EstadoDasContas,
        ana: (Pacote, Resumo),
        bia: (Pacote, Resumo),
    }

    fn cadeados(p: &Pacote) -> Cadeados {
        let chave = publica_de(&p.par_conta().unwrap());
        Cadeados::novo(vec![(Finalidade::Senha, loja::fechar(p, "s", Finalidade::Senha, LOJA, &chave).unwrap())])
            .unwrap()
    }

    fn loja() -> Loja {
        let pa = Pacote::novo().unwrap();
        let ca = cadeados(&pa);
        let ia = Criacao::assinar(
            &pa.par_loja().unwrap(),
            &pa.par_conta().unwrap(),
            None,
            LOJA,
            ANA,
            0,
            false,
            NENHUM,
            ca.resumo(),
            DATA,
        );
        let ida = ia.id();
        let raiz = LinhaRaiz::assinar(&pa.par_loja().unwrap(), LOJA, ida, pa.publica_copias(), DATA);
        let ea = Evento::assinar(&pa.par_conta().unwrap(), ida, (0, ida), CorpoEvento::Cadeados(ca), DATA);
        let pb = pa.para_conta_nova().unwrap();
        let cb = cadeados(&pb);
        let par_ana = pa.par_conta().unwrap();
        let criador = Criador { par: &par_ana, conta: ida, ponta: (1, ea.resumo()) };
        let ib = Criacao::assinar(
            &pb.par_loja().unwrap(),
            &pb.par_conta().unwrap(),
            Some(&criador),
            LOJA,
            BIA,
            VAGAS_PADRAO,
            false,
            NENHUM,
            cb.resumo(),
            DATA,
        );
        let idb = ib.id();
        let eb = Evento::assinar(&pb.par_conta().unwrap(), idb, (0, idb), CorpoEvento::Cadeados(cb), DATA);
        let contas = EstadoDasContas::calcular(&raiz, &[ia, ib], &[ea, eb]);
        assert_eq!(contas.contas.len(), 2);
        Loja { raiz, contas, ana: (pa, ida), bia: (pb, idb) }
    }

    /// Um computador com chaves sorteadas.
    fn computador() -> (Pacote, Chave, Chave) {
        let p = Pacote::novo().unwrap();
        let chave = publica_de(&p.par_conta().unwrap());
        (p, chave, [7; 32])
    }

    impl Loja {
        fn aprovar(&self, quem: &(Pacote, Resumo), chave: Chave, nome: &str) -> Aprovacao {
            let c = Computador { chave, chave_troca: [7; 32], dispositivo: DISPOSITIVO, nome };
            Aprovacao::Loja(AprovacaoLoja::assinar(
                &quem.0.par_loja().unwrap(),
                &quem.0.par_conta().unwrap(),
                quem.1,
                LOJA,
                &c,
                DATA,
            ))
        }

        fn autorizar(&self, quem: &(Pacote, Resumo), chave: Chave, atendente: Chave, valida_ate: &str) -> Autorizacao {
            Autorizacao::assinar(
                &quem.0.par_loja().unwrap(),
                &quem.0.par_conta().unwrap(),
                quem.1,
                LOJA,
                &codigo_do_pedido(&chave, &[7; 32], DISPOSITIVO),
                "Caixa 2",
                valida_ate,
                atendente,
            )
        }

        fn retirar(&self, quem: &(Pacote, Resumo), chaves: &[Chave]) -> RetiradaLoja {
            RetiradaLoja::assinar(
                &quem.0.par_loja().unwrap(),
                &quem.0.par_conta().unwrap(),
                quem.1,
                LOJA,
                chaves,
                "perdido",
                DATA,
                &[0xEE; 32],
            )
            .unwrap()
        }

        fn calcular(&self, aprovacoes: &[Aprovacao], retiradas: &[RetiradaLoja]) -> RegistroPlano {
            RegistroPlano::calcular(&self.raiz, &self.contas, aprovacoes, retiradas)
        }
    }

    #[test]
    fn a_aprovacao_da_loja_vale_e_as_forjadas_nao() {
        let l = loja();
        let (_p, k, _) = computador();
        let boa = l.aprovar(&l.ana, k, "Caixa 2");
        let r = l.calcular(std::slice::from_ref(&boa), &[]);
        assert!(r.autorizada(&k));
        assert_eq!((r.descartados, r.de_conta_desconhecida), (0, 0));
        let Aprovacao::Loja(a) = boa.clone() else { unreachable!() };
        // Assinada pela Bia em nome da Ana (a assinatura de "quem agiu" é de outra conta): descartada.
        let mut em_nome = a.clone();
        em_nome.assinatura_conta =
            formato::assinar(&l.bia.0.par_conta().unwrap(), DominioBeta::AprovacaoLoja, &a.corpo());
        // Sem a chave da loja (assinada por outra loja): descartada.
        let mut sem_loja = a.clone();
        sem_loja.assinatura_loja =
            formato::assinar(&Pacote::novo().unwrap().par_loja().unwrap(), DominioBeta::AprovacaoLoja, &a.corpo());
        for (nome, x) in [("em nome de outra conta", em_nome), ("de outra loja", sem_loja)] {
            let r = l.calcular(&[Aprovacao::Loja(x)], &[]);
            assert!(!r.autorizada(&k), "{nome}");
            assert_eq!(r.descartados, 1, "{nome}");
        }
        // A forma: outro loja_id, o dispositivo vazio ou com espaço, o nome com controle ou espaços sobrando.
        let reassinar = |mut x: AprovacaoLoja| {
            let corpo = x.corpo();
            x.assinatura_loja = formato::assinar(&l.ana.0.par_loja().unwrap(), DominioBeta::AprovacaoLoja, &corpo);
            x.assinatura_conta = formato::assinar(&l.ana.0.par_conta().unwrap(), DominioBeta::AprovacaoLoja, &corpo);
            Aprovacao::Loja(x)
        };
        let formas: [fn(&mut AprovacaoLoja); 6] = [
            |x| x.loja_id = "0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5c".into(),
            |x| x.dispositivo = String::new(),
            |x| x.dispositivo = "um dois".into(),
            |x| x.nome = "Caixa\u{7}2".into(),
            |x| x.nome = " Caixa 2".into(),
            |x| x.aprovado_em = "hoje".into(),
        ];
        for f in formas {
            let mut x = a.clone();
            f(&mut x);
            let r = l.calcular(&[reassinar(x.clone())], &[]);
            assert_eq!((r.autorizada(&k), r.descartados), (false, 1), "{x:?}");
        }
        assert!(l.calcular(&[reassinar(a.clone())], &[]).autorizada(&k), "a reassinatura sozinha não muda nada");
        // De uma conta que este computador não conhece: não é guardada, e é contada à parte.
        let mut desconhecida = a.clone();
        desconhecida.conta = [3; 32];
        let r = l.calcular(&[reassinar(desconhecida)], &[]);
        assert_eq!((r.autorizada(&k), r.descartados, r.de_conta_desconhecida), (false, 0, 1));
    }

    /// A (b) vale com a autorização, o código do pedido (com o dispositivo) e o nome dela; não vale com outro
    /// dispositivo, outro nome, a assinatura de outro atendente ou a autorização forjada.
    #[test]
    fn a_aprovacao_do_atendente() {
        let l = loja();
        let (atendente, ka, _) = computador();
        let (_n, kn, _) = computador();
        let par_at = atendente.par_conta().unwrap();
        let aut = l.autorizar(&l.ana, kn, ka, "2026-11-28T12:10:00-03:00");
        let b = AprovacaoAtendente::assinar(&par_at, aut.clone(), kn, [7; 32], DISPOSITIVO);
        let r = l.calcular(&[Aprovacao::Atendente(b.clone())], &[]);
        assert!(r.autorizada(&kn));
        assert_eq!(Aprovacao::Atendente(b.clone()).conta(), l.ana.1, "a conta da (b) é a da autorização");
        // Outro dispositivo (o código não bate), outro nome, outro atendente, a autorização mexida.
        let outro_dispositivo = AprovacaoAtendente::assinar(&par_at, aut.clone(), kn, [7; 32], "outro-dispositivo");
        let mut outro_nome = b.clone();
        outro_nome.nome = "Caixa 3".into();
        outro_nome.assinatura_atendente =
            formato::assinar(&par_at, DominioBeta::AprovacaoAtendente, &outro_nome.corpo());
        let outro_atendente = AprovacaoAtendente::assinar(
            &Pacote::novo().unwrap().par_conta().unwrap(),
            aut.clone(),
            kn,
            [7; 32],
            DISPOSITIVO,
        );
        let mut aut_mexida = aut.clone();
        aut_mexida.nome = "Caixa 3".into();
        let mexida = AprovacaoAtendente::assinar(&par_at, aut_mexida, kn, [7; 32], DISPOSITIVO);
        for (nome, x) in [
            ("outro dispositivo", outro_dispositivo),
            ("outro nome", outro_nome),
            ("outro atendente", outro_atendente),
            ("a autorização mexida", mexida),
        ] {
            let r = l.calcular(&[Aprovacao::Atendente(x)], &[]);
            assert_eq!((r.autorizada(&kn), r.descartados), (false, 1), "{nome}");
        }
    }

    /// A autorização com uma assinatura só de cada vez errada: a da loja (de outra loja) ou a de quem agiu (a da Bia em
    /// nome da Ana). As duas derrubam a (b).
    #[test]
    fn a_autorizacao_forjada_derruba_a_b() {
        let l = loja();
        let (atendente, ka, _) = computador();
        let (_n, kn, _) = computador();
        let par_at = atendente.par_conta().unwrap();
        let boa = l.autorizar(&l.ana, kn, ka, "2026-11-28T12:10:00-03:00");
        let corpo = boa.corpo();
        let mut outra_loja = boa.clone();
        outra_loja.assinatura_loja =
            formato::assinar(&Pacote::novo().unwrap().par_loja().unwrap(), DominioBeta::Autorizacao, &corpo);
        let mut em_nome = boa.clone();
        em_nome.assinatura_conta = formato::assinar(&l.bia.0.par_conta().unwrap(), DominioBeta::Autorizacao, &corpo);
        for (nome, aut) in [("de outra loja", outra_loja), ("em nome de outra conta", em_nome)] {
            let b = Aprovacao::Atendente(AprovacaoAtendente::assinar(&par_at, aut, kn, [7; 32], DISPOSITIVO));
            let r = l.calcular(&[b], &[]);
            assert_eq!((r.autorizada(&kn), r.descartados), (false, 1), "{nome}");
        }
    }

    /// A retirada com uma assinatura só de cada vez errada: a da loja ou a de quem agiu. Descartada, e a chave continua
    /// autorizada.
    #[test]
    fn a_retirada_forjada() {
        let l = loja();
        let (_p, k, _) = computador();
        let a = l.aprovar(&l.ana, k, "Caixa 2");
        let x = l.retirar(&l.ana, &[k]);
        let corpo = x.corpo();
        let mut outra_loja = x.clone();
        outra_loja.assinatura_loja =
            formato::assinar(&Pacote::novo().unwrap().par_loja().unwrap(), DominioBeta::RetiradaLoja, &corpo);
        let mut em_nome = x.clone();
        em_nome.assinatura_conta = formato::assinar(&l.bia.0.par_conta().unwrap(), DominioBeta::RetiradaLoja, &corpo);
        for (nome, f) in [("de outra loja", outra_loja), ("em nome de outra conta", em_nome)] {
            let r = l.calcular(std::slice::from_ref(&a), &[f]);
            assert_eq!((r.autorizada(&k), r.descartados), (true, 1), "{nome}");
        }
    }

    /// D4: retirar o atendente não derruba quem ele atendeu (a (b) conta como aprovada pela loja), nas duas ordens.
    #[test]
    fn retirar_o_atendente_nao_derruba_quem_ele_atendeu() {
        let l = loja();
        let (atendente, ka, _) = computador();
        let (_n, kn, _) = computador();
        let a = l.aprovar(&l.ana, ka, "Caixa 1");
        let aut = l.autorizar(&l.ana, kn, ka, "2026-11-28T12:10:00-03:00");
        let b = Aprovacao::Atendente(AprovacaoAtendente::assinar(
            &atendente.par_conta().unwrap(),
            aut,
            kn,
            [7; 32],
            DISPOSITIVO,
        ));
        let x = l.retirar(&l.bia, &[ka]);
        for (aps, rs) in [(vec![a.clone(), b.clone()], vec![x.clone()]), (vec![b.clone(), a.clone()], vec![x.clone()])]
        {
            let r = l.calcular(&aps, &rs);
            assert!(!r.autorizada(&ka), "o atendente foi retirado");
            assert!(r.autorizada(&kn), "quem ele atendeu continua");
        }
    }

    /// D2: a identidade é (`chave`, `conta`); 40 variantes da mesma (b) (autorizações com outra validade) contam como
    /// uma, a de menor resumo; a (a) da Ana e a da Bia para a mesma chave são duas identidades.
    #[test]
    fn a_identidade_fica_com_o_menor_resumo() {
        let l = loja();
        let (atendente, ka, _) = computador();
        let (_n, kn, _) = computador();
        let par_at = atendente.par_conta().unwrap();
        let variantes: Vec<Aprovacao> = (0..40)
            .map(|i| {
                let aut = l.autorizar(&l.ana, kn, ka, &format!("2026-11-28T12:{i:02}:00-03:00"));
                Aprovacao::Atendente(AprovacaoAtendente::assinar(&par_at, aut, kn, [7; 32], DISPOSITIVO))
            })
            .collect();
        let menor = variantes.iter().map(Aprovacao::resumo).min().unwrap();
        let r = l.calcular(&variantes, &[]);
        assert_eq!(r.aprovacoes.keys().copied().collect::<Vec<_>>(), vec![menor]);
        assert_eq!(r.fora_do_canonico, 39);
        let mut ao_contrario = variantes.clone();
        ao_contrario.reverse();
        assert_eq!(l.calcular(&ao_contrario, &[]), r);
        let duas = l.calcular(&[l.aprovar(&l.ana, kn, "Caixa 2"), l.aprovar(&l.bia, kn, "Caixa 2")], &[]);
        assert_eq!(duas.aprovacoes.len(), 2);
        assert_eq!(duas.aprovadas_por(&l.bia.1), BTreeSet::from([kn]));
    }

    /// V12-B3: as retiradas são um conjunto canônico. As mesmas, em ordens opostas, dão o mesmo conjunto; uma lista
    /// mista retira as conhecidas; uma lista só de desconhecidas não é guardada.
    #[test]
    fn a_retirada_canonica_em_ordens_opostas() {
        let l = loja();
        let ks: Vec<Chave> = (0..3).map(|_| computador().1).collect();
        let desconhecida = computador().1;
        let aps: Vec<Aprovacao> =
            ks.iter().enumerate().map(|(i, k)| l.aprovar(&l.ana, *k, &format!("Caixa {i}"))).collect();
        let rs = vec![
            l.retirar(&l.ana, &[ks[0], ks[1]]),
            l.retirar(&l.bia, &[ks[1]]),
            l.retirar(&l.ana, &[ks[2], desconhecida]),
            l.retirar(&l.bia, &[desconhecida]),
        ];
        let r = l.calcular(&aps, &rs);
        let mut ao_contrario = rs.clone();
        ao_contrario.reverse();
        assert_eq!(l.calcular(&aps, &ao_contrario), r);
        assert!(ks.iter().all(|k| !r.autorizada(k)), "as três foram retiradas");
        assert!(!r.retiradas_chaves.contains(&desconhecida), "a desconhecida vale quando a aprovação dela chegar");
        assert!(!r.retiradas.contains_key(&rs[3].resumo()), "só de desconhecidas: não é guardada");
        assert!(r.retiradas.contains_key(&rs[2].resumo()), "a mista é guardada pela conhecida");
        // Para a chave 1, ficou a de menor resumo das duas que a listam.
        let menor = rs[0].resumo().min(rs[1].resumo());
        assert!(r.retiradas.contains_key(&menor));
        // A outra só fica se for a escolhida de outra chave.
        let maior = rs[0].resumo().max(rs[1].resumo());
        assert_eq!(r.retiradas.contains_key(&maior), maior == rs[0].resumo(), "a de [0, 1] fica pela chave 0");
        // Quando a aprovação da desconhecida chega, ela passa a valer como retirada, pela que ficou.
        let mut aps2 = aps.clone();
        aps2.push(l.aprovar(&l.ana, desconhecida, "Caixa 9"));
        let r2 = l.calcular(&aps2, &rs);
        assert!(!r2.autorizada(&desconhecida));
    }

    /// Uma cópia do mesmo item com a assinatura estragada, chegando antes, não toma o lugar da boa.
    #[test]
    fn a_copia_estragada_antes_nao_derruba_a_boa() {
        let l = loja();
        let (_p, k, _) = computador();
        let boa = l.aprovar(&l.ana, k, "Caixa 2");
        let Aprovacao::Loja(mut estragada) = boa.clone() else { unreachable!() };
        estragada.assinatura_conta[0] ^= 1;
        let estragada = Aprovacao::Loja(estragada);
        assert_eq!(estragada.resumo(), boa.resumo(), "o mesmo corpo");
        let r = l.calcular(&[estragada.clone(), boa.clone()], &[]);
        assert!(r.autorizada(&k));
        assert_eq!(r.descartados, 1);
        let x = l.retirar(&l.ana, &[k]);
        let mut xe = x.clone();
        xe.assinatura_loja[0] ^= 1;
        let r = l.calcular(&[boa], &[xe, x]);
        assert!(!r.autorizada(&k));
    }

    /// D9 e E5: na origem, a lista nunca tem a chave deste computador; de 1 a 32 chaves; o motivo até 200 bytes. A
    /// lista sai em ordem e sem repetição.
    #[test]
    fn a_retirada_na_origem() {
        let l = loja();
        let propria = [0xEE; 32];
        let assinar = |chaves: &[Chave], motivo: &str| {
            RetiradaLoja::assinar(
                &l.ana.0.par_loja().unwrap(),
                &l.ana.0.par_conta().unwrap(),
                l.ana.1,
                LOJA,
                chaves,
                motivo,
                DATA,
                &propria,
            )
        };
        let e = assinar(&[[1; 32], propria], "").unwrap_err();
        assert_eq!(e.to_string(), TEXTO_RETIRAR_A_SI_MESMO);
        assert!(assinar(&[], "").is_err());
        let muitas: Vec<Chave> = (0..33u8).map(|i| [i; 32]).collect();
        assert!(assinar(&muitas, "").is_err());
        assert!(assinar(&muitas[..32], "").is_ok());
        assert!(assinar(&[[1; 32]], &"m".repeat(201)).is_err());
        let ok = assinar(&[[3; 32], [1; 32], [3; 32]], "  perdido   no  roubo ").unwrap();
        assert_eq!(ok.chaves, vec![[1; 32], [3; 32]]);
        assert_eq!(ok.motivo, "perdido no roubo");
        // Na chegada, a lista com a chave de quem recebe é tratada como qualquer outra (E5).
        let k = computador().1;
        let com_a_minha = RetiradaLoja::assinar(
            &l.ana.0.par_loja().unwrap(),
            &l.ana.0.par_conta().unwrap(),
            l.ana.1,
            LOJA,
            &[k],
            "",
            DATA,
            &propria,
        )
        .unwrap();
        let r = l.calcular(&[l.aprovar(&l.ana, k, "Caixa 2")], &[com_a_minha]);
        assert!(!r.autorizada(&k));
        // B10 da revisão intermediária: 33 chaves na chegada (montada por fora, assinada) é descartada.
        let mut grande = assinar(&[[1; 32]], "").unwrap();
        grande.chaves = (0..33u8).map(|i| [i; 32]).collect();
        let corpo = grande.corpo();
        grande.assinatura_loja = formato::assinar(&l.ana.0.par_loja().unwrap(), DominioBeta::RetiradaLoja, &corpo);
        grande.assinatura_conta = formato::assinar(&l.ana.0.par_conta().unwrap(), DominioBeta::RetiradaLoja, &corpo);
        assert_eq!(l.calcular(&[], &[grande]).descartados, 1);
        // A lista fora de ordem (montada por fora) é descartada na chegada.
        let mut fora = assinar(&[[1; 32], [2; 32]], "").unwrap();
        fora.chaves.reverse();
        let corpo = fora.corpo();
        fora.assinatura_loja = formato::assinar(&l.ana.0.par_loja().unwrap(), DominioBeta::RetiradaLoja, &corpo);
        fora.assinatura_conta = formato::assinar(&l.ana.0.par_conta().unwrap(), DominioBeta::RetiradaLoja, &corpo);
        assert_eq!(l.calcular(&[], &[fora]).descartados, 1);
    }

    /// G11 e V4-M1: o código do pedido cobre o dispositivo e tem a forma de hoje.
    #[test]
    fn o_codigo_do_pedido_cobre_o_dispositivo() {
        let c = codigo_do_pedido(&[1; 32], &[2; 32], "caixa-1");
        assert_eq!(c.len(), 14);
        assert_eq!(c.matches('-').count(), 2);
        assert_ne!(c, codigo_do_pedido(&[1; 32], &[2; 32], "caixa-2"));
        assert_ne!(
            c,
            crate::troca::protocolo4::codigo_de_pedido(&[1; 32], &[2; 32]),
            "o de antes não cobria o dispositivo"
        );
    }

    /// I10 e o doc 23 §4.2: o pior caso de cada item cabe no tamanho máximo. A (b) leva o nome duas vezes (nela e na
    /// autorização): com o nome no máximo de bytes (60 caracteres de 4 bytes) ou de caracteres (80 aspas, que viram
    /// `\"` no JSON), o dispositivo de 64 e a validade longa, ela cabe em 2 KB. A retirada de 32 chaves com o motivo
    /// de 200 aspas cabe em 3,8 KB.
    #[test]
    fn o_pior_caso_cabe() {
        let l = loja();
        let (atendente, ka, _) = computador();
        let (_n, kn, _) = computador();
        let dispositivo = "d".repeat(DISPOSITIVO_MAXIMO);
        let mut maiores = Vec::new();
        for nome in ["😀".repeat(60), "\"".repeat(80)] {
            assert!(nome_valido(&nome), "{nome}");
            let aut = Autorizacao::assinar(
                &l.ana.0.par_loja().unwrap(),
                &l.ana.0.par_conta().unwrap(),
                l.ana.1,
                LOJA,
                &codigo_do_pedido(&kn, &[7; 32], &dispositivo),
                &nome,
                "2026-11-28T12:10:00.123456789-03:00",
                ka,
            );
            let b = Aprovacao::Atendente(AprovacaoAtendente::assinar(
                &atendente.par_conta().unwrap(),
                aut,
                kn,
                [7; 32],
                &dispositivo,
            ));
            assert_eq!(b.confere(&l.raiz, &l.contas), Confere::Sim);
            let json = b.para_json().unwrap();
            maiores.push(json.len());
            assert_eq!(Aprovacao::de_json(&json), Some(b));
        }
        assert!(maiores.iter().all(|&n| n <= tamanho::APROVACAO), "a (b) no pior caso: {maiores:?} bytes");
        assert!(!nome_valido(&"😀".repeat(61)), "acima de 240 bytes");
        assert!(!nome_valido(&"a".repeat(81)), "acima de 80 caracteres");
        let chaves: Vec<Chave> = (0..32u8).map(|i| [i; 32]).collect();
        let x = RetiradaLoja::assinar(
            &l.ana.0.par_loja().unwrap(),
            &l.ana.0.par_conta().unwrap(),
            l.ana.1,
            LOJA,
            &chaves,
            &"\"".repeat(200),
            "2026-11-28T12:10:00.123456789-03:00",
            &[0xEE; 32],
        )
        .unwrap();
        let json = x.para_json().unwrap();
        assert!(json.len() <= tamanho::RETIRADA_BASE + 32 * tamanho::RETIRADA_POR_CHAVE, "{}", json.len());
        assert_eq!(RetiradaLoja::de_json(&json), Some(x));
        // Acima do máximo, na chegada: descartada. Um JSON válido inflado com espaços (que a leitura aceitaria).
        let (atendente2, ka2, _) = computador();
        let aut2 = l.autorizar(&l.ana, kn, ka2, "2026-11-28T12:10:00-03:00");
        let b2 = Aprovacao::Atendente(AprovacaoAtendente::assinar(
            &atendente2.par_conta().unwrap(),
            aut2,
            kn,
            [7; 32],
            DISPOSITIVO,
        ));
        let j2 = b2.para_json().unwrap();
        assert_eq!(Aprovacao::de_json(&format!("{}{j2}", " ".repeat(tamanho::APROVACAO - j2.len()))), Some(b2.clone()));
        assert_eq!(Aprovacao::de_json(&format!("{}{j2}", " ".repeat(tamanho::APROVACAO - j2.len() + 1))), None);
        // A retirada de 1 chave acima do máximo dela (0,7 KB), mas abaixo do de 32 chaves: descartada.
        let uma = l.retirar(&l.ana, &[[1; 32]]);
        let j1 = uma.para_json().unwrap();
        let maximo_de_uma = tamanho::RETIRADA_BASE + tamanho::RETIRADA_POR_CHAVE;
        assert_eq!(RetiradaLoja::de_json(&format!("{}{j1}", " ".repeat(maximo_de_uma - j1.len()))), Some(uma.clone()));
        assert_eq!(RetiradaLoja::de_json(&format!("{}{j1}", " ".repeat(maximo_de_uma - j1.len() + 1))), None);
        let inflada = format!("{}{json}", " ".repeat(tamanho::RETIRADA_BASE + 32 * tamanho::RETIRADA_POR_CHAVE));
        assert_eq!(RetiradaLoja::de_json(&inflada), None);
        eprintln!("pior caso: a (b) {maiores:?} bytes; a retirada de 32 chaves {} bytes", json.len());
    }

    /// O mesmo conjunto em qualquer ordem dá o mesmo registro.
    #[test]
    fn o_registro_nao_depende_da_ordem() {
        let l = loja();
        let ks: Vec<Chave> = (0..4).map(|_| computador().1).collect();
        let aps: Vec<Aprovacao> = ks
            .iter()
            .enumerate()
            .map(|(i, k)| l.aprovar(if i % 2 == 0 { &l.ana } else { &l.bia }, *k, "Caixa"))
            .collect();
        let rs =
            vec![l.retirar(&l.ana, &[ks[0], ks[1]]), l.retirar(&l.bia, &[ks[1], ks[2]]), l.retirar(&l.ana, &[ks[2]])];
        let esperado = l.calcular(&aps, &rs);
        for i in 0..aps.len() {
            for j in 0..rs.len() {
                let mut a = aps.clone();
                a.rotate_left(i);
                let mut r = rs.clone();
                r.rotate_left(j);
                r.swap(0, rs.len() - 1);
                assert_eq!(l.calcular(&a, &r), esperado);
            }
        }
        assert_eq!(esperado.autorizadas(), BTreeSet::from([ks[3]]));
    }

    // -----------------------------------------------------------------------
    // 010 (T007, P2): os tetos das aprovações (doc 23 §4.2 v15).
    // -----------------------------------------------------------------------

    fn chave_sorteada() -> Chave {
        publica_de(&Pacote::novo().unwrap().par_conta().unwrap())
    }

    /// A 33ª aprovação **nova** de uma conta é recusada; a retirada não devolve lugar (a aprovação retirada continua
    /// contando); uma nova de outra conta entra; o guardado acima do teto (de antes) nunca sai; a retirada nunca é
    /// recusada.
    #[test]
    fn t007_trinta_e_duas_por_conta() {
        let l = loja();
        let ks: Vec<Chave> = (0..34).map(|_| chave_sorteada()).collect();
        let guardadas: Vec<Aprovacao> = ks[..32].iter().map(|k| l.aprovar(&l.ana, *k, "Caixa")).collect();
        let retirada = l.retirar(&l.ana, &[ks[0]]);
        let nova_ana = l.aprovar(&l.ana, ks[32], "Caixa");
        let nova_bia = l.aprovar(&l.bia, ks[33], "Caixa");
        let r = RegistroPlano::calcular_com_novas(
            &l.raiz,
            &l.contas,
            &guardadas,
            &[nova_ana.clone(), nova_bia.clone()],
            std::slice::from_ref(&retirada),
        );
        assert_eq!(r.recusados_teto, vec![nova_ana.resumo()], "a 33ª da Ana é recusada, mesmo com uma retirada");
        assert!(r.conhecidas.contains(&ks[33]) && !r.conhecidas.contains(&ks[32]));
        assert_eq!(r.aprovadas_por(&l.ana.1).len(), 32);
        assert!(r.retiradas.contains_key(&retirada.resumo()), "a retirada nunca é recusada");
        // De antes (guardadas acima do teto): ficam todas.
        let mut acima = guardadas.clone();
        acima.push(nova_ana.clone());
        let r = RegistroPlano::calcular_com_novas(&l.raiz, &l.contas, &acima, &[], &[]);
        assert_eq!((r.aprovadas_por(&l.ana.1).len(), r.recusados_teto.len()), (33, 0), "o guardado nunca sai");
        // A mesma aprovação já guardada chegando de novo não é nova.
        let r = RegistroPlano::calcular_com_novas(&l.raiz, &l.contas, &guardadas, &guardadas[..1], &[]);
        assert!(r.recusados_teto.is_empty());
    }

    /// A loja guarda no máximo 2.048 aprovações: com 64 gerentes de 32 aprovações cada, a nova de um 65º gerente
    /// (que ainda tem lugar nos 32 dele) é recusada pelo teto da loja.
    #[test]
    fn t007_duas_mil_e_quarenta_e_oito_na_loja() {
        let l = loja();
        // 63 contas além da Ana e da Bia (a Bia cria 19; cada uma dessas, depois do 1º evento, até 19).
        let (mut criacoes, mut eventos, mut gerentes) = (vec![], vec![], vec![]);
        let contas = contas_com(&l, 63, &mut criacoes, &mut eventos, &mut gerentes);
        assert_eq!(contas.contas.len(), 65);
        let mut lista: Vec<&(Pacote, Resumo)> = vec![&l.ana, &l.bia];
        lista.extend(gerentes.iter());
        let mut guardadas = vec![];
        for g in &lista[..64] {
            for _ in 0..32 {
                guardadas.push(aprovar_por(&l, g, chave_sorteada()));
            }
        }
        assert_eq!(guardadas.len(), APROVACOES_MAXIMAS);
        let nova = aprovar_por(&l, lista[64], chave_sorteada());
        let r = RegistroPlano::calcular_com_novas(&l.raiz, &contas, &guardadas, std::slice::from_ref(&nova), &[]);
        assert_eq!(r.aprovacoes.len(), APROVACOES_MAXIMAS);
        assert_eq!(r.recusados_teto, vec![nova.resumo()], "a 2.049ª é recusada pelo teto da loja");
        // Revisão 24, B10: a origem sabe disso antes (o convite, o atendimento e "aprovar este mesmo").
        assert!(r.loja_sem_lugar_para(Some(&nova.chave()), &nova.conta()));
        assert!(r.loja_sem_lugar_para(None, &nova.conta()), "o convite (a chave ainda não se sabe)");
        let ja = &guardadas[0];
        assert!(!r.loja_sem_lugar_para(Some(&ja.chave()), &ja.conta()), "a que repete uma identidade guardada cabe");
        let um_a_menos = RegistroPlano::calcular(&l.raiz, &contas, &guardadas[1..], &[]);
        assert!(!um_a_menos.loja_sem_lugar_para(Some(&nova.chave()), &nova.conta()));
    }

    /// 010 (T022, P1; doc 23 §5 linha A, V9-M1): a loja cheia ainda aceita a retirada. Com as 2.048 aprovações da vida
    /// dela guardadas, a aprovação nova é recusada pelo teto, mas a retirada nova (de uma chave guardada, por um gerente
    /// que aprovou e por um que nunca aprovou nada) vale: a chave deixa de estar autorizada, nas duas ordens.
    #[test]
    fn t022_a_loja_cheia_aceita_a_retirada() {
        let l = loja();
        let (mut criacoes, mut eventos, mut gerentes) = (vec![], vec![], vec![]);
        let contas = contas_com(&l, 63, &mut criacoes, &mut eventos, &mut gerentes);
        let mut lista: Vec<&(Pacote, Resumo)> = vec![&l.ana, &l.bia];
        lista.extend(gerentes.iter());
        let mut guardadas = vec![];
        for g in &lista[..64] {
            for _ in 0..32 {
                guardadas.push(aprovar_por(&l, g, chave_sorteada()));
            }
        }
        assert_eq!(guardadas.len(), APROVACOES_MAXIMAS);
        let cheia = RegistroPlano::calcular(&l.raiz, &contas, &guardadas, &[]);
        assert!(cheia.loja_sem_lugar_para(None, &l.ana.1), "a loja está cheia");
        let (k0, k1) = (guardadas[0].chave(), guardadas[100].chave());
        assert!(cheia.autorizada(&k0) && cheia.autorizada(&k1));
        let nova = aprovar_por(&l, lista[64], chave_sorteada());
        let pela_ana = l.retirar(&l.ana, &[k0]);
        let pelo_65 = l.retirar(lista[64], &[k1]);
        let retiradas = vec![pela_ana.clone(), pelo_65.clone()];
        let r =
            RegistroPlano::calcular_com_novas(&l.raiz, &contas, &guardadas, std::slice::from_ref(&nova), &retiradas);
        assert_eq!(r.recusados_teto, vec![nova.resumo()], "a aprovação nova não cabe");
        assert!(!r.autorizada(&k0), "a retirada da Ana vale com a loja cheia");
        assert!(!r.autorizada(&k1), "a do gerente que nunca aprovou também");
        assert!(r.retiradas.contains_key(&pela_ana.resumo()) && r.retiradas.contains_key(&pelo_65.resumo()));
        assert_eq!(r.aprovacoes.len(), APROVACOES_MAXIMAS, "a retirada não devolve lugar");
        let mut ao_contrario = retiradas.clone();
        ao_contrario.reverse();
        let r2 =
            RegistroPlano::calcular_com_novas(&l.raiz, &contas, &guardadas, std::slice::from_ref(&nova), &ao_contrario);
        assert_eq!(r2, r);
    }

    /// 010 (T010, P1; doc 23 §4.2, "Testes do tamanho e da viagem"): a loja cheia nos tetos da Beta, medida. 80 contas
    /// (as que a Bia e os gerentes novos criam, até 19 cada), 2.048 aprovações (32 por conta, em 64 contas) e 64
    /// retiradas de 32 chaves (o maior tamanho de retirada). Mede o tamanho do registro em JSON e o tempo de conferir
    /// as aprovações e as retiradas; confere que cabe nos limites de uma passada (20 mil itens e 32 MiB). Pesado: roda à
    /// parte (`--ignored`), e os números vão para a evidência.
    #[test]
    #[ignore]
    fn t010_o_pior_caso_medido() {
        let l = loja();
        let (mut criacoes, mut eventos, mut gerentes) = (vec![], vec![], vec![]);
        let contas = contas_com(&l, 78, &mut criacoes, &mut eventos, &mut gerentes);
        assert_eq!(contas.contas.len(), super::super::contas::CONTAS_MAXIMAS);
        let mut lista: Vec<&(Pacote, Resumo)> = vec![&l.ana, &l.bia];
        lista.extend(gerentes.iter());
        let (mut aprovacoes, mut retiradas) = (vec![], vec![]);
        for g in &lista[..64] {
            let chaves: Vec<Chave> = (0..32).map(|_| chave_sorteada()).collect();
            for k in &chaves {
                aprovacoes.push(aprovar_por(&l, g, *k));
            }
            retiradas.push(
                RetiradaLoja::assinar(
                    &g.0.par_loja().unwrap(),
                    &g.0.par_conta().unwrap(),
                    g.1,
                    LOJA,
                    &chaves,
                    &"m".repeat(tamanho::MOTIVO_BYTES),
                    DATA,
                    &[0xEE; 32],
                )
                .unwrap(),
            );
        }
        let bytes: usize = criacoes.iter().map(|c| c.para_json().unwrap().len()).sum::<usize>()
            + eventos.iter().map(|e| e.para_json().unwrap().len()).sum::<usize>()
            + aprovacoes.iter().map(|a| a.para_json().unwrap().len()).sum::<usize>()
            + retiradas.iter().map(|x| x.para_json().unwrap().len()).sum::<usize>();
        let itens = criacoes.len() + eventos.len() + aprovacoes.len() + retiradas.len();
        let t = std::time::Instant::now();
        let r = RegistroPlano::calcular_com_novas(&l.raiz, &contas, &[], &aprovacoes, &retiradas);
        let tempo = t.elapsed();
        eprintln!(
            "PIOR CASO: {itens} itens, {bytes} bytes ({:.1} MiB), {} aprovações, {} retiradas; conferir: {tempo:?}",
            bytes as f64 / 1_048_576.0,
            r.aprovacoes.len(),
            r.retiradas.len()
        );
        assert_eq!(r.aprovacoes.len(), APROVACOES_MAXIMAS);
        assert_eq!(r.retiradas.len(), 64);
        assert!(itens <= super::super::ingresso::ITENS_MAXIMOS, "{itens} itens");
        assert!(bytes <= 32 * 1024 * 1024, "{bytes} bytes");
    }

    /// 010 (T010, P2; B-14 da revisão 29): uma aprovação **guardada** que não confere (um banco restaurado, ou mexido
    /// por fora) não entra nas posições das recusadas novas: sem o filtro, a posição dela menos as guardadas estouraria.
    #[test]
    fn t010_a_guardada_que_nao_confere_nao_vira_posicao_de_nova() {
        let l = loja();
        let mut guardada_ruim = l.aprovar(&l.ana, [81; 32], "Caixa G");
        let Aprovacao::Loja(a) = &mut guardada_ruim else { unreachable!() };
        a.assinatura_conta[0] ^= 1;
        let guardada_boa = l.aprovar(&l.ana, [82; 32], "Caixa H");
        let mut nova_ruim = l.aprovar(&l.ana, [83; 32], "Caixa N");
        let Aprovacao::Loja(n) = &mut nova_ruim else { unreachable!() };
        n.assinatura_conta[0] ^= 1;
        let nova_boa = l.aprovar(&l.ana, [84; 32], "Caixa M");
        let r = RegistroPlano::calcular_com_novas(
            &l.raiz,
            &l.contas,
            &[guardada_ruim, guardada_boa],
            &[nova_ruim, nova_boa],
            &[],
        );
        assert_eq!(r.aprovacoes_recusadas, BTreeSet::from([0]), "só a nova ruim, na posição dela entre as novas");
        assert!(r.autorizada(&[84; 32]) && r.autorizada(&[82; 32]));
    }

    fn aprovar_por(l: &Loja, quem: &(Pacote, Resumo), chave: Chave) -> Aprovacao {
        l.aprovar(quem, chave, "Caixa")
    }

    /// As contas da `l` mais `n` gerentes novos (a Bia cria até 19; cada um desses, depois do 1º evento, até 19).
    fn contas_com(
        l: &Loja,
        n: usize,
        criacoes: &mut Vec<Criacao>,
        eventos: &mut Vec<Evento>,
        gerentes: &mut Vec<(Pacote, Resumo)>,
    ) -> EstadoDasContas {
        // O estado parte do da loja (Ana e Bia) e cresce a cada criação (só as pontas importam para criar a próxima).
        let mut estado = l.contas.clone();
        // O criador da vez: a Bia e, depois, os gerentes novos, em ordem (por índice: o `Pacote` não se copia).
        let mut proximo: Option<usize> = None;
        let mut feitos = 0;
        while feitos < n {
            let quem: &(Pacote, Resumo) = match proximo {
                None => &l.bia,
                Some(i) => &gerentes[i],
            };
            let mut novos: Vec<(Pacote, Resumo)> = vec![];
            for _ in 0..19 {
                if feitos == n {
                    break;
                }
                let novo = quem.0.para_conta_nova().unwrap();
                let cad = cadeados(&novo);
                let par = quem.0.par_conta().unwrap();
                let ponta = estado.ponta(&quem.1).unwrap();
                let criador = Criador { par: &par, conta: quem.1, ponta };
                let c = Criacao::assinar(
                    &novo.par_loja().unwrap(),
                    &novo.par_conta().unwrap(),
                    Some(&criador),
                    LOJA,
                    &format!("0193a1b2-c3d4-7e5f-8a9b-3000000000{feitos:02}"),
                    VAGAS_PADRAO,
                    false,
                    NENHUM,
                    cad.resumo(),
                    DATA,
                );
                let id = c.id();
                let e = Evento::assinar(&novo.par_conta().unwrap(), id, (0, id), CorpoEvento::Cadeados(cad), DATA);
                // O estado só cresce: aplica a criação e o 1º evento sobre o anterior (pela ponta do criador).
                acrescentar(&mut estado, &c, &e, quem);
                criacoes.push(c);
                eventos.push(e);
                novos.push((novo, id));
                feitos += 1;
            }
            gerentes.extend(novos);
            proximo = Some(proximo.map_or(0, |i| i + 1));
        }
        estado
    }

    /// Acrescenta ao estado a criação `c` (feita por `quem`) e o 1º evento `e` da conta nova, como o cálculo faria.
    fn acrescentar(estado: &mut EstadoDasContas, c: &Criacao, e: &Evento, quem: &(Pacote, Resumo)) {
        let id = c.id();
        estado.contas.get_mut(&quem.1).unwrap().nos.insert(id, c.criador_posicao);
        let mut conta = estado.contas[&quem.1].clone();
        conta.id = id;
        conta.chave = c.chave_nova;
        conta.usuario_id = c.usuario_id.clone();
        conta.criador = Some(quem.1);
        conta.resumo_cadeados = c.resumo_cadeados;
        conta.nos = BTreeMap::from([(id, 0), (e.resumo(), 1)]);
        conta.cadeados = None;
        estado.contas.insert(id, conta);
    }

    fn livres(l: &Loja, quem: &(Pacote, Resumo), geracao: u32, acoes: &[&str]) -> Livres {
        Livres::assinar(
            &quem.0.par_loja().unwrap(),
            &quem.0.par_conta().unwrap(),
            quem.1,
            &l.raiz.loja_id,
            geracao,
            acoes.iter().map(|a| a.to_string()).collect(),
            DATA,
        )
    }

    /// 010 (T014; desenho A §4.3): o item `livres` assinado pela loja e pela conta confere; o forjado, o de outro
    /// domínio e o da conta desconhecida não; o JSON volta igual e acima de 2 KB nem é lido.
    #[test]
    fn t014_o_item_livres_confere_pelas_duas_assinaturas() {
        let l = loja();
        let item = livres(&l, &l.bia, 1, &["estornar", "financeiro"]);
        assert_eq!(item.confere(&l.raiz, &l.contas), Confere::Sim);
        let json = item.para_json().unwrap();
        assert_eq!(Livres::de_json(&json), Some(item.clone()));
        // Assinado pela conta de outra pessoa (a da Ana no lugar da Bia): não confere.
        let mut trocado = item.clone();
        trocado.assinatura_conta =
            formato::assinar(&l.ana.0.par_conta().unwrap(), DominioBeta::LivresLoja, &item.corpo());
        assert_eq!(trocado.confere(&l.raiz, &l.contas), Confere::Nao);
        // A mesma assinatura num domínio vizinho (a retirada) não vale aqui.
        let mut outro = item.clone();
        outro.assinatura_loja =
            formato::assinar(&l.bia.0.par_loja().unwrap(), DominioBeta::RetiradaLoja, &item.corpo());
        assert_eq!(outro.confere(&l.raiz, &l.contas), Confere::Nao);
        // Uma conta que não existe aqui.
        let mut desconhecida = item.clone();
        desconhecida.conta = [9; 32];
        desconhecida.assinatura_loja =
            formato::assinar(&l.bia.0.par_loja().unwrap(), DominioBeta::LivresLoja, &desconhecida.corpo());
        assert_eq!(desconhecida.confere(&l.raiz, &l.contas), Confere::ContaDesconhecida);
        // O tamanho: 2.001 bytes nem é lido (espaços no fim mantêm o JSON válido); 2.000 é.
        let mut grande = json.clone();
        grande.push_str(&" ".repeat(tamanho::LIVRES - json.len()));
        assert!(Livres::de_json(&grande).is_some(), "2.000 bytes");
        grande.push(' ');
        assert!(Livres::de_json(&grande).is_none(), "2.001 bytes");
    }

    /// Mutante M6a da campanha `opus_0412_mut3`: o item do lote (depois dos `completos`) só vale se a chave conferida na
    /// viagem é a da conta. Pela viagem isso sempre bate (o id da conta é o resumo de um corpo que leva a chave), então
    /// a guarda é uma segunda proteção, e o teste chama a escolha direto, com a chave errada ou sem nenhuma.
    #[test]
    fn t020_o_livres_do_lote_so_vale_com_a_chave_da_conta() {
        let l = loja();
        let item = livres(&l, &l.bia, 1, &["estornar"]);
        let chave_bia = l.contas.conta(&l.bia.1).unwrap().chave;
        let chave_ana = l.contas.conta(&l.ana.1).unwrap().chave;
        let escolher = |m: &BTreeMap<Resumo, Chave>| {
            EscolhaLivres::calcular_com(&l.raiz, &l.contas, std::slice::from_ref(&item), 0, Some(m))
        };
        let certa = escolher(&BTreeMap::from([(l.bia.1, chave_bia)]));
        assert_eq!(certa.escolhido.as_ref(), Some(&item), "com a chave da conta, vale");
        for (caso, m) in [("outra chave", BTreeMap::from([(l.bia.1, chave_ana)])), ("sem chave", BTreeMap::new())] {
            let e = escolher(&m);
            assert_eq!(e.escolhido, None, "{caso}: não vale");
            assert_eq!(e.recusados, BTreeSet::from([0]), "{caso}: recusado");
        }
    }

    /// 010 (T014; parecer 44, M-1): os bytes do `livres` montados à mão (desenho A §4.3, com a contagem das ações na
    /// frente da lista, B-7(a)) e cada campo coberto pelas duas assinaturas.
    #[test]
    fn t014_os_bytes_do_item_livres() {
        fn u32be(n: u32) -> Vec<u8> {
            n.to_be_bytes().to_vec()
        }
        fn texto(t: &str) -> Vec<u8> {
            [u32be(t.len() as u32), t.as_bytes().to_vec()].concat()
        }
        let l = loja();
        let item = livres(&l, &l.bia, 7, &["estornar", "financeiro"]);
        let esperado = [
            texto(&l.raiz.loja_id),
            u32be(7),
            u32be(2),
            texto("estornar"),
            texto("financeiro"),
            l.bia.1.to_vec(),
            texto(DATA),
        ]
        .concat();
        assert_eq!(item.corpo(), esperado);
        assert_eq!(item.confere(&l.raiz, &l.contas), Confere::Sim);
        let mudancas: [(&str, fn(&mut Livres)); 5] = [
            ("loja_id", |x| x.loja_id = "0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5c".into()),
            ("geracao", |x| x.geracao = 8),
            ("acoes", |x| x.acoes = vec!["estornar".into()]),
            ("conta", |x| x.conta = [9; 32]),
            ("assinado_em", |x| x.assinado_em = "2026-11-28T12:00:01-03:00".into()),
        ];
        for (campo, mudar) in mudancas {
            let mut f = item.clone();
            mudar(&mut f);
            assert_ne!(f.corpo(), item.corpo(), "{campo} está no corpo");
            let corpo = f.corpo();
            assert!(
                !formato::conferir(DominioBeta::LivresLoja, &l.raiz.chave_loja, &corpo, &f.assinatura_loja),
                "{campo}: a assinatura da loja reprova"
            );
            let chave_bia = l.contas.conta(&l.bia.1).unwrap().chave;
            assert!(
                !formato::conferir(DominioBeta::LivresLoja, &chave_bia, &corpo, &f.assinatura_conta),
                "{campo}: a da conta também"
            );
        }
    }

    /// 010 (T014; desenho A §4.3): a forma. Geração de 1 a 1.000.000; ações só de `ACOES_DO_GERENTE`, em ordem e sem
    /// repetição (nenhuma e todas valem).
    #[test]
    fn t014_a_forma_do_item_livres() {
        let l = loja();
        let todas: Vec<&str> = {
            let mut v: Vec<&str> = crate::servico::api::ACOES_DO_GERENTE.iter().map(|(id, _)| *id).collect();
            v.sort_unstable();
            v
        };
        for (geracao, acoes, vale) in [
            (1, vec![], true),
            (GERACAO_MAXIMA, todas.clone(), true),
            (0, vec![], false),
            (GERACAO_MAXIMA + 1, vec![], false),
            (2, vec!["financeiro", "estornar"], false),
            (2, vec!["estornar", "estornar"], false),
            (2, vec!["vender"], false),
            (2, vec!["precos"], false),
        ] {
            let item = livres(&l, &l.bia, geracao, &acoes);
            let esperado = if vale { Confere::Sim } else { Confere::Nao };
            assert_eq!(item.confere(&l.raiz, &l.contas), esperado, "geração {geracao}, ações {acoes:?}");
        }
        // O pior caso (todas as ações) cabe nos 2 KB.
        let pior = livres(&l, &l.bia, GERACAO_MAXIMA, &todas).para_json().unwrap();
        println!("T014 pior caso: livres = {} bytes (máximo {})", pior.len(), tamanho::LIVRES);
        assert!(pior.len() <= tamanho::LIVRES, "o pior caso tem {} bytes", pior.len());
        // Outra loja.
        let mut outra = livres(&l, &l.bia, 1, &[]);
        outra.loja_id = "0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5c".into();
        assert_eq!(outra.confere(&l.raiz, &l.contas), Confere::Nao);
    }
}
