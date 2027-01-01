//! 017 (T007, sobra R2 do código renovável): qual conjunto de cadeados vale numa conta quando ela mudou em mais de um
//! computador antes de eles se falarem, e o que cada código de recuperação novo diz do conjunto que ele substituiu.
//!
//! **A regra** ([`escolher`]): o que o programa gera sozinho nunca vence uma mudança que a pessoa fez.
//!
//! 1. Vale a senha criada por último pela data de criação da senha. Posição e resumo desempatam. Nenhum código, nem
//!    o pedido pela pessoa, traz de volta uma senha que ela já trocou em outro computador, por mais mudanças que a conta
//!    tenha feito do lado de lá.
//! 2. Entre os conjuntos com essa senha, vale o do último código que a pessoa pediu. O código que o programa gerou sozinho
//!    na entrada conta como parte da mudança que ele encontrou: vem logo depois dela, e perde para qualquer outra que a
//!    pessoa tenha feito e ele não conhecia.
//!
//! Quem faz uma mudança nova parte sempre do que vale e cita a ponta da corrente, então ela sempre vence o que já
//! conhecia. A escolha depende só do que está guardado, nunca da ordem de chegada.
//!
//! **A marca** ([`sal_do_codigo`]): o formato do evento não muda (um programa de antes recusaria um campo novo, e a corrente
//! da conta pararia nele). O sal do cadeado do código, que já é assinado com o evento, diz que conjunto o código substituiu,
//! se foi o programa que o gerou, e que códigos já perdidos em outros computadores quem o fez tinha visto: é por aí que o
//! computador de um código perdido sabe se a pessoa já leu que ele não vale ([`Conjuntos::vistos_por`]). O sal continua
//! único (uma parte é sorteada), e o código tem 100 bits por si.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use sha2::{Digest, Sha256};

use super::formato::Resumo;
use super::loja::{Cadeado, Cadeados, Finalidade, Sal};

/// Um conjunto de cadeados que é nó da corrente de uma conta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conjunto {
    pub instante: i128,
    pub posicao: u32,
    pub resumo: Resumo,
    pub cadeados: Cadeados,
}

/// O lugar de um conjunto na corrente: a maior posição vence e, no empate, o menor resumo.
type Ordem = (u32, Reverse<Resumo>);
type OrdemSenha = (i128, Ordem);

/// Quem fez o código novo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origem {
    /// A pessoa pediu, ou criou uma senha entrando com o anterior.
    Pessoa,
    /// O programa, na entrada dela.
    Programa,
}

/// O sal de um código: o sorteio, o começo do resumo do conjunto substituído (é ele que diz se há marca) e o começo, mais
/// curto, de cada um dos [`CITADOS`].
const SORTEIO: usize = 4;
const COMECO: usize = 6;
const CURTO: usize = 3;
/// Quantos códigos perdidos a marca cita, além do que o código substituiu. O que não couber só faz um computador avisar
/// de novo, com a verdade.
pub(super) const CITADOS: usize = 2;
const MARCA: usize = COMECO + CITADOS * CURTO;

fn mascara(origem: Origem, sorteio: &[u8]) -> [u8; MARCA] {
    let dominio: &[u8] = match origem {
        Origem::Pessoa => b"rustinho/codigo/pessoa\0",
        Origem::Programa => b"rustinho/codigo/programa\0",
    };
    let resumo = Sha256::new().chain_update(dominio).chain_update(sorteio).finalize();
    let mut m = [0; MARCA];
    m.copy_from_slice(&resumo[..MARCA]);
    m
}

fn comeco(resumo: &Resumo) -> [u8; COMECO] {
    let mut c = [0; COMECO];
    c.copy_from_slice(&resumo[..COMECO]);
    c
}

/// O sal do cadeado de um código que entra no lugar do conjunto `substitui`, feito por quem já tinha `visto` estes códigos
/// perdidos (cabem os primeiros [`CITADOS`]): o `sorteio` e, embaralhados com ele, os começos dos resumos.
pub(super) fn sal_do_codigo(sorteio: [u8; SORTEIO], substitui: &Resumo, visto: &[Resumo], origem: Origem) -> Sal {
    let mut marca = comeco(substitui).to_vec();
    // Um lugar que sobra repete o substituído.
    let citados = visto.iter().chain(std::iter::repeat(substitui)).take(CITADOS);
    citados.for_each(|r| marca.extend(&r[..CURTO]));
    let mut sal = Sal::default();
    sal[..SORTEIO].copy_from_slice(&sorteio);
    for (i, (a, b)) in mascara(origem, &sorteio).iter().zip(marca).enumerate() {
        sal[SORTEIO + i] = a ^ b;
    }
    sal
}

/// A marca do `codigo`, se foi essa a `origem` dele: o começo do conjunto que ele diz substituir e os dos que cita. Só vale
/// quando o substituído existe na conta: num sal sem marca, sai um valor qualquer.
fn marca(codigo: &Cadeado, origem: Origem) -> ([u8; COMECO], Vec<[u8; CURTO]>) {
    let sal = codigo.sal();
    let mut m = mascara(origem, &sal[..SORTEIO]);
    for (a, b) in m.iter_mut().zip(&sal[SORTEIO..]) {
        *a ^= b;
    }
    let mut substituido = [0; COMECO];
    substituido.copy_from_slice(&m[..COMECO]);
    (substituido, m[COMECO..].as_chunks::<CURTO>().0.to_vec())
}

/// Os conjuntos de uma conta, em ordem de posição e de resumo. O que cada código substituiu sai daqui.
pub struct Conjuntos<'a> {
    todos: Vec<&'a Conjunto>,
    pelo_comeco: HashMap<[u8; COMECO], usize>,
}

impl<'a> Conjuntos<'a> {
    pub fn novo(conjuntos: &'a [Conjunto]) -> Conjuntos<'a> {
        let mut todos: Vec<&Conjunto> = conjuntos.iter().collect();
        todos.sort_by_key(|c| (c.posicao, c.resumo));
        let pelo_comeco = todos.iter().enumerate().map(|(i, c)| (comeco(&c.resumo), i)).collect();
        Conjuntos { todos, pelo_comeco }
    }

    /// O conjunto que `c` substituiu ao criar um código, se foi essa a `origem` dele. Sempre um de antes na corrente.
    fn substituido(&self, c: &Conjunto, origem: Origem) -> Option<usize> {
        let codigo = c.cadeados.de(Finalidade::Codigo)?;
        let i = *self.pelo_comeco.get(&marca(codigo, origem).0)?;
        (self.todos[i].posicao < c.posicao).then_some(i)
    }

    /// Os conjuntos que quem fez o `c` já tinha visto, além dos que vêm antes dele na corrente: o que criou o código que ele
    /// traz (quando a conta mudou em mais de um computador, pode ter vindo do outro lado) e os que a marca desse código cita.
    pub fn vistos_por(&self, c: &Conjunto) -> Vec<Resumo> {
        let Some(codigo) = c.cadeados.de(Finalidade::Codigo) else { return Vec::new() };
        let mut vistos: Vec<Resumo> = self.criador(Finalidade::Codigo, codigo).map(|c| c.resumo).into_iter().collect();
        for origem in [Origem::Pessoa, Origem::Programa] {
            let Some(i) = self.substituido(c, origem) else { continue };
            vistos.push(self.todos[i].resumo);
            let citados = marca(codigo, origem).1;
            let citou = |t: &&&Conjunto| t.posicao < c.posicao && citados.iter().any(|x| t.resumo.starts_with(x));
            vistos.extend(self.todos.iter().filter(citou).map(|t| t.resumo));
        }
        vistos
    }

    /// Os conjuntos com um destes resumos.
    pub fn com_resumo<'b>(&'b self, resumos: &'b BTreeSet<Resumo>) -> impl Iterator<Item = &'a Conjunto> + 'b {
        self.todos.iter().copied().filter(|c| resumos.contains(&c.resumo))
    }

    /// O primeiro conjunto com este `cadeado`: o que o criou (os outros o copiaram).
    pub fn criador(&self, finalidade: Finalidade, cadeado: &Cadeado) -> Option<&'a Conjunto> {
        self.todos.iter().find(|c| c.cadeados.de(finalidade) == Some(cadeado)).copied()
    }

    /// Os conjuntos que criaram um código (e não só copiaram o de antes).
    pub fn com_codigo_novo(&self) -> Vec<(&'a Conjunto, &'a Cadeado)> {
        let mut novos: Vec<(&Conjunto, &Cadeado)> = Vec::new();
        for c in &self.todos {
            let codigo = c.cadeados.de(Finalidade::Codigo);
            novos.extend(codigo.filter(|x| novos.iter().all(|(_, y)| x != y)).map(|x| (*c, x)));
        }
        novos
    }

    /// O conjunto que vale.
    fn que_vale(&self) -> Option<&'a Conjunto> {
        let mut senhas: BTreeMap<Option<&[u8]>, OrdemSenha> = BTreeMap::new();
        // A mudança da pessoa a que cada conjunto pertence: ele mesmo ou, no código do programa, a que ele encontrou.
        let mut da_pessoa: Vec<Ordem> = Vec::with_capacity(self.todos.len());
        let mut melhor: Option<((OrdemSenha, Ordem, Ordem), &Conjunto)> = None;
        for c in &self.todos {
            let ordem = (c.posicao, Reverse(c.resumo));
            let senha = c.cadeados.de(Finalidade::Senha);
            // O primeiro com esta senha é o que a criou.
            let da_senha = *senhas.entry(senha.map(|s| s.0.as_slice())).or_insert((c.instante, ordem));
            let base = self.substituido(c, Origem::Programa);
            let da_mudanca = base.map_or(ordem, |i| da_pessoa[i]);
            da_pessoa.push(da_mudanca);
            let chave = (da_senha, da_mudanca, ordem);
            if melhor.as_ref().is_none_or(|(m, _)| chave > *m) {
                melhor = Some((chave, c));
            }
        }
        melhor.map(|(_, c)| c)
    }
}

/// O conjunto de cadeados que vale entre os de uma conta (a regra está no começo deste arquivo).
pub(super) fn escolher(conjuntos: &[Conjunto]) -> Option<&Conjunto> {
    match conjuntos {
        // O caso de todo dia: a conta que nunca mudou.
        [unico] => Some(unico),
        _ => Conjuntos::novo(conjuntos).que_vale(),
    }
}

#[cfg(test)]
mod testes {
    use super::super::loja::{TAMANHO_CADEADO, VERSAO_CADEADO};
    use super::*;

    fn cadeado(sal: Sal, resto: u8) -> Cadeado {
        let mut c = [resto; TAMANHO_CADEADO];
        c[0] = VERSAO_CADEADO;
        c[1..1 + sal.len()].copy_from_slice(&sal);
        Cadeado(c)
    }

    /// O resumo `n`: quanto menor, mais cedo ele ganha um empate.
    fn resumo(n: u8) -> Resumo {
        let mut r = [n; 32];
        r[31] = !n;
        r
    }

    /// Um conjunto na `posicao`, com a senha e o código dados. O `n` é o resumo dele.
    fn conjunto(posicao: u32, n: u8, senha: u8, codigo: Option<Cadeado>) -> Conjunto {
        let mut itens = vec![(Finalidade::Senha, cadeado([senha; 16], senha))];
        itens.extend(codigo.map(|c| (Finalidade::Codigo, c)));
        Conjunto { instante: 0, posicao, resumo: resumo(n), cadeados: Cadeados::novo(itens).unwrap() }
    }

    #[test]
    fn t019_a_data_manda_antes_da_posicao() {
        let mut a = conjunto(3, 1, 1, None);
        let mut b = conjunto(2, 2, 2, None);
        a.instante = 100;
        b.instante = 101;
        assert_eq!(vale(&[a.clone(), b.clone()]), 2);
        a.instante = 101;
        assert_eq!(vale(&[a.clone(), b.clone()]), 1);
        a.instante = 102;
        assert_eq!(vale(&[a, b]), 1);
    }

    /// O código `n`, criado pela `origem` no lugar do conjunto `substitui`.
    fn codigo(n: u8, substitui: u8, origem: Origem) -> Option<Cadeado> {
        que_viu(n, substitui, &[], origem)
    }

    /// O mesmo, feito por quem já tinha `visto` estes.
    fn que_viu(n: u8, substitui: u8, visto: &[u8], origem: Origem) -> Option<Cadeado> {
        let visto: Vec<Resumo> = visto.iter().map(|n| resumo(*n)).collect();
        Some(cadeado(sal_do_codigo([n; SORTEIO], &resumo(substitui), &visto, origem), n))
    }

    /// O que quem fez o conjunto `n` já tinha visto, fora da corrente.
    fn vistos(todos: &[Conjunto], n: u8) -> Vec<u8> {
        let c = todos.iter().find(|c| c.resumo == resumo(n)).unwrap();
        let vistos: BTreeSet<u8> = Conjuntos::novo(todos).vistos_por(c).iter().map(|r| r[0]).collect();
        vistos.into_iter().collect()
    }

    /// O resumo do que vale, o mesmo em qualquer ordem de chegada.
    #[track_caller]
    fn vale(conjuntos: &[Conjunto]) -> u8 {
        let escolhido = escolher(conjuntos).unwrap().resumo[0];
        let mut outros = conjuntos.to_vec();
        for _ in 0..conjuntos.len() {
            outros.rotate_left(1);
            assert_eq!(escolher(&outros).unwrap().resumo[0], escolhido, "a ordem de chegada não importa");
            let mut ao_contrario = outros.clone();
            ao_contrario.reverse();
            assert_eq!(escolher(&ao_contrario).unwrap().resumo[0], escolhido, "a ordem de chegada não importa");
        }
        escolhido
    }

    use Origem::{Pessoa, Programa};

    #[test]
    fn sem_codigo_novo_vale_a_regra_de_sempre() {
        assert_eq!(escolher(&[]), None);
        assert_eq!(vale(&[conjunto(0, 9, 1, None)]), 9);
        assert_eq!(vale(&[conjunto(0, 9, 1, None), conjunto(1, 8, 2, None), conjunto(2, 7, 3, None)]), 7, "a última");
        assert_eq!(vale(&[conjunto(0, 1, 1, None), conjunto(1, 8, 2, None), conjunto(1, 7, 3, None)]), 7, "o empate");
        // O código que nasceu com a loja tem um sal qualquer: não cita conjunto nenhum.
        let da_loja = Some(cadeado([77; 16], 77));
        let todos = [conjunto(0, 9, 1, da_loja.clone()), conjunto(1, 8, 2, da_loja)];
        assert_eq!(vale(&todos), 8);
        assert_eq!([vistos(&todos, 9), vistos(&todos, 8)], [[9], [9]], "só o que criou o código");
    }

    /// O programa nunca vence a pessoa, dos dois lados do empate e com quantos códigos ele tiver gerado.
    #[test]
    fn o_programa_nunca_vence_a_pessoa() {
        let base = conjunto(0, 9, 1, None);
        for (programa, pessoa) in [(3, 4), (4, 3)] {
            let auto = conjunto(1, programa, 1, codigo(10, 9, Programa));
            let auto_2 = conjunto(2, 5, 1, codigo(11, programa, Programa));
            let auto_3 = conjunto(3, 6, 1, codigo(12, 5, Programa));
            for dela in [conjunto(1, pessoa, 2, None), conjunto(1, pessoa, 1, codigo(20, 9, Pessoa))] {
                assert_eq!(vale(&[base.clone(), auto.clone(), dela.clone()]), pessoa);
                let todos = [base.clone(), auto.clone(), auto_2.clone(), auto_3.clone(), dela];
                assert_eq!(vale(&todos), pessoa);
            }
            // Sozinho, o do programa vale, e o mais novo dele também.
            assert_eq!(vale(&[base.clone(), auto.clone()]), programa);
            assert_eq!(vale(&[base.clone(), auto.clone(), auto_2.clone(), auto_3.clone()]), 6);
        }
    }

    /// A senha nova fica, mesmo quando a pessoa pediu muitos códigos com a senha de antes; e quem parte do que vale sempre
    /// vence o que conhecia.
    #[test]
    fn nenhum_codigo_traz_de_volta_a_senha_de_antes() {
        let base = conjunto(0, 9, 1, None);
        let senha = conjunto(1, 8, 2, None);
        let pedidos = [
            conjunto(1, 7, 1, codigo(10, 9, Pessoa)),
            conjunto(2, 6, 1, codigo(11, 7, Pessoa)),
            conjunto(3, 5, 1, codigo(12, 6, Pessoa)),
        ];
        let mut todos = vec![base, senha];
        todos.extend(pedidos);
        assert_eq!(vale(&todos), 8);
        // Um código novo depois disso cita a ponta (posição 4) e parte da senha que vale.
        todos.push(conjunto(4, 4, 2, codigo(13, 8, Pessoa)));
        assert_eq!(vale(&todos), 4);
        todos.push(conjunto(5, 3, 2, codigo(14, 4, Programa)));
        assert_eq!(vale(&todos), 3, "e o do programa, em cima dele");
        todos.push(conjunto(6, 2, 3, None));
        assert_eq!(vale(&todos), 2, "e outra senha, por último");
    }

    /// Depois de a corrente ter duas pontas, o código do programa que conhece a mudança da pessoa vale, mesmo assinado na
    /// ponta do outro ramo; e o último da pessoa vence o de antes dele.
    #[test]
    fn o_codigo_do_programa_acompanha_a_mudanca_que_ele_encontrou() {
        let base = conjunto(0, 9, 1, None);
        let pedido = conjunto(1, 8, 1, codigo(10, 9, Pessoa));
        let auto = [conjunto(1, 7, 1, codigo(11, 9, Programa)), conjunto(2, 6, 1, codigo(12, 7, Programa))];
        let depois = conjunto(3, 5, 1, codigo(13, 8, Programa));
        let mut todos = vec![base, pedido, depois];
        todos.extend(auto);
        assert_eq!(vale(&todos), 5, "o do programa, em cima do pedido");
        let cada = [5, 6, 7, 8].map(|n| vistos(&todos, n));
        assert_eq!(cada, [[5, 8], [6, 7], [7, 9], [8, 9]], "o que cada código substituiu");
        todos.push(conjunto(2, 4, 1, codigo(14, 8, Pessoa)));
        assert_eq!(vale(&todos), 4, "outro pedido da pessoa vence o do programa que não o conhecia");
    }

    /// Uma marca que diz ser do programa, num conjunto com outra senha, não rebaixa a mudança da pessoa; nem a que cita um
    /// conjunto que vem depois.
    #[test]
    fn a_marca_so_vale_onde_faz_sentido() {
        let base = conjunto(0, 9, 1, None);
        let outra_senha = conjunto(2, 8, 2, codigo(10, 9, Programa));
        let senha = conjunto(1, 7, 3, None);
        assert_eq!(vale(&[base.clone(), outra_senha, senha]), 8);
        let para_a_frente = conjunto(1, 6, 1, codigo(11, 5, Programa));
        let pedido = conjunto(2, 5, 1, codigo(12, 9, Pessoa));
        let todos = [base, para_a_frente, pedido];
        assert_eq!(vale(&todos), 5);
        assert_eq!(vistos(&todos, 6), [6], "e não o 5, que vem depois dele");
        assert_eq!(vistos(&todos, 5), [5, 9]);
    }

    /// Os códigos perdidos que quem fez o novo já tinha visto: até dois, os primeiros; nunca um que vem depois. Quem só copiou o
    /// código (trocou a senha) sabe o mesmo que quem o criou.
    #[test]
    fn a_marca_cita_os_codigos_perdidos_que_ja_tinha_visto() {
        for origem in [Pessoa, Programa] {
            let mut todos = vec![conjunto(0, 9, 1, None)];
            todos.extend([8, 7, 6, 5].map(|n| conjunto(1, n, 1, codigo(n, 9, Pessoa))));
            todos.push(conjunto(2, 4, 1, que_viu(20, 5, &[7, 8, 6], origem)));
            todos.push(conjunto(2, 3, 1, que_viu(21, 5, &[6], origem)));
            todos.push(conjunto(2, 2, 1, que_viu(22, 5, &[4], origem)));
            assert_eq!(vistos(&todos, 4), [4, 5, 7, 8], "{origem:?}: o terceiro não coube");
            assert_eq!(vistos(&todos, 3), [3, 5, 6], "{origem:?}");
            assert_eq!(vistos(&todos, 2), [2, 5], "{origem:?}: o 4 não vem antes dele");
            let copiado = todos[5].cadeados.de(Finalidade::Codigo).cloned();
            todos.push(conjunto(3, 1, 2, copiado));
            assert_eq!(vistos(&todos, 1), [4, 5, 7, 8]);
        }
    }

    /// O sal: uma parte sorteada, a outra embaralhada (nenhum resumo aparece nele), e cada origem só se lê como ela.
    #[test]
    fn o_sal_diz_o_que_o_codigo_substituiu() {
        for n in 0..=255 {
            let substitui = resumo(n);
            for (origem, outra) in [(Pessoa, Programa), (Programa, Pessoa)] {
                let sal = sal_do_codigo([n; SORTEIO], &substitui, &[resumo(77)], origem);
                let c = cadeado(sal, 1);
                assert_eq!(marca(&c, origem), (comeco(&substitui), vec![[77; CURTO], [n; CURTO]]));
                assert_ne!(marca(&c, outra).0, comeco(&substitui));
                assert_ne!(sal[SORTEIO..SORTEIO + COMECO], substitui[..COMECO]);
            }
        }
    }
}
