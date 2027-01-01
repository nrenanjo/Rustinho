//! Etiquetas de preço com código de barras, em folhas A4 de etiquetas
//! adesivas (as comuns de papelaria, 65, 33 ou 21 por folha).
//!
//! Aqui se monta o que vai em cada etiqueta (nome, preço, código e as
//! barras já codificadas em 0 e 1); a janela (Qt) desenha no PDF.
//!
//! Código de barras: o da peça (EAN-13) quando ela tem; senão o próprio
//! código interno, em Code 128. O leitor do caixa lê os dois.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::erro::{Erro, Resultado};
use crate::{config, gtin, numeros};

/// Um modelo de folha de etiquetas (medidas em milímetros).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Modelo {
    pub id: &'static str,
    pub nome: &'static str,
    pub detalhe: &'static str,
    pub colunas: i64,
    pub linhas: i64,
    pub largura: f64,
    pub altura: f64,
    pub topo: f64,
    pub esquerda: f64,
    pub espaco_h: f64,
    pub espaco_v: f64,
}

pub const MODELOS: &[Modelo] = &[
    Modelo {
        id: "65",
        nome: "65 por folha",
        detalhe: "38 × 21 mm (Pimaco A4351 / A4251)",
        colunas: 5,
        linhas: 13,
        largura: 38.1,
        altura: 21.2,
        topo: 10.7,
        esquerda: 4.7,
        espaco_h: 2.5,
        espaco_v: 0.0,
    },
    Modelo {
        id: "33",
        nome: "33 por folha",
        detalhe: "64 × 25 mm (Pimaco A4356 / A4256)",
        colunas: 3,
        linhas: 11,
        largura: 63.5,
        altura: 25.4,
        topo: 8.8,
        esquerda: 7.2,
        espaco_h: 2.5,
        espaco_v: 0.0,
    },
    Modelo {
        id: "21",
        nome: "21 por folha",
        detalhe: "64 × 38 mm (Pimaco A4360 / A4260)",
        colunas: 3,
        linhas: 7,
        largura: 63.5,
        altura: 38.1,
        topo: 15.15,
        esquerda: 7.2,
        espaco_h: 2.5,
        espaco_v: 0.0,
    },
];

pub fn modelo(id: &str) -> &'static Modelo {
    MODELOS.iter().find(|m| m.id == id).unwrap_or(&MODELOS[1])
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub produto_id: String,
    pub quantidade: i64,
    pub preco_normal: Option<String>,
    pub oferta: Option<Oferta>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Oferta {
    pub preco: String,
    pub validade: String,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pedido {
    pub itens: Vec<Item>,
    pub modelo: String,
    /// Posição da primeira etiqueta livre na folha (1 = a primeira).
    pub inicio: i64,
    pub barras: bool,
    pub loja: bool,
    /// Ajuste fino da impressora, em décimos de milímetro.
    pub ajuste_x: i64,
    pub ajuste_y: i64,
}

/// O que a tela precisa para montar as etiquetas.
pub fn opcoes(conn: &Connection) -> Resultado<Value> {
    let ler = |c: &str| -> Resultado<i64> { Ok(config::ler(conn, c)?.and_then(|v| v.parse().ok()).unwrap_or(0)) };
    Ok(json!({
        "modelos": MODELOS,
        "modelo": config::ler(conn, "etiqueta_modelo")?.unwrap_or_else(|| "33".into()),
        "barras": config::ler(conn, "etiqueta_barras")?.as_deref() != Some("0"),
        "loja": config::ligado(conn, "etiqueta_loja")?,
        "ajusteX": ler("etiqueta_ajuste_x")?,
        "ajusteY": ler("etiqueta_ajuste_y")?,
    }))
}

/// Uma peça como sai na etiqueta (também para a prévia na tela).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Etiqueta {
    pub produto_id: String,
    pub nome: String,
    pub preco: String,
    pub oferta: Option<Oferta>,
    pub codigo: String,
    /// Barras e espaços: "1" barra, "0" espaço, uma letra por módulo.
    pub barras: String,
    /// O número embaixo das barras.
    pub texto_barras: String,
    pub sem_preco: bool,
    /// Por que esta etiqueta não pode sair agora (código a definir, ou um
    /// código dela leva também a outra peça). Vazio = pode.
    pub bloqueio: String,
}

pub fn etiqueta(conn: &Connection, produto_id: &str) -> Resultado<Etiqueta> {
    let (nome, codigo, barras, preco, oferta) = conn
        .query_row(
            &format!("SELECT p.nome, p.codigo, p.codigo_barras, (SELECT preco FROM produto_preco WHERE produto_id = p.id AND tabela = 1),
                             CASE WHEN {} THEN p.oferta_preco END,p.oferta_ate
                        FROM produto p WHERE p.id = ?1", crate::produtos::SQL_EM_OFERTA),
            [produto_id],
            |l| {
                let ate: String = l.get(5)?;
                let oferta = l.get::<_,Option<i64>>(4)?.map(|valor| Oferta {
                    preco:numeros::escrever_dinheiro(valor),
                    validade:if ate.is_empty() { "Sem data final".into() } else { format!("Até {}", crate::fiscal::data_br(&ate)) },
                });
                Ok((l.get::<_,String>(0)?,l.get::<_,String>(1)?,l.get::<_,String>(2)?,l.get::<_,Option<i64>>(3)?,oferta))
            },
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Peça".into()))?;
    // T087 (revisão de 10/12): o código não-GTIN que o Code 128 não desenha (mais de 40 caracteres, acento) não deixa
    // a etiqueta sem barras: ela sai com o código interno, como a peça sem código de barras.
    let (modulos, texto) = if barras.len() == 13 && gtin::gtin_valido(&barras) {
        (ean13(&barras).unwrap_or_default(), barras.clone())
    } else if let Some(m) = code128(&barras) {
        (m, barras.clone())
    } else {
        let lido = codigo_interno_para_leitura(conn, produto_id, &codigo)?;
        (code128(&lido).unwrap_or_default(), codigo.clone())
    };
    // Etiqueta com um código que leva a outra peça faria o leitor pegar a
    // peça errada: não sai até resolver a duplicata.
    let bloqueio = match crate::faixas::problema_da_peca(conn, produto_id)? {
        Some(p) if codigo.is_empty() => format!("{p} Até lá, não sai etiqueta."),
        Some(p) if p.contains("Duplicatas no assistente de XML") => p,
        // Caso 4 (C8, 0.9.18): a parte certa (a pílula Gerente não tem mais os
        // códigos: eles ficam em Assistente de XML › Duplicatas).
        Some(p) => {
            format!("{p} Resolva em Assistente de XML › Duplicatas (Códigos das peças) antes de imprimir.")
        }
        None => String::new(),
    };
    Ok(Etiqueta {
        bloqueio,
        produto_id: produto_id.to_string(),
        nome,
        preco: preco.map(numeros::escrever_dinheiro).unwrap_or_default(),
        oferta,
        sem_preco: preco.unwrap_or(0) <= 0,
        codigo,
        barras: modulos,
        texto_barras: texto,
    })
}

// Só o código interno no formato automático de faixas::proximo_automatico.
// O fabricante e o texto impresso conservam a grafia da ficha.
fn codigo_interno_para_leitura(conn: &Connection, produto_id: &str, codigo: &str) -> Resultado<String> {
    let b = codigo.as_bytes();
    if b.len() == 18
        && b[0] == b'C'
        && b[1..13].iter().all(|c| b"0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(c))
        && b[13] == b'-'
        && b[14..].iter().all(u8::is_ascii_digit)
    {
        let curto = codigo.replace('-', "");
        // A busca põe os exatos primeiro. Inclui inativas como em Peças
        // e confere também originais, similares, fornecedores e antigos.
        let opcoes = crate::busca::buscar(conn, &curto, true, 2)?;
        if opcoes.first().is_some_and(|p| p.ativo && p.codigo_exato && p.id == produto_id)
            && !opcoes.get(1).is_some_and(|p| p.codigo_exato)
        {
            return Ok(curto);
        }
    }
    Ok(codigo.to_owned())
}

/// Monta as folhas: a resposta vai para a janela, que desenha o PDF.
pub fn montar(conn: &Connection, p: &Pedido) -> Resultado<Value> {
    let m = modelo(&p.modelo);
    let por_folha = m.colunas * m.linhas;
    // Cada quantidade é limitada antes de somar: número enorme vindo da
    // tela vira "passou do máximo", nunca uma conta que estoura (R-10).
    let total = numeros::soma(p.itens.iter().map(|i| i.quantidade.clamp(0, 5_001)))?;
    if total == 0 {
        return Err(Erro::validacao("Escolha as peças e quantas etiquetas de cada."));
    }
    if total > 5_000 {
        return Err(Erro::validacao("Use no máximo 5.000 etiquetas de uma vez."));
    }
    let inicio = p.inicio.clamp(1, por_folha);
    // Só as posições usadas na folha podem limitar o ajuste da impressora.
    // As margens internas são as mesmas do desenho no PDF.
    let dx = p.ajuste_x.clamp(-100, 100) as f64 / 10.0;
    let dy = p.ajuste_y.clamp(-100, 100) as f64 / 10.0;
    for n in 0..total.min(por_folha) {
        let pos = (inicio - 1 + n) % por_folha;
        let x = m.esquerda + dx + (pos % m.colunas) as f64 * (m.largura + m.espaco_h);
        let y = m.topo + dy + (pos / m.colunas) as f64 * (m.altura + m.espaco_v);
        let margem = if p.barras { 0.0 } else { 1.6 };
        if x + margem < 0.0 || x + m.largura - margem > 210.0 {
            return Err(Erro::campo("ajusteX", "O ajuste para o lado corta uma etiqueta. Aproxime o valor de zero."));
        }
        if y + 1.44 < 0.0 || y + m.altura - 1.28 > 297.0 {
            return Err(Erro::campo("ajusteY", "O ajuste de altura corta uma etiqueta. Aproxime o valor de zero."));
        }
    }
    let loja = if p.loja { config::nome_loja(conn)? } else { String::new() };
    let mut lista = Vec::new();
    for it in &p.itens {
        if it.quantidade <= 0 {
            continue;
        }
        let e = etiqueta(conn, &it.produto_id)?;
        if !e.bloqueio.is_empty() {
            return Err(Erro::validacao(format!("{}: {}", e.nome, e.bloqueio)));
        }
        // A opção só confirma o que estava na prévia. O preço vem da ficha.
        let (preco, validade) = match (&it.oferta, &e.oferta) {
            (Some(pedida), Some(atual)) if pedida == atual => (format!("R$ {}", atual.preco), atual.validade.as_str()),
            (Some(_), _) => {
                return Err(Erro::campo(
                    "oferta",
                    format!("A oferta de {} mudou ou terminou. Confira o preço antes de imprimir.", e.nome),
                ))
            }
            (None, _) if it.preco_normal.as_ref().is_some_and(|preco| preco != &e.preco) => {
                return Err(Erro::campo(
                    "precoNormal",
                    format!("O preço de {} mudou. Confira antes de imprimir.", e.nome),
                ))
            }
            (None, _) => (if e.sem_preco { String::new() } else { format!("R$ {}", e.preco) }, ""),
        };
        let v = json!({
            "nome": e.nome,
            "preco": preco,
            "validade": validade,
            "codigo": format!("cód. {}", e.codigo),
            "barras": if p.barras { e.barras } else { String::new() },
            "textoBarras": if p.barras { e.texto_barras } else { String::new() },
            "loja": loja,
        });
        for _ in 0..it.quantidade {
            lista.push(v.clone());
        }
    }
    let folhas = (inicio - 1 + lista.len() as i64 + por_folha - 1) / por_folha;
    Ok(json!({
        "modelo": m,
        "inicio": inicio,
        "ajusteX": p.ajuste_x.clamp(-100, 100) as f64 / 10.0,
        "ajusteY": p.ajuste_y.clamp(-100, 100) as f64 / 10.0,
        "etiquetas": lista,
        "folhas": folhas,
    }))
}

// ---------------------------------------------------------------------------
// Códigos de barras
// ---------------------------------------------------------------------------

const EAN_L: [&str; 10] =
    ["0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011", "0110111", "0001011"];
const EAN_G: [&str; 10] =
    ["0100111", "0110011", "0011011", "0100001", "0011101", "0111001", "0000101", "0010001", "0001001", "0010111"];
const EAN_R: [&str; 10] =
    ["1110010", "1100110", "1101100", "1000010", "1011100", "1001110", "1010000", "1000100", "1001000", "1110100"];
const EAN_PARIDADE: [&str; 10] =
    ["LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL", "LGGLGL"];

/// EAN-13 (13 dígitos, já com o dígito verificador) em módulos.
pub fn ean13(codigo: &str) -> Option<String> {
    let d: Vec<usize> = codigo.chars().map(|c| c.to_digit(10).map(|x| x as usize)).collect::<Option<_>>()?;
    if d.len() != 13 {
        return None;
    }
    let mut s = String::from("101");
    for (i, p) in EAN_PARIDADE[d[0]].chars().enumerate() {
        s.push_str(if p == 'L' { EAN_L[d[i + 1]] } else { EAN_G[d[i + 1]] });
    }
    s.push_str("01010");
    for x in &d[7..13] {
        s.push_str(EAN_R[*x]);
    }
    s.push_str("101");
    Some(s)
}

/// Larguras das barras e espaços de cada símbolo do Code 128 (0 a 106).
const CODE128: [&str; 107] = [
    "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212", "221213", "221312",
    "231212", "112232", "122132", "122231", "113222", "123122", "123221", "223211", "221132", "221231", "213212",
    "223112", "312131", "311222", "321122", "321221", "312212", "322112", "322211", "212123", "212321", "232121",
    "111323", "131123", "131321", "112313", "132113", "132311", "211313", "231113", "231311", "112133", "112331",
    "132131", "113123", "113321", "133121", "313121", "211331", "231131", "213113", "213311", "213131", "311123",
    "311321", "331121", "312113", "312311", "332111", "314111", "221411", "431111", "111224", "111422", "121124",
    "121421", "141122", "141221", "112214", "112412", "122114", "122411", "142112", "142211", "241211", "221114",
    "413111", "241112", "134111", "111242", "121142", "121241", "114212", "124112", "124211", "411212", "421112",
    "421211", "212141", "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311",
    "113141", "114131", "311141", "411131", "211412", "211214", "211232", "2331112",
];
const START_B: usize = 104;
const START_C: usize = 105;
const STOP: usize = 106;

fn larguras(simbolo: usize, saida: &mut String) {
    for (i, w) in CODE128[simbolo].chars().enumerate() {
        let n = w.to_digit(10).unwrap_or(1) as usize;
        let c = if i % 2 == 0 { '1' } else { '0' };
        for _ in 0..n {
            saida.push(c);
        }
    }
}

/// Code 128 em módulos. Em B cada símbolo leva um caractere. Em C leva dois dígitos.
pub fn code128(texto: &str) -> Option<String> {
    let b = texto.as_bytes();
    if b.is_empty() || b.len() > 40 || !b.iter().all(|v| (32..=126).contains(v)) {
        return None;
    }
    // Menor custo do trecho restante a partir de cada conjunto. Uma
    // troca custa um símbolo. Em caso de empate, fique no conjunto atual.
    let mut custo = [[0; 2]; 41];
    let mut usar_par = [[false; 2]; 40];
    for i in (0..b.len()).rev() {
        let letra = 1 + custo[i + 1][0];
        let par = if i + 1 < b.len() && b[i].is_ascii_digit() && b[i + 1].is_ascii_digit() {
            1 + custo[i + 2][1]
        } else {
            b.len() + 2
        };
        custo[i] = [letra.min(1 + par), par.min(1 + letra)];
        usar_par[i] = [1 + par < letra, par <= 1 + letra];
    }
    let mut pares = custo[0][1] < custo[0][0];
    let mut valores = vec![if pares { START_C } else { START_B }];
    let mut i = 0;
    while i < b.len() {
        if usar_par[i][pares as usize] != pares {
            pares = !pares;
            valores.push(if pares { 99 } else { 100 });
        }
        if pares {
            valores.push(((b[i] - b'0') * 10 + (b[i + 1] - b'0')) as usize);
            i += 2;
        } else {
            valores.push((b[i] - 32) as usize);
            i += 1;
        }
    }
    let soma: usize = valores[0] + valores.iter().enumerate().skip(1).map(|(i, v)| i * v).sum::<usize>();
    valores.push(soma % 103);
    valores.push(STOP);
    let mut s = String::new();
    for v in valores {
        larguras(v, &mut s);
    }
    Some(s)
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos das etiquetas (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde_json::{json, Value};

    use crate::despacho::{ler, Classe, Comando, Id, Pedido};
    use crate::erro::Resultado;
    use crate::etiquetas;

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "etiquetas_opcoes", classe: Classe::Leitura, funcao: etiquetas_opcoes },
        Comando { nome: "etiquetas_guardar_opcoes", classe: Classe::Caixa, funcao: guardar_opcoes },
        Comando { nome: "etiqueta_previa", classe: Classe::Leitura, funcao: etiqueta_previa },
        Comando { nome: "etiquetas_da_compra", classe: Classe::Leitura, funcao: etiquetas_da_compra },
    ];

    fn etiquetas_opcoes(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        etiquetas::opcoes(p.conn)
    }

    // A impressão é uma consulta. Só a preferência de folha é gravada
    // em separado. Uma promoção nunca fica marcada para o próximo pedido.
    fn guardar_opcoes(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        use crate::config;
        let d: etiquetas::Pedido = ler(dados)?;
        let tx = p.conn.transaction()?;
        config::gravar(&tx, "etiqueta_modelo", etiquetas::modelo(&d.modelo).id)?;
        config::gravar(&tx, "etiqueta_barras", if d.barras { "1" } else { "0" })?;
        config::gravar(&tx, "etiqueta_loja", if d.loja { "1" } else { "0" })?;
        config::gravar(&tx, "etiqueta_ajuste_x", &d.ajuste_x.clamp(-100, 100).to_string())?;
        config::gravar(&tx, "etiqueta_ajuste_y", &d.ajuste_y.clamp(-100, 100).to_string())?;
        tx.commit()?;
        Ok(json!(true))
    }

    fn etiqueta_previa(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        Ok(json!(etiquetas::etiqueta(p.conn, &d.id)?))
    }

    fn etiquetas_da_compra(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        let conn = &*p.conn;
        let mut c = conn.prepare(
            "SELECT produto_id, SUM((quantidade * fator + 500000) / 1000000) FROM compra_item
              WHERE compra_id = ?1 AND produto_id IS NOT NULL AND acao <> 'ignorar' GROUP BY produto_id ORDER BY MIN(ordem)",
        )?;
        let itens: Vec<(String, i64)> =
            c.query_map([&d.id], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
        let mut lista = Vec::new();
        for (pid, q) in itens {
            let e = etiquetas::etiqueta(conn, &pid)?;
            lista.push(json!({ "etiqueta": e, "quantidade": q.max(1) }));
        }
        Ok(json!(lista))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ler_code128(modulos: &str) -> String {
        let dados = modulos.strip_suffix("1100011101011").expect("fim do Code 128");
        let mut simbolos = Vec::new();
        for bloco in dados.as_bytes().chunks(11) {
            assert_eq!(bloco[0], b'1');
            let larguras: String = bloco.chunk_by(|a, b| a == b).map(|s| (b'0' + s.len() as u8) as char).collect();
            simbolos.push(CODE128.iter().position(|&s| s == larguras).expect("símbolo válido"));
        }
        let verificador = simbolos.pop().unwrap();
        let mut soma = simbolos[0];
        assert!(matches!(soma, 104 | 105));
        let mut pares = soma == 105;
        let mut texto = String::new();
        for (i, &v) in simbolos.iter().enumerate().skip(1) {
            soma += i * v;
            match (pares, v) {
                (true, 100) => pares = false,
                (false, 99) => pares = true,
                (true, 0..=99) => texto.push_str(&format!("{v:02}")),
                (false, 0..=94) => texto.push((v as u8 + 32) as char),
                _ => panic!("símbolo inesperado {v}"),
            }
        }
        assert_eq!(verificador, soma % 103);
        texto
    }

    #[test]
    fn etiqueta16_code128_menor_com_o_mesmo_texto() {
        // Conta os símbolos de dados e trocas, sem início, verificador e fim.
        for (texto, minimo) in [
            ("CABCDEFGHJKMN-0001", 17),
            ("0099999", 5),
            ("12345AB", 6),
            ("AB12345", 6),
            ("Aa1234567Z", 9),
            ("1234a123456B0099", 13),
            ("ABCD ~", 6),
        ] {
            let barras = code128(texto).unwrap();
            assert_eq!(ler_code128(&barras), texto);
            assert_eq!(barras.len(), 35 + 11 * minimo, "{texto}");
        }
        for n in 1..=40 {
            for inicio in 0..=n {
                for fim in inicio..=n {
                    let t = format!("{}{}{}", "A".repeat(inicio), "9".repeat(fim - inicio), "z".repeat(n - fim));
                    let barras = code128(&t).unwrap();
                    assert_eq!(ler_code128(&barras), t);
                    let pares = (fim - inicio) / 2;
                    let trocas = if fim - inicio == n { n % 2 } else { usize::from(inicio > 0) + usize::from(fim < n) };
                    assert_eq!(barras.len(), 35 + 11 * (n - pares.saturating_sub(trocas)), "{t}");
                }
            }
        }
    }

    #[test]
    fn etiqueta16_automatico_so_tira_hifen_das_barras() {
        let (b, u) = crate::faixas::para_testes::loja("Balcão");
        let id = crate::faixas::para_testes::peca(&b, &u, "Filtro de ar");
        let e = etiqueta(&b.conn, &id).unwrap();
        assert_eq!(e.texto_barras, e.codigo);
        assert!(e.codigo.ends_with("-0001"));
        assert_eq!(ler_code128(&e.barras), e.codigo.replace('-', ""));
    }

    #[test]
    fn etiqueta16_fabricante_e_ean_mantem_o_texto() {
        let (b, u) = crate::faixas::para_testes::loja("Balcão");
        for barras in ["7891234567895", "C7MK9Q2AXB3TR-0001", "FAB-00123456-A"] {
            let mut f = crate::produtos::ficha_nova(&b.conn).unwrap();
            f.nome = format!("Correia {barras}");
            f.codigo_barras = barras.into();
            f.custo = "10".into();
            let id = crate::produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
            let e = etiqueta(&b.conn, &id).unwrap();
            assert_eq!(e.texto_barras, barras);
            if barras.len() == 13 {
                assert_eq!(e.barras, ean13(barras).unwrap());
            } else {
                assert_eq!(ler_code128(&e.barras), barras);
                assert!(e.barras.len() <= 35 + 11 * barras.len());
            }
        }
    }

    /// R-10: quantidade absurda vinda da tela não estoura a soma.
    #[test]
    fn quantidade_enorme_nao_estoura() {
        let b = crate::banco::Banco::em_memoria().unwrap();
        let it = Item { produto_id: "x".into(), quantidade: i64::MAX, ..Default::default() };
        let p = Pedido { itens: vec![it.clone(), it], modelo: "a4".into(), inicio: 1, ..Default::default() };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| montar(&b.conn, &p)))
            .expect("não pode dar pânico");
        assert!(r.unwrap_err().to_string().contains("5.000"));
    }

    /// T087 (revisão de 10/12): o código não-GTIN que o Code 128 não desenha (acento, mais de 40 caracteres) não deixa
    /// a etiqueta sem barras: ela sai com o código interno. O que ele desenha continua saindo com ele.
    #[test]
    fn t087_codigo_nao_gtin_que_o_code128_nao_desenha_usa_o_interno() {
        let b = crate::banco::Banco::em_memoria().unwrap();
        let u = crate::usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
        let comprido = "X".repeat(45);
        for (n, (barras, sai)) in
            [("Código 1", "PEC-1"), (comprido.as_str(), "PEC-2"), ("ABC-12345", "ABC-12345")].into_iter().enumerate()
        {
            let mut f = crate::produtos::ficha_nova(&b.conn).unwrap();
            f.nome = format!("Peça {n}");
            f.codigo = format!("PEC-{}", n + 1);
            f.codigo_barras = barras.into();
            f.preco_aberto = true;
            let id = crate::produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
            let e = etiqueta(&b.conn, &id).unwrap();
            assert!(!e.barras.is_empty(), "{barras}: a etiqueta não pode sair sem barras");
            assert_eq!(e.texto_barras, sai, "{barras}");
            assert_eq!(e.barras, code128(sai).unwrap(), "{barras}");
        }
    }

    #[test]
    fn simbolos_do_code128_tem_11_modulos() {
        for (i, p) in CODE128.iter().enumerate() {
            let soma: u32 = p.chars().map(|c| c.to_digit(10).unwrap()).sum();
            assert_eq!(soma, if i == STOP { 13 } else { 11 }, "símbolo {i}");
        }
    }

    #[test]
    fn codigos_iguais_aos_de_referencia() {
        // Conferidos com a biblioteca python-barcode.
        assert_eq!(
            ean13("7891234567895").unwrap(),
            "10101101110010111001100100110110111101001110101010100111010100001000100100100011101001001110101"
        );
        assert_eq!(code128("4455").unwrap(), "110100111001000110111011101000110110111011101100011101011");
        assert_eq!(
            code128("12345678").unwrap(),
            "1101001110010110011100100010110001110001011011000010100100011101101100011101011"
        );
        assert_eq!(
            code128("ABC-1").unwrap(),
            "110100100001010001100010001011000100010001101001101110010011100110100010001101100011101011"
        );
        assert_eq!(
            code128("Rustinho").unwrap(),
            "110100100001100010111010011110010101111001001001111010010000110100110000101001001100001010001111010111101010001100011101011"
        );
        assert_eq!(
            code128("XY 9").unwrap(),
            "1101001000011100010110111011010001101100110011100101100100101100001100011101011"
        );
        assert!(ean13("789").is_none());
        assert!(code128("").is_none());
    }
}
