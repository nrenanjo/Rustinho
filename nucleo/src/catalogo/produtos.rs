//! Peças: cadastro completo (dados, preços, aplicações e equivalências).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::erro::{Erro, Resultado};
use crate::precos::{self, Digitado, Edicao, LinhaDaFicha, Preco};
use crate::{auditoria, config, documento, estoque, faixas, fiscal, gtin, numeros, tempo, texto, unidades};

/// O GTIN da peça mora em `catalogo::codigos` (dev.3.3, passo 3.3), no caminho de antes.
pub use crate::catalogo::codigos::GtinFicha;

/// Origem da mercadoria (tabela da NF-e), na ordem do código.
pub const ORIGENS: &[&str] = &[
    "0 · Nacional",
    "1 · Estrangeira, importação direta",
    "2 · Estrangeira, comprada no Brasil",
    "3 · Nacional, mais de 40% e até 70% importado",
    "4 · Nacional, processo produtivo básico",
    "5 · Nacional, até 40% importado",
    "6 · Estrangeira, importação direta, sem similar nacional",
    "7 · Estrangeira, comprada no Brasil, sem similar nacional",
    "8 · Nacional, mais de 70% importado",
];

const MAX_LINHAS: usize = 300;

// ---------------------------------------------------------------------------
// O que vem da tela (tudo como foi digitado) e o que volta para ela.
// ---------------------------------------------------------------------------

/// Ficha de uma peça, com os valores já escritos para os campos da tela.
/// A tela manda de volta este mesmo formato para salvar.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProdutoFicha {
    /// Vazio = peça nova.
    pub id: String,
    pub codigo: String,
    pub nome: String,
    pub marca: String,
    pub unidade: String,
    pub codigo_barras: String,
    pub codigo_original: String,
    pub categoria: String,
    pub ativo: bool,
    pub custo: String,
    pub precos: Vec<PrecoFicha>,
    /// "Acompanhar tabela principal" (0.9.20): a peça segue o lucro sugerido das tabelas. Digitar um preço ou um lucro
    /// desliga. Desligar por aqui só marca; ligar de novo muda preços e tem comando próprio, com prévia e senha
    /// (`precos_aplicar`). Vazio = a tela não mostra: fica como está.
    pub acompanha: Option<bool>,
    /// A referência aos preços que a ficha mostrou (vai e volta sem mudar). Se eles mudaram desde então, a gravação que
    /// mexe em preço é recusada; a que não mexe segue, e os preços de agora ficam. Vazio = a tela não mandou.
    pub estado_precos: String,
    /// A mesma referência para quem não vê custos (veja `esconder_custos`).
    #[serde(skip)]
    estado_sem_custos: String,
    /// Só para peça nova: quantidade que já existe na prateleira.
    pub estoque_inicial: String,
    pub estoque_minimo: String,
    pub local: String,
    pub ncm: String,
    pub cest: String,
    pub origem: i64,
    pub anp_codigo: String,
    pub anp_descricao: String,
    /// CSOSN escolhido à mão; vazio = automático.
    pub csosn: String,
    pub monofasico: bool,
    /// Peso em kg.
    pub peso: String,
    pub desconto_maximo: String,
    pub comissao: String,
    pub observacoes: String,
    pub aplicacoes: Vec<AplicacaoFicha>,
    pub equivalentes: Vec<EquivalenteFicha>,
    /// "produto" ou "servico" (serviço não tem estoque).
    pub tipo: String,
    /// Preço de oferta (troca o da primeira tabela) e até quando ("dd/mm/aaaa").
    pub oferta_preco: String,
    pub oferta_ate: String,
    /// O preço é digitado na hora da venda.
    pub preco_aberto: bool,
    /// Tamanho ou cor deste produto ("P", "Azul M"). Vazio = sem grade.
    pub variacao: String,
    /// IPI, PIS/Cofins, combustível e serviço (para a nota).
    pub fiscal: fiscal::FiscalPeca,

    // Só leitura (a tela não manda de volta).
    /// Os outros tamanhos e cores deste produto (com ele mesmo).
    #[serde(skip_deserializing)]
    pub grade_itens: Vec<ItemGrade>,
    /// A oferta vale hoje.
    #[serde(skip_deserializing)]
    pub oferta_valendo: bool,
    /// A unidade vende quebrado (KG, LT, MT...).
    #[serde(skip_deserializing)]
    pub fracionada: bool,
    #[serde(skip_deserializing)]
    pub estoque: String,
    #[serde(skip_deserializing)]
    pub estoque_valor: i64,
    #[serde(skip_deserializing)]
    pub criado_em: String,
    #[serde(skip_deserializing)]
    pub criado_por: String,
    #[serde(skip_deserializing)]
    pub atualizado_em: String,
    #[serde(skip_deserializing)]
    pub atualizado_por: String,
    #[serde(skip_deserializing)]
    pub historico: Vec<auditoria::Registro>,
    /// R13 (DP-42): nesta peça juntada, a peça que ficou com ela ("código · nome"); senão, vazio.
    #[serde(skip_deserializing)]
    pub juntada_com: String,
    /// R13: na peça que ficou, as peças juntadas nela ("código · nome"); o histórico inclui o delas.
    #[serde(skip_deserializing)]
    pub juntadas: Vec<String>,
    /// 016 T075: a peça foi apagada (aberta pela história: só para ler).
    #[serde(skip_deserializing)]
    pub apagada: bool,
    /// CSOSN e CFOP que a venda vai usar, com a explicação e o alerta.
    #[serde(skip_deserializing)]
    pub tributacao: Option<fiscal::Tributacao>,
    /// Fornecedores e códigos que eles usam para esta peça.
    #[serde(skip_deserializing)]
    pub fornecedores: Vec<CodigoFornecedor>,
    /// "Código nos fornecedores" como está na tela ao salvar (16/11/2026): o código de cada fornecedor é editado
    /// ali mesmo. Só as linhas que mudaram são gravadas (veja `codigos::conferir_codigos_fornecedor`).
    #[serde(skip_serializing)]
    pub codigos_fornecedor: Vec<crate::catalogo::codigos::LinhaCodigoFornecedor>,
    /// Todos os códigos GTIN / barras associados à peça (comercial e tributável, com origem).
    #[serde(default)]
    pub gtins: Vec<GtinFicha>,
    /// Só a correção explícita retira um código. A lista de uma ficha aberta pode estar desatualizada.
    #[serde(skip_serializing)]
    pub codigo_barras_antes: Option<String>,
    #[serde(skip_serializing)]
    pub retirar_barras: Vec<String>,
    /// Peça nova: o código que ela deve receber ao salvar (só para mostrar;
    /// o código é dado na hora de salvar, da faixa deste caixa).
    #[serde(skip_deserializing)]
    pub codigo_previsto: String,
    /// Aviso sobre o código: a definir, ou também de outra peça.
    #[serde(skip_deserializing)]
    pub codigo_aviso: String,
    /// Quem está usando vê o custo e o % de lucro (D-09). Sem isso, a ficha
    /// vem sem eles (veja `esconder_custos`).
    #[serde(skip_deserializing)]
    pub ver_custos: bool,
}

/// Um tamanho ou cor da grade.
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemGrade {
    pub id: String,
    pub variacao: String,
    pub codigo: String,
    pub estoque: String,
}

/// Código que um fornecedor usa para a peça.
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodigoFornecedor {
    /// Qual fornecedor (a tela manda de volta com o código editado).
    pub fornecedor_id: String,
    pub fornecedor: String,
    pub codigo: String,
    pub fator: String,
    pub versao: String,
}

/// Preço de uma tabela.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PrecoFicha {
    pub tabela: i64,
    pub nome: String,
    pub lucro: String,
    pub preco: String,
    /// O que a pessoa digitou nesta linha: "preco", "lucro" (também o mesmo valor de novo) ou "" (nada). Sem o campo,
    /// é visto pela diferença com o que está gravado.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digitado: Option<String>,
    /// O lucro sugerido desta tabela para peças e para serviços (só leitura; some para quem não vê custos).
    #[serde(skip_deserializing)]
    pub lucro_sugerido: String,
    #[serde(skip_deserializing)]
    pub lucro_sugerido_servico: String,
}

/// Um carro em que a peça serve.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AplicacaoFicha {
    pub montadora: String,
    pub modelo: String,
    pub motor: String,
    pub ano_inicio: String,
    pub ano_fim: String,
    pub observacao: String,
}

/// A mesma peça em outra marca.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EquivalenteFicha {
    pub marca: String,
    pub codigo: String,
}

// ---------------------------------------------------------------------------
// Dados conferidos, do jeito que vão para o banco.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default)]
struct Dados {
    codigo: String,
    nome: String,
    marca: String,
    unidade: String,
    codigo_barras: String,
    codigo_original: String,
    categoria: String,
    ativo: bool,
    custo: i64,
    precos: Vec<Preco>,
    estoque_minimo: i64,
    local: String,
    ncm: String,
    cest: String,
    origem: i64,
    anp_codigo: String,
    anp_descricao: String,
    csosn: String,
    monofasico: bool,
    peso_gramas: i64,
    desconto_maximo: Option<i64>,
    comissao: Option<i64>,
    observacoes: String,
    aplicacoes: Vec<Aplicacao>,
    equivalentes: Vec<Equivalente>,
    gtins: Vec<GtinFicha>,
    tipo: String,
    oferta_preco: Option<i64>,
    /// "AAAA-MM-DD" ou vazio (sem prazo).
    oferta_ate: String,
    preco_aberto: bool,
    variacao: String,
    grade: String,
    fiscal: fiscal::FiscalPeca,
}

#[derive(Debug, Clone, PartialEq)]
struct Aplicacao {
    montadora: String,
    modelo: String,
    motor: String,
    ano_inicio: Option<i32>,
    ano_fim: Option<i32>,
    observacao: String,
}

#[derive(Debug, Clone, PartialEq)]
struct Equivalente {
    marca: String,
    codigo: String,
}

// ---------------------------------------------------------------------------
// Conferência do que foi digitado.
// ---------------------------------------------------------------------------

fn texto_curto(valor: &str, campo: &str, rotulo: &str, maximo: usize) -> Resultado<String> {
    let v = texto::limpar(valor);
    if texto::tamanho(&v) > maximo {
        return Err(Erro::campo(campo, format!("{rotulo}: use no máximo {maximo} caracteres.")));
    }
    Ok(v)
}

/// Os preços da ficha, conferidos contra os gravados (`antes` = a peça como está; vazio = peça nova).
fn conferir_precos(
    conn: &Connection,
    f: &ProdutoFicha,
    antes: Option<&Dados>,
    custo: i64,
    servico: bool,
) -> Resultado<Vec<Preco>> {
    let mut linhas = Vec::new();
    for p in &f.precos {
        let preco = numeros::ler_dinheiro(&p.preco).map_err(|m| Erro::campo(&format!("preco{}", p.tabela), m))?;
        let lucro = numeros::ler_percentual(&p.lucro).map_err(|m| Erro::campo(&format!("lucro{}", p.tabela), m))?;
        let digitado = match p.digitado.as_deref() {
            None => None,
            Some("") => Some(Digitado::Nada),
            Some("preco") => Some(Digitado::Preco),
            Some("lucro") => Some(Digitado::Lucro),
            Some(outro) => return Err(Erro::Interno(format!("campo de preço desconhecido: {outro}"))),
        };
        linhas.push(LinhaDaFicha { tabela: p.tabela, preco, lucro, digitado });
    }
    let tabelas = config::tabelas_preco(conn)?;
    let sugestoes = |servico: bool| tabelas.iter().filter_map(|t| t.sugestao(servico).map(|l| (t.numero, l))).collect();
    let estado_confere = antes.filter(|_| !f.estado_precos.is_empty()).map(|a| {
        let com_custos = precos::estado_com_custos(&f.estado_precos);
        precos::estado(a.custo, &a.tipo, a.preco_aberto, &a.precos, com_custos) == f.estado_precos
    });
    let precos = Edicao {
        nova: antes.is_none(),
        servico,
        custo_antes: antes.map_or(0, |a| a.custo),
        custo,
        gravados: antes.map(|a| a.precos.clone()).unwrap_or_default(),
        linhas,
        sugestoes: sugestoes(servico),
        sugestoes_do_outro_tipo: sugestoes(!servico),
        acompanha: f.acompanha,
        estado_confere,
    }
    .resolver()?;
    if !f.preco_aberto && !precos.iter().any(|p| p.tabela == 1 && p.preco.is_some()) {
        return Err(Erro::campo("preco1", "Informe o preço de revenda (ou marque \"preço na hora da venda\")."));
    }
    Ok(precos)
}

fn validar(conn: &Connection, f: &ProdutoFicha, antes: Option<&Dados>) -> Resultado<(Dados, i64)> {
    let nome = texto_curto(&f.nome, "nome", "Nome", 120)?;
    if nome.is_empty() {
        return Err(Erro::campo("nome", "Digite o nome da peça."));
    }
    let codigo = texto_curto(&f.codigo, "codigo", "Código", 60)?;
    let marca = texto_curto(&f.marca, "marca", "Marca", 60)?;

    let unidade = if f.unidade.trim().is_empty() { "UN".to_string() } else { unidades::conferir_sigla(&f.unidade)? };
    let tipo = match f.tipo.trim() {
        "" | "produto" => "produto",
        "servico" => "servico",
        _ => return Err(Erro::campo("tipo", "Escolha se é produto ou serviço.")),
    }
    .to_string();

    let codigo_barras = gtin::limpar_codigo_barras(&f.codigo_barras);
    // T087 (D-T087, dono 10/12): o código que não é GTIN (letras, tamanho fora de 8/12/13/14, dígito final que não
    // confere) é aceito e guardado; a ficha e a lista o marcam "Cód.não-GTIN". Quando a nota levar os itens, ela o
    // leva como "SEM GTIN" (`gtin::gtin_para_nota`; hoje a nota leva só o total). Só o tamanho tem limite.
    if texto::tamanho(&codigo_barras) > 60 {
        return Err(Erro::campo("codigoBarras", "Código de barras: use no máximo 60 caracteres."));
    }

    let codigo_original = texto_curto(&f.codigo_original, "codigoOriginal", "Código original", 60)?;
    let categoria = texto_curto(&f.categoria, "categoria", "Categoria", 60)?;
    let local = texto_curto(&f.local, "local", "Local", 40)?;
    let observacoes = f.observacoes.trim().to_string();
    if texto::tamanho(&observacoes) > 2000 {
        return Err(Erro::campo("observacoes", "Observações: use no máximo 2000 caracteres."));
    }

    let custo = numeros::ler_dinheiro(&f.custo).map_err(|m| Erro::campo("custo", m))?.unwrap_or(0);
    if custo < 0 {
        return Err(Erro::campo("custo", "O custo não pode ser negativo."));
    }
    if custo > precos::MAX_PRECO {
        return Err(Erro::campo("custo", "Custo alto demais."));
    }

    let precos = conferir_precos(conn, f, antes, custo, tipo == "servico")?;

    let estoque_inicial =
        numeros::ler_quantidade(&f.estoque_inicial).map_err(|m| Erro::campo("estoqueInicial", m))?.unwrap_or(0);
    if estoque_inicial < 0 {
        return Err(Erro::campo("estoqueInicial", "O estoque inicial não pode ser negativo."));
    }
    let estoque_minimo =
        numeros::ler_quantidade(&f.estoque_minimo).map_err(|m| Erro::campo("estoqueMinimo", m))?.unwrap_or(0);
    if estoque_minimo < 0 {
        return Err(Erro::campo("estoqueMinimo", "O estoque mínimo não pode ser negativo."));
    }

    let ncm = documento::digitos(&f.ncm);
    if !ncm.is_empty() && ncm.len() != 8 {
        return Err(Erro::campo("ncm", "O NCM tem 8 números (ex.: 8482.20.10)."));
    }
    let cest = documento::digitos(&f.cest);
    if !cest.is_empty() && cest.len() != 7 {
        return Err(Erro::campo("cest", "O CEST tem 7 números (ex.: 01.999.00)."));
    }
    if !(0..ORIGENS.len() as i64).contains(&f.origem) {
        return Err(Erro::campo("origem", "Escolha a origem da mercadoria."));
    }
    let anp_codigo = documento::digitos(&f.anp_codigo);
    if !anp_codigo.is_empty() && anp_codigo.len() != 9 {
        return Err(Erro::campo("anpCodigo", "O código ANP tem 9 números."));
    }
    let anp_descricao = texto_curto(&f.anp_descricao, "anpDescricao", "Descrição ANP", 95)?;
    if anp_codigo.is_empty() && !anp_descricao.is_empty() {
        return Err(Erro::campo("anpCodigo", "Informe o código ANP."));
    }

    let csosn = f.csosn.trim().to_string();
    if !fiscal::CSOSNS.iter().any(|(c, _)| *c == csosn) {
        return Err(Erro::campo("csosn", "Escolha o CSOSN."));
    }
    let peso_gramas = numeros::ler_quantidade(&f.peso).map_err(|m| Erro::campo("peso", m))?.unwrap_or(0);
    if peso_gramas < 0 {
        return Err(Erro::campo("peso", "O peso não pode ser negativo."));
    }
    let percentual = |valor: &str, campo: &str| -> Resultado<Option<i64>> {
        let v = numeros::ler_percentual(valor).map_err(|m| Erro::campo(campo, m))?;
        if let Some(x) = v {
            if !(0..=10_000).contains(&x) {
                return Err(Erro::campo(campo, "Use um percentual entre 0 e 100."));
            }
        }
        Ok(v)
    };
    let desconto_maximo = percentual(&f.desconto_maximo, "descontoMaximo")?;
    let comissao = percentual(&f.comissao, "comissao")?;

    let oferta_preco = numeros::ler_dinheiro(&f.oferta_preco).map_err(|m| Erro::campo("ofertaPreco", m))?;
    if let Some(v) = oferta_preco {
        if v <= 0 {
            return Err(Erro::campo("ofertaPreco", "O preço da oferta precisa ser maior que zero."));
        }
        if v > precos::MAX_PRECO {
            return Err(Erro::campo("ofertaPreco", "Preço alto demais."));
        }
    }
    let oferta_ate = fiscal::ler_data(&f.oferta_ate).map_err(|m| Erro::campo("ofertaAte", m))?.unwrap_or_default();
    if oferta_preco.is_none() && !oferta_ate.is_empty() {
        return Err(Erro::campo("ofertaPreco", "Informe o preço da oferta."));
    }
    let variacao = texto_curto(&f.variacao, "variacao", "Tamanho ou cor", 30)?;
    let fiscal_peca = f.fiscal.conferir()?;

    let ano_atual = tempo::ano_atual();
    let mut aplicacoes = Vec::new();
    for (i, a) in f.aplicacoes.iter().enumerate() {
        let campo = |nome: &str| format!("aplicacoes.{i}.{nome}");
        let montadora = texto_curto(&a.montadora, &campo("montadora"), "Montadora", 40)?;
        let modelo = texto_curto(&a.modelo, &campo("modelo"), "Modelo", 40)?;
        let motor = texto_curto(&a.motor, &campo("motor"), "Motor", 30)?;
        let observacao = texto_curto(&a.observacao, &campo("observacao"), "Observação", 80)?;
        let ano_inicio = numeros::ler_ano(&a.ano_inicio, ano_atual).map_err(|m| Erro::campo(&campo("anoInicio"), m))?;
        let ano_fim = numeros::ler_ano(&a.ano_fim, ano_atual).map_err(|m| Erro::campo(&campo("anoFim"), m))?;
        if montadora.is_empty()
            && modelo.is_empty()
            && motor.is_empty()
            && observacao.is_empty()
            && ano_inicio.is_none()
            && ano_fim.is_none()
        {
            continue;
        }
        if montadora.is_empty() && modelo.is_empty() {
            return Err(Erro::campo(&campo("modelo"), "Informe o modelo do carro (ou a montadora)."));
        }
        if let (Some(ini), Some(fim)) = (ano_inicio, ano_fim) {
            if ini > fim {
                return Err(Erro::campo(&campo("anoFim"), "O ano final é anterior ao inicial."));
            }
        }
        aplicacoes.push(Aplicacao { montadora, modelo, motor, ano_inicio, ano_fim, observacao });
    }
    if aplicacoes.len() > MAX_LINHAS {
        return Err(Erro::validacao(format!("Use no máximo {MAX_LINHAS} aplicações por peça.")));
    }

    let mut equivalentes: Vec<Equivalente> = Vec::new();
    for (i, q) in f.equivalentes.iter().enumerate() {
        let marca = texto_curto(&q.marca, &format!("equivalentes.{i}.marca"), "Marca", 40)?;
        let codigo = texto_curto(&q.codigo, &format!("equivalentes.{i}.codigo"), "Código", 60)?;
        if marca.is_empty() && codigo.is_empty() {
            continue;
        }
        if codigo.is_empty() {
            return Err(Erro::campo(&format!("equivalentes.{i}.codigo"), "Informe o código da peça equivalente."));
        }
        let repetido = equivalentes.iter().any(|e| {
            texto::normalizar(&e.marca) == texto::normalizar(&marca)
                && texto::compactar(&e.codigo) == texto::compactar(&codigo)
        });
        if !repetido {
            equivalentes.push(Equivalente { marca, codigo });
        }
    }
    if equivalentes.len() > MAX_LINHAS {
        return Err(Erro::validacao(format!("Use no máximo {MAX_LINHAS} equivalências por peça.")));
    }

    let mut gtins: Vec<GtinFicha> = Vec::new();
    for g in antes.map_or(&f.gtins, |a| &a.gtins) {
        // T087 (revisão): a mesma limpeza do código de barras; antes o traço saía sempre, e o "ABC-12345" virava um
        // segundo código "ABC12345" no salvar seguinte.
        let codigo = gtin::limpar_codigo_barras(&g.gtin);
        if codigo.is_empty() {
            continue;
        }
        let tipo = match g.tipo.trim() {
            "tributavel" => "tributavel",
            _ => "comercial",
        }
        .to_string();
        let origem = match g.origem.trim() {
            "cEAN" | "cEANTrib" | "cBarra" | "cBarraTrib" => g.origem.trim(),
            _ => "manual",
        }
        .to_string();
        if !gtins.iter().any(|x| x.gtin == codigo && x.tipo == tipo && x.origem == origem) {
            gtins.push(GtinFicha { gtin: codigo, tipo, origem });
        }
    }
    if !codigo_barras.is_empty() && !gtins.iter().any(|x| x.gtin == codigo_barras && x.tipo == "comercial") {
        gtins.insert(0, GtinFicha { gtin: codigo_barras.clone(), tipo: "comercial".into(), origem: "manual".into() });
    }

    Ok((
        Dados {
            codigo,
            nome,
            marca,
            unidade,
            codigo_barras,
            codigo_original,
            categoria,
            ativo: f.ativo,
            custo,
            precos,
            estoque_minimo,
            local,
            ncm,
            cest,
            origem: f.origem,
            anp_codigo,
            anp_descricao,
            csosn,
            monofasico: f.monofasico,
            peso_gramas,
            desconto_maximo,
            comissao,
            observacoes,
            aplicacoes,
            equivalentes,
            gtins,
            tipo,
            oferta_preco,
            oferta_ate,
            preco_aberto: f.preco_aberto,
            variacao,
            grade: String::new(),
            fiscal: fiscal_peca,
        },
        if f.tipo == "servico" { 0 } else { estoque_inicial },
    ))
}

// ---------------------------------------------------------------------------
// Gravar e ler.
// ---------------------------------------------------------------------------

/// O gerente resolve um código repetido: a peça recebe um código novo da
/// faixa deste caixa; o de antes fica guardado como código antigo (a
/// etiqueta velha ainda acha a peça e o leitor pergunta qual é). Não mexe
/// em mais nada da peça.
pub fn trocar_codigo(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str) -> Resultado<String> {
    let mut dados = carregar(conn, id)?;
    let velho = dados.codigo.clone();
    // Um código que ficou esperando confirmação nunca foi confirmado: não
    // saiu em etiqueta nem achou a peça no leitor, então não precisa ficar
    // guardado como código antigo.
    let confirmado_antes = !faixas::esperando_confirmacao(conn, id)?;
    let novo = match faixas::gerar_para_peca(conn)? {
        Some(c) => c,
        None => return Err(Erro::validacao(faixas::texto_sem_poder_dar(conn)?)),
    };
    dados.codigo = novo.clone();
    let agora = tempo::agora();
    crate::catalogo::codigos::trocar_codigo_interno(
        conn,
        id,
        &novo,
        &texto_busca(&dados),
        &agora,
        usuario_id,
        dispositivo,
    )?;
    if !velho.is_empty() && confirmado_antes {
        crate::catalogo::codigos::guardar_codigo_antigo(conn, &velho, id, &agora)?;
    }
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "produto.alterar",
        "produto",
        id,
        &[format!(
            "Código: {} → {novo} (código repetido resolvido pelo gerente)",
            if velho.is_empty() { "a definir" } else { &velho }
        )],
    )?;
    Ok(novo)
}

/// Dá o código da faixa deste caixa a uma peça que estava com código a
/// definir (não muda nenhum outro dado). false = a peça já tinha código.
pub fn definir_codigo(conn: &Connection, dispositivo: &str, id: &str, codigo: &str) -> Resultado<bool> {
    let mut dados = carregar(conn, id)?;
    if !dados.codigo.is_empty() {
        return Ok(false);
    }
    dados.codigo = codigo.to_string();
    let deu = crate::catalogo::codigos::definir_codigo_interno(conn, id, codigo, &texto_busca(&dados), dispositivo)?;
    if deu {
        auditoria::registrar(conn, dispositivo, None, "produto.codigo", "produto", id, &[format!("Código: {codigo}")])?;
    }
    Ok(deu)
}

/// Salva a peça (nova ou alterada). Devolve o id.
pub fn salvar(conn: &Connection, dispositivo: &str, usuario_id: &str, ficha: &ProdutoFicha) -> Resultado<String> {
    salvar_com_mudanca(conn, dispositivo, usuario_id, ficha, &[]).map(|(id, _)| id)
}

fn salvar_com_mudanca(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    ficha: &ProdutoFicha,
    fornecedores_retirados: &[(usize, String)],
) -> Resultado<(String, bool)> {
    let novo = ficha.id.trim().is_empty();
    let antes = if novo { None } else { Some(carregar(conn, &ficha.id)?) };
    let (mut dados, estoque_inicial) = validar(conn, ficha, antes.as_ref())?;
    let mut retiradas = crate::catalogo::codigos::Retiradas::default();
    let id = if novo { tempo::novo_id() } else { ficha.id.clone() };
    if !novo {
        exigir_nao_apagada(conn, &id)?;
    }
    if let Some(a) = &antes {
        // R13 (DP-42): a peça juntada não volta pela ficha (não há desfazer a junção nesta versão).
        if dados.ativo && !a.ativo {
            if let Some(k) = conn
                .query_row("SELECT para_id FROM produto_juncao WHERE produto_id = ?1", [&id], |l| l.get::<_, String>(0))
                .optional()?
            {
                let k = estoque::raiz(conn, &k)?;
                let nome: String = conn
                    .query_row("SELECT codigo || ' · ' || nome FROM produto WHERE id = ?1", [&k], |l| l.get(0))
                    .optional()?
                    .unwrap_or_default();
                return Err(Erro::campo(
                    "ativo",
                    format!(
                        "Esta peça foi juntada com {nome} e não volta a ser usada. A peça que ficou já tem o estoque e \
                         os códigos dela. A junção não se desfaz."
                    ),
                ));
            }
        }
        dados.grade = a.grade.clone();
        if ficha.codigo_barras_antes.as_ref().is_some_and(|c| c != &a.codigo_barras) {
            return Err(Erro::campo("codigoBarras", "O código de barras mudou em outro caixa. Abra a ficha de novo."));
        }
        if !a.codigo_barras.is_empty() && gtin::chave(&a.codigo_barras) != gtin::chave(&dados.codigo_barras) {
            retiradas.incluir(&a.codigo_barras, gtin::gtin_valido(&a.codigo_barras));
        }
        for codigo in &ficha.retirar_barras {
            if !a.gtins.iter().any(|g| &g.gtin == codigo) {
                return Err(Erro::campo("codigoBarras", "Esse código já saiu da peça. Abra a ficha de novo."));
            }
            retiradas.incluir(codigo, a.gtins.iter().any(|g| &g.gtin == codigo && g.valido()));
        }
        if retiradas.contem(&dados.codigo_barras, "manual") {
            return Err(Erro::campo(
                "codigoBarras",
                "Você marcou este código para retirar. Desmarque ou mude o código.",
            ));
        }
        dados.gtins.retain(|g| !retiradas.contem(&g.gtin, &g.origem));
        if !a.grade.is_empty() && dados.variacao.is_empty() {
            return Err(Erro::campo("variacao", "Diga o tamanho ou a cor deste produto."));
        }
        if a.tipo != "servico" && dados.tipo == "servico" && estoque::saldo(conn, &id)? != 0 {
            return Err(Erro::campo("tipo", "Serviço não tem estoque. Zere o estoque antes de mudar para serviço."));
        }
    }
    unidades::garantir(conn, &dados.unidade)?;
    // NEW-B8B2-01 (0.9.18): unidade inteira (UN, PC, PAR...) não tem estoque
    // quebrado (nem o inicial, nem o mínimo), como já não vende quebrado.
    if !unidades::fracionada(conn, &dados.unidade)? {
        if dados.tipo != "servico" && estoque_inicial % 1000 != 0 {
            return Err(Erro::campo("estoqueInicial", estoque::inteira(&dados.unidade)));
        }
        if dados.estoque_minimo % 1000 != 0 {
            return Err(Erro::campo("estoqueMinimo", estoque::inteira(&dados.unidade)));
        }
        // A peça que já tem estoque quebrado não passa para uma unidade inteira: o resto não se venderia mais.
        if dados.tipo != "servico" && antes.as_ref().is_some_and(|a| a.unidade != dados.unidade) {
            let tem = estoque::saldo(conn, &id)?;
            if tem % 1000 != 0 {
                return Err(Erro::campo(
                    "unidade",
                    format!(
                        "Esta peça tem {} em estoque. Acerte o estoque para um número inteiro antes de mudar para {}.",
                        numeros::escrever_quantidade(tem),
                        dados.unidade
                    ),
                ));
            }
        }
    }

    // Código interno. Vazio numa peça nova (ou que está com código a
    // definir): o Rustinho dá o próximo deste caixa no fim (veja `faixas`).
    // Escrito à mão: não pode ser de outra peça (atual ou antigo). Uma peça
    // que já está com código repetido continua podendo ser alterada sem
    // trocar o código.
    let codigo_antes = antes.as_ref().map(|a| a.codigo.clone());
    let codigo_mudou = codigo_antes.as_deref() != Some(dados.codigo.as_str());
    if dados.codigo.is_empty() {
        if codigo_antes.as_deref().is_some_and(|c| !c.is_empty()) {
            return Err(Erro::campo("codigo", "O código interno não pode ficar vazio."));
        }
    } else if codigo_mudou {
        let mesmo_codigo: Option<String> = conn
            .query_row("SELECT nome FROM produto WHERE codigo = ?1 AND id <> ?2", params![dados.codigo, id], |l| {
                l.get(0)
            })
            .optional()?;
        if let Some(outro) = mesmo_codigo {
            return Err(Erro::campo("codigo", format!("O código {} já é da peça \"{outro}\".", dados.codigo)));
        }
        faixas::conferir_digitado(conn, &id, &dados.codigo)?;
    }
    let barras_mudou = antes.as_ref().map(|a| a.codigo_barras.as_str()) != Some(dados.codigo_barras.as_str());
    if !dados.codigo_barras.is_empty() && barras_mudou {
        let mesmo_barras: Option<String> =
            conn.query_row(SQL_BARRAS_DE_OUTRA_PECA, params![dados.codigo_barras, id], |l| l.get(0)).optional()?;
        if let Some(outro) = mesmo_barras {
            return Err(Erro::campo("codigoBarras", format!("Este código de barras já é da peça \"{outro}\".")));
        }
        if gtin::nao_gtin(&dados.codigo_barras) {
            if let Some(outro) = barras_parecido_de_outra_peca(conn, &dados.codigo_barras, &id)? {
                return Err(Erro::campo("codigoBarras", format!("Este código de barras já é da peça \"{outro}\".")));
            }
        }
    }

    // Código nos fornecedores (16/11/2026): conferido aqui, antes de gravar qualquer coisa da peça.
    let trocas_fornecedor = crate::catalogo::codigos::conferir_codigos_fornecedor(
        conn,
        &id,
        &ficha.codigos_fornecedor,
        fornecedores_retirados,
    )?;

    if let Some(t) = trocas_fornecedor.first() {
        if dados.tipo == "servico" {
            return Err(Erro::campo(&format!("codigosFornecedor.{}.nome", t.linha), "Serviço não tem fornecedor."));
        }
        // O código de antes identifica a ligação. Confira também acréscimos e mudanças só de grafia
        // feitas desde a abertura, sem bloquear quem está mudando apenas outro campo da peça.
        if !novo {
            let atuais = fornecedores_da_ficha(conn, &id)?;
            for (i, versao) in fornecedores_retirados {
                let l = &ficha.codigos_fornecedor[*i];
                if !atuais
                    .iter()
                    .any(|a| a.fornecedor_id == l.fornecedor_id && a.codigo == l.antes && a.versao == *versao)
                {
                    return Err(Erro::campo(
                        &format!("codigosFornecedor.{i}"),
                        "Outro caixa mudou ou usou este código. Abra a peça de novo para conferir.",
                    ));
                }
            }
            let mut anteriores = ficha.codigos_fornecedor.iter().filter(|l| !l.antes.is_empty());
            if atuais.len() != anteriores.clone().count()
                || anteriores.any(|l| !atuais.iter().any(|a| a.fornecedor_id == l.fornecedor_id && a.codigo == l.antes))
            {
                return Err(Erro::campo(
                    &format!("codigosFornecedor.{}", t.linha),
                    "Os códigos mudaram em outro caixa. Anote o rascunho e abra de novo para conferir.",
                ));
            }
        }
    }

    if dados.codigo.is_empty() {
        dados.codigo = faixas::gerar_para_peca(conn)?.unwrap_or_default();
    }

    // A validação é local. Um código ainda pendente é conferido ao salvar.
    let confirmado: i64 = match &antes {
        Some(a) if a.codigo == dados.codigo => {
            let atual: i64 =
                conn.query_row("SELECT codigo_validado FROM produto WHERE id = ?1", [&id], |l| l.get(0))?;
            if atual == 1 {
                1
            } else {
                faixas::confirmado_ao_salvar(conn, &id, &dados.codigo)?
            }
        }
        _ => faixas::confirmado_ao_salvar(conn, &id, &dados.codigo)?,
    };

    let tabelas = config::tabelas_preco(conn)?;
    let detalhes = match &antes {
        Some(a) => {
            let mut d = diferencas(&tabelas, a, &dados);
            d.extend(trocas_fornecedor.iter().map(|t| t.detalhe()));
            if !ficha.retirar_barras.is_empty() {
                d.push("Códigos de barras extras alterados".into());
            }
            if d.is_empty() {
                return Ok((id, false)); // nada mudou
            }
            d
        }
        None => {
            let mut d: Vec<_> = trocas_fornecedor.iter().map(|t| t.detalhe()).collect();
            if let Some(preco) = dados.precos.iter().find(|p| p.tabela == 1).and_then(|p| p.preco) {
                d.push(format!("{}: {}", nome_tabela(&tabelas, 1), numeros::escrever_dinheiro(preco)));
            }
            if estoque_inicial != 0 {
                d.push(format!("Estoque inicial: {}", numeros::escrever_quantidade(estoque_inicial)));
            }
            d
        }
    };

    let (busca, codigos) = texto_busca(&dados);
    // B04 (7.5): o nome sem acento gravado junto com o nome (o desempate da
    // lista de Peças, com índice); derivado, como a busca e os códigos.
    let nome_normalizado = texto::normalizar(&dados.nome);
    let agora = tempo::agora();
    if novo {
        conn.execute(
            "INSERT INTO produto (id, codigo, nome, marca, unidade, codigo_barras, codigo_original, categoria,
                                  custo, estoque_minimo, local, ncm, cest, origem, anp_codigo, anp_descricao,
                                  peso_gramas, desconto_maximo, comissao, observacoes, ativo, busca, codigos,
                                  criado_em, criado_por, atualizado_em, atualizado_por, dispositivo, csosn, monofasico,
                                  tipo, oferta_preco, oferta_ate, preco_aberto, variacao, grade, fiscal, codigo_validado,
                                  nome_normalizado)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20,
                     ?21, ?22, ?23, ?24, ?25, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37)",
            params![
                id,
                dados.codigo,
                dados.nome,
                dados.marca,
                dados.unidade,
                dados.codigo_barras,
                dados.codigo_original,
                dados.categoria,
                dados.custo,
                dados.estoque_minimo,
                dados.local,
                dados.ncm,
                dados.cest,
                dados.origem,
                dados.anp_codigo,
                dados.anp_descricao,
                dados.peso_gramas,
                dados.desconto_maximo,
                dados.comissao,
                dados.observacoes,
                dados.ativo,
                busca,
                codigos,
                agora,
                usuario_id,
                dispositivo,
                dados.csosn,
                dados.monofasico,
                dados.tipo,
                dados.oferta_preco,
                dados.oferta_ate,
                dados.preco_aberto,
                dados.variacao,
                dados.grade,
                dados.fiscal.para_json(),
                confirmado,
                nome_normalizado,
            ],
        )?;
    } else {
        conn.execute(
            "UPDATE produto SET codigo = ?2, nome = ?3, marca = ?4, unidade = ?5, codigo_barras = ?6,
                    codigo_original = ?7, categoria = ?8, custo = ?9, estoque_minimo = ?10, local = ?11,
                    ncm = ?12, cest = ?13, origem = ?14, anp_codigo = ?15, anp_descricao = ?16,
                    peso_gramas = ?17, desconto_maximo = ?18, comissao = ?19, observacoes = ?20, ativo = ?21,
                    busca = ?22, codigos = ?23, atualizado_em = ?24, atualizado_por = ?25, dispositivo = ?26,
                    csosn = ?27, monofasico = ?28, tipo = ?29, oferta_preco = ?30, oferta_ate = ?31,
                    preco_aberto = ?32, variacao = ?33, grade = ?34, fiscal = ?35, codigo_validado = ?36,
                    nome_normalizado = ?37
              WHERE id = ?1",
            params![
                id,
                dados.codigo,
                dados.nome,
                dados.marca,
                dados.unidade,
                dados.codigo_barras,
                dados.codigo_original,
                dados.categoria,
                dados.custo,
                dados.estoque_minimo,
                dados.local,
                dados.ncm,
                dados.cest,
                dados.origem,
                dados.anp_codigo,
                dados.anp_descricao,
                dados.peso_gramas,
                dados.desconto_maximo,
                dados.comissao,
                dados.observacoes,
                dados.ativo,
                busca,
                codigos,
                agora,
                usuario_id,
                dispositivo,
                dados.csosn,
                dados.monofasico,
                dados.tipo,
                dados.oferta_preco,
                dados.oferta_ate,
                dados.preco_aberto,
                dados.variacao,
                dados.grade,
                dados.fiscal.para_json(),
                confirmado,
                nome_normalizado,
            ],
        )?;
        conn.execute("DELETE FROM produto_aplicacao WHERE produto_id = ?1", [&id])?;
        conn.execute("DELETE FROM produto_equivalente WHERE produto_id = ?1", [&id])?;
        // O código de antes fica guardado: etiquetas velhas ainda o têm, e ele
        // nunca vai para outra peça.
        if let Some(velho) = codigo_antes.filter(|c| !c.is_empty() && *c != dados.codigo) {
            crate::catalogo::codigos::guardar_codigo_antigo(conn, &velho, &id, &agora)?;
        }
    }

    precos::gravar(conn, &id, antes.as_ref().map(|a| a.precos.as_slice()).unwrap_or_default(), &dados.precos)?;
    for (ordem, a) in dados.aplicacoes.iter().enumerate() {
        conn.execute(
            "INSERT INTO produto_aplicacao (id, produto_id, ordem, montadora, modelo, motor, ano_inicio, ano_fim, observacao)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![tempo::novo_id(), id, ordem as i64, a.montadora, a.modelo, a.motor, a.ano_inicio, a.ano_fim, a.observacao],
        )?;
    }
    for (ordem, q) in dados.equivalentes.iter().enumerate() {
        conn.execute(
            "INSERT INTO produto_equivalente (id, produto_id, ordem, marca, codigo, codigo_compacto)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![tempo::novo_id(), id, ordem as i64, q.marca, q.codigo, texto::compactar(&q.codigo)],
        )?;
    }
    retiradas.registrar(conn, &id, dispositivo, usuario_id)?;
    crate::catalogo::codigos::registrar_gtins_da_ficha(conn, &id, &dados.gtins, &agora)?;
    for t in &trocas_fornecedor {
        use crate::catalogo::codigos::{trocar_codigo_fornecedor, vincular_fornecedor, JaLigado};
        if t.retirar {
            if !crate::catalogo::codigos::desvincular_fornecedor_se_produto(conn, &t.fornecedor_id, &t.antes, &id)? {
                return Err(Erro::campo(
                    &format!("codigosFornecedor.{}", t.linha),
                    "A ligação mudou. Abra a peça de novo para conferir.",
                ));
            }
            // O código pode ter mudado desde a compra. A retirada pertence ao
            // par peça e fornecedor, mesmo após a limpeza das versões antigas.
            auditoria::registrar(
                conn,
                dispositivo,
                Some(usuario_id),
                "produto.retirar_fornecedor",
                "produto_fornecedor",
                &serde_json::json!([id, t.fornecedor_id]).to_string(),
                &[t.detalhe()],
            )?;
        } else if !t.antes.is_empty() {
            trocar_codigo_fornecedor(conn, t)?;
        } else if !vincular_fornecedor(conn, &t.fornecedor_id, &t.codigo, &id, 1000, JaLigado::Manter)? {
            return Err(Erro::campo(&format!("codigosFornecedor.{}", t.linha), "Confira o código no fornecedor."));
        }
    }

    if novo && estoque_inicial != 0 {
        estoque::lancar(conn, dispositivo, Some(usuario_id), &id, estoque_inicial, "inicial", "Estoque inicial")?;
    }
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        if novo { "produto.criar" } else { "produto.alterar" },
        "produto",
        &id,
        &detalhes,
    )?;
    if !retiradas.vazias() || !fornecedores_retirados.is_empty() {
        crate::dados::operacao_inteira::separar_inteira(conn)?;
    }
    Ok((id, true))
}

/// 016 T074 (pedido do proprietário de 09/12/2026; D-T074): apaga a unidade. Em uso, as peças passam para a
/// substituta; da que vende quebrado para uma inteira, só se nenhuma peça tem estoque quebrado. Fica aqui (e não em
/// `unidades`) porque muda as peças, e quem grava na tabela delas é este módulo. Devolve (sigla, substituta, peças
/// que mudaram). Quem chama abre a transação e registra.
pub fn apagar_unidade(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    sigla: &str,
    substituta: &str,
) -> Resultado<(String, String, usize)> {
    let a = unidades::conferir_apagar(conn, sigla, substituta)?;
    if a.de_quebrada_para_inteira && alguma_com_estoque_quebrado(conn, &a.sigla)? {
        return Err(Erro::campo(
            "substituta",
            format!(
                "Alguma peça da {} tem estoque ou estoque mínimo quebrado (como 0,350). Escolha uma unidade que vende \
                 quebrado.",
                a.sigla
            ),
        ));
    }
    let mudaram = if a.pecas > 0 { trocar_unidade(conn, dispositivo, usuario_id, &a.sigla, &a.substituta)? } else { 0 };
    unidades::remover(conn, &a.sigla)?;
    Ok((a.sigla, a.substituta, mudaram))
}

/// 016 T074: as peças da unidade `de` passam para a `para` (todas: ativas, inativas e serviços), cada uma com quem
/// mudou e quando (a troca de dados leva a peça inteira). Devolve quantas mudaram. Quem chama confere as unidades e
/// faz tudo numa transação.
pub(crate) fn trocar_unidade(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    de: &str,
    para: &str,
) -> Resultado<usize> {
    Ok(conn.execute(
        "UPDATE produto SET unidade = ?2, atualizado_em = ?3, atualizado_por = ?4, dispositivo = ?5 WHERE unidade = ?1",
        params![de, para, tempo::agora(), usuario_id, dispositivo],
    )?)
}

/// 016 T074: alguma peça da unidade tem estoque quebrado (como 0,350)? O estoque mínimo quebrado conta também
/// (revisão Sonnet C1): numa unidade inteira, a ficha com mínimo quebrado não grava mais.
pub(crate) fn alguma_com_estoque_quebrado(conn: &Connection, unidade: &str) -> Resultado<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM produto p
                        WHERE p.unidade = ?1
                          AND (p.estoque_minimo % 1000 <> 0
                               OR (SELECT COALESCE(SUM(m.quantidade), 0) FROM estoque_movimento m
                                    WHERE m.produto_id = p.id) % 1000 <> 0))",
        [unidade],
        |l| l.get(0),
    )?)
}

/// 016 T075: a peça foi apagada (tem a marca `produto_apagado`)?
pub fn apagada(conn: &Connection, id: &str) -> Resultado<bool> {
    Ok(conn.query_row("SELECT EXISTS(SELECT 1 FROM produto_apagado WHERE produto_id = ?1)", [id], |l| l.get(0))?)
}

/// 016 T075: a peça apagada não muda mais (nem a ficha, nem o estoque, nem uma variação nova).
pub fn exigir_nao_apagada(conn: &Connection, id: &str) -> Resultado<()> {
    if apagada(conn, id)? {
        return Err(Erro::validacao(
            "Esta peça foi apagada e não muda mais. As vendas, compras e ordens de serviço que já têm ela continuam \
             com o nome dela.",
        ));
    }
    Ok(())
}

/// 016 T075 (pedido do proprietário de 09/12/2026, decisão "Some de tudo"): apaga a peça. A que nunca foi usada
/// (nada de estoque, venda, devolução, OS, encomenda, compra, código antigo, pendência do XML, junção ou trabalho
/// guardado) e que nunca saiu deste caixa (regra A7.2 do `remover_provisorio_se_orfao`) é apagada de vez, com o que é
/// só dela. A que tem história fica no banco para a história continuar com o nome dela: desativada, sem código de
/// barras, GTINs e ligações de fornecedor (o código pode ir para uma peça nova) e com a marca `produto_apagado`, que a
/// tira de todas as listas, buscas e escolhas. A peça em que outras foram juntadas fica (a junção não se desfaz).
/// Devolve (nome, apagada de vez). Quem chama abre a transação e registra.
pub fn apagar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str) -> Resultado<(String, bool)> {
    let Some(nome): Option<String> =
        conn.query_row("SELECT nome FROM produto WHERE id = ?1", [id], |l| l.get(0)).optional()?
    else {
        return Err(Erro::validacao("Esta peça não existe mais. Ela pode ter sido apagada agora."));
    };
    if apagada(conn, id)? {
        return Err(Erro::validacao("Esta peça já foi apagada."));
    }
    let juntadas: i64 = conn.query_row("SELECT COUNT(*) FROM produto_juncao WHERE para_id = ?1", [id], |l| l.get(0))?;
    if juntadas > 0 {
        return Err(Erro::validacao(format!(
            "{nome} fica: {} juntada{} nela, e a junção não se desfaz. O estoque e os códigos {} estão nesta peça.",
            if juntadas == 1 { "uma peça foi".to_string() } else { format!("{juntadas} peças foram") },
            if juntadas == 1 { "" } else { "s" },
            if juntadas == 1 { "dela" } else { "delas" },
        )));
    }
    let mut tem_historia = false;
    for sql in [
        "SELECT EXISTS(SELECT 1 FROM estoque_movimento WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM venda_item WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM devolucao_item WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM ordem_servico_item WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM encomenda WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM compra_item WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM produto_codigo_antigo WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM xml_pendencia_identificacao WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM produto_juncao WHERE produto_id = ?1)",
        // Uma venda, OS ou compra guardada para continuar depois (recuperação, 0028) que tem a peça.
        "SELECT EXISTS(SELECT 1 FROM trabalho WHERE instr(estado_json, ?1) > 0)",
    ] {
        if conn.query_row::<bool, _, _>(sql, [id], |l| l.get(0))? {
            tem_historia = true;
            break;
        }
    }
    // A7.2: com outros caixas, a peça pode já estar numa venda sem rede noutro caixa.
    let outros_caixas: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sync_par) OR EXISTS(SELECT 1 FROM alteracao WHERE dispositivo <> ?1)",
        [dispositivo],
        |l| l.get(0),
    )?;
    if !tem_historia && !outros_caixas {
        // Os preços, aplicações, equivalentes, ligações de fornecedor e GTINs saem juntos (ON DELETE CASCADE).
        conn.execute("DELETE FROM produto WHERE id = ?1", [id])?;
        return Ok((nome, true));
    }
    crate::catalogo::codigos::limpar_gtins_do_produto(conn, id)?;
    crate::catalogo::codigos::soltar_fornecedores_do_produto(conn, id)?;
    let agora = tempo::agora();
    conn.execute(
        "UPDATE produto SET ativo = 0, codigo_barras = '', atualizado_em = ?2, atualizado_por = ?3, dispositivo = ?4
          WHERE id = ?1",
        params![id, agora, usuario_id, dispositivo],
    )?;
    crate::catalogo::codigos::refazer_indice(conn, id)?;
    conn.execute(
        "INSERT INTO produto_apagado (produto_id, em, por) VALUES (?1, ?2, ?3)",
        params![id, agora, (!usuario_id.is_empty()).then_some(usuario_id)],
    )?;
    Ok((nome, false))
}

/// T111 (A5 — limpeza anti-órfão + Achado 7): remove (em caixa único) ou
/// desativa (em ambiente multi-caixa, preservando referências offline de
/// vendas/encomendas) uma peça nascida automaticamente na importação de compra
/// quando ela ficou órfã (item trocado, ignorado ou rascunho descartado).
/// Também limpa o vínculo `(fornecedor_id, codigo_fornecedor)` se não houver
/// mais nenhum item de compra desse fornecedor usando aquele código na peça
/// (evita zumbi quando dois fornecedores compartilham o mesmo GTIN).
pub(crate) fn remover_provisorio_se_orfao(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    produto_id: &str,
    fornecedor_id: &str,
    codigo_fornecedor: &str,
) -> Resultado<bool> {
    let Some((_nome, criado_em, atualizado_em, ativo)): Option<(String, String, String, i64)> = conn
        .query_row("SELECT nome, criado_em, atualizado_em, ativo FROM produto WHERE id = ?1", [produto_id], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?))
        })
        .optional()?
    else {
        return Ok(false);
    };
    if ativo == 0 || criado_em != atualizado_em {
        return Ok(false);
    }
    let veio_de_compra: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM auditoria
              WHERE entidade = 'produto' AND entidade_id = ?1 AND acao = 'produto.importar_compra')",
        [produto_id],
        |l| l.get(0),
    )?;
    if !veio_de_compra {
        return Ok(false);
    }
    let editada_ou_entrada: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM auditoria
          WHERE entidade = 'produto' AND entidade_id = ?1
            AND acao IN ('produto.alterar', 'compra.entrada', 'compra.estornar'))",
        [produto_id],
        |l| l.get(0),
    )?;
    if editada_ou_entrada {
        return Ok(false);
    }
    for sql in [
        "SELECT EXISTS(SELECT 1 FROM estoque_movimento WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM venda_item WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM devolucao_item WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM ordem_servico_item WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM encomenda WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM produto_codigo_antigo WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM xml_pendencia_identificacao WHERE produto_id = ?1)",
    ] {
        let em_uso: bool = conn.query_row(sql, [produto_id], |l| l.get(0))?;
        if em_uso {
            return Ok(false);
        }
    }
    // Achado 7.1: se não resta nenhum item de compra deste fornecedor com o
    // mesmo código apontando para a peça provisória intocada, solta o vínculo
    // dele agora para não travar a limpeza ao descartar a última nota.
    let compacto = texto::compactar(codigo_fornecedor);
    if !fornecedor_id.is_empty() && !compacto.is_empty() {
        let mut stmt = conn.prepare_cached(
            "SELECT i.codigo_fornecedor FROM compra_item i JOIN compra c ON c.id = i.compra_id
              WHERE i.produto_id = ?1 AND c.fornecedor_id = ?2",
        )?;
        let ainda_usado_pelo_fornecedor = stmt
            .query_map(params![produto_id, fornecedor_id], |l| l.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?
            .into_iter()
            .any(|cod| texto::compactar(&cod) == compacto);
        if !ainda_usado_pelo_fornecedor {
            crate::catalogo::codigos::desvincular_fornecedor_se_produto(
                conn,
                fornecedor_id,
                codigo_fornecedor,
                produto_id,
            )?;
        }
    }
    let ainda_em_compra: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM compra_item WHERE produto_id = ?1)", [produto_id], |l| l.get(0))?;
    if ainda_em_compra {
        return Ok(false);
    }
    let outro_fornecedor: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM produto_fornecedor WHERE produto_id = ?1)", [produto_id], |l| {
            l.get(0)
        })?;
    if outro_fornecedor {
        return Ok(false);
    }
    // Achado 7.2: em ambiente multi-caixa, a peça pode já ter viajado e sido
    // usada offline noutro caixa (venda/encomenda); desativar em vez de apagar
    // fisicamente preserva a integridade referencial da sincronização.
    let varios = varios_caixas(conn, dispositivo)?;
    tirar_peca_provisoria(conn, dispositivo, usuario_id, produto_id, varios, "item/rascunho da compra")?;
    Ok(true)
}

/// 016 T032 (contrato §4): "Reativar a peça" pelo lote de pendências do XML: ela volta à busca e à venda, com o
/// histórico dela. Devolve se reativou (já ativa: nada muda). Fica em `produtos` (escritor de `produto`).
pub(crate) fn reativar(conn: &Connection, produto_id: &str, usuario_id: &str, dispositivo: &str) -> Resultado<bool> {
    Ok(conn.execute(
        "UPDATE produto SET ativo = 1, atualizado_em = ?2, atualizado_por = ?3, dispositivo = ?4
          WHERE id = ?1 AND ativo = 0",
        params![produto_id, tempo::agora(), usuario_id, dispositivo],
    )? > 0)
}

/// 016 T033 (D5): o desfazer do lote de pendências do XML volta o `ativo` e o código de barras do "antes" (só se
/// mudaram). Fica em `produtos` (escritor de `produto`).
pub(crate) fn voltar_ativo_e_barras(
    conn: &Connection,
    produto_id: &str,
    ativo: i64,
    barras: &str,
    usuario_id: &str,
    dispositivo: &str,
) -> Resultado<()> {
    conn.execute(
        "UPDATE produto SET ativo = ?2, codigo_barras = ?3, atualizado_em = ?4, atualizado_por = ?5, dispositivo = ?6
          WHERE id = ?1 AND (ativo <> ?2 OR codigo_barras <> ?3)",
        params![produto_id, ativo, barras, tempo::agora(), usuario_id, dispositivo],
    )?;
    Ok(())
}

/// Achado 7.2 (T111) e 016 T033: há mais de um caixa (um par de troca, ou alterações vindas de outro computador)?
/// Com vários caixas, a peça provisória é desativada, nunca apagada.
pub(crate) fn varios_caixas(conn: &Connection, dispositivo: &str) -> Resultado<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sync_par) OR EXISTS(SELECT 1 FROM alteracao WHERE dispositivo <> ?1)",
        [dispositivo],
        |l| l.get(0),
    )?)
}

/// T111 e 016 T033 (D5): tira a peça provisória que nunca foi usada. Com vários caixas, desativa (V2-2: solta o
/// código de barras e os GTINs, e refaz o índice, para que a mesma nota não caia em `peca_desativada`; o registro
/// fica para as referências de outro caixa); num caixa só, apaga. Sempre com `produto.desfazer_provisorio` (a peça
/// desfeita nunca volta como candidata). `contexto`: o que foi desfeito, para a auditoria. Devolve `true` quando
/// desativou.
pub(crate) fn tirar_peca_provisoria(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    produto_id: &str,
    varios: bool,
    contexto: &str,
) -> Resultado<bool> {
    let nome: String = conn
        .query_row("SELECT nome FROM produto WHERE id = ?1", [produto_id], |l| l.get(0))
        .optional()?
        .unwrap_or_default();
    let por = (!usuario_id.is_empty()).then_some(usuario_id);
    if varios {
        crate::catalogo::codigos::limpar_gtins_do_produto(conn, produto_id)?;
        conn.execute(
            "UPDATE produto SET ativo = 0, codigo_barras = '', atualizado_em = ?2, atualizado_por = ?3, dispositivo = ?4 WHERE id = ?1",
            params![produto_id, tempo::agora(), usuario_id, dispositivo],
        )?;
        crate::catalogo::codigos::refazer_indice(conn, produto_id)?;
        auditoria::registrar(
            conn,
            dispositivo,
            por,
            "produto.desfazer_provisorio",
            "produto",
            produto_id,
            &[format!(
                "Peça \"{nome}\" desativada ao desfazer {contexto} em ambiente multi-caixa (nunca movimentada nem editada)"
            )],
        )?;
    } else {
        crate::catalogo::codigos::limpar_gtins_do_produto(conn, produto_id)?;
        conn.execute("DELETE FROM produto WHERE id = ?1", [produto_id])?;
        auditoria::registrar(
            conn,
            dispositivo,
            por,
            "produto.desfazer_provisorio",
            "produto",
            produto_id,
            &[format!("Peça \"{nome}\" removida ao desfazer {contexto} (nunca movimentada nem editada)")],
        )?;
    }
    Ok(varios)
}

/// D-09: a ficha para quem não vê custos (o caixa): sem o custo, sem o %
/// de lucro (o gravado e o sugerido) e sem as linhas do histórico que
/// mostram o custo ou o lucro.
pub fn esconder_custos(f: &mut ProdutoFicha) {
    f.custo = String::new();
    for p in &mut f.precos {
        p.lucro = String::new();
        p.lucro_sugerido = String::new();
        p.lucro_sugerido_servico = String::new();
    }
    for r in &mut f.historico {
        r.detalhes.retain(|d| !d.starts_with("Custo") && !d.starts_with("Lucro"));
    }
    f.estado_precos = std::mem::take(&mut f.estado_sem_custos);
    f.ver_custos = false;
}

/// O recibo e o rascunho podem ter sido gravados com outra permissão.
/// Filtra a cópia de saída sem alterar o que ficou guardado.
pub(crate) fn restringir_ficha_guardada(v: &mut serde_json::Value) {
    use serde_json::Value;
    let Some(obj) = v.as_object_mut() else { return };
    if obj.contains_key("verCustos") {
        obj.insert("verCustos".into(), Value::Bool(false));
    }
    for chave in ["custo", "lucro", "lucroSugerido", "lucroSugeridoServico"] {
        if let Some(valor) = obj.get_mut(chave) {
            *valor = Value::String(String::new());
        }
    }
    if obj.get("digitado").and_then(Value::as_str) == Some("lucro") {
        obj.insert("digitado".into(), Value::String(String::new()));
    }
    if let Some(itens) = obj.get_mut("precos").and_then(Value::as_array_mut) {
        itens.iter_mut().for_each(restringir_ficha_guardada);
    }
    if let Some(lista) = obj.get_mut("historico").and_then(Value::as_array_mut) {
        for registro in lista {
            if let Some(linhas) = registro.get_mut("detalhes").and_then(Value::as_array_mut) {
                linhas.retain(|d| !d.as_str().is_some_and(|s| s.starts_with("Custo") || s.starts_with("Lucro")));
            }
        }
    }
}

/// D-09: o que chega de quem não vê custos não mexe neles. O custo fica o
/// gravado (peça nova: sem custo) e o % de lucro sai do preço, como sempre.
pub fn tirar_custos_da_entrada(conn: &Connection, f: &mut ProdutoFicha) -> Resultado<()> {
    f.custo = if f.id.trim().is_empty() {
        String::new()
    } else {
        let custo = carregar(conn, &f.id)?.custo;
        if custo > 0 {
            numeros::escrever_dinheiro(custo)
        } else {
            String::new()
        }
    };
    for p in &mut f.precos {
        p.lucro = String::new();
        if p.digitado.as_deref() == Some("lucro") {
            p.digitado = Some(String::new());
        }
    }
    Ok(())
}

/// Salvar esta ficha muda o preço de venda da peça (o preço de alguma
/// tabela, a oferta, o "preço na hora da venda") ou a regra de preço (o %
/// de lucro, ou se a peça acompanha as tabelas)? Isso é do gerente, com custo ou sem (D-09).
/// Peça nova também exige gerente se deixar de acompanhar. Desconto na venda é outra coisa
/// (tem as permissões dele). Ficha com erro: não (o `salvar` recusa com a
/// mensagem certa).
pub fn muda_preco(conn: &Connection, f: &ProdutoFicha) -> Resultado<bool> {
    if f.id.trim().is_empty() {
        return Ok(validar(conn, f, None).is_ok_and(|(dados, _)| precos::protegida(&dados.precos)));
    }
    let antes = carregar(conn, &f.id)?;
    let Ok((dados, _)) = validar(conn, f, Some(&antes)) else { return Ok(false) };
    Ok(antes.precos != dados.precos
        || antes.oferta_preco != dados.oferta_preco
        || antes.oferta_ate != dados.oferta_ate
        || antes.preco_aberto != dados.preco_aberto)
}

/// R4 (D-AUD-4, decisão do proprietário de 25/11/2026): esta gravação muda o
/// desconto máximo ou a comissão da peça? Na peça nova, conta como mudança
/// preencher qualquer um dos dois (de fábrica, ficam vazios). Com dados
/// inválidos responde "não": a gravação recusa pelo campo, como sempre.
fn mudancas_de_desconto_e_comissao(conn: &Connection, f: &ProdutoFicha) -> Resultado<(bool, bool)> {
    let antes = if f.id.trim().is_empty() { None } else { Some(carregar(conn, &f.id)?) };
    let Ok((dados, _)) = validar(conn, f, antes.as_ref()) else { return Ok((false, false)) };
    let (desconto, comissao) = antes.map_or((None, None), |a| (a.desconto_maximo, a.comissao));
    Ok((desconto != dados.desconto_maximo, comissao != dados.comissao))
}

#[cfg(test)]
thread_local! {
    pub(crate) static ANTES_DE_GRAVAR_FICHA: std::cell::Cell<Option<fn(&Connection)>> = const { std::cell::Cell::new(None) };
}

/// R24 (DP-23, decisão do proprietário de 25/11/2026): esta gravação muda o
/// CSOSN da peça? Na peça nova, conta como mudança escolher um CSOSN em vez
/// do automático (o de fábrica).
pub fn muda_csosn(conn: &Connection, f: &ProdutoFicha) -> Resultado<bool> {
    let antes = if f.id.trim().is_empty() { None } else { Some(carregar(conn, &f.id)?) };
    let Ok((dados, _)) = validar(conn, f, antes.as_ref()) else { return Ok(false) };
    Ok(antes.map(|a| a.csosn).unwrap_or_default() != dados.csosn)
}

/// Lê os dados gravados de uma peça.
fn carregar(conn: &Connection, id: &str) -> Resultado<Dados> {
    let mut d = conn
        .query_row(
            "SELECT codigo, nome, marca, unidade, codigo_barras, codigo_original, categoria, ativo, custo,
                    estoque_minimo, local, ncm, cest, origem, anp_codigo, anp_descricao, peso_gramas,
                    desconto_maximo, comissao, observacoes, csosn, monofasico,
                    tipo, oferta_preco, oferta_ate, preco_aberto, variacao, grade, fiscal
               FROM produto WHERE id = ?1",
            [id],
            |l| {
                Ok(Dados {
                    codigo: l.get(0)?,
                    nome: l.get(1)?,
                    marca: l.get(2)?,
                    unidade: l.get(3)?,
                    codigo_barras: l.get(4)?,
                    codigo_original: l.get(5)?,
                    categoria: l.get(6)?,
                    ativo: l.get(7)?,
                    custo: l.get(8)?,
                    estoque_minimo: l.get(9)?,
                    local: l.get(10)?,
                    ncm: l.get(11)?,
                    cest: l.get(12)?,
                    origem: l.get(13)?,
                    anp_codigo: l.get(14)?,
                    anp_descricao: l.get(15)?,
                    peso_gramas: l.get(16)?,
                    desconto_maximo: l.get(17)?,
                    comissao: l.get(18)?,
                    observacoes: l.get(19)?,
                    csosn: l.get(20)?,
                    monofasico: l.get(21)?,
                    tipo: l.get(22)?,
                    oferta_preco: l.get(23)?,
                    oferta_ate: l.get(24)?,
                    preco_aberto: l.get(25)?,
                    variacao: l.get(26)?,
                    grade: l.get(27)?,
                    fiscal: fiscal::FiscalPeca::de_json(&l.get::<_, String>(28)?),
                    ..Default::default()
                })
            },
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Peça".into()))?;

    d.precos = precos::gravados(conn, id)?;

    let mut consulta = conn.prepare_cached(
        "SELECT montadora, modelo, motor, ano_inicio, ano_fim, observacao
           FROM produto_aplicacao WHERE produto_id = ?1 ORDER BY ordem",
    )?;
    d.aplicacoes = consulta
        .query_map([id], |l| {
            Ok(Aplicacao {
                montadora: l.get(0)?,
                modelo: l.get(1)?,
                motor: l.get(2)?,
                ano_inicio: l.get(3)?,
                ano_fim: l.get(4)?,
                observacao: l.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;

    let mut consulta =
        conn.prepare_cached("SELECT marca, codigo FROM produto_equivalente WHERE produto_id = ?1 ORDER BY ordem")?;
    d.equivalentes = consulta
        .query_map([id], |l| Ok(Equivalente { marca: l.get(0)?, codigo: l.get(1)? }))?
        .collect::<Result<_, _>>()?;

    let mut consulta =
        conn.prepare_cached("SELECT gtin, tipo, origem FROM produto_gtin WHERE produto_id = ?1 ORDER BY ordem, rowid")?;
    let mut gtins: Vec<GtinFicha> = consulta
        .query_map([id], |l| Ok(GtinFicha { gtin: l.get(0)?, tipo: l.get(1)?, origem: l.get(2)? }))?
        .collect::<Result<_, _>>()?;
    if !d.codigo_barras.is_empty() && !gtins.iter().any(|x| x.gtin == d.codigo_barras && x.tipo == "comercial") {
        gtins.insert(0, GtinFicha { gtin: d.codigo_barras.clone(), tipo: "comercial".into(), origem: "manual".into() });
    }
    d.gtins = gtins;
    Ok(d)
}

fn fornecedores_da_ficha(conn: &Connection, id: &str) -> Resultado<Vec<CodigoFornecedor>> {
    // A mais recente primeiro. No empate (o mesmo segundo), um desempate fixo pela chave da ligação, igual em todos
    // os caixas (F-2, decisão do proprietário, 16/11/2026): a ordem não depende da ordem das linhas no banco.
    // Uma compra pode usar a ligação sem mudar o código nem o fator. Confira os usos juntos, uma vez por ficha.
    // A versão da troca segue a mesma ordem dos gatilhos. O resumo continua válido ao recuperar em outro caixa.
    let mut consulta = conn.prepare_cached(
        "WITH usos AS MATERIALIZED (
             SELECT c.fornecedor_id, rustinho_compactar(i.codigo_fornecedor) AS compacto,
                    group_concat(i.id || ':' || c.situacao ORDER BY i.id) AS compras
               FROM compra_item i JOIN compra c ON c.id = i.compra_id
              WHERE i.produto_id = ?1 GROUP BY c.fornecedor_id, compacto
         )
         SELECT p.nome, f.codigo, f.fator, f.fornecedor_id,
                json_array(f.produto_id, f.fornecedor_id, f.codigo, f.fator, u.compras,
                     (SELECT id FROM alteracao WHERE tabela = 'produto_fornecedor' AND compactada = 0
                        AND chave = json_array(f.fornecedor_id, f.codigo_compacto) ORDER BY ordem DESC, id DESC LIMIT 1))
           FROM produto_fornecedor f JOIN pessoa p ON p.id = f.fornecedor_id
           LEFT JOIN usos u ON u.fornecedor_id = f.fornecedor_id AND u.compacto = f.codigo_compacto
          WHERE f.produto_id = ?1 AND p.documento IS NOT ?2
          ORDER BY f.atualizado_em DESC, f.fornecedor_id, f.codigo_compacto",
    )?;
    let fornecedores = consulta
        .query_map(params![id, crate::config::cnpj_configurado(conn)?], |l| {
            Ok(CodigoFornecedor {
                fornecedor_id: l.get(3)?,
                fornecedor: l.get(0)?,
                codigo: l.get(1)?,
                fator: numeros::escrever_quantidade(l.get(2)?),
                versao: crate::dados::resumo::sha256_hex(&l.get::<_, String>(4)?),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(fornecedores)
}

/// Ficha completa de uma peça para a tela.
pub fn ficha(conn: &Connection, id: &str) -> Resultado<ProdutoFicha> {
    let d = carregar(conn, id)?;
    let tabelas = config::tabelas_preco(conn)?;
    let (criado_em, criado_por, atualizado_em, atualizado_por): (String, String, String, String) = conn.query_row(
        "SELECT p.criado_em, COALESCE(c.nome, ''), p.atualizado_em, COALESCE(a.nome, '')
           FROM produto p
           LEFT JOIN usuario c ON c.id = p.criado_por
           LEFT JOIN usuario a ON a.id = p.atualizado_por
          WHERE p.id = ?1",
        [id],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
    )?;
    let saldo = estoque::saldo(conn, id)?;
    let hoje = fiscal::hoje(conn)?;
    let grade_itens = if d.grade.is_empty() { Vec::new() } else { itens_grade(conn, &d.grade)? };
    let fracionada = unidades::fracionada(conn, &d.unidade)?;
    let tributacao = fiscal::tributacao(conn, &fiscal::uf_loja(conn)?, &d.cest, &d.csosn, &fiscal::hoje(conn)?)?;
    let fornecedores = fornecedores_da_ficha(conn, id)?;

    let estado = |com_custos: bool| precos::estado(d.custo, &d.tipo, d.preco_aberto, &d.precos, com_custos);
    let (estado_precos, estado_sem_custos) = (estado(true), estado(false));
    let acompanha = Some(!precos::protegida(&d.precos));
    let precos = tabelas
        .iter()
        .map(|t| {
            let p = d.precos.iter().find(|p| p.tabela == t.numero);
            PrecoFicha {
                tabela: t.numero,
                nome: t.nome.clone(),
                lucro: p.and_then(|p| p.lucro).map(numeros::escrever_percentual).unwrap_or_default(),
                preco: p.and_then(|p| p.preco).map(numeros::escrever_dinheiro).unwrap_or_default(),
                digitado: None,
                lucro_sugerido: t.lucro_padrao.clone(),
                lucro_sugerido_servico: t.lucro_servico.clone(),
            }
        })
        .collect();

    let codigo_aviso = faixas::problema_da_peca(conn, id)?.unwrap_or_default();
    // R13: com quem esta peça foi juntada, e as juntadas nela (o histórico delas entra no desta).
    let nome_de = |pid: &str| -> Resultado<String> {
        Ok(conn
            .query_row("SELECT codigo || ' · ' || nome FROM produto WHERE id = ?1", [pid], |l| l.get(0))
            .optional()?
            .unwrap_or_default())
    };
    let juntada_com = match conn
        .query_row("SELECT para_id FROM produto_juncao WHERE produto_id = ?1", [id], |l| l.get::<_, String>(0))
        .optional()?
    {
        Some(k) => nome_de(&estoque::raiz(conn, &k)?)?,
        None => String::new(),
    };
    let ids_juntadas: Vec<String> = conn
        // T029 (R12-B2 da 007): a linha sem `produto_id` (só por fora da troca) não quebra a ficha.
        .prepare(
            "SELECT produto_id FROM produto_juncao WHERE para_id = ?1 AND produto_id IS NOT NULL ORDER BY produto_id",
        )?
        .query_map([id], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    let mut historico = auditoria::historico(conn, "produto", id, 30)?;
    let mut juntadas = Vec::new();
    for j in &ids_juntadas {
        juntadas.push(nome_de(j)?);
        historico.extend(auditoria::historico(conn, "produto", j, 30)?);
    }
    if !ids_juntadas.is_empty() {
        historico.sort_by(|a, b| b.quando.cmp(&a.quando));
        historico.truncate(30);
    }
    Ok(ProdutoFicha {
        id: id.to_string(),
        codigo_aviso,
        codigo_previsto: String::new(),
        ver_custos: true,
        codigo: d.codigo,
        nome: d.nome,
        marca: d.marca,
        unidade: d.unidade,
        codigo_barras_antes: Some(d.codigo_barras.clone()),
        retirar_barras: Vec::new(),
        codigo_barras: d.codigo_barras,
        codigo_original: d.codigo_original,
        categoria: d.categoria,
        ativo: d.ativo,
        custo: if d.custo > 0 { numeros::escrever_dinheiro(d.custo) } else { String::new() },
        precos,
        acompanha,
        estado_precos,
        estado_sem_custos,
        estoque_inicial: String::new(),
        estoque_minimo: if d.estoque_minimo > 0 {
            numeros::escrever_quantidade(d.estoque_minimo)
        } else {
            String::new()
        },
        local: d.local,
        ncm: d.ncm,
        cest: d.cest,
        origem: d.origem,
        anp_codigo: d.anp_codigo,
        anp_descricao: d.anp_descricao,
        csosn: d.csosn,
        monofasico: d.monofasico,
        peso: if d.peso_gramas > 0 { numeros::escrever_quantidade(d.peso_gramas) } else { String::new() },
        desconto_maximo: d.desconto_maximo.map(numeros::escrever_percentual).unwrap_or_default(),
        comissao: d.comissao.map(numeros::escrever_percentual).unwrap_or_default(),
        observacoes: d.observacoes,
        aplicacoes: d
            .aplicacoes
            .into_iter()
            .map(|a| AplicacaoFicha {
                montadora: a.montadora,
                modelo: a.modelo,
                motor: a.motor,
                ano_inicio: a.ano_inicio.map(|x| x.to_string()).unwrap_or_default(),
                ano_fim: a.ano_fim.map(|x| x.to_string()).unwrap_or_default(),
                observacao: a.observacao,
            })
            .collect(),
        equivalentes: d
            .equivalentes
            .into_iter()
            .map(|q| EquivalenteFicha { marca: q.marca, codigo: q.codigo })
            .collect(),
        estoque: numeros::escrever_quantidade(saldo),
        estoque_valor: saldo,
        criado_em,
        criado_por,
        atualizado_em,
        atualizado_por,
        historico,
        juntada_com,
        juntadas,
        apagada: apagada(conn, id)?,
        tributacao: Some(tributacao),
        fornecedores,
        codigos_fornecedor: Vec::new(),
        gtins: d.gtins,
        oferta_valendo: oferta_vale(d.oferta_preco, &d.oferta_ate, &hoje),
        oferta_preco: d.oferta_preco.map(numeros::escrever_dinheiro).unwrap_or_default(),
        oferta_ate: if d.oferta_ate.is_empty() { String::new() } else { fiscal::data_br(&d.oferta_ate) },
        preco_aberto: d.preco_aberto,
        tipo: d.tipo,
        variacao: d.variacao,
        fiscal: d.fiscal,
        grade_itens,
        fracionada,
    })
}

/// A oferta vale nesta data ("AAAA-MM-DD")?
pub fn oferta_vale(preco: Option<i64>, ate: &str, hoje: &str) -> bool {
    preco.is_some() && (ate.is_empty() || ate >= hoje)
}

/// Preço da primeira tabela já com a oferta (SQL, para a peça `p`).
pub const SQL_PRECO_1: &str =
    "COALESCE(CASE WHEN p.oferta_preco IS NOT NULL AND (p.oferta_ate = '' OR p.oferta_ate >= date('now', 'localtime'))
                                    THEN p.oferta_preco END,
                               (SELECT preco FROM produto_preco WHERE produto_id = p.id AND tabela = 1))";

/// O mesmo sinal de `precos::protegida`: basta uma tabela, mesmo quando há oferta.
pub(crate) const SQL_PRECO_MANUAL: &str =
    "EXISTS (SELECT 1 FROM produto_preco WHERE produto_id = p.id AND protegido = 1)";

/// A oferta vale hoje (SQL, para a peça `p`).
pub const SQL_EM_OFERTA: &str =
    "(p.oferta_preco IS NOT NULL AND (p.oferta_ate = '' OR p.oferta_ate >= date('now', 'localtime')))";

fn itens_grade(conn: &Connection, grade: &str) -> Resultado<Vec<ItemGrade>> {
    let mut c =
        conn.prepare_cached("SELECT id, variacao, codigo FROM produto WHERE grade = ?1 ORDER BY criado_em, rowid")?;
    let lista: Vec<(String, String, String)> =
        c.query_map([grade], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?.collect::<Result<_, _>>()?;
    lista
        .into_iter()
        .map(|(id, variacao, codigo)| {
            Ok(ItemGrade { estoque: numeros::escrever_quantidade(estoque::saldo(conn, &id)?), id, variacao, codigo })
        })
        .collect()
}

/// Cria mais um tamanho ou cor a partir deste produto: copia tudo (preços,
/// fiscal, carros, e se acompanha as tabelas de preço) com código novo e estoque zero. `atual` = o tamanho ou cor
/// deste, se ainda não tiver. Devolve o id do novo.
pub fn criar_variacao(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    id: &str,
    atual: &str,
    nova: &str,
) -> Resultado<String> {
    criar_variacao_com_taxa(conn, dispositivo, usuario_id, id, atual, nova, "")
}

fn criar_variacao_com_taxa(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    id: &str,
    atual: &str,
    nova: &str,
    taxa: &str,
) -> Resultado<String> {
    exigir_nao_apagada(conn, id)?;
    let mut base = ficha(conn, id)?;
    let nova = texto_curto(nova, "nova", "Tamanho ou cor", 30)?;
    if nova.is_empty() {
        return Err(Erro::campo("nova", "Diga o novo tamanho ou cor (ex.: M, Azul G)."));
    }
    if base.variacao.is_empty() {
        let atual = texto_curto(atual, "atual", "Tamanho ou cor", 30)?;
        if atual.is_empty() {
            return Err(Erro::campo("atual", "Diga o tamanho ou a cor deste produto (ex.: P)."));
        }
        base.variacao = atual;
        base.nome = format!("{} {}", base.nome, base.variacao).chars().take(120).collect();
        salvar(conn, dispositivo, usuario_id, &base)?;
    }
    let grade: String = conn.query_row("SELECT grade FROM produto WHERE id = ?1", [id], |l| l.get(0))?;
    let grade = if grade.is_empty() { id.to_string() } else { grade };
    conn.execute("UPDATE produto SET grade = ?1 WHERE id = ?2 AND grade = ''", params![grade, id])?;
    let repetida: bool = conn
        .query_row(
            "SELECT 1 FROM produto WHERE grade = ?1 AND normalizar(variacao) = normalizar(?2)",
            params![grade, nova],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);
    if repetida {
        return Err(Erro::campo("nova", format!("Já existe \"{nova}\" neste produto.")));
    }
    // O nome sem o tamanho/cor deste, mais o novo.
    let sufixo = format!(" {}", base.variacao);
    let raiz = base.nome.strip_suffix(&sufixo).unwrap_or(&base.nome).to_string();
    let mut novo = base;
    novo.comissao = taxa.to_owned();
    novo.id = String::new();
    novo.codigo = String::new();
    novo.codigo_barras = String::new();
    // Cada tamanho ou cor tem seus próprios identificadores, inclusive os vindos de notas.
    novo.gtins.clear();
    novo.estoque_inicial = String::new();
    novo.nome = format!("{raiz} {nova}").chars().take(120).collect();
    novo.variacao = nova;
    let novo_id = salvar(conn, dispositivo, usuario_id, &novo)?;
    precos::copiar(conn, id, &novo_id)?;
    conn.execute("UPDATE produto SET grade = ?1 WHERE id = ?2", params![grade, novo_id])?;
    Ok(novo_id)
}

/// Ficha em branco para cadastrar uma peça nova.
pub fn ficha_nova(conn: &Connection) -> Resultado<ProdutoFicha> {
    let precos = config::tabelas_preco(conn)?
        .into_iter()
        .map(|t| PrecoFicha {
            tabela: t.numero,
            nome: t.nome,
            lucro: t.lucro_padrao.clone(),
            lucro_sugerido: t.lucro_padrao,
            lucro_sugerido_servico: t.lucro_servico,
            ..Default::default()
        })
        .collect();
    let codigo_previsto = faixas::previsto(conn)?.unwrap_or_default();
    let codigo_aviso = if let Some(m) = faixas::bloqueio(conn)? {
        faixas::texto_do_bloqueio(&m).to_string()
    } else if codigo_previsto.is_empty() {
        "Confira os códigos em Duplicatas no assistente de XML.".to_string()
    } else {
        String::new()
    };
    Ok(ProdutoFicha {
        codigo: String::new(),
        codigo_previsto,
        codigo_aviso,
        unidade: "UN".into(),
        tipo: "produto".into(),
        ativo: true,
        precos,
        acompanha: Some(true),
        estoque: "0".into(),
        ver_custos: true,
        tributacao: Some(fiscal::tributacao(conn, &fiscal::uf_loja(conn)?, "", "", &fiscal::hoje(conn)?)?),
        ..Default::default()
    })
}

/// A peça que vem de uma nota de compra: o custo da nota, com o lucro sugerido de cada tabela. Ninguém digitou preço: ela
/// acompanha as tabelas. Sem lucro sugerido na primeira, ela não tem preço de revenda, e nenhum é inventado: ele é
/// digitado na hora da venda, até a loja decidir.
pub fn custo_da_nota(f: &mut ProdutoFicha, custo: i64) {
    f.custo = numeros::escrever_dinheiro(custo);
    f.preco_aberto = true;
    for p in &mut f.precos {
        let sugestao = numeros::ler_percentual(&p.lucro).ok().flatten();
        if precos::da_nota(custo, sugestao).is_none() {
            p.lucro.clear();
        } else if p.tabela == 1 {
            f.preco_aberto = false;
        }
        p.digitado = Some(String::new());
    }
}

// ---------------------------------------------------------------------------
// Ajudantes.
// ---------------------------------------------------------------------------

/// Calcula o preço pelo percentual, ou o percentual pelo preço, conforme o
/// campo que a pessoa mexeu (`de` = "custo", "lucro" ou "preco").
/// Devolve (lucro, preço) já escritos. Enquanto o número está incompleto,
/// devolve o que já estava.
pub fn calcular_preco(custo: &str, lucro: &str, preco: &str, de: &str) -> (String, String) {
    let c = numeros::ler_dinheiro(custo).ok().flatten().filter(|c| *c > 0);
    let l = numeros::ler_percentual(lucro).ok().flatten();
    let p = numeros::ler_dinheiro(preco).ok().flatten().filter(|p| *p > 0);
    let pelo_preco = || match (c, p) {
        (Some(c), Some(p)) => numeros::lucro_por_preco(c, p).map(numeros::escrever_percentual).unwrap_or_default(),
        _ => lucro.to_string(),
    };
    let pelo_lucro = || match (c, l) {
        (Some(c), Some(l)) => numeros::escrever_dinheiro(numeros::preco_por_lucro(c, l)),
        _ => preco.to_string(),
    };
    match de {
        "preco" => (pelo_preco(), preco.to_string()),
        "lucro" => (lucro.to_string(), pelo_lucro()),
        _ => {
            if l.is_some() {
                (lucro.to_string(), pelo_lucro())
            } else {
                (pelo_preco(), preco.to_string())
            }
        }
    }
}

/// Valores já usados, para sugerir enquanto a pessoa digita.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sugestoes {
    pub marcas: Vec<String>,
    pub categorias: Vec<String>,
    pub montadoras: Vec<String>,
    pub modelos: Vec<String>,
    pub locais: Vec<String>,
    pub unidades: Vec<String>,
    pub origens: Vec<String>,
}

pub fn sugestoes(conn: &Connection) -> Resultado<Sugestoes> {
    let valores = |sql: &str| -> Resultado<Vec<String>> {
        let mut consulta = conn.prepare(sql)?;
        let linhas = consulta.query_map([], |l| l.get(0))?;
        Ok(linhas.collect::<Result<_, _>>()?)
    };
    let unidades = valores(
        "SELECT u.sigla FROM unidade u ORDER BY (SELECT COUNT(*) FROM produto p WHERE p.unidade = u.sigla) DESC, u.sigla",
    )?;
    Ok(Sugestoes {
        marcas: valores(
            "SELECT marca FROM (SELECT marca FROM produto UNION ALL SELECT marca FROM produto_equivalente)
              WHERE marca <> '' GROUP BY marca ORDER BY COUNT(*) DESC, marca LIMIT 300",
        )?,
        categorias: valores(
            "SELECT categoria FROM produto WHERE categoria <> '' GROUP BY categoria ORDER BY COUNT(*) DESC, categoria LIMIT 300",
        )?,
        montadoras: valores(
            "SELECT montadora FROM produto_aplicacao WHERE montadora <> '' GROUP BY montadora ORDER BY COUNT(*) DESC, montadora LIMIT 300",
        )?,
        modelos: valores(
            "SELECT modelo FROM produto_aplicacao WHERE modelo <> '' GROUP BY modelo ORDER BY COUNT(*) DESC, modelo LIMIT 500",
        )?,
        locais: valores("SELECT local FROM produto WHERE local <> '' GROUP BY local ORDER BY local LIMIT 500")?,
        unidades,
        origens: ORIGENS.iter().map(|o| o.to_string()).collect(),
    })
}

fn nome_tabela(tabelas: &[config::TabelaPreco], numero: i64) -> String {
    let nome = tabelas
        .iter()
        .find(|t| t.numero == numero)
        .map(|t| t.nome.clone())
        .unwrap_or_else(|| format!("Tabela {numero}"));
    format!("Preço {nome}")
}

/// Texto de busca da peça (o índice é do `catalogo::codigos`, passo 5.2).
fn texto_busca(d: &Dados) -> (String, String) {
    crate::catalogo::codigos::indice(&crate::catalogo::codigos::TextoDaPeca {
        nome: d.nome.clone(),
        marca: d.marca.clone(),
        codigo: d.codigo.clone(),
        codigo_barras: d.codigo_barras.clone(),
        codigo_original: d.codigo_original.clone(),
        categoria: d.categoria.clone(),
        local: d.local.clone(),
        variacao: d.variacao.clone(),
        observacoes: d.observacoes.clone(),
        gtins: d.gtins.iter().map(|g| g.gtin.clone()).collect(),
        aplicacoes: d
            .aplicacoes
            .iter()
            .map(|a| crate::catalogo::codigos::CarroDoIndice {
                montadora: a.montadora.clone(),
                modelo: a.modelo.clone(),
                motor: a.motor.clone(),
                observacao: a.observacao.clone(),
            })
            .collect(),
        equivalentes: d.equivalentes.iter().map(|q| (q.marca.clone(), q.codigo.clone())).collect(),
    })
}

/// Atualiza `produto.busca` e `produto.codigos` de uma peça após adicionar
/// GTINs ou alterar vínculos externos.
pub fn atualizar_indice_busca(conn: &Connection, produto_id: &str) -> Resultado<()> {
    if !crate::catalogo::codigos::refazer_indice(conn, produto_id)? {
        return Err(Erro::NaoEncontrado("Peça".into()));
    }
    Ok(())
}

/// Registra os GTINs / códigos de barras vindos do XML (`cEAN`, `cEANTrib`,
/// `cBarra`, `cBarraTrib`) para `produto_id`: grava pelo `catalogo::codigos`
/// (dev.3.3, passo 3.3) e depois refaz o índice de busca da peça.
pub fn registrar_gtins_xml(conn: &Connection, produto_id: &str, gtins: &[GtinFicha]) -> Resultado<usize> {
    if gtins.is_empty() {
        return Ok(0);
    }
    let gravados = crate::catalogo::codigos::registrar_gtins_xml(conn, produto_id, gtins)?;
    atualizar_indice_busca(conn, produto_id)?;
    Ok(gravados)
}

/// N07: o nome de outra peça (que não ?2) com o código de barras ?1, no código
/// de barras principal ou num GTIN. Cada metade pelo seu índice: o de
/// `produto.codigo_barras` é parcial e só vale com `codigo_barras <> ''`.
/// T087 (revisão de 10/12): o código não-GTIN de outra peça que só difere deste em maiúsculas, acentos, espaços ou
/// sinais ("AB-123" e "ab123"). O leitor compara pela forma compacta (`texto::compactar`) e acharia as duas peças.
/// Os candidatos vêm do índice `produto.codigos` (formas compactas do código de barras e dos GTINs); a conferência
/// é feita aqui, só no código de barras e nos GTINs de cada candidata.
pub(crate) fn barras_parecido_de_outra_peca(conn: &Connection, codigo: &str, id: &str) -> Resultado<Option<String>> {
    let compacto = texto::compactar(codigo);
    if compacto.is_empty() {
        return Ok(None);
    }
    let candidatas: Vec<(String, String, String)> = conn
        .prepare_cached(
            "SELECT id, nome, codigo_barras FROM produto WHERE id <> ?2 AND instr(codigos, ' ' || ?1 || ' ') > 0",
        )?
        .query_map(params![compacto, id], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (outra, nome, barras) in candidatas {
        if texto::compactar(&barras) == compacto {
            return Ok(Some(nome));
        }
        let gtins: Vec<String> = conn
            .prepare_cached("SELECT gtin FROM produto_gtin WHERE produto_id = ?1")?
            .query_map([&outra], |l| l.get(0))?
            .collect::<Result<_, _>>()?;
        if gtins.iter().any(|g| texto::compactar(g) == compacto) {
            return Ok(Some(nome));
        }
    }
    Ok(None)
}

pub(crate) const SQL_BARRAS_DE_OUTRA_PECA: &str =
    "WITH formas AS (SELECT value FROM json_each(rustinho_formas_gtin(?1)))
     SELECT nome FROM produto WHERE id <> ?2 AND codigo_barras IN formas AND codigo_barras <> ''
     UNION ALL SELECT p.nome FROM produto_gtin g JOIN produto p ON p.id = g.produto_id
      WHERE g.produto_id <> ?2 AND g.gtin IN formas AND (g.gtin=?1 OR g.origem NOT IN ('cBarra','cBarraTrib'))
     LIMIT 1";

/// R13 (DP-42): o que diverge entre a peça juntada (D) e a que fica (K), para a pergunta do juntar. `fiscal` diz se
/// alguma divergência é fiscal (a tela pede confirmação explícita).
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Divergencias {
    pub itens: Vec<String>,
    pub fiscal: bool,
}

/// R13: confere se D pode ser juntada em K e devolve a raiz de K (onde D vai ficar) e as divergências. Recusa: D igual
/// a K, D já juntada, peça que não existe, tipo, unidade diferentes, ou K desativada.
pub fn conferir_juncao(conn: &Connection, d: &str, k: &str) -> Resultado<(String, Divergencias)> {
    if conn.query_row("SELECT 1 FROM produto_juncao WHERE produto_id = ?1", [d], |_| Ok(())).optional()?.is_some() {
        return Err(Erro::validacao("Esta peça já foi juntada com outra."));
    }
    let k = estoque::raiz(conn, k)?;
    if d == k {
        return Err(Erro::validacao("Escolha duas peças diferentes."));
    }
    type Linha = (
        String,
        String,
        String,
        i64,
        String,
        String,
        i64,
        String,
        i64,
        i64,
        Option<i64>,
        Option<i64>,
        String,
        i64,
        bool,
        String,
    );
    let ler = |id: &str| -> Resultado<Linha> {
        conn.query_row(
            "SELECT nome, unidade, COALESCE(tipo, 'peca'), custo, ncm, cest, origem, COALESCE(csosn, ''),
                    COALESCE(monofasico, 0), estoque_minimo, desconto_maximo, comissao, local, ativo,
                    EXISTS (SELECT 1 FROM produto_preco WHERE produto_id = produto.id), ''
               FROM produto WHERE id = ?1",
            [id],
            |l| {
                Ok((
                    l.get(0)?,
                    l.get(1)?,
                    l.get(2)?,
                    l.get(3)?,
                    l.get(4)?,
                    l.get(5)?,
                    l.get(6)?,
                    l.get(7)?,
                    l.get(8)?,
                    l.get(9)?,
                    l.get(10)?,
                    l.get(11)?,
                    l.get(12)?,
                    l.get(13)?,
                    l.get(14)?,
                    l.get(15)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Peça".into()))
    };
    let a = ler(d)?;
    let b = ler(&k)?;
    if a.2 != b.2 {
        return Err(Erro::validacao("Só dá para juntar peça com peça (um serviço não tem estoque)."));
    }
    if a.1 != b.1 {
        return Err(Erro::validacao(format!(
            "As duas peças precisam da mesma unidade ({} e {}): a quantidade de uma está na unidade dela.",
            a.1, b.1
        )));
    }
    if b.13 == 0 {
        return Err(Erro::validacao("A peça que fica está desativada. Reative-a antes de juntar."));
    }
    let mut dv = Divergencias::default();
    let mut diverge = |rotulo: &str, x: String, y: String, fiscal: bool| {
        if x != y {
            dv.itens.push(format!("{rotulo}: {x} (fica {y})"));
            dv.fiscal |= fiscal;
        }
    };
    let din = |v: i64| numeros::escrever_dinheiro(v);
    let opt = |v: Option<i64>| v.map(|x| x.to_string()).unwrap_or_else(|| "—".into());
    diverge("Custo", din(a.3), din(b.3), false);
    diverge("NCM", a.4.clone(), b.4.clone(), true);
    diverge("CEST", a.5.clone(), b.5.clone(), true);
    diverge("Origem", a.6.to_string(), b.6.to_string(), true);
    diverge("CSOSN", a.7.clone(), b.7.clone(), true);
    diverge("Monofásico", (a.8 != 0).to_string(), (b.8 != 0).to_string(), true);
    diverge("Estoque mínimo", numeros::escrever_quantidade(a.9), numeros::escrever_quantidade(b.9), false);
    diverge("Desconto máximo", opt(a.10), opt(b.10), false);
    diverge("Comissão", opt(a.11), opt(b.11), false);
    diverge("Local", a.12.clone(), b.12.clone(), false);
    let precos = |id: &str| -> Resultado<String> {
        Ok(conn.query_row(
            "SELECT COALESCE(group_concat(tabela || ':' || COALESCE(preco, ''), ' '), '') FROM
               (SELECT tabela, preco FROM produto_preco WHERE produto_id = ?1 AND preco IS NOT NULL ORDER BY tabela)",
            [id],
            |l| l.get(0),
        )?)
    };
    if precos(d)? != precos(&k)? {
        dv.itens.push("Preços de venda diferentes (ficam os da peça que fica)".into());
    }
    Ok((k, dv))
}

/// R13: a parte do cadastro de juntar D em K (K já é a raiz, conferida por `conferir_juncao`): grava a junção (sem
/// reescrever nenhuma outra: a cadeia não é achatada, a raiz a segue), passa as aplicações e os equivalentes de D que
/// K ainda não tem (pela chave natural) e desativa D. Idempotente para o mesmo par.
///
/// M-2 da R7: as linhas que viajam ficam iguais em qualquer caixa que junte o mesmo par (sem data nem autor: quem e
/// quando estão no histórico), para dois gerentes sem rede não criarem conflito falso.
pub fn juntar_cadastro(conn: &Connection, d: &str, k: &str) -> Resultado<()> {
    if d == k {
        return Err(Erro::validacao("Uma peça não se junta nela mesma."));
    }
    conn.execute(
        "INSERT INTO produto_juncao (produto_id, para_id, em, por, motivo) VALUES (?1, ?2, '', NULL, 'Peça cadastrada em dobro')
         ON CONFLICT (produto_id) DO NOTHING",
        params![d, k],
    )?;
    conn.execute(
        "DELETE FROM produto_aplicacao WHERE produto_id = ?1 AND EXISTS (SELECT 1 FROM produto_aplicacao x
           WHERE x.produto_id = ?2 AND x.montadora = produto_aplicacao.montadora AND x.modelo = produto_aplicacao.modelo
             AND x.motor = produto_aplicacao.motor AND x.ano_inicio IS produto_aplicacao.ano_inicio
             AND x.ano_fim IS produto_aplicacao.ano_fim)",
        params![d, k],
    )?;
    conn.execute("UPDATE produto_aplicacao SET produto_id = ?2 WHERE produto_id = ?1", params![d, k])?;
    conn.execute(
        "DELETE FROM produto_equivalente WHERE produto_id = ?1 AND EXISTS (SELECT 1 FROM produto_equivalente x
           WHERE x.produto_id = ?2 AND x.marca = produto_equivalente.marca
             AND x.codigo_compacto = produto_equivalente.codigo_compacto)",
        params![d, k],
    )?;
    conn.execute("UPDATE produto_equivalente SET produto_id = ?2 WHERE produto_id = ?1", params![d, k])?;
    conn.execute("UPDATE produto SET ativo = 0 WHERE id = ?1 AND ativo = 1", params![d])?;
    Ok(())
}

/// R13 (definição final 4): o gerente escolhe em qual peça D fica (a junção estava em disputa). `para` precisa ser
/// uma das peças oferecidas (quem chama confere) e não pode levar de volta a D. Devolve se mudou.
///
/// R8-N9: a linha fica igual em qualquer caixa que escolha a mesma peça (sem data nem autor, como em
/// `juntar_cadastro`: quem e quando estão no histórico), para dois gerentes sem rede não recriarem a disputa.
pub fn escolher_juncao(conn: &Connection, d: &str, para: &str) -> Resultado<bool> {
    if estoque::raiz(conn, para)? == d {
        return Err(Erro::validacao("Essa escolha faria a peça voltar para ela mesma. Escolha a outra."));
    }
    let n = conn.execute(
        "UPDATE produto_juncao SET para_id = ?2, em = '', por = NULL WHERE produto_id = ?1 AND (para_id <> ?2 OR em <> '' OR por IS NOT NULL)",
        params![d, para],
    )?;
    Ok(n > 0)
}

/// R13: tira uma peça de um círculo de junções (duas peças juntadas uma na outra em caixas sem rede): ela deixa de
/// ser juntada e volta a ficar ativa; as outras do círculo passam a ter esta como raiz (o "Completar a junção" passa
/// o que sobrou nelas).
pub fn tirar_do_circulo(conn: &Connection, dispositivo: &str, usuario_id: &str, d: &str) -> Resultado<()> {
    let mut atual = d.to_string();
    let mut circulo = false;
    for _ in 0..64 {
        let para: Option<String> = conn
            .query_row("SELECT para_id FROM produto_juncao WHERE produto_id = ?1", [&atual], |l| l.get(0))
            .optional()?;
        match para {
            None => break,
            Some(p) if p == d => {
                circulo = true;
                break;
            }
            Some(p) => atual = p,
        }
    }
    if !circulo {
        return Err(Erro::validacao("Esta peça não está num círculo de junções."));
    }
    conn.execute("DELETE FROM produto_juncao WHERE produto_id = ?1", [d])?;
    conn.execute(
        "UPDATE produto SET ativo = 1, atualizado_em = ?2, atualizado_por = ?3, dispositivo = ?4 WHERE id = ?1",
        params![d, tempo::agora(), usuario_id, dispositivo],
    )?;
    Ok(())
}

/// Frases com o que mudou, para o histórico.
fn diferencas(tabelas: &[config::TabelaPreco], a: &Dados, b: &Dados) -> Vec<String> {
    fn ou_traco(s: &str) -> String {
        if s.is_empty() {
            "—".into()
        } else {
            s.to_string()
        }
    }
    let mut v = Vec::new();
    let mut campo = |rotulo: &str, antes: String, depois: String| {
        if antes != depois {
            v.push(format!("{rotulo}: {} → {}", ou_traco(&antes), ou_traco(&depois)));
        }
    };
    let dinheiro = |x: i64| if x > 0 { numeros::escrever_dinheiro(x) } else { String::new() };
    let quantidade = |x: i64| if x > 0 { numeros::escrever_quantidade(x) } else { String::new() };
    let pct = |x: Option<i64>| x.map(numeros::escrever_percentual).unwrap_or_default();

    campo("Código", a.codigo.clone(), b.codigo.clone());
    campo("Nome", a.nome.clone(), b.nome.clone());
    campo("Marca", a.marca.clone(), b.marca.clone());
    campo("Unidade", a.unidade.clone(), b.unidade.clone());
    campo("Código de barras", a.codigo_barras.clone(), b.codigo_barras.clone());
    campo("Código original", a.codigo_original.clone(), b.codigo_original.clone());
    campo("Categoria", a.categoria.clone(), b.categoria.clone());
    campo("Custo", dinheiro(a.custo), dinheiro(b.custo));
    for t in tabelas {
        let preco = |d: &Dados| {
            let p = d.precos.iter().find(|p| p.tabela == t.numero).and_then(|p| p.preco);
            p.map(numeros::escrever_dinheiro).unwrap_or_default()
        };
        campo(&nome_tabela(tabelas, t.numero), preco(a), preco(b));
        // O lucro só entra quando o preço e o custo não contam a mudança (o mesmo preço por outro percentual).
        let lucro = |d: &Dados| d.precos.iter().find(|p| p.tabela == t.numero).and_then(|p| p.lucro);
        if a.custo == b.custo && preco(a) == preco(b) && lucro(a) != lucro(b) {
            let escrito = |v: Option<i64>| v.map(|v| format!("{}%", numeros::escrever_percentual(v)));
            campo(
                &format!("Lucro {}", t.nome),
                escrito(lucro(a)).unwrap_or_default(),
                escrito(lucro(b)).unwrap_or_default(),
            );
        }
    }
    let acompanha = |d: &Dados| if precos::protegida(&d.precos) { "não".to_string() } else { "sim".to_string() };
    campo("Acompanhar tabela principal", acompanha(a), acompanha(b));
    campo("Estoque mínimo", quantidade(a.estoque_minimo), quantidade(b.estoque_minimo));
    campo("Local", a.local.clone(), b.local.clone());
    campo("NCM", a.ncm.clone(), b.ncm.clone());
    campo("CEST", a.cest.clone(), b.cest.clone());
    campo("Origem", a.origem.to_string(), b.origem.to_string());
    campo("Código ANP", a.anp_codigo.clone(), b.anp_codigo.clone());
    campo("Descrição ANP", a.anp_descricao.clone(), b.anp_descricao.clone());
    let cs = |c: &str| if c.is_empty() { "automático".to_string() } else { c.to_string() };
    campo("CSOSN", cs(&a.csosn), cs(&b.csosn));
    let mono = |m: bool| if m { "sim".to_string() } else { "não".to_string() };
    campo("Monofásica (PIS/Cofins)", mono(a.monofasico), mono(b.monofasico));
    campo("Peso (kg)", quantidade(a.peso_gramas), quantidade(b.peso_gramas));
    campo("Desconto máximo (%)", pct(a.desconto_maximo), pct(b.desconto_maximo));
    campo("Comissão (%)", pct(a.comissao), pct(b.comissao));
    let tipo = |t: &str| if t == "servico" { "serviço".to_string() } else { "produto".to_string() };
    campo("Tipo", tipo(&a.tipo), tipo(&b.tipo));
    let oferta = |d: &Dados| match d.oferta_preco {
        Some(p) if d.oferta_ate.is_empty() => numeros::escrever_dinheiro(p),
        Some(p) => format!("{} até {}", numeros::escrever_dinheiro(p), fiscal::data_br(&d.oferta_ate)),
        None => String::new(),
    };
    campo("Oferta", oferta(a), oferta(b));
    campo("Preço na hora da venda", mono(a.preco_aberto), mono(b.preco_aberto));
    campo("Tamanho ou cor", a.variacao.clone(), b.variacao.clone());
    if a.observacoes != b.observacoes {
        v.push("Observações alteradas".into());
    }
    if a.aplicacoes != b.aplicacoes {
        if a.aplicacoes.len() != b.aplicacoes.len() {
            v.push(format!("Aplicações: {} → {} carros", a.aplicacoes.len(), b.aplicacoes.len()));
        } else {
            v.push("Aplicações alteradas".into());
        }
    }
    if a.equivalentes != b.equivalentes {
        if a.equivalentes.len() != b.equivalentes.len() {
            v.push(format!("Equivalências: {} → {}", a.equivalentes.len(), b.equivalentes.len()));
        } else {
            v.push("Equivalências alteradas".into());
        }
    }
    if a.ativo != b.ativo {
        v.push(if b.ativo { "Peça reativada".into() } else { "Peça desativada".into() });
    }
    v.extend(a.fiscal.diferencas(&b.fiscal));
    // Se só o percentual mudou por causa do custo, o preço já aparece acima.
    v
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

pub(crate) fn definir_comissao(
    conn: &Connection,
    id: &str,
    pct: Option<i64>,
    usuario: &str,
    dispositivo: &str,
) -> Resultado<()> {
    exigir_nao_apagada(conn, id)?;
    conn.execute(
        "UPDATE produto SET comissao=?2, atualizado_em=?3, atualizado_por=?4, dispositivo=?5 WHERE id=?1",
        params![id, pct, crate::tempo::agora(), usuario, dispositivo],
    )?;
    Ok(())
}

/// Os comandos do cadastro de peças (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::despacho::{ler, marcar_feita, Classe, Comando, Id, Pedido};
    use crate::erro::{Erro, Resultado};
    use crate::{estoque, fiscal, precos, produtos};

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "produto_novo", classe: Classe::Leitura, funcao: produto_novo },
        Comando { nome: "produto_abrir", classe: Classe::Leitura, funcao: produto_abrir },
        Comando { nome: "produto_salvar", classe: Classe::Caixa, funcao: produto_salvar },
        Comando { nome: "produto_sugestoes", classe: Classe::Leitura, funcao: produto_sugestoes },
        Comando { nome: "produto_variacao_criar", classe: Classe::Caixa, funcao: produto_variacao_criar },
        Comando { nome: "estoque_ajustar", classe: Classe::Gerente("ajustar_estoque"), funcao: estoque_ajustar },
        Comando { nome: "produto_apagar", classe: Classe::Gerente("apagar_peca"), funcao: produto_apagar },
        Comando { nome: "unidade_apagar", classe: Classe::Gerente("apagar_unidade"), funcao: unidade_apagar },
    ];

    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct ApagarUnidadeEntrada {
        sigla: String,
        substituta: String,
    }

    /// 016 T074 (pedido do proprietário de 09/12/2026; D-T074 e D-T074b): apaga a unidade de medida, sempre com a
    /// senha do gerente. Em uso, as peças passam para a `substituta`, na mesma transação, com o registro.
    fn unidade_apagar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: ApagarUnidadeEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        let (sigla, substituta, pecas) = produtos::apagar_unidade(&tx, p.disp, p.usuario_id, &d.sigla, &d.substituta)?;
        let mut detalhes = vec![format!("Unidade {sigla} apagada")];
        if pecas > 0 {
            // Revisão 35, achado 5: "a unidade KG" (o artigo fixo dava "a KG"), e o singular ("1 peça passou").
            detalhes.push(if pecas == 1 {
                format!("1 peça passou para a unidade {substituta}")
            } else {
                format!("{pecas} peças passaram para a unidade {substituta}")
            });
        }
        crate::auditoria::registrar(&tx, p.disp, Some(p.usuario_id), "unidade.apagar", "unidade", &sigla, &detalhes)?;
        let resposta = json!({ "lista": crate::unidades::listar(&tx)?, "pecas": pecas, "substituta": substituta });
        tx.commit()?;
        Ok(resposta)
    }

    /// 016 T075 (pedido do proprietário de 09/12/2026, decisão "Some de tudo"): apaga a peça, sempre com a senha do
    /// gerente, numa só gravação com o registro. `deVez`: a peça nunca usada saiu do banco; senão, ficou com a marca.
    fn produto_apagar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Exclusao {
            id: String,
            estoque_conferido: Option<String>,
            unidade_conferida: Option<String>,
        }
        let d: Exclusao = ler(dados)?;
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if d.estoque_conferido.is_some() || d.unidade_conferida.is_some() {
            let saldo = crate::numeros::escrever_quantidade(estoque::saldo(&tx, &d.id)?);
            let unidade = produtos::carregar(&tx, &d.id)?.unidade;
            if d.estoque_conferido.as_ref() != Some(&saldo) || d.unidade_conferida.as_ref() != Some(&unidade) {
                return Err(Erro::campo(
                    "estoqueConferido",
                    "O estoque ou a unidade mudou. Confira a peça antes de apagar.",
                ));
            }
        }
        let (nome, de_vez) = produtos::apagar(&tx, p.disp, p.usuario_id, &d.id)?;
        let detalhes = [
            format!("Peça \"{nome}\" apagada"),
            if de_vez {
                "Nunca foi usada: saiu de vez".to_string()
            } else {
                "Tem história: some das listas e das buscas, e a história continua com o nome dela".to_string()
            },
        ];
        crate::auditoria::registrar(&tx, p.disp, Some(p.usuario_id), "produto.apagar", "produto", &d.id, &detalhes)?;
        let resposta = json!({ "nome": nome, "deVez": de_vez });
        tx.commit()?;
        Ok(resposta)
    }

    fn produto_novo(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        let f = produtos::ficha_nova(p.conn)?;
        peca_para_tela(p, f)
    }

    fn produto_abrir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let contagem = dados["contagem"].as_bool() == Some(true);
        let movimentos = dados["movimentos"].as_bool() == Some(true);
        let d: Id = ler(dados)?;
        let f = produtos::ficha(p.conn, &d.id)?;
        let mut resposta = peca_para_tela(p, f)?;
        if contagem {
            resposta["recontagem"] = json!(estoque::precisa_recontar(p.conn, &d.id)?);
        }
        if movimentos {
            resposta["movimentos"] = json!(estoque::movimentos_da_ficha(p.conn, &d.id)?);
        }
        Ok(resposta)
    }

    // O nome só serve para resolver as linhas novas. Os demais caminhos já conhecem o id.
    #[derive(Deserialize)]
    struct CodigoNaTela {
        #[serde(default)]
        fornecedor: String,
        #[serde(default)]
        retirar: bool,
        #[serde(default)]
        versao: String,
        #[serde(flatten)]
        linha: crate::catalogo::codigos::LinhaCodigoFornecedor,
    }

    fn produto_salvar(p: &mut Pedido, mut dados: Value) -> Resultado<Value> {
        let custos_na_tela = dados["custosNaTela"].as_bool();
        let codigos: Vec<CodigoNaTela> = match dados.as_object_mut().and_then(|d| d.remove("codigosFornecedor")) {
            Some(v) => ler(v)?,
            None => Vec::new(),
        };
        let mut ficha: produtos::ProdutoFicha = ler(dados)?;
        // D-09: quem não vê custo e lucro não mexe neles (o custo
        // gravado fica; o % segue o preço).
        let ve = p.pode_sem_senha("custos_ficha")?;
        if custos_na_tela.is_some_and(|anterior| anterior != ve) {
            return Err(Erro::validacao("A permissão da ficha mudou. Confira os preços antes de salvar."));
        }
        if !ve {
            produtos::tirar_custos_da_entrada(p.conn, &mut ficha)?;
        }
        // Mudar o preço de venda (com custo ou sem) ou o % de lucro
        // de uma peça cadastrada: só com o gerente, para esta
        // gravação com estes dados (D-09).
        let muda_preco = produtos::muda_preco(p.conn, &ficha)?;
        if muda_preco {
            p.exigir("precos")?;
        }
        // R4 e R24 (decisões do proprietário de 25/11/2026): o desconto
        // máximo, a comissão e o CSOSN da peça também são do gerente.
        let (muda_desconto, muda_comissao) = produtos::mudancas_de_desconto_e_comissao(p.conn, &ficha)?;
        if muda_desconto {
            p.exigir("desconto_e_comissao")?;
        }
        if muda_comissao {
            p.exigir_senha("comissao_alterar")?;
        }
        if produtos::muda_csosn(p.conn, &ficha)? {
            p.exigir("csosn")?;
        }
        #[cfg(test)]
        super::ANTES_DE_GRAVAR_FICHA.with(|f| {
            if let Some(mudar) = f.take() {
                mudar(p.conn);
            }
        });
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        // A sincronização pode ter retirado o cargo ou trocado a senha entre a
        // conferência inicial e a reserva de escrita. Confira no mesmo banco da gravação.
        p.acesso.conferir_sessao_ativa(&tx)?;
        if (p.gerente && !p.acesso.gerente_atual(&tx)?) || ve != p.acesso.pode_sem_senha(&tx, "custos_ficha")? {
            return Err(Erro::validacao("A permissão da ficha mudou. Confira os preços antes de salvar."));
        }
        if !ve {
            // A tela não conhece o custo. Preserve inclusive o que veio de outro caixa durante a conferência.
            produtos::tirar_custos_da_entrada(&tx, &mut ficha)?;
        }
        if muda_preco {
            p.acesso.exigir(&tx, "precos")?;
        }
        // Os preços gravados podem ter mudado depois da pergunta acima (a troca de dados grava por outra conexão).
        if !muda_preco && produtos::muda_preco(&tx, &ficha)? {
            return Err(Erro::campo(precos::CAMPO_ESTADO, precos::TEXTO_PRECOS_MUDARAM));
        }
        let (desconto, comissao) = produtos::mudancas_de_desconto_e_comissao(&tx, &ficha)?;
        if (desconto && !muda_desconto) || (comissao && !muda_comissao) {
            return Err(Erro::campo(
                "comissao",
                "O desconto ou a comissão mudou em outro caixa. Abra a ficha de novo antes de salvar.",
            ));
        }
        if desconto {
            p.acesso.exigir(&tx, "desconto_e_comissao")?;
        }
        if comissao {
            p.acesso.exigir_senha(&tx, "comissao_alterar")?;
        }
        let mut retiradas = Vec::new();
        for (i, CodigoNaTela { fornecedor, retirar, versao, mut linha }) in codigos.into_iter().enumerate() {
            if retirar {
                retiradas.push((i, versao));
            } else if linha.antes.is_empty()
                && !(fornecedor.trim().is_empty() && linha.codigo.trim().is_empty() && linha.fornecedor_id.is_empty())
            {
                linha.fornecedor_id = crate::pessoas::fornecedor_da_peca(
                    &tx,
                    p.disp,
                    p.usuario_id,
                    &fornecedor,
                    &linha.fornecedor_id,
                    &format!("codigosFornecedor.{i}.nome"),
                )?;
            }
            // Até a linha vazia mantém a posição das seguintes para os avisos.
            ficha.codigos_fornecedor.push(linha);
        }
        let (id, mudou) = super::salvar_com_mudanca(&tx, p.disp, p.usuario_id, &ficha, &retiradas)?;
        if let Some(op) = p.operacao.as_mut() {
            op.sem_mudanca = !mudou;
        }
        let resposta = peca_com_custos(produtos::ficha(&tx, &id)?, ve);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        crate::dados::operacao_inteira::numerar(&tx)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn produto_sugestoes(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        let mut v = json!(produtos::sugestoes(p.conn)?);
        for (campo, servico) in [("descontoPeca", false), ("descontoServico", true)] {
            v[campo] = json!(crate::config::limite_desconto(p.conn, servico)?
                .map(crate::numeros::escrever_percentual)
                .unwrap_or_default());
        }
        let lista =
            |l: &[(&str, &str)]| json!(l.iter().map(|(c, t)| json!({ "valor": c, "texto": t })).collect::<Vec<_>>());
        v["csosns"] = lista(fiscal::CSOSNS);
        v["cstIpi"] = lista(fiscal::CST_IPI);
        v["cstPis"] = lista(fiscal::CST_PIS);
        v["exigibilidades"] = lista(fiscal::EXIGIBILIDADE_ISS);
        v["ufs"] = json!(crate::documento::UFS);
        Ok(v)
    }

    fn produto_variacao_criar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: VariacaoEntrada = ler(dados)?;
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let ve = p.acesso.pode_sem_senha(&tx, "custos_ficha")?;
        let origem = produtos::ficha(&tx, &d.id)?.comissao;
        if !origem.is_empty() && d.comissao.is_none() {
            return Err(crate::erro::Erro::campo("comissao", "Confira a comissão do novo tamanho ou cor."));
        }
        if d.comissao_origem.as_deref().unwrap_or_default() != origem {
            return Err(crate::erro::Erro::campo("comissaoOrigem", "A comissão mudou. Abra a ficha de novo."));
        }
        let taxa = d.comissao.as_deref().unwrap_or_default().trim();
        if !origem.is_empty() || !taxa.is_empty() {
            p.acesso.exigir_senha(&tx, "comissao_alterar")?;
        }
        let id = produtos::criar_variacao_com_taxa(&tx, p.disp, p.usuario_id, &d.id, &d.atual, &d.nova, taxa)?;
        let resposta = peca_com_custos(produtos::ficha(&tx, &id)?, ve);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        crate::dados::operacao_inteira::numerar(&tx)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn estoque_ajustar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: AjusteEstoque = ler(dados)?;
        let tx = p.conn.transaction()?;
        let ve = p.acesso.pode_sem_senha(&tx, "custos_ficha")?;
        produtos::ficha(&tx, &d.produto_id)?; // confere se a peça existe
        produtos::exigir_nao_apagada(&tx, &d.produto_id)?;
        estoque::ajustar(&tx, p.disp, p.usuario_id, &d.produto_id, &d.quantidade, &d.motivo)?;
        let resposta = peca_com_custos(produtos::ficha(&tx, &d.produto_id)?, ve);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    /// A ficha de peças e serviços tem permissão própria, independente dos relatórios.
    fn peca_para_tela(p: &mut Pedido, f: produtos::ProdutoFicha) -> Resultado<Value> {
        let ve = p.pode_sem_senha("custos_ficha")?;
        Ok(peca_com_custos(f, ve))
    }

    /// Nas gravações a permissão é conferida na mesma transação que monta a resposta.
    fn peca_com_custos(mut f: produtos::ProdutoFicha, ve: bool) -> Value {
        f.ver_custos = ve;
        if !f.ver_custos {
            produtos::esconder_custos(&mut f);
        }
        json!(f)
    }

    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct VariacaoEntrada {
        comissao: Option<String>,
        comissao_origem: Option<String>,
        id: String,
        atual: String,
        nova: String,
    }

    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct AjusteEstoque {
        produto_id: String,
        quantidade: String,
        motivo: String,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn calcula_preco_e_lucro() {
        assert_eq!(calcular_preco("58", "100", "", "lucro"), ("100".into(), "116,00".into()));
        assert_eq!(calcular_preco("58,00", "100", "85,00", "preco"), ("46,55".into(), "85,00".into()));
        // mudou o custo: mantém o percentual e recalcula o preço
        assert_eq!(calcular_preco("60", "100", "116,00", "custo"), ("100".into(), "120,00".into()));
        // sem percentual: recalcula o percentual pelo preço
        assert_eq!(calcular_preco("50", "", "85,00", "custo"), ("70".into(), "85,00".into()));
        // número incompleto: não mexe
        assert_eq!(calcular_preco("", "100", "85,00", "lucro"), ("100".into(), "85,00".into()));
        assert_eq!(calcular_preco("58", "abc", "85,00", "lucro"), ("abc".into(), "85,00".into()));
    }
}

#[cfg(test)]
#[path = "../testes_codigo_fornecedor_manual.rs"]
mod testes_codigo_fornecedor_manual;
