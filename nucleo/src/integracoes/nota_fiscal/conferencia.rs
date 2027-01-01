//! Antes de restaurar, compare a sequência de eventos dos dois bancos.
//! Só a cópia temporária recebe escrita, na transação da restauração.
use super::*;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Escolha {
    pub revisao: String,
    pub origem: String,
    pub conferi_sefaz: bool,
}

const CAMPOS: &str = "id,ambiente,modelo,serie,numero,chave,estado,venda_id,destinatario_doc,destinatario_nome,
                 valor,cstat,motivo,protocolo,xml_nome,criado_em,atualizado_em,dispositivo";
const EVENTO: &str = "id,nota_id,quando,de,para,detalhe,usuario_id";

struct Historico {
    ficha: String,
    eventos: BTreeMap<String, String>,
}

fn ler(b: &Connection, id: &str) -> Resultado<Option<Historico>> {
    let mut consulta = b.prepare_cached(&format!("SELECT json_array({CAMPOS}) FROM nota_fiscal WHERE id=?1"))?;
    let Some(ficha) = consulta.query_row([id], |r| r.get(0)).optional()? else { return Ok(None) };
    let mut consulta =
        b.prepare_cached(&format!("SELECT id,json_array({EVENTO}) FROM nota_fiscal_evento WHERE nota_id=?1"))?;
    let eventos = consulta.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(Some(Historico { ficha, eventos }))
}

impl Historico {
    fn anterior(&self, outro: &Self) -> bool {
        !self.eventos.is_empty()
            && self.eventos.len() < outro.eventos.len()
            && self.eventos.iter().all(|(id, d)| outro.eventos.get(id) == Some(d))
    }

    fn registrar(&self) -> serde_json::Value {
        // Os eventos são identificados, inclusive os que ficaram no ramo não escolhido.
        serde_json::json!({"ficha":self.ficha,"eventos":self.eventos.keys().collect::<Vec<_>>()})
    }
}

// A decisão só entra após a exibição do aviso e volta vinculada às duas versões
// completas. A senha da cópia não substitui a autorização do gerente atual.
struct Aviso {
    instante: Instant,
    revisao: String,
    sugestao: &'static str,
    computador: String,
    copia: String,
}
static AVISOS: Mutex<BTreeMap<Vec<u8>, Aviso>> = Mutex::new(BTreeMap::new());

fn identificar(d: &Detalhe) -> String {
    format!(
        "modelo {}, série {}, nº {} ({}) — {}",
        d.nota.modelo,
        d.nota.serie,
        d.nota.numero,
        if d.ambiente == 2 { "homologação" } else { "produção" },
        nome_do_estado(&d.nota.estado)
    )
}

fn descrever(d: &Detalhe) -> String {
    let chave = if d.chave.is_empty() { "não registrada" } else { &d.chave };
    let protocolo = if d.protocolo.is_empty() { "não registrado" } else { &d.protocolo };
    format!("{}.\nChave {chave}. Protocolo {protocolo}", identificar(d))
}

// A mensagem vem das notas lidas e da mesma revisão que será revalidada
// na restauração. O pedido da tela não fornece o texto mostrado ao gerente.
pub(crate) fn pedir_confirmacao(escolhas: &[Escolha], padrao: Erro) -> Erro {
    if escolhas.is_empty() || padrao.nome_do_campo() != Some("gerente") {
        return padrao;
    }
    let avisos = AVISOS.lock().unwrap_or_else(|e| e.into_inner());
    let mut texto = String::from("Confira na SEFAZ antes de autorizar a restauração.");
    for e in escolhas {
        let Some(a) =
            avisos.values().find(|a| a.revisao == e.revisao && a.instante.elapsed() < Duration::from_secs(1800))
        else {
            return padrao;
        };
        let (origem, nota) = match e.origem.as_str() {
            "computador" => ("do computador", &a.computador),
            "copia" => ("da cópia", &a.copia),
            _ => return padrao,
        };
        texto.push_str(&format!("\nManter o histórico {origem}, {nota}."));
    }
    texto.push_str("\nSe confirmou essas escolhas, digite sua senha de gerente.");
    Erro::campo("gerente", texto)
}

fn sugerir(
    banco: &Connection,
    a: &Detalhe,
    b: &Detalhe,
    consultar: &mut dyn FnMut(&NotaParaEnviar) -> Option<RespostaSefaz>,
) -> Option<&'static str> {
    if a.ambiente != b.ambiente || a.nota.modelo != b.nota.modelo || a.nota.serie != b.nota.serie {
        return None;
    }
    let mut chaves = BTreeSet::new();
    let mut confirmada = [false; 2];
    for d in [a, b] {
        if d.chave.is_empty() || !chaves.insert(&d.chave) {
            continue;
        }
        if !chave_e_desta_nota(&d.chave, d.nota.modelo, d.nota.serie, d.nota.numero)
            || chave_e_da_loja(banco, &d.chave) != Ok(true)
        {
            return None;
        }
        let nota = NotaParaEnviar {
            id: d.nota.id.clone(),
            ambiente: d.ambiente,
            modelo: d.nota.modelo,
            serie: d.nota.serie,
            numero: d.nota.numero,
            chave: d.chave.clone(),
            destinatario_doc: String::new(),
            destinatario_nome: String::new(),
            valor: 0,
        };
        let resposta = consultar(&nota)?;
        let estado = estado_da_resposta(Origem::Consulta, &resposta.cstat);
        if resposta.chave != d.chave
            || !matches!(estado, "autorizada" | "denegada" | "cancelada")
            || resposta.protocolo.is_empty()
        {
            return None;
        }
        for (i, h) in [a, b].iter().enumerate() {
            confirmada[i] |= h.chave == resposta.chave && h.nota.estado == estado && h.protocolo == resposta.protocolo;
        }
    }
    match confirmada {
        [true, false] => Some("computador"),
        [false, true] => Some("copia"),
        _ => None,
    }
}

fn decidir(
    atual: &Connection,
    copia: &Connection,
    ids: (&str, &str),
    ramos: (&Historico, &Historico),
    escolhas: &[Escolha],
    gerente: Option<&str>,
    consultar: &mut dyn FnMut(&NotaParaEnviar) -> Option<RespostaSefaz>,
) -> Resultado<(bool, String)> {
    let (a, b) = ramos;
    let mut h = Sha256::new();
    for ramo in [a, b] {
        h.update(ramo.ficha.as_bytes());
        for evento in ramo.eventos.values() {
            h.update(evento.as_bytes())
        }
    }
    let versao = h.finalize().to_vec();
    let aqui = detalhe(atual, ids.0)?;
    let la = detalhe(copia, ids.1)?;
    let mut avisos = AVISOS.lock().unwrap_or_else(|e| e.into_inner());
    avisos.retain(|_, a| a.instante.elapsed() < Duration::from_secs(1800));
    let aviso = avisos.entry(versao).or_insert_with(|| Aviso {
        instante: Instant::now(),
        revisao: tempo::novo_id(),
        sugestao: sugerir(atual, &aqui, &la, consultar).unwrap_or("manual"),
        computador: identificar(&aqui),
        copia: identificar(&la),
    });
    let mut correspondentes = escolhas.iter().filter(|e| e.revisao == aviso.revisao);
    if let Some(e) = correspondentes.next() {
        let gerente = gerente.ok_or_else(|| Erro::campo("gerente", "Peça a confirmação de um gerente."))?;
        if !e.conferi_sefaz
            || !matches!(e.origem.as_str(), "computador" | "copia")
            || correspondentes.next().is_some()
            || (aviso.sugestao != "manual" && e.origem != aviso.sugestao)
        {
            return Err(Erro::validacao("Confira o histórico indicado antes de confirmar."));
        }
        let registro = serde_json::json!({
            "conferenciaSefaz":1,"origem":e.origem,"indicacao":aviso.sugestao,"gerente":gerente,
            "computador":a.registrar(),"copia":b.registrar(),
            "eventosDiferentes":a.eventos.iter().filter(|(k,v)|b.eventos.get(*k).is_some_and(|w|w!=*v)).collect::<BTreeMap<_,_>>()
        });
        return Ok((e.origem == "computador", registro.to_string()));
    }
    let texto=match aviso.sugestao{
        "computador"=>"A SEFAZ confirmou apenas o histórico do computador. Peça ao gerente que confirme.",
        "copia"=>"A SEFAZ confirmou apenas o histórico da cópia. Peça ao gerente que confirme.",
        _=>"Nesta Beta, a consulta automática está desligada. O gerente precisa conferir a nota na SEFAZ antes de escolher. Se não conseguir confirmar, volte sem restaurar.",
    };
    Err(Erro::campo(
        &format!("notaFiscal.{}.{}", aviso.sugestao, aviso.revisao),
        format!(
            "A mesma nota tem históricos diferentes. O banco não foi trocado.\nComputador, {}.\nCópia, {}.\n{texto}",
            descrever(&aqui),
            descrever(&la)
        ),
    ))
}

pub(super) fn descricao(registro: String) -> String {
    if registro.starts_with('{') {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&registro) {
            if v["conferenciaSefaz"] == 1 {
                let origem = if v["origem"] == "computador" { "do computador" } else { "da cópia" };
                return format!("O gerente confirmou o histórico {origem} após conferir a nota na SEFAZ. Os dois históricos foram guardados.");
            }
        }
    }
    registro
}

pub(crate) fn conferir(
    atual: &Connection,
    copia: &Connection,
    escolhas: &[Escolha],
    gerente: Option<&str>,
    consultar: &mut dyn FnMut(&NotaParaEnviar) -> Option<RespostaSefaz>,
) -> Resultado<()> {
    // A cópia pode ser a mais nova. Um ramo é continuação do outro apenas se
    // conserva todos os eventos anteriores com o mesmo conteúdo.
    let mut notas = atual
        .prepare(&format!("SELECT id, {PENDENTE}, ambiente, modelo, serie, numero FROM nota_fiscal ORDER BY id"))?;
    let mut decisoes = 0;
    let mut identificar_copia = copia.prepare(
        "SELECT id FROM nota_fiscal WHERE id=?1
         UNION SELECT id FROM nota_fiscal WHERE numero>0 AND ambiente=?2 AND modelo=?3 AND serie=?4 AND numero=?5",
    )?;
    let mut conferidas = BTreeSet::new();
    let colunas: Vec<_> = CAMPOS.split(',').map(str::trim).collect();
    let valores = (1..colunas.len()).map(|i| format!("json_extract(?1,'$[{i}]')")).collect::<Vec<_>>().join(",");
    let atualizar = colunas[1..].iter().map(|c| format!("{c}=excluded.{c}")).collect::<Vec<_>>().join(",");
    let mut gravar = copia.prepare(&format!(
        "INSERT INTO nota_fiscal ({CAMPOS}) VALUES (?2,{valores}) ON CONFLICT(id) DO UPDATE SET {atualizar}"
    ))?;
    let mut inserir = copia.prepare(&format!(
        "INSERT INTO nota_fiscal_evento ({EVENTO}) VALUES (?,?,?,?,?,?,?) ON CONFLICT(id) DO NOTHING"
    ))?;
    let mut eventos =
        atual.prepare(&format!("SELECT {EVENTO} FROM nota_fiscal_evento WHERE nota_id=?1 ORDER BY rowid"))?;
    let mut linhas_atuais = notas.query([])?;
    while let Some(n) = linhas_atuais.next()? {
        let id: String = n.get(0)?;
        let pendente: bool = n.get(1)?;
        let dados = [n.get::<_, i64>(2)?, n.get(3)?, n.get(4)?, n.get(5)?];
        let correspondentes = identificar_copia
            .query_map(params![id, dados[0], dados[1], dados[2], dados[3]], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if !pendente && correspondentes.is_empty() {
            continue;
        }
        // A cópia conserva o ID a que suas linhas já pertencem. A numeração
        // só identifica uma nota no mesmo ambiente, modelo e série, após o rascunho.
        let destino = correspondentes.first().unwrap_or(&id);
        if correspondentes.len() > 1 || !conferidas.insert(destino.clone()) {
            return Err(Erro::validacao(
                "A numeração e os registros apontam para notas diferentes. Confira a cópia antes de restaurar.",
            ));
        }
        let Some(a) = ler(atual, &id)? else { continue };
        let mut decisao = None;
        let mut usar_atual = true;
        if let Some(b) = ler(copia, destino)? {
            if (a.ficha == b.ficha && a.eventos == b.eventos) || a.anterior(&b) {
                continue;
            }
            if !b.anterior(&a) {
                let (usar, registro) = decidir(atual, copia, (&id, destino), (&a, &b), escolhas, gerente, consultar)?;
                decisoes += 1;
                usar_atual = usar;
                decisao = Some(registro);
            }
        }
        if usar_atual {
            gravar.execute(params![a.ficha, destino])?;
        }
        let mut linhas = eventos.query([&id])?;
        while let Some(linha) = linhas.next()? {
            for i in 0..linha.as_ref().column_count() {
                if i == 1 {
                    inserir.raw_bind_parameter(i + 1, destino)?;
                } else {
                    inserir.raw_bind_parameter(i + 1, linha.get::<_, rusqlite::types::Value>(i)?)?;
                }
            }
            inserir.raw_execute()?;
        }
        if let Some(registro) = decisao {
            let situacao = estado(copia, destino)?;
            evento(copia, destino, &situacao, &situacao, &registro, gerente)?;
        }
    }
    if decisoes != escolhas.len() {
        return Err(Erro::validacao("A nota mudou. Cancele esta tentativa e confira a cópia de novo."));
    }
    Ok(())
}
