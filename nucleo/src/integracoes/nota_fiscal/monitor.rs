//! Consulta local e somente de leitura para a restauração. Nenhuma emissão.
use crate::erro::{Erro, Resultado};
use crate::fiscal_porta::{Adaptador, Licenca, NotaParaEnviar, RespostaSefaz};
use std::path::Path;

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

// Somente na compilação dos testes. Esta porta pertence ao dublê local criado
// pela prova. A aplicação da loja mantém a restauração manual.
struct Monitor {
    porta: u16,
    canal: Option<BufReader<TcpStream>>,
    pasta: std::path::PathBuf,
}

fn inconclusiva() -> Erro {
    Erro::validacao("Não foi possível confirmar a situação da nota. Confira na SEFAZ.")
}

fn receber(canal: &mut BufReader<TcpStream>) -> Resultado<String> {
    let mut dados = Vec::new();
    canal.take(65536).read_until(3, &mut dados).map_err(|_| inconclusiva())?;
    if dados.pop() != Some(3) {
        return Err(inconclusiva());
    }
    Ok(String::from_utf8_lossy(&dados).trim().to_string())
}

fn pedir(canal: &mut BufReader<TcpStream>, comando: &str, secao: &str) -> Resultado<BTreeMap<String, String>> {
    write!(canal.get_mut(), "{comando}\r\n.\r\n").map_err(|_| inconclusiva())?;
    let resposta = receber(canal)?;
    let mut linhas = resposta.lines().map(str::trim).filter(|l| !l.is_empty());
    if !linhas.next().is_some_and(|l| l.starts_with("OK:"))
        || !linhas.next().is_some_and(|l| l.eq_ignore_ascii_case(secao))
    {
        return Err(inconclusiva());
    }
    let mut campos = BTreeMap::new();
    for linha in linhas {
        if linha.starts_with('[') {
            break;
        }
        let (nome, valor) = linha.split_once('=').ok_or_else(inconclusiva)?;
        let mut nome = nome.trim().to_ascii_lowercase();
        if nome == "chdfe" {
            nome = "chnfe".into()
        }
        if campos.insert(nome, valor.trim().to_string()).is_some() {
            return Err(inconclusiva());
        }
    }
    Ok(campos)
}

impl Monitor {
    fn novo(porta: u16, pasta: &Path) -> Self {
        Self { porta, canal: None, pasta: pasta.to_owned() }
    }
}

impl Adaptador for Monitor {
    fn status(&mut self, _: &Licenca) -> Resultado<String> {
        self.canal = None;
        let limite = Duration::from_secs(2);
        let local = SocketAddr::from((Ipv4Addr::LOCALHOST, self.porta));
        let s = TcpStream::connect_timeout(&local, limite).map_err(|_| inconclusiva())?;
        s.set_read_timeout(Some(limite)).map_err(|_| inconclusiva())?;
        s.set_write_timeout(Some(limite)).map_err(|_| inconclusiva())?;
        let mut canal = BufReader::new(s);
        if receber(&mut canal)? != "ACBrMonitorPLUS - TESTE" {
            return Err(inconclusiva());
        }
        let campos = pedir(&mut canal, "NFE.StatusServico", "[STATUS]")?;
        if campos.get("tpamb").map(String::as_str) != Some("2")
            || campos.get("cstat").map(String::as_str) != Some("107")
        {
            return Err(inconclusiva());
        }
        self.canal = Some(canal);
        Ok("2".into())
    }
    fn enviar(&mut self, _: &Licenca, _: &NotaParaEnviar) -> Resultado<RespostaSefaz> {
        Err(Erro::validacao("A conferência não transmite notas."))
    }
    fn consultar(&mut self, _: &Licenca, nota: &NotaParaEnviar) -> Resultado<RespostaSefaz> {
        let mut canal = self.canal.take().ok_or_else(inconclusiva)?;
        if nota.ambiente != 2
            || nota.chave.len() != 44
            || !nota.chave.bytes().all(|b| b.is_ascii_alphanumeric())
            || !super::chave_e_desta_nota(&nota.chave, nota.modelo, nota.serie, nota.numero)
        {
            return Err(inconclusiva());
        }
        let agora =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_| inconclusiva())?.as_secs();
        if !reservar(&self.pasta, &nota.chave, nota.ambiente, agora) {
            return Err(inconclusiva());
        }
        let c = pedir(&mut canal, &format!("NFE.ConsultarNFe(\"{}\")", nota.chave), "[CONSULTA]")?;
        let ler = |k: &str| c.get(k).map(String::as_str).unwrap_or("");
        if ler("tpamb") != "2" || ler("chnfe") != nota.chave || ler("cstat").is_empty() {
            return Err(inconclusiva());
        }
        Ok(RespostaSefaz {
            chave: nota.chave.clone(),
            cstat: ler("cstat").into(),
            protocolo: ler("nprot").into(),
            motivo: ler("xmotivo").into(),
            ..Default::default()
        })
    }
}

// Uma tentativa por chave e ambiente em uma hora, inclusive quando não há
// resposta ou o relógio recua. A reserva acontece antes de enviar a chave.
fn reservar(pasta: &Path, chave: &str, ambiente: i64, agora: u64) -> bool {
    use sha2::{Digest, Sha256};
    let Ok(agora) = i64::try_from(agora) else { return false };
    let Ok(b) = rusqlite::Connection::open(pasta.join("tentativas.db")) else { return false };
    if b.execute_batch("CREATE TABLE IF NOT EXISTS tentativa (id BLOB PRIMARY KEY, instante INTEGER NOT NULL)").is_err()
    {
        return false;
    }
    let id = Sha256::digest(format!("{ambiente}:{chave}"));
    matches!(
        b.execute(
            "INSERT INTO tentativa VALUES (?1,?2) ON CONFLICT(id) DO UPDATE SET instante=excluded.instante
                    WHERE excluded.instante >= tentativa.instante+3600",
            rusqlite::params![&id[..], agora]
        ),
        Ok(1)
    )
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::fiscal_porta;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    const STATUS: &str = "OK: teste\r\n[STATUS]\r\nTpAmb=2\r\nCStat=107\r\nCUF=35\r\n";

    #[test]
    fn com14_monitor_confere_ambiente_antes_da_chave() {
        let b = Banco::em_memoria().unwrap();
        crate::config::gravar(&b.conn, fiscal_porta::CHAVE, "1").unwrap();
        let chave = super::super::testes::chave(65, 1, 1, 1);
        let nota = NotaParaEnviar {
            id: "teste".into(),
            ambiente: 2,
            modelo: 65,
            serie: 1,
            numero: 1,
            chave: chave.clone(),
            valor: 0,
            destinatario_doc: String::new(),
            destinatario_nome: String::new(),
        };
        let ok =
            format!("OK: teste\r\n[Consulta]\r\nTpAmb=2\r\nCStat=100\r\nChNFe={chave}\r\nNProt=135260000000001\r\n");
        let outra = ok.replace("TpAmb=2", "TpAmb=1");
        for (status, resposta, espera) in [
            (STATUS.to_string(), ok.clone(), true),
            (STATUS.replace("TpAmb=2", "TpAmb=1"), String::new(), false),
            (STATUS.replace("107", "108"), String::new(), false),
            ("ERRO: certificado indisponível".into(), String::new(), false),
            (STATUS.to_string(), outra, false),
            (STATUS.to_string(), ok.replace("ChNFe=", "Outra="), false),
            (STATUS.to_string(), format!("{ok}CStat=217\r\n"), false),
            (STATUS.to_string(), "ERRO: sem conexão".into(), false),
        ] {
            let servidor = TcpListener::bind("127.0.0.1:0").unwrap();
            let porta = servidor.local_addr().unwrap().port();
            let esperada = format!("NFE.ConsultarNFe(\"{chave}\")");
            let processo = std::thread::spawn(move || {
                servidor.set_nonblocking(true).unwrap();
                let prazo = std::time::Instant::now() + std::time::Duration::from_secs(3);
                let (canal, _) = loop {
                    match servidor.accept() {
                        Ok(par) => break par,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && std::time::Instant::now() < prazo => {
                            std::thread::sleep(std::time::Duration::from_millis(5));
                        }
                        Err(e) => panic!("Sem consulta do Rustinho ao monitor simulado. {e}"),
                    }
                };
                // No Windows, o canal aceito pode herdar o modo não bloqueante do simulador.
                canal.set_nonblocking(false).unwrap();
                canal.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
                let mut canal = BufReader::new(canal);
                canal.get_mut().write_all(b"ACBrMonitorPLUS - TESTE\r\n\x03").unwrap();
                for (comando, saida) in [("NFE.StatusServico", &status), (esperada.as_str(), &resposta)] {
                    let mut linha = String::new();
                    let n = canal.read_line(&mut linha).unwrap();
                    if saida.is_empty() {
                        assert_eq!(n, 0, "ambiente incorreto ou serviço indisponível não pode receber a chave");
                        break;
                    }
                    assert_eq!(linha, format!("{comando}\r\n"));
                    linha.clear();
                    canal.read_line(&mut linha).unwrap();
                    assert_eq!(linha, ".\r\n");
                    canal.get_mut().write_all(saida.as_bytes()).unwrap();
                    canal.get_mut().write_all(b"\x03").unwrap();
                }
            });
            let dir = std::env::temp_dir().join(crate::tempo::novo_id());
            std::fs::create_dir(&dir).unwrap();
            let mut monitor = Monitor::novo(porta, &dir);
            let r = fiscal_porta::com_adaptador(&b.conn, &mut monitor, |m, l| {
                m.status(l)?;
                m.consultar(l, &nota)
            });
            drop(monitor);
            processo.join().unwrap();
            assert_eq!(r.is_ok(), espera);
            if let Ok(r) = r {
                assert_eq!(r.chave, chave);
                assert_eq!(r.cstat, "100")
            }
        }
    }

    #[test]
    fn com14_monitor_bloqueia_repeticao_apos_reiniciar() {
        let dir = std::env::temp_dir().join(crate::tempo::novo_id());
        std::fs::create_dir(&dir).unwrap();
        let caminho = &dir;
        assert!(reservar(caminho, "chave-de-teste", 2, 100_000));
        assert!(!reservar(caminho, "chave-de-teste", 2, 100_001));
        assert!(!reservar(caminho, "chave-de-teste", 2, 90_000));
        assert!(reservar(caminho, "chave-de-teste", 2, 103_601));
        assert!(!std::fs::read_dir(caminho).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains("chave-de-teste")));
    }
}
