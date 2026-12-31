//! Usuários: cadastro, senhas e entrada.
//!
//! Há dois papéis: gerente e caixa. O gerente faz tudo; o caixa não faz o
//! que a loja deixou só para o gerente (veja `api::ACOES_DO_GERENTE`), a não
//! ser que um gerente digite a senha na hora. As senhas são guardadas só como
//! "hash" Argon2 (não dá para descobrir a senha olhando o banco).

use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use std::collections::BTreeSet;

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

/// A entrada é só de caixa, conferida com o cadeado da conta retirada.
/// Sem o evento assinado correspondente, este texto não permite entrar.
pub const MARCADOR_DE_CAIXA_POR_RETIRADA: &str = "!caixa-por-retirada";

/// 017 (T003; desenho v2 §1.3.3): o que a linha de quem deixou de ser gerente guarda no `senha_hash` quando não há uma
/// senha de operador para ela: não abre com senha nenhuma, e um gerente define a senha em Usuários. Nunca o vazio nem o
/// [`MARCADOR_DE_GERENTE`] (a linha não é mais de um gerente).
pub const SEM_SENHA_DEFINIDA: &str = "!sem-senha-definida";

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

/// A restauração da loja já conferiu o registro de gerência e das junções.
pub(crate) fn recompor_cadastro(atual: &Connection, copia: &Connection, principal: &str) -> Resultado<bool> {
    let mut cadastro = atual.prepare_cached(
        "SELECT id,nome,senha_hash,ativo,criado_em,atualizado_em,dispositivo,gerente,comissao,senha_em,nome_origem,comissao_em
           FROM usuario WHERE id=?1",
    )?;
    let linha = cadastro
        .query_row([principal], |l| {
            (0..l.as_ref().column_count()).map(|i| l.get(i)).collect::<rusqlite::Result<Vec<rusqlite::types::Value>>>()
        })
        .optional()?;
    let Some(campos) = linha else { return Ok(false) };
    copia.execute(
        "INSERT INTO usuario(id,nome,senha_hash,ativo,criado_em,atualizado_em,dispositivo,gerente,comissao,senha_em,nome_origem,comissao_em)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
         ON CONFLICT(id) DO UPDATE SET comissao=excluded.comissao,comissao_em=excluded.comissao_em,atualizado_em=?13",
        // A confirmação prevalece até quando a taxa do arquivo já era igual.
        rusqlite::params_from_iter(campos.into_iter().chain([crate::tempo::instante_da_senha().into()])),
    )?;
    Ok(true)
}

pub(crate) fn preservar_senha(
    copia: &Connection,
    id: &str,
    hash: &str,
    em: i64,
    local_venceu: bool,
) -> Resultado<bool> {
    Ok(copia.execute(
        "UPDATE usuario SET senha_hash=?2, senha_em=?3 WHERE id=?1 AND (senha_em<?3 OR ?4)",
        params![id, hash, em, local_venceu],
    )? > 0)
}

/// 017 (T008; desenho v2.1, N-1 e N-7): o que as contas dos gerentes mudam na regra dos nomes, por id do cadastro. Quem sabe
/// é o `protocolo4`, de que este módulo não depende: quem chama traz.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NomesDasContas {
    /// Quem saiu da loja: o nome fica livre para outro cadastro.
    pub sairam: BTreeSet<String>,
    /// O cadastro de uma conta que outra substituiu: chama-se "Nome (antiga)", e o nome fica com o novo.
    pub antigas: BTreeSet<String>,
}

/// Lista os usuários em ordem alfabética.
pub fn listar(conn: &Connection, apenas_ativos: bool) -> Resultado<Vec<Usuario>> {
    // As lojas anteriores à 0052 ainda não têm o registro de junções.
    let anteriores = if conn.query_row("PRAGMA user_version", [], |l| l.get::<_, i64>(0))? < 52 {
        ""
    } else {
        "AND id NOT IN (SELECT anterior FROM usuario_vinculo WHERE principal IS NOT NULL)"
    };
    let sql = format!(
        "SELECT {COLUNAS} FROM usuario WHERE 1=1 {anteriores} {} ORDER BY nome COLLATE NOCASE",
        if apenas_ativos { "AND ativo = 1" } else { "" }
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
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn criar(conn: &Connection, dispositivo: &str, nome: &str, senha: &str, ativo: bool) -> Resultado<Usuario> {
    criar_com(conn, dispositivo, nome, senha, ativo, &NomesDasContas::default())
}

/// 017 (T008, N-7). Cria um usuário conferindo também os nomes das contas dos gerentes.
pub fn criar_com(
    conn: &Connection,
    dispositivo: &str,
    nome: &str,
    senha: &str,
    ativo: bool,
    nomes: &NomesDasContas,
) -> Resultado<Usuario> {
    let nome = validar_nome(conn, nome, None, nomes)?;
    validar_senha(senha)?;
    let id = tempo::novo_id();
    let agora = instante_do_cadastro();
    let hash = gerar_hash(senha)?;
    if tem_instante_da_senha(conn)? {
        conn.execute(
            "INSERT INTO usuario (id, nome, senha_hash, ativo, criado_em, atualizado_em, dispositivo, senha_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7)",
            params![id, nome, hash, ativo, agora, dispositivo, instante_da_troca()],
        )?;
    } else {
        conn.execute(
            "INSERT INTO usuario (id, nome, senha_hash, ativo, criado_em, atualizado_em, dispositivo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)",
            params![id, nome, hash, ativo, agora, dispositivo],
        )?;
    }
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
    nomes: &NomesDasContas,
) -> Resultado<Usuario> {
    let nome = validar_nome(conn, nome, None, nomes)?;
    validar_senha(senha)?;
    let id = tempo::novo_id();
    let agora = instante_do_cadastro();
    conn.execute(
        "INSERT INTO usuario (id, nome, senha_hash, ativo, criado_em, atualizado_em, dispositivo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)",
        params![id, nome, MARCADOR_DE_GERENTE, ativo, agora, dispositivo],
    )?;
    buscar(conn, &id)
}

/// 010 (T017, DA7): na promoção de um operador numa loja da Beta, o resumo de operador dá lugar ao marcador, na mesma
/// transação da conta nova. 017 (T003; v2.1, N-2, passo 2): vai ao log como qualquer mudança da linha, e por isso vem antes
/// do passo único (que escreve fora do log). Sem isso, a versão da linha que vale no log ficaria com a senha de operador
/// de antes da promoção, e ela voltaria a valer se a pessoa deixasse de ser gerente. A linha já marcada não muda.
pub fn marcar_gerente(conn: &Connection, id: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE usuario SET senha_hash = ?2, atualizado_em = ?3, senha_em = MAX(senha_em+1,?4) WHERE id = ?1 AND senha_hash IS NOT ?2",
        params![id, MARCADOR_DE_GERENTE, tempo::agora(), instante_da_troca()],
    )?;
    Ok(())
}

/// 017 (T005; desenho v2.2, A4): a linha guarda uma senha de operador que se lê? Não para o marcador de gerente, para o
/// aviso de que a senha falta definir e para um valor que não se lê: aí o login explica o que fazer, em vez de um erro
/// técnico.
pub fn tem_senha_de_operador(conn: &Connection, id: &str) -> Resultado<bool> {
    let guardada = conn
        .query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [id], |l| {
            Ok(match l.get_ref(0)? {
                rusqlite::types::ValueRef::Text(t) => std::str::from_utf8(t).ok().map(str::to_string),
                _ => None,
            })
        })
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Usuário".into()))?;
    Ok(guardada.is_some_and(|h| h.starts_with(MARCADOR_DE_CAIXA_POR_RETIRADA) || PasswordHash::new(&h).is_ok()))
}

/// 017 (T004; desenho v2.1, N-2, passo 4b): a linha de quem deixou de ser gerente, com a senha de operador que a pessoa
/// criou na saída. Vai ao log (diferente do passo único): depois dela, vale nos outros computadores como qualquer
/// redefinição de senha, e uma mudança mais antiga da linha não volta.
pub fn voltar_a_operador(conn: &Connection, id: &str, senha_hash: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE usuario SET senha_hash = ?2, gerente = 0, ativo = 1, atualizado_em = ?3, senha_em = MAX(senha_em+1,?4) WHERE id = ?1",
        params![id, senha_hash, tempo::agora(), instante_da_troca()],
    )?;
    Ok(())
}

/// 0.9.20: a ficha volta a estar ligada, no log.
pub(crate) fn religar(conn: &Connection, id: &str) -> Resultado<()> {
    conn.execute("UPDATE usuario SET ativo = 1, atualizado_em = ?2 WHERE id = ?1", params![id, tempo::agora()])?;
    Ok(())
}

/// 017 (T004): o resumo de uma senha de operador, com os parâmetros fixos (a saída de um gerente o leva no evento).
pub fn resumo_da_senha(senha: &str) -> Resultado<String> {
    gerar_hash(senha)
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

fn tem_instante_da_senha(conn: &Connection) -> Resultado<bool> {
    Ok(conn.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('usuario') WHERE name='senha_em')", [], |l| {
        l.get(0)
    })?)
}

/// Nos cadastros anteriores à 0050 vale a primeira ocorrência ainda disponível do
/// mesmo resumo de senha. Uma edição posterior do nome não ganha a data da senha.
pub(crate) fn datar_senhas_antigas(conn: &Connection) -> Resultado<()> {
    if tem_instante_da_senha(conn)? {
        conn.execute(
            "UPDATE usuario SET senha_em=MAX(1,COALESCE((
                 SELECT MIN(unixepoch(a.quando)) FROM alteracao a
                  WHERE a.tabela='usuario' AND a.chave=json_array(usuario.id)
                    AND a.compactada=0 AND json_valid(a.dados)
                    AND json_extract(a.dados,'$.senha_hash')=usuario.senha_hash
            ),unixepoch(criado_em),0)*1000000)
            WHERE senha_em=0 AND gerente=0 AND senha_hash LIKE '$argon2id$%'",
            [],
        )?;
    }
    Ok(())
}

fn instante_do_cadastro() -> String {
    let t = time::OffsetDateTime::now_utc();
    format!("{}T{:02}:{:02}:{:02}.{:03}Z", tempo::iso(t.date()), t.hour(), t.minute(), t.second(), t.millisecond())
}

fn instante_da_troca() -> i64 {
    (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1000) as i64
}

/// Altera nome, situação (ativo) e, se informada, a senha.
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn alterar(conn: &Connection, id: &str, nome: &str, ativo: bool, nova_senha: Option<&str>) -> Resultado<Usuario> {
    let de_gerente = tem_conta_de_gerente(conn, id)?;
    alterar_com(conn, id, nome, ativo, nova_senha, de_gerente, &NomesDasContas::default())
}

/// 017 (T004; desenho v2.1, N-1): o [`alterar`] de quem sabe, pelo estado das contas, se a linha é de um gerente
/// (`de_gerente`). Um marcador sem conta não impede um gerente de definir a senha da pessoa.
pub fn alterar_com(
    conn: &Connection,
    id: &str,
    nome: &str,
    ativo: bool,
    nova_senha: Option<&str>,
    de_gerente: bool,
    nomes: &NomesDasContas,
) -> Resultado<Usuario> {
    let atual = buscar(conn, id)?;
    // 010 (T018; desenho A §8.1 e §8.2, M-17): a linha de um gerente da Beta (com conta) não é desativada nem tem a senha
    // redefinida por aqui (a saída tem a ação dela; a senha do gerente é a do cadeado).
    if de_gerente {
        if atual.ativo && !ativo {
            return Err(Erro::campo("ativo", TEXTO_NAO_DESATIVA_GERENTE));
        }
        if nova_senha.is_some() {
            return Err(Erro::campo("senha", TEXTO_NAO_REDEFINE_GERENTE));
        }
    }
    let nome = validar_nome(conn, nome, Some(id), nomes)?;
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
        "UPDATE usuario SET nome_origem=CASE WHEN nome=?2 THEN nome_origem END,
          nome = ?2, ativo = ?3, atualizado_em = ?4 WHERE id = ?1",
        params![id, nome, ativo, agora],
    )?;
    if let Some(senha) = nova_senha {
        validar_senha(senha)?;
        conn.execute(
            "UPDATE usuario SET senha_hash = ?2, senha_em = MAX(senha_em+1,?3) WHERE id = ?1",
            params![id, gerar_hash(senha)?, instante_da_troca()],
        )?;
    }
    buscar(conn, id)
}

/// 0.9.20: o instante de uma escolha de taxa feita agora para a pessoa destes cadastros: sempre depois das que eles já têm.
pub(crate) fn instante_da_taxa(conn: &Connection, ids: &[&str]) -> Resultado<i64> {
    let mut em = instante_da_troca();
    for id in ids {
        em = em.max(1 + conn.query_row("SELECT comissao_em FROM usuario WHERE id=?1", [id], |l| l.get::<_, i64>(0))?);
    }
    Ok(em)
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
        "UPDATE usuario SET comissao = ?2, atualizado_em = ?3, comissao_em = MAX(comissao_em+1,?4) WHERE id = ?1",
        params![id, novo, tempo::agora(), instante_da_troca()],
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

/// O máximo de letras de um nome.
const NOME_MAXIMO: usize = 40;
/// O fim do nome do cadastro que outro substituiu.
const ANTIGA: &str = " (antiga)";

/// O `nome` com o `fim`, cortado para caber no máximo.
fn com_fim(nome: &str, fim: &str) -> String {
    let base: String = nome.chars().take(NOME_MAXIMO - fim.chars().count()).collect();
    format!("{}{fim}", base.trim_end())
}

/// O nome digitado para um cadastro que outro substituiu não cabe com o "(antiga)" no fim.
pub const TEXTO_NOME_DE_ANTIGA: &str =
    "Esta conta tem outra no lugar dela, e o nome termina com '(antiga)'. Use no máximo 31 letras antes disso.";

/// O nome sem o "(antiga)" do fim, se ele tem (com ou sem o número de um repetido: "Bia (antiga) (2)"; e como a pessoa o
/// digitar: "Bia (Antiga)").
fn sem_antiga(nome: &str) -> Option<&str> {
    let sem_numero = nome
        .strip_suffix(')')
        .and_then(|n| n.trim_end_matches(|c: char| c.is_ascii_digit()).strip_suffix(" ("))
        .unwrap_or(nome);
    let corte = sem_numero.len().checked_sub(ANTIGA.len())?;
    sem_numero.get(corte..).filter(|fim| fim.eq_ignore_ascii_case(ANTIGA)).map(|_| &sem_numero[..corte])
}

/// O nome que uma pessoa digitou para o cadastro que outro substituiu: ganha o "(antiga)" já na gravação, e a troca de dados não
/// tem o que mudar depois. O que não cabe é recusado, nunca cortado.
fn nome_digitado_para_antiga(nome: String) -> Resultado<String> {
    let com_antiga = match sem_antiga(&nome) {
        Some(_) => return Ok(nome),
        None => format!("{nome}{ANTIGA}"),
    };
    if texto::tamanho(&com_antiga) > NOME_MAXIMO {
        return Err(Erro::campo("nome", TEXTO_NOME_DE_ANTIGA));
    }
    Ok(com_antiga)
}

/// 017 (T008; v2.1, N-8; v2.2, A11): o nome do cadastro que outro substituiu: "Bia (antiga)" e, se já houver um assim, "Bia
/// (antiga) (2)". O que já tem o "(antiga)" e não repete nenhum fica como está.
fn nome_de_antiga(nome: &str, usado: impl Fn(&str) -> bool) -> String {
    let base = match sem_antiga(nome) {
        Some(_) if !usado(nome) => return nome.to_string(),
        Some(base) => base,
        None => nome,
    };
    let mut final_ = com_fim(base, ANTIGA);
    let mut n = 2;
    while usado(&final_) {
        final_ = com_fim(base, &format!("{ANTIGA} ({n})"));
        n += 1;
    }
    final_
}

fn renomear(conn: &Connection, id: &str, nome: &str) -> Resultado<()> {
    conn.execute("UPDATE usuario SET nome = ?2, atualizado_em = ?3 WHERE id = ?1", params![id, nome, tempo::agora()])?;
    Ok(())
}

/// 017 (T008; v2.1, N-8): o cadastro `id` passa a ser o antigo, e o nome dele fica livre para o novo. Vai ao registro das
/// alterações, e assim chega a todos os computadores.
pub fn marcar_antiga(conn: &Connection, id: &str, nomes: &NomesDasContas) -> Resultado<Usuario> {
    let atual = buscar(conn, id)?;
    let outros: BTreeSet<String> = listar(conn, false)?
        .into_iter()
        .filter(|u| u.id != id && !nomes.sairam.contains(&u.id))
        .map(|u| texto::normalizar(&u.nome))
        .collect();
    let nome = nome_de_antiga(&atual.nome, |n| outros.contains(&texto::normalizar(n)));
    if nome != atual.nome {
        renomear(conn, id, &nome)?;
    }
    buscar(conn, id)
}

/// Numera os homônimos pela data UTC de criação e, em empate, pelo ID.
/// As fichas continuam independentes até a decisão do gerente.
///
/// 017 (T008; N-7, N-8 e v2.2, A2): quem saiu da loja fica de fora (o nome dele está livre); e o cadastro que outro substituiu
/// vem por último: é ele que muda, para "Nome (antiga)", nunca o novo, seja qual for o mais velho. Com ou sem repetição: se o
/// "(antiga)" perdeu para outra mudança da mesma linha, volta.
pub fn resolver_nomes_repetidos(conn: &Connection, nomes: &NomesDasContas) -> Resultado<usize> {
    // Quem já tinha número e foi reunido conserva o lugar na fila. Renumerar os demais gravaria a ficha inteira
    // de cada homônimo, podendo desfazer um desligamento feito em outro caixa.
    let mut c = conn.prepare(
        "SELECT id,nome,COALESCE(nome_origem,nome),principal IS NOT NULL
           FROM usuario LEFT JOIN usuario_vinculo ON anterior=id
          WHERE principal IS NULL OR nome_origem IS NOT NULL
            ORDER BY COALESCE(strftime('%Y-%m-%dT%H:%M:%fZ',criado_em),criado_em),id",
    )?;
    let todos: Vec<(String, String, String, bool)> =
        c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?.collect::<Result<_, _>>()?;
    let todos = todos.into_iter().filter(|(id, _, _, reunido)| *reunido || !nomes.sairam.contains(id));
    let (antigas, outros): (Vec<_>, Vec<_>) =
        todos.partition(|(id, _, _, reunido)| !reunido && nomes.antigas.contains(id));
    let mut contagem = std::collections::BTreeMap::<String, usize>::new();
    for (_, _, base, reunido) in &outros {
        *contagem.entry(texto::normalizar(base)).or_default() += usize::from(!reunido);
    }
    let mut usados: BTreeSet<_> = outros
        .iter()
        .filter(|(_, _, base, reunido)| !reunido && contagem[&texto::normalizar(base)] == 1)
        .map(|(_, nome, _, _)| texto::normalizar(nome))
        .collect();
    let mut proximos = std::collections::BTreeMap::<String, usize>::new();
    let mut mudados = 0;
    for (id, nome, base, reunido) in outros {
        let chave = texto::normalizar(&base);
        if contagem[&chave] < 2 {
            continue;
        }
        let n = proximos.entry(chave).or_default();
        let final_ = loop {
            *n += 1;
            let proposta = com_fim(&base, &n.to_string());
            if usados.insert(texto::normalizar(&proposta)) {
                break proposta;
            }
        };
        if !reunido && final_ != nome {
            conn.execute(
                "UPDATE usuario SET nome=?2,nome_origem=?3,atualizado_em=?4 WHERE id=?1",
                params![id, final_, base, tempo::agora()],
            )?;
            mudados += 1;
        }
    }
    for (id, nome, _, _) in antigas {
        let final_ = nome_de_antiga(&nome, |n| usados.contains(&texto::normalizar(n)));
        usados.insert(texto::normalizar(&final_));
        if final_ != nome {
            renomear(conn, &id, &final_)?;
            mudados += 1;
        }
    }
    Ok(mudados)
}

/// Só sugere pares para o gerente. Nem nome, nem sufixo comprovam identidade.
pub(crate) fn nome_para_conferencia(nome: &str) -> String {
    let base = nome
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once(" ("))
        .filter(|(_, n)| n.parse::<u32>().is_ok_and(|i| i >= 2))
        .map_or(nome, |(base, _)| base);
    texto::normalizar(sem_antiga(base).unwrap_or(base))
}

pub(crate) fn segundos_agora() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Quantas senhas erradas seguidas e há quantos segundos foi a última.
pub fn falhas(conn: &Connection, id: &str) -> Resultado<Option<(u32, i64)>> {
    let r: Option<(i64, i64)> = conn
        .query_row("SELECT quantidade, ultima FROM entrada_falha WHERE usuario_id = ?1", [id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .optional()?;
    let Some((quantidade, ultima)) = r else { return Ok(None) };
    let agora = segundos_agora();
    if ultima > agora {
        // O relógio recuou. Preservar as falhas e contar uma espera inteira
        // da primeira observação, inclusive se o programa fechar nesse meio.
        conn.execute(
            "UPDATE entrada_falha SET ultima=?1 WHERE usuario_id=?2 AND ultima=?3",
            params![agora, id, ultima],
        )?;
    }
    Ok(Some((quantidade.clamp(0, u32::MAX as i64) as u32, agora.saturating_sub(ultima).max(0))))
}

/// Anota mais uma senha errada. Depois de `espera` segundos, recomeça do 1.
pub fn anotar_falha(conn: &Connection, id: &str, espera: i64) -> Resultado<()> {
    let agora = segundos_agora();
    conn.execute(
        "INSERT INTO entrada_falha (usuario_id, quantidade, ultima) VALUES (?1, 1, ?2)
         ON CONFLICT(usuario_id) DO UPDATE SET
             quantidade = CASE WHEN ?2 - ultima >= ?3 THEN 1 ELSE quantidade + 1 END,
             ultima = ?2",
        params![id, agora, espera],
    )?;
    Ok(())
}

pub fn limpar_falhas(conn: &Connection, id: &str) -> Resultado<()> {
    conn.execute("DELETE FROM entrada_falha WHERE usuario_id = ?1", [id])?;
    Ok(())
}

pub(crate) fn validar_nome(
    conn: &Connection,
    nome: &str,
    id_atual: Option<&str>,
    nomes: &NomesDasContas,
) -> Resultado<String> {
    let mut nome = texto::limpar(nome);
    let antiga = id_atual.is_some_and(|id| nomes.antigas.contains(id));
    // Só o "(antiga)", sem um nome antes, também não é um nome.
    let com_espaco = format!(" {nome}");
    let so_o_nome = sem_antiga(&com_espaco).filter(|_| antiga).unwrap_or(&nome);
    if texto::tamanho(so_o_nome.trim()) < 2 {
        return Err(Erro::campo("nome", "Digite o nome (pelo menos 2 letras)."));
    }
    if antiga {
        nome = nome_digitado_para_antiga(nome)?;
    }
    if texto::tamanho(&nome) > NOME_MAXIMO {
        return Err(Erro::campo("nome", "Use no máximo 40 letras no nome."));
    }
    let normalizado = texto::normalizar(&nome);
    if id_atual.is_none()
        && conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('usuario') WHERE name='nome_origem')",
            [],
            |l| l.get::<_, bool>(0),
        )?
    {
        let mut q = conn.prepare("SELECT id,nome_origem FROM usuario WHERE nome_origem IS NOT NULL")?;
        for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, original) = row?;
            if !nomes.sairam.contains(&id) && texto::normalizar(&original) == normalizado {
                return Err(Erro::campo("nome", "Confira os cadastros com esse nome em Usuários."));
            }
        }
    }
    // 017 (T008; N-7): o nome de quem saiu da loja está livre, e quem saiu continua com o dele, mesmo que outra pessoa já o
    // use. Para mudar, vale a regra de todos: não pode ser o de outra pessoa.
    if let Some(id) = id_atual.filter(|id| nomes.sairam.contains(*id)) {
        if texto::normalizar(&buscar(conn, id)?.nome) == normalizado {
            return Ok(nome);
        }
    }
    for outro in listar(conn, false)? {
        if nomes.sairam.contains(&outro.id) {
            continue;
        }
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

    /// 017 (ressalva 4 da fase C): marcar de novo a linha que já tem o marcador não muda nada: nem a data, nem o log (cada
    /// versão nova viajaria para todos os computadores e passaria na frente de uma mudança de verdade).
    #[test]
    fn f017_marcar_gerente_de_novo_nao_grava_outra_versao() {
        let b = Banco::em_memoria().unwrap();
        let id = criar(&b.conn, &b.dispositivo, "Ana", "caixa-1111", true).unwrap().id;
        b.conn.execute("UPDATE usuario SET atualizado_em = '2026-01-01T00:00:00Z' WHERE id = ?1", [&id]).unwrap();
        let retrato = || -> (String, String, i64) {
            let sql = "SELECT senha_hash, atualizado_em, (SELECT COUNT(*) FROM alteracao) FROM usuario WHERE id = ?1";
            b.conn.query_row(sql, [&id], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?))).unwrap()
        };
        let antes = retrato();
        marcar_gerente(&b.conn, &id).unwrap();
        let marcada = retrato();
        assert_eq!((marcada.0.as_str(), marcada.2), (MARCADOR_DE_GERENTE, antes.2 + 1), "a primeira grava uma versão");
        assert_ne!(marcada.1, antes.1);
        b.conn.execute("UPDATE usuario SET atualizado_em = '2026-01-02T00:00:00Z' WHERE id = ?1", [&id]).unwrap();
        let antes = retrato();
        marcar_gerente(&b.conn, &id).unwrap();
        assert_eq!(retrato(), antes, "a segunda não grava nada");
    }

    /// 017 (T005; desenho v2.2, A4): só uma senha que se lê é uma senha de operador; e um usuário que não existe é dito.
    #[test]
    fn f017_a_linha_tem_uma_senha_de_operador() {
        let b = Banco::em_memoria().unwrap();
        let id = criar(&b.conn, &b.dispositivo, "Ana", "caixa-1111", true).unwrap().id;
        assert!(tem_senha_de_operador(&b.conn, &id).unwrap());
        for ruim in [MARCADOR_DE_GERENTE, SEM_SENHA_DEFINIDA, "", "$argon2id$estragado"] {
            b.conn.execute("UPDATE usuario SET senha_hash = ?2 WHERE id = ?1", [&id, ruim]).unwrap();
            assert!(!tem_senha_de_operador(&b.conn, &id).unwrap(), "{ruim:?}");
        }
        assert!(matches!(tem_senha_de_operador(&b.conn, "ninguem"), Err(Erro::NaoEncontrado(_))));
    }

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

    /// 017 (T008): a regra dos nomes com o que as contas dos gerentes dizem. O cadastro antigo vem por último, seja qual for o
    /// mais velho; dois antigos nunca ficam iguais; e quem saiu da loja não entra na conta.
    #[test]
    fn os_nomes_dos_cadastros_antigos() {
        let por = |linhas: &[(&str, &str)], antigas: &[&str], sairam: &[&str]| -> Vec<String> {
            let b = Banco::em_memoria().unwrap();
            for (i, (id, nome)) in linhas.iter().enumerate() {
                let sql = "INSERT INTO usuario (id, nome, senha_hash, ativo, criado_em, atualizado_em, dispositivo)
                           VALUES (?1, ?2, 'x', 1, ?3, ?3, 'outro')";
                b.conn.execute(sql, params![id, nome, format!("2026-01-0{}", i + 1)]).unwrap();
            }
            let conjunto = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<BTreeSet<_>>();
            let nomes = NomesDasContas { antigas: conjunto(antigas), sairam: conjunto(sairam) };
            resolver_nomes_repetidos(&b.conn, &nomes).unwrap();
            assert_eq!(resolver_nomes_repetidos(&b.conn, &nomes).unwrap(), 0, "a segunda vez não muda nada");
            linhas.iter().map(|(id, _)| buscar(&b.conn, id).unwrap().nome).collect()
        };
        let bias = [("a", "Bia"), ("b", "Bia"), ("c", "BIA")];
        assert_eq!(por(&bias, &["a"], &[]), ["Bia (antiga)", "Bia1", "BIA2"], "só os homônimos ativos recebem número");
        assert_eq!(por(&bias, &["a", "b"], &[]), ["Bia (antiga)", "Bia (antiga) (2)", "BIA"]);
        assert_eq!(por(&bias, &["b"], &["a"]), ["Bia", "Bia (antiga)", "BIA"], "o nome de quem saiu está livre");
        let iguais = [("a", "Bia (antiga)"), ("b", "Bia (antiga)"), ("c", "Bia")];
        assert_eq!(por(&iguais, &["a", "b"], &[]), ["Bia (antiga)", "Bia (antiga) (2)", "Bia"]);
        assert_eq!(
            por(&iguais, &["a"], &[]),
            ["Bia (antiga) (2)", "Bia (antiga)", "Bia"],
            "o de um cadastro comum fica"
        );
        // Sem repetir, o cadastro antigo recebe o "(antiga)" assim mesmo.
        assert_eq!(por(&[("a", "Bia"), ("b", "Ana")], &["a"], &[]), ["Bia (antiga)", "Ana"]);
    }

    #[test]
    fn senha_unica_data_com_milissegundos() {
        let b = Banco::em_memoria().unwrap();
        let u = criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap();
        let g = criar_gerente_da_beta(&b.conn, &b.dispositivo, "Gerente", "abcd", true, &NomesDasContas::default())
            .unwrap();
        for id in [u.id, g.id] {
            let criado: String =
                b.conn.query_row("SELECT criado_em FROM usuario WHERE id=?1", [id], |l| l.get(0)).unwrap();
            assert_eq!(criado.len(), 24);
            assert_eq!(&criado[19..20], ".");
            assert!(criado.ends_with('Z'));
        }
    }

    #[test]
    fn senha_unica_nome_por_ordem_com_terceira_chegada() {
        let b = Banco::em_memoria().unwrap();
        let u = criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap();
        b.conn.execute("UPDATE usuario SET criado_em='2026-01-01T00:00:00.502Z' WHERE id=?1", [&u.id]).unwrap();
        let outro = |id: &str, quando: &str| {
            b.conn
                .execute(
                    "INSERT INTO usuario (id,nome,senha_hash,ativo,criado_em,atualizado_em,dispositivo)
                SELECT ?1,'Maria',senha_hash,1,?2,?2,'outro' FROM usuario WHERE id=?3",
                    params![id, quando, u.id],
                )
                .unwrap();
            resolver_nomes_repetidos(&b.conn, &NomesDasContas::default()).unwrap();
        };
        outro("z", "2026-01-01T00:00:00.501Z");
        let nome = |id: &str| buscar(&b.conn, id).unwrap().nome;
        assert_eq!([nome("z"), nome(&u.id)], ["Maria1", "Maria2"]);
        outro("b", "2026-01-01T00:00:00Z");
        assert_eq!([nome("b"), nome("z"), nome(&u.id)], ["Maria1", "Maria2", "Maria3"]);
        assert_eq!(resolver_nomes_repetidos(&b.conn, &NomesDasContas::default()).unwrap(), 0);
        assert!(criar(&b.conn, &b.dispositivo, "Maria", "1234", true).is_err());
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
        assert_eq!(resolver_nomes_repetidos(&b.conn, &NomesDasContas::default()).unwrap(), 2);
        assert_eq!(buscar(&b.conn, &a.id).unwrap().nome, "Maria1");
        assert_eq!(buscar(&b.conn, "zzz").unwrap().nome, "MARIA2");
        assert_eq!(resolver_nomes_repetidos(&b.conn, &NomesDasContas::default()).unwrap(), 0);
    }

    #[test]
    fn ser03_espera_em_recuo_do_relogio_mantem_contagem_e_vence_no_prazo() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        for id in ["gerente", "backup", "usuario-de-teste"] {
            let inicio = segundos_agora();
            c.execute(
                "INSERT INTO entrada_falha (usuario_id,quantidade,ultima) VALUES (?1,5,?2)",
                params![id, inicio + 86400],
            )
            .unwrap();
            assert_eq!(falhas(c, id).unwrap(), Some((5, 0)));
            let base: i64 =
                c.query_row("SELECT ultima FROM entrada_falha WHERE usuario_id=?1", [id], |l| l.get(0)).unwrap();
            assert!((inicio..=segundos_agora()).contains(&base), "a espera precisa ter um fim no relógio corrigido");
            c.execute("UPDATE entrada_falha SET ultima=ultima-30 WHERE usuario_id=?1", [id]).unwrap();
            let (q, passou) = falhas(c, id).unwrap().unwrap();
            assert_eq!(q, 5);
            assert!(passou >= 30);
        }
    }

    #[test]
    fn ser03_recuo_entre_a_consulta_e_o_registro_nao_perde_a_contagem() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        c.execute(
            "INSERT INTO entrada_falha (usuario_id,quantidade,ultima) VALUES ('gerente',3,?1)",
            [segundos_agora() + 86400],
        )
        .unwrap();
        anotar_falha(c, "gerente", 30).unwrap();
        assert_eq!(falhas(c, "gerente").unwrap().unwrap().0, 4);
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
