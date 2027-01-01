//! 0.9.20: a mesma pessoa com mais de um cadastro, em caixas que ficam um tempo sem rede. O sorteio repete, com sementes
//! fixas, o que os gerentes fazem nas telas e confere, no fim, as regras que nenhuma ordem de chegada pode quebrar.

use super::testes_saida::{chamar, montar, ANA};
use super::testes_substituta::{acertar_os_nomes, chegam_as_contas};
use super::*;
use crate::troca::protocolo4::acao::{self, Quem};
use crate::troca::protocolo4::contas::EstadoDasContas;
use crate::troca::protocolo4::{formato, guardado};
use std::collections::BTreeSet;

/// Um sorteio simples e igual em toda máquina (splitmix64).
struct Sorte(u64);

impl Sorte {
    fn ate(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    fn em_cem(&mut self, n: usize) -> bool {
        self.ate(100) < n
    }

    fn um<T: Clone>(&mut self, lista: &[T]) -> Option<T> {
        (!lista.is_empty()).then(|| lista[self.ate(lista.len())].clone())
    }
}

#[derive(Clone, Debug)]
enum Fato {
    /// Virou gerente, com uma senha nova.
    Promover { quem: String },
    /// Outro gerente tirou a gerência. `excluir`: e o acesso à loja.
    Retirar { autor: String, quem: String, excluir: bool },
    /// A própria pessoa deixou a gerência. `sair`: e a loja.
    Deixar { quem: String, sair: bool },
    /// Um gerente desligou o cadastro de um caixa.
    Desligar { quem: String },
    /// Um gerente deu outra senha a um caixa.
    SenhaDeCaixa { quem: String },
    /// O próprio gerente trocou a senha dele.
    SenhaDeGerente { quem: String },
    /// Os dois cadastros são da mesma pessoa, que termina como gerente ou como caixa. `antes`: havia gerente nos dois.
    /// `escolha`: só um era de gerente. `taxa`: a de comissão, se foi preciso escolher.
    Juntar {
        autor: String,
        quem: String,
        outro: String,
        antes: bool,
        gerente: bool,
        escolha: bool,
        taxa: Option<String>,
    },
}

impl Fato {
    fn quem(&self) -> &String {
        match self {
            Fato::Promover { quem }
            | Fato::Retirar { quem, .. }
            | Fato::Deixar { quem, .. }
            | Fato::Desligar { quem }
            | Fato::SenhaDeCaixa { quem }
            | Fato::SenhaDeGerente { quem }
            | Fato::Juntar { quem, .. } => quem,
        }
    }

    /// Diz que a pessoa é gerente.
    fn da_a_gerencia(&self) -> bool {
        matches!(self, Fato::Promover { .. } | Fato::Juntar { gerente: true, .. })
    }

    /// Tira a gerência: (quem tirou, também o acesso à loja).
    fn tira_a_gerencia(&self) -> Option<(&String, bool)> {
        match self {
            Fato::Retirar { autor, excluir, .. } => Some((autor, *excluir)),
            Fato::Deixar { quem, sair } => Some((quem, *sair)),
            Fato::Juntar { autor, antes: true, gerente: false, .. } => Some((autor, false)),
            _ => None,
        }
    }
}

struct Feito {
    fato: Fato,
    caixa: usize,
    /// O que o caixa já sabia quando fez.
    sabia: BTreeSet<usize>,
    /// A pessoa já tinha pedido para sair, e a saída esperava a loja ter outro gerente.
    esperava: bool,
    /// O que a janela guarda para perguntar como ficou o pedido.
    eventos: Value,
}

#[derive(Clone)]
struct Senha {
    cadastro: String,
    texto: String,
    /// O fato que a criou. Nenhum: é a do começo.
    fato: Option<usize>,
}

struct Pessoa {
    nome: &'static str,
    cadastros: Vec<String>,
    /// Na ordem em que foram criadas.
    senhas: Vec<Senha>,
}

/// O que não pode acontecer, com o nome do caso.
type Falha = (&'static str, String);

type SenhaLembrada = (Option<Vec<String>>, String);

struct Loja {
    caixas: Vec<Servico>,
    sabe: Vec<BTreeSet<usize>>,
    pessoas: Vec<Pessoa>,
    feitos: Vec<Feito>,
    /// Até onde cada caixa já mandou as alterações dele a cada outro.
    entregue: std::collections::BTreeMap<(usize, usize), i64>,
    /// O que o modelo já tinha: todos os caixas partem dele.
    modelo: i64,
    senhas: usize,
    /// A senha que abriu cada conta de gerente, por (o caixa, o cadastro), enquanto a conta e os cadeados dela são os mesmos.
    lembradas: std::collections::HashMap<(usize, String), SenhaLembrada>,
    /// As recusas, para saber se o sorteio está pedindo coisas que existem.
    recusas: Vec<String>,
}

/// A loja de onde todo sorteio parte: a Ana gerente e, para cada pessoa, três cadastros de caixa.
struct Modelo {
    caixas: Vec<Servico>,
    pasta: std::path::PathBuf,
    copia: rusqlite::Connection,
    dispositivos: Vec<String>,
    pessoas: Vec<(&'static str, Vec<(String, String)>)>,
}

const NOMES: [&str; 4] = ["Ana", "Bia", "Caio", "Dora"];
const CADASTROS: usize = 3;

fn copiar(de: &rusqlite::Connection, para: &mut rusqlite::Connection) {
    let copia = rusqlite::backup::Backup::new(de, para).unwrap();
    copia.run_to_completion(1000, std::time::Duration::ZERO, None).unwrap();
}

impl Modelo {
    fn novo() -> Modelo {
        let pasta = std::env::temp_dir().join(format!("rustinho-sorteio-{}", crate::tempo::novo_id()));
        let abrir = |n: usize| Servico::abrir_para_teste(&pasta.join(format!("{n}/rustinho.db")), false).unwrap();
        let (um, ana) = montar(abrir(0));
        let mut caixas = vec![um, abrir(1), abrir(2)];
        super::juncao_usuarios::SEM_COPIA.set(true);
        let mut pessoas = Vec::new();
        for (p, nome) in NOMES.into_iter().enumerate() {
            let mut cadastros = Vec::new();
            for n in 0..CADASTROS {
                let b = &caixas[0].banco;
                let taxa = (1 + p * CADASTROS + n).to_string();
                if p == 0 && n == 0 {
                    usuarios::definir_comissao(&b.conn, &ana, &taxa).unwrap();
                    cadastros.push((ana.clone(), ANA.to_string()));
                    continue;
                }
                let senha = format!("inicio-{p}-{n}-azul");
                let u =
                    usuarios::criar(&b.conn, &b.dispositivo, &format!("{nome} cadastro {n}"), &senha, true).unwrap();
                // Como depois de dois caixas criarem o mesmo nome sem rede.
                let sql = "UPDATE usuario SET nome_origem=?2 WHERE id=?1";
                b.conn.execute(sql, [&u.id, nome]).unwrap();
                usuarios::definir_comissao(&b.conn, &u.id, &taxa).unwrap();
                cadastros.push((u.id, senha));
            }
            pessoas.push((nome, cadastros));
        }
        // O que a abertura do programa e o fim de cada troca deixam pronto.
        acertar_os_nomes(&caixas[0].banco);
        let estado = acao::estado_em_memoria(&caixas[0].banco.conn).unwrap().unwrap();
        guardado::refazer_usuarios(&caixas[0].banco.conn, &estado).unwrap();
        let mut copia = rusqlite::Connection::open_in_memory().unwrap();
        copiar(&caixas[0].banco.conn, &mut copia);
        let dispositivos = caixas.iter().map(|c| c.banco.dispositivo.clone()).collect();
        for c in &mut caixas {
            c.sessao = None;
        }
        Modelo { caixas, pasta, copia, dispositivos, pessoas }
    }

    /// A mesma loja de antes, nos três caixas.
    fn loja(&mut self) -> Loja {
        let mut caixas = std::mem::take(&mut self.caixas);
        for (s, dispositivo) in caixas.iter_mut().zip(&self.dispositivos) {
            s.sessao = None;
            copiar(&self.copia, &mut s.banco.conn);
            config::gravar(&s.banco.conn, "dispositivo_id", dispositivo).unwrap();
        }
        let pessoas = self
            .pessoas
            .iter()
            .map(|(nome, cadastros)| Pessoa {
                nome,
                cadastros: cadastros.iter().map(|(id, _)| id.clone()).collect(),
                senhas: cadastros
                    .iter()
                    .map(|(id, texto)| Senha { cadastro: id.clone(), texto: texto.clone(), fato: None })
                    .collect(),
            })
            .collect();
        let modelo = self.copia.query_row("SELECT MAX(seq) FROM alteracao", [], |l| l.get(0)).unwrap();
        Loja {
            sabe: vec![BTreeSet::new(); caixas.len()],
            caixas,
            pessoas,
            feitos: vec![],
            entregue: Default::default(),
            modelo,
            senhas: 0,
            lembradas: Default::default(),
            recusas: vec![],
        }
    }
}

impl Drop for Modelo {
    fn drop(&mut self) {
        self.caixas.clear();
        let _ = std::fs::remove_dir_all(&self.pasta);
    }
}

impl Loja {
    fn usuario(&self, k: usize, id: &str) -> usuarios::Usuario {
        usuarios::buscar(&self.caixas[k].banco.conn, id).unwrap()
    }

    /// A senha que abre a conta de gerente deste cadastro, neste caixa.
    fn senha_de_gerente(&mut self, k: usize, p: usize, id: &str) -> Option<String> {
        let conn = &self.caixas[k].banco.conn;
        let versao = acao::versoes_da_senha(conn, id).unwrap();
        let onde = (k, id.to_string());
        if let Some((_, senha)) = self.lembradas.get(&onde).filter(|(v, _)| *v == versao) {
            return Some(senha.clone());
        }
        let mut senhas = self.pessoas[p].senhas.iter().rev();
        let senha = senhas.find(|s| acao::abrir(conn, &s.texto, Quem::SoDoUsuario(id)).is_ok())?.texto.clone();
        self.lembradas.insert(onde, (versao, senha.clone()));
        Some(senha)
    }

    /// Os cadastros que entram neste caixa: (a pessoa, o cadastro, é gerente?).
    fn ativos(&self, k: usize) -> Vec<(usize, String, bool)> {
        let mut v = Vec::new();
        for (p, pessoa) in self.pessoas.iter().enumerate() {
            for id in &pessoa.cadastros {
                let u = self.usuario(k, id);
                if u.ativo {
                    v.push((p, id.clone(), u.gerente));
                }
            }
        }
        v
    }

    fn nova_senha(&mut self) -> String {
        self.senhas += 1;
        format!("farol-{:04}-verde", self.senhas)
    }

    /// O gerente `autor` entra no caixa `k` e faz o pedido. A recusa não muda nada.
    fn pedir(&mut self, k: usize, autor: &(usize, String), comando: &str, mut dados: Value) -> Option<Value> {
        let senha = self.senha_de_gerente(k, autor.0, &autor.1)?;
        let s = &mut self.caixas[k];
        if s.sessao.as_ref().is_none_or(|x| x.usuario_id != autor.1 || !x.gerente) {
            let r = chamar(s, "entrar", json!({"id":autor.1,"senha":senha}));
            assert_eq!(r["ok"], true, "o gerente ativo entra com a senha dele: {r}");
        }
        for campo in ["senha", "senha_gerente", "atual"] {
            if dados[campo] == "a do gerente" {
                dados[campo] = json!(senha);
            }
        }
        let r = chamar(s, comando, dados);
        if r["ok"] == true {
            return Some(r["dados"].clone());
        }
        self.recusas.push(format!("{comando}: {}", r["erro"].as_str().unwrap_or_default()));
        None
    }

    fn anotar(&mut self, k: usize, fato: Fato) {
        self.anotar_com(k, fato, Value::Null);
    }

    fn anotar_com(&mut self, k: usize, fato: Fato, eventos: Value) {
        let n = self.feitos.len();
        let e = self.estado(k);
        let conta = e.conta_da_senha(e.a_vista(fato.quem()));
        let esperava = conta.is_some_and(|c| e.saida_esperando(&c).is_some());
        self.feitos.push(Feito { fato, caixa: k, sabia: self.sabe[k].clone(), esperava, eventos });
        self.sabe[k].insert(n);
    }

    fn estado(&self, k: usize) -> std::sync::Arc<EstadoDasContas> {
        acao::estado_em_memoria(&self.caixas[k].banco.conn).unwrap().unwrap()
    }

    fn pendente(&self, k: usize, id: &str) -> bool {
        guardado::cargo_pendente(&self.caixas[k].banco.conn, &self.estado(k), id).unwrap().is_some()
    }

    /// A pessoa `alvo` criou esta senha, com o fato que vai ser anotado agora.
    fn guardar_senha(&mut self, alvo: &(usize, String), texto: String) {
        let senha = Senha { cadastro: alvo.1.clone(), texto, fato: Some(self.feitos.len()) };
        self.pessoas[alvo.0].senhas.push(senha);
    }

    /// Esta senha abre o cadastro neste caixa, como gerente ou como caixa?
    fn entra(&self, k: usize, u: &usuarios::Usuario, senha: &str) -> bool {
        let conn = &self.caixas[k].banco.conn;
        if u.gerente {
            acao::abrir(conn, senha, Quem::SoDoUsuario(&u.id)).is_ok()
        } else {
            acao::senha_de_caixa_confere(conn, &u.id, senha).unwrap()
        }
    }

    fn promover(&mut self, k: usize, autor: &(usize, String), alvo: &(usize, String)) {
        let senha = self.nova_senha();
        let nome = self.usuario(k, &alvo.1).nome;
        let d = json!({"id":alvo.1,"nome":nome,"ativo":true,"gerente":true,"senha":senha,"senha2":senha,
                       "senha_gerente":"a do gerente"});
        if self.pedir(k, autor, "usuario_salvar", d).is_some() {
            self.guardar_senha(alvo, senha);
            self.anotar(k, Fato::Promover { quem: alvo.1.clone() });
        }
    }

    fn retirar(&mut self, k: usize, autor: &(usize, String), alvo: &(usize, String), excluir: bool) {
        let d = json!({"id":alvo.1,"destino":if excluir { "excluir" } else { "caixa" },"senha":"a do gerente"});
        if let Some(r) = self.pedir(k, autor, "usuario_retirar_gerencia", d) {
            let fato = Fato::Retirar { autor: autor.1.clone(), quem: alvo.1.clone(), excluir };
            self.anotar_com(k, fato, r["eventos"].clone());
        }
    }

    fn deixar(&mut self, k: usize, quem: &(usize, String), sair: bool) {
        let comando = if sair { "conta_sair_da_loja" } else { "conta_deixar_de_ser_gerente" };
        if self.pedir(k, quem, comando, json!({"senha":"a do gerente"})).is_some() {
            self.anotar(k, Fato::Deixar { quem: quem.1.clone(), sair });
        }
    }

    fn desligar(&mut self, k: usize, autor: &(usize, String), alvo: &(usize, String)) {
        let nome = self.usuario(k, &alvo.1).nome;
        let d = json!({"id":alvo.1,"nome":nome,"ativo":false});
        if self.pedir(k, autor, "usuario_salvar", d).is_some() {
            self.anotar(k, Fato::Desligar { quem: alvo.1.clone() });
        }
    }

    fn trocar_senha(&mut self, k: usize, autor: &(usize, String), alvo: &(usize, String), gerente: bool) {
        let senha = self.nova_senha();
        let quem = alvo.1.clone();
        let feito = if gerente {
            let d = json!({"atual":"a do gerente","nova":senha,"nova2":senha});
            self.pedir(k, alvo, "senha_trocar", d).map(|_| Fato::SenhaDeGerente { quem })
        } else {
            let nome = self.usuario(k, &alvo.1).nome;
            let d = json!({"id":alvo.1,"nome":nome,"ativo":true,"senha":senha,"senha2":senha});
            self.pedir(k, autor, "usuario_salvar", d).map(|_| Fato::SenhaDeCaixa { quem })
        };
        if let Some(fato) = feito {
            self.guardar_senha(alvo, senha);
            self.anotar(k, fato);
        }
    }

    fn juntar(&mut self, k: usize, autor: &(usize, String), quem: usize, um: &str, outro: &str, gerente: bool) {
        let mut d = json!({"id":um,"outro":outro,"senha":"a do gerente"});
        let Some(previa) = self.pedir(k, autor, "usuario_conferir_juncao", d.clone()) else { return };
        let dois = [um, outro].map(|id| self.usuario(k, id));
        let antes = dois.iter().any(|u| u.gerente);
        let gerente = if previa["escolherCargo"] == true { gerente } else { antes };
        d["cargo"] = json!(if gerente { "gerente" } else { "caixa" });
        // Ora a taxa do cadastro que fica, ora a do outro.
        let fica = usize::from(previa["principal"] == outro);
        let da_taxa = &dois[if self.feitos.len().is_multiple_of(2) { fica } else { 1 - fica }];
        d["taxaDe"] = json!(da_taxa.id);
        let escolha = previa["escolherCargo"] == true;
        let taxa = (previa["escolherTaxa"] == true).then(|| da_taxa.comissao.clone());
        if gerente && previa["senhaDeCaixa"] == true {
            let fica = previa["principal"].as_str().unwrap();
            let conn = &self.caixas[k].banco.conn;
            let mut senhas = self.pessoas[quem].senhas.iter().rev();
            let senha = senhas.find(|s| acao::senha_de_caixa_confere(conn, fica, &s.texto).unwrap());
            d["senhaCaixa"] = json!(senha.map(|s| s.texto.clone()).unwrap_or_default());
        }
        d["conferencia"] = previa;
        if let Some(r) = self.pedir(k, autor, "usuario_juntar", d) {
            assert_eq!(r["anulada"], false, "quem acabou de juntar vê a escolha dele: {r}");
            let (quem, outro) = (um.to_string(), outro.to_string());
            let fato = Fato::Juntar { autor: autor.1.clone(), quem, outro, antes, gerente, escolha, taxa };
            self.anotar_com(k, fato, r["eventos"].clone());
        }
    }

    /// `para` recebe o que `de` tem de novo, como numa troca de verdade.
    fn entregar(&mut self, de: usize, para: usize, linhas_primeiro: bool) -> usize {
        let [origem, destino] = self.caixas.get_disjoint_mut([de, para]).unwrap();
        let (origem, destino) = (&origem.banco, &mut destino.banco);
        let mut n = 0;
        for linhas in [linhas_primeiro, !linhas_primeiro] {
            if !linhas {
                let antes = guardado::resumo_do_registro(&destino.conn).unwrap();
                if antes != guardado::resumo_do_registro(&origem.conn).unwrap() {
                    chegam_as_contas(origem, destino);
                    n += usize::from(antes != guardado::resumo_do_registro(&destino.conn).unwrap());
                }
                continue;
            }
            loop {
                let ate = self.entregue.entry((de, para)).or_insert(self.modelo);
                let (lista, mais) = crate::sync::alteracoes_desde(&origem.conn, *ate, 40).unwrap();
                *ate = lista.last().map_or(*ate, |u| u.seq);
                n += crate::sync::aplicar(&mut destino.conn, &lista).unwrap();
                if !mais {
                    break;
                }
            }
        }
        n += acertar_os_nomes(destino);
        let novidades = self.sabe[de].clone();
        self.sabe[para].extend(novidades);
        n
    }
}

impl Loja {
    /// Como a tela mostraria cada cadastro, para ler uma falha.
    fn apelido(&self, id: &str) -> String {
        for p in &self.pessoas {
            if let Some(n) = p.cadastros.iter().position(|c| c == id) {
                return format!("{}{}", p.nome, n + 1);
            }
        }
        id.to_string()
    }

    fn historia(&self) -> String {
        let mut t = String::new();
        for (n, f) in self.feitos.iter().enumerate() {
            let mut fato = format!("{:?}", f.fato);
            for id in self.pessoas.iter().flat_map(|p| &p.cadastros) {
                fato = fato.replace(id.as_str(), &self.apelido(id));
            }
            let falta: Vec<_> = (0..n).filter(|x| !f.sabia.contains(x)).collect();
            t += &format!("  {n}. caixa {}: {fato}; sem saber de {falta:?}\n", f.caixa + 1);
        }
        t + &self.recusas.iter().map(|r| format!("  recusa: {r}\n")).collect::<String>()
    }

    /// Os cadastros que as junções dizem ser da mesma pessoa.
    fn conjuntos(&self) -> Vec<BTreeSet<String>> {
        let mut v: Vec<BTreeSet<String>> =
            self.pessoas.iter().flat_map(|p| &p.cadastros).map(|id| BTreeSet::from([id.clone()])).collect();
        for f in &self.feitos {
            if let Fato::Juntar { quem, outro, .. } = &f.fato {
                let (mut dela, resto): (Vec<_>, Vec<_>) =
                    v.into_iter().partition(|c| c.contains(quem) || c.contains(outro));
                v = resto;
                v.push(dela.drain(..).flatten().collect());
            }
        }
        v
    }

    /// As regras que valem no fim, com tudo entregue nos primeiros `caixas`.
    fn conferir(&self, caixas: usize) -> Vec<Falha> {
        let mut falhas = Vec::new();
        let raiz = guardado::raiz(&self.caixas[0].banco.conn).unwrap().unwrap();
        let retrato = |k: usize| {
            let conn = &self.caixas[k].banco.conn;
            let ler = |sql: &str| -> Vec<String> {
                let mut c = conn.prepare(sql).unwrap();
                let r = c.query_map([], |l| l.get(0)).unwrap();
                r.collect::<Result<_, _>>().unwrap()
            };
            (
                guardado::contas(conn, &raiz).unwrap(),
                ler("SELECT json_array(id,nome,gerente,ativo,senha_hash,senha_em,comissao) FROM usuario ORDER BY id"),
                ler(
                    "SELECT json_array(anterior,principal) FROM usuario_vinculo WHERE principal IS NOT NULL ORDER BY 1",
                ),
            )
        };
        let um = retrato(0);
        for k in 1..caixas {
            let outro = retrato(k);
            if um != outro {
                let so_num =
                    |a: &[String], b: &[String]| a.iter().filter(|x| !b.contains(x)).cloned().collect::<Vec<_>>();
                let mut texto = format!("contas iguais: {}", um.0 == outro.0);
                for (de, para, caixa) in [(&um, &outro, 0), (&outro, &um, k)] {
                    for l in [so_num(&de.1, &para.1), so_num(&de.2, &para.2)].concat() {
                        texto += &format!("\n    caixa {}: {l}", caixa + 1);
                        let sql = "SELECT group_concat(v, char(10)) FROM (SELECT json_array(ordem,substr(id,-6),dispositivo,
                            json_extract(dados,'$.nome'),json_extract(dados,'$.nome_origem'),json_extract(dados,'$.ativo')) v
                            FROM alteracao WHERE tabela='usuario' AND chave=json_array(json_extract(?1,'$[0]')) ORDER BY ordem DESC LIMIT 8)";
                        let v: Option<String> =
                            self.caixas[caixa].banco.conn.query_row(sql, [&l], |r| r.get(0)).unwrap();
                        texto += &format!("\n{}", v.unwrap_or_default());
                        let sql = "SELECT group_concat(json_array(tabela,chave,lado,estado,motivo), char(10)) FROM sync_pendencia";
                        let v: Option<String> =
                            self.caixas[1 - caixa.min(1)].banco.conn.query_row(sql, [], |r| r.get(0)).unwrap();
                        texto += &format!("\nguardadas no outro: {}", v.unwrap_or_default());
                    }
                }
                falhas.push(("os caixas terminam diferentes", texto));
            }
        }
        let conjuntos = self.conjuntos();
        let dona = |id: &String| conjuntos.iter().position(|c| c.contains(id)).unwrap();
        let ficaram: Vec<Vec<usuarios::Usuario>> =
            conjuntos.iter().map(|c| c.iter().map(|id| self.usuario(0, id)).filter(|u| u.ativo).collect()).collect();
        let gerentes: Vec<usize> =
            (0..conjuntos.len()).filter(|&c| ficaram[c].iter().any(|u| u.gerente && u.ativo)).collect();
        if gerentes.is_empty() {
            falhas.push(("a loja ficou sem gerente", String::new()));
        }
        let sabia = |quem: usize, o_que: usize| self.feitos[quem].sabia.contains(&o_que);
        for (c, cadastros) in conjuntos.iter().enumerate() {
            let nome = cadastros.iter().map(|id| self.apelido(id)).collect::<Vec<_>>().join("+");
            let dela: Vec<usize> =
                (0..self.feitos.len()).filter(|&n| cadastros.contains(self.feitos[n].fato.quem())).collect();
            let fato = |n: usize| &self.feitos[n].fato;
            let poderes: Vec<usize> = dela.iter().copied().filter(|&n| fato(n).da_a_gerencia()).collect();
            let primeira = cadastros.contains(&self.pessoas[0].cadastros[0]);
            // Duas pessoas que se tiram ao mesmo tempo ficam como estavam. Se alguma tem mais de um cadastro, os pedidos podem
            // ser de cadastros diferentes, e aí a de um lado, ou as duas, pode valer: não há o que cobrar.
            let par = |n: usize| {
                let (autor, _) = fato(n).tira_a_gerencia()?;
                let de_quem = dona(autor);
                let outras = if de_quem == c { 0 } else { self.feitos.len() };
                (0..outras)
                    .any(|m| {
                        dona(fato(m).quem()) == de_quem
                            && fato(m).tira_a_gerencia().is_some_and(|(a, _)| dona(a) == c)
                            && !sabia(n, m)
                            && !sabia(m, n)
                    })
                    .then_some(cadastros.len() == 1 && conjuntos[de_quem].len() == 1)
            };
            // A retirada pedida com a senha de outro cadastro da própria pessoa só alcança o cadastro retirado: quem a assinou
            // continua gerente.
            let propria = |n: &usize| match fato(*n) {
                Fato::Retirar { autor, .. } | Fato::Juntar { autor, .. } => dona(autor) == c,
                _ => false,
            };
            let todas: Vec<usize> = dela.iter().copied().filter(|&n| fato(n).tira_a_gerencia().is_some()).collect();
            let saidas: Vec<usize> = todas.iter().copied().filter(|n| !propria(n)).collect();
            let valem: Vec<usize> = saidas.iter().copied().filter(|&n| par(n).is_none() && gerentes != [c]).collect();
            let ficou = &ficaram[c];
            let gerente = ficou.iter().any(|u| u.gerente);

            // Quem promoveu ou manteve a pessoa já sabendo da exclusão decidiu depois dela.
            let excluida = valem.iter().any(|&n| {
                fato(n).tira_a_gerencia().is_some_and(|(_, loja)| loja) && !poderes.iter().any(|&g| sabia(g, n))
            });
            // Desligar o cadastro de um caixa não tira a gerência de outro cadastro da mesma pessoa. Um limite que vem de antes: a
            // ficha viaja inteira, e juntar dois homônimos muda o número no nome dos outros. Se isso acontece em outro caixa que
            // não sabia do desligamento, vale a ficha gravada por último, que ainda estava ligada.
            let renumerada = |n: usize| {
                let homonimos = |id: &String| self.pessoas.iter().position(|p| p.cadastros.contains(id));
                (0..self.feitos.len()).any(|j| {
                    matches!(fato(j), Fato::Juntar { .. })
                        && homonimos(fato(j).quem()) == homonimos(fato(n).quem())
                        && !sabia(j, n)
                        && !sabia(n, j)
                })
            };
            let desligada = !gerente
                && dela.iter().any(|&n| {
                    matches!(fato(n), Fato::Desligar { .. })
                        && !renumerada(n)
                        && dela
                            .iter()
                            .all(|&m| m == n || sabia(n, m) || matches!(fato(m), Fato::Juntar { gerente: false, .. }))
                });
            if (excluida || desligada) && !ficou.is_empty() {
                falhas.push(("quem foi excluído entra", nome.clone()));
            }
            let saiu = todas.iter().any(|&n| fato(n).tira_a_gerencia().is_some_and(|(_, loja)| loja));
            let desligaram = dela.iter().any(|&n| matches!(fato(n), Fato::Desligar { .. }));
            if ficou.len() != 1 && !(ficou.is_empty() && (saiu || desligaram)) {
                falhas.push(("a pessoa não ficou com um cadastro só", format!("{nome}: {}", ficou.len())));
            }
            // Cada saída que vale precisa de uma decisão de gerência que já sabia dela.
            let mantida = |n: usize| poderes.iter().any(|&g| sabia(g, n) && matches!(fato(g), Fato::Juntar { .. }));
            let pode = |sabe: &dyn Fn(usize) -> bool| valem.iter().all(|&n| sabe(n) || mantida(n));
            let tem_motivo = primeira && pode(&|_| false) || poderes.iter().any(|&g| pode(&|n| sabia(g, n)));
            if gerente && !tem_motivo {
                falhas.push(("é gerente sem ninguém ter promovido depois da retirada", nome.clone()));
            }
            // Ninguém tirou, ou quem deu a gerência por último já sabia de tudo: ela fica.
            // A senha de caixa dada sem ver a gerência: o caixa não sabia dela, ou não sabia que os cadastros eram da mesma pessoa.
            let senha_sem_saber = dela.iter().any(|&n| {
                let separados =
                    dela.iter().any(|&j| matches!(fato(j), Fato::Juntar { .. }) && !sabia(n, j) && !sabia(j, n));
                matches!(fato(n), Fato::SenhaDeCaixa { .. })
                    && poderes
                        .iter()
                        .any(|&g| !sabia(g, n) && (!sabia(n, g) || separados && fato(g).quem() != fato(n).quem()))
            });
            let certeza =
                |sabe: &dyn Fn(usize) -> bool| todas.iter().all(|&n| sabe(n) || par(n) == Some(true) && !saiu);
            let deve = primeira && certeza(&|_| false)
                || poderes.iter().any(|&g| !self.feitos[g].esperava && certeza(&|n| sabia(g, n)));
            if deve && !desligaram && !senha_sem_saber && !gerente {
                falhas.push(("perdeu a gerência sem ninguém ter tirado", nome.clone()));
            }
            // A janela de quem pediu só diz que deu certo se o efeito foi o pedido.
            for &n in dela.iter().filter(|&&n| !self.feitos[n].eventos.is_null()) {
                let r = crate::sync::estado_da_retirada(&self.caixas[0].banco.conn, &self.feitos[n].eventos).unwrap();
                let como_pedido = match fato(n) {
                    Fato::Retirar { excluir: true, .. } => ficou.is_empty(),
                    Fato::Retirar { .. } | Fato::Juntar { antes: true, gerente: false, .. } => !gerente,
                    Fato::Juntar { gerente: true, .. } => gerente,
                    _ => true,
                };
                if r["anulada"] == false && r["aviso"].is_null() && !como_pedido {
                    falhas.push(("a janela diz que deu certo, e não deu", format!("{nome}, fato {n}")));
                }
            }
            if let ([u], false) = (&ficou[..], dela.is_empty()) {
                let pendente = self.pendente(0, &u.id);
                let opostas = poderes.iter().any(|&g| {
                    matches!(fato(g), Fato::Juntar { escolha: true, .. })
                        && todas.iter().any(|&n| !sabia(g, n) && !sabia(n, g))
                });
                if pendente && !senha_sem_saber && !opostas {
                    falhas.push(("o cargo ficou por confirmar sem motivo", nome.clone()));
                }
                let pessoa = self.pessoas.iter().find(|p| p.cadastros.contains(&u.id)).unwrap();
                let senhas = pessoa.senhas.iter().rev().filter(|s| cadastros.contains(&s.cadastro));
                let mais_novas: Vec<&Senha> = senhas.clone().take_while(|s| !self.entra(0, u, &s.texto)).collect();
                let escolhida = dela.iter().rev().find_map(|&n| match fato(n) {
                    Fato::Juntar { taxa, .. } => taxa.as_ref(),
                    _ => None,
                });
                if escolhida.is_some_and(|t| *t != u.comissao) {
                    falhas.push(("a última taxa escolhida não vale", format!("{nome}: {escolhida:?}, {}", u.comissao)));
                }
                if mais_novas.len() == senhas.count() {
                    falhas.push(("nenhuma senha entra", nome.clone()));
                }
                // Uma senha mais nova só deixa de valer com motivo.
                let motivo = |s: &Senha| {
                    let conhece = |g: usize| s.fato.is_none_or(|f| sabia(g, f));
                    let alcancada = |g: usize| todas.iter().any(|&n| n != g && !sabia(g, n));
                    let de_gerente = s.fato.filter(|&f| !matches!(fato(f), Fato::SenhaDeCaixa { .. }));
                    match de_gerente {
                        // A de uma conta que alguém tirou, ou de uma promoção que espera a confirmação.
                        Some(f) => gerente && alcancada(f) || pendente,
                        // A de caixa, que não abre a conta de gerente: quem juntou não via a gerência, ou ela é a única gerente.
                        None => {
                            let juntaram = dela.iter().any(|&j| match fato(j) {
                                Fato::Juntar { antes, gerente, .. } => {
                                    conhece(j) && (!(*antes && *gerente) || alcancada(j))
                                }
                                _ => false,
                            });
                            gerente && (juntaram || gerentes == [c])
                        }
                    }
                };
                if let Some(s) = mais_novas.iter().find(|s| !motivo(s)) {
                    let texto = format!("{nome}, gerente: {gerente}, pendente: {pendente}, a do fato {:?}", s.fato);
                    falhas.push(("a senha criada por último não entra", texto));
                }
            }
        }
        falhas
    }
}

impl Loja {
    /// Todos os caixas trocam, em ordens diferentes, até não haver mais novidade.
    fn entregar_tudo(&mut self, sorte: &mut Sorte, caixas: usize) -> Vec<Falha> {
        for _ in 0..10 {
            let mut n = 0;
            let todos = (0..caixas).flat_map(|de| (0..caixas).map(move |para| (de, para)));
            let mut pares: Vec<_> = todos.filter(|(de, para)| de != para).collect();
            while !pares.is_empty() {
                let (de, para) = pares.swap_remove(sorte.ate(pares.len()));
                let linhas_primeiro = sorte.em_cem(50);
                n += self.entregar(de, para, linhas_primeiro);
            }
            if n == 0 && self.sabe[..caixas].iter().all(|s| s.len() == self.feitos.len()) {
                return vec![];
            }
        }
        vec![("os caixas não param de trocar", String::new())]
    }

    /// Num caixa, um gerente decide cada cargo que ficou por confirmar. A decisão vale em todos.
    fn decidir_os_cargos(&mut self, sorte: &mut Sorte, caixas: usize) -> Vec<Falha> {
        let k = sorte.ate(caixas);
        let mut decididos = Vec::new();
        for (p, id, _) in self.ativos(k) {
            if !self.pendente(k, &id) {
                continue;
            }
            let mut gerentes: Vec<_> = self.ativos(k).into_iter().filter(|a| a.2).map(|(p, id, _)| (p, id)).collect();
            if gerentes.is_empty() {
                return vec![("a loja ficou sem gerente", "com um cargo por confirmar".into())];
            }
            // Cada gerente só pode criar alguns outros: se este já não pode, pede-se ao próximo.
            let mut autor = gerentes.swap_remove(sorte.ate(gerentes.len()));
            let (alvo, u) = ((p, id.clone()), self.usuario(k, &id));
            let em_uso =
                self.pessoas[p].senhas.iter().rev().find(|s| self.entra(k, &u, &s.texto)).unwrap().texto.clone();
            let mut confirma = sorte.em_cem(50);
            let mut feito = None;
            while confirma && feito.is_none() {
                let d = json!({"id":id,"senha":"a do gerente","senhaCaixa":em_uso});
                feito = self.pedir(k, &autor, "usuario_confirmar_gerencia", d);
                if feito.is_none() && self.recusas.last().is_some_and(|r| r.contains("não pode criar mais gerentes")) {
                    match gerentes.pop() {
                        Some(outro) => autor = outro,
                        None => confirma = false,
                    }
                } else {
                    break;
                }
            }
            if !confirma {
                let d = json!({"id":id,"destino":"manter_caixa","senha":"a do gerente"});
                feito = self.pedir(k, &autor, "usuario_retirar_gerencia", d);
            }
            if feito.is_none() {
                return vec![(
                    "a decisão sobre o cargo foi recusada",
                    format!("{}, confirma: {confirma}", self.apelido(&id)),
                )];
            }
            // A senha em uso continua, seja qual for a decisão.
            self.guardar_senha(&alvo, em_uso);
            let (quem, autor) = (id.clone(), autor.1);
            let fato = if confirma { Fato::Promover { quem } } else { Fato::Retirar { autor, quem, excluir: false } };
            self.anotar(k, fato);
            decididos.push((id, confirma));
        }
        if decididos.is_empty() {
            return vec![];
        }
        let mut falhas = self.entregar_tudo(sorte, caixas);
        falhas.extend(self.conferir(caixas));
        for (id, confirma) in decididos {
            if self.pendente(0, &id) || self.usuario(0, &id).gerente != confirma {
                falhas.push((
                    "a decisão sobre o cargo não valeu",
                    format!("{}, confirma: {confirma}", self.apelido(&id)),
                ));
            }
        }
        falhas
    }
}

/// O que um passo do sorteio faz no caixa `k`. Quase tudo gira em volta de uma pessoa (`foco`), para as decisões se cruzarem.
fn passo(l: &mut Loja, sorte: &mut Sorte, k: usize, foco: usize, pessoas: usize) {
    let ativos: Vec<_> = l.ativos(k).into_iter().filter(|(p, _, _)| *p < pessoas).collect();
    let gerentes: Vec<_> = ativos.iter().filter(|a| a.2).map(|(p, id, _)| (*p, id.clone())).collect();
    let Some(autor) = sorte.um(&gerentes) else { return };
    let quem = if sorte.em_cem(70) { foco } else { sorte.ate(pessoas) };
    let dela = |gerente: Option<bool>| -> Vec<(usize, String)> {
        let da_pessoa = ativos.iter().filter(|(p, _, g)| *p == quem && gerente.is_none_or(|x| x == *g));
        da_pessoa.map(|(p, id, _)| (*p, id.clone())).collect()
    };
    match sorte.ate(100) {
        0..34 => {
            let mut ids: Vec<_> = dela(None).into_iter().map(|(_, id)| id).collect();
            if ids.len() < 2 {
                return;
            }
            let um = ids.remove(sorte.ate(ids.len()));
            let outro = ids.remove(sorte.ate(ids.len()));
            let gerente = sorte.em_cem(55);
            l.juntar(k, &autor, quem, &um, &outro, gerente);
        }
        34..52 => {
            if let Some(alvo) = sorte.um(&dela(Some(false))) {
                l.promover(k, &autor, &alvo);
            }
        }
        52..74 => {
            if let Some(alvo) = sorte.um(&dela(Some(true))) {
                let excluir = sorte.em_cem(40);
                l.retirar(k, &autor, &alvo, excluir);
            }
        }
        74..80 => {
            if let Some(eu) = sorte.um(&dela(Some(true))) {
                let sair = sorte.em_cem(30);
                l.deixar(k, &eu, sair);
            }
        }
        80..92 => {
            if let Some(alvo) = sorte.um(&dela(None)) {
                let gerente = ativos.iter().any(|a| a.1 == alvo.1 && a.2);
                l.trocar_senha(k, &autor, &alvo, gerente);
            }
        }
        _ => {
            if let Some(alvo) = sorte.um(&dela(Some(false))) {
                l.desligar(k, &autor, &alvo);
            }
        }
    }
}

/// Um sorteio inteiro: a loja com rede, os caixas sozinhos por um tempo e, no fim, tudo entregue.
fn sortear(modelo: &mut Modelo, semente: u64) -> (Vec<Falha>, String) {
    let mut sorte = Sorte(semente);
    let mut l = modelo.loja();
    let caixas = 2 + sorte.ate(2);
    let pessoas = 2 + sorte.ate(3);
    let foco = sorte.ate(pessoas);
    // Com rede: quem já era gerente, e com quais cadastros.
    for p in 0..pessoas {
        for n in 0..CADASTROS {
            if (p, n) != (0, 0) && sorte.em_cem(if p == foco { 45 } else { 25 }) {
                let (autor, alvo) = ((0, l.pessoas[0].cadastros[0].clone()), (p, l.pessoas[p].cadastros[n].clone()));
                l.promover(0, &autor, &alvo);
            }
        }
    }
    for k in 1..caixas {
        l.entregar(0, k, false);
    }
    for _ in 0..4 + sorte.ate(7) {
        let k = sorte.ate(caixas);
        passo(&mut l, &mut sorte, k, foco, pessoas);
        if sorte.em_cem(18) {
            let outro = (k + 1 + sorte.ate(caixas - 1)) % caixas;
            let primeiro = sorte.em_cem(50);
            l.entregar(k, outro, primeiro);
        }
    }
    let mut falhas = l.entregar_tudo(&mut sorte, caixas);
    falhas.extend(l.conferir(caixas));
    if falhas.is_empty() {
        falhas = l.decidir_os_cargos(&mut sorte, caixas);
    }
    // A história continua depois de tudo entregue.
    if falhas.is_empty() && semente.is_multiple_of(4) {
        for _ in 0..3 + sorte.ate(3) {
            let k = sorte.ate(caixas);
            passo(&mut l, &mut sorte, k, foco, pessoas);
        }
        falhas = l.entregar_tudo(&mut sorte, caixas);
        falhas.extend(l.conferir(caixas));
    }
    let contar =
        falhas.into_iter().map(|(caso, texto)| (caso, format!("semente {semente}, {caso}: {texto}"))).collect();
    let historia = l.historia();
    modelo.caixas = l.caixas;
    (contar, historia)
}

/// Roda as sementes de uma faixa e devolve o que quebrou, por caso.
fn faixa(sementes: std::ops::Range<u64>) -> std::collections::BTreeMap<&'static str, Vec<String>> {
    formato::lembrar_contas();
    let mut modelo = Modelo::novo();
    let mut casos = std::collections::BTreeMap::<_, Vec<String>>::new();
    for semente in sementes {
        let (falhas, historia) = sortear(&mut modelo, semente);
        for (caso, texto) in falhas {
            casos.entry(caso).or_default().push(format!("{texto}\n{historia}"));
        }
    }
    casos
}

/// Um cadastro: (a pessoa, qual dos cadastros dela).
type Qual = (usize, usize);

const ANA1: Qual = (0, 0);
const ANA2: Qual = (0, 1);
const ANA3: Qual = (0, 2);
const BIA1: Qual = (1, 0);
const BIA2: Qual = (1, 1);
const BIA3: Qual = (1, 2);
const CAIO: Qual = (2, 0);
const CAIO2: Qual = (2, 1);
const DORA: Qual = (3, 0);

impl Loja {
    fn cadastro(&self, q: Qual) -> (usize, String) {
        (q.0, self.pessoas[q.0].cadastros[q.1].clone())
    }

    /// Os dois caixas passam a saber das mesmas coisas.
    fn com_rede(&mut self) {
        assert!(self.entregar_tudo(&mut Sorte(7), 2).is_empty(), "{:?}", self.recusas);
    }

    fn vira_gerente(&mut self, k: usize, autor: Qual, quem: Qual) {
        self.promover(k, &self.cadastro(autor), &self.cadastro(quem));
    }

    fn tira(&mut self, k: usize, autor: Qual, quem: Qual, excluir: bool) {
        self.retirar(k, &self.cadastro(autor), &self.cadastro(quem), excluir);
    }

    /// A pessoa ganha uma senha nova. Devolve a senha.
    fn senha_nova(&mut self, k: usize, quem: Qual) -> String {
        let alvo = self.cadastro(quem);
        let gerente = self.usuario(k, &alvo.1).gerente;
        self.trocar_senha(k, &self.cadastro(ANA1), &alvo, gerente);
        self.pessoas[quem.0].senhas.last().unwrap().texto.clone()
    }

    /// `autor` junta os dois cadastros, e fica o `fica`.
    fn junta(&mut self, k: usize, autor: Qual, sai: Qual, fica: Qual, gerente: bool) {
        let (a, b) = (self.cadastro(sai).1, self.cadastro(fica).1);
        self.juntar(k, &self.cadastro(autor), fica.0, &a, &b, gerente);
        assert!(
            self.usuario(k, &b).ativo && !self.usuario(k, &a).ativo,
            "fica o da senha mais nova: {:?}",
            self.recusas
        );
    }

    fn e_gerente(&self, q: Qual) -> bool {
        self.usuario(0, &self.cadastro(q).1).gerente
    }

    /// Algum destes cadastros ainda entra?
    fn entra_por<const N: usize>(&self, cadastros: [Qual; N]) -> bool {
        cadastros.into_iter().any(|q| self.usuario(0, &self.cadastro(q).1).ativo)
    }
}

/// Faz `passos` numa loja nova, entrega tudo e confere as regras de sempre e as do caso (`fim`), com três ordens de entrega.
fn caso(nome: &str, passos: impl Fn(&mut Loja), fim: impl Fn(&Loja)) {
    formato::lembrar_contas();
    let mut modelo = Modelo::novo();
    for ordem in 0..3 {
        let mut l = modelo.loja();
        passos(&mut l);
        assert!(l.recusas.is_empty(), "{nome}: {:?}", l.recusas);
        let mut falhas = l.entregar_tudo(&mut Sorte(ordem), 2);
        falhas.extend(l.conferir(2));
        assert!(falhas.is_empty(), "{nome}, ordem {ordem}: {falhas:?}\n{}", l.historia());
        fim(&l);
        modelo.caixas = l.caixas;
    }
}

/// O 1º caso que impedia: a Bia tem dois cadastros de gerente. Cada caixa os junta de um jeito, porque só um deles sabe da senha
/// nova, e num deles, o que sabe ou o outro, alguém a tira logo depois. A saída vale para a pessoa inteira.
#[test]
fn quem_sai_depois_de_juntar_sai_por_inteiro() {
    for (sabe, excluir) in [(false, true), (false, false), (true, true), (true, false)] {
        let nome = format!("tirada no caixa que sabia da senha nova: {sabe}; excluir: {excluir}");
        let passos = |l: &mut Loja| {
            for quem in [BIA2, BIA1, CAIO] {
                l.vira_gerente(0, ANA1, quem);
            }
            l.com_rede();
            l.senha_nova(0, BIA2);
            l.junta(0, ANA1, BIA1, BIA2, true);
            l.junta(1, ANA1, BIA2, BIA1, true);
            if sabe {
                l.tira(0, ANA1, BIA2, excluir);
            } else {
                l.tira(1, ANA1, BIA1, excluir);
            }
        };
        caso(&nome, passos, |l| {
            assert!(!l.e_gerente(BIA1) && !l.e_gerente(BIA2), "{nome}: ela não é mais gerente");
            assert_eq!(l.entra_por([BIA1, BIA2]), !excluir, "{nome}");
        });
    }
}

/// O mesmo com dois cadastros de caixa: quem foi desligado num caixa não volta pelo cadastro do outro.
#[test]
fn o_caixa_desligado_depois_de_juntar_nao_volta() {
    let passos = |l: &mut Loja| {
        l.senha_nova(0, BIA1);
        l.com_rede();
        l.senha_nova(0, BIA2);
        l.junta(0, ANA1, BIA1, BIA2, false);
        l.junta(1, ANA1, BIA2, BIA1, false);
        l.desligar(1, &l.cadastro(ANA1), &l.cadastro(BIA1));
    };
    caso("desligada", passos, |l| assert!(!l.entra_por([BIA1, BIA2])));
}

/// A junção de duas fichas não pode mudar o acesso de uma terceira, mesmo que ela tenha o mesmo nome.
#[test]
fn juntar_nao_religa_um_homonimo_desligado_em_outro_caixa() {
    let passos = |l: &mut Loja| {
        l.desligar(0, &l.cadastro(ANA1), &l.cadastro(BIA3));
        l.senha_nova(1, BIA2);
        l.junta(1, ANA1, BIA1, BIA2, false);
        acertar_os_nomes(&l.caixas[1].banco);
    };
    caso("homônimo desligado", passos, |l| {
        assert!(l.entra_por([BIA2]));
        assert!(!l.entra_por([BIA3]), "ninguém religou o terceiro cadastro");
    });
}

/// O 2º caso que impedia, (a): a Bia vira gerente num caixa enquanto o outro junta esse cadastro a um terceiro.
#[test]
fn a_promocao_continua_quando_o_cadastro_e_reunido_em_outro_caixa() {
    let passos = |l: &mut Loja| {
        l.senha_nova(0, BIA3);
        l.com_rede();
        l.vira_gerente(0, ANA1, BIA2);
        l.junta(1, ANA1, BIA2, BIA3, false);
    };
    caso("promovida", passos, |l| assert!(l.e_gerente(BIA3), "ninguém a tirou da gerência"));
}

/// O 2º caso que impedia, (b) e (c): a única gerente junta o cadastro dela a um segundo, e outro caixa junta o segundo a um
/// terceiro. A loja continua com ela, e com a taxa que ela escolheu por último.
#[test]
fn a_unica_gerente_continua_com_os_cadastros_reunidos_em_cadeia() {
    let taxa = std::cell::RefCell::new(None);
    let passos = |l: &mut Loja| {
        l.senha_nova(0, ANA2);
        l.senha_nova(0, ANA3);
        l.com_rede();
        l.junta(1, ANA1, ANA2, ANA3, false);
        l.junta(0, ANA1, ANA1, ANA2, true);
        let Fato::Juntar { taxa: escolhida, .. } = &l.feitos.last().unwrap().fato else {
            panic!("a última é a junção")
        };
        *taxa.borrow_mut() = escolhida.clone();
    };
    caso("em cadeia", passos, |l| {
        assert!(l.e_gerente(ANA3), "fica à vista o da senha mais nova, e ela continua gerente");
        let escolhida = taxa.borrow().clone().expect("as taxas eram diferentes");
        assert_eq!(l.usuario(0, &l.cadastro(ANA3).1).comissao, escolhida);
    });
}

/// O 3º caso que impedia: só a Bia e o Caio são gerentes, e os dois já foram caixas. A Bia junta os cadastros do Caio e escolhe
/// Caixa, enquanto, no outro caixa, ele tira a Bia. As duas retiradas se anulam, e nenhum cargo fica por confirmar. Se foi a
/// própria Bia quem deixou a gerência, um dos dois continua.
#[test]
fn as_retiradas_cruzadas_ao_juntar_se_anulam() {
    for (nome, dela) in [("passar para caixa", 0), ("juntar como caixa", 1), ("deixar de ser gerente", 2)] {
        let passos = |l: &mut Loja| {
            l.vira_gerente(0, ANA1, BIA1);
            l.vira_gerente(0, ANA1, CAIO);
            let (ana, bia) = (l.cadastro(ANA1), l.cadastro(BIA1));
            l.deixar(0, &ana, true);
            l.com_rede();
            l.junta(0, BIA1, CAIO2, CAIO, false);
            match dela {
                0 => l.tira(1, CAIO, BIA1, false),
                1 => l.junta(1, CAIO, BIA2, BIA1, false),
                _ => l.deixar(1, &bia, false),
            }
        };
        caso(nome, passos, |l| {
            if dela < 2 {
                assert!(l.e_gerente(CAIO) && l.e_gerente(BIA1), "{nome}: nada mudou para nenhum dos dois");
            }
            for id in [CAIO, BIA1].map(|q| l.cadastro(q).1) {
                assert!(!l.pendente(0, &id), "{nome}: nenhum cargo por confirmar");
            }
        });
    }
}

/// Entre passar para caixa e excluir, feitos ao mesmo tempo por dois gerentes, vale excluir, seja qual for a corrente mais longa.
#[test]
fn excluir_e_mais_forte_que_passar_para_caixa() {
    for longa in [ANA1, CAIO] {
        let passos = |l: &mut Loja| {
            l.vira_gerente(0, ANA1, CAIO);
            l.vira_gerente(0, ANA1, DORA);
            l.senha_nova(0, longa);
            l.senha_nova(0, longa);
            l.com_rede();
            l.tira(0, ANA1, DORA, false);
            l.tira(1, CAIO, DORA, true);
        };
        caso(&format!("{longa:?}"), passos, |l| assert!(!l.entra_por([DORA]), "a Dora foi excluída"));
    }
}

/// O mesmo par reunido nos dois caixas, com cargos diferentes: a pessoa entra como caixa, até um gerente confirmar o cargo.
#[test]
fn o_mesmo_par_com_cargos_diferentes_pede_a_confirmacao() {
    let passos = |l: &mut Loja| {
        l.vira_gerente(0, ANA1, BIA1);
        l.senha_nova(0, BIA2);
        l.com_rede();
        l.junta(0, ANA1, BIA1, BIA2, true);
        l.junta(1, ANA1, BIA1, BIA2, false);
    };
    caso("cargos diferentes", passos, |l| {
        assert!(!l.e_gerente(BIA2) && l.entra_por([BIA2]));
        assert!(l.pendente(0, &l.cadastro(BIA2).1), "um gerente decide");
    });
}

/// A conta refeita ao juntar leva a data da senha de origem: vale a senha criada por último de verdade.
#[test]
fn a_conta_refeita_ao_juntar_nao_passa_na_frente_da_senha_mais_nova() {
    let nova = std::cell::RefCell::new(String::new());
    let passos = |l: &mut Loja| {
        l.vira_gerente(0, ANA1, BIA2);
        l.senha_nova(0, BIA1);
        l.com_rede();
        *nova.borrow_mut() = l.senha_nova(0, BIA2);
        l.junta(0, ANA1, BIA1, BIA2, true);
        // Este caixa não sabe da senha nova. Aqui fica o cadastro de caixa, que ganha uma conta de gerente agora.
        l.junta(1, ANA1, BIA2, BIA1, true);
    };
    caso("a conta refeita", passos, |l| {
        let u = l.usuario(0, &l.cadastro(BIA2).1);
        assert!(u.gerente && l.entra(0, &u, &nova.borrow()), "a senha criada por último entra");
    });
}

/// A Ana e o Caio deixam a gerência ao mesmo tempo, cada um num caixa. Um dos dois pedidos espera a loja ter outro gerente.
/// Quem ficou quer juntar os cadastros dela, e o de caixa tem a senha mais nova: a janela diz o que fazer antes, e fazendo isso
/// dá certo. O pedido de saída continua: vale assim que a Bia vira gerente.
#[test]
fn a_saida_que_espera_continua_pedida_ao_juntar() {
    for com_a_bia in [false, true] {
        let ficou = |l: &Loja| {
            let quem = [ANA2, CAIO2].into_iter().find(|&(p, _)| l.e_gerente((p, 0)) || l.e_gerente((p, 1)));
            quem.expect("a loja nunca fica sem gerente")
        };
        let passos = |l: &mut Loja| {
            l.vira_gerente(0, ANA1, CAIO);
            l.senha_nova(0, ANA2);
            l.senha_nova(0, CAIO2);
            l.com_rede();
            let (ana, caio) = (l.cadastro(ANA1), l.cadastro(CAIO));
            l.deixar(0, &ana, false);
            l.deixar(1, &caio, false);
            l.com_rede();
            let quem = ficou(l);
            let [gerente, caixa] = [(quem.0, 0), quem].map(|q| l.cadastro(q));
            l.juntar(0, &gerente, quem.0, &gerente.1, &caixa.1, true);
            let recusa = l.recusas.pop().expect("a saída que espera valeria no meio da junção");
            assert!(recusa.contains("Antes de juntar, troque a senha de"), "{recusa}");
            l.senha_nova(0, (quem.0, 0));
            l.junta(0, (quem.0, 0), quem, (quem.0, 0), true);
            if com_a_bia {
                l.vira_gerente(0, (quem.0, 0), BIA1);
            }
        };
        caso(&format!("com a Bia: {com_a_bia}"), passos, |l| {
            assert_eq!(l.e_gerente(BIA1), com_a_bia);
            assert_eq!([ANA1, CAIO].iter().any(|&q| l.e_gerente(q)), !com_a_bia);
            assert!(l.entra_por([ANA1]) && l.entra_por([CAIO]), "quem saiu continua como caixa");
        });
    }
}

/// Só para investigar: `SORTEIO_DE` e `SORTEIO_ATE` escolhem as sementes, e `SORTEIO_MOSTRA`, quantas histórias por caso.
#[test]
#[ignore = "o sorteio de sempre está nas faixas; este roda as sementes que se pedirem"]
fn sorteio_medida() {
    let ler = |v: &str, padrao: u64| std::env::var(v).ok().and_then(|t| t.parse().ok()).unwrap_or(padrao);
    let (de, ate) = (ler("SORTEIO_DE", 0), ler("SORTEIO_ATE", 40));
    let agora = std::time::Instant::now();
    let casos = faixa(de..ate);
    println!("{} sementes em {:?}", ate - de, agora.elapsed());
    for (caso, textos) in &casos {
        println!("{}x {caso}", textos.len());
        for t in textos.iter().take(ler("SORTEIO_MOSTRA", 1) as usize) {
            println!("{t}");
        }
    }
    assert!(casos.is_empty());
}

/// O sorteio de sempre: a semente que falhar aparece na mensagem, com a história inteira.
fn sorteio(de: u64) {
    let casos = faixa(de..de + SEMENTES);
    let textos: Vec<_> = casos.values().flatten().take(3).map(String::as_str).collect();
    let quantos: Vec<_> = casos.iter().map(|(caso, v)| format!("{}x {caso}", v.len())).collect();
    assert!(casos.is_empty(), "{}\n\n{}", quantos.join("; "), textos.join("\n"));
}

const SEMENTES: u64 = 40;

macro_rules! sorteios {
    ($($nome:ident $de:expr;)*) => { $( #[test] fn $nome() { sorteio($de * SEMENTES); } )* };
}

sorteios! {
    sorteio_dos_cadastros_1 0;
    sorteio_dos_cadastros_2 1;
    sorteio_dos_cadastros_3 2;
    sorteio_dos_cadastros_4 3;
    sorteio_dos_cadastros_5 4;
    sorteio_dos_cadastros_6 5;
    sorteio_dos_cadastros_7 6;
    sorteio_dos_cadastros_8 7;
}
