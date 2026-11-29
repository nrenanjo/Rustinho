//! 0.9.19 Beta, fase B (010, T003; doc 23 v15 §4.3; desenho da fase B v6 §3.3, D3, D10, E14, F2, F9, H12): as contas
//! dos gerentes.
//!
//! - **A criação** ([`Criacao`]): a chave nova, o criador e a posição dela na corrente do criador, o `usuario_id`, as
//!   vagas, o sucessor, o "substitui", o resumo dos cadeados iniciais e a data, com **três assinaturas sobre o mesmo
//!   corpo**: a da loja, a do criador e a da chave nova. **O id da conta é o resumo da criação** (sem as assinaturas):
//!   duas criações da mesma chave nova são duas contas.
//! - **A primeira criação** (a do primeiro gerente, na criação da loja) é a única sem criador e só tem duas assinaturas
//!   (E14); ela só vale se o id dela for o `conta_primeira` da linha-raiz (D3). Grava `vagas = 0` (F9).
//! - **Os eventos** ([`Evento`]): a conta, a posição, o anterior, o corpo (na B, só o conjunto de cadeados), a data e a
//!   assinatura da chave própria da conta.
//! - **A corrente:** a criação de uma conta é o nó de posição 0 da corrente dela; o primeiro evento (posição 1) é o
//!   conjunto de cadeados que a criação resumiu (F2); cada evento cita o anterior, da mesma conta, na posição de baixo.
//!   Uma criação feita por um gerente é também um evento da corrente dele, na posição `criador_posicao` (E14).
//! - **O estado** ([`EstadoDasContas::calcular`]) é calculado do conjunto de criações e eventos e é o mesmo em qualquer
//!   ordem de chegada: um item vale se o que vem antes dele vale e as assinaturas conferem. **Nada que já valia deixa de
//!   valer** (não há disputa: duas pontas na mesma posição convivem). O cálculo usa uma fila (cada item é acordado pelo
//!   nó de que depende), sem varredura repetida.
//! - **Os tamanhos máximos** ([`formato::tamanho`]) valem na origem e na chegada ([`Criacao::de_json`],
//!   [`Evento::de_json`]).

use std::collections::{BTreeMap, HashMap, VecDeque};

use ring::signature::Ed25519KeyPair;
use serde::{Deserialize, Serialize};

use super::formato::{self, hex_64_opcional, hex_fixo, tamanho, Corpo, DominioBeta, Resumo, NENHUM};
use super::loja::{publica_de, Cadeados, LinhaRaiz};
use super::{Assinatura, Chave};
use crate::erro::{Erro, Resultado};

/// O máximo de vagas que uma criação entrega (doc 23 §4.3: de 0 a 63).
pub const VAGAS_MAXIMAS: u32 = 63;
/// As vagas que a B grava numa criação que não é a primeira (E14; a A passa a validar).
pub const VAGAS_PADRAO: u32 = 2;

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
    /// `criador`, é a primeira criação (a do primeiro gerente: `vagas`, `sucessor` e `substitui` vão zerados, F9).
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
        Corpo::novo()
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
            .texto(&self.criada_em)
            .fim()
    }

    /// O id da conta: o resumo da criação.
    pub fn id(&self) -> Resumo {
        formato::resumo(DominioBeta::ContaCriacao, &self.corpo())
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
        } else {
            // A posição 1 de toda corrente é o primeiro conjunto de cadeados: uma criação começa na 2.
            self.criador_posicao >= 2 && self.criador_anterior != NENHUM && self.assinatura_criador.is_some()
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

/// O corpo de um evento de conta. Na B, só o conjunto de cadeados; os outros tipos (deixar de ser gerente, sair,
/// passar e aceitar vagas) entram na A. Um tipo que este programa não conhece é descartado na leitura.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum CorpoEvento {
    Cadeados(Cadeados),
}

impl CorpoEvento {
    /// O nome do tipo, como entra no corpo assinado.
    pub fn tipo(&self) -> &'static str {
        match self {
            CorpoEvento::Cadeados(_) => "cadeados",
        }
    }

    fn bytes(&self) -> Vec<u8> {
        match self {
            CorpoEvento::Cadeados(c) => c.corpo(),
        }
    }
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

    /// O formato confere (a assinatura é conferida com a chave da conta, no cálculo)?
    pub fn forma_valida(&self) -> bool {
        self.posicao >= 1 && self.conta != NENHUM && self.anterior != NENHUM && formato::data_valida(&self.assinado_em)
    }

    /// O tamanho máximo do tipo.
    fn maximo(&self) -> usize {
        match self.corpo {
            CorpoEvento::Cadeados(_) => tamanho::CADEADOS,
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
        return Err(Erro::validacao(format!(
            "O registro ficou maior do que o permitido ({} bytes; o máximo é {maximo}).",
            t.len()
        )));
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
    pub usuario_id: String,
    /// O criador (nenhum na primeira).
    pub criador: Option<Resumo>,
    /// O resumo dos cadeados que a criação prometeu.
    pub resumo_cadeados: Resumo,
    /// Os nós da corrente que valem: resumo → posição. A criação da própria conta é o nó de posição 0; as criações
    /// que esta conta assinou também são nós dela (E14).
    pub nos: BTreeMap<Resumo, u32>,
    /// O conjunto de cadeados que vale: o de maior posição e, no empate, o de menor resumo (doc 23 §4.3).
    pub cadeados: Option<(u32, Resumo, Cadeados)>,
}

/// O estado calculado das contas de uma loja.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoDasContas {
    pub contas: BTreeMap<Resumo, Conta>,
    /// Os itens descartados de vez (formato, assinatura, a segunda criação sem criador, a posição errada, o primeiro
    /// conjunto de cadeados diferente do prometido).
    pub descartados: usize,
    /// Os itens que esperam o anterior (ainda não chegou): não valem, mas não são descartados.
    pub esperando: usize,
}

/// Um item à espera do nó de que depende.
#[derive(Clone, Copy)]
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
    /// Todas as cópias descartadas (o número).
    Descartado(usize),
}

impl EstadoDasContas {
    /// O estado a partir da linha-raiz (já conferida) e de todas as criações e eventos guardados. O resultado não
    /// depende da ordem das listas.
    pub fn calcular(raiz: &LinhaRaiz, criacoes: &[Criacao], eventos: &[Evento]) -> EstadoDasContas {
        let mut estado = EstadoDasContas::default();
        // Os candidatos de cada item, sem repetição. Cópias com o mesmo corpo (o mesmo id ou o mesmo resumo) e
        // assinaturas diferentes ficam todas como candidatas: só uma pode ser a verdadeira (a Ed25519 é
        // determinística), e a escolha é pela conferência, nunca pela ordem de chegada. Assim, uma cópia com a
        // assinatura estragada que chega antes não derruba a boa.
        let mut cs: BTreeMap<Resumo, Vec<&Criacao>> = BTreeMap::new();
        for c in criacoes {
            if c.confere_sem_o_criador(raiz) {
                let v = cs.entry(c.id()).or_default();
                if !v.contains(&c) {
                    v.push(c);
                }
            } else {
                estado.descartados += 1;
            }
        }
        let mut es: BTreeMap<Resumo, Vec<&Evento>> = BTreeMap::new();
        for e in eventos {
            if e.forma_valida() {
                let v = es.entry(e.resumo()).or_default();
                if !v.contains(&e) {
                    v.push(e);
                }
            } else {
                estado.descartados += 1;
            }
        }
        let cs: Vec<(Resumo, Vec<&Criacao>)> = cs.into_iter().collect();
        let es: Vec<(Resumo, Vec<&Evento>)> = es.into_iter().collect();

        let mut esperando: HashMap<Resumo, Vec<Pendente>> = HashMap::new();
        let mut fila: VecDeque<Resumo> = VecDeque::new();
        for (i, (id, v)) in cs.iter().enumerate() {
            // Os candidatos de um id têm o mesmo corpo; na primeira criação todas as assinaturas já foram conferidas.
            let c = v[0];
            if c.primeira() {
                // D3: só a criação cujo id é o `conta_primeira` da linha-raiz; outra sem criador é descartada.
                if *id == raiz.conta_primeira {
                    estado.contas.insert(*id, Conta::nova(*id, c));
                    fila.push_back(*id);
                } else {
                    estado.descartados += v.len();
                }
            } else {
                esperando.entry(c.criador_anterior).or_default().push(Pendente::Criacao(i));
            }
        }
        for (i, (_, v)) in es.iter().enumerate() {
            esperando.entry(v[0].anterior).or_default().push(Pendente::Evento(i));
        }

        while let Some(no) = fila.pop_front() {
            let Some(acordados) = esperando.remove(&no) else { continue };
            let mut continuam = Vec::new();
            for p in acordados {
                let r = match p {
                    Pendente::Criacao(i) => estado.acordar_criacao(cs[i].0, &cs[i].1),
                    Pendente::Evento(i) => estado.acordar_evento(es[i].0, &es[i].1),
                };
                match r {
                    Despertar::Valeu(novo, recusadas) => {
                        fila.push_back(novo);
                        estado.descartados += recusadas;
                    }
                    Despertar::Espera => continuam.push(p),
                    Despertar::Descartado(n) => estado.descartados += n,
                }
            }
            if !continuam.is_empty() {
                esperando.entry(no).or_default().extend(continuam);
            }
        }
        estado.esperando = esperando.values().map(Vec::len).sum();
        estado
    }

    /// Acorda os candidatos de uma criação (o mesmo corpo): vale o primeiro cuja assinatura do criador confere.
    fn acordar_criacao(&mut self, id: Resumo, candidatos: &[&Criacao]) -> Despertar {
        let c0 = candidatos[0];
        let Some(criador) = self.contas.get(&c0.criador) else { return Despertar::Espera };
        let Some(&abaixo) = criador.nos.get(&c0.criador_anterior) else { return Despertar::Espera };
        // A posição de um nó numa corrente é uma só: a posição errada nunca vai valer.
        if abaixo.checked_add(1) != Some(c0.criador_posicao) || self.contas.contains_key(&id) {
            return Despertar::Descartado(candidatos.len());
        }
        let corpo = c0.corpo();
        let boa = candidatos.iter().find(|c| {
            let assinatura = c.assinatura_criador.unwrap_or([0; 64]);
            formato::conferir(DominioBeta::ContaCriacao, &criador.chave, &corpo, &assinatura)
        });
        let Some(c) = boa else { return Despertar::Descartado(candidatos.len()) };
        if let Some(k) = self.contas.get_mut(&c.criador) {
            k.nos.insert(id, c.criador_posicao);
        }
        self.contas.insert(id, Conta::nova(id, c));
        Despertar::Valeu(id, candidatos.len() - 1)
    }

    /// Acorda os candidatos de um evento (o mesmo corpo): vale o primeiro cuja assinatura confere.
    fn acordar_evento(&mut self, resumo: Resumo, candidatos: &[&Evento]) -> Despertar {
        let e0 = candidatos[0];
        let Some(conta) = self.contas.get_mut(&e0.conta) else { return Despertar::Espera };
        let Some(&abaixo) = conta.nos.get(&e0.anterior) else { return Despertar::Espera };
        if abaixo.checked_add(1) != Some(e0.posicao) {
            return Despertar::Descartado(candidatos.len());
        }
        let corpo = e0.corpo_assinado();
        let boa = candidatos
            .iter()
            .find(|e| formato::conferir(DominioBeta::ContaEvento, &conta.chave, &corpo, &e.assinatura));
        let Some(e) = boa else { return Despertar::Descartado(candidatos.len()) };
        let CorpoEvento::Cadeados(cadeados) = &e.corpo;
        // F2: o primeiro evento (posição 1) é exatamente o conjunto de cadeados que a criação resumiu.
        if e.posicao == 1 && cadeados.resumo() != conta.resumo_cadeados {
            return Despertar::Descartado(candidatos.len());
        }
        conta.nos.insert(resumo, e.posicao);
        let melhor = match &conta.cadeados {
            None => true,
            Some((p, r, _)) => (e.posicao, std::cmp::Reverse(resumo)) > (*p, std::cmp::Reverse(*r)),
        };
        if melhor {
            conta.cadeados = Some((e.posicao, resumo, cadeados.clone()));
        }
        Despertar::Valeu(resumo, candidatos.len() - 1)
    }

    /// 010 (T006a; aviso da revisão 14): das criações e dos eventos de `criacoes` e `eventos`, as cópias que valem
    /// neste estado (o nó está na corrente, e a assinatura desta cópia confere). Quem guarda o que chegou guarda só
    /// estas: uma cópia com a assinatura estragada, com o mesmo resumo, nunca ocupa o lugar da boa. Cada nó sai uma vez.
    pub fn copias_que_valem<'a>(
        &self,
        raiz: &LinhaRaiz,
        criacoes: &'a [Criacao],
        eventos: &'a [Evento],
    ) -> (Vec<&'a Criacao>, Vec<&'a Evento>) {
        let mut vistos: std::collections::BTreeSet<Resumo> = std::collections::BTreeSet::new();
        let mut cs = Vec::new();
        for c in criacoes {
            let id = c.id();
            if vistos.contains(&id) || !self.contas.contains_key(&id) || !c.confere_sem_o_criador(raiz) {
                continue;
            }
            let vale = if c.primeira() {
                id == raiz.conta_primeira
            } else {
                self.contas.get(&c.criador).is_some_and(|criador| {
                    criador.nos.get(&id) == Some(&c.criador_posicao)
                        && formato::conferir(
                            DominioBeta::ContaCriacao,
                            &criador.chave,
                            &c.corpo(),
                            &c.assinatura_criador.unwrap_or([0; 64]),
                        )
                })
            };
            if vale {
                vistos.insert(id);
                cs.push(c);
            }
        }
        let mut es = Vec::new();
        for e in eventos {
            let resumo = e.resumo();
            if vistos.contains(&resumo) || !e.forma_valida() {
                continue;
            }
            let vale = self.contas.get(&e.conta).is_some_and(|conta| {
                conta.nos.get(&resumo) == Some(&e.posicao)
                    && formato::conferir(DominioBeta::ContaEvento, &conta.chave, &e.corpo_assinado(), &e.assinatura)
            });
            if vale {
                vistos.insert(resumo);
                es.push(e);
            }
        }
        (cs, es)
    }

    /// A conta de um id, se ela vale.
    pub fn conta(&self, id: &Resumo) -> Option<&Conta> {
        self.contas.get(id)
    }

    /// As contas ligadas a uma linha da `usuario` (normalmente uma; duas só num ataque, doc 23 §4.3).
    pub fn contas_do_usuario<'a>(&'a self, usuario_id: &'a str) -> impl Iterator<Item = &'a Conta> + 'a {
        self.contas.values().filter(move |c| c.usuario_id == usuario_id)
    }

    /// A ponta da corrente de uma conta: o nó de maior posição e, no empate, o de menor resumo. O próximo evento (ou a
    /// próxima criação) dessa conta cita esta ponta (§3.3).
    pub fn ponta(&self, conta: &Resumo) -> Option<(u32, Resumo)> {
        let c = self.contas.get(conta)?;
        c.nos.iter().map(|(r, p)| (*p, *r)).min_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)))
    }
}

impl Conta {
    fn nova(id: Resumo, c: &Criacao) -> Conta {
        Conta {
            id,
            chave: c.chave_nova,
            usuario_id: c.usuario_id.clone(),
            criador: (!c.primeira()).then_some(c.criador),
            resumo_cadeados: c.resumo_cadeados,
            nos: BTreeMap::from([(id, 0)]),
            cadeados: None,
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

    /// Uma loja de teste: o primeiro gerente (Ana), com a senha e o código.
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
                VAGAS_PADRAO,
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
                2,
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
}
