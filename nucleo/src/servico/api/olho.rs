// T121. O olho não concede consultas nem autoriza gravações.
use super::*;
use std::collections::BTreeSet;
use std::sync::Mutex;

const PRAZO: Duration = Duration::from_secs(15);

/// Somente a janela registra atividade. Não há acesso ao banco nem ao texto digitado.
#[derive(Default)]
pub struct AtividadeNaJanela(Mutex<Option<Instant>>);

impl AtividadeNaJanela {
    fn restante(&self, agora: Instant, renovar: bool) -> Duration {
        let mut fim = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(ate) = *fim else { return Duration::ZERO };
        if agora >= ate {
            *fim = None;
            return Duration::ZERO;
        }
        if renovar {
            *fim = Some(agora + PRAZO);
            PRAZO
        } else {
            ate.duration_since(agora)
        }
    }

    pub fn tecla_ou_mouse(&self) {
        self.restante(Instant::now(), true);
    }

    pub fn restante_ms(&self) -> i32 {
        let tempo = self.restante(Instant::now(), false);
        tempo.as_nanos().div_ceil(1_000_000) as i32
    }

    fn autorizar(&self, agora: Instant) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(agora + PRAZO);
    }

    pub fn cobrir(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

#[derive(Default)]
pub(super) struct Olho {
    pub(super) atividade: Arc<AtividadeNaJanela>,
    abertura: Option<Abertura>,
}

struct Abertura {
    vigencia_inicio: Arc<()>,
    identidade: Arc<()>,
    sessao: Arc<()>,
    gerente: bool,
    geracao: u64,
    autor: Option<AutorDaLiberacao>,
    auditados: BTreeSet<(String, String)>,
    protegidos: Vec<&'static str>,
}

#[derive(Deserialize)]
pub(super) struct PedidoOlho {
    operacao: String,
    geracao: u64,
    #[serde(default)]
    tela: String,
    #[serde(default)]
    grupos: Vec<String>,
}

const GRUPOS: [&str; 4] = ["custos_ficha", "financeiro", "resultados", "comissao"];

// Não aceitar títulos livres na auditoria. Um título pode conter nome, código ou valor.
fn grupos_da_tela(tela: &str) -> &'static [&'static str] {
    match tela {
        "peca" | "servico" => &["custos_ficha", "comissao"],
        "financeiro/pagar"
        | "financeiro/contas"
        | "financeiro/cheques"
        | "financeiro/fluxo"
        | "financeiro/comissoes"
        | "inicio" => &["financeiro"],
        "painel/resumo" => &["resultados", "financeiro"],
        "painel/dre"
        | "painel/pecas"
        | "painel/clientes"
        | "painel/fornecedores"
        | "painel/pagamentos"
        | "estoque/comprar"
        | "estoque/parados"
        | "estoque/vendidos"
        | "configuracoes/tabelas"
        | "compra"
        | "compras"
        | "xml" => &["resultados"],
        "configuracoes/comissao" | "caixa" => &["comissao"],
        "configuracoes/historico" => &GRUPOS,
        _ => &[],
    }
}

fn protegidos(conn: &rusqlite::Connection) -> Resultado<Vec<&'static str>> {
    let livres = acoes_livres(conn)?;
    Ok(GRUPOS
        .into_iter()
        .filter(|g| {
            !livres.iter().any(|a| a == g) || (*g == "comissao" && !livres.iter().any(|a| a == "configuracoes"))
        })
        .collect())
}

/// Apenas a abertura já conferida para o Financeiro no Início.
/// A tarefa de leitura não recebe a senha nem marca grupos como revelados.
pub(super) struct RevelacaoInicio {
    geracao: u64,
    vigencia: std::sync::Weak<()>,
    atividade: Arc<AtividadeNaJanela>,
    autor: Option<AutorDaLiberacao>,
    protegidos: Vec<&'static str>,
}

impl RevelacaoInicio {
    pub(super) fn vale(&self, conn: &rusqlite::Connection, geracao: u64) -> Resultado<bool> {
        if geracao != self.geracao || self.vigencia.strong_count() == 0 || self.protegidos != protegidos(conn)? {
            return Ok(false);
        }
        if !self.protegidos.contains(&"financeiro") {
            return Ok(true);
        }
        let Some(autor) = &self.autor else { return Ok(false) };
        Ok(autor.vigente(conn)? && self.atividade.restante_ms() > 0)
    }
}

impl Servico {
    pub(super) fn revelacao_do_inicio(&self, sessao: &Sessao) -> Option<RevelacaoInicio> {
        let a = self.olho.abertura.as_ref()?;
        if !self.mesma_abertura(a.geracao, sessao)
            || (a.protegidos.contains(&"financeiro")
                && !a.auditados.contains(&("inicio".to_owned(), "financeiro".to_owned())))
        {
            return None;
        }
        Some(RevelacaoInicio {
            geracao: a.geracao,
            vigencia: Arc::downgrade(&a.vigencia_inicio),
            atividade: self.olho.atividade.clone(),
            autor: a.autor.clone(),
            protegidos: a.protegidos.clone(),
        })
    }
}

impl Servico {
    pub fn atividade_na_janela(&self) -> std::sync::Weak<AtividadeNaJanela> {
        Arc::downgrade(&self.olho.atividade)
    }

    pub(super) fn mesma_abertura(&self, geracao: u64, sessao: &Sessao) -> bool {
        self.olho.abertura.as_ref().is_some_and(|a| {
            a.geracao == geracao && Arc::ptr_eq(&a.sessao, &self.identidade_sessao) && a.gerente == sessao.gerente
        })
    }

    pub(super) fn fechar_olho(&mut self) {
        self.olho.atividade.cobrir();
        self.olho.abertura = None;
    }

    pub(super) fn autorizar_olho(&mut self, geracao: u64, sessao: &Sessao, autor: AutorDaLiberacao) {
        if self.mesma_abertura(geracao, sessao) {
            if let Some(a) = &mut self.olho.abertura {
                a.identidade = Arc::new(());
                a.vigencia_inicio = Arc::new(());
                a.autor = Some(autor);
                a.auditados.clear();
                self.olho.atividade.autorizar(Instant::now());
            }
        }
    }

    fn gerente_do_olho(&self) -> Option<&AutorDaLiberacao> {
        let a = self.olho.abertura.as_ref()?;
        if self.olho.atividade.restante_ms() == 0 || !Arc::ptr_eq(&a.sessao, &self.identidade_sessao) {
            return None;
        }
        a.autor.as_ref().filter(|autor| autor.vigente(&self.banco.conn).unwrap_or(false))
    }

    pub(super) fn estado_do_olho(&mut self, sessao: &Sessao, pedido: PedidoOlho) -> Resultado<Value> {
        let PedidoOlho { operacao, geracao, tela, grupos } = pedido;
        let fechada = || json!({ "protegidos": GRUPOS, "liberados": [], "autorizado": false });
        if geracao == 0 {
            return Ok(fechada());
        }
        match operacao.as_str() {
            "abrir" => {
                self.fechar_olho();
                self.olho.abertura = Some(Abertura {
                    vigencia_inicio: Arc::new(()),
                    identidade: Arc::new(()),
                    sessao: self.identidade_sessao.clone(),
                    gerente: sessao.gerente,
                    geracao,
                    autor: None,
                    auditados: BTreeSet::new(),
                    protegidos: protegidos(&self.banco.conn)?,
                });
            }
            "fechar" => {
                if self.mesma_abertura(geracao, sessao) {
                    self.fechar_olho();
                }
                return Ok(fechada());
            }
            "mostrar" if self.mesma_abertura(geracao, sessao) => {}
            _ => return Ok(fechada()),
        }
        let restritos = protegidos(&self.banco.conn)?;
        if let Some(a) = self.olho.abertura.as_mut() {
            if a.protegidos != restritos {
                self.olho.atividade.cobrir();
                a.autor = None;
                a.protegidos.clone_from(&restritos);
                a.vigencia_inicio = Arc::new(());
                a.auditados.clear();
            }
        }
        let autor = self.gerente_do_olho().cloned();
        if autor.is_none() {
            self.olho.atividade.cobrir();
        }
        let mut liberados = Vec::new();
        let mut novos = BTreeSet::new();
        for &grupo in grupos_da_tela(&tela) {
            if !grupos.iter().any(|g| g == grupo) {
                continue;
            }
            let protegido = restritos.contains(&grupo);
            if protegido && autor.is_none() {
                continue;
            }
            let (mut p, conn) = self.permissoes(sessao);
            // No Caixa a comissão própria já está na consulta. O resumo e o
            // impresso filtram outras pessoas separadamente por caixa_comissoes.
            // O resumo só inclui A pagar com a mesma permissão de painel_resumo.
            let acesso = match (tela.as_str(), grupo) {
                // A ficha já traz a taxa do item. Revelá-la não libera a lista
                // de vendedores nem a alteração da taxa.
                ("caixa" | "peca" | "servico", "comissao") => true,
                ("painel/resumo", "financeiro") => pode_sem_senha(conn, grupo, sessao)?,
                _ => p.pode_consultar(conn, grupo, false)?,
            };
            if !acesso {
                continue;
            }
            if protegido {
                let par = (tela.clone(), grupo.to_owned());
                if !self.olho.abertura.as_ref().is_some_and(|a| a.auditados.contains(&par)) {
                    novos.insert(par);
                }
            }
            liberados.push(grupo);
        }
        if let Some(gerente) = autor.as_ref().filter(|_| !novos.is_empty()) {
            let tx = self.banco.conn.transaction()?;
            let nome = usuarios::buscar(&tx, &gerente.id)?.nome;
            for (tela, grupo) in &novos {
                auditoria::registrar(
                    &tx,
                    &self.banco.dispositivo,
                    Some(&sessao.usuario_id),
                    "olho.revelar",
                    "usuario",
                    &gerente.id,
                    &[format!("{} autorizou {} a ver {grupo} em {tela}", nome, sessao.nome)],
                )?;
            }
            if self.olho.atividade.restante_ms() == 0 || !gerente.vigente(&tx)? {
                return Ok(fechada());
            }
            tx.commit()?;
            if let Some(a) = &mut self.olho.abertura {
                a.auditados.extend(novos);
            }
        }
        Ok(json!({"protegidos": restritos, "liberados": liberados, "autorizado": autor.is_some()}))
    }

    // A senha pode ser aceita de novo até na mesma abertura. A prévia anterior
    // não pode ser enviada com a autorização nova.
    pub(super) fn vinculo_do_olho(&self, tipo: &str) -> Option<Arc<()>> {
        if !matches!(tipo, "dre" | "caixa" | "lista_compra") {
            return None;
        }
        let a = self.olho.abertura.as_ref()?;
        a.autor.as_ref().map(|_| a.identidade.clone())
    }

    pub(super) fn financeiro_visivel(&self) -> Resultado<bool> {
        Ok(self.olho.abertura.as_ref().is_some_and(|a| Arc::ptr_eq(&a.sessao, &self.identidade_sessao))
            && self.impressao_revelada("financeiro")?)
    }

    pub(super) fn impressao_revelada(&self, grupo: &str) -> Resultado<bool> {
        let restritos = protegidos(&self.banco.conn)?;
        if !restritos.contains(&grupo) {
            return Ok(true);
        }
        Ok(self.gerente_do_olho().is_some()
            && self
                .olho
                .abertura
                .as_ref()
                .is_some_and(|a| a.protegidos == restritos && a.auditados.iter().any(|(_, g)| g == grupo)))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn t121_falha_na_segunda_auditoria_nao_libera_nem_registra_pela_metade() {
        let mut s = Servico::em_memoria().unwrap();
        let chamar = |s: &mut Servico, comando: &str, dados: Value| -> Value {
            serde_json::from_str(&s.chamar(comando, &dados.to_string())).unwrap()
        };
        let senha = "balcao-azul-2026";
        let inicio = json!({"loja":"Loja de teste","caixa":"Teste","nome":"Ana","senha":senha,"senha2":senha});
        assert_eq!(chamar(&mut s, "configurar_inicio", inicio)["ok"], true);
        let acoes = json!({"acoes":{"financeiro":true,"resultados":true},"senha":senha});
        assert_eq!(chamar(&mut s, "gerente_salvar", acoes)["ok"], true);
        let pedido =
            |op| json!({"operacao":op,"geracao":1,"tela":"painel/resumo","grupos":["financeiro","resultados"]});
        assert_eq!(chamar(&mut s, "olho_privacidade", pedido("abrir"))["ok"], true);
        let liberar = json!({"acao":"olho","olho":1,"senha":senha});
        assert_eq!(chamar(&mut s, "gerente_liberar", liberar)["ok"], true);
        // O gatilho existe só nesta conexão de teste. A transação deve voltar inteira.
        s.banco
            .conn
            .execute_batch(
                "CREATE TEMP TRIGGER falha_da_segunda BEFORE INSERT ON auditoria
             WHEN NEW.acao='olho.revelar' AND EXISTS(SELECT 1 FROM auditoria WHERE acao='olho.revelar')
             BEGIN SELECT RAISE(ABORT,'falha simulada'); END;",
            )
            .unwrap();
        let r = chamar(&mut s, "olho_privacidade", pedido("mostrar"));
        assert_eq!(r["ok"], false, "{r}");
        assert!(r["dados"]["liberados"].is_null());
        assert!(!s.impressao_revelada("financeiro").unwrap());
        assert!(!s.impressao_revelada("resultados").unwrap());
        let registros = |s: &Servico| -> i64 {
            s.banco
                .conn
                .query_row("SELECT count(*) FROM auditoria WHERE acao='olho.revelar'", [], |linha| linha.get(0))
                .unwrap()
        };
        assert_eq!(registros(&s), 0);
        // Sem a falha simulada, o mesmo pedido precisa conseguir registrar os dois grupos.
        s.banco.conn.execute_batch("DROP TRIGGER temp.falha_da_segunda").unwrap();
        let repetido = chamar(&mut s, "olho_privacidade", pedido("mostrar"));
        assert_eq!(repetido["ok"], true, "{repetido}");
        assert_eq!(repetido["dados"]["liberados"], json!(["resultados", "financeiro"]));
        assert_eq!(registros(&s), 2);
        assert_eq!(chamar(&mut s, "olho_privacidade", pedido("fechar"))["ok"], true);
    }

    #[test]
    fn atividade_real_so_renova_antes_do_prazo() {
        let atividade = AtividadeNaJanela::default();
        let t = Instant::now();
        let seg = Duration::from_secs;
        let ms = Duration::from_millis;
        assert_eq!(atividade.restante(t, true), Duration::ZERO);
        atividade.autorizar(t);
        assert_eq!(atividade.restante(t + seg(10), false), seg(5));
        assert_eq!(atividade.restante(t + ms(14999), false), ms(1));
        assert_eq!(atividade.restante(t + seg(15), true), Duration::ZERO);
        assert_eq!(atividade.restante(t + seg(16), true), Duration::ZERO);
        atividade.autorizar(t);
        assert_eq!(atividade.restante(t + ms(14999), true), PRAZO);
        assert_eq!(atividade.restante(t + seg(15), false), ms(14999));
        atividade.cobrir();
        assert_eq!(atividade.restante(t + seg(16), true), Duration::ZERO);
    }
}
