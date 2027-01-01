//! A autorização da janela não concede escrita nem renova o prazo ao pesquisar.
//! As referências fracas deixam de valer ao encerrar o acesso, mesmo com uma
//! resposta aguardando a vez no leitor.
use super::*;
use std::sync::Weak;

pub(super) struct Autorizacao {
    sessao: Weak<()>,
    consulta: Option<(AutorDaLiberacao, Instant, Weak<()>)>,
    olho: Option<olho::RevelacaoInicio>,
}

impl Servico {
    pub(super) fn acesso_do_inicio(&self, sessao: &Sessao) -> Autorizacao {
        let consulta = self.liberacoes.iter().find_map(|l| match l {
            Liberacao::Consulta { autor, usuario_id, acao: "financeiro", ate, vigencia }
                if usuario_id == &sessao.usuario_id =>
            {
                Some((autor.clone(), *ate, Arc::downgrade(vigencia)))
            }
            _ => None,
        });
        Autorizacao { sessao: Arc::downgrade(&self.sessao_inicio), consulta, olho: self.revelacao_do_inicio(sessao) }
    }
}

impl Autorizacao {
    fn conferir(&self, conn: &rusqlite::Connection, sessao: &Sessao, financeiro: bool) -> Resultado<()> {
        if self.sessao.strong_count() == 0
            || !usuarios::buscar(conn, &sessao.usuario_id)?.ativo
            || (sessao.gerente && !sessao.gerente_vigente(conn)?)
        {
            return Err(Erro::validacao("A sessão da busca mudou."));
        }
        if financeiro && !pode_sem_senha(conn, "financeiro", sessao)? {
            let Some((autor, ate, vigencia)) = self.consulta.as_ref() else {
                return Err(erro_so_do_gerente("financeiro"));
            };
            if vigencia.strong_count() == 0 || Instant::now() >= *ate || !autor.vigente(conn)? {
                return Err(erro_so_do_gerente("financeiro"));
            }
        }
        Ok(())
    }

    pub(super) fn executar(
        &self,
        sessao: &Sessao,
        comando: &Comando,
        p: &mut Pedido<'_>,
        dados: Value,
    ) -> Resultado<Value> {
        let financeiro = matches!(dados["lista"].as_str(), Some("pagar" | "cheques"));
        self.conferir(p.conn, sessao, financeiro)?;
        let geracao = dados["olho"].as_u64();
        let revelar = |conn: &rusqlite::Connection| match (&self.olho, geracao) {
            (Some(r), Some(g)) => r.vale(conn, g),
            _ => Ok(false),
        };
        p.financeiro_visivel = financeiro && dados["oculto"] == false && revelar(p.conn)?;
        let resposta = (comando.funcao)(p, dados)?;
        self.conferir(p.conn, sessao, financeiro)?;
        if p.financeiro_visivel && !revelar(p.conn)? {
            return Err(Erro::validacao("Os dados foram cobertos."));
        }
        Ok(resposta)
    }
}
