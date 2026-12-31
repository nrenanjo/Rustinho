//! 0.9.19 Beta, fase B (010, T005 P6; desenho da fase B v6 §7, F1, F3, F4, G4, G5): o cabeçalho das cópias de
//! segurança **tipo 4**, legível sem a senha.
//!
//! - **O que leva:** a versão, a estrutura do banco (`user_version`), a linha-raiz assinada e, para cada conta de
//!   gerente ativo (no máximo 80, em ordem do id), o id, a `chave_nova` e os cadeados vigentes (o da senha e, quando
//!   houver, o do código), cada um com a finalidade (F1, F3). Sem a `chave_nova`, o dado associado do cadeado não se
//!   monta, e a cópia não abriria num computador vazio.
//! - **Os limites** (G5): no máximo 256 KiB (B5 da revisão intermediária) e 80 contas, conferidos **antes** de alocar;
//!   os ids em ordem e sem repetição.
//! - **O corpo** é cifrado para a `publica_copias` da linha-raiz, como no tipo 3, mas a chave do arquivo leva também o
//!   resumo do cabeçalho ([`chave_do_arquivo`]): um cabeçalho mexido (um cadeado tirado, a linha-raiz trocada) faz a
//!   cópia não abrir, em vez de passar.
//! - **Abrir** ([`abrir_segredo`]): a senha (ou o código, só quando o texto tem a forma do código; G4) abre um cadeado
//!   de uma conta do cabeçalho, ou de uma conta deste computador (quem trocou a senha depois da cópia restaura com a
//!   de agora; G4). O pacote dá o segredo das cópias, e a pública dele tem de ser a da linha-raiz.

use std::io::Read;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::erro::{Erro, Resultado};
use crate::troca::protocolo4::formato::{hex_fixo, Resumo};
use crate::troca::protocolo4::loja::{self as p4, Cadeados, Finalidade, LinhaRaiz};
use crate::troca::protocolo4::{guardado, Chave};

/// A versão do cabeçalho.
pub const VERSAO: u32 = 1;
/// O tamanho máximo do cabeçalho (G5). B5 da revisão intermediária: 80 contas com os dois cadeados dão perto de 64 KB
/// em hexadecimal; 256 KiB dá folga para a fase C sem deixar o cabeçalho crescer sem limite.
pub const CABECALHO_MAXIMO: usize = 256 * 1024;
/// O cabeçalho declara um tamanho acima do máximo (recusado antes de alocar; G5).
pub const TEXTO_CABECALHO_GRANDE: &str =
    "A cópia de segurança está estragada (o cabeçalho diz um tamanho grande demais).";
/// O máximo de contas no cabeçalho (o teto de contas da loja).
pub const CONTAS_MAXIMAS: usize = 80;

/// Uma conta no cabeçalho: o id, a pública própria e os cadeados vigentes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContaNoCabecalho {
    #[serde(with = "hex_fixo")]
    pub id: Resumo,
    #[serde(with = "hex_fixo")]
    pub chave_nova: Chave,
    pub cadeados: Cadeados,
}

/// O cabeçalho de uma cópia tipo 4.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cabecalho {
    pub versao: u32,
    pub estrutura: i64,
    pub raiz: LinhaRaiz,
    pub contas: Vec<ContaNoCabecalho>,
}

impl Cabecalho {
    /// O cabeçalho confere: a versão, a linha-raiz, o número de contas e a ordem dos ids.
    pub fn confere(&self) -> bool {
        self.versao == VERSAO
            && self.raiz.valida()
            && self.contas.len() <= CONTAS_MAXIMAS
            && self.contas.windows(2).all(|w| w[0].id < w[1].id)
    }

    /// Os bytes do cabeçalho (o JSON), conferidos.
    pub fn bytes(&self) -> Resultado<Vec<u8>> {
        if !self.confere() {
            return Err(Erro::Interno("o cabeçalho da cópia não confere".into()));
        }
        let b = serde_json::to_vec(self).map_err(|e| Erro::Interno(format!("cabeçalho da cópia: {e}")))?;
        if b.len() > CABECALHO_MAXIMO {
            return Err(Erro::validacao("A lista de gerentes ficou grande demais para a cópia de segurança."));
        }
        Ok(b)
    }
}

/// As contas dos gerentes ativos deste banco, com os cadeados vigentes, em ordem do id (no máximo 80). 017 (S14): a conta
/// que saiu não entra, mesmo que a pessoa tenha voltado a ser gerente com outra.
pub fn contas_dos_gerentes(conn: &Connection, raiz: &LinhaRaiz) -> Resultado<Vec<ContaNoCabecalho>> {
    let estado = guardado::contas(conn, raiz)?;
    let mut st = conn.prepare("SELECT id FROM usuario WHERE gerente = 1 AND ativo = 1")?;
    let gerentes: std::collections::BTreeSet<String> = st.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
    Ok(estado
        .contas
        .values()
        .filter(|c| gerentes.contains(&c.usuario_id) && estado.senha_vigente(&c.id))
        .filter_map(|c| {
            c.cadeados.as_ref().map(|(_, _, cad)| ContaNoCabecalho {
                id: c.id,
                chave_nova: c.chave,
                cadeados: cad.clone(),
            })
        })
        .take(CONTAS_MAXIMAS)
        .collect())
}

/// O cabeçalho deste banco (`None` = uma loja sem a chave da Beta).
pub fn montar(conn: &Connection) -> Resultado<Option<Cabecalho>> {
    let Some(raiz) = guardado::raiz(conn)? else { return Ok(None) };
    let estrutura: i64 = conn.query_row("PRAGMA user_version", [], |l| l.get(0))?;
    let contas = contas_dos_gerentes(conn, &raiz)?;
    Ok(Some(Cabecalho { versao: VERSAO, estrutura, raiz, contas }))
}

/// Lê o cabeçalho de um arquivo já posicionado depois do byte do tipo: o tamanho (`u32`, até o teto, conferido antes
/// de alocar) e o JSON. Devolve o cabeçalho e os bytes dele (para a chave do arquivo).
pub fn ler(r: &mut impl Read) -> Resultado<(Cabecalho, Vec<u8>)> {
    let estragada = || Erro::validacao("A cópia de segurança está estragada (o cabeçalho não confere).");
    let mut tamanho = [0u8; 4];
    r.read_exact(&mut tamanho).map_err(|_| estragada())?;
    let tamanho = u32::from_be_bytes(tamanho) as usize;
    if tamanho == 0 {
        return Err(estragada());
    }
    if tamanho > CABECALHO_MAXIMO {
        return Err(Erro::validacao(TEXTO_CABECALHO_GRANDE));
    }
    let mut bytes = vec![0u8; tamanho];
    r.read_exact(&mut bytes).map_err(|_| estragada())?;
    let c: Cabecalho = serde_json::from_slice(&bytes).map_err(|_| estragada())?;
    if !c.confere() {
        return Err(estragada());
    }
    Ok((c, bytes))
}

/// A chave do arquivo tipo 4: SHA-256 de `rustinho-backup-4 || X25519(segredo, outra) || efêmera || pública ||
/// SHA-256(cabeçalho)`.
pub fn chave_do_arquivo(
    segredo_ou_efemero: &[u8; 32],
    outra_publica: &[u8; 32],
    efemera: &[u8; 32],
    publica: &[u8; 32],
    cabecalho: &[u8],
) -> [u8; 32] {
    let comum = x25519_dalek::StaticSecret::from(*segredo_ou_efemero)
        .diffie_hellman(&x25519_dalek::PublicKey::from(*outra_publica));
    let mut h = Sha256::new();
    h.update(b"rustinho-backup-4");
    h.update(comum.as_bytes());
    h.update(efemera);
    h.update(publica);
    h.update(Sha256::digest(cabecalho));
    h.finalize().into()
}

/// O segredo das cópias, aberto com `texto` (a senha, ou o código quando o texto tem a forma do código; G4) por uma
/// conta do cabeçalho ou deste computador (`daqui`, as contas vigentes da mesma loja; G4). A pública do segredo
/// confere com a da linha-raiz (o `abrir` dos cadeados já confere as três chaves do pacote).
pub fn abrir_segredo(c: &Cabecalho, texto: &str, daqui: &[ContaNoCabecalho]) -> Option<[u8; 32]> {
    if texto.is_empty() {
        return None;
    }
    let finalidades: &[Finalidade] =
        if p4::parece_codigo(texto) { &[Finalidade::Senha, Finalidade::Codigo] } else { &[Finalidade::Senha] };
    for conta in c.contas.iter().chain(daqui) {
        for f in finalidades {
            let Some(cadeado) = conta.cadeados.de(*f) else { continue };
            if let Ok(pacote) = p4::abrir(cadeado, texto, *f, &c.raiz, &conta.chave_nova) {
                let s = pacote.segredo_copias();
                if x25519_dalek::PublicKey::from(&s).to_bytes() == c.raiz.publica_copias {
                    return Some(s.to_bytes());
                }
            }
        }
    }
    None
}

/// O cabeçalho de um arquivo de cópia tipo 4, lido sem a senha (`None` = não é tipo 4, ou o cabeçalho não confere).
pub fn do_arquivo(arquivo: &std::path::Path) -> Option<Cabecalho> {
    let mut f = std::fs::File::open(arquivo).ok()?;
    let mut cabeca = [0u8; 9];
    f.read_exact(&mut cabeca).ok()?;
    if &cabeca[..8] != super::MAGICA || cabeca[8] != 4 {
        return None;
    }
    ler(&mut f).ok().map(|(c, _)| c)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::troca::protocolo4::loja::{Cadeado, Pacote, TAMANHO_CADEADO};

    fn cabecalho_com(n: usize) -> Cabecalho {
        let p = Pacote::novo().unwrap();
        let raiz = LinhaRaiz::assinar(
            &p.par_loja().unwrap(),
            "0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b",
            [5; 32],
            p.publica_copias(),
            "2026-11-28T12:00:00-03:00",
        );
        let mut cad = [7u8; TAMANHO_CADEADO];
        cad[0] = 1;
        let contas = (0..n)
            .map(|i| {
                let mut id = [0u8; 32];
                id[..8].copy_from_slice(&(i as u64).to_be_bytes());
                ContaNoCabecalho {
                    id,
                    chave_nova: [i as u8; 32],
                    cadeados: Cadeados::novo(vec![
                        (Finalidade::Senha, Cadeado(cad)),
                        (Finalidade::Codigo, Cadeado(cad)),
                    ])
                    .unwrap(),
                }
            })
            .collect();
        Cabecalho { versao: VERSAO, estrutura: 35, raiz, contas }
    }

    /// 017 (T003; desenho v2, S14): a conta de quem deixou de ser gerente não abre as cópias novas, nem quando a pessoa volta
    /// a ser gerente com uma conta nova.
    #[test]
    fn f017_a_conta_que_saiu_nao_abre_as_copias_novas() {
        use crate::troca::protocolo4::acao::{self, Quem};
        use crate::troca::protocolo4::contas::{CorpoEvento, DeixarDeSerGerente, Evento};
        let b = crate::banco::Banco::em_memoria().unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let bia = crate::usuarios::criar(&b.conn, &b.dispositivo, "Bia", "caixa-1", true).unwrap().id;
        let da_ana = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let antiga = acao::criar_conta(&b.conn, &da_ana, &bia, "gerente-2222").unwrap();
        let no_cabecalho = || -> std::collections::BTreeSet<_> {
            contas_dos_gerentes(&b.conn, &da_ana.raiz).unwrap().iter().map(|c| c.id).collect()
        };
        assert_eq!(no_cabecalho(), [da_ana.conta, antiga].into());
        let da_bia = acao::abrir(&b.conn, "gerente-2222", Quem::SoDoUsuario(&bia)).unwrap();
        let senha_operador = crate::usuarios::argon2_hash_para_teste("balcao-1");
        let saida = Evento::assinar(
            &da_bia.par_conta().unwrap(),
            antiga,
            guardado::contas(&b.conn, &da_ana.raiz).unwrap().ponta(&antiga).unwrap(),
            CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente { outras: vec![], vistas: vec![], senha_operador }),
            &crate::tempo::agora(),
        );
        guardado::aplicar(&b.conn, &da_ana.raiz, &[], &[saida], &[], &[]).unwrap();
        assert_eq!(no_cabecalho(), [da_ana.conta].into(), "deixou de ser gerente");
        let nova = acao::criar_conta(&b.conn, &da_ana, &bia, "gerente-3333").unwrap();
        assert_eq!(no_cabecalho(), [da_ana.conta, nova].into(), "de novo gerente: só a conta nova abre");
    }

    /// B5 da revisão intermediária: o pior caso (80 contas, cada uma com o cadeado da senha e o do código) cabe no teto
    /// com folga; 81 contas, ou os ids fora de ordem, não conferem (B10).
    #[test]
    fn o_pior_caso_do_cabecalho_cabe() {
        let c = cabecalho_com(CONTAS_MAXIMAS);
        let b = c.bytes().unwrap();
        assert!(b.len() * 3 < CABECALHO_MAXIMO, "80 contas: {} bytes", b.len());
        assert!(!cabecalho_com(CONTAS_MAXIMAS + 1).confere(), "81 contas");
        let mut fora = cabecalho_com(3);
        fora.contas.swap(0, 2);
        assert!(!fora.confere(), "fora de ordem");
        let mut repetida = cabecalho_com(2);
        repetida.contas[1].id = repetida.contas[0].id;
        assert!(!repetida.confere(), "repetida");
        eprintln!("cabeçalho com 80 contas e os dois cadeados: {} bytes", b.len());
    }
}
