//! Clientes e fornecedores (pessoas físicas e jurídicas).

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::fornecedor::conferir_documento_fornecedor;
use crate::documento::{self, UFS};
use crate::erro::{Erro, Resultado};
use crate::{auditoria, faixas, numeros, tempo, texto};

/// Ficha da pessoa, com os campos como aparecem na tela.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PessoaFicha {
    pub id: String,
    pub codigo: String,
    /// O código com letras ainda espera a confirmação do caixa que distribui
    /// as faixas (PEND-07): não vale como único até lá.
    pub codigo_pendente: bool,
    pub cliente: bool,
    pub fornecedor: bool,
    /// "F" ou "J"
    pub tipo: String,
    pub nome: String,
    pub fantasia: String,
    pub documento: String,
    pub ie: String,
    pub indicador_ie: i64,
    pub telefone: String,
    pub celular: String,
    pub email: String,
    pub cep: String,
    pub logradouro: String,
    pub numero: String,
    pub complemento: String,
    pub bairro: String,
    pub municipio: String,
    pub municipio_ibge: String,
    pub uf: String,
    pub limite_credito: String,
    /// Convênio: dia do mês em que as parcelas vencem (vazio = 30 dias).
    pub dia_vencimento: String,
    pub observacoes: String,
    pub ativo: bool,
    pub veiculos: Vec<VeiculoFicha>,

    /// Ficha nova: o código que o próximo cadastro deste caixa vai receber.
    #[serde(skip_deserializing)]
    pub codigo_previsto: String,
    /// Aviso sobre o código (caixa bloqueado, ou sem faixa ainda).
    #[serde(skip_deserializing)]
    pub codigo_aviso: String,
    #[serde(skip_deserializing)]
    pub criado_em: String,
    #[serde(skip_deserializing)]
    pub atualizado_em: String,
    #[serde(skip_deserializing)]
    pub atualizado_por: String,
    #[serde(skip_deserializing)]
    pub compras: i64,
    #[serde(skip_deserializing)]
    pub historico: Vec<auditoria::Registro>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct VeiculoFicha {
    pub placa: String,
    pub descricao: String,
}

/// Uma linha da lista.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PessoaResumo {
    pub id: String,
    pub codigo: String,
    /// Código esperando a confirmação (PEND-07).
    pub codigo_pendente: bool,
    pub nome: String,
    pub fantasia: String,
    pub documento: String,
    pub telefone: String,
    pub cidade: String,
    pub cliente: bool,
    pub fornecedor: bool,
    pub ativo: bool,
    pub veiculos: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Dados {
    cliente: bool,
    fornecedor: bool,
    tipo: String,
    nome: String,
    fantasia: String,
    documento: String,
    ie: String,
    indicador_ie: i64,
    telefone: String,
    celular: String,
    email: String,
    cep: String,
    logradouro: String,
    numero: String,
    complemento: String,
    bairro: String,
    municipio: String,
    municipio_ibge: String,
    uf: String,
    limite_credito: Option<i64>,
    dia_vencimento: Option<i64>,
    observacoes: String,
    ativo: bool,
    veiculos: Vec<VeiculoFicha>,
}

fn curto(valor: &str, campo: &str, rotulo: &str, maximo: usize) -> Resultado<String> {
    let v = texto::limpar(valor);
    if texto::tamanho(&v) > maximo {
        return Err(Erro::campo(campo, format!("{rotulo}: use no máximo {maximo} caracteres.")));
    }
    Ok(v)
}

fn validar(f: &PessoaFicha) -> Resultado<Dados> {
    if !f.cliente && !f.fornecedor {
        return Err(Erro::campo("cliente", "Marque se é cliente, fornecedor ou os dois."));
    }
    let doc = documento::limpar(&f.documento);
    // O tipo segue o documento quando ele foi digitado.
    let tipo = match doc.len() {
        11 => "F".to_string(),
        14 => "J".to_string(),
        _ => {
            if f.tipo == "J" {
                "J".into()
            } else {
                "F".into()
            }
        }
    };
    if !doc.is_empty() {
        let ok = match doc.len() {
            11 => documento::cpf_valido(&doc),
            14 => documento::cnpj_valido(&doc),
            _ => false,
        };
        if !ok {
            let o_que = if tipo == "J" || doc.len() > 11 { "CNPJ" } else { "CPF" };
            return Err(Erro::campo(
                "documento",
                format!("{o_que} inválido. Confira os números{}.", if o_que == "CNPJ" { " e as letras" } else { "" }),
            ));
        }
    }
    let nome = curto(&f.nome, "nome", "Nome", 100)?;
    if nome.is_empty() {
        let o_que = if tipo == "J" { "a razão social" } else { "o nome" };
        return Err(Erro::campo("nome", format!("Digite {o_que}.")));
    }
    let fantasia = curto(&f.fantasia, "fantasia", "Nome fantasia", 60)?;
    let ie = documento::limpar(&f.ie);
    let ie = if ie == "ISENTO" { String::new() } else { ie };
    if ie.len() > 14 {
        return Err(Erro::campo("ie", "A inscrição estadual tem no máximo 14 caracteres."));
    }
    let indicador_ie = if !ie.is_empty() {
        1
    } else if [1, 2, 9].contains(&f.indicador_ie) {
        if f.indicador_ie == 1 {
            9
        } else {
            f.indicador_ie
        }
    } else {
        9
    };
    let telefone = documento::escrever_telefone(&curto(&f.telefone, "telefone", "Telefone", 20)?);
    let celular = documento::escrever_telefone(&curto(&f.celular, "celular", "Celular", 20)?);
    let email = f.email.trim().to_lowercase();
    if !email.is_empty() {
        let partes: Vec<&str> = email.split('@').collect();
        if partes.len() != 2 || partes[0].is_empty() || !partes[1].contains('.') || email.contains(' ') {
            return Err(Erro::campo("email", "E-mail inválido (ex.: nome@empresa.com.br)."));
        }
        if email.len() > 80 {
            return Err(Erro::campo("email", "E-mail: use no máximo 80 caracteres."));
        }
    }
    let cep = documento::digitos(&f.cep);
    if !cep.is_empty() && cep.len() != 8 {
        return Err(Erro::campo("cep", "O CEP tem 8 números (ex.: 18320-095)."));
    }
    let uf = f.uf.trim().to_uppercase();
    if !uf.is_empty() && !UFS.contains(&uf.as_str()) {
        return Err(Erro::campo("uf", "Escolha o estado (UF)."));
    }
    let municipio_ibge = documento::digitos(&f.municipio_ibge);
    if !municipio_ibge.is_empty() && municipio_ibge.len() != 7 {
        return Err(Erro::campo("municipioIbge", "O código IBGE da cidade tem 7 números."));
    }
    let limite_credito = numeros::ler_dinheiro(&f.limite_credito).map_err(|m| Erro::campo("limiteCredito", m))?;
    if limite_credito.is_some_and(|v| v < 0) {
        return Err(Erro::campo("limiteCredito", "O limite não pode ser negativo."));
    }
    let dia_vencimento = match f.dia_vencimento.trim() {
        "" => None,
        t => match t.parse::<i64>() {
            Ok(d) if (1..=31).contains(&d) => Some(d),
            _ => return Err(Erro::campo("diaVencimento", "Use um dia de 1 a 31 (ou deixe vazio).")),
        },
    };
    let observacoes = f.observacoes.trim().to_string();
    if texto::tamanho(&observacoes) > 2000 {
        return Err(Erro::campo("observacoes", "Observações: use no máximo 2000 caracteres."));
    }

    let mut veiculos: Vec<VeiculoFicha> = Vec::new();
    for (i, v) in f.veiculos.iter().enumerate() {
        let placa = documento::ler_placa(&v.placa).map_err(|m| Erro::campo(&format!("veiculos.{i}.placa"), m))?;
        let descricao = curto(&v.descricao, &format!("veiculos.{i}.descricao"), "Carro", 60)?;
        if placa.is_empty() && descricao.is_empty() {
            continue;
        }
        if !placa.is_empty() && veiculos.iter().any(|x| x.placa == placa) {
            continue;
        }
        veiculos.push(VeiculoFicha { placa, descricao });
    }

    Ok(Dados {
        cliente: f.cliente,
        fornecedor: f.fornecedor,
        tipo,
        nome,
        fantasia,
        documento: doc,
        ie,
        indicador_ie,
        telefone,
        celular,
        email,
        cep,
        logradouro: curto(&f.logradouro, "logradouro", "Endereço", 80)?,
        numero: curto(&f.numero, "numero", "Número", 20)?,
        complemento: curto(&f.complemento, "complemento", "Complemento", 60)?,
        bairro: curto(&f.bairro, "bairro", "Bairro", 60)?,
        municipio: curto(&f.municipio, "municipio", "Cidade", 60)?,
        municipio_ibge,
        uf,
        limite_credito,
        dia_vencimento,
        observacoes,
        ativo: f.ativo,
        veiculos,
    })
}

/// Código para um cliente ou fornecedor novo: o próximo da faixa deste caixa
/// (veja `faixas`). Vazio = "código a definir": o caixa ainda não tem faixa
/// (ou está bloqueado); o código sai quando a faixa chegar, sem mudar nenhum
/// outro dado da pessoa.
fn codigo_novo(conn: &Connection) -> Resultado<String> {
    Ok(faixas::gerar_para_pessoa(conn)?.unwrap_or_default())
}

/// Dá o código da faixa deste caixa a uma pessoa que estava com código a
/// definir (não muda nenhum outro dado). false = a pessoa já tinha código.
pub fn definir_codigo(conn: &Connection, dispositivo: &str, id: &str, codigo: &str) -> Resultado<bool> {
    let (_, dados) = carregar(conn, id)?;
    let busca = texto_busca(codigo, &dados);
    let n = conn.execute(
        "UPDATE pessoa SET codigo = ?2, busca = ?3, atualizado_em = ?4, dispositivo = ?5, codigo_validado = 1
          WHERE id = ?1 AND codigo = ''",
        params![id, codigo, busca, tempo::agora(), dispositivo],
    )?;
    if n == 1 {
        auditoria::registrar(conn, dispositivo, None, "pessoa.codigo", "pessoa", id, &[format!("Código: {codigo}")])?;
    }
    Ok(n == 1)
}

/// O gerente resolve um código repetido: a pessoa recebe um código novo da
/// faixa deste caixa. Não muda mais nada.
pub fn trocar_codigo(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str) -> Resultado<String> {
    let (velho, dados) = carregar(conn, id)?;
    let Some(novo) = faixas::gerar_para_pessoa(conn)? else {
        return Err(Erro::validacao(faixas::texto_sem_poder_dar(conn)?));
    };
    let busca = texto_busca(&novo, &dados);
    conn.execute(
        "UPDATE pessoa SET codigo = ?2, busca = ?3, atualizado_em = ?4, atualizado_por = ?5, dispositivo = ?6,
                codigo_validado = 1
          WHERE id = ?1",
        params![id, novo, busca, tempo::agora(), usuario_id, dispositivo],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "pessoa.alterar",
        "pessoa",
        id,
        &[format!(
            "Código: {} → {novo} (código repetido resolvido pelo gerente)",
            if velho.is_empty() { "a definir" } else { &velho }
        )],
    )?;
    Ok(novo)
}

fn texto_busca(codigo: &str, d: &Dados) -> String {
    let mut partes = vec![
        d.nome.clone(),
        d.fantasia.clone(),
        codigo.to_string(),
        d.documento.clone(),
        documento::digitos(&d.telefone),
        documento::digitos(&d.celular),
        d.email.clone(),
        d.municipio.clone(),
        d.bairro.clone(),
    ];
    for v in &d.veiculos {
        partes.push(v.placa.clone());
        partes.push(v.descricao.clone());
    }
    texto::normalizar(&partes.join(" "))
}

/// O código que a pessoa tem agora (vazio para pessoa nova).
fn antes_codigo(conn: &Connection, id: &str, novo: bool) -> Resultado<String> {
    if novo {
        return Ok(String::new());
    }
    Ok(conn.query_row("SELECT codigo FROM pessoa WHERE id = ?1", [id], |l| l.get(0))?)
}

/// Salva a pessoa. Devolve o id.
/// R24 (DP-23, decisão do proprietário de 25/11/2026): esta gravação muda o
/// limite de crédito? No cadastro novo, conta como mudança dar um limite (de
/// fábrica, fica sem). Com dados inválidos responde "não": a gravação recusa
/// pelo campo, como sempre.
pub fn muda_limite(conn: &Connection, ficha: &PessoaFicha) -> Resultado<bool> {
    let Ok(dados) = validar(ficha) else { return Ok(false) };
    let antes = if ficha.id.trim().is_empty() { None } else { carregar(conn, &ficha.id)?.1.limite_credito };
    Ok(antes != dados.limite_credito)
}

#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn salvar(conn: &Connection, dispositivo: &str, usuario_id: &str, ficha: &PessoaFicha) -> Resultado<String> {
    salvar_com_mudanca(conn, dispositivo, usuario_id, ficha).map(|(id, _)| id)
}

/// O id e se alguma coisa foi gravada.
fn salvar_com_mudanca(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    ficha: &PessoaFicha,
) -> Resultado<(String, bool)> {
    let novo = ficha.id.trim().is_empty();
    let antes = if novo { None } else { Some(carregar(conn, &ficha.id)?.1) };
    let dados = validar(ficha)?;
    // Uma ficha mista anterior continua editável como cliente. Não atribuir o
    // papel de fornecedor da própria loja a um cadastro novo ou corrigido.
    if dados.fornecedor && antes.as_ref().is_none_or(|a| !a.fornecedor || a.documento != dados.documento) {
        conferir_documento_fornecedor(conn, &dados.documento, "documento")?;
    }
    let id = if novo { tempo::novo_id() } else { ficha.id.clone() };
    let codigo_antes = antes_codigo(conn, &id, novo)?;
    let codigo = {
        let c = texto::limpar(&ficha.codigo);
        if c.is_empty() {
            if novo || codigo_antes.is_empty() {
                // Vazio: o Rustinho dá o código ao salvar, da faixa deste
                // caixa (ou deixa "a definir" se o caixa ainda não tem faixa).
                codigo_novo(conn)?
            } else {
                return Err(Erro::campo("codigo", "O código não pode ficar vazio."));
            }
        } else if texto::tamanho(&c) > 20 {
            return Err(Erro::campo("codigo", "Código: use no máximo 20 caracteres."));
        } else {
            c
        }
    };
    // Só confere o código quando ele é novo ou foi trocado: uma pessoa que
    // veio da troca de dados com o código igual ao de outra (veja
    // `faixas::repetidos_pessoas`) continua podendo ser alterada.
    if !codigo.is_empty() && codigo != codigo_antes {
        faixas::conferir_digitado_pessoa(conn, &codigo)?;
        let mesmo_codigo: Option<String> = conn
            .query_row("SELECT nome FROM pessoa WHERE codigo = ?1 AND id <> ?2", params![codigo, id], |l| l.get(0))
            .optional()?;
        if let Some(outro) = mesmo_codigo {
            return Err(Erro::campo("codigo", format!("O código {codigo} já é de “{outro}”.")));
        }
    }
    // Dois caixas podem ter cadastrado o mesmo documento sem comunicação.
    // Conferir o conflito não impede editar os outros campos da ficha.
    if !dados.documento.is_empty() && antes.as_ref().is_none_or(|a| a.documento != dados.documento) {
        let mesmo_doc: Option<String> =
            conn.query_row(SQL_DOCUMENTO_DE_OUTRA, params![dados.documento, id], |l| l.get(0)).optional()?;
        if let Some(outro) = mesmo_doc {
            return Err(Erro::campo("documento", format!("Este documento já está cadastrado em “{outro}”.")));
        }
    }
    // A validação é local. Um código ainda pendente é conferido ao salvar.
    let validado: i64 = if !novo && codigo == codigo_antes {
        let atual: i64 = conn.query_row("SELECT codigo_validado FROM pessoa WHERE id = ?1", [&id], |l| l.get(0))?;
        if atual == 1 {
            1
        } else {
            faixas::confirmado_ao_salvar_pessoa(conn, &id, &codigo)?
        }
    } else {
        faixas::confirmado_ao_salvar_pessoa(conn, &id, &codigo)?
    };
    let detalhes = match &antes {
        Some(a) => {
            let mut d = diferencas(a, &dados);
            if codigo != codigo_antes {
                d.push(format!(
                    "Código: {} → {codigo}",
                    if codigo_antes.is_empty() { "a definir" } else { &codigo_antes }
                ));
            }
            if d.is_empty() {
                return Ok((id, false));
            }
            d
        }
        None => vec![],
    };
    gravar(conn, dispositivo, usuario_id, &id, Codigo { texto: &codigo, validado }, &dados, novo)?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        if novo { "pessoa.criar" } else { "pessoa.alterar" },
        "pessoa",
        &id,
        &detalhes,
    )?;
    Ok((id, true))
}

/// O código que vai para o cadastro e se ele já vale (`pessoa.codigo_validado`).
#[derive(Clone, Copy)]
struct Codigo<'a> {
    texto: &'a str,
    validado: i64,
}

fn gravar(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    id: &str,
    codigo: Codigo,
    d: &Dados,
    novo: bool,
) -> Resultado<()> {
    let Codigo { texto: codigo, validado } = codigo;
    let agora = tempo::agora();
    let busca = texto_busca(codigo, d);
    if novo {
        conn.execute(
            "INSERT INTO pessoa (id, codigo, cliente, fornecedor, tipo, nome, fantasia, documento, ie, indicador_ie,
                                 telefone, celular, email, cep, logradouro, numero, complemento, bairro, municipio,
                                 municipio_ibge, uf, limite_credito, observacoes, ativo, busca,
                                 criado_em, criado_por, atualizado_em, atualizado_por, dispositivo, codigo_validado)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20,
                     ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?26, ?27, ?28, ?29)",
            params![
                id,
                codigo,
                d.cliente,
                d.fornecedor,
                d.tipo,
                d.nome,
                d.fantasia,
                d.documento,
                d.ie,
                d.indicador_ie,
                d.telefone,
                d.celular,
                d.email,
                d.cep,
                d.logradouro,
                d.numero,
                d.complemento,
                d.bairro,
                d.municipio,
                d.municipio_ibge,
                d.uf,
                d.limite_credito,
                d.observacoes,
                d.ativo,
                busca,
                agora,
                usuario_id,
                dispositivo,
                validado
            ],
        )?;
    } else {
        conn.execute(
            "UPDATE pessoa SET codigo = ?2, cliente = ?3, fornecedor = ?4, tipo = ?5, nome = ?6, fantasia = ?7,
                    documento = ?8, ie = ?9, indicador_ie = ?10, telefone = ?11, celular = ?12, email = ?13,
                    cep = ?14, logradouro = ?15, numero = ?16, complemento = ?17, bairro = ?18, municipio = ?19,
                    municipio_ibge = ?20, uf = ?21, limite_credito = ?22, observacoes = ?23, ativo = ?24,
                    busca = ?25, atualizado_em = ?26, atualizado_por = ?27, dispositivo = ?28, codigo_validado = ?29
              WHERE id = ?1",
            params![
                id,
                codigo,
                d.cliente,
                d.fornecedor,
                d.tipo,
                d.nome,
                d.fantasia,
                d.documento,
                d.ie,
                d.indicador_ie,
                d.telefone,
                d.celular,
                d.email,
                d.cep,
                d.logradouro,
                d.numero,
                d.complemento,
                d.bairro,
                d.municipio,
                d.municipio_ibge,
                d.uf,
                d.limite_credito,
                d.observacoes,
                d.ativo,
                busca,
                agora,
                usuario_id,
                dispositivo,
                validado
            ],
        )?;
        conn.execute("DELETE FROM pessoa_veiculo WHERE pessoa_id = ?1", [id])?;
    }
    conn.execute("UPDATE pessoa SET dia_vencimento = ?2 WHERE id = ?1", params![id, d.dia_vencimento])?;
    for (ordem, v) in d.veiculos.iter().enumerate() {
        conn.execute(
            "INSERT INTO pessoa_veiculo (id, pessoa_id, ordem, placa, descricao) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![tempo::novo_id(), id, ordem as i64, v.placa, v.descricao],
        )?;
    }
    Ok(())
}

fn carregar(conn: &Connection, id: &str) -> Resultado<(String, Dados)> {
    let (codigo, mut d) = conn
        .query_row(
            "SELECT codigo, cliente, fornecedor, tipo, nome, fantasia, documento, ie, indicador_ie, telefone, celular,
                    email, cep, logradouro, numero, complemento, bairro, municipio, municipio_ibge, uf,
                    limite_credito, observacoes, ativo, dia_vencimento
               FROM pessoa WHERE id = ?1",
            [id],
            |l| {
                Ok((
                    l.get::<_, String>(0)?,
                    Dados {
                        cliente: l.get(1)?,
                        fornecedor: l.get(2)?,
                        tipo: l.get(3)?,
                        nome: l.get(4)?,
                        fantasia: l.get(5)?,
                        documento: l.get(6)?,
                        ie: l.get(7)?,
                        indicador_ie: l.get(8)?,
                        telefone: l.get(9)?,
                        celular: l.get(10)?,
                        email: l.get(11)?,
                        cep: l.get(12)?,
                        logradouro: l.get(13)?,
                        numero: l.get(14)?,
                        complemento: l.get(15)?,
                        bairro: l.get(16)?,
                        municipio: l.get(17)?,
                        municipio_ibge: l.get(18)?,
                        uf: l.get(19)?,
                        limite_credito: l.get(20)?,
                        dia_vencimento: l.get(23)?,
                        observacoes: l.get(21)?,
                        ativo: l.get(22)?,
                        veiculos: vec![],
                    },
                ))
            },
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Cadastro".into()))?;
    let mut consulta =
        conn.prepare_cached("SELECT placa, descricao FROM pessoa_veiculo WHERE pessoa_id = ?1 ORDER BY ordem")?;
    d.veiculos = consulta
        .query_map([id], |l| Ok(VeiculoFicha { placa: l.get(0)?, descricao: l.get(1)? }))?
        .collect::<Result<_, _>>()?;
    Ok((codigo, d))
}

/// Ficha para a tela.
pub fn ficha(conn: &Connection, id: &str) -> Resultado<PessoaFicha> {
    let (codigo, d) = carregar(conn, id)?;
    let (criado_em, atualizado_em, atualizado_por): (String, String, String) = conn.query_row(
        "SELECT p.criado_em, p.atualizado_em, COALESCE(u.nome, '')
           FROM pessoa p LEFT JOIN usuario u ON u.id = p.atualizado_por WHERE p.id = ?1",
        [id],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
    )?;
    let compras: i64 =
        conn.query_row("SELECT COUNT(*) FROM compra WHERE fornecedor_id = ?1 AND situacao = 'lancada'", [id], |l| {
            l.get(0)
        })?;
    let codigo_pendente = faixas::pessoa_esperando_confirmacao(conn, id)?;
    let codigo_aviso = if codigo.is_empty() {
        "Cadastro com código a definir. Confira em Duplicatas no assistente de XML.".to_string()
    } else {
        let outro: Option<String> = conn
            .query_row("SELECT nome FROM pessoa WHERE codigo = ?1 AND id <> ?2 LIMIT 1", params![codigo, id], |l| {
                l.get(0)
            })
            .optional()?;
        match (outro, codigo_pendente) {
            (Some(n), _) => {
                format!("O código {codigo} também é de \"{n}\". Confira os dois cadastros em Duplicatas no assistente de XML.")
            }
            (None, true) => format!(
                "O código {codigo} ainda não foi confirmado. Confira em Duplicatas no assistente de XML. Por enquanto, busque pelo nome."
            ),
            (None, false) => String::new(),
        }
    };
    Ok(PessoaFicha {
        id: id.to_string(),
        codigo,
        codigo_pendente,
        codigo_aviso,
        cliente: d.cliente,
        fornecedor: d.fornecedor,
        tipo: d.tipo,
        nome: d.nome,
        fantasia: d.fantasia,
        documento: documento::escrever(&d.documento),
        ie: d.ie,
        indicador_ie: d.indicador_ie,
        telefone: d.telefone,
        celular: d.celular,
        email: d.email,
        cep: documento::escrever_cep(&d.cep),
        logradouro: d.logradouro,
        numero: d.numero,
        complemento: d.complemento,
        bairro: d.bairro,
        municipio: d.municipio,
        municipio_ibge: d.municipio_ibge,
        uf: d.uf,
        limite_credito: d.limite_credito.map(numeros::escrever_dinheiro).unwrap_or_default(),
        dia_vencimento: d.dia_vencimento.map(|x| x.to_string()).unwrap_or_default(),
        observacoes: d.observacoes,
        ativo: d.ativo,
        veiculos: d
            .veiculos
            .into_iter()
            .map(|v| VeiculoFicha { placa: documento::escrever_placa(&v.placa), descricao: v.descricao })
            .collect(),
        criado_em,
        atualizado_em,
        atualizado_por,
        compras,
        historico: auditoria::historico(conn, "pessoa", id, 30)?,
        codigo_previsto: String::new(),
    })
}

// Só na consulta da ficha. As três leituras têm a mesma classe (Leitura).
// O histórico ampliado não faz parte do cadastro nem da resposta guardada pelo salvar.
fn historico_da_ficha(conn: &Connection, id: &str) -> Resultado<Vec<serde_json::Value>> {
    let mut eventos: Vec<_> =
        auditoria::historico(conn, "pessoa", id, -1)?.into_iter().map(|r| serde_json::json!(r)).collect();
    let mut consulta = conn.prepare(
        "SELECT v.criado_em, COALESCE(u.nome, ''), v.id, 'Venda ' || v.numero, v.total, 1
           FROM venda v LEFT JOIN usuario u ON u.id = v.vendedor_id
          WHERE v.cliente_id = ?1 AND v.tipo = 'venda' AND v.situacao = 'concluida'
          UNION ALL
         SELECT COALESCE(c.lancada_em, c.criado_em), COALESCE(u.nome, ''), c.id, 'NF ' || c.numero, c.total, 0
           FROM compra c LEFT JOIN usuario u ON u.id = c.lancada_por
          WHERE c.fornecedor_id = ?1 AND c.situacao = 'lancada'",
    )?;
    let linhas = consulta.query_map([id], |l| {
        let numero: String = l.get(3)?;
        let total = numeros::escrever_dinheiro(l.get(4)?);
        let mut evento = serde_json::json!({
            "quando": l.get::<_, String>(0)?, "usuario": l.get::<_, String>(1)?,
            "descricao": format!("{numero} · R$ {total}"), "detalhes": []
        });
        let chave = if l.get::<_, bool>(5)? { "vendaId" } else { "compraId" };
        evento[chave] = l.get::<_, String>(2)?.into();
        Ok(evento)
    })?;
    for linha in linhas {
        eventos.push(linha?);
    }
    eventos.sort_by(|a, b| b["quando"].as_str().cmp(&a["quando"].as_str()));
    Ok(eventos)
}

/// Ficha em branco. `papel` = "cliente" ou "fornecedor".
pub fn ficha_nova(conn: &Connection, papel: &str) -> Resultado<PessoaFicha> {
    let fornecedor = papel == "fornecedor";
    let codigo_previsto = faixas::previsto_de(conn, faixas::Uso::Pessoa)?.unwrap_or_default();
    let codigo_aviso = if let Some(m) = faixas::bloqueio(conn)? {
        faixas::texto_do_bloqueio(&m).to_string()
    } else if codigo_previsto.is_empty() {
        "Confira os códigos em Duplicatas no assistente de XML.".to_string()
    } else {
        String::new()
    };
    Ok(PessoaFicha {
        codigo: String::new(),
        codigo_previsto,
        codigo_aviso,
        cliente: !fornecedor,
        fornecedor,
        tipo: if fornecedor { "J".into() } else { "F".into() },
        indicador_ie: 9,
        ativo: true,
        ..Default::default()
    })
}

// Na ficha da peça, só caixa, acentos e espaços podem variar. A pontuação faz parte do nome.
fn chave_do_nome(nome: &str) -> String {
    use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
    nome.nfd().filter(|c| !is_combining_mark(*c) && !c.is_whitespace()).flat_map(char::to_lowercase).collect()
}

/// A reserva de escrita da peça já vale aqui. A próxima linha enxerga até o cadastro feito pela anterior.
pub(crate) fn fornecedor_da_peca(
    conn: &Connection,
    dispositivo: &str,
    usuario: &str,
    nome: &str,
    escolhido: &str,
    campo: &str,
) -> Resultado<String> {
    let chave = chave_do_nome(nome);
    if chave.is_empty() {
        return Err(Erro::campo(campo, "Digite o nome do fornecedor."));
    }
    let loja = crate::config::cnpj_configurado(conn)?;
    let mut consulta = conn.prepare_cached(
        "SELECT id, nome, ativo, documento FROM pessoa
          WHERE (fornecedor = 1 OR documento = ?1) AND (?2 = '' OR id = ?2)",
    )?;
    let mut linhas = consulta.query(params![loja, escolhido])?;
    let mut encontrado = None;
    while let Some(l) = linhas.next()? {
        if chave_do_nome(&l.get::<_, String>(1)?) != chave {
            continue;
        }
        if encontrado.is_some() {
            return Err(Erro::campo(campo, "Escolha na lista qual fornecedor tem esse nome."));
        }
        encontrado = Some((l.get::<_, String>(0)?, l.get::<_, bool>(2)?, l.get::<_, String>(3)?));
    }
    if let Some((id, ativo, documento)) = encontrado {
        conferir_documento_fornecedor(conn, &documento, campo)?;
        if !ativo {
            return Err(Erro::campo(campo, "Este fornecedor está inativo. Confira o cadastro."));
        }
        return Ok(id);
    }
    if !escolhido.is_empty() {
        return Err(Erro::campo(campo, "O cadastro mudou. Escolha o fornecedor de novo."));
    }
    if chave_do_nome(&crate::config::nome_loja(conn)?) == chave {
        return Err(Erro::campo(campo, "A própria loja não pode ser fornecedora."));
    }
    let mut ficha = ficha_nova(conn, "fornecedor")?;
    ficha.nome = nome.to_string();
    salvar_com_mudanca(conn, dispositivo, usuario, &ficha).map(|(id, _)| id).map_err(|e| match e {
        Erro::Validacao { mensagem, .. } => Erro::campo(campo, mensagem),
        outro => outro,
    })
}

/// As condições (" AND ...") que acham em `pessoa p` cada palavra do texto, com os valores postos no fim de `valores`.
/// Sem texto, nenhuma.
pub(crate) fn condicoes_da_busca(texto_busca: &str, valores: &mut Vec<Value>) -> String {
    let mut sql = String::new();
    let normal = texto::normalizar(texto_busca);
    let termos = normal.split_whitespace();
    // Evita construir uma árvore SQL por palavra para colagens longas.
    if termos.clone().count() > 10 {
        let mut soltos = Vec::new();
        let mut codigos = Vec::new();
        for t in termos {
            let limpo = documento::limpar(t).to_lowercase();
            if limpo.len() >= 4 && limpo.chars().any(|c| c.is_ascii_digit()) {
                codigos.push(limpo);
            } else {
                soltos.push(t);
            }
        }
        valores.push(Value::Text(serde_json::json!({"soltos":soltos,"codigos":codigos}).to_string()));
        let n = valores.len();
        return format!(
            " AND NOT EXISTS(SELECT 1 FROM json_each(?{n},'$.soltos') t WHERE instr(lower(p.busca),t.value)=0)
            AND NOT EXISTS(SELECT 1 FROM json_each(?{n},'$.codigos') t
                 WHERE instr(lower(replace(replace(replace(p.busca,'-',''),'.',''),'/','')),t.value)=0)"
        );
    }
    for t in termos {
        // Código, CPF/CNPJ ou telefone com pontuação: compara só os números e letras
        let limpo = documento::limpar(t).to_lowercase();
        let sem_sinais = limpo.len() >= 4 && limpo.chars().any(|c| c.is_ascii_digit());
        valores.push(Value::Text(format!("%{}%", if sem_sinais { limpo } else { t.to_lowercase() })));
        let n = valores.len();
        if sem_sinais {
            // O texto antigo do veículo conserva os sinais do modelo. Retirá-los
            // na comparação mantém a busca das fichas que já estão gravadas.
            sql.push_str(&format!(
                " AND (lower(p.busca) LIKE ?{n} OR
                  lower(replace(replace(replace(p.busca, '-', ''), '.', ''), '/', '')) LIKE ?{n})"
            ));
        } else {
            sql.push_str(&format!(" AND lower(p.busca) LIKE ?{n}"));
        }
    }
    sql
}

/// Busca por nome, fantasia, código, CPF/CNPJ, telefone, cidade ou placa.
/// `papel`: "cliente", "fornecedor" ou "" (todos).
pub fn buscar(
    conn: &Connection,
    texto_busca: &str,
    papel: &str,
    inativos: bool,
    limite: i64,
) -> Resultado<Vec<PessoaResumo>> {
    consultar_pessoas(conn, texto_busca, papel, inativos, Some(limite))
}

// A lista do cadastro mostra todas. As sugestões de outros campos continuam limitadas.
fn consultar_pessoas(
    conn: &Connection,
    texto_busca: &str,
    papel: &str,
    inativos: bool,
    limite: Option<i64>,
) -> Resultado<Vec<PessoaResumo>> {
    consultar_campos(conn, texto_busca, papel, inativos, limite, true)
}

fn consultar_campos(
    conn: &Connection,
    texto_busca: &str,
    papel: &str,
    inativos: bool,
    limite: Option<i64>,
    contatos: bool,
) -> Resultado<Vec<PessoaResumo>> {
    let mut sql = String::from(
        "SELECT p.id, p.codigo, p.nome, p.fantasia, p.documento, CASE WHEN p.celular <> '' THEN p.celular ELSE p.telefone END,
                CASE WHEN p.municipio <> '' THEN p.municipio || CASE WHEN p.uf <> '' THEN ' · ' || p.uf ELSE '' END ELSE '' END,
                p.cliente, p.fornecedor AND p.documento IS NOT ?1, p.ativo,
                (SELECT group_concat(placa, ' · ') FROM pessoa_veiculo v WHERE v.pessoa_id = p.id AND placa <> ''),
                p.codigo_validado = 0 AND p.codigo <> ''
           FROM pessoa p WHERE 1 = 1",
    );
    let mut valores = vec![Value::from(crate::config::cnpj_configurado(conn)?)];
    match papel {
        "cliente" => sql.push_str(" AND p.cliente = 1"),
        "fornecedor" => sql.push_str(" AND p.fornecedor = 1 AND p.documento IS NOT ?1"),
        _ => {}
    }
    if !inativos {
        sql.push_str(" AND p.ativo = 1");
    }
    let mut condicoes = condicoes_da_busca(texto_busca, &mut valores);
    if !contatos {
        // O índice p.busca inclui telefone e documento. Filtrar antes de ordenar e limitar.
        condicoes = condicoes.replace(
            "p.busca",
            "normalizar(p.nome || ' ' || p.fantasia || ' ' || p.codigo || ' ' || p.municipio || ' ' || p.bairro)",
        );
    }
    sql.push_str(&condicoes);
    if condicoes.is_empty() {
        sql.push_str(" ORDER BY p.atualizado_em DESC");
    } else {
        sql.push_str(" ORDER BY p.ativo DESC, p.nome COLLATE NOCASE");
    }
    if let Some(n) = limite {
        sql.push_str(&format!(" LIMIT {}", n.clamp(1, 1000)));
    }
    let mut consulta = conn.prepare(&sql)?;
    let linhas = consulta.query_map(params_from_iter(valores), |l| {
        let placas: Option<String> = l.get(10)?;
        Ok(PessoaResumo {
            id: l.get(0)?,
            codigo: l.get(1)?,
            codigo_pendente: l.get(11)?,
            nome: l.get(2)?,
            fantasia: l.get(3)?,
            documento: documento::escrever(&l.get::<_, String>(4)?),
            telefone: l.get(5)?,
            cidade: l.get(6)?,
            cliente: l.get(7)?,
            fornecedor: l.get(8)?,
            ativo: l.get(9)?,
            veiculos: placas
                .unwrap_or_default()
                .split(" · ")
                .filter(|p| !p.is_empty())
                .map(documento::escrever_placa)
                .collect::<Vec<_>>()
                .join(" · "),
        })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Quantas pessoas existem com esse papel.
pub fn total(conn: &Connection, papel: &str) -> Resultado<i64> {
    let sql = match papel {
        "cliente" => "SELECT COUNT(*) FROM pessoa WHERE cliente = 1 AND ativo = 1",
        "fornecedor" => {
            let loja = crate::config::cnpj_configurado(conn)?;
            return Ok(conn.query_row(
                "SELECT COUNT(*) FROM pessoa WHERE fornecedor = 1 AND ativo = 1 AND documento IS NOT ?1",
                [loja],
                |l| l.get(0),
            )?);
        }
        _ => "SELECT COUNT(*) FROM pessoa WHERE ativo = 1",
    };
    Ok(conn.query_row(sql, [], |l| l.get(0))?)
}

/// Dados do emitente de uma nota de compra.
#[derive(Debug, Default, Clone)]
pub struct Emitente {
    pub documento: String,
    pub nome: String,
    pub fantasia: String,
    pub ie: String,
    pub email: String,
    pub telefone: String,
    pub cep: String,
    pub logradouro: String,
    pub numero: String,
    pub complemento: String,
    pub bairro: String,
    pub municipio: String,
    pub municipio_ibge: String,
    pub uf: String,
}

pub(crate) type EscolhasFornecedor = std::collections::BTreeMap<String, String>;

#[derive(Debug, Serialize)]
pub struct FornecedorConferir {
    documento: String,
    pub(crate) nome: String,
    fichas: Vec<FichaFornecedorNota>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FichaFornecedorNota {
    id: String,
    nome: String,
    codigo: String,
    municipio: String,
    ativo: bool,
    caixa: String,
    criado_em: String,
}

pub(crate) fn conferir_fornecedor(
    conn: &Connection,
    doc: &str,
    nome: &str,
    escolha: Option<&String>,
) -> Resultado<Option<FornecedorConferir>> {
    conferir_documento_fornecedor(conn, doc, "fornecedorEscolhido")?;
    let mut stmt = conn.prepare_cached(
        "SELECT id,nome,codigo,municipio,ativo,criado_em FROM pessoa
          WHERE documento=?1 AND documento<>'' ORDER BY nome,codigo,id",
    )?;
    let mut fichas = stmt
        .query_map([doc], |r| {
            Ok(FichaFornecedorNota {
                id: r.get(0)?,
                nome: r.get(1)?,
                codigo: r.get(2)?,
                municipio: r.get(3)?,
                ativo: r.get(4)?,
                caixa: String::new(),
                criado_em: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let resolvido = match escolha {
        Some(id) => fichas.iter().any(|f| f.ativo && &f.id == id),
        None => fichas.is_empty() || (fichas.len() == 1 && fichas[0].ativo),
    };
    if resolvido {
        return Ok(None);
    }
    // pessoa.dispositivo acompanha a edição. Só a criação identifica a origem.
    let mut origem = conn.prepare_cached(
        "SELECT dispositivo FROM auditoria WHERE entidade='pessoa' AND entidade_id=?1 AND acao='pessoa.criar'
          ORDER BY quando,id LIMIT 1",
    )?;
    for ficha in &mut fichas {
        if let Some(dispositivo) = origem.query_row([&ficha.id], |l| l.get::<_, String>(0)).optional()? {
            ficha.caixa = crate::caminhos::nome_do_caixa(conn, &dispositivo)?;
        }
    }
    Ok(Some(FornecedorConferir { documento: doc.to_string(), nome: nome.to_string(), fichas }))
}

pub(crate) fn falta_escolher_fornecedor() -> Erro {
    Erro::campo("fornecedorEscolhido", "Confira o fornecedor e escolha uma ficha ativa para a nota.")
}

/// A escolha feita na conferência mantém a ficha e o que foi escrito nela.
pub(crate) fn completar_fornecedor(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    mut f: PessoaFicha,
    e: &Emitente,
) -> Resultado<()> {
    f.documento = e.documento.clone();
    if f.indicador_ie != 2 && f.ie.is_empty() {
        f.ie = e.ie.clone();
    }
    for (campo, dado) in [
        (&mut f.fantasia, &e.fantasia),
        (&mut f.telefone, &e.telefone),
        (&mut f.email, &e.email),
        (&mut f.cep, &e.cep),
        (&mut f.logradouro, &e.logradouro),
        (&mut f.numero, &e.numero),
        (&mut f.complemento, &e.complemento),
        (&mut f.bairro, &e.bairro),
        (&mut f.municipio, &e.municipio),
        (&mut f.municipio_ibge, &e.municipio_ibge),
        (&mut f.uf, &e.uf),
    ] {
        if campo.trim().is_empty() {
            campo.clone_from(dado);
        }
    }
    salvar_com_mudanca(conn, dispositivo, usuario_id, &f)?;
    Ok(())
}

/// Acha o fornecedor pelo CNPJ/CPF ou cadastra com os dados da nota.
/// Se já existe só como cliente, passa a ser fornecedor também.
/// Devolve (id, foi_criado).
pub fn garantir_fornecedor(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    e: &Emitente,
) -> Resultado<(String, bool)> {
    garantir_pela_nota(conn, dispositivo, usuario_id, e, false, "Cadastrado pela nota de compra")
}

/// FI-3 (a), R17 (decisão do proprietário de 25/11/2026): a pessoa passa a ser
/// também cliente, com registro de quando (o do histórico) e por quê. Quem já é
/// cliente não muda.
pub fn passar_a_cliente(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    id: &str,
    motivo: &str,
) -> Resultado<()> {
    let mudou = conn.execute("UPDATE pessoa SET cliente = 1 WHERE id = ?1 AND cliente = 0", [id])?;
    if mudou > 0 {
        auditoria::registrar(
            conn,
            dispositivo,
            Some(usuario_id),
            "pessoa.alterar",
            "pessoa",
            id,
            &["Passou a ser cliente".into(), motivo.into()],
        )?;
    }
    Ok(())
}

/// Acha a pessoa pelo CPF/CNPJ ou cadastra com os dados da nota, como
/// cliente (`cliente` = true) ou fornecedor. Se já existe com o outro papel,
/// passa a ter os dois. Devolve (id, foi_criado).
/// N07: o índice de `pessoa.documento` é parcial (`WHERE documento <> ''`); só
/// é usado se a consulta também disser `documento <> ''`. Os chamadores já
/// excluem o documento vazio, então o resultado não muda.
pub(crate) const SQL_PESSOA_PELO_DOCUMENTO: &str =
    "SELECT id, cliente, fornecedor FROM pessoa WHERE documento = ?1 AND documento <> ''";
/// N07: o mesmo, para o nome de outra pessoa com o documento (salvar).
pub(crate) const SQL_DOCUMENTO_DE_OUTRA: &str =
    "SELECT nome FROM pessoa WHERE documento = ?1 AND documento <> '' AND id <> ?2";

pub fn garantir_pela_nota(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    e: &Emitente,
    cliente: bool,
    origem: &str,
) -> Resultado<(String, bool)> {
    garantir_ficha_da_nota(conn, dispositivo, usuario_id, e, cliente, origem, None)
}

pub(crate) fn garantir_ficha_da_nota(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    e: &Emitente,
    cliente: bool,
    origem: &str,
    escolha: Option<&String>,
) -> Resultado<(String, bool)> {
    let doc = documento::limpar(&e.documento);
    if !cliente && conferir_fornecedor(conn, &doc, &e.nome, escolha)?.is_some() {
        return Err(falta_escolher_fornecedor());
    }
    if !doc.is_empty() {
        let linha = |l: &rusqlite::Row<'_>| Ok((l.get(0)?, l.get(1)?, l.get(2)?));
        let achou: Option<(String, bool, bool)> = if let Some(id) = escolha {
            Some(
                conn.query_row(
                    "SELECT id,cliente,fornecedor FROM pessoa WHERE documento=?1 AND id=?2 AND ativo=1",
                    params![doc, id],
                    linha,
                )
                .optional()?
                .ok_or_else(falta_escolher_fornecedor)?,
            )
        } else {
            conn.query_row(SQL_PESSOA_PELO_DOCUMENTO, [&doc], linha).optional()?
        };
        if let Some((id, eh_cliente, eh_fornecedor)) = achou {
            if cliente && !eh_cliente {
                conn.execute("UPDATE pessoa SET cliente = 1 WHERE id = ?1", [&id])?;
                auditoria::registrar(
                    conn,
                    dispositivo,
                    Some(usuario_id),
                    "pessoa.alterar",
                    "pessoa",
                    &id,
                    &["Passou a ser cliente".into()],
                )?;
            }
            if !cliente && !eh_fornecedor {
                conn.execute("UPDATE pessoa SET fornecedor = 1 WHERE id = ?1", [&id])?;
                auditoria::registrar(
                    conn,
                    dispositivo,
                    Some(usuario_id),
                    "pessoa.alterar",
                    "pessoa",
                    &id,
                    &["Passou a ser fornecedor".into()],
                )?;
            }
            return Ok((id, false));
        }
    }
    let dados = Dados {
        cliente,
        fornecedor: !cliente,
        tipo: if doc.len() == 11 { "F".into() } else { "J".into() },
        nome: corta(&texto::limpar(&e.nome), 100),
        fantasia: corta(&texto::limpar(&e.fantasia), 60),
        documento: doc,
        ie: corta(&documento::limpar(&e.ie), 14),
        indicador_ie: if documento::limpar(&e.ie).is_empty() { 9 } else { 1 },
        telefone: corta(&documento::escrever_telefone(&e.telefone), 20),
        celular: String::new(),
        email: corta(e.email.trim(), 100),
        cep: documento::digitos(&e.cep),
        logradouro: corta(&texto::limpar(&e.logradouro), 80),
        numero: corta(&texto::limpar(&e.numero), 20),
        complemento: corta(&texto::limpar(&e.complemento), 60),
        bairro: corta(&texto::limpar(&e.bairro), 60),
        municipio: corta(&texto::limpar(&e.municipio), 60),
        municipio_ibge: documento::digitos(&e.municipio_ibge),
        uf: e.uf.to_uppercase(),
        limite_credito: None,
        dia_vencimento: None,
        observacoes: String::new(),
        ativo: true,
        veiculos: vec![],
    };
    let nome = if !dados.nome.is_empty() {
        dados.nome.clone()
    } else if cliente {
        "Cliente sem nome".to_string()
    } else {
        "Fornecedor sem nome".to_string()
    };
    let dados = Dados { nome, ..dados };
    let id = tempo::novo_id();
    let codigo = codigo_novo(conn)?;
    gravar(conn, dispositivo, usuario_id, &id, Codigo { texto: &codigo, validado: 1 }, &dados, true)?;
    auditoria::registrar(conn, dispositivo, Some(usuario_id), "pessoa.criar", "pessoa", &id, &[origem.to_string()])?;
    Ok((id, true))
}

fn corta(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// R10 (D-AUD-9, LGPD, decisão do proprietário de 25/11/2026): a partir da 0.9.19, do telefone e do celular o
/// histórico guarda só que mudaram, sem o número antigo (nem o novo, que está no cadastro). O que já estava no
/// histórico fica como está. Decisão 4 do proprietário (25/11/2026): o mesmo para o e-mail e o endereço (CEP, rua,
/// número, complemento e bairro); a cidade e a UF continuam com o antes e o depois.
const SO_QUE_MUDOU: [&str; 8] = ["Telefone", "Celular", "E-mail", "CEP", "Endereço", "Número", "Complemento", "Bairro"];

fn diferencas(a: &Dados, b: &Dados) -> Vec<String> {
    let mut v = Vec::new();
    let mut campo = |rotulo: &str, x: &str, y: &str| {
        if x != y && SO_QUE_MUDOU.contains(&rotulo) {
            v.push(format!("{rotulo} alterado"));
        } else if x != y {
            let t = |s: &str| if s.is_empty() { "—".to_string() } else { s.to_string() };
            v.push(format!("{rotulo}: {} → {}", t(x), t(y)));
        }
    };
    campo("Nome", &a.nome, &b.nome);
    campo("Fantasia", &a.fantasia, &b.fantasia);
    campo("CPF/CNPJ", &documento::escrever(&a.documento), &documento::escrever(&b.documento));
    campo("IE", &a.ie, &b.ie);
    campo("Telefone", &a.telefone, &b.telefone);
    campo("Celular", &a.celular, &b.celular);
    campo("E-mail", &a.email, &b.email);
    campo("CEP", &a.cep, &b.cep);
    campo("Endereço", &a.logradouro, &b.logradouro);
    campo("Número", &a.numero, &b.numero);
    campo("Complemento", &a.complemento, &b.complemento);
    campo("Bairro", &a.bairro, &b.bairro);
    campo("Cidade", &a.municipio, &b.municipio);
    campo("UF", &a.uf, &b.uf);
    let lim = |x: Option<i64>| x.map(numeros::escrever_dinheiro).unwrap_or_default();
    campo("Limite de crédito", &lim(a.limite_credito), &lim(b.limite_credito));
    let dia = |x: Option<i64>| x.map(|d| d.to_string()).unwrap_or_default();
    campo("Dia do vencimento", &dia(a.dia_vencimento), &dia(b.dia_vencimento));
    if a.cliente != b.cliente {
        v.push(if b.cliente { "Passou a ser cliente".into() } else { "Deixou de ser cliente".into() });
    }
    if a.fornecedor != b.fornecedor {
        v.push(if b.fornecedor { "Passou a ser fornecedor".into() } else { "Deixou de ser fornecedor".into() });
    }
    if a.observacoes != b.observacoes {
        v.push("Observações alteradas".into());
    }
    if a.veiculos != b.veiculos {
        v.push(format!("Carros: {} → {}", a.veiculos.len(), b.veiculos.len()));
    }
    if a.ativo != b.ativo {
        v.push(if b.ativo { "Reativado".into() } else { "Desativado".into() });
    }
    if v.is_empty() && (a.tipo != b.tipo || a.indicador_ie != b.indicador_ie || a.municipio_ibge != b.municipio_ibge) {
        v.push("Dados fiscais alterados".into());
    }
    v
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos do cadastro de clientes e fornecedores (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::despacho::{ler, marcar_feita, Classe, Comando, Id, Pedido};
    use crate::erro::Resultado;
    use crate::pessoas;

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "pessoas_buscar", classe: Classe::Leitura, funcao: pessoas_buscar },
        Comando { nome: "pessoa_nova", classe: Classe::Leitura, funcao: pessoa_nova },
        Comando { nome: "pessoa_abrir", classe: Classe::Leitura, funcao: pessoa_abrir },
        Comando { nome: "pessoa_salvar", classe: Classe::Caixa, funcao: pessoa_salvar },
    ];

    fn pessoas_buscar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let coberto = dados["origem"] == "financeiro" && !p.financeiro_visivel;
        let d: BuscaPessoas = ler(dados)?;
        let itens = if coberto {
            let limite = (!d.completa).then_some(d.limite.unwrap_or(200));
            super::consultar_campos(p.conn, &d.texto, &d.papel, d.inativos, limite, false)?
        } else if d.completa {
            super::consultar_pessoas(p.conn, &d.texto, &d.papel, d.inativos, None)?
        } else {
            pessoas::buscar(p.conn, &d.texto, &d.papel, d.inativos, d.limite.unwrap_or(200))?
        };
        let total = pessoas::total(p.conn, &d.papel)?;
        Ok(json!({ "itens": itens, "total": total }))
    }

    fn pessoa_nova(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Papel = ler(dados)?;
        Ok(json!(pessoas::ficha_nova(p.conn, &d.papel)?))
    }

    fn pessoa_abrir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let completo = dados["historicoCompleto"] == true;
        let d: Id = ler(dados)?;
        let mut resposta = json!(pessoas::ficha(p.conn, &d.id)?);
        if completo {
            resposta["historico"] = Value::Array(super::historico_da_ficha(p.conn, &d.id)?);
        }
        Ok(resposta)
    }

    fn pessoa_salvar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let ficha: pessoas::PessoaFicha = ler(dados)?;
        // R24 (DP-23): o limite de crédito é do gerente; a mudança fica no
        // registro do cadastro ("pessoa.alterar").
        if pessoas::muda_limite(p.conn, &ficha)? {
            p.exigir("limite_credito")?;
        }
        let tx = p.conn.transaction()?;
        let (id, mudou) = super::salvar_com_mudanca(&tx, p.disp, p.usuario_id, &ficha)?;
        if let Some(op) = p.operacao.as_mut() {
            op.sem_mudanca = !mudou;
        }
        let resposta = json!(pessoas::ficha(&tx, &id)?);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct BuscaPessoas {
        texto: String,
        papel: String,
        inativos: bool,
        completa: bool,
        limite: Option<i64>,
    }

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Papel {
        papel: String,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::usuarios;

    fn base() -> (Banco, String) {
        let b = Banco::em_memoria().unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap();
        (b, u.id)
    }

    #[test]
    fn historico_da_ficha_separa_pessoas_e_so_traz_operacoes_concluidas() {
        let (b, _, id, outra) = loja_com_ficha_mista();
        b.conn.execute(
            "INSERT INTO venda (id, tipo, numero, dispositivo, caixa_nome, situacao, cliente_id, subtotal, total, criado_em)
             VALUES ('v', 'venda', 7, 'd', 'C', 'concluida', ?1, 120, 120, '2026-12-12'),
                    ('o', 'orcamento', 8, 'd', 'C', 'aberto', ?1, 120, 120, '2026-12-13')",
            [&id],
        ).unwrap();
        b.conn
            .execute(
                "INSERT INTO compra (id, fornecedor_id, numero, total, situacao, criado_em, dispositivo)
             VALUES ('c', ?1, '9431', 500, 'lancada', '2026-12-13', 'd'),
                    ('r', ?1, '9432', 500, 'rascunho', '2026-12-14', 'd')",
                [&id],
            )
            .unwrap();
        let h = historico_da_ficha(&b.conn, &id).unwrap();
        let mov: Vec<_> = h.iter().filter(|e| e.get("compraId").is_some() || e.get("vendaId").is_some()).collect();
        assert_eq!(mov.len(), 2);
        assert_eq!(mov[0]["compraId"], "c");
        assert_eq!(mov[1]["vendaId"], "v");
        assert_eq!(mov[1]["descricao"], "Venda 7 · R$ 1,20");
        let h = historico_da_ficha(&b.conn, &outra).unwrap();
        assert!(h.iter().all(|e| e.get("compraId").is_none() && e.get("vendaId").is_none()));
    }

    #[test]
    fn lista_completa_de_clientes_mantem_as_sugestoes_limitadas() {
        let (b, u) = base();
        let mut f = ficha_nova(&b.conn, "cliente").unwrap();
        for i in 0..201 {
            f.nome = format!("Cliente de teste {i}");
            salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        }
        assert_eq!(buscar(&b.conn, "teste", "cliente", false, 10).unwrap().len(), 10);
        assert_eq!(consultar_pessoas(&b.conn, "teste", "cliente", false, None).unwrap().len(), 201);
        assert!(consultar_pessoas(&b.conn, "teste", "fornecedor", false, None).unwrap().is_empty());
    }

    #[test]
    fn pec07_modelo_com_pontuacao_na_busca_de_cliente() {
        let (b, u) = base();
        let mut f = ficha_nova(&b.conn, "cliente").unwrap();
        f.nome = "Cliente de teste".into();
        f.veiculos = vec![VeiculoFicha { placa: String::new(), descricao: "CG-160 Modelo.300".into() }];
        let id = salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        for termo in ["CG-160", "cg160", "cliente CG-160", "Modelo.300", "modelo300"] {
            let pessoas = buscar(&b.conn, termo, "cliente", false, 10).unwrap();
            assert!(pessoas.iter().any(|p| p.id == id), "busca {termo}");
        }
        assert!(buscar(&b.conn, "outro cg160", "cliente", false, 10).unwrap().is_empty());
    }

    #[test]
    fn cadastra_busca_e_altera() {
        let (b, u) = base();
        let mut f = ficha_nova(&b.conn, "cliente").unwrap();
        f.nome = "  José   da Silva ".into();
        f.documento = "529.982.247-25".into();
        f.celular = "(15) 99999-1234".into();
        f.municipio = "Avaré".into();
        f.uf = "sp".into();
        f.veiculos = vec![VeiculoFicha { placa: "abc-1234".into(), descricao: "Gol G5 1.6".into() }];
        let id = salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        let lida = ficha(&b.conn, &id).unwrap();
        assert_eq!(lida.nome, "José da Silva");
        assert_eq!(lida.documento, "529.982.247-25");
        assert_eq!(lida.tipo, "F");
        assert_eq!(lida.uf, "SP");
        assert_eq!(lida.veiculos[0].placa, "ABC-1234");

        for termo in ["jose", "52998224725", "529.982", "abc1234", "avare", "99999"] {
            let r = buscar(&b.conn, termo, "cliente", false, 50).unwrap();
            assert_eq!(r.len(), 1, "busca {termo}");
        }
        assert!(buscar(&b.conn, "jose", "fornecedor", false, 50).unwrap().is_empty());

        // documento repetido
        let mut outra = ficha_nova(&b.conn, "cliente").unwrap();
        outra.nome = "Outro".into();
        outra.documento = "52998224725".into();
        let e = salvar(&b.conn, &b.dispositivo, &u, &outra).unwrap_err();
        assert_eq!(e.nome_do_campo(), Some("documento"));
        assert_eq!(e.to_string(), "Este documento já está cadastrado em “José da Silva”.");
        // código repetido
        let mut outra = ficha_nova(&b.conn, "cliente").unwrap();
        outra.nome = "Outro".into();
        outra.codigo = lida.codigo.clone();
        let e = salvar(&b.conn, &b.dispositivo, &u, &outra).unwrap_err();
        assert_eq!(e.to_string(), format!("O código {} já é de “José da Silva”.", lida.codigo));

        // alterar registra no histórico
        let mut f2 = lida.clone();
        f2.telefone = "(15) 3552-0000".into();
        salvar(&b.conn, &b.dispositivo, &u, &f2).unwrap();
        let h = ficha(&b.conn, &id).unwrap().historico;
        assert!(h[0].detalhes.iter().any(|d| d.starts_with("Telefone")));
    }

    /// R10 (D-AUD-9, LGPD, decisão do proprietário de 25/11/2026): mudar o telefone ou o celular deixa no histórico
    /// só "Telefone alterado" / "Celular alterado", sem os números. Antes ficava "Telefone: antigo → novo". Os
    /// outros campos continuam como antes.
    #[test]
    fn r10_historico_sem_o_telefone_antigo() {
        let (b, u) = base();
        let mut f = ficha_nova(&b.conn, "cliente").unwrap();
        f.nome = "Maria da Silva".into();
        f.telefone = "(15) 3551-1111".into();
        f.celular = "(15) 99111-2222".into();
        let id = salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        let mut f2 = ficha(&b.conn, &id).unwrap();
        f2.telefone = "(15) 3552-3333".into();
        f2.celular = "(15) 99444-5555".into();
        f2.bairro = "Centro".into();
        f2.email = "maria@exemplo.com.br".into();
        f2.logradouro = "Rua das Flores".into();
        f2.numero = "123".into();
        // B7 da revisão R6: o CEP e o complemento também.
        f2.cep = "18010-777".into();
        f2.complemento = "Fundos 9B".into();
        f2.municipio = "Sorocaba".into();
        salvar(&b.conn, &b.dispositivo, &u, &f2).unwrap();
        let detalhes = ficha(&b.conn, &id).unwrap().historico[0].detalhes.clone();
        assert!(detalhes.contains(&"Telefone alterado".to_string()), "{detalhes:?}");
        assert!(detalhes.contains(&"Celular alterado".to_string()), "{detalhes:?}");
        for numero in ["3551", "1111", "99111", "2222", "3552", "3333", "99444", "5555"] {
            assert!(detalhes.iter().all(|d| !d.contains(numero)), "o número {numero} ficou no histórico: {detalhes:?}");
        }
        // Decisão 4: o e-mail e o endereço também, só que mudaram.
        for rotulo in ["E-mail", "Endereço", "Número", "Bairro", "CEP", "Complemento"] {
            assert!(detalhes.contains(&format!("{rotulo} alterado")), "{rotulo}: {detalhes:?}");
        }
        for dado in ["maria@", "Flores", "Centro", "123", "18010", "Fundos"] {
            assert!(detalhes.iter().all(|d| !d.contains(dado)), "{dado} ficou no histórico: {detalhes:?}");
        }
        assert!(detalhes.iter().any(|d| d == "Cidade: — → Sorocaba"), "os outros campos como antes: {detalhes:?}");
    }

    #[test]
    fn confere_campos() {
        let (b, u) = base();
        let mut f = ficha_nova(&b.conn, "fornecedor").unwrap();
        f.nome = "Distribuidora".into();
        f.documento = "11.222.333/0001-82".into();
        assert_eq!(salvar(&b.conn, &b.dispositivo, &u, &f).unwrap_err().nome_do_campo(), Some("documento"));
        f.documento = "11.222.333/0001-81".into();
        f.email = "errado@".into();
        assert_eq!(salvar(&b.conn, &b.dispositivo, &u, &f).unwrap_err().nome_do_campo(), Some("email"));
        f.email = "vendas@dist.com.br".into();
        f.cliente = false;
        f.fornecedor = false;
        assert_eq!(salvar(&b.conn, &b.dispositivo, &u, &f).unwrap_err().nome_do_campo(), Some("cliente"));
        f.fornecedor = true;
        let id = salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        assert_eq!(ficha(&b.conn, &id).unwrap().tipo, "J");
    }

    /// PEND-19: cadastro com CNPJ alfanumérico (digitado com pontuação e
    /// minúsculas), busca e fornecedor vindo da nota.
    #[test]
    fn pend19_cnpj_alfanumerico_no_cadastro() {
        let (b, u) = base();
        let mut f = ficha_nova(&b.conn, "fornecedor").unwrap();
        f.nome = "Distribuidora Alfa".into();
        f.documento = "12.abc.345/01de-36".into();
        let e = salvar(&b.conn, &b.dispositivo, &u, &f).unwrap_err();
        assert_eq!(e.nome_do_campo(), Some("documento"));
        assert!(e.to_string().contains("letras"), "{e}");
        f.documento = "12.abc.345/01de-35".into();
        let id = salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        let fi = ficha(&b.conn, &id).unwrap();
        assert_eq!(fi.documento, "12.ABC.345/01DE-35");
        assert_eq!(fi.tipo, "J");
        let achados = buscar(&b.conn, "12abc345", "", false, 10).unwrap();
        assert!(achados.iter().any(|p| p.id == id), "busca pelo CNPJ com letras");
        let nota = Emitente { documento: "12ABC34501DE35".into(), nome: "Outro nome".into(), ..Default::default() };
        let (id2, criado) = garantir_fornecedor(&b.conn, &b.dispositivo, &u, &nota).unwrap();
        assert_eq!((id2.as_str(), criado), (id.as_str(), false), "a nota acha o mesmo cadastro");
    }

    #[test]
    fn mor09_preserva_0800_na_ficha_e_no_fornecedor_da_nota() {
        let (b, u) = base();
        let telefone = "0800 000 0000";
        let mut f = ficha_nova(&b.conn, "cliente").unwrap();
        f.nome = "Cliente de teste".into();
        f.telefone = telefone.into();
        let cliente = salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        assert_eq!(ficha(&b.conn, &cliente).unwrap().telefone, telefone);
        let e = Emitente { nome: "Fornecedor de teste".into(), telefone: telefone.into(), ..Default::default() };
        let (id, _) = garantir_pela_nota(&b.conn, &b.dispositivo, &u, &e, false, "Teste").unwrap();
        assert_eq!(ficha(&b.conn, &id).unwrap().telefone, telefone);
    }

    fn loja_com_ficha_mista() -> (Banco, String, String, String) {
        let (b, u) = base();
        let mut f = ficha_nova(&b.conn, "fornecedor").unwrap();
        f.nome = "Empresa A de teste".into();
        f.cliente = true;
        f.documento = "12.abc.345/01de-35".into();
        let mista = salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        f.nome = "Empresa B de teste".into();
        f.cliente = false;
        f.documento = String::new();
        let outra = salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        crate::config::gravar(&b.conn, "loja_cnpj", "12.abc.345/01de-35").unwrap();
        (b, u, mista, outra)
    }

    #[test]
    fn r13_busca_filtra_a_loja_antes_do_limite_sem_perder_o_cliente() {
        let (b, _, mista, outra) = loja_com_ficha_mista();
        let c = &b.conn;
        for inativos in [false, true] {
            let lista = buscar(c, "empresa", "fornecedor", inativos, 1).unwrap();
            assert_eq!(lista.len(), 1);
            assert_eq!(lista[0].id, outra);
            assert!(buscar(c, "12abc345", "fornecedor", inativos, 10).unwrap().is_empty());
        }
        for papel in ["", "cliente"] {
            let lista = buscar(c, "12abc345", papel, false, 10).unwrap();
            assert_eq!(lista.len(), 1);
            assert!(lista[0].cliente && !lista[0].fornecedor);
            assert_eq!(lista[0].id, mista);
        }
        assert_eq!(total(c, "cliente").unwrap(), 1);
        assert_eq!(total(c, "").unwrap(), 2);
    }

    #[test]
    fn r13_total_de_fornecedores_acompanha_o_documento_sem_regravar_ficha() {
        let (b, u, id, _) = loja_com_ficha_mista();
        let c = &b.conn;
        assert_eq!(total(c, "fornecedor").unwrap(), 1);
        let mut f = ficha(c, &id).unwrap();
        assert!(f.ativo && f.cliente && f.fornecedor);
        f.nome = "Cliente de teste".into();
        salvar(c, &b.dispositivo, &u, &f).unwrap();
        crate::config::gravar(c, "loja_cnpj", "11.222.333/0001-81").unwrap();
        assert_eq!(total(c, "fornecedor").unwrap(), 2);
        assert_eq!(buscar(c, "12abc345", "fornecedor", false, 10).unwrap()[0].id, id);
        assert!(ficha(c, &id).unwrap().cliente);
    }

    #[test]
    fn r13_nota_nao_promove_a_loja_a_fornecedor_nem_com_escolha() {
        let (b, u, id, _) = loja_com_ficha_mista();
        let e = Emitente { documento: "12ABC34501DE35".into(), nome: "Empresa de teste".into(), ..Default::default() };
        for escolha in [None, Some(&id)] {
            let erro = garantir_ficha_da_nota(&b.conn, &b.dispositivo, &u, &e, false, "Teste", escolha).unwrap_err();
            assert!(erro.to_string().contains("loja"));
        }
        assert_eq!(garantir_pela_nota(&b.conn, &b.dispositivo, &u, &e, true, "Teste").unwrap(), (id, false));
    }

    #[test]
    fn r13_cadastro_nao_cria_fornecedor_com_documento_da_loja() {
        let (b, u) = base();
        crate::config::gravar(&b.conn, "loja_cnpj", "12ABC34501DE35").unwrap();
        let mut f = ficha_nova(&b.conn, "fornecedor").unwrap();
        f.nome = "Empresa de teste".into();
        f.documento = "12.abc.345/01de-35".into();
        assert_eq!(salvar(&b.conn, &b.dispositivo, &u, &f).unwrap_err().nome_do_campo(), Some("documento"));
        f.cliente = true;
        f.fornecedor = false;
        f.id = salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        f.fornecedor = true;
        assert!(salvar(&b.conn, &b.dispositivo, &u, &f).is_err());
        assert_eq!(total(&b.conn, "cliente").unwrap(), 1);
        assert!(!ficha(&b.conn, &f.id).unwrap().fornecedor);
    }

    #[test]
    fn r13_pagar_reconfere_o_fornecedor_antes_de_criar_conta_manual() {
        let (b, u, mista, outra) = loja_com_ficha_mista();
        let mut e = crate::pagar::LancamentoEntrada {
            fornecedor_id: outra,
            parcelas: 1,
            valor: "1,00".into(),
            ..Default::default()
        };
        let id = crate::pagar::lancar(&b.conn, &b.dispositivo, &u, &e).unwrap();
        e.fornecedor_id = mista;
        let erro = crate::pagar::lancar(&b.conn, &b.dispositivo, &u, &e).unwrap_err();
        assert_eq!(erro.nome_do_campo(), Some("fornecedorId"));
        assert_eq!(b.conn.query_row("SELECT id FROM conta_pagar", [], |l| l.get::<_, String>(0)).unwrap(), id[0]);
        assert_eq!(b.conn.query_row("SELECT COUNT(*) FROM conta_pagar", [], |l| l.get::<_, i64>(0)).unwrap(), 1);
    }

    #[test]
    fn fornecedor_da_nota() {
        let (b, u) = base();
        let e = Emitente {
            documento: "11222333000181".into(),
            nome: "Distribuidora Teste Ltda".into(),
            uf: "SP".into(),
            ..Default::default()
        };
        let (id, criado) = garantir_fornecedor(&b.conn, &b.dispositivo, &u, &e).unwrap();
        assert!(criado);
        let (id2, criado2) = garantir_fornecedor(&b.conn, &b.dispositivo, &u, &e).unwrap();
        assert_eq!(id, id2);
        assert!(!criado2);
        assert!(ficha(&b.conn, &id).unwrap().fornecedor);
    }
}
