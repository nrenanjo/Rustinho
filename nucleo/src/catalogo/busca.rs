//! Busca de peças: um campo só, que acha por código, código de barras,
//! código original, equivalente, nome, marca ou carro e ano.
//!
//! Exemplos: "32206", "7891234567895", "pastilha gol 1.6 2015", "fag rolamento".

use std::collections::HashMap;

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection};
use serde::Serialize;

use crate::erro::Resultado;
use crate::{gtin, numeros, texto};

/// Uma linha da lista de resultados.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProdutoResumo {
    pub id: String,
    pub codigo: String,
    pub nome: String,
    /// Chave A–Z compartilhada pela lista paginada e pelas sugestões do Laya.
    pub nome_normalizado: String,
    pub marca: String,
    pub unidade: String,
    pub codigo_original: String,
    pub local: String,
    /// Preço da tabela Revenda, já escrito ("116,00").
    pub preco: String,
    pub estoque: String,
    pub estoque_valor: i64,
    pub preco_manual: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub bloco: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub grupo: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub entrada: String,
    /// Estoque no mínimo ou abaixo dele (ou zerado).
    pub estoque_baixo: bool,
    pub ativo: bool,
    /// O preço é o da oferta.
    pub oferta: bool,
    /// Serviço (não tem estoque).
    pub servico: bool,
    /// Resumo dos carros: "VW Gol G5 1.6 2009–2013 · Fiat Uno 1.0 · +2".
    pub aplicacoes: String,
    /// Achou pelo código exato (código, barras, original, similar ou do fornecedor).
    pub codigo_exato: bool,
    /// Por qual código achou, para o balão ao lado do nome: "Cód. barras",
    /// "Similar · Cofap", "Fornecedor · Dayco"… Vazio quando achou pelo nome.
    pub achou: String,
    /// O código externo que produziu a correspondência na busca.
    pub codigo_achado: String,
    /// Código do fornecedor (quando há apenas um fornecedor ou quando a busca
    /// casou com o código de um fornecedor específico; vazio quando não há
    /// fornecedor ou quando há mais de um sem correspondência específica).
    pub codigo_fornecedor: String,
    /// Nome curto do fornecedor correspondente (ou "N fornecedores" quando há vários).
    pub fornecedor_nome: String,
    /// Quantos códigos de fornecedor estão vinculados a esta peça.
    pub fornecedores_qtd: i64,
    /// T087: o código de barras guardado não é GTIN (a pílula "Cód.não-GTIN" ao lado do nome).
    pub nao_gtin: bool,
}

/// Uma página determinística da lista de peças controlada pelo núcleo.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginaProdutos {
    pub itens: Vec<ProdutoResumo>,
    pub total: i64,
    pub total_filtrado: i64,
    pub deslocamento: i64,
    pub limite: i64,
    pub tem_mais: bool,
    /// Onde a parte seguinte começa na numeração da lista inteira: o
    /// deslocamento desta parte mais as linhas que vieram (R-2).
    pub lidas: i64,
    /// Na lista sem busca, a chave da última linha desta parte (opaca para a
    /// tela): a parte seguinte vem depois dela, pela ordem do índice, e não
    /// pelo deslocamento (R-2). Vazio na busca com texto e quando não veio nada.
    pub continuar: String,
}

/// Um carro de uma peça, para filtrar por ano e montar o resumo.
struct Carro {
    texto: String,
    resumo: String,
    ano_inicio: Option<i64>,
    ano_fim: Option<i64>,
}

impl Carro {
    fn serve_no_ano(&self, ano: i64) -> bool {
        self.ano_inicio.is_none_or(|i| i <= ano) && self.ano_fim.is_none_or(|f| f >= ano)
    }
}

/// É um ano de carro? (4 números entre 1900 e 2100)
fn como_ano(token: &str) -> Option<i64> {
    if token.len() == 4 && token.chars().all(|c| c.is_ascii_digit()) {
        let ano: i64 = token.parse().ok()?;
        if (1900..=2100).contains(&ano) {
            return Some(ano);
        }
    }
    None
}

/// A lista sem busca (a tela de Peças ao abrir), na ordem de sempre: alteradas
/// por último; no empate, o nome sem acento, o código e o id. B04 e PEND-39
/// (7.5): o desempate é a coluna gravada `nome_normalizado` (o mesmo
/// `normalizar(nome)` de antes), e a lista é lida pelo índice
/// `produto_alteradas_por_ultimo` (0025), parte a parte, sem ordenar o
/// cadastro inteiro nem chamar a função do Rustinho para cada peça.
pub(crate) const SQL_LISTA_ATIVAS: &str = "SELECT p.id, p.atualizado_em, p.nome_normalizado, p.codigo
     FROM produto p WHERE p.ativo = 1
     ORDER BY p.atualizado_em DESC, p.nome_normalizado ASC, p.codigo ASC, p.id ASC LIMIT ?1 OFFSET ?2";
/// A mesma lista com as inativas ("Mostrar inativas"). 016 T075: a peça apagada (`produto_apagado`) não volta nem
/// aqui (a ativa nunca é apagada: apagar desativa).
pub(crate) const SQL_LISTA_TODAS: &str = "SELECT p.id, p.atualizado_em, p.nome_normalizado, p.codigo
     FROM produto p WHERE NOT EXISTS (SELECT 1 FROM produto_apagado a WHERE a.produto_id = p.id)
     ORDER BY p.atualizado_em DESC, p.nome_normalizado ASC, p.codigo ASC, p.id ASC LIMIT ?1 OFFSET ?2";
/// R-2 (revisão cruzada de 13/11): a parte seguinte da lista sem busca, depois
/// da chave da última linha vista (?2 a ?5: alterada em, nome sem acento,
/// código, id; a chave vai à tela como `[id, alterada em, nome sem acento,
/// código]`, as colunas da consulta), na mesma ordem e pelo mesmo índice. Pelo deslocamento, uma
/// peça já mostrada que saísse da lista entre duas partes (desativada em outro
/// caixa, aplicada pela troca) fazia a da fronteira nunca aparecer.
pub(crate) const SQL_LISTA_ATIVAS_DEPOIS: &str = "SELECT p.id, p.atualizado_em, p.nome_normalizado, p.codigo
     FROM produto p WHERE p.ativo = 1 AND p.atualizado_em <= ?2
      AND (p.atualizado_em < ?2 OR (p.nome_normalizado, p.codigo, p.id) > (?3, ?4, ?5))
     ORDER BY p.atualizado_em DESC, p.nome_normalizado ASC, p.codigo ASC, p.id ASC LIMIT ?1";
/// A mesma, com as inativas.
pub(crate) const SQL_LISTA_TODAS_DEPOIS: &str = "SELECT p.id, p.atualizado_em, p.nome_normalizado, p.codigo
     FROM produto p WHERE p.atualizado_em <= ?2
      AND NOT EXISTS (SELECT 1 FROM produto_apagado a WHERE a.produto_id = p.id)
      AND (p.atualizado_em < ?2 OR (p.nome_normalizado, p.codigo, p.id) > (?3, ?4, ?5))
     ORDER BY p.atualizado_em DESC, p.nome_normalizado ASC, p.codigo ASC, p.id ASC LIMIT ?1";

/// R-2: na busca com texto, a parte seguinte repete as últimas linhas da
/// anterior (a tela descarta as que já tem): se até tantas peças já mostradas
/// saírem da lista entre duas partes, nenhuma fica de fora.
pub(crate) const SOBREPOSICAO: usize = 20;

/// Limite apenas da pré-seleção em SQL. A classificação final testa todas
/// as palavras, inclusive em buscas longas coladas de outra tela.
const TERMOS_PRE_SELECAO: usize = 10;

/// Busca peças. Com o texto vazio, mostra as alteradas por último.
///
/// Cada termo tem que casar em algum lugar da peça (nome, marca, códigos,
/// carros, similares, código do fornecedor ou código antigo), em qualquer
/// ordem: "TCF 01" e "01 TCF" acham a mesma peça. Termo de 1 ou 2 letras ou
/// números só casa no começo de uma palavra ou numa fronteira dentro dela
/// (pontuação, ou passagem de letra para número e vice-versa): "rg" acha
/// "RG-08" e "rg08", mas não "cargo" nem "02530BRG". Termo de 3 ou mais
/// também casa no meio da palavra, com prioridade menor. O código inteiro
/// (ou o começo dele) também acha: "TCF" acha a peça do código "TCF-01".
///
/// Ordem: código exato; começo de código ou todos os termos no mesmo código
/// (com 3 ou mais letras/números, ou com número); nome que começa pelo
/// primeiro termo; todos os termos no começo de palavra; casamento no meio de
/// palavra. Dentro de cada grupo, a ativa antes da inativa e por nome.
pub fn buscar(
    conn: &Connection,
    texto_busca: &str,
    incluir_inativas: bool,
    limite: i64,
) -> Resultado<Vec<ProdutoResumo>> {
    // Quem só quer as peças (o leitor, as outras telas) não conta o cadastro.
    Ok(pagina(conn, texto_busca, incluir_inativas, limite, 0, false, None)?.itens)
}

/// As linhas da lista para estas peças, na ordem pedida (sem as que não existem mais).
pub(crate) fn resumos(conn: &Connection, ids: &[String]) -> Resultado<Vec<ProdutoResumo>> {
    let mut carros = carros_das_pecas(conn, &ids.iter().map(String::as_str).collect::<Vec<_>>())?;
    let escolhidas =
        ids.iter().map(|id| (Achada::recente(id.clone()), carros.remove(id).unwrap_or_default())).collect();
    montar(conn, escolhidas, "", &[])
}

/// Busca peças com paginação determinística controlada pelo núcleo, pelo
/// deslocamento (`deslocamento` linhas da lista inteira puladas).
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn buscar_pagina(
    conn: &Connection,
    texto_busca: &str,
    incluir_inativas: bool,
    limite: i64,
    deslocamento: i64,
) -> Resultado<PaginaProdutos> {
    pagina(conn, texto_busca, incluir_inativas, limite, deslocamento, true, None)
}

/// A parte da lista contínua de Peças (N04) que vem depois das que a tela já
/// tem (R-2, revisão cruzada de 13/11): `lidas` e `continuar` são os da parte
/// anterior (0 e "" na primeira).
/// - Sem busca: depois da chave da última linha vista (`continuar`), na ordem
///   do índice. Uma peça já mostrada que sai da lista (ou uma que entra no
///   topo) entre duas partes não faz nenhuma outra faltar nem repetir.
/// - Com texto: pelo deslocamento, repetindo as últimas [`SOBREPOSICAO`]
///   linhas da parte anterior; a tela descarta as que já tem (`vistas`).
pub fn buscar_parte(
    conn: &Connection,
    texto_busca: &str,
    incluir_inativas: bool,
    limite: i64,
    lidas: i64,
    continuar: &str,
) -> Resultado<PaginaProdutos> {
    let lidas = lidas.max(0);
    if texto::normalizar(texto_busca).split(' ').all(str::is_empty) {
        // Uma chave que não dá para ler (de outra versão): pelo deslocamento.
        let depois = serde_json::from_str::<[String; 4]>(continuar).ok();
        return pagina(conn, texto_busca, incluir_inativas, limite, lidas, true, depois);
    }
    let desde = (lidas as usize).saturating_sub(SOBREPOSICAO) as i64;
    pagina(conn, texto_busca, incluir_inativas, limite + (lidas - desde), desde, true, None)
}

/// A busca; `contar`: o total de peças do cadastro (o cabeçalho de Peças), que
/// vem da contagem guardada (`total_guardado`); `depois`: na lista sem busca,
/// a chave da última linha vista (R-2; o deslocamento então só informa).
fn pagina(
    conn: &Connection,
    texto_busca: &str,
    incluir_inativas: bool,
    limite: i64,
    deslocamento: i64,
    contar: bool,
    depois: Option<[String; 4]>,
) -> Resultado<PaginaProdutos> {
    let limite = limite.clamp(1, 1000) as usize;
    let deslocamento = deslocamento.max(0) as usize;
    let total_geral = if contar { total_guardado(conn, incluir_inativas)? } else { 0 };
    let normalizado = texto::normalizar(texto_busca);
    let tokens: Vec<&str> = normalizado.split_whitespace().collect();
    let anos: Vec<(&str, i64)> = tokens.iter().filter_map(|t| como_ano(t).map(|a| (*t, a))).collect();
    let palavras: Vec<&str> = tokens.iter().filter(|t| como_ano(t).is_none()).copied().collect();
    let compacto = texto::compactar(texto_busca);

    if tokens.is_empty() {
        // Uma peça a mais diz se há mais (sem depender da contagem).
        let ler =
            |l: &rusqlite::Row| -> rusqlite::Result<[String; 4]> { Ok([l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?]) };
        let mut linhas: Vec<[String; 4]> = match &depois {
            None => {
                let sql = if incluir_inativas { SQL_LISTA_TODAS } else { SQL_LISTA_ATIVAS };
                let mut c = conn.prepare_cached(sql)?;
                let linhas = c.query_map([limite as i64 + 1, deslocamento as i64], ler)?.collect::<Result<_, _>>()?;
                linhas
            }
            Some([id, em, nome, codigo]) => {
                let sql = if incluir_inativas { SQL_LISTA_TODAS_DEPOIS } else { SQL_LISTA_ATIVAS_DEPOIS };
                let mut c = conn.prepare_cached(sql)?;
                let linhas =
                    c.query_map(params![limite as i64 + 1, em, nome, codigo, id], ler)?.collect::<Result<_, _>>()?;
                linhas
            }
        };
        let tem_mais = linhas.len() > limite;
        linhas.truncate(limite);
        let continuar = linhas.last().map(|l| serde_json::to_string(l).unwrap_or_default()).unwrap_or_default();
        let ids: Vec<String> = linhas.into_iter().map(|[id, ..]| id).collect();
        let mut carros = carros_das_pecas(conn, &ids.iter().map(String::as_str).collect::<Vec<_>>())?;
        let escolhidas = ids
            .into_iter()
            .map(|id| {
                let c = carros.remove(&id).unwrap_or_default();
                (Achada::recente(id), c)
            })
            .collect();
        let itens = montar(conn, escolhidas, &compacto, &[])?;
        return Ok(PaginaProdutos {
            lidas: (deslocamento + itens.len()) as i64,
            itens,
            total: total_geral,
            total_filtrado: total_geral,
            deslocamento: deslocamento as i64,
            limite: limite as i64,
            tem_mais,
            continuar,
        });
    }

    let termos: Vec<Termo> = tokens.iter().map(|t| Termo::novo(t)).collect();
    let mut achadas = achar(conn, &termos, &compacto, incluir_inativas)?;

    if anos.is_empty() {
        let total_filtrado = achadas.len() as i64;
        let ate = deslocamento.saturating_add(limite).min(achadas.len());
        if deslocamento >= achadas.len() {
            return Ok(PaginaProdutos {
                itens: Vec::new(),
                total: total_geral,
                total_filtrado,
                deslocamento: deslocamento as i64,
                limite: limite as i64,
                tem_mais: false,
                lidas: deslocamento as i64,
                continuar: String::new(),
            });
        }
        ordenar_as_primeiras(&mut achadas, ate);
        let fatia: Vec<Achada> = achadas.into_iter().skip(deslocamento).take(limite).collect();
        let mut carros = carros_das_pecas(conn, &fatia.iter().map(|a| a.id.as_str()).collect::<Vec<_>>())?;
        let escolhidas: Vec<(Achada, Vec<Carro>)> = fatia
            .into_iter()
            .map(|a| {
                let c = carros.remove(&a.id).unwrap_or_default();
                (a, c)
            })
            .collect();
        let itens = montar(conn, escolhidas, &compacto, &termos)?;
        let tem_mais = (deslocamento + itens.len()) < (total_filtrado as usize);
        return Ok(PaginaProdutos {
            lidas: (deslocamento + itens.len()) as i64,
            itens,
            total: total_geral,
            total_filtrado,
            deslocamento: deslocamento as i64,
            limite: limite as i64,
            tem_mais,
            continuar: String::new(),
        });
    }

    achadas.sort_unstable_by(Achada::ordem);
    let mut escolhidas = Vec::new();
    let mut correspondentes = 0usize;
    let mut fila = achadas.into_iter();
    loop {
        let bloco: Vec<Achada> = fila.by_ref().take(limite.max(100)).collect();
        if bloco.is_empty() {
            break;
        }
        let mut carros = carros_das_pecas(conn, &bloco.iter().map(|a| a.id.as_str()).collect::<Vec<_>>())?;
        for a in bloco {
            let carros = carros.remove(&a.id).unwrap_or_default();
            // Nos níveis 0 e 1 a consulta inteira casou com um código da peça,
            // do fornecedor ou antigo. Quatro dígitos podem ser parte dele.
            if a.nivel > 1 && !anos.iter().all(|(token, ano)| serve_no_ano(&a.busca, &carros, &palavras, token, *ano)) {
                continue;
            }
            if correspondentes >= deslocamento && escolhidas.len() < limite {
                escolhidas.push((a, carros));
            }
            correspondentes += 1;
        }
    }
    let itens = montar(conn, escolhidas, &compacto, &termos)?;
    let total_filtrado = correspondentes as i64;
    let tem_mais = (deslocamento + itens.len()) < correspondentes;
    Ok(PaginaProdutos {
        lidas: (deslocamento + itens.len()) as i64,
        itens,
        total: total_geral,
        total_filtrado,
        deslocamento: deslocamento as i64,
        limite: limite as i64,
        tem_mais,
        continuar: String::new(),
    })
}

fn achar(conn: &Connection, termos: &[Termo], compacto: &str, incluir_inativas: bool) -> Resultado<Vec<Achada>> {
    let de_fora = codigos_de_fora(conn, termos, compacto)?;
    let sem_codigos_de_fora: Vec<String> = Vec::new();
    let mut texto_da_peca = TextoDaPeca::default();
    let mut achadas: Vec<Achada> = Vec::new();
    for linha in candidatas(conn, termos, &de_fora, incluir_inativas)? {
        let codigos = de_fora.por_peca.get(&linha.id).unwrap_or(&sem_codigos_de_fora);
        if let Some(a) = classificar(linha, termos, compacto, codigos, &mut texto_da_peca) {
            achadas.push(a);
        }
    }
    Ok(achadas)
}

/// Um termo da busca (já normalizado: minúsculas, sem acento).
///
/// Pontuação entre uma letra e um número não conta ("rg-08" = "rg08"), mas
/// entre duas letras ou dois números ela separa ("1.6" não é "16"; "3/4"
/// não é "34"), como sempre foi.
struct Termo {
    /// Só letras e números ("rg-08" → "rg08").
    compacto: String,
    /// Posições (bytes de `compacto`) onde havia pontuação entre duas letras
    /// ou dois números ("1.6" → [1]; "fras-le" → [4]).
    cortes: Vec<usize>,
    /// Filtro grosso do SQLite: os pedaços de letras e de números, em ordem
    /// ("rg-08" → "%rg%08%", "1.6" → "%1%6%"). Um pedaço nunca tem espaço nem
    /// pontuação dentro, no texto de busca, quando o termo casa.
    padrao: String,
    /// O termo é um ano de carro (filtro fino depois).
    ano: Option<i64>,
    /// Até 2 letras/números: só casa no começo da palavra ou numa fronteira.
    curto: bool,
    /// Pode atravessar o espaço entre palavras ("8pk1515" acha "8PK 1515"):
    /// 4 ou mais letras/números, com algum número.
    junta: bool,
}

impl Termo {
    fn novo(token: &str) -> Termo {
        let mut compacto = String::with_capacity(token.len());
        let mut cortes = Vec::new();
        let mut padrao = String::from("%");
        let mut anterior_numero: Option<bool> = None;
        let mut depois_de_sinal = false;
        for c in token.chars() {
            if !c.is_alphanumeric() {
                depois_de_sinal = true;
                continue;
            }
            let numero = c.is_numeric();
            match anterior_numero {
                Some(a) if a != numero => padrao.push('%'),
                Some(_) if depois_de_sinal => {
                    cortes.push(compacto.len());
                    padrao.push('%');
                }
                _ => {}
            }
            compacto.push(c);
            padrao.push(c);
            anterior_numero = Some(numero);
            depois_de_sinal = false;
        }
        padrao.push('%');
        let tamanho = compacto.chars().count();
        let junta = tamanho >= 4 && compacto.chars().any(char::is_numeric);
        Termo { ano: como_ano(token), curto: tamanho < 3, junta, compacto, cortes, padrao }
    }

    /// Está num código (compacto, sem pontuação) no começo dele ou numa
    /// passagem de letra para número (ou o contrário)? "01" e "tcf" em "tcf01".
    fn no_codigo(&self, codigo: &str) -> bool {
        self.cortes.is_empty() && no_codigo(codigo, &self.compacto)
    }
}

/// Onde um termo casou.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Lugar {
    /// No começo de uma palavra ou numa fronteira dentro dela.
    Comeco,
    /// No meio de uma palavra (termo de 3 ou mais).
    Meio,
}

/// Como um termo casou numa peça.
#[derive(Default)]
struct Casamento {
    /// O melhor lugar no texto de busca da peça (nome, marca, códigos, carros...).
    no_texto: Option<Lugar>,
    /// O melhor lugar nos códigos de fornecedor e antigos.
    nos_de_fora: Option<Lugar>,
    /// O texto da peça (o nome) começa com o termo.
    no_comeco: bool,
}

impl Casamento {
    fn lugar(&self) -> Option<Lugar> {
        match (self.no_texto, self.nos_de_fora) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}

/// O texto de uma peça preparado para casar os termos: só letras e números,
/// com as palavras coladas (para "8pk1515" achar "8PK 1515"), e onde cada
/// palavra ou pedaço de palavra começa (posições em bytes de `letras`, em
/// ordem; listas curtas, para não marcar byte a byte em milhares de peças).
#[derive(Default)]
struct TextoDaPeca {
    letras: String,
    /// Onde começa cada palavra (separada por espaço). Cada código de
    /// fornecedor ou antigo conta como uma palavra.
    palavras: Vec<u32>,
    /// Onde começa cada pedaço separado por espaço ou pontuação. Também é
    /// começo a passagem de letra para número e vice-versa (`comeco`).
    pedacos: Vec<u32>,
    /// Onde havia espaço ou pontuação entre duas letras ou dois números
    /// ("1.6", "3/4", "11 14"). O termo só passa por um corte se tiver o
    /// mesmo corte.
    cortes: Vec<u32>,
    /// `letras[..fim_do_texto]` vem do texto de busca; o resto, dos códigos
    /// de fornecedor e antigos (cada um isolado, sem colar com o vizinho).
    fim_do_texto: usize,
}

impl TextoDaPeca {
    /// Prepara o texto de uma peça (reaproveita a memória da anterior).
    fn preencher(&mut self, busca: &str, de_fora: &[String]) {
        self.letras.clear();
        self.palavras.clear();
        self.pedacos.clear();
        self.cortes.clear();
        let mut ultimo_numero = None;
        for palavra in busca.split(' ') {
            self.juntar(palavra, &mut ultimo_numero);
        }
        self.fim_do_texto = self.letras.len();
        for codigo in de_fora {
            // O espaço nunca está num termo: nada casa atravessando de um código para outro.
            self.letras.push(' ');
            self.juntar(codigo, &mut None);
        }
    }

    /// Acrescenta as letras e números de uma palavra. `ultimo_numero`: o
    /// último caractere acrescentado era número?
    fn juntar(&mut self, palavra: &str, ultimo_numero: &mut Option<bool>) {
        let mut separado = true; // começo da palavra ou depois de pontuação
        let mut primeiro = true;
        for c in palavra.chars() {
            if !c.is_alphanumeric() {
                separado = true;
                continue;
            }
            let numero = c.is_numeric();
            let i = self.letras.len() as u32;
            if primeiro {
                self.palavras.push(i);
                primeiro = false;
            }
            if separado {
                self.pedacos.push(i);
                if *ultimo_numero == Some(numero) {
                    self.cortes.push(i);
                }
            }
            self.letras.push(c);
            *ultimo_numero = Some(numero);
            separado = false;
        }
    }

    /// Começa ali uma palavra ou um pedaço dela?
    fn comeco(&self, i: usize) -> bool {
        if self.pedacos.binary_search(&(i as u32)).is_ok() {
            return true;
        }
        match (self.letras[..i].chars().next_back(), self.letras[i..].chars().next()) {
            (Some(antes), Some(c)) => antes != ' ' && antes.is_numeric() != c.is_numeric(),
            _ => true,
        }
    }

    fn casar(&self, termo: &Termo) -> Casamento {
        let mut r = Casamento::default();
        for i in posicoes(&self.letras, &termo.compacto) {
            let fim = i + termo.compacto.len();
            // Os cortes do texto dentro do trecho têm que ser os do termo.
            let de = self.cortes.partition_point(|&c| c as usize <= i);
            let ate = self.cortes.partition_point(|&c| (c as usize) < fim);
            let no_trecho = &self.cortes[de..ate];
            if no_trecho.len() != termo.cortes.len()
                || !no_trecho.iter().zip(&termo.cortes).all(|(&c, &o)| c as usize - i == o)
            {
                continue;
            }
            let primeira_palavra = self.palavras.partition_point(|&p| p as usize <= i);
            let atravessa = self.palavras.get(primeira_palavra).is_some_and(|&p| (p as usize) < fim);
            let comeco = self.comeco(i);
            let lugar = if atravessa {
                // Atravessa o espaço entre palavras: só o modelo escrito junto.
                (termo.junta && comeco).then_some(Lugar::Comeco)
            } else if comeco {
                Some(Lugar::Comeco)
            } else if !termo.curto {
                Some(Lugar::Meio)
            } else {
                None
            };
            let Some(lugar) = lugar else { continue };
            let alvo = if i < self.fim_do_texto { &mut r.no_texto } else { &mut r.nos_de_fora };
            *alvo = Some(alvo.map_or(lugar, |a| a.min(lugar)));
            r.no_comeco |= i == 0 && lugar == Lugar::Comeco && i < self.fim_do_texto;
        }
        r
    }
}

/// Todas as posições (em bytes) onde `termo` aparece em `texto`, inclusive
/// as que se sobrepõem.
fn posicoes<'a>(texto: &'a str, termo: &'a str) -> impl Iterator<Item = usize> + 'a {
    let mut desde = 0;
    std::iter::from_fn(move || {
        if termo.is_empty() || desde > texto.len() {
            return None;
        }
        let i = desde + texto[desde..].find(termo)?;
        desde = i + texto[i..].chars().next().map_or(1, char::len_utf8);
        Some(i)
    })
}

/// O termo está no código (compacto) começando no começo dele ou numa
/// passagem de letra para número (ou o contrário)? "01" e "tcf" em "tcf01".
fn no_codigo(codigo: &str, termo: &str) -> bool {
    posicoes(codigo, termo).any(|i| match codigo[..i].chars().next_back() {
        None => true,
        Some(antes) => codigo[i..].chars().next().is_some_and(|c| c.is_numeric() != antes.is_numeric()),
    })
}

/// Os códigos de fornecedor e antigos que contêm algum termo.
struct CodigosDeFora {
    /// Por peça, os códigos (compactos).
    por_peca: HashMap<String, Vec<String>>,
    /// Por termo (na ordem dos termos), as peças com um código que o contém.
    por_termo: Vec<Vec<String>>,
}

fn codigos_de_fora(conn: &Connection, termos: &[Termo], compacto: &str) -> Resultado<CodigosDeFora> {
    // Um termo que contém outro já é coberto por ele.
    let mut padroes: Vec<&str> = Vec::new();
    let mut por_tamanho: Vec<&str> = termos.iter().map(|t| t.compacto.as_str()).collect();
    por_tamanho.sort_by_key(|c| c.len());
    for c in por_tamanho {
        if !padroes.iter().any(|p| c.contains(p)) {
            padroes.push(c);
        }
    }
    let (condicao, mut valores) = if padroes.len() <= TERMOS_PRE_SELECAO {
        let condicao: Vec<String> = (1..=padroes.len()).map(|i| format!("codigo_compacto LIKE ?{i}")).collect();
        (condicao.join(" OR "), padroes.iter().map(|p| format!("%{p}%")).collect::<Vec<_>>())
    } else {
        (
            "EXISTS (SELECT 1 FROM json_each(?1) t WHERE instr(codigo_compacto,t.value)>0)".to_owned(),
            vec![serde_json::to_string(&padroes)?],
        )
    };
    // PEND-39 (7.5): o GTIN por igualdade exata, pelo índice `produto_gtin_codigo`,
    // e não mais `lower(gtin) LIKE '%…%'`, que lia todos os GTINs do cadastro a
    // cada busca. O GTIN da peça também está no texto de busca e nos códigos dela
    // (`produtos::texto_busca`), por onde o pedaço de um GTIN continua achando a
    // peça. Os termos vão em minúsculas (como o `compactar` deixa) e em
    // maiúsculas (o código de barras próprio, `cBarra`, pode ter letras).
    let n = valores.len() + 1;
    let sql = format!(
        "SELECT produto_id, codigo_compacto, fornecedor_id FROM produto_fornecedor WHERE {condicao}
          UNION ALL
         SELECT produto_id, codigo_compacto, '' FROM produto_codigo_antigo WHERE {condicao}
          UNION ALL
         SELECT produto_id, lower(gtin), '' FROM produto_gtin WHERE gtin IN (SELECT value FROM json_each(?{n}))"
    );
    let mut gtins: Vec<String> = Vec::new();
    for t in termos.iter().filter(|t| !t.compacto.is_empty()) {
        for g in [t.compacto.clone(), t.compacto.to_uppercase()] {
            if !gtins.contains(&g) {
                gtins.push(g);
            }
        }
    }
    valores.push(serde_json::to_string(&gtins)?);
    let mut c = conn.prepare_cached(&sql)?;
    let mut por_peca: HashMap<String, Vec<String>> = HashMap::new();
    let mut por_termo: Vec<Vec<String>> = vec![Vec::new(); termos.len()];
    // R12: o código do fornecedor em disputa efetiva é tratado como não ligado (só se há alguma disputa aberta).
    let ha_disputa: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sync_conflito WHERE tabela = 'produto_fornecedor' AND resolvido_em IS NULL)",
        [],
        |l| l.get(0),
    )?;
    let mut linhas = c.query(params_from_iter(valores.iter()))?;
    while let Some(l) = linhas.next()? {
        let id: String = l.get(0)?;
        let codigo: String = l.get(1)?;
        let fornecedor: String = l.get(2)?;
        if ha_disputa
            && !fornecedor.is_empty()
            && crate::catalogo::codigos::fornecedor_em_disputa(conn, &fornecedor, &codigo)?.is_some()
        {
            continue;
        }
        for (termo, ids) in termos.iter().zip(por_termo.iter_mut()) {
            if codigo.contains(termo.compacto.as_str()) && ids.last() != Some(&id) {
                ids.push(id.clone());
            }
        }
        let lista = por_peca.entry(id).or_default();
        if !lista.contains(&codigo) {
            lista.push(codigo);
        }
    }
    // O leitor pode apresentar outro preenchimento do mesmo GTIN. Conferir
    // apenas as colunas de barras, sem mudar os códigos internos ou do fornecedor.
    let mut procurados = Vec::new();
    for codigo in std::iter::once(compacto).chain(termos.iter().map(|t| t.compacto.as_str())) {
        if !gtin::gtin_valido(codigo) || procurados.contains(&codigo) {
            continue;
        }
        procurados.push(codigo);
        let mut consulta = conn.prepare_cached(crate::catalogo::codigos::SQL_PECAS_PELO_GTIN)?;
        for linha in consulta.query_map([codigo], |l| l.get::<_, String>(0))? {
            let id = linha?;
            for (termo, ids) in termos.iter().zip(&mut por_termo) {
                if codigo.contains(&termo.compacto) && !ids.contains(&id) {
                    ids.push(id.clone());
                }
            }
            let lista = por_peca.entry(id).or_default();
            if !lista.iter().any(|c| c == codigo) {
                lista.push(codigo.to_owned());
            }
        }
    }
    Ok(CodigosDeFora { por_peca, por_termo })
}

/// Uma peça que passou no filtro grosso do SQLite.
struct Linha {
    id: String,
    nome: String,
    ativo: bool,
    busca: String,
    codigos: String,
}

/// O filtro grosso: os pedaços de cada termo aparecem em ordem no texto de
/// busca (ou o ano está num carro da peça), ou a peça tem um código de
/// fornecedor ou antigo que contém algum termo.
/// O filtro fino (onde cada termo casou) é o `classificar`.
fn candidatas(
    conn: &Connection,
    termos: &[Termo],
    de_fora: &CodigosDeFora,
    incluir_inativas: bool,
) -> Resultado<Vec<Linha>> {
    let mut valores: Vec<Value> = Vec::new();
    // O termo mais comprido primeiro: é o que mais elimina.
    let mut ordem: Vec<(&Termo, &Vec<String>)> = termos.iter().zip(&de_fora.por_termo).collect();
    ordem.sort_by_key(|(t, _)| std::cmp::Reverse(t.compacto.len()));
    let mut grupo: Vec<String> = Vec::new();
    for (termo, ids_de_fora) in ordem.into_iter().take(TERMOS_PRE_SELECAO) {
        valores.push(Value::Text(termo.padrao.clone()));
        let mut condicao = format!("p.busca LIKE ?{}", valores.len());
        if let Some(ano) = termo.ano {
            // Filtro grosso aqui; o fino (ano do carro certo) é feito depois.
            valores.push(Value::Integer(ano));
            condicao.push_str(&format!(
                " OR EXISTS (SELECT 1 FROM produto_aplicacao a WHERE a.produto_id = p.id
                     AND COALESCE(a.ano_inicio, 0) <= ?{n} AND COALESCE(a.ano_fim, 9999) >= ?{n})",
                n = valores.len()
            ));
        }
        if !ids_de_fora.is_empty() {
            // Ou está num código de fornecedor ou antigo da peça.
            valores.push(Value::Text(serde_json::to_string(ids_de_fora)?));
            condicao.push_str(&format!(" OR p.id IN (SELECT value FROM json_each(?{}))", valores.len()));
        }
        grupo.push(format!("({condicao})"));
    }
    let onde = grupo.join(" AND ");
    let sql = format!(
        "SELECT p.id, p.nome, p.ativo, p.busca, p.codigos
           FROM produto p
          WHERE {}{onde}",
        if incluir_inativas { FORA_AS_APAGADAS } else { "p.ativo = 1 AND " }
    );
    let mut c = conn.prepare(&sql)?;
    let linhas = c.query_map(params_from_iter(valores), |l| {
        Ok(Linha { id: l.get(0)?, nome: l.get(1)?, ativo: l.get(2)?, busca: l.get(3)?, codigos: l.get(4)? })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Uma peça achada, com o grupo da ordem.
struct Achada {
    id: String,
    busca: String,
    ativo: bool,
    /// Para ordenar (sem diferença de maiúsculas no ASCII, como o `COLLATE NOCASE`).
    nome: String,
    /// 0 código exato; 1 começo de código ou todos os termos no mesmo
    /// código (3 ou mais letras/números, ou com número); 2 nome começa pelo
    /// primeiro termo; 3 todos os termos no começo de palavra (ou começo de
    /// código com 1 ou 2 letras); 4 algum termo no meio de palavra.
    nivel: u8,
    /// Achou por um código de fornecedor ou antigo (que não está no texto de
    /// busca da peça): mostra o balão mesmo sem cara de código.
    por_codigo_de_fora: bool,
    /// Termos (pela posição) que só casaram num código de fornecedor ou antigo.
    termos_de_fora: Vec<usize>,
    /// Algum código da peça daria o balão (`achou_por`): sem isso, nem procura.
    tem_balao: bool,
}

impl Achada {
    fn recente(id: String) -> Achada {
        Achada {
            id,
            busca: String::new(),
            ativo: true,
            nome: String::new(),
            nivel: 5,
            por_codigo_de_fora: false,
            termos_de_fora: Vec::new(),
            tem_balao: false,
        }
    }

    fn ordem(&self, outra: &Achada) -> std::cmp::Ordering {
        (self.nivel, !self.ativo)
            .cmp(&(outra.nivel, !outra.ativo))
            .then_with(|| {
                let (a, b) = (self.nome.bytes(), outra.nome.bytes());
                a.map(|x| x.to_ascii_lowercase()).cmp(b.map(|x| x.to_ascii_lowercase()))
            })
            .then_with(|| self.id.cmp(&outra.id))
    }
}

/// 024 T011: a regra da busca de peças para outra lista (as pendências do XML): cada termo tem de casar em algum lugar
/// do texto ou dos códigos, em qualquer ordem, ou o texto digitado é o começo de um código.
pub(crate) struct Busca {
    termos: Vec<Termo>,
    compacto: String,
    texto: TextoDaPeca,
}

impl Busca {
    /// `None`: sem nenhuma letra nem número, não há o que buscar (a lista fica inteira).
    pub(crate) fn nova(texto_busca: &str) -> Option<Busca> {
        let compacto = texto::compactar(texto_busca);
        let normalizado = texto::normalizar(texto_busca);
        let termos: Vec<Termo> =
            normalizado.split_whitespace().map(Termo::novo).filter(|t| !t.compacto.is_empty()).collect();
        (!termos.is_empty()).then(|| Busca { termos, compacto, texto: TextoDaPeca::default() })
    }

    /// `texto`: como a pessoa o lê. `codigos`: compactos, cada um à parte. `documento`: o CPF ou CNPJ, só números e
    /// letras; casa pelo começo e a partir de 4 (todo CNPJ de matriz tem "0001").
    pub(crate) fn acha(&mut self, texto: &str, codigos: &[String], documento: &str) -> bool {
        self.texto.preencher(&texto::normalizar(texto), codigos);
        let documento = documento.to_lowercase();
        let do_documento = |c: &str| c.len() >= 4 && documento.starts_with(c);
        codigos.iter().any(|c| c.starts_with(&self.compacto))
            || do_documento(&self.compacto)
            || self.termos.iter().all(|t| self.texto.casar(t).lugar().is_some() || do_documento(&t.compacto))
    }
}

/// O filtro fino: onde cada termo casou, e em que grupo da ordem a peça fica.
/// None = não serve (algum termo não casou, e o texto inteiro não é o começo
/// de um código dela).
fn classificar(
    l: Linha,
    termos: &[Termo],
    compacto: &str,
    de_fora: &[String],
    texto_da_peca: &mut TextoDaPeca,
) -> Option<Achada> {
    texto_da_peca.preencher(&l.busca, de_fora);
    let casamentos: Vec<Casamento> = termos.iter().map(|t| texto_da_peca.casar(t)).collect();
    // Ano que não está no texto: casou pelo carro (o filtro fino confere).
    let lugar = |k: usize| casamentos[k].lugar().or(termos[k].ano.map(|_| Lugar::Comeco));

    let dentro = || l.codigos.split(' ').filter(|c| !c.is_empty());
    let fora = || de_fora.iter().map(String::as_str);
    let mesmo_codigo = |c: &str| termos.len() > 1 && termos.iter().all(|t| t.no_codigo(c));
    let exato_dentro = dentro().any(|c| c == compacto);
    let exato_fora = fora().any(|c| c == compacto);
    let codigo_dentro = dentro().any(|c| c.starts_with(compacto) || mesmo_codigo(c));
    let codigo_fora = fora().any(|c| c.starts_with(compacto) || mesmo_codigo(c));

    // Começo de código só passa à frente do nome com 3 ou mais letras/números
    // (ou com número): com "pa", as "PASTILHA..." vêm antes dos códigos "PA...".
    let codigo_forte = compacto.chars().count() >= 3 || compacto.chars().any(char::is_numeric);
    let termos_casaram = (0..termos.len()).all(|k| lugar(k).is_some());

    let (nivel, pelo_codigo_de_fora) = if exato_dentro || exato_fora {
        (0, !exato_dentro)
    } else if (codigo_dentro || codigo_fora) && (codigo_forte || !termos_casaram) {
        (if codigo_forte { 1 } else { 3 }, !codigo_dentro)
    } else if !termos_casaram {
        return None;
    } else if (0..termos.len()).all(|k| lugar(k) == Some(Lugar::Comeco)) {
        (if casamentos[0].no_comeco { 2 } else { 3 }, false)
    } else {
        (4, false)
    };
    let termos_de_fora: Vec<usize> = casamentos
        .iter()
        .enumerate()
        .filter(|(_, c)| c.no_texto.is_none() && c.nos_de_fora.is_some())
        .map(|(i, _)| i)
        .collect();
    // As mesmas regras do `achou_por`, nos mesmos códigos (os da peça estão
    // em `codigos`; os de fornecedor e antigos que importam, em `de_fora`).
    let balao = |c: &str| {
        c.starts_with(compacto)
            || termos.iter().all(|t| t.no_codigo(c))
            || termos_de_fora.iter().any(|i| c.contains(termos[*i].compacto.as_str()))
    };
    let tem_balao = dentro().any(balao) || fora().any(balao);
    Some(Achada {
        nome: l.nome,
        id: l.id,
        busca: l.busca,
        ativo: l.ativo,
        nivel,
        por_codigo_de_fora: pelo_codigo_de_fora || !termos_de_fora.is_empty(),
        termos_de_fora,
        tem_balao,
    })
}

/// Deixa em ordem só as `quantas` primeiras (o resto é descartado).
fn ordenar_as_primeiras(achadas: &mut Vec<Achada>, quantas: usize) {
    if quantas == 0 {
        achadas.clear();
        return;
    }
    if achadas.len() > quantas {
        achadas.select_nth_unstable_by(quantas - 1, Achada::ordem);
        achadas.truncate(quantas);
    }
    achadas.sort_unstable_by(Achada::ordem);
}

/// As linhas da lista, na ordem das escolhidas.
fn montar(
    conn: &Connection,
    escolhidas: Vec<(Achada, Vec<Carro>)>,
    compacto: &str,
    termos: &[Termo],
) -> Resultado<Vec<ProdutoResumo>> {
    if escolhidas.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<&str> = escolhidas.iter().map(|(a, _)| a.id.as_str()).collect();
    let sql = format!(
        "SELECT p.id, p.codigo, p.nome, p.marca, p.unidade, p.codigo_original, p.local, p.estoque_minimo, p.ativo,
                {},
                (SELECT COALESCE(SUM(quantidade), 0) FROM estoque_movimento WHERE produto_id = p.id),
                p.codigo_barras, {}, p.tipo = 'servico', (p.codigo_validado = 0 AND p.codigo <> ''), {}, p.nome_normalizado
           FROM produto p
          WHERE {FORA_AS_APAGADAS}p.id IN (SELECT value FROM json_each(?1))",
        crate::produtos::SQL_PRECO_1,
        crate::produtos::SQL_EM_OFERTA,
        crate::produtos::SQL_PRECO_MANUAL
    );
    let mut c = conn.prepare_cached(&sql)?;
    let linhas = c.query_map([serde_json::to_string(&ids)?], |l| {
        let estoque_minimo: i64 = l.get(7)?;
        let preco: Option<i64> = l.get(9)?;
        let saldo: i64 = l.get(10)?;
        let servico: bool = l.get(13)?;
        let id: String = l.get(0)?;
        let item = ProdutoResumo {
            id: id.clone(),
            codigo: l.get(1)?,
            nome: l.get(2)?,
            nome_normalizado: l.get(16)?,
            marca: l.get(3)?,
            unidade: l.get(4)?,
            codigo_original: l.get(5)?,
            local: l.get(6)?,
            ativo: l.get(8)?,
            preco: preco.map(numeros::escrever_dinheiro).unwrap_or_default(),
            estoque: numeros::escrever_quantidade(saldo),
            estoque_valor: saldo,
            preco_manual: l.get(15)?,
            bloco: String::new(),
            grupo: String::new(),
            entrada: String::new(),
            estoque_baixo: !servico && (saldo <= 0 || saldo <= estoque_minimo),
            oferta: l.get(12)?,
            servico,
            aplicacoes: String::new(),
            codigo_exato: false,
            achou: String::new(),
            codigo_achado: String::new(),
            codigo_fornecedor: String::new(),
            fornecedor_nome: String::new(),
            fornecedores_qtd: 0,
            nao_gtin: false,
        };
        let codigo_barras: String = l.get(11)?;
        let item = ProdutoResumo { nao_gtin: gtin::nao_gtin(&codigo_barras), ..item };
        // Código com letras que ainda espera a confirmação do caixa que
        // distribui as faixas: o leitor não acha a peça por ele.
        let esperando: bool = l.get(14)?;
        Ok((id, (item, codigo_barras, esperando)))
    })?;
    let mut detalhes: HashMap<String, (ProdutoResumo, String, bool)> = linhas.collect::<Result<_, _>>()?;
    let mut fornecedores_por_peca = fornecedores_das_pecas(conn, &ids)?;

    let parece_codigo = compacto.len() >= 3 && compacto.chars().any(|c| c.is_ascii_digit());
    // PEND-39 (7.5): os códigos do balão (GTINs, similares e antigos) de todas as
    // peças da parte que podem mostrar o balão, numa leitura só (antes eram três
    // consultas por peça).
    let com_balao: Vec<&str> = escolhidas
        .iter()
        .filter(|(a, _)| (parece_codigo || a.por_codigo_de_fora) && a.tem_balao)
        .map(|(a, _)| a.id.as_str())
        .collect();
    let mut codigos_do_balao = codigos_do_balao(conn, &com_balao)?;
    let sem_codigos = CodigosDoBalao::default();
    let mut resultado = Vec::with_capacity(escolhidas.len());
    for (a, carros) in escolhidas {
        let Some((mut item, codigo_barras, esperando)) = detalhes.remove(&a.id) else { continue };
        let fornecedores = fornecedores_por_peca.remove(&a.id).unwrap_or_default();
        item.fornecedores_qtd = fornecedores.len() as i64;
        let exato_pelo_interno_esperando = esperando && texto::compactar(&item.codigo) == compacto;
        item.codigo_exato = a.nivel == 0 && !compacto.is_empty() && !exato_pelo_interno_esperando;
        item.aplicacoes = resumo(&carros);
        let mut fornecedor_achado: Option<(String, String)> = None;
        if (parece_codigo || a.por_codigo_de_fora) && a.tem_balao {
            let de_fora: Vec<&Termo> = a.termos_de_fora.iter().filter_map(|i| termos.get(*i)).collect();
            let codigos = codigos_do_balao.remove(&a.id);
            let (achou, codigo_achado, forn) = achou_por(
                &item,
                &codigo_barras,
                &fornecedores,
                codigos.as_ref().unwrap_or(&sem_codigos),
                compacto,
                termos,
                &de_fora,
            );
            item.achou = achou;
            item.codigo_achado = codigo_achado;
            fornecedor_achado = forn;
        }
        if let Some((cod_forn, nome_forn)) = fornecedor_achado {
            item.codigo_fornecedor = cod_forn;
            item.fornecedor_nome = nome_forn;
        } else if fornecedores.len() == 1 {
            item.codigo_fornecedor = fornecedores[0].codigo.clone();
            item.fornecedor_nome = fornecedores[0].curto.clone();
        } else if fornecedores.len() > 1 {
            item.codigo_fornecedor = String::new();
            item.fornecedor_nome = format!("{} fornecedores", fornecedores.len());
        }
        resultado.push(item);
    }
    Ok(resultado)
}

#[derive(Clone)]
struct FornecedorResumo {
    codigo_compacto: String,
    codigo: String,
    curto: String,
}

/// Os fornecedores de cada peça: a ligação mais recente primeiro; no empate, pelo código e, por fim, pela chave da
/// ligação (o fornecedor e o código compacto), igual em todos os caixas (F-2; N-6 da conferência do 5º congelamento).
fn fornecedores_das_pecas(conn: &Connection, ids: &[&str]) -> Resultado<HashMap<String, Vec<FornecedorResumo>>> {
    let mut por_peca: HashMap<String, Vec<FornecedorResumo>> = HashMap::new();
    if ids.is_empty() {
        return Ok(por_peca);
    }
    let mut c = conn.prepare_cached(
        "SELECT f.produto_id, f.codigo_compacto, f.codigo, COALESCE(NULLIF(p.fantasia, ''), p.nome)
           FROM produto_fornecedor f JOIN pessoa p ON p.id = f.fornecedor_id
          WHERE f.produto_id IN (SELECT value FROM json_each(?1)) AND p.documento IS NOT ?2
          ORDER BY f.produto_id, f.atualizado_em DESC, f.codigo ASC, f.fornecedor_id, f.codigo_compacto",
    )?;
    let linhas = c.query_map(params![serde_json::to_string(ids)?, crate::config::cnpj_configurado(conn)?], |l| {
        let produto_id: String = l.get(0)?;
        let codigo_compacto: String = l.get(1)?;
        let codigo: String = l.get(2)?;
        let nome: String = l.get(3)?;
        let curto: String = nome.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
        Ok((produto_id, FornecedorResumo { codigo_compacto, codigo, curto }))
    })?;
    for linha in linhas {
        let (produto_id, f) = linha?;
        por_peca.entry(produto_id).or_default().push(f);
    }
    Ok(por_peca)
}

/// Os códigos de uma peça que o balão confere, além dos da própria linha e dos
/// fornecedores: os GTINs (na ordem da ficha), os similares (código compacto,
/// código e marca) e os códigos antigos (compacto e código).
#[derive(Default)]
struct CodigosDoBalao {
    gtins: Vec<(String, String)>,
    similares: Vec<(String, String, String)>,
    antigos: Vec<(String, String)>,
}

/// PEND-39 (7.5): os códigos do balão de várias peças, numa leitura por tipo
/// (na mesma ordem das consultas por peça de antes: GTIN por ordem e rowid;
/// similar por ordem; antigo pela ordem em que foi guardado).
fn codigos_do_balao(conn: &Connection, ids: &[&str]) -> Resultado<HashMap<String, CodigosDoBalao>> {
    let mut por_peca: HashMap<String, CodigosDoBalao> = HashMap::new();
    if ids.is_empty() {
        return Ok(por_peca);
    }
    let lista = serde_json::to_string(ids)?;
    let mut c = conn.prepare_cached(
        "SELECT produto_id, gtin, origem FROM produto_gtin WHERE produto_id IN (SELECT value FROM json_each(?1))
          ORDER BY produto_id, ordem, rowid",
    )?;
    for linha in c.query_map([&lista], |l| Ok((l.get::<_, String>(0)?, l.get(1)?, l.get(2)?)))? {
        let (id, gtin, origem) = linha?;
        por_peca.entry(id).or_default().gtins.push((gtin, origem));
    }
    let mut c = conn.prepare_cached(
        "SELECT produto_id, codigo_compacto, codigo, marca FROM produto_equivalente
          WHERE produto_id IN (SELECT value FROM json_each(?1)) ORDER BY produto_id, ordem, rowid",
    )?;
    for linha in c.query_map([&lista], |l| Ok((l.get::<_, String>(0)?, (l.get(1)?, l.get(2)?, l.get(3)?))))? {
        let (id, similar) = linha?;
        por_peca.entry(id).or_default().similares.push(similar);
    }
    let mut c = conn.prepare_cached(
        "SELECT produto_id, codigo_compacto, codigo FROM produto_codigo_antigo
          WHERE produto_id IN (SELECT value FROM json_each(?1)) ORDER BY produto_id, rowid",
    )?;
    for linha in c.query_map([&lista], |l| Ok((l.get::<_, String>(0)?, (l.get(1)?, l.get(2)?))))? {
        let (id, antigo) = linha?;
        por_peca.entry(id).or_default().antigos.push(antigo);
    }
    Ok(por_peca)
}

/// Por qual código a peça foi achada, para o balão: o código igual ao
/// digitado; senão, o que começa com o digitado; senão, o que tem todos os
/// termos ("01 TCF" → "TCF-01"); senão, o código de fornecedor ou antigo que
/// tem um termo que não está no resto da peça ("terminal tcf").
fn achou_por(
    item: &ProdutoResumo,
    codigo_barras: &str,
    fornecedores: &[FornecedorResumo],
    codigos: &CodigosDoBalao,
    compacto: &str,
    termos: &[Termo],
    termos_de_fora: &[&Termo],
) -> (String, String, Option<(String, String)>) {
    struct Candidato {
        compacto: String,
        rotulo: String,
        codigo_exibido: String,
        fornecedor: Option<(String, String)>,
    }
    let barras = |codigo: &str| {
        if gtin::gtin_valido(compacto) && gtin::chave(codigo) == gtin::chave(compacto) {
            compacto.to_owned()
        } else {
            texto::compactar(codigo)
        }
    };
    let mut candidatos: Vec<Candidato> = vec![
        Candidato {
            compacto: texto::compactar(&item.codigo),
            rotulo: "Cód. interno".to_string(),
            codigo_exibido: item.codigo.clone(),
            fornecedor: None,
        },
        Candidato {
            compacto: barras(codigo_barras),
            rotulo: "Cód. barras".to_string(),
            codigo_exibido: codigo_barras.to_string(),
            fornecedor: None,
        },
        Candidato {
            compacto: texto::compactar(&item.codigo_original),
            rotulo: "Cód. original".to_string(),
            codigo_exibido: item.codigo_original.clone(),
            fornecedor: None,
        },
    ];
    for (g, origem) in &codigos.gtins {
        let comp = if crate::catalogo::codigos::proprio(origem) { texto::compactar(g) } else { barras(g) };
        if !comp.is_empty() && !candidatos.iter().any(|x| x.compacto == comp && x.rotulo == "Cód. barras") {
            candidatos.push(Candidato {
                compacto: comp,
                rotulo: "Cód. barras".to_string(),
                codigo_exibido: g.clone(),
                fornecedor: None,
            });
        }
    }
    for (comp, codigo, marca) in &codigos.similares {
        let nome = if marca.trim().is_empty() { "Similar".to_string() } else { format!("Similar · {}", marca.trim()) };
        candidatos.push(Candidato {
            compacto: comp.clone(),
            rotulo: nome,
            codigo_exibido: codigo.clone(),
            fornecedor: None,
        });
    }
    for f in fornecedores {
        candidatos.push(Candidato {
            compacto: f.codigo_compacto.clone(),
            rotulo: format!("Fornecedor · {}", f.curto),
            codigo_exibido: f.codigo.clone(),
            fornecedor: Some((f.codigo.clone(), f.curto.clone())),
        });
    }
    for (comp, codigo) in &codigos.antigos {
        candidatos.push(Candidato {
            compacto: comp.clone(),
            rotulo: "Cód. antigo".to_string(),
            codigo_exibido: codigo.clone(),
            fornecedor: None,
        });
    }
    let validos = || candidatos.iter().filter(|cand| !cand.compacto.is_empty());
    let igual = validos().find(|cand| cand.compacto == compacto);
    let comeca = || validos().find(|cand| cand.compacto.starts_with(compacto));
    let todos = || validos().find(|cand| !termos.is_empty() && termos.iter().all(|t| t.no_codigo(&cand.compacto)));
    let de_fora = || validos().find(|cand| termos_de_fora.iter().any(|t| cand.compacto.contains(t.compacto.as_str())));
    let achado = igual.or_else(comeca).or_else(todos).or_else(de_fora);
    match achado {
        Some(cand) => (cand.rotulo.clone(), cand.codigo_exibido.clone(), cand.fornecedor.clone()),
        None => (String::new(), String::new(), None),
    }
}

/// A peça serve no ano buscado? O ano tem que ser do carro certo: em
/// "gol 2010", vale o ano de uma aplicação do Gol, não de outro carro.
fn serve_no_ano(busca: &str, carros: &[Carro], palavras: &[&str], token: &str, ano: i64) -> bool {
    // O número pode estar no nome ou num código.
    if busca.split(' ').any(|p| p == token) {
        return true;
    }
    // Carros que combinam com alguma palavra da busca; se nenhum combina
    // (ex.: "pastilha 2016"), vale qualquer carro da peça.
    let combinam: Vec<&Carro> = carros.iter().filter(|c| palavras.iter().any(|p| c.texto.contains(p))).collect();
    let considerar: Vec<&Carro> = if combinam.is_empty() { carros.iter().collect() } else { combinam };
    considerar.iter().any(|c| c.serve_no_ano(ano))
}

/// Os carros de várias peças de uma vez, por peça (na ordem da ficha).
fn carros_das_pecas(conn: &Connection, ids: &[&str]) -> Resultado<HashMap<String, Vec<Carro>>> {
    let mut por_peca: HashMap<String, Vec<Carro>> = HashMap::new();
    if ids.is_empty() {
        return Ok(por_peca);
    }
    let mut consulta = conn.prepare_cached(
        "SELECT produto_id, montadora, modelo, motor, observacao, ano_inicio, ano_fim FROM produto_aplicacao
          WHERE produto_id IN (SELECT value FROM json_each(?1)) ORDER BY produto_id, ordem",
    )?;
    let linhas = consulta.query_map([serde_json::to_string(ids)?], |l| {
        let produto_id: String = l.get(0)?;
        let montadora: String = l.get(1)?;
        let modelo: String = l.get(2)?;
        let motor: String = l.get(3)?;
        let observacao: String = l.get(4)?;
        let ano_inicio: Option<i64> = l.get(5)?;
        let ano_fim: Option<i64> = l.get(6)?;
        let sinonimos = texto::sinonimos_montadora(&texto::normalizar(&montadora)).join(" ");
        let anos = match (ano_inicio, ano_fim) {
            (Some(i), Some(f)) if i == f => i.to_string(),
            (Some(i), Some(f)) => format!("{i}–{f}"),
            (Some(i), None) => format!("{i} em diante"),
            (None, Some(f)) => format!("até {f}"),
            (None, None) => String::new(),
        };
        let resumo = [montadora.as_str(), modelo.as_str(), motor.as_str(), anos.as_str()]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
        let carro = Carro {
            texto: texto::normalizar(&format!("{montadora} {sinonimos} {modelo} {motor} {observacao}")),
            resumo,
            ano_inicio,
            ano_fim,
        };
        Ok((produto_id, carro))
    })?;
    for linha in linhas {
        let (produto_id, carro) = linha?;
        por_peca.entry(produto_id).or_default().push(carro);
    }
    Ok(por_peca)
}

/// Resumo curto dos carros em que a peça serve.
fn resumo(carros: &[Carro]) -> String {
    const MOSTRAR: usize = 3;
    let mut partes: Vec<String> = carros.iter().take(MOSTRAR).map(|c| c.resumo.clone()).collect();
    if carros.len() > MOSTRAR {
        partes.push(format!("+{}", carros.len() - MOSTRAR));
    }
    partes.join(" · ")
}

/// Leitor de código de barras (ou código digitado e Enter): as peças com
/// este código exato (interno, de barras, original, similar, do fornecedor
/// ou antigo). Mais de uma = a tela pergunta qual; nunca escolhe sozinha.
pub fn pelo_codigo_exato(conn: &Connection, codigo: &str) -> Resultado<Vec<ProdutoResumo>> {
    opcoes_do_leitor(conn, codigo, false)
}

fn opcoes_do_leitor(conn: &Connection, codigo: &str, pendentes: bool) -> Resultado<Vec<ProdutoResumo>> {
    let chave = texto::compactar(codigo);
    if chave.is_empty() {
        return Ok(Vec::new());
    }
    // O nível zero vem inteiro antes das demais sugestões. Ler a página seguinte
    // somente se a anterior puder ter terminado no meio das opções exatas.
    let mut opcoes = Vec::new();
    let mut inicio = 0;
    loop {
        let pagina = pagina(conn, codigo, false, 50, inicio, false, None)?;
        let mut acabou = false;
        for p in pagina.itens {
            if !p.codigo_exato && texto::compactar(&p.codigo) != chave {
                acabou = true;
                break;
            }
            if p.codigo_exato || pendentes {
                opcoes.push(p);
            }
        }
        if acabou || !pagina.tem_mais || pagina.lidas <= inicio {
            break;
        }
        inicio = pagina.lidas;
    }
    Ok(opcoes)
}

/// Quantas peças esperam a confirmação do código interno e têm exatamente
/// este código (o leitor não as acha por ele; veja `faixas`).
pub fn esperando_pelo_codigo(conn: &Connection, codigo: &str) -> Resultado<usize> {
    let compacto = texto::compactar(codigo);
    if compacto.is_empty() {
        return Ok(0);
    }
    let mut c = conn.prepare_cached(
        "SELECT codigo FROM produto WHERE codigo_validado = 0 AND codigo <> '' AND instr(codigos, ' ' || ?1 || ' ') > 0",
    )?;
    let n = c
        .query_map([&compacto], |l| l.get::<_, String>(0))?
        .filter_map(Result::ok)
        .filter(|c| texto::compactar(c) == compacto)
        .count();
    Ok(n)
}

/// PEND-39 (7.5): a contagem de peças guardada por conexão, refeita só quando
/// o banco mudou: nesta conexão (o número de mudanças dela) ou em outra
/// (`PRAGMA data_version`: a troca de dados, o backup). Antes ela rodava a cada
/// tecla da busca e a cada parte da lista. A conexão é reconhecida pelo número
/// que `banco::registrar_funcoes` dá a cada uma (`rustinho_conexao()`); sem
/// ele, conta sempre. A guarda fica em `catalogo::contagem`, que o backup
/// esquece ao trocar o banco (R-3).
fn total_guardado(conn: &Connection, incluir_inativas: bool) -> Resultado<i64> {
    crate::catalogo::contagem::guardada(conn, incluir_inativas, || total(conn, incluir_inativas))
}

/// 016 T075: com as inativas, a peça apagada (`produto_apagado`) continua fora.
pub(crate) const FORA_AS_APAGADAS: &str = "NOT EXISTS (SELECT 1 FROM produto_apagado a WHERE a.produto_id = p.id) AND ";

/// Quantas peças existem (a apagada não conta).
pub fn total(conn: &Connection, incluir_inativas: bool) -> Resultado<i64> {
    // 016 T075: no modo seguro, o banco antigo com defeito abre sem migrar, e a marca das apagadas (estrutura nova da
    // 016) ainda não existe; a tela de Configurações conta as peças ali também (rvi03). Lá nenhuma peça foi apagada.
    let tem_apagadas: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'produto_apagado')",
        [],
        |l| l.get(0),
    )?;
    let sql = if incluir_inativas && !tem_apagadas {
        "SELECT COUNT(*) FROM produto"
    } else if incluir_inativas {
        "SELECT COUNT(*) FROM produto p WHERE NOT EXISTS (SELECT 1 FROM produto_apagado a WHERE a.produto_id = p.id)"
    } else {
        "SELECT COUNT(*) FROM produto WHERE ativo = 1"
    };
    Ok(conn.query_row(sql, [], |l| l.get(0))?)
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Grupo {
    Manual,
    Minimo,
    Sem,
}

impl Grupo {
    fn rotulo(self) -> (&'static str, &'static str) {
        match self {
            Self::Manual => ("manual", "Preço à mão"),
            Self::Minimo => ("minimo", "No mínimo"),
            Self::Sem => ("sem", "Sem estoque"),
        }
    }
}

/// Peças e seus filtros no Início. Leitor e balcão mantêm a relevância da busca.
#[derive(Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Organizacao {
    preco_manual: bool,
    no_minimo: bool,
    sem_estoque: bool,
    // Sem grupos, manter Combinar. Com grupos, a ordem dos ativos decide a primeira correspondência.
    grupos: Vec<Grupo>,
    ordem: String,
    // A ordem pode mudar entre leituras, inclusive para trás da última chave vista.
    vistas: std::collections::HashSet<String>,
}

const SALDO: &str = "(SELECT COALESCE(SUM(quantidade), 0) FROM estoque_movimento WHERE produto_id = p.id)";

fn contadores(conn: &Connection, inativas: bool, anterior: Option<i64>) -> Resultado<serde_json::Value> {
    // data_version só avança para as outras conexões. A própria também pode lançar um movimento.
    let versao = conn.query_row("PRAGMA data_version", [], |l| l.get::<_, i64>(0))? + conn.total_changes() as i64;
    if anterior == Some(versao) {
        return Ok(serde_json::json!({"versao": versao}));
    }
    let sql = format!(
        "WITH pecas AS MATERIALIZED (
             SELECT p.estoque_minimo, CASE WHEN p.tipo <> 'servico' THEN {SALDO} END AS saldo, {} AS manual
               FROM produto p WHERE {FORA_AS_APAGADAS} (?1 OR p.ativo = 1))
         SELECT COUNT(*) FILTER (WHERE manual), COUNT(*) FILTER (WHERE saldo BETWEEN 1 AND estoque_minimo),
                COUNT(*) FILTER (WHERE saldo <= 0) FROM pecas",
        crate::produtos::SQL_PRECO_MANUAL
    );
    Ok(conn.prepare_cached(&sql)?.query_row([inativas], |l| {
        Ok(serde_json::json!({"precoManual": l.get::<_, i64>(0)?, "noMinimo": l.get::<_, i64>(1)?,
                              "semEstoque": l.get::<_, i64>(2)?, "versao": versao}))
    })?)
}

// Só uma entrada comprovada, ainda válida, e sem edição posterior. Uma nota pode ter vários itens da mesma peça.
// O dia é o da alteração no caixa. A data junto do XML é a de emissão.
const ENTRADAS: &str = "LEFT JOIN (
    SELECT *, row_number() OVER (PARTITION BY produto ORDER BY momento DESC, chave) AS vez FROM (
        SELECT i.produto_id AS produto, c.lancada_em AS momento, COALESCE(NULLIF(c.chave,''),c.id) AS chave, c.numero AS numero,
               COALESCE(NULLIF(f.fantasia,''), f.nome, '') AS fornecedor, c.emissao AS emissao
          FROM compra c JOIN compra_item i ON i.compra_id = c.id LEFT JOIN pessoa f ON f.id = c.fornecedor_id
         WHERE c.situacao = 'lancada' AND i.acao <> 'ignorar' AND i.produto_id IS NOT NULL
        UNION ALL
        SELECT x.produto_id, x.resolvido_em, COALESCE(NULLIF(x.chave_nfe,''), x.id), x.numero_nfe,
               x.fornecedor_nome, x.emissao_nfe
          FROM xml_pendencia_identificacao x
         WHERE x.situacao = 'resolvida' AND x.produto_id IS NOT NULL AND x.resolvido_em IS NOT NULL
        UNION ALL
        -- Importar cadastros pode guardar só a origem. Um vínculo do assistente desfeito não é uma entrada.
        SELECT a.entidade_id, a.quando, '~sem-nota', '', '', '' FROM auditoria a
         WHERE a.entidade = 'produto' AND a.acao = 'produto.importar'
           AND a.detalhes LIKE '[\"Cadastrada pelo XML de uma nota%'
    )
) e ON e.produto = p.id AND e.vez = 1 AND e.momento >= p.atualizado_em";

fn data_curta(dia: &str) -> String {
    match (dia.get(8..10), dia.get(5..7), dia.get(2..4)) {
        (Some(d), Some(m), Some(a)) if dia.as_bytes().get(4) == Some(&b'-') => format!("{d}/{m}/{a}"),
        _ => dia.to_owned(),
    }
}

struct NaLista {
    achada: Achada,
    grupo: Option<usize>,
    dia: String,
    chave: String,
    nota: String,
    emissao: String,
    instante: i64,
}

fn organizar(conn: &Connection, o: Organizacao, d: crate::despacho::BuscaProdutos) -> Resultado<serde_json::Value> {
    let limite = d.limite.unwrap_or(100).clamp(1, 1000) as usize;
    let normalizado = texto::normalizar(&d.texto);
    let tokens: Vec<_> = normalizado.split_whitespace().collect();
    let termos: Vec<_> = tokens.iter().map(|t| Termo::novo(t)).collect();
    let compacto = texto::compactar(&d.texto);
    let mut achadas = HashMap::new();
    if !termos.is_empty() {
        let anos: Vec<_> = tokens.iter().filter_map(|t| como_ano(t).map(|a| (*t, a))).collect();
        let palavras: Vec<_> = tokens.iter().filter(|t| como_ano(t).is_none()).copied().collect();
        let mut fila = achar(conn, &termos, &compacto, d.inativas)?.into_iter();
        loop {
            let parte: Vec<_> = fila.by_ref().take(500).collect();
            if parte.is_empty() {
                break;
            }
            let carros = if anos.is_empty() {
                HashMap::new()
            } else {
                carros_das_pecas(conn, &parte.iter().map(|a| a.id.as_str()).collect::<Vec<_>>())?
            };
            for a in parte {
                let modelos = carros.get(&a.id).map(Vec::as_slice).unwrap_or_default();
                if a.nivel <= 1 || anos.iter().all(|(t, ano)| serve_no_ano(&a.busca, modelos, &palavras, t, *ano)) {
                    achadas.insert(a.id.clone(), a);
                }
            }
        }
    }

    let blocos = matches!(o.ordem.as_str(), "dia" | "entrada" | "ambos");
    let separar = !o.grupos.is_empty();
    let estoque = if separar {
        o.grupos.contains(&Grupo::Minimo) || o.grupos.contains(&Grupo::Sem)
    } else {
        o.no_minimo || o.sem_estoque
    };
    let ordem = match o.ordem.as_str() {
        "dia" | "ambos" => "dia DESC,",
        "entrada" => "dia DESC, e.chave,",
        "az" => "",
        _ => "p.atualizado_em DESC,",
    };
    let manual =
        if o.preco_manual || o.grupos.contains(&Grupo::Manual) { crate::produtos::SQL_PRECO_MANUAL } else { "1" };
    let saldo = if estoque { SALDO } else { "0" };
    let (campos, notas) = if blocos {
        (
            ", date(max(p.atualizado_em, ifnull(e.momento,'')), 'localtime') AS dia,
            e.chave, e.numero, e.fornecedor, e.emissao, unixepoch(coalesce(e.momento,p.atualizado_em))",
            ENTRADAS,
        )
    } else {
        ("", "")
    };
    let filtro = if termos.is_empty() { "" } else { "AND p.id IN (SELECT value FROM json_each(?2))" };
    let sql = format!(
        "SELECT p.id, {manual}, p.tipo <> 'servico', p.estoque_minimo, {saldo} {campos}
           FROM produto p {notas} WHERE {FORA_AS_APAGADAS} (?1 OR p.ativo = 1) {filtro}
          ORDER BY {ordem} p.nome_normalizado, p.codigo, p.id"
    );
    let mut consulta = conn.prepare_cached(&sql)?;
    let ids = serde_json::to_string(&achadas.keys().collect::<Vec<_>>())?;
    let mut linhas =
        if termos.is_empty() { consulta.query([d.inativas])? } else { consulta.query(params![d.inativas, ids])? };
    let mut fora = 0;
    let mut lista = Vec::new();
    let mut nota_unica = HashMap::new();
    let mut ja_vistas = 0;
    let mut total_filtrado = 0;
    while let Some(l) = linhas.next()? {
        let saldo: i64 = l.get(4)?;
        let manual = l.get::<_, bool>(1)?;
        let controla_estoque = estoque && l.get::<_, bool>(2)?;
        let sem = controla_estoque && saldo <= 0;
        let minimo = controla_estoque && saldo > 0 && saldo <= l.get(3)?;
        // A peça entra uma vez, mesmo se couber em vários grupos e a lista ocupar várias páginas.
        let grupo = o.grupos.iter().position(|g| match g {
            Grupo::Manual => manual,
            Grupo::Minimo => minimo,
            Grupo::Sem => sem,
        });
        let passa = if separar {
            grupo.is_some()
        } else {
            manual && (!estoque || o.sem_estoque && sem || o.no_minimo && minimo)
        };
        if !passa {
            fora += 1;
            continue;
        }
        total_filtrado += 1;
        // Na lista simples basta guardar esta parte, mesmo num cadastro grande.
        if !separar && !blocos && termos.is_empty() && lista.len() > limite {
            continue;
        }
        let id: String = l.get(0)?;
        if o.vistas.contains(&id) {
            ja_vistas += 1;
            if !blocos {
                continue;
            }
        }
        let achada = achadas.remove(&id).unwrap_or_else(|| Achada::recente(id));
        let mut p = NaLista {
            achada,
            grupo,
            dia: String::new(),
            chave: String::new(),
            nota: String::new(),
            emissao: String::new(),
            instante: 0,
        };
        if blocos {
            p.dia = l.get::<_, Option<String>>(5)?.unwrap_or_default();
            p.instante = l.get::<_, Option<i64>>(10)?.unwrap_or_default();
            if let Some(chave) = l.get(6)? {
                p.chave = chave;
                p.nota = "XML".to_owned();
                let numero: String = l.get(7)?;
                if !numero.is_empty() {
                    p.nota.push_str(&format!(" nº {numero}"));
                }
                let fornecedor: String = l.get(8)?;
                if !fornecedor.is_empty() {
                    p.nota.push_str(&format!(" · {fornecedor}"));
                }
                p.emissao = data_curta(&l.get::<_, String>(9)?);
            }
            let unica = nota_unica.entry((grupo, p.dia.clone())).or_insert_with(|| p.chave.clone());
            if *unica != p.chave {
                unica.clear();
            }
        }
        lista.push(p);
    }
    // A chave identifica a nota, mas não diz qual chegou por último. Cada bloco conserva o A-Z do SQL.
    if o.ordem == "entrada" {
        if separar {
            lista.sort_by_key(|p| p.grupo);
        }
        for grupo in lista.chunk_by_mut(|a, b| a.grupo == b.grupo && a.dia == b.dia && a.chave == b.chave) {
            let ultimo = grupo.iter().map(|p| p.instante).max().unwrap_or_default();
            for p in grupo {
                p.instante = ultimo;
            }
        }
        lista.sort_by_key(|p| std::cmp::Reverse(p.instante));
    }
    // Ordenação estável: o código inteiro continua primeiro, inclusive com as duas ordens ligadas.
    lista.sort_by_key(|p| (p.grupo, p.achada.nivel != 0));
    if blocos {
        lista.retain(|p| !o.vistas.contains(&p.achada.id));
    }
    let tem_mais = lista.len() > limite;
    lista.truncate(limite);
    let mut carros = carros_das_pecas(conn, &lista.iter().map(|p| p.achada.id.as_str()).collect::<Vec<_>>())?;
    let (hoje, ontem): (String, String) =
        conn.query_row("SELECT date('now','localtime'), date('now','localtime','-1 day')", [], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })?;
    let mut rotulos = HashMap::new();
    let mut grupos = HashMap::new();
    let escolhidas = lista
        .into_iter()
        .map(|p| {
            if let Some(i) = p.grupo {
                grupos.insert(p.achada.id.clone(), o.grupos[i].rotulo());
            }
            if blocos {
                let dia = if p.dia == hoje {
                    "Hoje".to_owned()
                } else if p.dia == ontem {
                    "Ontem".to_owned()
                } else {
                    data_curta(&p.dia)
                };
                let uma_nota = !nota_unica[&(p.grupo, p.dia)].is_empty();
                let bloco = match o.ordem.as_str() {
                    "entrada" if p.nota.is_empty() => format!("Mudadas à mão · {}", dia.to_lowercase()),
                    "entrada" if p.nota == "XML" && p.emissao.is_empty() => format!("XML · {}", dia.to_lowercase()),
                    "entrada" if p.emissao.is_empty() => p.nota.clone(),
                    "entrada" if uma_nota => {
                        format!("{dia} · XML de {}{}", p.emissao, p.nota.trim_start_matches("XML"))
                    }
                    "entrada" => format!("{} · {}", p.nota, p.emissao),
                    "dia" if uma_nota && !p.emissao.is_empty() => {
                        format!("{dia} · XML de {}", p.emissao)
                    }
                    _ => dia,
                };
                rotulos.insert(p.achada.id.clone(), (bloco, p.nota));
            }
            let c = carros.remove(&p.achada.id).unwrap_or_default();
            (p.achada, c)
        })
        .collect();
    let mut itens = montar(conn, escolhidas, &compacto, &termos)?;
    for p in &mut itens {
        if let Some((bloco, nota)) = rotulos.remove(&p.id) {
            p.bloco = bloco;
            if o.ordem == "ambos" {
                p.entrada = nota;
            }
        }
        if let Some((grupo, nome)) = grupos.remove(&p.id) {
            p.grupo = grupo.to_owned();
            p.bloco = if p.bloco.is_empty() { nome.to_owned() } else { format!("{nome} · {}", p.bloco) };
        }
    }
    let vistas = if separar { ja_vistas } else { o.vistas.len() };
    Ok(serde_json::json!({
        "total": total_guardado(conn, d.inativas)?, "totalFiltrado": total_filtrado, "foraDosFiltros": fora,
        "lidas": vistas + itens.len(), "temMais": tem_mais, "itens": itens,
    }))
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos da busca de peças e do leitor de código de barras (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde_json::{json, Value};

    use crate::busca;
    use crate::despacho::{ler, BuscaProdutos, Classe, Comando, Pedido};
    use crate::erro::Resultado;

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "produtos_buscar", classe: Classe::Leitura, funcao: produtos_buscar },
        Comando { nome: "produto_por_codigo", classe: Classe::Leitura, funcao: produto_por_codigo },
    ];

    fn produtos_buscar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        if dados["contadores"].as_bool() == Some(true) {
            return busca::contadores(p.conn, dados["inativas"] == true, dados["versao"].as_i64());
        }
        if let Some(opcoes) = dados.get("organizacao") {
            // Classificação, estoque e preço são do mesmo instante, mesmo com a troca rodando.
            // A busca direta de Peças também é só leitura, sem reservar uma gravação.
            let leitura = p
                .conn
                .is_autocommit()
                .then(|| rusqlite::Transaction::new_unchecked(p.conn, rusqlite::TransactionBehavior::Deferred))
                .transpose()?;
            let resposta = busca::organizar(p.conn, ler(opcoes.clone())?, ler(dados)?)?;
            if let Some(tx) = leitura {
                tx.commit()?;
            }
            return Ok(resposta);
        }
        let d: BuscaProdutos = ler(dados)?;
        // R-2: a lista contínua de Peças manda as `lidas` como deslocamento e a
        // chave da última linha vista (`continuar`); as outras telas, nenhum.
        let pagina = busca::buscar_parte(
            p.conn,
            &d.texto,
            d.inativas,
            d.limite.unwrap_or(200),
            d.deslocamento.unwrap_or(0),
            d.continuar.as_deref().unwrap_or(""),
        )?;
        Ok(serde_json::to_value(pagina)?)
    }

    fn produto_por_codigo(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        // Leitor de código de barras: só o código exato, e só se for
        // de uma peça. Duas ou mais com o mesmo código: a tela mostra
        // as peças e a pessoa escolhe (nunca entra uma sozinha).
        let d: BuscaProdutos = ler(dados)?;
        // Peças com este código que ainda esperam a confirmação do
        // distribuidor não entram sozinhas. Se houver mais de uma opção,
        // mostrar também as pendentes para não vender a ficha errada.
        let esperando = busca::esperando_pelo_codigo(p.conn, &d.texto)?;
        let lista = if esperando == 0 {
            busca::pelo_codigo_exato(p.conn, &d.texto)?
        } else {
            let mut opcoes = busca::opcoes_do_leitor(p.conn, &d.texto, true)?;
            if opcoes.len() == 1 && !opcoes[0].codigo_exato {
                opcoes.clear();
            }
            opcoes
        };
        Ok(match lista.as_slice() {
            [p] => json!({ "id": p.id, "repetidos": 1, "esperando": esperando }),
            [] => json!({ "id": null, "repetidos": 0, "esperando": esperando }),
            varias => {
                json!({ "id": null, "repetidos": varias.len(), "opcoes": varias, "esperando": esperando })
            }
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::{pessoas, produtos, usuarios};

    #[test]
    fn rev_filtros_saldos_e_preco_conferem_com_a_lista() {
        let v = Vitrine::nova();
        let c = &v.b.conn;
        let negativo = v.peca("Filtro negativo", |_| {});
        let manual = |f: &mut produtos::ProdutoFicha| {
            f.precos[0].preco = "24,90".into();
            f.precos[0].digitado = Some("preco".into());
        };
        let minimo = v.peca("Filtro baixo", |f| {
            f.estoque_minimo = "2".into();
            manual(f);
        });
        let sem = v.peca("Filtro sem mínimo", |_| {});
        let zero = v.peca("Filtro zerado", |_| {});
        let inativa = v.peca("Filtro inativo", |f| f.ativo = false);
        let servico = v.peca("Trocar filtro", |f| {
            f.tipo = "servico".into();
            manual(f);
        });
        v.codigo_do_fornecedor(&v.hidraflux, &minimo, "FOR-721");
        for (id, q) in [(&negativo, -500), (&minimo, 2000), (&sem, 1000)] {
            c.execute(
                "INSERT INTO estoque_movimento (id,produto_id,quantidade,tipo,dispositivo,criado_em)
                       VALUES (?1,?1,?2,'inicial','a',datetime('now'))",
                params![id, q],
            )
            .unwrap();
        }
        let r = organizar(c, Organizacao { no_minimo: true, ..Default::default() }, Default::default()).unwrap();
        assert_eq!(r["itens"][0]["codigoFornecedor"], "FOR-721");
        assert_eq!(r["itens"][0]["preco"], "24,90");
        assert_eq!(r["itens"][0]["precoManual"], true);
        let lista = |inativas, manual, baixo, falta, texto: &str| {
            let r = organizar(
                c,
                Organizacao {
                    preco_manual: manual,
                    no_minimo: baixo,
                    sem_estoque: falta,
                    ordem: "az".into(),
                    ..Default::default()
                },
                crate::despacho::BuscaProdutos { inativas, texto: texto.into(), ..Default::default() },
            )
            .unwrap();
            let itens = r["itens"].as_array().unwrap();
            assert_eq!(r["totalFiltrado"], itens.len());
            itens.iter().map(|p| p["id"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
        };
        for tudo in [false, true] {
            let n = contadores(c, tudo, None).unwrap();
            let mut faltam = vec![negativo.clone(), zero.clone()];
            if tudo {
                faltam.insert(0, inativa.clone());
            }
            assert_eq!(n["semEstoque"], faltam.len());
            assert_eq!(lista(tudo, false, false, true, ""), faltam);
            assert_eq!(n["noMinimo"], 1);
            assert_eq!(lista(tudo, false, true, false, ""), [minimo.clone()]);
            assert_eq!(n["precoManual"], 2);
            assert_eq!(lista(tudo, true, false, false, ""), [minimo.clone(), servico.clone()]);
            faltam.insert(0, minimo.clone());
            assert_eq!(lista(tudo, false, true, true, "filtro"), faltam);
            assert_eq!(lista(tudo, true, true, true, "filtro"), [minimo.clone()]);
        }
        let versao = contadores(c, false, None).unwrap()["versao"].as_i64();
        c.execute("UPDATE estoque_movimento SET quantidade = 0 WHERE produto_id=?1", [&sem]).unwrap();
        assert_eq!(contadores(c, false, versao).unwrap()["semEstoque"], 3);
    }

    #[test]
    fn rev_filtros_importacao_sem_numero_nao_e_mudanca_a_mao() {
        let v = Vitrine::nova();
        let c = &v.b.conn;
        let id = v.peca("Lona", |_| {});
        crate::auditoria::registrar(
            c,
            &v.b.dispositivo,
            Some(&v.u),
            "produto.importar",
            "produto",
            &id,
            &["Cadastrada pelo XML de uma nota de compra".into()],
        )
        .unwrap();
        let ler = |ordem: &str| {
            organizar(c, Organizacao { ordem: ordem.into(), ..Default::default() }, Default::default()).unwrap()
        };
        assert_eq!(ler("entrada")["itens"][0]["bloco"], "XML · hoje");
        assert_eq!(ler("ambos")["itens"][0]["entrada"], "XML");
        c.execute("UPDATE produto SET atualizado_em='2099-02-10T12:00:00Z' WHERE id=?1", [&id]).unwrap();
        assert_eq!(ler("entrada")["itens"][0]["bloco"], "Mudadas à mão · 10/02/99");
    }

    #[test]
    fn rev_filtros_entrada_mais_nova_primeiro_e_nota_unica() {
        let v = Vitrine::nova();
        let c = &v.b.conn;
        for (nome, chave, numero, hora) in
            [("Filtro", "a", "456", "08"), ("Zapata", "z", "4521", "15"), ("Anel", "z", "4521", "15")]
        {
            let id = v.peca(nome, |_| {});
            c.execute("UPDATE produto SET atualizado_em=datetime('now','-2 days') WHERE id=?1", [&id]).unwrap();
            c.execute(
                "INSERT INTO xml_pendencia_identificacao
                 (id,produto_id,situacao,chave_nfe,numero_nfe,fornecedor_nome,emissao_nfe,resolvido_em)
                 VALUES (?1,?1,'resolvida',?2,?3,'Bosch','2026-12-20',
                         datetime(date('now','localtime') || ' ' || ?4 || ':00:00','utc'))",
                params![id, chave, numero, hora],
            )
            .unwrap();
        }
        let ler = |ordem: &str| {
            organizar(c, Organizacao { ordem: ordem.into(), ..Default::default() }, Default::default()).unwrap()
        };
        let r = ler("entrada");
        assert_eq!(r["itens"][0]["nome"], "Anel");
        assert_eq!(r["itens"][1]["nome"], "Zapata");
        assert_eq!(r["itens"][2]["nome"], "Filtro");
        assert_eq!(ler("dia")["itens"][0]["bloco"], "Hoje");
        assert_eq!(ler("ambos")["itens"][0]["entrada"], "XML nº 4521 · Bosch");
        c.execute("DELETE FROM xml_pendencia_identificacao WHERE chave_nfe='a'", []).unwrap();
        assert_eq!(ler("dia")["itens"][0]["bloco"], "Hoje · XML de 20/12/26");
        assert_eq!(ler("entrada")["itens"][0]["bloco"], "Hoje · XML de 20/12/26 nº 4521 · Bosch");
    }

    #[test]
    fn rev_filtros_tempo_de_filtro_e_continuacao() {
        for n in [1800, 20000] {
            let b = Banco::em_memoria().unwrap();
            let c = &b.conn;
            c.execute_batch(&format!(
                "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<{n})
                 INSERT INTO produto (id,codigo,nome,nome_normalizado,busca,codigos,estoque_minimo,criado_em,atualizado_em,dispositivo)
                 SELECT i, printf('A%05d',i), 'Filtro '||i, 'filtro '||i, 'filtro '||i, ' a'||i||' ', 2000,
                        datetime('now'),datetime('now','-'||(i%4)||' days'),'a' FROM n;
                 INSERT INTO produto_preco (produto_id,tabela,preco,protegido) SELECT id,1,400,id%7=0 FROM produto;
                 INSERT INTO estoque_movimento (id,produto_id,quantidade,tipo,dispositivo,criado_em)
                 SELECT id,id,(id%5-1)*1000,'inicial','a',datetime('now') FROM produto;
                 INSERT INTO compra (id,numero,emissao,situacao,criado_em,lancada_em,dispositivo)
                 VALUES ('nf','4521','2026-12-20','lancada',datetime('now'),datetime('now'),'a');
                 INSERT INTO compra_item (id,compra_id,ordem,produto_id,quantidade,valor_produtos,acao)
                 SELECT id,'nf',rowid,id,1000,400,'ligar' FROM produto WHERE id%3=0;"
            )).unwrap();
            let inicio = std::time::Instant::now();
            let r = contadores(c, false, None).unwrap();
            eprintln!("{n} contagem {:?} {r}", inicio.elapsed());
            assert_eq!(r["noMinimo"], 2 * n / 5);
            assert_eq!(r["semEstoque"], 2 * n / 5);
            for ordem in ["recente", "entrada"] {
                let mut vistas = std::collections::HashSet::new();
                for parte in 1..=4 {
                    let o = Organizacao {
                        ordem: ordem.into(),
                        no_minimo: true,
                        sem_estoque: true,
                        vistas: vistas.clone(),
                        ..Default::default()
                    };
                    let inicio = std::time::Instant::now();
                    let r = organizar(c, o, Default::default()).unwrap();
                    eprintln!("{n} {ordem} parte {parte} {:?}", inicio.elapsed());
                    assert_eq!(r["totalFiltrado"], 4 * n / 5);
                    for p in r["itens"].as_array().unwrap() {
                        assert!(vistas.insert(p["id"].as_str().unwrap().to_owned()));
                    }
                    assert_eq!(vistas.len(), parte * 100);
                }
            }
        }
    }

    #[test]
    fn org_pecas_contadores_e_ordens_com_1800() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        c.execute_batch(
            "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<1800)
             INSERT INTO produto (id,codigo,nome,nome_normalizado,busca,codigos,estoque_minimo,ativo,tipo,criado_em,atualizado_em,dispositivo)
             SELECT i, printf('A%04d',i), printf('Peça %04d',1801-i), printf('peca %04d',1801-i), 'peca a'||printf('%04d',i),
                    ' a'||printf('%04d',i)||' ', 2000, i%11<>0, CASE WHEN i%23=0 THEN 'servico' ELSE 'produto' END,
                    datetime('now'),datetime('now','-'||(i%4)||' days'),'a' FROM n;
             INSERT INTO produto_preco (produto_id,tabela,preco,protegido) SELECT id,2,400,id%7=0 FROM produto;
             INSERT INTO estoque_movimento (id,produto_id,quantidade,tipo,dispositivo,criado_em)
             SELECT id,id,(id%5-1)*1000,'inicial','a',datetime('now') FROM produto WHERE tipo <> 'servico';
             -- Mesmo instante do último cadastro, mesmo se o preparo da massa virar o segundo.
             INSERT INTO compra (id,numero,emissao,situacao,criado_em,lancada_em,dispositivo)
             SELECT 'nf','4521','2026-12-20','lancada',MAX(atualizado_em),MAX(atualizado_em),'a' FROM produto;
             INSERT INTO compra_item (id,compra_id,ordem,produto_id,quantidade,valor_produtos,acao)
             SELECT id,'nf',rowid,id,1000,400,'ligar' FROM produto WHERE id%3=0;"
        ).unwrap();
        for inativas in [false, true] {
            let inicio = std::time::Instant::now();
            let n = contadores(c, inativas, None).unwrap();
            eprintln!("1.800 contadores {:?}", inicio.elapsed());
            let (manual, baixo, zero): (i64, i64, i64) = c.query_row(
                "SELECT SUM(pp.protegido), SUM(m.quantidade>0 AND m.quantidade<=p.estoque_minimo), SUM(m.quantidade<=0)
                   FROM produto p LEFT JOIN estoque_movimento m ON m.produto_id=p.id
                   JOIN produto_preco pp ON pp.produto_id=p.id WHERE ?1 OR p.ativo=1",
                [inativas], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?))).unwrap();
            assert_eq!(n["precoManual"], manual);
            assert_eq!(n["noMinimo"], baixo);
            assert_eq!(n["semEstoque"], zero);
            assert!(contadores(c, inativas, n["versao"].as_i64()).unwrap()["noMinimo"].is_null());
            for ordem in ["recente", "az", "dia", "entrada", "ambos"] {
                let inicio = std::time::Instant::now();
                let dados = || crate::despacho::BuscaProdutos { inativas, ..Default::default() };
                let mut o =
                    Organizacao { ordem: ordem.into(), no_minimo: true, sem_estoque: true, ..Default::default() };
                let r = organizar(c, o, dados()).unwrap();
                eprintln!("1.800 {ordem} {:?}", inicio.elapsed());
                assert_eq!(r["totalFiltrado"], baixo + zero);
                assert_eq!(r["itens"].as_array().unwrap().len(), 100);
                if ordem == "entrada" {
                    assert!(r["itens"][0]["bloco"].as_str().unwrap().starts_with("Mudadas à mão"));
                }
                if ordem == "az" {
                    assert!(r["itens"][0]["nome"].as_str().unwrap().starts_with("Peça 000"));
                }
                o = Organizacao { ordem: ordem.into(), preco_manual: true, ..Default::default() };
                let r = organizar(c, o, dados()).unwrap();
                assert_eq!(r["totalFiltrado"], manual);
                assert!(r["itens"].as_array().unwrap().iter().all(|p| p["precoManual"] == true));
            }
        }
    }

    #[test]
    fn org_pecas_continuacao_edicao_xml_e_codigo_exato() {
        let v = Vitrine::nova();
        let c = &v.b.conn;
        let a = v.peca("Filtro de óleo", |f| f.codigo_original = "WD120".into());
        let b = v.peca("Filtro WD120 diesel", |_| {});
        let z = v.peca("Filtro WD120 ar", |_| {});
        c.execute(
            "INSERT INTO xml_pendencia_identificacao
            (id,produto_id,situacao,numero_nfe,fornecedor_nome,emissao_nfe,resolvido_em)
            VALUES ('x',?1,'resolvida','4521','Bosch','2026-12-20',strftime('%Y-%m-%dT%H:%M:%SZ','now'))",
            [&b],
        )
        .unwrap();
        let busca = |ordem: &str, texto: &str, vistas: std::collections::HashSet<String>| {
            organizar(
                c,
                Organizacao { ordem: ordem.into(), vistas, ..Default::default() },
                crate::despacho::BuscaProdutos { texto: texto.into(), limite: Some(1), ..Default::default() },
            )
            .unwrap()
        };
        let mut vistas = std::collections::HashSet::from([a.clone(), z.clone()]);
        let p = |ordem| busca(ordem, "", vistas.clone())["itens"][0].clone();
        assert_eq!(p("entrada")["bloco"], "XML nº 4521 · Bosch · 20/12/26");
        assert_eq!(p("ambos")["entrada"], "XML nº 4521 · Bosch");
        for ordem in ["recente", "az", "dia", "entrada", "ambos"] {
            vistas.clear();
            let r = busca(ordem, "WD120", vistas.clone());
            assert_eq!(r["itens"][0]["id"], a);
            for i in 0..3 {
                let r = busca(ordem, "", vistas.clone());
                assert!(vistas.insert(r["itens"][0]["id"].as_str().unwrap().to_owned()));
                assert_eq!(r["temMais"], i < 2);
                c.execute(
                    "UPDATE produto SET atualizado_em=datetime('now','+2 days'), nome_normalizado='aaa' WHERE id=?1",
                    [if i == 0 { &z } else { &a }],
                )
                .unwrap();
            }
            assert!(vistas.contains(&a) && vistas.contains(&b) && vistas.contains(&z));
        }
        let r = organizar(
            c,
            Organizacao { no_minimo: true, ..Default::default() },
            crate::despacho::BuscaProdutos { texto: "filtro".into(), ..Default::default() },
        )
        .unwrap();
        assert_eq!(r["foraDosFiltros"], 3);
        assert_eq!(r["totalFiltrado"], 0);
    }

    #[test]
    fn pec04_ano_no_codigo_de_fora_e_no_comeco_do_original() {
        let v = Vitrine::nova();
        let primeira = v.peca("Filtro", |_| {});
        let segunda = v.peca("Correia", |_| {});
        let terceira = v.peca("Rolamento", |p| p.codigo_original = "20150".into());
        v.codigo_do_fornecedor(&v.hidraflux, &primeira, "2015");
        v.codigo_antigo(&segunda, "2016");
        let achados = v.ids("2015");
        assert_eq!((achados.contains(&terceira), achados.contains(&primeira)), (true, true));
        assert_eq!(v.ids("2016"), [segunda.clone()]);
        assert_eq!(pelo_codigo_exato(&v.b.conn, "2015").unwrap()[0].id, primeira);
        assert_eq!(pelo_codigo_exato(&v.b.conn, "2016").unwrap()[0].id, segunda);
        assert!(v.ids("Filtro 2021").is_empty());
    }

    #[test]
    fn acha_pelo_codigo_do_fornecedor() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let d = &b.dispositivo;
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Óleo 5W30 sintético".into();
        f.custo = "30".into();
        let p = produtos::salvar(c, d, &u, &f).unwrap();
        let mut forn = pessoas::ficha_nova(c, "fornecedor").unwrap();
        forn.nome = "Distribuidora Dayco Brasil".into();
        let forn = pessoas::salvar(c, d, &u, &forn).unwrap();
        c.execute(
            "INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, atualizado_em)
             VALUES (?1, 'dy5530', 'DY-5530', ?2, '2026-10-15')",
            [&forn, &p],
        )
        .unwrap();

        let r = buscar(c, "DY 5530", false, 10).unwrap();
        assert_eq!(r.len(), 1);
        assert!(r[0].codigo_exato);
        assert_eq!(r[0].achou, "Fornecedor · Distribuidora Dayco");
        // pelo nome, sem acento e sem balão
        let r = buscar(c, "oleo 5w30", false, 10).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].achou, "");
        // O prefixo local já sai confirmado. Não confundir com o código do fornecedor.
        let interno = &r[0].codigo;
        assert!(!interno.is_empty());
        for consulta in [interno.clone(), interno.replace('-', "")] {
            let r = buscar(c, &consulta, false, 10).unwrap();
            assert_eq!(r[0].id, p);
            assert!(r[0].codigo_exato);
            assert_eq!(r[0].achou, "Cód. interno");
        }
    }

    // -----------------------------------------------------------------------
    // 0.9.18 — busca por código em qualquer ordem, por prefixo, e sem casar
    // termo curto no meio de palavra (capturas do dono, base de 3.598 peças).
    // -----------------------------------------------------------------------

    struct Vitrine {
        b: Banco,
        u: String,
        hidraflux: String,
    }

    impl Vitrine {
        fn nova() -> Vitrine {
            let b = Banco::em_memoria().unwrap();
            // Este caixa distribui os códigos: as peças saem com código interno.
            crate::faixas::assumir(&b.conn).unwrap();
            let u = usuarios::criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap().id;
            let mut forn = pessoas::ficha_nova(&b.conn, "fornecedor").unwrap();
            forn.nome = "HIDRAFLUX INDUSTRIAL LTDA".into();
            let hidraflux = pessoas::salvar(&b.conn, &b.dispositivo, &u, &forn).unwrap();
            Vitrine { b, u, hidraflux }
        }

        fn peca(&self, nome: &str, ajuste: impl FnOnce(&mut produtos::ProdutoFicha)) -> String {
            let mut f = produtos::ficha_nova(&self.b.conn).unwrap();
            f.nome = nome.into();
            f.custo = "10".into();
            ajuste(&mut f);
            produtos::salvar(&self.b.conn, &self.b.dispositivo, &self.u, &f).unwrap()
        }

        fn fornecedor(&self, nome: &str) -> String {
            let mut forn = pessoas::ficha_nova(&self.b.conn, "fornecedor").unwrap();
            forn.nome = nome.into();
            pessoas::salvar(&self.b.conn, &self.b.dispositivo, &self.u, &forn).unwrap()
        }

        /// Código que o fornecedor usa para a peça (como a compra grava).
        fn codigo_do_fornecedor(&self, fornecedor: &str, produto: &str, codigo: &str) {
            self.b
                .conn
                .execute(
                    "INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, atualizado_em)
                     VALUES (?1, ?2, ?3, ?4, '2026-10-15')",
                    [fornecedor, &texto::compactar(codigo), codigo, produto],
                )
                .unwrap();
        }

        /// Código que a peça já teve (etiqueta velha).
        fn codigo_antigo(&self, produto: &str, codigo: &str) {
            self.b
                .conn
                .execute(
                    "INSERT INTO produto_codigo_antigo (codigo, produto_id, codigo_compacto, trocado_em)
                     VALUES (?1, ?2, ?3, '2026-10-15')",
                    [codigo, produto, &texto::compactar(codigo)],
                )
                .unwrap();
        }

        fn ids(&self, texto: &str) -> Vec<String> {
            buscar(&self.b.conn, texto, false, 50).unwrap().into_iter().map(|p| p.id).collect()
        }

        fn nomes(&self, texto: &str) -> Vec<String> {
            buscar(&self.b.conn, texto, false, 50).unwrap().into_iter().map(|p| p.nome).collect()
        }

        fn primeira(&self, texto: &str) -> ProdutoResumo {
            buscar(&self.b.conn, texto, false, 50)
                .unwrap()
                .into_iter()
                .next()
                .unwrap_or_else(|| panic!("{texto}: nada"))
        }
    }

    /// As peças das seis capturas: o terminal (código do fornecedor TCF-01),
    /// uma válvula com código de fornecedor que começa com RG-08, e as cinco
    /// peças que apareciam em "rg 08" sem relação nenhuma ("rg" no meio de
    /// "cargo", "descarga", "emergencia", "02530brg"; "08" no meio de números).
    struct Capturas {
        v: Vitrine,
        terminal: String,
        valvula: String,
        sem_relacao: Vec<String>,
    }

    fn capturas() -> Capturas {
        let v = Vitrine::nova();
        // O prefixo aleatório do caixa pode conter os próprios termos pesquisados, como “36”.
        let cadastrar = |codigo: &str, nome: &str, original: &str| {
            v.peca(nome, |f| {
                f.codigo = codigo.into();
                f.codigo_original = original.into();
            })
        };
        let terminal = cadastrar("VITA", "TERMINAL FG 3/4\" UNF 20 FIOS X 3/8\"", "");
        v.codigo_do_fornecedor(&v.hidraflux, &terminal, "TCF-01");
        let valvula = cadastrar("VITB", "VALVULA REGULADORA DE AR", "");
        v.codigo_do_fornecedor(&v.hidraflux, &valvula, "RG-0815");
        let sem_relacao = vec![
            cadastrar("VITC", "02530BRG RETENTOR CAIXA MUDANCA - SAB", "2108"),
            cadastrar("VITD", "FR99285 JOGO REPARO VALVULA DESCARGA RAPIDA - AMX", "40812"),
            cadastrar("VITE", "FR99375 JOGO REPARO VALVULA DESCARGA - AMX", "50813"),
            cadastrar("VITF", "RELE PISCA EMERGENCIA OU ALTERNADO 24V 5T", "70815"),
            cadastrar("VITG", "TECFIL AS836 AR FORD CARGO 1114 / 1117 - TEG129620A", "90817"),
        ];
        Capturas { v, terminal, valvula, sem_relacao }
    }

    /// Mostra o que cada consulta das capturas acha (para o relatório):
    /// `cargo test -p rustinho-nucleo --lib busca::testes::mostrar_capturas -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn mostrar_capturas() {
        let c = capturas();
        for texto in ["TCF", "TCF 01", "01 TCF", "rg08", "rg-08", "rg 08", "08", "terminal tcf", "carg"] {
            let r = buscar(&c.v.b.conn, texto, false, 50).unwrap();
            println!("{texto:?} → {} peça(s)", r.len());
            for p in r {
                println!("    {} | exata={} | balão={:?}", p.nome, p.codigo_exato, p.achou);
            }
        }
    }

    /// Capturas 1 a 3: "TCF" e "01 TCF" não achavam nada; só "TCF 01" achava.
    #[test]
    fn captura_tcf_em_qualquer_ordem_e_por_prefixo() {
        let c = capturas();
        for texto in ["TCF", "tcf", "TCF 01", "01 TCF", "tcf-01", "TCF01", "01 tcf", "tcf 0"] {
            assert_eq!(c.v.ids(texto), vec![c.terminal.clone()], "{texto}");
        }
        // Exata só com o código inteiro; prefixo e ordem trocada não são "exata".
        assert!(c.v.primeira("TCF 01").codigo_exato);
        assert!(!c.v.primeira("TCF").codigo_exato);
        assert!(!c.v.primeira("01 TCF").codigo_exato);
        // O balão diz por qual código achou, também no prefixo e na ordem trocada.
        for texto in ["TCF 01", "TCF", "01 TCF"] {
            assert_eq!(c.v.primeira(texto).achou, "Fornecedor · HIDRAFLUX INDUSTRIAL", "{texto}");
        }
    }

    /// Capturas 4 a 6: "rg08" e "rg-08" não achavam nada e "rg 08" achava 5
    /// peças sem relação. As três escritas agora dão o mesmo resultado.
    #[test]
    fn captura_rg08_coerente_e_sem_falsos_positivos() {
        let c = capturas();
        for texto in ["rg08", "rg-08", "rg 08", "RG 08", "RG-08", "rg"] {
            let achou = c.v.ids(texto);
            assert_eq!(achou, vec![c.valvula.clone()], "{texto}: {:?}", c.v.nomes(texto));
            for id in &c.sem_relacao {
                assert!(!achou.contains(id), "{texto}");
            }
        }
        assert_eq!(c.v.primeira("rg 08").achou, "Fornecedor · HIDRAFLUX INDUSTRIAL");
    }

    /// Termo curto (1 ou 2 letras/números) só casa no começo de palavra ou numa
    /// fronteira letra↔número/pontuação; termo de 3 ou mais pode casar no meio,
    /// mas fica depois dos que casam no começo.
    #[test]
    fn termo_curto_nao_casa_no_meio_da_palavra() {
        let c = capturas();
        // "08": só na fronteira de "RG-0815"; não no meio de 2108, 40812...
        assert_eq!(c.v.ids("08"), vec![c.valvula.clone()], "{:?}", c.v.nomes("08"));
        // "ar": palavra inteira; não no meio de "cargo", "reparo", "descarga".
        assert_eq!(
            c.v.nomes("ar"),
            ["TECFIL AS836 AR FORD CARGO 1114 / 1117 - TEG129620A", "VALVULA REGULADORA DE AR"]
        );
        // "36" está no meio de "836": não casa.
        assert!(c.v.ids("36").is_empty(), "{:?}", c.v.nomes("36"));
        // O mesmo termo no início do trecho numérico do código deve continuar encontrando a peça.
        let controle = c.v.peca("CONTROLE", |f| f.codigo = "C36ZZZZZZZZZZ-0001".into());
        assert_eq!(c.v.ids("36"), vec![controle]);
        // "836" e "129620": fronteira letra→número em "as836" e "teg129620a".
        assert_eq!(c.v.nomes("836"), ["TECFIL AS836 AR FORD CARGO 1114 / 1117 - TEG129620A"]);
        assert_eq!(c.v.nomes("129620"), ["TECFIL AS836 AR FORD CARGO 1114 / 1117 - TEG129620A"]);
        // Quatro letras casam no meio, depois de quem casa no começo.
        assert_eq!(
            c.v.nomes("carg"),
            [
                "TECFIL AS836 AR FORD CARGO 1114 / 1117 - TEG129620A",
                "FR99285 JOGO REPARO VALVULA DESCARGA RAPIDA - AMX",
                "FR99375 JOGO REPARO VALVULA DESCARGA - AMX",
            ]
        );
        // "brg" começa depois dos números de "02530BRG" (fronteira número→letra).
        assert_eq!(c.v.nomes("brg"), ["02530BRG RETENTOR CAIXA MUDANCA - SAB"]);
    }

    /// Termos de campos diferentes juntos: nome + código do fornecedor.
    #[test]
    fn termos_misturados_entre_campos() {
        let c = capturas();
        for texto in ["terminal tcf", "tcf terminal", "terminal 01 tcf", "unf tcf-01", "valvula rg", "reguladora 0815"]
        {
            let achou = c.v.ids(texto);
            assert_eq!(achou.len(), 1, "{texto}: {:?}", c.v.nomes(texto));
        }
        assert_eq!(c.v.ids("terminal tcf"), vec![c.terminal.clone()]);
        assert_eq!(c.v.ids("valvula rg"), vec![c.valvula.clone()]);
        // Todos os termos têm que casar em algum campo.
        assert!(c.v.ids("terminal rg08").is_empty());
        assert!(c.v.ids("valvula tcf").is_empty());
    }

    /// Ordem: código exato > prefixo de código / todos os termos no mesmo
    /// código > nome começando pelo 1º termo > todos os termos no começo de
    /// palavra > casamento no meio de palavra. Inativa depois da ativa.
    #[test]
    fn ordem_de_relevancia() {
        let v = Vitrine::nova();
        let p5 = v.peca("BUCHA XABC12", |_| {});
        let p4 = v.peca("BUCHA ABC12", |_| {});
        let p3 = v.peca("ABC12 BUCHA", |_| {});
        let p2 = v.peca("COXIM CAMBIO", |f| f.codigo_original = "ABC12X".into());
        let p1 = v.peca("SUPORTE MOTOR", |_| {});
        v.codigo_do_fornecedor(&v.hidraflux, &p1, "ABC-12");
        let inativa = v.peca("ABC12 INATIVA", |f| f.ativo = false);
        let _fora = v.peca("ABC BUCHA 12", |_| {});

        assert_eq!(v.ids("abc12"), vec![p1.clone(), p2.clone(), p3.clone(), p4.clone(), p5.clone()]);
        assert_eq!(v.ids("ABC-12"), v.ids("abc12"));
        let r = buscar(&v.b.conn, "abc12", true, 50).unwrap();
        let ids: Vec<&str> = r.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, [&p1, &p2, &p3, &inativa, &p4, &p5].map(String::as_str));
        assert!(r[0].codigo_exato);
        assert!(r[1..].iter().all(|p| !p.codigo_exato));
        assert_eq!(r[1].achou, "Cód. original");
        // Qualquer ordem dos termos acha as mesmas; a ordem dos resultados
        // segue o nome que começa pelo primeiro termo.
        assert_eq!(v.ids("bucha abc12"), vec![p4.clone(), p3.clone(), p5.clone()]);
        assert_eq!(v.ids("abc12 bucha"), vec![p3.clone(), p4.clone(), p5.clone()]);
        // Limite.
        assert_eq!(buscar(&v.b.conn, "abc12", false, 2).unwrap().len(), 2);

        // Com 1 ou 2 letras, o começo de um código não passa à frente do nome
        // (quem digita "pa" quer ver as pastilhas); com 3 ou com número, passa.
        let pastilha = v.peca("PASTILHA DIANTEIRA", |_| {});
        let disco = v.peca("DISCO DE FREIO", |f| f.codigo_original = "PA6264".into());
        assert_eq!(v.ids("pa"), vec![pastilha.clone(), disco.clone()]);
        assert_eq!(v.ids("pa6"), vec![disco.clone()]);
        assert_eq!(v.ids("pa62"), vec![disco.clone()]);
        assert_eq!(v.primeira("pa62").achou, "Cód. original");
    }

    #[test]
    fn mor16_leitor_e_busca_mantem_a_grafia_da_ficha() {
        let v = Vitrine::nova();
        let c = &v.b.conn;
        for (original, equivalentes) in [
            ("036000291452", &["0036000291452", "00036000291452"][..]),
            ("00000096385074", &["96385074", "000096385074", "0000096385074"][..]),
        ] {
            let id = v.peca("Filtro teste", |f| f.codigo_barras = original.into());
            for digitado in equivalentes {
                let opcoes = pelo_codigo_exato(c, digitado).unwrap();
                assert_eq!(opcoes.len(), 1, "{digitado}");
                assert_eq!(opcoes[0].id, id);
                assert_eq!(opcoes[0].achou, "Cód. barras");
                assert_eq!(opcoes[0].codigo_achado, original);
            }
            assert_eq!(produtos::ficha(c, &id).unwrap().codigo_barras, original);
        }
        v.peca("Sem GTIN", |f| f.codigo_barras = "036000291453".into());
        assert!(pelo_codigo_exato(c, "0036000291453").unwrap().is_empty());
        v.peca("Referência", |f| f.codigo_original = "7891234567895".into());
        assert!(pelo_codigo_exato(c, "07891234567895").unwrap().is_empty());
    }

    /// T087 (D-T087, dono 10/12): o código de barras que não é GTIN (dígito final errado, letras, tamanho fora de
    /// 8/12/13/14) é aceito ao salvar, fica guardado como foi digitado, a busca acha a peça por ele e a lista a marca
    /// "Cód.não-GTIN" (`nao_gtin`). O GTIN válido continua sem a marca.
    #[test]
    fn t087_codigo_nao_gtin_aceito_buscado_e_marcado() {
        let v = Vitrine::nova();
        for (nome, barras) in
            [("Filtro de ar Alfa", "7891234567890"), ("Junta Beta", "ABC-12345"), ("Bucha Gama", "123456")]
        {
            let id = v.peca(nome, |f| f.codigo_barras = barras.into());
            assert_eq!(produtos::ficha(&v.b.conn, &id).unwrap().codigo_barras, barras, "{nome}: guardado como veio");
            let achada = v.primeira(barras);
            assert_eq!(achada.id, id, "{nome}: a busca acha pelo código");
            assert!(achada.nao_gtin, "{nome}: marcada Cód.não-GTIN");
        }
        let gtin_ok = v.peca("Rolamento Delta", |f| f.codigo_barras = "7891234567895".into());
        let achada = v.primeira("7891234567895");
        assert_eq!(achada.id, gtin_ok);
        assert!(!achada.nao_gtin, "GTIN válido não leva a marca");
        assert!(v.primeira("Junta Beta").nao_gtin, "a marca vale também quando acha pelo nome");
    }

    /// As modalidades de antes continuam: código interno, barras, original,
    /// similar (equivalente), antigo, fornecedor, nome, marca, carro e ano,
    /// modelo escrito junto, inativas, limite e texto vazio.
    #[test]
    fn modalidades_preservadas() {
        let v = Vitrine::nova();
        let rol = v.peca("Rolamento roda traseira", |f| {
            f.marca = "SKF".into();
            f.codigo_barras = "7891234567895".into();
            f.codigo_original = "32206A".into();
            f.equivalentes = vec![produtos::EquivalenteFicha { marca: "Cofap".into(), codigo: "BR-32206".into() }];
            f.aplicacoes = vec![produtos::AplicacaoFicha {
                montadora: "VW".into(),
                modelo: "Gol G5".into(),
                motor: "1.6".into(),
                ano_inicio: "2009".into(),
                ano_fim: "2013".into(),
                observacao: String::new(),
            }];
        });
        let pas = v.peca("Pastilha de freio dianteira", |f| {
            f.marca = "Fras-le".into();
            f.aplicacoes = vec![
                produtos::AplicacaoFicha {
                    montadora: "Fiat".into(),
                    modelo: "Uno".into(),
                    ano_inicio: "2010".into(),
                    ano_fim: "2014".into(),
                    ..Default::default()
                },
                produtos::AplicacaoFicha {
                    montadora: "VW".into(),
                    modelo: "Gol".into(),
                    ano_inicio: "2014".into(),
                    ano_fim: "2018".into(),
                    ..Default::default()
                },
            ];
        });
        v.codigo_antigo(&pas, "OLD-555");
        let correia = v.peca("Correia poli V 8PK 1515", |_| {});
        let dayco = v.fornecedor("Distribuidora Dayco Brasil");
        v.codigo_do_fornecedor(&dayco, &correia, "DY-5530");
        let inativa = v.peca("Pastilha traseira velha", |f| f.ativo = false);

        // Código interno.
        let codigo = buscar(&v.b.conn, "", false, 50).unwrap().into_iter().find(|p| p.id == rol).unwrap().codigo;
        let r = v.primeira(&codigo);
        assert!(!codigo.is_empty());
        assert_eq!((r.id.as_str(), r.codigo_exato), (rol.as_str(), true), "código {codigo}");
        // Código de barras, original, similar, antigo, fornecedor: exato e balão.
        for (texto, id, balao) in [
            ("7891234567895", &rol, "Cód. barras"),
            ("32206a", &rol, "Cód. original"),
            ("br-32206", &rol, "Similar · Cofap"),
            ("old 555", &pas, "Cód. antigo"),
            ("DY 5530", &correia, "Fornecedor · Distribuidora Dayco"),
        ] {
            let r = v.primeira(texto);
            assert_eq!((&r.id, r.codigo_exato, r.achou.as_str()), (id, true, balao), "{texto}");
        }
        // Começo de código: acha, com o balão, sem ser exata.
        for (texto, id, balao) in [
            ("32206", &rol, "Cód. original"),
            ("789123456", &rol, "Cód. barras"),
            ("old5", &pas, "Cód. antigo"),
            ("555 old", &pas, "Cód. antigo"),
            ("dy55", &correia, "Fornecedor · Distribuidora Dayco"),
        ] {
            let r = v.primeira(texto);
            assert_eq!((&r.id, r.codigo_exato, r.achou.as_str()), (id, false, balao), "{texto}");
        }
        // Nome, marca, carro e ano (o ano do carro certo).
        assert_eq!(v.ids("rolamento"), vec![rol.clone()]);
        assert_eq!(v.primeira("rolamento").achou, "");
        assert_eq!(v.ids("skf"), vec![rol.clone()]);
        assert_eq!(v.ids("cofap"), vec![rol.clone()]);
        assert_eq!(v.ids("fras-le"), vec![pas.clone()]);
        assert_eq!(v.ids("volkswagen gol 2010"), vec![rol.clone()]);
        assert_eq!(v.ids("vw gol 2016"), vec![pas.clone()]);
        assert_eq!(v.ids("uno 2012"), vec![pas.clone()]);
        assert!(v.ids("uno 2016").is_empty(), "o Uno da pastilha é até 2014");
        assert!(v.ids("rolamento uno").is_empty());
        assert_eq!(v.ids("gol 1.6"), vec![rol.clone()]);
        // Modelo escrito junto ou separado.
        for texto in ["8pk1515", "8pk 1515", "8PK-1515", "correia 8pk", "1515 8pk"] {
            assert_eq!(v.ids(texto), vec![correia.clone()], "{texto}");
        }
        assert_eq!(v.primeira("8pk1515").achou, "");
        // Inativas só quando pedidas.
        assert_eq!(v.ids("pastilha"), vec![pas.clone()]);
        let r: Vec<String> = buscar(&v.b.conn, "pastilha", true, 50).unwrap().into_iter().map(|p| p.id).collect();
        assert_eq!(r, vec![pas.clone(), inativa.clone()]);
        // Texto vazio: as alteradas por último, até o limite.
        v.b.conn.execute("UPDATE produto SET atualizado_em = '2099-01-01T00:00:00Z' WHERE id = ?1", [&pas]).unwrap();
        let r = buscar(&v.b.conn, "", false, 2).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].id, pas);
        assert_eq!(buscar(&v.b.conn, "  ", true, 50).unwrap().len(), 4);
        // Texto sem letras nem números = vazio.
        assert_eq!(buscar(&v.b.conn, "-- .", false, 50).unwrap()[0].id, pas);
    }

    /// O que NÃO pode aparecer, e a pontuação: entre letra e número ela não
    /// conta ("rg-08" = "rg08"); entre dois números ou duas letras ela separa
    /// ("1.6" não é "16", "3/4" não é "34"), como sempre foi.
    #[test]
    fn casos_negativos_e_pontuacao() {
        let v = Vitrine::nova();
        // Isolar a pontuação dos nomes. Um prefixo aleatório pode começar
        // um trecho numérico por 34, 08 ou outro termo procurado abaixo.
        let anel = v.peca("ANEL CARGO 08 VEDACAO", |f| f.codigo = "VITA".into());
        let junta = v.peca("JUNTA CABECOTE MOTOR 1.6", |f| {
            f.codigo = "VITB".into();
            f.codigo_original = "JC-3344".into();
        });
        let valvula = v.peca("VALVULA ADMISSAO 16V", |f| f.codigo = "VITC".into());
        let terminal = v.peca("TERMINAL 3/4 UNF", |f| f.codigo = "VITD".into());
        let filtro = v.peca("FILTRO TECFIL PSL55", |f| f.codigo = "VITE".into());

        // "rg08" e "go08" não começam no meio de "cargo" para atravessar até o "08".
        assert!(v.ids("rg08").is_empty(), "{:?}", v.nomes("rg08"));
        assert!(v.ids("go08").is_empty(), "{:?}", v.nomes("go08"));
        assert_eq!(v.ids("cargo08"), vec![anel.clone()], "escrito junto, começando na palavra");
        assert_eq!(v.ids("08"), vec![anel.clone()]);
        // "tcf" não é "tecfil".
        assert!(v.ids("tcf").is_empty(), "{:?}", v.nomes("tcf"));
        assert_eq!(v.ids("tecf"), vec![filtro.clone()]);
        assert_eq!(v.ids("psl"), vec![filtro.clone()]);
        assert_eq!(v.ids("55"), vec![filtro.clone()], "fronteira letra→número em PSL55");
        // Dois números separados por ponto ou barra: o termo precisa da mesma separação.
        assert_eq!(v.ids("1.6"), vec![junta.clone()]);
        assert_eq!(v.ids("16"), vec![valvula.clone()], "{:?}", v.nomes("16"));
        assert_eq!(v.ids("3/4"), vec![terminal.clone()]);
        assert!(v.ids("34").is_empty(), "{:?}", v.nomes("34"));
        assert_eq!(v.ids("unf 3/4"), vec![terminal.clone()]);
        // Código com letras e números: inteiro, em pedaços, em qualquer ordem.
        for texto in ["jc3344", "JC-3344", "jc 3344", "3344 jc", "33", "motor jc"] {
            assert_eq!(v.ids(texto), vec![junta.clone()], "{texto}: {:?}", v.nomes(texto));
        }
        assert!(v.primeira("jc3344").codigo_exato);
        assert_eq!(v.primeira("3344 jc").achou, "Cód. original");
        // "44" está no meio de "3344": não casa.
        assert!(v.ids("44").is_empty(), "{:?}", v.nomes("44"));
        let pelo_codigo = v.peca("RETENTOR", |f| f.codigo = "C34ZZZZZZZZZZ-0001".into());
        assert_eq!(v.ids("34"), vec![pelo_codigo]);
        // Todos os termos têm que casar.
        assert!(v.ids("junta 16v").is_empty());
        assert!(v.ids("anel tecfil").is_empty());
        // Ano sem carro cadastrado não acha.
        assert!(v.ids("junta 2010").is_empty());
    }

    /// O leitor (e o Enter com código) só entra com o código inteiro, e
    /// nunca escolhe sozinho entre várias peças com o mesmo código.
    #[test]
    fn leitor_so_com_codigo_inteiro() {
        let c = capturas();
        let v = &c.v;
        assert_eq!(pelo_codigo_exato(&v.b.conn, "TCF-01").unwrap().len(), 1);
        assert_eq!(pelo_codigo_exato(&v.b.conn, "tcf 01").unwrap().len(), 1);
        assert!(pelo_codigo_exato(&v.b.conn, "TCF").unwrap().is_empty(), "prefixo não entra direto");
        assert!(pelo_codigo_exato(&v.b.conn, "01 TCF").unwrap().is_empty(), "ordem trocada não entra direto");
        assert!(pelo_codigo_exato(&v.b.conn, "rg08").unwrap().is_empty());
        // Outro fornecedor usa o mesmo código para outra peça: as duas, para escolher.
        let outro = v.fornecedor("Outro Fornecedor");
        let rele = c.sem_relacao[3].clone();
        v.codigo_do_fornecedor(&outro, &rele, "TCF-01");
        let achou = pelo_codigo_exato(&v.b.conn, "TCF01").unwrap();
        assert_eq!(achou.len(), 2);
        assert!(achou.iter().any(|p| p.id == c.terminal) && achou.iter().any(|p| p.id == rele));
    }

    /// 0.9.18: paginação real determinística, sem repetir nem omitir peças
    /// entre páginas, busca por descrição/observações e múltiplos GTINs, e
    /// regras de exibição de código do fornecedor (nunca escolhe fornecedor
    /// arbitrário quando há vários; mostra o que correspondeu à busca).
    #[test]
    fn paginacao_deterministica_descricao_multiplos_gtins_e_fornecedor() {
        let v = Vitrine::nova();
        let forn2 = v.fornecedor("AUTO PECAS SUL LTDA");
        let mut criadas = Vec::new();
        for i in 1..=7 {
            let id = v.peca(&format!("PECA TESTE PAGINACAO {i:02}"), |f| {
                f.categoria = "Suspensão".into();
                f.observacoes = format!(" Aplicação especial eixo traseiro lotex{i:02} ");
            });
            criadas.push(id);
        }
        // Peça 0 tem 1 fornecedor: mostra o código dele na listagem.
        v.codigo_do_fornecedor(&v.hidraflux, &criadas[0], "HID-101");
        // Peça 1 tem 2 fornecedores: sem busca por código de fornecedor, não escolhe um arbitrariamente.
        v.codigo_do_fornecedor(&v.hidraflux, &criadas[1], "HID-202");
        v.codigo_do_fornecedor(&forn2, &criadas[1], "SUL-909");

        // Múltiplos GTINs (comercial e tributável) na peça 2.
        produtos::registrar_gtins_xml(
            &v.b.conn,
            &criadas[2],
            &[
                produtos::GtinFicha { gtin: "7891234567895".into(), tipo: "comercial".into(), origem: "cEAN".into() },
                produtos::GtinFicha {
                    gtin: "17891234567892".into(),
                    tipo: "tributavel".into(),
                    origem: "cEANTrib".into(),
                },
            ],
        )
        .unwrap();

        // Busca por descrição (observacoes) e por categoria.
        assert_eq!(v.ids("lotex04"), vec![criadas[3].clone()]);
        assert_eq!(v.ids("suspensao").len(), 7);

        // Busca pelos dois GTINs da mesma peça.
        let r_com = v.primeira("7891234567895");
        assert_eq!(r_com.id, criadas[2]);
        assert!(r_com.codigo_exato);
        assert_eq!(r_com.achou, "Cód. barras");
        assert_eq!(r_com.codigo_achado, "7891234567895");

        let r_trib = v.primeira("17891234567892");
        assert_eq!(r_trib.id, criadas[2]);
        assert!(r_trib.codigo_exato);
        assert_eq!(r_trib.achou, "Cód. barras");
        assert_eq!(r_trib.codigo_achado, "17891234567892");

        // Listagem sem busca por fornecedor: peça com 1 fornecedor traz o código;
        // peça com 2 fornecedores não escolhe um principal arbitrariamente;
        // peça sem fornecedor traz vazio (nunca o código interno).
        let todas = buscar_pagina(&v.b.conn, "paginacao", false, 10, 0).unwrap();
        let p0 = todas.itens.iter().find(|p| p.id == criadas[0]).unwrap();
        assert_eq!(p0.codigo_fornecedor, "HID-101");
        assert_eq!(p0.fornecedor_nome, "HIDRAFLUX INDUSTRIAL");
        let p1 = todas.itens.iter().find(|p| p.id == criadas[1]).unwrap();
        assert_eq!(
            p1.codigo_fornecedor, "",
            "múltiplos fornecedores sem busca específica: não escolhe arbitrariamente"
        );
        assert_eq!(p1.fornecedores_qtd, 2);
        let p2 = todas.itens.iter().find(|p| p.id == criadas[2]).unwrap();
        assert_eq!(p2.codigo_fornecedor, "", "sem fornecedor: nunca exibe código interno como fornecedor");

        // Ao pesquisar pelo código de um dos fornecedores da peça 1, mostra exatamente o fornecedor e o código que casaram.
        let r_sul = v.primeira("SUL-909");
        assert_eq!(r_sul.id, criadas[1]);
        assert_eq!(r_sul.achou, "Fornecedor · AUTO PECAS");
        assert_eq!(r_sul.codigo_achado, "SUL-909");
        assert_eq!(r_sul.codigo_fornecedor, "SUL-909");
        assert_eq!(r_sul.fornecedor_nome, "AUTO PECAS");

        // Paginação real controlada pelo núcleo (com termo e sem termo):
        for consulta in ["paginacao", ""] {
            let completa = buscar_pagina(&v.b.conn, consulta, false, 100, 0).unwrap();
            assert_eq!(completa.total_filtrado, 7);
            let pag1 = buscar_pagina(&v.b.conn, consulta, false, 3, 0).unwrap();
            let pag2 = buscar_pagina(&v.b.conn, consulta, false, 3, 3).unwrap();
            let pag3 = buscar_pagina(&v.b.conn, consulta, false, 3, 6).unwrap();
            assert_eq!(pag1.itens.len(), 3);
            assert!(pag1.tem_mais);
            assert_eq!(pag2.itens.len(), 3);
            assert!(pag2.tem_mais);
            assert_eq!(pag3.itens.len(), 1);
            assert!(!pag3.tem_mais);
            let juntos: Vec<String> =
                pag1.itens.into_iter().chain(pag2.itens).chain(pag3.itens).map(|p| p.id).collect();
            let esperados: Vec<String> = completa.itens.into_iter().map(|p| p.id).collect();
            assert_eq!(juntos, esperados, "páginas não repetem nem omitem produtos ({consulta:?})");
        }
    }
}

#[cfg(test)]
mod testes_regressao {
    //! Mesmas peças e ordem da busca de referência (67d006f). Na 0.9.20,
    //! códigos internos conferidos localmente também são exatos.
    use super::*;
    use crate::banco::Banco;
    use crate::{produtos, usuarios};

    fn cadastrar(c: &rusqlite::Connection, d: &str, u: &str, codigo: &str, nome: &str, marca: &str, original: &str) {
        let mut f = produtos::ficha_nova(c).unwrap();
        f.codigo = codigo.into();
        f.nome = nome.into();
        f.marca = marca.into();
        f.codigo_original = original.into();
        f.custo = "20".into();
        produtos::salvar(c, d, u, &f).unwrap();
    }

    #[test]
    fn consultas_que_nao_mudam() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let d = &b.dispositivo;
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        cadastrar(c, d, &u, "PF-100", "Pastilha de freio dianteira", "Fras-le", "GDB1330");
        cadastrar(c, d, &u, "FO-200", "Filtro de óleo", "Mahle", "OC-263");
        cadastrar(c, d, &u, "OL-300", "Óleo 5W30 sintético", "Lubrax", "");
        cadastrar(c, d, &u, "CD-400", "Correia dentada", "Gates", "5PK1234");
        cadastrar(c, d, &u, "AM-500", "Amortecedor traseiro", "Cofap", "");
        let esperado: &[(&str, &str)] = &[
            ("pastilha", "PF-100=Pastilha de freio dianteira"),
            ("pastilha freio", "PF-100=Pastilha de freio dianteira"),
            ("freio pastilha", "PF-100=Pastilha de freio dianteira"),
            ("filtro oleo", "FO-200=Filtro de óleo"),
            ("oleo 5w30", "OL-300=Óleo 5W30 sintético"),
            ("5w30", "OL-300=Óleo 5W30 sintético"),
            ("PF-100", "PF-100=Pastilha de freio dianteira!"),
            ("pf 100", "PF-100=Pastilha de freio dianteira!"),
            ("GDB1330", "PF-100=Pastilha de freio dianteira!"),
            ("OC-263", "FO-200=Filtro de óleo!"),
            ("Gates", "CD-400=Correia dentada"),
            ("gates correia", "CD-400=Correia dentada"),
            ("amort", "AM-500=Amortecedor traseiro"),
            ("traseiro", "AM-500=Amortecedor traseiro"),
            ("fras", "PF-100=Pastilha de freio dianteira"),
            ("xyzzy", ""),
            ("Mahle filtro", "FO-200=Filtro de óleo"),
            ("ol", "OL-300=Óleo 5W30 sintético ; FO-200=Filtro de óleo"),
            ("CD-400", "CD-400=Correia dentada!"),
        ];
        for (consulta, linha) in esperado {
            let r = buscar(c, consulta, false, 50).unwrap();
            let obtido: Vec<String> =
                r.iter().map(|p| format!("{}={}{}", p.codigo, p.nome, if p.codigo_exato { "!" } else { "" })).collect();
            assert_eq!(obtido.join(" ; "), *linha, "consulta {:?}", consulta);
        }
    }
}

#[cfg(test)]
mod testes_75 {
    //! Passo 7.5 (PEND-39, B04, N04; preparação de 13/11/2026). Os testes que
    //! dizem "Em `b3a171c`…" FALHAVAM no código de lá, pelo motivo do item (a
    //! evidência está em `producao_2026-11-13/f75/`); os de caracterização
    //! passavam antes e têm de continuar passando.
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use rusqlite::functions::FunctionFlags;
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    use rusqlite::StatementStatus;

    use super::*;
    use crate::banco::Banco;
    use crate::{produtos, usuarios};

    struct Loja {
        b: Banco,
        u: String,
    }

    impl Loja {
        fn nova() -> Loja {
            let b = Banco::em_memoria().unwrap();
            crate::faixas::assumir(&b.conn).unwrap();
            let u = usuarios::criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap().id;
            Loja { b, u }
        }

        fn peca(&self, ajuste: impl FnOnce(&mut produtos::ProdutoFicha)) -> String {
            let mut f = produtos::ficha_nova(&self.b.conn).unwrap();
            f.custo = "10".into();
            ajuste(&mut f);
            produtos::salvar(&self.b.conn, &self.b.dispositivo, &self.u, &f).unwrap()
        }
    }

    /// Conta as chamadas de uma função SQL de 1 argumento de texto, trocando a
    /// função registrada por uma igual que conta (`normalizar` ou `lower`).
    fn contar_chamadas(conn: &Connection, nome: &'static str) -> Arc<AtomicUsize> {
        let n = Arc::new(AtomicUsize::new(0));
        let contador = n.clone();
        conn.create_scalar_function(
            nome,
            1,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
            move |ctx| {
                contador.fetch_add(1, Ordering::Relaxed);
                let t: Option<String> = ctx.get(0)?;
                Ok(t.map(|t| if nome == "lower" { t.to_lowercase() } else { texto::normalizar(&t) }))
            },
        )
        .unwrap();
        n
    }

    fn ean13(serie: u64) -> String {
        let base = format!("789{:09}", serie % 1_000_000_000);
        let soma: u32 =
            base.chars().enumerate().map(|(i, c)| c.to_digit(10).unwrap() * if i % 2 == 0 { 1 } else { 3 }).sum();
        format!("{base}{}", (10 - soma % 10) % 10)
    }

    /// B04 + PEND-39: a lista sem busca (a tela de Peças ao abrir e a cada
    /// parte da rolagem) não chama a função `normalizar` do Rustinho para cada
    /// peça: o desempate é pela coluna gravada, com índice. Em `b3a171c` ela
    /// era chamada uma vez por peça do cadastro, a cada parte.
    #[test]
    fn b04_lista_sem_busca_nao_chama_normalizar() {
        let l = Loja::nova();
        for i in 0..300 {
            l.peca(|f| f.nome = format!("Peça {i:03} Ação"));
        }
        let chamadas = contar_chamadas(&l.b.conn, "normalizar");
        let p = buscar_pagina(&l.b.conn, "", false, 50, 0).unwrap();
        assert_eq!(p.itens.len(), 50);
        let p = buscar_pagina(&l.b.conn, "", true, 100, 200).unwrap();
        assert_eq!(p.itens.len(), 100);
        assert_eq!(
            chamadas.load(Ordering::Relaxed),
            0,
            "a lista sem busca chamou normalizar() no SQLite (uma vez por peça, a cada parte)"
        );
    }

    /// B04 + PEND-39: a lista sem busca é lida pelo índice da 0025, na ordem
    /// dele (sem ordenar o cadastro inteiro a cada parte), com e sem as
    /// inativas.
    #[test]
    fn b04_lista_sem_busca_pelo_indice() {
        let b = Banco::em_memoria().unwrap();
        for sql in [SQL_LISTA_ATIVAS, SQL_LISTA_TODAS] {
            let plano: Vec<String> = b
                .conn
                .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                .unwrap()
                .query_map([100, 0], |l| l.get::<_, String>(3))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            assert_eq!(
                plano,
                com_a_marca_de_apagada(sql, "SCAN p USING COVERING INDEX produto_alteradas_por_ultimo"),
                "{sql}"
            );
        }
    }

    /// B04: o nome sem acento é gravado pelo dono junto com o nome, ao criar
    /// e ao mudar a peça (e é o mesmo `normalizar` de antes).
    #[test]
    fn b04_nome_normalizado_gravado_com_o_nome() {
        let l = Loja::nova();
        let id = l.peca(|f| f.nome = "Óleo 5W-30 SINTÉTICO".into());
        let gravado = |c: &Connection| -> (String, String) {
            c.query_row("SELECT nome, nome_normalizado FROM produto WHERE id = ?1", [&id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap()
        };
        let (nome, normalizado) = gravado(&l.b.conn);
        assert_eq!(normalizado, texto::normalizar(&nome));
        assert_eq!(normalizado, "oleo 5w-30 sintetico");
        let mut f = produtos::ficha(&l.b.conn, &id).unwrap();
        f.nome = "ÁGUA Desmineralizada".into();
        produtos::salvar(&l.b.conn, &l.b.dispositivo, &l.u, &f).unwrap();
        assert_eq!(gravado(&l.b.conn).1, "agua desmineralizada");
    }

    /// PEND-39 (GTIN exato): procurar um código não lê a tabela inteira dos
    /// GTINs (`lower(gtin) LIKE '%…%'`, uma chamada de `lower` por GTIN do
    /// cadastro em `b3a171c`): o GTIN é procurado por igualdade, pelo índice.
    /// O GTIN inteiro e o pedaço do meio continuam achando a peça.
    #[test]
    fn pend39_gtin_exato_sem_ler_todos_os_gtins() {
        let l = Loja::nova();
        let mut ids = Vec::new();
        for i in 0..300u64 {
            ids.push(l.peca(|f| {
                f.nome = format!("Peça com GTIN {i:03}");
                f.gtins.push(produtos::GtinFicha {
                    gtin: ean13(500_000 + i),
                    tipo: "comercial".into(),
                    origem: "cEAN".into(),
                });
            }));
        }
        let alvo = ean13(500_150);
        let chamadas = contar_chamadas(&l.b.conn, "lower");
        let r = buscar(&l.b.conn, &alvo, false, 50).unwrap();
        let lower = chamadas.load(Ordering::Relaxed);
        assert_eq!(r.first().map(|p| p.id.as_str()), Some(ids[150].as_str()));
        assert!(r[0].codigo_exato);
        assert_eq!((r[0].achou.as_str(), r[0].codigo_achado.as_str()), ("Cód. barras", alvo.as_str()));
        let pedaco: String = alvo.chars().skip(4).take(7).collect();
        assert!(buscar(&l.b.conn, &pedaco, false, 50).unwrap().iter().any(|p| p.id == ids[150]));
        assert!(lower < 20, "a busca leu os {} GTINs do cadastro com lower() ({lower} chamadas)", ids.len());
    }

    /// PEND-39 (contagem só quando muda): o total de peças do cabeçalho não é
    /// contado de novo a cada tecla nem a cada parte da rolagem: só quando o
    /// banco mudou (nesta conexão ou em outra). `buscar` (o leitor e as
    /// outras telas) nem conta. Em `b3a171c`, todas as chamadas contavam.
    #[test]
    fn pend39_contagem_so_quando_muda() {
        let pasta = std::env::temp_dir().join(format!("rustinho-75-contagem-{}", crate::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("rustinho.db");
        let b = Banco::abrir(&caminho).unwrap();
        crate::faixas::assumir(&b.conn).unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap().id;
        let nova = |nome: &str| {
            let mut f = produtos::ficha_nova(&b.conn).unwrap();
            f.nome = nome.into();
            f.custo = "10".into();
            produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap()
        };
        for i in 0..20 {
            nova(&format!("Peça {i}"));
        }
        let contagens = Arc::new(AtomicUsize::new(0));
        let c2 = contagens.clone();
        b.conn
            .authorizer(Some(move |ctx: AuthContext<'_>| {
                if let AuthAction::Function { function_name } = ctx.action {
                    if function_name.eq_ignore_ascii_case("count") {
                        c2.fetch_add(1, Ordering::Relaxed);
                    }
                }
                Authorization::Allow
            }))
            .unwrap();
        let contou = || contagens.swap(0, Ordering::Relaxed);
        assert_eq!(buscar_pagina(&b.conn, "", false, 10, 0).unwrap().total, 20);
        contou();
        // A mesma lista, outras partes e outras buscas: nada mudou, não conta.
        for (texto, deslocamento) in [("", 0), ("", 10), ("peca", 0), ("pec", 0), ("peca 1", 0)] {
            assert_eq!(buscar_pagina(&b.conn, texto, false, 10, deslocamento).unwrap().total, 20);
        }
        assert_eq!(buscar(&b.conn, "peca", false, 10).unwrap().len(), 10);
        assert_eq!(contou(), 0, "contou as peças de novo sem nada ter mudado no banco");
        // Mudou nesta conexão: conta de novo, e o total é o novo.
        nova("Peça nova");
        assert_eq!(buscar_pagina(&b.conn, "", false, 10, 0).unwrap().total, 21);
        assert!(contou() >= 1);
        // Mudou em outra conexão (a troca de dados, o backup): também.
        {
            let outra = rusqlite::Connection::open(&caminho).unwrap();
            crate::banco::registrar_funcoes(&outra).unwrap();
            outra.execute("UPDATE produto SET ativo = 0 WHERE nome = 'Peça 3'", []).unwrap();
        }
        assert_eq!(buscar_pagina(&b.conn, "", false, 10, 0).unwrap().total, 20);
        assert_eq!(buscar_pagina(&b.conn, "", true, 10, 0).unwrap().total, 21);
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// PEND-39 (uma leitura só): o balão de cada peça achada por código
    /// (GTINs, similares e códigos antigos) é montado com uma leitura para
    /// todas as peças da parte, não com três consultas por peça.
    #[test]
    fn pend39_codigos_do_balao_numa_leitura_so() {
        let l = Loja::nova();
        for i in 0..120 {
            l.peca(|f| {
                f.nome = format!("Válvula {i:03}");
                f.codigo_original = format!("ZX-{i:04}");
            });
        }
        let por_peca = [
            "SELECT gtin FROM produto_gtin WHERE produto_id = ?1 ORDER BY ordem, rowid",
            "SELECT codigo_compacto, codigo, marca FROM produto_equivalente WHERE produto_id = ?1 ORDER BY ordem",
            "SELECT codigo_compacto, codigo FROM produto_codigo_antigo WHERE produto_id = ?1",
        ];
        let rodadas = |c: &Connection| -> Vec<i32> {
            por_peca.iter().map(|sql| c.prepare_cached(sql).unwrap().get_status(StatementStatus::Run)).collect()
        };
        let antes = rodadas(&l.b.conn);
        let r = buscar(&l.b.conn, "zx0", false, 50).unwrap();
        let depois = rodadas(&l.b.conn);
        assert_eq!(r.len(), 50);
        assert!(r.iter().all(|p| p.achou == "Cód. original" && p.codigo_achado.starts_with("ZX-0")), "{:?}", r[0]);
        let por_vez: Vec<i32> = depois.iter().zip(&antes).map(|(d, a)| d - a).collect();
        assert!(por_vez.iter().all(|n| *n <= 1), "consultas por peça para o balão (50 peças): {por_vez:?}");
    }

    /// PEND-39: o filtro grosso da busca com texto lê o índice de cobertura
    /// `produto_texto_de_busca` (0025), e não a tabela inteira, com e sem as
    /// inativas e com os códigos de fora. A consulta é a de `candidatas` (o
    /// texto dela é conferido aqui). Em `b3a171c`: `SCAN p` (a tabela).
    #[test]
    fn pend39_filtro_da_busca_pelo_indice() {
        let fonte = include_str!("busca.rs");
        assert!(fonte.contains(
            "\"SELECT p.id, p.nome, p.ativo, p.busca, p.codigos\n           FROM produto p\n          WHERE {}{onde}\""
        ));
        assert!(fonte.contains("let mut condicao = format!(\"p.busca LIKE ?{}\", valores.len());"));
        let b = Banco::em_memoria().unwrap();
        for (sql, esperado) in [
            ("p.ativo = 1 AND (p.busca LIKE ?1)", "SCAN p USING COVERING INDEX produto_texto_de_busca"),
            ("(p.busca LIKE ?1)", "SCAN p USING COVERING INDEX produto_texto_de_busca"),
            (
                "p.ativo = 1 AND (p.busca LIKE ?1 OR p.id IN (SELECT value FROM json_each('[]')))",
                "SCAN p USING COVERING INDEX produto_texto_de_busca",
            ),
        ] {
            let plano: Vec<String> = b
                .conn
                .prepare(&format!(
                    "EXPLAIN QUERY PLAN SELECT p.id, p.nome, p.ativo, p.busca, p.codigos FROM produto p WHERE {sql}"
                ))
                .unwrap()
                .query_map(["%x%"], |l| l.get::<_, String>(3))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            assert_eq!(plano.first().map(String::as_str), Some(esperado), "{sql}: {plano:?}");
        }
    }

    /// N04 (caracterização, passava antes): a lista lida em partes, como a
    /// tela rola, traz todas as peças na ordem da lista inteira, sem repetir
    /// nem omitir, também com muitas peças alteradas no mesmo segundo (o
    /// desempate é o nome sem acento, depois o código e o id), com nomes que só
    /// diferem por acento ou maiúscula e com peças inativas.
    #[test]
    fn n04_partes_seguidas_sem_repetir_nem_omitir() {
        let l = Loja::nova();
        let nomes = ["Ácido {k}", "acido {k}", "ÓLEO-{k} 5W30", "oleo {k}", "Água {k}", "agua.{k}", "Zíper {k}"];
        for k in 0..180 {
            for n in &nomes {
                l.peca(|f| f.nome = n.replace("{k}", &format!("{}", k % 23)));
            }
        }
        // Seis "segundos" com muitas peças cada (como uma importação).
        let c = &l.b.conn;
        c.execute_batch(
            "UPDATE produto SET atualizado_em = '2026-11-0' || (1 + rowid % 6) || 'T10:00:00Z';
             UPDATE produto SET ativo = 0 WHERE rowid % 9 = 0;",
        )
        .unwrap();
        for inativas in [false, true] {
            let mut esperado: Vec<(String, String, String, String)> = c
                .prepare(&format!(
                    "SELECT atualizado_em, nome, codigo, id FROM produto {}",
                    if inativas { "" } else { "WHERE ativo = 1" }
                ))
                .unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            esperado.sort_by(|a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| texto::normalizar(&a.1).cmp(&texto::normalizar(&b.1)))
                    .then_with(|| a.2.cmp(&b.2))
                    .then_with(|| a.3.cmp(&b.3))
            });
            let esperado: Vec<String> = esperado.into_iter().map(|e| e.3).collect();
            // Pelo deslocamento (`buscar_pagina`) e, desde a R-2, como a tela
            // lê: pela chave da última linha vista (`buscar_parte`).
            for (parte, pela_chave) in [(100, false), (37, false), (100, true), (37, true)] {
                let mut lidas = Vec::new();
                let (mut n, mut continuar) = (0, String::new());
                loop {
                    let p = if pela_chave {
                        buscar_parte(c, "", inativas, parte, n, &continuar).unwrap()
                    } else {
                        buscar_pagina(c, "", inativas, parte, lidas.len() as i64).unwrap()
                    };
                    assert_eq!(p.total_filtrado, esperado.len() as i64);
                    let fim = !p.tem_mais;
                    (n, continuar) = (p.lidas, p.continuar.clone());
                    lidas.extend(p.itens.into_iter().map(|i| i.id));
                    if fim {
                        break;
                    }
                }
                let unicas: HashSet<&String> = lidas.iter().collect();
                assert_eq!(unicas.len(), lidas.len(), "repetiu peça (partes de {parte}, inativas {inativas})");
                assert_eq!(lidas, esperado, "a ordem das partes não é a da lista inteira (partes de {parte})");
            }
        }
    }

    /// Uma loja num arquivo (outra conexão grava nela, como a troca de dados)
    /// com `n` peças "Peça NNN", cada uma alterada num minuto diferente.
    fn loja_em_arquivo(nome: &str, n: usize) -> (std::path::PathBuf, Banco) {
        let pasta = std::env::temp_dir().join(format!("rustinho-r2-{nome}-{}", crate::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let b = Banco::abrir(&pasta.join("rustinho.db")).unwrap();
        crate::faixas::assumir(&b.conn).unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap().id;
        for i in 0..n {
            let mut f = produtos::ficha_nova(&b.conn).unwrap();
            f.nome = format!("Peça {i:03}");
            f.custo = "10".into();
            produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
        }
        b.conn
            .execute_batch(
                "UPDATE produto SET atualizado_em = strftime('%Y-%m-%dT%H:%M:%SZ', '2026-11-01', '+' || rowid || ' minutes')",
            )
            .unwrap();
        (pasta, b)
    }

    /// Outra conexão (a troca de dados aplicando o que veio de outro caixa)
    /// desativa a peça, com a hora da alteração de lá.
    fn desativar_por_fora(pasta: &std::path::Path, id: &str) {
        let outra = Connection::open(pasta.join("rustinho.db")).unwrap();
        crate::banco::registrar_funcoes(&outra).unwrap();
        outra
            .execute("UPDATE produto SET ativo = 0, atualizado_em = '2099-01-01T00:00:00Z' WHERE id = ?1", [id])
            .unwrap();
    }

    /// R-2 (revisão cruzada de 13/11, sonda S3): 250 peças, partes de 100,
    /// como a tela. Uma peça já mostrada sai da lista (desativada em outro
    /// caixa) depois da parte 1: nenhuma outra falta nem repete. Pelo
    /// deslocamento (`da963e1`), a parte 2 começava na antiga linha 101 e a
    /// linha 100 nunca entrava.
    #[test]
    fn r2_lista_sem_busca_peca_que_sai_entre_duas_partes() {
        let (pasta, b) = loja_em_arquivo("sem-busca", 250);
        let ids = |p: &PaginaProdutos| p.itens.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
        let inteira = ids(&buscar_pagina(&b.conn, "", false, 1000, 0).unwrap());
        assert_eq!(inteira.len(), 250);
        let parte1 = buscar_parte(&b.conn, "", false, 100, 0, "").unwrap();
        assert_eq!(ids(&parte1)[..], inteira[..100]);
        desativar_por_fora(&pasta, &inteira[10]);
        let parte2 = buscar_parte(&b.conn, "", false, 100, parte1.lidas, &parte1.continuar).unwrap();
        let vistas: HashSet<String> = ids(&parte1).into_iter().chain(ids(&parte2)).collect();
        let faltaram: Vec<(usize, &String)> =
            inteira[..200].iter().enumerate().filter(|(i, id)| *i != 10 && !vistas.contains(*id)).collect();
        assert!(faltaram.is_empty(), "peças ativas que nunca entraram na lista contínua: {faltaram:?}");
        assert_eq!(ids(&parte2)[..], inteira[100..200], "a parte 2 é a continuação da parte 1");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// R-2, na busca com texto: a parte seguinte repete as últimas
    /// [`SOBREPOSICAO`] linhas da anterior; descartadas as repetidas (como a
    /// tela faz com `vistas`), nenhuma peça falta quando uma já mostrada sai.
    #[test]
    fn r2_busca_com_texto_peca_que_sai_entre_duas_partes() {
        let (pasta, b) = loja_em_arquivo("com-texto", 250);
        let ids = |p: &PaginaProdutos| p.itens.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
        let inteira = ids(&buscar_pagina(&b.conn, "peca", false, 1000, 0).unwrap());
        assert_eq!(inteira.len(), 250);
        let parte1 = buscar_parte(&b.conn, "peca", false, 100, 0, "").unwrap();
        assert_eq!(ids(&parte1)[..], inteira[..100]);
        assert_eq!(parte1.lidas, 100);
        desativar_por_fora(&pasta, &inteira[10]);
        let parte2 = buscar_parte(&b.conn, "peca", false, 100, parte1.lidas, &parte1.continuar).unwrap();
        let mut vistas: HashSet<String> = ids(&parte1).into_iter().collect();
        let repetidas = ids(&parte2).into_iter().filter(|id| !vistas.insert(id.clone())).count();
        let faltaram: Vec<(usize, &String)> =
            inteira[..200].iter().enumerate().filter(|(i, id)| *i != 10 && !vistas.contains(*id)).collect();
        assert!(faltaram.is_empty(), "peças que nunca entraram na busca contínua: {faltaram:?}");
        assert!(repetidas <= SOBREPOSICAO, "a parte 2 repetiu {repetidas} (mais que a sobreposição)");
        assert_eq!(parte2.lidas, parte2.deslocamento + parte2.itens.len() as i64);
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// R-2: a parte pela chave lê o índice da lista a partir da chave (SEARCH),
    /// sem ordenar nada nem ler a tabela.
    #[test]
    fn r2_parte_pela_chave_pelo_indice() {
        let b = Banco::em_memoria().unwrap();
        for sql in [SQL_LISTA_ATIVAS_DEPOIS, SQL_LISTA_TODAS_DEPOIS] {
            let plano: Vec<String> = b
                .conn
                .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                .unwrap()
                .query_map(params![100, "2026-11-01T00:00:00Z", "a", "b", "c"], |l| l.get::<_, String>(3))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            assert_eq!(
                plano,
                com_a_marca_de_apagada(
                    sql,
                    "SEARCH p USING COVERING INDEX produto_alteradas_por_ultimo (atualizado_em<?)"
                ),
                "{sql}"
            );
        }
    }

    /// 016 T075: com as inativas, a lista confere a marca de apagada de cada peça lida pela chave primária da
    /// `produto_apagado` (uma busca por linha, sem ler a tabela inteira); a leitura da lista continua pelo índice, na
    /// ordem dele, sem ordenar nada.
    fn com_a_marca_de_apagada(sql: &str, leitura: &str) -> Vec<String> {
        let mut plano = vec![leitura.to_string()];
        if sql.contains("produto_apagado") {
            plano.push("CORRELATED SCALAR SUBQUERY 1".into());
            plano.push("SEARCH a USING COVERING INDEX sqlite_autoindex_produto_apagado_1 (produto_id=?)".into());
        }
        plano
    }
}
