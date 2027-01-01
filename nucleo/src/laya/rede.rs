//! O Laya reduzido: diz a chance de duas descrições serem a mesma peça. Sem rede, sem Python e sem biblioteca de fora.
//!
//! O arquivo `laya.bin` traz os pesos com 1 byte por número e só as sílabas que as descrições normalizadas usam (maiúsculas sem
//! acento, algarismos e ponto). O cálculo é o do Laya original (Convai Innovations, Apache-2.0): 22 camadas de leitura
//! (ModernBERT), duas de decisão e a nota final. Conferido contra o original em `testar_leve.py`.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;

const LARGURA: usize = 768;
const CABECAS: usize = 12;
const PARTE: usize = LARGURA / CABECAS;
const CAMADAS: usize = 22;
/// Nas camadas de leitura curta, cada sílaba só vê as 64 de cada lado.
const JANELA: usize = 64;
/// A maior descrição de uma nota fiscal.
const LETRAS_POR_TEXTO: usize = 120;
/// Pares calculados de cada vez: limita a memória usada.
const POR_VEZ: usize = 8;
/// Linhas de pesos abertas de cada vez (múltiplo de 4).
const BLOCO: usize = 32;

struct Matriz {
    linhas: usize,
    colunas: usize,
    em: usize,
    escala: Vec<f32>,
}

struct Leitura {
    norma_atencao: Vec<f32>,
    qkv: Matriz,
    atencao: Matriz,
    norma_meio: Vec<f32>,
    entra: Matriz,
    sai: Matriz,
}

struct Decisao {
    qkv: Matriz,
    qkv_soma: Vec<f32>,
    atencao: Matriz,
    atencao_soma: Vec<f32>,
    entra: Matriz,
    entra_soma: Vec<f32>,
    sai: Matriz,
    sai_soma: Vec<f32>,
    norma1: [Vec<f32>; 2],
    norma2: [Vec<f32>; 2],
}

pub struct Laya {
    dados: Vec<u8>,
    letras: HashMap<char, u32>,
    juntas: HashMap<(u32, u32), (u32, u32)>,
    pergunta: Vec<u32>,
    marcas: [usize; 2],
    fim: u32,
    silabas: Matriz,
    norma_silabas: Vec<f32>,
    leitura: Vec<Leitura>,
    norma_final: Vec<f32>,
    tipo: Vec<f32>,
    decisao: Vec<Decisao>,
    nota_norma: [Vec<f32>; 2],
    nota_meio: Matriz,
    nota_meio_soma: Vec<f32>,
    nota_fim: Vec<f32>,
    nota_fim_soma: f32,
    giro: Vec<f32>,
}

/// O índice do arquivo: acha cada tabela e confere o tamanho antes de usar.
struct Indice<'a> {
    dados: &'a [u8],
    inicio: usize,
    pesos: &'a Value,
}

impl Indice<'_> {
    fn achar(&self, nome: &str, tipo: &str) -> Result<(Vec<usize>, usize, &Value), String> {
        let v = &self.pesos[nome];
        let forma: Option<Vec<usize>> =
            v["forma"].as_array().map(|f| f.iter().filter_map(|x| x.as_u64().map(|x| x as usize)).collect());
        match (forma, v["em"].as_u64()) {
            (Some(forma), Some(em)) if v["tipo"] == tipo => Ok((forma, self.inicio + em as usize, v)),
            _ => Err(format!("falta a tabela {nome}")),
        }
    }

    fn numeros(&self, em: usize, quantos: usize) -> Result<Vec<f32>, String> {
        let b = self.dados.get(em..em + 4 * quantos).ok_or("arquivo cortado")?;
        Ok(b.chunks_exact(4).map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]])).collect())
    }

    fn vetor(&self, nome: &str, quantos: usize) -> Result<Vec<f32>, String> {
        let (forma, em, _) = self.achar(nome, "f32")?;
        if forma.iter().product::<usize>() != quantos {
            return Err(format!("tamanho errado em {nome}"));
        }
        self.numeros(em, quantos)
    }

    fn matriz(&self, nome: &str, linhas: usize, colunas: usize) -> Result<Matriz, String> {
        let (forma, em, v) = self.achar(nome, "i8")?;
        if forma != [linhas, colunas] || self.dados.len() < em + linhas * colunas {
            return Err(format!("tamanho errado em {nome}"));
        }
        let escala = self.inicio + v["escala"].as_u64().ok_or("falta a escala")? as usize;
        Ok(Matriz { linhas, colunas, em, escala: self.numeros(escala, linhas)? })
    }
}

impl Laya {
    pub fn abrir(dados: Vec<u8>) -> Result<Laya, String> {
        // Mesmo arquivo da montagem (validar.yml). Uma posição corrompida pode estourar as contas do índice.
        const SHA256: &str = "884c7ef635cc757a9a7ea1232937c10f904ce6ab68c913929141c2281d46bdcd";
        let hash: String = Sha256::digest(&dados).iter().map(|b| format!("{b:02x}")).collect();
        if hash != SHA256 {
            return Err("arquivo diferente do esperado".into());
        }
        if dados.len() < 10 || &dados[..6] != b"LAYA1\n" {
            return Err("não é um arquivo do Laya".into());
        }
        let tamanho = u32::from_le_bytes([dados[6], dados[7], dados[8], dados[9]]) as usize;
        let inicio = 10 + tamanho;
        let cab: Value =
            serde_json::from_slice(dados.get(10..inicio).ok_or("arquivo cortado")?).map_err(|e| e.to_string())?;
        let i = Indice { dados: &dados, inicio, pesos: &cab["pesos"] };
        let numero = |v: &Value| v.as_u64().map(|x| x as u32).ok_or_else(|| "índice ruim".to_string());
        let pergunta =
            cab["pergunta"].as_array().ok_or("falta a pergunta")?.iter().map(numero).collect::<Result<Vec<_>, _>>()?;
        let marcas = [numero(&cab["marcas"][0])? as usize, numero(&cab["marcas"][1])? as usize];
        let mut letras = HashMap::new();
        for (k, v) in cab["letras"].as_object().ok_or("faltam as letras")? {
            letras.insert(k.chars().next().ok_or("letra vazia")?, numero(v)?);
        }
        let quantas = cab["pesos"]["silabas"]["forma"][0].as_u64().ok_or("faltam as sílabas")? as usize;
        let (em, n) = (inicio + numero(&cab["juntas"]["em"])? as usize, numero(&cab["juntas"]["quantas"])? as usize);
        let mut juntas = HashMap::with_capacity(n);
        for x in dados.get(em..em + 16 * n).ok_or("arquivo cortado")?.chunks_exact(16) {
            let v: Vec<u32> = x.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            juntas.insert((v[1], v[2]), (v[0], v[3]));
        }
        let fim = numero(&cab["fim"])?;
        let todas = pergunta.iter().chain(letras.values()).chain(juntas.values().map(|(_, x)| x)).chain([&fim]);
        if todas.max().is_none_or(|m| *m as usize >= quantas) || marcas.iter().any(|m| *m >= pergunta.len()) {
            return Err("sílaba fora da tabela".into());
        }
        let d = LARGURA;
        let mut leitura = Vec::with_capacity(CAMADAS);
        for c in 0..CAMADAS {
            leitura.push(Leitura {
                norma_atencao: if c == 0 { Vec::new() } else { i.vetor(&format!("{c}.norma_atencao"), d)? },
                qkv: i.matriz(&format!("{c}.qkv"), 3 * d, d)?,
                atencao: i.matriz(&format!("{c}.atencao"), d, d)?,
                norma_meio: i.vetor(&format!("{c}.norma_meio"), d)?,
                entra: i.matriz(&format!("{c}.entra"), 3 * d, d)?,
                sai: i.matriz(&format!("{c}.sai"), d, 3 * d / 2)?,
            });
        }
        let mut decisao = Vec::new();
        for c in 0..2 {
            let v = |nome: &str, n: usize| i.vetor(&format!("c{c}.{nome}"), n);
            let m = |nome: &str, l: usize, k: usize| i.matriz(&format!("c{c}.{nome}"), l, k);
            decisao.push(Decisao {
                qkv: m("qkv", 3 * d, d)?,
                qkv_soma: v("qkv_soma", 3 * d)?,
                atencao: m("atencao", d, d)?,
                atencao_soma: v("atencao_soma", d)?,
                entra: m("entra", 4 * d, d)?,
                entra_soma: v("entra_soma", 4 * d)?,
                sai: m("sai", d, 4 * d)?,
                sai_soma: v("sai_soma", d)?,
                norma1: [v("norma1", d)?, v("norma1_soma", d)?],
                norma2: [v("norma2", d)?, v("norma2_soma", d)?],
            });
        }
        let silabas = i.matriz("silabas", quantas, d)?;
        let (norma_silabas, norma_final, tipo) =
            (i.vetor("norma_silabas", d)?, i.vetor("norma_final", d)?, i.vetor("tipo", d)?);
        let nota_norma = [i.vetor("nota.norma", d)?, i.vetor("nota.norma_soma", d)?];
        let (nota_meio, nota_meio_soma) = (i.matriz("nota.meio", d, d)?, i.vetor("nota.meio_soma", d)?);
        let (nota_fim, nota_fim_soma) = (i.vetor("nota.fim", d)?, i.vetor("nota.fim_soma", 1)?[0]);
        let giro = (0..PARTE / 2).map(|k| 1.0 / 160000f32.powf(2.0 * k as f32 / PARTE as f32)).collect();
        Ok(Laya {
            letras,
            juntas,
            pergunta,
            marcas,
            fim,
            silabas,
            norma_silabas,
            leitura,
            norma_final,
            tipo,
            decisao,
            nota_norma,
            nota_meio,
            nota_meio_soma,
            nota_fim,
            nota_fim_soma,
            giro,
            dados,
        })
    }

    /// A chance, de 0 a 1, de cada par ser a mesma peça. `nas_duas_ordens`: a média de ler "a, b" e "b, a", com o dobro das
    /// contas. `fios`: quantos núcleos usar.
    /// Os textos chegam normalizados: maiúsculas sem acento e sem pontuação. `parar` é consultado entre as contas.
    pub fn notas(
        &self,
        pares: &[(&str, &str)],
        nas_duas_ordens: bool,
        fios: usize,
        parar: &dyn Fn() -> bool,
    ) -> Option<Vec<f32>> {
        let ordens = if nas_duas_ordens { 2 } else { 1 };
        let mut fila: Vec<(usize, Vec<u32>)> = Vec::with_capacity(ordens * pares.len());
        for (k, (a, b)) in pares.iter().enumerate() {
            fila.push((k, self.sequencia(a, b)));
            if nas_duas_ordens {
                fila.push((k, self.sequencia(b, a)));
            }
        }
        let mut saida = vec![0f32; pares.len()];
        for grupo in fila.chunks(POR_VEZ) {
            let partes =
                self.calcular(&grupo.iter().map(|(_, s)| s.as_slice()).collect::<Vec<_>>(), fios.max(1), parar)?;
            for ((k, _), v) in grupo.iter().zip(partes) {
                saida[*k] += v / ordens as f32;
            }
        }
        Some(saida)
    }

    pub fn sequencia(&self, a: &str, b: &str) -> Vec<u32> {
        let limpo = |s: &str| {
            let s: String = s
                .chars()
                .map(|c| if c != '▁' && c != '\n' && c != ':' && self.letras.contains_key(&c) { c } else { ' ' })
                .collect();
            let mut s = s.split_whitespace().collect::<Vec<_>>().join(" ");
            s.truncate(LETRAS_POR_TEXTO); // só letras de 1 byte sobram depois do filtro
            s
        };
        let mut ids = self.pergunta.clone();
        for palavra in format!("A: {}", limpo(a)).split(' ') {
            self.silabar(palavra, &mut ids);
        }
        ids.extend(self.letras.get(&'\n')); // a quebra de linha é uma sílaba à parte, e a palavra seguinte recomeça do zero
        for palavra in format!("B: {}", limpo(b)).split(' ') {
            self.silabar(palavra, &mut ids);
        }
        ids.push(self.fim);
        ids
    }

    /// Junta letras em sílabas, sempre pela junção de menor posto, como o original.
    fn silabar(&self, palavra: &str, ids: &mut Vec<u32>) {
        let mut v: Vec<u32> =
            ['▁'].into_iter().chain(palavra.chars()).filter_map(|c| self.letras.get(&c).copied()).collect();
        while let Some((_, i, novo)) =
            v.windows(2).enumerate().filter_map(|(i, w)| self.juntas.get(&(w[0], w[1])).map(|(p, n)| (*p, i, *n))).min()
        {
            v[i] = novo;
            v.remove(i + 1);
        }
        ids.extend(v);
    }

    fn calcular(&self, seqs: &[&[u32]], fios: usize, parar: &dyn Fn() -> bool) -> Option<Vec<f32>> {
        let tamanhos: Vec<usize> = seqs.iter().map(|s| s.len()).collect();
        let mut h = Vec::with_capacity(tamanhos.iter().sum::<usize>() * LARGURA);
        for id in seqs.iter().flat_map(|s| s.iter()) {
            let (linha, escala) = (self.linhas(&self.silabas, *id as usize, 1), self.silabas.escala[*id as usize]);
            h.extend(linha.iter().map(|x| *x as i8 as f32 * escala));
        }
        normalizar(&mut h, &self.norma_silabas, None);
        for (c, l) in self.leitura.iter().enumerate() {
            if parar() {
                return None;
            }
            let mut x = h.clone();
            if c > 0 {
                normalizar(&mut x, &l.norma_atencao, None);
            }
            let qkv = self.vezes(&l.qkv, &x, None, fios);
            let y = atender(&qkv, &tamanhos, Some(&self.giro), if c % 3 == 0 { usize::MAX } else { JANELA }, fios);
            somar(&mut h, &self.vezes(&l.atencao, &y, None, fios));
            let mut x = h.clone();
            normalizar(&mut x, &l.norma_meio, None);
            let y = self.vezes(&l.entra, &x, None, fios);
            let mut meio = Vec::with_capacity(y.len() / 2);
            for t in y.chunks_exact(3 * LARGURA) {
                let (a, b) = t.split_at(3 * LARGURA / 2);
                meio.extend(a.iter().zip(b).map(|(a, b)| gelu(*a) * b));
            }
            somar(&mut h, &self.vezes(&l.sai, &meio, None, fios));
        }
        normalizar(&mut h, &self.norma_final, None);
        for t in h.chunks_exact_mut(LARGURA) {
            t.iter_mut().zip(&self.tipo).for_each(|(a, b)| *a += b);
        }
        for d in &self.decisao {
            let mut x = h.clone();
            normalizar(&mut x, &d.norma1[0], Some(&d.norma1[1]));
            let qkv = self.vezes(&d.qkv, &x, Some(&d.qkv_soma), fios);
            let y = atender(&qkv, &tamanhos, None, usize::MAX, fios);
            somar(&mut h, &self.vezes(&d.atencao, &y, Some(&d.atencao_soma), fios));
            let mut x = h.clone();
            normalizar(&mut x, &d.norma2[0], Some(&d.norma2[1]));
            let mut y = self.vezes(&d.entra, &x, Some(&d.entra_soma), fios);
            y.iter_mut().for_each(|v| *v = v.max(0.0));
            somar(&mut h, &self.vezes(&d.sai, &y, Some(&d.sai_soma), fios));
        }
        let (mut marcas, mut em) = (Vec::with_capacity(2 * seqs.len() * LARGURA), 0);
        for n in &tamanhos {
            for m in self.marcas {
                marcas.extend_from_slice(&h[(em + m) * LARGURA..(em + m + 1) * LARGURA]);
            }
            em += n;
        }
        normalizar(&mut marcas, &self.nota_norma[0], Some(&self.nota_norma[1]));
        let meio = self.vezes(&self.nota_meio, &marcas, Some(&self.nota_meio_soma), 1);
        let fim: Vec<f32> = meio
            .chunks_exact(LARGURA)
            .map(|t| self.nota_fim_soma + t.iter().zip(&self.nota_fim).map(|(a, b)| gelu(*a) * b).sum::<f32>())
            .collect();
        Some(fim.chunks_exact(2).map(|x| 1.0 / (1.0 + (x[0] - x[1]).exp())).collect())
    }

    fn linhas(&self, m: &Matriz, de: usize, quantas: usize) -> &[u8] {
        &self.dados[m.em + de * m.colunas..m.em + (de + quantas) * m.colunas]
    }

    /// `x` (uma linha por sílaba) vezes os pesos. Cada bloco de quatro linhas de pesos é aberto uma vez e usado em todas as sílabas.
    fn vezes(&self, m: &Matriz, x: &[f32], soma: Option<&[f32]>, fios: usize) -> Vec<f32> {
        let n = x.len() / m.colunas;
        let mut de_lado = vec![0f32; n * m.linhas]; // [peso][sílaba], para cada fio escrever num pedaço só dele
        let por_fio = m.linhas.div_ceil(fios).next_multiple_of(4);
        let trabalhar = |de: usize, saida: &mut [f32]| {
            // Os pesos abertos cabem no L2 do processador e as três sílabas, no L1: a memória não vira o gargalo.
            let mut pesos = vec![0f32; BLOCO * m.colunas];
            for (b, bloco) in saida.chunks_mut(BLOCO * n).enumerate() {
                let (linha, k) = (de + BLOCO * b, bloco.len() / n);
                for (j, (w, q)) in
                    pesos.chunks_exact_mut(m.colunas).zip(self.linhas(m, linha, k).chunks_exact(m.colunas)).enumerate()
                {
                    abrir(w, q, m.escala[linha + j]);
                }
                for (t, tres) in x.chunks(3 * m.colunas).enumerate() {
                    for g in (0..k).step_by(4) {
                        let r = produtos(&pesos[g * m.colunas..(g + 4) * m.colunas], tres, m.colunas);
                        for i in 0..tres.len() / m.colunas {
                            for j in g..(g + 4).min(k) {
                                bloco[j * n + 3 * t + i] = r[4 * i + j - g] + soma.map_or(0.0, |s| s[linha + j]);
                            }
                        }
                    }
                }
            }
        };
        std::thread::scope(|s| {
            let mut pedacos = de_lado.chunks_mut(por_fio * n).enumerate();
            let primeiro = pedacos.next();
            for (f, p) in pedacos {
                let trabalhar = &trabalhar;
                s.spawn(move || trabalhar(f * por_fio, p));
            }
            if let Some((_, p)) = primeiro {
                trabalhar(0, p);
            }
        });
        let mut saida = vec![0f32; de_lado.len()];
        for (j, linha) in de_lado.chunks_exact(n).enumerate() {
            for (i, v) in linha.iter().enumerate() {
                saida[i * m.linhas + j] = *v;
            }
        }
        saida
    }
}

fn somar(a: &mut [f32], b: &[f32]) {
    a.iter_mut().zip(b).for_each(|(a, b)| *a += b);
}

fn normalizar(x: &mut [f32], peso: &[f32], soma: Option<&[f32]>) {
    for t in x.chunks_exact_mut(LARGURA) {
        let media = t.iter().sum::<f32>() / LARGURA as f32;
        let var = t.iter().map(|v| (v - media) * (v - media)).sum::<f32>() / LARGURA as f32;
        let inv = 1.0 / (var + 1e-5).sqrt();
        t.iter_mut().zip(peso).for_each(|(v, p)| *v = (*v - media) * inv * p);
        if let Some(s) = soma {
            somar(t, s);
        }
    }
}

/// `x · Φ(x)`, com a função de erro de Abramowitz e Stegun 7.1.26 (erro abaixo de 2e-7).
fn gelu(x: f32) -> f32 {
    let z = x.abs() * std::f32::consts::FRAC_1_SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let p = t * (0.254_829_6 + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4))));
    let erf = 1.0 - p * (-z * z).exp();
    0.5 * x * (1.0 + if x < 0.0 { -erf } else { erf })
}

/// Cada sílaba olha as outras da mesma sequência. `qkv`: pergunta, chave e valor lado a lado.
fn atender(qkv: &[f32], tamanhos: &[usize], giro: Option<&[f32]>, janela: usize, fios: usize) -> Vec<f32> {
    let mut saida = vec![0f32; qkv.len() / 3];
    let mut tarefas = Vec::with_capacity(tamanhos.len());
    let (mut resto_q, mut resto_s) = (qkv, saida.as_mut_slice());
    for n in tamanhos {
        let (q, rq) = resto_q.split_at(n * 3 * LARGURA);
        let (s, rs) = std::mem::take(&mut resto_s).split_at_mut(n * LARGURA);
        (resto_q, resto_s) = (rq, rs);
        tarefas.push((q, s));
    }
    let por_fio = tarefas.len().div_ceil(fios);
    std::thread::scope(|escopo| {
        for grupo in tarefas.chunks_mut(por_fio) {
            escopo.spawn(move || grupo.iter_mut().for_each(|(q, s)| atender_uma(q, s, giro, janela)));
        }
    });
    saida
}

fn atender_uma(qkv: &[f32], saida: &mut [f32], giro: Option<&[f32]>, janela: usize) {
    let n = saida.len() / LARGURA;
    let mut partes = [vec![0f32; n * PARTE], vec![0f32; n * PARTE], vec![0f32; n * PARTE]];
    let mut pesos = vec![0f32; n];
    let angulos: Option<Vec<(f32, f32)>> =
        giro.map(|g| (0..n).flat_map(|i| g.iter().map(move |f| (i as f32 * f).sin_cos())).collect());
    for c in 0..CABECAS {
        for (p, parte) in partes.iter_mut().enumerate() {
            for i in 0..n {
                let de = i * 3 * LARGURA + p * LARGURA + c * PARTE;
                let destino = &mut parte[i * PARTE..(i + 1) * PARTE];
                destino.copy_from_slice(&qkv[de..de + PARTE]);
                if let (Some(a), true) = (&angulos, p < 2) {
                    let (x, y) = destino.split_at_mut(PARTE / 2);
                    for ((x, y), (sen, cos)) in x.iter_mut().zip(y).zip(&a[i * PARTE / 2..]) {
                        (*x, *y) = (*x * cos - *y * sen, *y * cos + *x * sen);
                    }
                }
            }
        }
        let [q, k, v] = &partes;
        for i in 0..n {
            let (de, ate) = (i.saturating_sub(janela), i.saturating_add(janela).min(n - 1) + 1);
            olhar(&q[i * PARTE..(i + 1) * PARTE], &k[de * PARTE..ate * PARTE], &mut pesos[de..ate]);
            let maior = pesos[de..ate].iter().copied().fold(f32::MIN, f32::max);
            let mut total = 0.0;
            for p in &mut pesos[de..ate] {
                *p = (*p - maior).exp();
                total += *p;
            }
            let destino = &mut saida[i * LARGURA + c * PARTE..i * LARGURA + (c + 1) * PARTE];
            for (p, v) in pesos[de..ate].iter().zip(v[de * PARTE..].chunks_exact(PARTE)) {
                let p = p / total;
                destino.iter_mut().zip(v).for_each(|(d, v)| *d += p * v);
            }
        }
    }
}

/// O quanto `q` combina com cada linha de `k`.
fn olhar(q: &[f32], k: &[f32], pesos: &mut [f32]) {
    for (p, k) in pesos.iter_mut().zip(k.chunks_exact(PARTE)) {
        let mut s = [0f32; 8];
        for (q, k) in q.chunks_exact(8).zip(k.chunks_exact(8)) {
            for i in 0..8 {
                s[i] += q[i] * k[i];
            }
        }
        *p = s.iter().sum::<f32>() / (PARTE as f32).sqrt();
    }
}

/// Pesos de 1 byte → números, com a escala da linha.
fn abrir(w: &mut [f32], q: &[u8], escala: f32) {
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    unsafe fn rapido(w: &mut [f32], q: &[u8], escala: f32) {
        w.iter_mut().zip(q).for_each(|(w, q)| *w = *q as i8 as f32 * escala);
    }
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        // SAFETY: o processador tem as instruções; o resto é o mesmo código seguro de baixo.
        return unsafe { rapido(w, q, escala) };
    }
    w.iter_mut().zip(q).for_each(|(w, q)| *w = *q as i8 as f32 * escala);
}

/// Os produtos de 4 linhas de pesos com até 3 sílabas: `[sílaba][peso]`.
fn produtos(w: &[f32], x: &[f32], colunas: usize) -> [f32; 12] {
    assert!(
        w.len() == 4 * colunas
            && x.len() <= 3 * colunas
            && x.len().is_multiple_of(colunas)
            && colunas.is_multiple_of(8)
    );
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") {
        // SAFETY: o processador tem as instruções, e os tamanhos foram conferidos acima.
        return unsafe { produtos_avx2(w, x, colunas) };
    }
    produtos_simples(w, x, colunas)
}

fn produtos_simples(w: &[f32], x: &[f32], colunas: usize) -> [f32; 12] {
    let mut r = [0f32; 12];
    for (i, x) in x.chunks_exact(colunas).enumerate() {
        for (j, w) in w.chunks_exact(colunas).enumerate() {
            let mut s = [0f32; 8];
            for (a, b) in x.chunks_exact(8).zip(w.chunks_exact(8)) {
                for k in 0..8 {
                    s[k] += a[k] * b[k];
                }
            }
            r[4 * i + j] = s.iter().sum();
        }
    }
    r
}

/// # Safety
/// Exige AVX2 e FMA, `w` com 4 linhas e `x` com até 3, todas de `colunas` números, múltiplo de 8.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn produtos_avx2(w: &[f32], x: &[f32], colunas: usize) -> [f32; 12] {
    use std::arch::x86_64::*;
    let mut r = [0f32; 12];
    let silabas = x.len() / colunas;
    let mut s = [_mm256_setzero_ps(); 12];
    let (w, x) = (w.as_ptr(), x.as_ptr());
    let mut c = 0;
    while c < colunas {
        for i in 0..silabas {
            let a = _mm256_loadu_ps(x.add(i * colunas + c));
            for j in 0..4 {
                s[4 * i + j] = _mm256_fmadd_ps(a, _mm256_loadu_ps(w.add(j * colunas + c)), s[4 * i + j]);
            }
        }
        c += 8;
    }
    for (r, s) in r.iter_mut().zip(s) {
        let mut v = [0f32; 8];
        _mm256_storeu_ps(v.as_mut_ptr(), s);
        *r = v.iter().sum();
    }
    r
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn revisao_laya_recusa_arquivo_antes_de_usar_posicoes_do_cabecalho() {
        let cab = serde_json::json!({
            "pergunta": [0], "marcas": [0, 0], "letras": {}, "fim": 0,
            "juntas": {"em": 0, "quantas": 0},
            "pesos": {"silabas": {"forma": [1]}, "0.qkv": {"forma": [2304, 768], "em": u64::MAX, "tipo": "i8"}}
        })
        .to_string();
        let mut dados = b"LAYA1\n".to_vec();
        dados.extend_from_slice(&(cab.len() as u32).to_le_bytes());
        dados.extend_from_slice(cab.as_bytes());
        assert!(Laya::abrir(dados).is_err());
    }
}
