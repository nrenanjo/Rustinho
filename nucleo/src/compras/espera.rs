//! 024 T006 (`02c` §7.2, `04` A7): o que está esperando em Compras: os arquivos sem o CNPJ da loja, as notas de outro CNPJ
//! e o motivo do que não entrou. Fica num rascunho da pessoa, neste computador. Das notas, só onde está o arquivo e o
//! resumo: os itens são relidos dele.
//!
//! Nada é importado daqui: quem manda importar é a pessoa.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::arquivos::{caminho_local, xmls, Xml};
use crate::erro::{Erro, Resultado};
use crate::recuperacao::{self, GuardarEntrada, FILA_DE_COMPRAS};
use crate::{config, documento, nfe_xml};

const TIPO: &str = FILA_DE_COMPRAS.0;
const ALVO: &str = FILA_DE_COMPRAS.1;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Arquivo {
    /// "nota.xml" ou "pacote.zip › nota.xml".
    nome: String,
    caminho: String,
}

/// O resumo de uma nota de outro CNPJ, com os campos da janela que a compara com a loja.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Nota {
    chave: String,
    numero: String,
    serie: String,
    emitente_nome: String,
    emitente_documento: String,
    destinatario_nome: String,
    destinatario_documento: String,
    emissao: String,
    total: String,
    /// A mesma nota pode estar em mais de um arquivo.
    arquivos: Vec<Arquivo>,
}

impl Nota {
    /// A nota recusada, pelo que a janela mostra dela (`compras::ConflitoCnpj`).
    pub fn nova(resumo: Value, x: &Xml) -> Resultado<Nota> {
        let arquivos = vec![Arquivo { nome: x.nome.clone(), caminho: x.caminho.clone() }];
        Ok(Nota { arquivos, ..serde_json::from_value(resumo)? })
    }

    /// Qual nota é: a chave de acesso ou, sem ela, o número com os dois documentos.
    fn id(&self) -> String {
        if self.chave.is_empty() {
            [&*self.numero, &self.serie, &self.emitente_documento, &self.destinatario_documento].join("|")
        } else {
            self.chave.clone()
        }
    }

    /// Como a tela a recebe: o resumo, o nome dos arquivos e quais deles sumiram.
    pub fn para_a_tela(&self) -> Value {
        let nomes = |lista: Vec<&Arquivo>| lista.iter().map(|a| a.nome.clone()).collect::<Vec<_>>();
        let todos = nomes(self.arquivos.iter().collect());
        let mut v = json!(self);
        v["id"] = json!(self.id());
        v["arquivo"] = json!(todos.join(", "));
        v["arquivos"] = json!(todos);
        v["sumiram"] = json!(nomes(self.arquivos.iter().filter(|a| sumiu(&a.caminho)).collect()));
        v
    }

    /// Relê esta nota do primeiro arquivo em que ela ainda está.
    pub fn reler(&self) -> Option<Xml> {
        self.arquivos.iter().filter(|a| !sumiu(&a.caminho)).find_map(|a| {
            let lidos = xmls(std::slice::from_ref(&a.caminho)).ok()?;
            lidos.into_iter().find(|x| x.nome == a.nome && self.e_a_mesma(&x.texto))
        })
    }

    fn e_a_mesma(&self, xml: &str) -> bool {
        nfe_xml::ler(xml).is_ok_and(|n| {
            n.chave == self.chave
                && n.numero == self.numero
                && documento::limpar(&n.emitente.documento) == documento::limpar(&self.emitente_documento)
        })
    }

    /// Nenhum dos arquivos tem mais a nota: diz quais eram.
    pub fn aviso_dos_arquivos(&self) -> String {
        let nomes: Vec<&str> = self.arquivos.iter().map(|a| a.nome.as_str()).collect();
        let nomes = match nomes.split_last() {
            Some((ultimo, antes)) if !antes.is_empty() => format!("{} e {ultimo}", antes.join(", ")),
            _ => nomes.concat(),
        };
        format!("Não achei mais esta nota em {nomes}.")
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Espera {
    /// Os caminhos (arquivos ou pastas) escolhidos, na ordem.
    arquivos: Vec<String>,
    notas: Vec<Nota>,
    /// "nota.xml: o motivo", da última importação.
    recusados: Vec<String>,
}

/// O que a pessoa tirou da lista: "Desistir" (os caminhos), "Descartar" (o `id` de cada nota) e o "Fechar" dos motivos.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Tirar {
    arquivos: Vec<String>,
    notas: Vec<String>,
    recusados: bool,
    #[serde(rename = "motivosVistos")]
    motivos_vistos: Option<Vec<String>>,
}

fn sumiu(caminho: &str) -> bool {
    !caminho_local(caminho).exists()
}

fn juntar(lista: &mut Vec<String>, novo: &str) {
    if !lista.iter().any(|c| c == novo) {
        lista.push(novo.to_string());
    }
}

/// O primeiro lugar é sempre do cadastro atual, mesmo quando só há filas herdadas.
/// Assim uma decisão concorrente de junção não transfere o trabalho novo para outra pessoa.
fn filas(conn: &Connection, dispositivo: &str, usuario_id: &str) -> Resultado<Vec<(String, Espera)>> {
    let mut st = conn.prepare(
        "SELECT t.id, t.usuario_id=?1 FROM trabalho t LEFT JOIN usuario_vinculo j ON j.anterior=t.usuario_id
          WHERE COALESCE(j.principal,t.usuario_id) = ?1 AND t.dispositivo_origem = ?2
            AND t.tipo = ?3 AND t.alvo_id = ?4 AND t.conflito_origem = 0
          ORDER BY t.usuario_id=?1 DESC,t.atualizado_ms DESC,t.id",
    )?;
    let ids: Vec<(String, bool)> = st
        .query_map(params![usuario_id, dispositivo, TIPO, ALVO], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut filas = Vec::new();
    for (id, propria) in ids {
        let aberto = recuperacao::abrir_meu(conn, dispositivo, usuario_id, &id, TIPO, ALVO)?;
        if let Some(e) = aberto.and_then(|t| serde_json::from_value(t.estado).ok()) {
            if !propria && filas.is_empty() {
                filas.push(Default::default());
            }
            filas.push((id, e));
        }
    }
    if filas.is_empty() {
        filas.push(Default::default());
    }
    Ok(filas)
}

// A junção identifica a pessoa. A tela mostra as duas filas do mesmo
// computador e cada rascunho continua com seu identificador.
fn incluir_nota(notas: &mut Vec<Nota>, n: Nota) {
    if let Some(igual) = notas.iter_mut().find(|x| x.id() == n.id()) {
        for a in n.arquivos {
            if !igual.arquivos.contains(&a) {
                igual.arquivos.push(a);
            }
        }
    } else {
        notas.push(n);
    }
}

fn guardar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: String, e: &Espera) -> Resultado<()> {
    if e.arquivos.is_empty() && e.notas.is_empty() && e.recusados.is_empty() {
        if !id.is_empty() {
            recuperacao::concluir_meu(conn, dispositivo, usuario_id, &id, TIPO, ALVO)?;
        }
        return Ok(());
    }
    let d = GuardarEntrada {
        id,
        tipo: TIPO.into(),
        alvo_id: ALVO.into(),
        titulo: "Notas esperando em Compras".into(),
        estado: json!(e),
        anotar: true,
        e_a_fila_de_compras: true,
        ..Default::default()
    };
    recuperacao::guardar(conn, dispositivo, usuario_id, d).map(|_| ())
}

fn ja_em_compras(conn: &Connection, n: &Nota) -> Resultado<bool> {
    let sql = "SELECT 1 FROM compra WHERE chave = ?1 AND chave <> '' AND situacao <> 'estornada' LIMIT 1";
    Ok(conn.query_row(sql, [&n.chave], |_| Ok(())).optional()?.is_some())
}

/// O CNPJ da loja mudou depois, e a nota é dela: o que falta é importar.
fn e_da_loja(loja: &str, n: &Nota) -> bool {
    !loja.is_empty() && documento::limpar(&n.destinatario_documento) == loja
}

/// O que está esperando agora. É desta lista que saem a tela e a conta do aviso.
fn agora(conn: &Connection, dispositivo: &str, usuario_id: &str) -> Resultado<Espera> {
    let mut e = Espera::default();
    for (_, fila) in filas(conn, dispositivo, usuario_id)? {
        for a in fila.arquivos {
            juntar(&mut e.arquivos, &a);
        }
        for n in fila.notas {
            incluir_nota(&mut e.notas, n);
        }
        e.recusados.extend(fila.recusados);
    }
    let loja = documento::limpar(&config::ler(conn, "loja_cnpj")?.unwrap_or_default());
    for n in std::mem::take(&mut e.notas) {
        // Uma mudança da identidade da loja muda a vista, sem apagar a fila original.
        if (!loja.is_empty() && documento::limpar(&n.emitente_documento) == loja) || ja_em_compras(conn, &n)? {
            continue;
        }
        if e_da_loja(&loja, &n) {
            n.arquivos.iter().for_each(|a| juntar(&mut e.arquivos, &a.caminho));
        } else {
            e.notas.push(n);
        }
    }
    Ok(e)
}

/// Quantos arquivos e quantas notas de outro CNPJ estão esperando. Não olha as pastas.
pub fn contar(conn: &Connection, dispositivo: &str, usuario_id: &str) -> Resultado<(usize, usize)> {
    let e = agora(conn, dispositivo, usuario_id)?;
    Ok((e.arquivos.len(), e.notas.len()))
}

pub fn para_a_tela(conn: &Connection, dispositivo: &str, usuario_id: &str) -> Resultado<Value> {
    let e = agora(conn, dispositivo, usuario_id)?;
    let nome = |c: &str| caminho_local(c).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(c.into());
    let arquivos: Vec<Value> =
        e.arquivos.iter().map(|c| json!({ "caminho": c, "nome": nome(c), "sumiu": sumiu(c) })).collect();
    let notas: Vec<Value> = e.notas.iter().map(Nota::para_a_tela).collect();
    Ok(json!({ "arquivos": arquivos, "notas": notas, "recusados": e.recusados }))
}

pub fn nota(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str) -> Resultado<Nota> {
    let e = agora(conn, dispositivo, usuario_id)?;
    let achada = e.notas.into_iter().find(|n| n.id() == id);
    achada.ok_or_else(|| Erro::validacao("Esta nota não está mais na lista."))
}

/// A seleção fica guardada antes de ler os arquivos, inclusive sem o CNPJ da loja.
pub fn esperar_o_cnpj(conn: &Connection, dispositivo: &str, usuario_id: &str, arquivos: &[String]) -> Resultado<()> {
    let mut filas = filas(conn, dispositivo, usuario_id)?;
    let (id, mut e) = filas.remove(0);
    let antes = e.arquivos.len();
    for a in arquivos {
        // Cada pessoa guarda o que escolheu. A tela junta os caminhos iguais.
        juntar(&mut e.arquivos, a);
    }
    if e.arquivos.len() == antes {
        return Ok(());
    }
    guardar(conn, dispositivo, usuario_id, id, &e)
}

/// Depois de importar: estes arquivos não esperam mais, as notas de outro CNPJ ficam na lista e o motivo do que não entrou
/// troca o da importação anterior.
pub fn depois_de_importar(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    arquivos: &[String],
    de_outro_cnpj: Vec<Nota>,
    recusados: &[String],
) -> Resultado<()> {
    let mut novas = de_outro_cnpj;
    for (i, (id, mut e)) in filas(conn, dispositivo, usuario_id)?.into_iter().enumerate() {
        e.arquivos.retain(|c| !arquivos.contains(c));
        e.recusados = if i == 0 { recusados.to_vec() } else { Vec::new() };
        for n in std::mem::take(&mut e.notas).into_iter().chain(novas.drain(..)) {
            if !ja_em_compras(conn, &n)? {
                incluir_nota(&mut e.notas, n);
            }
        }
        guardar(conn, dispositivo, usuario_id, id, &e)?;
    }
    Ok(())
}

pub fn tirar(conn: &Connection, dispositivo: &str, usuario_id: &str, d: &Tirar) -> Resultado<()> {
    let filas = filas(conn, dispositivo, usuario_id)?;
    if d.recusados
        && d.motivos_vistos
            .as_ref()
            .is_some_and(|vistos| vistos.iter().ne(filas.iter().flat_map(|(_, e)| e.recusados.iter())))
    {
        return Err(Erro::campo("versao", "A lista de arquivos mudou. Confira os motivos antes de fechar."));
    }
    let loja = documento::limpar(&config::ler(conn, "loja_cnpj")?.unwrap_or_default());
    for (id, mut e) in filas {
        let sai = |c: &String| d.arquivos.contains(c);
        e.arquivos.retain(|c| !sai(c));
        for mut n in std::mem::take(&mut e.notas) {
            // A nota que agora é da loja aparece entre os arquivos: é por eles que ela sai.
            if e_da_loja(&loja, &n) {
                n.arquivos.retain(|a| !sai(&a.caminho));
            }
            if !n.arquivos.is_empty() && !d.notas.contains(&n.id()) && !ja_em_compras(conn, &n)? {
                e.notas.push(n);
            }
        }
        if d.recusados {
            e.recusados.clear();
        }
        guardar(conn, dispositivo, usuario_id, id, &e)?;
    }
    Ok(())
}
