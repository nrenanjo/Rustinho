//! Os comandos das telas de usuários, a lista e os mecânicos da OS (etapa 3 da modularização: vieram do `match` do
//! `api.rs` sem mudar nome, entrada, resposta nem permissão).
//!
//! 010 (T017, B-4): saíram de `cadastros/usuarios.rs` para o serviço porque a "senha fora da política" de um gerente
//! da Beta depende do estado das contas (`protocolo4`), e o `usuarios` não pode depender do `protocolo4` (que depende
//! dele): seria um ciclo novo entre os módulos (`tests/dependencias.rs`).

use serde_json::{json, Value};

use crate::despacho::{Classe, Comando, Pedido};
use crate::erro::Resultado;
use crate::troca::protocolo4::{acao, contas::SituacaoDaLinha, guardado, hex, substituta};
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

    /// B-6 do parecer 113: quando o estado das contas não se lê, a lista de usuários sai (antes, falhava inteira), e o
    /// gerente continua com a conta contada (a tela trava o "Ativo" dele). A linha-raiz ilegível já dava "sem estado"
    /// (`estado_e_resumo` devolve `None`); o erro de fato vem do registro que o SQLite não lê (aqui, a coluna `resumo`
    /// do `conta_evento` com outro nome).
    #[test]
    fn t023_a_lista_de_usuarios_sai_com_o_registro_que_nao_se_le() {
        let mut s = crate::Servico::em_memoria().unwrap();
        let chamar = |s: &mut crate::Servico, cmd: &str, d: Value| -> Value {
            serde_json::from_str(&s.chamar(cmd, &d.to_string())).unwrap()
        };
        let r = chamar(
            &mut s,
            "configurar_inicio",
            json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let r = chamar(&mut s, "usuarios_listar", json!({}));
        assert_eq!(r["dados"][0]["contasDeGerente"], 1, "{r}");
        let c = &s.banco_para_teste().conn;
        c.execute("ALTER TABLE conta_evento RENAME COLUMN resumo TO resumo_velho", []).unwrap();
        assert!(acao::estado_em_memoria(c).is_err(), "o registro não se lê");
        let r = chamar(&mut s, "usuarios_listar", json!({}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["dados"][0]["nome"], "Ana", "{r}");
        assert_eq!(r["dados"][0]["contasDeGerente"], 1, "{r}");
    }
}

fn usuarios_listar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
    let revisar = dados.get("revisarCadastros").and_then(Value::as_bool) == Some(true) && p.pode_ler("usuarios")?;
    // A listagem também alimenta telas que precisam apenas dos nomes.
    let lista = usuarios::listar(p.conn, false)?;
    // 010 (T018; desenho A §8.2 e §8.4, R10b): quantas contas de gerente ativas cada linha tem, pelo estado das contas
    // (na memória). Com conta, a tela trava "Ativo" (ninguém desativa um gerente da Beta pelo cadastro); com mais de
    // uma, mostra o aviso das duas contas.
    // B-6 do parecer 113: com o estado das contas que não se lê (o registro com defeito), a lista sai assim mesmo (o detalhe vai ao registro). Sem o estado,
    // o gerente conta como uma conta (a conservadora: a tela continua travando "Ativo" dele).
    let estado = acao::estado_em_memoria(p.conn).map_err(|e| {
        crate::registro::anotar(&format!("usuarios_listar: o estado das contas não se lê ({e}); a lista sai sem ele"));
    });
    // 0.9.20: quem saiu por falta de uso aparece como quem saiu da loja.
    let sem_uso =
        estado.as_ref().ok().and_then(Option::as_ref).map(|e| acao::quem_saiu_sem_uso(p.conn, e)).transpose()?;
    let sem_uso = sem_uso.unwrap_or_default();
    let mut por_nome = std::collections::BTreeMap::<String, Vec<Value>>::new();
    let mut origens = std::collections::BTreeMap::<String, String>::new();
    if revisar {
        let mut q = p.conn.prepare("SELECT id,nome_origem FROM usuario WHERE nome_origem IS NOT NULL")?;
        origens = q.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
        for u in lista.iter().filter(|u| u.ativo && !sem_uso.contains(&u.id)) {
            por_nome
                .entry(usuarios::nome_para_conferencia(origens.get(&u.id).unwrap_or(&u.nome)))
                .or_default()
                .push(json!({"id":u.id,"nome":u.nome,"gerente":u.gerente}));
        }
    }
    Ok(json!(lista
        .into_iter()
        .map(|u| {
            let voce = u.id == p.usuario_id;
            let mut v = json!(u);
            v["comissao"] = Value::Null;
            v["voce"] = json!(voce);
            // Só o gerente vê quem está com senha fora da política.
            let fraca = p.gerente && matches!(acao::situacao_senha(p.conn, &u.id), Ok(Some(Some(_))));
            v["senhaFraca"] = json!(fraca);
            v["contasDeGerente"] = json!(match &estado {
                Ok(e) => usize::from(e.as_ref().is_some_and(|e| e.conta_da_senha(&u.id).is_some())),
                Err(()) => usize::from(u.gerente),
            });
            // 017 (T004; desenho v2.1, N-1 e N-13): quem saiu da loja não volta por esta ficha (o núcleo recusa); e um
            // operador sem senha que se leia espera um gerente definir uma.
            let situacao = estado.as_ref().ok().and_then(Option::as_ref).map(|e| e.situacao_da_linha(&u.id));
            let saiu = situacao == Some(SituacaoDaLinha::SaiuDaLoja) || sem_uso.contains(&u.id);
            v["saiuDaLoja"] = json!(saiu);
            if revisar && u.ativo && !saiu {
                if let Some(grupo) = por_nome
                    .get(&usuarios::nome_para_conferencia(origens.get(&u.id).unwrap_or(&u.nome)))
                    .filter(|g| g.len() > 1)
                {
                    v["possiveisDuplicatas"] = json!(grupo.iter().filter(|x| x["id"] != u.id).collect::<Vec<_>>());
                }
            }
            // 017 (T008; v2.1, N-7 e N-8): o nome de quem saiu pode estar com outro cadastro: a lista diz qual é qual. A
            // conta que outro gerente pode substituir, só para um gerente e nunca a dele.
            v["nomeNaLista"] = json!(substituta::nome_na_lista(&u.nome, saiu));
            let contas = estado.as_ref().ok().and_then(Option::as_ref);
            let pendente =
                !u.gerente && contas.is_some_and(|e| matches!(guardado::cargo_pendente(p.conn, e, &u.id), Ok(Some(_))));
            if pendente {
                v["contasDeGerente"] = json!(0);
                if revisar {
                    v["cargoPendente"] = json!(true);
                }
            }
            v["antiga"] = json!(contas.is_some_and(|e| substituta::cadastro_antigo(e, &u.id)));
            v["contaParaSubstituir"] = json!(contas
                .filter(|_| p.gerente && !voce && u.gerente)
                .and_then(|e| substituta::conta_a_substituir(e, &u.id))
                .map(|id| hex(&id)));
            v["semSenha"] =
                json!(!saiu && !u.gerente && matches!(usuarios::tem_senha_de_operador(p.conn, &u.id), Ok(false)));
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
