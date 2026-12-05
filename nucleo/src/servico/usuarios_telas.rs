//! Os comandos das telas de usuários, a lista e os mecânicos da OS (etapa 3 da modularização: vieram do `match` do
//! `api.rs` sem mudar nome, entrada, resposta nem permissão).
//!
//! 010 (T017, B-4): saíram de `cadastros/usuarios.rs` para o serviço porque a "senha fora da política" de um gerente
//! da Beta depende do estado das contas (`protocolo4`), e o `usuarios` não pode depender do `protocolo4` (que depende
//! dele): seria um ciclo novo entre os módulos (`tests/dependencias.rs`).

use serde_json::{json, Value};

use crate::despacho::{Classe, Comando, Pedido};
use crate::erro::Resultado;
use crate::troca::protocolo4::acao;
use crate::usuarios;

pub const COMANDOS: &[Comando] = &[
    Comando { nome: "usuarios_listar", classe: Classe::Leitura, funcao: usuarios_listar },
    Comando { nome: "mecanicos", classe: Classe::Leitura, funcao: mecanicos },
    Comando { nome: "gerentes_que_posso_criar", classe: Classe::Leitura, funcao: gerentes_que_posso_criar },
    Comando { nome: "gerentes_para_escolher", classe: Classe::Leitura, funcao: gerentes_para_escolher },
];

/// 010 (T021, P5; parecer 73, N-10): os gerentes ativos, pelo nome, para o pedido da senha escolher de quem é (acima
/// de 8, o núcleo pede o nome: `acao::TEXTO_ESCOLHA_O_GERENTE`). Os mesmos nomes que a tela de entrada já mostra.
fn gerentes_para_escolher(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
    Ok(json!(p
        .conn
        .prepare("SELECT id, nome FROM usuario WHERE gerente = 1 AND ativo = 1 ORDER BY nome COLLATE NOCASE")?
        .query_map([], |l| Ok(json!({ "id": l.get::<_, String>(0)?, "nome": l.get::<_, String>(1)? })))?
        .collect::<Result<Vec<_>, _>>()?))
}

/// 010 (T021, P2; desenho A §5.5, PD1): "Você ainda pode criar N gerentes" na ficha. `{ "quantos": N }` para um
/// gerente da Beta cuja conta se sabe; `{ "quantos": null }` no resto (a tela não mostra nada). Com 0, `motivo` traz o
/// texto com o porquê e o que fazer (parecer 81, B-3b); fora disso, `null`.
fn gerentes_que_posso_criar(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
    if !p.gerente {
        return Ok(json!({ "quantos": null, "motivo": null }));
    }
    Ok(resposta_pode_criar(acao::gerentes_que_a_sessao_pode_criar(p.conn, p.usuario_id)?))
}

/// Parecer 83, B-N3: a resposta do `gerentes_que_posso_criar` (separada para o teste com N = 0).
fn resposta_pode_criar(r: Option<acao::PodeCriar>) -> Value {
    json!({ "quantos": r.map(|r| r.quantos), "motivo": r.and_then(|r| r.motivo) })
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Parecer 83, B-N3: com N = 0, a resposta leva o motivo do núcleo (a ficha o mostra); sem conta, tudo nulo.
    #[test]
    fn t021_a_resposta_leva_o_motivo_do_zero() {
        use crate::troca::protocolo4::contas;
        let r = resposta_pode_criar(Some(acao::pode_criar(63, 0, 1)));
        assert_eq!(r, json!({ "quantos": 0, "motivo": contas::TEXTO_SEM_MUDANCAS }));
        let r = resposta_pode_criar(Some(acao::pode_criar(0, 20, 1)));
        assert_eq!(r, json!({ "quantos": 0, "motivo": acao::TEXTO_SEM_VAGAS }));
        let r = resposta_pode_criar(Some(acao::pode_criar(63, 20, 1)));
        assert_eq!(r, json!({ "quantos": 20, "motivo": null }));
        assert_eq!(resposta_pode_criar(None), json!({ "quantos": null, "motivo": null }));
    }
}

fn usuarios_listar(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
    let lista = usuarios::listar(p.conn, false)?;
    // 010 (T018; desenho A §8.2 e §8.4, R10b): quantas contas de gerente ativas cada linha tem, pelo estado das contas
    // (na memória). Com conta, a tela trava "Ativo" (ninguém desativa um gerente da Beta pelo cadastro); com mais de
    // uma, mostra o aviso das duas contas.
    let estado = acao::estado_em_memoria(p.conn)?;
    Ok(json!(lista
        .into_iter()
        .map(|u| {
            let voce = u.id == p.usuario_id;
            let mut v = json!(u);
            v["voce"] = json!(voce);
            // Só o gerente vê quem está com senha fora da política.
            let fraca = p.gerente && matches!(acao::situacao_senha(p.conn, &u.id), Ok(Some(Some(_))));
            v["senhaFraca"] = json!(fraca);
            v["contasDeGerente"] = json!(estado.as_ref().map_or(0, |e| e.contas_ativas_na_linha(&u.id)));
            v
        })
        .collect::<Vec<_>>()))
}

fn mecanicos(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
    Ok(json!(p
        .conn
        .prepare("SELECT id, nome FROM usuario WHERE ativo = 1 ORDER BY nome COLLATE NOCASE")?
        .query_map([], |l| Ok(json!({ "id": l.get::<_, String>(0)?, "nome": l.get::<_, String>(1)? })))?
        .collect::<Result<Vec<_>, _>>()?))
}
