//! Leitura do XML da NF-e (nota de compra que o fornecedor manda).
//!
//! Lê só o que a entrada no estoque precisa: emitente, número, itens e
//! totais.
//!
//! PEND-09: para dar entrada (compra) ou cadastrar (pessoas e peças), a nota
//! passa antes por `nfe_assinatura::verificar` (resumo, assinatura RSA, cadeia
//! ICP-Brasil, uso e titular do certificado) e os dados são lidos **do nó
//! `infNFe` verificado** (`ler_verificada`, `ler_cadastro_verificada`). A
//! leitura sem verificação (`ler`) só serve para reler um XML já guardado.

use roxmltree::{Document, Node};
use serde::{Deserialize, Serialize};

use crate::nfe_assinatura::{self, Ancoras, Prova};
use crate::pessoas::Emitente;

/// Um código de barras / GTIN lido do item do XML, preservando o tipo
/// (`comercial` ou `tributavel`) e a tag de origem (`cEAN`, `cEANTrib`,
/// `cBarra` ou `cBarraTrib`).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GtinXml {
    pub codigo: String,
    pub tipo: String,
    pub origem: String,
}

/// Uma nota lida do XML.
#[derive(Debug, Default, Clone)]
pub struct NotaXml {
    pub chave: String,
    pub modelo: String,
    pub numero: String,
    pub serie: String,
    /// "AAAA-MM-DD"
    pub emissao: String,
    pub natureza: String,
    /// 0 = entrada, 1 = saída (para o emitente)
    pub tipo: String,
    /// finNFe: 1 normal, 2 complementar, 3 ajuste, 4 devolução
    pub finalidade: String,
    pub emitente: Emitente,
    /// CNPJ/CPF de quem recebeu a nota
    pub destinatario: String,
    /// Nome, endereço e contato de quem recebeu (para cadastrar o cliente).
    pub destinatario_dados: Emitente,
    /// O XML diz que a SEFAZ autorizou (cStat 100, 120 ou 150 no protocolo: `cstat_autorizado`). Isto
    /// sozinho não prova nada: o protocolo dos arquivos distribuídos não é
    /// assinado (PEND-15; até lá, conferência do gerente, D7).
    pub autorizada: bool,
    /// Número do protocolo de autorização (`nProt`) escrito no XML.
    pub protocolo: String,
    /// Algo que não bate entre a chave de acesso, os dados da nota, a
    /// assinatura e o protocolo ("" = tudo bate). É só COERÊNCIA entre
    /// campos (verificação adicional); a prova de que o conteúdo é o assinado
    /// é a de `nfe_assinatura`.
    pub incoerencia: String,
    pub itens: Vec<ItemXml>,
    pub total_produtos: i64,
    pub frete: i64,
    pub seguro: i64,
    pub desconto: i64,
    pub outras: i64,
    pub ipi: i64,
    pub icms_st: i64,
    pub total: i64,
    /// Parcelas da nota (grupo cobr/dup), se o fornecedor vendeu a prazo.
    pub duplicatas: Vec<Duplicata>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Duplicata {
    pub numero: String,
    /// "AAAA-MM-DD"
    pub vencimento: String,
    pub valor: i64,
}

#[derive(Debug, Default, Clone)]
pub struct ItemXml {
    pub codigo: String,
    pub gtin: String,
    pub gtin_comercial: String,
    pub origem_comercial: String,
    pub gtin_tributavel: String,
    pub origem_tributavel: String,
    pub c_ean: String,
    pub c_ean_trib: String,
    pub c_barra: String,
    pub c_barra_trib: String,
    pub gtins: Vec<GtinXml>,
    pub descricao: String,
    pub ncm: String,
    pub cest: String,
    pub cfop: String,
    pub unidade: String,
    /// em milésimos
    pub quantidade: i64,
    pub valor_produtos: i64,
    pub frete: i64,
    pub seguro: i64,
    pub desconto: i64,
    pub outras: i64,
    pub ipi: i64,
    pub icms_st: i64,
    pub origem: i64,
    pub cst_icms: String,
    pub cst_pis: String,
}

/// Valor de uma unidade do item (em centavos): o que a nota cobrou por
/// unidade, já com frete, IPI e ST e menos o desconto.
pub(crate) fn valor_unitario(it: &ItemXml, com_impostos: bool) -> i64 {
    let total = if com_impostos {
        it.valor_produtos + it.frete + it.seguro + it.outras + it.ipi + it.icms_st - it.desconto
    } else {
        it.valor_produtos - it.desconto
    };
    if it.quantidade <= 0 {
        return 0;
    }
    crate::numeros::saturar((total as i128 * 1000 + it.quantidade as i128 / 2) / it.quantidade as i128)
}

fn ler_codigo_barras_xml(no: Option<Node>, tag: &str, apenas_digitos: bool) -> String {
    let bruto = texto(no, tag);
    let t = bruto.trim();
    if t.is_empty() {
        return String::new();
    }
    let maiusculo = t.to_ascii_uppercase();
    if matches!(maiusculo.as_str(), "SEM GTIN" | "S/GTIN" | "SEM BARRAS" | "NAO INFORMADO" | "N/A") {
        return String::new();
    }
    let limpo: String = t.chars().filter(|c| !matches!(c, ' ' | '-')).collect();
    // Zeros preenchem o espaço, mas não identificam a peça. Deixar que
    // outra identificação do mesmo item seja usada, se houver.
    if limpo.is_empty() || limpo.bytes().all(|c| c == b'0') {
        return String::new();
    }
    if apenas_digitos {
        if limpo.chars().all(|c| c.is_ascii_digit()) {
            limpo
        } else {
            String::new()
        }
    } else if limpo.chars().all(|c| c.is_ascii_alphanumeric()) {
        limpo
    } else {
        String::new()
    }
}

fn filho<'a, 'i>(no: Node<'a, 'i>, nome: &str) -> Option<Node<'a, 'i>> {
    no.children().find(|n| n.is_element() && n.tag_name().name() == nome)
}

// A leitura da nota não pode depender da ordem dos campos.
fn campo_unico<'a, 'i>(no: Node<'a, 'i>, nome: &str) -> Result<Option<Node<'a, 'i>>, String> {
    let mut campos = no.children().filter(|n| n.is_element() && n.tag_name().name() == nome);
    let primeiro = campos.next();
    if campos.next().is_some() {
        return Err(format!("O XML traz o campo {nome} repetido. Peça ao fornecedor uma cópia correta da nota."));
    }
    Ok(primeiro)
}

// Não decidir pelo primeiro trecho quando o conteúdo estiver repartido.
fn indicador_unico(no: Node, nome: &str) -> Result<(), String> {
    if let Some(campo) = campo_unico(no, nome)? {
        if campo.children().any(|n| !n.is_text()) || campo.children().count() > 1 {
            return Err(format!("O campo {nome} da nota está dividido. Peça ao fornecedor uma cópia correta."));
        }
    }
    Ok(())
}

fn descendente<'a, 'i>(no: Node<'a, 'i>, nome: &str) -> Option<Node<'a, 'i>> {
    no.descendants().find(|n| n.is_element() && n.tag_name().name() == nome)
}

fn texto(no: Option<Node>, nome: &str) -> String {
    no.and_then(|n| filho(n, nome)).and_then(|n| n.text()).map(|t| t.trim().to_string()).unwrap_or_default()
}

/// "123.4567" → valor inteiro com `casas` casas decimais (arredondado).
fn decimal(texto: &str, casas: u32) -> Result<i64, String> {
    let t = texto.trim();
    if t.is_empty() {
        return Ok(0);
    }
    let (inteira, fracao) = t.split_once('.').unwrap_or((t, ""));
    if inteira.is_empty() && fracao.is_empty()
        || !inteira.chars().all(|c| c.is_ascii_digit())
        || !fracao.chars().all(|c| c.is_ascii_digit())
    {
        return Err(format!("número inválido no XML: {texto}"));
    }
    // Até 99 bilhões: soma de muitos valores ainda cabe no número.
    if inteira.len() > 11 {
        return Err(format!("número grande demais: {texto}"));
    }
    let base = 10_i64.pow(casas);
    let inteira: i64 =
        if inteira.is_empty() { 0 } else { inteira.parse().map_err(|_| format!("número grande demais: {texto}"))? };
    let mut f: String = fracao.chars().take(casas as usize + 1).collect();
    while f.len() < casas as usize + 1 {
        f.push('0');
    }
    let f: i64 = f.parse().unwrap_or(0);
    let arredondado = (f + 5) / 10; // meia unidade para cima
    let valor = inteira
        .checked_mul(base)
        .and_then(|v| v.checked_add(arredondado))
        .ok_or_else(|| format!("número grande demais: {texto}"))?;
    Ok(valor)
}

fn dinheiro(no: Option<Node>, nome: &str) -> Result<i64, String> {
    if let Some(grupo) = no {
        indicador_unico(grupo, nome)?;
    }
    decimal(&texto(no, nome), 2)
}

/// O cStat do protocolo diz que a nota vale: 100 e 150 (MOC 7.0, Anexo I, 4.4.1) e 120, "Autorizado o uso da NF-e,
/// com alerta" (NT 2026.002 v1.11, item 2.1). Uma definição só para o programa (C-1 da R5): a compra, a descoberta e a
/// nota emitida usam esta.
pub fn cstat_autorizado(cstat: &str) -> bool {
    matches!(cstat.trim(), "100" | "120" | "150")
}

/// O cStat diz que o uso foi denegado: 110 (MOC 7.0, Anexo I, 4.4.1) e 301, 302 e 303 (4.4.3). A nota não vale, mas o
/// número foi gasto (C-5 da R6: uma definição só).
pub fn cstat_denegado(cstat: &str) -> bool {
    matches!(cstat.trim(), "110" | "301" | "302" | "303")
}

/// Relê um XML **já guardado** (aceito na importação ou de antes do
/// PEND-09). Não verifica a assinatura: nunca usar para dar entrada nova.
pub fn ler(xml: &str) -> Result<NotaXml, String> {
    ler_nota(xml, false)
}

/// As chaves das outras notas (NF-e, modelo 55) que o XML cita: em `refNFe` ou nas informações complementares, onde muitos
/// fornecedores as escrevem. A chave da própria nota não conta.
pub(crate) fn chaves_citadas(xml: &str) -> Vec<String> {
    let propria = xml
        .split("Id")
        .skip(1)
        .find_map(|resto| {
            let valor = resto.trim_start().strip_prefix('=')?.trim_start().strip_prefix(['"', '\''])?;
            valor.strip_prefix("NFe")?.get(..44)
        })
        .unwrap_or_default();
    let mut citadas: Vec<String> = xml
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|n| n.len() == 44 && &n[20..22] == "55" && *n != propria && chave_formato(n))
        .map(String::from)
        .collect();
    citadas.sort_unstable();
    citadas.dedup();
    citadas
}

fn pessoa_do_grupo(grupo: Option<Node>, endereco: &str) -> Emitente {
    let ender = grupo.and_then(|e| filho(e, endereco));
    let doc = {
        let c = texto(grupo, "CNPJ");
        if c.is_empty() {
            texto(grupo, "CPF")
        } else {
            c
        }
    };
    Emitente {
        documento: doc,
        nome: texto(grupo, "xNome"),
        fantasia: texto(grupo, "xFant"),
        ie: texto(grupo, "IE"),
        email: texto(grupo, "email"),
        telefone: texto(ender, "fone"),
        cep: texto(ender, "CEP"),
        logradouro: texto(ender, "xLgr"),
        numero: texto(ender, "nro"),
        complemento: texto(ender, "xCpl"),
        bairro: texto(ender, "xBairro"),
        municipio: texto(ender, "xMun"),
        municipio_ibge: texto(ender, "cMun"),
        uf: texto(ender, "UF"),
    }
}

/// Nota lida do nó verificado, com a prova da assinatura.
#[derive(Debug, Clone)]
pub struct NotaVerificada {
    pub nota: NotaXml,
    pub prova: Prova,
}

/// Nota de compra (NF-e modelo 55) com a assinatura do emitente verificada.
pub fn ler_verificada(xml: &str, ancoras: &Ancoras) -> Result<NotaVerificada, String> {
    verificada(xml, ancoras, false)
}

/// Nota para cadastrar pessoas e peças (NF-e ou NFC-e) com a assinatura do
/// emitente verificada (D2/D8: sem exigir a autorização da SEFAZ).
pub fn ler_cadastro_verificada(xml: &str, ancoras: &Ancoras) -> Result<NotaVerificada, String> {
    verificada(xml, ancoras, true)
}

fn verificada(xml: &str, ancoras: &Ancoras, aceita_nfce: bool) -> Result<NotaVerificada, String> {
    if crate::integracoes::arquivos::notas_no_texto(xml) > 1 {
        return Err(TEXTO_VARIAS_NOTAS.into());
    }
    let resultado = if aceita_nfce {
        nfe_assinatura::verificar_para_cadastro(xml, ancoras)
    } else {
        nfe_assinatura::verificar(xml, ancoras)
    };
    let v = match resultado {
        Ok(v) => v,
        Err(r) => {
            // Arquivo que nem é NF-e (CT-e, evento, resumo...): a mensagem
            // de antes explica melhor o que fazer.
            if matches!(r.motivo, nfe_assinatura::Motivo::Estrutura | nfe_assinatura::Motivo::Malformado) {
                ler_nota(xml, aceita_nfce)?;
            }
            let (frase, detalhe) = frase_da_recusa(&r);
            if let Some(d) = detalhe {
                anotar_recusa(&d);
            }
            return Err(frase);
        }
    };
    let inf = v.doc.get_node(v.inf).ok_or("nota verificada sem o nó infNFe")?;
    let nota = nota_do_no(v.doc.root_element(), inf, aceita_nfce)?;
    // Em Peças, a ausência do protocolo é permitida. Um protocolo presente
    // que contradiz a nota precisa ser recusado antes de reservar a chave no lote.
    if aceita_nfce && !nota.incoerencia.is_empty() {
        return Err(format!("Não consegui conferir este XML porque {}. Peça outro arquivo.", nota.incoerencia));
    }
    Ok(NotaVerificada { nota, prova: v.prova })
}

/// A recusa da assinatura: a frase da tela (simples, com o que fazer) e, à parte, o detalhe técnico para o registro.
fn frase_da_recusa(r: &nfe_assinatura::Recusa) -> (String, Option<String>) {
    let frase = format!("{r} Peça ao fornecedor o XML original ou baixe-o no portal da SEFAZ.");
    (frase, r.detalhe_tecnico().map(|d| format!("{:?}: {d}", r.motivo)))
}

/// BUG-20261128-XMSG (B-3 da revisão): a frase única de "não há nota que dê para ler", com o que fazer.
pub const TEXTO_SEM_NOTA: &str =
    "O arquivo não tem uma nota fiscal que dê para ler: ele está incompleto ou não é o XML \
de uma nota. Peça o arquivo de novo ao fornecedor ou baixe-o no portal da SEFAZ.";

/// B-9 da revisão: o arquivo tem mais de uma nota (um lote): a frase diz isso, e o que fazer.
pub const TEXTO_VARIAS_NOTAS: &str =
    "O arquivo tem mais de uma nota fiscal. Separe uma nota por arquivo e escolha de novo.";

const ANOTACOES_MAXIMAS: usize = 20;

/// O que anotar na recusa número `n` (contando do 0) desta execução: o motivo, um aviso de que as próximas não são
/// anotadas, ou nada (B-4 da revisão: no máximo `ANOTACOES_MAXIMAS` linhas, para não empurrar o resto do registro).
fn anotacao(n: usize, motivo: &str) -> Option<String> {
    match n {
        n if n < ANOTACOES_MAXIMAS => Some(format!("XML de nota recusado pelo leitor: {motivo}")),
        n if n == ANOTACOES_MAXIMAS => Some("XML de nota recusado: as próximas recusas não são anotadas".to_string()),
        _ => None,
    }
}

fn anotar_recusa(motivo: &str) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static ANOTADAS: AtomicUsize = AtomicUsize::new(0);
    if let Some(linha) = anotacao(ANOTADAS.fetch_add(1, Ordering::Relaxed), motivo) {
        crate::registro::anotar(&linha);
    }
}

fn ler_nota(xml: &str, aceita_nfce: bool) -> Result<NotaXml, String> {
    if crate::integracoes::arquivos::notas_no_texto(xml) > 1 {
        return Err(TEXTO_VARIAS_NOTAS.into());
    }
    // Alguns arquivos vêm com BOM ou espaços antes da declaração.
    let xml = xml.trim_start_matches('\u{feff}').trim_start();
    // O leitor é recursivo: arquivo profundo demais derrubaria o programa.
    if nfe_assinatura::profundidade_excessiva(xml, nfe_assinatura::PROFUNDIDADE_MAXIMA) {
        return Err("O arquivo não é um XML de NF-e válido (aninhamento profundo demais).".into());
    }
    // BUG-20261128-XMSG: o motivo técnico do leitor (em inglês) vai só para o registro do programa, no máximo
    // `ANOTACOES_MAXIMAS` vezes por execução (uma pasta com milhares de arquivos ruins não empurra o resto para fora).
    let doc = Document::parse(xml).map_err(|e| {
        anotar_recusa(&e.to_string());
        TEXTO_SEM_NOTA.to_string()
    })?;
    let raiz = doc.root_element();
    // M-1 da R4 do BUG-20261128-XDCL: o CT-e e o MDF-e citam as notas transportadas em `infNFe` (só com a chave); eles
    // são reconhecidos antes, para não serem lidos como se fossem uma nota.
    if descendente(raiz, "infCte").is_some() {
        return Err("Este XML é de um CT-e (frete), não de uma NF-e. Digite o valor do frete na compra.".into());
    }
    if descendente(raiz, "infMDFe").is_some() {
        return Err(
            "Este XML é de um MDF-e (manifesto de carga): não é de uma NF-e. Escolha o XML da nota da mercadoria."
                .into(),
        );
    }
    let inf = descendente(raiz, "infNFe").ok_or_else(|| {
        let nome = raiz.tag_name().name();
        if nome.contains("resNFe") || nome.contains("procEvento") || nome.contains("evento") {
            "Este XML é um resumo ou um evento, não a nota completa. Baixe o XML completo da NF-e.".to_string()
        } else {
            "Este XML não é de uma NF-e.".to_string()
        }
    })?;
    nota_do_no(raiz, inf, aceita_nfce)
}

/// Lê os dados de `inf` (o nó `infNFe`); `raiz` só serve para o protocolo.
fn nota_do_no(raiz: Node, inf: Node, aceita_nfce: bool) -> Result<NotaXml, String> {
    let ide = campo_unico(inf, "ide")?;
    if let Some(no) = ide {
        for nome in ["tpNF", "finNFe", "natOp", "mod", "nNF", "serie", "dhEmi", "dEmi"] {
            indicador_unico(no, nome)?;
        }
    }
    let modelo = texto(ide, "mod");
    if modelo == "65" && !aceita_nfce {
        return Err("Este XML é de uma NFC-e (cupom de consumidor). A entrada de compra usa NF-e (modelo 55).".into());
    }
    let id = inf.attribute("Id").unwrap_or_default();
    // "NFe" + 44 posições; desde o CNPJ alfanumérico (NT Conjunta 2025.001)
    // as posições do CNPJ podem ter letras maiúsculas.
    let id = id.trim();
    let chave: String = id.strip_prefix("NFe").unwrap_or(id).chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let emissao = {
        let dh = texto(ide, "dhEmi");
        let dh = if dh.is_empty() { texto(ide, "dEmi") } else { dh };
        match data_do_xml(&dh) {
            Some(d) => d.to_string(),
            None => return Err("A data de emissão da nota está em formato inválido.".into()),
        }
    };

    let emit = campo_unico(inf, "emit")?;
    let dest = campo_unico(inf, "dest")?;
    for grupo in [emit, dest].into_iter().flatten() {
        for nome in ["CNPJ", "CPF", "xNome"] {
            indicador_unico(grupo, nome)?;
        }
        if filho(grupo, "CNPJ").is_some() && filho(grupo, "CPF").is_some() {
            return Err("A nota traz dois documentos para a mesma pessoa. Peça uma cópia correta.".into());
        }
    }
    let emitente = pessoa_do_grupo(emit, "enderEmit");
    let destinatario_dados = pessoa_do_grupo(dest, "enderDest");
    let destinatario = destinatario_dados.documento.clone();

    let mut itens = Vec::new();
    for det in inf.children().filter(|n| n.is_element() && n.tag_name().name() == "det") {
        let prod = campo_unico(det, "prod")?;
        if let Some(no) = prod {
            for nome in
                ["CFOP", "cProd", "xProd", "uCom", "qCom", "cEAN", "cEANTrib", "cBarra", "cBarraTrib", "NCM", "CEST"]
            {
                indicador_unico(no, nome)?;
            }
        }
        let imposto = campo_unico(det, "imposto")?;
        let grupo_icms = imposto.map(|i| campo_unico(i, "ICMS")).transpose()?.flatten();
        let mut grupos = grupo_icms.into_iter().flat_map(|i| i.children().filter(|n| n.is_element()));
        let icms = grupos.next();
        if grupos.next().is_some() {
            return Err("O item traz o ICMS repetido. Peça ao fornecedor uma cópia correta da nota.".into());
        }
        let cst_icms = {
            let c = texto(icms, "CSOSN");
            if c.is_empty() {
                texto(icms, "CST")
            } else {
                c
            }
        };
        let icms_st = somar_xml(dinheiro(icms, "vICMSST")?, dinheiro(icms, "vFCPST")?)?;
        let grupo_ipi = imposto.map(|i| campo_unico(i, "IPI")).transpose()?.flatten();
        let ipi = grupo_ipi.map(|i| campo_unico(i, "IPITrib")).transpose()?.flatten();
        let pis = imposto.and_then(|i| filho(i, "PIS")).and_then(|i| i.children().find(|n| n.is_element()));
        let c_ean = ler_codigo_barras_xml(prod, "cEAN", true);
        let c_ean_trib = ler_codigo_barras_xml(prod, "cEANTrib", true);
        let c_barra = ler_codigo_barras_xml(prod, "cBarra", false);
        let c_barra_trib = ler_codigo_barras_xml(prod, "cBarraTrib", false);
        let (gtin_comercial, origem_comercial) = if !c_ean.is_empty() {
            (c_ean.clone(), "cEAN".to_string())
        } else if !c_barra.is_empty() {
            (c_barra.clone(), "cBarra".to_string())
        } else {
            (String::new(), String::new())
        };
        let (gtin_tributavel, origem_tributavel) = if !c_ean_trib.is_empty() {
            (c_ean_trib.clone(), "cEANTrib".to_string())
        } else if !c_barra_trib.is_empty() {
            (c_barra_trib.clone(), "cBarraTrib".to_string())
        } else {
            (String::new(), String::new())
        };
        let gtin = if !gtin_comercial.is_empty() { gtin_comercial.clone() } else { gtin_tributavel.clone() };
        let mut gtins = Vec::new();
        for (origem, tipo, codigo) in [
            ("cEAN", "comercial", &c_ean),
            ("cBarra", "comercial", &c_barra),
            ("cEANTrib", "tributavel", &c_ean_trib),
            ("cBarraTrib", "tributavel", &c_barra_trib),
        ] {
            if !codigo.is_empty()
                && !gtins.iter().any(|g: &GtinXml| g.codigo == *codigo && g.tipo == tipo && g.origem == origem)
            {
                gtins.push(GtinXml { codigo: codigo.clone(), tipo: tipo.to_string(), origem: origem.to_string() });
            }
        }
        let cfop = texto(prod, "CFOP");
        let item = ItemXml {
            codigo: texto(prod, "cProd"),
            gtin,
            gtin_comercial,
            origem_comercial,
            gtin_tributavel,
            origem_tributavel,
            c_ean,
            c_ean_trib,
            c_barra,
            c_barra_trib,
            gtins,
            descricao: texto(prod, "xProd"),
            ncm: texto(prod, "NCM"),
            cest: texto(prod, "CEST"),
            cfop,
            unidade: texto(prod, "uCom").to_uppercase(),
            quantidade: decimal(&texto(prod, "qCom"), 3)?,
            valor_produtos: dinheiro(prod, "vProd")?,
            frete: dinheiro(prod, "vFrete")?,
            seguro: dinheiro(prod, "vSeg")?,
            desconto: dinheiro(prod, "vDesc")?,
            outras: dinheiro(prod, "vOutro")?,
            ipi: dinheiro(ipi, "vIPI")?,
            icms_st,
            origem: texto(icms, "orig").parse().unwrap_or(0),
            cst_icms,
            cst_pis: texto(pis, "CST"),
        };
        if item.quantidade <= 0 {
            return Err(format!("O item \"{}\" está com quantidade zero no XML.", item.descricao));
        }
        itens.push(item);
    }
    if itens.is_empty() {
        return Err("A nota não tem itens.".into());
    }

    let mut duplicatas = Vec::new();
    if let Some(cobr) = campo_unico(inf, "cobr")? {
        for dup in cobr.children().filter(|n| n.is_element() && n.tag_name().name() == "dup") {
            indicador_unico(dup, "nDup")?;
            indicador_unico(dup, "dVenc")?;
            let valor = dinheiro(Some(dup), "vDup")?;
            if valor <= 0 {
                return Err("Há uma parcela sem valor válido. Peça ao fornecedor uma cópia correta da nota.".into());
            }
            // Sem data utilizável, a parcela continua na conferência da compra.
            let vencimento = crate::fiscal::ler_data(&texto(Some(dup), "dVenc")).ok().flatten().unwrap_or_default();
            duplicatas.push(Duplicata { numero: texto(Some(dup), "nDup"), vencimento, valor });
        }
    }

    let tot = campo_unico(inf, "total")?.map(|t| campo_unico(t, "ICMSTot")).transpose()?.flatten();
    let bloco_protocolo = descendente(raiz, "protNFe");
    let autorizada = bloco_protocolo
        .and_then(|p| descendente(p, "cStat"))
        .and_then(|n| n.text())
        .map(cstat_autorizado)
        .unwrap_or(false);
    // O status diz se a nota foi autorizada. A referência precisa ser desta nota em qualquer status.
    let incoerencia = if bloco_protocolo.is_some() { conferir_coerencia(raiz, inf, &chave) } else { String::new() };
    let protocolo =
        bloco_protocolo.and_then(|p| filho(p, "infProt")).map(|p| texto(Some(p), "nProt")).unwrap_or_default();
    Ok(NotaXml {
        incoerencia,
        protocolo,
        chave,
        modelo,
        numero: texto(ide, "nNF"),
        serie: texto(ide, "serie"),
        emissao,
        natureza: texto(ide, "natOp"),
        tipo: texto(ide, "tpNF"),
        finalidade: texto(ide, "finNFe"),
        emitente,
        destinatario,
        destinatario_dados,
        autorizada,
        itens,
        total_produtos: dinheiro(tot, "vProd")?,
        frete: dinheiro(tot, "vFrete")?,
        seguro: dinheiro(tot, "vSeg")?,
        desconto: dinheiro(tot, "vDesc")?,
        outras: dinheiro(tot, "vOutro")?,
        ipi: dinheiro(tot, "vIPI")?,
        icms_st: somar_xml(dinheiro(tot, "vST")?, dinheiro(tot, "vFCPST")?)?,
        total: dinheiro(tot, "vNF")?,
        duplicatas,
    })
}

/// Soma de dois valores da nota, com o limite comum (R-10).
fn somar_xml(a: i64, b: i64) -> Result<i64, String> {
    crate::numeros::somar([a, b]).ok_or_else(|| "Um valor da nota é grande demais.".to_string())
}

/// Início "AAAA-MM-DD" de uma data do XML (com ou sem hora e fuso), só com
/// algarismos ASCII e mês/dia possíveis. Qualquer outra coisa: `None`.
/// Nunca fatia texto sem conferir antes (R-02).
pub fn data_do_xml(t: &str) -> Option<&str> {
    let b = t.as_bytes();
    if b.len() < 10 || (b.len() > 10 && b[10] != b'T') {
        return None;
    }
    let algarismos = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    if !(algarismos(0..4) && b[4] == b'-' && algarismos(5..7) && b[7] == b'-' && algarismos(8..10)) {
        return None;
    }
    // Daqui em diante os 10 primeiros bytes são ASCII: fatiar é seguro.
    crate::fiscal::ler_data(&t[..10]).ok().flatten()?;
    Some(&t[..10])
}

/// Dígito verificador da chave de acesso (módulo 11, pesos 2 a 9). Letras
/// (CNPJ alfanumérico) valem o código ASCII − 48, como no próprio CNPJ.
pub fn digito_da_chave(chave43: &str) -> Option<u32> {
    let mut soma = 0;
    for (i, c) in chave43.chars().rev().enumerate() {
        soma += crate::documento::valor_no_digito(c)? * (2 + (i as u32 % 8));
    }
    let resto = soma % 11;
    Some(if resto < 2 { 0 } else { 11 - resto })
}

/// Formato da chave de acesso: 44 posições, todas números, menos as 12
/// primeiras do CNPJ (posições 7 a 18), que podem ser letras maiúsculas.
pub fn chave_formato(chave: &str) -> bool {
    let c: Vec<char> = chave.chars().collect();
    c.len() == 44
        && c.iter().enumerate().all(|(i, x)| x.is_ascii_digit() || ((6..18).contains(&i) && x.is_ascii_uppercase()))
}

/// Confere se a chave de acesso, os dados da nota, a assinatura e o
/// protocolo da SEFAZ falam da mesma nota (coerência entre campos). É uma
/// verificação ADICIONAL: a prova de que o conteúdo é o que foi assinado é a
/// de `nfe_assinatura` (PEND-09), feita antes. Devolve "" se tudo bate, ou o
/// que não bate.
fn conferir_coerencia(raiz: Node, inf: Node, chave: &str) -> String {
    if !chave_formato(chave) {
        return "a chave de acesso não tem 44 posições válidas".into();
    }
    if inf.attribute("Id").map(str::trim) != Some(&format!("NFe{chave}")) {
        return "a identificação da nota não é a chave de acesso".into();
    }
    if digito_da_chave(&chave[..43]) != chave[43..].parse().ok() {
        return "o dígito da chave de acesso está errado".into();
    }
    let ide = filho(inf, "ide");
    let emit = filho(inf, "emit");
    // Partes da chave: UF(2) AAMM(4) CNPJ(14) modelo(2) série(3) número(9)
    // tipo de emissão(1) código(8) dígito(1).
    let doc_emit = {
        let c = texto(emit, "CNPJ");
        if c.is_empty() {
            format!("000{}", texto(emit, "CPF"))
        } else {
            c
        }
    };
    let emissao = {
        let dh = texto(ide, "dhEmi");
        if dh.is_empty() {
            texto(ide, "dEmi")
        } else {
            dh
        }
    };
    // R-02: a data vem de fora; só a usa se for AAAA-MM-DD em ASCII.
    let Some(data) = data_do_xml(&emissao) else {
        return "a data de emissão está em formato inválido".into();
    };
    let aamm = format!("{}{}", &data[2..4], &data[5..7]);
    let com_zeros = |t: String, n: usize| if t.is_empty() { t } else { format!("{t:0>n$}") };
    let partes = [
        ("UF", 0..2, texto(ide, "cUF")),
        ("data", 2..6, aamm),
        ("CNPJ do fornecedor", 6..20, doc_emit),
        ("modelo", 20..22, texto(ide, "mod")),
        ("série", 22..25, com_zeros(texto(ide, "serie"), 3)),
        ("número", 25..34, com_zeros(texto(ide, "nNF"), 9)),
        ("tipo de emissão", 34..35, texto(ide, "tpEmis")),
        ("código", 35..43, com_zeros(texto(ide, "cNF"), 8)),
        ("dígito", 43..44, texto(ide, "cDV")),
    ];
    for (nome, faixa, valor) in partes {
        // Campo que não veio no XML não é conferido (o dígito já garante a chave).
        if !valor.is_empty() && chave[faixa] != *valor {
            return format!("{nome} da nota não bate com a chave de acesso");
        }
    }
    let Some(assinatura) = descendente(raiz, "Signature") else {
        return "a nota não tem assinatura digital".into();
    };
    let referencia = descendente(assinatura, "Reference").and_then(|r| r.attribute("URI")).unwrap_or_default();
    if referencia.trim() != format!("#NFe{chave}") {
        return "a assinatura é de outra nota".into();
    }
    let resumo = descendente(assinatura, "DigestValue").and_then(|n| n.text()).unwrap_or_default().trim().to_string();
    let Some(prot) = descendente(raiz, "protNFe").and_then(|p| filho(p, "infProt")) else {
        return "falta o protocolo da SEFAZ".into();
    };
    if texto(Some(prot), "chNFe") != chave {
        return "o protocolo da SEFAZ é de outra nota".into();
    }
    if texto(Some(prot), "nProt").is_empty() {
        return "o protocolo da SEFAZ está sem número".into();
    }
    let dig = texto(Some(prot), "digVal");
    if resumo.is_empty() || dig.is_empty() || resumo != dig {
        return "o conteúdo da nota não é o que a SEFAZ autorizou (o resumo não bate)".into();
    }
    String::new()
}

/// XML de exemplo para os testes (uma nota com 3 itens).
#[cfg(test)]
pub const EXEMPLO: &str = include_str!("../../tests/pki/xml/r13_venda.xml");

#[cfg(test)]
mod testes {
    use super::*;

    /// Só contam as chaves de outras notas: nem a da própria nota, nem o código de barras do boleto, que também tem 44
    /// algarismos.
    #[test]
    fn as_chaves_citadas_sao_as_de_outras_notas() {
        assert!(chaves_citadas(EXEMPLO).is_empty());
        let (a, b) = ("35261211222333000181550010000007771000000000", "35261211222333000181550010000008881000000000");
        let boleto = "34191790010104351004791020150008291070026000";
        let info = format!("<infCpl>Ref. NF-e {b}. Boleto {boleto}. NF-e {a}</infCpl><refNFe>{a}</refNFe></infNFe>");
        assert_eq!(chaves_citadas(&EXEMPLO.replace("</infNFe>", &info)), [a, b]);
        assert!(chaves_citadas("").is_empty());
    }

    /// C-1 da R5: o XML de compra "autorizado com alerta" (cStat 120, NT 2026.002) é autorizado.
    #[test]
    fn r5_c1_xml_com_alerta_120_e_autorizado() {
        let com_alerta = EXEMPLO.replace("<cStat>100</cStat>", "<cStat>120</cStat>");
        assert!(com_alerta.contains("<cStat>120</cStat>"));
        assert!(ler(&com_alerta).unwrap().autorizada);
        let recusada = EXEMPLO.replace("<cStat>100</cStat>", "<cStat>225</cStat>");
        assert!(!ler(&recusada).unwrap().autorizada);
    }

    /// O certificado recusado na conferência da nota de compra: a tela diz o que houve e o que fazer; o nome técnico do
    /// motivo ("UnknownIssuer", "keyCertSign") vai só ao registro.
    #[test]
    fn a_recusa_do_certificado_nao_mostra_o_nome_tecnico() {
        let ancoras = crate::nfe_assinatura::Ancoras::de_teste();
        let cadeia = "O certificado do emitente não é de uma autoridade certificadora da ICP-Brasil reconhecida.";
        let uso = "O certificado do emitente não é de assinatura de nota fiscal.";
        let certificado = "O certificado digital do emitente não pôde ser aceito.";
        for (arquivo, inicio, no_registro) in [
            ("autoassinado.xml", cadeia, "Cadeia: "),
            ("adulterada_reassinada_propria.xml", cadeia, "Cadeia: "),
            ("raiz_falsa_mesmo_nome.xml", cadeia, "Cadeia: "),
            ("ac_sem_keycertsign.xml", cadeia, "Cadeia: AC sem keyCertSign"),
            ("folha_ca.xml", uso, "Uso: "),
            ("rsa1024.xml", certificado, "Certificado: "),
        ] {
            let caminho = format!("{}/tests/pki/xml/{arquivo}", env!("CARGO_MANIFEST_DIR"));
            let xml = std::fs::read_to_string(caminho).unwrap();
            let frase = ler_verificada(&xml, ancoras).err().expect(arquivo);
            assert_eq!(
                frase,
                format!("{inicio} Peça ao fornecedor o XML original ou baixe-o no portal da SEFAZ."),
                "{arquivo}"
            );
            let recusa = nfe_assinatura::verificar(&xml, ancoras).err().expect(arquivo);
            let (na_tela, detalhe) = frase_da_recusa(&recusa);
            assert_eq!(na_tela, frase, "{arquivo}");
            let detalhe = detalhe.unwrap_or_default();
            assert!(detalhe.starts_with(no_registro) && detalhe.len() > "Cadeia: ".len(), "{arquivo}: {detalhe}");
        }
    }

    #[test]
    fn decimais() {
        assert_eq!(decimal("123.45", 2).unwrap(), 12345);
        assert_eq!(decimal("10", 2).unwrap(), 1000);
        assert_eq!(decimal("0.005", 2).unwrap(), 1);
        assert_eq!(decimal("2.0000", 3).unwrap(), 2000);
        assert_eq!(decimal("1.2345", 3).unwrap(), 1235);
        assert!(decimal("1,5", 2).is_err());
    }

    #[test]
    fn rev4_chave_propria_com_aspas_simples_e_referencia_alfanumerica() {
        let xml = EXEMPLO.replace('"', "'");
        assert!(chaves_citadas(&xml).is_empty());
        let chave = ler(&alfa("alfa_ok.xml")).unwrap().chave;
        let xml = EXEMPLO.replace("</ide>", &format!("<NFref><refNFe>{chave}</refNFe></NFref></ide>"));
        assert_eq!(chaves_citadas(&xml), [chave]);
    }

    #[test]
    fn rev4_xml_nao_escolhe_entre_dois_destinatarios_ou_duas_quantidades() {
        for (fim, extra) in [
            ("</infNFe>", "<dest/>"),
            ("</dest>", "<CNPJ/>"),
            ("</prod>", "<qCom>2</qCom>"),
            ("</prod>", "<uCom>CX</uCom>"),
            ("</prod>", "<vProd>1.00</vProd>"),
            ("</qCom>", "<!--x-->2"),
            ("</vProd>", "<!--x-->1"),
            ("</dup>", "<vDup>1.00</vDup>"),
            ("</infNFe>", "<cobr/>"),
            ("</ICMSTot>", "<vNF>1.00</vNF>"),
        ] {
            let xml = EXEMPLO.replacen(fim, &format!("{extra}{fim}"), 1);
            assert_ne!(xml, EXEMPLO);
            assert!(ler(&xml).is_err(), "{fim} {extra}");
        }
    }

    #[test]
    fn rev4_xml_nao_perde_parcela_ou_aceita_numero_invalido() {
        for (campo, valor) in [("vDup", ""), ("vDup", "-1"), ("vProd", "-1"), ("qCom", "++1")] {
            let inicio = EXEMPLO.find(&format!("<{campo}>")).unwrap() + campo.len() + 2;
            let fim = EXEMPLO.find(&format!("</{campo}>")).unwrap();
            let mut xml = EXEMPLO.to_string();
            xml.replace_range(inicio..fim, valor);
            assert!(ler(&xml).is_err(), "{campo} {valor}");
        }
        assert_eq!(data_do_xml("2026-02-29"), None);
        assert_eq!(data_do_xml("2028-02-29"), Some("2028-02-29"));
    }

    #[test]
    fn r13_operacao_com_conteudo_dividido_nao_escolhe_o_primeiro_trecho() {
        for (fim, extra) in [
            ("</tpNF>", "<outro/>0"),
            ("</finNFe>", "<!--x-->4"),
            ("</natOp>", "<a/>remessa"),
            ("</CFOP>", "<!--x-->5901"),
        ] {
            let xml = EXEMPLO.replacen(fim, &format!("{extra}{fim}"), 1);
            assert_ne!(xml, EXEMPLO);
            assert!(ler(&xml).is_err(), "{fim}");
        }
    }

    #[test]
    fn r13_campos_repetidos_nao_escolhem_a_primeira_operacao() {
        for (fim, repetido) in [
            ("</ide>", "<tpNF>0</tpNF>"),
            ("</ide>", "<finNFe>1</finNFe><finNFe>4</finNFe>"),
            ("</ide>", "<natOp>DEVOLUCAO</natOp>"),
            ("</prod>", "<CFOP>5915</CFOP>"),
            ("</infNFe>", "<ide><tpNF>0</tpNF></ide>"),
            ("</det>", "<prod><CFOP>5915</CFOP></prod>"),
        ] {
            let alterado = EXEMPLO.replacen(fim, &format!("{repetido}{fim}"), 1);
            assert_ne!(alterado, EXEMPLO);
            let motivo = ler(&alterado).expect_err("informações repetidas na mesma operação ou linha");
            assert!(motivo.contains("repetid"), "{motivo}");
        }
        // O mesmo CFOP em linhas diferentes é válido.
        assert_eq!(ler(EXEMPLO).unwrap().itens.len(), 3);
    }

    #[test]
    fn le_nota_de_exemplo() {
        let n = ler(EXEMPLO).unwrap();
        assert_eq!(n.chave.len(), 44);
        assert_eq!(n.numero, "12345");
        assert_eq!(n.emissao, "2026-10-08");
        assert_eq!(n.emitente.documento, "11222333000181");
        assert_eq!(n.emitente.uf, "SP");
        assert!(n.autorizada);
        assert_eq!(n.itens.len(), 3);
        assert_eq!(n.itens[0].quantidade, 10_000);
        assert_eq!(n.itens[0].gtin, "7891234567895");
        assert_eq!(n.itens[1].gtin, "");
        assert_eq!(n.itens[2].cst_pis, "04");
        assert_eq!(n.total, 1_10050);
        assert_eq!(n.duplicatas.len(), 2);
        assert_eq!(n.duplicatas[0], Duplicata { numero: "001".into(), vencimento: "2026-11-07".into(), valor: 55_025 });
        assert_eq!(n.duplicatas[1].vencimento, "2026-12-07");
    }

    fn alfa(nome: &str) -> String {
        std::fs::read_to_string(format!("{}/tests/pki/xml/{nome}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// PEND-19: a chave de acesso com CNPJ alfanumérico (letras nas posições 7
    /// a 18) e o dígito calculado com ASCII − 48 (NT Conjunta 2025.001).
    #[test]
    fn pend19_chave_com_cnpj_alfanumerico() {
        // Conta feita à mão em tests/pki/gerar_alfanumerico.py.
        assert_eq!(digito_da_chave("35261012ABC34501DE3555001000012345100000001"), Some(5));
        assert_eq!(digito_da_chave("3526101122233300018155001000012345100000001"), Some(4), "numérica igual");
        assert_eq!(digito_da_chave("35261012abc34501DE3555001000012345100000001"), None, "minúscula não vale");
        assert!(chave_formato("35261012ABC34501DE35550010000123451000000015"));
        assert!(chave_formato("35261011222333000181550010000123451000000014"));
        assert!(!chave_formato("35261012ABC34501DEX5550010000123451000000015"), "letra no dígito do CNPJ");
        assert!(!chave_formato("A5261012ABC34501DE35550010000123451000000015"), "letra fora do CNPJ");
        assert!(!chave_formato("35261012ABC34501DE3555001000012345100000001"), "43 posições");

        let v = ler_verificada(&alfa("alfa_ok.xml"), crate::nfe_assinatura::Ancoras::de_teste()).unwrap();
        let n = v.nota;
        assert_eq!(n.chave, "35261012ABC34501DE35550010000123451000000015");
        assert_eq!(n.emitente.documento, "12ABC34501DE35");
        assert!(n.autorizada);
        assert_eq!(n.incoerencia, "", "chave, CNPJ, dígito e protocolo batem");

        // Letra minúscula na chave: fora do padrão, nunca passa como coerente.
        let r = ler_verificada(&alfa("alfa_chave_minuscula.xml"), crate::nfe_assinatura::Ancoras::de_teste());
        assert_eq!(r.unwrap().nota.incoerencia, "a chave de acesso não tem 44 posições válidas");
    }

    /// BUG-20261128-XDCL: a nota com a declaração XML estragada (`??xml … ?>`, como a de um fornecedor em 28/11/2026)
    /// abre pelo caminho de verdade (o texto do arquivo e a nota de cadastro verificada), e a assinatura confere, porque
    /// a declaração fica fora da parte assinada.
    #[test]
    fn xdcl_nota_com_declaracao_estragada_abre_e_a_assinatura_confere() {
        let certo = alfa("alfa_ok.xml");
        assert!(certo.starts_with("<?xml"));
        let utf16: Vec<u8> =
            [0xFF, 0xFE].into_iter().chain(certo.encode_utf16().flat_map(|c| c.to_le_bytes())).collect();
        for (caso, bytes) in [
            ("a declaração estragada", format!("?{}", &certo[1..]).into_bytes()),
            ("lixo antes e depois", format!("arquivo exportado em 28/11\r\n{certo}\r\n-- fim --\0\0").into_bytes()),
            ("UTF-16", utf16),
        ] {
            let texto = crate::integracoes::arquivos::texto_do_xml(&bytes);
            let v = ler_cadastro_verificada(&texto, crate::nfe_assinatura::Ancoras::de_teste())
                .unwrap_or_else(|e| panic!("{caso}: a nota não abriu: {e}"));
            assert_eq!(v.nota.chave, "35261012ABC34501DE35550010000123451000000015", "{caso}");
            assert_eq!(v.nota.incoerencia, "", "{caso}");
        }
    }

    /// B-5 da revisão: a nota assinada dentro de um embrulho que abre como XML e que leva a declaração do espaço de
    /// nomes no lugar dela: a nota é extraída com a declaração repetida, e a assinatura confere igual.
    #[test]
    fn xdcl_nota_extraida_de_um_embrulho_confere_a_assinatura() {
        let certo = alfa("alfa_ok.xml");
        let ns = " xmlns=\"http://www.portalfiscal.inf.br/nfe\"";
        let i = certo.find("<nfeProc").unwrap();
        let fim_tag = i + certo[i..].find('>').unwrap();
        assert!(certo[i..fim_tag].contains(ns), "a nota de teste declara o espaço de nomes no nfeProc");
        let sem_ns = format!("{}{}", certo[i..fim_tag].replacen(ns, "", 1), &certo[fim_tag..]);
        // B-6 da R4: o embrulho também declara um prefixo que a nota não usa; ele não pode entrar na nota.
        let embrulho = format!(
            "<pagina{ns} xmlns:soap=\"http://schemas.xmlsoap.org/soap/envelope/\"><titulo>Nota baixada</titulo>{sem_ns}</pagina>"
        );
        let texto = crate::integracoes::arquivos::texto_do_xml(embrulho.as_bytes());
        assert!(texto.starts_with("<nfeProc"), "{}", &texto[..60]);
        let v = ler_cadastro_verificada(&texto, crate::nfe_assinatura::Ancoras::de_teste()).expect("a nota abre");
        assert_eq!(v.nota.chave, "35261012ABC34501DE35550010000123451000000015");
        assert_eq!(v.nota.incoerencia, "");
    }

    /// B-9 e B-4 da revisão: mais de uma nota no arquivo tem a frase própria; o registro anota no máximo 20 recusas.
    #[test]
    fn xdcl_varias_notas_e_o_limite_do_registro() {
        let lote = "<enviNFe><NFe><infNFe Id=\"a\"/></NFe><NFe><infNFe Id=\"b\"/></NFe></enviNFe>";
        let a = crate::nfe_assinatura::Ancoras::de_teste();
        assert_eq!(ler(lote).unwrap_err(), TEXTO_VARIAS_NOTAS);
        assert_eq!(ler_cadastro_verificada(lote, a).err().unwrap(), TEXTO_VARIAS_NOTAS);
        let texto = crate::integracoes::arquivos::texto_do_xml(format!("lixo {lote}").as_bytes());
        assert_eq!(ler_verificada(&texto, a).err().unwrap(), TEXTO_VARIAS_NOTAS);
        assert!(anotacao(0, "x").unwrap().contains("x"));
        assert!(anotacao(ANOTACOES_MAXIMAS - 1, "x").is_some());
        assert!(anotacao(ANOTACOES_MAXIMAS, "x").unwrap().contains("não são anotadas"));
        assert_eq!(anotacao(ANOTACOES_MAXIMAS + 1, "x"), None);
    }

    /// M-1 da R4: um CT-e (frete) que cita várias notas transportadas (`infNFe` sem atributos, com a chave) continua
    /// sendo um CT-e, e não "mais de uma nota"; o mesmo para um MDF-e. B-3: uma nota única com `infNFeSupl`, o QR Code em
    /// CDATA e comentários que citam `<infNFe Id=…>` nunca conta como várias.
    #[test]
    fn xdcl_cte_com_varias_chaves_e_nota_unica_com_comentarios() {
        let cte = "<cteProc><CTe><infCte Id=\"CTe1\"><infCTeNorm><infDoc><infNFe><chave>1</chave></infNFe>\
                   <infNFe><chave>2</chave></infNFe></infDoc></infCTeNorm></infCte></CTe></cteProc>";
        for texto in [cte.to_string(), crate::integracoes::arquivos::texto_do_xml(format!("lixo {cte}").as_bytes())] {
            let e = ler(&texto).unwrap_err();
            assert!(e.contains("CT-e"), "{e}");
            let a = crate::nfe_assinatura::Ancoras::de_teste();
            let v = ler_cadastro_verificada(&texto, a).err().unwrap();
            assert!(v.contains("CT-e"), "{v}");
        }
        let mdfe = "<mdfeProc><MDFe><infMDFe Id=\"MDFe1\"><infDoc><infMunDescarga><infNFe><chNFe>1</chNFe></infNFe>\
                    <infNFe><chNFe>2</chNFe></infNFe></infMunDescarga></infDoc></infMDFe></MDFe></mdfeProc>";
        // B-3 da R6: o MDF-e também pelos caminhos da tela (a nota verificada, de cadastro e de compra) e com lixo na
        // frente.
        for texto in [mdfe.to_string(), crate::integracoes::arquivos::texto_do_xml(format!("lixo {mdfe}").as_bytes())] {
            let e = ler(&texto).unwrap_err();
            assert!(e.contains("MDF-e") && e.contains("não é de uma NF-e"), "{e}");
            let a = crate::nfe_assinatura::Ancoras::de_teste();
            let v = ler_cadastro_verificada(&texto, a).err().unwrap();
            assert!(v.contains("MDF-e") && v.contains("não é de uma NF-e"), "{v}");
            let v = ler_verificada(&texto, a).err().unwrap();
            assert!(v.contains("MDF-e") && v.contains("não é de uma NF-e"), "{v}");
        }
        let unica =
            "<nfeProc><NFe><!-- <infNFe Id=\"x\"> --><!--> <infNFe Id=\"z\"> --><infNFe Id=\"NFe1\" versao=\"4.00\"/>\
                     <infNFeSupl><qrCode><![CDATA[<infNFe Id=\"y\">]]></qrCode></infNFeSupl></NFe></nfeProc>";
        assert_eq!(crate::integracoes::arquivos::notas_no_texto(unica), 1);
        assert_ne!(ler(unica).err().unwrap_or_default(), TEXTO_VARIAS_NOTAS);
    }

    #[test]
    fn recusa_o_que_nao_e_nfe() {
        // BUG-20261128-XMSG: a recusa fala português, sem o texto técnico do leitor de XML (em inglês).
        let e = ler("isto não é xml").unwrap_err();
        for ingles in ["token", "unknown", "expected", "unexpected", "at 1:"] {
            assert!(!e.contains(ingles), "{e}");
        }
        assert_eq!(e, TEXTO_SEM_NOTA);
        let r = crate::nfe_assinatura::verificar_para_cadastro("<<<", crate::nfe_assinatura::Ancoras::de_teste())
            .expect_err("recusa");
        assert_eq!(r.to_string(), "O arquivo não tem uma nota fiscal que dê para ler.");
        // Pelo caminho da tela (a nota verificada, de cadastro e de compra), a mesma frase, com o que fazer.
        for texto in ["<<<", "isto não é xml"] {
            let a = crate::nfe_assinatura::Ancoras::de_teste();
            assert_eq!(ler_cadastro_verificada(texto, a).err().unwrap(), TEXTO_SEM_NOTA);
            assert_eq!(ler_verificada(texto, a).err().unwrap(), TEXTO_SEM_NOTA);
        }
        assert!(ler("<cteProc><CTe><infCte/></CTe></cteProc>").unwrap_err().contains("CT-e"));
        assert!(ler("<resNFe><chNFe>1</chNFe></resNFe>").unwrap_err().contains("resumo"));
    }

    #[test]
    fn data_malformada_nao_derruba() {
        // R-02: datas boas, com e sem hora e fuso.
        assert_eq!(data_do_xml("2026-10-08"), Some("2026-10-08"));
        assert_eq!(data_do_xml("2026-10-08T12:37:46-03:00"), Some("2026-10-08"));
        // Ruins: vazia, curta, letras, separador errado, mês/dia impossíveis,
        // e Unicode de vários bytes justamente nas posições fatiadas.
        for d in [
            "",
            "2026",
            "2026-10",
            "abcd-ef-gh",
            "2026/10/08",
            "2026-13-01",
            "2026-00-10",
            "2026-10-32",
            "2026-10-08X",
            "2ç26-10-08",
            "20é6-10-08",
            "2026-1ã-08",
            "2026-10-0€",
            "€€€€€€€",
            "2026-10-08 12:00",
        ] {
            assert_eq!(data_do_xml(d), None, "{d}");
        }
        // Na nota inteira: erro de validação, nunca pânico.
        for d in ["20ã6-10-08T10:00:00-03:00", "1ç", "x"] {
            let xml = EXEMPLO.replace(
                &EXEMPLO[EXEMPLO.find("<dhEmi>").unwrap()..EXEMPLO.find("</dhEmi>").unwrap()],
                &format!("<dhEmi>{d}"),
            );
            let r = std::panic::catch_unwind(|| ler(&xml));
            let r = r.expect("não pode dar pânico");
            assert!(r.unwrap_err().contains("data de emissão"), "{d}");
        }
    }

    #[test]
    fn mor03_zeros_nao_vinculam_itens_distintos_da_nota() {
        let xml = EXEMPLO.replace("7891234567895", "0000000000000").replace("SEM GTIN", "0000000000000");
        let nota = ler(&xml).unwrap();
        assert_eq!(nota.itens.len(), 3);
        for item in &nota.itens[..2] {
            assert!(item.gtin.is_empty());
            assert!(item.gtins.is_empty());
        }
        let xml = xml.replacen("</cEAN>", "</cEAN><cBarra>ABC12</cBarra>", 1);
        let nota = ler(&xml).unwrap();
        assert_eq!(nota.itens[0].gtin, "ABC12");
        assert_eq!(nota.itens[0].origem_comercial, "cBarra");
    }

    #[test]
    fn le_gtins_comercial_e_tributavel_com_origem_preservada() {
        let xml = EXEMPLO
            .replace(
                "<cProd>FAG-32206</cProd><cEAN>7891234567895</cEAN>",
                "<cProd>FAG-32206</cProd><cEAN>7891234567895</cEAN><cEANTrib>17891234567892</cEANTrib>",
            )
            .replace(
                "<cProd>N1100</cProd><cEAN>SEM GTIN</cEAN>",
                "<cProd>N1100</cProd><cEAN>SEM GTIN</cEAN><cBarra>7891000053508</cBarra><cBarraTrib>7891000053515</cBarraTrib>",
            );
        let n = ler(&xml).unwrap();
        let it0 = &n.itens[0];
        assert_eq!(it0.codigo, "FAG-32206");
        assert_eq!(it0.gtin, "7891234567895");
        assert_eq!(it0.gtin_comercial, "7891234567895");
        assert_eq!(it0.origem_comercial, "cEAN");
        assert_eq!(it0.gtin_tributavel, "17891234567892");
        assert_eq!(it0.origem_tributavel, "cEANTrib");
        assert_eq!(
            it0.gtins,
            vec![
                GtinXml { codigo: "7891234567895".into(), tipo: "comercial".into(), origem: "cEAN".into() },
                GtinXml { codigo: "17891234567892".into(), tipo: "tributavel".into(), origem: "cEANTrib".into() },
            ]
        );

        let it1 = &n.itens[1];
        assert_eq!(it1.codigo, "N1100");
        assert_eq!(it1.gtin, "7891000053508");
        assert_eq!(it1.gtin_comercial, "7891000053508");
        assert_eq!(it1.origem_comercial, "cBarra");
        assert_eq!(it1.gtin_tributavel, "7891000053515");
        assert_eq!(it1.origem_tributavel, "cBarraTrib");
        assert_eq!(
            it1.gtins,
            vec![
                GtinXml { codigo: "7891000053508".into(), tipo: "comercial".into(), origem: "cBarra".into() },
                GtinXml { codigo: "7891000053515".into(), tipo: "tributavel".into(), origem: "cBarraTrib".into() },
            ]
        );
    }
}
