//! A conferência e a confirmação exigem autorizações separadas, sem elevar a sessão.
use super::*;
use crate::troca::protocolo4::contas::EstadoDasContas;
use crate::troca::protocolo4::formato::Resumo;
use crate::troca::protocolo4::{acao, guardado, hex};
use rusqlite::{Connection, TransactionBehavior};

#[cfg(test)]
thread_local! {
    static DURANTE_COPIA: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// Só no sorteio dos cadastros, que junta centenas de vezes. A cópia tem os testes dela.
    pub(super) static SEM_COPIA: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

struct Dupla {
    primeiro: usuarios::Usuario,
    segundo: usuarios::Usuario,
    principal_primeiro: bool,
    previa: Value,
}

fn conferir(conn: &Connection, autor: &acao::AcaoDeGerente, d: &Value) -> Resultado<Dupla> {
    let id = d["id"].as_str().unwrap_or_default();
    let outro = d["outro"].as_str().unwrap_or_default();
    let estado = guardado::contas(conn, &autor.raiz)?;
    if id == outro || !estado.senha_vigente(&autor.conta) || !usuarios::buscar(conn, &autor.usuario_id)?.gerente {
        return Err(Erro::campo("id", "Escolha dois cadastros e peça a confirmação de um gerente ativo."));
    }
    let ler = |id: &str| -> Resultado<_> {
        let u = usuarios::buscar(conn, id)?;
        if !u.ativo || estado.vinculos.contains_key(id) || guardado::cargo_pendente(conn, &estado, id)?.is_some() {
            return Err(Erro::campo("id", "Confira o acesso e o cargo de cada pessoa antes de juntar."));
        }
        let nome: String =
            conn.query_row("SELECT COALESCE(nome_origem,nome) FROM usuario WHERE id=?1", [id], |l| l.get(0))?;
        let data = acao::data_da_senha(conn, &estado, id)?;
        Ok((u, usuarios::nome_para_conferencia(&nome), data))
    };
    let (a, na, da) = ler(id)?;
    let (b, nb, db) = ler(outro)?;
    if na.is_empty() || na != nb {
        return Err(Erro::campo("outro", "Os nomes mudaram. Confira os cadastros novamente."));
    }
    let principal_primeiro = (da, id) > (db, outro);
    let principal = if principal_primeiro { &a } else { &b };
    let taxa = |u: &usuarios::Usuario| {
        if u.comissao.is_empty() {
            format!("{} · sem taxa", u.nome)
        } else {
            format!("{} · {}%", u.nome, u.comissao)
        }
    };
    let previa = json!({"principal":principal.id,"nome":principal.nome,"senhaDeCaixa":!principal.gerente,
        "escolherCargo":a.gerente!=b.gerente,"escolherTaxa":a.comissao!=b.comissao,
        "primeira":taxa(&a),"segunda":taxa(&b),"ids":[a.id,b.id],"cargos":[a.gerente,b.gerente],
        "datas":[da.to_string(),db.to_string()]});
    Ok(Dupla { primeiro: a, segundo: b, principal_primeiro, previa })
}

impl Dupla {
    /// (o cadastro que fica, o outro, a pessoa fica gerente?, o que foi preciso escolher).
    fn decidir(&self, d: &Value) -> Resultado<(&usuarios::Usuario, &usuarios::Usuario, bool, acao::EscolhasDaJuncao)> {
        if d["conferencia"] != self.previa {
            return Err(Erro::campo("conferencia", "Confira novamente os dois cadastros antes de juntar."));
        }
        let (p, anterior) =
            if self.principal_primeiro { (&self.primeiro, &self.segundo) } else { (&self.segundo, &self.primeiro) };
        let gerente = if p.gerente == anterior.gerente {
            p.gerente
        } else {
            match d["cargo"].as_str() {
                Some("gerente") => true,
                Some("caixa") => false,
                _ => return Err(Erro::campo("cargo", "Escolha o cargo que a pessoa terá.")),
            }
        };
        let taxa = if p.comissao == anterior.comissao {
            None
        } else {
            let de = [p, anterior].into_iter().find(|u| d["taxaDe"] == u.id.as_str());
            let de = de.ok_or_else(|| Erro::campo("taxaDe", "Escolha a taxa para as próximas vendas."))?;
            Some(crate::numeros::ler_percentual(&de.comissao).map_err(|m| Erro::campo("taxaDe", m))?)
        };
        Ok((p, anterior, gerente, acao::EscolhasDaJuncao { gerente: gerente && p.gerente != anterior.gerente, taxa }))
    }
}

/// 0.9.20: a pessoa fica com uma senha só, e o código de recuperação de outra conta dela deixa de valer junto.
fn aviso_do_codigo(antes: &EstadoDasContas, depois: &EstadoDasContas, ids: [&str; 2], nome: &str) -> Option<String> {
    let vale = depois.conta_da_senha(depois.a_vista(ids[0]))?;
    let com_codigo = |c: &Resumo| codigo_da_conta::tem_codigo(antes, c);
    ids.iter().filter_map(|id| antes.conta_da_senha(id)).find(|c| *c != vale && com_codigo(c))?;
    Some(if codigo_da_conta::tem_codigo(depois, &vale) {
        format!("{nome} tinha dois códigos de recuperação. Continua valendo só o da senha mais nova.")
    } else {
        format!(
            "O código de recuperação antigo de {nome} deixou de valer. O novo aparece na próxima entrada de {nome}."
        )
    })
}

impl Servico {
    fn senha_do_caixa_errada(&self, autor: &str, id: &str) -> Resultado<()> {
        let c = &self.banco.conn;
        usuarios::anotar_falha(c, id, ESPERA_APOS_ERROS)?;
        auditoria::registrar(
            c,
            &self.banco.dispositivo,
            Some(autor),
            "usuario.senha_errada",
            "usuario",
            id,
            &["Conferência da senha do caixa em Usuários.".into()],
        )
    }

    fn copia_antes_de_juntar<T>(&self, preparar: impl FnOnce() -> Resultado<T>) -> Resultado<T> {
        #[cfg(test)]
        if SEM_COPIA.get() {
            return preparar();
        }
        #[cfg(test)]
        if let Some(f) = DURANTE_COPIA.take() {
            f();
        }
        backup::copiar_para_juncao(&self.banco.conn, &self.caminho_banco()?, preparar)
    }

    pub(super) fn decidir_cadastro(&mut self, cmd: &str, d: &Value, sessao: &Sessao) -> Resultado<Value> {
        let senha = d["senha"].as_str().unwrap_or_default();
        if senha.is_empty() {
            return Err(Erro::campo("senha", TEXTO_DIGITE_A_SENHA_DO_GERENTE));
        }
        let escolhido = gerente_escolhido(d);
        let autor = self.abrir_acao_de_gerente(senha, quem_do_pedido(escolhido.as_deref(), sessao), "senha")?;
        let caixa = d["senhaCaixa"].as_str().unwrap_or_default();
        let disp = self.banco.dispositivo.clone();
        if cmd == "usuario_confirmar_gerencia" {
            let id = d["id"].as_str().unwrap_or_default();
            self.esperar_se_errou(id).map_err(renomear_campo("senha", "senhaCaixa"))?;
            let versao = match acao::conferir_caixa_pendente(&self.banco.conn, &autor, id, caixa) {
                Ok(versao) => versao,
                Err(e) => {
                    if !caixa.is_empty() && e.nome_do_campo() == Some("senhaCaixa") {
                        self.senha_do_caixa_errada(&autor.usuario_id, id)?;
                    }
                    return Err(e);
                }
            };
            let tx = self.banco.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            acao::confirmar_gerencia(&tx, &autor, id, caixa, &versao)?;
            usuarios::limpar_falhas(&tx, id)?;
            auditoria::registrar(
                &tx,
                &disp,
                Some(&autor.usuario_id),
                "usuario.alterar",
                "usuario",
                id,
                &["Promoção confirmada após a conferência do cargo.".into()],
            )?;
            let resposta = json!({"id":id,"gerente":true,"ativo":true});
            crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
            tx.commit()?;
            self.acertar_sessao_depois_de_gravar();
            return Ok(resposta);
        }
        let dupla = conferir(&self.banco.conn, &autor, d)?;
        if cmd == "usuario_conferir_juncao" {
            return Ok(dupla.previa);
        }
        let (p, anterior, gerente, _) = dupla.decidir(d)?;
        if !gerente && (anterior.id == autor.usuario_id || p.id == autor.usuario_id) {
            return Err(Erro::campo("id", "Peça a outro gerente ativo para confirmar a retirada do seu acesso."));
        }
        if gerente && !p.gerente {
            // A conta nova contaria como outro gerente, e a saída que espera por um valeria no meio da junção.
            let estado = guardado::contas(&self.banco.conn, &autor.raiz)?;
            if estado.conta_da_senha(&anterior.id).is_some_and(|c| estado.sairia_com_outro_gerente(&c)) {
                let nome = &anterior.nome;
                return Err(Erro::campo(
                    "id",
                    format!(
                        "Há um pedido de saída de {nome} que espera a loja ter outro gerente. Antes de juntar, troque a senha de \
                         {nome} em 'Minha senha' ou crie outro gerente."
                    ),
                ));
            }
            self.esperar_se_errou(&p.id).map_err(renomear_campo("senha", "senhaCaixa"))?;
            if caixa.is_empty() || !acao::senha_de_caixa_confere(&self.banco.conn, &p.id, caixa)? {
                if !caixa.is_empty() {
                    self.senha_do_caixa_errada(&autor.usuario_id, &p.id)?;
                }
                return Err(Erro::campo("senhaCaixa", "Confira a senha atual do caixa."));
            }
        }
        let pausa = sync::interromper(self.banco.caminho.as_deref());
        let antes = versao(&self.banco.conn)?;
        let (tx, resposta) = self.copia_antes_de_juntar(|| self.preparar_juncao(&autor, d, antes))?;
        tx.commit()?;
        drop(pausa);
        if let Some(m) = &self._motor {
            m.enviar_retirada();
        }
        self.acertar_sessao_depois_de_gravar();
        Ok(resposta)
    }

    fn preparar_juncao(
        &self,
        autor: &acao::AcaoDeGerente,
        d: &Value,
        antes: i64,
    ) -> Resultado<(rusqlite::Transaction<'_>, Value)> {
        let caixa = d["senhaCaixa"].as_str().unwrap_or_default();
        let disp = &self.banco.dispositivo;
        let tx = rusqlite::Transaction::new_unchecked(&self.banco.conn, TransactionBehavior::Immediate)?;
        if antes != versao(&tx)? {
            return Err(Erro::campo("conferencia", "A loja mudou durante a cópia. Confira os dois cadastros de novo."));
        }
        let dupla = conferir(&tx, autor, d)?;
        let (p, anterior, gerente, escolhas) = dupla.decidir(d)?;
        let antes = guardado::contas(&tx, &autor.raiz)?;
        let mut eventos = vec![];
        if gerente && !p.gerente {
            // A senha foi conferida acima, e a prévia igual diz que ela não mudou. Aqui dentro, a de quem já foi gerente não
            // se confere: ela abre um cadeado, e isso só se faz fora da gravação.
            acao::criar_conta_com_a_senha_de_caixa(&tx, autor, &p.id, caixa)
                .map_err(renomear_campo("gerente", "id"))?;
            usuarios::limpar_falhas(&tx, &p.id)?;
        } else if !gerente {
            // Para ficar como caixa, a gerência sai antes, como em qualquer retirada.
            for u in [p, anterior].into_iter().filter(|u| u.gerente) {
                eventos.push(acao::retirar_gerencia(&tx, autor, &u.id, false, false)?);
            }
        }
        eventos.push(acao::vincular_usuarios(&tx, autor, &anterior.id, &p.id, escolhas)?);
        // Os dias sem uso recomeçam: os do outro cadastro também eram dela.
        sem_uso::marcar(&tx, &p.id, sem_uso::Marca::Manter)?;
        let depois = guardado::contas(&tx, &autor.raiz)?;
        let aviso_do_codigo = aviso_do_codigo(&antes, &depois, [&p.id, &anterior.id], &p.nome);
        let atual = usuarios::buscar(&tx, &p.id)?;
        if !atual.ativo || atual.gerente != gerente || usuarios::buscar(&tx, &anterior.id)?.ativo {
            return Err(Erro::campo("id", "O acesso mudou. Confira novamente os cadastros."));
        }
        auditoria::registrar(
            &tx,
            disp,
            Some(&autor.usuario_id),
            "usuario.alterar",
            "usuario",
            &p.id,
            &[format!("Cadastro de {} reunido ao de {}. Histórico preservado.", anterior.nome, p.nome)],
        )?;
        let ids = json!(eventos.iter().map(|id| hex(id)).collect::<Vec<_>>());
        let mut resposta = sync::estado_da_retirada(&tx, &ids)?;
        resposta["id"] = json!(p.id);
        resposta["avisoDoCodigo"] = json!(aviso_do_codigo);
        resposta["eventos"] = ids;
        crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
        Ok((tx, resposta))
    }
}

fn versao(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA data_version", [], |l| l.get(0))
}

#[cfg(test)]
mod testes {
    use super::super::testes_saida::{
        chamar, chega_a_saida, entrar, erro, falhas, montar, ok, operador, promover, ANA, BIA, CAIXA,
    };
    use super::super::testes_substituta::{outro_computador, trocar, NOVA};
    use super::*;
    use crate::troca::protocolo4::acao::{PedidoDeSaida, Quem};

    /// A senha do cadastro antigo depois de promovido de novo.
    const VOLTOU: &str = "escada-2727";
    /// As senhas de caixa escolhidas ao deixar a gerência na dev.3: a do cadastro antigo e a do atual.
    const ANTIGA: &str = "caixa-antiga-1";
    const DEPOIS: &str = "caixa-recente-2";

    /// O que o cadastro mais recente da pessoa é antes de juntar.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Atual {
        Gerente,
        Caixa,
        /// Também já deixou de ser gerente.
        Deixou,
    }

    /// A loja da Ana (gerente, na tela) em dois caixas, com dois cadastros da mesma pessoa.
    struct Loja {
        s: Servico,
        outro: Banco,
        ana: String,
        /// Já deixou de ser gerente uma vez.
        antigo: String,
        /// O da senha mais recente, que fica depois de juntar.
        atual: String,
        /// A senha com que ela entra hoje no `atual`.
        senha: &'static str,
    }

    /// `voltou`: o cadastro antigo foi promovido de novo. `da_dev3`: ela deixou a gerência na dev.3, que gravava na saída a
    /// senha de caixa escolhida.
    fn duas_marias(voltou: bool, da_dev3: bool, como: Atual) -> Loja {
        let (mut s, mut outro, ana) = dois_caixas();
        let deixar = |s: &mut Servico, id: &str, senha: &str, depois: &str| {
            if da_dev3 {
                // A hora da saída só vai até o segundo.
                std::thread::sleep(std::time::Duration::from_millis(1100));
                chega_a_saida(s, id, senha, Some(depois));
            } else {
                entrar(s, id, senha);
                ok(s, "conta_deixar_de_ser_gerente", json!({"senha":senha}));
                entrar(s, &ana, ANA);
            }
        };
        let antigo = operador(&mut s, "Maria");
        promover(&mut s, &antigo, "Maria", BIA);
        deixar(&mut s, &antigo, BIA, ANTIGA);
        if voltou {
            promover(&mut s, &antigo, "Maria", VOLTOU);
        }
        let senha = if como == Atual::Caixa { NOVA } else { CAIXA };
        let atual = usuarios::criar(&outro.conn, &outro.dispositivo, "Maria", senha, true).unwrap().id;
        trocar(&mut s.banco, &mut outro, false);
        let mut senha = NOVA;
        if como != Atual::Caixa {
            promover(&mut s, &atual, "Maria2", NOVA);
        }
        if como == Atual::Deixou {
            deixar(&mut s, &atual, NOVA, DEPOIS);
            senha = if da_dev3 { DEPOIS } else { NOVA };
        }
        trocar(&mut s.banco, &mut outro, false);
        let l = Loja { s, outro, ana, antigo, atual, senha };
        for b in [&l.s.banco, &l.outro] {
            let sao = (e_gerente(b, &l.antigo), e_gerente(b, &l.atual));
            assert_eq!(sao, (voltou, como == Atual::Gerente), "a pré-condição");
        }
        l
    }

    fn e_gerente(b: &Banco, id: &str) -> bool {
        usuarios::buscar(&b.conn, id).unwrap().gerente
    }

    fn abre(b: &Banco, id: &str, senha: &str) -> bool {
        acao::abrir(&b.conn, senha, Quem::SoDoUsuario(id)).is_ok()
    }

    impl Loja {
        /// O pedido como a tela manda depois de conferir com a senha da Ana. Com `cargo`, a pessoa escolheu na lista.
        fn pedido(&mut self, cargo: &str) -> Value {
            let mut d = json!({"id":self.antigo,"outro":self.atual,"senha":ANA});
            d["conferencia"] = ok(&mut self.s, "usuario_conferir_juncao", d.clone());
            assert_eq!(d["conferencia"]["principal"], self.atual);
            if d["conferencia"]["escolherCargo"] == true {
                d["cargo"] = json!(cargo);
            }
            d
        }

        /// O mesmo que `faz`, no outro caixa, que está sem rede.
        fn no_outro<T>(&mut self, faz: impl FnOnce(&mut Self) -> T) -> T {
            std::mem::swap(&mut self.s.banco, &mut self.outro);
            let r = faz(self);
            std::mem::swap(&mut self.s.banco, &mut self.outro);
            r
        }

        /// A própria pessoa confirma, na mesma janela: escolhe o nome dela na lista de gerentes e digita a senha dela.
        fn confirmada_por_ela(&self, mut d: Value) -> Value {
            d["gerente"] = json!(self.atual);
            d["senha"] = json!(self.senha);
            d
        }

        /// Os dois caixas trocam os dados: terminam iguais, com um cadastro só. Ele é gerente?
        fn fica(&mut self, linhas_primeiro: bool) -> bool {
            trocar(&mut self.s.banco, &mut self.outro, linhas_primeiro);
            let raiz = guardado::raiz(&self.s.banco.conn).unwrap().unwrap();
            let [a, b] = [&self.s.banco, &self.outro].map(|b| guardado::contas(&b.conn, &raiz).unwrap());
            assert!(a == b, "os dois caixas têm o mesmo estado");
            let [um, dois] = [&self.s.banco, &self.outro].map(|b| {
                assert!(abre(b, &self.ana, ANA), "a Ana continua gerente");
                assert!(!usuarios::buscar(&b.conn, &self.antigo).unwrap().ativo, "o cadastro antigo não entra mais");
                assert!(usuarios::buscar(&b.conn, &self.atual).unwrap().ativo);
                assert!(!abre(b, &self.antigo, BIA) && !abre(b, &self.antigo, VOLTOU));
                assert_eq!(abre(b, &self.atual, self.senha), e_gerente(b, &self.atual));
                e_gerente(b, &self.atual)
            });
            assert_eq!(um, dois);
            um
        }
    }

    /// Juntar o cadastro antigo, que já deixou de ser gerente, ao de quem é gerente hoje: ela continua gerente, com a mesma
    /// senha, nos dois caixas. Quem confirma é ela mesma ou a Ana.
    #[test]
    fn juntar_o_cadastro_de_quem_deixou_a_gerencia_mantem_a_gerente_de_hoje() {
        for (voltou, da_dev3) in [(false, false), (true, false), (false, true), (true, true)] {
            let caso = format!("voltou: {voltou}; saiu na dev.3: {da_dev3}");
            let mut l = duas_marias(voltou, da_dev3, Atual::Gerente);
            let d = l.pedido("gerente");
            let d = if voltou == da_dev3 { l.confirmada_por_ela(d) } else { d };
            let r = chamar(&mut l.s, "usuario_juntar", d);
            assert_eq!(r["ok"], true, "{caso}: {r}");
            assert!(l.fica(voltou), "{caso}");
            assert_eq!(entrar(&mut l.s, &l.atual, NOVA)["usuario"]["gerente"], true, "{caso}");
        }
    }

    /// O cadastro atual é de caixa e passa a gerente ao juntar com um gerente que já tinha deixado a gerência uma vez. Vale
    /// também se o atual já foi gerente: quem decide é o gerente que confirma, com a senha de caixa da pessoa.
    #[test]
    fn juntar_e_tornar_gerente_conhece_a_saida_do_cadastro_antigo() {
        for (da_dev3, como) in [false, true].into_iter().flat_map(|d| [(d, Atual::Caixa), (d, Atual::Deixou)]) {
            let caso = format!("saiu na dev.3: {da_dev3}; o atual: {como:?}");
            let mut l = duas_marias(true, da_dev3, como);
            let mut d = l.pedido("gerente");
            d["senhaCaixa"] = json!(BIA);
            assert_eq!(erro(&mut l.s, "usuario_juntar", d.clone()).0, "senhaCaixa", "{caso}");
            d["senhaCaixa"] = json!(l.senha);
            let r = chamar(&mut l.s, "usuario_juntar", d);
            assert_eq!(r["ok"], true, "{caso}: {r}");
            assert!(l.fica(da_dev3), "{caso}");
        }
    }

    /// Escolhido o cargo de caixa, ou sendo caixa nos dois cadastros, ninguém volta a ser gerente, e a senha que vale é a
    /// mais recente.
    #[test]
    fn juntar_como_caixa_nao_devolve_a_gerencia() {
        for (da_dev3, como, voltou) in [
            (false, Atual::Gerente, false),
            (true, Atual::Gerente, false),
            (false, Atual::Caixa, false),
            (true, Atual::Caixa, true),
            (false, Atual::Deixou, true),
            (false, Atual::Deixou, false),
            (true, Atual::Deixou, false),
        ] {
            let caso = format!("saiu na dev.3: {da_dev3}; o atual: {como:?}; o antigo voltou: {voltou}");
            let mut l = duas_marias(voltou, da_dev3, como);
            let d = l.pedido("caixa");
            let r = chamar(&mut l.s, "usuario_juntar", d);
            assert_eq!(r["ok"], true, "{caso}: {r}");
            assert!(!l.fica(da_dev3), "{caso}");
            for b in [&l.s.banco, &l.outro] {
                let entra = |senha: &str| acao::senha_de_caixa_confere(&b.conn, &l.atual, senha).unwrap();
                assert!(entra(l.senha), "{caso}: entra com a senha mais recente");
                assert!(!entra(BIA) && !entra(ANTIGA) && !entra(VOLTOU), "{caso}: a do cadastro antigo não entra");
            }
        }
    }

    /// Ela mesma junta os cadastros com a sessão dela aberta: continua gerente, sem entrar de novo, com a mesma conta e o mesmo
    /// código de recuperação.
    #[test]
    fn juntar_pela_propria_sessao_continua_gerente() {
        let mut l = duas_marias(false, false, Atual::Gerente);
        let entrada = json!({"id":l.atual,"senha":NOVA,"mostraCodigo":true});
        assert_eq!(ok(&mut l.s, "entrar", entrada.clone())["codigoPendente"], true, "o primeiro código");
        assert!(ok(&mut l.s, "codigo_de_recuperacao_ver", json!({}))["codigo"].is_string());
        ok(&mut l.s, "codigo_de_recuperacao_anotado", json!({}));
        let antes = l.s.sessao.as_ref().unwrap().conta;
        let mut d = json!({"id":l.antigo,"outro":l.atual,"senha":NOVA,"cargo":"gerente"});
        d["conferencia"] = ok(&mut l.s, "usuario_conferir_juncao", d.clone());
        assert_eq!(ok(&mut l.s, "usuario_juntar", d)["avisoDoCodigo"], Value::Null);
        let sessao = l.s.sessao.clone().unwrap();
        assert!(sessao.gerente && sessao.conta.is_some() && sessao.conta == antes);
        assert_eq!(ok(&mut l.s, "estado", json!({}))["usuario"]["gerente"], true);
        assert_eq!(ok(&mut l.s, "conta_saida_previa", json!({}))["ultimoGerente"], false, "age como gerente");
        assert!(l.fica(true));
        assert_eq!(ok(&mut l.s, "entrar", entrada)["codigoPendente"], false, "nenhum código novo");
    }

    /// No outro caixa, sem rede, a senha de caixa dela foi trocada sem saber da promoção. A junção não resolve isso sozinha:
    /// nos dois caixas, outro gerente ainda precisa confirmar o cargo.
    #[test]
    fn juntar_nao_confirma_a_promocao_que_pede_decisao() {
        let mut l = duas_marias(false, false, Atual::Caixa);
        promover(&mut l.s, &l.atual, "Maria2", VOLTOU);
        l.senha = VOLTOU;
        let nome = usuarios::buscar(&l.outro.conn, &l.atual).unwrap().nome;
        usuarios::alterar(&l.outro.conn, &l.atual, &nome, true, Some("trocada-no-caixa-7")).unwrap();
        let d = l.pedido("gerente");
        let d = l.confirmada_por_ela(d);
        ok(&mut l.s, "usuario_juntar", d);
        assert!(e_gerente(&l.s.banco, &l.atual), "aqui ainda não se sabia");
        assert!(!l.fica(true));
        for b in [&l.s.banco, &l.outro] {
            let raiz = guardado::raiz(&b.conn).unwrap().unwrap();
            let e = guardado::contas(&b.conn, &raiz).unwrap();
            assert!(guardado::cargo_pendente(&b.conn, &e, &l.atual).unwrap().is_some());
        }
    }

    /// A data que decide qual cadastro fica não pode mudar só porque a loja foi reaberta.
    #[test]
    fn a_primeira_gerente_ja_nasce_com_a_data_da_senha() {
        let (s, id) = montar(Servico::em_memoria().unwrap());
        let estado = contas(&s.banco);
        let quando = estado.data_da_senha(&id).unwrap() / 1000;
        assert!(quando > 0);
        assert_eq!(i128::from(linha(&s.banco, &id).3), quando);
        assert_eq!(guardado::refazer_usuarios(&s.banco.conn, &estado).unwrap(), 0);
        assert!(abre(&s.banco, &id, ANA));
    }

    /// Voltar à cópia de segurança que a própria junção fez não desfaz nada: um cadastro só, ainda gerente, com a mesma senha.
    #[test]
    fn juntar_e_restaurar_a_copia_de_antes_continua_gerente() {
        let _vez = backup::testes::um_por_vez();
        let mut l = duas_marias(false, false, Atual::Gerente);
        let caminho = l.s.banco.caminho.clone().unwrap();
        let d = l.pedido("gerente");
        let d = l.confirmada_por_ela(d);
        ok(&mut l.s, "usuario_juntar", d);
        let copias = backup::listar(&caminho.with_file_name("backups"));
        let copia = copias.iter().find(|x| x.antes && x.tem_senha).unwrap();
        backup::restaurar(&mut l.s.banco.conn, Some(&caminho), &copia.caminho, false, ANA).unwrap();
        l.s.banco = Banco::abrir(&caminho).unwrap();
        assert!(l.fica(true));
    }

    /// A junção fica ao restaurar a cópia de antes. A taxa escolhida também, inclusive quando a escolha foi não cobrar.
    #[test]
    fn restaurar_a_copia_de_antes_preserva_a_taxa_escolhida_ao_juntar() {
        let _vez = backup::testes::um_por_vez();
        for taxa in ["3,25", ""] {
            let mut l = duas_marias(false, false, Atual::Gerente);
            let caminho = l.s.banco.caminho.clone().unwrap();
            usuarios::definir_comissao(&l.s.banco.conn, &l.antigo, taxa).unwrap();
            usuarios::definir_comissao(&l.s.banco.conn, &l.atual, "5").unwrap();
            trocar(&mut l.s.banco, &mut l.outro, false);
            let mut d = l.pedido("gerente");
            d["taxaDe"] = json!(l.antigo);
            ok(&mut l.s, "usuario_juntar", d);
            let copias = backup::listar(&caminho.with_file_name("backups"));
            let copia = copias.iter().find(|x| x.antes && x.tem_senha).unwrap();
            backup::restaurar(&mut l.s.banco.conn, Some(&caminho), &copia.caminho, false, ANA).unwrap();
            l.s.banco = Banco::abrir(&caminho).unwrap();
            let conferir = |b: &Banco, id: &str| assert_eq!(usuarios::buscar(&b.conn, id).unwrap().comissao, taxa);
            conferir(&l.s.banco, &l.atual);
            assert!(l.fica(true));
            conferir(&l.s.banco, &l.atual);
            conferir(&l.outro, &l.atual);
        }
    }

    /// Enquanto ela junta os cadastros num caixa, perde a gerência no outro, sem rede: a perda vale nos dois.
    #[test]
    fn juntar_nao_devolve_a_gerencia_perdida_em_outro_caixa() {
        for (perda, linhas_primeiro) in
            ["retirada", "saida", "saida_do_antigo"].into_iter().flat_map(|p| [(p, true), (p, false)])
        {
            let mut l = duas_marias(false, false, Atual::Gerente);
            let da_ana = acao::abrir(&l.outro.conn, ANA, Quem::SoDoUsuario(&l.ana)).unwrap();
            let sair = |b: &mut Banco, id: &str, senha: &str| {
                let dela = acao::abrir(&b.conn, senha, Quem::SoDoUsuario(id)).unwrap();
                let pedido = acao::conferir_saida(&b.conn, &dela, PedidoDeSaida::DeixarDeSerGerente, None).unwrap();
                let tx = b.conn.transaction().unwrap();
                acao::concluir_saida(&tx, &dela, &pedido).unwrap().unwrap();
                tx.commit().unwrap();
            };
            match perda {
                "retirada" => {
                    let tx = l.outro.conn.transaction().unwrap();
                    acao::retirar_gerencia(&tx, &da_ana, &l.atual, false, false).unwrap();
                    tx.commit().unwrap();
                }
                "saida" => sair(&mut l.outro, &l.atual, NOVA),
                _ => {
                    acao::criar_conta(&l.outro.conn, &da_ana, &l.antigo, VOLTOU).unwrap();
                    sair(&mut l.outro, &l.antigo, VOLTOU);
                }
            }
            let d = l.pedido("gerente");
            let d = l.confirmada_por_ela(d);
            let r = chamar(&mut l.s, "usuario_juntar", d);
            assert_eq!(r["ok"], true, "{perda}: {r}");
            assert!(e_gerente(&l.s.banco, &l.atual), "{perda}: aqui ainda não se sabia");
            assert!(!l.fica(linhas_primeiro), "{perda}: a perda vale nos dois caixas");
        }
    }

    /// A loja da Ana em dois caixas: (o que está na tela, o outro, a Ana).
    fn dois_caixas() -> (Servico, Banco, String) {
        let pasta = std::env::temp_dir().join(crate::tempo::novo_id());
        std::fs::create_dir_all(pasta.join("outro")).unwrap();
        let (s, ana) = montar(Servico::abrir_para_teste(&pasta.join("rustinho.db"), false).unwrap());
        let mut outro = outro_computador(&s);
        outro.caminho = Some(pasta.join("outro/rustinho.db"));
        (s, outro, ana)
    }

    #[test]
    fn contas16_juncao_espera_a_troca_e_a_libera_ao_terminar() {
        use std::time::Duration;
        let _vez = backup::testes::um_por_vez();
        let mut l = dois_cadastros([false, false]);
        let caminho = l.s.banco.caminho.clone().unwrap();
        let par = sync::apoio_beta::temp("contas16-par");
        sync::salvar_ajustes(&l.s.banco.conn, true, "").unwrap();
        sync::para_testes_beta::aprovar_na_beta(&l.s.banco, &l.ana, ANA, &par, "Outro").unwrap();
        let (mut motor, porta) = sync::apoio_beta::motor(&par);
        let endereco = format!("127.0.0.1:{porta}");
        sync::puxar(&caminho, &endereco, 0).unwrap();
        let d = l.pedido("caixa");
        // Uma queda ao gravar a cópia não prende a troca nem muda os cadastros.
        backup::queda_de_teste::ETAPA.set("backup_na_gravacao");
        let falha = chamar(&mut l.s, "usuario_juntar", d.clone());
        backup::queda_de_teste::ETAPA.set("");
        assert_eq!(falha["ok"], false);
        assert!(usuarios::buscar(&l.s.banco.conn, &l.antigo).unwrap().ativo);
        sync::puxar(&caminho, &endereco, 0).unwrap();
        // Força uma puxada sem novidades no intervalo entre a leitura e a gravação.
        let (envia, recebe) = std::sync::mpsc::channel();
        let (db, url) = (caminho.clone(), endereco.clone());
        DURANTE_COPIA.set(Some(Box::new(move || {
            let tarefa = std::thread::spawn(move || sync::puxar(&db, &url, 0).unwrap());
            if !sync::pausada_para_teste() {
                while !tarefa.is_finished() {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
            envia.send(tarefa).unwrap();
        })));
        let r = chamar(&mut l.s, "usuario_juntar", d);
        recebe.try_recv().unwrap().join().unwrap();
        assert!(motor.encerrar(Duration::from_secs(20)));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(backup::listar(&caminho.with_file_name("backups")).len(), 1);
    }

    #[test]
    fn contas16_juncao_recusa_mudanca_real_sem_sobrar_copia() {
        let _vez = backup::testes::um_por_vez();
        let mut l = dois_cadastros([false, false]);
        let caminho = l.s.banco.caminho.clone().unwrap();
        let pasta = caminho.with_file_name("backups");
        let anterior = backup::fazer_com(&l.s.banco.conn, &caminho, true).unwrap().arquivo;
        let d = l.pedido("caixa");
        DURANTE_COPIA.set(Some(Box::new(move || {
            let outra = Banco::abrir(&caminho).unwrap();
            config::gravar(&outra.conn, "loja_nome", "Novo nome").unwrap();
        })));
        let (campo, texto) = erro(&mut l.s, "usuario_juntar", d);
        assert_eq!(campo, "conferencia");
        assert!(texto.contains("loja mudou"), "{texto}");
        assert!(usuarios::buscar(&l.s.banco.conn, &l.antigo).unwrap().ativo);
        assert_eq!(backup::listar(&pasta).len(), 1, "a recusa deixou uma cópia");
        assert!(Path::new(&anterior).is_file());
    }

    #[test]
    fn contas16_sessao_do_cadastro_juntado_indica_a_senha_mais_recente() {
        let mut l = dois_cadastros([true, true]);
        let mut d = l.pedido("gerente");
        d["gerente"] = json!(l.ana);
        entrar(&mut l.s, &l.antigo, BIA);
        ok(&mut l.s, "usuario_juntar", d);
        let (campo, texto) = erro(&mut l.s, "trabalho_listar", json!({}));
        assert_eq!(campo, "sessao");
        assert!(
            texto.contains("cadastros foram juntados")
                && texto.contains("Entre de novo")
                && texto.contains("senha mais recente")
                && !texto.contains("saiu"),
            "{texto}"
        );
        entrar(&mut l.s, &l.atual, NOVA);
    }

    /// Dois cadastros da mesma pessoa que nunca deixaram a gerência, nos dois caixas. `gerentes`: o antigo e o atual são
    /// gerentes? Entram com BIA e com NOVA.
    fn dois_cadastros(gerentes: [bool; 2]) -> Loja {
        let (mut s, mut outro, ana) = dois_caixas();
        let senha = |gerente: bool, senha: &'static str| if gerente { CAIXA } else { senha };
        let (a, b) = (senha(gerentes[0], BIA), senha(gerentes[1], NOVA));
        let antigo = usuarios::criar(&s.banco.conn, &s.banco.dispositivo, "Maria", a, true).unwrap().id;
        if gerentes[0] {
            promover(&mut s, &antigo, "Maria", BIA);
        }
        let atual = usuarios::criar(&outro.conn, &outro.dispositivo, "Maria", b, true).unwrap().id;
        trocar(&mut s.banco, &mut outro, false);
        if gerentes[1] {
            promover(&mut s, &atual, "Maria2", NOVA);
        }
        trocar(&mut s.banco, &mut outro, false);
        Loja { s, outro, ana, antigo, atual, senha: NOVA }
    }

    /// Junta neste caixa, como a tela faz com a senha da Ana. Se a pessoa vira gerente agora, `senha` é a dela no cadastro que
    /// fica. Devolve (o cadastro que a prévia escolheu, a resposta).
    #[track_caller]
    fn junta_com_a_ana(l: &mut Loja, cargo: &str, senha: &str) -> (String, Value) {
        let mut d = json!({"id":l.antigo,"outro":l.atual,"senha":ANA});
        let previa = ok(&mut l.s, "usuario_conferir_juncao", d.clone());
        if previa["escolherCargo"] == true {
            d["cargo"] = json!(cargo);
        }
        if cargo == "gerente" && previa["senhaDeCaixa"] == true {
            d["senhaCaixa"] = json!(senha);
        }
        let principal = previa["principal"].as_str().unwrap().to_string();
        d["conferencia"] = previa;
        (principal, ok(&mut l.s, "usuario_juntar", d))
    }

    /// (gerente, ativo, senha_hash, senha_em) de um cadastro.
    fn linha(b: &Banco, id: &str) -> (bool, bool, String, i64) {
        let sql = "SELECT gerente, ativo, senha_hash, senha_em FROM usuario WHERE id = ?1";
        b.conn.query_row(sql, [id], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?))).unwrap()
    }

    fn contas(b: &Banco) -> crate::troca::protocolo4::contas::EstadoDasContas {
        guardado::contas(&b.conn, &guardado::raiz(&b.conn).unwrap().unwrap()).unwrap()
    }

    /// Só uma ação muda a senha: a de um gerente pela conta dele, e a de um caixa pela ficha.
    fn muda_a_senha(b: &Banco, id: &str, antes: &str, nova: &str) {
        if e_gerente(b, id) {
            let dela = acao::abrir(&b.conn, antes, Quem::SoDoUsuario(id)).unwrap();
            acao::trocar_senha(&b.conn, &dela, nova).unwrap();
        } else {
            let nome = usuarios::buscar(&b.conn, id).unwrap().nome;
            usuarios::alterar(&b.conn, id, &nome, true, Some(nova)).unwrap();
        }
    }

    /// O cargo da pessoa espera a confirmação de um gerente, neste caixa?
    fn pede_confirmacao(b: &Banco, id: &str) -> bool {
        guardado::cargo_pendente(&b.conn, &contas(b), id).unwrap().is_some()
    }

    /// Sem rede, a Maria trocou num caixa a senha do cadastro antigo. Lá ele é o mais recente, e o outro caixa não sabe: cada um
    /// junta para um lado. Ao trocarem os dados, é uma pessoa só nos dois caixas, com a última senha. Se os cargos escolhidos
    /// foram opostos, ela entra como caixa até um gerente confirmar.
    #[test]
    fn juntar_em_sentidos_opostos_deixa_um_cadastro_que_entra() {
        for (n, (gerentes, aqui, la)) in [
            ([true, true], "", ""),
            ([false, false], "", ""),
            ([true, false], "gerente", "gerente"),
            ([true, false], "gerente", "caixa"),
            ([true, false], "caixa", "gerente"),
            ([true, false], "caixa", "caixa"),
            ([false, true], "gerente", "gerente"),
            ([false, true], "gerente", "caixa"),
            ([false, true], "caixa", "gerente"),
            ([false, true], "caixa", "caixa"),
        ]
        .into_iter()
        .enumerate()
        {
            let caso = format!("{gerentes:?}, aqui {aqui}, lá {la}");
            let mut l = dois_cadastros(gerentes);
            let antigo = l.antigo.clone();
            muda_a_senha(&l.outro, &antigo, BIA, VOLTOU);
            let um = junta_com_a_ana(&mut l, aqui, NOVA);
            let dois = l.no_outro(|l| junta_com_a_ana(l, la, VOLTOU));
            assert_eq!((&um.0, &dois.0), (&l.atual, &l.antigo), "{caso}: a pré-condição, um para cada lado");
            trocar(&mut l.s.banco, &mut l.outro, n % 2 == 0);
            assert!(contas(&l.s.banco) == contas(&l.outro), "{caso}: o mesmo estado nos dois caixas");
            let opostos = aqui != la;
            let gerente = if gerentes[0] == gerentes[1] { gerentes[0] } else { !opostos && aqui == "gerente" };
            // A consulta que a janela faz responde às duas junções: nenhuma foi anulada, mas a daqui escolheu outro cadastro.
            for _ in 0..2 {
                let u = linha(&l.s.banco, &antigo);
                assert_eq!((u.0, u.1), (gerente, true), "{caso}");
                assert_eq!(u, linha(&l.outro, &antigo), "{caso}: a mesma linha nos dois caixas");
                assert!(!linha(&l.s.banco, &l.atual).1, "{caso}: só um cadastro entra");
                assert_eq!(pede_confirmacao(&l.s.banco, &antigo), opostos, "{caso}");
                assert_eq!(entrar(&mut l.s, &antigo, VOLTOU)["usuario"]["gerente"], gerente, "{caso}");
                let ana = l.ana.clone();
                assert_eq!(entrar(&mut l.s, &ana, ANA)["usuario"]["gerente"], true, "{caso}");
                for (r, com_aviso) in [(&um.1, true), (&dois.1, opostos)] {
                    let agora = ok(&mut l.s, "usuario_retirada_estado", json!({"eventos":r["eventos"]}));
                    assert_eq!(agora["anulada"], false, "{caso}: {agora}");
                    assert_eq!(agora["aviso"].is_string(), com_aviso, "{caso}: {agora}");
                }
                std::mem::swap(&mut l.s.banco, &mut l.outro);
            }
            if !opostos {
                continue;
            }
            // A Ana decide: confirma, ou mantém como caixa. Vale nos dois caixas, com a mesma senha.
            let confirma = n % 2 == 0;
            let lista = ok(&mut l.s, "usuarios_listar", json!({"revisarCadastros":true}));
            assert!(lista.as_array().unwrap().iter().any(|u| u["id"] == antigo && u["cargoPendente"] == true));
            if confirma {
                let d = json!({"id":antigo,"senha":ANA,"senhaCaixa":VOLTOU});
                ok(&mut l.s, "usuario_confirmar_gerencia", d);
            } else {
                let d = json!({"id":antigo,"destino":"manter_caixa","senha":ANA});
                ok(&mut l.s, "usuario_retirar_gerencia", d);
            }
            trocar(&mut l.s.banco, &mut l.outro, confirma);
            for _ in 0..2 {
                assert!(!pede_confirmacao(&l.s.banco, &antigo), "{caso}");
                assert_eq!(entrar(&mut l.s, &antigo, VOLTOU)["usuario"]["gerente"], confirma, "{caso}");
                std::mem::swap(&mut l.s.banco, &mut l.outro);
            }
        }
    }

    /// O caso da revisora: num caixa, a Ana junta; no outro, sem rede, a Maria troca a senha do cadastro antigo, a Ana o passa para
    /// caixa, junta para o outro lado e escolhe Gerente.
    #[test]
    fn juntar_em_sentidos_opostos_depois_de_passar_para_caixa() {
        for linhas_primeiro in [false, true] {
            let mut l = dois_cadastros([true, true]);
            assert_eq!(junta_com_a_ana(&mut l, "gerente", NOVA).0, l.atual);
            let principal = l.no_outro(|l| {
                let id = l.antigo.clone();
                muda_a_senha(&l.s.banco, &id, BIA, VOLTOU);
                ok(&mut l.s, "usuario_retirar_gerencia", json!({"id":id,"destino":"caixa","senha":ANA}));
                junta_com_a_ana(l, "gerente", VOLTOU).0
            });
            assert_eq!(principal, l.antigo, "a pré-condição");
            trocar(&mut l.s.banco, &mut l.outro, linhas_primeiro);
            assert!(contas(&l.s.banco) == contas(&l.outro));
            for _ in 0..2 {
                assert_eq!(entrar(&mut l.s, &principal, VOLTOU)["usuario"]["gerente"], true);
                std::mem::swap(&mut l.s.banco, &mut l.outro);
            }
        }
    }

    /// Entre duas junções opostas fica à vista a da senha criada por último. Passar um cadastro para caixa não muda a data dela.
    /// Um gerente a passou para caixa. O outro juntou dois cadastros de gerente e não escolheu cargo nenhum: não falta confirmar.
    #[test]
    fn juntar_em_sentidos_opostos_vale_a_senha_criada_por_ultimo() {
        for linhas_primeiro in [false, true] {
            let mut l = dois_cadastros([true, true]);
            let (antigo, atual) = (l.antigo.clone(), l.atual.clone());
            muda_a_senha(&l.outro, &antigo, BIA, VOLTOU);
            ok(&mut l.s, "usuario_retirar_gerencia", json!({"id":atual,"destino":"caixa","senha":ANA}));
            assert_eq!(junta_com_a_ana(&mut l, "caixa", "").0, atual);
            assert_eq!(l.no_outro(|l| junta_com_a_ana(l, "gerente", VOLTOU)).0, antigo);
            trocar(&mut l.s.banco, &mut l.outro, linhas_primeiro);
            assert!(contas(&l.s.banco) == contas(&l.outro));
            for _ in 0..2 {
                assert!(!usuarios::buscar(&l.s.banco.conn, &atual).unwrap().ativo);
                assert_eq!(entrar(&mut l.s, &antigo, VOLTOU)["usuario"]["gerente"], false);
                assert!(!pede_confirmacao(&l.s.banco, &antigo));
                std::mem::swap(&mut l.s.banco, &mut l.outro);
            }
        }
    }

    /// A própria Maria junta num caixa, e a Ana junta para o outro lado no outro. Ou a Maria junta nos dois, com a senha de cada
    /// cadastro.
    #[test]
    fn juntar_em_sentidos_opostos_pela_propria_pessoa() {
        for (ela_nos_dois, linhas_primeiro) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut l = dois_cadastros([true, true]);
            let antigo = l.antigo.clone();
            muda_a_senha(&l.outro, &antigo, BIA, VOLTOU);
            let d = l.pedido("gerente");
            let d = l.confirmada_por_ela(d);
            ok(&mut l.s, "usuario_juntar", d);
            l.no_outro(|l| {
                if !ela_nos_dois {
                    return assert_eq!(junta_com_a_ana(l, "gerente", VOLTOU).0, l.antigo);
                }
                let mut d = json!({"id":l.antigo,"outro":l.atual,"senha":VOLTOU,"gerente":l.antigo});
                d["conferencia"] = ok(&mut l.s, "usuario_conferir_juncao", d.clone());
                assert_eq!(d["conferencia"]["principal"], l.antigo);
                ok(&mut l.s, "usuario_juntar", d);
            });
            trocar(&mut l.s.banco, &mut l.outro, linhas_primeiro);
            let e = contas(&l.s.banco);
            assert!(e == contas(&l.outro));
            let (fica, senha) =
                if e.vinculos.contains_key(&l.antigo) { (l.atual.clone(), NOVA) } else { (l.antigo.clone(), VOLTOU) };
            for _ in 0..2 {
                assert_eq!(entrar(&mut l.s, &fica, senha)["usuario"]["gerente"], true, "ela nos dois: {ela_nos_dois}");
                std::mem::swap(&mut l.s.banco, &mut l.outro);
            }
        }
    }

    /// Os dois caixas juntam os mesmos cadastros para o mesmo lado: nada é desfeito, e a janela dos dois recebe a confirmação.
    #[test]
    fn juntar_o_mesmo_par_nos_dois_caixas_confirma_nos_dois() {
        let mut l = dois_cadastros([true, true]);
        let um = junta_com_a_ana(&mut l, "gerente", NOVA);
        let dois = l.no_outro(|l| junta_com_a_ana(l, "gerente", NOVA));
        assert_eq!(um.0, dois.0);
        trocar(&mut l.s.banco, &mut l.outro, false);
        assert!(l.fica(false));
        for _ in 0..2 {
            for r in [&um.1, &dois.1] {
                let agora = ok(&mut l.s, "usuario_retirada_estado", json!({"eventos":r["eventos"]}));
                assert_eq!(agora["anulada"], false, "{agora}");
            }
            std::mem::swap(&mut l.s.banco, &mut l.outro);
        }
    }

    /// A promoção veio depois da nova senha de caixa, mas não a conhecia. Recusá-la não troca a senha de quem ficou.
    #[test]
    fn manter_como_caixa_nao_adota_a_senha_da_promocao_recusada_ao_juntar() {
        let mut l = dois_cadastros([false, false]);
        let antigo = l.antigo.clone();
        muda_a_senha(&l.outro, &antigo, BIA, ANTIGA);
        promover(&mut l.s, &antigo, "Maria", VOLTOU);
        trocar(&mut l.s.banco, &mut l.outro, false);
        assert!(pede_confirmacao(&l.s.banco, &antigo));
        ok(&mut l.s, "usuario_retirar_gerencia", json!({"id":antigo,"destino":"manter_caixa","senha":ANA}));
        assert_eq!(junta_com_a_ana(&mut l, "caixa", "").0, antigo);
        trocar(&mut l.s.banco, &mut l.outro, true);
        for _ in 0..2 {
            assert_eq!(entrar(&mut l.s, &antigo, ANTIGA)["usuario"]["gerente"], false);
            assert_eq!(erro(&mut l.s, "entrar", json!({"id":antigo,"senha":VOLTOU})).1, "Senha errada.");
            std::mem::swap(&mut l.s.banco, &mut l.outro);
        }
    }

    /// O cadastro antigo deixa ou perde a gerência depois de o atual existir. A senha dele não mudou: o atual, com a senha mais
    /// recente, é o que fica, e a senha que a pessoa usa todo dia continua entrando.
    #[test]
    fn juntar_depois_de_rebaixar_o_antigo_mantem_a_senha_mais_recente() {
        for (como, cargo) in
            ["passar para caixa", "deixar", "manter caixa"].into_iter().flat_map(|c| [(c, "gerente"), (c, "caixa")])
        {
            let caso = format!("{como}, {cargo}");
            let mut l = dois_cadastros([como != "manter caixa", true]);
            let (ana, antigo) = (l.ana.clone(), l.antigo.clone());
            match como {
                "passar para caixa" => {
                    ok(&mut l.s, "usuario_retirar_gerencia", json!({"id":antigo,"destino":"caixa","senha":ANA}));
                }
                "deixar" => {
                    entrar(&mut l.s, &antigo, BIA);
                    ok(&mut l.s, "conta_deixar_de_ser_gerente", json!({"senha":BIA}));
                    entrar(&mut l.s, &ana, ANA);
                }
                _ => {
                    // Promovido num caixa enquanto o outro trocava a senha de caixa dele. A Ana decide que continua caixa, e
                    // só depois a Maria troca a senha do cadastro atual.
                    muda_a_senha(&l.outro, &antigo, BIA, ANTIGA);
                    promover(&mut l.s, &antigo, "Maria", VOLTOU);
                    trocar(&mut l.s.banco, &mut l.outro, false);
                    let atual = l.atual.clone();
                    muda_a_senha(&l.s.banco, &atual, NOVA, DEPOIS);
                    l.senha = DEPOIS;
                    ok(&mut l.s, "usuario_retirar_gerencia", json!({"id":antigo,"destino":"manter_caixa","senha":ANA}));
                }
            }
            assert!(!e_gerente(&l.s.banco, &antigo), "{caso}: a pré-condição");
            let d = l.pedido(cargo);
            ok(&mut l.s, "usuario_juntar", d);
            assert_eq!(l.fica(cargo == "caixa"), cargo == "gerente", "{caso}");
            let (atual, senha) = (l.atual.clone(), l.senha);
            for _ in 0..2 {
                assert_eq!(entrar(&mut l.s, &atual, senha)["usuario"]["gerente"], cargo == "gerente", "{caso}");
                std::mem::swap(&mut l.s.banco, &mut l.outro);
            }
        }
    }

    /// Ao deixar a gerência, a dev.3 pedia uma senha de caixa nova. Essa, sim, é a mais recente.
    #[test]
    fn juntar_com_a_senha_criada_ao_deixar_a_gerencia_na_dev3() {
        let mut l = dois_cadastros([true, true]);
        // A hora da saída só vai até o segundo.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        chega_a_saida(&l.s, &l.antigo, BIA, Some(ANTIGA));
        let (principal, _) = junta_com_a_ana(&mut l, "caixa", "");
        assert_eq!(principal, l.antigo);
        assert!(acao::senha_de_caixa_confere(&l.s.banco.conn, &principal, ANTIGA).unwrap());
    }

    /// Como na dev.3: quem perdia a senha ganhava uma conta nova num cadastro novo, com o nome, e o de antes virava "Nome
    /// (antiga)". Devolve o cadastro novo.
    fn substitui_como_na_dev3(s: &Servico, ana: &str, antigo: &str, senha: &str, quando: &str) -> String {
        let c = &s.banco.conn;
        let ac = acao::abrir(c, ANA, Quem::SoDoUsuario(ana)).unwrap();
        let antiga = guardado::contas(c, &ac.raiz).unwrap().conta_da_senha(antigo).unwrap();
        let nomes = usuarios::NomesDasContas::default();
        let nome = usuarios::buscar(c, antigo).unwrap().nome;
        usuarios::marcar_antiga(c, antigo, &nomes).unwrap();
        let nova = usuarios::criar_gerente_da_beta(c, &s.banco.dispositivo, &nome, senha, true, &nomes).unwrap().id;
        acao::conta_como_na_dev3(c, &ac, &nova, senha, quando, antiga);
        nova
    }

    /// O cadastro "Maria (antiga)", da dev.3, com a conta trocada por outra, num banco já atualizado. O novo é o `atual`.
    fn maria_antiga() -> Loja {
        maria_antiga_em(&crate::tempo::agora())
    }

    /// A mesma, com a conta nova criada em `quando`, pelo relógio do caixa que a criou.
    fn maria_antiga_em(quando: &str) -> Loja {
        let (mut s, mut outro, ana) = dois_caixas();
        let antigo = operador(&mut s, "Maria");
        promover(&mut s, &antigo, "Maria", BIA);
        let atual = substitui_como_na_dev3(&s, &ana, &antigo, NOVA, quando);
        trocar(&mut s.banco, &mut outro, false);
        let l = Loja { s, outro, ana, antigo, atual, senha: NOVA };
        for b in [&l.s.banco, &l.outro] {
            assert_eq!(usuarios::buscar(&b.conn, &l.antigo).unwrap().nome, "Maria (antiga)");
            assert!(e_gerente(b, &l.antigo) && e_gerente(b, &l.atual), "a pré-condição");
        }
        l
    }

    /// Um gerente pode passar o cadastro "(antiga)" para caixa ou excluí-lo. O novo não muda.
    #[test]
    fn o_cadastro_antigo_da_dev3_pode_ser_rebaixado_e_excluido() {
        for destino in ["caixa", "excluir"] {
            let mut l = maria_antiga();
            let (ana, antigo, atual) = (l.ana.clone(), l.antigo.clone(), l.atual.clone());
            // Antes, a entrada por ele diz o que aconteceu.
            let (campo, texto) = erro(&mut l.s, "entrar", json!({"id":antigo,"senha":BIA}));
            assert_eq!((campo.as_str(), texto.as_str()), ("senha", acao::TEXTO_CONTA_TROCADA));
            assert_eq!(falhas(&l.s, &antigo), 0, "não conta como senha errada");
            let r = chamar(&mut l.s, "usuario_retirar_gerencia", json!({"id":antigo,"destino":destino,"senha":ANA}));
            assert_eq!(r["ok"], true, "{destino}: {r}");
            trocar(&mut l.s.banco, &mut l.outro, destino == "caixa");
            assert!(contas(&l.s.banco) == contas(&l.outro));
            for b in [&l.s.banco, &l.outro] {
                let u = usuarios::buscar(&b.conn, &antigo).unwrap();
                assert_eq!((u.gerente, u.ativo), (false, destino == "caixa"));
                assert!(abre(b, &atual, NOVA) && abre(b, &ana, ANA));
                assert!(!abre(b, &antigo, BIA));
            }
            if destino == "caixa" {
                // Como caixa, ele entra assim que um gerente define a senha.
                assert_eq!(
                    erro(&mut l.s, "entrar", json!({"id":antigo,"senha":BIA})).1,
                    acao::TEXTO_SENHA_AINDA_NAO_VALE
                );
                let d = json!({"id":antigo,"nome":"Maria (antiga)","ativo":true,"senha":DEPOIS,"senha2":DEPOIS});
                ok(&mut l.s, "usuario_salvar", d);
                trocar(&mut l.s.banco, &mut l.outro, true);
                for _ in 0..2 {
                    assert_eq!(entrar(&mut l.s, &antigo, DEPOIS)["usuario"]["gerente"], false);
                    std::mem::swap(&mut l.s.banco, &mut l.outro);
                }
            }
        }
    }

    /// Juntar o "(antiga)" ao novo: fica sempre o novo, com a senha dele, seja ele gerente ou já caixa. Vale também se o relógio
    /// do caixa que criou o novo estava uma hora atrasado.
    #[test]
    fn o_cadastro_antigo_da_dev3_pode_ser_junto_ao_novo() {
        let agora = time::OffsetDateTime::now_utc().replace_nanosecond(0).unwrap();
        let hora =
            |h: i64| (agora - time::Duration::hours(h)).format(&time::format_description::well_known::Rfc3339).unwrap();
        let casos = [(false, "gerente"), (true, "gerente"), (true, "caixa")];
        for (atraso, (novo_e_caixa, cargo)) in [0, 1].into_iter().flat_map(|h| casos.map(|c| (h, c))) {
            let mut l = maria_antiga_em(&hora(atraso));
            let (ana, atual) = (l.ana.clone(), l.atual.clone());
            if novo_e_caixa {
                ok(&mut l.s, "usuario_retirar_gerencia", json!({"id":atual,"destino":"caixa","senha":ANA}));
            }
            assert_eq!(junta_com_a_ana(&mut l, cargo, NOVA).0, atual, "{cargo}: o antigo nunca é o que fica");
            trocar(&mut l.s.banco, &mut l.outro, false);
            assert!(contas(&l.s.banco) == contas(&l.outro));
            for _ in 0..2 {
                assert!(!usuarios::buscar(&l.s.banco.conn, &l.antigo).unwrap().ativo);
                assert_eq!(entrar(&mut l.s, &atual, NOVA)["usuario"]["gerente"], cargo == "gerente");
                entrar(&mut l.s, &ana, ANA);
                std::mem::swap(&mut l.s.banco, &mut l.outro);
            }
        }
    }

    /// Num caixa, a Maria junta os cadastros. No outro, sem rede, ela trocou a senha: vale a última, nos dois.
    #[test]
    fn a_senha_trocada_em_outro_caixa_durante_a_juncao_vale() {
        const TROCADA: &str = "ladeira-3131";
        let mut l = duas_marias(false, false, Atual::Gerente);
        let atual = l.atual.clone();
        muda_a_senha(&l.outro, &atual, NOVA, TROCADA);
        let d = l.pedido("gerente");
        let d = l.confirmada_por_ela(d);
        ok(&mut l.s, "usuario_juntar", d);
        l.senha = TROCADA;
        assert!(l.fica(true));
        for _ in 0..2 {
            assert_eq!(entrar(&mut l.s, &atual, TROCADA)["senhaNovaNaoValeu"], Value::Null);
            assert_eq!(erro(&mut l.s, "entrar", json!({"id":atual,"senha":NOVA})).1, "Senha errada.");
            std::mem::swap(&mut l.s.banco, &mut l.outro);
        }
    }

    /// A pessoa fica com uma senha só. Se o código de recuperação de um dos cadastros deixou de valer, a resposta diz.
    #[test]
    fn juntar_diz_que_o_codigo_antigo_nao_vale_mais() {
        for (gerentes, com_codigo) in [
            ([true, true], [false, false]),
            ([true, true], [false, true]),
            ([true, true], [true, false]),
            ([true, true], [true, true]),
            ([true, false], [true, false]),
            ([true, false], [false, false]),
        ] {
            let mut l = dois_cadastros(gerentes);
            let (ana, antigo, atual) = (l.ana.clone(), l.antigo.clone(), l.atual.clone());
            for (id, senha, tem) in [(&antigo, BIA, com_codigo[0]), (&atual, NOVA, com_codigo[1])] {
                if tem {
                    ok(&mut l.s, "entrar", json!({"id":id,"senha":senha,"mostraCodigo":true}));
                }
            }
            entrar(&mut l.s, &ana, ANA);
            let nome = usuarios::buscar(&l.s.banco.conn, &atual).unwrap().nome;
            let (principal, r) = junta_com_a_ana(&mut l, "gerente", NOVA);
            assert_eq!(principal, atual);
            let aviso = r["avisoDoCodigo"].as_str().unwrap_or_default();
            let caso = format!("{gerentes:?}, {com_codigo:?}: {aviso}");
            match com_codigo {
                [false, _] => assert!(r["avisoDoCodigo"].is_null(), "{caso}"),
                [true, false] => assert!(aviso.contains("deixou de valer") && aviso.contains(&nome), "{caso}"),
                [true, true] => assert!(aviso.contains("dois códigos") && aviso.contains(&nome), "{caso}"),
            }
        }
    }
}
