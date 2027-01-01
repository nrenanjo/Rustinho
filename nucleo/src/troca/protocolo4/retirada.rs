//! 0.9.19 Beta, fase B (010, T006a P5; desenho v6 §6, D9, E5, H6, I2, I12): a retirada de computadores numa loja da
//! Beta, e "aprovar este mesmo computador" (P6; G1, H1, I3).
//!
//! - **Só com a senha de um gerente** (a [`AcaoDeGerente`]): a loja e a conta dele assinam a [`RetiradaLoja`].
//! - **A própria chave nunca entra na lista** (D9, só na origem, E5):
//!   - retirar um computador, ou uma chave só, que é a deste computador: recusado;
//!   - "retirar tudo o que a conta X aprovou": a chave deste computador sai da lista, com o aviso (H6); se a lista
//!     ficar vazia, só avisa e não grava nada (I12).
//! - **Mais de 32 chaves** viram mais de uma retirada (cada uma tem de 1 a 32).
//! - **O conjunto canônico guardado:** quem grava é o `guardado::aplicar`, que guarda só as retiradas escolhidas e tira
//!   pela exceção a guardada que deixou de ser a escolhida de toda chave dela.
//! - **Aprovar este mesmo computador** ([`aprovar_este_mesmo`]): a aprovação (a) deste computador só quando, depois de
//!   retirados os fantasmas, não sobra outro computador autorizado na loja (o caso "todos os outros perdidos"); nos
//!   outros casos, a volta é por um convite de um computador autorizado.

use std::collections::BTreeSet;

use rusqlite::Connection;

use super::acao::AcaoDeGerente;
use super::formato::{tamanho, Resumo};
use super::guardado;
use super::registro_plano::{
    Aprovacao, AprovacaoLoja, Computador, RegistroPlano, RetiradaLoja, TEXTO_RETIRAR_A_SI_MESMO,
};
use super::Chave;
use crate::erro::{Erro, Resultado};

/// Texto para a tela: o computador não tem chave autorizada (já está fora da loja).
pub const TEXTO_NADA_A_RETIRAR: &str = "Este computador já está fora da loja: não há o que retirar.";
/// Texto para a tela (T006b): a identidade escolhida não é de uma aprovação daquele computador.
pub const TEXTO_CHAVE_DE_OUTRO_COMPUTADOR: &str =
    "Esta identidade não é deste caixa. Nada foi retirado. Abra a lista de caixas de novo e escolha outra vez.";
/// Texto para a tela: a chave escolhida não é conhecida neste computador.
pub const TEXTO_CHAVE_DESCONHECIDA: &str = "Esta identidade não aparece no registro da loja neste computador.";
/// Texto para a tela (I12): a lista ficou vazia.
pub const TEXTO_NADA_DA_CONTA: &str = "Nenhum computador aprovado por este gerente pode ser retirado daqui. Nada foi \
     gravado.";
/// Texto para a tela (G1, I3): ainda há outro computador autorizado.
pub const TEXTO_HA_OUTRO_AUTORIZADO: &str = "Ainda há outro computador autorizado na loja. Peça a ele um convite para \
     este computador. Se os outros computadores não existem mais, retire-os antes (eles aparecem na lista de caixas).";
/// 010 (revisão 34, B-30): o aviso de "retirar tudo o que a conta aprovou", com quantos saíram e, se for o caso, por
/// que este computador ficou.
pub fn texto_da_retirada_da_conta(sairam: usize, ficou_a_propria: bool) -> String {
    if sairam == 0 {
        return TEXTO_NADA_DA_CONTA.to_string();
    }
    let quantos = if sairam == 1 {
        "1 computador saiu da loja.".to_string()
    } else {
        format!("{sairam} computadores saíram da loja.")
    };
    if ficou_a_propria {
        // Parecer 48, B-5: a orientação do texto antigo (H6) volta.
        format!(
            "{quantos} Este computador continua na loja: ele não retira a si mesmo. Para retirá-lo, use outro \
             computador da loja."
        )
    } else {
        quantos
    }
}

/// Texto para a tela: este computador já está autorizado.
pub const TEXTO_JA_AUTORIZADO: &str = "Este computador já está aprovado na loja.";
/// 010 (T009, P4; N-7 da revisão 21): o teto de 32 em "aprovar este mesmo". Aqui não há outro computador autorizado
/// para gerar um convite; o caminho é outro gerente da loja aprovar este computador com a senha dele.
pub const TEXTO_TETO_APROVAR_ESTE: &str =
    "Você já aprovou 32 computadores, o máximo de cada gerente. Outro gerente da \
     loja pode aprovar este computador aqui mesmo, com a senha dele. Se a loja tem um gerente só, fale com o suporte \
     do Rustinho.";

/// Diga por que (o motivo vai assinado na retirada).
fn motivo_limpo(motivo: &str) -> Resultado<String> {
    let m = crate::texto::limpar(motivo);
    if m.is_empty() {
        return Err(Erro::campo("motivo", "Diga por que o caixa está saindo da loja."));
    }
    if !super::registro_plano::motivo_valido(&m) {
        return Err(Erro::campo("motivo", "O motivo está longo demais."));
    }
    Ok(m)
}

/// Assina e grava a retirada das `chaves` (de 32 em 32), pelo `guardado::aplicar`. Devolve quantas retiradas nasceram.
fn retirar_chaves(
    conn: &Connection,
    acao: &AcaoDeGerente,
    chaves: &BTreeSet<Chave>,
    motivo: &str,
    propria: &Chave,
) -> Resultado<usize> {
    let lista: Vec<Chave> = chaves.iter().copied().collect();
    let agora = crate::tempo::agora();
    let (par_loja, par_conta) = (acao.par_loja()?, acao.par_conta()?);
    let mut novas = Vec::new();
    for parte in lista.chunks(tamanho::RETIRADA_CHAVES_MAXIMAS) {
        let nova = RetiradaLoja::assinar(
            &par_loja,
            &par_conta,
            acao.conta,
            &acao.raiz.loja_id,
            parte,
            motivo,
            &agora,
            propria,
        )?;
        // O limite de cada parte inclui o texto já codificado, com aspas e acentos.
        // Verificar todas antes de aplicar qualquer parte e avisar no campo editável.
        nova.para_json().map_err(|_| Erro::campo("motivo", "Encurte o motivo e tente de novo."))?;
        novas.push(nova);
    }
    let (_, reg) = guardado::aplicar(conn, &acao.raiz, &[], &[], &[], &novas)?;
    // T023 (parecer 111, B-3): relê e confere que cada chave saiu, como o `aprovar_este_mesmo` confere a dele.
    if lista.iter().any(|k| reg.autorizada(k)) {
        return Err(Erro::Interno("a retirada não ficou valendo".into()));
    }
    Ok(novas.len())
}

/// Retira o computador `dispositivo` (todas as chaves autorizadas dele) ou, com `chave`, só aquela identidade.
/// `propria` é a chave deste computador. Não barra por pendência (a tela avisa antes).
pub fn retirar_computador(
    conn: &Connection,
    acao: &AcaoDeGerente,
    dispositivo: &str,
    chave: Option<Chave>,
    motivo: &str,
    propria: &Chave,
) -> Resultado<usize> {
    let motivo = motivo_limpo(motivo)?;
    let (_, reg) = guardado::registro(conn, &acao.raiz)?;
    let chaves: BTreeSet<Chave> = match chave {
        Some(k) => {
            if k == *propria {
                return Err(Erro::validacao(TEXTO_RETIRAR_A_SI_MESMO));
            }
            if !reg.conhecidas.contains(&k) {
                return Err(Erro::validacao(TEXTO_CHAVE_DESCONHECIDA));
            }
            // T006b: a identidade escolhida tem de ser de uma aprovação daquele computador.
            if !reg.aprovacoes.values().any(|a| a.chave() == k && a.dispositivo() == dispositivo.trim()) {
                return Err(Erro::validacao(TEXTO_CHAVE_DE_OUTRO_COMPUTADOR));
            }
            if !reg.autorizada(&k) {
                return Err(Erro::validacao(TEXTO_NADA_A_RETIRAR));
            }
            BTreeSet::from([k])
        }
        None => {
            let (mut autorizadas, _) = reg.chaves_do_dispositivo(dispositivo.trim());
            if autorizadas.remove(propria) && autorizadas.is_empty() {
                return Err(Erro::validacao(TEXTO_RETIRAR_A_SI_MESMO));
            }
            if autorizadas.is_empty() {
                return Err(Erro::validacao(TEXTO_NADA_A_RETIRAR));
            }
            autorizadas
        }
    };
    retirar_chaves(conn, acao, &chaves, &motivo, propria)
}

/// O que "retirar tudo o que a conta aprovou" fez.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetiradaDaConta {
    /// Quantas chaves saíram.
    pub chaves: usize,
    /// A chave deste computador estava na lista e ficou de fora (H6).
    pub ficou_a_propria: bool,
}

/// "Retirar tudo o que a conta `conta` aprovou" (H6, I12): as chaves autorizadas que este computador conhece como
/// aprovadas por ela, menos a dele. Com a lista vazia, nada é gravado.
pub fn retirar_aprovados_por(
    conn: &Connection,
    acao: &AcaoDeGerente,
    conta: &Resumo,
    motivo: &str,
    propria: &Chave,
) -> Resultado<RetiradaDaConta> {
    let motivo = motivo_limpo(motivo)?;
    let (_, reg) = guardado::registro(conn, &acao.raiz)?;
    let mut chaves: BTreeSet<Chave> = reg.aprovadas_por(conta).into_iter().filter(|k| reg.autorizada(k)).collect();
    let ficou_a_propria = chaves.remove(propria);
    if chaves.is_empty() {
        return Ok(RetiradaDaConta { chaves: 0, ficou_a_propria });
    }
    retirar_chaves(conn, acao, &chaves, &motivo, propria)?;
    Ok(RetiradaDaConta { chaves: chaves.len(), ficou_a_propria })
}

/// Os outros computadores autorizados (sem este).
pub fn outros_autorizados(reg: &RegistroPlano, propria: &Chave) -> BTreeSet<Chave> {
    reg.autorizadas().into_iter().filter(|k| k != propria).collect()
}

/// "Aprovar este mesmo computador" (G1, H1, I3): a aprovação (a) da chave deste computador (`chave`, `chave_troca`,
/// `dispositivo`, `nome`), só quando não sobra outro computador autorizado na loja.
pub fn aprovar_este_mesmo(conn: &Connection, acao: &AcaoDeGerente, computador: &Computador) -> Resultado<()> {
    let (_, reg) = guardado::registro(conn, &acao.raiz)?;
    if reg.autorizada(&computador.chave) {
        return Err(Erro::validacao(TEXTO_JA_AUTORIZADO));
    }
    // N-6 da revisão 21: a chave que esta loja já retirou não volta (a retirada vale para sempre para ela).
    if reg.conhecidas.contains(&computador.chave) {
        return Err(Erro::validacao(super::ingresso::TEXTO_CHAVE_RETIRADA));
    }
    if !outros_autorizados(&reg, &computador.chave).is_empty() {
        return Err(Erro::validacao(TEXTO_HA_OUTRO_AUTORIZADO));
    }
    // M-1 da revisão 18: o teto de 32 computadores da conta que age (as aprovações contam na vida, §3.4), como no
    // convite.
    let ja = reg.aprovadas_por(&acao.conta);
    if !ja.contains(&computador.chave) && ja.len() >= super::ingresso::TETO_POR_CONTA {
        return Err(Erro::validacao(TEXTO_TETO_APROVAR_ESTE));
    }
    // Revisão 24, B10: e as 2.048 da loja.
    if reg.loja_sem_lugar_para(Some(&computador.chave), &acao.conta) {
        return Err(Erro::validacao(super::registro_plano::TEXTO_LIMITE_DE_APROVACOES));
    }
    let a = Aprovacao::Loja(AprovacaoLoja::assinar(
        &acao.par_loja()?,
        &acao.par_conta()?,
        acao.conta,
        &acao.raiz.loja_id,
        computador,
        &crate::tempo::agora(),
    ));
    let (_, reg) = guardado::aplicar(conn, &acao.raiz, &[], &[], std::slice::from_ref(&a), &[])?;
    if !reg.autorizada(&computador.chave) {
        return Err(Erro::Interno("a aprovação deste computador não ficou valendo".into()));
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::super::acao::{self, Quem};
    use super::super::Identidade;
    use super::*;
    use crate::banco::Banco;

    const SENHA: &str = "1234";

    struct Montagem {
        b: Banco,
        ana: String,
        /// A chave deste computador (aprovada pela Ana).
        propria: Chave,
    }

    fn acao_da_ana(m: &Montagem) -> AcaoDeGerente {
        acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap()
    }

    fn aprovar(m: &Montagem, chave: &Chave, dispositivo: &str) {
        let ac = acao_da_ana(m);
        let a = Aprovacao::Loja(AprovacaoLoja::assinar(
            &ac.par_loja().unwrap(),
            &ac.par_conta().unwrap(),
            ac.conta,
            &ac.raiz.loja_id,
            &Computador { chave: *chave, chave_troca: *chave, dispositivo, nome: "Caixa" },
            &crate::tempo::agora(),
        ));
        assert!(guardado::guardar_aprovacao(&m.b.conn, &a).unwrap());
    }

    fn montar() -> Montagem {
        let b = Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", SENHA);
        let propria = Identidade::gerar().unwrap().publica();
        let m = Montagem { b, ana, propria };
        aprovar(&m, &m.propria, "disp-proprio");
        m
    }

    fn registro(m: &Montagem) -> RegistroPlano {
        let raiz = guardado::raiz(&m.b.conn).unwrap().unwrap();
        guardado::registro(&m.b.conn, &raiz).unwrap().1
    }

    fn linhas(m: &Montagem, t: &str) -> i64 {
        m.b.conn.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |l| l.get(0)).unwrap()
    }

    /// P5 (§6, D9, I2): retirar um computador assina a retirada das chaves autorizadas dele; ele passa a valer como
    /// retirado. A própria chave nunca: nem pelo computador, nem pela chave.
    #[test]
    fn tro07_motivo_que_nao_cabe_avisa_no_campo_e_permite_corrigir() {
        let m = montar();
        aprovar(&m, &[7; 32], "disp-k");
        let ac = acao_da_ana(&m);
        let retirar = |motivo: &str| retirar_computador(&m.b.conn, &ac, "disp-k", None, motivo, &m.propria);
        for motivo in ["a".repeat(200), "á".repeat(100), "\"".repeat(120)] {
            let e = retirar(&motivo).unwrap_err();
            assert_eq!(e.nome_do_campo(), Some("motivo"), "{e}");
            assert!(registro(&m).autorizada(&[7; 32]));
        }
        assert_eq!(retirar("Caixa fora de uso.").unwrap(), 1);
        assert!(!registro(&m).autorizada(&[7; 32]));
    }

    #[test]
    fn retirar_um_computador_e_nunca_a_si_mesmo() {
        let m = montar();
        aprovar(&m, &[7; 32], "disp-k");
        let ac = acao_da_ana(&m);
        assert_eq!(retirar_computador(&m.b.conn, &ac, "disp-k", None, "perdido", &m.propria).unwrap(), 1);
        let reg = registro(&m);
        assert!(!reg.autorizada(&[7; 32]));
        assert!(reg.dispositivo_retirado("disp-k"), "I2: chave retirada e nenhuma autorizada");
        assert!(!reg.dispositivo_retirado("disp-proprio"));
        let e = retirar_computador(&m.b.conn, &ac, "disp-proprio", None, "x", &m.propria).unwrap_err();
        assert_eq!(e.to_string(), TEXTO_RETIRAR_A_SI_MESMO);
        let e = retirar_computador(&m.b.conn, &ac, "disp-proprio", Some(m.propria), "x", &m.propria).unwrap_err();
        assert_eq!(e.to_string(), TEXTO_RETIRAR_A_SI_MESMO);
        let e = retirar_computador(&m.b.conn, &ac, "disp-k", None, "de novo", &m.propria).unwrap_err();
        assert_eq!(e.to_string(), TEXTO_NADA_A_RETIRAR);
        let e = retirar_computador(&m.b.conn, &ac, "disp-k", None, "  ", &m.propria).unwrap_err();
        assert_eq!(e.nome_do_campo(), Some("motivo"), "o motivo é obrigatório");
    }

    /// T006b (do `c2r3_5_retirar_identidade_de_outro_caixa_e_recusado`): retirar uma identidade escolhida confere que ela
    /// é de uma aprovação daquele computador (proteção contra o engano da tela); nada muda.
    #[test]
    fn retirar_a_identidade_de_outro_computador_e_recusado() {
        let m = montar();
        aprovar(&m, &[7; 32], "disp-k");
        aprovar(&m, &[8; 32], "disp-l");
        let ac = acao_da_ana(&m);
        let e = retirar_computador(&m.b.conn, &ac, "disp-k", Some([8; 32]), "engano", &m.propria).unwrap_err();
        assert_eq!(e.to_string(), TEXTO_CHAVE_DE_OUTRO_COMPUTADOR);
        let reg = registro(&m);
        assert!(reg.autorizada(&[7; 32]) && reg.autorizada(&[8; 32]), "nada mudou");
        retirar_computador(&m.b.conn, &ac, "disp-l", Some([8; 32]), "certo", &m.propria).unwrap();
        assert!(!registro(&m).autorizada(&[8; 32]));
    }

    /// P5 (H6, I12): "retirar tudo o que a conta aprovou" tira a própria chave da lista e avisa; com a lista vazia, nada
    /// é gravado. Mais de 32 chaves viram mais de uma retirada.
    #[test]
    fn retirar_o_que_a_conta_aprovou_sem_a_propria() {
        let m = montar();
        for i in 0..40u8 {
            aprovar(&m, &[i + 10; 32], &format!("disp-{i}"));
        }
        let ac = acao_da_ana(&m);
        let r = retirar_aprovados_por(&m.b.conn, &ac, &ac.conta, "loja fechou", &m.propria).unwrap();
        assert_eq!(r, RetiradaDaConta { chaves: 40, ficou_a_propria: true });
        assert_eq!(linhas(&m, "caixa_retirada"), 2, "32 e 8");
        let reg = registro(&m);
        assert!(reg.autorizada(&m.propria), "este computador continua");
        assert_eq!(reg.autorizadas().len(), 1);
        let r = retirar_aprovados_por(&m.b.conn, &ac, &ac.conta, "de novo", &m.propria).unwrap();
        assert_eq!(r, RetiradaDaConta { chaves: 0, ficou_a_propria: true }, "I12: só avisa");
        assert_eq!(linhas(&m, "caixa_retirada"), 2, "e não grava");
    }

    /// P5 (o conjunto canônico guardado): de duas retiradas da mesma chave, fica a de menor resumo; a outra sai pela
    /// exceção. Uma retirada só de chaves que este computador não conhece não é guardada.
    #[test]
    fn a_retirada_que_deixa_de_ser_escolhida_sai() {
        let m = montar();
        aprovar(&m, &[7; 32], "disp-k");
        let ac = acao_da_ana(&m);
        let raiz = ac.raiz.clone();
        let assinar = |chaves: &[Chave], motivo: &str| {
            RetiradaLoja::assinar(
                &ac.par_loja().unwrap(),
                &ac.par_conta().unwrap(),
                ac.conta,
                &raiz.loja_id,
                chaves,
                motivo,
                &crate::tempo::agora(),
                &m.propria,
            )
            .unwrap()
        };
        let mut duas = [assinar(&[[7; 32]], "um"), assinar(&[[7; 32]], "dois")];
        duas.sort_by_key(RetiradaLoja::resumo);
        let [menor, maior] = duas;
        guardado::aplicar(&m.b.conn, &raiz, &[], &[], &[], std::slice::from_ref(&maior)).unwrap();
        assert_eq!(guardado::retiradas(&m.b.conn).unwrap(), vec![maior.clone()]);
        guardado::aplicar(&m.b.conn, &raiz, &[], &[], &[], std::slice::from_ref(&menor)).unwrap();
        assert_eq!(guardado::retiradas(&m.b.conn).unwrap(), vec![menor], "fica só a de menor resumo");
        assert_eq!(linhas(&m, "caixa_retirada_chave"), 1);
        let desconhecida = assinar(&[[99; 32]], "outra");
        guardado::aplicar(&m.b.conn, &raiz, &[], &[], &[], &[desconhecida]).unwrap();
        assert_eq!(linhas(&m, "caixa_retirada"), 1, "a de chave desconhecida não fica");
    }

    /// P5 (o conjunto canônico guardado): a retirada que deixou de ser a escolhida da chave conhecida, mas lista também
    /// uma chave que este computador ainda não conhece, fica guardada: quando a aprovação dessa chave chegar, ela já
    /// chega retirada.
    #[test]
    fn a_retirada_com_chave_desconhecida_fica() {
        let m = montar();
        aprovar(&m, &[7; 32], "disp-k");
        let ac = acao_da_ana(&m);
        let raiz = ac.raiz.clone();
        let assinar = |chaves: &[Chave], motivo: &str| {
            RetiradaLoja::assinar(
                &ac.par_loja().unwrap(),
                &ac.par_conta().unwrap(),
                ac.conta,
                &raiz.loja_id,
                chaves,
                motivo,
                &crate::tempo::agora(),
                &m.propria,
            )
            .unwrap()
        };
        // Duas retiradas da chave conhecida K, uma delas também com a U (desconhecida aqui): sorteia até a com a U
        // ser a de resumo maior (ela deixa de ser a escolhida da K).
        let (com_u, so_k) = loop {
            let com_u = assinar(&[[7; 32], [8; 32]], &format!("com u {}", crate::tempo::novo_id()));
            let so_k = assinar(&[[7; 32]], "só k");
            if com_u.resumo() > so_k.resumo() {
                break (com_u, so_k);
            }
        };
        guardado::aplicar(&m.b.conn, &raiz, &[], &[], &[], std::slice::from_ref(&com_u)).unwrap();
        guardado::aplicar(&m.b.conn, &raiz, &[], &[], &[], std::slice::from_ref(&so_k)).unwrap();
        assert_eq!(linhas(&m, "caixa_retirada"), 2, "a com a chave desconhecida fica");
        aprovar(&m, &[8; 32], "disp-u");
        assert!(!registro(&m).autorizada(&[8; 32]), "a U chega retirada");
    }

    /// M-1 da revisão 18: "aprovar este mesmo computador" respeita o teto de 32 computadores da conta que age (as
    /// aprovações contam na vida, mesmo as retiradas). Com 32, é recusado como no convite.
    #[test]
    fn aprovar_este_mesmo_respeita_o_teto_de_32() {
        let m = montar();
        // A Ana já aprovou a chave própria (o fantasma, depois da identidade nova) e mais 31, que ela retira.
        for i in 0..31u8 {
            aprovar(&m, &[i + 100; 32], &format!("disp-t{i}"));
        }
        let ac = acao_da_ana(&m);
        let nova = Identidade::gerar().unwrap();
        retirar_aprovados_por(&m.b.conn, &ac, &ac.conta, "loja nova", &nova.publica()).unwrap();
        assert!(registro(&m).autorizadas().is_empty(), "ninguém autorizado: todos retirados");
        let computador = Computador {
            chave: nova.publica(),
            chave_troca: nova.publica_troca(),
            dispositivo: "disp-proprio",
            nome: "Caixa 1",
        };
        let e = aprovar_este_mesmo(&m.b.conn, &ac, &computador).unwrap_err();
        // T009, P4 (N-7 da revisão 21): o texto não manda pedir um convite (aqui não há quem gere).
        assert_eq!(e.to_string(), TEXTO_TETO_APROVAR_ESTE, "a 33ª aprovação da conta é recusada");
        assert!(!e.to_string().contains("convite"));
        assert!(!registro(&m).autorizada(&nova.publica()));
    }

    /// N-6 da revisão 21: "aprovar este mesmo computador" com uma chave que esta loja já retirou é recusado cedo, com o
    /// texto (e não com um erro interno).
    #[test]
    fn aprovar_este_mesmo_com_a_chave_retirada() {
        let m = montar();
        let ac = acao_da_ana(&m);
        let outra = Identidade::gerar().unwrap();
        retirar_computador(&m.b.conn, &ac, "disp-proprio", Some(m.propria), "x", &outra.publica()).unwrap();
        let computador =
            Computador { chave: m.propria, chave_troca: m.propria, dispositivo: "disp-proprio", nome: "Caixa 1" };
        let e = aprovar_este_mesmo(&m.b.conn, &ac, &computador).unwrap_err();
        assert_eq!(e.to_string(), super::super::ingresso::TEXTO_CHAVE_RETIRADA);
    }

    /// P6 (G1, H1, I3): "aprovar este mesmo computador" só quando, retirados os fantasmas, não sobra outro autorizado.
    #[test]
    fn aprovar_este_mesmo_so_sem_outro_autorizado() {
        let m = montar();
        // O computador restaurado: a identidade antiga (a `propria` da montagem) virou fantasma; esta é a nova.
        let nova = Identidade::gerar().unwrap();
        let computador = Computador {
            chave: nova.publica(),
            chave_troca: nova.publica_troca(),
            dispositivo: "disp-proprio",
            nome: "Caixa 1",
        };
        let ac = acao_da_ana(&m);
        let e = aprovar_este_mesmo(&m.b.conn, &ac, &computador).unwrap_err();
        assert_eq!(e.to_string(), TEXTO_HA_OUTRO_AUTORIZADO, "o fantasma ainda está autorizado");
        retirar_computador(&m.b.conn, &ac, "disp-proprio", Some(m.propria), "identidade perdida", &nova.publica())
            .unwrap();
        aprovar_este_mesmo(&m.b.conn, &ac, &computador).unwrap();
        assert!(registro(&m).autorizada(&nova.publica()));
        let e = aprovar_este_mesmo(&m.b.conn, &ac, &computador).unwrap_err();
        assert_eq!(e.to_string(), TEXTO_JA_AUTORIZADO);
    }

    /// 010 (T015, parecer 48, B-5; revisão 34, B-30): os ramos do aviso de "retirar tudo o que a conta aprovou".
    #[test]
    fn t015_o_aviso_da_retirada_da_conta() {
        assert_eq!(texto_da_retirada_da_conta(0, false), TEXTO_NADA_DA_CONTA);
        assert_eq!(texto_da_retirada_da_conta(1, false), "1 computador saiu da loja.");
        assert_eq!(texto_da_retirada_da_conta(3, false), "3 computadores saíram da loja.");
        assert_eq!(
            texto_da_retirada_da_conta(1, true),
            "1 computador saiu da loja. Este computador continua na loja: ele não retira a si mesmo. Para retirá-lo, \
             use outro computador da loja."
        );
    }
}
