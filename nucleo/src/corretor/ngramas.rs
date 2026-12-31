//! Primeira etapa dos n-gramas do Spellbook 0.4.2. Ele expande as 100 melhores raízes.
//! Conte os trechos pelo índice e deixe a expansão e a classificação final com o próprio Spellbook.
use std::collections::{BinaryHeap, HashMap};
use std::hash::{BuildHasherDefault, DefaultHasher};

use spellbook::Dictionary;

// Os ids chegam em ordem. Em cada bloco, o bit de uma raiz só pode ser marcado
// uma vez por trecho, mesmo quando a raiz contém várias cópias dele.
type Ocorrencias = Vec<(u32, u32)>;

fn marcar(lista: &mut Ocorrencias, id: u32) {
    let bloco = id / 32;
    let bit = 1u32 << (id % 32);
    if let Some((ultimo, mascara)) = lista.last_mut() {
        if *ultimo == bloco {
            *mascara |= bit;
            return;
        }
    }
    lista.push((bloco, bit));
}

// Uma coluna por raiz. Cada linha guarda um bit dos 32 contadores, do menos
// significativo ao mais significativo. São até três trechos e um ponto de
// prefixo por caractere da consulta.
const BITS: usize = (4 * spellbook::MAX_WORD_LEN).ilog2() as usize + 1;

#[derive(Clone, Default)]
struct Notas([u32; BITS]);

impl Notas {
    fn somar(&mut self, mut mascara: u32) {
        for linha in &mut self.0 {
            let transporte = *linha & mascara;
            *linha ^= mascara;
            if transporte == 0 {
                break;
            }
            mascara = transporte;
        }
    }

    fn acima(&self, corte: i16) -> u32 {
        if corte < 0 {
            return u32::MAX;
        }
        // Um bit mais significativo diferente decide. Se for igual, vale o resultado anterior.
        let mut maiores = 0;
        for (i, &linha) in self.0.iter().enumerate() {
            if corte & (1 << i) == 0 {
                maiores |= linha;
            } else {
                maiores &= linha;
            }
        }
        maiores
    }

    fn pontos(&self, pos: u32) -> i16 {
        let mut valor = 0;
        for &linha in self.0.iter().rev() {
            valor = (valor << 1) | ((linha >> pos) & 1) as i16;
        }
        valor
    }
}

#[derive(Default)]
pub(super) struct NGramas {
    raizes: Vec<(&'static str, i16)>,
    iniciais: HashMap<char, Ocorrencias>,
    pares_iniciais: HashMap<(char, char), Vec<u32>>,
    indice: HashMap<String, Ocorrencias>,
    regras: String,
    prefixos: Vec<(String, String)>,
    sufixos: HashMap<String, Vec<Sufixo>>,
}

struct Sufixo {
    classe: char,
    final_da_raiz: String,
    regra: String,
}

fn trechos(s: &str, mut visitar: impl FnMut(&str)) {
    for (i, _) in s.char_indices() {
        for (j, c) in s[i..].char_indices().take(3) {
            visitar(&s[i..i + j + c.len_utf8()]);
        }
    }
}

impl NGramas {
    pub(super) fn novo(aff: &str, dic: &'static str) -> Self {
        let mut tabela = Self::default();
        let mut vetos = Vec::new();
        let mut cruzar = "";
        for linha in aff.lines() {
            match linha.split_whitespace().collect::<Vec<_>>().as_slice() {
                // Já tentados na primeira passagem. REP pode até impedir a busca por sugerir "pro duqx".
                ["REP" | "MAP" | "TRY", ..] => continue,
                ["PFX" | "SFX", _, modo, _] => {
                    cruzar = *modo;
                    continue;
                }
                ["PFX", classe, _, acrescimo, ..] => {
                    let inicio = acrescimo.split('/').next().unwrap();
                    let chave = if inicio == "0" { "" } else { inicio };
                    tabela.prefixos.push((chave.to_owned(), format!("PFX {classe} {cruzar} 1\n{linha}\n")));
                    continue;
                }
                ["SFX", classe, _, acrescimo, condicao, ..] => {
                    let fim = acrescimo.split('/').next().unwrap();
                    let chave = if fim == "0" { "" } else { fim };
                    let literal = condicao.rsplit(|c: char| !c.is_alphabetic()).next().unwrap();
                    tabela.sufixos.entry(chave.to_owned()).or_default().push(Sufixo {
                        classe: classe.chars().next().unwrap(),
                        final_da_raiz: literal.to_owned(),
                        regra: format!("SFX {classe} {cruzar} 1\n{linha}\n"),
                    });
                    continue;
                }
                ["NOSUGGEST" | "FORBIDDENWORD" | "ONLYINCOMPOUND", flag] => vetos.push(*flag),
                _ => {}
            }
            tabela.regras.push_str(linha);
            tabela.regras.push('\n');
        }
        for linha in dic.lines().skip(1) {
            let (_, flags) = linha.split_once('/').unwrap_or((linha, ""));
            if !vetos.iter().any(|v| flags.contains(*v)) {
                tabela.inserir(linha);
            }
        }
        tabela
    }

    pub(super) fn inserir(&mut self, linha: &'static str) {
        let raiz = linha.split(['/', '\t']).next().unwrap().to_lowercase();
        let Some(inicial) = raiz.chars().next() else { return };
        let id = self.raizes.len() as u32;
        self.raizes.push((linha, raiz.chars().count() as i16));
        marcar(self.iniciais.entry(inicial).or_default(), id);
        // Só a inicial ignora a caixa no cálculo do prefixo comum.
        if let Some(segunda) = linha.chars().nth(1) {
            self.pares_iniciais.entry((inicial, segunda)).or_default().push(id);
        }
        trechos(&raiz, |parte| {
            if let Some(lista) = self.indice.get_mut(parte) {
                marcar(lista, id);
            } else {
                let mut lista = Vec::new();
                marcar(&mut lista, id);
                self.indice.insert(parte.to_owned(), lista);
            }
        });
    }

    fn melhores(&self, chave: &str) -> BinaryHeap<(i16, usize)> {
        let inicial = chave.chars().next().unwrap();
        let tamanho = chave.chars().count() as i16;
        let mut notas = vec![Notas::default(); self.raizes.len().div_ceil(32)];
        let mut contar = |lista: &Ocorrencias| {
            for &(bloco, mascara) in lista {
                notas[bloco as usize].somar(mascara);
            }
        };
        // Cada repetição na consulta vale um ponto.
        trechos(chave, |parte| {
            if let Some(lista) = self.indice.get(parte) {
                contar(lista);
            }
        });
        if let Some(lista) = self.iniciais.get(&inicial) {
            contar(lista);
        }
        if let Some(ids) = chave.chars().nth(1).and_then(|c| self.pares_iniciais.get(&(inicial, c))) {
            for &id in ids {
                let linha = self.raizes[id as usize].0;
                let bloco = &mut notas[id as usize / 32];
                let bit = 1u32 << (id % 32);
                for _ in chave.chars().zip(linha.chars()).skip(1).take_while(|(a, b)| a == b) {
                    bloco.somar(bit);
                }
            }
        }
        let mut melhores = BinaryHeap::<(i16, usize)>::with_capacity(100);
        let mut corte = i16::MIN;
        for (bloco, contadores) in notas.iter().enumerate() {
            // O tamanho só desconta pontos. Visite os bits em ordem de id para preservar os empates.
            let mut candidatos = contadores.acima(corte);
            while candidatos != 0 {
                let pos = candidatos.trailing_zeros();
                candidatos &= candidatos - 1;
                let i = bloco * 32 + pos as usize;
                let Some(&(_, comprimento)) = self.raizes.get(i) else { break };
                let nota = contadores.pontos(pos) - (comprimento - tamanho - 2).max(0);
                if nota <= corte {
                    continue;
                }
                if melhores.len() < 100 {
                    melhores.push((-nota, i));
                } else {
                    *melhores.peek_mut().unwrap() = (-nota, i);
                }
                if melhores.len() == 100 {
                    corte = -melhores.peek().unwrap().0;
                }
            }
        }
        melhores
    }

    pub(super) fn sugerir(&self, palavra: &str, saida: &mut Vec<String>) -> bool {
        let chave = palavra.to_lowercase();
        let melhores = self.melhores(&chave);

        let mut dic = format!("{}\n", melhores.len());
        let mut bases = Vec::with_capacity(melhores.len());
        for (_, i) in melhores {
            let linha = self.raizes[i].0;
            dic.push_str(linha);
            dic.push('\n');
            if let Some(base) = linha.split_once('/') {
                bases.push(base);
            }
        }
        // Inclusive para o sufixo vazio, exija uma raiz da classe com o final obrigatório.
        // O Spellbook ainda confere a condição completa, por exemplo em produzir → produz.
        let mut aff = self.regras.clone();
        // O Spellbook só expande prefixos presentes no começo da consulta em minúsculas.
        for (inicio, regra) in &self.prefixos {
            if chave.starts_with(inicio.as_str()) {
                aff.push_str(regra);
            }
        }
        for i in chave.char_indices().map(|(i, _)| i).chain([chave.len()]) {
            if let Some(regras) = self.sufixos.get(&chave[i..]) {
                for s in regras {
                    if bases.iter().any(|(r, f)| r.ends_with(s.final_da_raiz.as_str()) && f.contains(s.classe)) {
                        aff.push_str(&s.regra);
                    }
                }
            }
        }
        // O desempate deve ser estável mesmo reconstruindo a lista a cada consulta.
        let hash = BuildHasherDefault::<DefaultHasher>::default();
        let Ok(d) = Dictionary::new_with_hasher(&aff, &dic, hash) else { return false };
        d.suggest(palavra, saida);
        true
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn r12_mesmas_cem_raizes_da_contagem_individual() {
        let mut indice = NGramas::default();
        for _ in 0..19 {
            for linha in ["banana/D", "BAnana", "bananá", "Banana", "ana", "pá", "pássaro", "produção", "produzir/a"]
            {
                indice.inserir(linha);
            }
        }
        let longa = "a".repeat(spellbook::MAX_WORD_LEN);
        for chave in ["banana", "pás", "produqx", "qzxwkjvf", "aaa", longa.as_str()] {
            let mut esperado = Vec::new();
            for (i, &(linha, tamanho)) in indice.raizes.iter().enumerate() {
                let raiz = linha.split('/').next().unwrap().to_lowercase();
                let mut pontos = 0i16;
                trechos(chave, |t| pontos += raiz.contains(t) as i16);
                if raiz.starts_with(chave.chars().next().unwrap()) {
                    pontos += 1 + chave.chars().zip(linha.chars()).skip(1).take_while(|(a, b)| a == b).count() as i16;
                }
                let desconto = (tamanho - chave.chars().count() as i16 - 2).max(0);
                esperado.push((desconto - pontos, i));
            }
            esperado.sort_unstable();
            esperado.truncate(100);
            assert_eq!(indice.melhores(chave).into_sorted_vec(), esperado, "{chave}");
        }
    }

    #[test]
    fn r12_prefixos_so_entram_na_expansao_quando_combinam_com_a_consulta() {
        let aff = "SET UTF-8\nPFX A Y 2\nPFX A 0 re .\nPFX A 0 des .\n";
        let dic = "1\nfazer/A\n";
        let indice = NGramas::novo(aff, dic);
        assert!(!indice.regras.contains("PFX "));
        let mut lista = Vec::new();
        for termo in ["refazer", "desfazer"] {
            assert!(indice.sugerir(termo, &mut lista));
            assert!(lista.iter().any(|s| s == termo), "{lista:?}");
        }
    }

    #[test]
    fn r12_um_registro_por_trecho_a_cada_32_raizes() {
        let mut indice = NGramas::default();
        for _ in 0..97 {
            indice.inserir("banana");
        }
        for trecho in ["a", "an", "ana"] {
            assert_eq!(indice.indice[trecho].len(), 4, "{trecho}");
        }
    }
}
