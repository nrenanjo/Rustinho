//! Os ajustes da rede, as interfaces, os pares e abrir a conexão.
//!
//! Parte do `troca::sync` (passo 5.1: o texto veio do sync.rs sem mudança,
//! fora a visibilidade `pub(super)`, que tem o mesmo alcance de antes).

use super::*;

#[derive(Debug, Clone, Default)]
pub struct Ajustes {
    pub ligado: bool,
    /// Endereços digitados (ex.: "192.168.0.12").
    pub enderecos: Vec<String>,
    pub dispositivo: String,
    pub nome: String,
    /// Interfaces de VPN/virtual/celular que o gerente liberou pelo nome
    /// (`sync_interfaces`, só deste computador).
    pub interfaces: Vec<String>,
}

pub fn ajustes(conn: &Connection) -> Resultado<Ajustes> {
    Ok(Ajustes {
        ligado: config::ler(conn, "sync_ligado")?.as_deref() == Some("1"),
        enderecos: config::ler(conn, "sync_enderecos")?
            .unwrap_or_default()
            .split([',', ' ', ';', '\n'])
            .filter(|e| !e.trim().is_empty())
            .map(|e| e.trim().to_string())
            .collect(),
        dispositivo: config::ler(conn, "dispositivo_id")?.unwrap_or_default(),
        nome: config::nome_caixa(conn)?,
        interfaces: lista_de_interfaces(&config::ler(conn, "sync_interfaces")?.unwrap_or_default()),
    })
}

pub(super) fn lista_de_interfaces(texto: &str) -> Vec<String> {
    texto.split([',', ';', '\n']).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect()
}

/// Nomes das interfaces deste computador que **não** anunciam o caixa (VPN,
/// virtuais, dados móveis sem liberação). Só para a tela de Configurações em
/// modo completo ajudar o gerente a escolher.
pub fn interfaces_ignoradas(liberadas: &[String]) -> Vec<String> {
    let mut nomes: Vec<String> = rede_local::listar_para_vpns()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| i.ativa && !rede_local::anunciavel(i, liberadas))
        .map(|i| i.nome)
        .collect();
    nomes.sort();
    nomes.dedup();
    nomes
}

/// Interfaces (VPN, virtuais, dados móveis) que também anunciam este caixa e
/// servem de caminho, pelo nome, separados por vírgula. Só deste computador.
pub fn salvar_interfaces(conn: &Connection, nomes: &str) -> Resultado<()> {
    let lista = lista_de_interfaces(nomes);
    if let Some(n) = lista.iter().find(|n| n.chars().count() > 64 || n.chars().any(|c| c.is_control())) {
        return Err(Erro::campo("interfaces", format!("Nome de interface inválido: {n}")));
    }
    config::gravar(conn, "sync_interfaces", &lista.join(", "))?;
    Ok(())
}

/// Grava as configurações da sincronização (só deste computador): ligada ou não, e os endereços digitados.
///
/// T006b (D15): a senha da rede saiu com o protocolo 3. A troca fala só pelo protocolo 4, autenticada pela chave de
/// cada computador; a senha que ainda estiver gravada de antes é apagada aqui.
pub fn salvar_ajustes(conn: &Connection, ligado: bool, enderecos: &str) -> Resultado<()> {
    for e in enderecos.split([',', ' ', ';', '\n']).filter(|e| !e.trim().is_empty()) {
        let e = e.trim();
        // E6-1 (T002 da 009): IP, IP:porta, nome ou nome:porta.
        if !super::cliente::endereco_valido(e) {
            return Err(Erro::campo("enderecos", super::cliente::texto_de_endereco_invalido(e)));
        }
    }
    config::gravar(conn, "sync_ligado", if ligado { "1" } else { "0" })?;
    conn.execute("DELETE FROM config WHERE chave = 'sync_senha'", [])?;
    config::gravar(conn, "sync_enderecos", enderecos.trim())?;
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Par {
    pub dispositivo: String,
    pub nome: String,
    /// O caminho em uso (o último que funcionou) ou, sem nenhum, o melhor conhecido.
    pub endereco: String,
    pub visto_em: String,
    pub sincronizado_em: String,
    pub erro: String,
    /// Por onde a última conexão **confirmou** ter saído ("cabo", "Wi-Fi",
    /// "rede"); vazio quando não se sabe (nunca se inventa).
    pub via: String,
    pub caminhos: Vec<CaminhoPar>,
}

// Só a medição de uma troca confirmada pode explicar a diferença. Um
// anúncio antigo não prova qual relógio mudou. Preservar o motivo do lote.
pub(super) fn aviso_da_ultima_troca(quando: &str, diferenca: i64, mut erro: String) -> String {
    let ms = diferenca.unsigned_abs();
    if quando.is_empty() || ms <= RELOGIO_TOLERANCIA_MS as u64 || erro.starts_with("O relógio dele está ") {
        return erro;
    }
    if !erro.is_empty() {
        erro.push(' ');
    }
    let minutos = (ms + 30_000) / 60_000;
    erro.push_str(&format!("Na última troca, os relógios tinham {minutos} min de diferença. Confira a data e a hora dos dois computadores."));
    erro
}

/// A diferença do relógio na última troca. Um banco de antes da estrutura 48, com defeito, abre em modo seguro sem ser
/// atualizado: lá a coluna não existe, e as telas continuam lendo o resto.
pub(super) fn coluna_do_relogio(conn: &Connection) -> &'static str {
    if conn.prepare("SELECT relogio_ms FROM sync_par LIMIT 0").is_ok() {
        "relogio_ms"
    } else {
        "0"
    }
}

pub fn pares(conn: &Connection) -> Resultado<Vec<Par>> {
    let mut c = conn.prepare(&format!(
        "SELECT dispositivo, nome, endereco, COALESCE(visto_em, ''), COALESCE(sincronizado_em, ''), erro, {}
           FROM sync_par ORDER BY nome",
        coluna_do_relogio(conn)
    ))?;
    let linhas: Vec<Par> = c
        .query_map([], |l| {
            let sincronizado_em: String = l.get(4)?;
            Ok(Par {
                dispositivo: l.get(0)?,
                nome: l.get(1)?,
                endereco: l.get(2)?,
                visto_em: l.get(3)?,
                erro: aviso_da_ultima_troca(&sincronizado_em, l.get(6)?, l.get(5)?),
                sincronizado_em,
                via: String::new(),
                caminhos: Vec::new(),
            })
        })?
        .collect::<Result<_, _>>()?;
    linhas
        .into_iter()
        .map(|mut p| {
            p.caminhos = caminhos::caminhos_do_par(conn, &p.dispositivo)?;
            if let Some(em_uso) = p.caminhos.iter().find(|x| x.em_uso) {
                p.endereco = em_uso.endereco.clone();
                p.via = em_uso.via.clone();
            }
            Ok(p)
        })
        .collect()
}

/// Um outro caixa se apresentou vindo de `endereco` (veja `caminhos::aprender`).
pub(crate) fn registrar_par(conn: &Connection, dispositivo: &str, nome: &str, endereco: &str) -> Resultado<()> {
    caminhos::aprender(conn, dispositivo, nome, endereco, agora_ms())
}

// ---------------------------------------------------------------------------
// Servidor, descoberta e puxada.
// ---------------------------------------------------------------------------

pub(crate) fn abrir_conexao(caminho: &Path) -> Resultado<Connection> {
    // 0.9.18: banco trocado por uma restauração que não terminou (ela
    // termina ao abrir o Rustinho de novo): a troca de dados espera.
    if estrutura::restauracao_pela_metade(caminho) {
        return Err(Erro::validacao(estrutura::RESTAURACAO_PELA_METADE));
    }
    let mut conn = Connection::open(caminho)?;
    conn.busy_timeout(Duration::from_secs(10))?;
    // A3: banco com defeito de integridade (modo seguro): só leitura.
    if estrutura::defeito(caminho).is_some() {
        conn.pragma_update(None, "query_only", true)?;
    }
    // D-05: espera a vez de gravar em vez de falhar (veja `Banco::preparar`).
    conn.set_transaction_behavior(rusqlite::TransactionBehavior::Immediate);
    estrutura::registrar_funcoes(&conn)?;
    Ok(conn)
}
