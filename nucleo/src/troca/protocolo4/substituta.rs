//! Recuperação assistida por outro gerente quando a pessoa perdeu a senha e o código.
//! A nova credencial substitui a perdida no mesmo cadastro. A senha e o código
//! anteriores deixam de valer para a loja. Vendas, autorizações e rascunhos
//! conservam o mesmo identificador. Cópias já feitas não são regravadas.

use std::collections::BTreeSet;

use rusqlite::Connection;

use super::acao::{self, AcaoDeGerente};
use super::contas::{EstadoDasContas, SituacaoDaLinha};
use super::formato::Resumo;
use super::{guardado, hex};
use crate::config;
use crate::erro::{Erro, Resultado};
use crate::usuarios::{self, NomesDasContas, Usuario};

/// A conta escolhida não é (ou não é mais) de um gerente que entra.
pub const TEXTO_SUBSTITUIR_QUEM: &str = "Escolha um gerente da loja que ainda tem a conta dele.";
/// A própria conta: quem age sabe a senha dela.
pub const TEXTO_SUBSTITUIR_A_SI: &str =
    "Esta conta é sua. Para trocar a sua senha, use Minha senha. Quem esqueceu a senha \
     pede a outro gerente.";
pub const TEXTO_JA_SUBSTITUIDA: &str =
    "Esta conta já tem outra no lugar dela. Se a pessoa também perdeu a senha da nova, \
     escolha a conta nova na lista.";

/// O prefixo da chave **local** da `config` com as contas novas que a pessoa da conta antiga já soube que existem
/// (`aviso_antiga:<conta em hex>` → os ids delas em hex, separados por vírgula). Não viaja.
pub const CHAVE_AVISO_ANTIGA: &str = "aviso_antiga:";

/// O que a criação gravou.
#[derive(Debug, Clone)]
pub struct Substituicao {
    pub nova: Usuario,
    pub antes: Usuario,
}

/// O cadastro da conta `antiga`, se a conta que age pode criar outra no lugar dela.
fn conferir(estado: &EstadoDasContas, acao: &AcaoDeGerente, antiga: &Resumo) -> Resultado<String> {
    let recusa = |texto: &str| Err(Erro::campo("contaAntiga", texto));
    let Some(conta) = estado.conta(antiga).filter(|c| estado.conta_pode_entrar(&c.id)) else {
        return recusa(TEXTO_SUBSTITUIR_QUEM);
    };
    if conta.id == acao.conta || conta.usuario_id == acao.usuario_id {
        return recusa(TEXTO_SUBSTITUIR_A_SI);
    }
    if !estado.conta_ativa(antiga) {
        return recusa(TEXTO_JA_SUBSTITUIDA);
    }
    Ok(conta.usuario_id.clone())
}

/// Substitui o acesso perdido dentro do cadastro existente, conservando os vínculos.
pub fn criar_substituta(
    conn: &Connection,
    acao: &AcaoDeGerente,
    antiga: &Resumo,
    nome: &str,
    senha_nova: &str,
) -> Resultado<Substituicao> {
    let estado = guardado::contas(conn, &acao.raiz)?;
    let cadastro = conferir(&estado, acao, antiga)?;
    let nomes = nomes_do_estado(conn, &estado)?;
    let antes = usuarios::buscar(conn, &cadastro)?;
    if !antes.gerente || !antes.ativo || guardado::cargo_pendente(conn, &estado, &cadastro)?.is_some() {
        return Err(Erro::campo("contaAntiga", "Confira o cargo desta pessoa em Usuários."));
    }
    // O nome na tela identifica quem receberá o acesso. A recuperação não edita a ficha.
    if usuarios::validar_nome(conn, nome, Some(&cadastro), &nomes)? != antes.nome {
        return Err(Erro::campo("contaAntiga", "O nome mudou. Abra Usuários novamente e confira a pessoa."));
    }
    acao::criar_conta_no_lugar(conn, acao, &cadastro, senha_nova, *antiga, None)?;
    Ok(Substituicao { nova: usuarios::buscar(conn, &cadastro)?, antes })
}

/// A conta do cadastro `usuario_id` que outro gerente pode substituir agora. `None` para quem não é gerente e para quem já
/// foi substituído. Com duas (só numa corrida ou num ataque), uma de cada vez.
pub fn conta_a_substituir(estado: &EstadoDasContas, usuario_id: &str) -> Option<Resumo> {
    estado.conta_da_senha(usuario_id).filter(|id| estado.conta_ativa(id))
}

/// Toda conta que ainda entra neste cadastro tem outra no lugar dela?
pub fn cadastro_antigo(estado: &EstadoDasContas, usuario_id: &str) -> bool {
    estado.contas_ativas_na_linha(usuario_id) > 0 && conta_a_substituir(estado, usuario_id).is_none()
}

fn nomes_do_estado(conn: &Connection, estado: &EstadoDasContas) -> Resultado<NomesDasContas> {
    // 0.9.20: quem saiu por falta de uso também deixa o nome livre.
    let mut nomes = NomesDasContas { sairam: acao::quem_saiu_sem_uso(conn, estado)?, ..NomesDasContas::default() };
    // E o cadastro que foi reunido a outro.
    nomes.sairam.extend(estado.vinculos.keys().cloned());
    for conta in estado.contas.values() {
        let id = &conta.usuario_id;
        if estado.situacao_da_linha(id) == SituacaoDaLinha::SaiuDaLoja {
            nomes.sairam.insert(id.clone());
        } else if cadastro_antigo(estado, id) {
            nomes.antigas.insert(id.clone());
        }
    }
    Ok(nomes)
}

/// O que as contas de gerente mudam na regra dos nomes: quem saiu da loja deixa o nome livre (N-7), e o cadastro antigo dá a
/// vez ao novo.
pub fn nomes_das_contas(conn: &Connection) -> Resultado<NomesDasContas> {
    acao::estado_em_memoria(conn)?.map_or_else(|| Ok(NomesDasContas::default()), |e| nomes_do_estado(conn, &e))
}

/// N-7: como as listas mostram o nome de quem `saiu` da loja, que pode ser também o de outro cadastro. Só na tela: nada é
/// renomeado.
pub fn nome_na_lista(nome: &str, saiu: bool) -> String {
    if saiu {
        format!("{nome} (saiu)")
    } else {
        nome.to_string()
    }
}

/// Os cadastros de quem saiu da loja, para as listas com o nome das pessoas ([`nome_na_lista`]). Se as contas não se leem, a
/// lista sai assim mesmo, com os nomes sem isso.
pub fn quem_saiu(conn: &Connection) -> BTreeSet<String> {
    let nomes = nomes_das_contas(conn).unwrap_or_else(|e| {
        crate::registro::anotar(&format!("quem saiu da loja: {e}"));
        NomesDasContas::default()
    });
    // Quem teve os cadastros reunidos continua na loja.
    let reunidos = acao::estado_em_memoria(conn).ok().flatten();
    nomes.sairam.into_iter().filter(|id| reunidos.as_ref().is_none_or(|e| !e.vinculos.contains_key(id))).collect()
}

/// Na entrada pela conta antiga: quem criou outra no lugar dela. Cada conta nova é dita uma vez neste computador.
pub fn aviso_na_entrada(conn: &Connection, conta: &Resumo) -> Resultado<Option<String>> {
    let Some(estado) = acao::estado_em_memoria(conn)? else { return Ok(None) };
    if !estado.substituidas.contains(conta) {
        return Ok(None);
    }
    let chave = format!("{CHAVE_AVISO_ANTIGA}{}", hex(conta));
    let ditas = config::ler(conn, &chave)?.unwrap_or_default();
    let nova = estado
        .contas
        .values()
        .filter(|c| c.substitui == *conta)
        .map(|c| (hex(&c.id), c.criador))
        .find(|(id, _)| !ditas.split(',').any(|d| d == id));
    let Some((id, criador)) = nova else { return Ok(None) };
    let quem = criador
        .and_then(|c| estado.conta(&c))
        .and_then(|c| usuarios::buscar(conn, &c.usuario_id).ok())
        .map_or_else(|| "Um gerente da loja".to_string(), |u| u.nome);
    // Sem gravar (o modo seguro, por exemplo), a pessoa lê assim mesmo, e outra vez na próxima entrada.
    if let Err(e) = config::gravar(conn, &chave, &if ditas.is_empty() { id } else { format!("{ditas},{id}") }) {
        crate::registro::anotar(&format!("a conta que substitui, na entrada: {e}"));
    }
    Ok(Some(format!(
        "{quem} criou uma conta nova dizendo que substitui esta. Se não foi a seu pedido, avise os outros gerentes da loja."
    )))
}
