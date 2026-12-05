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
];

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
