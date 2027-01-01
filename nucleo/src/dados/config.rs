//! Configurações da loja, deste computador e das tabelas de preço.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::erro::{Erro, Resultado};
use crate::numeros;
use crate::{documento, texto};

/// Lê uma configuração.
pub fn ler(conn: &Connection, chave: &str) -> Resultado<Option<String>> {
    Ok(conn.query_row("SELECT valor FROM config WHERE chave = ?1", [chave], |l| l.get(0)).optional()?)
}

/// Grava (ou troca) uma configuração.
pub fn gravar(conn: &Connection, chave: &str, valor: &str) -> Resultado<()> {
    conn.execute(
        "INSERT INTO config (chave, valor) VALUES (?1, ?2)
         ON CONFLICT (chave) DO UPDATE SET valor = excluded.valor",
        params![chave, valor],
    )?;
    Ok(())
}

/// Nome da loja (vazio se ainda não foi informado).
pub fn nome_loja(conn: &Connection) -> Resultado<String> {
    Ok(ler(conn, "loja_nome")?.unwrap_or_default())
}

/// Nome deste computador, como "Caixa 1".
pub fn nome_caixa(conn: &Connection) -> Resultado<String> {
    Ok(ler(conn, "caixa_nome")?.unwrap_or_else(|| "Caixa 1".to_string()))
}

/// A chave da loja (viaja para todos os computadores) com o dispositivo do computador da gaveta; vazia = desligada
/// (cada computador com o seu caixa, como sempre).
pub const CHAVE_GAVETA: &str = "caixa_loja_gaveta";

/// O dispositivo do computador da gaveta, com a opção ligada.
pub fn gaveta_da_loja(conn: &Connection) -> Resultado<Option<String>> {
    Ok(ler(conn, CHAVE_GAVETA)?.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()))
}

/// Com a opção ligada e este computador fora da gaveta: o dispositivo da gaveta.
pub(crate) fn fora_da_gaveta(conn: &Connection, dispositivo: &str) -> Resultado<Option<String>> {
    Ok(gaveta_da_loja(conn)?.filter(|g| g != dispositivo))
}

/// O nome do computador da gaveta, para as mensagens.
pub fn nome_da_gaveta(conn: &Connection, gaveta: &str) -> Resultado<String> {
    if ler(conn, "dispositivo_id")?.as_deref() == Some(gaveta) {
        return nome_caixa(conn);
    }
    let nome: Option<String> = conn
        .query_row(
            "SELECT nome FROM sync_par WHERE dispositivo = ?1 AND nome <> ''
             UNION ALL SELECT caixa_nome FROM caixa_sessao WHERE dispositivo = ?1 AND caixa_nome <> ''
             LIMIT 1",
            [gaveta],
            |l| l.get(0),
        )
        .optional()?;
    Ok(nome.unwrap_or_else(|| "computador da gaveta".into()))
}

/// Antes de prometer um estorno, conferir a mesma exceção dos caixas
/// que já estavam abertos quando a loja escolheu uma gaveta única.
pub(crate) fn outra_gaveta_obrigatoria(conn: &Connection, dispositivo: &str) -> Resultado<Option<String>> {
    let Some(gaveta) = fora_da_gaveta(conn, dispositivo)? else { return Ok(None) };
    let aberta: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM caixa_sessao WHERE dispositivo=?1 AND fechado_em IS NULL)",
        [dispositivo],
        |r| r.get(0),
    )?;
    if aberta {
        Ok(None)
    } else {
        nome_da_gaveta(conn, &gaveta).map(Some)
    }
}

/// Uma tabela de preço (Revenda, Tabela 2...).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabelaPreco {
    pub numero: i64,
    pub nome: String,
    /// Percentual de lucro sugerido para as peças, já escrito ("100"); vazio = sem sugestão.
    pub lucro_padrao: String,
    /// O mesmo para os serviços (0.9.20; decisão do proprietário de 20/12/2026).
    pub lucro_servico: String,
    #[serde(skip)]
    pub lucro_padrao_valor: Option<i64>,
    #[serde(skip)]
    pub lucro_servico_valor: Option<i64>,
}

impl TabelaPreco {
    /// O lucro sugerido desta tabela para a peça ou para o serviço.
    pub fn sugestao(&self, servico: bool) -> Option<i64> {
        if servico {
            self.lucro_servico_valor
        } else {
            self.lucro_padrao_valor
        }
    }

    /// D-09: a tabela como vai para quem não vê custo e lucro.
    pub fn sem_lucros(mut self) -> TabelaPreco {
        self.lucro_padrao = String::new();
        self.lucro_servico = String::new();
        self.lucro_padrao_valor = None;
        self.lucro_servico_valor = None;
        self
    }
}

/// As 5 tabelas de preço, em ordem.
pub fn tabelas_preco(conn: &Connection) -> Resultado<Vec<TabelaPreco>> {
    // No modo seguro, um banco antigo com defeito abre sem migrar: sem a coluna da 0044, os serviços ficam sem sugestão.
    let tem_o_dos_servicos: bool = conn
        .prepare_cached("SELECT COUNT(*) > 0 FROM pragma_table_info('tabela_preco') WHERE name = 'lucro_servico'")?
        .query_row([], |l| l.get(0))?;
    let mut consulta = conn.prepare_cached(if tem_o_dos_servicos {
        "SELECT numero, nome, lucro_padrao, lucro_servico FROM tabela_preco ORDER BY numero"
    } else {
        "SELECT numero, nome, lucro_padrao, NULL FROM tabela_preco ORDER BY numero"
    })?;
    let linhas = consulta.query_map([], |l| {
        let peca: Option<i64> = l.get(2)?;
        let servico: Option<i64> = l.get(3)?;
        Ok(TabelaPreco {
            numero: l.get(0)?,
            nome: l.get(1)?,
            lucro_padrao: peca.map(numeros::escrever_percentual).unwrap_or_default(),
            lucro_servico: servico.map(numeros::escrever_percentual).unwrap_or_default(),
            lucro_padrao_valor: peca,
            lucro_servico_valor: servico,
        })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// O CNPJ (ou CPF) da loja é válido? A mesma regra para salvar as
/// configurações e para conferir o requisito "CNPJ da loja" (`requisitos`).
pub fn documento_da_loja_valido(limpo: &str) -> bool {
    documento::cnpj_valido(limpo) || documento::cpf_valido(limpo)
}

/// O estado da loja como é gravado (a sigla; vazio = não informado), ou a recusa no campo. A mesma regra para a tela de
/// Configurações e para o pedido de um dado só (`requisitos::salvar_documentos`), como a do CNPJ, abaixo.
pub(crate) fn conferir_uf(digitado: &str) -> Resultado<String> {
    let uf = digitado.trim().to_uppercase();
    if !uf.is_empty() && !documento::UFS.contains(&uf.as_str()) {
        return Err(Erro::campo("uf", "Escolha o estado da loja."));
    }
    Ok(uf)
}

/// O CNPJ (ou CPF) da loja como é gravado (limpo; vazio = não informado), ou a recusa no campo.
pub(crate) fn conferir_cnpj(digitado: &str) -> Resultado<String> {
    let cnpj = documento::limpar(digitado);
    if !cnpj.is_empty() && !documento_da_loja_valido(&cnpj) {
        return Err(Erro::campo("cnpj", "CNPJ inválido. Confira os números e as letras."));
    }
    Ok(cnpj)
}

/// Consultas gerais continuam disponíveis quando a loja ainda não informou um CNPJ.
pub(crate) fn cnpj_configurado(conn: &Connection) -> Resultado<Option<String>> {
    Ok(cnpj_para_importar(conn)?.ok())
}

// O CPF continua válido na ficha da loja. Para classificar a origem do XML é preciso o CNPJ.
pub(crate) fn cnpj_para_importar(conn: &Connection) -> Resultado<Result<String, &'static str>> {
    Ok(match documento_da_loja(conn)? {
        Ok(doc) if !documento::cnpj_valido(&doc) => Err("O CPF da loja não identifica a empresa na importação."),
        outro => outro,
    })
}

/// O documento da loja gravado (limpo), ou o que falta nele. A mesma regra
/// para conferir o requisito e para a operação que o exige: um valor gravado
/// mas inválido (de outra versão, de um backup restaurado) conta como
/// faltando, senão as notas da loja passariam por notas de fornecedores.
pub(crate) fn documento_da_loja(conn: &Connection) -> Resultado<Result<String, &'static str>> {
    let cnpj = documento::limpar(&ler(conn, "loja_cnpj")?.unwrap_or_default());
    Ok(if cnpj.is_empty() {
        Err("O CNPJ da loja ainda não está salvo.")
    } else if !documento_da_loja_valido(&cnpj) {
        Err("O CNPJ salvo não é válido.")
    } else {
        Ok(cnpj)
    })
}

/// O que vem da tela de configurações.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConfigEntrada {
    pub loja: String,
    pub caixa: String,
    pub uf: String,
    pub cnpj: String,
    /// O estado e o CNPJ que a tela leu quando abriu (`documento_a_gravar`). Sem eles (uma tela que não os manda), o campo
    /// em branco não apaga o que está gravado.
    pub uf_lido: Option<String>,
    pub cnpj_lido: Option<String>,
    pub endereco: String,
    pub telefone: String,
    pub imprimir_direto: bool,
    pub tabelas: Vec<TabelaEntrada>,
    /// Ausente no pedido de uma tela antiga preserva o limite. Campo vazio exige gerente.
    pub desconto_peca: Option<String>,
    pub desconto_servico: Option<String>,
    /// Crediário: multa e juros ao mês por atraso ("2" = 2%).
    pub crediario_multa: String,
    pub crediario_juros: String,
    /// Dias de atraso sem multa nem juros.
    pub crediario_carencia: String,
    /// Orçamento: validade padrão em dias.
    pub orcamento_validade: String,
    /// Impressão: texto no pé do comprovante e do orçamento.
    pub rodape_venda: String,
    pub rodape_orcamento: String,
    pub rodape_os: String,
    /// Impressão: mostrar o local da peça (prateleira) no comprovante.
    pub imprimir_local: bool,
    /// A prévia dos preços que a pessoa conferiu (`precos_previa`), quando o lucro sugerido muda também preços já
    /// cadastrados. Vazio = nenhuma.
    pub previa_precos: String,
}

/// Validade padrão do orçamento, em dias.
pub const VALIDADE_PADRAO: i64 = 7;

/// Validade do orçamento escolhida nas configurações (em dias).
pub fn validade_orcamento(conn: &Connection) -> Resultado<i64> {
    Ok(ler(conn, "orcamento_validade")?
        .and_then(|v| v.parse().ok())
        .filter(|v| (1..=365).contains(v))
        .unwrap_or(VALIDADE_PADRAO))
}

/// Liga/desliga gravado como "1"/"0".
pub fn ligado(conn: &Connection, chave: &str) -> Resultado<bool> {
    Ok(ler(conn, chave)?.as_deref() == Some("1"))
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TabelaEntrada {
    pub numero: i64,
    pub nome: String,
    pub lucro_padrao: String,
    /// O lucro sugerido dos serviços. Sem o campo (uma tela que não o mostra), fica o gravado.
    pub lucro_servico: Option<String>,
}

/// Os lucros sugeridos conferidos de uma tabela: o das peças e, se a tela o mandou, o dos serviços.
fn lucros_da_entrada(t: &TabelaEntrada) -> Resultado<(Option<i64>, Option<Option<i64>>)> {
    let ler = |texto: &str, campo: &str| -> Resultado<Option<i64>> {
        let lucro = numeros::ler_percentual(texto).map_err(|m| Erro::campo(campo, m))?;
        if lucro.is_some_and(|l| !(0..=1_000_000).contains(&l)) {
            return Err(Erro::campo(campo, "Use um percentual entre 0 e 10.000."));
        }
        Ok(lucro)
    };
    let peca = ler(&t.lucro_padrao, &format!("tabela{}Lucro", t.numero))?;
    let servico = match &t.lucro_servico {
        Some(texto) => Some(ler(texto, &format!("tabela{}LucroServico", t.numero))?),
        None => None,
    };
    Ok((peca, servico))
}

/// Uma mudança no lucro sugerido de uma tabela, para as peças ou para os serviços.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MudancaNoLucro {
    pub numero: i64,
    pub nome: String,
    pub servico: bool,
    pub antes: Option<i64>,
    pub depois: Option<i64>,
}

impl MudancaNoLucro {
    /// A frase do histórico: "Lucro sugerido Revenda: 100% → 80%".
    pub fn texto(&self) -> String {
        let escrito = |x: Option<i64>| {
            x.map(|x| format!("{}%", numeros::escrever_percentual(x))).unwrap_or_else(|| "—".to_string())
        };
        format!(
            "Lucro sugerido {}{}: {} → {}",
            self.nome,
            if self.servico { " (serviço)" } else { "" },
            escrito(self.antes),
            escrito(self.depois)
        )
    }
}

/// O que muda nos lucros sugeridos, tabela a tabela (peças e serviços). Percentual inválido: o erro do campo dele.
pub fn mudancas_nos_lucros(conn: &Connection, tabelas: &[TabelaEntrada]) -> Resultado<Vec<MudancaNoLucro>> {
    let atuais = tabelas_preco(conn)?;
    let mut v = Vec::new();
    for t in tabelas {
        let (peca, servico) = lucros_da_entrada(t)?;
        let Some(atual) = atuais.iter().find(|a| a.numero == t.numero) else { continue };
        let mut anotar = |servico: bool, depois: Option<i64>| {
            let antes = atual.sugestao(servico);
            if antes != depois {
                v.push(MudancaNoLucro { numero: t.numero, nome: atual.nome.clone(), servico, antes, depois });
            }
        };
        anotar(false, peca);
        if let Some(servico) = servico {
            anotar(true, servico);
        }
    }
    Ok(v)
}

/// Quem não vê o lucro (D-09) salva as configurações sem mexer nele.
pub fn manter_lucro(conn: &Connection, entrada: &mut ConfigEntrada) -> Resultado<()> {
    let atuais = tabelas_preco(conn)?;
    for t in &mut entrada.tabelas {
        t.lucro_padrao =
            atuais.iter().find(|a| a.numero == t.numero).map(|a| a.lucro_padrao.clone()).unwrap_or_default();
        t.lucro_servico = None;
    }
    Ok(())
}

/// Centésimos de percentual da tabela principal. Vazio não autoriza desconto.
pub fn limite_desconto(conn: &Connection, servico: bool) -> Resultado<Option<i64>> {
    let chave = if servico { "desconto_servico" } else { "desconto_peca" };
    Ok(ler(conn, chave)?.and_then(|s| s.parse().ok()).filter(|v| (0..=10_000).contains(v)))
}

/// Uma ficha que deixou de acompanhar a tabela usa somente a própria exceção.
pub fn desconto_do_item(conn: &Connection, produto: &str, servico: bool, ficha: Option<i64>) -> Resultado<i64> {
    let independente = !produto.is_empty()
        && conn
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM produto_preco WHERE produto_id = ?1 AND protegido = 1)")?
            .query_row([produto], |l| l.get::<_, bool>(0))?;
    let limite = if independente { ficha } else { limite_desconto(conn, servico)? };
    Ok(limite.filter(|v| (0..=10000).contains(v)).unwrap_or(0))
}

/// O estado ou o CNPJ da loja que fica gravado. Ele também é gravado por outro caminho (`requisitos::salvar_documentos`,
/// outro caixa) com esta tela aberta: o campo em que a pessoa não mexeu (`enviado` igual ao `lido`) fica como está agora,
/// e o deixado em branco só apaga o valor que ela viu.
fn documento_a_gravar(enviado: String, lido: Option<String>, gravado: String) -> String {
    let intocado = lido.as_ref() == Some(&enviado);
    let apagou_sem_ver = enviado.is_empty() && lido.as_ref() != Some(&gravado);
    if intocado || apagou_sem_ver {
        gravado
    } else {
        enviado
    }
}

/// Confere e grava as configurações.
pub fn salvar(conn: &Connection, entrada: &ConfigEntrada) -> Resultado<()> {
    let loja = texto::limpar(&entrada.loja);
    let caixa = texto::limpar(&entrada.caixa);
    if texto::tamanho(&loja) > 80 {
        return Err(Erro::campo("loja", "O nome da loja pode ter no máximo 80 letras."));
    }
    validar_nome_caixa(&caixa)?;
    let uf = conferir_uf(&entrada.uf)?;
    let cnpj = conferir_cnpj(&entrada.cnpj)?;

    let mut nomes_usados: Vec<String> = Vec::new();
    let mut tabelas = Vec::new();
    for t in &entrada.tabelas {
        if !(1..=5).contains(&t.numero) {
            return Err(Erro::Interno(format!("tabela de preço {} não existe", t.numero)));
        }
        let campo_nome = format!("tabela{}Nome", t.numero);
        let nome = texto::limpar(&t.nome);
        if nome.is_empty() {
            return Err(Erro::campo(&campo_nome, "Dê um nome para a tabela de preço."));
        }
        if texto::tamanho(&nome) > 30 {
            return Err(Erro::campo(&campo_nome, "Use no máximo 30 letras."));
        }
        let normalizado = texto::normalizar(&nome);
        if nomes_usados.contains(&normalizado) {
            return Err(Erro::campo(&campo_nome, "Já existe outra tabela com esse nome."));
        }
        nomes_usados.push(normalizado);
        let (lucro, lucro_servico) = lucros_da_entrada(t)?;
        tabelas.push((t.numero, nome, lucro, lucro_servico));
    }

    gravar(conn, "loja_nome", &loja)?;
    gravar(conn, "caixa_nome", &caixa)?;
    let uf_lido = entrada.uf_lido.as_ref().map(|uf| uf.trim().to_uppercase());
    let cnpj_lido = entrada.cnpj_lido.as_ref().map(|cnpj| documento::limpar(cnpj));
    for (chave, enviado, lido) in [("loja_uf", uf, uf_lido), ("loja_cnpj", cnpj, cnpj_lido)] {
        let gravado = ler(conn, chave)?;
        let nunca_gravado = gravado.is_none();
        let valor = documento_a_gravar(enviado, lido, gravado.unwrap_or_default());
        // Em branco onde nunca houve nada não é uma mudança: gravada, ela iria para os outros caixas e poderia apagar o
        // que um deles já tem.
        if !(nunca_gravado && valor.is_empty()) {
            gravar(conn, chave, &valor)?;
        }
    }
    let endereco: String = texto::limpar(&entrada.endereco).chars().take(150).collect();
    let telefone: String = texto::limpar(&entrada.telefone).chars().take(40).collect();
    gravar(conn, "loja_endereco", &endereco)?;
    gravar(conn, "loja_telefone", &telefone)?;
    for (texto, chave, campo) in [
        (&entrada.desconto_peca, "desconto_peca", "descontoPeca"),
        (&entrada.desconto_servico, "desconto_servico", "descontoServico"),
    ] {
        if let Some(texto) = texto {
            let limite = numeros::ler_percentual(texto).map_err(|m| Erro::campo(campo, m))?;
            if limite.is_some_and(|v| !(0..=10_000).contains(&v)) {
                return Err(Erro::campo(campo, "Use um percentual entre 0 e 100."));
            }
            gravar(conn, chave, &limite.map(|v| v.to_string()).unwrap_or_default())?;
        }
    }
    salvar_impressao(
        conn,
        &ImpressaoEntrada {
            imprimir_direto: entrada.imprimir_direto,
            imprimir_local: entrada.imprimir_local,
            rodape_venda: entrada.rodape_venda.clone(),
            rodape_orcamento: entrada.rodape_orcamento.clone(),
            rodape_os: entrada.rodape_os.clone(),
        },
    )?;
    let validade = entrada.orcamento_validade.trim();
    let dias: i64 = if validade.is_empty() {
        VALIDADE_PADRAO
    } else {
        validade
            .parse()
            .ok()
            .filter(|v| (1..=365).contains(v))
            .ok_or_else(|| Erro::campo("orcamentoValidade", "Use de 1 a 365 dias."))?
    };
    gravar(conn, "orcamento_validade", &dias.to_string())?;
    for (numero, nome, lucro, lucro_servico) in tabelas {
        conn.execute(
            "UPDATE tabela_preco SET nome = ?2, lucro_padrao = ?3 WHERE numero = ?1",
            params![numero, nome, lucro],
        )?;
        if let Some(l) = lucro_servico {
            conn.execute("UPDATE tabela_preco SET lucro_servico = ?2 WHERE numero = ?1", params![numero, l])?;
        }
    }
    Ok(())
}

/// 0.9.20 (dono, 29/12/2026): a pílula Impressão, que não pede o gerente.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpressaoEntrada {
    pub imprimir_direto: bool,
    /// Mostrar o local da peça (prateleira) no comprovante.
    pub imprimir_local: bool,
    /// O recado no pé do comprovante, do orçamento e da ordem.
    pub rodape_venda: String,
    pub rodape_orcamento: String,
    pub rodape_os: String,
}

/// Grava os ajustes de impressão. Quem chama abre a transação.
pub fn salvar_impressao(conn: &Connection, entrada: &ImpressaoEntrada) -> Resultado<()> {
    gravar(conn, "imprimir_direto", if entrada.imprimir_direto { "1" } else { "0" })?;
    gravar(conn, "imprimir_local", if entrada.imprimir_local { "1" } else { "0" })?;
    for (chave, campo, recado) in [
        ("rodape_venda", "rodapeVenda", &entrada.rodape_venda),
        ("rodape_orcamento", "rodapeOrcamento", &entrada.rodape_orcamento),
        ("rodape_os", "rodapeOs", &entrada.rodape_os),
    ] {
        let t = recado.trim();
        if texto::tamanho(t) > 300 {
            return Err(Erro::campo(campo, "Use no máximo 300 letras."));
        }
        gravar(conn, chave, t)?;
    }
    Ok(())
}

/// O nome do caixa é obrigatório e curto.
pub fn validar_nome_caixa(caixa: &str) -> Resultado<()> {
    if caixa.is_empty() {
        return Err(Erro::campo("caixa", "Dê um nome para este computador, como Caixa 1."));
    }
    if texto::tamanho(caixa) > 30 {
        return Err(Erro::campo("caixa", "Use no máximo 30 letras."));
    }
    Ok(())
}
