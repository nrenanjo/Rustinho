//! Usuários: cadastro, senhas e entrada.
//!
//! Há dois papéis: gerente e caixa. O gerente faz tudo; o caixa não faz o
//! que a loja deixou só para o gerente (veja `api::ACOES_DO_GERENTE`), a não
//! ser que um gerente digite a senha na hora. As senhas são guardadas só como
//! "hash" Argon2 (não dá para descobrir a senha olhando o banco).

use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::erro::{Erro, Resultado};
use crate::senhas::Problema;
use crate::{tempo, texto};

const SENHA_MINIMA: usize = 4;

/// 010 (T017; desenho A DA7, §7.2): o `senha_hash` de um gerente da Beta. Não é um texto PHC (nenhuma senha confere
/// com ele) e diz que a linha é de um gerente cuja senha está só no cadeado da conta. O resumo da senha de um gerente
/// nunca vai para a `usuario`, o log `alteracao` nem as cópias (doc 23 §4.3).
pub const MARCADOR_DE_GERENTE: &str = "!conta-de-gerente";

/// Argon2id com os parâmetros escritos aqui (os mesmos de sempre, o padrão
/// da biblioteca: 19 MiB de memória, 2 passadas, 1 linha). Escritos para
/// que uma atualização da biblioteca não mude a chave da rede nem a dos
/// backups. Num celular de entrada leva perto de 1 s; o resultado fica
/// guardado na memória enquanto o programa está aberto.
pub fn argon2() -> Argon2<'static> {
    Argon2::new(
        argon2::Algorithm::Argon2id,
        argon2::Version::V0x13,
        argon2::Params::new(19 * 1024, 2, 1, None).unwrap_or_default(),
    )
}

/// Um usuário, sem a senha.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usuario {
    pub id: String,
    pub nome: String,
    pub ativo: bool,
    pub criado_em: String,
    pub ultimo_acesso: Option<String>,
    /// Comissão padrão em % ("" = sem comissão).
    pub comissao: String,
    pub gerente: bool,
}

fn de_linha(l: &rusqlite::Row) -> rusqlite::Result<Usuario> {
    Ok(Usuario {
        id: l.get(0)?,
        nome: l.get(1)?,
        ativo: l.get(2)?,
        criado_em: l.get(3)?,
        ultimo_acesso: l.get(4)?,
        comissao: l.get::<_, Option<i64>>(5)?.map(crate::numeros::escrever_percentual).unwrap_or_default(),
        gerente: l.get(6)?,
    })
}

const COLUNAS: &str = "id, nome, ativo, criado_em, ultimo_acesso, comissao, gerente";

/// Lista os usuários em ordem alfabética.
pub fn listar(conn: &Connection, apenas_ativos: bool) -> Resultado<Vec<Usuario>> {
    let sql = format!(
        "SELECT {COLUNAS} FROM usuario {} ORDER BY nome COLLATE NOCASE",
        if apenas_ativos { "WHERE ativo = 1" } else { "" }
    );
    let mut consulta = conn.prepare(&sql)?;
    let linhas = consulta.query_map([], de_linha)?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Busca um usuário pelo id.
pub fn buscar(conn: &Connection, id: &str) -> Resultado<Usuario> {
    conn.query_row(&format!("SELECT {COLUNAS} FROM usuario WHERE id = ?1"), [id], de_linha)
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Usuário".into()))
}

/// Quantos usuários existem (0 = primeira vez que o Rustinho abre).
pub fn quantidade(conn: &Connection) -> Resultado<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM usuario", [], |l| l.get(0))?)
}

/// Cria um usuário.
pub fn criar(conn: &Connection, dispositivo: &str, nome: &str, senha: &str, ativo: bool) -> Resultado<Usuario> {
    let nome = validar_nome(conn, nome, None)?;
    validar_senha(senha)?;
    let id = tempo::novo_id();
    let agora = tempo::agora();
    conn.execute(
        "INSERT INTO usuario (id, nome, senha_hash, ativo, criado_em, atualizado_em, dispositivo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)",
        params![id, nome, gerar_hash(senha)?, ativo, agora, dispositivo],
    )?;
    buscar(conn, &id)
}

/// 010 (T017, DA7; desenho A §7.2): cria a linha de um gerente da Beta. A linha nasce com o [`MARCADOR_DE_GERENTE`] e
/// nunca com o resumo da senha (que só tranca o cadeado da conta): o INSERT é o único registro dela no log `alteracao`.
/// A marca de gerente vem depois, pelo [`definir_gerente`], depois da conta (B-8).
pub fn criar_gerente_da_beta(
    conn: &Connection,
    dispositivo: &str,
    nome: &str,
    senha: &str,
    ativo: bool,
) -> Resultado<Usuario> {
    let nome = validar_nome(conn, nome, None)?;
    validar_senha(senha)?;
    let id = tempo::novo_id();
    let agora = tempo::agora();
    conn.execute(
        "INSERT INTO usuario (id, nome, senha_hash, ativo, criado_em, atualizado_em, dispositivo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)",
        params![id, nome, MARCADOR_DE_GERENTE, ativo, agora, dispositivo],
    )?;
    buscar(conn, &id)
}

/// 010 (T017, DA7): na promoção de um operador numa loja da Beta, o resumo de operador dá lugar ao marcador, na mesma
/// transação da conta nova.
pub fn marcar_gerente(conn: &Connection, id: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE usuario SET senha_hash = ?2, atualizado_em = ?3 WHERE id = ?1",
        params![id, MARCADOR_DE_GERENTE, tempo::agora()],
    )?;
    Ok(())
}

/// 010 (T017, B-25): a senha confere com o resumo de operador da linha? Sem resumo (o marcador) ou com um resumo que não
/// se lê, não confere. Não olha a situação da linha nem conta tentativas: é só a conferência da promoção.
pub fn senha_igual_a_de_operador(conn: &Connection, id: &str, senha: &str) -> Resultado<bool> {
    if senha.chars().count() > crate::senhas::MAXIMO {
        return Ok(false);
    }
    let hash: String = conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [id], |l| l.get(0))?;
    Ok(PasswordHash::new(&hash).is_ok_and(|a| argon2().verify_password(senha.as_bytes(), &a).is_ok()))
}

/// Altera nome, situação (ativo) e, se informada, a senha.
pub fn alterar(conn: &Connection, id: &str, nome: &str, ativo: bool, nova_senha: Option<&str>) -> Resultado<Usuario> {
    let atual = buscar(conn, id)?;
    // 010 (T018; desenho A §8.1 e §8.2, M-17): a linha de um gerente da Beta (com conta, o marcador no `senha_hash`)
    // não é desativada nem tem a senha redefinida por aqui (a A não tem saída; a senha do gerente é a do cadeado).
    if tem_conta_de_gerente(conn, id)? {
        if atual.ativo && !ativo {
            return Err(Erro::campo("ativo", TEXTO_NAO_DESATIVA_GERENTE));
        }
        if nova_senha.is_some() {
            return Err(Erro::campo("senha", TEXTO_NAO_REDEFINE_GERENTE));
        }
    }
    let nome = validar_nome(conn, nome, Some(id))?;
    if atual.ativo && !ativo {
        let outros_ativos: i64 =
            conn.query_row("SELECT COUNT(*) FROM usuario WHERE ativo = 1 AND id <> ?1", [id], |l| l.get(0))?;
        if outros_ativos == 0 {
            return Err(Erro::campo("ativo", "Este é o único usuário ativo. Crie outro antes de desativar este."));
        }
        if atual.gerente && gerentes_ativos_alem(conn, id)? == 0 {
            return Err(Erro::campo(
                "ativo",
                "Este é o único gerente. Faça outro usuário gerente antes de desativar este.",
            ));
        }
    }
    let agora = tempo::agora();
    conn.execute(
        "UPDATE usuario SET nome = ?2, ativo = ?3, atualizado_em = ?4 WHERE id = ?1",
        params![id, nome, ativo, agora],
    )?;
    if let Some(senha) = nova_senha {
        validar_senha(senha)?;
        conn.execute("UPDATE usuario SET senha_hash = ?2 WHERE id = ?1", params![id, gerar_hash(senha)?])?;
    }
    buscar(conn, id)
}

/// Troca a comissão padrão do vendedor. Devolve (antes, depois) se mudou.
pub fn definir_comissao(conn: &Connection, id: &str, texto_pct: &str) -> Resultado<Option<(String, String)>> {
    let novo = crate::numeros::ler_percentual(texto_pct).map_err(|m| Erro::campo("comissao", m))?;
    if let Some(p) = novo {
        if !(0..=10000).contains(&p) {
            return Err(Erro::campo("comissao", "Use de 0 a 100%."));
        }
    }
    let antes: Option<i64> = conn.query_row("SELECT comissao FROM usuario WHERE id = ?1", [id], |l| l.get(0))?;
    if antes == novo {
        return Ok(None);
    }
    conn.execute(
        "UPDATE usuario SET comissao = ?2, atualizado_em = ?3 WHERE id = ?1",
        params![id, novo, tempo::agora()],
    )?;
    let t = |v: Option<i64>| {
        v.map(|p| format!("{}%", crate::numeros::escrever_percentual(p))).unwrap_or_else(|| "—".into())
    };
    Ok(Some((t(antes), t(novo))))
}

/// Confere a senha de um usuário. Devolve o usuário se estiver certa.
pub fn conferir_senha(conn: &Connection, id: &str, senha: &str) -> Resultado<Usuario> {
    if senha.chars().count() > crate::senhas::MAXIMO {
        return Err(Erro::campo("senha", "Senha errada."));
    }
    let hash: Option<String> =
        conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [id], |l| l.get(0)).optional()?;
    let hash = hash.ok_or_else(|| Erro::NaoEncontrado("Usuário".into()))?;
    let usuario = buscar(conn, id)?;
    if !usuario.ativo {
        return Err(Erro::campo("senha", "Este usuário está desativado."));
    }
    let analisado = PasswordHash::new(&hash).map_err(|e| Erro::Interno(format!("senha guardada inválida: {e}")))?;
    if argon2().verify_password(senha.as_bytes(), &analisado).is_err() {
        return Err(Erro::campo("senha", "Senha errada."));
    }
    Ok(usuario)
}

/// Anota a hora do último acesso.
pub fn registrar_acesso(conn: &Connection, id: &str) -> Resultado<()> {
    conn.execute("UPDATE usuario SET ultimo_acesso = ?2 WHERE id = ?1", params![id, tempo::agora()])?;
    Ok(())
}

/// Quantos gerentes ativos existem além deste usuário.
fn gerentes_ativos_alem(conn: &Connection, id: &str) -> Resultado<i64> {
    Ok(conn
        .query_row("SELECT COUNT(*) FROM usuario WHERE ativo = 1 AND gerente = 1 AND id <> ?1", [id], |l| l.get(0))?)
}

/// Faz (ou deixa de fazer) o usuário gerente. Sempre sobra pelo menos um.
/// Devolve true se mudou.
pub fn definir_gerente(conn: &Connection, id: &str, gerente: bool) -> Resultado<bool> {
    let atual = buscar(conn, id)?;
    if atual.gerente == gerente {
        return Ok(false);
    }
    // 010 (T018; desenho A §8.2): numa linha com conta de gerente, `gerente = 0` é erro do núcleo (a A não tem saída).
    if !gerente && tem_conta_de_gerente(conn, id)? {
        return Err(Erro::campo("gerente", TEXTO_NAO_REBAIXA_GERENTE));
    }
    if !gerente && gerentes_ativos_alem(conn, id)? == 0 {
        return Err(Erro::campo("gerente", "A loja precisa de pelo menos um gerente."));
    }
    conn.execute(
        "UPDATE usuario SET gerente = ?2, atualizado_em = ?3 WHERE id = ?1",
        params![id, gerente, tempo::agora()],
    )?;
    Ok(true)
}

/// 010 (T018; B-8): os textos das recusas do núcleo na linha de um gerente da Beta (a tela mostra os da API, que
/// distinguem a própria conta da de outro gerente; estes ficam para quem chamar o núcleo direto).
pub const TEXTO_NAO_REBAIXA_GERENTE: &str = "Um gerente não deixa de ser gerente por este cadastro.";
pub const TEXTO_NAO_DESATIVA_GERENTE: &str = "Um gerente não é desativado por este cadastro.";
/// Parecer 113, M-1 (T023): sem a promessa do código de recuperação, que nesta Beta só restaura a cópia de segurança.
pub const TEXTO_NAO_REDEFINE_GERENTE: &str = "A senha de um gerente só ele mesmo troca, em 'Minha senha'.";

/// 010 (T018; desenho A §8.2): a linha tem conta de gerente da Beta? Pelo marcador no `senha_hash`, que o passo único
/// mantém igual ao estado das contas (o `usuarios` não depende do `protocolo4`).
pub fn tem_conta_de_gerente(conn: &Connection, id: &str) -> Resultado<bool> {
    Ok(conn
        .query_row("SELECT senha_hash = ?2 FROM usuario WHERE id = ?1", params![id, MARCADOR_DE_GERENTE], |l| l.get(0))
        .optional()?
        .unwrap_or(false))
}

/// Senha de algum gerente ativo pelo `senha_hash`, com o resumo que conferiu. 010 (T017, B-16): o
/// `conferir_gerente` de antes saiu (o login, o aperto, a troca de senha, a compra, o fiscal e as cópias abrem o
/// cadeado); este fica só para o `VerificacaoDoAperto::Legado`, das lojas de teste sem a linha-raiz.
pub(crate) fn conferir_gerente_com_hash(conn: &Connection, senha: &str) -> Resultado<Option<(String, String)>> {
    if senha.chars().count() > crate::senhas::MAXIMO {
        return Ok(None);
    }
    let mut c = conn.prepare("SELECT id, senha_hash FROM usuario WHERE ativo = 1 AND gerente = 1")?;
    let gerentes: Vec<(String, String)> = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    for (id, hash) in gerentes {
        if let Ok(analisado) = PasswordHash::new(&hash) {
            if argon2().verify_password(senha.as_bytes(), &analisado).is_ok() {
                return Ok(Some((id, hash)));
            }
        }
    }
    Ok(None)
}

/// Depois de juntar os dados dos caixas, dois usuários podem ter ficado com o
/// mesmo nome (criados ao mesmo tempo em caixas diferentes). O mais novo
/// ganha um número no fim: "Maria (2)". Todos os caixas escolhem o mesmo
/// usuário e o mesmo nome, então o resultado é igual em todos.
pub fn resolver_nomes_repetidos(conn: &Connection) -> Resultado<usize> {
    let mut c = conn.prepare("SELECT id, nome FROM usuario ORDER BY criado_em, id")?;
    let todos: Vec<(String, String)> = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut usados: Vec<String> = Vec::new();
    let mut mudados = 0;
    for (id, nome) in todos {
        let mut final_ = nome.clone();
        let mut n = 2;
        while usados.contains(&texto::normalizar(&final_)) {
            let base: String = nome.chars().take(34).collect();
            final_ = format!("{} ({n})", base.trim_end());
            n += 1;
        }
        usados.push(texto::normalizar(&final_));
        if final_ != nome {
            conn.execute(
                "UPDATE usuario SET nome = ?2, atualizado_em = ?3 WHERE id = ?1",
                params![id, final_, tempo::agora()],
            )?;
            mudados += 1;
        }
    }
    Ok(mudados)
}

fn segundos_agora() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Quantas senhas erradas seguidas e há quantos segundos foi a última.
pub fn falhas(conn: &Connection, id: &str) -> Resultado<Option<(u32, i64)>> {
    let r: Option<(i64, i64)> = conn
        .query_row("SELECT quantidade, ultima FROM entrada_falha WHERE usuario_id = ?1", [id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .optional()?;
    Ok(r.map(|(q, u)| (q.clamp(0, u32::MAX as i64) as u32, (segundos_agora() - u).max(0))))
}

/// Anota mais uma senha errada. Depois de `espera` segundos, recomeça do 1.
pub fn anotar_falha(conn: &Connection, id: &str, espera: i64) -> Resultado<()> {
    let agora = segundos_agora();
    conn.execute(
        "INSERT INTO entrada_falha (usuario_id, quantidade, ultima) VALUES (?1, 1, ?2)
         ON CONFLICT(usuario_id) DO UPDATE SET
             quantidade = CASE WHEN ?2 - ultima >= ?3 OR ?2 < ultima THEN 1 ELSE quantidade + 1 END,
             ultima = ?2",
        params![id, agora, espera],
    )?;
    Ok(())
}

pub fn limpar_falhas(conn: &Connection, id: &str) -> Resultado<()> {
    conn.execute("DELETE FROM entrada_falha WHERE usuario_id = ?1", [id])?;
    Ok(())
}

fn validar_nome(conn: &Connection, nome: &str, id_atual: Option<&str>) -> Resultado<String> {
    let nome = texto::limpar(nome);
    if texto::tamanho(&nome) < 2 {
        return Err(Erro::campo("nome", "Digite o nome (pelo menos 2 letras)."));
    }
    if texto::tamanho(&nome) > 40 {
        return Err(Erro::campo("nome", "Use no máximo 40 letras no nome."));
    }
    let normalizado = texto::normalizar(&nome);
    for outro in listar(conn, false)? {
        if Some(outro.id.as_str()) != id_atual && texto::normalizar(&outro.nome) == normalizado {
            return Err(Erro::campo("nome", "Já existe um usuário com esse nome."));
        }
    }
    Ok(nome)
}

fn validar_senha(senha: &str) -> Resultado<()> {
    if senha.chars().count() < SENHA_MINIMA {
        return Err(Erro::campo("senha", format!("A senha precisa ter pelo menos {SENHA_MINIMA} caracteres.")));
    }
    if senha.chars().count() > crate::senhas::MAXIMO_NOVA {
        return Err(Erro::campo("senha", "Senha comprida demais."));
    }
    Ok(())
}

/// A política da F-17 (`senhas.rs`), na borda: vale para quem digita uma senha
/// nova (primeira configuração, usuário novo, troca). O piso de 4 de
/// `validar_senha` continua só como último recurso do núcleo.
pub fn exigir_politica(conn: &Connection, senha: &str, usuario: &str, gerente: bool, campo: &str) -> Resultado<()> {
    let usuario = texto::limpar(usuario);
    let loja = crate::config::nome_loja(conn)?;
    let caixa = crate::config::nome_caixa(conn)?;
    let ctx = crate::senhas::Contexto { usuario: &usuario, loja: &loja, caixa: &caixa, gerente };
    match crate::senhas::avaliar(senha, &ctx) {
        None => Ok(()),
        Some(p) => Err(Erro::campo(campo, p.mensagem(gerente))),
    }
}

/// Resultado de avaliar a senha que a pessoa acabou de digitar ao entrar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Avaliacao {
    pub problema: Option<Problema>,
    /// A situação "fora da política" é nova (primeira vez, ou mudou o motivo).
    pub nova: bool,
}

/// Avalia a senha digitada no login e guarda só o resultado (nunca a senha),
/// numa tabela que não é sincronizada. Não muda a senha, o hash nem nada do
/// backup: é só um marcador para o aviso e para o painel do gerente.
///
/// 010 (T017, §7.2): `cadeados` é o conjunto de cadeados que abriu no login pelo cadeado (o resumo do evento, em hex);
/// ele é a "versão" da senha guardada, no lugar do `senha_hash` (que numa linha de gerente é o marcador).
pub fn avaliar_no_login(conn: &Connection, u: &Usuario, senha: &str, cadeados: Option<&str>) -> Resultado<Avaliacao> {
    let loja = crate::config::nome_loja(conn)?;
    let caixa = crate::config::nome_caixa(conn)?;
    let ctx = crate::senhas::Contexto { usuario: &u.nome, loja: &loja, caixa: &caixa, gerente: u.gerente };
    let problema = crate::senhas::avaliar(senha, &ctx);
    let hash: String = match cadeados {
        Some(c) => c.to_string(),
        None => conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [&u.id], |l| l.get(0))?,
    };
    // A avaliação de antes só conta se foi da mesma versão da senha que abriu agora.
    let esta = [hash.clone()];
    let antes = situacao_senha_com(conn, &u.id, cadeados.map(|_| &esta[..]))?;
    conn.execute(
        "INSERT INTO senha_situacao (usuario_id, hash, gerente, problema, avaliada_em)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(usuario_id) DO UPDATE SET hash = ?2, gerente = ?3, problema = ?4, avaliada_em = ?5",
        params![u.id, hash, u.gerente, problema.map(|p| p.codigo()), tempo::agora()],
    )?;
    let nova = problema.is_some() && antes != Some(problema);
    Ok(Avaliacao { problema, nova })
}

/// Situação conhecida da senha do usuário: `None` = não avaliada (ou a senha
/// ou o papel mudaram desde a última avaliação), `Some(None)` = dentro da
/// política, `Some(Some(p))` = fora da política pelo motivo `p`.
///
/// 010 (T017, §7.2 e B-4): `versoes` são as versões da senha que valem agora (numa linha com conta, os conjuntos de
/// cadeados que valem nas contas dela; uma troca de senha, aqui ou em outro computador, zera a avaliação); `None` = sem
/// conta, a de antes: o `senha_hash`. Quem tem o estado das contas chama `acao::situacao_senha` (o `usuarios` não
/// depende do `protocolo4`).
pub fn situacao_senha_com(
    conn: &Connection,
    id: &str,
    versoes: Option<&[String]>,
) -> Resultado<Option<Option<Problema>>> {
    let r: Option<(Option<String>, String, String)> = conn
        .query_row(
            "SELECT s.problema, s.hash, u.senha_hash FROM senha_situacao s JOIN usuario u ON u.id = s.usuario_id
              WHERE s.usuario_id = ?1 AND s.gerente = u.gerente",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?;
    let Some((problema, avaliada, senha_hash)) = r else { return Ok(None) };
    let vale = match versoes {
        Some(versoes) => versoes.contains(&avaliada),
        None => avaliada == senha_hash,
    };
    Ok(vale.then(|| problema.and_then(|c| Problema::do_codigo(&c))))
}

/// Para os testes de outros módulos (banco antigo com senha).
#[cfg(test)]
pub(crate) fn argon2_hash_para_teste(senha: &str) -> String {
    gerar_hash(senha).unwrap()
}

fn gerar_hash(senha: &str) -> Resultado<String> {
    argon2()
        .hash_password(senha.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| Erro::Interno(format!("não foi possível proteger a senha: {e}")))
}

// Os comandos das telas de usuários (`usuarios_listar`, `mecanicos`) estão em `servico/usuarios_telas.rs` (010, T017).

#[cfg(test)]
mod testes {
    use super::*;

    /// F-02: os parâmetros escritos dão a mesma chave de antes (a rede e os
    /// backups de versões anteriores continuam abrindo).
    #[test]
    fn argon2_igual_ao_de_antes() {
        let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
        argon2().hash_password_into(b"senha-da-loja", b"sal-de-16-bytes!", &mut a).unwrap();
        Argon2::default().hash_password_into(b"senha-da-loja", b"sal-de-16-bytes!", &mut b).unwrap();
        assert_eq!(a, b);
        let p = argon2().params().clone();
        assert_eq!((p.m_cost(), p.t_cost(), p.p_cost()), (19 * 1024, 2, 1));
    }
    use crate::banco::Banco;

    /// Parecer 115, B-3 (T023): numa loja sem conta de gerente da Beta, o último gerente não deixa de ser gerente nem
    /// é desativado; as duas frases são as que a tela mostra.
    #[test]
    fn t023_o_ultimo_gerente_sem_conta_fica() {
        let b = Banco::em_memoria().unwrap();
        let g = criar(&b.conn, &b.dispositivo, "Gerente", "1234", true).unwrap();
        let o = criar(&b.conn, &b.dispositivo, "Operador", "1234", true).unwrap();
        assert!(definir_gerente(&b.conn, &g.id, true).unwrap());
        assert!(!tem_conta_de_gerente(&b.conn, &g.id).unwrap());
        let e = definir_gerente(&b.conn, &g.id, false).unwrap_err();
        assert_eq!(e.nome_do_campo(), Some("gerente"));
        assert_eq!(e.to_string(), "A loja precisa de pelo menos um gerente.");
        let e = alterar(&b.conn, &g.id, "Gerente", false, None).unwrap_err();
        assert_eq!(e.nome_do_campo(), Some("ativo"));
        assert_eq!(e.to_string(), "Este é o único gerente. Faça outro usuário gerente antes de desativar este.");
        assert!(buscar(&b.conn, &g.id).unwrap().gerente && buscar(&b.conn, &g.id).unwrap().ativo);
        // Controle positivo: com outro gerente ativo, as duas trocas passam.
        assert!(definir_gerente(&b.conn, &o.id, true).unwrap());
        assert!(definir_gerente(&b.conn, &g.id, false).unwrap());
        assert!(!alterar(&b.conn, &g.id, "Gerente", false, None).unwrap().ativo);
    }

    #[test]
    fn criar_entrar_e_trocar_senha() {
        let b = Banco::em_memoria().unwrap();
        let u = criar(&b.conn, &b.dispositivo, "  Maria   Souza ", "1234", true).unwrap();
        assert_eq!(u.nome, "Maria Souza");
        assert!(conferir_senha(&b.conn, &u.id, "1234").is_ok());
        let errada = conferir_senha(&b.conn, &u.id, "9999").unwrap_err();
        assert_eq!(errada.nome_do_campo(), Some("senha"));

        alterar(&b.conn, &u.id, "Maria", true, Some("abcd")).unwrap();
        assert!(conferir_senha(&b.conn, &u.id, "1234").is_err());
        assert!(conferir_senha(&b.conn, &u.id, "abcd").is_ok());
    }

    #[test]
    fn nomes_unicos_sem_ligar_para_acento() {
        let b = Banco::em_memoria().unwrap();
        criar(&b.conn, &b.dispositivo, "José", "1234", true).unwrap();
        let e = criar(&b.conn, &b.dispositivo, "jose", "1234", true).unwrap_err();
        assert_eq!(e.nome_do_campo(), Some("nome"));
    }

    #[test]
    fn nao_desativa_o_ultimo_ativo() {
        let b = Banco::em_memoria().unwrap();
        let u = criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap();
        assert!(alterar(&b.conn, &u.id, "Maria", false, None).is_err());
        let outro = criar(&b.conn, &b.dispositivo, "Luigi", "1234", true).unwrap();
        assert!(alterar(&b.conn, &u.id, "Maria", false, None).is_ok());
        assert!(conferir_senha(&b.conn, &u.id, "1234").is_err());
        assert!(conferir_senha(&b.conn, &outro.id, "1234").is_ok());
    }

    #[test]
    fn primeiro_usuario_e_gerente_e_sempre_sobra_um() {
        let b = Banco::em_memoria().unwrap();
        let g = criar(&b.conn, &b.dispositivo, "Renan", "1234", true).unwrap();
        definir_gerente(&b.conn, &g.id, true).unwrap();
        let c = criar(&b.conn, &b.dispositivo, "Luigi", "5678", true).unwrap();
        assert!(!c.gerente);
        assert!(definir_gerente(&b.conn, &g.id, false).is_err());
        assert!(alterar(&b.conn, &g.id, "Renan", false, None).is_err());
        // T017: o `conferir_gerente` saiu; o `conferir_gerente_com_hash` (lojas de teste sem a linha-raiz) fica.
        assert_eq!(conferir_gerente_com_hash(&b.conn, "1234").unwrap().unwrap().0, g.id);
        assert!(conferir_gerente_com_hash(&b.conn, "5678").unwrap().is_none());
        definir_gerente(&b.conn, &c.id, true).unwrap();
        assert!(definir_gerente(&b.conn, &g.id, false).unwrap());
    }

    #[test]
    fn nomes_repetidos_depois_de_juntar() {
        let b = Banco::em_memoria().unwrap();
        let a = criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap();
        // Como se tivesse chegado de outro caixa, sem passar pela conferência.
        b.conn
            .execute(
                "INSERT INTO usuario (id, nome, senha_hash, ativo, criado_em, atualizado_em, dispositivo)
                 SELECT 'zzz', 'MARIA', senha_hash, 1, '2999-01-01', '2999-01-01', 'outro' FROM usuario WHERE id = ?1",
                [&a.id],
            )
            .unwrap();
        assert_eq!(resolver_nomes_repetidos(&b.conn).unwrap(), 1);
        assert_eq!(buscar(&b.conn, &a.id).unwrap().nome, "Maria");
        assert_eq!(buscar(&b.conn, "zzz").unwrap().nome, "MARIA (2)");
        assert_eq!(resolver_nomes_repetidos(&b.conn).unwrap(), 0);
    }

    #[test]
    fn senhas_erradas_ficam_guardadas() {
        let b = Banco::em_memoria().unwrap();
        let u = criar(&b.conn, &b.dispositivo, "Ana", "1234", true).unwrap();
        for _ in 0..3 {
            anotar_falha(&b.conn, &u.id, 30).unwrap();
        }
        assert_eq!(falhas(&b.conn, &u.id).unwrap().unwrap().0, 3);
        limpar_falhas(&b.conn, &u.id).unwrap();
        assert!(falhas(&b.conn, &u.id).unwrap().is_none());
    }

    #[test]
    fn senha_curta() {
        let b = Banco::em_memoria().unwrap();
        assert!(criar(&b.conn, &b.dispositivo, "Ana", "12", true).is_err());
    }
}
