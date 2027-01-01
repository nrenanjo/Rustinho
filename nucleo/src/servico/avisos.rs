//! Notificações do Início (0.9.15): cada uma tem uma categoria, que diz o
//! que a pessoa pode fazer com ela:
//!
//! - **informativa**: pode ser escondida até a meia-noite (ao voltar, mostra
//!   o estado de agora; o que perdeu a validade não volta). A que só conta o
//!   que já aconteceu (024: notícia e só informa) não volta mais;
//! - **atenção**: pode ser minimizada, nunca escondida nem descartada: fica
//!   até a condição acabar (vale depois de fechar e abrir o Rustinho);
//! - **crítica**: não se esconde nem se minimiza; fica expandida até ser
//!   resolvida.
//!
//! Informativa e atenção começam minimizadas (o quadrado com o ícone da
//! função, 0.9.16). Minimizar ou expandir é só apresentação (fica anotado
//! neste computador):
//! nunca resolve, apaga ou libera nada. Uma notificação some sozinha quando
//! a condição real que a gerou acaba. Cada condição tem um id: a mesma
//! condição atualiza a notificação, não cria outra.
//!
//! Quem monta um aviso não decide se ele aparece: todos, sem exceção, passam por [`filtrar`], e é lá que esconder,
//! minimizar e dispensar valem.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;

use crate::cadastros::sem_uso;
use crate::erro::{Erro, Resultado};
use crate::{backup, config, fiscal, numeros};

pub mod dispensa;

pub const INFORMATIVA: &str = "informativa";
pub const ATENCAO: &str = "atencao";
pub const CRITICA: &str = "critica";

/// T-07 (C8): horas sem trocar dados com um caixa da loja até a notificação
/// de atenção. Um dia inteiro: o caixa desligado à noite ou num feriado não
/// avisa; o que ficou fora da rede por mais tempo, sim.
pub const HORAS_SEM_CONTATO: i64 = 24;

// 024 T003 (`04` §1.1 e §2.3): as classes de aviso. A pessoa não vê o nome; vê quanto tempo o recado fica e se ele volta.
/// Pede ação: volta enquanto não se resolve.
pub const ACAO: &str = "acao";
/// O lembrete do dia: dispensado, volta em 45 minutos, como o que pede ação (dono, 25/12/2026, T161).
pub const DIA: &str = "dia";
/// Já aconteceu e só oferece um atalho: fica até o clique e não volta.
pub const NOTICIA: &str = "noticia";
/// Só informa: sai sozinho e não volta.
pub const INFORMA: &str = "informa";
/// Dura enquanto a condição durar (o modo seguro).
pub const ESTADO: &str = "estado";

/// O que vale para todo aviso com este `id`: a classe; se é grave; e se o trabalho está parado, e por isso a tela onde
/// ele se resolve também diz a mesma frase. O `id` que termina em ponto vale para todos que começam por ele.
#[derive(Debug)]
pub struct Regra {
    pub id: &'static str,
    pub classe: &'static str,
    pub grave: bool,
    pub parado: bool,
}

const fn regra(id: &'static str, classe: &'static str) -> Regra {
    Regra { id, classe, grave: false, parado: false }
}

impl Regra {
    const fn grave(mut self) -> Regra {
        self.grave = true;
        self
    }

    const fn parado(mut self) -> Regra {
        self.parado = true;
        self
    }
}

/// 024 T003 (`04` §3.1 e, para o que está parado, a lista única do §3.5): todo aviso do núcleo, um por um. O teste
/// `nucleo/tests/avisos_024_t003.rs` confere que não falta nem sobra nenhum.
pub const REGRAS: &[Regra] = &[
    regra("fechamento_inesperado.", ACAO),
    regra("queda_sem_pendencia.", INFORMA),
    regra("senha.", ACAO),
    regra("receber", DIA),
    regra("pagar", DIA),
    regra("cheques", DIA),
    regra("encomendas", DIA),
    regra("encomendas_numero_repetido", ACAO),
    regra("oficina_prontas", DIA),
    regra("oficina_atrasadas", DIA),
    regra("conflitos", ACAO),
    regra("vale_acertado_a_mais", ACAO),
    regra("codigos_bloqueio", ACAO).grave(),
    regra("codigos", ACAO),
    regra("codigos_pendentes", ACAO),
    regra("fiscal_loja", ACAO),
    regra("fiscal_notas", ACAO).parado(),
    regra("xml_pendencias", ACAO),
    regra("xml_lote_feito", NOTICIA),
    regra("xml_certezas", NOTICIA),
    regra("troca_parada", ACAO).grave().parado(),
    regra("troca_tentando", ACAO),
    regra("troca_voltou", INFORMA),
    regra("outra_loja", ACAO),
    regra("referencias", ACAO),
    regra("referencias_atrasadas", INFORMA),
    regra("nao_enviadas.", ACAO),
    regra("pendencias", ACAO),
    regra("backup", ACAO),
    regra("backup_nuvem", ACAO).parado(),
    regra("backup_protecao", ACAO),
    regra("restauracao_interrompida", ACAO).grave().parado(),
    regra("gaveta_da_restauracao", ACAO),
    regra("gaveta_de_outro_computador", ACAO),
    regra("p4.aprovar_este_caixa", ACAO).parado(),
    regra("p4.limite_da_loja", ACAO),
    regra("p4.assinado_por_desconhecida", ACAO),
    regra("p4.loja_sem_gerente", ACAO).grave(),
    regra("compatibilidade.", ACAO).parado(),
    regra("sem_contato.", ACAO),
    regra("banco_defeito", ESTADO).parado(),
    // 024 T005 (`04` §3.4).
    regra("rascunhos_desativados", ACAO),
    regra("caixa_entrou.", NOTICIA),
    // 0.9.20: o operador que está perto de sair por falta de uso.
    regra("conta_parada.", DIA),
    regra("relogio_contas", ACAO).grave(),
    // 024 T006 (`04` §3.4 e §3.5).
    regra("arquivos_sem_cnpj", ACAO).parado(),
    regra("notas_outro_cnpj", ACAO).parado(),
];

/// A regra deste aviso. Um `id` fora da tabela (não deveria existir) pede ação: nunca some sozinho.
pub fn regra_de(id: &str) -> &'static Regra {
    const FORA_DA_TABELA: Regra = regra("", ACAO);
    REGRAS
        .iter()
        .find(|r| if r.id.ends_with('.') { id.starts_with(r.id) } else { r.id == id })
        .unwrap_or(&FORA_DA_TABELA)
}

/// Um botão da pílula: o nome e o que ele faz.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Botao {
    pub nome: String,
    /// "abrir" leva ao destino abaixo. "detalhes" abre o quadro de detalhes, com o `resolver` e o `acao` do aviso.
    /// "resolver" chama `aviso_resolver`; "fazer_backup", uma cópia agora; "desfazer_lote", a pergunta de desfazer o lote
    /// do `alvo`; "guia", a navegação guiada até o `alvo`.
    pub acao: String,
    /// A função do menu; "receber" é a tela do crediário, que abre pelo Vender.
    pub funcao: String,
    pub secao: String,
    /// A vista dentro da seção (`02f` §1.2), para o aviso não parar na porta.
    pub vista: String,
    /// O que acende ao chegar: "parcela:<id>", "conta:<id>", "cheque:<id>", "pessoa:<id>", "lote:<id>" e os do `alvo` do
    /// aviso. Vazio: a vista inteira.
    pub alvo: String,
}

impl Botao {
    fn faz(nome: &str, acao: &str) -> Botao {
        Botao { nome: nome.into(), acao: acao.into(), ..Botao::default() }
    }

    fn abre(nome: &str, funcao: &str) -> Botao {
        Botao { funcao: funcao.into(), ..Botao::faz(nome, "abrir") }
    }

    /// Uma vista de Configurações.
    fn configuracoes(nome: &str, secao: &str, vista: &str) -> Botao {
        Botao { secao: secao.into(), vista: vista.into(), ..Botao::abre(nome, "configuracoes") }
    }

    fn em(mut self, secao: &str, vista: &str) -> Botao {
        self.secao = secao.into();
        self.vista = vista.into();
        self
    }

    fn alvo(mut self, alvo: &str) -> Botao {
        self.alvo = alvo.into();
        self
    }
}

/// Uma linha do quadro de detalhes da notificação expandida.
#[derive(Debug, Clone, Serialize)]
pub struct Detalhe {
    pub rotulo: String,
    pub valor: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Aviso {
    /// "receber", "pagar" ou "cheques".
    pub id: String,
    /// Dia a que o aviso se refere ("2026-10-15"); escondido vale só nele.
    pub dia: String,
    /// "Hoje" ou "Vencido".
    pub titulo: String,
    /// "2 parcelas a receber · R$ 341,89".
    pub texto: String,
    /// Segunda parte, em vermelho: "vencido R$ 120,00 de 3 clientes".
    pub atraso: String,
    /// Função do menu que abre ao clicar.
    pub funcao: String,
    /// "informativa", "atencao" ou "critica".
    pub categoria: String,
    /// Título da notificação expandida ("Atenção: caixa desatualizado").
    pub titulo_longo: String,
    /// A linha da notificação minimizada.
    pub resumo: String,
    /// Texto da notificação expandida (o problema e a consequência).
    pub descricao: String,
    /// Quadro de detalhes (vazio quando não precisa).
    pub detalhes: Vec<Detalhe>,
    /// Botão de ação ("Ver caixas") e onde ele leva (função + seção).
    pub acao: String,
    pub secao: String,
    /// C8 (9a, 9c, 10a; dev3.3): o registro exato, quando a notificação é sobre UM só
    /// ("conflito:<id>", "codigo:<tipo>|<código>", "caixa:<dispositivo>", "referencia:<tabela>|<chave>",
    /// "pendencia:<id>", "encomenda:<id>"). A tela o destaca; vazio = a lista (mais de um, ou sem registro).
    pub alvo: String,
    /// QT-1b: uma 2ª ação, que resolve o aviso pela pessoa ("Conferi"), pelo comando `aviso_resolver` (vazio = não há).
    pub resolver: String,
    /// Minimizada neste computador (só apresentação).
    pub minimizado: bool,

    // 024 T003 (`04` §2.3): o que a pílula do abismo usa. Os campos de cima continuam para as telas de hoje.
    /// `acao`, `dia`, `noticia`, `informa` ou `estado` (veja `REGRAS`).
    pub classe: String,
    /// A frase pronta da pílula, já no singular ou no plural.
    pub frase: String,
    /// Até dois.
    pub botoes: Vec<Botao>,
    /// O que distingue esta ocorrência da anterior (o dia, o lote). Vazia: o próprio `id` já distingue.
    pub marca: String,
    pub grave: bool,
    /// O trabalho está parado: a tela onde ele se resolve também diz a frase.
    pub parado: bool,
    /// Dispensado por esta pessoa e ainda não resolvido (acende a luzinha): veja [`dispensa`].
    pub guardado: bool,
    /// Uma pílula por assunto: os do mesmo assunto viram uma só, com a frase de `juntos` ou, sem ela, com a do primeiro.
    pub assunto: String,
    pub juntos: Option<Juntos>,
}

/// A frase e o botão quando há mais de um aviso do mesmo assunto (dois caixas sem contato).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Juntos {
    pub frase: String,
    pub botao: Botao,
}

impl Aviso {
    /// Aviso simples (uma linha), como os de antes.
    fn simples(id: &str, dia: &str, titulo: String, texto: String, atraso: String, funcao: &str) -> Aviso {
        let regra = regra_de(id);
        Aviso {
            id: id.into(),
            dia: dia.into(),
            titulo,
            texto,
            atraso,
            funcao: funcao.into(),
            categoria: INFORMATIVA.into(),
            titulo_longo: String::new(),
            resumo: String::new(),
            descricao: String::new(),
            detalhes: Vec::new(),
            acao: String::new(),
            secao: String::new(),
            alvo: String::new(),
            resolver: String::new(),
            minimizado: false,
            classe: regra.classe.into(),
            frase: String::new(),
            botoes: Vec::new(),
            marca: if regra.classe == DIA { dia.into() } else { String::new() },
            grave: regra.grave,
            parado: regra.parado,
            guardado: false,
            assunto: if regra.id.is_empty() { id } else { regra.id.trim_end_matches('.') }.into(),
            juntos: None,
        }
    }

    /// 024 T003: a frase e os botões da pílula.
    fn pilula<const N: usize>(mut self, frase: String, botoes: [Botao; N]) -> Aviso {
        self.frase = frase;
        self.botoes = botoes.into();
        self
    }

    /// 024 T003: com mais de um caixa na mesma situação, a frase que fala de todos.
    fn juntos(mut self, quantos: usize, frase: impl Fn(i64) -> String) -> Aviso {
        self.juntos = juntos(quantos, frase);
        self
    }

    fn alvo(mut self, alvo: String) -> Aviso {
        self.alvo = alvo;
        self
    }

    fn categoria(mut self, c: &str) -> Aviso {
        self.categoria = c.into();
        self
    }

    fn secao(mut self, s: &str) -> Aviso {
        self.secao = s.into();
        self
    }

    fn marca(mut self, m: Option<String>) -> Aviso {
        self.marca = m.unwrap_or_default();
        self
    }
}

/// 9a (C8): o conflito aberto, quando há um só (senão, a lista).
fn um_conflito(conn: &Connection) -> Resultado<String> {
    let abertos: Vec<i64> =
        crate::sync::conflitos(conn)?.into_iter().filter(|c| c.resolvido.is_empty()).map(|c| c.id).collect();
    Ok(match abertos.as_slice() {
        [id] => format!("conflito:{id}"),
        _ => String::new(),
    })
}

/// 9a (C8): o código repetido, quando é o único caso a ver em Duplicatas.
fn um_codigo(unica_peca: Option<(String, String)>) -> String {
    unica_peca.map(|(tipo, codigo)| format!("codigo:{tipo}|{codigo}")).unwrap_or_default()
}

/// 9c (C8): o registro incompleto (apagado ou comprovadamente inconsistente), quando há um só.
fn uma_referencia(conn: &Connection) -> Resultado<String> {
    let quebradas: Vec<_> = crate::sync::referencias(conn)?
        .into_iter()
        .filter(|r| r.estado == "apagado" || r.estado == "inconsistente")
        .collect();
    Ok(match quebradas.as_slice() {
        [r] => format!("referencia:{}|{}", r.tabela, r.chave),
        _ => String::new(),
    })
}

/// 024 T003: desde quando espera o registro atrasado mais novo (a mesma conta de `sync::referencias`: 24 horas). Do jeito
/// que está no banco: a data para a tela ("31/12/2026") não diz a hora nem fica em ordem de um ano para o outro.
fn ultimo_atraso(conn: &Connection) -> Resultado<Option<String>> {
    Ok(conn.query_row(
        "SELECT MAX(desde) FROM sync_referencia
          WHERE estado = 'esperando' AND (julianday('now') - julianday(desde)) * 24 >= 24",
        [],
        |l| l.get(0),
    )?)
}

/// Por aqui passam todos os avisos antes de chegar à pessoa, seja quem for que os montou: sai o que está escondido hoje e a
/// notícia que ela já dispensou; o resto ganha o que a tela precisa (título, resumo, minimizado, dispensado). Um aviso novo
/// entra na lista de quem chama, antes daqui, e nunca depois. `dispensas`: as de quem está vendo.
fn filtrar(
    conn: &Connection,
    usuario_id: Option<&str>,
    dispensas: &[dispensa::Dispensa],
    avisos: Vec<Aviso>,
) -> Resultado<Vec<Aviso>> {
    let mut visiveis = Vec::with_capacity(avisos.len());
    for mut a in avisos {
        a.guardado = dispensa::vale(dispensas, &a)
            || (a.id == "referencias_atrasadas" && dispensa::vale_para_os_atrasos(conn, dispensas, &a)?);
        if (a.guardado && so_conta(&a)) || escondida_hoje(conn, &a)? {
            continue;
        }
        if a.id == "xml_pendencias" && a.categoria == ATENCAO {
            if let Some(usuario) = usuario_id {
                if pausa_xml_segundos(conn, usuario)? > 0 {
                    continue;
                }
            }
        }
        visiveis.push(completar(conn, usuario_id, a)?);
    }
    juntar_caixas_que_entraram(&mut visiveis);
    Ok(visiveis)
}

/// Só conta o que já aconteceu: não há o que resolver, e tirada da tela não volta naquela ocorrência (`04` §2.2 e §2.3).
fn so_conta(a: &Aviso) -> bool {
    matches!(a.classe.as_str(), NOTICIA | INFORMA)
}

/// Completa o que a tela precisa (título, resumo, estado minimizado).
/// Informativa e atenção começam minimizadas; a crítica fica sempre expandida
/// (nem uma marca antiga de "minimizada" muda isso).
fn completar(conn: &Connection, usuario_id: Option<&str>, mut a: Aviso) -> Resultado<Aviso> {
    if a.titulo_longo.is_empty() {
        a.titulo_longo = match a.categoria.as_str() {
            ATENCAO => format!("Atenção: {}", a.titulo),
            CRITICA => format!("Crítico: {}", a.titulo),
            _ => a.titulo.clone(),
        };
    }
    if a.resumo.is_empty() {
        let partes: Vec<String> = [a.texto.clone(), a.atraso.clone()].into_iter().filter(|t| !t.is_empty()).collect();
        a.resumo = if partes.is_empty() {
            a.titulo_longo.clone()
        } else {
            format!("{} — {}", a.titulo_longo, partes.join(" · "))
        };
    }
    if a.descricao.is_empty() {
        a.descricao =
            [a.texto.clone(), a.atraso.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
    }
    // Toda notificação leva ao lugar de resolver (linkagem): o clique no corpo
    // só alterna expandida/minimizada, então a ação fica num botão.
    if a.acao.is_empty() {
        a.acao = match a.id.as_str() {
            "receber" | "vale_acertado_a_mais" => "Ver crediário",
            "pagar" => "Ver contas a pagar",
            "cheques" => "Ver cheques",
            "encomendas" | "encomendas_numero_repetido" => "Ver encomendas",
            "oficina_prontas" | "oficina_atrasadas" => "Ver ordens de serviço",
            // Caso 8 (C8, 0.9.18): o modo seguro leva ao Backup (restaurar).
            "backup" | "backup_nuvem" | "backup_protecao" | "restauracao_interrompida" | "banco_defeito" => {
                "Ver backup"
            }
            // NOTIF-01 (0.9.18): o botão abre Assistente de XML › Duplicatas.
            "conflitos" | "codigos" | "codigos_bloqueio" | "codigos_pendentes" => "Ver duplicatas",
            "referencias" | "referencias_atrasadas" | "outra_loja" => "Ver caixas",
            "xml_pendencias" => "Resolver com o assistente",
            id if id.starts_with("senha.") => "Trocar senha",
            _ => "Abrir",
        }
        .to_string();
    }
    if a.categoria != CRITICA {
        let marca = config::ler(conn, &chave_minimizado(&a.id, usuario_id))?;
        // F-05 (revisão): o de uma queda começa aberto (ela precisa ser vista) e respeita o minimizar da pessoa.
        a.minimizado = if e_da_queda(&a.id) { marca.as_deref() == Some("1") } else { marca.as_deref() != Some("0") };
    }
    Ok(a)
}

/// O aviso de uma queda do Rustinho: cada pessoa o confere por si.
fn e_da_queda(id: &str) -> bool {
    id.starts_with(FECHAMENTO_INESPERADO) || id.starts_with(QUEDA_SEM_PENDENCIA)
}

/// Minutos desde uma hora (RFC 3339); 0 se não der para ler.
fn minutos_desde(conn: &Connection, quando: &str) -> i64 {
    conn.query_row("SELECT CAST((julianday('now') - julianday(?1)) * 1440 AS INTEGER)", [quando], |l| {
        l.get::<_, Option<i64>>(0)
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

/// Só uma não crítica aberta (em faixa) por vez. Uma base de outra versão
/// pode ter guardado várias como abertas: fica aberta a primeira, na ordem em
/// que aparecem. Só apresentação: nada é gravado aqui.
pub fn uma_aberta(avisos: &mut [Aviso]) {
    let mut aberta = false;
    for a in avisos.iter_mut().filter(|a| a.categoria != CRITICA && !a.minimizado) {
        a.minimizado = aberta;
        aberta = true;
    }
}

/// A marca de "minimizado" de um aviso. N-05 da re-revisão: a do aviso de fechamento inesperado é POR PESSOA (como
/// o "visto"): o caixa minimizar não faz o gerente receber o aviso já minimizado. As outras são deste computador.
pub fn chave_minimizado(id: &str, usuario_id: Option<&str>) -> String {
    match usuario_id {
        Some(u) if e_da_queda(id) => format!("aviso_minimizado.{id}.{u}"),
        _ => format!("aviso_minimizado.{id}"),
    }
}

/// `minimizar`, sabendo quem está usando (para a marca por pessoa do aviso de fechamento inesperado).
pub fn minimizar_por(
    conn: &Connection,
    atuais: &[Aviso],
    id: &str,
    minimizado: bool,
    usuario_id: Option<&str>,
) -> Resultado<()> {
    let Some(aviso) = atuais.iter().find(|a| a.id == id) else {
        return Err(Erro::validacao("Esta notificação já não está aparecendo."));
    };
    if minimizado && aviso.categoria == CRITICA {
        return Err(Erro::validacao("A notificação crítica fica aberta até o problema ser resolvido."));
    }
    for outra in atuais.iter().filter(|a| a.id != id && a.categoria != CRITICA) {
        config::gravar(conn, &chave_minimizado(&outra.id, usuario_id), "1")?;
    }
    config::gravar(conn, &chave_minimizado(id, usuario_id), if minimizado { "1" } else { "0" })
}

/// Esconde uma das notificações que estão aparecendo (`atuais`). Quem decide
/// se pode é a categoria: só a informativa; atenção e crítica ficam até a
/// condição acabar. A que só conta o que já aconteceu não volta para esta
/// pessoa naquela ocorrência (a `marca`; sem ela, a de agora): é a dispensa.
/// As outras saem deste computador até a meia-noite. Quem chama abre a
/// transação.
pub fn esconder(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    atuais: &[Aviso],
    id: &str,
    marca: Option<&str>,
) -> Resultado<()> {
    let Some(aviso) = atuais.iter().find(|a| a.id == id) else {
        return Err(Erro::validacao("Esta notificação já não está aparecendo."));
    };
    if id == "xml_pendencias" && aviso.categoria == ATENCAO {
        return config::gravar(conn, &format!("aviso_pausa_xml.{usuario_id}"), &crate::tempo::agora());
    }
    if aviso.categoria != INFORMATIVA {
        return Err(Erro::validacao(
            "Este aviso não pode ser escondido: ele some quando o problema for resolvido. Você pode minimizá-lo.",
        ));
    }
    if so_conta(aviso) {
        return dispensa::dispensar(conn, dispositivo, usuario_id, atuais, id, marca).map(|_| ());
    }
    config::gravar(conn, &format!("aviso_escondido.{id}"), &aviso.dia)
}

/// Pausa pessoal da faixa no Início e em Peças. Não muda a fila nem o selo no menu.
pub(crate) fn pausa_xml_segundos(conn: &Connection, usuario: &str) -> Resultado<i64> {
    let Some(inicio) = config::ler(conn, &format!("aviso_pausa_xml.{usuario}"))? else {
        return Ok(0);
    };
    let Ok(inicio) = time::OffsetDateTime::parse(&inicio, &time::format_description::well_known::Rfc3339) else {
        return Ok(0);
    };
    let passado = time::OffsetDateTime::now_utc().unix_timestamp() - inicio.unix_timestamp();
    Ok(if (0..2700).contains(&passado) { 2700 - passado } else { 0 })
}

/// A notificação foi escondida hoje? Só vale para a informativa: uma marca
/// de "escondida" numa atenção ou numa crítica (de outra versão, de um backup
/// restaurado) não esconde nada.
fn escondida_hoje(conn: &Connection, a: &Aviso) -> Resultado<bool> {
    let escondida = || config::ler(conn, &format!("aviso_escondido.{}", a.id));
    Ok(a.categoria == INFORMATIVA && escondida()?.as_ref() == Some(&a.dia))
}

/// 016 (contrato §8): o título das notificações do item 1.
const TITULO_PENDENCIAS: &str = "Pendências de identificação";

fn plural(n: i64, um: &str, varios: &str) -> String {
    format!("{n} {}", if n == 1 { um } else { varios })
}

/// 024 T003 (`04` §3.1): as frases da pílula. Prontas, no singular e no plural, sem valor em dinheiro (o olho pode estar
/// fechado) e sem caminho de menu (o botão leva).
pub mod frases {
    use super::plural;

    /// O lembrete do dia com a parte de hoje e a atrasada; só a atrasada, quando não há nada para hoje.
    fn hoje_e_atraso(hoje: String, atraso: String, so_atraso: String, n_hoje: i64, n_atraso: i64) -> String {
        match (n_hoje, n_atraso) {
            (0, _) => so_atraso,
            (_, 0) => hoje,
            _ => format!("{hoje} {atraso}"),
        }
    }

    pub fn receber(hoje: i64, atrasadas: i64) -> String {
        hoje_e_atraso(
            plural(hoje, "parcela para receber hoje.", "parcelas para receber hoje."),
            plural(atrasadas, "atrasada.", "atrasadas."),
            plural(atrasadas, "parcela atrasada para receber.", "parcelas atrasadas para receber."),
            hoje,
            atrasadas,
        )
    }

    pub fn pagar(hoje: i64, vencidas: i64) -> String {
        hoje_e_atraso(
            plural(hoje, "conta vence hoje.", "contas vencem hoje."),
            plural(vencidas, "vencida.", "vencidas."),
            plural(vencidas, "conta vencida para pagar.", "contas vencidas para pagar."),
            hoje,
            vencidas,
        )
    }

    /// `faltam`: quantos dias, pelo menos 1.
    pub fn conta_parada(nome: &str, sem_uso: i64, faltam: i64) -> String {
        let prazo = plural(faltam, "dia", "dias");
        let falta = if faltam == 1 { "Falta" } else { "Faltam" };
        format!("{nome} não entra há {sem_uso} dias. {falta} {prazo} para a conta sair da loja.")
    }

    pub fn cheques(n: i64) -> String {
        plural(n, "cheque já pode ser depositado.", "cheques já podem ser depositados.")
    }

    pub fn encomendas(chegaram: i64, a_pedir: i64) -> String {
        let mut partes = Vec::new();
        if chegaram > 0 {
            partes.push(plural(chegaram, "peça chegou. Avise o cliente.", "peças chegaram. Avise os clientes."));
        }
        if a_pedir > 0 {
            partes.push(plural(a_pedir, "encomenda para pedir.", "encomendas para pedir."));
        }
        partes.join(" ")
    }

    /// `numeros`: cada número repetido e quantas encomendas o têm.
    pub fn numero_repetido(numeros: &[(i64, i64)]) -> String {
        match numeros {
            [(numero, quantas)] => {
                let quantas = if *quantas == 2 { "Duas".to_string() } else { quantas.to_string() };
                format!("{quantas} encomendas têm o número {numero}. Confira de quem é cada uma.")
            }
            _ => format!("{} números de encomenda estão repetidos. Confira de quem é cada uma.", numeros.len()),
        }
    }

    pub fn oficina_prontas(n: i64) -> String {
        plural(n, "carro pronto para entregar.", "carros prontos para entregar.")
    }

    pub fn oficina_atrasadas(n: i64) -> String {
        plural(n, "OS passou da previsão.", "OS passaram da previsão.")
    }

    pub fn conflitos(n: i64) -> String {
        plural(n, "diferença entre caixas espera sua escolha.", "diferenças entre caixas esperam sua escolha.")
    }

    pub fn vale(numero: i64, cliente: &str, quantos: usize) -> String {
        if quantos > 1 {
            return format!("{quantos} vales foram acertados a mais.");
        }
        let de = if cliente.trim().is_empty() { String::new() } else { format!(" de {}", cliente.trim()) };
        format!("O vale {numero}{de} foi acertado a mais.")
    }

    /// `de_pecas`: quantos dos `n` são o mesmo código em duas peças (os outros são de pessoas ou de peças juntadas).
    pub fn codigos(n: i64, de_pecas: i64) -> String {
        if n == de_pecas {
            plural(n, "código é de mais de uma peça.", "códigos são de mais de uma peça.")
        } else {
            plural(n, "código precisa da sua conferência.", "códigos precisam da sua conferência.")
        }
    }

    pub fn fiscal_notas(n: i64) -> String {
        plural(n, "nota espera a conferência no portal da NF-e.", "notas esperam a conferência no portal da NF-e.")
    }

    pub fn referencias(n: i64) -> String {
        plural(n, "registro veio incompleto de outro caixa.", "registros vieram incompletos de outro caixa.")
    }

    pub fn referencias_atrasadas(n: i64) -> String {
        let quantos =
            plural(n, "registro ainda está chegando de outro caixa.", "registros ainda estão chegando de outro caixa.");
        format!("{quantos} Nada está bloqueado.")
    }

    pub fn nao_enviadas(caixa: &str, n: i64) -> String {
        format!("{caixa} precisa de atualização para receber {}.", plural(n, "mudança", "mudanças"))
    }

    /// Com mais de um caixa esperando, são sempre pelo menos duas mudanças.
    pub fn nao_enviadas_juntos(caixas: i64, n: i64) -> String {
        format!("{caixas} caixas precisam de atualização para receber {n} mudanças.")
    }

    pub fn pendencias(n: i64) -> String {
        plural(n, "mudança de outro caixa não entrou aqui.", "mudanças de outro caixa não entraram aqui.")
    }

    /// O aviso começa em `DIAS_ATE_AVISAR` (2): não há "1 dia".
    pub fn sem_backup(dias: i64) -> String {
        format!("Faz {dias} dias que a loja não guarda uma cópia.")
    }

    pub fn sem_drive(minutos: i64) -> String {
        let tempo = match minutos {
            // A partir de dois dias e de duas horas: não há singular.
            m if m >= 2880 => format!("{} dias", m / 1440),
            m if m >= 120 => format!("{} horas", m / 60),
            m => plural(m, "minuto", "minutos"),
        };
        format!("Há {tempo} nada chega ao Google Drive.")
    }

    pub fn compatibilidade(caixa: &str) -> String {
        format!("{caixa} está desatualizado. Rascunhos novos de OS estão parados.")
    }

    pub fn compatibilidade_juntos(caixas: i64) -> String {
        format!("{caixas} caixas estão desatualizados. Rascunhos novos de OS estão parados.")
    }

    pub fn sem_contato(caixa: &str, tempo: &str) -> String {
        format!("{caixa} está há {tempo} sem trocar dados.")
    }

    pub fn sem_contato_juntos(caixas: i64) -> String {
        format!("{caixas} caixas estão sem trocar dados.")
    }

    pub fn fechamento(quando: &str) -> String {
        format!("O Rustinho fechou no meio do trabalho em {quando}. Confira o que foi gravado.")
    }

    /// O trabalho guardado por quem não usa mais o Rustinho: só o tipo e a quantidade, nunca o nome nem o valor.
    pub fn rascunhos_desativados(n: usize, tipo: &str) -> String {
        if n != 1 {
            return format!("Há {n} trabalhos guardados por usuários desativados.");
        }
        let um = match tipo {
            "peca" => "uma ficha de peça guardada",
            "pessoa" => "um cadastro de cliente ou fornecedor guardado",
            "venda" => "um carrinho guardado",
            "receber" => "um recebimento guardado",
            "os" => "uma ordem de serviço guardada",
            "compra" => "uma nota de compra guardada",
            "devolucao" => "uma devolução guardada",
            "etiquetas" => "uma impressão de etiquetas guardada",
            "caixa" => "um fechamento de caixa guardado",
            "importacao" => "uma importação guardada",
            "janelinha" => "uma anotação guardada",
            "encomenda" => "uma encomenda guardada",
            "financeiro" => "um lançamento do financeiro guardado",
            "usuario" => "um cadastro de usuário guardado",
            "configuracoes" => "uma mudança nas configurações guardada",
            _ => "um trabalho guardado",
        };
        format!("Há {um} por um usuário desativado.")
    }

    pub fn caixa_entrou(caixa: &str) -> String {
        format!("{caixa} entrou na loja.")
    }

    pub fn caixas_entraram(n: i64) -> String {
        format!("{n} caixas entraram na loja.")
    }

    pub fn arquivos_sem_cnpj(n: usize) -> String {
        plural(n as i64, "arquivo espera o CNPJ da loja.", "arquivos esperam o CNPJ da loja.")
    }

    pub fn notas_outro_cnpj(n: usize) -> String {
        plural(n as i64, "nota é de outro CNPJ.", "notas são de outro CNPJ.")
    }

    pub fn queda(hora: &str) -> String {
        format!("O Rustinho fechou de repente às {hora}. O que você digitou está guardado, menos senhas.")
    }
}

/// QT-1b: o aviso de fechamento inesperado, para quem entrou. Para as aberturas do programa que caíram (não
/// fecharam pelo caminho normal, ou tiveram erro interno) e que esta pessoa não conferiu, mostra o que FOI GRAVADO
/// e a tela não chegou a mostrar, o que NÃO foi concluído (nada gravado) e o que precisa ser CONFERIDO (operação de
/// várias transações). Nunca diz que um rascunho ou formulário foi salvo, e não repete nada: a pessoa confere e dá
/// "Conferi". O id leva o número da abertura mais nova (`fechamento_inesperado.<n>`): uma queda nova começa aberta;
/// minimizar pega (passa por `filtrar`, como os outros).
pub fn do_fechamento(conn: &Connection, usuario_id: &str, gerente: bool) -> Resultado<Option<Aviso>> {
    let atual = crate::operacoes::abertura_atual(conn)?;
    let Some((desde, ultima, linhas)) = crate::operacoes::fechamento(conn, usuario_id, gerente, atual)? else {
        return Ok(None);
    };
    // Os momentos são gravados em UTC; o aviso mostra a hora do computador, e o dia quando não é hoje (F-12).
    let quando = |q: &str| -> String {
        conn.query_row(
            "SELECT CASE WHEN date(?1, 'localtime') = date('now', 'localtime') THEN strftime('%H:%M', ?1, 'localtime')
                         ELSE strftime('%d/%m %H:%M', ?1, 'localtime') END",
            [q],
            |l| l.get::<_, Option<String>>(0),
        )
        .ok()
        .flatten()
        .unwrap_or_default()
    };
    let dia_hora = |q: &str| -> String {
        conn.query_row("SELECT strftime('%d/%m às %H:%M', ?1, 'localtime')", [q], |l| l.get::<_, Option<String>>(0))
            .ok()
            .flatten()
            .unwrap_or_default()
    };
    let detalhes = linhas
        .iter()
        .map(|l| {
            let mut partes = vec![nome_da_operacao(&l.comando)];
            let r = l.resultado.clone().unwrap_or(Value::Null);
            let numero = r.get("numero").and_then(Value::as_i64).filter(|n| *n > 0);
            let total = r.get("total").and_then(Value::as_str).filter(|s| !s.is_empty());
            if let Some(n) = numero {
                partes.push(format!("nº {n}"));
            }
            if let Some(t) = total {
                partes.push(format!("R$ {t}"));
            }
            // F-12: quando a resposta não identifica a operação, o tipo e o valor do pedido.
            if numero.is_none() && total.is_none() && !l.resumo.is_empty() {
                partes.push(l.resumo.clone());
            }
            partes.push(quando(&l.quando));
            let (rotulo, fim) = match l.classe {
                "gravada" => ("Gravada", ""),
                "confira" => ("Confira", " · pode ter gravado só uma parte"),
                _ => ("Não concluída", " · nada foi gravado"),
            };
            Detalhe { rotulo: rotulo.to_string(), valor: format!("{}{fim}", partes.join(" · ")) }
        })
        .collect::<Vec<_>>();
    // 024 T003: a hora da última operação é o mais perto que se sabe da hora em que ele fechou.
    let ultima_operacao = linhas.iter().map(|l| l.quando.as_str()).max().unwrap_or(&desde);
    let fechou = dia_hora(ultima_operacao).replacen(" às ", ", às ", 1);
    let id = format!("{FECHAMENTO_INESPERADO}.{ultima}");
    let mut a = Aviso::simples(
        &id,
        &fiscal::hoje(conn)?,
        "Fechamento inesperado".into(),
        "o Rustinho fechou sem o encerramento normal · confira antes de refazer".into(),
        String::new(),
        "caixa",
    )
    .categoria(ATENCAO)
    .pilula(frases::fechamento(&fechou), [Botao::faz("Ver o que houve", "detalhes")]);
    a.titulo_longo = "Atenção: o Rustinho fechou sem o encerramento normal".into();
    a.descricao = format!(
        "Desde {}, o Rustinho não fechou pelo caminho normal. Veja abaixo o que foi gravado sem a tela confirmar e o \
         que não foi gravado, e confira antes de refazer qualquer venda, recebimento ou pagamento. {ONDE_FICOU}",
        dia_hora(&desde)
    );
    a.detalhes = detalhes;
    a.acao = "Ver vendas do caixa".into();
    a.resolver = "Conferi".into();
    Ok(Some(a))
}

/// 024 T003: depois de uma queda, o que se pode dizer sobre o que estava na tela.
const ONDE_FICOU: &str = "O que ficou guardado está nos Rascunhos. Senhas nunca são guardadas.";

/// O começo do id do aviso de fechamento inesperado (o resto é o número da abertura).
pub const FECHAMENTO_INESPERADO: &str = "fechamento_inesperado";

/// S2 (decisão de 15/11/2026; ON-03 da revisão do QT-1): depois de uma queda SEM nada pendente (o caso mais comum:
/// uma venda sendo montada), uma linha informativa, **só no computador** (no Android, onde a morte em segundo plano
/// é comum, nada). Só para a queda vista hoje; "Entendi" tira para esta pessoa (como o "Conferi"); minimizar é por
/// pessoa. 024 T003: diz onde ficou o que a pessoa digitava, sem prometer senha.
pub fn da_queda_sem_pendencia(conn: &Connection, usuario_id: &str) -> Resultado<Option<Aviso>> {
    if cfg!(target_os = "android") {
        return Ok(None);
    }
    let atual = crate::operacoes::abertura_atual(conn)?;
    let Some((ultima, vista)) = crate::operacoes::queda_sem_pendencia(conn, usuario_id, atual)? else {
        return Ok(None);
    };
    let hora_de = |quando: &str| -> Resultado<String> {
        Ok(conn
            .query_row("SELECT strftime('%H:%M', ?1, 'localtime')", [quando], |l| l.get::<_, Option<String>>(0))?
            .unwrap_or_default())
    };
    let hora = hora_de(&vista)?;
    let fechou = hora_de(&ultimo_sinal(conn, ultima, &vista)?)?;
    let id = format!("{QUEDA_SEM_PENDENCIA}.{ultima}");
    let mut a = Aviso::simples(
        &id,
        &fiscal::hoje(conn)?,
        "Fechamento inesperado".into(),
        "nada ficou para conferir · senhas nunca são guardadas".into(),
        String::new(),
        "caixa",
    )
    .pilula(frases::queda(&fechou), []);
    a.titulo_longo = "O Rustinho fechou sem o encerramento normal".into();
    a.descricao = format!(
        "O Rustinho fechou sem o encerramento normal e foi aberto de novo às {hora}. Nenhuma venda, recebimento ou \
         pagamento ficou para conferir. {ONDE_FICOU}"
    );
    a.acao = "Ver vendas do caixa".into();
    a.resolver = "Entendi".into();
    Ok(Some(a))
}

/// 024 T003: a hora em que o Rustinho fechou não fica escrita em lugar nenhum. O mais perto que se sabe é a última coisa
/// que ele gravou naquela abertura; sem nada, quando foi aberto de novo (`vista`).
fn ultimo_sinal(conn: &Connection, abertura: i64, vista: &str) -> Resultado<String> {
    Ok(conn
        .query_row(
            "SELECT MAX(q.quando) FROM programa_abertura a, (
                 SELECT feita_em AS quando FROM operacao_feita WHERE abertura = ?1
                 UNION ALL SELECT atualizado_em FROM trabalho WHERE guardado_aqui_ms > 0) q
              WHERE a.numero = ?1 AND q.quando >= a.aberta_em AND q.quando < ?2",
            params![abertura, vista],
            |l| l.get::<_, Option<String>>(0),
        )?
        .unwrap_or_else(|| vista.to_string()))
}

/// 024 T003: a entrada depois desta queda já ofereceu (ou vai oferecer) "Continuar" os rascunhos deixados nela? Então o
/// aviso da queda não aparece: diria a mesma coisa duas vezes. A sessão com `limpa = 2` é a que já ofereceu.
pub fn queda_oferece_continuar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str) -> Resultado<bool> {
    let abertura: i64 = id.rsplit('.').next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let ja_ofereceu: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sessao_local s JOIN programa_abertura a ON a.numero = ?3
                         WHERE s.dispositivo_id = ?1 AND s.usuario_id = ?2 AND s.limpa = 2
                           AND s.aberta_ms >= a.aberta_ms)",
        params![dispositivo, usuario_id, abertura],
        |l| l.get(0),
    )?;
    Ok(ja_ofereceu || !crate::recuperacao::listar(conn, dispositivo, usuario_id, false)?.deixados_na_queda.is_empty())
}

/// O começo do id da linha informativa do S2 (o resto é o número da abertura).
pub const QUEDA_SEM_PENDENCIA: &str = "queda_sem_pendencia";

/// O nome de cada operação no aviso de fechamento inesperado. Todo comando de `NAO_REPETIR` (menos as
/// exceções do R0) tem o seu (teste `todo_comando_que_nao_se_repete_tem_nome_no_aviso`).
pub const NOMES_DAS_OPERACOES: &[(&str, &str)] = &[
    ("caixa_abrir", "Abertura do caixa"),
    ("caixa_fechar", "Fechamento do caixa"),
    ("caixa_movimentar", "Movimento do caixa"),
    ("caixa_retirar", "Caixa retirado da loja"),
    ("categoria_salvar", "Categoria do financeiro"),
    ("cheque_depositar", "Depósito de cheque"),
    ("cheque_desfazer", "Cheque desfeito (depósito, repasse ou devolução)"),
    ("cheque_devolver", "Cheque devolvido"),
    ("cheque_repassar", "Cheque repassado"),
    ("codigo_de_recuperacao_gerar", "Código de recuperação novo"),
    ("comissao_fechar", "Fechamento de comissão"),
    ("config_comissao_salvar", "Alteração do percentual de comissão"),
    ("comissao_reabrir", "Comissão reaberta"),
    ("compra_estornar", "Estorno de compra"),
    ("compra_importar", "Importação de compras"),
    ("compra_lancar", "Compra lançada"),
    ("conflito_compensar", "Compensação de conflito entre caixas"),
    ("conta_cancelar", "Dívida tirada do crediário"),
    ("conta_deixar_de_ser_gerente", "Saída do cargo de gerente"),
    ("conta_loja_salvar", "Conta da loja"),
    ("conta_sair_da_loja", "Saída da loja"),
    ("devolucao_desfazer", "Devolução desfeita"),
    ("devolucao_gravar", "Devolução"),
    ("encomenda_cancelar", "Encomenda cancelada"),
    ("encomenda_chegou", "Encomenda que chegou"),
    ("encomenda_criar", "Encomenda"),
    ("encomenda_entregar", "Encomenda entregue"),
    ("encomenda_pedir", "Encomenda pedida"),
    ("estoque_ajustar", "Ajuste de estoque"),
    ("gerente_criar_substituta", "Conta nova de gerente"),
    ("usuario_retirar_gerencia", "Retirada do cargo de gerente"),
    ("usuario_confirmar_gerencia", "Confirmação do cargo de gerente"),
    ("usuario_juntar", "Junção de usuários"),
    ("importar_cadastros", "Importação de cadastros"),
    ("loja_documentos_salvar", "Dados da loja"),
    ("movimento_estornar", "Estorno de movimento da conta"),
    ("movimento_lancar", "Movimento da conta"),
    ("orcamento_salvar", "Orçamento"),
    ("os_cancelar", "Cancelamento de OS"),
    ("os_rascunho_excluir", "Rascunho de OS excluído"),
    ("os_rascunho_salvar", "Rascunho de OS"),
    ("os_salvar", "Ordem de serviço"),
    ("os_situacao", "Situação da OS"),
    ("pagamento_estornar", "Estorno de pagamento"),
    ("pagar_cancelar", "Conta a pagar tirada"),
    ("pagar_lancar", "Conta a pagar"),
    ("pagar_pagar", "Pagamento de conta"),
    ("pendencia_arquivar", "Pendência arquivada"),
    ("pessoa_salvar", "Cadastro de pessoa"),
    ("produto_juntar", "Junção de peças"),
    ("produto_juntar_completar", "Junção de peças completada"),
    ("produto_salvar", "Cadastro de peça"),
    ("produto_variacao_criar", "Variação de peça"),
    ("receber_baixar", "Recebimento"),
    ("receber_lancar", "Crediário"),
    ("recebimento_estornar", "Estorno de recebimento"),
    ("transferir", "Transferência"),
    ("unidade_salvar", "Unidade"),
    ("usuario_salvar", "Cadastro de usuário"),
    ("vagas_aceitar", "Permissões de criar gerentes recebidas"),
    ("vagas_passar", "Permissões de criar gerentes deixadas"),
    ("venda_cancelar", "Cancelamento de venda"),
    ("venda_concluir", "Venda"),
    ("xml_lote_aplicar", "Lote de pendências de XML"),
    ("xml_lote_desfazer", "Lote de pendências de XML desfeito"),
    ("xml_pendencia_resolver", "Pendência de XML resolvida"),
];

/// O nome da operação no aviso (um comando sem nome, que não deveria existir, aparece como "Operação").
fn nome_da_operacao(comando: &str) -> String {
    NOMES_DAS_OPERACOES.iter().find(|(c, _)| *c == comando).map(|(_, n)| *n).unwrap_or("Operação").to_string()
}

/// Aviso de quem entrou com uma senha antiga fora da política (F-17). Não
/// bloqueia nada; some por um dia quando a pessoa o arrasta para o lado e
/// some de vez quando ela troca a senha. É por usuário: o computador pode
/// ter vários, e esconder o aviso de um não esconde o do outro.
pub fn da_senha(conn: &Connection, usuario_id: &str) -> Resultado<Option<Aviso>> {
    let Some(Some(problema)) = crate::troca::protocolo4::acao::situacao_senha(conn, usuario_id)? else {
        return Ok(None);
    };
    let id = format!("senha.{usuario_id}");
    let hoje = fiscal::hoje(conn)?;
    let gerente = crate::usuarios::buscar(conn, usuario_id)?.gerente;
    let destino = if gerente { "configuracoes" } else { "usuarios" };
    let botao = if gerente {
        Botao::configuracoes("Trocar senha", "loja", "").alvo("minha_senha")
    } else {
        Botao::abre("Trocar senha", "usuarios")
    };
    let a = Aviso::simples(
        &id,
        &hoje,
        "Sua senha".into(),
        format!("{} · troque quando puder", problema.resumo()),
        // T021 (parecer 40, B-7): o mesmo termo das telas ("cópias de segurança").
        if gerente { "ela também protege as cópias de segurança".into() } else { String::new() },
        destino,
    )
    .secao(if gerente { "loja" } else { "" })
    .pilula(format!("Sua senha {}. Troque quando puder.", problema.resumo()), [botao]);
    Ok(Some(a))
}

/// 024 T005 (`02f` §7.3, N7): há trabalho guardado por usuário desativado, e só um gerente pode decidir o que fazer. A
/// conta é a da tela de Rascunhos, sem o que já foi concluído. Só o tipo e a quantidade. Quem chama só pede para gerente.
pub fn dos_usuarios_desativados(conn: &Connection, dispositivo: &str, gerente_id: &str) -> Resultado<Option<Aviso>> {
    let mut lista = crate::recuperacao::dos_desativados(conn, dispositivo, gerente_id)?;
    lista.retain(|r| !r.ja_concluida);
    let botao = match lista.as_slice() {
        [] => return Ok(None),
        // O que não abre mais (ilegível, de outra versão) não oferece abrir: a tela diz o motivo na linha dele.
        [um] if um.situacao != "sem_conserto" && !um.formato_incompativel => {
            Botao::abre("Abrir como gerente", "rascunhos").alvo(&format!("trabalho:{}", um.id))
        }
        _ => Botao::abre("Ver os rascunhos", "rascunhos"),
    };
    let frase = frases::rascunhos_desativados(lista.len(), &lista[0].tipo);
    let mut a = Aviso::simples(
        "rascunhos_desativados",
        &fiscal::hoje(conn)?,
        "Rascunhos de usuário desativado".into(),
        plural(lista.len() as i64, "trabalho guardado", "trabalhos guardados"),
        String::new(),
        "rascunhos",
    )
    .categoria(ATENCAO)
    .alvo(botao.alvo.clone())
    .pilula(frase, [botao]);
    a.acao = a.botoes[0].nome.clone();
    Ok(Some(a))
}

/// 0.9.20: os operadores que estão nos últimos dias antes de sair por falta de uso, um aviso para cada um. Quem chama só pede
/// para gerente. "Manter a conta" recomeça a contagem.
fn das_contas_paradas(conn: &Connection, recuo: &mut Option<sem_uso::relogio::Observacao>) -> Resultado<Vec<Aviso>> {
    let Some(estado) = crate::troca::protocolo4::acao::estado_em_memoria(conn)? else { return Ok(Vec::new()) };
    let hoje = sem_uso::hoje(conn)?;
    let mut avisos = Vec::new();
    if let Some((alvo, local)) = sem_uso::relogio::aviso(conn, recuo)? {
        let mut a = Aviso::simples(
            "relogio_contas",
            &hoje,
            "Confira a data e a hora".into(),
            "O relógio voltou mais de um dia".into(),
            String::new(),
            "usuarios",
        )
        .categoria(ATENCAO)
        .pilula(
            "O relógio voltou. A contagem de contas sem uso está pausada.".into(),
            [Botao::faz("Conferir data e hora", "detalhes")],
        );
        a.titulo_longo = "Confira o relógio deste computador".into();
        let (data, hora) = local.split_once(' ').unwrap_or((&local, ""));
        a.descricao = format!(
            "Este computador mostra {} às {hora}. O uso continua registrado. \
            Se a data ou a hora estiver errada, acerte o relógio antes de confirmar. \
            Confirmar retoma a contagem de inatividade e não reativa contas.",
            fiscal::data_br(data)
        );
        a.acao = "Ver usuários".into();
        if !alvo.is_empty() {
            a.resolver = "Confirmar".into();
        }
        a.alvo = alvo;
        return Ok(vec![a]);
    }
    for p in sem_uso::a_avisar(conn, &estado.deixaram_de_ser_gerente())? {
        let id = format!("conta_parada.{}", p.usuario_id);
        let mut a = Aviso::simples(
            &id,
            &hoje,
            "Conta sem uso".into(),
            format!("{} não entra há {} dias", p.nome, p.sem_uso),
            plural(p.faltam, "dia para a conta sair", "dias para a conta sair"),
            "usuarios",
        )
        .pilula(
            frases::conta_parada(&p.nome, p.sem_uso, p.faltam),
            [Botao::faz("Manter a conta", "resolver"), Botao::abre("Ver usuários", "usuarios")],
        );
        a.acao = "Ver usuários".into();
        a.resolver = "Manter a conta".into();
        // Cada pessoa é uma decisão: nunca duas numa pílula só.
        a.assunto = id;
        avisos.push(a);
    }
    Ok(avisos)
}

/// 024 T005 (`02f` §5.3, N10): o computador que entrou na loja com o convite que esta pessoa gerou aqui. Ela pode estar
/// noutra tela, ou nem estar conectada, quando ele entra: o recado espera o clique. Retirado da loja, deixa de ser notícia.
/// A `marca` é a chave do computador: o mesmo, aprovado de novo, é outra notícia.
pub fn caixas_que_entraram(conn: &Connection, dispositivo: &str, usuario_id: &str) -> Resultado<Vec<Aviso>> {
    let hoje = fiscal::hoje(conn)?;
    let mut st = conn.prepare(
        "SELECT c.chave, json_extract(c.json, '$.atendente.dispositivo'), json_extract(c.json, '$.atendente.nome')
           FROM caixa_aprovacao c
          WHERE c.tipo = 'atendente'
            AND NOT EXISTS (SELECT 1 FROM caixa_retirada_chave r WHERE r.chave = c.chave)
            AND EXISTS (SELECT 1 FROM auditoria a
                         WHERE a.entidade = 'caixa' AND a.entidade_id = c.chave AND a.acao = 'aprovar_caixa'
                           AND a.dispositivo = ?1 AND a.usuario_id = ?2)
          ORDER BY c.rowid",
    )?;
    let linhas = st.query_map([dispositivo, usuario_id], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?;
    let caixas: Vec<(String, String, String)> = linhas.collect::<Result<_, _>>()?;
    let mut avisos = Vec::new();
    for (chave, caixa, nome) in caixas {
        let mut a = Aviso::simples(
            &format!("caixa_entrou.{caixa}"),
            &hoje,
            "Caixa novo na loja".into(),
            format!("{nome} entrou na loja"),
            String::new(),
            "configuracoes",
        )
        .secao("caixas")
        .alvo(format!("caixa:{caixa}"))
        .marca(Some(chave))
        .pilula(frases::caixa_entrou(&nome), [ver_versao(&caixa)]);
        a.acao = "Ver".into();
        // Aprovado de novo sem ter saído da loja (a identidade dele mudou): uma notícia só, a mais nova.
        avisos.retain(|x: &Aviso| x.id != a.id);
        avisos.push(a);
    }
    Ok(avisos)
}

/// 024 T006 (`04` A7): o que esta pessoa deixou esperando em Compras. A conta é a da tela.
pub fn do_que_espera_em_compras(conn: &Connection, dispositivo: &str, usuario_id: &str) -> Resultado<Vec<Aviso>> {
    let (arquivos, notas) = crate::compras::espera::contar(conn, dispositivo, usuario_id)?;
    let hoje = fiscal::hoje(conn)?;
    let mut avisos = Vec::new();
    // Com o CNPJ salvo eles não esperam mais por ele: ficam na tela, até a pessoa mandar importar.
    if arquivos > 0 && !crate::requisitos::conferir(conn, crate::requisitos::CNPJ_DA_LOJA)?.satisfeito {
        let mut a = Aviso::simples(
            "arquivos_sem_cnpj",
            &hoje,
            "Notas de compra".into(),
            format!("{} o CNPJ da loja", plural(arquivos as i64, "arquivo espera", "arquivos esperam")),
            "salve o CNPJ em Configurações e volte para importar".into(),
            "compras",
        )
        .categoria(ATENCAO);
        a.acao = "Ver os arquivos".into();
        let ver = Botao::abre("Ver os arquivos", "compras").em("", "esperando");
        avisos.push(a.pilula(frases::arquivos_sem_cnpj(arquivos), [ver]));
    }
    if notas > 0 {
        let mut a = Aviso::simples(
            "notas_outro_cnpj",
            &hoje,
            "Notas de compra".into(),
            format!("{} de outro CNPJ", plural(notas as i64, "nota é", "notas são")),
            "nenhum item delas entrou na loja".into(),
            "compras",
        )
        .categoria(ATENCAO);
        a.acao = "Ver as notas".into();
        let ver = Botao::abre("Ver as notas", "compras").em("", "outro_cnpj");
        avisos.push(a.pilula(frases::notas_outro_cnpj(notas), [ver]));
    }
    Ok(avisos)
}

/// Mais de um caixa novo é uma pílula só. A conta é a do que está na tela: o recado já visto não entra.
fn juntar_caixas_que_entraram(avisos: &mut [Aviso]) {
    let novos: Vec<&mut Aviso> = avisos.iter_mut().filter(|a| a.id.starts_with("caixa_entrou.")).collect();
    let quantos = novos.len();
    for a in novos {
        a.juntos = juntos(quantos, frases::caixas_entraram);
    }
}

/// Os avisos de hoje que são da loja, como aparecem neste computador. Os de cada pessoa, com o que ela dispensou, só no
/// comando `avisos_do_dia`.
pub fn do_dia(conn: &Connection) -> Resultado<Vec<Aviso>> {
    filtrar(conn, None, &[], da_loja(conn, None)?)
}

/// Os avisos de hoje que são da loja, antes de [`filtrar`].
fn da_loja(conn: &Connection, apenas: Option<&str>) -> Resultado<Vec<Aviso>> {
    let hoje = fiscal::hoje(conn)?;
    let mut avisos = Vec::new();

    let (hoje_qtd, hoje_valor, venc_valor, venc_clientes, venc_qtd): (i64, i64, i64, i64, i64) = conn.query_row(
        "SELECT COUNT(CASE WHEN vencimento = ?1 THEN 1 END),
                COALESCE(SUM(CASE WHEN vencimento = ?1 THEN valor - pago END), 0),
                COALESCE(SUM(CASE WHEN vencimento < ?1 THEN valor - pago END), 0),
                COUNT(DISTINCT CASE WHEN vencimento < ?1 THEN cliente_id END),
                COUNT(CASE WHEN vencimento < ?1 THEN 1 END)
           FROM conta_receber_saldo WHERE cancelado_em IS NULL AND valor > pago",
        params![hoje],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
    )?;
    // 024 T003: o que acende ao chegar: a mais antiga das que vencem até hoje.
    let primeira = |o_que: &str, sql: &str| -> Resultado<String> {
        let id: Option<String> = conn.query_row(sql, [&hoje], |l| l.get(0)).optional()?;
        Ok(id.map(|id| format!("{o_que}:{id}")).unwrap_or_default())
    };
    if hoje_qtd > 0 || venc_valor > 0 {
        let atraso = if venc_valor > 0 {
            format!(
                "vencido R$ {} de {}",
                numeros::escrever_dinheiro(venc_valor),
                plural(venc_clientes, "cliente", "clientes")
            )
        } else {
            String::new()
        };
        let (titulo, texto) = if hoje_qtd > 0 {
            (
                "Hoje".to_string(),
                format!(
                    "{} a receber · R$ {}",
                    plural(hoje_qtd, "parcela", "parcelas"),
                    numeros::escrever_dinheiro(hoje_valor)
                ),
            )
        } else {
            ("A receber".to_string(), String::new())
        };
        let parcela = primeira(
            "parcela",
            "SELECT id FROM conta_receber_saldo WHERE cancelado_em IS NULL AND valor > pago AND vencimento <= ?1
              ORDER BY vencimento, id LIMIT 1",
        )?;
        avisos.push(
            Aviso::simples("receber", &hoje, titulo, texto, atraso, "vender")
                .pilula(frases::receber(hoje_qtd, venc_qtd), [Botao::abre("Ver crediário", "receber").alvo(&parcela)]),
        );
    }

    // Contas a pagar
    let (p_qtd, p_valor, p_venc, p_venc_qtd) = crate::pagar::do_dia(conn)?;
    if p_qtd > 0 || p_venc > 0 {
        let atraso = if p_venc > 0 {
            format!(
                "{} vencida{} R$ {}",
                plural(p_venc_qtd, "conta", "contas"),
                if p_venc_qtd == 1 { "" } else { "s" },
                numeros::escrever_dinheiro(p_venc)
            )
        } else {
            String::new()
        };
        let (titulo, texto) = if p_qtd > 0 {
            (
                "Hoje".to_string(),
                format!("{} a pagar · R$ {}", plural(p_qtd, "conta", "contas"), numeros::escrever_dinheiro(p_valor)),
            )
        } else {
            ("A pagar".to_string(), String::new())
        };
        let conta = conn.query_row(
            "SELECT 'conta:' || c.id FROM conta_pagar_saldo c WHERE cancelado_em IS NULL AND valor > pago AND vencimento <= ?1
              AND (?2 IS NULL OR NOT EXISTS (SELECT 1 FROM comissao_fechamento f
                    WHERE f.conta_pagar_id=c.id AND f.usuario_id IS NOT ?2 AND f.usuario_id NOT IN (SELECT anterior FROM usuario_vinculo WHERE principal=?2)))
              ORDER BY vencimento, id LIMIT 1",
            rusqlite::params![hoje,apenas], |l|l.get::<_,String>(0),
        ).optional()?.unwrap_or_default();
        let ver = Botao::abre("Ver contas a pagar", "financeiro").em("pagar", "abertas").alvo(&conta);
        avisos.push(
            Aviso::simples("pagar", &hoje, titulo, texto, atraso, "financeiro")
                .pilula(frases::pagar(p_qtd, p_venc_qtd), [ver]),
        );
    }

    // Cheques para depositar
    let (c_qtd, c_valor) = crate::cheques::do_dia(conn)?;
    if c_qtd > 0 {
        let cheque = primeira(
            "cheque",
            "SELECT id FROM cheque WHERE situacao = 'carteira' AND bom_para <= ?1 ORDER BY bom_para, id LIMIT 1",
        )?;
        avisos.push(
            Aviso::simples(
                "cheques",
                &hoje,
                "Cheques".into(),
                format!(
                    "{} para depositar · R$ {}",
                    plural(c_qtd, "cheque bom", "cheques bons"),
                    numeros::escrever_dinheiro(c_valor)
                ),
                String::new(),
                "financeiro",
            )
            .pilula(frases::cheques(c_qtd), [Botao::abre("Ver cheques", "financeiro").em("cheques", "").alvo(&cheque)]),
        );
    }

    // Encomendas que chegaram (falta avisar o cliente) e que falta pedir
    let (chegaram, a_pedir) = crate::encomendas::do_dia(conn)?;
    if chegaram > 0 || a_pedir > 0 {
        let mut partes = Vec::new();
        if chegaram > 0 {
            partes.push(format!("{} · avise o cliente", plural(chegaram, "chegou", "chegaram")));
        }
        if a_pedir > 0 {
            partes.push(format!("{} para pedir", plural(a_pedir, "encomenda", "encomendas")));
        }
        // 10a (C8): uma só → a linha dela destacada em Estoque › Encomendas.
        let alvo = if chegaram + a_pedir == 1 {
            conn.query_row(
                "SELECT id FROM encomenda_saldo WHERE (situacao = 'chegou' AND avisado_em IS NULL) OR situacao = 'aberta'",
                [],
                |l| l.get::<_, String>(0),
            )
            .map(|id| format!("encomenda:{id}"))
            .unwrap_or_default()
        } else {
            String::new()
        };
        let ver = Botao::abre("Ver encomendas", "estoque").em("encomendas", "").alvo(&alvo);
        avisos.push(
            Aviso::simples("encomendas", &hoje, "Encomendas".into(), partes.join(" · "), String::new(), "estoque")
                .alvo(alvo)
                .pilula(frases::encomendas(chegaram, a_pedir), [ver]),
        );
    }

    // I1 (decisão do proprietário, 15/11; 0915-M): o mesmo número de encomenda em caixas diferentes. Cada caixa
    // numera as suas (o maior + 1), então dois caixas sem conexão dão o mesmo número; depois da troca de dados,
    // aparecem dois "nº X". Só as que ainda estão andando. Leva à encomenda do OUTRO caixa, destacada.
    let repetidas: Vec<(i64, String, String)> = {
        let mut s = conn.prepare(
            "SELECT e.numero, e.id, e.dispositivo FROM encomenda_saldo e
              WHERE e.situacao IN ('aberta', 'pedida', 'chegou')
                AND EXISTS (SELECT 1 FROM encomenda_saldo o WHERE o.numero = e.numero AND o.dispositivo <> e.dispositivo
                              AND o.situacao IN ('aberta', 'pedida', 'chegou'))
              ORDER BY e.numero, e.criado_em, e.id",
        )?;
        let lista = s.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?.collect::<Result<Vec<_>, _>>()?;
        lista
    };
    if !repetidas.is_empty() {
        // Cada número e quantas encomendas o têm (a lista vem em ordem de número).
        let mut numeros: Vec<(i64, i64)> = Vec::new();
        for (numero, _, _) in &repetidas {
            match numeros.last_mut() {
                Some((n, quantas)) if n == numero => *quantas += 1,
                _ => numeros.push((*numero, 1)),
            }
        }
        let este = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
        let alvo = repetidas.iter().find(|r| r.2 != este).map(|r| format!("encomenda:{}", r.1)).unwrap_or_default();
        let lista = numeros.iter().map(|(n, _)| format!("nº {n}")).collect::<Vec<_>>().join(", ");
        let ver = Botao::abre("Ver encomendas", "estoque").em("encomendas", "").alvo(&alvo);
        avisos.push(
            Aviso::simples(
                "encomendas_numero_repetido",
                &hoje,
                // Um título próprio: o quadrado minimizado não se confunde com o das encomendas pendentes.
                "Número de encomenda repetido".into(),
                format!("Mesmo número em caixas diferentes: {lista}. Confira de qual cliente é cada uma."),
                String::new(),
                "estoque",
            )
            .categoria(ATENCAO)
            .alvo(alvo)
            .pilula(frases::numero_repetido(&numeros), [ver]),
        );
    }

    // Oficina: carros prontos para entregar e OS que passaram da previsão
    let (prontas, atrasadas): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(situacao = 'pronta'), 0),
                COALESCE(SUM(situacao IN ('orcamento', 'aprovada') AND previsao IS NOT NULL AND previsao < ?1), 0)
           FROM ordem_servico",
        [&hoje],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?;
    // 024 T003: dois avisos, cada um com o botão que leva à lista dele. A conta das atrasadas é pela data.
    if prontas > 0 {
        avisos.push(
            Aviso::simples(
                "oficina_prontas",
                &hoje,
                "Oficina".into(),
                format!("{} para entregar", plural(prontas, "carro pronto", "carros prontos")),
                String::new(),
                "oficina",
            )
            .pilula(frases::oficina_prontas(prontas), [Botao::abre("Ver prontas", "oficina").em("", "prontas")]),
        );
    }
    if atrasadas > 0 {
        avisos.push(
            Aviso::simples(
                "oficina_atrasadas",
                &hoje,
                "Oficina".into(),
                String::new(),
                plural(atrasadas, "OS passou da previsão", "OS passaram da previsão"),
                "oficina",
            )
            .pilula(frases::oficina_atrasadas(atrasadas), [Botao::abre("Ver abertas", "oficina").em("", "abertas")]),
        );
    }

    let xml = crate::compras::pendencias::contagem_dos_avisos(conn);
    // Troca de dados entre caixas: conflitos esperando o gerente.
    let conflitos = crate::sync::conflitos_abertos(conn)?;
    if conflitos > 0 {
        let mut frase = frases::conflitos(conflitos);
        if let Ok((_, n)) = &xml {
            if *n > 0 && apenas.is_none() {
                frase.push(' ');
                frase.push_str(&plural(*n, "item de XML espera o gerente.", "itens de XML esperam o gerente."));
            }
        }
        let alvo = if conflitos == 1 { um_conflito(conn)? } else { String::new() };
        let ver = Botao::abre("Ver", "pecas").em("duplicatas", "diferencas").alvo(&alvo);
        avisos.push(
            Aviso::simples(
                "conflitos",
                &hoje,
                "Caixas".into(),
                format!("{} entre caixas para conferir", plural(conflitos, "diferença", "diferenças")),
                String::new(),
                "pecas",
            )
            .categoria(ATENCAO)
            .secao("duplicatas")
            .alvo(alvo)
            .pilula(frase, [ver]),
        );
    }

    // B1 da revisão R6 (decisão 6): o vale usado além do valor foi acertado e depois uma das vendas foi cancelada: o
    // acerto ficou sobrando (a dívida no crediário, ou o registro de que a loja assumiu). Nada é apagado sozinho: o
    // gerente confere com o cliente.
    let sobrando: Vec<(i64, i64, String, String)> = conn
        .prepare(
            "SELECT numero, MIN(acertado, saldo + acertado), COALESCE(cliente_nome, ''), COALESCE(cliente_id, '')
               FROM vale_saldo
              WHERE cancelado_em IS NULL AND acertado > 0 AND saldo + acertado > 0 ORDER BY numero",
        )?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?
        .collect::<Result<_, _>>()?;
    if let Some((numero, valor, cliente, cliente_id)) = sobrando.first() {
        let pessoa = if cliente_id.is_empty() { String::new() } else { format!("pessoa:{cliente_id}") };
        avisos.push(
            Aviso::simples(
                "vale_acertado_a_mais",
                &hoje,
                "Vale-troca".into(),
                format!(
                    "Vale-troca nº {numero}{} acertado a mais: R$ {}{}",
                    if cliente.is_empty() { String::new() } else { format!(" de {cliente}") },
                    numeros::escrever_dinheiro(*valor),
                    if sobrando.len() > 1 { format!(" (e mais {})", sobrando.len() - 1) } else { String::new() }
                ),
                "uma venda que usou o vale foi cancelada depois do acerto: confira a dívida no crediário do cliente \
                 (ou o registro, se a loja assumiu)"
                    .into(),
                "vender",
            )
            .categoria(ATENCAO)
            .pilula(
                frases::vale(*numero, cliente, sobrando.len()),
                [Botao::abre("Ver crediário", "receber").alvo(&pessoa)],
            ),
        );
    }

    // Banco copiado de outro computador (ou computador não confirmado): o
    // caixa não dá códigos até o gerente resolver. Não dá para esconder.
    if let Some(motivo) = crate::faixas::bloqueio(conn)? {
        avisos.push(
            Aviso::simples(
                "codigos_bloqueio",
                &hoje,
                "Códigos".into(),
                "Este caixa está sem poder dar códigos de peças".into(),
                if motivo == crate::faixas::BLOQUEIO_COPIA {
                    "os dados vieram de outro computador. Registre o caixa em Assistente de XML › Duplicatas".into()
                } else {
                    "confirme em Assistente de XML › Duplicatas".into()
                },
                "pecas",
            )
            .categoria(CRITICA)
            .secao("duplicatas")
            .pilula(
                "Este caixa está sem poder dar códigos às peças.".into(),
                [Botao::abre("Resolver", "pecas").em("duplicatas", "identificar")],
            ),
        );
    }

    // Códigos que levam a mais de uma peça ou pessoa: confira em
    // Assistente de XML › Duplicatas.
    let resumo = crate::faixas::resumo_codigos(conn)?;
    let codigos = resumo.total;
    if codigos > 0 {
        let de_pecas = resumo.de_pecas;
        let tem_documento = resumo.tem_documento;
        let vista = if de_pecas > 0 || resumo.tem_pessoas { "codigos" } else { "juntadas" };
        let alvo = um_codigo(resumo.unica_peca);
        let ver = Botao::abre("Ver", "pecas").em("duplicatas", vista).alvo(&alvo);
        avisos.push(
            Aviso::simples(
                "codigos",
                &hoje,
                if tem_documento { "Cadastros" } else { "Códigos" }.into(),
                if tem_documento {
                    "Há cadastros com o mesmo documento.".into()
                } else {
                    format!("{} em mais de uma peça", plural(codigos, "código", "códigos"))
                },
                if tem_documento {
                    "Confira no assistente de XML em Duplicatas."
                } else {
                    "Resolva no assistente de XML em Duplicatas."
                }
                .into(),
                "pecas",
            )
            .categoria(ATENCAO)
            .secao("duplicatas")
            .alvo(alvo)
            .pilula(
                if tem_documento {
                    "Confira os cadastros repetidos no assistente de XML.".into()
                } else {
                    frases::codigos(codigos, de_pecas)
                },
                [ver],
            ),
        );
    }

    // O gerente também vê os cadastros sem código e os ainda não confirmados.
    // As repetições já têm o aviso acima.
    if apenas.is_none() {
        let (definir, confirmar) = crate::faixas::codigos_pendentes(conn)?;
        let frase = match (definir, confirmar) {
            (true, true) => "Há códigos para definir e confirmar.",
            (true, false) => "Há cadastros com código a definir.",
            (false, true) => "Há códigos para confirmar.",
            _ => "",
        };
        if !frase.is_empty() {
            avisos.push(
                Aviso::simples("codigos_pendentes", &hoje, "Códigos".into(), frase.into(), String::new(), "pecas")
                    .categoria(ATENCAO)
                    .secao("duplicatas")
                    .pilula(frase.into(), [Botao::abre("Ver", "pecas").em("duplicatas", "pendentes")]),
            );
        }
    }

    // 9e (C8, dev3.3): o fiscal da loja. Nunca sugere que o Rustinho emite nota.
    // UF ou CNPJ faltando, numa loja que já usa o fiscal (tem nota de compra pelo XML; as regras de imposto
    // vêm prontas em toda loja e não contam):
    // Auto — o botão leva direto ao campo (navegação guiada) e volta ao Início quando o núcleo confirma.
    let usa_fiscal: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM compra WHERE xml <> '')", [], |l| l.get(0))?;
    if usa_fiscal {
        let loja = crate::requisitos::conferir(conn, crate::requisitos::UF_E_CNPJ_DA_LOJA)?;
        if !loja.satisfeito {
            let mut a = Aviso::simples(
                "fiscal_loja",
                &hoje,
                "Fiscal".into(),
                "faltam dados da loja para a conferência fiscal".into(),
                String::new(),
                "configuracoes",
            )
            .secao("loja")
            .pilula(
                "Faltam dados da loja para a conferência fiscal.".into(),
                [Botao { acao: "guia".into(), ..Botao::configuracoes("Informar UF e CNPJ", "loja", "") }
                    .alvo("requisito:loja.uf_cnpj")],
            );
            a.descricao = format!(
                "{} O estado e o CNPJ servem para conferir as regras de imposto das notas de compra e para separar \
                 as notas da loja das de fornecedores. O Rustinho não emite nota fiscal.",
                loja.falta
            );
            a.acao = "Informar UF e CNPJ".into();
            avisos.push(a);
        }
    }
    // NF-e de compra cuja autorização na SEFAZ ainda não foi conferida (PEND-09):
    // com 1 nota só, leva direto à conferência dela (`alvo`); com 2+, abre Compras já filtrada.
    let aguardando = crate::compras::contar_aguardando_autorizacao(conn)?;
    if aguardando > 0 {
        let mut a = Aviso::simples(
            "fiscal_notas",
            &hoje,
            "Notas de compra".into(),
            format!(
                "{} aguardando a conferência da autorização",
                plural(aguardando, "nota de compra", "notas de compra")
            ),
            "o gerente confere a chave no portal da NF-e antes de lançar".into(),
            "compras",
        );
        a.acao = "Ver compras".into();
        if aguardando == 1 {
            if let Some(id) = crate::compras::unica_aguardando_autorizacao(conn)? {
                a.alvo = id;
            }
        }
        let conferir = Botao::abre("Conferir", "compras").em("", "aguardando_autorizacao").alvo(&a.alvo);
        avisos.push(a.pilula(frases::fiscal_notas(aguardando), [conferir]));
    }

    // Pendências persistentes de identificação XML (Fase 4.D): ficam visíveis
    // na tela inicial até todas as associações serem salvas.
    // A13: uma falha ao contar não vira "zero pendências": o aviso continua,
    // dizendo que não deu para conferir, e o detalhe vai para o registro técnico.
    // 016 (R1.33, D24, P-23): o número é o de `contar_para_assistente` (sem as disputas, que aparecem só na
    // `conflitos`), o mesmo do selo do menu e da faixa de Peças.
    let xml_pendentes = xml.map(|(pendentes, _)| pendentes);
    if let Err(e) = &xml_pendentes {
        crate::registro::anotar(&format!("contagem das pendências de identificação XML: {e}"));
    }
    // Decisão 3 do proprietário (25/11/2026): com o descarte possível (R6), as pendências deixam de ser para sempre;
    // o aviso é de atenção, que pode ser minimizado. A falha ao contar continua crítica (é defeito, não pendência).
    let (texto_xml, categoria_xml) = match xml_pendentes {
        Ok(0) => (None, ATENCAO),
        // Contrato §8: "N itens de XML esperam virar peça." (singular: "1 item de XML espera virar peça.").
        Ok(1) => (Some("1 item de XML espera virar peça.".to_string()), ATENCAO),
        Ok(n) => (Some(format!("{n} itens de XML esperam virar peça.")), ATENCAO),
        Err(_) => (Some("Não foi possível conferir as pendências agora.".to_string()), CRITICA),
    };
    if let Some(texto) = texto_xml {
        let frase = texto.clone();
        let mut a = Aviso::simples("xml_pendencias", &hoje, TITULO_PENDENCIAS.into(), texto, String::new(), "pecas")
            .categoria(categoria_xml)
            .pilula(frase, [Botao::abre("Resolver com o assistente", "pecas").em("pendencias_xml", "")]);
        a.acao = "Resolver com o assistente".into();
        avisos.push(a);
    }

    // 016 (D14, D24, contrato §8): depois das pendências, o último lote de peças novas e o último de certezas, cada
    // um enquanto está feito, ainda pode ser desfeito e não foi visto neste computador.
    if let Some(l) = crate::compras::lote::lote_do_aviso(conn, "novas")? {
        // Revisão 22 (achado 7): um lote sem peça nova (só ligações ou descartes) não diz "0 peças cadastradas".
        let mut texto = match (l.criadas, l.ligadas) {
            (1, _) => "1 peça cadastrada pelo XML.".to_string(),
            (0, 0) => "As pendências escolhidas foram resolvidas.".to_string(),
            (0, 1) => "1 item associado a uma peça que já existia.".to_string(),
            (0, n) => format!("{n} itens associados a peças que já existiam."),
            (n, _) => format!("{n} peças cadastradas pelo XML."),
        };
        match l.destravadas {
            0 => {}
            1 => texto.push_str(" 1 nota de compra destravada."),
            m => texto.push_str(&format!(" {m} notas de compra destravadas.")),
        }
        let lote = format!("lote:{}", l.lote_id);
        let frase = texto.clone();
        let mut a = Aviso::simples("xml_lote_feito", &hoje, TITULO_PENDENCIAS.into(), texto, String::new(), "pecas")
            .alvo(lote.clone())
            .pilula(
                frase,
                [Botao::abre("Abrir Compras", "compras"), Botao::faz("Desfazer", "desfazer_lote").alvo(&lote)],
            )
            .marca(Some(lote));
        a.acao = "Ver a lista".into();
        a.resolver = "Entendi".into();
        avisos.push(a);
    }
    if let Some(l) = crate::compras::lote::lote_do_aviso(conn, "certezas")? {
        let texto = if l.ligadas == 1 {
            "Associei 1 item a uma peça que já existia. Só havia um caminho.".to_string()
        } else {
            format!("Associei {} itens a peças que já existiam. Só havia um caminho.", l.ligadas)
        };
        // T3-4: o "Desfazer" à vista, sem "Entendi"; o "Ver a lista" marca o lote como visto.
        let lote = format!("lote:{}", l.lote_id);
        let frase = texto.clone();
        let ver = Botao::abre("Ver a lista", "pecas").em("pendencias_xml", "lote").alvo(&lote);
        let mut a = Aviso::simples("xml_certezas", &hoje, TITULO_PENDENCIAS.into(), texto, String::new(), "pecas")
            .alvo(lote.clone())
            .pilula(frase, [ver, Botao::faz("Desfazer", "desfazer_lote").alvo(&lote)])
            .marca(Some(lote));
        a.acao = "Desfazer".into();
        a.resolver = "Ver a lista".into();
        avisos.push(a);
    }

    // O-3: uma tarefa da troca de dados caiu (erro interno). Parada de vez:
    // crítico; voltou sozinha há pouco: atenção.
    let banco: Option<String> =
        conn.query_row("SELECT file FROM pragma_database_list WHERE name = 'main'", [], |l| l.get(0)).ok();
    if let Some(banco) = banco.filter(|b| !b.is_empty()) {
        // FALHA-06: a conferência de integridade ao abrir achou defeito.
        if crate::banco::defeito(std::path::Path::new(&banco)).is_some() {
            avisos.push(do_modo_seguro(&hoje));
        }
        // RVI-02: com o motivo (porta ocupada, erro interno). O servidor e o
        // anúncio só valem com a troca de dados ligada; a puxada também dá os
        // códigos das peças, então vale sempre.
        let ligado = crate::sync::ajustes(conn).map(|a| a.ligado).unwrap_or(false);
        let vale = |(n, _): &&(&'static str, String)| ligado || *n == "puxada";
        let situacao = crate::supervisao::situacao(std::path::Path::new(&banco));
        let paradas: Vec<&(&str, String)> = situacao.paradas.iter().filter(vale).collect();
        let tentando: Vec<&(&str, String)> = situacao.tentando.iter().filter(vale).collect();
        let voltaram: Vec<&(&str, String)> = situacao.voltaram.iter().filter(vale).collect();
        let lista = |v: &[&(&str, String)]| {
            v.iter()
                .map(|(n, motivo)| format!("{} ({motivo})", crate::supervisao::nome_para_tela(n)))
                .collect::<Vec<_>>()
                .join("; ")
        };
        let porta = |v: &[&(&str, String)]| v.iter().any(|(_, m)| m.contains("porta"));
        let outro_rustinho =
            |v: &[&(&str, String)]| v.iter().any(|(_, m)| m.contains("outro Rustinho aberto neste computador"));
        let (pt, pu) = crate::portatil::portas();
        let ocupante = crate::sync::ocupante_em_conflito(std::path::Path::new(&banco), pt, pu);
        let detalhes_ocupante = |o: Option<&crate::sync::OcupanteDaPorta>| -> Vec<Detalhe> {
            let Some(o) = o else { return Vec::new() };
            let loja = if o.loja.trim().is_empty() { "Ainda sem nome" } else { o.loja.trim() };
            let caixa = if o.caixa.trim().is_empty() { "Caixa 1" } else { o.caixa.trim() };
            vec![
                Detalhe { rotulo: "Outro Rustinho (loja)".into(), valor: loja.into() },
                Detalhe { rotulo: "Caixa".into(), valor: caixa.into() },
                Detalhe { rotulo: "Pasta dos dados".into(), valor: o.pasta.clone() },
            ]
        };
        let ver_a_troca = Botao::configuracoes("Ver", "caixas", "caixas").alvo("troca");
        if !paradas.is_empty() {
            let (resumo, acao) = if outro_rustinho(&paradas) || ocupante.is_some() {
                let quem =
                    ocupante.as_ref().map(|o| format!(" ({})", crate::sync::resumo_ocupante(o))).unwrap_or_default();
                (
                    format!("a porta da troca de dados está ocupada por outro Rustinho neste computador{quem}"),
                    "feche o outro Rustinho e toque em \"Tentar de novo\"".to_string(),
                )
            } else if porta(&paradas) {
                (
                    "a porta da troca de dados está ocupada por outro programa".to_string(),
                    "feche o outro programa e toque em \"Tentar de novo\" (ou abra o Rustinho de novo); se continuar, chame o suporte".to_string(),
                )
            } else {
                (
                    "um erro interno parou a troca com os outros caixas".to_string(),
                    "toque em \"Tentar de novo\" ou feche e abra o Rustinho; se continuar, chame o suporte".to_string(),
                )
            };
            let mut a =
                Aviso::simples("troca_parada", &hoje, "A troca de dados parou".into(), resumo, acao, "configuracoes")
                    .categoria(CRITICA)
                    .secao("caixas")
                    .pilula(
                        "Este caixa parou de trocar dados. As vendas continuam aqui.".into(),
                        [Botao::faz("Tentar de novo", "resolver"), ver_a_troca],
                    );
            a.descricao = format!(
                "Parou: {}. As vendas e o resto deste caixa continuam normalmente neste computador, mas as alterações \
                 não vão nem vêm dos outros caixas enquanto a porta estiver ocupada. Quando liberar, toque em \
                 \"Tentar de novo\". Nada do que já foi recebido se perdeu.",
                lista(&paradas)
            );
            a.detalhes = detalhes_ocupante(ocupante.as_ref());
            a.resolver = "Tentar de novo".into();
            avisos.push(a);
        } else if !tentando.is_empty() {
            // Não está rodando agora: o Início não pode dizer que está tudo bem.
            let resumo_tentando = if let Some(ref o) = ocupante {
                format!(
                    "a porta está ocupada por outro Rustinho ({}) · tentando de novo",
                    crate::sync::resumo_ocupante(o)
                )
            } else {
                "o Rustinho está tentando de novo".into()
            };
            let mut a = Aviso::simples(
                "troca_tentando",
                &hoje,
                "A troca de dados não está funcionando".into(),
                resumo_tentando,
                String::new(),
                "configuracoes",
            )
            .categoria(ATENCAO)
            .secao("caixas")
            .pilula("A troca de dados falhou. O Rustinho está tentando de novo.".into(), [ver_a_troca]);
            a.descricao = format!(
                "Falhou: {}. O Rustinho tenta de novo sozinho, algumas vezes (ou agora mesmo em \"Tentar de novo\"); \
                 até lá as alterações não vão nem vêm dos outros caixas. As vendas continuam normalmente.",
                lista(&tentando)
            );
            a.detalhes = detalhes_ocupante(ocupante.as_ref());
            a.resolver = "Tentar de novo".into();
            avisos.push(a);
        } else if !voltaram.is_empty() {
            let mut a = Aviso::simples(
                "troca_voltou",
                &hoje,
                "Troca de dados".into(),
                "teve um problema e voltou sozinha".into(),
                String::new(),
                "configuracoes",
            )
            .categoria(ATENCAO)
            .secao("caixas")
            .pilula("A troca de dados parou e voltou sozinha. Nada se perdeu.".into(), [])
            // Cada queda é outra notícia: a hora da mais nova das que estão aqui.
            .marca(
                crate::supervisao::tarefas(std::path::Path::new(&banco))
                    .into_iter()
                    .filter(|(nome, _)| voltaram.iter().any(|(voltou, _)| voltou == nome))
                    .map(|(_, tarefa)| tarefa.ultima_queda_em)
                    .max(),
            );
            a.descricao = format!(
                "Uma parte da troca de dados com os outros caixas parou e voltou sozinha: {}. Nada se perdeu. Se \
                 este aviso aparecer muitas vezes, chame o suporte.",
                lista(&voltaram)
            );
            avisos.push(a);
        }
    }

    // FALHA-01: um computador de outra loja (configurada separadamente) tentou
    // trocar dados com este, com a mesma senha da rede. Nada foi misturado.
    // 010 (T006a, P7; H5, I5): numa loja da Beta, o texto sem a senha da rede; o que veio só de um anúncio é ATENÇÃO.
    let beta = crate::troca::protocolo4::guardado::tem_linha_raiz(conn)?;
    if let (true, Some((nome, endereco, _))) = (beta, crate::loja::ultima_recusa(conn)?) {
        let quem = if nome.trim().is_empty() { format!("O computador {endereco}") } else { nome.clone() };
        let mut a = Aviso::simples(
            "outra_loja",
            &hoje,
            "Troca de dados recusada".into(),
            format!("{quem} é de outra loja"),
            "nada foi misturado".into(),
            "configuracoes",
        )
        .categoria(if crate::loja::ultima_recusa_pelo_anuncio(conn)? { ATENCAO } else { CRITICA })
        .secao("caixas")
        .pilula(frase_outra_loja(&quem), [ver_outra_loja(&endereco)]);
        a.descricao = format!(
            "Um computador{} é de outra loja (a identidade da loja dele é diferente da desta). Para não misturar as \
             duas lojas, a troca de dados com ele foi recusada. Se ele devia ser um caixa desta loja, gere um convite \
             para ele em Configurações › Simultaneidade › Caixas.",
            if endereco.is_empty() { String::new() } else { format!(" ({endereco})") }
        );
        avisos.push(a);
    } else if let Some((nome, endereco, _)) = crate::loja::ultima_recusa(conn)? {
        let quem = if nome.trim().is_empty() { format!("O computador {endereco}") } else { nome.clone() };
        let mut a = Aviso::simples(
            "outra_loja",
            &hoje,
            "Troca de dados recusada".into(),
            format!("{quem} é de outra loja"),
            "nada foi misturado".into(),
            "configuracoes",
        )
        .categoria(CRITICA)
        .secao("caixas")
        .pilula(frase_outra_loja(&quem), [ver_outra_loja(&endereco)]);
        a.grave = true;
        // T023 (parecer 109, B-1): sem a "senha da rede", que a Beta não tem mais.
        a.descricao = format!(
            "Um computador{} é de outra loja. Para não misturar as duas lojas (gerentes, cadastros e códigos), a \
             troca de dados com ele foi recusada. Se ele devia ser um caixa desta loja, gere um convite para ele em \
             Configurações › Simultaneidade › Caixas.",
            if endereco.is_empty() { String::new() } else { format!(" ({endereco})") }
        );
        avisos.push(a);
    }

    // R-05: registros que apontam para algo apagado (ou que não chegou em
    // 24 h). Não some sozinho: o gerente precisa olhar.
    let quebradas: i64 = config::ler(conn, "sync_quebradas")?.and_then(|t| t.parse().ok()).unwrap_or(0);
    let atrasadas: i64 = config::ler(conn, "sync_atrasadas")?.and_then(|t| t.parse().ok()).unwrap_or(0);
    if quebradas > 0 {
        let alvo = uma_referencia(conn)?;
        let ver = Botao::configuracoes("Ver", "caixas", "caixas").alvo(&alvo);
        avisos.push(
            Aviso::simples(
                "referencias",
                &hoje,
                "Caixas".into(),
                format!("{} entre caixas", plural(quebradas, "registro incompleto", "registros incompletos")),
                "apontam para algo apagado ou inconsistente (comprovado)".into(),
                "configuracoes",
            )
            .categoria(ATENCAO)
            .secao("caixas")
            .alvo(alvo)
            .pilula(frases::referencias(quebradas), [ver]),
        );
    } else if atrasadas > 0 {
        // Atraso não é erro: só pede para olhar se os outros caixas estão ligados.
        avisos.push(
            Aviso::simples(
                "referencias_atrasadas",
                &hoje,
                "Caixas".into(),
                format!(
                    "{} há mais de 24 horas",
                    plural(atrasadas, "registro espera dados de outro caixa", "registros esperam dados de outro caixa")
                ),
                "confira se os outros caixas estão ligados; nada está bloqueado".into(),
                "configuracoes",
            )
            .secao("caixas")
            .pilula(frases::referencias_atrasadas(atrasadas), [])
            // Uma vez por ocorrência: o que chegar atrasado depois é outra.
            .marca(ultimo_atraso(conn)?),
        );
    }

    // 0.9.15: caixas sem compatibilidade confirmada (bloqueiam rascunhos de OS).
    let bloqueios = crate::sync::bloqueios_de_rascunho(conn)?;
    for c in &bloqueios {
        avisos.push(
            aviso_de_compatibilidade(&hoje, c)
                .alvo(format!("caixa:{}", c.dispositivo))
                .juntos(bloqueios.len(), frases::compatibilidade_juntos),
        );
    }
    // Alterações que não vão para um caixa de versão antiga.
    let mut esperando = crate::sync::caixas_conhecidos(conn)?;
    esperando.retain(|c| c.nao_enviadas > 0 && c.situacao != "retirado");
    let mudancas: i64 = esperando.iter().map(|c| c.nao_enviadas).sum();
    for c in &esperando {
        let mut a = Aviso::simples(
            &format!("nao_enviadas.{}", c.dispositivo),
            &hoje,
            format!("{} parou de receber alterações", c.nome),
            format!("{} esperando a atualização do caixa", plural(c.nao_enviadas, "alteração", "alterações")),
            String::new(),
            "configuracoes",
        )
        .categoria(ATENCAO)
        .secao("caixas");
        a.descricao = format!(
            "O {} está com uma versão antiga do Rustinho e não consegue gravar uma alteração recente (por exemplo, \
             um rascunho de OS). Para nada se perder, a troca de dados com ele parou nesse ponto. Atualize o \
             Rustinho nele: a troca continua sozinha.",
            c.nome
        );
        a.acao = "Ver caixas".into();
        a.alvo = format!("caixa:{}", c.dispositivo);
        avisos.push(
            a.pilula(frases::nao_enviadas(&c.nome, c.nao_enviadas), [ver_versao(&c.dispositivo)])
                .juntos(esperando.len(), |n| frases::nao_enviadas_juntos(n, mudancas)),
        );
    }
    // T-07 (C8): caixa da loja que não troca dados com este há um dia ou
    // mais. Só com a troca de dados ligada; o retirado não conta. Some
    // sozinha na primeira troca que der certo.
    if crate::sync::ajustes(conn).map(|a| a.ligado).unwrap_or(false) {
        let sumidos = caixas_sem_contato(conn, HORAS_SEM_CONTATO)?;
        for c in &sumidos {
            let alvo = format!("caixa:{}", c.dispositivo);
            avisos.push(aviso_sem_contato(&hoje, c).alvo(alvo).juntos(sumidos.len(), frases::sem_contato_juntos));
        }
    }
    // Alterações recebidas guardadas sem aplicar (o gerente olha).
    let (pendentes, origens) = crate::sync::pendencias_a_olhar(conn)?;
    if pendentes > 0 {
        let mut a = Aviso::simples(
            "pendencias",
            &hoje,
            "Pendências da troca de dados".into(),
            format!(
                "{} de {} guardada{} sem aplicar",
                plural(pendentes, "alteração", "alterações"),
                plural(origens.max(1), "caixa", "caixas"),
                if pendentes == 1 { "" } else { "s" }
            ),
            String::new(),
            "configuracoes",
        )
        .categoria(ATENCAO)
        .secao("caixas");
        a.descricao = "Alterações vindas de outros caixas que este não conseguiu aplicar. Elas estão guardadas \
             (nada se perdeu), e o Rustinho tenta de novo sozinho as que ainda podem entrar. O gerente vê o motivo de cada uma \
             em Configurações › Simultaneidade › Caixas."
            .into();
        a.acao = "Ver pendências".into();
        if pendentes == 1 {
            a.alvo = crate::sync::unica_pendente(conn)
                .ok()
                .flatten()
                .map(|id| format!("pendencia:{id}"))
                .unwrap_or_default();
        }
        let ver = Botao::configuracoes("Ver", "caixas", "pendencias").alvo(&a.alvo);
        avisos.push(a.pilula(frases::pendencias(pendentes), [ver]));
    }

    // Backup: falhou agora, ou está há 2 dias sem cópia (no computador ou no Drive).
    let b = backup::situacao(conn)?;
    let dias_desde = |quando: &str| -> Resultado<i64> {
        Ok(conn
            .query_row("SELECT CAST(julianday('now') - julianday(?1) AS INTEGER)", [quando], |l| {
                l.get::<_, Option<i64>>(0)
            })?
            .unwrap_or(0))
    };
    let referencia = if b.ultimo.is_empty() { &b.desde } else { &b.ultimo };
    let sem_backup = if referencia.is_empty() { 0 } else { dias_desde(referencia)? };
    let pausa = if apenas.is_none() { backup::pausa_da_limpeza(conn)? } else { None };
    let limpeza = "A limpeza dos backups parou.";
    if !b.erro.is_empty() || sem_backup >= backup::DIAS_ATE_AVISAR {
        let mut frase = if !b.erro.is_empty() {
            "O último backup não deu certo.".to_string()
        } else if b.ultimo.is_empty() {
            "A loja ainda não guardou nenhuma cópia.".to_string()
        } else {
            frases::sem_backup(sem_backup)
        };
        // A falha costuma ser da pasta (o pen drive saiu): acende onde se escolhe outra.
        let ver = Botao::configuracoes("Ver", "backup", "backup").alvo(if b.erro.is_empty() { "" } else { "pasta" });
        let (texto, atraso) = if !b.erro.is_empty() {
            ("O último backup não deu certo".to_string(), curto(&b.erro))
        } else if b.ultimo.is_empty() {
            ("Ainda não teve nenhum backup".to_string(), String::new())
        } else {
            (format!("Sem backup há {sem_backup} dias"), String::new())
        };
        let marca = pausa.map(|id| {
            frase.push(' ');
            frase.push_str(limpeza);
            format!("{id}:{}", if b.erro.is_empty() { "atraso" } else { "erro" })
        });
        avisos.push(
            Aviso::simples("backup", &hoje, "Backup".into(), texto, atraso, "configuracoes")
                .marca(marca)
                .categoria(ATENCAO)
                .secao("backup")
                .pilula(frase, [Botao::faz("Fazer agora", "fazer_backup"), ver]),
        );
    } else if let Some(id) = pausa {
        avisos.push(
            Aviso::simples("backup", &hoje, "Backup".into(), limpeza.into(), String::new(), "configuracoes")
                .marca(Some(id))
                .categoria(ATENCAO)
                .secao("backup")
                .pilula(
                    format!("{limpeza} Confira a data e a hora."),
                    [Botao::configuracoes("Ver", "backup", "backup")],
                ),
        );
    }
    // M1 da R3 da 008 (DRV-BETA): sem o Drive nesta versão, nada de aviso do Drive, mesmo com o ajuste ligado antes.
    if backup::drive_disponivel() && config::ligado(conn, "backup_nuvem")? {
        let referencia = if b.nuvem_ultimo.is_empty() { &b.nuvem_desde } else { &b.nuvem_ultimo };
        let sem_nuvem = if referencia.is_empty() { 0 } else { dias_desde(referencia)? };
        if sem_nuvem >= backup::DIAS_ATE_AVISAR {
            avisos.push(
                Aviso::simples(
                    "backup_nuvem",
                    &hoje,
                    "Backup".into(),
                    format!("Nada chega ao Google Drive há {sem_nuvem} dias"),
                    curto(&b.nuvem_erro),
                    "configuracoes",
                )
                .categoria(ATENCAO)
                .secao("backup")
                .pilula(
                    frases::sem_drive(sem_nuvem * 1440),
                    [Botao::configuracoes("Ver", "backup", "backup").alvo("drive")],
                ),
            );
        }
    }
    // E7-9 (ES-3 (a), decisão do proprietário de 26/11/2026): a restauração que caiu no meio. A loja não abre pela metade
    // (o D-08); o aviso diz o que aconteceu e onde restaurar de novo ou voltar à cópia de antes. Dura 3 dias.
    if let Some(marca) = config::ler(conn, backup::RESTAURACAO_INTERROMPIDA)? {
        let v: serde_json::Value = serde_json::from_str(&marca).unwrap_or_default();
        let quando = v["quando"].as_str().unwrap_or("");
        let recente: bool = conn
            .query_row("SELECT julianday('now') - julianday(?1) <= 3", [quando], |l| l.get::<_, Option<bool>>(0))
            .ok()
            .flatten()
            .unwrap_or(false);
        if recente {
            let terminou = v["terminouAgora"].as_bool().unwrap_or(false);
            let mut a = Aviso::simples(
                "restauracao_interrompida",
                &hoje,
                "Backup".into(),
                // M6 da R1 da 008: o texto decidido na ES-3 (a); quando ela terminou ao abrir, o começo diz isso.
                if terminou {
                    "A restauração foi interrompida e terminou ao abrir. Nada foi perdido: os dados de antes estão \
                     guardados."
                        .into()
                } else {
                    "A restauração não terminou. Nada foi perdido: os dados de antes estão guardados.".into()
                },
                String::new(),
                "configuracoes",
            )
            .categoria(ATENCAO)
            .secao("backup")
            .pilula(
                if terminou {
                    "A restauração parou no meio e terminou ao abrir. Nada foi perdido.".into()
                } else {
                    "A restauração parou no meio. Nada foi perdido.".into()
                },
                [Botao::configuracoes("Resolver", "backup", "restauracao_parou")],
            );
            a.descricao =
                "A restauração parou no meio (falta de luz ou o Rustinho fechou). O Rustinho não abre a loja \
                 pela metade, e os dados de antes estão guardados na cópia de antes da restauração. Confira os dados: \
                 em Configurações › Simultaneidade › Backup o Rustinho mostra o que dá para fazer (tentar de novo, voltar aos dados de \
                 antes ou escolher outra cópia da lista)."
                    .into();
            avisos.push(a);
        }
    }
    // E7-8 (ES-2 (a), decisão do proprietário de 26/11/2026): a gaveta que estava aberta na cópia restaurada volta
    // aberta; o aviso fica até ela ser fechada (quem fecha confere o dinheiro).
    if let Some(marca) = config::ler(conn, backup::GAVETA_DA_RESTAURACAO)? {
        let v: serde_json::Value = serde_json::from_str(&marca).unwrap_or_default();
        let sessoes: Vec<String> = v["sessoes"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        let mut ainda_aberta = false;
        for id in &sessoes {
            let aberta: bool = conn
                .query_row("SELECT fechado_em IS NULL FROM caixa_sessao WHERE id = ?1", [id], |l| l.get(0))
                .unwrap_or(false);
            ainda_aberta |= aberta;
        }
        if ainda_aberta {
            let copia = v["copia"].as_str().unwrap_or("");
            let hora: Option<String> = conn
                .query_row("SELECT strftime('%d/%m às %H:%M', ?1, 'localtime')", [copia], |l| l.get(0))
                .ok()
                .flatten();
            let mut a = Aviso::simples(
                "gaveta_da_restauracao",
                &hoje,
                "Caixa".into(),
                match &hora {
                    Some(h) => format!("Esta gaveta estava aberta na cópia de {h}. Confira o dinheiro e feche."),
                    None => "Esta gaveta estava aberta na cópia restaurada. Confira o dinheiro e feche.".into(),
                },
                String::new(),
                "caixa",
            )
            .categoria(ATENCAO)
            .pilula(
                "Esta gaveta estava aberta na cópia. Conte o dinheiro e feche.".into(),
                [Botao::abre("Ver o caixa", "caixa")],
            );
            a.descricao = "A cópia restaurada foi feita com a gaveta aberta. O Rustinho não fecha a gaveta sozinho: \
                 o dinheiro de agora pode não ser o da cópia. Conte o dinheiro e feche a gaveta pelo caminho de sempre."
                .into();
            a.acao = "Ver o caixa".into();
            avisos.push(a);
        }
        // M2 da R1 da 008: a gaveta do computador de antes (a cópia veio de outro computador) não fecha aqui; o aviso
        // fica 3 dias depois da restauração.
        let de_outro = v["deOutro"].as_array().is_some_and(|a| !a.is_empty());
        let recente: bool = conn
            .query_row(
                "SELECT ?1 > strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-3 days')",
                [v["quando"].as_str().unwrap_or("")],
                |l| l.get(0),
            )
            .unwrap_or(false);
        if de_outro && recente {
            let hora: Option<String> = conn
                .query_row(
                    "SELECT strftime('%d/%m às %H:%M', ?1, 'localtime')",
                    [v["copia"].as_str().unwrap_or("")],
                    |l| l.get(0),
                )
                .ok()
                .flatten();
            let texto = match &hora {
                Some(h) => {
                    format!("A gaveta de outro computador estava aberta na cópia de {h}. Conte o dinheiro dela.")
                }
                None => "A gaveta de outro computador estava aberta na cópia. Conte o dinheiro dela.".into(),
            };
            let mut a = Aviso::simples(
                "gaveta_de_outro_computador",
                &hoje,
                "Caixa".into(),
                texto.clone(),
                String::new(),
                "caixa",
            )
            .categoria(ATENCAO)
            .pilula(texto, [Botao::abre("Ver o caixa", "caixa")]);
            a.descricao = "A cópia restaurada veio de outro computador, e a gaveta dele estava aberta. Ela não fecha \
                 neste computador. Conte o dinheiro que estava nela e lance como entrada quando abrir a gaveta deste \
                 computador. Este aviso some sozinho em 3 dias."
                .into();
            a.acao = "Ver o caixa".into();
            avisos.push(a);
        }
    }
    // E7-4 (P-10 (a) e a resposta do proprietário de 26/11/2026, perto da meia-noite): a proteção contínua. O Início só
    // avisa quando algo deste caixa passa de 5 minutos sem prova no Drive (no minuto normal do envio, não); com mais de
    // 24 h, crítico. Na tela de Backup o pendente aparece sempre.
    let p = backup::cofre::protecao(conn)?;
    if (p.nivel == "atencao" || p.nivel == "critico") && p.desde.as_deref().is_some_and(|d| minutos_desde(conn, d) >= 5)
    {
        let critico = p.nivel == "critico";
        let mut a = Aviso::simples(
            "backup_protecao",
            &hoje,
            "Backup".into(),
            if critico {
                "Há mudanças feitas neste computador fora do Google Drive há mais de um dia".into()
            } else {
                "Há mudanças feitas neste computador que ainda não chegaram ao Google Drive".into()
            },
            String::new(),
            "configuracoes",
        )
        .categoria(if critico { CRITICA } else { ATENCAO })
        .secao("backup")
        .pilula(
            frases::sem_drive(minutos_desde(conn, p.desde.as_deref().unwrap_or_default())),
            [Botao::configuracoes("Ver", "backup", "backup").alvo("drive")],
        );
        // O mesmo assunto do `backup_nuvem`: uma pílula só.
        a.assunto = "backup_nuvem".into();
        a.descricao = format!(
            "{} {}. Confira a internet e a conexão com o Google em Configurações › Simultaneidade › Backup. As vendas continuam \
             normalmente: o Rustinho manda sozinho quando der.",
            p.pendentes,
            if p.pendentes == 1 {
                "mudança feita neste computador ainda não está no Google Drive"
            } else {
                "mudanças feitas neste computador ainda não estão no Google Drive"
            }
        );
        avisos.push(a);
    }
    // (T006b, P6; BUG-20261129-CHVB: os avisos da chave de antes, "os backups saem sem tranca" e "a chave não foi
    // confirmada", saíram. Na Beta, a chave das cópias é a da linha-raiz assinada, desde a criação da loja.)
    // T013 (DT-P4-41, DT-P4-10): este caixa da loja ainda não foi aprovado no
    // protocolo 4 e já há caixas atualizados na rede: sem a aprovação (uma vez,
    // pelo convite do gerente), ele não troca dados com eles.
    if crate::sync::precisa_de_aprovacao(conn)? {
        let mut a = Aviso::simples(
            "p4.aprovar_este_caixa",
            &hoje,
            "Este caixa precisa ser aprovado".to_string(),
            "Peça um convite ao gerente".to_string(),
            String::new(),
            "configuracoes",
        )
        .categoria(ATENCAO)
        .secao("caixas")
        .pilula(
            "Este caixa precisa do convite de um gerente.".into(),
            [Botao::configuracoes("Usar o convite", "caixas", "aprovacao_pendente").alvo("convite")],
        );
        a.descricao = "Os outros caixas da loja já estão atualizados e só trocam dados com caixas aprovados pelo \
                       gerente. Num caixa aprovado, o gerente gera um convite com o código deste caixa; depois, \
                       digite o convite em Configurações › Simultaneidade › Caixas."
            .to_string();
        a.acao = "Ver caixas".into();
        avisos.push(a);
    }
    // 010 (T007, P5; doc 23 §4.2 v15, V9-M1, V10-M2): a loja chegou a um teto (80 contas de gerente ou 2.048
    // computadores aprovados): o que é novo passa a ser recusado. Conta direto no banco (o guardado só tem o que vale).
    if let Some(texto) = limite_da_loja(conn)? {
        let mut a = Aviso::simples(
            "p4.limite_da_loja",
            &hoje,
            texto.to_string(),
            "Contas e computadores novos não entram mais".to_string(),
            String::new(),
            "configuracoes",
        )
        .categoria(ATENCAO)
        .secao("caixas")
        .pilula(
            format!("{texto}. Conte isso ao suporte do Rustinho."),
            [Botao::configuracoes("Ver", "caixas", "caixas")],
        );
        // T023 (parecer 113, B-3): diz a saída.
        a.descricao = format!("{} {}", TEXTO_LIMITE_DA_LOJA, TEXTO_O_QUE_FAZER_SUPORTE);
        avisos.push(a);
    }
    // 010 (T008, P3; doc 23 §4.2 v15, V9-M1, V10-M2): a última viagem do registro trouxe coisas assinadas por uma
    // conta que este computador não conhece (não foram guardadas). Revisão 24, B2: o número é de cada outro caixa, e o
    // aviso usa o maior (a viagem de um caixa que não tem o item não apaga o aviso que outro deu).
    let desconhecidos = crate::sync::p4_desconhecidos(conn)?;
    if desconhecidos > 0 {
        let mut a = Aviso::simples(
            "p4.assinado_por_desconhecida",
            &hoje,
            TITULO_GERENTE_DESCONHECIDO.to_string(),
            "Confira os gerentes da loja".to_string(),
            String::new(),
            "configuracoes",
        )
        .categoria(ATENCAO)
        .secao("caixas")
        .pilula(
            "Um gerente que este caixa não conhece mudou a loja. Confira.".into(),
            [Botao::configuracoes("Ver aprovados", "caixas", "aprovados")],
        );
        // T023 (parecer 113, B-2): sem o jargão "assinado".
        a.descricao = format!(
            "Na última troca de dados, {desconhecidos} {} por uma conta de gerente que este computador ainda não \
             conhece. Nada disso foi guardado por enquanto: costuma se acertar sozinho numa das próximas trocas. Se \
             isso continuar, confira com os gerentes da loja quem criou essa conta.",
            if desconhecidos == 1 { "mudança chegou feita" } else { "mudanças chegaram feitas" }
        );
        avisos.push(a);
    }
    // 010 (T018; desenho A §9.2 e §9.4, B-9, B-23): no lugar do C-06, o aviso de que a loja está sem gerente (há
    // usuários e nenhuma conta de gerente ativa; na A, toda conta que vale está ativa). Diz o que fica parado, o que
    // continua e o que fazer (T023, parecer 113, B-1), sem prometer caminho que a Beta não tem.
    if loja_sem_gerente(conn)? {
        let mut a = Aviso::simples(
            "p4.loja_sem_gerente",
            &hoje,
            "A loja está sem gerente".to_string(),
            "As vendas continuam".to_string(),
            String::new(),
            "configuracoes",
        )
        .categoria(CRITICA)
        .secao("caixas")
        .pilula(
            "A loja está sem gerente. As vendas continuam.".into(),
            [Botao::configuracoes("Ver", "caixas", "caixas")],
        );
        a.descricao = format!(
            "A loja está sem gerente. As vendas continuam, mas aprovar computadores, criar gerentes, mudar as \
             permissões e restaurar cópias de segurança ficam parados. {TEXTO_O_QUE_FAZER_SUPORTE}"
        );
        avisos.push(a);
    }
    // Crítica primeiro, depois atenção, depois informativa (ordem estável).
    let peso = |c: &str| match c {
        CRITICA => 0,
        ATENCAO => 1,
        _ => 2,
    };
    avisos.sort_by_key(|a| peso(&a.categoria));
    Ok(avisos)
}

/// 024 T003: a pílula do computador de outra loja (nasce em dois pontos do `do_dia`).
fn frase_outra_loja(quem: &str) -> String {
    format!("{quem} é de outra loja. Os dados dele não entram aqui.")
}

fn ver_outra_loja(endereco: &str) -> Botao {
    let alvo = if endereco.is_empty() { String::new() } else { format!("endereco:{endereco}") };
    Botao::configuracoes("Ver", "caixas", "caixas").alvo(&alvo)
}

/// T023 (parecer 113, B-1 e B-3): o que fazer, nos avisos da loja sem gerente e no limite (a Beta não tem caminho
/// próprio para nenhum dos dois).
pub const TEXTO_O_QUE_FAZER_SUPORTE: &str = "Para resolver, chame o suporte do Rustinho.";
/// T023 (parecer 113, B-3): a situação no limite da loja.
pub const TEXTO_LIMITE_DA_LOJA: &str = "A loja chegou ao limite do que guarda na vida dela. O que já existe continua \
                                        funcionando; contas de gerente ou computadores novos não são mais aceitos.";
/// T023 (parecer 113, B-2): o título do aviso de mudanças de uma conta de gerente desconhecida, sem jargão.
pub const TITULO_GERENTE_DESCONHECIDO: &str = "Chegaram mudanças de um gerente que este computador ainda não conhece";

/// A notificação de um caixa sem compatibilidade confirmada (Atenção). Os
/// números e nomes vêm do estado real registrado.
/// 010 (T018; desenho A §9.2): a loja da Beta tem usuários ativos e nenhuma conta de gerente ativa (na A, toda conta
/// que vale está ativa). O estado vem da memória (B-4). Sem linha-raiz (o caixa que ainda não entrou numa loja), não.
pub fn loja_sem_gerente(conn: &Connection) -> Resultado<bool> {
    let Some(estado) = crate::troca::protocolo4::acao::estado_em_memoria(conn)? else { return Ok(false) };
    if !estado.contas.is_empty() {
        return Ok(false);
    }
    let usuarios: i64 = conn.query_row("SELECT COUNT(*) FROM usuario WHERE ativo = 1", [], |l| l.get(0))?;
    Ok(usuarios > 0)
}

/// 010 (T007, P5): o texto do aviso, se a loja chegou a um teto (80 contas ou 2.048 aprovações guardadas). Sem as
/// tabelas da Beta (banco de antes), nada.
pub fn limite_da_loja(conn: &Connection) -> Resultado<Option<&'static str>> {
    let contar = |sql: &str| -> Resultado<i64> {
        match conn.query_row(sql, [], |l| l.get(0)) {
            Ok(n) => Ok(n),
            Err(rusqlite::Error::SqliteFailure(_, Some(m))) if m.contains("no such table") => Ok(0),
            Err(e) => Err(e.into()),
        }
    };
    let contas = contar("SELECT COUNT(*) FROM conta_evento WHERE tipo = 'criacao'")?;
    let aprovacoes = contar("SELECT COUNT(*) FROM caixa_aprovacao")?;
    Ok(if contas >= crate::troca::protocolo4::contas::CONTAS_MAXIMAS as i64 {
        Some("A loja chegou ao limite de contas de gerente")
    } else if aprovacoes >= crate::troca::protocolo4::registro_plano::APROVACOES_MAXIMAS as i64 {
        Some("A loja chegou ao limite de computadores aprovados")
    } else {
        None
    })
}

fn aviso_de_compatibilidade(hoje: &str, c: &crate::sync::CaixaConhecido) -> Aviso {
    let dias = c.dias_sem_confirmar;
    let (curto, descricao, situacao) = match c.situacao.as_str() {
        "vencido" => (
            format!("{} desatualizado há {} dias", c.nome, dias.unwrap_or(0)),
            format!(
                "O {} está há {} dias sem confirmar compatibilidade. Novos rascunhos de ordens de serviço estão \
                 bloqueados até a confirmação ou a retirada formal do caixa.",
                c.nome,
                dias.unwrap_or(0)
            ),
            "Sem confirmação de compatibilidade (passou o prazo)".to_string(),
        ),
        "antigo" => (
            format!("{} com versão antiga", c.nome),
            format!(
                "O {} está com uma versão do Rustinho de antes da 0.9.15. Novos rascunhos de ordens de serviço \
                 estão bloqueados até ele ser atualizado ou retirado formalmente da loja.",
                c.nome
            ),
            "Versão antiga do Rustinho".to_string(),
        ),
        _ => (
            format!("{} sem versão conhecida", c.nome),
            format!(
                "O {} aparece nos dados da loja, mas nunca confirmou a versão com este caixa. Novos rascunhos de \
                 ordens de serviço estão bloqueados até a confirmação ou a retirada formal do caixa.",
                c.nome
            ),
            "Versão desconhecida".to_string(),
        ),
    };
    let ultima = if c.compativel_em.is_empty() {
        "nunca".to_string()
    } else {
        let quando = c.compativel_em_texto.clone();
        match dias {
            Some(d) => format!("{quando} (há {d} dias)"),
            None => quando,
        }
    };
    let mut a = Aviso::simples(
        &format!("compatibilidade.{}", c.dispositivo),
        hoje,
        "caixa desatualizado".into(),
        String::new(),
        String::new(),
        "configuracoes",
    )
    .categoria(ATENCAO)
    .secao("caixas")
    .pilula(frases::compatibilidade(&c.nome), [ver_versao(&c.dispositivo)]);
    a.titulo_longo = format!("Atenção: {curto}");
    a.resumo = format!("Atenção: {curto} — rascunhos de OS bloqueados.");
    a.descricao = descricao;
    a.detalhes = vec![
        Detalhe { rotulo: "Caixa".into(), valor: c.nome.clone() },
        Detalhe { rotulo: "Última confirmação".into(), valor: ultima },
        Detalhe { rotulo: "Situação".into(), valor: situacao },
        Detalhe { rotulo: "Impacto".into(), valor: "Bloqueio de novos rascunhos de ordens de serviço".into() },
        Detalhe {
            rotulo: "O que fazer".into(),
            valor: "Atualizar o Rustinho nesse caixa e deixar trocar dados, ou retirá-lo da loja.".into(),
        },
    ];
    a.acao = "Ver caixas".into();
    a
}

/// Vários caixas com o mesmo recado: a frase e o botão da pílula que junta todos. Um só não tem o que juntar.
fn juntos(quantos: usize, frase: impl Fn(i64) -> String) -> Option<Juntos> {
    let botao = Botao::configuracoes("Ver caixas", "caixas", "versao");
    (quantos > 1).then(|| Juntos { frase: frase(quantos as i64), botao })
}

/// 024 T003: o caixa, na vista "Versão dos caixas".
fn ver_versao(dispositivo: &str) -> Botao {
    Botao::configuracoes("Ver", "caixas", "versao").alvo(&format!("caixa:{dispositivo}"))
}

/// Um caixa da loja que já trocou dados com este e parou (T-07).
struct SemContato {
    dispositivo: String,
    nome: String,
    horas: i64,
    /// Última troca que deu certo, no horário daqui ("03/11/2026 10:32").
    ultima: String,
    visto: String,
    erro: String,
}

/// Os caixas (não retirados) cuja última troca que deu certo passou de
/// `horas`. O que nunca trocou dados não entra: ele aparece como "nunca"
/// em Configurações › Simultaneidade › Caixas e nos avisos da troca.
fn caixas_sem_contato(conn: &Connection, horas: i64) -> Resultado<Vec<SemContato>> {
    let mut c = conn.prepare(
        "SELECT dispositivo, nome, segundos / 3600,
                COALESCE(strftime('%d/%m/%Y %H:%M', sincronizado_em, 'localtime'), ''),
                COALESCE(strftime('%d/%m/%Y %H:%M', visto_em, 'localtime'), ''),
                erro
           FROM (SELECT *, CAST(strftime('%s', 'now') AS INTEGER) - CAST(strftime('%s', sincronizado_em) AS INTEGER)
                           AS segundos
                   FROM sync_par WHERE COALESCE(sincronizado_em, '') <> '')
          WHERE segundos >= ?1 * 3600
          ORDER BY nome, dispositivo",
    )?;
    let todos: Vec<SemContato> = c
        .query_map([horas], |l| {
            Ok(SemContato {
                dispositivo: l.get(0)?,
                nome: l.get(1)?,
                horas: l.get(2)?,
                ultima: l.get(3)?,
                visto: l.get(4)?,
                erro: l.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut lista = Vec::new();
    for s in todos {
        if !crate::sync::retirado(conn, &s.dispositivo)? {
            lista.push(s);
        }
    }
    Ok(lista)
}

/// A notificação de um caixa sem trocar dados (Atenção, T-07).
fn aviso_sem_contato(hoje: &str, c: &SemContato) -> Aviso {
    let nome = if c.nome.trim().is_empty() { "Um caixa da loja".to_string() } else { c.nome.clone() };
    let tempo = if c.horas < 48 { plural(c.horas, "hora", "horas") } else { plural(c.horas / 24, "dia", "dias") };
    let mut a = Aviso::simples(
        &format!("sem_contato.{}", c.dispositivo),
        hoje,
        "caixa sem contato".into(),
        format!("{nome} sem trocar dados há {tempo}"),
        String::new(),
        "configuracoes",
    )
    .categoria(ATENCAO)
    .secao("caixas")
    .pilula(frases::sem_contato(&nome, &tempo), [ver_versao(&c.dispositivo)]);
    a.titulo_longo = format!("Atenção: {nome} sem trocar dados há {tempo}");
    a.resumo = format!("Atenção: {nome} sem trocar dados há {tempo}.");
    a.descricao = format!(
        "{nome} não troca dados com este caixa desde {}. Enquanto isso, o que um vende, cadastra ou muda não \
         chega ao outro: estoque, preços e contas podem ficar diferentes entre os dois. Confira se ele está \
         ligado, com o Rustinho aberto e na mesma rede. Se ele não for mais usado, retire-o da loja em \
         Configurações › Simultaneidade › Caixas.",
        c.ultima
    );
    a.detalhes = vec![
        Detalhe { rotulo: "Caixa".into(), valor: nome },
        Detalhe { rotulo: "Última troca".into(), valor: format!("{} (há {tempo})", c.ultima) },
        Detalhe {
            rotulo: "Visto na rede".into(),
            valor: if c.visto.is_empty() { "não".into() } else { c.visto.clone() },
        },
    ];
    if !c.erro.trim().is_empty() {
        a.detalhes.push(Detalhe { rotulo: "Último aviso da troca".into(), valor: curto_em(&c.erro, 120) });
    }
    a.acao = "Ver caixas".into();
    a
}

/// Motivo curto para a faixa, como está. RC3-3: não escapa: a faixa de
/// atenção e a crítica mostram a descrição em texto puro, a informativa
/// escapa no QML (`Tema.escapar`, H10) e o leitor de tela lê o resumo; com o
/// escape aqui, um "&" aparecia como "&amp;".
fn curto(t: &str) -> String {
    curto_em(t, 90)
}

/// 010 (T024b, AJ-4): o texto em `n` caracteres no máximo, sem partir palavra. Até `n`, fica como está; maior, corta no
/// último espaço que cabe, tira a pontuação e os espaços do fim e põe "…". Uma palavra sozinha maior que o limite é
/// cortada em `n - 1` caracteres, com "…".
fn curto_em(t: &str, n: usize) -> String {
    if t.chars().count() <= n {
        return t.to_string();
    }
    let cabe: Vec<char> = t.chars().take(n).collect();
    let corpo: String = match cabe.iter().rposition(|c| *c == ' ') {
        Some(p) => cabe[..p].iter().collect(),
        None => String::new(),
    };
    let corpo =
        corpo.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '.' | '-' | '–' | '—'));
    let mut r = if corpo.is_empty() { cabe[..n.saturating_sub(1)].iter().collect() } else { corpo.to_string() };
    r.push('…');
    r
}

/// A3: o aviso do modo seguro (banco com defeito), crítico, com o que fazer.
fn do_modo_seguro(hoje: &str) -> Aviso {
    let mut a = Aviso::simples(
        "banco_defeito",
        hoje,
        "Modo seguro. Há um problema nos dados deste caixa".into(),
        "nada é gravado neste caixa".into(),
        "restaure um backup bom ou chame o suporte".into(),
        "configuracoes",
    )
    .categoria(CRITICA)
    .secao("backup")
    .pilula(
        "O banco de dados deste caixa tem um problema. O Rustinho bloqueou a gravação. Restaure um backup bom ou chame \
         o suporte."
            .into(),
        [Botao::configuracoes("Restaurar um backup", "backup", "restaurar")],
    );
    a.descricao = String::from(
        "Ao abrir, o Rustinho encontrou um problema nos dados deste caixa. No modo seguro, só é possível \
         consultar. Por segurança, nada é gravado e a troca de dados está parada. Pare de usar este caixa. \
         Guarde os backups anteriores. Uma cópia feita agora pode estar incompleta e só serve para o suporte. \
         Restaure um backup de antes do problema em Configurações › Simultaneidade › Backup. Depois feche e abra \
         o Rustinho. Se tiver dúvida, chame o suporte.",
    );
    a
}

/// RVI-03: no modo seguro, um banco de versão anterior (que não foi
/// atualizado, porque tem defeito) pode não ter tudo o que os outros avisos
/// leem. Se eles não puderem ser montados, o Início mostra pelo menos o aviso
/// do modo seguro.
pub fn so_do_modo_seguro(conn: &Connection, _defeito: &str) -> Vec<Aviso> {
    let hoje = fiscal::hoje(conn).unwrap_or_else(|_| crate::tempo::agora().chars().take(10).collect());
    vec![do_modo_seguro(&hoje)]
}

// ------------------------------------------------------------- comandos das telas

pub(crate) use comandos::Conferencia;
pub use comandos::COMANDOS;

/// Os comandos das notificações do Início (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde_json::{json, Value};

    use super::{da_loja, dispensa, filtrar, Aviso};
    use crate::despacho::{ler, Classe, Comando, Pedido};
    use crate::erro::{Erro, Resultado};

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "avisos_do_dia", classe: Classe::Leitura, funcao: avisos_do_dia },
        Comando { nome: "aviso_relogio_observado", classe: Classe::Caixa, funcao: aviso_relogio_observado },
        Comando { nome: "aviso_minimizar", classe: Classe::Caixa, funcao: aviso_minimizar },
        Comando { nome: "aviso_esconder", classe: Classe::Caixa, funcao: aviso_esconder },
        // QT-1b: a 2ª ação de um aviso ("Conferi"), que o resolve para quem conferiu.
        Comando { nome: "aviso_resolver", classe: Classe::Caixa, funcao: aviso_resolver },
        // 024 T004: no modo seguro não grava e não dá erro (por isso fica fora de `GRAVAM_TAMBEM`).
        Comando { nome: "aviso_dispensar", classe: Classe::Caixa, funcao: aviso_dispensar },
    ];

    /// A lista de avisos. Com `comDispensados` (024 T004), `{avisos, dispensados}`: ao lado da lista, os assuntos da tela
    /// (`tela.<assunto>`) que esta pessoa dispensou e ainda estão no prazo. As telas de hoje pedem sem isso.
    fn acesso(p: &mut Pedido) -> Resultado<Value> {
        Ok(json!({"pessoa":p.usuario_id,"gerente":p.gerente,
                  "financeiro":p.pode_sem_senha("financeiro")?,
                  "simultaneidade":p.pode_sem_senha("simultaneidade")?}))
    }

    fn avisos_do_dia(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        if dados["somenteAcesso"] == true {
            return acesso(p);
        }
        let inicio = dados["paraInicio"] == true;
        let antes = inicio.then(|| acesso(p)).transpose()?;
        let avisos = avisos_de(p)?;
        if dados["comDispensados"] != true {
            return Ok(json!(avisos));
        }
        let dispensados = dispensa::da_tela(p.conn, p.disp, p.usuario_id);
        let mut resposta = json!({ "avisos": avisos, "dispensados": sem_a_tabela(p, dispensados)? });
        if let Some(antes) = antes {
            if acesso(p)? != antes {
                return Err(Erro::validacao("A lista de avisos mudou."));
            }
            resposta["acesso"] = antes;
        }
        Ok(resposta)
    }

    /// No modo seguro o arquivo pode ser de uma estrutura sem a tabela das dispensas, ou estar com defeito bem nela: conta
    /// como nada dispensado.
    fn sem_a_tabela<T: Default>(p: &Pedido, r: Resultado<T>) -> Resultado<T> {
        match r {
            Err(e) if p.modo_seguro => {
                crate::registro::anotar(&format!("avisos dispensados, no modo seguro: {e}"));
                Ok(T::default())
            }
            r => r,
        }
    }

    /// Guarda a ocorrência antes de exibir o aviso. A data e a hora vêm do
    /// relógio local. Este comando nunca libera a pausa.
    fn aviso_relogio_observado(p: &mut Pedido, _: Value) -> Resultado<Value> {
        if !p.gerente || p.modo_seguro {
            return Err(Erro::validacao("Só um gerente pode conferir a data e a hora."));
        }
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        super::sem_uso::relogio::proteger_recuo(&tx)?;
        tx.commit()?;
        Ok(json!(true))
    }

    /// Ao ler a lista não gravamos. Se o gerente agir antes da próxima
    /// conferência periódica, registrar o recuo antes de tratar o botão.
    /// A ocorrência permanece mesmo se a ação for recusada. Confirmá-la
    /// ainda exige a conferência do alvo e a transação própria.
    fn ler_acao(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Value = ler(dados)?;
        if p.gerente && !p.modo_seguro && d["id"] == "relogio_contas" {
            aviso_relogio_observado(p, Value::Null)?;
        }
        Ok(d)
    }

    fn aviso_dispensar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d = ler_acao(p, dados)?;
        if p.modo_seguro {
            return Ok(json!({ "dispensado": false }));
        }
        // Avisos locais da interface não têm equivalente na lista do núcleo.
        let atuais = if d["id"].as_str().is_some_and(|id| id.starts_with("tela.")) { vec![] } else { avisos_de(p)? };
        gravar_dispensa(p, &d, &atuais)
    }

    fn gravar_dispensa(p: &mut Pedido, d: &Value, atuais: &[Aviso]) -> Resultado<Value> {
        let (id, marca) = (d["id"].as_str().unwrap_or_default(), d["marca"].as_str());
        let tx = p.conn.transaction()?;
        let dispensado = dispensa::dispensar(&tx, p.disp, p.usuario_id, atuais, id, marca)?;
        tx.commit()?;
        Ok(json!({ "dispensado": dispensado }))
    }

    // Enquanto a pessoa digita, o leitor confere a lista inteira. Só a
    // ocorrência conferida pode ser dispensada, uma vez e na mesma sessão.
    // A janela não fornece o grau, a classe nem a identidade do funcionário.
    struct Lote {
        chave: String,
        pessoa: String,
        gerente: bool,
        instante: std::time::Instant,
        avisos: Vec<Aviso>,
    }

    #[derive(Clone, Default)]
    pub(crate) struct Conferencia(std::sync::Arc<std::sync::Mutex<Option<Lote>>>);

    impl Conferencia {
        pub(crate) fn preparar(&self, p: &mut Pedido) -> Resultado<Value> {
            let avisos = avisos_de(p)?;
            let chave = crate::tempo::novo_id();
            *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(Lote {
                chave: chave.clone(),
                pessoa: p.usuario_id.to_owned(),
                gerente: p.gerente,
                instante: std::time::Instant::now(),
                avisos,
            });
            Ok(json!({"conferencia": chave}))
        }

        pub(crate) fn dispensar(&self, p: &mut Pedido, dados: Value) -> Resultado<Value> {
            let d = ler_acao(p, dados)?;
            let nao = || Ok(json!({"dispensado":false}));
            if p.modo_seguro {
                return nao();
            }
            let mut guarda = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let Some(lote) = guarda.as_mut() else { return nao() };
            if lote.chave != d["conferencia"]
                || lote.pessoa != p.usuario_id
                || lote.gerente != p.gerente
                || lote.instante.elapsed() > std::time::Duration::from_secs(5)
            {
                return nao();
            }
            let Some(i) = lote.avisos.iter().position(|a| d["id"] == a.id && d["marca"] == a.marca) else {
                return nao();
            };
            let aviso = lote.avisos.swap_remove(i);
            drop(guarda);
            gravar_dispensa(p, &d, &[aviso])
        }
    }

    fn aviso_minimizar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d = ler_acao(p, dados)?;
        let atuais = avisos_de(p)?;
        let tx = p.conn.transaction()?;
        crate::avisos::minimizar_por(
            &tx,
            &atuais,
            d["id"].as_str().unwrap_or_default(),
            d["minimizado"].as_bool().unwrap_or(true),
            Some(p.usuario_id),
        )?;
        tx.commit()?;
        Ok(json!(true))
    }

    fn aviso_resolver(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d = ler_acao(p, dados)?;
        match d["id"].as_str().unwrap_or_default() {
            id if id.starts_with(crate::avisos::FECHAMENTO_INESPERADO)
                || id.starts_with(crate::avisos::QUEDA_SEM_PENDENCIA) =>
            {
                let tx = p.conn.transaction()?;
                let atual = crate::operacoes::abertura_atual(&tx)?;
                crate::operacoes::fechamento_visto(&tx, p.usuario_id, atual)?;
                tx.commit()?;
                Ok(json!(true))
            }
            "troca_parada" | "troca_tentando" => {
                if let Ok(banco) =
                    p.conn.query_row("SELECT file FROM pragma_database_list WHERE name = 'main'", [], |l| {
                        l.get::<_, String>(0)
                    })
                {
                    if !banco.is_empty() {
                        crate::supervisao::reiniciar(std::path::Path::new(&banco));
                    }
                }
                Ok(json!(true))
            }
            // 016 (D24, T4-3): "Ver a lista" (as duas) e "Entendi" (a de peças novas): o lote fica visto neste
            // computador. O alvo diz qual lote; sem ele, o que a notificação mostra agora.
            id @ ("xml_certezas" | "xml_lote_feito") => {
                let tipo = if id == "xml_certezas" { "certezas" } else { "novas" };
                let lote = match d["alvo"].as_str().and_then(|a| a.strip_prefix("lote:")) {
                    Some(l) if !l.is_empty() => Some(l.to_string()),
                    _ => crate::compras::lote::lote_do_aviso(p.conn, tipo)?.map(|l| l.lote_id),
                };
                if let Some(l) = lote {
                    crate::compras::lote::marcar_visto(p.conn, &l)?;
                }
                Ok(json!(true))
            }
            "relogio_contas" => {
                if !p.gerente || p.modo_seguro {
                    return Err(crate::erro::Erro::validacao("Só um gerente pode confirmar a data e a hora."));
                }
                let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                crate::servico::contas_paradas::confirmar_relogio(
                    &tx,
                    p.disp,
                    p.usuario_id,
                    d["alvo"].as_str().unwrap_or_default(),
                )?;
                tx.commit()?;
                Ok(json!(true))
            }
            // 0.9.20: "Manter a conta". O aviso é só do gerente, e o botão também.
            id if id.starts_with("conta_parada.") => {
                use crate::servico::contas_paradas;
                if !p.gerente {
                    return Err(crate::erro::Erro::validacao(contas_paradas::TEXTO_SO_GERENTE_MANTEM));
                }
                let conta = id.trim_start_matches("conta_parada.");
                let tx = p.conn.transaction()?;
                contas_paradas::manter(&tx, p.disp, p.usuario_id, conta)?;
                tx.commit()?;
                Ok(json!(true))
            }
            _ => Err(crate::erro::Erro::validacao("Esta notificação não tem o que conferir.")),
        }
    }

    fn aviso_esconder(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d = ler_acao(p, dados)?;
        let id = d["id"].as_str().unwrap_or_default();
        // A categoria da notificação que esta pessoa está vendo decide.
        let atuais = avisos_de(p)?;
        // T-04 da 2ª re-revisão do QT-1: a linha do S2 arrastada para o lado vale como o "Entendi" desta pessoa
        // (a marca de "escondida" do computador não era lida por quem monta a linha, e ela voltava na entrada
        // seguinte). Ela só aparece quando as quedas não deixaram nada a conferir, então nada que peça atenção some.
        if id.starts_with(crate::avisos::QUEDA_SEM_PENDENCIA) {
            if !atuais.iter().any(|a| a.id == id) {
                return Err(crate::erro::Erro::validacao("Esta notificação já não está aparecendo."));
            }
            let tx = p.conn.transaction()?;
            let atual = crate::operacoes::abertura_atual(&tx)?;
            crate::operacoes::fechamento_visto(&tx, p.usuario_id, atual)?;
            tx.commit()?;
            return Ok(json!(true));
        }
        let tx = p.conn.transaction()?;
        crate::avisos::esconder(&tx, p.disp, p.usuario_id, &atuais, id, d["marca"].as_str())?;
        tx.commit()?;
        Ok(json!(true))
    }

    /// As notificações do Início para quem está conectado (as mesmas que a
    /// tela mostra e que `aviso_esconder` confere). Todas passam pelo filtro;
    /// um aviso novo entra em `todos_de`.
    fn avisos_de(p: &mut Pedido) -> Resultado<Vec<Aviso>> {
        let todos = todos_de(p)?;
        let dispensas = sem_a_tabela(p, dispensa::desta_pessoa(p.conn, p.disp, p.usuario_id))?;
        let mut avisos = match filtrar(p.conn, Some(p.usuario_id), &dispensas, todos) {
            // Uma marca que não se lê não cala o aviso do defeito.
            Err(e) if p.modo_seguro => filtrar(p.conn, Some(p.usuario_id), &dispensas, so_o_do_modo_seguro(p, &e))?,
            r => r?,
        };
        crate::avisos::uma_aberta(&mut avisos);
        Ok(avisos)
    }

    fn so_o_do_modo_seguro(p: &Pedido, e: &Erro) -> Vec<Aviso> {
        crate::registro::anotar(&format!("avisos no modo seguro: {e}"));
        crate::avisos::so_do_modo_seguro(p.conn, p.defeito.unwrap_or_default())
    }

    /// Tudo o que há para dizer a quem está conectado, antes do filtro.
    fn todos_de(p: &mut Pedido) -> Resultado<Vec<Aviso>> {
        // A autorização para consultar a equipe vale só dentro do Financeiro.
        let apenas = (!p.gerente).then_some(p.usuario_id);
        let mut avisos = match da_loja(p.conn, apenas) {
            // RVI-03: banco antigo em modo seguro (estrutura sem atualizar):
            // pelo menos o aviso do modo seguro.
            Err(e) if p.modo_seguro => so_o_do_modo_seguro(p, &e),
            r => r?,
        };
        // D-03: os avisos de contas a pagar e cheques têm valores do
        // financeiro: só para quem pode ver o financeiro.
        if !p.pode_sem_senha("financeiro")? {
            avisos.retain(|a| a.funcao != "financeiro");
        }
        // 016 (R1.12, D7, P-23): as diferenças entre caixas são do gerente: só quem tem "simultaneidade" as vê.
        if !p.pode_sem_senha("simultaneidade")? {
            avisos.retain(|a| a.id != "conflitos");
        }
        if let Some(a) = crate::avisos::da_senha(p.conn, p.usuario_id)? {
            avisos.push(a);
        }
        // 024 T005: o que só o gerente resolve. No modo seguro nada disso dá para resolver.
        if p.gerente && !p.modo_seguro {
            avisos.extend(crate::avisos::dos_usuarios_desativados(p.conn, p.disp, p.usuario_id)?);
            avisos.extend(crate::avisos::caixas_que_entraram(p.conn, p.disp, p.usuario_id)?);
            avisos.extend(crate::avisos::das_contas_paradas(p.conn, &mut p.recuo_observado)?);
        }
        // 024 T006: no modo seguro não se importa nada.
        if !p.modo_seguro {
            avisos.extend(crate::avisos::do_que_espera_em_compras(p.conn, p.disp, p.usuario_id)?);
        }
        // QT-1b: o fechamento inesperado vem primeiro (é o que conferir antes de refazer qualquer coisa).
        if !p.modo_seguro {
            if let Some(a) = crate::avisos::do_fechamento(p.conn, p.usuario_id, p.gerente)? {
                avisos.insert(0, a);
            } else if let Some(a) = crate::avisos::da_queda_sem_pendencia(p.conn, p.usuario_id)? {
                // S2: só informa; fica depois das outras (não toma o lugar de uma de atenção).
                if !crate::avisos::queda_oferece_continuar(p.conn, p.disp, p.usuario_id, &a.id)? {
                    avisos.push(a);
                }
            }
        }
        Ok(avisos)
    }
}

/// Minimiza ou expande neste computador uma das notificações que estão
/// aparecendo (`atuais`). É só apresentação. A crítica não se minimiza. As
/// outras não críticas ficam gravadas como minimizadas: abrir uma fecha a
/// outra, e uma marca antiga de "aberta" não reabre nada depois. Quem chama
/// passa uma transação, para gravar tudo ou nada.
#[cfg(test)]
pub fn minimizar(conn: &Connection, atuais: &[Aviso], id: &str, minimizado: bool) -> Resultado<()> {
    minimizar_por(conn, atuais, id, minimizado, None)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::receber::{self, LancamentoEntrada};
    use crate::{pessoas, usuarios};

    /// 010 (T024b, A9; AJ-4): o motivo curto da faixa não parte palavra: corta no último espaço, põe "…" e fica em 90
    /// caracteres no máximo. Até 90, fica como está. Uma palavra sozinha maior que o limite é cortada, com "…".
    #[test]
    fn t024b_a9_curto_nao_parte_palavra() {
        let t = vec!["abcdefghij"; 11].join(" ");
        assert_eq!(t.chars().count(), 120);
        let c = curto(&t);
        assert!(c.chars().count() <= 90, "{} caracteres: {c}", c.chars().count());
        assert!(c.ends_with('…'), "sem o \"…\": {c}");
        let corpo = c.trim_end_matches('…');
        assert!(!corpo.ends_with(' ') && !corpo.is_empty(), "{c}");
        assert!(t.starts_with(corpo), "{c}");
        assert_eq!(t.chars().nth(corpo.chars().count()), Some(' '), "partiu uma palavra: {c}");
        for n in [10, 89, 90] {
            let t: String = "uma frase curta qualquer ".chars().cycle().take(n).collect();
            assert_eq!(curto(&t), t, "com {n} caracteres o texto fica como está");
        }
        let longa = "a".repeat(120);
        let c = curto(&longa);
        assert!(c.chars().count() <= 90 && c.ends_with('…') && c.starts_with("aaaa"), "{c}");
        let t91: String = "uma frase curta qualquer ".chars().cycle().take(91).collect();
        assert!(curto(&t91).ends_with('…'), "com 91 caracteres o texto é cortado");
    }

    /// T023 (parecer 113, B-8): o "Último aviso da troca" do caixa sem contato fica em 120 caracteres: até 120, como
    /// está; acima, cortado sem partir palavra.
    #[test]
    fn t023_o_ultimo_aviso_da_troca_fica_em_120() {
        let aviso = |erro: &str| {
            let c = SemContato {
                dispositivo: "d".into(),
                nome: "Caixa 2".into(),
                horas: 30,
                ultima: "03/11/2026 10:32".into(),
                visto: String::new(),
                erro: erro.into(),
            };
            let a = aviso_sem_contato("2026-11-04", &c);
            a.detalhes.iter().find(|d| d.rotulo == "Último aviso da troca").expect("o detalhe do erro").valor.clone()
        };
        for n in [91, 120] {
            let t: String = "a troca não respondeu ".chars().cycle().take(n).collect();
            assert_eq!(aviso(&t), t, "com {n} caracteres o aviso fica como está");
        }
        let t: String = "a troca não respondeu ".chars().cycle().take(121).collect();
        let v = aviso(&t);
        assert!(v.chars().count() <= 120 && v.ends_with('…'), "{} caracteres: {v}", v.chars().count());
        assert!(t.starts_with(v.trim_end_matches('…')), "{v}");
    }

    #[test]
    fn avisa_o_que_vence_hoje_e_o_vencido() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let d = &b.dispositivo;
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        assert!(do_dia(c).unwrap().is_empty(), "sem nada, sem faixa");

        let mut cli = pessoas::ficha_nova(c, "cliente").unwrap();
        cli.nome = "Oficina do Zé".into();
        let ze = pessoas::salvar(c, d, &u, &cli).unwrap();
        let hoje = fiscal::hoje(c).unwrap();
        let (a, m, dd) = (&hoje[0..4], &hoje[5..7], &hoje[8..10]);
        receber::lancar(
            c,
            d,
            &u,
            &LancamentoEntrada {
                cliente_id: ze.clone(),
                descricao: "Caderno".into(),
                valor: "341,89".into(),
                parcelas: 1,
                primeiro_vencimento: format!("{dd}/{m}/{a}"),
            },
        )
        .unwrap();
        let v = do_dia(c).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].titulo, "Hoje");
        assert_eq!(v[0].texto, "1 parcela a receber · R$ 341,89");
        assert_eq!(v[0].atraso, "");

        c.execute("UPDATE conta_receber SET vencimento = date(vencimento, '-3 days')", []).unwrap();
        let v = do_dia(c).unwrap();
        assert_eq!(v[0].titulo, "A receber");
        assert_eq!(v[0].atraso, "vencido R$ 341,89 de 1 cliente");

        esconder(c, d, &u, &do_dia(c).unwrap(), "receber", None).unwrap();
        assert!(do_dia(c).unwrap().is_empty(), "escondido hoje");
        config::gravar(c, "aviso_escondido.receber", "2026-01-01").unwrap();
        assert_eq!(do_dia(c).unwrap().len(), 1, "volta no outro dia");
    }

    /// Uma loja com uma notificação de cada categoria: informativa (parcela
    /// vencida), atenção (backup atrasado) e crítica (outra loja recusada).
    fn loja_com_as_tres(b: &Banco) {
        let c = &b.conn;
        let d = &b.dispositivo;
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        let mut cli = pessoas::ficha_nova(c, "cliente").unwrap();
        cli.nome = "Oficina do Zé".into();
        let ze = pessoas::salvar(c, d, &u, &cli).unwrap();
        receber::lancar(
            c,
            d,
            &u,
            &LancamentoEntrada {
                cliente_id: ze,
                descricao: "Caderno".into(),
                valor: "50".into(),
                parcelas: 1,
                primeiro_vencimento: String::new(),
            },
        )
        .unwrap();
        c.execute("UPDATE conta_receber SET vencimento = date('now', '-3 days')", []).unwrap();
        config::gravar(c, "backup_desde", &crate::tempo::dias_atras(3)).unwrap();
        config::gravar(
            c,
            crate::loja::OUTRA_LOJA,
            &serde_json::json!({ "nome": "Caixa da outra loja", "endereco": "192.168.0.9", "quando": crate::tempo::agora() })
                .to_string(),
        )
        .unwrap();
    }

    fn categoria_de<'a>(lista: &'a [Aviso], id: &str) -> Option<&'a str> {
        lista.iter().find(|a| a.id == id).map(|a| a.categoria.as_str())
    }

    #[test]
    fn ser01_modo_seguro_preserva_orientacao_sem_expor_o_detalhe_tecnico() {
        let b = Banco::em_memoria().unwrap();
        let detalhe = "internal database error";
        let lista = so_do_modo_seguro(&b.conn, detalhe);
        let aviso = &lista[0];
        assert_eq!(aviso.id, "banco_defeito");
        assert_eq!(aviso.categoria, CRITICA);
        assert_eq!(aviso.secao, "backup");
        assert!(!serde_json::to_string(aviso).unwrap().contains(detalhe));
        assert!(aviso.descricao.contains("nada é gravado"));
        assert!(aviso.descricao.contains("Restaure um backup"));
    }

    /// N-01: só a informativa pode ser escondida, e quem decide é a
    /// categoria. Atenção e crítica recusam e continuam na lista.
    #[test]
    fn n01_esconder_segue_a_categoria() {
        let b = Banco::em_memoria().unwrap();
        loja_com_as_tres(&b);
        let c = &b.conn;
        let antes = do_dia(c).unwrap();
        assert_eq!(categoria_de(&antes, "receber"), Some(INFORMATIVA), "{antes:?}");
        assert_eq!(categoria_de(&antes, "backup"), Some(ATENCAO));
        assert_eq!(categoria_de(&antes, "outra_loja"), Some(CRITICA));
        for a in &antes {
            let r = esconder(c, &b.dispositivo, "ana", &antes, &a.id, None);
            assert_eq!(r.is_ok(), a.categoria == INFORMATIVA, "{} ({}): {r:?}", a.id, a.categoria);
        }
        let depois = do_dia(c).unwrap();
        assert_eq!(categoria_de(&depois, "receber"), None, "a informativa saiu até a meia-noite");
        assert_eq!(categoria_de(&depois, "backup"), Some(ATENCAO), "atenção continua");
        assert_eq!(categoria_de(&depois, "outra_loja"), Some(CRITICA), "crítica continua");
    }

    /// N-02: nada esconde uma atenção ou uma crítica, nem uma marca de
    /// "escondida" que esteja no banco (de outra versão, de um backup
    /// restaurado): a regra é a categoria, num lugar só.
    #[test]
    fn n02_marca_de_escondida_nao_some_com_atencao_nem_critica() {
        let b = Banco::em_memoria().unwrap();
        loja_com_as_tres(&b);
        let c = &b.conn;
        let hoje = fiscal::hoje(c).unwrap();
        for id in ["backup", "outra_loja", "troca_voltou"] {
            config::gravar(c, &format!("aviso_escondido.{id}"), &hoje).unwrap();
        }
        let v = do_dia(c).unwrap();
        assert_eq!(categoria_de(&v, "backup"), Some(ATENCAO), "{v:?}");
        assert_eq!(categoria_de(&v, "outra_loja"), Some(CRITICA), "{v:?}");
    }

    /// N-03: a informativa escondida volta no outro dia (meia-noite) só se a
    /// condição ainda existir.
    #[test]
    fn n03_escondida_volta_no_outro_dia_so_se_ainda_vale() {
        let b = Banco::em_memoria().unwrap();
        loja_com_as_tres(&b);
        let c = &b.conn;
        esconder(c, &b.dispositivo, "ana", &do_dia(c).unwrap(), "receber", None).unwrap();
        assert_eq!(categoria_de(&do_dia(c).unwrap(), "receber"), None, "hoje, escondida");
        // Ontem pelo relógio da loja (a mesma data de `fiscal::hoje`), não em
        // UTC: das 21h à meia-noite de Brasília, o "ontem" UTC já é hoje.
        let ontem: String = c.query_row("SELECT date('now', 'localtime', '-1 day')", [], |l| l.get(0)).unwrap();
        config::gravar(c, "aviso_escondido.receber", &ontem).unwrap();
        assert_eq!(categoria_de(&do_dia(c).unwrap(), "receber"), Some(INFORMATIVA), "outro dia: volta");
        // Resolvida (a parcela foi cancelada): não volta mais.
        c.execute("UPDATE conta_receber SET cancelado_em = datetime('now')", []).unwrap();
        config::gravar(c, "aviso_escondido.receber", &ontem).unwrap();
        assert_eq!(categoria_de(&do_dia(c).unwrap(), "receber"), None, "sem a condição, não volta");
    }

    /// N-04: minimizar é só apresentação: a notificação continua, nada de
    /// fora das marcas deste computador muda e esconder não acontece.
    /// Informativa e atenção começam minimizadas (o quadrado); a crítica não
    /// se minimiza — nem pelo comando, nem por uma marca antiga no banco.
    #[test]
    fn n04_minimizar_e_so_apresentacao() {
        let b = Banco::em_memoria().unwrap();
        loja_com_as_tres(&b);
        let c = &b.conn;
        let contas: i64 =
            c.query_row("SELECT COUNT(*) FROM conta_receber WHERE cancelado_em IS NULL", [], |l| l.get(0)).unwrap();
        let minimizada = |id: &str| do_dia(c).unwrap().iter().find(|a| a.id == id).map(|a| a.minimizado);
        assert_eq!(minimizada("receber"), Some(true), "informativa começa minimizada");
        assert_eq!(minimizada("backup"), Some(true), "atenção começa minimizada");
        assert_eq!(minimizada("outra_loja"), Some(false), "crítica sempre expandida");
        for id in ["receber", "backup"] {
            minimizar(c, &do_dia(c).unwrap(), id, false).unwrap();
            assert_eq!(minimizada(id), Some(false), "{id} expandida");
            minimizar(c, &do_dia(c).unwrap(), id, true).unwrap();
            assert_eq!(minimizada(id), Some(true), "{id} minimizada de novo");
        }
        assert!(minimizar(c, &do_dia(c).unwrap(), "outra_loja", true).is_err(), "crítica não minimiza");
        config::gravar(c, "aviso_minimizado.outra_loja", "1").unwrap();
        assert_eq!(minimizada("outra_loja"), Some(false), "marca antiga não minimiza a crítica");
        let depois: i64 =
            c.query_row("SELECT COUNT(*) FROM conta_receber WHERE cancelado_em IS NULL", [], |l| l.get(0)).unwrap();
        assert_eq!(contas, depois, "minimizar não mexe na condição");
        let marcas: i64 =
            c.query_row("SELECT COUNT(*) FROM config WHERE chave LIKE 'aviso_escondido.%'", [], |l| l.get(0)).unwrap();
        assert_eq!(marcas, 0, "minimizar não esconde");
    }

    /// N-05: uma notificação por condição (o id é da condição: atualizar muda
    /// a mesma, não cria outra).
    #[test]
    fn n05_uma_notificacao_por_condicao() {
        let b = Banco::em_memoria().unwrap();
        loja_com_as_tres(&b);
        let c = &b.conn;
        let ids = |v: &[Aviso]| v.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        let primeira = ids(&do_dia(c).unwrap());
        let mut unicos = primeira.clone();
        unicos.sort();
        unicos.dedup();
        assert_eq!(primeira.len(), unicos.len(), "{primeira:?}");
        // A condição piora (mais uma parcela vencida): a mesma notificação muda.
        c.execute(
            "INSERT INTO conta_receber (id, cliente_id, descricao, valor, vencimento, parcela, parcelas, dispositivo, criado_em)
             SELECT 'outra', cliente_id, descricao, valor, vencimento, 1, 1, dispositivo, criado_em FROM conta_receber LIMIT 1",
            [],
        )
        .unwrap();
        let segunda = do_dia(c).unwrap();
        assert_eq!(ids(&segunda), primeira, "mesmas notificações");
        assert!(segunda.iter().find(|a| a.id == "receber").unwrap().atraso.contains("R$ 100,00"));
    }

    #[test]
    fn avisa_backup() {
        // B1 da R4 da 008: estes testes leem o Drive (o interruptor global dos testes): a mesma trava dos testes do
        // backup, para um teste do DRV-BETA nunca desligar o Drive no meio deles.
        let _trava = crate::backup::testes::um_por_vez();
        let b = Banco::em_memoria().unwrap();
        assert!(!do_dia(&b.conn).unwrap().iter().any(|a| a.id == "backup"));
        config::gravar(&b.conn, "backup_desde", &crate::tempo::dias_atras(3)).unwrap();
        let a = do_dia(&b.conn).unwrap();
        assert!(a.iter().any(|a| a.id == "backup" && a.texto.contains("nenhum")));
        config::gravar(&b.conn, "backup_ultimo", &crate::tempo::agora()).unwrap();
        assert!(!do_dia(&b.conn).unwrap().iter().any(|a| a.id == "backup"));
        config::gravar(&b.conn, "backup_erro", "Não deu para gravar na pasta <x>").unwrap();
        let a = do_dia(&b.conn).unwrap();
        // RC3-3: o motivo vem como está (a faixa é texto puro).
        assert!(a.iter().any(|a| a.id == "backup" && a.atraso.contains("<x>")));
        config::gravar(&b.conn, "backup_nuvem", "1").unwrap();
        config::gravar(&b.conn, "backup_nuvem_desde", &crate::tempo::dias_atras(2)).unwrap();
        assert!(do_dia(&b.conn).unwrap().iter().any(|a| a.id == "backup_nuvem"));
    }

    /// RC3-3 (revisão cruzada 3; H10, extensão): o motivo do erro do backup
    /// e o da nuvem chegam à faixa sem entidades HTML. A faixa de atenção (e a
    /// crítica) mostra a `descricao` em texto puro (`Notificacao.qml`, desde a
    /// 0.9.17), e a informativa escapa no QML (`Tema.escapar`); o leitor de
    /// tela lê o `resumo`. Um caminho com "&" ou "<" aparecia como "&amp;" e
    /// "&lt;". Era a sonda `sonda_rev3_erro_do_backup_…` da revisão.
    #[test]
    fn rc3_3_erro_do_backup_chega_sem_entidades() {
        // B1 da R4 da 008: estes testes leem o Drive (o interruptor global dos testes): a mesma trava dos testes do
        // backup, para um teste do DRV-BETA nunca desligar o Drive no meio deles.
        let _trava = crate::backup::testes::um_por_vez();
        let b = Banco::em_memoria().unwrap();
        let erro = "Não deu para gravar na pasta /home/ze/Peças & Cia <loja>";
        config::gravar(&b.conn, "backup_erro", erro).unwrap();
        config::gravar(&b.conn, "backup_nuvem", "1").unwrap();
        config::gravar(&b.conn, "backup_nuvem_desde", &crate::tempo::dias_atras(9)).unwrap();
        config::gravar(&b.conn, "backup_nuvem_erro", "rclone: pasta \"Loja & Cia\" <sem acesso>").unwrap();
        let lista = do_dia(&b.conn).unwrap();
        let a = lista.iter().find(|a| a.id == "backup").expect("o aviso do backup");
        assert_eq!(a.categoria, ATENCAO);
        assert_eq!(a.atraso, erro);
        assert_eq!(a.descricao, format!("O último backup não deu certo · {erro}"));
        assert!(a.resumo.ends_with(erro), "o resumo (o leitor de tela) com entidades: {:?}", a.resumo);
        let n = lista.iter().find(|a| a.id == "backup_nuvem").expect("o aviso da nuvem");
        assert_eq!(n.atraso, "rclone: pasta \"Loja & Cia\" <sem acesso>");
        for x in [a, n] {
            for t in [&x.atraso, &x.descricao, &x.resumo] {
                assert!(!t.contains("&amp;") && !t.contains("&lt;") && !t.contains("&gt;"), "com entidades: {t:?}");
            }
        }
    }

    /// NOTIF-01 (0.9.18): o texto do botão diz o que ele faz. Os avisos de
    /// diferenças entre caixas e de códigos abrem Assistente de XML ›
    /// Duplicatas: o botão é "Ver duplicatas" (antes: "Resolver no Gerente").
    /// Nenhum botão fala em "Gerente" sem levar à parte do gerente.
    #[test]
    fn notif01_botao_diz_para_onde_leva() {
        let b = Banco::em_memoria().unwrap();
        for id in ["conflitos", "codigos", "codigos_bloqueio"] {
            let a = Aviso::simples(id, "2026-11-05", "Teste".into(), "texto".into(), String::new(), "configuracoes")
                .secao("duplicatas");
            let a = completar(&b.conn, None, a).unwrap();
            assert_eq!((a.secao.as_str(), a.acao.as_str()), ("duplicatas", "Ver duplicatas"), "{id}");
        }
        for id in [
            "receber",
            "pagar",
            "cheques",
            "encomendas",
            "oficina",
            "backup",
            "backup_nuvem",
            "referencias",
            "outra_loja",
            "senha.ana",
            "qualquer",
        ] {
            let a = Aviso::simples(id, "2026-11-05", "Teste".into(), "texto".into(), String::new(), "configuracoes");
            let a = completar(&b.conn, None, a).unwrap();
            assert!(!a.acao.to_lowercase().contains("gerente") || a.secao == "gerente", "{id}: {}", a.acao);
        }
    }

    /// BUG-20261129-CHVB (T006b, P6): numa loja da Beta, a chave das cópias é a da linha-raiz, assinada pela chave da
    /// loja (um caixa não a troca pela troca de dados). Depois do primeiro backup, o Início não pede para um gerente
    /// "confirmar a chave" nem diz que os backups saem sem tranca. Antes, o aviso da chave não confirmada aparecia em
    /// toda loja da Beta, e as cópias antigas nunca eram apagadas.
    #[test]
    fn beta_backup_feito_nao_pede_a_chave_confirmada() {
        let b = Banco::em_memoria().unwrap();
        crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        config::gravar(&b.conn, "backup_ultimo", "2026-11-29T10:00:00Z").unwrap();
        let ids: Vec<String> = do_dia(&b.conn).unwrap().into_iter().map(|a| a.id).collect();
        assert!(!ids.iter().any(|i| i == "backup_chave_nao_confirmada" || i == "backup_sem_tranca"), "{ids:?}");
    }

    /// T-07 (C8): caixa da loja sem trocar dados há um dia ou mais vira
    /// atenção, com o nome e a última troca. Some com uma troca que dê certo,
    /// com a retirada do caixa e com a troca de dados desligada. Menos de um
    /// dia, ou nunca ter trocado, não avisa.
    #[test]
    fn t07_caixa_sem_contato_ha_um_dia() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let sem_contato = |c: &Connection| -> Vec<String> {
            do_dia(c).unwrap().into_iter().map(|a| a.id).filter(|i| i.starts_with("sem_contato.")).collect()
        };
        c.execute(
            "INSERT INTO sync_par (dispositivo, nome, sincronizado_em, visto_em) VALUES
               ('caixa-2', 'Caixa 2', strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-30 hours'),
                                      strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-29 hours')),
               ('caixa-3', 'Caixa 3', strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-23 hours'), NULL),
               ('caixa-4', 'Caixa 4', NULL, NULL),
               ('caixa-5', 'Caixa 5', strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-5 days', '-1 hours'), NULL)",
            [],
        )
        .unwrap();
        assert!(sem_contato(c).is_empty(), "troca de dados desligada: nada");
        config::gravar(c, "sync_ligado", "1").unwrap();
        assert_eq!(sem_contato(c), ["sem_contato.caixa-2", "sem_contato.caixa-5"], "23 h e nunca: sem aviso");

        let v = do_dia(c).unwrap();
        let a = v.iter().find(|a| a.id == "sem_contato.caixa-2").unwrap();
        assert_eq!(a.categoria, ATENCAO);
        assert_eq!(a.titulo_longo, "Atenção: Caixa 2 sem trocar dados há 30 horas");
        assert_eq!((a.funcao.as_str(), a.secao.as_str(), a.acao.as_str()), ("configuracoes", "caixas", "Ver caixas"));
        assert!(a.descricao.contains("retire-o da loja"), "{}", a.descricao);
        assert!(a.detalhes.iter().any(|d| d.rotulo == "Última troca" && d.valor.ends_with("(há 30 horas)")));
        assert!(a.detalhes.iter().any(|d| d.rotulo == "Visto na rede" && d.valor != "não"));
        let a = v.iter().find(|a| a.id == "sem_contato.caixa-5").unwrap();
        assert_eq!(a.titulo_longo, "Atenção: Caixa 5 sem trocar dados há 5 dias");
        assert!(a.detalhes.iter().any(|d| d.rotulo == "Visto na rede" && d.valor == "não"));
        // Atenção: não se esconde (some quando o problema acaba).
        assert!(esconder(c, &b.dispositivo, "ana", &v, "sem_contato.caixa-2", None).is_err());

        // Trocou dados agora: some sozinha.
        c.execute(
            "UPDATE sync_par SET sincronizado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE dispositivo = 'caixa-2'",
            [],
        )
        .unwrap();
        assert_eq!(sem_contato(c), ["sem_contato.caixa-5"]);
        // Retirado da loja: não avisa mais.
        config::gravar(c, &format!("{}caixa-5", crate::sync::PREFIXO_RETIRADO), "2026-11-04T10:00:00Z").unwrap();
        assert!(sem_contato(c).is_empty());
    }

    /// 010 (T007, P5): a loja que chegou a um teto (80 contas ou 2.048 aprovações) ganha o aviso de Início; abaixo,
    /// nada.
    #[test]
    fn t007_avisa_a_loja_no_limite() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let criacao = |i: usize| {
            c.execute(
                "INSERT INTO conta_evento (resumo, conta, posicao, anterior, tipo, json, recebido_em)
                 VALUES (?1, ?1, 0, '', 'criacao', '{}', '2026-12-01T00:00:00Z')",
                [format!("{i:064x}")],
            )
            .unwrap();
        };
        for i in 0..crate::troca::protocolo4::contas::CONTAS_MAXIMAS - 1 {
            criacao(i);
        }
        assert_eq!(limite_da_loja(c).unwrap(), None, "79 contas: sem aviso");
        assert!(!do_dia(c).unwrap().iter().any(|a| a.id == "p4.limite_da_loja"));
        criacao(999);
        assert_eq!(limite_da_loja(c).unwrap(), Some("A loja chegou ao limite de contas de gerente"));
        let avisos = do_dia(c).unwrap();
        let a = avisos.iter().find(|a| a.id == "p4.limite_da_loja").expect("o aviso do limite");
        // T023 (parecer 113, B-3): o aviso diz a saída.
        assert!(a.descricao.contains(TEXTO_O_QUE_FAZER_SUPORTE), "{}", a.descricao);
        // As aprovações.
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        for i in 0..crate::troca::protocolo4::registro_plano::APROVACOES_MAXIMAS {
            c.execute(
                "INSERT INTO caixa_aprovacao (resumo, chave, conta, tipo, json) VALUES (?1, ?1, 'c', 'loja', '{}')",
                [format!("{i:064x}")],
            )
            .unwrap();
        }
        assert_eq!(limite_da_loja(c).unwrap(), Some("A loja chegou ao limite de computadores aprovados"));
    }

    /// 010 (T008, P3): a última viagem trouxe itens de conta desconhecida: o aviso aparece; com 0, some.
    #[test]
    fn t008_avisa_o_assinado_por_conta_desconhecida() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let tem = |c: &rusqlite::Connection| do_dia(c).unwrap().iter().any(|a| a.id == "p4.assinado_por_desconhecida");
        assert!(!tem(c));
        let de = |caixa: &str| format!("{}:{caixa}", crate::sync::CHAVE_P4_DESCONHECIDOS);
        config::gravar(c, &de("caixa-a"), "3").unwrap();
        assert!(tem(c));
        // T023 (parecer 113, B-2): sem o jargão "assinado" em nenhuma parte do aviso.
        let avisos = do_dia(c).unwrap();
        let a = avisos.iter().find(|a| a.id == "p4.assinado_por_desconhecida").unwrap();
        for parte in [&a.titulo, &a.texto, &a.descricao, &a.titulo_longo, &a.resumo] {
            assert!(!parte.to_lowercase().contains("assinad"), "{parte}");
        }
        assert!(a.descricao.contains("3 mudanças"), "{}", a.descricao);
        // Revisão 24, B2: a viagem de outro caixa, que não tem o item, não apaga o aviso.
        config::gravar(c, &de("caixa-b"), "0").unwrap();
        assert!(tem(c));
        config::gravar(c, &de("caixa-a"), "0").unwrap();
        assert!(!tem(c));
    }
}

#[cfg(test)]
mod testes_024;

#[cfg(test)]
mod testes_filtro;
