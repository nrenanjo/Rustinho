//! 0.9.19 Beta, fase B (010, T003; doc 23 v15 §4.3; desenho da fase B v6 §3.3, D3, D10, E14, F2, F9, H12): as contas
//! dos gerentes.
//!
//! - **A criação** ([`Criacao`]): a chave nova, o criador e a posição dela na corrente do criador, o `usuario_id`, as
//!   vagas, o sucessor, o "substitui", o resumo dos cadeados iniciais e a data, com **três assinaturas sobre o mesmo
//!   corpo**: a da loja, a do criador e a da chave nova. **O id da conta é o resumo da criação** (sem as assinaturas):
//!   duas criações da mesma chave nova são duas contas.
//! - **A primeira criação** (a do primeiro gerente, na criação da loja) é a única sem criador e só tem duas assinaturas
//!   (E14); ela só vale se o id dela for o `conta_primeira` da linha-raiz (D3). Grava `vagas = 0` (F9).
//! - **Os eventos** ([`Evento`]): a conta, a posição, o anterior, o corpo ([`CorpoEvento`]: os cadeados, passar e
//!   aceitar vagas e, desde a fase A, deixar de ser gerente e sair da loja), a data e a assinatura da chave própria da
//!   conta.
//! - **A corrente:** a criação de uma conta é o nó de posição 0 da corrente dela; o primeiro evento (posição 1) é o
//!   conjunto de cadeados que a criação resumiu (F2); cada evento cita o anterior, da mesma conta, na posição de baixo.
//!   Uma criação feita por um gerente é também um evento da corrente dele, na posição `criador_posicao` (E14).
//! - **O estado** ([`EstadoDasContas::calcular`]) é calculado do conjunto de criações e eventos e é o mesmo em qualquer
//!   ordem de chegada: um item vale se o que vem antes dele vale e as assinaturas conferem. **Nada que já valia deixa de
//!   valer** (não há disputa: duas pontas na mesma posição convivem). O cálculo usa uma fila (cada item é acordado pelo
//!   nó de que depende), sem varredura repetida.
//! - **Os tamanhos máximos** ([`formato::tamanho`]) valem na origem e na chegada ([`Criacao::de_json`],
//!   [`Evento::de_json`]).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use ring::signature::Ed25519KeyPair;
use serde::{Deserialize, Serialize};

use super::conjuntos::{self, Conjunto};
use super::formato::{self, hex_64_opcional, hex_fixo, tamanho, Corpo, DominioBeta, Resumo, NENHUM};
use super::loja::{publica_de, Cadeados, LinhaRaiz};
use super::{Assinatura, Chave};
use crate::erro::{Erro, Resultado};

/// O máximo de vagas que uma criação entrega (doc 23 §4.3: de 0 a 63).
pub const VAGAS_MAXIMAS: u32 = 63;
/// As vagas que a B grava numa criação que não é a primeira (E14; a A passa a validar).
pub const VAGAS_PADRAO: u32 = 2;

/// 010 (T007; doc 23 §4.2 v15, V8-M1 a V14-B2): os eventos guardados por conta são no máximo 29: **20 comuns** (trocar a
/// senha, o código de recuperação, criar contas, passar e aceitar vagas) e 9 lugares reservados aos tipos da fase A
/// (3 "deixar de ser gerente", 3 "sair da loja", 3 sucessores; a saída e o sucessor não gastam mudança comum). A
/// criação da própria conta (o nó de posição 0) não conta (H12).
pub const MUDANCAS_COMUNS: usize = 20;
/// Os lugares reservados por conta aos tipos da fase A (a saída e o sucessor).
#[cfg(test)]
pub const MUDANCAS_RESERVADAS: usize = 9;
/// As contas guardadas na vida da loja (doc 23 §4.2 v15).
pub const CONTAS_MAXIMAS: usize = 80;
/// O texto na origem quando a loja já tem 80 contas (V11-B6).
pub const TEXTO_LIMITE_DE_CONTAS: &str = "A loja chegou ao limite de contas de gerente.";
/// O texto na origem quando a conta já usou as 20 mudanças comuns (V11-B6).
/// T023 (plano §3.1; parecer 112, M-1; 117, B-6): diz o que a conta ainda faz; 017 (T011): também as duas saídas.
pub const TEXTO_SEM_MUDANCAS: &str =
    "Esta conta de gerente já usou todas as mudanças: não dá mais para trocar a senha nem criar gerentes com ela. A \
     conta continua entrando normalmente. Você ainda pode deixar de ser gerente ou sair da loja, em \"Minha conta\".";

/// 010 (T008, revisão 24, A2): quantas cópias de um mesmo corpo (o mesmo id ou o mesmo resumo, com assinaturas
/// diferentes) são conferidas num cálculo. Só uma pode ser a verdadeira; as outras só existem por falsificação, e cada
/// uma custava uma conferência (e uma comparação com todas as anteriores). As que passam disso ficam fora deste cálculo
/// **sem** ir para a memória de recusas (não foram conferidas: a verdadeira pode estar entre elas, e um caixa honesto a
/// manda sozinha). O guardado vem antes do que chegou, então a cópia guardada é sempre conferida.
pub const CANDIDATOS_MAXIMOS: usize = 4;

/// As três assinaturas de uma criação (o id cobre o resto): a da loja, a da chave nova e a do criador.
pub type AssinaturasDaCriacao = (Assinatura, Assinatura, Option<Assinatura>);

/// 010 (T007, P1): as cotas do que é **novo** (o que não estava guardado): chegando a um teto, o novo é recusado, e o
/// guardado nunca sai (doc 23 §4.2 v15).
struct Cotas<'a> {
    guardados: &'a BTreeSet<Resumo>,
    contas: usize,
    por_conta: BTreeMap<Resumo, usize>,
    /// 010 (T015, P2): os lugares de sucessor já usados por conta (no máximo [`SUCESSORES_MAXIMOS`]).
    sucessores: BTreeMap<Resumo, usize>,
}

/// 010 (T015, P2; doc 23 §4.3): os sucessores por conta, nos lugares reservados (não gastam mudança comum).
pub const SUCESSORES_MAXIMOS: usize = 3;

impl Cotas<'_> {
    /// A primeira conta (a do `conta_primeira` da linha-raiz) passa a valer: se ela é nova (nada guardado), ocupa um
    /// dos 80 lugares e ganha as 20 mudanças dela.
    fn entrar_primeira(&mut self, id: &Resumo) {
        if !self.guardados.contains(id) && !self.por_conta.contains_key(id) {
            self.por_conta.insert(*id, MUDANCAS_COMUNS);
            self.contas = self.contas.saturating_sub(1);
        }
    }

    /// Um nó novo da corrente de `dono` (e, se `cria`, também uma conta nova) cabe? Se cabe, gasta a cota. T015 (P2): a
    /// criação `sucessor` usa um dos 3 lugares reservados do `dono`, e não uma mudança comum; ela conta no teto das 80
    /// contas.
    fn gastar(&mut self, no: &Resumo, dono: &Resumo, cria: bool, sucessor: bool) -> bool {
        if self.guardados.contains(no) {
            return true;
        }
        if cria && self.contas == 0 {
            return false;
        }
        if sucessor {
            let usados = self.sucessores.get(dono).copied().unwrap_or(0);
            if usados >= SUCESSORES_MAXIMOS {
                return false;
            }
            self.sucessores.insert(*dono, usados + 1);
        } else {
            let resta = self.por_conta.get(dono).copied().unwrap_or(0);
            if resta == 0 {
                return false;
            }
            self.por_conta.insert(*dono, resta - 1);
        }
        if cria {
            self.contas -= 1;
            self.por_conta.insert(*no, MUDANCAS_COMUNS);
        }
        true
    }
}

// ---------------------------------------------------------------------------
// A criação.
// ---------------------------------------------------------------------------

/// A criação de uma conta de gerente (§3.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Criacao {
    pub loja_id: String,
    /// A chave pública própria da conta nova (tem de ser diferente da chave da loja, D10).
    #[serde(with = "hex_fixo")]
    pub chave_nova: Chave,
    /// O id da conta de quem cria, ou zeros na primeira.
    #[serde(with = "hex_fixo")]
    pub criador: Resumo,
    /// A posição desta criação na corrente do criador (0 na primeira).
    pub criador_posicao: u32,
    /// O nó da corrente do criador logo abaixo (zeros na primeira).
    #[serde(with = "hex_fixo")]
    pub criador_anterior: Resumo,
    /// A linha da `usuario` da pessoa (UUID).
    pub usuario_id: String,
    pub vagas: u32,
    pub sucessor: bool,
    /// A conta que esta substitui, ou zeros.
    #[serde(with = "hex_fixo")]
    pub substitui: Resumo,
    /// O resumo dos cadeados iniciais ([`Cadeados::resumo`]).
    #[serde(with = "hex_fixo")]
    pub resumo_cadeados: Resumo,
    pub criada_em: String,
    /// As saídas que quem promoveu já conhecia, mesmo que nenhuma: todas as desta pessoa e as dos outros cadastros, que ainda
    /// podem ser dela. `None`: a criação da loja e as da dev.3, que não diziam.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "formato::hex_lista_opcional")]
    pub apos_saidas: Option<Vec<Resumo>>,
    /// Última definição de senha de caixa que a promoção já conhecia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub senha_caixa_em: Option<i64>,
    /// 0.9.20: a senha desta conta não foi criada agora: é a que a pessoa já usava, desde então (em microssegundos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub senha_em: Option<i64>,
    #[serde(with = "hex_fixo")]
    pub assinatura_loja: Assinatura,
    /// A do criador (a primeira criação não tem).
    #[serde(with = "hex_64_opcional", default, skip_serializing_if = "Option::is_none")]
    pub assinatura_criador: Option<Assinatura>,
    #[serde(with = "hex_fixo")]
    pub assinatura_nova: Assinatura,
}

/// Quem cria uma conta (o par da chave própria, o id da conta e o nó da ponta da corrente dele).
pub struct Criador<'a> {
    pub par: &'a Ed25519KeyPair,
    pub conta: Resumo,
    /// A posição e o resumo da ponta da corrente do criador ([`EstadoDasContas::ponta`]).
    pub ponta: (u32, Resumo),
}

impl Criacao {
    /// Monta e assina a criação. `par_loja` é o da chave da loja e `par_nova`, o da chave própria da conta nova; sem
    /// `criador`, é a primeira criação (a do primeiro gerente: `vagas`, `sucessor` e `substitui` vão zerados, F9). Não diz
    /// as saídas conhecidas, como na dev.3: quem promove usa o [`Self::assinar_apos`].
    #[allow(clippy::too_many_arguments)]
    pub fn assinar(
        par_loja: &Ed25519KeyPair,
        par_nova: &Ed25519KeyPair,
        criador: Option<&Criador>,
        loja_id: &str,
        usuario_id: &str,
        vagas: u32,
        sucessor: bool,
        substitui: Resumo,
        resumo_cadeados: Resumo,
        criada_em: &str,
    ) -> Criacao {
        Self::assinar_apos(
            par_loja,
            par_nova,
            criador,
            loja_id,
            usuario_id,
            vagas,
            sucessor,
            substitui,
            resumo_cadeados,
            criada_em,
            None,
            None,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn assinar_apos(
        par_loja: &Ed25519KeyPair,
        par_nova: &Ed25519KeyPair,
        criador: Option<&Criador>,
        loja_id: &str,
        usuario_id: &str,
        vagas: u32,
        sucessor: bool,
        substitui: Resumo,
        resumo_cadeados: Resumo,
        criada_em: &str,
        apos_saidas: Option<Vec<Resumo>>,
        senha_caixa_em: Option<i64>,
        senha_em: Option<i64>,
    ) -> Criacao {
        let (de, posicao, anterior) = match criador {
            Some(c) => (c.conta, c.ponta.0 + 1, c.ponta.1),
            None => (NENHUM, 0, NENHUM),
        };
        let primeira = criador.is_none();
        let mut c = Criacao {
            loja_id: loja_id.to_string(),
            chave_nova: publica_de(par_nova),
            criador: de,
            criador_posicao: posicao,
            criador_anterior: anterior,
            usuario_id: usuario_id.to_string(),
            vagas: if primeira { 0 } else { vagas },
            sucessor: !primeira && sucessor,
            substitui: if primeira { NENHUM } else { substitui },
            resumo_cadeados,
            criada_em: criada_em.to_string(),
            apos_saidas,
            senha_caixa_em,
            senha_em,
            assinatura_loja: [0; 64],
            assinatura_criador: None,
            assinatura_nova: [0; 64],
        };
        let corpo = c.corpo();
        c.assinatura_loja = formato::assinar(par_loja, DominioBeta::ContaCriacao, &corpo);
        c.assinatura_criador = criador.map(|k| formato::assinar(k.par, DominioBeta::ContaCriacao, &corpo));
        c.assinatura_nova = formato::assinar(par_nova, DominioBeta::ContaCriacao, &corpo);
        c
    }

    /// Os bytes canônicos (sem as assinaturas).
    pub fn corpo(&self) -> Vec<u8> {
        let corpo = Corpo::novo()
            .texto(&self.loja_id)
            .fixo(&self.chave_nova)
            .fixo(&self.criador)
            .numero(self.criador_posicao)
            .fixo(&self.criador_anterior)
            .texto(&self.usuario_id)
            .numero(self.vagas)
            .booleano(self.sucessor)
            .fixo(&self.substitui)
            .fixo(&self.resumo_cadeados)
            .texto(&self.criada_em);
        // Sem a lista, conservar os bytes das criações já assinadas pela dev.3. A vazia entra: ela também é assinada.
        let mut corpo = match &self.apos_saidas {
            Some(saidas) => corpo.lista(saidas),
            None => corpo,
        };
        for (nome, em) in [("senhaCaixaEm", self.senha_caixa_em), ("senhaEm", self.senha_em)] {
            if let Some(em) = em {
                corpo = corpo.texto(&format!("{nome}={em}"));
            }
        }
        corpo.fim()
    }

    /// O id da conta: o resumo da criação.
    pub fn id(&self) -> Resumo {
        formato::resumo(DominioBeta::ContaCriacao, &self.corpo())
    }

    /// 010 (T008, revisão 24, A2): as assinaturas desta cópia (com o id, identificam a cópia).
    pub fn assinaturas(&self) -> AssinaturasDaCriacao {
        (self.assinatura_loja, self.assinatura_nova, self.assinatura_criador)
    }

    /// É a primeira (sem criador)?
    pub fn primeira(&self) -> bool {
        self.criador == NENHUM
    }

    /// O formato e as duas assinaturas que não dependem do criador (a da loja e a da chave nova) conferem? A do
    /// criador só é conferida quando a conta dele vale ([`EstadoDasContas::calcular`]).
    pub fn confere_sem_o_criador(&self, raiz: &LinhaRaiz) -> bool {
        let campos = self.loja_id == raiz.loja_id
            && formato::uuid_valido(&self.usuario_id)
            && formato::data_valida(&self.criada_em)
            && self.chave_nova != raiz.chave_loja
            && self.vagas <= VAGAS_MAXIMAS;
        let forma = if self.primeira() {
            self.criador_posicao == 0
                && self.criador_anterior == NENHUM
                && self.assinatura_criador.is_none()
                && self.vagas == 0
                && !self.sucessor
                && self.substitui == NENHUM
                && self.apos_saidas.is_none()
                && self.senha_caixa_em.is_none()
                && self.senha_em.is_none()
        } else {
            // A posição 1 de toda corrente é o primeiro conjunto de cadeados: uma criação começa na 2.
            self.criador_posicao >= 2
                && self.criador_anterior != NENHUM
                && self.assinatura_criador.is_some()
                && self.apos_saidas.as_deref().is_none_or(outras_validas)
                && self.senha_caixa_em.is_none_or(|em| em > 0)
                && self.senha_em.is_none_or(|em| em > 0)
        };
        let corpo = self.corpo();
        campos
            && forma
            && formato::conferir(DominioBeta::ContaCriacao, &raiz.chave_loja, &corpo, &self.assinatura_loja)
            && formato::conferir(DominioBeta::ContaCriacao, &self.chave_nova, &corpo, &self.assinatura_nova)
    }

    /// O JSON como viaja, se couber no tamanho máximo (na origem; V10-A1).
    pub fn para_json(&self) -> Resultado<String> {
        para_json(self, tamanho::CRIACAO)
    }

    /// Lê uma criação que chegou: acima do tamanho máximo, ou com o formato errado, é descartada (`None`).
    pub fn de_json(texto: &str) -> Option<Criacao> {
        de_json(texto, tamanho::CRIACAO)
    }
}

// ---------------------------------------------------------------------------
// Os eventos.
// ---------------------------------------------------------------------------

/// 010 (T014; desenho A §4.1): as passagens citadas num "aceitar vagas": de 1 a 8.
pub const PASSAGENS_MAXIMAS: usize = 8;
/// As `vistas` de uma saída: até 80 ids cortados em 16 bytes (o número de contas da loja).
pub const VISTAS_MAXIMAS: usize = CONTAS_MAXIMAS;
/// O texto da senha de operador num "deixar de ser gerente" (DA5): no máximo 200 bytes.
pub const SENHA_OPERADOR_BYTES: usize = 200;
/// Um id de conta cortado nos 16 primeiros bytes (as `vistas`).
pub type IdCurto = [u8; 16];

/// O corpo de um evento de conta. Na B, só o conjunto de cadeados; a fase A (T014) acrescenta passar e aceitar vagas e
/// as duas saídas. Um tipo que este programa não conhece é descartado na leitura.
///
/// **Os nomes no JSON e no corpo assinado são fixos** (DA1(b)): cada variante tem o próprio `rename`, e não um
/// `rename_all` (o `lowercase` daria `passarvagas`). O `cadeados` continua com os mesmos bytes, o mesmo resumo e o
/// mesmo JSON da B (o teste `t014_a_resposta_conhecida_da_b`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum CorpoEvento {
    #[serde(rename = "cadeados")]
    Cadeados(Cadeados),
    #[serde(rename = "passar_vagas")]
    PassarVagas(PassarVagas),
    #[serde(rename = "aceitar_vagas")]
    AceitarVagas(AceitarVagas),
    #[serde(rename = "deixar_de_ser_gerente")]
    DeixarDeSerGerente(DeixarDeSerGerente),
    #[serde(rename = "sair_da_loja")]
    SairDaLoja(SairDaLoja),
    #[serde(rename = "retirar_gerencia")]
    RetirarGerencia(RetirarGerencia),
    #[serde(rename = "juntar_usuarios")]
    JuntarUsuarios(JuntarUsuarios),
}

/// 0.9.20: os dois cadastros são da mesma pessoa. É um fato, sem lado: todas as junções aceitas valem, em qualquer ordem, e a
/// pessoa é o conjunto de cadastros que elas ligam. O cargo é decidido à parte: para ficar como caixa, uma
/// [`RetirarGerencia`] como as outras; para continuar gerente, as contas e as saídas anotadas aqui.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JuntarUsuarios {
    pub anterior: String,
    /// O cadastro que fica à vista, se nenhuma outra junção da mesma pessoa tiver uma data maior.
    pub principal: String,
    /// Quando a senha que a pessoa usa foi criada (em nanossegundos), sempre depois das junções dela já conhecidas.
    pub data: String,
    /// As contas da pessoa que continuam gerentes, com o id cortado. Vazia quando ela fica como caixa.
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "formato::hex_lista")]
    pub contas: Vec<IdCurto>,
    /// As saídas que quem juntou já conhecia: nenhuma delas alcança as `contas`.
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "formato::hex_lista")]
    pub apos: Vec<Resumo>,
    /// Só um dos cadastros era de gerente, e quem juntou escolheu que a pessoa continua gerente.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gerente: bool,
    /// A taxa de comissão que o gerente escolheu, quando os dois cadastros tinham taxas diferentes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taxa: Option<TaxaEscolhida>,
}

/// 0.9.20: a taxa de comissão de uma pessoa e quando ela foi escolhida (em microssegundos). Vale a última.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxaEscolhida {
    pub em: i64,
    /// Em centésimos de 1%. `None`: sem taxa.
    pub valor: Option<i64>,
}

/// A corrente é de quem autorizou. O alvo é a conta específica que perde os poderes.
/// Uma promoção posterior cria uma conta diferente.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RetirarGerencia {
    #[serde(with = "hex_fixo")]
    pub alvo: Resumo,
    pub excluir: bool,
    pub tentativa: u32,
    #[serde(with = "formato::hex_lista")]
    pub vistas: Vec<IdCurto>,
    /// As junções desta pessoa que quem retirou já conhecia: uma que não esteja aqui e escolha o cargo de gerente é uma escolha
    /// oposta, feita sem saber desta ([`EstadoDasContas::cargo_a_confirmar`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "formato::hex_lista")]
    pub juncoes: Vec<Resumo>,
    /// O cargo estava por confirmar e a pessoa fica como caixa: continua a senha de caixa que ela já usava, e não a da
    /// promoção que não valeu.
    pub manter_senha: bool,
}

/// "Passar vagas" (doc 23 §4.3): a conta entrega `vagas` (de 1 a 63) à conta `para` (nunca zeros nem ela mesma).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PassarVagas {
    #[serde(with = "hex_fixo")]
    pub para: Resumo,
    pub vagas: u32,
}

/// "Aceitar vagas" (doc 23 §4.3): a conta aceita de 1 a 8 passagens, citadas pelo resumo, em lista canônica (DA3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AceitarVagas {
    #[serde(with = "formato::hex_lista")]
    pub passagens: Vec<Resumo>,
}

/// "Deixar de ser gerente" (doc 23 §4.4): as `vistas` (até 80, lista canônica) e o resumo PHC da senha de operador que
/// a pessoa cria ali (DA5: Argon2id com os parâmetros fixos do `usuarios::argon2()`, até 200 bytes). O efeito é o do
/// [`efeito_das_saidas`] (017).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeixarDeSerGerente {
    /// Outras contas ativas da mesma pessoa, identificadas no ato da saída.
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "formato::hex_lista")]
    pub outras: Vec<Resumo>,
    #[serde(with = "formato::hex_lista")]
    pub vistas: Vec<IdCurto>,
    pub senha_operador: String,
}

/// "Sair da loja" (doc 23 §4.4): as `vistas` (até 80, lista canônica). O efeito é o do [`efeito_das_saidas`] (017).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SairDaLoja {
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "formato::hex_lista")]
    pub outras: Vec<Resumo>,
    #[serde(with = "formato::hex_lista")]
    pub vistas: Vec<IdCurto>,
}

/// O nome do tipo [`CorpoEvento::SairDaLoja`].
pub const TIPO_SAIR_DA_LOJA: &str = "sair_da_loja";
/// O nome do tipo [`CorpoEvento::DeixarDeSerGerente`].
pub const TIPO_DEIXAR_DE_SER_GERENTE: &str = "deixar_de_ser_gerente";

impl CorpoEvento {
    /// O nome do tipo, como entra no corpo assinado (os mesmos nomes do JSON).
    pub fn tipo(&self) -> &'static str {
        match self {
            CorpoEvento::Cadeados(_) => "cadeados",
            CorpoEvento::PassarVagas(_) => "passar_vagas",
            CorpoEvento::AceitarVagas(_) => "aceitar_vagas",
            CorpoEvento::DeixarDeSerGerente(_) => TIPO_DEIXAR_DE_SER_GERENTE,
            CorpoEvento::SairDaLoja(_) => TIPO_SAIR_DA_LOJA,
            CorpoEvento::RetirarGerencia(_) => "retirar_gerencia",
            CorpoEvento::JuntarUsuarios(_) => "juntar_usuarios",
        }
    }

    /// É uma das saídas (desenho A §4.2)? A saída fica "pendurada": não vira nó da corrente e vale só pela assinatura,
    /// com a conta existindo.
    pub fn saida(&self) -> bool {
        matches!(self, CorpoEvento::DeixarDeSerGerente(_) | CorpoEvento::SairDaLoja(_))
    }

    fn bytes(&self) -> Vec<u8> {
        match self {
            CorpoEvento::Cadeados(c) => c.corpo(),
            CorpoEvento::PassarVagas(p) => Corpo::novo().fixo(&p.para).numero(p.vagas).fim(),
            CorpoEvento::AceitarVagas(a) => Corpo::novo().lista(&a.passagens).fim(),
            CorpoEvento::JuntarUsuarios(j) => {
                let taxa = j.taxa.map(|t| format!("{}={}", t.em, t.valor.map(|v| v.to_string()).unwrap_or_default()));
                Corpo::novo()
                    .texto(&j.anterior)
                    .texto(&j.principal)
                    .texto(&j.data)
                    .lista(&j.contas)
                    .lista(&j.apos)
                    .booleano(j.gerente)
                    .texto(&taxa.unwrap_or_default())
                    .fim()
            }
            // Sem duplicidade, conservar os bytes das saídas já assinadas.
            CorpoEvento::DeixarDeSerGerente(d) => {
                let c = Corpo::novo().lista(&d.vistas).texto(&d.senha_operador);
                if d.outras.is_empty() {
                    c.fim()
                } else {
                    c.lista(&d.outras).fim()
                }
            }
            CorpoEvento::SairDaLoja(s) => {
                let c = Corpo::novo().lista(&s.vistas);
                if s.outras.is_empty() {
                    c.fim()
                } else {
                    c.lista(&s.outras).fim()
                }
            }
            CorpoEvento::RetirarGerencia(r) => Corpo::novo()
                .fixo(&r.alvo)
                .numero(u32::from(r.excluir))
                .numero(r.tentativa)
                .lista(&r.vistas)
                .lista(&r.juncoes)
                .booleano(r.manter_senha)
                .fim(),
        }
    }

    /// A forma dos campos do tipo (desenho A §4.1). `conta` é a conta do evento (passar para si é descartado).
    fn forma_valida(&self, conta: &Resumo) -> bool {
        match self {
            CorpoEvento::Cadeados(_) => true,
            CorpoEvento::JuntarUsuarios(j) => {
                j.anterior != j.principal
                    && formato::uuid_valido(&j.anterior)
                    && formato::uuid_valido(&j.principal)
                    && j.data.parse::<i128>().is_ok_and(|d| d >= 0 && d.to_string() == j.data)
                    && vistas_validas(&j.contas)
                    && formato::lista_canonica(&j.apos)
                    && (j.apos.is_empty() && !j.gerente || !j.contas.is_empty())
                    && j.taxa.is_none_or(|t| t.em > 0 && t.valor.is_none_or(|v| (0..=10_000).contains(&v)))
            }
            CorpoEvento::PassarVagas(p) => {
                (1..=VAGAS_MAXIMAS).contains(&p.vagas) && p.para != NENHUM && p.para != *conta
            }
            CorpoEvento::AceitarVagas(a) => {
                (1..=PASSAGENS_MAXIMAS).contains(&a.passagens.len()) && formato::lista_canonica(&a.passagens)
            }
            CorpoEvento::DeixarDeSerGerente(d) => {
                outras_validas(&d.outras)
                    && vistas_validas(&d.vistas)
                    && (d.senha_operador == crate::usuarios::MARCADOR_DE_CAIXA_POR_RETIRADA
                        || senha_operador_valida(&d.senha_operador))
            }
            CorpoEvento::SairDaLoja(s) => outras_validas(&s.outras) && vistas_validas(&s.vistas),
            CorpoEvento::RetirarGerencia(r) => {
                r.alvo != NENHUM
                    && r.alvo != *conta
                    && r.tentativa < MUDANCAS_COMUNS as u32
                    && vistas_validas(&r.vistas)
                    && formato::lista_canonica(&r.juncoes)
            }
        }
    }
}

fn outras_validas(outras: &[Resumo]) -> bool {
    outras.len() < CONTAS_MAXIMAS && formato::lista_canonica(outras)
}

fn vistas_validas(vistas: &[IdCurto]) -> bool {
    vistas.len() <= VISTAS_MAXIMAS && formato::lista_canonica(vistas)
}

/// 010 (T014; DA5): o texto é um resumo PHC do Argon2id com exatamente os parâmetros do `usuarios::argon2()` (a versão
/// 0x13, a memória, as passadas e as linhas), com sal e resumo, na forma canônica e com até 200 bytes? Outro algoritmo,
/// outros parâmetros ou outra escrita do mesmo resumo tornam o evento descartado na forma.
pub fn senha_operador_valida(texto: &str) -> bool {
    use argon2::password_hash::phc::PasswordHash;
    if texto.len() > SENHA_OPERADOR_BYTES {
        return false;
    }
    let Ok(h) = PasswordHash::new(texto) else { return false };
    let argon = crate::cadastros::usuarios::argon2();
    let fixos = argon.params();
    // Só os três parâmetros (sem `keyid` nem `data`), cada um igual ao fixo.
    let Ok(p) = argon2::Params::try_from(&h.params) else { return false };
    let saida = fixos.output_len().unwrap_or(argon2::Params::DEFAULT_OUTPUT_LEN);
    // A escrita canônica: o começo exato, na ordem m, t, p (o PHC aceita os parâmetros em qualquer ordem, e o
    // `to_string` preserva a ordem lida; mutação Z12 da T014).
    let comeco = format!(
        "$argon2id$v={}$m={},t={},p={}$",
        u32::from(argon2::Version::V0x13),
        fixos.m_cost(),
        fixos.t_cost(),
        fixos.p_cost()
    );
    texto.starts_with(&comeco)
        && h.algorithm == argon2::Algorithm::Argon2id.ident()
        && h.version == Some(u32::from(argon2::Version::V0x13))
        && h.params.iter().count() == 3
        && p.m_cost() == fixos.m_cost()
        && p.t_cost() == fixos.t_cost()
        && p.p_cost() == fixos.p_cost()
        && h.salt.is_some()
        && h.hash.as_ref().is_some_and(|o| o.len() == saida)
        && h.to_string() == texto
}

/// Um evento da corrente de uma conta (§3.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evento {
    #[serde(with = "hex_fixo")]
    pub conta: Resumo,
    pub posicao: u32,
    #[serde(with = "hex_fixo")]
    pub anterior: Resumo,
    pub corpo: CorpoEvento,
    pub assinado_em: String,
    #[serde(with = "hex_fixo")]
    pub assinatura: Assinatura,
}

impl Evento {
    /// Monta e assina o evento seguinte à `ponta` da corrente da `conta`, com a chave própria dela.
    pub fn assinar(
        par_conta: &Ed25519KeyPair,
        conta: Resumo,
        ponta: (u32, Resumo),
        corpo: CorpoEvento,
        assinado_em: &str,
    ) -> Evento {
        let mut e = Evento {
            conta,
            posicao: ponta.0 + 1,
            anterior: ponta.1,
            corpo,
            assinado_em: assinado_em.to_string(),
            assinatura: [0; 64],
        };
        e.assinatura = formato::assinar(par_conta, DominioBeta::ContaEvento, &e.corpo_assinado());
        e
    }

    /// Os bytes canônicos (sem a assinatura).
    pub fn corpo_assinado(&self) -> Vec<u8> {
        Corpo::novo()
            .fixo(&self.conta)
            .numero(self.posicao)
            .fixo(&self.anterior)
            .texto(self.corpo.tipo())
            .bytes(&self.corpo.bytes())
            .texto(&self.assinado_em)
            .fim()
    }

    pub fn resumo(&self) -> Resumo {
        formato::resumo(DominioBeta::ContaEvento, &self.corpo_assinado())
    }

    /// O formato confere (a assinatura é conferida com a chave da conta, no cálculo)? T014: e os campos do tipo
    /// (desenho A §4.1).
    pub fn forma_valida(&self) -> bool {
        self.posicao >= 1
            && self.conta != NENHUM
            && self.anterior != NENHUM
            && formato::data_valida(&self.assinado_em)
            && self.corpo.forma_valida(&self.conta)
    }

    /// O tamanho máximo do tipo.
    fn maximo(&self) -> usize {
        match self.corpo {
            CorpoEvento::Cadeados(_) => tamanho::CADEADOS,
            CorpoEvento::PassarVagas(_) => tamanho::PASSAR_VAGAS,
            CorpoEvento::AceitarVagas(_) => tamanho::ACEITAR_VAGAS,
            CorpoEvento::DeixarDeSerGerente(_)
            | CorpoEvento::SairDaLoja(_)
            | CorpoEvento::RetirarGerencia(_)
            | CorpoEvento::JuntarUsuarios(_) => tamanho::SAIDA,
        }
    }

    pub fn para_json(&self) -> Resultado<String> {
        para_json(self, self.maximo())
    }

    /// Lê um evento que chegou. Acima do maior tamanho máximo dos tipos, nem é lido; depois, vale o do tipo dele.
    pub fn de_json(texto: &str) -> Option<Evento> {
        let e: Evento = de_json(texto, tamanho::EVENTO_MAIOR)?;
        (texto.len() <= e.maximo()).then_some(e)
    }
}

fn para_json<T: Serialize>(item: &T, maximo: usize) -> Resultado<String> {
    let t = serde_json::to_string(item).map_err(|e| Erro::Interno(format!("não foi possível escrever o item: {e}")))?;
    if t.len() > maximo {
        return Err(super::formato::recusa_por_tamanho("um item de conta passou do tamanho", t.len(), maximo));
    }
    Ok(t)
}

fn de_json<T: for<'de> Deserialize<'de>>(texto: &str, maximo: usize) -> Option<T> {
    if texto.len() > maximo {
        return None;
    }
    serde_json::from_str(texto).ok()
}

// ---------------------------------------------------------------------------
// O estado das contas.
// ---------------------------------------------------------------------------

/// Uma conta que vale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conta {
    pub id: Resumo,
    pub chave: Chave,
    /// A pessoa: o cadastro dela que está à vista. Sem junções, é o da criação.
    pub usuario_id: String,
    /// 0.9.20: o cadastro da criação.
    pub(super) cadastro: String,
    /// 017 (T002; doc 23 §4.3): a conta antiga que a criação diz substituir ([`NENHUM`] quando não há). Uma que ainda não
    /// chegou não tem efeito nenhum, e a criação vale do mesmo jeito.
    pub substitui: Resumo,
    /// Como na [`Criacao`]: `None` quando a criação não diz.
    pub apos_saidas: Option<Vec<Resumo>>,
    pub senha_caixa_em: Option<i64>,
    /// Como na [`Criacao`].
    senha_em: Option<i64>,
    /// 0.9.20: as saídas que quem juntou os cadastros já conhecia ao manter esta conta.
    apos_juncao: BTreeSet<Resumo>,
    /// O criador (nenhum na primeira).
    pub criador: Option<Resumo>,
    /// O resumo dos cadeados que a criação prometeu.
    pub resumo_cadeados: Resumo,
    /// Os nós da corrente que valem: resumo → posição. A criação da própria conta é o nó de posição 0; as criações
    /// que esta conta assinou também são nós dela (E14).
    pub nos: BTreeMap<Resumo, u32>,
    /// O conjunto de cadeados que vale: o da senha criada por último e, com ela, o do último código (017, T007: a regra está
    /// em [`conjuntos`], e substitui a do doc 23 §4.3, que olhava só a posição).
    pub cadeados: Option<(u32, Resumo, Cadeados)>,
    /// 010 (T014; desenho A §4.2): as saídas que valem, por (tipo, posição, resumo). Não são nós da corrente. Depois do
    /// cálculo, só as 3 menores de cada tipo ficam (T016). Qual delas vale agora está no [`EfeitoDasSaidas`] (017).
    pub saidas: BTreeSet<(&'static str, u32, Resumo)>,
    /// 010 (T015, P2): os nós desta corrente que são criações `sucessor` (nos lugares reservados; não são mudanças
    /// comuns).
    pub sucessores: BTreeSet<Resumo>,
    /// Quando a conta foi criada, pelo relógio de quem a criou. Só conta tempo: nunca decide quem é gerente.
    criada_em: String,
}

impl DeixarDeSerGerente {
    /// A dev.3 pedia na saída uma senha de caixa nova. Desde a 0.9.20 a senha continua a mesma, e o registro leva a marca.
    fn da_dev3(&self) -> bool {
        self.senha_operador != crate::usuarios::MARCADOR_DE_CAIXA_POR_RETIRADA
    }
}

/// 017 (T002): o que o corpo de uma saída leva para a conta das rodadas (a [`Conta::saidas`] guarda só a ordem).
#[derive(Clone, Debug, PartialEq, Eq)]
struct SaidaGuardada {
    /// As **contas** que já tinham saído para quem saiu (v2.1, N-3), com o id cortado.
    vistas: Vec<IdCurto>,
    /// Só no "deixar de ser gerente": o resumo da senha de operador.
    senha_operador: Option<String>,
    /// Nunca decide se a saída vale. Só diz desde quando quem saiu é operador ([`EstadoDasContas::deixaram_de_ser_gerente`]).
    assinado_em: String,
}

/// 017 (T002): a saída que vale agora numa conta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaidaEfetiva {
    pub conta: Resumo,
    pub tipo: &'static str,
    pub posicao: u32,
    pub resumo: Resumo,
    pub vistas: Vec<IdCurto>,
    pub senha_operador: Option<String>,
}

/// 017 (T002; doc 23 §4.3): o efeito das saídas de uma loja. Uma conta sem saída efetiva continua podendo entrar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EfeitoDasSaidas {
    /// Por conta, a saída que vale.
    pub efetiva: BTreeMap<Resumo, SaidaEfetiva>,
    /// As saídas que esperam: valeriam, mas deixariam a loja sem gerente. Passam a valer sozinhas quando a loja tem
    /// outro gerente (o cálculo recomeça do zero a cada junção).
    pub anuladas: BTreeSet<Resumo>,
}

/// O estado calculado das contas de uma loja.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoDasContas {
    /// Os cadastros reunidos a outro da mesma pessoa → o que está à vista. Os IDs antigos continuam nas vendas e na
    /// auditoria.
    pub(crate) vinculos: BTreeMap<String, String>,
    /// As junções aceitas. Todas valem.
    juncoes: BTreeMap<Resumo, JuntarUsuarios>,
    /// As saídas que alcançam uma conta sem ela as ter assinado, por (a conta, a saída).
    saidas_alheias: BTreeSet<(Resumo, Resumo)>,
    /// As promoções da dev.3 que uma saída alcançou só pela hora, por (a conta promovida, a saída).
    promocoes_perdidas: BTreeSet<(Resumo, Resumo)>,
    pub contas: BTreeMap<Resumo, Conta>,
    /// 017 (T002; doc 23 §4.3): as contas que outra conta que vale diz substituir. Continuam entrando; só não contam para
    /// "a loja nunca fica sem gerente".
    pub substituidas: BTreeSet<Resumo>,
    /// 017 (T007, R2): por conta, todos os conjuntos de cadeados da corrente dela, em ordem de posição e de resumo.
    conjuntos: BTreeMap<Resumo, Vec<Conjunto>>,
    /// 017 (T002): quais saídas valem e quais esperam.
    pub efeito_saidas: EfeitoDasSaidas,
    /// 017 (T002): por resumo da saída, o que as rodadas leem dela.
    saidas_dados: BTreeMap<Resumo, SaidaGuardada>,
    /// Separadas das saídas pessoais, que têm cota e retenção próprias.
    retiradas: BTreeMap<Resumo, BTreeSet<(&'static str, u32, Resumo)>>,
    /// As retiradas aceitas, inclusive as que se cruzaram.
    pedidos: BTreeMap<Resumo, RetirarGerencia>,
    /// Duas retiradas recíprocas são nulas. Nenhuma fica na fila das saídas pessoais.
    pub retiradas_cruzadas: BTreeSet<Resumo>,
    proxima_retirada: BTreeMap<(String, String), u32>,
    /// Os itens descartados de vez (formato, assinatura, a segunda criação sem criador, a posição errada, o primeiro
    /// conjunto de cadeados diferente do prometido).
    pub descartados: usize,
    /// Os itens que esperam o anterior (ainda não chegou): não valem, mas não são descartados.
    pub esperando: usize,
    /// 010 (T015, P5; B-35): dos que esperam, os segurados por uma citação ausente e os que dependem deles (de conta
    /// conhecida: não entram no aviso de conta desconhecida).
    pub segurados: usize,
    /// 010 (T007): os itens novos recusados por teto (recusa definitiva; o guardado nunca sai).
    pub recusados_teto: Vec<Resumo>,
    /// 010 (T008, revisão 24, A2): as cópias recusadas de vez (a forma, a assinatura, a posição, a segunda criação sem
    /// criador, o primeiro conjunto de cadeados diferente do prometido, e as cópias não escolhidas de um nó que vale),
    /// pelo id e pelas assinaturas; quem guarda as põe na memória de recusas. Não dependem do estado (são fixas pelo
    /// conteúdo), então valem também para uma conferência feita antes de reservar a gravação.
    pub criacoes_recusadas: BTreeSet<(Resumo, AssinaturasDaCriacao)>,
    /// O mesmo, para os eventos: pelo resumo e pela assinatura.
    pub eventos_recusados: BTreeSet<(Resumo, Assinatura)>,
    /// As cópias que passaram de [`CANDIDATOS_MAXIMOS`]: nem conferidas, fora deste cálculo (não vão para a memória).
    pub criacoes_excedentes: BTreeSet<(Resumo, AssinaturasDaCriacao)>,
    /// O mesmo, para os eventos.
    pub eventos_excedentes: BTreeSet<(Resumo, Assinatura)>,
    /// A cópia que vale de cada criação e de cada evento (já conferida): [`EstadoDasContas::copias_que_valem`] a usa
    /// sem conferir de novo.
    criacoes_escolhidas: BTreeMap<Resumo, AssinaturasDaCriacao>,
    eventos_escolhidos: BTreeMap<Resumo, Assinatura>,
    /// 010 (T015, P1; desenho A §5.2, DA2): o saldo de vagas de cada conta depois de cada nó dela, por (conta, nó). A
    /// criação é nó de duas correntes (B-21): na do criador, com o custo dela, e na da conta nova, como o nó 0.
    saldos: BTreeMap<(Resumo, Resumo), u32>,
    /// 010 (T015, P1; B-38(a)): as passagens (`passar_vagas`) recusadas **pelo conteúdo** neste cálculo (a forma, a
    /// posição, o saldo, o teto). Preenchido só nesses quatro pontos, e nunca a partir do `eventos_recusados` inteiro,
    /// que mistura a recusa pela assinatura: uma cópia forjada não pode liberar uma citação.
    pub passagens_recusadas: BTreeSet<Resumo>,
    /// 010 (T015, P3): as passagens que valem: resumo → (quem passa, `para`, `vagas`).
    passagens_validas: BTreeMap<Resumo, (Resumo, Resumo, u32)>,
    /// 010 (T015, P3; M-6): as passagens citadas por algum `aceitar_vagas` no caminho até cada nó, por (conta, nó),
    /// tenham somado ou não. Só os nós com alguma citada no caminho aparecem.
    citadas: BTreeMap<(Resumo, Resumo), BTreeSet<Resumo>>,
    /// 010 (T015, P3/P4; M-9): as passagens que a fase 1 recusou pelo conteúdo (herdadas pela fase 2). O que está
    /// aplicado vence (B-41). Só durante o cálculo.
    herdadas: BTreeSet<Resumo>,
    /// 010 (T016; desenho A §6.2): as saídas **guardadas** que deixaram de estar entre as 3 menores do tipo delas
    /// (empurradas por outras de posição menor que chegaram). Quem grava as tira pela exceção.
    pub saidas_fora: BTreeSet<Resumo>,
    /// 010 (T015, parecer 48, A-1): os resumos dos eventos da entrada deste cálculo. Só durante o cálculo.
    entrada: BTreeMap<Resumo, Citada>,
}

/// 010 (T015, pareceres 50 e 52): o que é, na entrada do cálculo, um resumo que um `aceitar_vagas` cita.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Citada {
    /// Uma passagem: pode valer, e então soma.
    Passagem,
    /// Uma saída: nunca vira passagem, e pode sumir do guardado (a T016 tira as que passam das 3). A citação dela segura
    /// como se estivesse ausente, para o resultado não depender de ela estar presente (parecer 52, A-1).
    Saida,
    /// Outro evento ou uma criação: nunca vira passagem nem sai do guardado; é ignorada (parecer 48, B-7).
    Outro,
}

/// 010 (T016; doc 23 §4.2): quantas saídas de cada tipo cada conta guarda (as de menor posição; no empate, a de menor
/// resumo).
pub const SAIDAS_POR_TIPO: usize = 3;

/// 017 (T002; desenho v2 §2.3): só vai ao registro técnico, se o teto defensivo das rodadas disparar. Cada rodada anula
/// uma saída, e nenhuma volta: o teto (as saídas mais uma) nunca é alcançado.
const TEXTO_TETO_SAIDAS: &str = "T017: o cálculo das saídas atingiu o limite de rodadas";

/// 0.9.20: a diferença entre os relógios de dois computadores que não vira aviso (a mesma da troca de dados). Só vale
/// para as promoções da dev.3 ([`EstadoDasContas::promovidas_na_dev3`]).
const FOLGA_DOS_RELOGIOS: time::Duration = time::Duration::minutes(2);

/// 017 (T002): quanto trabalho as rodadas deram (os testes medem por aqui, e nunca pelo relógio).
#[derive(Debug, Default)]
struct MetricasDasSaidas {
    rodadas: usize,
    comparacoes: usize,
    teto_disparou: bool,
}

/// 017 (T002; doc 23 §4.3; desenho v2 §2.3 e v2.1 N-3): as representantes atuais (a saída que vale em cada conta, se nada
/// mais for anulado) e o que se sabe delas. O `vista_por` anda junto, para nenhuma rodada varrer a loja de novo.
struct Rodadas<'a> {
    substituidas: &'a BTreeSet<Resumo>,
    por_id_curto: BTreeMap<IdCurto, Resumo>,
    representantes: BTreeMap<Resumo, SaidaEfetiva>,
    /// Por conta: quantas representantes de **outras** contas a têm nas `vistas`.
    vista_por: BTreeMap<Resumo, usize>,
    /// As representantes, por (resumo, conta), das contas que contariam como gerente sem a saída (as não substituídas).
    contariam: BTreeSet<(Resumo, Resumo)>,
    /// Dessas, as de contas que nenhuma outra representante viu.
    candidatas: BTreeSet<(Resumo, Resumo)>,
    metricas: MetricasDasSaidas,
}

impl Rodadas<'_> {
    /// `saida` passa a ser a representante da conta dela.
    fn entra(&mut self, saida: SaidaEfetiva) {
        let conta = saida.conta;
        if !self.substituidas.contains(&conta) {
            self.contariam.insert((saida.resumo, conta));
        }
        self.contar_vistas(&saida, true);
        self.representantes.insert(conta, saida);
        self.rever(conta);
    }

    /// A conta fica sem representante (a saída dela foi anulada).
    fn sai(&mut self, conta: Resumo) {
        let Some(saida) = self.representantes.remove(&conta) else { return };
        self.contariam.remove(&(saida.resumo, conta));
        self.candidatas.remove(&(saida.resumo, conta));
        self.contar_vistas(&saida, false);
    }

    /// As `vistas` de `saida` entram no contador (ou saem dele). A própria conta não se protege.
    fn contar_vistas(&mut self, saida: &SaidaEfetiva, entra: bool) {
        for curto in &saida.vistas {
            self.metricas.comparacoes += 1;
            let Some(&vista) = self.por_id_curto.get(curto) else { continue };
            if vista == saida.conta {
                continue;
            }
            let n = self.vista_por.entry(vista).or_default();
            *n = if entra { *n + 1 } else { n.saturating_sub(1) };
            self.rever(vista);
        }
    }

    /// A representante de `conta` é candidata se a conta contaria e ninguém a viu.
    fn rever(&mut self, conta: Resumo) {
        let Some(saida) = self.representantes.get(&conta) else { return };
        let chave = (saida.resumo, conta);
        if self.contariam.contains(&chave) && self.vista_por.get(&conta).is_none_or(|n| *n == 0) {
            self.candidatas.insert(chave);
        } else {
            self.candidatas.remove(&chave);
        }
    }
}

/// 017 (T002; doc 23 §4.3; desenho v2 §2.2, A1 a A9): o efeito das saídas, conta por conta. Vale a saída de menor
/// (posição, resumo) de cada conta. Enquanto isso deixar a loja sem gerente, uma saída por rodada é anulada: a de menor
/// resumo entre as de contas que nenhuma outra que saiu viu sair; se todas foram vistas, a de menor resumo de todas. Só
/// olha o conjunto dos registros (nem a ordem de chegada, nem o relógio): todo computador chega ao mesmo resultado.
fn efeito_das_saidas(estado: &EstadoDasContas) -> EfeitoDasSaidas {
    calcular_efeito_das_saidas(estado, estado.saidas_dados.len() + 1).0
}

fn calcular_efeito_das_saidas(estado: &EstadoDasContas, teto: usize) -> (EfeitoDasSaidas, MetricasDasSaidas) {
    // As saídas de cada conta, da última para a primeira: a próxima representante sai do fim.
    let mut filas: BTreeMap<Resumo, Vec<SaidaEfetiva>> = BTreeMap::new();
    for (&id, conta) in &estado.contas {
        let mut fila: Vec<SaidaEfetiva> = conta
            .saidas
            .iter()
            .chain(estado.retiradas.get(&id).into_iter().flatten())
            .filter_map(|&(tipo, posicao, resumo)| {
                let dados = estado.saidas_dados.get(&resumo);
                debug_assert!(dados.is_some(), "a saída que vale tem o corpo guardado");
                let SaidaGuardada { vistas, senha_operador, .. } = dados?.clone();
                Some(SaidaEfetiva { conta: id, tipo, posicao, resumo, vistas, senha_operador })
            })
            .collect();
        // As posições de duas contas não são comparáveis. Entre a saída que a conta assinou e as que vieram de outra, sair
        // da loja é mais forte que deixar de ser gerente.
        fila.sort_by_key(|s| {
            let vez = match (estado.saidas_alheias.contains(&(id, s.resumo)), s.tipo == TIPO_SAIR_DA_LOJA) {
                (true, true) => 0,
                (false, _) => 1,
                (true, false) => 2,
            };
            std::cmp::Reverse((vez, s.posicao, s.resumo))
        });
        filas.insert(id, fila);
    }
    let mut r = Rodadas {
        substituidas: &estado.substituidas,
        por_id_curto: estado.contas.keys().map(|id| (id_curto(id), *id)).collect(),
        representantes: BTreeMap::new(),
        vista_por: BTreeMap::new(),
        contariam: BTreeSet::new(),
        candidatas: BTreeSet::new(),
        metricas: MetricasDasSaidas::default(),
    };
    for fila in filas.values_mut() {
        if let Some(primeira) = fila.pop() {
            r.entra(primeira);
        }
    }
    let mut ativos = estado
        .contas
        .keys()
        .filter(|id| !estado.substituidas.contains(*id) && !r.representantes.contains_key(*id))
        .count();
    let mut anuladas = BTreeSet::new();
    while ativos == 0 {
        // Sem ninguém que contaria (a loja sem conta nenhuma, ou só com substituídas, v2.1 N-11), anular não ajuda.
        let Some(&(resumo, _)) = r.candidatas.first().or_else(|| r.contariam.first()) else { break };
        if r.metricas.rodadas >= teto {
            r.metricas.teto_disparou = true;
            crate::registro::anotar(TEXTO_TETO_SAIDAS);
            break;
        }
        r.metricas.rodadas += 1;
        anuladas.insert(resumo);
        // Uma saída da pessoa é indivisível, inclusive se precisar esperar.
        let grupo: Vec<_> = r.representantes.values().filter(|s| s.resumo == resumo).map(|s| s.conta).collect();
        for conta in grupo {
            r.sai(conta);
            let seguinte = filas.get_mut(&conta).and_then(|fila| {
                while let Some(s) = fila.pop() {
                    if !anuladas.contains(&s.resumo) {
                        return Some(s);
                    }
                }
                None
            });
            match seguinte {
                Some(proxima) => r.entra(proxima),
                None if !estado.substituidas.contains(&conta) => ativos += 1,
                None => {}
            }
        }
    }
    (EfeitoDasSaidas { efetiva: r.representantes, anuladas }, r.metricas)
}

/// O id de uma conta como ele vai nas `vistas` (os 16 primeiros bytes).
pub(super) fn id_curto(id: &Resumo) -> IdCurto {
    let mut curto = [0; 16];
    curto.copy_from_slice(&id[..16]);
    curto
}

/// 010 (T015, parecer 50, M-1): os resumos que só podem valer depois do fecho de algum candidato: tudo o que espera,
/// direta ou indiretamente, o nó de um aceitar candidato ao fecho (a fila de espera percorrida a partir dele).
fn abaixo_dos_segurados(
    candidatos: &BTreeSet<usize>,
    es: &[(Resumo, Vec<&Evento>)],
    cs: &[(Resumo, Vec<&Criacao>)],
    esperando: &HashMap<Resumo, Vec<Pendente>>,
) -> HashSet<Resumo> {
    let mut abaixo: HashSet<Resumo> = HashSet::new();
    let mut abrir: Vec<Resumo> = candidatos.iter().map(|&i| es[i].0).collect();
    while let Some(r) = abrir.pop() {
        for p in esperando.get(&r).into_iter().flatten() {
            let q = match *p {
                Pendente::Criacao(i) => cs[i].0,
                Pendente::Evento(i) => es[i].0,
            };
            if abaixo.insert(q) {
                abrir.push(q);
            }
        }
    }
    abaixo
}

/// 010 (T015; doc 23 §4.3): as vagas com que o primeiro gerente nasce (uma constante, e não um campo).
pub const VAGAS_DA_PRIMEIRA: u32 = VAGAS_MAXIMAS;

/// Um item à espera do nó de que depende.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Pendente {
    Criacao(usize),
    Evento(usize),
}

/// O que aconteceu ao acordar um item (com os candidatos dele).
enum Despertar {
    /// Valeu: este nó passa a valer (e acorda quem espera por ele); as outras cópias, com a assinatura errada, são
    /// descartadas (o número).
    Valeu(Resumo, usize),
    /// O nó existe, mas não na corrente dele: continua à espera (o mesmo resumo pode virar nó de outra corrente).
    Espera,
    /// 010 (T014): uma saída valeu (pendurada: não é nó e não acorda ninguém); as outras cópias foram descartadas.
    Pendurada(Resumo, usize),
    /// Todas as cópias descartadas (o número).
    Descartado(usize),
    /// 010 (T015, P3; M-8): um `aceitar_vagas` segurado pelas citadas ainda abertas (nem aplicadas nem recusadas pelo
    /// conteúdo): espera por cada uma, com um contador.
    Segurado(Vec<Resumo>),
}

impl EstadoDasContas {
    /// As retiradas pedidas por outro gerente e as junções que já estão neste computador e valem. É o que ele confirma aos
    /// outros.
    pub(crate) fn retiradas_aplicadas(&self) -> BTreeSet<Resumo> {
        let vale = |r: &&Resumo| !self.retiradas_cruzadas.contains(*r) && !self.efeito_saidas.anuladas.contains(*r);
        self.pedidos.keys().filter(vale).chain(self.juncoes.keys()).copied().collect()
    }

    /// 0.9.20: o que foi feito de um pedido de retirada ou de uma junção. `None` se ele não está aqui.
    pub(crate) fn resultado_do_pedido(&self, evento: &Resumo) -> Option<ResultadoDoPedido> {
        if let Some(j) = self.juncoes.get(evento) {
            let pessoa = self.a_vista(&j.principal);
            let perdeu = self.mantida_gerente(evento).is_some_and(|p| self.conta_da_senha(p).is_none());
            return Some(if perdeu {
                ResultadoDoPedido::OutraDecisao
            } else if pessoa != j.principal {
                ResultadoDoPedido::OutroCadastro(pessoa.to_string())
            } else {
                ResultadoDoPedido::Feito
            });
        }
        let r = self.pedidos.get(evento)?;
        if self.retiradas_cruzadas.contains(evento) || self.efeito_saidas.anuladas.contains(evento) {
            return Some(ResultadoDoPedido::Anulado);
        }
        let pessoa = self.linha_da(&r.alvo)?;
        let feito = match self.situacao_da_linha(pessoa) {
            SituacaoDaLinha::SaiuDaLoja => r.excluir,
            SituacaoDaLinha::OperadorPorSaida { .. } => !r.excluir && !self.cargo_a_confirmar(pessoa),
            _ => false,
        };
        Some(if feito { ResultadoDoPedido::Feito } else { ResultadoDoPedido::OutraDecisao })
    }

    /// 0.9.20: a pessoa que esta junção mantém gerente. `None` se a junção não diz isso.
    pub(crate) fn mantida_gerente(&self, juncao: &Resumo) -> Option<&str> {
        self.juncoes.get(juncao).filter(|j| !j.contas.is_empty()).map(|j| self.a_vista(&j.principal))
    }

    /// 0.9.20: a conta que a dev.3 promoveu e que só a hora de uma saída tirou da gerência. `None` se um gerente promoveu esta
    /// pessoa de novo já sabendo dessa saída.
    pub(super) fn perdeu_a_promocao_da_dev3(&self, usuario_id: &str) -> Option<Resumo> {
        if !matches!(self.situacao_da_linha(usuario_id), SituacaoDaLinha::OperadorPorSaida { .. }) {
            return None;
        }
        self.contas_do_usuario(usuario_id).map(|c| c.id).find(|id| {
            self.efeito_saidas.efetiva.get(id).is_some_and(|s| {
                self.promocoes_perdidas.contains(&(*id, s.resumo))
                    && !self.contas_do_usuario(usuario_id).any(|c| c.conhecia(&s.resumo))
            })
        })
    }

    /// O estado a partir da linha-raiz (já conferida) e de todas as criações e eventos guardados. O resultado não
    /// depende da ordem das listas.
    pub fn calcular(raiz: &LinhaRaiz, criacoes: &[Criacao], eventos: &[Evento]) -> EstadoDasContas {
        Self::calcular_com_cotas(raiz, criacoes, eventos, None, &BTreeSet::new())
    }

    /// 010 (T007, P1; doc 23 §4.2 v15): o estado do que está **guardado** mais o que **chegou**, com os tetos. Primeiro,
    /// o estado só do guardado dá as cotas (80 contas; 20 mudanças por conta, sem a criação dela, H12); depois, um nó
    /// novo só vale se a cota da conta dona da corrente (e, se for uma criação, a da loja) tiver lugar. O que não cabe é
    /// recusado de vez (`recusados_teto`) e não acorda ninguém; o guardado nunca é recusado. Antes de algum teto, o
    /// resultado é o de [`EstadoDasContas::calcular`] sobre tudo.
    #[cfg(test)]
    pub fn calcular_com_novos(
        raiz: &LinhaRaiz,
        guardadas: &[Criacao],
        guardados: &[Evento],
        novas: &[Criacao],
        novos: &[Evento],
    ) -> EstadoDasContas {
        Self::calcular_com_novos_herdando(raiz, guardadas, guardados, novas, novos, &BTreeSet::new())
    }

    /// 010 (T015, P4; M-9): o mesmo, com as passagens que a fase 1 recusou pelo conteúdo (`herdadas`), tratadas como
    /// recusadas sem conferir de novo (a não ser que estejam aplicadas: o aplicado vence, B-41).
    pub fn calcular_com_novos_herdando(
        raiz: &LinhaRaiz,
        guardadas: &[Criacao],
        guardados: &[Evento],
        novas: &[Criacao],
        novos: &[Evento],
        herdadas: &BTreeSet<Resumo>,
    ) -> EstadoDasContas {
        let base = Self::calcular(raiz, guardadas, guardados);
        let ja: BTreeSet<Resumo> =
            guardadas.iter().map(Criacao::id).chain(guardados.iter().map(Evento::resumo)).collect();
        let mut cotas = Cotas {
            guardados: &ja,
            contas: CONTAS_MAXIMAS.saturating_sub(base.contas.len()),
            por_conta: base.contas.iter().map(|(id, c)| (*id, MUDANCAS_COMUNS.saturating_sub(c.mudancas()))).collect(),
            sucessores: base.contas.iter().map(|(id, c)| (*id, c.sucessores.len())).collect(),
        };
        let mut cs = guardadas.to_vec();
        cs.extend(novas.iter().cloned());
        let mut es = guardados.to_vec();
        es.extend(novos.iter().cloned());
        // Parecer 48, B-1: o que está guardado vence o herdado por construção (B-41), seja qual for a ordem em que a
        // passagem e o aceitar que a cita são avaliados.
        let herdadas: BTreeSet<Resumo> = herdadas.difference(&ja).copied().collect();
        Self::calcular_com_cotas(raiz, &cs, &es, Some(&mut cotas), &herdadas)
    }

    /// 010 (T007, P4): quantas mudanças comuns a conta ainda pode fazer (a tela mostra; a origem recusa em 0).
    pub fn mudancas_restantes(&self, conta: &Resumo) -> Option<usize> {
        self.contas.get(conta).map(|c| MUDANCAS_COMUNS.saturating_sub(c.mudancas()))
    }

    fn calcular_com_cotas(
        raiz: &LinhaRaiz,
        criacoes: &[Criacao],
        eventos: &[Evento],
        mut cotas: Option<&mut Cotas<'_>>,
        herdadas: &BTreeSet<Resumo>,
    ) -> EstadoDasContas {
        let mut estado = EstadoDasContas { herdadas: herdadas.clone(), ..Default::default() };
        // Os candidatos de cada item, sem repetição. Cópias com o mesmo corpo (o mesmo id ou o mesmo resumo) e
        // assinaturas diferentes ficam como candidatas: só uma pode ser a verdadeira (a Ed25519 é determinística), e a
        // escolha é pela conferência, nunca pela ordem de chegada. Assim, uma cópia com a assinatura estragada que chega
        // antes não derruba a boa. 010 (T008, revisão 24, A2): a repetição é achada por conjunto (era uma varredura
        // por candidato, quadrática), e cada corpo tem no máximo `CANDIDATOS_MAXIMOS` cópias conferidas (o resultado só
        // depende da ordem quando alguém falsifica mais cópias do que isso; o guardado vem antes).
        let mut cs: BTreeMap<Resumo, Vec<&Criacao>> = BTreeMap::new();
        let mut vistas: HashSet<(Resumo, AssinaturasDaCriacao)> = HashSet::new();
        let mut tentativas: HashMap<Resumo, usize> = HashMap::new();
        for c in criacoes {
            let id = c.id();
            let chave = (id, c.assinaturas());
            if !vistas.insert(chave) {
                continue;
            }
            let t = tentativas.entry(id).or_default();
            if *t >= CANDIDATOS_MAXIMOS {
                estado.descartados += 1;
                estado.criacoes_excedentes.insert(chave);
                continue;
            }
            *t += 1;
            if c.confere_sem_o_criador(raiz) {
                cs.entry(id).or_default().push(c);
            } else {
                estado.descartados += 1;
                estado.criacoes_recusadas.insert(chave);
            }
        }
        let mut es: BTreeMap<Resumo, Vec<&Evento>> = BTreeMap::new();
        let mut vistos: HashSet<(Resumo, Assinatura)> = HashSet::new();
        for e in eventos {
            let resumo = e.resumo();
            let chave = (resumo, e.assinatura);
            if !vistos.insert(chave) {
                continue;
            }
            if !e.forma_valida() {
                estado.descartados += 1;
                estado.eventos_recusados.insert(chave);
                if matches!(e.corpo, CorpoEvento::PassarVagas(_)) {
                    estado.passagens_recusadas.insert(resumo);
                }
                continue;
            }
            let v = es.entry(resumo).or_default();
            if v.len() >= CANDIDATOS_MAXIMOS {
                estado.descartados += 1;
                estado.eventos_excedentes.insert(chave);
                continue;
            }
            v.push(e);
        }
        let cs: Vec<(Resumo, Vec<&Criacao>)> = cs.into_iter().collect();
        let es: Vec<(Resumo, Vec<&Evento>)> = es.into_iter().collect();
        // T015 (parecer 48, A-1): os eventos desta entrada. Para o aceitar que não é novo, uma citada fora dela nunca vai
        // se resolver neste cálculo e é ignorada na hora (não segura).
        // Pareceres 50 (B-1) e 52 (A-1): o tipo de cada um, pelo corpo, e não pelo que já foi avaliado (que depende da
        // ordem). As criações entram como "outro".
        estado.entrada = es
            .iter()
            .map(|(r, v)| {
                let tipo = match &v[0].corpo {
                    CorpoEvento::PassarVagas(_) => Citada::Passagem,
                    c if c.saida() => Citada::Saida,
                    _ => Citada::Outro,
                };
                (*r, tipo)
            })
            .chain(cs.iter().map(|(id, _)| (*id, Citada::Outro)))
            .collect();

        let mut esperando: HashMap<Resumo, Vec<Pendente>> = HashMap::new();
        let mut fila: VecDeque<Resumo> = VecDeque::new();
        for (i, (id, v)) in cs.iter().enumerate() {
            // Os candidatos de um id têm o mesmo corpo; na primeira criação todas as assinaturas já foram conferidas.
            let c = v[0];
            if c.primeira() {
                // D3: só a criação cujo id é o `conta_primeira` da linha-raiz; outra sem criador é descartada.
                if *id == raiz.conta_primeira {
                    estado.contas.insert(*id, Conta::nova(*id, c));
                    estado.criacoes_escolhidas.insert(*id, c.assinaturas());
                    estado.saldos.insert((*id, *id), VAGAS_DA_PRIMEIRA);
                    if let Some(ct) = cotas.as_deref_mut() {
                        ct.entrar_primeira(id);
                    }
                    fila.push_back(*id);
                } else {
                    estado.descartados += v.len();
                    estado.criacoes_recusadas.extend(v.iter().map(|c| (*id, c.assinaturas())));
                }
            } else {
                esperando.entry(c.criador_anterior).or_default().push(Pendente::Criacao(i));
            }
        }
        for (i, (_, v)) in es.iter().enumerate() {
            // 010 (T014; desenho A §4.2): a saída depende só da criação da conta (espera pelo id dela), e não do
            // anterior, que pode nem ter chegado.
            let depende = if v[0].corpo.saida() { v[0].conta } else { v[0].anterior };
            esperando.entry(depende).or_default().push(Pendente::Evento(i));
        }

        let mut saidas: BTreeSet<Resumo> = BTreeSet::new();
        // 010 (T015, P3): o contador das citadas ainda abertas de cada `aceitar_vagas` segurado. Ele fica inscrito na
        // espera de cada uma; cada passagem aplicada ou recusada pelo conteúdo desconta 1, e no zero ele é avaliado. Um
        // segurado que já foi avaliado não é acordado de novo pelas inscrições que sobraram (`avaliados`).
        let mut contadores: HashMap<usize, usize> = HashMap::new();
        let mut avaliados: HashSet<usize> = HashSet::new();
        // O aceitar novo (no cálculo com o que chegou, o que não está guardado) fica segurado pela citada que não se
        // resolve; os outros (o guardado, e tudo no cálculo puro: M-2) fecham essas citadas quando a fila esvazia.
        let guardados = cotas.as_ref().map(|c| c.guardados.clone());
        let novo = |i: usize| guardados.as_ref().is_some_and(|g| !g.contains(&es[i].0));
        loop {
            while let Some(no) = fila.pop_front() {
                let Some(acordados) = esperando.remove(&no) else { continue };
                let mut continuam = Vec::new();
                for p in acordados {
                    if let Pendente::Evento(i) = p {
                        if let Some(n) = contadores.get_mut(&i) {
                            *n -= 1;
                            if *n > 0 {
                                continue;
                            }
                            contadores.remove(&i);
                            avaliados.insert(i);
                        } else if avaliados.contains(&i) {
                            continue;
                        }
                    }
                    let r = match p {
                        Pendente::Criacao(i) => estado.acordar_criacao(cs[i].0, &cs[i].1, cotas.as_deref_mut()),
                        Pendente::Evento(i) if es[i].1[0].corpo.saida() => estado.acordar_saida(es[i].0, &es[i].1),
                        Pendente::Evento(i) => {
                            estado.acordar_evento(es[i].0, &es[i].1, cotas.as_deref_mut(), false, novo(i))
                        }
                    };
                    if let Some(p) = estado.tratar(r, p, &es, &mut fila, &mut saidas, &mut contadores, &mut esperando) {
                        continuam.push(p);
                    }
                }
                if !continuam.is_empty() {
                    esperando.entry(no).or_default().extend(continuam);
                }
            }
            // A fila esvaziou: o que podia se resolver se resolveu. Sobram só os segurados por citadas que estão na
            // entrada e não se resolvem (uma cadeia quebrada). O de menor resumo, entre os que não são novos, fecha as
            // citadas abertas e é avaliado; o que ele destrava volta à fila, que se esvazia antes do próximo fecho
            // (parecer 48, A-1: fechar todos juntos tratava como ausente a citada que o fecho de outro liberaria).
            //
            // Parecer 50, M-1: o primeiro a fechar é um cujas citadas abertas estão **mortas**, isto é, não dependem de
            // outro segurado (nenhuma está "abaixo" de um segurado na espera). Assim, o fecho de um nunca ignora uma
            // citada que o fecho de outro ainda liberaria. O resumo decide só o empate.
            //
            // Parecer 56, B-5: **sempre há um pronto.** O grafo da espera é acíclico (cada evento cita o resumo, o hash,
            // de outro, e nenhum hash cita a si mesmo por um caminho). Um candidato que não está pronto tem uma citada
            // aberta abaixo de outro candidato, que é então um ancestral estrito dele; seguindo os ancestrais, a cadeia
            // termina num candidato mínimo, e esse está pronto. O recurso pelo menor resumo fica só como defesa.
            let candidatos: BTreeSet<usize> = contadores.keys().copied().filter(|&i| !novo(i)).collect();
            if candidatos.is_empty() {
                break;
            }
            // Parecer 54, B-1: as raízes são só os candidatos (os segurados que podem fechar). Um segurado novo nunca
            // fecha, então o que está abaixo dele não "espera um fecho": conta como morto.
            let abaixo = abaixo_dos_segurados(&candidatos, &es, &cs, &esperando);
            // Parecer 54, B-2: as citadas abertas de cada candidato num mapa só, montado uma vez por volta (O(espera)).
            let mut abertas: HashMap<usize, Vec<Resumo>> = HashMap::new();
            for (k, v) in &esperando {
                for p in v {
                    if let Pendente::Evento(i) = p {
                        if candidatos.contains(i) {
                            abertas.entry(*i).or_default().push(*k);
                        }
                    }
                }
            }
            let pronto = |i: &usize| abertas.get(i).is_none_or(|ks| ks.iter().all(|k| !abaixo.contains(k)));
            debug_assert!(candidatos.iter().any(pronto), "o grafo da espera é acíclico: há sempre um candidato pronto");
            let i =
                candidatos.iter().copied().find(pronto).unwrap_or_else(|| *candidatos.first().expect("não está vazio"));
            contadores.remove(&i);
            avaliados.insert(i);
            let p = Pendente::Evento(i);
            let r = estado.acordar_evento(es[i].0, &es[i].1, cotas.as_deref_mut(), true, false);
            estado.tratar(r, p, &es, &mut fila, &mut saidas, &mut contadores, &mut esperando);
        }
        // 010 (T014; doc 23 §4.2): o que não é saída e cita uma saída que vale como anterior nunca vai valer (a saída não
        // é nó): é recusado de vez, contado e vai para a memória de recusas. Se a saída ainda não chegou, ele só espera.
        for saida in &saidas {
            for p in esperando.remove(saida).unwrap_or_default() {
                // Parecer 50, B-1: uma inscrição que sobrou de um aceitar já avaliado não o recusa.
                if matches!(p, Pendente::Evento(i) if avaliados.contains(&i)) {
                    continue;
                }
                match p {
                    Pendente::Criacao(i) => {
                        estado.descartados += cs[i].1.len();
                        estado.criacoes_recusadas.extend(cs[i].1.iter().map(|c| (cs[i].0, c.assinaturas())));
                    }
                    Pendente::Evento(i) => {
                        estado.descartados += es[i].1.len();
                        estado.eventos_recusados.extend(es[i].1.iter().map(|e| (es[i].0, e.assinatura)));
                    }
                }
            }
        }
        // T016 (desenho A §6.2): cada conta fica com as 3 menores saídas de cada tipo, por (posição, resumo), de tudo o
        // que conferiu (o guardado e o que chegou). As outras deixam de valer e não são gravadas:
        // - a nova (que não está guardada) é recusada de vez e vai à memória de recusas (as 3 guardadas só são trocadas
        //   por menores, então ela nunca volta a entrar);
        // - a guardada que foi empurrada vai ao `saidas_fora`, e a gravação a tira pela exceção;
        // - no cálculo puro, só deixa de valer (a leitura tolera mais de 3 entre o `juntar_linhas` e a limpeza).
        // A regra "não-saída cita saída" acima continua valendo para toda saída que conferiu, mesmo fora das 3 (§6.5,
        // item 4). A escolha não é teto: a saída nunca é recusada por falta de lugar (V10-M2).
        let mut fora: Vec<Resumo> = Vec::new();
        for conta in estado.contas.values_mut() {
            let mut tipo = "";
            let mut n = 0;
            let mut tirar = Vec::new();
            for s in &conta.saidas {
                if s.0 != tipo {
                    tipo = s.0;
                    n = 0;
                }
                n += 1;
                if n > SAIDAS_POR_TIPO {
                    tirar.push(*s);
                }
            }
            for s in tirar {
                conta.saidas.remove(&s);
                fora.push(s.2);
            }
        }
        for resumo in fora {
            estado.saidas_dados.remove(&resumo);
            let Some(assinatura) = estado.eventos_escolhidos.remove(&resumo) else { continue };
            match guardados.as_ref() {
                Some(g) if g.contains(&resumo) => {
                    estado.saidas_fora.insert(resumo);
                }
                Some(_) => {
                    estado.eventos_recusados.insert((resumo, assinatura));
                }
                None => {}
            }
        }
        // T015 (P3): um aceitar segurado fica inscrito em mais de uma espera; ele conta uma vez, e as inscrições que
        // sobraram de um segurado já avaliado não contam.
        let esperam: HashSet<Pendente> = esperando
            .values()
            .flatten()
            .filter(|p| !matches!(p, Pendente::Evento(i) if avaliados.contains(i)))
            .copied()
            .collect();
        estado.esperando = esperam.len();
        // T015 (P5; B-35, B-40): o que está segurado por uma citação ausente, e o que depende disso (o nó seguinte, as
        // criações que só cabem com as vagas dele), não é "de conta desconhecida": a conta é conhecida. O dependente de
        // um nó recusado (por teto, por exemplo) continua contando.
        let mut segurados: HashSet<Pendente> = contadores.keys().map(|&i| Pendente::Evento(i)).collect();
        let mut abrir: Vec<Resumo> = contadores.keys().map(|&i| es[i].0).collect();
        while let Some(r) = abrir.pop() {
            for p in esperando.get(&r).into_iter().flatten() {
                if esperam.contains(p) && segurados.insert(*p) {
                    abrir.push(match *p {
                        Pendente::Criacao(i) => cs[i].0,
                        Pendente::Evento(i) => es[i].0,
                    });
                }
            }
        }
        estado.segurados = esperam.intersection(&segurados).count();
        estado.herdadas.clear();
        estado.entrada.clear();
        // 017 (T007, R2): o conjunto de cadeados que vale em cada conta, pela regra do `conjuntos`.
        for (id, conjuntos) in &mut estado.conjuntos {
            conjuntos.sort_unstable_by_key(|c| (c.posicao, c.resumo));
            if let Some(conta) = estado.contas.get_mut(id) {
                conta.cadeados = conjuntos::escolher(conjuntos).map(|c| (c.posicao, c.resumo, c.cadeados.clone()));
            }
        }
        // 017 (T002): o efeito das saídas é recalculado inteiro, no fim de todo cálculo (o puro e o da junção).
        estado.substituidas = estado
            .contas
            .values()
            .map(|conta| conta.substitui)
            .filter(|id| *id != NENHUM && estado.contas.contains_key(id))
            .collect();
        estado.juntar_cadastros(eventos);
        estado.alcancar_saidas(criacoes, eventos);
        estado.efeito_saidas = efeito_das_saidas(&estado);
        estado
    }

    /// 0.9.20: a pessoa é o conjunto de cadastros que as junções aceitas ligam. O que fica à vista é o principal da junção de
    /// maior data (no empate, o de maior id e resumo). Daqui em diante, toda conta é da pessoa, e não do cadastro em que ela
    /// nasceu: a senha, as saídas e a gerência são olhadas no conjunto.
    fn juntar_cadastros(&mut self, eventos: &[Evento]) {
        let mut em_ordem = BTreeMap::new();
        for e in eventos {
            let CorpoEvento::JuntarUsuarios(j) = &e.corpo else { continue };
            let resumo = e.resumo();
            if self.eventos_escolhidos.get(&resumo) == Some(&e.assinatura) {
                em_ordem.insert((j.data.parse::<i128>().unwrap_or_default(), &j.principal, resumo), j);
                self.juncoes.insert(resumo, j.clone());
            }
        }
        let mut pessoas: Vec<(&String, BTreeSet<&String>)> = Vec::new();
        for ((_, principal, _), j) in em_ordem {
            let (dela, outras): (Vec<_>, Vec<_>) =
                pessoas.into_iter().partition(|(_, c)| c.contains(&j.anterior) || c.contains(principal));
            pessoas = outras;
            let mut cadastros: BTreeSet<&String> = dela.into_iter().flat_map(|(_, c)| c).collect();
            cadastros.extend([&j.anterior, principal]);
            pessoas.push((principal, cadastros));
        }
        for (a_vista, cadastros) in pessoas {
            let outros = cadastros.into_iter().filter(|c| *c != a_vista);
            self.vinculos.extend(outros.map(|c| (c.clone(), a_vista.clone())));
        }
        for c in self.contas.values_mut() {
            if let Some(a_vista) = self.vinculos.get(&c.cadastro) {
                c.usuario_id.clone_from(a_vista);
            }
        }
        for j in self.juncoes.values() {
            let pessoa = self.vinculos.get(&j.principal).unwrap_or(&j.principal);
            for c in self.contas.values_mut() {
                if c.usuario_id == *pessoa && j.contas.contains(&id_curto(&c.id)) {
                    c.apos_juncao.extend(&j.apos);
                }
            }
        }
    }

    /// Quais contas cada saída e cada retirada alcança: as da pessoa inteira, menos a que foi criada, ou mantida ao juntar os
    /// cadastros, por quem já a conhecia. O alvo pode ter chegado depois do autor. Só contam os eventos que passaram pela
    /// validação da assinatura, da corrente e das cotas.
    fn alcancar_saidas(&mut self, criacoes: &[Criacao], eventos: &[Evento]) {
        let com_saida_propria: BTreeSet<_> =
            self.contas.values().filter(|c| !c.saidas.is_empty()).map(|c| c.id).collect();
        let da_dev3 = self.promovidas_na_dev3();
        let vistas_na_dev3 = self.saidas_vistas_na_dev3(&da_dev3, criacoes, eventos);
        let mut retiradas = BTreeMap::new();
        for e in eventos {
            let resumo = e.resumo();
            if self.eventos_escolhidos.get(&resumo) != Some(&e.assinatura) {
                continue;
            }
            let (outras, vistas) = match &e.corpo {
                CorpoEvento::SairDaLoja(s) => (&s.outras, &s.vistas),
                CorpoEvento::DeixarDeSerGerente(s) => (&s.outras, &s.vistas),
                CorpoEvento::RetirarGerencia(r) => {
                    let (Some(autor), Some(alvo)) = (self.conta(&e.conta), self.conta(&r.alvo)) else { continue };
                    if autor.cadastro != alvo.cadastro {
                        // Pelos cadastros de quando foi feita: juntar depois não muda o que se cruzou.
                        retiradas.insert(resumo, (e, r, (autor.cadastro.clone(), alvo.cadastro.clone(), r.tentativa)));
                    }
                    continue;
                }
                _ => continue,
            };
            let Some(dona) = self.conta(&e.conta) else { continue };
            let (pessoa, cadastro) = (dona.usuario_id.clone(), dona.cadastro.clone());
            let deixou =
                matches!(e.corpo, CorpoEvento::DeixarDeSerGerente(_)).then(|| instante(&e.assinado_em)).flatten();
            let saiu_na_dev3 = matches!(&e.corpo, CorpoEvento::DeixarDeSerGerente(s) if s.da_dev3());
            for c in self.contas.values_mut().filter(|c| c.usuario_id == pessoa && c.id != e.conta) {
                // Só uma promoção que já conhecia a saída inicia outro vínculo. A hora de um computador desconectado não
                // concede poderes. Na da dev.3, que não diz o que conhecia, valem as saídas que quem promoveu com certeza
                // já via e, sem essa prova, só resta a data. Quem saiu da loja nunca era promovido de novo. Nada disso
                // diz respeito a outro cadastro, que a dev.3 não sabia ser da mesma pessoa.
                let no_mesmo_cadastro = || {
                    vistas_na_dev3.contains(&(c.id, resumo))
                        || deixou
                            .zip(da_dev3.get(&c.id))
                            .is_some_and(|(saiu, promovida)| saiu - *promovida <= FOLGA_DOS_RELOGIOS)
                        || com_saida_propria.contains(&c.id)
                        || vistas.contains(&id_curto(&c.id))
                };
                if outras.contains(&c.id) || (!c.conhecia(&resumo) && !(c.cadastro == cadastro && no_mesmo_cadastro()))
                {
                    c.saidas.insert((e.corpo.tipo(), e.posicao, resumo));
                    self.saidas_alheias.insert((c.id, resumo));
                    if da_dev3.contains_key(&c.id) && saiu_na_dev3 && !outras.contains(&c.id) {
                        self.promocoes_perdidas.insert((c.id, resumo));
                    }
                }
            }
        }
        // As duas direções da mesma tentativa se anulam em qualquer ordem de chegada. O próximo pedido depois de os dois
        // caixas se falarem recebe outro número, assinado junto com a ação.
        let pares: BTreeSet<_> = retiradas.values().map(|(_, _, par)| par.clone()).collect();
        for (resumo, (e, r, (autor, alvo, tentativa))) in retiradas {
            self.pedidos.insert(resumo, r.clone());
            if pares.contains(&(alvo.clone(), autor.clone(), tentativa)) {
                self.retiradas_cruzadas.insert(resumo);
                let proxima = self.proxima_retirada.entry((autor, alvo)).or_default();
                *proxima = (*proxima).max(r.tentativa + 1);
                continue;
            }
            let Some(pessoa) = self.linha_da(&r.alvo).map(str::to_string) else { continue };
            let tipo = if r.excluir { TIPO_SAIR_DA_LOJA } else { TIPO_DEIXAR_DE_SER_GERENTE };
            // A conta que assinou não perde nada: a pessoa pode ter retirado um cadastro que ainda não sabiam ser dela.
            for c in self.contas.values().filter(|c| c.usuario_id == pessoa && c.id != e.conta) {
                if c.id == r.alvo || !c.conhecia(&resumo) {
                    self.retiradas.entry(c.id).or_default().insert((tipo, e.posicao, resumo));
                    self.saidas_alheias.insert((c.id, resumo));
                }
            }
            let marca = format!("{}:{}", crate::usuarios::MARCADOR_DE_CAIXA_POR_RETIRADA, super::hex(&resumo));
            // Também na exclusão: se a pessoa continua por outra conta, que já sabia dela, a senha criada por último é a que vale.
            let senha_operador = (!r.manter_senha).then_some(marca);
            let dados = SaidaGuardada { vistas: r.vistas.clone(), senha_operador, assinado_em: e.assinado_em.clone() };
            self.saidas_dados.insert(resumo, dados);
        }
    }

    /// 0.9.20: as contas promovidas na dev.3, com a data da promoção. A criação de lá não diz quais saídas conhecia, mas a
    /// dev.3 só promovia de novo quem ela já via fora. A que uma conta da própria pessoa assinou não entra: a dev.3 não
    /// deixava, e a chave de quem saiu não devolve a gerência.
    fn promovidas_na_dev3(&self) -> BTreeMap<Resumo, time::OffsetDateTime> {
        self.contas
            .values()
            .filter(|c| c.apos_saidas.is_none() && c.senha_caixa_em.is_none())
            .filter(|c| c.criador.and_then(|id| self.conta(&id)).is_some_and(|quem| quem.usuario_id != c.usuario_id))
            .filter_map(|c| Some((c.id, instante(&c.criada_em)?)))
            .collect()
    }

    /// 0.9.20: as saídas que quem promoveu na dev.3 já via, por (a conta promovida, a saída), provadas sem relógio nenhum. A
    /// dev.3 só promovia quem ela via fora em todas as contas. Se a conta que saiu vem antes da promoção na corrente de quem
    /// promoveu, este a conhecia, e ao menos uma saída dela veio antes: a mais antiga. As outras seguem a data.
    fn saidas_vistas_na_dev3(
        &self,
        da_dev3: &BTreeMap<Resumo, time::OffsetDateTime>,
        criacoes: &[Criacao],
        eventos: &[Evento],
    ) -> BTreeSet<(Resumo, Resumo)> {
        let mut vistas = BTreeSet::new();
        if da_dev3.is_empty() {
            return vistas;
        }
        let mut primeiras: BTreeMap<Resumo, (bool, Option<time::OffsetDateTime>, Resumo)> = BTreeMap::new();
        for e in eventos {
            let CorpoEvento::DeixarDeSerGerente(s) = &e.corpo else { continue };
            let resumo = e.resumo();
            if !s.da_dev3() || self.eventos_escolhidos.get(&resumo) != Some(&e.assinatura) {
                continue;
            }
            let quando = instante(&e.assinado_em);
            let esta = (quando.is_none(), quando, resumo);
            primeiras.entry(e.conta).and_modify(|p| *p = (*p).min(esta)).or_insert(esta);
        }
        if primeiras.is_empty() {
            return vistas;
        }
        let anterior = self.anteriores(criacoes, eventos);
        for promovida in da_dev3.keys() {
            let Some(pessoa) = self.linha_da(promovida) else { continue };
            let mut no = *promovida;
            while let Some(antes) = anterior.get(&no) {
                no = *antes;
                if self.linha_da(&no) == Some(pessoa) {
                    vistas.extend(primeiras.get(&no).map(|(_, _, saida)| (*promovida, *saida)));
                }
            }
        }
        vistas
    }

    /// O nó que vem antes de cada nó que vale. O de uma criação é da corrente de quem a assinou.
    fn anteriores(&self, criacoes: &[Criacao], eventos: &[Evento]) -> BTreeMap<Resumo, Resumo> {
        let das_criacoes =
            criacoes.iter().map(|c| (c.id(), c.criador_anterior)).filter(|(id, _)| self.contas.contains_key(id));
        let dos_eventos = eventos
            .iter()
            .map(|e| (e.resumo(), e))
            .filter(|(r, e)| self.eventos_escolhidos.get(r) == Some(&e.assinatura))
            .map(|(r, e)| (r, e.anterior));
        das_criacoes.chain(dos_eventos).collect()
    }

    /// O que fazer com o resultado de acordar um item. Devolve o item quando ele continua à espera do mesmo nó.
    #[allow(clippy::too_many_arguments)]
    fn tratar(
        &mut self,
        r: Despertar,
        p: Pendente,
        es: &[(Resumo, Vec<&Evento>)],
        fila: &mut VecDeque<Resumo>,
        saidas: &mut BTreeSet<Resumo>,
        contadores: &mut HashMap<usize, usize>,
        esperando: &mut HashMap<Resumo, Vec<Pendente>>,
    ) -> Option<Pendente> {
        match r {
            Despertar::Valeu(novo, recusadas) => {
                fila.push_back(novo);
                self.descartados += recusadas;
            }
            Despertar::Pendurada(saida, recusadas) => {
                saidas.insert(saida);
                self.descartados += recusadas;
            }
            Despertar::Espera => return Some(p),
            Despertar::Descartado(n) => {
                self.descartados += n;
                // T015 (P3; M-8): a passagem recusada pelo conteúdo libera quem a cita (a recusada só pela assinatura,
                // não).
                if let Pendente::Evento(i) = p {
                    if self.passagens_recusadas.contains(&es[i].0) {
                        fila.push_back(es[i].0);
                    }
                }
            }
            Despertar::Segurado(abertas) => {
                if let Pendente::Evento(i) = p {
                    contadores.insert(i, abertas.len());
                    for a in abertas {
                        esperando.entry(a).or_default().push(p);
                    }
                }
            }
        }
        None
    }

    /// 010 (T014; desenho A §4.2): acorda os candidatos de uma saída quando a conta passa a valer. Vale o primeiro cuja
    /// assinatura (a da chave própria da conta) confere. A saída não vira nó e não gasta mudança comum (R10g): fica
    /// anotada na conta, e o efeito vem no fim do cálculo ([`efeito_das_saidas`]). A posição não é conferida (só ordena).
    fn acordar_saida(&mut self, resumo: Resumo, candidatos: &[&Evento]) -> Despertar {
        let e0 = candidatos[0];
        let Some(conta) = self.contas.get(&e0.conta) else { return Despertar::Espera };
        let chave = conta.chave;
        let corpo = e0.corpo_assinado();
        let boa =
            candidatos.iter().find(|e| formato::conferir(DominioBeta::ContaEvento, &chave, &corpo, &e.assinatura));
        let escolhida = boa.map(|e| e.assinatura);
        self.eventos_recusados
            .extend(candidatos.iter().map(|e| (resumo, e.assinatura)).filter(|(_, a)| Some(*a) != escolhida));
        let Some(e) = boa else { return Despertar::Descartado(candidatos.len()) };
        let (vistas, senha_operador) = match &e.corpo {
            CorpoEvento::DeixarDeSerGerente(d) => {
                let marca = crate::usuarios::MARCADOR_DE_CAIXA_POR_RETIRADA;
                let senha = if d.senha_operador == marca {
                    format!("{marca}:{}", super::hex(&resumo))
                } else {
                    d.senha_operador.clone()
                };
                (d.vistas.clone(), Some(senha))
            }
            CorpoEvento::SairDaLoja(s) => (s.vistas.clone(), None),
            _ => return Despertar::Descartado(candidatos.len()),
        };
        let conta = self.contas.get_mut(&e0.conta).expect("a conta existe: foi lida acima");
        conta.saidas.insert((e.corpo.tipo(), e.posicao, resumo));
        self.saidas_dados.insert(resumo, SaidaGuardada { vistas, senha_operador, assinado_em: e.assinado_em.clone() });
        self.eventos_escolhidos.insert(resumo, e.assinatura);
        Despertar::Pendurada(resumo, candidatos.len() - 1)
    }

    /// Acorda os candidatos de uma criação (o mesmo corpo): vale o primeiro cuja assinatura do criador confere.
    fn acordar_criacao(&mut self, id: Resumo, candidatos: &[&Criacao], cotas: Option<&mut Cotas<'_>>) -> Despertar {
        let c0 = candidatos[0];
        let Some(criador) = self.contas.get(&c0.criador) else { return Despertar::Espera };
        let Some(&abaixo) = criador.nos.get(&c0.criador_anterior) else { return Despertar::Espera };
        if self.contas.contains_key(&id) {
            return Despertar::Descartado(candidatos.len());
        }
        // A posição de um nó numa corrente é uma só: a posição errada nunca vai valer.
        if abaixo.checked_add(1) != Some(c0.criador_posicao) {
            self.criacoes_recusadas.extend(candidatos.iter().map(|c| (id, c.assinaturas())));
            return Despertar::Descartado(candidatos.len());
        }
        let corpo = c0.corpo();
        let boa = candidatos.iter().find(|c| {
            let assinatura = c.assinatura_criador.unwrap_or([0; 64]);
            formato::conferir(DominioBeta::ContaCriacao, &criador.chave, &corpo, &assinatura)
        });
        // 010 (T008, revisão 24, A2): as cópias que não valem vão para a memória de recusas (antes, só o teto e a forma).
        let escolhida = boa.map(|c| c.assinaturas());
        self.criacoes_recusadas
            .extend(candidatos.iter().map(|c| c.assinaturas()).filter(|a| Some(*a) != escolhida).map(|a| (id, a)));
        let Some(c) = boa else { return Despertar::Descartado(candidatos.len()) };
        // T015 (P1; desenho A §5.2, B-3): o saldo do criador vem antes do teto. A criação comum custa 1 + as vagas que
        // entrega; a sucessor, só as vagas (e vale com `vagas <= saldo`). Acima do saldo, ela é recusada de vez, sem
        // gastar a cota do criador.
        let custo = if c.sucessor { Some(c.vagas) } else { c.vagas.checked_add(1) };
        let resto = custo.and_then(|k| self.saldo(&c.criador, &c.criador_anterior)?.checked_sub(k));
        let Some(resto) = resto else {
            self.criacoes_recusadas.insert((id, c.assinaturas()));
            return Despertar::Descartado(candidatos.len());
        };
        // T007: o teto (a criação é um nó do criador e uma conta nova da loja).
        if let Some(cotas) = cotas {
            if !cotas.gastar(&id, &c.criador, true, c.sucessor) {
                self.recusados_teto.push(id);
                return Despertar::Descartado(candidatos.len());
            }
        }
        if let Some(k) = self.contas.get_mut(&c.criador) {
            k.nos.insert(id, c.criador_posicao);
            if c.sucessor {
                k.sucessores.insert(id);
            }
        }
        self.saldos.insert((c.criador, id), resto);
        self.saldos.insert((id, id), c.vagas);
        // T015 (P3): a criação, como nó do criador, herda as citadas do caminho dele.
        if let Some(citadas) = self.citadas.get(&(c.criador, c.criador_anterior)).cloned() {
            self.citadas.insert((c.criador, id), citadas);
        }
        self.contas.insert(id, Conta::nova(id, c));
        self.criacoes_escolhidas.insert(id, c.assinaturas());
        Despertar::Valeu(id, candidatos.len() - 1)
    }

    /// 010 (T015, P1; DA2): o saldo de vagas da `conta` depois do `no` da corrente dela, se o nó vale.
    pub fn saldo(&self, conta: &Resumo, no: &Resumo) -> Option<u32> {
        self.saldos.get(&(*conta, *no)).copied()
    }

    /// 010 (T015, P6; desenho A §5.3): "as ofertas" da `conta`: as passagens que valem, para ela, e que ainda não foram
    /// citadas no caminho até a ponta dela, por (resumo, quem passa, vagas).
    pub fn ofertas(&self, conta: &Resumo) -> Vec<(Resumo, Resumo, u32)> {
        let Some((_, ponta)) = self.ponta(conta) else { return Vec::new() };
        let citadas = self.citadas.get(&(*conta, ponta));
        self.passagens_validas
            .iter()
            .filter(|(r, (_, para, _))| para == conta && !citadas.is_some_and(|c| c.contains(*r)))
            .map(|(r, (de, _, vagas))| (*r, *de, *vagas))
            .collect()
    }

    /// O saldo de vagas da conta na ponta da corrente dela (a origem cria e passa a partir dele).
    pub fn saldo_da_ponta(&self, conta: &Resumo) -> Option<u32> {
        let (_, ponta) = self.ponta(conta)?;
        self.saldo(conta, &ponta)
    }

    /// Acorda os candidatos de um evento (o mesmo corpo): vale o primeiro cuja assinatura confere. T015 (P3): com
    /// `fechar`, as citações ainda abertas de um aceitar são ignoradas (o guardado fechado, M-2).
    fn acordar_evento(
        &mut self,
        resumo: Resumo,
        candidatos: &[&Evento],
        cotas: Option<&mut Cotas<'_>>,
        fechar: bool,
        novo: bool,
    ) -> Despertar {
        let e0 = candidatos[0];
        let Some(conta) = self.contas.get(&e0.conta) else { return Despertar::Espera };
        let Some(&abaixo) = conta.nos.get(&e0.anterior) else { return Despertar::Espera };
        let (chave, prometidos) = (conta.chave, conta.resumo_cadeados);
        // 010 (T008, revisão 24, A2): o que não vale de vez vai para a memória de recusas (antes, só o teto e a forma).
        let todas = |e: &[&Evento]| e.iter().map(|e| (resumo, e.assinatura)).collect::<Vec<_>>();
        // T015 (B-38(a)): a recusa da passagem pela posição, pelo saldo e pelo teto é pelo conteúdo.
        let passagem = matches!(e0.corpo, CorpoEvento::PassarVagas(_));
        if abaixo.checked_add(1) != Some(e0.posicao) {
            self.eventos_recusados.extend(todas(candidatos));
            if passagem {
                self.passagens_recusadas.insert(resumo);
            }
            return Despertar::Descartado(candidatos.len());
        }
        let corpo = e0.corpo_assinado();
        let boa =
            candidatos.iter().find(|e| formato::conferir(DominioBeta::ContaEvento, &chave, &corpo, &e.assinatura));
        let escolhida = boa.map(|e| e.assinatura);
        self.eventos_recusados.extend(todas(candidatos).into_iter().filter(|(_, a)| Some(*a) != escolhida));
        let Some(e) = boa else { return Despertar::Descartado(candidatos.len()) };
        let cadeados = match &e.corpo {
            CorpoEvento::Cadeados(c) => Some(c),
            _ => None,
        };
        // F2: o primeiro evento (posição 1) é exatamente o conjunto de cadeados que a criação resumiu (T014: outro tipo
        // na posição 1 também é descartado).
        if e.posicao == 1 && cadeados.map(Cadeados::resumo) != Some(prometidos) {
            self.eventos_recusados.insert((resumo, e.assinatura));
            if passagem {
                self.passagens_recusadas.insert(resumo);
            }
            return Despertar::Descartado(candidatos.len());
        }
        // T015 (P3; desenho A §5.2, M-2, M-6, M-8, B-7, B-36): as citações do aceitar. Uma citação já citada no caminho
        // não segura e não soma; a passagem que vale, para quem aceita, soma (uma vez); a recusada pelo conteúdo (ou
        // herdada da fase 1) só é ignorada; a que ainda não se resolveu segura o aceitar. Quando a fila esvazia, o aceitar
        // que não é novo (o guardado; tudo no cálculo puro) fecha as que sobraram (`fechar`): é o guardado fechado (M-2),
        // e o guardado nunca sai. O aceitar novo continua segurado.
        let mut citadas = self.citadas.get(&(e.conta, e.anterior)).cloned().unwrap_or_default();
        let mut ganho: Option<u32> = Some(0);
        if let CorpoEvento::AceitarVagas(a) = &e.corpo {
            let mut abertas = Vec::new();
            for p in &a.passagens {
                if citadas.contains(p) {
                    continue;
                }
                if let Some(&(_, para, vagas)) = self.passagens_validas.get(p) {
                    if para == e.conta {
                        ganho = ganho.and_then(|g| g.checked_add(vagas));
                    }
                } else if !self.passagens_recusadas.contains(p) && !self.herdadas.contains(p) && !fechar {
                    // Pelo que a citada é na entrada (pelo corpo), e não pelo que já foi avaliado, que depende da ordem
                    // (pareceres 48 B-7, 50 B-1 e 52 A-1).
                    let segura = match self.entrada.get(p) {
                        // Uma passagem da entrada que ainda não se resolveu pode valer depois.
                        Some(Citada::Passagem) => true,
                        // Outro evento ou uma criação nunca vira passagem: é ignorada.
                        Some(Citada::Outro) => false,
                        // A saída nunca vira passagem e pode sair do guardado: conta como ausente.
                        // Fora da entrada (parecer 48, A-1): o novo espera; o que não é novo ignora na hora.
                        Some(Citada::Saida) | None => novo,
                    };
                    if segura {
                        abertas.push(*p);
                    }
                }
            }
            if !abertas.is_empty() {
                return Despertar::Segurado(abertas);
            }
            citadas.extend(a.passagens.iter().copied());
        }
        // T015 (P1; desenho A §5.2, B-3): o saldo vem antes do teto. A passagem custa as vagas que passa; acima do saldo
        // do anterior, é recusada de vez (pelo conteúdo: B-34), sem gastar a cota da conta. O aceitar soma as citações
        // que contam; o estouro é recusa de forma.
        let custo = match &e.corpo {
            CorpoEvento::PassarVagas(p) => p.vagas,
            _ => 0,
        };
        let Some(resto) = self
            .saldo(&e.conta, &e.anterior)
            .and_then(|s| s.checked_sub(custo))
            .and_then(|s| ganho.and_then(|g| s.checked_add(g)))
        else {
            self.eventos_recusados.insert((resumo, e.assinatura));
            if passagem {
                self.passagens_recusadas.insert(resumo);
            }
            return Despertar::Descartado(candidatos.len());
        };
        // T007: o teto das mudanças comuns da conta (o evento é um nó dela).
        if let Some(cotas) = cotas {
            if !cotas.gastar(&resumo, &e.conta, false, false) {
                self.recusados_teto.push(resumo);
                if passagem {
                    self.passagens_recusadas.insert(resumo);
                }
                return Despertar::Descartado(candidatos.len());
            }
        }
        self.saldos.insert((e.conta, resumo), resto);
        if !citadas.is_empty() {
            self.citadas.insert((e.conta, resumo), citadas);
        }
        if let CorpoEvento::PassarVagas(p) = &e.corpo {
            self.passagens_validas.insert(resumo, (e.conta, p.para, p.vagas));
        }
        let conta = self.contas.get_mut(&e0.conta).expect("a conta existe: foi lida acima");
        conta.nos.insert(resumo, e.posicao);
        // T014: passar e aceitar vagas são nós da corrente (mudanças comuns), sem cadeados; o efeito deles é da T015.
        // 017 (T007, R2): qual conjunto vale só se decide no fim, com todos.
        if let Some(cadeados) = cadeados {
            let novo = Conjunto {
                instante: instante(&e.assinado_em).map_or(i128::MIN, |t| t.unix_timestamp_nanos()),
                posicao: e.posicao,
                resumo,
                cadeados: cadeados.clone(),
            };
            self.conjuntos.entry(e.conta).or_default().push(novo);
        }
        self.eventos_escolhidos.insert(resumo, e.assinatura);
        Despertar::Valeu(resumo, candidatos.len() - 1)
    }

    /// 010 (T006a; aviso da revisão 14): das criações e dos eventos de `criacoes` e `eventos`, as cópias que valem
    /// neste estado (o nó está na corrente, e a assinatura desta cópia confere). Quem guarda o que chegou guarda só
    /// estas: uma cópia com a assinatura estragada, com o mesmo resumo, nunca ocupa o lugar da boa. Cada nó sai uma vez.
    ///
    /// 010 (T008, revisão 24, A2): a cópia que vale de cada nó é a que o cálculo escolheu (já conferida); aqui ela só
    /// é achada nas listas, sem conferir de novo (antes, cada cópia era conferida outra vez, e milhares de cópias
    /// falsas de um nó que vale custavam milhares de conferências). As listas são as do cálculo deste estado.
    pub fn copias_que_valem<'a>(
        &self,
        _raiz: &LinhaRaiz,
        criacoes: &'a [Criacao],
        eventos: &'a [Evento],
    ) -> (Vec<&'a Criacao>, Vec<&'a Evento>) {
        let mut vistos: BTreeSet<Resumo> = BTreeSet::new();
        let mut cs = Vec::new();
        for c in criacoes {
            let id = c.id();
            if !vistos.contains(&id) && self.criacoes_escolhidas.get(&id) == Some(&c.assinaturas()) {
                vistos.insert(id);
                cs.push(c);
            }
        }
        let mut es = Vec::new();
        for e in eventos {
            let resumo = e.resumo();
            if !vistos.contains(&resumo) && self.eventos_escolhidos.get(&resumo) == Some(&e.assinatura) {
                vistos.insert(resumo);
                es.push(e);
            }
        }
        (cs, es)
    }

    /// 017 (T007, R2): os conjuntos de cadeados da `conta`, valendo ou não, em ordem de posição e de resumo.
    pub fn conjuntos(&self, conta: &Resumo) -> &[Conjunto] {
        self.conjuntos.get(conta).map_or(&[], Vec::as_slice)
    }

    /// A conta de um id, se ela vale.
    pub fn conta(&self, id: &Resumo) -> Option<&Conta> {
        self.contas.get(id)
    }

    /// As contas ligadas a uma linha da `usuario` (normalmente uma; duas só num ataque, doc 23 §4.3).
    pub fn contas_do_usuario<'a>(&'a self, usuario_id: &'a str) -> impl Iterator<Item = &'a Conta> + 'a {
        self.contas.values().filter(move |c| c.usuario_id == usuario_id)
    }

    /// 017 (T003; desenho v2 §1.3.1): a conta conta para "a loja nunca fica sem gerente"? Vale, não saiu e nenhuma outra a
    /// substitui.
    pub fn conta_ativa(&self, conta: &Resumo) -> bool {
        self.conta_pode_entrar(conta) && !self.substituidas.contains(conta)
    }

    /// 017 (T003; desenho v2 §1.3.1): a conta ainda é de um gerente que entra e age? Vale e não saiu. A substituída
    /// continua entrando (M-16).
    pub fn conta_pode_entrar(&self, conta: &Resumo) -> bool {
        self.contas.contains_key(conta) && !self.efeito_saidas.efetiva.contains_key(conta)
    }

    /// 0.9.20: o cadastro que está à vista no lugar deste (ele mesmo, se não foi reunido a outro).
    pub(crate) fn a_vista<'a>(&'a self, usuario_id: &'a str) -> &'a str {
        self.vinculos.get(usuario_id).map_or(usuario_id, String::as_str)
    }

    /// 0.9.20: todos os cadastros da pessoa, começando pelo que está à vista (`usuario_id`).
    pub(crate) fn cadastros_da_pessoa<'a>(&'a self, usuario_id: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        let outros = self.vinculos.iter().filter(move |(_, v)| *v == usuario_id).map(|(c, _)| c.as_str());
        std::iter::once(usuario_id).chain(outros)
    }

    /// A data é da senha original. Renovar o código de recuperação copia a senha e não torna atual uma anterior; a conta
    /// criada com a senha que a pessoa já usava diz desde quando. A senha escolhida ao virar gerente vem sempre depois da de
    /// caixa que quem promoveu já conhecia, mesmo com um relógio atrasado. Só entram conjuntos já conferidos.
    fn ordem_da_senha(&self, c: &Conta) -> Option<(i128, u32, std::cmp::Reverse<Resumo>)> {
        let (_, _, cad) = c.cadeados.as_ref()?;
        let senha = cad.de(super::loja::Finalidade::Senha)?;
        let conjuntos = self.conjuntos(&c.id);
        let n = conjuntos.iter().position(|v| v.cadeados.de(super::loja::Finalidade::Senha) == Some(senha))?;
        let criada = c.senha_em.filter(|_| n == 0).map_or(conjuntos[n].instante, |em| i128::from(em) * 1000);
        let mut instante = criada.max(c.senha_caixa_em.map_or(0, |em| i128::from(em) + 1) * 1000);
        if c.senha_em.is_none() || n > 0 {
            instante = instante.max(self.nascida_em(c));
        }
        Some((instante, conjuntos[n].posicao, std::cmp::Reverse(c.id)))
    }

    /// Quando a conta foi criada. A que substitui outra veio depois dela, e a promoção, depois da senha de caixa que ela já
    /// conhecia: a hora sozinha não prova isso, porque a da dev.3 só vai até o segundo.
    fn nascida_em(&self, c: &Conta) -> i128 {
        let nesta = |c: &Conta| {
            let criada = self.conjuntos(&c.id).first().map_or(0, |v| v.instante);
            criada.max(c.senha_caixa_em.map_or(0, |em| (i128::from(em) + 1) * 1000))
        };
        let corrente = std::iter::successors(Some(c), |c| self.conta(&c.substitui));
        corrente.zip(0..).map(|(c, depois)| nesta(c) + depois).max().unwrap_or_default()
    }

    /// Um cadastro pode ter eventos de duas promoções desconectadas. Conservar
    /// os dois históricos não dá duas senhas para a mesma pessoa.
    pub(crate) fn conta_da_senha(&self, usuario: &str) -> Option<Resumo> {
        self.contas_que_entram(usuario)
            .filter(|c| self.conta_ativa(&c.id))
            .filter_map(|c| Some((self.ordem_da_senha(c)?, c.id)))
            .max()
            .map(|(_, id)| id)
    }

    /// 0.9.20: quem é gerente agora, uma vez por pessoa: (desde quando, a conta, o cadastro).
    pub(crate) fn gerentes(&self) -> impl Iterator<Item = (&str, Resumo, &str)> + '_ {
        let vigente = |c: &&Conta| self.senha_vigente(&c.id);
        self.contas.values().filter(vigente).map(|c| (c.criada_em.as_str(), c.id, c.usuario_id.as_str()))
    }

    pub(crate) fn data_da_senha(&self, usuario: &str) -> Option<i128> {
        self.data_da_senha_na_conta(&self.conta_da_senha(usuario)?)
    }

    fn data_da_senha_na_conta(&self, conta: &Resumo) -> Option<i128> {
        Some(self.ordem_da_senha(self.conta(conta)?)?.0)
    }

    pub(crate) fn senha_vigente(&self, id: &Resumo) -> bool {
        self.conta(id).is_some_and(|c| self.conta_da_senha(&c.usuario_id) == Some(*id))
    }

    /// 0.9.20: a senha com que a pessoa ficou ao perder a gerência, por (quando foi criada, a conta, a marca ou o resumo que
    /// vai para a ficha): a que ela já usava e, nas saídas da dev.3, a de caixa que ela escolhia ali. Entre várias contas,
    /// vale a criada por último.
    pub(crate) fn senha_depois_da_retirada(&self, usuario: &str) -> Option<(i128, Resumo, String)> {
        self.contas_do_usuario(usuario)
            .filter(|c| !self.substituidas.contains(&c.id))
            .filter_map(|c| {
                let efetiva = self.efeito_saidas.efetiva.get(&c.id)?;
                // A que mandou manter a senha de caixa não apaga a que ficou de uma saída anterior.
                let outras = c.saidas.iter().chain(self.retiradas.get(&c.id).into_iter().flatten());
                let outras = outras.map(|(_, _, saida)| saida).filter(|s| !self.efeito_saidas.anuladas.contains(*s));
                let (saida, marca) = std::iter::once(&efetiva.resumo)
                    .chain(outras)
                    .find_map(|s| Some((s, self.saidas_dados.get(s)?.senha_operador.clone()?)))?;
                let da_conta = self.data_da_senha_na_conta(&c.id)?;
                let quando = if marca.starts_with(crate::usuarios::MARCADOR_DE_CAIXA_POR_RETIRADA) {
                    da_conta
                } else {
                    // Escolhida ao sair, e por isso depois da de gerente: a hora da saída só vai até o segundo.
                    instante(&self.saidas_dados.get(saida)?.assinado_em)?.unix_timestamp_nanos().max(da_conta + 1)
                };
                Some((quando, c.id, marca))
            })
            .max()
    }

    /// 0.9.20: a conta desta pessoa foi trocada por outra, de outro cadastro ("Nome (antiga)", da dev.3), e depois saiu? A senha
    /// dela já não valia, e a de caixa de antes não volta. Devolve quando ela tinha sido criada.
    pub(super) fn senha_trocada_por_outra(&self, usuario: &str) -> Option<i128> {
        self.contas_do_usuario(usuario)
            .filter(|c| self.substituidas.contains(&c.id) && self.efeito_saidas.efetiva.contains_key(&c.id))
            .filter_map(|c| self.data_da_senha_na_conta(&c.id))
            .max()
    }

    /// 017 (T004; doc 23 §4.4; v2.1, N-3): as `vistas` de uma saída de `conta`: as contas que este computador já vê fora,
    /// na forma em que vão no evento (o id cortado, em ordem).
    pub fn vistas(&self, conta: &Resumo) -> Vec<IdCurto> {
        let outras: BTreeSet<IdCurto> =
            self.efeito_saidas.efetiva.keys().filter(|id| *id != conta).map(id_curto).collect();
        outras.into_iter().collect()
    }

    /// 0.9.20: tudo o que este computador conhece e que alcançaria uma conta nova desta pessoa: todas as saídas das contas
    /// dela e as retiradas feitas por outro gerente. Não só a que vale em cada conta: a que ficasse sem anotar tiraria a
    /// gerência assim que ela fosse promovida.
    pub(super) fn saidas_que_alcancam(&self, usuario_id: &str) -> BTreeSet<Resumo> {
        self.contas_do_usuario(usuario_id)
            .flat_map(|c| c.saidas.iter().chain(self.retiradas.get(&c.id).into_iter().flatten()))
            .map(|(_, _, resumo)| *resumo)
            .collect()
    }

    /// 0.9.20: o que quem promove, ou junta, assina que já conhecia: as saídas da `pessoa`, até as que só quem a promoveu
    /// antes já via, e as dos outros cadastros, que mais tarde podem se revelar dela. Destas, as mais recentes, até
    /// `cabem` no total. A que ainda espera a loja ter outro gerente não entra: a pessoa pediu, e continua pedida.
    pub(super) fn saidas_conhecidas(&self, pessoa: &[&str], cabem: usize) -> BTreeSet<Resumo> {
        let mut conhecidas: BTreeSet<Resumo> = pessoa.iter().flat_map(|id| self.saidas_que_alcancam(id)).collect();
        for c in self.contas.values().filter(|c| pessoa.contains(&c.usuario_id.as_str())) {
            conhecidas.extend(c.apos_saidas.iter().flatten().chain(&c.apos_juncao));
        }
        conhecidas.retain(|s| !self.efeito_saidas.anuladas.contains(s));
        let ja = |s: &Resumo| conhecidas.contains(s) || self.efeito_saidas.anuladas.contains(s);
        let mut outras: Vec<_> =
            self.saidas_dados.iter().filter(|(s, _)| !ja(s)).map(|(s, d)| (instante(&d.assinado_em), *s)).collect();
        outras.sort_unstable();
        let resta = cabem.saturating_sub(conhecidas.len());
        conhecidas.extend(outras.into_iter().rev().take(resta).map(|(_, s)| s));
        conhecidas
    }

    /// O número da próxima retirada de `autor` contra `alvo`, para não se cruzar com as que já se anularam.
    pub(super) fn proxima_tentativa(&self, autor: &Resumo, alvo: &Resumo) -> u32 {
        let cadastro = |id| self.conta(id).map(|c| c.cadastro.clone()).unwrap_or_default();
        self.proxima_retirada.get(&(cadastro(autor), cadastro(alvo))).copied().unwrap_or_default()
    }

    /// 0.9.20: as junções desta pessoa que já estão aqui.
    pub(super) fn juncoes_da_pessoa<'a>(
        &'a self,
        usuario_id: &'a str,
    ) -> impl Iterator<Item = (&'a Resumo, &'a JuntarUsuarios)> + 'a {
        self.juncoes.iter().filter(move |(_, j)| self.a_vista(&j.principal) == usuario_id)
    }

    /// 0.9.20: a última taxa de comissão escolhida ao juntar os cadastros desta pessoa.
    pub(super) fn taxa_das_juncoes(&self, usuario_id: &str) -> Option<TaxaEscolhida> {
        self.juncoes_da_pessoa(usuario_id).filter_map(|(_, j)| j.taxa).max_by_key(|t| (t.em, t.valor))
    }

    /// 0.9.20: até quando quem juntou os cadastros desta pessoa conhecia as senhas dela (em nanossegundos).
    pub(super) fn data_das_juncoes(&self, usuario_id: &str) -> Option<i128> {
        self.juncoes_da_pessoa(usuario_id).filter_map(|(_, j)| j.data.parse().ok()).max()
    }

    /// 0.9.20: ao juntar os cadastros, um gerente escolheu que a pessoa é gerente, e outro, sem saber disso, a passou para caixa? Ela
    /// fica como caixa até alguém confirmar o cargo, com uma promoção ou com outra retirada que já conheça a junção. Se a
    /// própria pessoa também deixou a gerência, não há o que confirmar.
    pub(crate) fn cargo_a_confirmar(&self, usuario_id: &str) -> bool {
        if !matches!(self.situacao_da_linha(usuario_id), SituacaoDaLinha::OperadorPorSaida { .. }) {
            return false;
        }
        let pedidos: Vec<_> = self
            .pedidos
            .iter()
            .filter(|(r, p)| self.linha_da(&p.alvo) == Some(usuario_id) && !self.retiradas_cruzadas.contains(*r))
            .collect();
        let deixou = |apos: &[Resumo]| {
            let suas = self.contas_do_usuario(usuario_id).flat_map(|c| c.saidas.iter().map(|(_, _, r)| r));
            suas.into_iter().any(|r| !apos.contains(r))
        };
        self.juncoes_da_pessoa(usuario_id).any(|(juncao, j)| {
            j.gerente
                && !deixou(&j.apos)
                && pedidos.iter().all(|(_, p)| !p.juncoes.contains(juncao))
                && pedidos.iter().any(|(r, _)| !j.apos.contains(*r))
        })
    }

    /// 017 (T004; desenho v2 §2.1): a saída da `conta` que já foi pedida e espera a loja ter outro gerente (o tipo dela).
    /// Enquanto espera, a conta continua entrando e agindo.
    pub fn saida_esperando(&self, conta: &Resumo) -> Option<&'static str> {
        if !self.conta_pode_entrar(conta) {
            return None;
        }
        let saidas = &self.conta(conta)?.saidas;
        saidas.iter().min_by_key(|(_, posicao, resumo)| (*posicao, *resumo)).map(|(tipo, _, _)| *tipo)
    }

    /// 0.9.20: há uma saída desta `conta`, pedida por ela ou por outro gerente, que passa a valer assim que a loja tiver mais um?
    pub(crate) fn sairia_com_outro_gerente(&self, conta: &Resumo) -> bool {
        self.conta(conta).is_some_and(|c| {
            let saidas = c.saidas.iter().chain(self.retiradas.get(conta).into_iter().flatten());
            saidas.into_iter().any(|(_, _, r)| self.efeito_saidas.anuladas.contains(r))
        })
    }

    /// 017 (T004): sem a `conta`, a loja ficaria sem gerente nenhum?
    pub fn ultimo_gerente(&self, conta: &Resumo) -> bool {
        self.conta(conta).is_some_and(|minha| {
            !self.contas.values().any(|c| c.usuario_id != minha.usuario_id && self.conta_ativa(&c.id))
        })
    }

    /// 017 (T003; desenho v2 §1.3.2, S14): as contas da linha que ainda entram e agem. Quem pergunta por uma conta para
    /// agir, ou para responder à tela, usa esta; a [`Self::contas_do_usuario`] traz também as que saíram.
    pub fn contas_que_entram<'a>(&'a self, usuario_id: &'a str) -> impl Iterator<Item = &'a Conta> + 'a {
        self.contas_do_usuario(usuario_id).filter(|c| self.conta_pode_entrar(&c.id))
    }

    /// 017 (S13): a pessoa já saiu da loja com alguma das contas dela? 0.9.20: não conta a saída que outro gerente já conhecia
    /// ao promover ou manter esta pessoa: depois dela, houve uma decisão mais nova.
    pub fn alguma_saiu_da_loja(&self, usuario_id: &str) -> bool {
        // As rodadas podem suspender a saída da loja, encontrar a passagem para caixa da mesma
        // pessoa e acabar preservando outra gerente. A suspensão protege a última gerente, mas
        // não devolve acesso de caixa a quem perdeu todas as contas de gerente.
        let continua_gerente = self.contas_que_entram(usuario_id).next().is_some();
        let vale = |saida: &Resumo| {
            (!continua_gerente || !self.efeito_saidas.anuladas.contains(saida))
                && !self.contas_do_usuario(usuario_id).any(|c| c.conhecia(saida))
        };
        self.contas_do_usuario(usuario_id)
            .filter(|c| self.efeito_saidas.efetiva.contains_key(&c.id))
            .flat_map(|c| c.saidas.iter().chain(self.retiradas.get(&c.id).into_iter().flatten()))
            .any(|(tipo, _, saida)| *tipo == TIPO_SAIR_DA_LOJA && vale(saida))
    }

    /// 017 (T003; desenho v2, S13 e S14): **a** regra de quem é gerente e de quem está ativo numa linha da `usuario`. Nunca
    /// compara as posições de contas diferentes.
    pub fn situacao_da_linha(&self, usuario_id: &str) -> SituacaoDaLinha {
        if self.vinculos.contains_key(usuario_id) {
            return SituacaoDaLinha::SaiuDaLoja;
        }
        if self.contas_que_entram(usuario_id).next().is_some() {
            return SituacaoDaLinha::Gerente;
        }
        if self.contas_do_usuario(usuario_id).next().is_none() {
            return SituacaoDaLinha::SemConta;
        }
        if self.alguma_saiu_da_loja(usuario_id) {
            return SituacaoDaLinha::SaiuDaLoja;
        }
        let senha_inicial = self
            .senha_depois_da_retirada(usuario_id)
            .map_or_else(|| crate::usuarios::SEM_SENHA_DEFINIDA.into(), |(_, _, senha)| senha);
        SituacaoDaLinha::OperadorPorSaida { senha_inicial }
    }

    /// Os cadastros de quem deixou de ser gerente e continua como operador, com o instante em que isso valeu (RFC 3339): o da
    /// última saída da linha. Conta o tempo do operador sem uso (`cadastros::sem_uso`); vazio, se um instante não se lê.
    pub fn deixaram_de_ser_gerente(&self) -> BTreeMap<String, String> {
        let linhas: BTreeSet<&str> = self.efeito_saidas.efetiva.keys().filter_map(|c| self.linha_da(c)).collect();
        linhas
            .into_iter()
            .filter(|id| matches!(self.situacao_da_linha(id), SituacaoDaLinha::OperadorPorSaida { .. }))
            .map(|id| {
                let valeram: Option<Vec<_>> = self.contas_do_usuario(id).map(|c| self.saida_valeu_em(&c.id)).collect();
                let ultima = valeram.and_then(|v| v.into_iter().max());
                let texto = ultima.and_then(|i| i.format(&time::format_description::well_known::Rfc3339).ok());
                (id.to_string(), texto.unwrap_or_default())
            })
            .collect()
    }

    fn linha_da(&self, conta: &Resumo) -> Option<&str> {
        self.conta(conta).map(|c| c.usuario_id.as_str())
    }

    /// Quando a saída da `conta` foi pedida, pelo relógio de quem pediu.
    pub(super) fn saida_pedida_em(&self, conta: &Resumo) -> Option<time::OffsetDateTime> {
        let saida = self.efeito_saidas.efetiva.get(conta)?;
        instante(&self.saidas_dados.get(&saida.resumo)?.assinado_em)
    }

    /// Quando ela passou a valer: na hora do pedido, se a loja tinha outro gerente. Senão, quando passou a ter.
    fn saida_valeu_em(&self, conta: &Resumo) -> Option<time::OffsetDateTime> {
        let pedida = self.saida_pedida_em(conta)?;
        let linha = self.linha_da(conta)?;
        let outro_gerente = self.contas.values().filter(|c| c.usuario_id != linha).filter_map(|c| {
            let desde = instante(&c.criada_em)?.max(pedida);
            // Quem já tinha saído não cuidava da loja.
            self.saida_pedida_em(&c.id).is_none_or(|saiu| saiu > desde).then_some(desde)
        });
        Some(outro_gerente.min().unwrap_or(pedida))
    }

    /// 010 (T018; desenho A §8.2): as colunas derivadas de uma linha da `usuario`, pela [`Self::situacao_da_linha`]. Sem
    /// conta, `None`: a linha não é gerente, e o resto fica como a troca escolheu.
    pub fn derivadas_da_linha(&self, usuario_id: &str) -> Option<Derivadas> {
        match self.situacao_da_linha(usuario_id) {
            SituacaoDaLinha::SemConta => None,
            SituacaoDaLinha::Gerente => Some(Derivadas { gerente: true, ativo: Some(true) }),
            SituacaoDaLinha::OperadorPorSaida { .. } => Some(Derivadas { gerente: false, ativo: None }),
            SituacaoDaLinha::SaiuDaLoja => Some(Derivadas { gerente: false, ativo: Some(false) }),
        }
    }

    /// 010 (T018; §8.2, R10b): quantas contas de gerente que ainda entram a linha tem (mais de uma só num ataque ou numa
    /// corrida; a tela avisa). 017: a conta que saiu não conta.
    pub fn contas_ativas_na_linha(&self, usuario_id: &str) -> usize {
        self.contas_que_entram(usuario_id).count()
    }
}

/// 0.9.20: o que foi feito de uma retirada ou de uma junção, para a janela só dizer que deu certo se deu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ResultadoDoPedido {
    Feito,
    /// Os dois gerentes se retiraram ao mesmo tempo, ou a loja ficaria sem gerente: nada mudou.
    Anulado,
    /// Outro gerente decidiu outra coisa sobre a mesma pessoa, e é isso que vale.
    OutraDecisao,
    /// Os cadastros também foram juntados em outro computador, e o que ficou à vista é este.
    OutroCadastro(String),
}

fn instante(texto: &str) -> Option<time::OffsetDateTime> {
    time::OffsetDateTime::parse(texto, &time::format_description::well_known::Rfc3339).ok()
}

/// 017 (T003; desenho v2, S13): o que uma linha da `usuario` é, pelas contas dela.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SituacaoDaLinha {
    /// Nenhuma conta: operador de sempre.
    SemConta,
    /// Alguma conta da linha não saiu.
    Gerente,
    /// Todas saíram, e só por "deixar de ser gerente": operador comum, que um gerente pode desativar (v2.2, A1).
    OperadorPorSaida {
        /// A senha de operador escolhida na saída, enquanto a linha não traz uma (v2.1, N-2).
        senha_inicial: String,
    },
    /// Todas saíram, e alguma por "sair da loja": não entra mais.
    SaiuDaLoja,
}

/// 010 (T018; desenho A §8.2): as colunas `gerente` e `ativo` de uma linha com conta. 017 (v2.2, A1): com o `ativo`
/// `None`, vale o da própria linha (quem deixou de ser gerente é um operador comum).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Derivadas {
    pub gerente: bool,
    pub ativo: Option<bool>,
}

impl EstadoDasContas {
    /// A ponta da corrente de uma conta: o nó de maior posição e, no empate, o de menor resumo. O próximo evento (ou a
    /// próxima criação) dessa conta cita esta ponta (§3.3).
    pub fn ponta(&self, conta: &Resumo) -> Option<(u32, Resumo)> {
        let c = self.contas.get(conta)?;
        c.nos.iter().map(|(r, p)| (*p, *r)).min_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)))
    }
}

impl Conta {
    /// Quem promoveu a pessoa, ou juntou os cadastros dela e a manteve gerente, disse que já conhecia esta saída?
    pub(super) fn conhecia(&self, saida: &Resumo) -> bool {
        self.apos_juncao.contains(saida) || self.apos_saidas.as_ref().is_some_and(|saidas| saidas.contains(saida))
    }

    /// 010 (T007): as mudanças comuns desta conta: os nós da corrente, sem a criação dela mesma (H12). T015 (P2): e sem
    /// os sucessores, que ficam nos lugares reservados.
    pub fn mudancas(&self) -> usize {
        self.nos.len().saturating_sub(1 + self.sucessores.len())
    }

    fn nova(id: Resumo, c: &Criacao) -> Conta {
        Conta {
            id,
            chave: c.chave_nova,
            usuario_id: c.usuario_id.clone(),
            cadastro: c.usuario_id.clone(),
            substitui: c.substitui,
            apos_saidas: c.apos_saidas.clone(),
            senha_caixa_em: c.senha_caixa_em,
            senha_em: c.senha_em,
            apos_juncao: BTreeSet::new(),
            criador: (!c.primeira()).then_some(c.criador),
            resumo_cadeados: c.resumo_cadeados,
            nos: BTreeMap::from([(id, 0)]),
            cadeados: None,
            saidas: BTreeSet::new(),
            sucessores: BTreeSet::new(),
            criada_em: c.criada_em.clone(),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::super::loja::{self, Finalidade, Pacote};
    use super::*;

    const LOJA: &str = loja::testes::LOJA;
    const DATA: &str = loja::testes::DATA;
    const ANA: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000001";
    const BIA: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000002";
    const CAIO: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000003";

    /// T023 (parecer 112, B-2): o item acima do tamanho na origem sai com a frase segura, sem "bytes" nem "registro".
    #[test]
    fn t023_o_item_grande_demais_sem_numeros_na_tela() {
        let e = para_json(&"x".repeat(100), 10).unwrap_err().to_string();
        assert_eq!(e, super::super::formato::TEXTO_ITEM_GRANDE_DEMAIS);
        assert!(!e.contains("bytes") && !e.to_lowercase().contains("registro"), "{e}");
    }

    /// Uma loja de teste: o primeiro gerente (Ana), com a senha e o código.
    #[derive(Clone)]
    struct Loja {
        raiz: LinhaRaiz,
        criacoes: Vec<Criacao>,
        eventos: Vec<Evento>,
    }

    struct Gerente {
        pacote: Pacote,
        conta: Resumo,
    }

    fn cadeados_de(p: &Pacote, senha: &str, codigo: Option<&str>) -> Cadeados {
        let chave = publica_de(&p.par_conta().unwrap());
        let mut v = vec![(Finalidade::Senha, loja::fechar(p, senha, Finalidade::Senha, LOJA, &chave).unwrap())];
        if let Some(c) = codigo {
            v.push((Finalidade::Codigo, loja::fechar(p, c, Finalidade::Codigo, LOJA, &chave).unwrap()));
        }
        Cadeados::novo(v).unwrap()
    }

    fn criar_loja() -> (Loja, Gerente) {
        let p = Pacote::novo().unwrap();
        let cadeados = cadeados_de(&p, "senha da ana", Some("ABCDEFGHJKMNPQRSTVWX"));
        let par_loja = p.par_loja().unwrap();
        let c = Criacao::assinar(
            &par_loja,
            &p.par_conta().unwrap(),
            None,
            LOJA,
            ANA,
            0,
            false,
            NENHUM,
            cadeados.resumo(),
            DATA,
        );
        let id = c.id();
        let raiz = LinhaRaiz::assinar(&par_loja, LOJA, id, p.publica_copias(), DATA);
        let e = Evento::assinar(&p.par_conta().unwrap(), id, (0, id), CorpoEvento::Cadeados(cadeados), DATA);
        (Loja { raiz, criacoes: vec![c], eventos: vec![e] }, Gerente { pacote: p, conta: id })
    }

    impl Loja {
        fn estado(&self) -> EstadoDasContas {
            EstadoDasContas::calcular(&self.raiz, &self.criacoes, &self.eventos)
        }

        /// `quem` cria um gerente novo para `usuario` (com a senha dele) e o primeiro evento da conta nova.
        fn criar_gerente(&mut self, quem: &Gerente, usuario: &str) -> Gerente {
            let ponta = self.estado().ponta(&quem.conta).unwrap();
            self.criar_gerente_na(quem, usuario, ponta)
        }

        fn criar_gerente_na(&mut self, quem: &Gerente, usuario: &str, ponta: (u32, Resumo)) -> Gerente {
            // T015 (RA1; desenho A §5.3): como a origem, entrega `min(2, saldo − 1)` (o saldo de quem cria naquela ponta).
            let vagas = self
                .estado()
                .saldo(&quem.conta, &ponta.1)
                .map_or(VAGAS_PADRAO, |s| VAGAS_PADRAO.min(s.saturating_sub(1)));
            let novo = quem.pacote.para_conta_nova().unwrap();
            let cadeados = cadeados_de(&novo, "senha nova", None);
            let par_quem = quem.pacote.par_conta().unwrap();
            let criador = Criador { par: &par_quem, conta: quem.conta, ponta };
            let c = Criacao::assinar(
                &novo.par_loja().unwrap(),
                &novo.par_conta().unwrap(),
                Some(&criador),
                LOJA,
                usuario,
                vagas,
                false,
                NENHUM,
                cadeados.resumo(),
                DATA,
            );
            let id = c.id();
            let e = Evento::assinar(&novo.par_conta().unwrap(), id, (0, id), CorpoEvento::Cadeados(cadeados), DATA);
            self.criacoes.push(c);
            self.eventos.push(e);
            Gerente { pacote: novo, conta: id }
        }
    }

    /// A criação da loja: a primeira conta vale, com os cadeados da senha e do código, e o cadeado abre com a
    /// linha-raiz.
    #[test]
    fn a_primeira_conta_vale_e_o_cadeado_abre() {
        let (l, ana) = criar_loja();
        assert!(l.raiz.valida());
        let e = l.estado();
        assert_eq!((e.contas.len(), e.descartados, e.esperando), (1, 0, 0));
        let conta = e.conta(&ana.conta).unwrap();
        assert_eq!(conta.usuario_id, ANA);
        assert_eq!(conta.criador, None);
        let (posicao, _, cadeados) = conta.cadeados.clone().unwrap();
        assert_eq!(posicao, 1);
        let senha = cadeados.de(Finalidade::Senha).unwrap();
        let aberto = loja::abrir(senha, "senha da ana", Finalidade::Senha, &l.raiz, &conta.chave).unwrap();
        assert_eq!(publica_de(&aberto.par_conta().unwrap()), conta.chave);
        let codigo = cadeados.de(Finalidade::Codigo).unwrap();
        assert!(loja::abrir(codigo, "abcde fghjk mnpqr stvwx", Finalidade::Codigo, &l.raiz, &conta.chave).is_ok());
        // O id é o resumo do corpo, sem as assinaturas.
        let c = &l.criacoes[0];
        assert_eq!(c.id(), formato::resumo(DominioBeta::ContaCriacao, &c.corpo()));
        let mut sem = c.clone();
        sem.assinatura_loja = [0; 64];
        assert_eq!(sem.id(), c.id());
    }

    /// D3: uma segunda criação sem criador (com a chave da loja, por quem a roubou) não muda nada, nas duas ordens de
    /// chegada; e a de outra loja também não.
    #[test]
    fn a_segunda_criacao_sem_criador_e_descartada_nas_duas_ordens() {
        let (mut l, ana) = criar_loja();
        let antes = l.estado();
        let intruso = ana.pacote.para_conta_nova().unwrap();
        let cad = cadeados_de(&intruso, "x", None);
        let c = Criacao::assinar(
            &intruso.par_loja().unwrap(),
            &intruso.par_conta().unwrap(),
            None,
            LOJA,
            BIA,
            0,
            false,
            NENHUM,
            cad.resumo(),
            DATA,
        );
        let id = c.id();
        let e = Evento::assinar(&intruso.par_conta().unwrap(), id, (0, id), CorpoEvento::Cadeados(cad), DATA);
        l.criacoes.push(c.clone());
        l.eventos.push(e.clone());
        let depois = l.estado();
        assert_eq!(depois.contas, antes.contas);
        assert_eq!(depois.descartados, 1);
        assert_eq!(depois.esperando, 1, "o evento da conta que não vale fica à espera, sem valer");
        l.criacoes.reverse();
        l.eventos.reverse();
        assert_eq!(l.estado().contas, antes.contas);
        // A primeira criação de outra loja, com a linha-raiz desta: descartada.
        let (outra, _) = criar_loja();
        let e = EstadoDasContas::calcular(&l.raiz, &outra.criacoes, &outra.eventos);
        assert!(e.contas.is_empty());
    }

    /// A criação com as três assinaturas vale; sem a do criador, com a de outro corpo, ou com a de outra chave, é
    /// descartada.
    #[test]
    fn a_criacao_com_as_tres_assinaturas_e_as_forjadas() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let e = l.estado();
        assert_eq!((e.contas.len(), e.descartados, e.esperando), (2, 0, 0));
        let conta = e.conta(&bia.conta).unwrap();
        assert_eq!(conta.criador, Some(ana.conta));
        assert_eq!(e.conta(&ana.conta).unwrap().nos.get(&bia.conta), Some(&2), "a criação é o nó 2 da corrente da Ana");
        let boa = l.criacoes[1].clone();
        type Mudanca = fn(&mut Criacao, &Criacao);
        let cenarios: [(&str, Mudanca); 5] = [
            ("sem a do criador", |c, _| c.assinatura_criador = None),
            ("a do criador de outro corpo", |c, outra| c.assinatura_criador = outra.assinatura_criador),
            ("a da loja de outro corpo", |c, outra| c.assinatura_loja = outra.assinatura_loja),
            ("a da chave nova de outro corpo", |c, outra| c.assinatura_nova = outra.assinatura_nova),
            ("o corpo mudado depois", |c, _| c.usuario_id = CAIO.into()),
        ];
        // Outra criação qualquer da Ana, para emprestar as assinaturas.
        let mut l2 = Loja { raiz: l.raiz.clone(), criacoes: l.criacoes.clone(), eventos: l.eventos.clone() };
        let caio = l2.criar_gerente(&ana, CAIO);
        let outra = l2.criacoes.iter().find(|c| c.id() == caio.conta).unwrap().clone();
        for (nome, mudar) in cenarios {
            let mut c = boa.clone();
            mudar(&mut c, &outra);
            let lista = vec![l.criacoes[0].clone(), c];
            let e = EstadoDasContas::calcular(&l.raiz, &lista, &l.eventos);
            assert_eq!(e.contas.len(), 1, "{nome}: a forjada não vale");
        }
        // Assinada pelo criador com a chave de outro gerente (a da Bia), em nome da Ana: descartada.
        let par_bia = bia.pacote.par_conta().unwrap();
        let falso = Criador { par: &par_bia, conta: ana.conta, ponta: (2, bia.conta) };
        let novo = ana.pacote.para_conta_nova().unwrap();
        let cad = cadeados_de(&novo, "s", None);
        let c = Criacao::assinar(
            &novo.par_loja().unwrap(),
            &novo.par_conta().unwrap(),
            Some(&falso),
            LOJA,
            CAIO,
            2,
            false,
            NENHUM,
            cad.resumo(),
            DATA,
        );
        let mut lista = l.criacoes.clone();
        lista.push(c);
        let e = EstadoDasContas::calcular(&l.raiz, &lista, &l.eventos);
        assert_eq!((e.contas.len(), e.descartados), (2, 1));
    }

    /// Duas criações da mesma chave nova, com criadores diferentes, viram duas contas (V9-A3), nas duas ordens.
    #[test]
    fn duas_criacoes_da_mesma_chave_sao_duas_contas() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        // A mesma chave nova (o mesmo pacote), criada pela Ana e pela Bia.
        let novo = ana.pacote.para_conta_nova().unwrap();
        let cad = cadeados_de(&novo, "s", None);
        let mut ids = Vec::new();
        for quem in [&ana, &bia] {
            let ponta = l.estado().ponta(&quem.conta).unwrap();
            let par = quem.pacote.par_conta().unwrap();
            let criador = Criador { par: &par, conta: quem.conta, ponta };
            let c = Criacao::assinar(
                &novo.par_loja().unwrap(),
                &novo.par_conta().unwrap(),
                Some(&criador),
                LOJA,
                CAIO,
                // T015 (RA1): 0 vagas (custo 1), que cabe tanto na Ana quanto na Bia (que tem 2).
                0,
                false,
                NENHUM,
                cad.resumo(),
                DATA,
            );
            let id = c.id();
            l.eventos.push(Evento::assinar(
                &novo.par_conta().unwrap(),
                id,
                (0, id),
                CorpoEvento::Cadeados(cad.clone()),
                DATA,
            ));
            l.criacoes.push(c);
            ids.push(id);
        }
        assert_ne!(ids[0], ids[1]);
        let e = l.estado();
        assert_eq!(e.contas.len(), 4);
        assert_eq!(e.contas_do_usuario(CAIO).count(), 2);
        l.criacoes.reverse();
        l.eventos.reverse();
        assert_eq!(l.estado(), e);
    }

    /// Duas pontas na mesma posição (a bifurcação: o mesmo gerente em dois computadores desligados) convivem: nada é
    /// tirado. A ponta seguinte é a de maior posição e, no empate, a de menor resumo.
    #[test]
    fn a_bifurcacao_nao_tira_nada() {
        let (mut l, ana) = criar_loja();
        let ponta = l.estado().ponta(&ana.conta).unwrap();
        assert_eq!(ponta.0, 1);
        let bia = l.criar_gerente_na(&ana, BIA, ponta);
        let caio = l.criar_gerente_na(&ana, CAIO, ponta);
        let e = l.estado();
        assert_eq!(e.contas.len(), 3, "as duas criações na posição 2 valem");
        let esperada = if bia.conta < caio.conta { bia.conta } else { caio.conta };
        assert_eq!(e.ponta(&ana.conta), Some((2, esperada)));
        // O conjunto de cadeados de uma conta com duas pontas: vale o de maior posição; no empate, o de menor resumo.
        let par = ana.pacote.par_conta().unwrap();
        let a = cadeados_de(&ana.pacote, "nova 1", None);
        let b = cadeados_de(&ana.pacote, "nova 2", None);
        let ea = Evento::assinar(&par, ana.conta, (2, bia.conta), CorpoEvento::Cadeados(a), DATA);
        let eb = Evento::assinar(&par, ana.conta, (2, caio.conta), CorpoEvento::Cadeados(b), DATA);
        let menor = if ea.resumo() < eb.resumo() { ea.resumo() } else { eb.resumo() };
        l.eventos.extend([ea, eb]);
        let e = l.estado();
        assert_eq!(e.conta(&ana.conta).unwrap().cadeados.as_ref().map(|c| (c.0, c.1)), Some((3, menor)));
    }

    /// F2: o primeiro evento da conta tem de ser o conjunto que a criação resumiu; um de posição errada, ou com o
    /// anterior de outra conta, não vale.
    #[test]
    fn o_primeiro_evento_e_a_corrente() {
        let (l, ana) = criar_loja();
        let p = &ana.pacote;
        let par = p.par_conta().unwrap();
        // Outro conjunto na posição 1: descartado (o prometido continua à espera de chegar).
        let outro = cadeados_de(p, "outra senha", None);
        let e1 = Evento::assinar(&par, ana.conta, (0, ana.conta), CorpoEvento::Cadeados(outro.clone()), DATA);
        let e = EstadoDasContas::calcular(&l.raiz, &l.criacoes, &[e1]);
        assert_eq!((e.descartados, e.conta(&ana.conta).unwrap().cadeados.is_none()), (1, true));
        // A posição errada (diz 3, com o anterior na 1): descartado.
        let ponta = l.estado().ponta(&ana.conta).unwrap();
        let mut errado = Evento::assinar(&par, ana.conta, ponta, CorpoEvento::Cadeados(outro.clone()), DATA);
        errado.posicao = 3;
        errado.assinatura = formato::assinar(&par, DominioBeta::ContaEvento, &errado.corpo_assinado());
        let mut eventos = l.eventos.clone();
        eventos.push(errado);
        assert_eq!(EstadoDasContas::calcular(&l.raiz, &l.criacoes, &eventos).descartados, 1);
        // O anterior que não chegou: fica à espera (não vale e não é descartado).
        let solto = Evento::assinar(&par, ana.conta, (5, [9; 32]), CorpoEvento::Cadeados(outro.clone()), DATA);
        let mut eventos = l.eventos.clone();
        eventos.push(solto);
        let e = EstadoDasContas::calcular(&l.raiz, &l.criacoes, &eventos);
        assert_eq!((e.descartados, e.esperando), (0, 1));
        // Assinado por outra chave: descartado.
        let q = Pacote::novo().unwrap();
        let forjado = Evento::assinar(&q.par_conta().unwrap(), ana.conta, ponta, CorpoEvento::Cadeados(outro), DATA);
        let mut eventos = l.eventos.clone();
        eventos.push(forjado);
        assert_eq!(EstadoDasContas::calcular(&l.raiz, &l.criacoes, &eventos).descartados, 1);
    }

    /// O formato: a criação na posição 1 do criador, a chave nova igual à da loja, a primeira com vagas ou com a
    /// assinatura de criador, o `usuario_id` fora da forma: descartadas.
    #[test]
    fn o_formato_da_criacao() {
        let (mut l, ana) = criar_loja();
        let raiz = l.raiz.clone();
        assert!(l.criacoes[0].confere_sem_o_criador(&raiz));
        let bia = l.criar_gerente(&ana, BIA);
        let boa = l.criacoes[1].clone();
        assert!(boa.confere_sem_o_criador(&raiz));
        // Cada caso é reassinado pela loja e pela chave nova certa, para recusar só pelo que ele muda.
        let par_bia = bia.pacote.par_conta().unwrap();
        let reassinar = |c: &mut Criacao, par_nova: &Ed25519KeyPair| {
            let corpo = c.corpo();
            c.assinatura_loja = formato::assinar(&ana.pacote.par_loja().unwrap(), DominioBeta::ContaCriacao, &corpo);
            c.assinatura_nova = formato::assinar(par_nova, DominioBeta::ContaCriacao, &corpo);
        };
        let par_ana = ana.pacote.par_conta().unwrap();
        let mut na_1 = boa.clone();
        na_1.criador_posicao = 1;
        na_1.criador_anterior = ana.conta;
        reassinar(&mut na_1, &par_bia);
        assert!(!na_1.confere_sem_o_criador(&raiz), "posição 1");
        let par_loja = ana.pacote.par_loja().unwrap();
        let mut a_da_loja = boa.clone();
        a_da_loja.chave_nova = raiz.chave_loja;
        reassinar(&mut a_da_loja, &par_loja);
        assert!(!a_da_loja.confere_sem_o_criador(&raiz), "a chave nova é a da loja");
        let mut usuario = boa.clone();
        usuario.usuario_id = "Bia".into();
        reassinar(&mut usuario, &par_bia);
        assert!(!usuario.confere_sem_o_criador(&raiz), "o usuario_id fora da forma de UUID");
        let mut vagas = boa.clone();
        vagas.vagas = 64;
        reassinar(&mut vagas, &par_bia);
        assert!(!vagas.confere_sem_o_criador(&raiz), "64 vagas");
        let mut com_63 = boa.clone();
        com_63.vagas = 63;
        reassinar(&mut com_63, &par_bia);
        assert!(com_63.confere_sem_o_criador(&raiz), "63 vagas é o máximo, e vale");
        let primeira = &l.criacoes[0];
        let mut com_vagas = primeira.clone();
        com_vagas.vagas = 2;
        reassinar(&mut com_vagas, &par_ana);
        assert!(!com_vagas.confere_sem_o_criador(&raiz), "a primeira grava vagas = 0 (F9)");
        let mut com_sucessor = primeira.clone();
        com_sucessor.sucessor = true;
        reassinar(&mut com_sucessor, &par_ana);
        assert!(!com_sucessor.confere_sem_o_criador(&raiz));
        let mut reassinada = primeira.clone();
        reassinar(&mut reassinada, &par_ana);
        assert!(reassinada.confere_sem_o_criador(&raiz), "a reassinatura sozinha não muda nada");
        let mut com_criador = primeira.clone();
        com_criador.assinatura_criador = Some([1; 64]);
        assert!(!com_criador.confere_sem_o_criador(&raiz));
    }

    /// Uma cópia da mesma criação (ou do mesmo evento), com o mesmo corpo e uma assinatura estragada, chegando antes,
    /// não toma o lugar da boa: a Bia continua valendo, nas duas ordens. Sem isso, quem visse uma criação válida
    /// poderia derrubá-la mandando antes uma cópia com a assinatura do criador trocada.
    #[test]
    fn a_copia_estragada_antes_nao_derruba_a_boa() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let mut criacao = l.criacoes[1].clone();
        criacao.assinatura_criador = Some([1; 64]);
        assert_eq!(criacao.id(), bia.conta, "o mesmo corpo, o mesmo id");
        assert!(criacao.confere_sem_o_criador(&l.raiz), "a da loja e a da chave nova continuam boas");
        let mut evento = l.eventos[1].clone();
        evento.assinatura[0] ^= 1;
        assert_eq!(evento.resumo(), l.eventos[1].resumo());
        for antes in [true, false] {
            let mut cs = l.criacoes.clone();
            let mut es = l.eventos.clone();
            if antes {
                cs.insert(1, criacao.clone());
                es.insert(1, evento.clone());
            } else {
                cs.push(criacao.clone());
                es.push(evento.clone());
            }
            let e = EstadoDasContas::calcular(&l.raiz, &cs, &es);
            let conta = e.conta(&bia.conta).expect("a Bia continua valendo");
            assert!(conta.cadeados.is_some(), "o primeiro evento da Bia continua valendo");
            assert_eq!(e.descartados, 2, "as duas cópias estragadas são descartadas");
        }
    }

    /// Uma criação com a posição errada na corrente do criador (diz 5, com o anterior na 1) é descartada.
    #[test]
    fn a_criacao_com_a_posicao_errada() {
        let (mut l, ana) = criar_loja();
        let ponta = l.estado().ponta(&ana.conta).unwrap();
        assert_eq!(ponta.0, 1);
        let novo = ana.pacote.para_conta_nova().unwrap();
        let cad = cadeados_de(&novo, "s", None);
        let par = ana.pacote.par_conta().unwrap();
        let criador = Criador { par: &par, conta: ana.conta, ponta: (4, ponta.1) };
        let c = Criacao::assinar(
            &novo.par_loja().unwrap(),
            &novo.par_conta().unwrap(),
            Some(&criador),
            LOJA,
            BIA,
            VAGAS_PADRAO,
            false,
            NENHUM,
            cad.resumo(),
            DATA,
        );
        assert_eq!(c.criador_posicao, 5);
        l.criacoes.push(c);
        let e = l.estado();
        assert_eq!((e.contas.len(), e.descartados), (1, 1));
    }

    /// O mesmo conjunto em qualquer ordem dá o mesmo estado (todas as ordens das 3 criações com todas as dos 3
    /// eventos).
    #[test]
    fn o_estado_nao_depende_da_ordem() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let _caio = l.criar_gerente(&bia, CAIO);
        let esperado = l.estado();
        assert_eq!(esperado.contas.len(), 3);
        // As 3 criações e os 3 eventos: todas as ordens das criações com os eventos ao contrário, e vice-versa.
        let mut ordens = Vec::new();
        permutacoes(&mut (0..3).collect::<Vec<_>>(), 0, &mut ordens);
        for o in &ordens {
            for p in &ordens {
                let cs: Vec<Criacao> = o.iter().map(|&i| l.criacoes[i].clone()).collect();
                let es: Vec<Evento> = p.iter().map(|&i| l.eventos[i].clone()).collect();
                assert_eq!(EstadoDasContas::calcular(&l.raiz, &cs, &es), esperado);
            }
        }
    }

    fn permutacoes(v: &mut Vec<usize>, k: usize, saida: &mut Vec<Vec<usize>>) {
        if k == v.len() {
            saida.push(v.clone());
            return;
        }
        for i in k..v.len() {
            v.swap(k, i);
            permutacoes(v, k + 1, saida);
            v.swap(k, i);
        }
    }

    /// Uma corrente longa, chegando de trás para a frente, é calculada pela fila sem varredura repetida.
    #[test]
    fn a_corrente_longa_de_tras_para_a_frente() {
        let (mut l, ana) = criar_loja();
        let par = ana.pacote.par_conta().unwrap();
        let cad = cadeados_de(&ana.pacote, "s", None);
        let mut ponta = l.estado().ponta(&ana.conta).unwrap();
        for _ in 0..2000 {
            let e = Evento::assinar(&par, ana.conta, ponta, CorpoEvento::Cadeados(cad.clone()), DATA);
            ponta = (e.posicao, e.resumo());
            l.eventos.push(e);
        }
        l.eventos.reverse();
        let e = l.estado();
        assert_eq!(e.ponta(&ana.conta), Some(ponta));
        assert_eq!((e.descartados, e.esperando), (0, 0));
    }

    /// Os tamanhos máximos (doc 23 §4.2 v15): a maior criação e o maior conjunto de cadeados cabem com folga; acima do
    /// máximo, o item é recusado na origem e descartado na chegada.
    #[test]
    fn os_tamanhos_maximos() {
        assert_eq!(MUDANCAS_RESERVADAS, 2 * SAIDAS_POR_TIPO + SUCESSORES_MAXIMOS);
        let (mut l, ana) = criar_loja();
        let _bia = l.criar_gerente(&ana, BIA);
        let criacao = l.criacoes[1].para_json().unwrap();
        let primeira = l.criacoes[0].para_json().unwrap();
        let evento = l.eventos[0].para_json().unwrap();
        // Os campos têm tamanho fixo (UUID, hexadecimal); só a data varia, e uma data RFC 3339 tem no máximo uns 35
        // caracteres. A folga é grande (o JSON fica abaixo de dois terços do máximo).
        assert!(criacao.len() < tamanho::CRIACAO * 2 / 3, "criação: {} bytes", criacao.len());
        assert!(primeira.len() < criacao.len());
        assert!(evento.len() < tamanho::CADEADOS * 2 / 3, "cadeados (senha e código): {} bytes", evento.len());
        assert_eq!(Criacao::de_json(&criacao).as_ref(), Some(&l.criacoes[1]));
        assert_eq!(Evento::de_json(&evento).as_ref(), Some(&l.eventos[0]));
        // Acima do máximo (espaços a mais no JSON): descartado na chegada.
        let inflado = format!("{}{}", " ".repeat(tamanho::CRIACAO), criacao);
        assert_eq!(Criacao::de_json(&inflado), None);
        let inflado = format!("{}{}", " ".repeat(tamanho::CADEADOS), evento);
        assert_eq!(Evento::de_json(&inflado), None);
        // Na origem: uma data enorme não sai.
        let mut grande = l.eventos[0].clone();
        grande.assinado_em = "x".repeat(tamanho::CADEADOS);
        assert!(grande.para_json().is_err());
        // Um tipo de evento que este programa não conhece é descartado na leitura.
        let desconhecido = evento.replace("\"cadeados\":", "\"sair\":");
        assert_eq!(Evento::de_json(&desconhecido), None);
    }

    // -----------------------------------------------------------------------
    // 010 (T007, P1): os tetos das contas (doc 23 §4.2 v15).
    // -----------------------------------------------------------------------

    impl Loja {
        /// `quem` grava mais um conjunto de cadeados (`cad`, reaproveitado: o fechamento com a senha é lento) na ponta.
        fn mudar(&mut self, quem: &Gerente, cad: &Cadeados) -> Evento {
            let ponta = self.estado().ponta(&quem.conta).unwrap();
            let e = Evento::assinar(
                &quem.pacote.par_conta().unwrap(),
                quem.conta,
                ponta,
                CorpoEvento::Cadeados(cad.clone()),
                DATA,
            );
            self.eventos.push(e.clone());
            e
        }

        /// `quem` cria uma conta (só a criação, com os cadeados prometidos por `cad`), na ponta dele.
        fn criar_conta(&mut self, quem: &Gerente, usuario: &str, cad: &Cadeados) -> Gerente {
            self.criar_conta_com(quem, usuario, cad, VAGAS_PADRAO, false)
        }

        /// T015 (RA1): a criação com as vagas e o "sucessor" escolhidos.
        fn criar_conta_com(
            &mut self,
            quem: &Gerente,
            usuario: &str,
            cad: &Cadeados,
            vagas: u32,
            sucessor: bool,
        ) -> Gerente {
            let ponta = self.estado().ponta(&quem.conta).unwrap();
            let novo = quem.pacote.para_conta_nova().unwrap();
            let par_quem = quem.pacote.par_conta().unwrap();
            let criador = Criador { par: &par_quem, conta: quem.conta, ponta };
            let c = Criacao::assinar(
                &novo.par_loja().unwrap(),
                &novo.par_conta().unwrap(),
                Some(&criador),
                LOJA,
                usuario,
                vagas,
                sucessor,
                NENHUM,
                cad.resumo(),
                DATA,
            );
            let id = c.id();
            self.criacoes.push(c);
            // A posição 1 de toda corrente é o primeiro conjunto de cadeados (F2): sem ele, a conta não cria outras.
            let e = Evento::assinar(&novo.par_conta().unwrap(), id, (0, id), CorpoEvento::Cadeados(cad.clone()), DATA);
            self.eventos.push(e);
            Gerente { pacote: novo, conta: id }
        }
    }

    /// T007 P1 e H12: a conta faz no máximo 20 mudanças comuns (a criação dela não conta); o 21º nó **novo** é recusado
    /// por teto e não acorda ninguém; os 20 guardados ficam; um guardado acima do teto (de antes) nunca sai.
    #[test]
    fn t007_vinte_mudancas_por_conta() {
        let (mut l, ana) = criar_loja();
        let cad = cadeados_de(&ana.pacote, "senha da ana", None);
        assert_eq!(l.estado().mudancas_restantes(&ana.conta), Some(19), "a criação não conta; o 1º evento conta");
        for _ in 0..19 {
            l.mudar(&ana, &cad);
        }
        let (gc, ge) = (l.criacoes.clone(), l.eventos.clone());
        assert_eq!(l.estado().mudancas_restantes(&ana.conta), Some(0));
        let novo = l.mudar(&ana, &cad);
        let depois = l.mudar(&ana, &cad); // depende do 21º: nunca vale
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &gc, &ge, &[], &[novo.clone(), depois.clone()]);
        assert_eq!(e.contas[&ana.conta].mudancas(), 20, "o 21º é recusado");
        assert_eq!(e.recusados_teto, vec![novo.resumo()]);
        assert!(!e.contas[&ana.conta].nos.contains_key(&depois.resumo()), "o que depende do recusado não vale");
        // Guardados (de antes do teto): as 22 mudanças ficam.
        let todos = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[], &[]);
        assert_eq!(todos.contas[&ana.conta].mudancas(), 22, "o guardado nunca sai");
        assert!(todos.recusados_teto.is_empty());
    }

    /// T007 P1: tudo novo (um computador que entra na loja: nada guardado) e abaixo dos tetos dá o mesmo estado do
    /// cálculo sem tetos (a primeira conta também ganha a cota dela).
    #[test]
    fn t007_tudo_novo_abaixo_do_teto_e_como_sem_tetos() {
        let (mut l, ana) = criar_loja();
        let cad = cadeados_de(&ana.pacote, "senha da ana", None);
        l.mudar(&ana, &cad);
        let bia = l.criar_conta(&ana, BIA, &cad);
        l.mudar(&bia, &cad);
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &[], &[], &l.criacoes, &l.eventos);
        assert_eq!(e.contas, l.estado().contas);
        assert!(e.recusados_teto.is_empty());
        assert_eq!(e.mudancas_restantes(&ana.conta), Some(17), "1º evento, uma mudança e a criação da Bia");
    }

    /// T007 P1: a loja tem no máximo 80 contas; a 81ª criação **nova** é recusada; antes do teto, o resultado é o mesmo
    /// do cálculo sem tetos (em qualquer divisão entre guardado e novo).
    ///
    /// T015 (RA1; doc 23 §3: "o teto de 80 contas conta as criações sucessor"): com o orçamento, as 63 vagas da primeira
    /// dão no máximo 64 contas comuns; as 80 só se alcançam com sucessores. A Ana cria 19 com 2 vagas (gasta 57); cada
    /// uma cria 2 com 0 vagas (38) e 1 sucessor com 0 (19); 3 delas, um segundo sucessor. 1 + 19 + 38 + 19 + 3 = 80.
    #[test]
    fn t007_oitenta_contas_na_loja() {
        let (mut l, ana) = criar_loja();
        let cad = cadeados_de(&ana.pacote, "senha", None);
        let mut criadores = vec![];
        for i in 0..19 {
            criadores.push(l.criar_conta(&ana, &format!("0193a1b2-c3d4-7e5f-8a9b-1000000000{i:02}"), &cad));
        }
        let mut n = 1 + 19;
        for (k, g) in criadores.iter().enumerate() {
            for (j, sucessor) in [false, false, true].into_iter().chain((k < 3).then_some(true)).enumerate() {
                l.criar_conta_com(g, &format!("0193a1b2-c3d4-7e5f-8a9b-2{:05}{j:06}", n), &cad, 0, sucessor);
                n += 1;
            }
        }
        assert_eq!(n, CONTAS_MAXIMAS);
        assert_eq!(l.estado().contas.len(), CONTAS_MAXIMAS);
        let (gc, ge) = (l.criacoes.clone(), l.eventos.clone());
        // Antes do teto: dividir em guardado e novo não muda nada.
        let metade = gc.len() / 2;
        let dividido = EstadoDasContas::calcular_com_novos(&l.raiz, &gc[..metade], &ge, &gc[metade..], &[]);
        assert_eq!(dividido.contas, l.estado().contas);
        assert!(dividido.recusados_teto.is_empty());
        // A 81ª, nova, é recusada pelo teto da loja (um sucessor com 0 vagas de criadores[18], que ainda tem saldo, cota
        // de mudanças e lugar de sucessor).
        let extra = l.criar_conta_com(&criadores[18], "0193a1b2-c3d4-7e5f-8a9b-999999999999", &cad, 0, true);
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &gc, &ge, &[l.criacoes.last().unwrap().clone()], &[]);
        assert_eq!(e.contas.len(), CONTAS_MAXIMAS, "a 81ª é recusada");
        assert_eq!(e.recusados_teto, vec![extra.conta]);
    }

    /// 010 (T022, P3; V8-M1, doc 23 §4.2, emenda do 87 M-2): o lado das contas do pior caso **válido** dentro dos tetos,
    /// com os tipos novos. A loja do `t007_oitenta_contas_na_loja` (com `criadores` no lugar dos 19: 80 contas com 19,
    /// das quais 22 sucessores), cada conta com as 20 mudanças (as criações que ela fez contam) completadas por
    /// cadeados, e as 3 saídas de cada tipo, com o máximo de vistas e a senha de operador. Confere que tudo vale e
    /// devolve (itens, bytes do JSON, tempo do cálculo).
    fn pior_caso_das_contas(criadores: usize) -> (usize, usize, usize, usize, std::time::Duration) {
        let (mut l, ana) = criar_loja();
        let cad = cadeados_de(&ana.pacote, "senha", None);
        let mut todos = vec![];
        let mut criados = vec![];
        for i in 0..criadores {
            criados.push(l.criar_conta(&ana, &format!("0193a1b2-c3d4-7e5f-8a9b-1000000000{i:02}"), &cad));
        }
        let mut n = 1 + criadores;
        for (k, g) in criados.iter().enumerate() {
            for (j, sucessor) in [false, false, true].into_iter().chain((k < 3).then_some(true)).enumerate() {
                todos.push(l.criar_conta_com(
                    g,
                    &format!("0193a1b2-c3d4-7e5f-8a9b-2{:05}{j:06}", n),
                    &cad,
                    0,
                    sucessor,
                ));
                n += 1;
            }
        }
        todos.push(ana);
        todos.extend(criados);
        let base = l.estado();
        assert_eq!(base.contas.len(), n);
        // As mudanças que faltam a cada conta, por cadeados, encadeadas à mão (o `mudar` recalcula o estado a cada uma).
        for g in &todos {
            let mut ponta = base.ponta(&g.conta).unwrap();
            for _ in 0..base.mudancas_restantes(&g.conta).unwrap() {
                let e = evento(g, ponta, CorpoEvento::Cadeados(cad.clone()));
                ponta = (e.posicao, e.resumo());
                l.eventos.push(e);
            }
        }
        // As 3 saídas de cada tipo (a data muda o resumo), com as 80 vistas e a senha de operador.
        let senha = senha_de_operador();
        let vs = vistas(VISTAS_MAXIMAS);
        let cheio = l.estado();
        for g in &todos {
            let ponta = cheio.ponta(&g.conta).unwrap();
            for k in 0..SAIDAS_POR_TIPO {
                let quando = format!("2026-11-28T12:0{k}:00-03:00");
                let d = DeixarDeSerGerente { outras: vec![], vistas: vs.clone(), senha_operador: senha.clone() };
                l.eventos.push(evento_em(g, ponta, CorpoEvento::DeixarDeSerGerente(d), &quando));
                let s = SairDaLoja { outras: vec![], vistas: vs.clone() };
                l.eventos.push(evento_em(g, ponta, CorpoEvento::SairDaLoja(s), &quando));
            }
        }
        let t = std::time::Instant::now();
        let e = l.estado();
        let tempo = t.elapsed();
        assert_eq!(e.contas.len(), n);
        assert_eq!(e.descartados, 0, "tudo confere");
        for g in &todos {
            assert_eq!(e.mudancas_restantes(&g.conta), Some(0), "as 20 mudanças");
            assert_eq!(e.contas[&g.conta].saidas.len(), 2 * SAIDAS_POR_TIPO, "as 3 saídas de cada tipo");
        }
        let saidas: usize = l.eventos.iter().filter(|x| x.corpo.saida()).map(|x| x.para_json().unwrap().len()).sum();
        let bytes = l.criacoes.iter().map(|c| c.para_json().unwrap().len()).sum::<usize>()
            + l.eventos.iter().map(|x| x.para_json().unwrap().len()).sum::<usize>();
        (n, l.criacoes.len() + l.eventos.len(), bytes, saidas, tempo)
    }

    /// A conta do pior caso (as duas da emenda do 87, M-2): o lado das contas medido, mais o lado do registro pelo
    /// máximo de cada constante (as 2.048 aprovações, uma retirada de 32 chaves para cada chave, e um `livres` por conta),
    /// cabe nos limites de uma entrada; e a soma de todos os máximos por constante também.
    fn conferir_pior_caso(contas: usize, itens: usize, bytes: usize, saidas: usize) {
        use super::super::ingresso::{ITENS_MAXIMOS, LIMITE_DA_ENTRADA};
        use super::super::registro_plano::APROVACOES_MAXIMAS;
        // O piso: as saídas estão cheias (cada vista são 32 caracteres de hexadecimal no JSON).
        let piso = contas * 2 * SAIDAS_POR_TIPO * VISTAS_MAXIMAS * 32;
        assert!(saidas >= piso, "as saídas com {saidas} bytes, abaixo do piso de {piso}");
        let retirada = tamanho::RETIRADA_BASE + tamanho::RETIRADA_CHAVES_MAXIMAS * tamanho::RETIRADA_POR_CHAVE;
        let registro = APROVACOES_MAXIMAS * (tamanho::APROVACAO + retirada) + contas * tamanho::LIVRES;
        let itens_registro = 2 * APROVACOES_MAXIMAS + contas;
        eprintln!(
            "PIOR CASO (T022): contas {contas}; itens {itens} + {itens_registro} do registro; bytes {bytes} ({:.1} MiB) + \
             {registro} do registro pelo máximo ({:.1} MiB); limite {LIMITE_DA_ENTRADA}",
            bytes as f64 / 1_048_576.0,
            (bytes + registro) as f64 / 1_048_576.0
        );
        assert!(bytes + registro <= LIMITE_DA_ENTRADA, "{} bytes", bytes + registro);
        assert!(itens + itens_registro <= ITENS_MAXIMOS, "{} itens", itens + itens_registro);
        let evento_comum = tamanho::CADEADOS.max(tamanho::PASSAR_VAGAS).max(tamanho::ACEITAR_VAGAS);
        let maximos = CONTAS_MAXIMAS
            * (tamanho::CRIACAO + MUDANCAS_COMUNS * evento_comum + 2 * SAIDAS_POR_TIPO * tamanho::SAIDA)
            + APROVACOES_MAXIMAS * (tamanho::APROVACAO + retirada)
            + CONTAS_MAXIMAS * tamanho::LIVRES;
        eprintln!("SOMA DOS MÁXIMOS POR CONSTANTE: {maximos} bytes ({:.1} MiB)", maximos as f64 / 1_048_576.0);
        assert!(maximos <= LIMITE_DA_ENTRADA, "{maximos} bytes");
    }

    /// A variante reduzida (B-3 da emenda do 87): a mesma montagem com 2 criadores (11 contas), na lib.
    #[test]
    fn t022_o_pior_caso_pequeno() {
        let (contas, itens, bytes, saidas, _) = pior_caso_das_contas(2);
        assert_eq!(contas, 11);
        conferir_pior_caso(contas, itens, bytes, saidas);
    }

    /// T023 (§2, B-1 do parecer 98): o pior caso pela soma, sem `#[ignore]` e em segundos. Mede **um** item real de cada
    /// tipo, no maior formato (a criação comum, a do sucessor, os cadeados, as saídas com as 80 vistas), e soma: 80
    /// contas vezes (a criação maior, as 20 mudanças comuns e as 3 saídas de cada tipo), mais o registro pelo máximo de
    /// cada constante. A soma passa do medido de verdade (cada conta conta as 20 mudanças além das criações que fez),
    /// e tem de caber no limite da entrada. Os tamanhos medidos ficam fixos aqui: um tipo que cresce, nem que seja 1
    /// byte, reprova, e o teto é revisto junto.
    #[test]
    fn t023_o_pior_caso_pela_soma() {
        use super::super::ingresso::LIMITE_DA_ENTRADA;
        use super::super::registro_plano::APROVACOES_MAXIMAS;
        let (mut l, ana) = criar_loja();
        let cad = cadeados_de(&ana.pacote, "senha", None);
        let comum = l.criar_conta_com(&ana, "0193a1b2-c3d4-7e5f-8a9b-200001000000", &cad, 0, false);
        l.criar_conta_com(&ana, "0193a1b2-c3d4-7e5f-8a9b-200002000001", &cad, 0, true);
        let json = |c: &Criacao| c.para_json().unwrap().len();
        let (criacao, sucessor) = (json(&l.criacoes[l.criacoes.len() - 2]), json(&l.criacoes[l.criacoes.len() - 1]));
        let ponta = l.estado().ponta(&comum.conta).unwrap();
        let cadeados = evento(&comum, ponta, CorpoEvento::Cadeados(cad.clone())).para_json().unwrap().len();
        let (vs, senha) = (vistas(VISTAS_MAXIMAS), senha_de_operador());
        let quando = "2026-11-28T12:00:00-03:00";
        let deixar = DeixarDeSerGerente { outras: vec![], vistas: vs.clone(), senha_operador: senha };
        let deixar =
            evento_em(&comum, ponta, CorpoEvento::DeixarDeSerGerente(deixar), quando).para_json().unwrap().len();
        let sair = SairDaLoja { outras: vec![], vistas: vs };
        let sair = evento_em(&comum, ponta, CorpoEvento::SairDaLoja(sair), quando).para_json().unwrap().len();
        let medidos =
            [("criação", criacao), ("sucessor", sucessor), ("cadeados", cadeados), ("deixar", deixar), ("sair", sair)];
        eprintln!("T023 B-1, OS TAMANHOS MEDIDOS: {medidos:?}");
        assert_eq!(medidos, TAMANHOS_MEDIDOS, "um tipo mudou de tamanho: reveja o pior caso e o teto");
        let retirada = tamanho::RETIRADA_BASE + tamanho::RETIRADA_CHAVES_MAXIMAS * tamanho::RETIRADA_POR_CHAVE;
        let soma = CONTAS_MAXIMAS
            * (criacao.max(sucessor)
                + MUDANCAS_COMUNS * cadeados
                + SAIDAS_POR_TIPO * (deixar + sair)
                + tamanho::LIVRES)
            + APROVACOES_MAXIMAS * (tamanho::APROVACAO + retirada);
        eprintln!("T023 B-1, A SOMA: {soma} bytes; limite {LIMITE_DA_ENTRADA}");
        assert!(soma <= LIMITE_DA_ENTRADA, "o pior caso pela soma ({soma} bytes) passa do limite da entrada");
    }

    /// Os tamanhos de um item de cada tipo, medidos pelo `t023_o_pior_caso_pela_soma` (bytes do JSON).
    const TAMANHOS_MEDIDOS: [(&str, usize); 5] =
        [("criação", 1036), ("sucessor", 1035), ("cadeados", 692), ("deixar", 3314), ("sair", 3189)];

    /// O pior caso medido (`--ignored`, à parte): as 80 contas.
    #[test]
    #[ignore]
    fn t022_o_pior_caso_com_os_tipos_novos() {
        let (contas, itens, bytes, saidas, tempo) = pior_caso_das_contas(19);
        assert_eq!(contas, CONTAS_MAXIMAS);
        eprintln!("CONTAS: {itens} itens, {bytes} bytes, saídas {saidas} bytes; calcular {tempo:?}");
        conferir_pior_caso(contas, itens, bytes, saidas);
    }

    // -----------------------------------------------------------------------
    // 010 (T008, revisão 24, A2): as variantes de assinatura de um mesmo corpo.
    // -----------------------------------------------------------------------

    /// `n` cópias de `e` com a assinatura trocada (todas diferentes entre si e da verdadeira).
    fn variantes_de_evento(e: &Evento, n: u32) -> Vec<Evento> {
        (0..n)
            .map(|i| {
                let mut v = e.clone();
                v.assinatura[..4].copy_from_slice(&i.to_le_bytes());
                v.assinatura[63] ^= 0x80;
                v
            })
            .collect()
    }

    /// Um caixa aprovado manda 20 mil cópias de um evento real com a assinatura trocada: o cálculo continua barato (a
    /// deduplicação era quadrática: dezenas de segundos), e a verdadeira, que veio entre as primeiras, vale.
    #[test]
    fn r24_vinte_mil_variantes_de_um_evento_custam_pouco() {
        let (mut l, ana) = criar_loja();
        let cad = cadeados_de(&ana.pacote, "outra", None);
        let bom = l.mudar(&ana, &cad);
        l.eventos.pop();
        let mut novos = variantes_de_evento(&bom, 20_000);
        novos.insert(1, bom.clone());
        let t = std::time::Instant::now();
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[], &novos);
        let gasto = t.elapsed();
        assert!(e.conta(&ana.conta).unwrap().nos.contains_key(&bom.resumo()), "a verdadeira vale");
        assert!(gasto < std::time::Duration::from_secs(5), "{gasto:?}");
        // As 3 cópias falsas conferidas (as 4 candidatas, menos a verdadeira) vão para a memória; as outras nem foram
        // conferidas.
        assert_eq!(e.eventos_recusados.len(), 3);
        assert!(!e.eventos_recusados.contains(&(bom.resumo(), bom.assinatura)));
        assert_eq!(e.eventos_excedentes.len(), 20_000 - 3);
    }

    /// Com mais de `CANDIDATOS_MAXIMOS` cópias falsas antes da verdadeira, ela fica fora **deste** cálculo, sem ir
    /// para a memória de recusas (um caixa honesto a manda sozinha); a guardada é sempre candidata.
    #[test]
    fn r24_a_verdadeira_depois_do_limite() {
        let (mut l, ana) = criar_loja();
        let cad = cadeados_de(&ana.pacote, "outra", None);
        let bom = l.mudar(&ana, &cad);
        l.eventos.pop();
        let mut novos = variantes_de_evento(&bom, CANDIDATOS_MAXIMOS as u32);
        novos.push(bom.clone());
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[], &novos);
        assert!(!e.conta(&ana.conta).unwrap().nos.contains_key(&bom.resumo()));
        assert!(e.eventos_excedentes.contains(&(bom.resumo(), bom.assinatura)));
        assert!(!e.eventos_recusados.contains(&(bom.resumo(), bom.assinatura)));
        assert_eq!(e.eventos_recusados.len(), CANDIDATOS_MAXIMOS);
        // Sozinha (de um caixa honesto), ela vale.
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[], std::slice::from_ref(&bom));
        assert!(e.conta(&ana.conta).unwrap().nos.contains_key(&bom.resumo()));
        // Guardada, ela vale mesmo com as cópias falsas chegando.
        let mut guardados = l.eventos.clone();
        guardados.push(bom.clone());
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &guardados, &[], &novos);
        assert!(e.conta(&ana.conta).unwrap().nos.contains_key(&bom.resumo()));
    }

    /// As cópias de uma criação com a assinatura do criador trocada: baratas, e as conferidas vão para a memória.
    #[test]
    fn r24_variantes_de_uma_criacao() {
        let (mut l, ana) = criar_loja();
        let cad = cadeados_de(&ana.pacote, "outra", None);
        let bia = l.criar_conta(&ana, BIA, &cad);
        let boa = l.criacoes.pop().unwrap();
        assert_eq!(boa.id(), bia.conta);
        let mut novas: Vec<Criacao> = (0..2_000u32)
            .map(|i| {
                let mut c = boa.clone();
                let mut a = c.assinatura_criador.unwrap();
                a[..4].copy_from_slice(&i.to_le_bytes());
                a[63] ^= 0x80;
                c.assinatura_criador = Some(a);
                c
            })
            .collect();
        novas.insert(1, boa.clone());
        let t = std::time::Instant::now();
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &novas, &[]);
        assert!(t.elapsed() < std::time::Duration::from_secs(5));
        assert!(e.conta(&bia.conta).is_some(), "a verdadeira vale");
        assert_eq!(e.criacoes_recusadas.len(), 3);
        assert!(!e.criacoes_recusadas.contains(&(boa.id(), boa.assinaturas())));
        assert_eq!(e.criacoes_excedentes.len(), 2_000 - 3);
        // Só a verdadeira é guardada.
        let mut cs = l.criacoes.clone();
        cs.extend(novas.iter().cloned());
        let (boas, _) = e.copias_que_valem(&l.raiz, &cs, &l.eventos);
        assert_eq!(boas.iter().filter(|c| c.id() == bia.conta).count(), 1);
        assert_eq!(boas.iter().find(|c| c.id() == bia.conta).unwrap().assinatura_criador, boa.assinatura_criador);
    }

    // 010 (T014; desenho A §3, DA1(c)): a resposta conhecida da B. A loja, as duas criações (a primeira e a da Bia,
    // com `vagas = 2`) e os dois eventos `cadeados` foram feitos pelo código da B (02/12/2026, antes da T014), e o JSON
    // e os resumos ficam fixos aqui: a A tem de lê-los iguais, byte a byte.
    const B_RAIZ: &str = r#"{"versao":1,"chaveLoja":"76e5f4f49764b9f056a3685d30562e571994aacee6c531c4ba1dc165a444d0ea","lojaId":"0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","contaPrimeira":"df95ca68baa96c2ffcfe99e629e2285cbf4dbe5797d95f09102043aab3a670ad","publicaCopias":"f5349e54ef43737b9eff556dfbd5cf0d0e574163066aa355519d703833895d5e","criadaEm":"2026-11-28T12:00:00-03:00","assinatura":"0105fb49b02813cc6a65bc50d09229049673baf67a54e8ddd9e49d3d3b798fadbdf34112effe419951212f1f484a1743f97676375b6895c84758928f6d165506"}"#;
    const B_CRIACOES: [(&str, &str); 2] = [
        (
            r#"{"lojaId":"0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","chaveNova":"23184be952ba5bcf5f3f9b89e95ca3b10748679a3725107abd0ac549a5e7afab","criador":"0000000000000000000000000000000000000000000000000000000000000000","criadorPosicao":0,"criadorAnterior":"0000000000000000000000000000000000000000000000000000000000000000","usuarioId":"0193a1b2-c3d4-7e5f-8a9b-000000000001","vagas":0,"sucessor":false,"substitui":"0000000000000000000000000000000000000000000000000000000000000000","resumoCadeados":"be2642ff096d8753b3e79b55dc196bc2b935797bdd5f2ec4f221ca9e0d39cd52","criadaEm":"2026-11-28T12:00:00-03:00","assinaturaLoja":"9115a498d614c34189e97461b7434bba4a47f4efafb34bb699425fa463717827fa0cfbfbb0a9eab7d206b64a4c321d7ca0ddcddf86dea66287496924ce68d10d","assinaturaNova":"8e384b7c6bc7aba464d839988c832648cfe6484122483c95122180337f8eb4ca7830e7305812a1036d3241db783901c6b4360f35f7be3a12a53caa261c000a06"}"#,
            "df95ca68baa96c2ffcfe99e629e2285cbf4dbe5797d95f09102043aab3a670ad",
        ),
        (
            r#"{"lojaId":"0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","chaveNova":"e7d83552b87747e214d1f3be436cac9e430dcff0157047fd1c469cfc3a91c0d9","criador":"df95ca68baa96c2ffcfe99e629e2285cbf4dbe5797d95f09102043aab3a670ad","criadorPosicao":2,"criadorAnterior":"19e871a1b14748fe0e469944fda07ea9e362641c7a346a8dd7b40cb8f051d9dc","usuarioId":"0193a1b2-c3d4-7e5f-8a9b-000000000002","vagas":2,"sucessor":false,"substitui":"0000000000000000000000000000000000000000000000000000000000000000","resumoCadeados":"738a09ec2a4bc781906c52796738544d51aeb856e14684fa5f57b55e704bcf5d","criadaEm":"2026-11-28T12:00:00-03:00","assinaturaLoja":"0d0d5f7bca740a615c514acf0ec10beb2a3dccc17a97ea90cd6c799f69d23e5f6ba612039db594cb127999987a99f5d230ad7358c6199b08c0c234b69dd8dc0a","assinaturaCriador":"6283ae4c4325998efd1bbecbb14336ebb4cf4f620ef347ea65c9e3326dca7b08fa35a7a485b5e0f4f0a5698a086fe3ca05e8a753646b211a58b9d9f7018b7304","assinaturaNova":"b326d6225ce21a8d4b84cac07ef92ba6164a5a72a3d5d3f430a3aa38ce0241921cae1b6daf5779f1ddf556e5842d4d0915aa8ae685f9a1c73a4d33346478cc0a"}"#,
            "1f4106f4c3f8066b481999b15de044090a5c6ce4481819277d33fb9aae8e558b",
        ),
    ];
    const B_EVENTOS: [(&str, &str); 2] = [
        (
            r#"{"conta":"df95ca68baa96c2ffcfe99e629e2285cbf4dbe5797d95f09102043aab3a670ad","posicao":1,"anterior":"df95ca68baa96c2ffcfe99e629e2285cbf4dbe5797d95f09102043aab3a670ad","corpo":{"cadeados":[{"finalidade":"codigo","cadeado":"0137bf6222f5217d18607daa5c576c66c2342178f3095cb60ec0bba939c788fd2b6795e1db00e659122d0169386117b12c923c98107a00b1dd1d8c1b638392d39ca95fcc4aebd54b9cc2ac8f082b3df02999afd94cf82affb1d5a9ee5afd354a40aae77b80d3acfcdbfe13581269282940424ae90e02984449d9c328d9cc20cb7e12a44c51264710721dd5f2bc"},{"finalidade":"senha","cadeado":"01cff0f3ac7ea2c712282e542d30ce3f515ec2bb63dedaff585f3d73541a3d58f97e7a7ed6846fc3ce6b1253cab21eaa31f78ef74b475fb98ea06c100f26e080cc558e9d7d89f474cc8df7a3641dff1b4c76fee42e1dacf4a54bbfff39474b6822894bb05eea3ff13dbcaccbac4f303513166c045e2835bf13db4ffb090c1ed6a9b517861e6e66df602b29f9f2"}]},"assinadoEm":"2026-11-28T12:00:00-03:00","assinatura":"e17c33547e924bcf7d6848b425af8956b6f66ba3de5d66bd18ca248eab8e180c92ec7447e962e682a4a9fa1e54603add7bce654a4e44a6769ef6ca46dfbaa90a"}"#,
            "19e871a1b14748fe0e469944fda07ea9e362641c7a346a8dd7b40cb8f051d9dc",
        ),
        (
            r#"{"conta":"1f4106f4c3f8066b481999b15de044090a5c6ce4481819277d33fb9aae8e558b","posicao":1,"anterior":"1f4106f4c3f8066b481999b15de044090a5c6ce4481819277d33fb9aae8e558b","corpo":{"cadeados":[{"finalidade":"senha","cadeado":"01073ee502c75cfe3442259dffe234f480934af0a875b8988bd505451c9f0400f22b2a68269dcd8c94209081390be7e83572316ea5d615b7362707b63f2a0555d879701f158f448f493515212e4d30da878d465cfec3de57fae8d9f195e4f129053288c79a7797cf83234fb560863fb2107f65cb30083b4060cd9d0fe5a7e0002f7d73d365bb16987b465b2357"}]},"assinadoEm":"2026-11-28T12:00:00-03:00","assinatura":"12167f28bb69ddd6be5ccdeef472e975c6990358fde7ffd69e545917249289c3698bd35b5d5868ece5e53396351ac56c8798a20f9832df3eb9a80ac1696e4705"}"#,
            "28c60b754492350bc07776d90ce2526a221d11ce84cef071d3978ba79c6fd49c",
        ),
    ];

    /// 010 (T014; desenho A §3, DA1(c)): o que a B gravou a A lê igual. O JSON volta byte a byte, os resumos e os ids
    /// são os mesmos, e as duas contas valem no cálculo da A.
    #[test]
    fn t014_a_resposta_conhecida_da_b() {
        let raiz: LinhaRaiz = serde_json::from_str(B_RAIZ).unwrap();
        assert!(raiz.valida());
        let mut cs = Vec::new();
        for (json, id) in B_CRIACOES {
            let c = Criacao::de_json(json).expect("a criação da B é lida");
            assert_eq!(super::super::hex(&c.id()), id, "o id da conta não muda");
            assert_eq!(c.para_json().unwrap(), json, "o JSON da criação volta igual");
            cs.push(c);
        }
        let mut es = Vec::new();
        for (json, resumo) in B_EVENTOS {
            let e = Evento::de_json(json).expect("o evento cadeados da B é lido");
            assert_eq!(e.corpo.tipo(), "cadeados");
            assert_eq!(super::super::hex(&e.resumo()), resumo, "o resumo do evento não muda");
            assert_eq!(e.para_json().unwrap(), json, "o JSON do evento volta igual");
            es.push(e);
        }
        let estado = EstadoDasContas::calcular(&raiz, &cs, &es);
        assert_eq!(estado.contas.len(), 2, "as duas contas da B valem na A");
        assert!(estado.contas.values().all(|c| c.cadeados.is_some()));
        assert_eq!(estado.descartados, 0);
    }

    // ----- T014: os formatos da fase A -----

    fn senha_de_operador() -> String {
        crate::cadastros::usuarios::argon2_hash_para_teste("balcao-1")
    }

    fn vistas(n: usize) -> Vec<IdCurto> {
        (0..n).map(|i| [[0u8; 14].as_slice(), &(i as u16).to_be_bytes()].concat().try_into().unwrap()).collect()
    }

    /// Um evento de `quem` sobre a ponta da corrente dele (`ponta` explícita quando o teste precisa).
    fn evento(quem: &Gerente, ponta: (u32, Resumo), corpo: CorpoEvento) -> Evento {
        Evento::assinar(&quem.pacote.par_conta().unwrap(), quem.conta, ponta, corpo, DATA)
    }

    /// 010 (T014; DA1(b)): os nomes dos tipos no JSON e no corpo assinado são fixos, com o sublinhado.
    #[test]
    fn t014_os_nomes_dos_tipos_sao_fixos() {
        let corpos = [
            (CorpoEvento::PassarVagas(PassarVagas { para: [7; 32], vagas: 1 }), "passar_vagas"),
            (CorpoEvento::AceitarVagas(AceitarVagas { passagens: vec![[1; 32]] }), "aceitar_vagas"),
            (
                CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente {
                    outras: vec![],
                    vistas: vec![],
                    senha_operador: "x".into(),
                }),
                "deixar_de_ser_gerente",
            ),
            (CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] }), "sair_da_loja"),
        ];
        for (corpo, nome) in corpos {
            assert_eq!(corpo.tipo(), nome);
            let json = serde_json::to_value(&corpo).unwrap();
            assert!(json.get(nome).is_some(), "{nome}: {json}");
            assert_eq!(serde_json::from_value::<CorpoEvento>(json).unwrap(), corpo);
        }
        let d = serde_json::to_value(CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente {
            outras: vec![],
            vistas: vec![[0xab; 16]],
            senha_operador: "s".into(),
        }))
        .unwrap();
        assert_eq!(d["deixar_de_ser_gerente"]["vistas"][0], "ab".repeat(16), "o id curto tem 32 hexadecimais");
        assert_eq!(d["deixar_de_ser_gerente"]["senhaOperador"], "s");
        // O nome antigo (o `rename_all = "lowercase"`) não é lido.
        assert!(serde_json::from_str::<CorpoEvento>(r#"{"passarvagas":{"para":"00","vagas":1}}"#).is_err());
    }

    /// 010 (T014; parecer 44, M-1): os bytes canônicos de cada tipo novo, montados à mão (sem o `Corpo`) a partir do
    /// §4.1 do desenho: `u32` big-endian, os 32 ou 16 bytes fixos, a lista com a contagem na frente, o texto com o
    /// tamanho na frente. E o corpo assinado do evento leva o nome do tipo e os bytes do corpo com o tamanho na frente.
    #[test]
    fn t014_os_bytes_canonicos_de_cada_tipo() {
        fn u32be(n: u32) -> Vec<u8> {
            n.to_be_bytes().to_vec()
        }
        fn texto(t: &str) -> Vec<u8> {
            [u32be(t.len() as u32), t.as_bytes().to_vec()].concat()
        }
        let casos: [(CorpoEvento, Vec<u8>); 4] = [
            (CorpoEvento::PassarVagas(PassarVagas { para: [7; 32], vagas: 5 }), [vec![7u8; 32], u32be(5)].concat()),
            (
                CorpoEvento::AceitarVagas(AceitarVagas { passagens: vec![[1; 32], [2; 32]] }),
                [u32be(2), vec![1u8; 32], vec![2u8; 32]].concat(),
            ),
            (
                CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente {
                    outras: vec![],
                    vistas: vec![[0xab; 16], [0xcd; 16]],
                    senha_operador: "s$1".into(),
                }),
                [u32be(2), vec![0xabu8; 16], vec![0xcdu8; 16], texto("s$1")].concat(),
            ),
            (
                CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![[3; 16]] }),
                [u32be(1), vec![3u8; 16]].concat(),
            ),
        ];
        for (corpo, esperado) in casos {
            assert_eq!(corpo.bytes(), esperado, "{}", corpo.tipo());
            let e = Evento {
                conta: [1; 32],
                posicao: 2,
                anterior: [2; 32],
                corpo: corpo.clone(),
                assinado_em: DATA.into(),
                assinatura: [0; 64],
            };
            let inteiro = [
                vec![1u8; 32],
                u32be(2),
                vec![2u8; 32],
                texto(corpo.tipo()),
                [u32be(esperado.len() as u32), esperado.clone()].concat(),
                texto(DATA),
            ]
            .concat();
            assert_eq!(e.corpo_assinado(), inteiro, "o corpo assinado de {}", corpo.tipo());
        }
    }

    /// 010 (T014; parecer 44, M-1): cada campo de cada tipo novo está coberto pela assinatura: mudar qualquer um depois
    /// de assinar faz a assinatura reprovar (e o resumo mudar).
    #[test]
    fn t014_cada_campo_esta_na_assinatura() {
        let (l, ana) = criar_loja();
        let p = l.estado().ponta(&ana.conta).unwrap();
        let chave = publica_de(&ana.pacote.par_conta().unwrap());
        let confere =
            |e: &Evento| formato::conferir(DominioBeta::ContaEvento, &chave, &e.corpo_assinado(), &e.assinatura);
        let mudancas: Vec<(&str, CorpoEvento, fn(&mut CorpoEvento))> = vec![
            ("para", CorpoEvento::PassarVagas(PassarVagas { para: [7; 32], vagas: 5 }), |c| {
                if let CorpoEvento::PassarVagas(x) = c {
                    x.para = [8; 32];
                }
            }),
            ("vagas", CorpoEvento::PassarVagas(PassarVagas { para: [7; 32], vagas: 5 }), |c| {
                if let CorpoEvento::PassarVagas(x) = c {
                    x.vagas = 6;
                }
            }),
            ("passagens", CorpoEvento::AceitarVagas(AceitarVagas { passagens: vec![[1; 32]] }), |c| {
                if let CorpoEvento::AceitarVagas(x) = c {
                    x.passagens = vec![[2; 32]];
                }
            }),
            (
                "vistas (deixar)",
                CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente {
                    outras: vec![],
                    vistas: vec![[1; 16]],
                    senha_operador: "a".into(),
                }),
                |c| {
                    if let CorpoEvento::DeixarDeSerGerente(x) = c {
                        x.vistas = vec![[2; 16]];
                    }
                },
            ),
            (
                "senha_operador",
                CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente {
                    outras: vec![],
                    vistas: vec![[1; 16]],
                    senha_operador: "a".into(),
                }),
                |c| {
                    if let CorpoEvento::DeixarDeSerGerente(x) = c {
                        x.senha_operador = "b".into();
                    }
                },
            ),
            ("vistas (sair)", CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![[1; 16]] }), |c| {
                if let CorpoEvento::SairDaLoja(x) = c {
                    x.vistas = vec![];
                }
            }),
        ];
        for (campo, corpo, mudar) in mudancas {
            let e = evento(&ana, p, corpo);
            assert!(confere(&e), "{campo}: a original confere");
            let mut f = e.clone();
            mudar(&mut f.corpo);
            assert_ne!(f.corpo, e.corpo, "{campo}: mudou");
            assert!(!confere(&f), "{campo}: o campo está na assinatura");
            assert_ne!(f.resumo(), e.resumo(), "{campo}: e no resumo");
        }
        // O tipo também: o mesmo corpo de "sair" lido como "deixar" (sem a senha) não é o mesmo evento. (Parecer 46, B-1:
        // aqui os corpos têm tamanhos diferentes; quem prende o nome do tipo no corpo assinado é o vetor
        // `t014_os_bytes_canonicos_de_cada_tipo` e a resposta conhecida da B.)
        let s = evento(&ana, p, CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] }));
        let mut d = s.clone();
        d.corpo = CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente {
            outras: vec![],
            vistas: vec![],
            senha_operador: String::new(),
        });
        assert!(!confere(&d));
    }

    /// 010 (T014; desenho A §4.1): a forma de cada campo.
    #[test]
    fn t014_a_forma_de_cada_tipo() {
        let (l, ana) = criar_loja();
        let ponta = l.estado().ponta(&ana.conta).unwrap();
        let vale = |corpo: CorpoEvento| evento(&ana, ponta, corpo).forma_valida();
        let passar = |para: Resumo, vagas: u32| CorpoEvento::PassarVagas(PassarVagas { para, vagas });
        assert!(vale(passar([7; 32], 1)) && vale(passar([7; 32], VAGAS_MAXIMAS)));
        assert!(!vale(passar([7; 32], 0)), "0 vagas");
        assert!(!vale(passar([7; 32], VAGAS_MAXIMAS + 1)), "64 vagas");
        assert!(!vale(passar(NENHUM, 1)), "para ninguém");
        assert!(!vale(passar(ana.conta, 1)), "para si mesma");
        let aceitar = |passagens: Vec<Resumo>| CorpoEvento::AceitarVagas(AceitarVagas { passagens });
        let oito: Vec<Resumo> = (1..=8u8).map(|i| [i; 32]).collect();
        assert!(vale(aceitar(vec![[1; 32]])) && vale(aceitar(oito.clone())));
        assert!(!vale(aceitar(vec![])), "nenhuma passagem");
        let mut nove = oito.clone();
        nove.push([9; 32]);
        assert!(!vale(aceitar(nove)), "9 passagens");
        assert!(!vale(aceitar(vec![[2; 32], [1; 32]])), "fora de ordem");
        assert!(!vale(aceitar(vec![[1; 32], [1; 32]])), "repetida");
        let sair = |vistas: Vec<IdCurto>| CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas });
        assert!(vale(sair(vec![])) && vale(sair(vistas(80))));
        assert!(!vale(sair(vistas(81))), "81 vistas");
        assert!(!vale(sair(vec![[2; 16], [1; 16]])), "vistas fora de ordem");
        assert!(!vale(sair(vec![[1; 16], [1; 16]])), "vistas repetidas");
        let deixar = |vistas: Vec<IdCurto>, senha: String| {
            CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente { outras: vec![], vistas, senha_operador: senha })
        };
        assert!(vale(deixar(vistas(80), senha_de_operador())));
        assert!(!vale(deixar(vistas(81), senha_de_operador())), "81 vistas");
        assert!(!vale(deixar(vec![], String::new())), "sem a senha");
    }

    /// 010 (T014; DA5): a senha de operador só vale como o resumo PHC do Argon2id com os parâmetros fixos.
    #[test]
    fn t014_a_senha_de_operador_tem_os_parametros_fixos() {
        let boa = senha_de_operador();
        assert!(senha_operador_valida(&boa), "{boa}");
        assert!(boa.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"), "{boa}");
        for (ruim, porque) in [
            (boa.replacen("$argon2id$", "$argon2i$", 1), "outro algoritmo"),
            (boa.replacen("$v=19$", "$v=16$", 1), "outra versão"),
            (boa.replacen("m=19456", "m=4096", 1), "outra memória"),
            (boa.replacen("t=2", "t=1", 1), "outras passadas"),
            (boa.replacen("p=1", "p=2", 1), "outras linhas"),
            (boa.replacen("p=1", "p=1,keyid=AAAAAAAA", 1), "um parâmetro a mais"),
            (boa.replacen("m=19456,t=2,p=1", "t=2,m=19456,p=1", 1), "os parâmetros em outra ordem"),
            (boa.rsplit_once('$').unwrap().0.to_string(), "sem o resumo"),
            ("1234".to_string(), "texto solto"),
            (format!("{boa}{}", "A".repeat(SENHA_OPERADOR_BYTES)), "mais de 200 bytes"),
        ] {
            assert!(!senha_operador_valida(&ruim), "{porque}: {ruim}");
        }
        // O resumo inteiro cabe nos 200 bytes com folga.
        assert!(boa.len() <= SENHA_OPERADOR_BYTES);
        // Um resumo de 16 bytes, com os mesmos m, t e p (o tamanho do resumo não aparece nos parâmetros).
        use argon2::password_hash::PasswordHasher;
        let curto = argon2::Argon2::new(
            argon2::Algorithm::Argon2id,
            argon2::Version::V0x13,
            argon2::Params::new(19 * 1024, 2, 1, Some(16)).unwrap(),
        )
        .hash_password(b"balcao-1")
        .unwrap()
        .to_string();
        assert!(curto.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"), "{curto}");
        assert!(!senha_operador_valida(&curto), "resumo de 16 bytes: {curto}");
        // A mesma senha escrita de outro jeito: o último caractere do base64 com os bits de enchimento trocados (os 32
        // bytes do resumo ocupam 42 caracteres e 4 bits do 43º; trocar o bit mais baixo não muda os bytes).
        const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let ultimo = *boa.as_bytes().last().unwrap();
        let i = B64.iter().position(|&c| c == ultimo).unwrap();
        let outra = format!("{}{}", &boa[..boa.len() - 1], B64[i ^ 1] as char);
        assert_ne!(outra, boa);
        assert!(!senha_operador_valida(&outra), "outra escrita do mesmo resumo: {outra}");
    }

    /// 010 (T014; desenho A §4.1): os tamanhos. Acima do máximo do tipo é descartado; acima do `EVENTO_MAIOR` (8.000)
    /// nem é lido. O pior caso de cada tipo cabe e fica anotado (a evidência da T014 o registra).
    #[test]
    fn t014_os_tamanhos_de_cada_tipo() {
        let (l, ana) = criar_loja();
        let ponta = l.estado().ponta(&ana.conta).unwrap();
        assert_eq!(tamanho::EVENTO_MAIOR, 8_000);
        // Parecer 46, B-2: os máximos de cada tipo, pelos números do desenho (§4.1 e §4.3).
        assert_eq!(
            (tamanho::PASSAR_VAGAS, tamanho::ACEITAR_VAGAS, tamanho::SAIDA, tamanho::LIVRES),
            (1_000, 1_500, 8_000, 2_000)
        );
        // Um "passar vagas" com 1.000 bytes é lido; com 1.001, descartado (espaços no fim mantêm o JSON válido).
        let p = evento(&ana, ponta, CorpoEvento::PassarVagas(PassarVagas { para: [7; 32], vagas: 1 }));
        let mut json = p.para_json().unwrap();
        json.push_str(&" ".repeat(tamanho::PASSAR_VAGAS - json.len()));
        assert_eq!(Evento::de_json(&json), Some(p.clone()), "1.000 bytes");
        json.push(' ');
        assert!(Evento::de_json(&json).is_none(), "1.001 bytes");
        // Parecer 44, B-5: a fronteira do "aceitar vagas" (1.500 entra, 1.501 sai).
        let a = evento(&ana, ponta, CorpoEvento::AceitarVagas(AceitarVagas { passagens: vec![[1; 32]] }));
        let mut json = a.para_json().unwrap();
        json.push_str(&" ".repeat(tamanho::ACEITAR_VAGAS - json.len()));
        assert_eq!(Evento::de_json(&json), Some(a.clone()), "1.500 bytes");
        json.push(' ');
        assert!(Evento::de_json(&json).is_none(), "1.501 bytes");
        // E a da saída (8.000 entra; acima disso, nem é lido).
        let s = evento(&ana, ponta, CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vistas(80) }));
        let mut json = s.para_json().unwrap();
        json.push_str(&" ".repeat(tamanho::SAIDA - json.len()));
        assert_eq!(Evento::de_json(&json), Some(s.clone()), "8.000 bytes");
        // Um evento acima de 8.000 bytes nem é lido, mesmo de um tipo que caberia.
        let s = evento(&ana, ponta, CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vistas(80) }));
        let mut json = s.para_json().unwrap();
        json.push_str(&" ".repeat(tamanho::SAIDA + 1 - json.len()));
        assert!(Evento::de_json(&json).is_none(), "8.001 bytes");
        // O pior caso de cada tipo (a data mais longa que a origem escreve tem o tamanho da de teste).
        let piores = [
            ("passar_vagas", CorpoEvento::PassarVagas(PassarVagas { para: [0xff; 32], vagas: VAGAS_MAXIMAS }), 1_000),
            (
                "aceitar_vagas",
                CorpoEvento::AceitarVagas(AceitarVagas { passagens: (1..=8u8).map(|i| [i; 32]).collect() }),
                1_500,
            ),
            (
                "deixar_de_ser_gerente",
                CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente {
                    outras: vec![],
                    vistas: vistas(80),
                    senha_operador: senha_de_operador(),
                }),
                8_000,
            ),
            ("sair_da_loja", CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vistas(80) }), 8_000),
        ];
        for (nome, corpo, maximo) in piores {
            let e = evento(&ana, (u32::MAX - 1, [0xff; 32]), corpo);
            let t = e.para_json().unwrap();
            println!("T014 pior caso: {nome} = {} bytes (máximo {maximo})", t.len());
            assert!(t.len() <= maximo, "{nome}: {}", t.len());
            assert_eq!(Evento::de_json(&t), Some(e));
        }
    }

    /// 010 (T014; desenho A §4.2, V10-M2): a saída vale sem o anterior (ele nunca chegou), nas duas ordens; não vira nó,
    /// não gasta mudança comum e não muda a ponta da conta.
    #[test]
    fn t014_a_saida_vale_sem_o_anterior() {
        let (mut l, ana) = criar_loja();
        let antes = l.estado();
        // A ponta "vista" pela saída é um evento que nunca chegou aqui.
        let sair =
            evento(&ana, (5, [0x55; 32]), CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] }));
        let resumo = sair.resumo();
        for ordem in [false, true] {
            let mut es = l.eventos.clone();
            if ordem {
                es.insert(0, sair.clone());
            } else {
                es.push(sair.clone());
            }
            let e = EstadoDasContas::calcular(&l.raiz, &l.criacoes, &es);
            let conta = e.conta(&ana.conta).unwrap();
            assert_eq!(conta.saidas.iter().map(|s| s.2).collect::<Vec<_>>(), vec![resumo], "a saída vale");
            assert_eq!(conta.saidas.first().unwrap().0, "sair_da_loja");
            assert!(!conta.nos.contains_key(&resumo), "não é nó");
            assert_eq!(e.mudancas_restantes(&ana.conta), antes.mudancas_restantes(&ana.conta), "não gasta mudança");
            assert_eq!(e.ponta(&ana.conta), antes.ponta(&ana.conta), "a ponta não muda");
            assert_eq!(e.esperando, 0);
            assert_eq!(e.descartados, 0);
            let (_, guardar) = e.copias_que_valem(&l.raiz, &l.criacoes, &es);
            assert!(guardar.iter().any(|g| g.resumo() == resumo), "a saída é guardada");
        }
        // Com a assinatura de outra conta, não vale (e vai para a memória de recusas).
        let bia = l.criar_gerente(&ana, BIA);
        let forjada = Evento::assinar(
            &bia.pacote.par_conta().unwrap(),
            ana.conta,
            (5, [0x55; 32]),
            CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![[1; 16]] }),
            DATA,
        );
        let mut es = l.eventos.clone();
        es.push(forjada.clone());
        let e = EstadoDasContas::calcular(&l.raiz, &l.criacoes, &es);
        assert!(e.conta(&ana.conta).unwrap().saidas.is_empty());
        assert!(e.eventos_recusados.contains(&(forjada.resumo(), forjada.assinatura)));
        // De uma conta desconhecida, espera (não vale e não é guardada).
        let estranha = Evento::assinar(
            &bia.pacote.par_conta().unwrap(),
            [0x77; 32],
            (1, [0x77; 32]),
            CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] }),
            DATA,
        );
        let mut es = l.eventos.clone();
        es.push(estranha.clone());
        let e = EstadoDasContas::calcular(&l.raiz, &l.criacoes, &es);
        assert_eq!(e.esperando, 1);
        let (_, guardar) = e.copias_que_valem(&l.raiz, &l.criacoes, &es);
        assert!(!guardar.iter().any(|g| g.resumo() == estranha.resumo()));
    }

    /// 010 (T014; doc 23 §4.2): o que não é saída e cita uma saída como anterior é recusado de vez e contado, com a
    /// saída presente (nas duas ordens); com ela ausente, só espera.
    #[test]
    fn t014_o_evento_que_cita_uma_saida_e_recusado() {
        let (mut l, ana) = criar_loja();
        let ponta = l.estado().ponta(&ana.conta).unwrap();
        let saida = evento(&ana, ponta, CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] }));
        let depois = evento(
            &ana,
            (saida.posicao, saida.resumo()),
            CorpoEvento::Cadeados(cadeados_de(&ana.pacote, "outra senha", None)),
        );
        // Uma criação que cita a saída como nó do criador também é recusada.
        let novo = ana.pacote.para_conta_nova().unwrap();
        let par_ana = ana.pacote.par_conta().unwrap();
        let criacao = Criacao::assinar(
            &novo.par_loja().unwrap(),
            &novo.par_conta().unwrap(),
            Some(&Criador { par: &par_ana, conta: ana.conta, ponta: (saida.posicao, saida.resumo()) }),
            LOJA,
            BIA,
            VAGAS_PADRAO,
            false,
            NENHUM,
            [3; 32],
            DATA,
        );
        for primeiro in [false, true] {
            let mut es = l.eventos.clone();
            if primeiro {
                es.insert(0, depois.clone());
                es.insert(0, saida.clone());
            } else {
                es.push(depois.clone());
                es.push(saida.clone());
            }
            let mut cs = l.criacoes.clone();
            cs.push(criacao.clone());
            let e = EstadoDasContas::calcular(&l.raiz, &cs, &es);
            assert!(e.eventos_recusados.contains(&(depois.resumo(), depois.assinatura)), "o evento é recusado");
            assert!(e.criacoes_recusadas.contains(&(criacao.id(), criacao.assinaturas())), "a criação é recusada");
            assert_eq!(e.descartados, 2, "e contados");
            assert_eq!(e.esperando, 0, "não ficam esperando");
            assert!(e.conta(&criacao.id()).is_none());
            assert!(!e.conta(&ana.conta).unwrap().nos.contains_key(&depois.resumo()));
        }
        // Sem a saída, o evento só espera (ela pode chegar depois).
        l.eventos.push(depois.clone());
        let e = l.estado();
        assert_eq!(e.esperando, 1);
        assert!(!e.eventos_recusados.contains(&(depois.resumo(), depois.assinatura)));
    }

    /// 010 (T014): passar e aceitar vagas são nós da corrente (gastam uma mudança comum) e não mexem nos cadeados; na
    /// posição 1, que é a do primeiro conjunto de cadeados, outro tipo é descartado.
    #[test]
    fn t014_passar_e_aceitar_sao_nos_da_corrente() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let antes = l.estado();
        let ponta = antes.ponta(&ana.conta).unwrap();
        let p = evento(&ana, ponta, CorpoEvento::PassarVagas(PassarVagas { para: bia.conta, vagas: 1 }));
        l.eventos.push(p.clone());
        let e = l.estado();
        assert_eq!(e.ponta(&ana.conta), Some((p.posicao, p.resumo())));
        assert_eq!(e.mudancas_restantes(&ana.conta), antes.mudancas_restantes(&ana.conta).map(|m| m - 1));
        assert_eq!(e.conta(&ana.conta).unwrap().cadeados, antes.conta(&ana.conta).unwrap().cadeados);
        // Um "aceitar vagas" da Bia na posição 1 (no lugar do primeiro conjunto de cadeados): descartado.
        let a = evento(&bia, (0, bia.conta), CorpoEvento::AceitarVagas(AceitarVagas { passagens: vec![p.resumo()] }));
        l.eventos.push(a.clone());
        let e = l.estado();
        assert!(e.eventos_recusados.contains(&(a.resumo(), a.assinatura)));
        assert!(!e.conta(&bia.conta).unwrap().nos.contains_key(&a.resumo()));
    }

    // ----- T015, P1: o saldo de vagas por (conta, nó) -----

    impl Loja {
        /// `quem` cria um gerente com `vagas` (e `sucessor`), sobre a `ponta` dada.
        fn criar_com(
            &mut self,
            quem: &Gerente,
            usuario: &str,
            ponta: (u32, Resumo),
            vagas: u32,
            sucessor: bool,
        ) -> Gerente {
            let novo = quem.pacote.para_conta_nova().unwrap();
            let cadeados = cadeados_de(&novo, "senha nova", None);
            let par_quem = quem.pacote.par_conta().unwrap();
            let criador = Criador { par: &par_quem, conta: quem.conta, ponta };
            let c = Criacao::assinar(
                &novo.par_loja().unwrap(),
                &novo.par_conta().unwrap(),
                Some(&criador),
                LOJA,
                usuario,
                vagas,
                sucessor,
                NENHUM,
                cadeados.resumo(),
                DATA,
            );
            let id = c.id();
            let e = Evento::assinar(&novo.par_conta().unwrap(), id, (0, id), CorpoEvento::Cadeados(cadeados), DATA);
            self.criacoes.push(c);
            self.eventos.push(e);
            Gerente { pacote: novo, conta: id }
        }

        fn ponta(&self, g: &Gerente) -> (u32, Resumo) {
            self.estado().ponta(&g.conta).unwrap()
        }
    }

    /// 010 (T015, §5.6 item 1): a criação acima do orçamento é recusada; G2 (2 vagas) cria com 1, e não com 2. As de G1
    /// continuam.
    #[test]
    fn t015_a_criacao_acima_do_orcamento_e_recusada() {
        let (mut l, ana) = criar_loja();
        assert_eq!(l.estado().saldo_da_ponta(&ana.conta), Some(VAGAS_DA_PRIMEIRA), "a primeira nasce com 63");
        let p = l.ponta(&ana);
        let bia = l.criar_com(&ana, BIA, p, 2, false);
        let e = l.estado();
        assert_eq!(e.saldo_da_ponta(&ana.conta), Some(63 - 3), "a Ana gastou 1 + 2");
        assert_eq!(e.saldo_da_ponta(&bia.conta), Some(2), "a Bia nasce com as 2 que recebeu");
        let p = l.ponta(&bia);
        let demais = l.criar_com(&bia, CAIO, p, 2, false);
        let e = l.estado();
        assert!(e.conta(&demais.conta).is_none(), "1 + 2 não cabe em 2");
        assert!(e.criacoes_recusadas.iter().any(|(id, _)| *id == demais.conta), "recusada de vez");
        let cabe = l.criar_com(&bia, CAIO, p, 1, false);
        let e = l.estado();
        assert!(e.conta(&cabe.conta).is_some(), "1 + 1 cabe em 2");
        assert_eq!(e.saldo(&bia.conta, &cabe.conta), Some(0));
        assert!(e.conta(&bia.conta).is_some() && e.conta(&ana.conta).is_some(), "as de antes continuam");
    }

    /// 010 (T015, §5.6 item 3; V8-A1): numa bifurcação, cada ramo gasta o próprio saldo, e nada que valia sai.
    #[test]
    fn t015_o_orcamento_pelo_ramo() {
        let (mut l, ana) = criar_loja();
        let p = l.ponta(&ana);
        // Dois ramos na mesma posição, cada um entregando 60 (custo 61 de 63).
        let r1 = l.criar_com(&ana, BIA, p, 60, false);
        let r2 = l.criar_com(&ana, CAIO, p, 60, false);
        let e = l.estado();
        assert!(e.conta(&r1.conta).is_some() && e.conta(&r2.conta).is_some(), "os dois ramos valem");
        assert_eq!(e.saldo(&ana.conta, &r1.conta), Some(2));
        assert_eq!(e.saldo(&ana.conta, &r2.conta), Some(2));
        // No ramo 1, entregar 2 (custo 3) não cabe; no ramo 2, entregar 1 (custo 2) cabe.
        let n1 = l.criar_com(&ana, "0193a1b2-c3d4-7e5f-8a9b-000000000004", (p.0 + 1, r1.conta), 2, false);
        let n2 = l.criar_com(&ana, "0193a1b2-c3d4-7e5f-8a9b-000000000005", (p.0 + 1, r2.conta), 1, false);
        let e = l.estado();
        assert!(e.conta(&n1.conta).is_none(), "o ramo 1 não tem saldo");
        assert!(e.conta(&n2.conta).is_some(), "o ramo 2 tem");
        assert!(e.conta(&r1.conta).is_some() && e.conta(&r2.conta).is_some(), "nada que valia saiu");
    }

    /// 010 (T015, §5.6 item 14): passar mais do que tem é recusado (pelo conteúdo); passar o que tem vale e zera.
    #[test]
    fn t015_passar_mais_do_que_tem_e_recusado() {
        let (mut l, ana) = criar_loja();
        let p = l.ponta(&ana);
        let bia = l.criar_com(&ana, BIA, p, 2, false);
        let p = l.ponta(&bia);
        let demais = evento(&bia, p, CorpoEvento::PassarVagas(PassarVagas { para: ana.conta, vagas: 3 }));
        let certo = evento(&bia, p, CorpoEvento::PassarVagas(PassarVagas { para: ana.conta, vagas: 2 }));
        l.eventos.push(demais.clone());
        l.eventos.push(certo.clone());
        let e = l.estado();
        assert!(e.eventos_recusados.contains(&(demais.resumo(), demais.assinatura)));
        assert!(e.passagens_recusadas.contains(&demais.resumo()), "recusada pelo conteúdo (o saldo)");
        assert_eq!(e.saldo(&bia.conta, &certo.resumo()), Some(0), "passou as 2 que tinha");
        assert!(!e.passagens_recusadas.contains(&certo.resumo()));
        // Quem recebe ainda não tem as vagas (só depois do próprio aceitar, P3).
        assert_eq!(e.saldo_da_ponta(&ana.conta), Some(60));
    }

    /// 010 (T015, §5.6 item 15; B-3, B-7): uma passagem acima do saldo, depois uma boa: a boa vale, e a conta gastou uma
    /// mudança só (a recusa por saldo vem antes do teto e não gasta a cota).
    #[test]
    fn t015_a_passagem_recusada_por_saldo_nao_gasta_a_cota() {
        // A ordem do teste depende dos resumos, que incluem o id da conta. Fixar os
        // dados sintéticos mantém constante a ordem dos candidatos em cada execução.
        let par_loja = Ed25519KeyPair::from_seed_unchecked(&[1; 32]).unwrap();
        let par_conta = Ed25519KeyPair::from_seed_unchecked(&[2; 32]).unwrap();
        let cad = Cadeados::novo(vec![(Finalidade::Senha, loja::Cadeado([1; loja::TAMANHO_CADEADO]))]).unwrap();
        let criacao = Criacao::assinar(&par_loja, &par_conta, None, LOJA, ANA, 0, false, NENHUM, cad.resumo(), DATA);
        let conta = criacao.id();
        let raiz = LinhaRaiz::assinar(&par_loja, LOJA, conta, [3; 32], DATA);
        let evento = |ponta, corpo| Evento::assinar(&par_conta, conta, ponta, corpo, DATA);
        let primeiro = evento((0, conta), CorpoEvento::Cadeados(cad));
        let mut l = Loja { raiz, criacoes: vec![criacao], eventos: vec![primeiro] };
        // A Ana passa 1 vaga 18 vezes: com o primeiro `cadeados`, gastou 19 das 20 mudanças e ficou com 45 vagas.
        for i in 0..18u8 {
            let p = l.estado().ponta(&conta).unwrap();
            l.eventos.push(evento(p, CorpoEvento::PassarVagas(PassarVagas { para: [i + 1; 32], vagas: 1 })));
        }
        let e = l.estado();
        assert_eq!(e.mudancas_restantes(&conta), Some(1));
        assert_eq!(e.saldo_da_ponta(&conta), Some(45));
        let p = l.estado().ponta(&conta).unwrap();
        // Chegam juntas passagens acima do saldo (63 > 45) e uma boa, todas sobre a ponta. A ordem do cálculo é a dos
        // resumos, e as ruins são geradas até haver pelo menos uma antes da boa (sem depender da sorte). Se o teto viesse
        // antes do saldo, essa ruim gastaria a última mudança e a boa ficaria de fora por teto.
        let boa = evento(p, CorpoEvento::PassarVagas(PassarVagas { para: [99; 32], vagas: 1 }));
        let mut novos: Vec<Evento> = Vec::new();
        let mut alguma_antes = false;
        for i in (100..=255u8).chain(1..99) {
            let ruim = evento(p, CorpoEvento::PassarVagas(PassarVagas { para: [i; 32], vagas: 63 }));
            alguma_antes |= ruim.resumo() < boa.resumo();
            novos.push(ruim);
            if novos.len() >= 20 && alguma_antes {
                break;
            }
        }
        assert!(alguma_antes, "alguma ruim vem antes da boa");
        let ruins = novos.len();
        novos.push(boa.clone());
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[], &novos);
        assert_eq!(e.ponta(&conta), Some((boa.posicao, boa.resumo())), "a boa vale");
        assert!(e.recusados_teto.is_empty(), "ninguém foi recusado por teto");
        assert_eq!(e.passagens_recusadas.len(), ruins, "as ruins, pelo saldo");
        assert_eq!(e.mudancas_restantes(&conta), Some(0), "uma mudança só foi gasta");
    }

    /// 010 (T015, §5.6 item 17): quem tem a chave de um gerente gasta só o saldo dele, e não o de quem o criou.
    #[test]
    fn t015_quem_tem_a_chave_de_um_gerente_gasta_so_o_dele() {
        let (mut l, ana) = criar_loja();
        let p = l.ponta(&ana);
        let bia = l.criar_com(&ana, BIA, p, 2, false);
        let antes = l.estado().saldo_da_ponta(&ana.conta);
        // Com a chave da Bia, alguém cria um gerente e passa vagas: só o saldo da Bia muda.
        let p = l.ponta(&bia);
        let caio = l.criar_com(&bia, CAIO, p, 0, false);
        let p = l.ponta(&bia);
        l.eventos.push(evento(&bia, p, CorpoEvento::PassarVagas(PassarVagas { para: caio.conta, vagas: 1 })));
        let e = l.estado();
        assert_eq!(e.saldo_da_ponta(&bia.conta), Some(0), "a Bia gastou 1 (criar com 0) e passou 1");
        assert_eq!(e.saldo_da_ponta(&ana.conta), antes, "a Ana não gastou nada");
        // E não dá para gastar o da Ana com a chave da Bia: uma passagem na corrente da Ana assinada pela Bia não vale.
        let p = l.ponta(&ana);
        let forjada = Evento::assinar(
            &bia.pacote.par_conta().unwrap(),
            ana.conta,
            p,
            CorpoEvento::PassarVagas(PassarVagas { para: bia.conta, vagas: 60 }),
            DATA,
        );
        l.eventos.push(forjada.clone());
        let e = l.estado();
        assert_eq!(e.saldo_da_ponta(&ana.conta), antes);
        assert!(!e.passagens_recusadas.contains(&forjada.resumo()), "a assinatura ruim não é recusa pelo conteúdo");
    }

    // ----- T015, P2: o sucessor e as cotas por tipo -----

    fn usuario(n: u32) -> String {
        format!("0193a1b2-c3d4-7e5f-8a9b-3{n:011}")
    }

    /// 010 (T015, §5.6 item 4): com saldo 0, a criação sucessor com 0 vagas vale; a comum, não.
    #[test]
    fn t015_o_ultimo_sem_vagas_cria_o_sucessor() {
        let (mut l, ana) = criar_loja();
        let p = l.ponta(&ana);
        let bia = l.criar_com(&ana, BIA, p, 0, false);
        assert_eq!(l.estado().saldo_da_ponta(&bia.conta), Some(0));
        let p = l.ponta(&bia);
        let comum = l.criar_com(&bia, CAIO, p, 0, false);
        let sucessor = l.criar_com(&bia, &usuario(1), p, 0, true);
        let e = l.estado();
        assert!(e.conta(&comum.conta).is_none(), "a comum custa 1, e não há");
        assert!(e.conta(&sucessor.conta).is_some(), "o sucessor não gasta vaga");
        // O sucessor entrega o que sobra: com saldo 0, entregar 1 não cabe.
        let p = l.ponta(&bia);
        let demais = l.criar_com(&bia, &usuario(2), p, 1, true);
        assert!(l.estado().conta(&demais.conta).is_none(), "o sucessor entrega até o saldo");
    }

    /// 010 (T015, §5.6 item 5): três sucessores valem; o quarto novo é recusado por teto (nas duas divisões entre guardado
    /// e novo); com os três, o conjunto é o mesmo em qualquer ordem.
    #[test]
    fn t015_tres_sucessores_e_o_quarto_recusado() {
        let (mut l, ana) = criar_loja();
        let mut s = vec![];
        for i in 0..4 {
            let p = l.ponta(&ana);
            s.push(l.criar_com(&ana, &usuario(i), p, 0, true));
        }
        let n = l.criacoes.len();
        let (gc, ge) = (l.criacoes.clone(), l.eventos.clone());
        // Os 3 primeiros guardados, o 4º novo: recusado por teto.
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &gc[..n - 1], &ge, &gc[n - 1..], &[]);
        assert_eq!(e.recusados_teto, vec![s[3].conta]);
        assert!(e.conta(&s[2].conta).is_some() && e.conta(&s[3].conta).is_none());
        assert_eq!(e.conta(&ana.conta).unwrap().sucessores.len(), SUCESSORES_MAXIMOS);
        // Os 4 novos de uma vez: os 3 que cabem valem (o 4º da corrente é o recusado, pela ordem da corrente).
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &gc[..1], &ge, &gc[1..], &[]);
        assert_eq!(e.recusados_teto, vec![s[3].conta]);
        // O guardado nunca sai: o cálculo puro com os 4 guardados aceita os 4.
        assert!(l.estado().conta(&s[3].conta).is_some());
        // Os sucessores não gastam mudança comum (mutação Q11): só o 1º `cadeados` foi gasto.
        assert_eq!(l.estado().mudancas_restantes(&ana.conta), Some(MUDANCAS_COMUNS - 1));
    }

    /// 010 (T015, §5.6 item 6): o sucessor não gasta mudança comum; com as 20 gastas, ele ainda vale.
    #[test]
    fn t015_o_sucessor_nao_gasta_mudanca_comum() {
        let (mut l, ana) = criar_loja();
        for i in 0..19u8 {
            let p = l.ponta(&ana);
            l.eventos.push(evento(&ana, p, CorpoEvento::PassarVagas(PassarVagas { para: [i + 1; 32], vagas: 1 })));
        }
        assert_eq!(l.estado().mudancas_restantes(&ana.conta), Some(0));
        let p = l.ponta(&ana);
        let comum = l.criar_com(&ana, BIA, p, 0, false);
        let novo_comum = l.criacoes.last().unwrap().clone();
        l.criacoes.pop();
        l.eventos.pop();
        let sucessor = l.criar_com(&ana, CAIO, p, 0, true);
        let novo_sucessor = l.criacoes.last().unwrap().clone();
        l.criacoes.pop();
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[novo_comum], &[]);
        assert!(e.conta(&comum.conta).is_none(), "a comum passa do teto das 20");
        assert_eq!(e.recusados_teto, vec![comum.conta]);
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[novo_sucessor], &[]);
        assert!(e.conta(&sucessor.conta).is_some(), "o sucessor vale com as 20 gastas");
        assert_eq!(e.mudancas_restantes(&ana.conta), Some(0), "e não gastou mudança comum");
    }

    // ----- T015, P3: o aceitar e a fila com contador de dependências -----

    /// `g` passa `vagas` para `para`, na ponta dele (guardado na loja de teste).
    fn passar(l: &mut Loja, g: &Gerente, para: Resumo, vagas: u32) -> Evento {
        let p = l.ponta(g);
        let e = evento(g, p, CorpoEvento::PassarVagas(PassarVagas { para, vagas }));
        l.eventos.push(e.clone());
        e
    }

    /// Um "aceitar vagas" de `g` sobre `ponta`, com as passagens em ordem e sem repetição.
    fn aceitar_em(g: &Gerente, ponta: (u32, Resumo), mut passagens: Vec<Resumo>) -> Evento {
        passagens.sort_unstable();
        passagens.dedup();
        evento(g, ponta, CorpoEvento::AceitarVagas(AceitarVagas { passagens }))
    }

    /// Enche a corrente de `g` até as 20 mudanças com "aceitar" de passagens que não existem (no guardado, a citada
    /// ausente é ignorada: cada um é um nó que não soma nada).
    fn encher(l: &mut Loja, g: &Gerente) {
        // T015 (a rodada mut_t015b): com um limite, um defeito que impede o nó de valer reprova o teste em vez de
        // prender a bateria num laço sem fim (a mutação R8 prendeu duas rodadas).
        for _ in 0..=MUDANCAS_COMUNS {
            if l.estado().mudancas_restantes(&g.conta).unwrap() == 0 {
                return;
            }
            let p = l.ponta(g);
            let falsa = [200u8.wrapping_add(p.0 as u8); 32];
            l.eventos.push(aceitar_em(g, p, vec![falsa]));
        }
        panic!("as {MUDANCAS_COMUNS} mudanças não se gastaram: o aceitar com a citada ausente não vale no guardado");
    }

    /// Uma passada: o que chegou (`chegou`) sobre o guardado (`l`); o que vale e é novo passa a ser guardado. Devolve o
    /// estado da passada.
    fn passada(l: &mut Loja, chegou: &[Evento]) -> EstadoDasContas {
        let ja: BTreeSet<Resumo> = l.eventos.iter().map(Evento::resumo).collect();
        let novos: Vec<Evento> = chegou.iter().filter(|e| !ja.contains(&e.resumo())).cloned().collect();
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[], &novos);
        let (_, boas) = e.copias_que_valem(&l.raiz, &[], &novos);
        let boas: Vec<Evento> = boas.into_iter().cloned().collect();
        l.eventos.extend(boas);
        e
    }

    /// 010 (T015, §5.6 item 7; doc 23 §4.3): G1 passa 54 a G2; antes do aceitar, G2 não cria com elas; depois, cria.
    #[test]
    fn t015_passar_e_aceitar() {
        let (mut l, ana) = criar_loja();
        let p = l.ponta(&ana);
        let bia = l.criar_com(&ana, BIA, p, 2, false);
        let pass = passar(&mut l, &ana, bia.conta, 54);
        assert_eq!(l.estado().saldo_da_ponta(&ana.conta), Some(60 - 54), "quem passa perde as vagas");
        let pb = l.ponta(&bia);
        let antes = l.criar_com(&bia, CAIO, pb, 50, false);
        assert!(l.estado().conta(&antes.conta).is_none(), "antes do aceitar, a Bia só tem 2");
        l.criacoes.pop();
        l.eventos.pop();
        let a = aceitar_em(&bia, pb, vec![pass.resumo()]);
        l.eventos.push(a.clone());
        assert_eq!(l.estado().saldo(&bia.conta, &a.resumo()), Some(56), "2 + 54");
        let pb = l.ponta(&bia);
        let depois = l.criar_com(&bia, CAIO, pb, 50, false);
        let e = l.estado();
        assert!(e.conta(&depois.conta).is_some(), "depois do aceitar, cria");
        assert_eq!(e.saldo_da_ponta(&bia.conta), Some(56 - 51));
    }

    /// 010 (T015, §5.6 item 8): o segundo aceitar da mesma passagem, no mesmo caminho, não soma; num ramo irmão, soma (é
    /// pela corrente de quem aceita).
    #[test]
    fn t015_o_segundo_aceitar_da_mesma_passagem_nao_conta() {
        let (mut l, ana) = criar_loja();
        let p = l.ponta(&ana);
        let bia = l.criar_com(&ana, BIA, p, 2, false);
        let pass = passar(&mut l, &ana, bia.conta, 10);
        let pb = l.ponta(&bia);
        let a1 = aceitar_em(&bia, pb, vec![pass.resumo()]);
        // O irmão, na mesma posição: cita a mesma passagem e mais uma que não existe (ignorada no guardado).
        let irmao = aceitar_em(&bia, pb, vec![pass.resumo(), [9; 32]]);
        let a2 = aceitar_em(&bia, (a1.posicao, a1.resumo()), vec![pass.resumo()]);
        l.eventos.extend([a1.clone(), irmao.clone(), a2.clone()]);
        let e = l.estado();
        assert_eq!(e.saldo(&bia.conta, &a1.resumo()), Some(12));
        assert_eq!(e.saldo(&bia.conta, &irmao.resumo()), Some(12), "no ramo irmão, soma");
        assert_eq!(e.saldo(&bia.conta, &a2.resumo()), Some(12), "no mesmo caminho, não soma de novo");
    }

    /// 010 (T015, §5.6 item 9; doc 23 §4.3): receber passagens não gasta mudança de quem recebe; o aceitar de 8 citações
    /// gasta uma só.
    #[test]
    fn t015_receber_passagens_nao_gasta_mudanca_de_quem_recebe() {
        let (mut l, ana) = criar_loja();
        let p = l.ponta(&ana);
        let bia = l.criar_com(&ana, BIA, p, 2, false);
        let antes = l.estado().mudancas_restantes(&bia.conta);
        let passagens: Vec<Resumo> = (0..18).map(|_| passar(&mut l, &ana, bia.conta, 1).resumo()).collect();
        assert_eq!(l.estado().mudancas_restantes(&bia.conta), antes, "18 passagens recebidas: nenhuma mudança da Bia");
        let pb = l.ponta(&bia);
        let a = aceitar_em(&bia, pb, passagens[..8].to_vec());
        l.eventos.push(a.clone());
        let e = l.estado();
        assert_eq!(e.mudancas_restantes(&bia.conta), antes.map(|m| m - 1), "o aceitar de 8 é uma mudança só");
        assert_eq!(e.saldo(&bia.conta, &a.resumo()), Some(2 + 8));
    }

    /// Uma loja com Ana, a Bia (2 vagas) e o Caio (30 vagas, com as 20 mudanças gastas), e as passagens para a Bia.
    struct Cenario {
        l: Loja,
        ana: Gerente,
        bia: Gerente,
        caio: Gerente,
    }

    fn cenario() -> Cenario {
        let (mut l, ana) = criar_loja();
        let p = l.ponta(&ana);
        let bia = l.criar_com(&ana, BIA, p, 2, false);
        let p = l.ponta(&ana);
        let caio = l.criar_com(&ana, CAIO, p, 30, false);
        encher(&mut l, &caio);
        Cenario { l, ana, bia, caio }
    }

    /// 010 (T015, §5.6 itens 10, 11 e 12; M-2, M-8): o aceitar com 8 citações (uma para outra conta, uma recusada por
    /// teto, uma ausente que chega depois). Com a ausente, o aceitar novo espera (não vale, não é guardado e não é
    /// recusado); quando ela chega, ele vale e só as boas somam. Guardado, ele não sai do estado na passada seguinte
    /// (com nada novo, e com a passagem recusada chegando de novo), e o cálculo só do guardado dá o mesmo saldo.
    #[test]
    fn t015_o_aceitar_com_oito_citacoes_e_o_guardado_fechado() {
        let Cenario { mut l, ana, bia, caio } = cenario();
        let p1 = passar(&mut l, &ana, bia.conta, 3);
        let p2 = passar(&mut l, &ana, bia.conta, 4);
        let outra = passar(&mut l, &ana, caio.conta, 5);
        let p3 = passar(&mut l, &ana, bia.conta, 1);
        let p4 = passar(&mut l, &ana, bia.conta, 1);
        let p5 = passar(&mut l, &ana, bia.conta, 1);
        // A ausente: fica fora do guardado até a 2ª passada.
        let ausente = passar(&mut l, &ana, bia.conta, 6);
        l.eventos.pop();
        // A recusada por teto: o Caio não tem mais mudanças.
        let pc = l.ponta(&caio);
        let teto = evento(&caio, pc, CorpoEvento::PassarVagas(PassarVagas { para: bia.conta, vagas: 2 }));
        let pb = l.ponta(&bia);
        let citadas = vec![p1.resumo(), p2.resumo(), outra.resumo(), p3.resumo(), p4.resumo(), p5.resumo()];
        let mut todas = citadas.clone();
        todas.extend([teto.resumo(), ausente.resumo()]);
        let a = aceitar_em(&bia, pb, todas);
        // 1ª passada: chegam o aceitar e a do teto, sem a ausente. O aceitar espera.
        let e = passada(&mut l, &[teto.clone(), a.clone()]);
        assert_eq!(e.recusados_teto, vec![teto.resumo()]);
        assert!(e.passagens_recusadas.contains(&teto.resumo()), "a do teto é recusada pelo conteúdo");
        assert!(!e.conta(&bia.conta).unwrap().nos.contains_key(&a.resumo()), "o aceitar não vale");
        assert!(!e.eventos_recusados.iter().any(|(r, _)| *r == a.resumo()), "e não é recusado");
        assert_eq!(e.esperando, 1);
        assert!(!l.eventos.iter().any(|g| g.resumo() == a.resumo()), "nem guardado");
        // 2ª passada: chega a ausente, com o aceitar e a do teto de novo. O aceitar vale; só as boas somam.
        let e = passada(&mut l, &[teto.clone(), a.clone(), ausente.clone()]);
        let saldo = 2 + 3 + 4 + 1 + 1 + 1 + 6;
        assert_eq!(e.saldo(&bia.conta, &a.resumo()), Some(saldo), "a de outra conta e a do teto não somam");
        assert!(l.eventos.iter().any(|g| g.resumo() == a.resumo()), "o aceitar foi guardado");
        // 3ª passada, sem nada novo; 4ª, com a do teto chegando de novo: o aceitar guardado fica, com o mesmo saldo.
        for chegou in [vec![], vec![teto.clone()]] {
            let e = passada(&mut l, &chegou);
            assert_eq!(e.saldo(&bia.conta, &a.resumo()), Some(saldo));
        }
        // O banco reaberto (o cálculo só do guardado) dá o mesmo.
        assert_eq!(l.estado().saldo(&bia.conta, &a.resumo()), Some(saldo));
    }

    /// 010 (T015, §5.6 item 13; M-2, M-6): um aceitar que cita 3 passagens de 3 contas, uma delas recusada por teto. Em
    /// todas as ordens de chegada, um item novo por passada (e o "servidor" reenviando tudo o que já chegou), o estado
    /// final é o mesmo, e o aceitar vale com as duas boas.
    #[test]
    fn t015_a_fila_com_varias_dependencias() {
        let Cenario { mut l, ana, bia, caio } = cenario();
        let p = l.ponta(&ana);
        let davi = l.criar_com(&ana, "0193a1b2-c3d4-7e5f-8a9b-000000000004", p, 10, false);
        let p_ana = evento(&ana, l.ponta(&ana), CorpoEvento::PassarVagas(PassarVagas { para: bia.conta, vagas: 5 }));
        let p_davi = evento(&davi, l.ponta(&davi), CorpoEvento::PassarVagas(PassarVagas { para: bia.conta, vagas: 7 }));
        let p_teto = evento(&caio, l.ponta(&caio), CorpoEvento::PassarVagas(PassarVagas { para: bia.conta, vagas: 2 }));
        let a = aceitar_em(&bia, l.ponta(&bia), vec![p_ana.resumo(), p_davi.resumo(), p_teto.resumo()]);
        let itens = [p_ana, p_davi, p_teto, a.clone()];
        let base = (l.criacoes.clone(), l.eventos.clone());
        let mut ordens = Vec::new();
        permutacoes(&mut (0..4).collect::<Vec<_>>(), 0, &mut ordens);
        let mut finais = Vec::new();
        for o in &ordens {
            l.criacoes = base.0.clone();
            l.eventos = base.1.clone();
            let mut chegou = Vec::new();
            for &i in o {
                chegou.push(itens[i].clone());
                passada(&mut l, &chegou);
            }
            let e = l.estado();
            assert_eq!(e.saldo(&bia.conta, &a.resumo()), Some(2 + 5 + 7), "ordem {o:?}");
            finais.push(e);
        }
        assert!(finais.windows(2).all(|w| w[0] == w[1]), "o estado final é o mesmo em todas as ordens");
    }

    /// 010 (T015, §5.6 item 13d; M-8): o aceitar A (que cita P) e a criação C (da Bia, que só cabe com as vagas de P)
    /// chegam sem P: não valem, não são guardados e não vão à memória. Com a cópia de P de assinatura ruim, também
    /// esperam (a assinatura ruim não libera). Quando P chega, tudo vale, igual à ordem P, A, C.
    #[test]
    fn t015_a_citada_ausente_segura_o_aceitar() {
        let (mut l, ana) = criar_loja();
        let p = l.ponta(&ana);
        let bia = l.criar_com(&ana, BIA, p, 2, false);
        let pass = evento(&ana, l.ponta(&ana), CorpoEvento::PassarVagas(PassarVagas { para: bia.conta, vagas: 20 }));
        let mut falsa = pass.clone();
        falsa.assinatura[0] ^= 1;
        let a = aceitar_em(&bia, l.ponta(&bia), vec![pass.resumo()]);
        let base_c = l.criacoes.len();
        let c = l.criar_com(&bia, CAIO, (a.posicao, a.resumo()), 10, false);
        let criacao_c = l.criacoes.remove(base_c);
        let evento_c = l.eventos.pop().unwrap();
        let guardado = (l.criacoes.clone(), l.eventos.clone());
        for com_falsa in [false, true] {
            let mut novos = vec![a.clone(), evento_c.clone()];
            if com_falsa {
                novos.push(falsa.clone());
            }
            let e = EstadoDasContas::calcular_com_novos(
                &l.raiz,
                &guardado.0,
                &guardado.1,
                std::slice::from_ref(&criacao_c),
                &novos,
            );
            assert!(!e.conta(&bia.conta).unwrap().nos.contains_key(&a.resumo()), "A espera");
            assert!(e.conta(&c.conta).is_none(), "C espera");
            assert!(!e.eventos_recusados.iter().any(|(r, _)| *r == a.resumo()), "A não vai à memória");
            assert!(!e.criacoes_recusadas.iter().any(|(id, _)| *id == c.conta), "C não vai à memória");
            assert!(!e.passagens_recusadas.contains(&pass.resumo()), "a cópia falsa não libera a citação");
        }
        // P chega, com A e C: tudo vale, igual à ordem P, A, C.
        let e = EstadoDasContas::calcular_com_novos(
            &l.raiz,
            &guardado.0,
            &guardado.1,
            std::slice::from_ref(&criacao_c),
            &[pass.clone(), a.clone(), evento_c.clone()],
        );
        assert!(e.conta(&c.conta).is_some());
        assert_eq!(e.saldo(&bia.conta, &a.resumo()), Some(22));
        let mut cs = guardado.0.clone();
        cs.push(criacao_c);
        let mut es = guardado.1.clone();
        es.extend([pass, a, evento_c]);
        assert_eq!(e.contas, EstadoDasContas::calcular(&l.raiz, &cs, &es).contas);
    }

    /// 010 (T015, §5.6 item 13h; B-36): o aceitar A1 citou P (recusada pelo conteúdo e não guardada); o aceitar A2, mais
    /// adiante no caminho, cita P de novo, e P não veio: A2 não espera por P, e P não soma.
    #[test]
    fn t015_a_ja_citada_ausente_nao_segura() {
        let Cenario { mut l, bia, caio, .. } = cenario();
        let pc = l.ponta(&caio);
        let p = evento(&caio, pc, CorpoEvento::PassarVagas(PassarVagas { para: bia.conta, vagas: 2 }));
        let a1 = aceitar_em(&bia, l.ponta(&bia), vec![p.resumo()]);
        let e = passada(&mut l, &[p.clone(), a1.clone()]);
        assert!(e.passagens_recusadas.contains(&p.resumo()), "P recusada por teto");
        assert_eq!(e.saldo(&bia.conta, &a1.resumo()), Some(2), "A1 vale sem somar P");
        let a2 = aceitar_em(&bia, (a1.posicao, a1.resumo()), vec![p.resumo()]);
        let e = passada(&mut l, std::slice::from_ref(&a2));
        assert_eq!(e.saldo(&bia.conta, &a2.resumo()), Some(2), "A2 não espera por P (já citada) e não soma");
        assert_eq!(e.esperando, 0);
    }

    /// 010 (T015, §5.6 item 20): as mesmas criações, passagens e aceites em qualquer ordem dão o mesmo estado (todas as
    /// ordens das criações com todas as dos eventos).
    #[test]
    fn t015_as_mesmas_criacoes_e_passagens_em_ordens_opostas() {
        let (mut l, ana) = criar_loja();
        let p = l.ponta(&ana);
        let bia = l.criar_com(&ana, BIA, p, 2, false);
        let pass = passar(&mut l, &ana, bia.conta, 5);
        let a = aceitar_em(&bia, l.ponta(&bia), vec![pass.resumo()]);
        l.eventos.push(a.clone());
        let p = l.ponta(&bia);
        let caio = l.criar_com(&bia, CAIO, p, 3, false);
        let esperado = l.estado();
        assert!(esperado.conta(&caio.conta).is_some(), "o Caio só cabe com as vagas aceitas");
        assert_eq!(esperado.saldo_da_ponta(&bia.conta), Some(2 + 5 - 4));
        let mut oc = Vec::new();
        permutacoes(&mut (0..l.criacoes.len()).collect::<Vec<_>>(), 0, &mut oc);
        let mut oe = Vec::new();
        permutacoes(&mut (0..l.eventos.len()).collect::<Vec<_>>(), 0, &mut oe);
        for o in &oc {
            for p in &oe {
                let cs: Vec<Criacao> = o.iter().map(|&i| l.criacoes[i].clone()).collect();
                let es: Vec<Evento> = p.iter().map(|&i| l.eventos[i].clone()).collect();
                assert_eq!(EstadoDasContas::calcular(&l.raiz, &cs, &es), esperado);
            }
        }
    }

    /// 010 (T015, §5.6 item 16, o cálculo; B-7): Y assina um aceitar citando uma passagem para X: a citação não soma
    /// para Y nem para X.
    #[test]
    fn t015_so_o_titular_aceita_no_calculo() {
        let (mut l, ana) = criar_loja();
        let p = l.ponta(&ana);
        let bia = l.criar_com(&ana, BIA, p, 2, false);
        let p = l.ponta(&ana);
        let caio = l.criar_com(&ana, CAIO, p, 2, false);
        let pass = passar(&mut l, &ana, bia.conta, 10);
        // O Caio "aceita" a passagem que é da Bia.
        let errado = aceitar_em(&caio, l.ponta(&caio), vec![pass.resumo()]);
        l.eventos.push(errado.clone());
        let e = l.estado();
        assert_eq!(e.saldo(&caio.conta, &errado.resumo()), Some(2), "não soma para o Caio");
        assert_eq!(e.saldo_da_ponta(&bia.conta), Some(2), "nem para a Bia (só o aceitar dela soma)");
        // E a Bia ainda pode aceitar a dela (a citação do Caio é de outro caminho).
        let certo = aceitar_em(&bia, l.ponta(&bia), vec![pass.resumo()]);
        l.eventos.push(certo.clone());
        assert_eq!(l.estado().saldo(&bia.conta, &certo.resumo()), Some(12));
    }

    /// 010 (T015, parecer 48, A-1): dois aceitares guardados em cadeia, em que a citada do segundo (P') só vale depois
    /// do primeiro. O primeiro (A_k) cita uma passagem P'' que foi recusada por teto e não está guardada. Numa passada
    /// única tudo vale, inclusive a Eva, que o Davi cria com a vaga de P'. O cálculo do guardado (sem P'') tem de dar o
    /// mesmo estado: antes do conserto, o fecho de todos juntos tratava P' como ausente, e a Eva saía do estado.
    #[test]
    fn t015_dois_aceitares_guardados_em_cadeia() {
        let Cenario { mut l, ana, bia, caio } = cenario();
        let p = l.ponta(&ana);
        let davi = l.criar_com(&ana, &usuario(4), p, 10, false);
        assert_eq!(l.estado().saldo_da_ponta(&davi.conta), Some(10));
        // A chegada: P'' (do Caio, sem mudanças: teto), A_k, P', A_{k+1} e a Eva.
        let p2 = evento(&caio, l.ponta(&caio), CorpoEvento::PassarVagas(PassarVagas { para: bia.conta, vagas: 1 }));
        let ak = aceitar_em(&bia, l.ponta(&bia), vec![p2.resumo()]);
        let p1 = PassarVagas { para: davi.conta, vagas: 1 };
        let p1 = evento(&bia, (ak.posicao, ak.resumo()), CorpoEvento::PassarVagas(p1));
        let ak1 = aceitar_em(&davi, l.ponta(&davi), vec![p1.resumo()]);
        let mut tmp = l.clone();
        tmp.criar_com(&davi, &usuario(5), (ak1.posicao, ak1.resumo()), 10, false);
        let eva = tmp.criacoes.last().unwrap().clone();
        let cad_eva = tmp.eventos.last().unwrap().clone();
        let novos = vec![p2.clone(), ak.clone(), p1.clone(), ak1.clone(), cad_eva];
        let e1 =
            EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, std::slice::from_ref(&eva), &novos);
        assert!(e1.recusados_teto.contains(&p2.resumo()), "P'' recusada por teto");
        assert!(e1.conta(&eva.id()).is_some(), "na passada única, a Eva vale");
        assert_eq!(e1.saldo(&davi.conta, &ak1.resumo()), Some(11));
        // Guardar o que vale, e recalcular só o guardado.
        let novas = [eva.clone()];
        let (cs, es) = e1.copias_que_valem(&l.raiz, &novas, &novos);
        assert!(!es.iter().any(|e| e.resumo() == p2.resumo()), "P'' não é guardada");
        l.criacoes.extend(cs.into_iter().cloned());
        l.eventos.extend(es.into_iter().cloned());
        let puro = l.estado();
        assert!(puro.conta(&eva.id()).is_some(), "o guardado recalculado mantém a Eva (M-2)");
        assert_eq!(puro.saldo(&davi.conta, &ak1.resumo()), Some(11), "e o aceitar de P' continua somando");
        assert_eq!(puro.contas, e1.contas, "o mesmo estado da passada única");
        // Uma passada sem nada novo não muda nada.
        let e2 = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[], &[]);
        assert_eq!(e2.contas, puro.contas);
    }

    /// 010 (T022, P2; pareceres 54 B-2 e 56 B-4, emenda do 87 M-1): a carga do fecho forçado. A Bia tem `candidatos`
    /// aceitares **guardados** em corrente; cada um cita uma passagem do Caio que chega nesta entrada e nunca se resolve
    /// (o anterior dela não existe). O resto da entrada, até `itens`, são outras passagens do Caio à espera. Cada aceitar
    /// fica segurado, e o fecho solta um por volta: são `candidatos` voltas, cada uma O(espera). Devolve o tempo do
    /// cálculo e confere que tudo vale, na ordem dada e na inversa, com o mesmo estado.
    fn carga_do_fecho(candidatos: usize, itens: usize) -> std::time::Duration {
        let Cenario { l, ana: _, bia, caio } = cenario();
        let presa = |k: usize| {
            let mut anterior = [0xA5u8; 32];
            anterior[..8].copy_from_slice(&(k as u64).to_le_bytes());
            evento(&caio, (7, anterior), CorpoEvento::PassarVagas(PassarVagas { para: bia.conta, vagas: 1 }))
        };
        let mut aceitares = Vec::with_capacity(candidatos);
        let mut novos = Vec::with_capacity(itens);
        let mut ponta = l.ponta(&bia);
        for k in 0..candidatos {
            let p = presa(k);
            let a = aceitar_em(&bia, ponta, vec![p.resumo()]);
            ponta = (a.posicao, a.resumo());
            novos.push(p);
            aceitares.push(a);
        }
        for k in candidatos..itens.saturating_sub(candidatos) {
            novos.push(presa(k));
        }
        let mut guardados = l.eventos.clone();
        guardados.extend(aceitares.iter().cloned());
        let t = std::time::Instant::now();
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &guardados, &[], &novos);
        let gasto = t.elapsed();
        let bia_conta = e.conta(&bia.conta).expect("a Bia");
        assert!(
            aceitares.iter().all(|a| bia_conta.nos.contains_key(&a.resumo())),
            "todos os aceitares guardados valem"
        );
        assert_eq!(e.esperando, novos.len(), "as passagens presas continuam à espera");
        let mut ao_contrario = guardados.clone();
        ao_contrario.reverse();
        let mut novos_ao_contrario = novos.clone();
        novos_ao_contrario.reverse();
        let e2 = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &ao_contrario, &[], &novos_ao_contrario);
        assert_eq!(e2.contas, e.contas, "o mesmo estado na ordem inversa");
        eprintln!(
            "FECHO FORÇADO: {candidatos} candidatos, {} itens na entrada ({} guardados): {gasto:?}",
            guardados.len() + novos.len(),
            guardados.len()
        );
        gasto
    }

    /// A variante reduzida da carga (B-3 da emenda do 87): a mesma estrutura, pequena, na lib.
    #[test]
    fn t022_o_fecho_forcado_pequeno() {
        carga_do_fecho(60, 300);
    }

    /// A carga medida (`--ignored`, sozinha, sem outra coisa rodando): a forma alcançável (80 contas × 20 mudanças =
    /// 1.600 candidatos, numa corrente só, o resto da entrada até 20 mil itens à espera) decide; a sintética (10 mil
    /// candidatos, "teto inatingível pelo ingresso") é só registro. Medida de 06/12 (`t022_p2`, com 1.520): 1,17 s em
    /// release e 8,1 s em debug; o teto folgado é 10× a de debug.
    #[test]
    #[ignore]
    fn t022_o_fecho_forcado_com_vinte_mil_itens() {
        let itens = super::super::ingresso::ITENS_MAXIMOS;
        let alcancavel = carga_do_fecho(CONTAS_MAXIMAS * MUDANCAS_COMUNS, itens);
        assert!(alcancavel < std::time::Duration::from_secs(80), "a forma alcançável levou {alcancavel:?}");
        let mut medidas = vec![];
        for n in [1_000, 2_500, 5_000, 10_000] {
            medidas.push((n, carga_do_fecho(n, itens)));
        }
        eprintln!("ALCANÇÁVEL: {alcancavel:?}; SINTÉTICA: {medidas:?}");
    }

    /// 010 (T022, P8; o mutante vivo "fecha o maior" do P2): entre os candidatos prontos, o fecho começa pelo de menor
    /// resumo, e isso decide a disputa do teto da loja. A loja tem 79 contas (a do `t007_oitenta_contas_na_loja` sem
    /// um dos segundos sucessores). `criadores[17]` e `criadores[18]` têm cada um um aceitar guardado, segurado por uma
    /// passagem guardada que nunca se resolve; cada um cria, sobre o próprio aceitar, um sucessor **novo**. Só cabe
    /// uma conta: vale a do aceitar de menor resumo, e a outra é recusada pelo teto, nas duas ordens dos resumos.
    #[test]
    fn t022_o_fecho_pelo_menor_resumo_decide_o_teto() {
        let (mut base, ana) = criar_loja();
        let cad = cadeados_de(&ana.pacote, "senha", None);
        let mut criadores = vec![];
        for i in 0..19 {
            criadores.push(base.criar_conta(&ana, &format!("0193a1b2-c3d4-7e5f-8a9b-1000000000{i:02}"), &cad));
        }
        let mut n = 1 + 19;
        for (k, g) in criadores.iter().enumerate() {
            for (j, sucessor) in [false, false, true].into_iter().chain((k < 2).then_some(true)).enumerate() {
                base.criar_conta_com(g, &format!("0193a1b2-c3d4-7e5f-8a9b-2{:05}{j:06}", n), &cad, 0, sucessor);
                n += 1;
            }
        }
        assert_eq!(base.estado().contas.len(), CONTAS_MAXIMAS - 1);
        let (g1, g2) = (&criadores[17], &criadores[18]);
        let nunca = |para: &Gerente, b: u8| {
            evento(&ana, (60, [b; 32]), CorpoEvento::PassarVagas(PassarVagas { para: para.conta, vagas: 1 }))
        };
        let (n1, n2) = (nunca(g1, 0x61), nunca(g2, 0x62));
        base.eventos.extend([n1.clone(), n2.clone()]);
        // Os resumos variam com as chaves, sorteadas a cada rodada: os dois aceitares vêm de 200 candidatos cada (só a
        // data muda), e o par sai das pontas (par_na_ordem).
        let candidatos = |g: &Gerente, passagem: &Evento, hora: u32| {
            let ponta = base.ponta(g);
            (0..200)
                .map(|i| {
                    let quando = format!("2026-12-06T{hora}:{:02}:{:02}Z", i / 60, i % 60);
                    evento_em(g, ponta, aceitar_corpo(vec![passagem.resumo()]), &quando)
                })
                .collect::<Vec<_>>()
        };
        let (a1s, a2s) = (candidatos(g1, &n1, 11), candidatos(g2, &n2, 12));
        for a1_primeiro in [true, false] {
            let (a1, a2) = par_na_ordem(&a1s, &a2s, Evento::resumo, a1_primeiro)
                .expect("um par na ordem pedida (falharia só com chance de 1 em 10^119)");
            let mut l = base.clone();
            l.eventos.extend([a1.clone(), a2.clone()]);
            assert_eq!(l.estado().contas.len(), CONTAS_MAXIMAS - 1, "os aceitares fecham e não criam conta");
            let x1 = l.criar_conta_com(g1, "0193a1b2-c3d4-7e5f-8a9b-300000000001", &cad, 0, true);
            let x2 = l.criar_conta_com(g2, "0193a1b2-c3d4-7e5f-8a9b-300000000002", &cad, 0, true);
            let novas = l.criacoes.split_off(l.criacoes.len() - 2);
            l.eventos.truncate(l.eventos.len() - 2);
            assert_eq!(novas[0].criador_anterior, a1.resumo(), "o sucessor de g1 vem logo depois do aceitar");
            assert_eq!(novas[1].criador_anterior, a2.resumo(), "o sucessor de g2 vem logo depois do aceitar");
            let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &novas, &[]);
            assert_eq!(e.contas.len(), CONTAS_MAXIMAS, "só uma cabe ({a1_primeiro})");
            let (vale, fora) = if a1_primeiro { (&x1, &x2) } else { (&x2, &x1) };
            assert!(e.conta(&vale.conta).is_some(), "vale a do aceitar de menor resumo ({a1_primeiro})");
            assert_eq!(e.recusados_teto, vec![fora.conta], "a outra fica fora pelo teto ({a1_primeiro})");
        }
    }

    /// O par (do lado 1, do lado 2) cuja ordem das chaves é a pedida: o menor de um lado com o maior do outro. Falha só
    /// se todos os de um lado ficarem do lado errado de todos os do outro. Antes, o candidato do lado 2 era um só: com
    /// o resumo dele perto de uma ponta, nenhum dos 200 do lado 1 servia (cerca de 1 rodada em 100; a r25 de 15/12).
    fn par_na_ordem<T: Clone, K: Ord>(
        lado1: &[T],
        lado2: &[T],
        chave: impl Fn(&T) -> K,
        primeiro_menor: bool,
    ) -> Option<(T, T)> {
        let menor = |v: &[T]| v.iter().min_by_key(|x| chave(x)).cloned();
        let maior = |v: &[T]| v.iter().max_by_key(|x| chave(x)).cloned();
        let (x, y) = if primeiro_menor { (menor(lado1)?, maior(lado2)?) } else { (maior(lado1)?, menor(lado2)?) };
        ((chave(&x) < chave(&y)) == primeiro_menor).then_some((x, y))
    }

    /// A escolha do par acha a ordem pedida quando ela existe, também com o primeiro do lado 2 numa ponta (o caso em que
    /// a busca antiga, com um candidato só do lado 2, não achava nada), e diz que não há quando não há.
    #[test]
    fn t022_o_par_na_ordem_sai_das_pontas() {
        let id = |x: &u8| *x;
        assert_eq!(par_na_ordem(&[5, 6, 7], &[1, 9], id, true), Some((5, 9)));
        assert_eq!(par_na_ordem(&[5, 6, 7], &[9, 1], id, false), Some((7, 1)));
        assert_eq!(par_na_ordem(&[5, 6, 7], &[1, 2], id, true), None);
        assert_eq!(par_na_ordem(&[5, 6, 7], &[8, 9], id, false), None);
        assert_eq!(par_na_ordem(&[], &[1], id, true), None);
    }

    /// Um evento de `g` com a data dada (para variar o resumo).
    fn evento_em(g: &Gerente, ponta: (u32, Resumo), corpo: CorpoEvento, quando: &str) -> Evento {
        Evento::assinar(&g.pacote.par_conta().unwrap(), g.conta, ponta, corpo, quando)
    }

    fn aceitar_corpo(mut passagens: Vec<Resumo>) -> CorpoEvento {
        passagens.sort_unstable();
        CorpoEvento::AceitarVagas(AceitarVagas { passagens })
    }

    /// 010 (T015, mutação R10; B-36): a criação herda as citadas do caminho do criador. A Bia aceita P, cria uma conta e
    /// cita P de novo: o segundo aceitar não soma.
    #[test]
    fn t015_a_criacao_herda_as_citadas() {
        let Cenario { mut l, ana, bia, caio: _ } = cenario();
        let p = passar(&mut l, &ana, bia.conta, 5);
        let a1 = aceitar_em(&bia, l.ponta(&bia), vec![p.resumo()]);
        l.eventos.push(a1.clone());
        assert_eq!(l.estado().saldo(&bia.conta, &a1.resumo()), Some(7));
        let ponta = l.ponta(&bia);
        l.criar_com(&bia, &usuario(9), ponta, 0, false);
        let a2 = aceitar_em(&bia, l.ponta(&bia), vec![p.resumo()]);
        l.eventos.push(a2.clone());
        assert_eq!(l.estado().saldo(&bia.conta, &a2.resumo()), Some(6), "7 − 1 da criação, e P não soma de novo");
    }

    /// 010 (T015, mutação R12): o aceitar guardado segurado por duas citadas que estão na entrada e nunca se resolvem
    /// (as anteriores delas não existem) é fechado e vale; as inscrições que sobraram dele não contam como espera: só as
    /// duas passagens esperam.
    #[test]
    fn t015_as_inscricoes_que_sobram_nao_contam() {
        let Cenario { mut l, ana, bia, caio: _ } = cenario();
        let para_bia = || CorpoEvento::PassarVagas(PassarVagas { para: bia.conta, vagas: 1 });
        let p1 = evento(&ana, (50, [0x51; 32]), para_bia());
        let p2 = evento(&ana, (50, [0x52; 32]), para_bia());
        let a = aceitar_em(&bia, l.ponta(&bia), vec![p1.resumo(), p2.resumo()]);
        l.eventos.extend([p1, p2, a.clone()]);
        let e = l.estado();
        assert!(e.conta(&bia.conta).unwrap().nos.contains_key(&a.resumo()), "o guardado fecha e vale");
        assert_eq!(e.esperando, 2, "só as duas passagens");
    }

    /// 010 (T015, mutações A3 e R13; parecer 50, M-1): dois aceitares guardados segurados por citadas que estão na
    /// entrada, em que a citada de um só se resolve depois do fecho do outro. O fecho é um por vez e escolhe pela
    /// dependência (primeiro o que tem as citadas mortas), e não pelo resumo: o resultado é o mesmo nas duas ordens dos
    /// resumos.
    /// - (A3) A_k (Bia) cita P'' (do Caio, que nunca se resolve); P' (Bia → Davi) vem depois de A_k; A_{k+1} (Davi)
    ///   cita P'. O A_k fecha primeiro, P' vale, e A_{k+1} a soma: a Eva (10 vagas) vale.
    /// - (R13) A (Bia) cita P (do Caio, depois de B); B (Caio) cita Q (que nunca se resolve). O B fecha primeiro, P
    ///   vale, e A a soma.
    #[test]
    fn t015_o_fecho_um_por_vez_pela_dependencia() {
        use std::cmp::Ordering::{Greater, Less};

        // As ordens abaixo são propriedades destes corpos assinados.
        let par = |n| Ed25519KeyPair::from_seed_unchecked(&[n; 32]).unwrap();
        let (loja, ana, bia, caio, davi, eva) = (par(1), par(2), par(3), par(86), par(5), par(6));
        // O cálculo só confere o resumo dos cadeados. Estes bytes servem de entrada fixa.
        let mut lacre = [0; loja::TAMANHO_CADEADO];
        lacre[0] = loja::VERSAO_CADEADO;
        let cadeados = Cadeados::novo(vec![(Finalidade::Senha, loja::Cadeado(lacre))]).unwrap();
        let criar = |chave: &Ed25519KeyPair, criador: Option<Criador<'_>>, usuario: &str, vagas| {
            let c = Criacao::assinar(
                &loja,
                chave,
                criador.as_ref(),
                LOJA,
                usuario,
                vagas,
                false,
                NENHUM,
                cadeados.resumo(),
                DATA,
            );
            let id = c.id();
            let e = Evento::assinar(chave, id, (0, id), CorpoEvento::Cadeados(cadeados.clone()), DATA);
            (c, e)
        };
        let ponta = |e: &Evento| (e.posicao, e.resumo());
        let passar = |chave: &Ed25519KeyPair, conta, anterior, para, vagas| {
            Evento::assinar(chave, conta, anterior, CorpoEvento::PassarVagas(PassarVagas { para, vagas }), DATA)
        };
        let aceitar = |chave: &Ed25519KeyPair, conta, anterior, passagem, quando: &str| {
            Evento::assinar(chave, conta, anterior, aceitar_corpo(vec![passagem]), quando)
        };

        let (c, e) = criar(&ana, None, ANA, 0);
        let ana_id = c.id();
        let raiz = LinhaRaiz::assinar(&loja, LOJA, ana_id, [7; 32], DATA);
        let mut ponta_ana = ponta(&e);
        let mut base = Loja { raiz, criacoes: vec![c], eventos: vec![e] };
        let [bia_id, caio_id] = [(&bia, BIA, 2), (&caio, CAIO, 30)].map(|(chave, usuario, vagas)| {
            let criador = Criador { par: &ana, conta: ana_id, ponta: ponta_ana };
            let (c, e) = criar(chave, Some(criador), usuario, vagas);
            let id = c.id();
            ponta_ana = (c.criador_posicao, id);
            base.criacoes.push(c);
            base.eventos.push(e);
            id
        });
        let estado = base.estado();
        let ponta_bia = estado.ponta(&bia_id).unwrap();
        let mut ponta_caio = estado.ponta(&caio_id).unwrap();
        // Como em encher(), o primeiro cadeado já ocupa uma das 20 mudanças.
        for posicao in 1..MUDANCAS_COMUNS {
            let falso = [200u8.wrapping_add(posicao as u8); 32];
            let e = aceitar(&caio, caio_id, ponta_caio, falso, DATA);
            ponta_caio = ponta(&e);
            base.eventos.push(e);
        }

        let criador = Criador { par: &ana, conta: ana_id, ponta: ponta_ana };
        let (c, e) = criar(&davi, Some(criador), &usuario(4), 10);
        let (davi_id, ponta_davi) = (c.id(), ponta(&e));
        let mut base_a3 = base.clone();
        base_a3.criacoes.push(c);
        base_a3.eventos.push(e);
        let nunca = passar(&caio, caio_id, (60, [0x61; 32]), bia_id, 1);
        for (quando, ordem) in [("2026-12-02T15:00:03Z", Less), ("2026-12-02T15:00:00Z", Greater)] {
            let ak = aceitar(&bia, bia_id, ponta_bia, nunca.resumo(), quando);
            let p1 = passar(&bia, bia_id, ponta(&ak), davi_id, 1);
            let ak1 = aceitar(&davi, davi_id, ponta_davi, p1.resumo(), DATA);
            assert_eq!(ak.resumo().cmp(&ak1.resumo()), ordem, "A3: ordem dos resumos");

            let mut l = base_a3.clone();
            l.eventos.extend([nunca.clone(), ak, p1, ak1.clone()]);
            let criador = Criador { par: &davi, conta: davi_id, ponta: ponta(&ak1) };
            let (c, e) = criar(&eva, Some(criador), &usuario(5), 10);
            let eva_id = c.id();
            l.criacoes.push(c);
            l.eventos.push(e);
            let estado = l.estado();
            assert_eq!(estado.saldo(&davi_id, &ak1.resumo()), Some(11), "A_{{k+1}} soma P' ({ordem:?})");
            assert!(estado.conta(&eva_id).is_some(), "a Eva vale ({ordem:?})");
        }

        let q = passar(&ana, ana_id, (70, [0x71; 32]), caio_id, 1);
        let b = aceitar(&caio, caio_id, ponta_caio, q.resumo(), DATA);
        let pc = passar(&caio, caio_id, ponta(&b), bia_id, 3);
        for (quando, ordem) in [("2026-12-02T16:06:14Z", Less), ("2026-12-02T16:00:00Z", Greater)] {
            let a = aceitar(&bia, bia_id, ponta_bia, pc.resumo(), quando);
            assert_eq!(a.resumo().cmp(&b.resumo()), ordem, "R13: ordem dos resumos");

            let mut l = base.clone();
            l.eventos.extend([q.clone(), b.clone(), pc.clone(), a.clone()]);
            let estado = l.estado();
            assert!(estado.conta(&caio_id).unwrap().nos.contains_key(&pc.resumo()), "P vale ({ordem:?})");
            assert_eq!(estado.saldo(&bia_id, &a.resumo()), Some(5), "A soma P ({ordem:?})");
        }
    }

    /// 010 (T015, parecer 54, B-1 e B-5): o fecho pela dependência no cálculo com o que chegou, com um segurado **novo**
    /// no meio, uma criação no caminho e um aceitar com uma citada morta e outra bloqueada.
    /// - Guardados: A_v1 (Bia) cita P' (novo, do Caio, depois de A_n, novo e segurado para sempre); a Bia cria X sobre
    ///   A_v1; P'' (Bia → Davi) vem depois de X; A_v2 (Davi) cita P'' e Q (nova, com o anterior ausente: morta).
    /// - O A_v1 está pronto (o que está abaixo do novo A_n não espera fecho nenhum); o A_v2 não (o P'' está abaixo do
    ///   A_v1, pela criação X). Então o A_v1 fecha primeiro, P'' vale, e o A_v2 a soma, nas duas ordens dos resumos.
    #[test]
    fn t015_o_fecho_com_segurado_novo_e_criacao_no_caminho() {
        use std::cmp::Ordering::{Greater, Less};

        let par = |n| Ed25519KeyPair::from_seed_unchecked(&[n; 32]).unwrap();
        let (loja, ana, bia, caio, davi, x) = (par(1), par(2), par(7), par(37), par(5), par(6));
        // O cálculo usa o formato e o resumo dos cadeados. Estes bytes servem de entrada fixa.
        let mut lacre = [0; loja::TAMANHO_CADEADO];
        lacre[0] = loja::VERSAO_CADEADO;
        let cadeados = Cadeados::novo(vec![(Finalidade::Senha, loja::Cadeado(lacre))]).unwrap();
        let criar = |chave: &Ed25519KeyPair, criador: Option<Criador<'_>>, usuario: &str, vagas| {
            let c = Criacao::assinar(
                &loja,
                chave,
                criador.as_ref(),
                LOJA,
                usuario,
                vagas,
                false,
                NENHUM,
                cadeados.resumo(),
                DATA,
            );
            let id = c.id();
            let e = Evento::assinar(chave, id, (0, id), CorpoEvento::Cadeados(cadeados.clone()), DATA);
            (c, e)
        };
        let ponta = |e: &Evento| (e.posicao, e.resumo());
        let passar = |chave: &Ed25519KeyPair, conta, anterior, para| {
            Evento::assinar(chave, conta, anterior, CorpoEvento::PassarVagas(PassarVagas { para, vagas: 1 }), DATA)
        };

        let (c, e) = criar(&ana, None, ANA, 0);
        let ana_id = c.id();
        let raiz = LinhaRaiz::assinar(&loja, LOJA, ana_id, [7; 32], DATA);
        let mut ponta_ana = ponta(&e);
        let mut l = Loja { raiz, criacoes: vec![c], eventos: vec![e] };
        let [bia_id, caio_id, davi_id] =
            [(&bia, BIA, 2), (&caio, CAIO, 30), (&davi, &usuario(4), 2)].map(|(chave, usuario, vagas)| {
                let criador = Criador { par: &ana, conta: ana_id, ponta: ponta_ana };
                let (c, e) = criar(chave, Some(criador), usuario, vagas);
                let id = c.id();
                ponta_ana = (c.criador_posicao, id);
                l.criacoes.push(c);
                l.eventos.push(e);
                id
            });
        let estado = l.estado();
        let ponta_bia = estado.ponta(&bia_id).unwrap();
        let ponta_davi = estado.ponta(&davi_id).unwrap();
        let mut ponta_caio = estado.ponta(&caio_id).unwrap();
        for posicao in 1..MUDANCAS_COMUNS {
            let falsa = [200u8.wrapping_add(posicao as u8); 32];
            let e = Evento::assinar(&caio, caio_id, ponta_caio, aceitar_corpo(vec![falsa]), DATA);
            ponta_caio = ponta(&e);
            l.eventos.push(e);
        }
        assert_eq!(l.estado().mudancas_restantes(&caio_id), Some(0));

        let an = Evento::assinar(&caio, caio_id, ponta_caio, aceitar_corpo(vec![[0xab; 32]]), DATA);
        let p1 = passar(&caio, caio_id, ponta(&an), bia_id);
        let av1 = Evento::assinar(&bia, bia_id, ponta_bia, aceitar_corpo(vec![p1.resumo()]), DATA);
        let criador = Criador { par: &bia, conta: bia_id, ponta: ponta(&av1) };
        let (c, e) = criar(&x, Some(criador), &usuario(6), 0);
        let x_id = c.id();
        let p2 = passar(&bia, bia_id, (c.criador_posicao, x_id), davi_id);
        l.criacoes.push(c);
        l.eventos.extend([av1.clone(), e, p2.clone()]);
        let q = passar(&ana, ana_id, (90, [0x91; 32]), davi_id);
        let corpo_av2 = aceitar_corpo(vec![p2.resumo(), q.resumo()]);
        let assinar_av2 = |quando: &str| Evento::assinar(&davi, davi_id, ponta_davi, corpo_av2.clone(), quando);
        let an_id = an.resumo();
        let novos = [an, p1, q];

        let mut ordens_visitadas = Vec::new();
        for (quando, ordem) in [("2026-12-03T01:10:29Z", Less), ("2026-12-03T01:00:00Z", Greater)] {
            let av2 = assinar_av2(quando);
            let ordem_observada = av2.resumo().cmp(&av1.resumo());
            assert_eq!(ordem_observada, ordem, "ordem dos resumos");
            let mut guardados = l.eventos.clone();
            guardados.push(av2.clone());
            let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &guardados, &[], &novos);
            assert_eq!(e.saldo(&caio_id, &an_id), None, "A_n continua segurado ({ordem:?})");
            assert!(e.conta(&x_id).is_some(), "X vale ({ordem:?})");
            assert!(e.conta(&bia_id).unwrap().nos.contains_key(&p2.resumo()), "P'' vale ({ordem:?})");
            assert_eq!(e.saldo(&davi_id, &av2.resumo()), Some(2 + 1), "A_v2 soma P'' ({ordem:?})");
            ordens_visitadas.push(ordem_observada);
        }
        assert_eq!(ordens_visitadas, [Less, Greater], "ordens de fecho visitadas");
    }

    /// 010 (T015, parecer 50, B-2): o aceitar que cita o id de uma criação (a da própria Bia) não fica segurado: a
    /// criação nunca vira passagem.
    #[test]
    fn t015_o_aceitar_que_cita_uma_criacao() {
        let Cenario { l, ana: _, bia, caio: _ } = cenario();
        let ponta = l.ponta(&bia);
        let novos = [aceitar_em(&bia, ponta, vec![bia.conta])];
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[], &novos);
        assert!(e.conta(&bia.conta).unwrap().nos.contains_key(&novos[0].resumo()), "vale");
        assert_eq!(e.esperando, 0);
    }

    /// 010 (T016, parecer 52, A-1): o aceitar que cita uma saída nunca vale, esteja a saída presente ou não, e assim o
    /// computador P (que tinha a S4 quando o aceitar chegou, e depois a perdeu para a S1) e o R (que recebe o registro
    /// do P, sem a S4) acabam iguais. Antes, o P guardava o aceitar (a S4, avaliada antes, era "um evento que vale").
    #[test]
    fn t016_o_aceitar_que_cita_uma_saida_nunca_vale() {
        let Cenario { mut l, ana, bia, caio: _ } = cenario();
        let p1 = passar(&mut l, &ana, bia.conta, 5);
        let (s2, s3, s4) = (sair(&bia, 2, 2), sair(&bia, 3, 3), sair(&bia, 4, 4));
        let s1 = sair(&bia, 1, 1);
        let a = aceitar_em(&bia, l.ponta(&bia), vec![p1.resumo(), s4.resumo()]);
        // P.
        let mut p = l.clone();
        passada_com_saidas(&mut p, &[s2, s3, s4.clone()]);
        passada_com_saidas(&mut p, std::slice::from_ref(&a));
        passada_com_saidas(&mut p, std::slice::from_ref(&s1));
        assert!(!p.eventos.iter().any(|v| v.resumo() == a.resumo()), "o P não guarda o aceitar");
        assert!(!p.eventos.iter().any(|v| v.resumo() == s4.resumo()), "a S4 saiu");
        // R: recebe de uma vez tudo o que o P guardou, mais o aceitar.
        let mut r = l.clone();
        let mut chegou: Vec<Evento> = p.eventos.iter().filter(|v| !l.eventos.contains(v)).cloned().collect();
        chegou.push(a.clone());
        passada_com_saidas(&mut r, &chegou);
        assert_eq!(p.estado().contas, r.estado().contas, "o mesmo estado");
        assert_eq!(p.estado().saldo_da_ponta(&bia.conta), Some(2));
    }

    /// 010 (T016b, parecer 56, B-2): a saída e o aceitar que a cita, **na mesma passada** e nas duas ordens da entrada,
    /// e também em passadas separadas nas duas ordens: o aceitar nunca vale, a saída vale, e o estado é o mesmo.
    #[test]
    fn t016b_a_saida_e_o_aceitar_em_qualquer_ordem() {
        let Cenario { mut l, ana, bia, caio: _ } = cenario();
        let p1 = passar(&mut l, &ana, bia.conta, 5);
        let s4 = sair(&bia, 4, 4);
        let a = aceitar_em(&bia, l.ponta(&bia), vec![p1.resumo(), s4.resumo()]);
        let mut estados = Vec::new();
        let ordens: [Vec<Vec<Evento>>; 4] = [
            vec![vec![s4.clone(), a.clone()]],
            vec![vec![a.clone(), s4.clone()]],
            vec![vec![s4.clone()], vec![a.clone()]],
            vec![vec![a.clone()], vec![s4.clone()]],
        ];
        for (n, passadas) in ordens.iter().enumerate() {
            let mut x = l.clone();
            for chegou in passadas {
                passada_com_saidas(&mut x, chegou);
            }
            assert!(!x.eventos.iter().any(|v| v.resumo() == a.resumo()), "ordem {n}: o aceitar nunca vale");
            assert!(x.eventos.iter().any(|v| v.resumo() == s4.resumo()), "ordem {n}: a saída vale");
            estados.push(x.estado().contas);
        }
        assert!(estados.windows(2).all(|w| w[0] == w[1]), "o mesmo estado nas quatro ordens");
        // O aceitar já guardado (que não é novo): pela chegada ele nunca é guardado, então só por uma linha de fora. No
        // cálculo puro, a citada à saída é ignorada na hora (§5.2: o que não é novo ignora), como a ausente; o
        // resultado é o mesmo com a saída guardada ou sem ela (a saída pode sair do guardado, fora das 3).
        let vale = |eventos: &[Evento]| {
            let mut g = l.clone();
            g.eventos.extend(eventos.iter().cloned());
            g.estado().conta(&bia.conta).unwrap().nos.contains_key(&a.resumo())
        };
        // Parecer 58, B-6: o significado travado (o guardado vale, a citada é ignorada), e o mesmo com a saída.
        assert!(vale(std::slice::from_ref(&a)), "guardado, sem a saída, o aceitar vale");
        assert_eq!(vale(&[s4.clone(), a.clone()]), vale(std::slice::from_ref(&a)), "com a saída ou sem ela, igual");
    }

    /// 010 (T015, parecer 48, M-1; B-3 na criação): 25 criações comuns e 4 sucessoras da Bia acima do saldo dela (2),
    /// novas, são recusadas pelo saldo sem gastar a cota de mudanças, os lugares de sucessor nem os lugares de conta: a
    /// comum e a sucessora boas, na mesma ponta, valem, e nada vai ao `recusados_teto`.
    #[test]
    fn t015_a_criacao_acima_do_saldo_nao_gasta_a_cota() {
        let Cenario { l, ana: _, bia, caio: _ } = cenario();
        let ponta = l.ponta(&bia);
        let par_bia = bia.pacote.par_conta().unwrap();
        let criacao = |u: &str, vagas: u32, sucessor: bool| {
            let novo = bia.pacote.para_conta_nova().unwrap();
            Criacao::assinar(
                &novo.par_loja().unwrap(),
                &novo.par_conta().unwrap(),
                Some(&Criador { par: &par_bia, conta: bia.conta, ponta }),
                LOJA,
                u,
                vagas,
                sucessor,
                NENHUM,
                [3; 32],
                DATA,
            )
        };
        let mut novas: Vec<Criacao> = (0..25).map(|i| criacao(&usuario(100 + i), 5, false)).collect();
        novas.extend((0..4).map(|i| criacao(&usuario(200 + i), 5, true)));
        let boa = criacao(&usuario(300), 1, false);
        let boa_sucessora = criacao(&usuario(301), 2, true);
        novas.extend([boa.clone(), boa_sucessora.clone()]);
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &novas, &[]);
        assert!(e.recusados_teto.is_empty(), "nenhuma recusa por teto: {}", e.recusados_teto.len());
        assert!(e.conta(&boa.id()).is_some(), "a comum boa vale");
        assert!(e.conta(&boa_sucessora.id()).is_some(), "a sucessora boa vale");
        assert_eq!(e.contas.len(), l.estado().contas.len() + 2);
        assert_eq!(e.criacoes_recusadas.len(), 29, "as 29 acima do saldo");
    }

    /// 010 (T015, parecer 48, B-1; B-41): a passagem P está guardada e também entre as herdadas da fase 1 (recusada lá
    /// por teto e gravada por outro escritor antes da fase 2). O aceitar novo que a cita é avaliado antes de P valer (P
    /// fica no fundo da corrente da Ana): ele soma P, como o cálculo puro do guardado depois.
    #[test]
    fn t015_o_guardado_vence_o_herdado() {
        let Cenario { mut l, ana, bia, caio } = cenario();
        for _ in 0..3 {
            passar(&mut l, &ana, caio.conta, 1);
        }
        let p = passar(&mut l, &ana, bia.conta, 5);
        let a = aceitar_em(&bia, l.ponta(&bia), vec![p.resumo()]);
        let herdadas = BTreeSet::from([p.resumo()]);
        let novos = [a.clone()];
        let e = EstadoDasContas::calcular_com_novos_herdando(&l.raiz, &l.criacoes, &l.eventos, &[], &novos, &herdadas);
        assert_eq!(e.saldo(&bia.conta, &a.resumo()), Some(2 + 5), "a passagem guardada soma");
        l.eventos.push(a.clone());
        assert_eq!(l.estado().saldo(&bia.conta, &a.resumo()), Some(2 + 5), "igual ao cálculo puro");
    }

    /// 010 (T015, parecer 48, B-7): o aceitar que cita um evento que vale e não é passagem não fica segurado (no cálculo
    /// com o que chegou, ele vale e não soma nada).
    #[test]
    fn t015_o_aceitar_que_cita_um_evento_que_nao_e_passagem() {
        let Cenario { l, ana: _, bia, caio: _ } = cenario();
        let ponta = l.ponta(&bia);
        let a = aceitar_em(&bia, ponta, vec![ponta.1]);
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[], std::slice::from_ref(&a));
        assert!(e.conta(&bia.conta).unwrap().nos.contains_key(&a.resumo()), "vale");
        assert_eq!(e.esperando, 0);
        assert_eq!(e.saldo(&bia.conta, &a.resumo()), e.saldo(&bia.conta, &ponta.1), "e não soma");
    }

    // ----- T016: as saídas, a guarda das 3 menores de cada tipo (desenho A §6) -----

    /// Uma "sair da loja" de `quem` na `posicao`, com o anterior `[n; 32]` (que nunca chegou: a saída não o espera).
    fn sair(quem: &Gerente, posicao: u32, n: u8) -> Evento {
        evento(
            quem,
            (posicao - 1, [n; 32]),
            CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![[n; 16]] }),
        )
    }

    /// O mesmo, "deixar de ser gerente".
    fn deixar(quem: &Gerente, posicao: u32, n: u8) -> Evento {
        evento(
            quem,
            (posicao - 1, [n; 32]),
            CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente {
                outras: vec![],
                vistas: vec![[n; 16]],
                senha_operador: senha_de_operador(),
            }),
        )
    }

    fn saidas_de(e: &EstadoDasContas, conta: &Resumo) -> Vec<(&'static str, u32, Resumo)> {
        e.conta(conta).unwrap().saidas.iter().copied().collect()
    }

    /// Uma passada como a gravação faz na T016: o que vale e é novo passa a ser guardado, e as saídas guardadas
    /// empurradas para fora das 3 saem.
    fn passada_com_saidas(l: &mut Loja, chegou: &[Evento]) -> EstadoDasContas {
        let ja: BTreeSet<Resumo> = l.eventos.iter().map(Evento::resumo).collect();
        let novos: Vec<Evento> = chegou.iter().filter(|e| !ja.contains(&e.resumo())).cloned().collect();
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[], &novos);
        let (_, boas) = e.copias_que_valem(&l.raiz, &[], &novos);
        let boas: Vec<Evento> = boas.into_iter().cloned().collect();
        l.eventos.extend(boas);
        l.eventos.retain(|v| !e.saidas_fora.contains(&v.resumo()));
        e
    }

    /// 010 (T016; §6.5, item 2): 5 saídas de cada tipo, em qualquer ordem (de uma vez ou em passadas), deixam as mesmas
    /// 3 menores de cada tipo; as outras não são gravadas, e a nova que sobra é recusada de vez.
    #[test]
    fn t016_as_tres_menores_de_cada_tipo() {
        let (l, ana) = criar_loja();
        let mut todas: Vec<Evento> = (0..5u8).map(|i| sair(&ana, 10 - u32::from(i), 30 + i)).collect();
        todas.extend((0..5u8).map(|i| deixar(&ana, 20 + u32::from(i), 40 + i)));
        let menores =
            |tipo: &'static str, ps: [u32; 3]| -> Vec<(&'static str, u32)> { ps.iter().map(|p| (tipo, *p)).collect() };
        let mut esperado = menores("deixar_de_ser_gerente", [20, 21, 22]);
        esperado.extend(menores("sair_da_loja", [6, 7, 8]));
        // De uma vez, nas duas ordens (o cálculo puro).
        for inverter in [false, true] {
            let mut es = l.eventos.clone();
            let mut v = todas.clone();
            if inverter {
                v.reverse();
            }
            es.extend(v);
            let e = EstadoDasContas::calcular(&l.raiz, &l.criacoes, &es);
            let s: Vec<_> = saidas_de(&e, &ana.conta).iter().map(|s| (s.0, s.1)).collect();
            assert_eq!(s, esperado, "inverter = {inverter}");
            let (_, guardar) = e.copias_que_valem(&l.raiz, &l.criacoes, &es);
            assert_eq!(guardar.iter().filter(|g| g.corpo.saida()).count(), 6, "só as 3 de cada tipo são gravadas");
        }
        // Em passadas, uma saída por vez, nas duas ordens: o guardado acaba igual.
        let mut finais = Vec::new();
        for inverter in [false, true] {
            let mut g = l.clone();
            let mut v = todas.clone();
            if inverter {
                v.reverse();
            }
            for s in &v {
                passada_com_saidas(&mut g, std::slice::from_ref(s));
            }
            let mut guardadas: Vec<Resumo> = g.eventos.iter().filter(|e| e.corpo.saida()).map(Evento::resumo).collect();
            guardadas.sort_unstable();
            assert_eq!(guardadas.len(), 6, "inverter = {inverter}");
            let s: Vec<_> = saidas_de(&g.estado(), &ana.conta).iter().map(|s| (s.0, s.1)).collect();
            assert_eq!(s, esperado);
            finais.push(guardadas);
        }
        assert_eq!(finais[0], finais[1], "as mesmas guardadas nas duas ordens");
        // Parecer 52, B-7: em partições quaisquer (2+3, 1+4, 4+1, 3+2, e 3+3+4 com os dois tipos misturados).
        for cortes in [vec![2], vec![1], vec![4], vec![3], vec![3, 6]] {
            let mut g = l.clone();
            let mut ini = 0;
            for fim in cortes.iter().copied().chain([todas.len()]) {
                passada_com_saidas(&mut g, &todas[ini..fim]);
                ini = fim;
            }
            let mut guardadas: Vec<Resumo> = g.eventos.iter().filter(|e| e.corpo.saida()).map(Evento::resumo).collect();
            guardadas.sort_unstable();
            assert_eq!(guardadas, finais[0], "cortes {cortes:?}");
        }
        // Com as 3 menores guardadas, uma maior que chega é recusada de vez (vai à memória) e não empurra nada.
        let mut g = l.clone();
        passada_com_saidas(&mut g, &todas[2..5]);
        let maior = &todas[0];
        let e = passada_com_saidas(&mut g, std::slice::from_ref(maior));
        assert!(e.eventos_recusados.contains(&(maior.resumo(), maior.assinatura)), "a nova que sobra é recusada");
        assert!(e.saidas_fora.is_empty());
        assert!(!g.eventos.iter().any(|v| v.resumo() == maior.resumo()));
    }

    /// 010 (T016; §6.2): a guardada empurrada por uma menor que chegou sai (`saidas_fora`), e só ela; ela não é
    /// recusada (é do guardado).
    #[test]
    fn t016_a_guardada_empurrada_sai() {
        let (l, ana) = criar_loja();
        let mut g = l.clone();
        let tres = [sair(&ana, 5, 1), sair(&ana, 6, 2), sair(&ana, 7, 3)];
        passada_com_saidas(&mut g, &tres);
        let menor = sair(&ana, 2, 4);
        let e = passada_com_saidas(&mut g, std::slice::from_ref(&menor));
        assert_eq!(e.saidas_fora, BTreeSet::from([tres[2].resumo()]), "a de posição 7 sai");
        assert!(!e.eventos_recusados.iter().any(|(r, _)| *r == tres[2].resumo()), "a guardada não vai à memória");
        let s: Vec<u32> = saidas_de(&e, &ana.conta).iter().map(|s| s.1).collect();
        assert_eq!(s, vec![2, 5, 6]);
        assert!(g.eventos.iter().any(|v| v.resumo() == menor.resumo()));
        assert!(!g.eventos.iter().any(|v| v.resumo() == tres[2].resumo()));
    }

    /// 010 (T016; §6.5, item 3): na mesma posição, vale a ordem do resumo.
    #[test]
    fn t016_a_saida_empatada_na_posicao() {
        let (l, ana) = criar_loja();
        let quatro: Vec<Evento> = (0..4u8).map(|i| sair(&ana, 3, 50 + i)).collect();
        let mut resumos: Vec<Resumo> = quatro.iter().map(Evento::resumo).collect();
        resumos.sort_unstable();
        for inverter in [false, true] {
            let mut v = quatro.clone();
            if inverter {
                v.reverse();
            }
            let mut es = l.eventos.clone();
            es.extend(v);
            let e = EstadoDasContas::calcular(&l.raiz, &l.criacoes, &es);
            let s: Vec<Resumo> = saidas_de(&e, &ana.conta).iter().map(|s| s.2).collect();
            assert_eq!(s, resumos[..3].to_vec(), "os 3 menores resumos");
        }
    }

    /// 010 (T016; §6.5, item 4): o evento que cita uma saída que conferiu é recusado de vez também quando ela ficou
    /// fora das 3 menores (nas duas ordens).
    #[test]
    fn t016_o_evento_que_cita_uma_saida_fora_das_tres() {
        let (l, ana) = criar_loja();
        let tres = [sair(&ana, 2, 1), sair(&ana, 3, 2), sair(&ana, 4, 3)];
        let fora = sair(&ana, 9, 4);
        let depois = evento(
            &ana,
            (fora.posicao, fora.resumo()),
            CorpoEvento::Cadeados(cadeados_de(&ana.pacote, "outra senha", None)),
        );
        for inverter in [false, true] {
            let mut v = vec![tres[0].clone(), tres[1].clone(), tres[2].clone(), fora.clone(), depois.clone()];
            if inverter {
                v.reverse();
            }
            let mut es = l.eventos.clone();
            es.extend(v);
            let e = EstadoDasContas::calcular(&l.raiz, &l.criacoes, &es);
            assert!(!saidas_de(&e, &ana.conta).iter().any(|s| s.2 == fora.resumo()), "fora das 3");
            assert!(e.eventos_recusados.contains(&(depois.resumo(), depois.assinatura)), "e quem a cita é recusado");
            assert_eq!(e.esperando, 0);
        }
    }

    /// 010 (T016; §6.5, item 5; R10g): a saída não gasta mudança comum e vale com as 20 gastas (não há teto para ela).
    #[test]
    fn t016_a_saida_vale_com_as_vinte_gastas() {
        let (mut l, ana) = criar_loja();
        encher(&mut l, &ana);
        assert_eq!(l.estado().mudancas_restantes(&ana.conta), Some(0));
        let saidas = [sair(&ana, 30, 1), deixar(&ana, 31, 2), sair(&ana, 32, 3)];
        let e = EstadoDasContas::calcular_com_novos(&l.raiz, &l.criacoes, &l.eventos, &[], &saidas);
        // Com as 20 gastas, uma saída que gastasse mudança seria recusada por teto: é a recusa que prova o "não gasta".
        assert!(e.recusados_teto.is_empty(), "nenhuma recusa por teto");
        assert_eq!(saidas_de(&e, &ana.conta).len(), 3);
        // Parecer 52, B-3: e com mudanças sobrando, o número delas não muda.
        let (l2, bia) = {
            let (mut l2, ana2) = criar_loja();
            let bia = l2.criar_gerente(&ana2, BIA);
            (l2, bia)
        };
        let antes = l2.estado().mudancas_restantes(&bia.conta);
        let tres = [sair(&bia, 30, 1), deixar(&bia, 31, 2), sair(&bia, 32, 3)];
        let e2 = EstadoDasContas::calcular_com_novos(&l2.raiz, &l2.criacoes, &l2.eventos, &[], &tres);
        assert_eq!(e2.mudancas_restantes(&bia.conta), antes, "as mudanças da Bia não mudam");
    }

    /// 010 (T016; §6.5, item 7; DA3): pelo cálculo, a saída com as `vistas` fora de ordem, ou com 81, é descartada.
    #[test]
    fn t016_as_vistas_erradas_sao_descartadas() {
        let (l, ana) = criar_loja();
        let fora_de_ordem = evento(
            &ana,
            (1, [9; 32]),
            CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![[2; 16], [1; 16]] }),
        );
        let oitenta_e_uma =
            evento(&ana, (1, [8; 32]), CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vistas(81) }));
        let oitenta =
            evento(&ana, (1, [7; 32]), CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vistas(80) }));
        let mut es = l.eventos.clone();
        es.extend([fora_de_ordem.clone(), oitenta_e_uma.clone(), oitenta.clone()]);
        let e = EstadoDasContas::calcular(&l.raiz, &l.criacoes, &es);
        for x in [&fora_de_ordem, &oitenta_e_uma] {
            assert!(e.eventos_recusados.contains(&(x.resumo(), x.assinatura)));
        }
        let s: Vec<Resumo> = saidas_de(&e, &ana.conta).iter().map(|s| s.2).collect();
        assert_eq!(s, vec![oitenta.resumo()], "só a de 80 vale");
    }

    // ----- 017 (T001 a T003): a saída vale no estado (doc 23 §4.3; desenho v2 §1.3.1 e §2, v2.1 E-1, N-2 e N-3, v2.2 A1) -----

    /// Uma saída de `quem` na `posicao`, com as `vistas` dadas. O `sal` só muda a data assinada (e, com ela, o resumo): os
    /// testes escolhem por ele a ordem dos resumos de que precisam, em vez de contar com a sorte.
    fn saida(quem: &Gerente, posicao: u32, corpo: CorpoEvento, sal: usize) -> Evento {
        assert!(sal < 600);
        let data = format!("2026-12-13T{:02}:{:02}:00-03:00", 8 + sal / 60, sal % 60);
        Evento::assinar(&quem.pacote.par_conta().unwrap(), quem.conta, (posicao - 1, [0x55; 32]), corpo, &data)
    }

    fn sair_vendo(quem: &Gerente, posicao: u32, viu: &[&Gerente], sal: usize) -> Evento {
        let mut vistas: Vec<IdCurto> = viu.iter().map(|g| id_curto(&g.conta)).collect();
        vistas.sort_unstable();
        saida(quem, posicao, CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas }), sal)
    }

    fn deixar_com(quem: &Gerente, posicao: u32, senha: &str, sal: usize) -> Evento {
        let corpo = DeixarDeSerGerente { outras: vec![], vistas: vec![], senha_operador: senha.to_string() };
        saida(quem, posicao, CorpoEvento::DeixarDeSerGerente(corpo), sal)
    }

    fn com_saidas(l: &Loja, saidas: &[Evento]) -> EstadoDasContas {
        let mut es = l.eventos.clone();
        es.extend_from_slice(saidas);
        EstadoDasContas::calcular(&l.raiz, &l.criacoes, &es)
    }

    #[test]
    fn comcfg_cruzadas_anulam_pessoa_inteira() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let segunda = l.criar_gerente(&ana, BIA);
        let e = l.estado();
        let tirar = |alvo, excluir| {
            CorpoEvento::RetirarGerencia(RetirarGerencia {
                alvo,
                excluir,
                tentativa: 0,
                vistas: vec![],
                juncoes: vec![],
                manter_senha: false,
            })
        };
        let a = evento(&ana, e.ponta(&ana.conta).unwrap(), tirar(bia.conta, true));
        let b = evento(&ana, (a.posicao, a.resumo()), tirar(segunda.conta, true));
        let volta = evento(&bia, e.ponta(&bia.conta).unwrap(), tirar(ana.conta, false));
        let depois = com_saidas(&l, &[a, b, volta]);
        assert_eq!(depois.contas_que_entram(BIA).count(), 2);
        assert_eq!(depois.contas_que_entram(ANA).count(), 1);
    }

    #[test]
    fn comcfg_cruzadas_anulam_as_duas_retiradas_em_qualquer_ordem() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let e = l.estado();
        for excluir in [false, true] {
            let tira = |g: &Gerente, alvo| {
                evento(
                    g,
                    e.ponta(&g.conta).unwrap(),
                    CorpoEvento::RetirarGerencia(RetirarGerencia {
                        alvo,
                        excluir,
                        tentativa: 0,
                        vistas: vec![],
                        juncoes: vec![],
                        manter_senha: false,
                    }),
                )
            };
            let (a, b) = (tira(&ana, bia.conta), tira(&bia, ana.conta));
            assert!(!com_saidas(&l, &[a.clone()]).conta_pode_entrar(&bia.conta));
            assert!(!com_saidas(&l, &[b.clone()]).conta_pode_entrar(&ana.conta));
            for es in [[a.clone(), b.clone()], [b, a]] {
                let depois = com_saidas(&l, &es);
                assert!(depois.conta_pode_entrar(&ana.conta) && depois.conta_pode_entrar(&bia.conta));
                assert!(depois.efeito_saidas.anuladas.is_empty(), "nenhuma saída deve continuar aguardando");
                assert_eq!(depois.retiradas_cruzadas.len(), 2);
                let nova = evento(
                    &ana,
                    depois.ponta(&ana.conta).unwrap(),
                    CorpoEvento::RetirarGerencia(RetirarGerencia {
                        alvo: bia.conta,
                        excluir,
                        tentativa: 1,
                        vistas: vec![],
                        juncoes: vec![],
                        manter_senha: false,
                    }),
                );
                let seguinte = com_saidas(&l, &[nova, es[1].clone(), es[0].clone()]);
                assert!(!seguinte.conta_pode_entrar(&bia.conta) && seguinte.conta_pode_entrar(&ana.conta));
            }
        }
    }

    /// Todas as ordens de 0 a `n - 1`.
    fn ordens(n: usize) -> Vec<Vec<usize>> {
        let mut todas = vec![vec![]];
        for i in 0..n {
            todas = todas
                .into_iter()
                .flat_map(|o: Vec<usize>| {
                    (0..=o.len()).map(move |p| {
                        let mut nova = o.clone();
                        nova.insert(p, i);
                        nova
                    })
                })
                .collect();
        }
        todas
    }

    /// Com outra gerente na loja, a saída muda a linha de quem saiu (e só a dela). Na fase A, não mudava nada.
    #[test]
    fn f017_a_saida_muda_o_estado_na_c() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let gerente = Some(Derivadas { gerente: true, ativo: Some(true) });
        assert_eq!(l.estado().derivadas_da_linha(ANA), gerente);
        let e = com_saidas(&l, &[sair(&ana, 5, 1)]);
        assert_eq!(e.derivadas_da_linha(ANA), Some(Derivadas { gerente: false, ativo: Some(false) }), "saiu da loja");
        assert_eq!(e.derivadas_da_linha(BIA), gerente);
        assert_eq!((e.contas_ativas_na_linha(ANA), e.contas_ativas_na_linha(BIA)), (0, 1));
        let e = com_saidas(&l, &[deixar(&ana, 5, 1)]);
        assert_eq!(e.derivadas_da_linha(ANA), Some(Derivadas { gerente: false, ativo: None }), "virou operador");
        // A saída não é nó nem gasta mudança, e os cadeados ficam (R10g).
        let (antes, conta) = (l.estado(), e.conta(&ana.conta).unwrap());
        assert_eq!(conta.nos, antes.conta(&ana.conta).unwrap().nos);
        assert_eq!(conta.cadeados, antes.conta(&ana.conta).unwrap().cadeados);
        assert_eq!(e.saldos, antes.saldos);
        assert!(e.conta(&bia.conta).unwrap().saidas.is_empty());
    }

    /// Doc 23 §4.3, 2(a): duas gerentes saem ao mesmo tempo, sem uma ver a outra. A de menor resumo espera, e a loja
    /// continua com uma gerente, nas duas ordens de chegada e nas duas ordens de resumo.
    #[test]
    fn f017_duas_saidas_ao_mesmo_tempo_nunca_deixam_a_loja_sem_gerente() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        for ana_menor in [false, true] {
            let (a, b) = (0..600)
                .map(|i| (sair_vendo(&ana, 5, &[], i), sair_vendo(&bia, 5, &[], i)))
                .find(|(a, b)| (a.resumo() < b.resumo()) == ana_menor)
                .unwrap();
            for saidas in [[a.clone(), b.clone()], [b.clone(), a.clone()]] {
                let efeito = com_saidas(&l, &saidas).efeito_saidas;
                let (menor, maior) = if ana_menor { (&a, &b) } else { (&b, &a) };
                assert_eq!(efeito.anuladas, BTreeSet::from([menor.resumo()]), "a de menor resumo espera");
                assert_eq!(efeito.efetiva.len(), 1, "uma gerente continua");
                assert_eq!(efeito.efetiva[&maior.conta].resumo, maior.resumo());
            }
        }
    }

    /// E-1 (doc 23 §4.3, 2(b)): G1 sai vendo que G2 já saiu. Espera a de G1, mesmo com o resumo de G2 menor.
    #[test]
    fn f017_quem_sai_vendo_a_outra_sair_e_quem_espera() {
        let (mut l, g1) = criar_loja();
        let g2 = l.criar_gerente(&g1, BIA);
        let (a, b) = (0..600)
            .map(|i| (sair_vendo(&g1, 5, &[&g2], i), sair_vendo(&g2, 5, &[], i)))
            .find(|(a, b)| b.resumo() < a.resumo())
            .unwrap();
        for saidas in [[a.clone(), b.clone()], [b.clone(), a.clone()]] {
            let efeito = com_saidas(&l, &saidas).efeito_saidas;
            assert_eq!(efeito.anuladas, BTreeSet::from([a.resumo()]), "G1 é a única candidata");
            assert_eq!(efeito.efetiva[&g2.conta].resumo, b.resumo());
        }
    }

    /// N-3 e A9: a vista é da conta, e não de uma saída dela. G1 e G2 se veem, e G2 tem duas saídas (`e1 < G1 < e2`).
    /// `e1` espera na primeira rodada (sem candidatas, a menor de todas); `e2` continua vista, e quem espera é G1.
    #[test]
    fn f017_a_vista_e_da_conta_e_sobrevive_a_troca_de_representante() {
        let (mut l, g1) = criar_loja();
        let g2 = l.criar_gerente(&g1, BIA);
        let e1 = (0..300).map(|sal| sair_vendo(&g2, 5, &[&g1], sal)).min_by_key(Evento::resumo).unwrap();
        let e2 = (300..600).map(|sal| sair_vendo(&g2, 6, &[&g1], sal)).max_by_key(Evento::resumo).unwrap();
        let s1 = (0..600)
            .map(|sal| sair_vendo(&g1, 5, &[&g2], sal))
            .find(|g| e1.resumo() < g.resumo() && g.resumo() < e2.resumo())
            .unwrap();
        for o in ordens(3) {
            let saidas = o.iter().map(|&i| [&e1, &s1, &e2][i].clone()).collect::<Vec<_>>();
            let efeito = com_saidas(&l, &saidas).efeito_saidas;
            assert!(efeito.anuladas.contains(&e1.resumo()), "sem candidatas, a menor de todas espera");
            assert!(efeito.anuladas.contains(&s1.resumo()), "a vista da conta protege a segunda saída de G2");
            assert_eq!(efeito.efetiva.keys().collect::<Vec<_>>(), [&g2.conta], "G1 continua gerente");
            assert_eq!(efeito.efetiva[&g2.conta].resumo, e2.resumo());
        }
    }

    /// Uma coisa que chega a um computador: um pedaço do registro das contas ou um lote de alterações da `usuario`.
    enum Chega<'a> {
        Registro(&'a [Criacao], &'a [Evento]),
        Linhas(&'a [crate::sync::Alteracao]),
    }

    type LinhaDaUsuario = (bool, bool, String);

    /// Leva `itens` a um computador novo, uma vez em cada ordem possível, pela junção de verdade (`guardado::aplicar` e a
    /// aplicação da troca). A cada passo: o cálculo da junção é igual ao do que ficou guardado, e a loja tem gerente. No fim,
    /// o efeito das saídas e as linhas de `ids` têm de ser os mesmos em toda ordem. Devolve as linhas.
    fn em_toda_ordem(l: &Loja, ids: &[&str], itens: &[Chega]) -> Vec<LinhaDaUsuario> {
        use super::super::guardado;
        use crate::banco::Banco;
        let mut referencia: Option<(EfeitoDasSaidas, Vec<LinhaDaUsuario>)> = None;
        for ordem in ordens(itens.len()) {
            let mut b = Banco::em_memoria().unwrap();
            guardado::fixar_raiz(&b.conn, &l.raiz).unwrap();
            for id in ids {
                b.conn
                    .execute(
                        "INSERT INTO usuario (id, nome, senha_hash, criado_em, atualizado_em, dispositivo)
                         VALUES (?1, ?1, ?2, ?3, ?3, 'teste')",
                        rusqlite::params![id, crate::usuarios::MARCADOR_DE_GERENTE, DATA],
                    )
                    .unwrap();
            }
            guardado::aplicar(&b.conn, &l.raiz, &l.criacoes, &l.eventos, &[], &[]).unwrap();
            let ler = |b: &Banco| -> Vec<LinhaDaUsuario> {
                let sql = "SELECT gerente, ativo, senha_hash FROM usuario WHERE id = ?1";
                ids.iter()
                    .map(|id| b.conn.query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap())
                    .collect()
            };
            for &i in &ordem {
                match itens[i] {
                    Chega::Registro(criacoes, eventos) => {
                        let (cs, es, _) = guardado::criacoes_e_eventos(&b.conn).unwrap();
                        let nada = BTreeSet::new();
                        let juntado =
                            EstadoDasContas::calcular_com_novos_herdando(&l.raiz, &cs, &es, criacoes, eventos, &nada);
                        guardado::aplicar(&b.conn, &l.raiz, criacoes, eventos, &[], &[]).unwrap();
                        let lido = guardado::contas(&b.conn, &l.raiz).unwrap();
                        assert_eq!(juntado.efeito_saidas, lido.efeito_saidas, "{ordem:?}: o cálculo da junção");
                    }
                    Chega::Linhas(lote) => {
                        let r = crate::sync::aplicar_de(&mut b.conn, lote, "outro", None).unwrap();
                        assert_eq!((r.novas, r.pendentes), (lote.len(), 0));
                    }
                }
                let gerentes = ler(&b).iter().filter(|x| x.0 && x.1).count();
                assert!(gerentes > 0, "{ordem:?}: a loja ficou sem gerente");
            }
            let agora = (guardado::contas(&b.conn, &l.raiz).unwrap().efeito_saidas, ler(&b));
            let n = guardado::refazer_usuarios(&b.conn, &guardado::contas(&b.conn, &l.raiz).unwrap()).unwrap();
            assert_eq!(n, 0, "{ordem:?}: não sobra nada a refazer");
            match &referencia {
                Some(r) => assert_eq!(&agora, r, "{ordem:?}: o mesmo em toda ordem"),
                None => referencia = Some(agora),
            }
        }
        referencia.unwrap().1
    }

    /// As versões da linha `id` que outro computador gravou: a do gerente e, em cima dela, uma por item de `depois`
    /// (ativo, senha).
    fn versoes_da_linha(id: &str, depois: &[(bool, &str)]) -> Vec<crate::sync::Alteracao> {
        let b = crate::banco::Banco::em_memoria().unwrap();
        b.conn
            .execute(
                "INSERT INTO usuario (id, nome, senha_hash, gerente, ativo, criado_em, atualizado_em, dispositivo)
                 VALUES (?1, ?1, ?2, 1, 1, ?3, ?3, 'outro')",
                rusqlite::params![id, crate::usuarios::MARCADOR_DE_GERENTE, DATA],
            )
            .unwrap();
        for (ativo, senha) in depois {
            b.conn
                .execute(
                    "UPDATE usuario SET gerente = 0, ativo = ?2, senha_hash = ?3 WHERE id = ?1",
                    rusqlite::params![id, ativo, senha],
                )
                .unwrap();
        }
        let mut lote = crate::sync::alteracoes_desde(&b.conn, 0, 100_000).unwrap().0;
        lote.retain(|a| a.tabela == "usuario");
        assert_eq!(lote.len(), 1 + depois.len());
        // As linhas do outro computador vêm depois das de nascença, que cada computador do teste já tem.
        lote.iter_mut().for_each(|a| a.ordem += 1);
        lote
    }

    /// As 4 contas: Ana deixa de ser gerente, e Bia, Caio e Dora saem da loja, todos sem saber uns dos outros (menos a Dora,
    /// que viu a Ana sair). Em toda ordem de chegada fica uma gerente só, a mesma em todo computador.
    #[test]
    fn f017_quatro_contas_saem_e_todo_computador_chega_ao_mesmo_resultado() {
        const DORA: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000004";
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let caio = l.criar_gerente(&ana, CAIO);
        let dora = l.criar_gerente(&ana, DORA);
        assert_eq!(l.estado().contas.len(), 4);
        let senha = senha_de_operador();
        let saidas = [
            deixar_com(&ana, 5, &senha, 0),
            sair_vendo(&bia, 5, &[], 1),
            sair_vendo(&caio, 5, &[], 2),
            sair_vendo(&dora, 5, &[&ana], 3),
        ];
        let [a, b, c, d] = [0, 1, 2, 3].map(|i| Chega::Registro(&[], &saidas[i..=i]));
        let ids = [ANA, BIA, CAIO, DORA];
        let linhas = em_toda_ordem(&l, &ids, &[a, b, c, d]);
        assert_eq!(linhas[0], (false, true, senha), "a Ana é operadora, com a senha que escolheu ao sair");
        // Uma das outras espera (a de menor resumo); as que saíram não entram, e a linha delas não tem o marcador.
        let espera = saidas[1..].iter().min_by_key(|e| e.resumo()).unwrap().conta;
        for (g, linha) in [&bia, &caio, &dora].into_iter().zip(&linhas[1..]) {
            let esperado = if g.conta == espera {
                (true, true, crate::usuarios::MARCADOR_DE_GERENTE)
            } else {
                (false, false, crate::usuarios::SEM_SENHA_DEFINIDA)
            };
            assert_eq!((linha.0, linha.1, linha.2.as_str()), esperado);
        }
    }

    /// v2.2, A1 e v2.1, N-2: depois que a Ana deixou de ser gerente, outra gerente trocou a senha de operador dela e a
    /// desativou. As mudanças da linha e o registro chegam em qualquer ordem, inclusive a linha antes da saída, quando a Ana
    /// ainda era gerente neste computador: ela fica desativada e com a senha nova em todos.
    #[test]
    fn f017_o_ex_gerente_desativado_continua_desativado_em_toda_ordem() {
        let (mut l, ana) = criar_loja();
        l.criar_gerente(&ana, BIA);
        let (inicial, trocada) = (senha_de_operador(), senha_de_operador());
        let deixou = [deixar_com(&ana, 5, &inicial, 0)];
        let versoes = versoes_da_linha(ANA, &[(true, &trocada), (false, &trocada)]);
        let itens = [Chega::Registro(&[], &deixou), Chega::Linhas(&versoes[1..2]), Chega::Linhas(&versoes[2..])];
        let linhas = em_toda_ordem(&l, &[ANA, BIA], &itens);
        assert_eq!(linhas[0], (false, false, trocada.clone()));
        // Reativada, volta a entrar como operadora.
        let versoes = versoes_da_linha(ANA, &[(false, &trocada), (true, &trocada)]);
        let itens = [Chega::Registro(&[], &deixou), Chega::Linhas(&versoes[1..2]), Chega::Linhas(&versoes[2..])];
        assert_eq!(em_toda_ordem(&l, &[ANA, BIA], &itens)[0], (false, true, trocada));
        // Só o nome mudou (a linha ainda traz o marcador): vale a senha da saída.
        let versoes = versoes_da_linha(ANA, &[(true, crate::usuarios::MARCADOR_DE_GERENTE)]);
        let itens = [Chega::Registro(&[], &deixou), Chega::Linhas(&versoes)];
        assert_eq!(em_toda_ordem(&l, &[ANA, BIA], &itens)[0], (false, true, inicial));
    }

    /// A8: as duas últimas gerentes saem ao mesmo tempo, e uma espera. Quando o Caio (que a Ana tinha escolhido antes de
    /// sair) aparece, a que esperava passa a valer sozinha. A linha da Ana, que outro computador já tinha desativado, não volta
    /// ativa por ter passado por "gerente" no meio do caminho.
    #[test]
    fn f017_a_saida_que_espera_passa_a_valer_em_toda_ordem() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let antes = l.clone();
        l.criar_gerente(&ana, CAIO);
        let (criacao, cadeados) = (l.criacoes.last().unwrap().clone(), l.eventos.last().unwrap().clone());
        let senha = senha_de_operador();
        // A da Ana é a que espera.
        let (a, b) = (0..600)
            .map(|i| (deixar_com(&ana, 9, &senha, i), sair_vendo(&bia, 9, &[], i)))
            .find(|(a, b)| a.resumo() < b.resumo())
            .unwrap();
        let e = com_saidas(&antes, &[a.clone(), b.clone()]);
        assert_eq!(e.efeito_saidas.anuladas, BTreeSet::from([a.resumo()]));
        assert_eq!(e.situacao_da_linha(ANA), SituacaoDaLinha::Gerente, "enquanto espera, continua gerente");
        let versoes = versoes_da_linha(ANA, &[(false, &senha)]);
        let (a, b) = ([a], [b]);
        let itens = [
            Chega::Registro(&[], &a),
            Chega::Registro(&[], &b),
            Chega::Registro(std::slice::from_ref(&criacao), std::slice::from_ref(&cadeados)),
            Chega::Linhas(&versoes[1..]),
        ];
        let linhas = em_toda_ordem(&antes, &[ANA, BIA, CAIO], &itens);
        assert_eq!(linhas[0], (false, false, senha), "a Ana deixou de ser gerente e continua desativada");
        assert_eq!((linhas[1].0, linhas[1].1), (false, false), "a Bia saiu da loja");
        assert_eq!(linhas[2], (true, true, crate::usuarios::MARCADOR_DE_GERENTE.to_string()), "o Caio cuida da loja");
    }

    /// A6, A7 e A8: a saída que espera ocupa um dos 3 lugares do tipo dela, e uma nova tentativa é possível. Com quem cuida
    /// da loja, vale a primeira que se fez, e nenhuma espera.
    #[test]
    fn f017_a_que_espera_ocupa_o_lugar_e_quem_cuida_da_loja_libera_a_primeira() {
        let (mut l, g) = criar_loja();
        // A de menor posição tem o maior resumo: a ordem é a da posição, e não a do resumo.
        let primeira = (0..600).map(|i| sair_vendo(&g, 5, &[], i)).max_by_key(Evento::resumo).unwrap();
        let outras = [6, 7].map(|p| (0..600).map(|i| sair_vendo(&g, p, &[], i)).min_by_key(Evento::resumo).unwrap());
        for (i, s) in [&primeira, &outras[0], &outras[1]].into_iter().enumerate() {
            l.eventos.push(s.clone());
            let e = l.estado();
            assert_eq!(e.efeito_saidas.anuladas.len(), i + 1, "a única gerente não sai");
            assert!(e.efeito_saidas.efetiva.is_empty());
            assert_eq!(e.conta(&g.conta).unwrap().saidas.len(), i + 1, "a que espera ocupa o lugar");
        }
        let ponta = l.ponta(&g);
        l.criar_com(&g, BIA, ponta, 0, true);
        l.eventos.push(deixar(&g, 9, 4));
        let e = l.estado();
        assert!(e.efeito_saidas.anuladas.is_empty(), "com quem cuida da loja, nenhuma espera");
        assert_eq!(e.efeito_saidas.efetiva[&g.conta].resumo, primeira.resumo(), "vale a primeira que se fez");
        assert_eq!(e.situacao_da_linha(ANA), SituacaoDaLinha::SaiuDaLoja);
    }

    /// Estados montados à mão, para o cálculo das rodadas sem o custo das assinaturas. O `sorteio` dá números sem relógio nem
    /// acaso (a mesma sequência em toda rodada).
    struct Sintetico {
        modelo: Conta,
        sorteio: u64,
    }

    impl Sintetico {
        fn novo() -> Sintetico {
            let mut modelo = criar_loja().0.estado().contas.into_values().next().unwrap();
            modelo.saidas.clear();
            Sintetico { modelo, sorteio: 0x9E37_79B9_7F4A_7C15 }
        }

        fn ate(&mut self, n: usize) -> usize {
            self.sorteio ^= self.sorteio << 13;
            self.sorteio ^= self.sorteio >> 7;
            self.sorteio ^= self.sorteio << 17;
            (self.sorteio % n as u64) as usize
        }

        fn numerado(n: usize) -> Resumo {
            let mut id = [0; 32];
            id[..8].copy_from_slice(&(n as u64).to_be_bytes());
            id
        }

        /// `n` contas, sem saída nenhuma.
        fn contas(&self, n: usize) -> EstadoDasContas {
            let mut e = EstadoDasContas::default();
            for i in 1..=n {
                let id = Self::numerado(i);
                e.contas.insert(id, Conta { id, usuario_id: format!("u{i}"), ..self.modelo.clone() });
            }
            e
        }

        fn por_saida(
            e: &mut EstadoDasContas,
            conta: usize,
            tipo: &'static str,
            posicao: u32,
            n: usize,
            viu: Vec<usize>,
        ) {
            let resumo = Self::numerado(n);
            let vistas = viu.into_iter().map(|c| id_curto(&Self::numerado(c))).collect();
            let dados = SaidaGuardada { vistas, senha_operador: None, assinado_em: DATA.into() };
            assert!(e.saidas_dados.insert(resumo, dados).is_none(), "cada saída tem o seu resumo");
            e.contas.get_mut(&Self::numerado(conta)).unwrap().saidas.insert((tipo, posicao, resumo));
        }
    }

    /// A saída da loja e a passagem para caixa chegam de computadores diferentes. Se a loja preservou
    /// outra gerente, a primeira pessoa não pode voltar a entrar como caixa (sorteio 285).
    #[test]
    fn f017_saida_da_loja_nao_vira_acesso_de_caixa_quando_outra_gerente_fica() {
        let modelo = Sintetico::novo();
        for (sair, outra) in [(10, 20), (20, 10)] {
            let mut e = modelo.contas(2);
            Sintetico::por_saida(&mut e, 1, TIPO_SAIR_DA_LOJA, 1, sair, vec![]);
            Sintetico::por_saida(&mut e, 2, TIPO_DEIXAR_DE_SER_GERENTE, 1, outra, vec![]);
            let conta = Sintetico::numerado(1);
            let retirada = Sintetico::numerado(30);
            e.saidas_dados
                .insert(retirada, SaidaGuardada { vistas: vec![], senha_operador: None, assinado_em: DATA.into() });
            e.retiradas.entry(conta).or_default().insert((TIPO_DEIXAR_DE_SER_GERENTE, 1, retirada));
            e.saidas_alheias.insert((conta, retirada));
            e.efeito_saidas = efeito_das_saidas(&e);
            assert_eq!(e.situacao_da_linha("u2"), SituacaoDaLinha::Gerente);
            assert_eq!(e.situacao_da_linha("u1"), SituacaoDaLinha::SaiuDaLoja);
        }
    }

    /// As regras do doc 23 §4.3 escritas do jeito mais direto (sem contador nenhum: varre tudo a cada rodada), para conferir
    /// o cálculo de verdade contra elas.
    fn efeito_ao_pe_da_letra(e: &EstadoDasContas) -> (BTreeMap<Resumo, Resumo>, BTreeSet<Resumo>) {
        let mut anuladas: BTreeSet<Resumo> = BTreeSet::new();
        loop {
            // Passo 1: a representante de cada conta é a não anulada de menor (posição, resumo), de qualquer tipo.
            let representantes: BTreeMap<Resumo, Resumo> = e
                .contas
                .values()
                .filter_map(|c| {
                    let s = c.saidas.iter().filter(|s| !anuladas.contains(&s.2)).min_by_key(|s| (s.1, s.2))?;
                    Some((c.id, s.2))
                })
                .collect();
            // Passo 2: há gerente ativo?
            let conta_como_gerente = |c: &Resumo| !e.substituidas.contains(c);
            if e.contas.keys().any(|c| conta_como_gerente(c) && !representantes.contains_key(c)) {
                return (representantes, anuladas);
            }
            // Passos 3 e 4: a de menor resumo entre as que ninguém viu; se todas foram vistas, a de menor resumo.
            let vista = |c: &Resumo| {
                representantes.iter().any(|(o, r)| o != c && e.saidas_dados[r].vistas.contains(&id_curto(c)))
            };
            let contariam = || representantes.iter().filter(|(c, _)| conta_como_gerente(c));
            let alvo = contariam().filter(|(c, _)| !vista(c)).map(|x| *x.1).min().or(contariam().map(|x| *x.1).min());
            let Some(alvo) = alvo else { return (representantes, anuladas) };
            anuladas.insert(alvo);
        }
    }

    /// 4.000 lojas sorteadas (de 1 a 6 contas, até 3 saídas de cada tipo por conta, vistas e substituições quaisquer): o
    /// cálculo dá o mesmo que as regras ao pé da letra, e a loja que tem conta nunca fica sem gerente.
    #[test]
    fn f017_a_loja_nunca_fica_sem_gerente() {
        let mut m = Sintetico::novo();
        let mut com_espera = 0;
        for caso in 0..4000 {
            let n = 1 + m.ate(6);
            let mut e = m.contas(n);
            // Uma conta só é substituída por outra criada depois dela: sempre sobra uma que ninguém substitui (N-11).
            for i in 1..n {
                if m.ate(5) == 0 {
                    e.substituidas.insert(Sintetico::numerado(i));
                }
            }
            let mut usados = BTreeSet::new();
            for conta in 1..=n {
                for tipo in ["deixar_de_ser_gerente", "sair_da_loja"] {
                    let quantas = if m.ate(3) == 0 { 0 } else { m.ate(SAIDAS_POR_TIPO + 1) };
                    for _ in 0..quantas {
                        let resumo = loop {
                            let r = 1 + m.ate(10_000);
                            if usados.insert(r) {
                                break r;
                            }
                        };
                        let viu = (1..=n + 1).filter(|_| m.ate(3) == 0).collect();
                        let posicao = 1 + m.ate(4) as u32;
                        Sintetico::por_saida(&mut e, conta, tipo, posicao, resumo, viu);
                    }
                }
            }
            let efeito = efeito_das_saidas(&e);
            let efetivas: BTreeMap<Resumo, Resumo> = efeito.efetiva.iter().map(|(c, s)| (*c, s.resumo)).collect();
            let direto = efeito_ao_pe_da_letra(&e);
            assert_eq!((&efetivas, &efeito.anuladas), (&direto.0, &direto.1), "caso {caso}");
            com_espera += usize::from(!efeito.anuladas.is_empty());
            e.efeito_saidas = efeito;
            assert!(e.contas.keys().any(|c| e.conta_ativa(c)), "caso {caso}: a loja ficou sem gerente");
        }
        assert!(com_espera > 500, "o sorteio passa pelas rodadas: {com_espera}");
    }

    /// v2.1, N-11: só com substituídas (o que não acontece em estado real), anular não ajuda: ninguém é anulado à toa.
    #[test]
    fn f017_as_rodadas_param_so_com_substituidas_em_estado_sintetico() {
        let m = Sintetico::novo();
        let mut e = m.contas(2);
        Sintetico::por_saida(&mut e, 1, TIPO_SAIR_DA_LOJA, 1, 1, vec![]);
        Sintetico::por_saida(&mut e, 2, TIPO_SAIR_DA_LOJA, 1, 2, vec![]);
        e.substituidas.extend(e.contas.keys().copied());
        assert!(efeito_das_saidas(&e).anuladas.is_empty());
        assert!(efeito_das_saidas(&EstadoDasContas::default()).efetiva.is_empty(), "a loja sem conta nenhuma");
    }

    /// Desenho v2 §2.5, teste 10: o pior caso, contado em rodadas e comparações (sem relógio), com os tetos de hoje e com o
    /// dobro deles. Todas as contas com todas as saídas, e cada saída vê todas as contas.
    #[test]
    fn f017_o_pior_caso_pelo_contador() {
        let m = Sintetico::novo();
        for escala in [1, 2] {
            let n = CONTAS_MAXIMAS * escala;
            let por_conta = 2 * SAIDAS_POR_TIPO * escala;
            let mut e = m.contas(n);
            for conta in 1..=n {
                for j in 0..por_conta {
                    let tipo = if j % 2 == 0 { TIPO_SAIR_DA_LOJA } else { "deixar_de_ser_gerente" };
                    Sintetico::por_saida(&mut e, conta, tipo, j as u32 + 1, j * n + conta, (1..=n).collect());
                }
            }
            let total = n * por_conta;
            let (_, metricas) = calcular_efeito_das_saidas(&e, total + 1);
            assert!(!metricas.teto_disparou, "{metricas:?}");
            // Uma conta perde todas as saídas quando as outras já perderam todas menos a última.
            assert_eq!(metricas.rodadas, total - n + 1);
            let log = usize::BITS as usize - total.leading_zeros() as usize;
            assert!(metricas.comparacoes <= 3 * total * (n + log), "{metricas:?}");
        }
    }

    /// Desenho v2 §2.5, teste 12: o teto defensivo das rodadas para o cálculo sem pânico e vai só ao registro técnico.
    #[test]
    fn f017_o_teto_das_rodadas_vai_so_ao_registro_tecnico() {
        let (mut l, ana) = criar_loja();
        l.eventos.push(sair(&ana, 5, 1));
        let estado = l.estado();
        let antes = crate::registro::ler_teste_contagem(TEXTO_TETO_SAIDAS);
        let (_, metricas) = calcular_efeito_das_saidas(&estado, 0);
        assert!(metricas.teto_disparou);
        assert_eq!(metricas.rodadas, 0);
        assert!(crate::registro::ler_teste_contagem(TEXTO_TETO_SAIDAS) > antes, "foi ao registro");
    }

    /// 017 (T002; desenho A §6.2): a saída que passa das 3 de um tipo não deixa rastro. O estado é o mesmo no computador
    /// que a recebeu e no que nunca a viu, também nos dados que as rodadas leem.
    #[test]
    fn f017_a_saida_que_sobra_nao_deixa_rastro_no_estado() {
        let (l, ana) = criar_loja();
        let mut saidas: Vec<Evento> = (5..9).map(|posicao| sair(&ana, posicao, 1)).collect();
        let calcular = |saidas: &[Evento]| {
            let eventos: Vec<Evento> = l.eventos.iter().chain(saidas).cloned().collect();
            EstadoDasContas::calcular(&l.raiz, &l.criacoes, &eventos)
        };
        let com_a_quarta = calcular(&saidas);
        saidas.pop();
        let so_as_tres = calcular(&saidas);
        assert_eq!(com_a_quarta.saidas_dados.len(), SAIDAS_POR_TIPO);
        assert_eq!(com_a_quarta.saidas_dados, so_as_tres.saidas_dados);
        assert_eq!(com_a_quarta, so_as_tres);
    }

    /// 0.9.20: desde quando quem saiu é operador. Com outro gerente na loja, desde o pedido. Se a saída esperou, desde que a loja
    /// passou a ter outro gerente; o que já tinha saído antes não conta. Sair da loja, ou continuar gerente por outra conta, não
    /// deixa ninguém como operador.
    #[test]
    fn desde_quando_quem_deixou_de_ser_gerente_e_operador() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let caio = l.criar_gerente(&ana, CAIO);
        let senha = senha_de_operador();
        // (o `sal` é o minuto: a saída da Bia às 8h30, a do Caio às 8h10)
        let saidas = [
            deixar_com(&bia, 5, &senha, 30),
            saida(&caio, 5, CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] }), 10),
        ];
        let desde = |ana_criada: &str, caio_criado: &str| -> Vec<(String, String)> {
            let mut e = com_saidas(&l, &saidas);
            e.contas.get_mut(&ana.conta).unwrap().criada_em = ana_criada.into();
            e.contas.get_mut(&caio.conta).unwrap().criada_em = caio_criado.into();
            e.deixaram_de_ser_gerente().into_iter().collect()
        };
        let da_bia = |t: &str| vec![(BIA.to_string(), t.to_string())];
        let antes = "2026-01-01T00:00:00Z";
        assert_eq!(desde(antes, antes), da_bia("2026-12-13T08:30:00-03:00"), "a Ana já cuidava da loja");
        let depois = "2027-02-01T10:00:00Z";
        assert_eq!(desde(depois, antes), da_bia(depois), "o Caio já tinha saído: esperou a Ana");
        assert_eq!(
            desde("2027-02-01T10:00:00Z", "2027-01-15T10:00:00Z"),
            da_bia(depois),
            "saiu antes de ser criado: não vale"
        );
        assert_eq!(desde("não se lê", antes), da_bia("2026-12-13T08:30:00-03:00"));
        // Um instante da própria saída que não se lê: quem chama não sabe, e a conta fica.
        let mut e = com_saidas(&l, &saidas);
        for s in e.saidas_dados.values_mut() {
            s.assinado_em = "ontem".into();
        }
        assert_eq!(e.deixaram_de_ser_gerente().into_iter().collect::<Vec<_>>(), da_bia(""));
        // Uma segunda criação sem conhecimento da saída acompanha a primeira.
        let outra = promover(&mut l, &ana, BIA, DATA, Some(vec![]));
        assert_eq!(
            com_saidas(&l, &saidas).deixaram_de_ser_gerente().into_iter().collect::<Vec<_>>(),
            da_bia("2026-12-13T08:30:00-03:00")
        );
        let das_duas = [saidas[0].clone(), deixar_com(&outra, 5, &senha, 45)];
        let e = com_saidas(&l, &das_duas);
        assert_eq!(
            e.deixaram_de_ser_gerente().into_iter().collect::<Vec<_>>(),
            da_bia("2026-12-13T08:45:00-03:00"),
            "a última"
        );
    }

    /// Doc 23 §4.3 (V4-M6): a conta que diz substituir outra. A antiga deixa de contar para "nunca sem gerente", continua
    /// entrando, e a linha dela não muda. Em qualquer ordem; a que substitui uma desconhecida vale do mesmo jeito.
    #[test]
    fn f017_a_conta_substituida_nao_conta_mas_continua_entrando() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let nova = |l: &Loja, substitui: Resumo| -> (Criacao, Evento, Gerente) {
            let pacote = ana.pacote.para_conta_nova().unwrap();
            let cadeados = cadeados_de(&pacote, "senha caio", None);
            let par = ana.pacote.par_conta().unwrap();
            let criador = Criador { par: &par, conta: ana.conta, ponta: l.ponta(&ana) };
            let c = Criacao::assinar(
                &pacote.par_loja().unwrap(),
                &pacote.par_conta().unwrap(),
                Some(&criador),
                LOJA,
                CAIO,
                VAGAS_PADRAO,
                false,
                substitui,
                cadeados.resumo(),
                DATA,
            );
            let g = Gerente { pacote, conta: c.id() };
            (c, evento(&g, (0, g.conta), CorpoEvento::Cadeados(cadeados)), g)
        };
        let (c, e, _) = nova(&l, [9; 32]);
        let desconhecida = EstadoDasContas::calcular(
            &l.raiz,
            &[l.criacoes.clone(), vec![c.clone()]].concat(),
            &[l.eventos.clone(), vec![e]].concat(),
        );
        assert_eq!(desconhecida.conta(&c.id()).unwrap().substitui, [9; 32], "a criação vale");
        assert!(desconhecida.substituidas.is_empty());
        let (c, e, caio) = nova(&l, bia.conta);
        l.criacoes.push(c.clone());
        l.eventos.push(e);
        for inverter in [false, true] {
            let mut criacoes = l.criacoes.clone();
            if inverter {
                criacoes.reverse();
            }
            let e = EstadoDasContas::calcular(&l.raiz, &criacoes, &l.eventos);
            assert_eq!(e.conta(&c.id()).unwrap().substitui, bia.conta);
            assert_eq!(e.substituidas, BTreeSet::from([bia.conta]));
            assert_eq!(e.conta(&bia.conta).unwrap().usuario_id, BIA, "a ligação da antiga não muda");
            assert!(!e.conta_ativa(&bia.conta), "não conta para nunca sem gerente");
            assert!(e.conta_pode_entrar(&bia.conta), "continua entrando");
            assert_eq!(e.situacao_da_linha(BIA), SituacaoDaLinha::Gerente);
            assert!(e.conta_ativa(&ana.conta) && e.conta_ativa(&c.id()));
        }
        // A Ana sai: o Caio cuida da loja. O Caio sai também: só sobraria a antiga, que não conta, e uma das saídas espera.
        l.eventos.push(sair(&ana, 9, 1));
        assert!(l.estado().efeito_saidas.anuladas.is_empty());
        l.eventos.push(sair(&caio, 9, 2));
        let e = l.estado();
        assert_eq!((e.efeito_saidas.anuladas.len(), e.efeito_saidas.efetiva.len()), (1, 1));
        assert!(e.conta_ativa(&ana.conta) != e.conta_ativa(&caio.conta), "uma das duas continua cuidando da loja");
    }

    /// `quem` promove `usuario` na hora dada. Sem as `conhecidas`, a criação é igual à da dev.3.
    fn promover(l: &mut Loja, quem: &Gerente, usuario: &str, quando: &str, conhecidas: Option<Vec<Resumo>>) -> Gerente {
        let pacote = quem.pacote.para_conta_nova().unwrap();
        let cadeados = cadeados_de(&pacote, "senha nova", None);
        let par = quem.pacote.par_conta().unwrap();
        let criador = Criador { par: &par, conta: quem.conta, ponta: l.ponta(quem) };
        let c = Criacao::assinar_apos(
            &pacote.par_loja().unwrap(),
            &pacote.par_conta().unwrap(),
            Some(&criador),
            LOJA,
            usuario,
            0,
            false,
            NENHUM,
            cadeados.resumo(),
            quando,
            conhecidas,
            None,
            None,
        );
        let conta = c.id();
        let corpo = CorpoEvento::Cadeados(cadeados);
        l.eventos.push(Evento::assinar(&pacote.par_conta().unwrap(), conta, (0, conta), corpo, quando));
        l.criacoes.push(c);
        Gerente { pacote, conta }
    }

    /// A situação da `usuario` com as `saidas`, igual com os registros em qualquer ordem.
    fn situacao_em_toda_ordem(l: &Loja, saidas: &[Evento], usuario: &str) -> SituacaoDaLinha {
        let e = com_saidas(l, saidas);
        let mut ao_contrario = l.clone();
        ao_contrario.criacoes.reverse();
        ao_contrario.eventos.reverse();
        for o in ordens(saidas.len()) {
            let saidas: Vec<Evento> = o.into_iter().map(|i| saidas[i].clone()).collect();
            assert_eq!(com_saidas(l, &saidas), e);
            assert_eq!(com_saidas(&ao_contrario, &saidas), e);
        }
        e.situacao_da_linha(usuario)
    }

    /// A criação da dev.3 não diz quais saídas conhecia. A saída de antes não alcança a promoção seguinte; a de depois,
    /// sim, mesmo pela conta antiga, num computador que ainda não sabia da promoção.
    #[test]
    fn dev3_a_saida_de_antes_nao_alcanca_a_promocao_seguinte() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let senha = senha_de_operador();
        let operadora = SituacaoDaLinha::OperadorPorSaida { senha_inicial: senha.clone() };
        let saiu = deixar_com(&bia, 5, &senha, 30);
        let so_a_dela = std::slice::from_ref(&saiu);
        assert_eq!(situacao_em_toda_ordem(&l, so_a_dela, BIA), operadora, "ninguém promoveu de novo");
        let nova = promover(&mut l, &ana, BIA, "2026-12-13T08:40:00-03:00", None);
        assert_eq!(situacao_em_toda_ordem(&l, so_a_dela, BIA), SituacaoDaLinha::Gerente);
        let e = com_saidas(&l, so_a_dela);
        assert!(!e.conta_pode_entrar(&bia.conta) && e.conta_pode_entrar(&nova.conta), "só a conta nova");
        assert_eq!(e.conta_da_senha(BIA), Some(nova.conta));
        // A Ana sai depois: a Bia cuida da loja, e nenhuma saída precisa esperar.
        let com_a_ana = [saiu.clone(), sair_vendo(&ana, 9, &[&bia], 50)];
        assert_eq!(situacao_em_toda_ordem(&l, &com_a_ana, BIA), SituacaoDaLinha::Gerente);
        assert_eq!(situacao_em_toda_ordem(&l, &com_a_ana, ANA), SituacaoDaLinha::SaiuDaLoja);
        assert!(com_saidas(&l, &com_a_ana).efeito_saidas.anuladas.is_empty());
        // As saídas de depois valem: a da conta nova e a da antiga.
        for depois in [deixar_com(&nova, 5, &senha, 55), deixar_com(&bia, 6, &senha, 55)] {
            assert_eq!(situacao_em_toda_ordem(&l, &[saiu.clone(), depois], BIA), operadora);
        }
        // Promovida ainda outra vez, depois das duas.
        let duas = [saiu, deixar_com(&nova, 5, &senha, 55)];
        promover(&mut l, &ana, BIA, "2026-12-13T09:00:00-03:00", None);
        assert_eq!(situacao_em_toda_ordem(&l, &duas, BIA), SituacaoDaLinha::Gerente);
    }

    /// A promoção da dev.3 que não veio depois de "deixar de ser gerente" continua alcançada pela saída. Quem promove é o
    /// Caio, criado antes da Bia: os registros não dizem se ele a conhecia, e só resta a data.
    #[test]
    fn dev3_a_promocao_que_a_saida_ainda_alcanca() {
        let senha = senha_de_operador();
        let operadora = SituacaoDaLinha::OperadorPorSaida { senha_inicial: senha.clone() };
        // (quando a conta nova nasceu, a saída da Bia às 8h30, o que ela passa a ser)
        let casos = [
            ("2026-12-13T08:10:00-03:00", false, operadora.clone(), "um registro antigo que chegou tarde"),
            ("2026-12-13T08:29:00-03:00", false, SituacaoDaLinha::Gerente, "os relógios com 1 minuto de diferença"),
            ("2026-12-13T08:40:00-03:00", true, SituacaoDaLinha::SaiuDaLoja, "quem saiu da loja não volta assim"),
        ];
        for (quando, da_loja, esperada, caso) in casos {
            let (mut l, ana) = criar_loja();
            let caio = l.criar_gerente(&ana, CAIO);
            let bia = l.criar_gerente(&ana, BIA);
            promover(&mut l, &caio, BIA, quando, None);
            let s = if da_loja { sair_vendo(&bia, 5, &[], 30) } else { deixar_com(&bia, 5, &senha, 30) };
            assert_eq!(situacao_em_toda_ordem(&l, std::slice::from_ref(&s), BIA), esperada, "{caso}");
            // Só quem perdeu a promoção pela hora da saída recebe o aviso.
            let avisada = com_saidas(&l, &[s]).perdeu_a_promocao_da_dev3(BIA).is_some();
            assert_eq!(avisada, matches!(esperada, SituacaoDaLinha::OperadorPorSaida { .. }), "{caso}");
        }
        // A chave da própria Bia, já fora, não a promove de novo.
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        promover(&mut l, &bia, BIA, "2026-12-13T08:40:00-03:00", None);
        assert_eq!(situacao_em_toda_ordem(&l, &[deixar_com(&bia, 5, &senha, 30)], BIA), operadora);
    }

    /// A dev.3 só promovia de novo quem ela já via fora. Se quem promoveu conhecia a conta que saiu, a saída dela veio antes,
    /// por mais adiantado que estivesse o relógio de quem saiu. Aqui a Bia sai às 8h30 e é promovida às 8h10.
    #[test]
    fn dev3_a_saida_que_quem_promoveu_ja_via_nao_depende_do_relogio() {
        let senha = senha_de_operador();
        let operadora = SituacaoDaLinha::OperadorPorSaida { senha_inicial: senha.clone() };
        let cedo = "2026-12-13T08:10:00-03:00";
        // Quem promove: a Ana, que criou a Bia; o Caio, criado depois da Bia; o Caio, criado antes, que pode não saber dela.
        for (caso, esperada) in [
            ("a Ana", SituacaoDaLinha::Gerente),
            ("o Caio criado depois", SituacaoDaLinha::Gerente),
            ("o Caio criado antes", operadora.clone()),
        ] {
            let (mut l, ana) = criar_loja();
            let antes = l.criar_gerente(&ana, CAIO);
            let bia = l.criar_gerente(&ana, BIA);
            let depois = l.criar_gerente(&ana, "0193a1b2-c3d4-7e5f-8a9b-000000000004");
            let quem = [("a Ana", &ana), ("o Caio criado depois", &depois), ("o Caio criado antes", &antes)]
                .into_iter()
                .find(|(nome, _)| *nome == caso)
                .unwrap()
                .1;
            let nova = promover(&mut l, quem, BIA, cedo, None);
            let saiu = deixar_com(&bia, 5, &senha, 30);
            assert_eq!(situacao_em_toda_ordem(&l, std::slice::from_ref(&saiu), BIA), esperada, "{caso}");
            assert!(
                !com_saidas(&l, std::slice::from_ref(&saiu)).conta_pode_entrar(&bia.conta),
                "{caso}: a conta antiga"
            );
            // Uma saída feita depois da nova promoção vale: a da conta nova, a da antiga num computador que ainda não sabia
            // de nada, e a que diz "sair da loja".
            for depois in [deixar_com(&nova, 5, &senha, 55), deixar_com(&bia, 6, &senha, 55)] {
                assert_eq!(situacao_em_toda_ordem(&l, &[saiu.clone(), depois], BIA), operadora, "{caso}");
            }
            if esperada == SituacaoDaLinha::Gerente {
                let da_loja = [saiu.clone(), sair_vendo(&bia, 6, &[], 55)];
                assert_eq!(situacao_em_toda_ordem(&l, &da_loja, BIA), SituacaoDaLinha::SaiuDaLoja, "{caso}");
            }
        }
        // Saiu e voltou duas vezes, sempre com o relógio de quem sai 20 minutos adiantado.
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let segunda = promover(&mut l, &ana, BIA, cedo, None);
        let terceira = promover(&mut l, &ana, BIA, "2026-12-13T08:12:00-03:00", None);
        let saidas = [deixar_com(&bia, 5, &senha, 30), deixar_com(&segunda, 5, &senha, 32)];
        assert_eq!(situacao_em_toda_ordem(&l, &saidas, BIA), SituacaoDaLinha::Gerente);
        assert_eq!(com_saidas(&l, &saidas).conta_da_senha(BIA), Some(terceira.conta));
    }

    fn juntar(anterior: &str, principal: &str, data: u32, contas: &[&Gerente], apos: &[&Evento]) -> CorpoEvento {
        let contas: BTreeSet<_> = contas.iter().map(|g| id_curto(&g.conta)).collect();
        let apos: BTreeSet<_> = apos.iter().map(|e| e.resumo()).collect();
        CorpoEvento::JuntarUsuarios(JuntarUsuarios {
            anterior: anterior.into(),
            principal: principal.into(),
            data: data.to_string(),
            contas: contas.into_iter().collect(),
            apos: apos.into_iter().collect(),
            gerente: false,
            taxa: None,
        })
    }

    fn retirar(alvo: &Gerente, excluir: bool, juncoes: &[&Evento]) -> CorpoEvento {
        let mut juncoes: Vec<_> = juncoes.iter().map(|e| e.resumo()).collect();
        juncoes.sort_unstable();
        CorpoEvento::RetirarGerencia(RetirarGerencia {
            alvo: alvo.conta,
            excluir,
            tentativa: 0,
            vistas: vec![],
            juncoes,
            manter_senha: false,
        })
    }

    const DORA: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000004";

    /// Junções em roda, feitas em caixas sem rede. Todas valem: a pessoa é uma só, à vista fica o cadastro da de maior data, e
    /// a gerência continua. Igual em qualquer ordem de chegada.
    #[test]
    fn juncoes_em_roda_sao_uma_pessoa_so() {
        let marias = [BIA, CAIO, DORA];
        for n in [2, 3] {
            let (mut l, ana) = criar_loja();
            let contas: Vec<Gerente> = marias[..n].iter().map(|id| l.criar_gerente(&ana, id)).collect();
            let ponta = l.ponta(&ana);
            let juntas: Vec<Evento> = (0..n)
                .map(|i| {
                    let (um, outro) = (i, (i + 1) % n);
                    let corpo = juntar(marias[um], marias[outro], i as u32, &[&contas[um], &contas[outro]], &[]);
                    evento(&ana, ponta, corpo)
                })
                .collect();
            let (fica, saem) = (marias[0], &marias[1..n]);
            assert_eq!(situacao_em_toda_ordem(&l, &juntas, fica), SituacaoDaLinha::Gerente, "{n} cadastros");
            let e = com_saidas(&l, &juntas);
            assert_eq!(e.vinculos, saem.iter().map(|id| (id.to_string(), fica.to_string())).collect());
            assert_eq!(e.contas_que_entram(fica).count(), n);
            for j in &juntas {
                let pedido = e.resultado_do_pedido(&j.resumo()).unwrap();
                let ficou = matches!(&j.corpo, CorpoEvento::JuntarUsuarios(j) if j.principal == fica);
                let outro = ResultadoDoPedido::OutroCadastro(fica.into());
                assert_eq!(pedido, if ficou { ResultadoDoPedido::Feito } else { outro });
            }
        }
    }

    /// Uma retirada, contra qualquer cadastro da pessoa, vale para ela inteira. Só não alcança o que quem juntou, ou promoveu,
    /// já conhecia.
    #[test]
    fn a_retirada_vale_para_a_pessoa_inteira() {
        let (mut l, ana) = criar_loja();
        let (um, dois) = (l.criar_gerente(&ana, BIA), l.criar_gerente(&ana, CAIO));
        let ponta = l.ponta(&ana);
        for alvo in [&um, &dois] {
            for excluir in [false, true] {
                let tirou = evento(&ana, ponta, retirar(alvo, excluir, &[]));
                let junta = |apos: &[&Evento]| evento(&ana, ponta, juntar(BIA, CAIO, 1, &[&um, &dois], apos));
                let sem_saber = situacao_em_toda_ordem(&l, &[tirou.clone(), junta(&[])], CAIO);
                match sem_saber {
                    SituacaoDaLinha::SaiuDaLoja => assert!(excluir),
                    SituacaoDaLinha::OperadorPorSaida { .. } => assert!(!excluir),
                    outra => panic!("{outra:?}"),
                }
                // Sozinha, ela só alcança o cadastro dela.
                let outro = if alvo.conta == um.conta { CAIO } else { BIA };
                assert_eq!(situacao_em_toda_ordem(&l, std::slice::from_ref(&tirou), outro), SituacaoDaLinha::Gerente);
                // Quem juntou já sabia, e a manteve.
                let sabendo = situacao_em_toda_ordem(&l, &[tirou.clone(), junta(&[&tirou])], CAIO);
                assert_eq!(sabendo, SituacaoDaLinha::Gerente);
            }
        }
    }

    /// Um gerente juntou e escolheu o cargo de gerente; outro, sem saber, passou a pessoa para caixa: falta confirmar. Se ele já
    /// sabia da junção, se ela não escolheu cargo nenhum ou se a própria pessoa deixou a gerência, não falta nada.
    #[test]
    fn as_escolhas_opostas_pedem_a_confirmacao_do_cargo() {
        let (mut l, ana) = criar_loja();
        let (um, dois) = (l.criar_gerente(&ana, BIA), l.criar_gerente(&ana, CAIO));
        let ponta = l.ponta(&ana);
        let CorpoEvento::JuntarUsuarios(mut j) = juntar(BIA, CAIO, 1, &[&um, &dois], &[]) else { unreachable!() };
        let sem_escolha = evento(&ana, ponta, CorpoEvento::JuntarUsuarios(j.clone()));
        j.gerente = true;
        let junta = evento(&ana, ponta, CorpoEvento::JuntarUsuarios(j));
        let sem_saber = evento(&ana, ponta, retirar(&um, false, &[]));
        let sabendo = evento(&ana, (junta.posicao, junta.resumo()), retirar(&um, false, &[&junta]));
        let excluiu = evento(&ana, ponta, retirar(&um, true, &[]));
        let deixou = deixar_com(&dois, 5, &senha_de_operador(), 1);
        let pede_com = |junta: &Evento, saidas: &[&Evento]| {
            let mut es: Vec<Evento> = saidas.iter().map(|e| (*e).clone()).collect();
            es.push(junta.clone());
            situacao_em_toda_ordem(&l, &es, CAIO);
            let e = com_saidas(&l, &es);
            assert_ne!(e.situacao_da_linha(CAIO), SituacaoDaLinha::Gerente);
            assert_eq!(e.resultado_do_pedido(&junta.resumo()), Some(ResultadoDoPedido::OutraDecisao));
            e.cargo_a_confirmar(CAIO)
        };
        let pede = |saidas: &[&Evento]| pede_com(&junta, saidas);
        assert!(pede(&[&sem_saber]) && !pede_com(&sem_escolha, &[&sem_saber]));
        assert!(!pede(&[&sabendo]) && !pede(&[&sem_saber, &sabendo]));
        assert!(!pede(&[&excluiu]) && !pede(&[&sem_saber, &deixou]));
    }

    /// Entre as retiradas de gerentes diferentes contra a mesma pessoa, sair da loja vale mais que passar para caixa, seja qual
    /// for a posição na corrente de cada um.
    #[test]
    fn excluir_vale_mais_que_passar_para_caixa() {
        let (mut l, ana) = criar_loja();
        let (bia, caio) = (l.criar_gerente(&ana, BIA), l.criar_gerente(&ana, CAIO));
        for (quem_exclui, quem_rebaixa) in [(&ana, &caio), (&caio, &ana)] {
            let exclui = evento(quem_exclui, l.ponta(quem_exclui), retirar(&bia, true, &[]));
            let rebaixa = evento(quem_rebaixa, l.ponta(quem_rebaixa), retirar(&bia, false, &[]));
            let os_dois = [exclui.clone(), rebaixa.clone()];
            assert_eq!(situacao_em_toda_ordem(&l, &os_dois, BIA), SituacaoDaLinha::SaiuDaLoja);
            let e = com_saidas(&l, &os_dois);
            assert_eq!(e.resultado_do_pedido(&exclui.resumo()), Some(ResultadoDoPedido::Feito));
            assert_eq!(e.resultado_do_pedido(&rebaixa.resumo()), Some(ResultadoDoPedido::OutraDecisao));
        }
    }

    /// A promoção da dev.3 com as saídas da dev.4: vale o que a saída cita, e a retirada por outro gerente, que a dev.3
    /// não conhecia, alcança a conta.
    #[test]
    fn dev3_a_promocao_com_as_saidas_da_dev4() {
        let (mut l, ana) = criar_loja();
        let bia = l.criar_gerente(&ana, BIA);
        let nova = promover(&mut l, &ana, BIA, "2026-12-13T08:40:00-03:00", None);
        let marca = crate::usuarios::MARCADOR_DE_CAIXA_POR_RETIRADA;
        let deixar = |outras: Vec<Resumo>, sal| {
            let corpo = DeixarDeSerGerente { outras, vistas: vec![], senha_operador: marca.into() };
            saida(&bia, 5, CorpoEvento::DeixarDeSerGerente(corpo), sal)
        };
        let gerente = |s: Evento| situacao_em_toda_ordem(&l, &[s], BIA) == SituacaoDaLinha::Gerente;
        assert!(gerente(deixar(vec![], 30)), "promovida depois da saída");
        assert!(!gerente(deixar(vec![], 50)), "a saída veio depois");
        let depois = com_saidas(&l, &[deixar(vec![], 50)]);
        assert_eq!(depois.perdeu_a_promocao_da_dev3(BIA), None, "a dev.3 nunca viu esta saída");
        assert!(!gerente(deixar(vec![nova.conta], 30)), "a saída cita a conta nova");
        let retirar = RetirarGerencia {
            alvo: bia.conta,
            excluir: false,
            tentativa: 0,
            vistas: vec![],
            juncoes: vec![],
            manter_senha: false,
        };
        let ponta = l.ponta(&ana);
        assert!(!gerente(evento_em(&ana, ponta, CorpoEvento::RetirarGerencia(retirar), "2026-12-13T08:30:00-03:00")));
    }

    /// A promoção de agora sempre diz o que conhecia, e isso é assinado: a data dela não conta.
    #[test]
    fn a_promocao_que_diz_as_saidas_nao_depende_da_data() {
        let senha = senha_de_operador();
        for (quando, conhecia) in [("2026-12-13T08:40:00-03:00", false), ("2026-12-13T08:10:00-03:00", true)] {
            let (mut l, ana) = criar_loja();
            let bia = l.criar_gerente(&ana, BIA);
            let saiu = deixar_com(&bia, 5, &senha, 30);
            let conhecidas = if conhecia { vec![saiu.resumo()] } else { vec![] };
            promover(&mut l, &ana, BIA, quando, Some(conhecidas));
            let gerente = situacao_em_toda_ordem(&l, &[saiu], BIA) == SituacaoDaLinha::Gerente;
            assert_eq!(gerente, conhecia, "promovida às {quando}");
        }
    }

    /// Os bytes assinados da criação da dev.3 não mudaram, e a marca das de agora não se põe nem se tira sem assinar.
    #[test]
    fn dev3_a_assinatura_da_criacao_continua_valida() {
        let (mut l, ana) = criar_loja();
        promover(&mut l, &ana, BIA, DATA, None);
        promover(&mut l, &ana, CAIO, DATA, Some(vec![]));
        let (antiga, de_agora) = (&l.criacoes[1], &l.criacoes[2]);
        let da_dev3 = |c: &Criacao| {
            Corpo::novo()
                .texto(&c.loja_id)
                .fixo(&c.chave_nova)
                .fixo(&c.criador)
                .numero(c.criador_posicao)
                .fixo(&c.criador_anterior)
                .texto(&c.usuario_id)
                .numero(c.vagas)
                .booleano(c.sucessor)
                .fixo(&c.substitui)
                .fixo(&c.resumo_cadeados)
                .texto(&c.criada_em)
                .fim()
        };
        assert_eq!(antiga.corpo(), da_dev3(antiga));
        assert_eq!(de_agora.corpo(), [da_dev3(de_agora), vec![0; 4]].concat());
        let json = |c: &Criacao| c.para_json().unwrap();
        assert!(!json(antiga).contains("aposSaidas") && json(de_agora).contains(r#""aposSaidas":[]"#));
        for c in [antiga, de_agora] {
            assert_eq!(Criacao::de_json(&json(c)).as_ref(), Some(c));
            assert!(c.confere_sem_o_criador(&l.raiz));
            let mut mudada = c.clone();
            mudada.apos_saidas = if c.apos_saidas.is_none() { Some(vec![]) } else { None };
            assert!(!mudada.confere_sem_o_criador(&l.raiz));
        }
    }

    /// A saída da pessoa também encerra o acesso pela conta duplicada.
    #[test]
    fn f017_a_regra_da_linha_com_duas_contas() {
        let (mut l, a1) = criar_loja();
        l.criar_gerente(&a1, BIA);
        let a2 = l.criar_gerente(&a1, ANA);
        let e = l.estado();
        assert_eq!(e.situacao_da_linha(CAIO), SituacaoDaLinha::SemConta);
        assert_eq!(e.derivadas_da_linha(CAIO), None);
        assert_eq!(e.contas_ativas_na_linha(ANA), 2);
        let e = com_saidas(&l, &[sair(&a1, 5, 1)]);
        assert_eq!(e.situacao_da_linha(ANA), SituacaoDaLinha::SaiuDaLoja);
        assert_eq!(e.contas_ativas_na_linha(ANA), 0);
        for (p1, p2) in [(5, 9), (9, 5)] {
            for a1_menor in [true, false] {
                let senha = senha_de_operador();
                let (s1, s2) = (0..600)
                    .map(|i| (deixar_com(&a1, p1, &senha, i), sair_vendo(&a2, p2, &[], i)))
                    .find(|(x, y)| (x.resumo() < y.resumo()) == a1_menor)
                    .unwrap();
                let e = com_saidas(&l, &[s1, s2]);
                assert_eq!(e.situacao_da_linha(ANA), SituacaoDaLinha::SaiuDaLoja, "sair da loja vence");
            }
        }
        // As saídas antigas gravavam senhas de caixa próprias. Vale a mais recente.
        let (um, dois) = (senha_de_operador(), senha_de_operador());
        let linha = |senhas: [&str; 2]| {
            com_saidas(&l, &[deixar_com(&a1, 5, senhas[0], 0), deixar_com(&a2, 5, senhas[1], 1)]).situacao_da_linha(ANA)
        };
        assert_eq!(linha([&um, &dois]), SituacaoDaLinha::OperadorPorSaida { senha_inicial: dois.clone() });
        assert_eq!(linha([&um, &um]), SituacaoDaLinha::OperadorPorSaida { senha_inicial: um.clone() });
    }
}
