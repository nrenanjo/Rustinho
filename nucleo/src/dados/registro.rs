//! Registro técnico de falhas (`registro/rustinho.log`, na pasta dos dados).
//!
//! Só entra o que ajuda a achar um defeito: a hora, o comando e o erro
//! interno. Nunca entram os dados digitados (nomes, CPF/CNPJ, senhas,
//! valores). O arquivo é trocado ao passar de 512 KB (guarda os 3 últimos).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};

const TAMANHO_MAXIMO: u64 = 512 * 1024;
const ANTIGOS: u32 = 3;

static PASTA: Mutex<Option<PathBuf>> = Mutex::new(None);
static GANCHO: Once = Once::new();

/// Começa a registrar na pasta `registro`, ao lado do banco.
pub fn iniciar(pasta_dados: &Path) {
    let pasta = pasta_dados.join("registro");
    if std::fs::create_dir_all(&pasta).is_err() {
        return;
    }
    *PASTA.lock().unwrap_or_else(|e| e.into_inner()) = Some(pasta.clone());
    // Depois de saber a pasta: se não der para proteger, fica anotado.
    if let Err(texto) = crate::protecao::so_do_usuario(&pasta, "pasta do registro") {
        anotar(&texto);
    }
    // 016 T089: o desenho da janela chega antes de o banco abrir; fica anotado agora.
    let pendente = desenho_pendente_ao_iniciar(&mut DESENHO.lock().unwrap_or_else(|e| e.into_inner()));
    if let Some(texto) = pendente {
        anotar(&texto);
    }
    // Pânico (defeito no programa): anota só ONDE foi (arquivo e linha).
    // A mensagem do pânico não entra: ela pode trazer um valor digitado
    // (senha, CPF, nome do cliente) vindo de alguma biblioteca. Fora do
    // modo de desenvolvimento, nada vai para a saída de erro (logcat).
    GANCHO.call_once(|| {
        let anterior = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            anotar(&linha_do_panico(info.location().map(|l| (l.file(), l.line()))));
            if cfg!(debug_assertions) {
                anterior(info);
            }
        }));
    });
}

/// O que fica registrado de um pânico: só o lugar no código e a tarefa.
fn linha_do_panico(onde: Option<(&str, u32)>) -> String {
    let onde = onde.map(|(f, l)| format!("{f}:{l}")).unwrap_or_else(|| "lugar desconhecido".into());
    let tarefa = std::thread::current().name().unwrap_or("sem nome").to_string();
    format!("PÂNICO em {onde} (tarefa {tarefa})")
}

fn curto(t: &str) -> String {
    let t: String = t.chars().take(300).collect();
    t.replace(['\n', '\r'], " ")
}

/// Acrescenta uma linha (com a hora). Falhar aqui nunca atrapalha o caixa.
/// Só nos testes: quantas vezes cada texto foi anotado neste processo (C2R3-7).
#[cfg(test)]
fn contagem_de_teste() -> &'static Mutex<std::collections::HashMap<String, usize>> {
    static M: std::sync::OnceLock<Mutex<std::collections::HashMap<String, usize>>> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

/// Só nos testes: quantas vezes `texto` foi anotado.
#[cfg(test)]
pub(crate) fn ler_teste_contagem(texto: &str) -> usize {
    contagem_de_teste().lock().unwrap_or_else(|e| e.into_inner()).get(texto).copied().unwrap_or(0)
}

/// Só nos testes (T024c, AK-8): todos os textos anotados neste processo, de qualquer teste. Na lib em paralelo, a
/// pasta do registro é uma só para todos, e uma anotação pode ir para a pasta de outro teste; o contador não perde
/// nenhuma.
#[cfg(test)]
pub(crate) fn textos_anotados_de_teste() -> Vec<String> {
    contagem_de_teste().lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect()
}

pub fn anotar(texto: &str) {
    #[cfg(test)]
    {
        *contagem_de_teste().lock().unwrap_or_else(|e| e.into_inner()).entry(texto.to_string()).or_default() += 1;
        // O motivo técnico aparece junto da falha do teste (a saída de quem passa não é mostrada).
        eprintln!("registro: {texto}");
    }
    let agora = crate::tempo::agora();
    // Manter a mesma trava da medição até o fechamento do arquivo. Assim outra
    // tarefa não troca o arquivo recém-criado nem escreve no meio desta linha.
    let destino = PASTA.lock().unwrap_or_else(|e| e.into_inner());
    let Some(pasta) = destino.as_deref() else { return };
    let arquivo = pasta.join("rustinho.log");
    if std::fs::metadata(&arquivo).map(|m| m.len() > TAMANHO_MAXIMO).unwrap_or(false) {
        for n in (1..ANTIGOS).rev() {
            let _ =
                std::fs::rename(pasta.join(format!("rustinho.log.{n}")), pasta.join(format!("rustinho.log.{}", n + 1)));
        }
        let _ = std::fs::rename(&arquivo, pasta.join("rustinho.log.1"));
    }
    let novo = !arquivo.exists();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&arquivo) {
        if novo {
            if let Err(aviso) = crate::protecao::so_do_usuario(&arquivo, "registro") {
                // A trava já está tomada. Registrar o aviso sem entrar de novo em anotar.
                let _ = writeln!(f, "{agora} v{} {}", crate::VERSAO, curto(&aviso));
            }
        }
        let _ = writeln!(f, "{agora} v{} {}", crate::VERSAO, curto(texto));
    }
}

/// 016 T089: o último desenho da janela e se já foi para o arquivo.
static DESENHO: Mutex<Option<(String, bool)>> = Mutex::new(None);

/// 016 T089: a linha do desenho da janela, pelo número da api do Qt (`QSGRendererInterface::GraphicsApi`): qual
/// desenho e se é a placa de vídeo. Serve ao suporte para saber da fluidez sem perguntar nada a quem usa.
pub fn texto_do_desenho(api: i32) -> String {
    let (nome, placa) = match api {
        0 => ("desconhecido", false),
        1 => ("processador", false),
        2 => ("OpenVG", true),
        3 => ("OpenGL", true),
        4 => ("Direct3D 11", true),
        5 => ("Vulkan", true),
        6 => ("Metal", true),
        7 => ("nenhum", false),
        8 => ("Direct3D 12", true),
        _ => return format!("DESENHO: api {api}, placa de vídeo: não se sabe"),
    };
    format!("DESENHO: {nome}, placa de vídeo: {}", if placa { "sim" } else { "não" })
}

/// 016 T089: anota o desenho da janela uma vez por mudança. O "desconhecido" (antes de a janela aparecer) não
/// entra. Se o registro ainda não começou (o banco abre depois da janela), fica para o `iniciar`.
pub fn anotar_desenho(api: i32) {
    let escrever = {
        // A PASTA é lida com a trava do DESENHO já tomada (revisão 13, ressalva 1): se o `iniciar` põe a pasta logo
        // depois desta leitura, ele só olha o DESENHO depois de soltarmos a trava e escreve a linha pendente; nunca
        // ficam os dois achando que o outro escreveu.
        let mut g = DESENHO.lock().unwrap_or_else(|e| e.into_inner());
        let ja_comecou = PASTA.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        decidir_desenho(&mut g, api, ja_comecou)
    };
    if let Some(texto) = escrever {
        anotar(&texto);
    }
}

/// 016 T089: a decisão do `anotar_desenho`, sem estado global (testável): o que escrever agora, se algo. A api 0
/// (antes de a janela aparecer) não entra; o mesmo desenho seguido não repete; antes de o registro começar, guarda
/// para o `iniciar`.
fn decidir_desenho(estado: &mut Option<(String, bool)>, api: i32, ja_comecou: bool) -> Option<String> {
    if api == 0 {
        return None;
    }
    let texto = texto_do_desenho(api);
    if estado.as_ref().is_some_and(|(t, _)| *t == texto) {
        return None;
    }
    *estado = Some((texto.clone(), ja_comecou));
    ja_comecou.then_some(texto)
}

/// 016 T089: o desenho guardado antes de o registro começar, para o `iniciar` escrever uma vez só.
fn desenho_pendente_ao_iniciar(estado: &mut Option<(String, bool)>) -> Option<String> {
    match estado.as_mut() {
        Some((texto, escrito)) if !*escrito => {
            *escrito = true;
            Some(texto.clone())
        }
        _ => None,
    }
}

/// 010 (T024a, E-99 M-4): de quanto em quanto tempo uma falha que se repete igual é anotada de novo.
const REPETIR_DEPOIS: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);

/// O último texto anotado de cada chave e quando (só na memória; zera ao abrir o Rustinho de novo).
static ULTIMOS: Mutex<Option<std::collections::HashMap<String, (String, std::time::Instant)>>> = Mutex::new(None);

/// 010 (T024a, E-99 M-4): como o `anotar`, para as falhas que se repetem sozinhas (a troca de dados tenta de novo a
/// cada poucos segundos): anota quando o texto daquela `chave` muda, ou quando o mesmo texto volta depois de 6 horas.
pub fn anotar_limitado(chave: &str, texto: &str) {
    anotar_limitado_em(chave, texto, std::time::Instant::now());
}

fn anotar_limitado_em(chave: &str, texto: &str, agora: std::time::Instant) {
    let anotar_agora = {
        let mut ultimos = ULTIMOS.lock().unwrap_or_else(|e| e.into_inner());
        let mapa = ultimos.get_or_insert_with(Default::default);
        let repetido = mapa
            .get(chave)
            .is_some_and(|(t, quando)| t == texto && agora.saturating_duration_since(*quando) < REPETIR_DEPOIS);
        if !repetido {
            // As chaves antigas saem (as pendências e os endereços mudam com o tempo): o mapa não cresce sem fim.
            if mapa.len() >= 256 {
                mapa.retain(|_, (_, quando)| agora.saturating_duration_since(*quando) < REPETIR_DEPOIS);
            }
            mapa.insert(chave.to_string(), (texto.to_string(), agora));
        }
        !repetido
    };
    if anotar_agora {
        anotar(texto);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// 010 (T024a, T16): a mesma falha seguida anota uma vez; a mudança do texto anota de novo; depois de 6 horas, o
    /// mesmo texto anota outra vez.
    #[test]
    fn t024a_anotar_limitado_anota_quando_muda_ou_depois_de_6_horas() {
        let id = crate::tempo::novo_id();
        let chave = format!("teste:{id}");
        let a = format!("falha de teste A {id}");
        let b = format!("falha de teste B {id}");
        let t0 = std::time::Instant::now();
        anotar_limitado_em(&chave, &a, t0);
        anotar_limitado_em(&chave, &a, t0 + std::time::Duration::from_secs(10));
        assert_eq!(ler_teste_contagem(&a), 1, "duas falhas iguais seguidas: uma linha");
        anotar_limitado_em(&chave, &b, t0 + std::time::Duration::from_secs(20));
        assert_eq!(ler_teste_contagem(&b), 1, "o texto mudou: anota");
        anotar_limitado_em(&chave, &a, t0 + std::time::Duration::from_secs(30));
        assert_eq!(ler_teste_contagem(&a), 2, "voltou ao primeiro texto: mudou de novo, anota");
        anotar_limitado_em(&chave, &a, t0 + std::time::Duration::from_secs(30 + 6 * 60 * 60 - 1));
        assert_eq!(ler_teste_contagem(&a), 2, "antes das 6 horas, não repete");
        anotar_limitado_em(&chave, &a, t0 + std::time::Duration::from_secs(30 + 6 * 60 * 60));
        assert_eq!(ler_teste_contagem(&a), 3, "depois de 6 horas, anota de novo");
        // Outra chave com o mesmo texto não é calada pela primeira.
        anotar_limitado_em(&format!("outra:{id}"), &b, t0 + std::time::Duration::from_secs(40));
        assert_eq!(ler_teste_contagem(&b), 2);
    }

    /// 016 T089 (revisão, D): o nome do desenho e a placa de vídeo, pelos números da api do Qt (iguais no 6.8 e no
    /// 6.12: Unknown 0, Software 1, OpenVG 2, OpenGL 3, Direct3D11 4, Vulkan 5, Metal 6, Null 7, Direct3D12 8).
    #[test]
    fn t089_texto_do_desenho() {
        assert_eq!(texto_do_desenho(1), "DESENHO: processador, placa de vídeo: não");
        assert_eq!(texto_do_desenho(3), "DESENHO: OpenGL, placa de vídeo: sim");
        assert_eq!(texto_do_desenho(4), "DESENHO: Direct3D 11, placa de vídeo: sim");
        assert_eq!(texto_do_desenho(5), "DESENHO: Vulkan, placa de vídeo: sim");
        assert_eq!(texto_do_desenho(6), "DESENHO: Metal, placa de vídeo: sim");
        assert_eq!(texto_do_desenho(8), "DESENHO: Direct3D 12, placa de vídeo: sim");
        assert_eq!(texto_do_desenho(0), "DESENHO: desconhecido, placa de vídeo: não");
        assert_eq!(texto_do_desenho(7), "DESENHO: nenhum, placa de vídeo: não");
        assert_eq!(texto_do_desenho(42), "DESENHO: api 42, placa de vídeo: não se sabe");
    }

    /// 016 T089 (revisão 13, ressalva 2): a sequência do desenho, sem estado global. A api 0 não entra; antes de o
    /// registro começar, fica para o `iniciar`, que escreve uma vez só; o mesmo desenho seguido não repete; a
    /// mudança escreve.
    #[test]
    fn t089_sequencia_do_desenho() {
        let gl = "DESENHO: OpenGL, placa de vídeo: sim";
        let sw = "DESENHO: processador, placa de vídeo: não";
        let mut e = None;
        assert_eq!(decidir_desenho(&mut e, 0, false), None, "api 0 antes de começar");
        assert_eq!(e, None, "a api 0 não guarda nada");
        assert_eq!(desenho_pendente_ao_iniciar(&mut e), None, "nada guardado, nada a escrever");
        assert_eq!(decidir_desenho(&mut e, 3, false), None, "antes de começar, não escreve");
        assert_eq!(decidir_desenho(&mut e, 3, false), None);
        assert_eq!(desenho_pendente_ao_iniciar(&mut e).as_deref(), Some(gl), "o iniciar escreve o guardado");
        assert_eq!(desenho_pendente_ao_iniciar(&mut e), None, "um segundo iniciar não repete");
        assert_eq!(decidir_desenho(&mut e, 3, true), None, "o mesmo desenho seguido não repete");
        assert_eq!(decidir_desenho(&mut e, 0, true), None, "api 0 depois de começar");
        assert_eq!(decidir_desenho(&mut e, 3, true), None, "a api 0 no meio não faz repetir");
        assert_eq!(decidir_desenho(&mut e, 1, true).as_deref(), Some(sw), "mudou: escreve");
        assert_eq!(decidir_desenho(&mut e, 1, true), None);
        assert_eq!(decidir_desenho(&mut e, 3, true).as_deref(), Some(gl), "voltou: escreve de novo");
        // A api chega depois do iniciar (o registro já começou): escreve na hora, e nada fica pendente.
        let mut d = None;
        assert_eq!(decidir_desenho(&mut d, 1, true).as_deref(), Some(sw));
        assert_eq!(desenho_pendente_ao_iniciar(&mut d), None);
    }

    #[test]
    fn grava_e_troca_o_arquivo() {
        // A pasta e o gancho de pânico são globais. Outros testes abrem lojas próprias.
        // Conservar a concorrência real entre os escritores, sem trocar a pasta por baixo deles.
        const FILHO: &str = "RUSTINHO_TESTE_REGISTRO_FILHO";
        if std::env::var_os(FILHO).is_none() {
            let saida = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "dados::registro::testes::grava_e_troca_o_arquivo"])
                .env(FILHO, "1")
                .output()
                .unwrap();
            let relatorio = String::from_utf8_lossy(&saida.stdout);
            assert!(
                saida.status.success() && relatorio.contains("1 passed"),
                "{relatorio} {}",
                String::from_utf8_lossy(&saida.stderr)
            );
            return;
        }
        let pasta = std::env::temp_dir().join(format!("rustinho-registro-{}", crate::tempo::novo_id()));
        iniciar(&pasta);
        anotar("comando x: erro interno de teste");
        let t = std::fs::read_to_string(pasta.join("registro/rustinho.log")).unwrap();
        assert!(t.contains("erro interno de teste"));
        std::fs::write(pasta.join("registro/rustinho.log"), vec![b'a'; (TAMANHO_MAXIMO + 1) as usize]).unwrap();
        anotar("depois");
        assert!(pasta.join("registro/rustinho.log.1").exists());
        assert!(std::fs::read_to_string(pasta.join("registro/rustinho.log")).unwrap().contains("depois"));
        // C-16: o pânico fica registrado sem a mensagem (que pode ter dados).
        let r = std::panic::catch_unwind(|| panic!("senha=segredo123 cpf=529.982.247-25 cliente Fulano"));
        assert!(r.is_err());
        let t = std::fs::read_to_string(pasta.join("registro/rustinho.log")).unwrap();
        // (No Windows o caminho vem com "\".)
        assert!(t.replace('\\', "/").contains("PÂNICO em nucleo/src/dados/registro.rs"), "{t}");
        for segredo in ["segredo123", "529.982.247-25", "Fulano"] {
            assert!(!t.contains(segredo), "{segredo} vazou: {t}");
        }
        // O registro é compartilhado por todas as tarefas. Ao passar do limite, apenas
        // a primeira deve trocar o arquivo e cada mensagem deve ocupar uma linha inteira.
        let arquivo = pasta.join("registro/rustinho.log");
        let cheio = vec![b'b'; (TAMANHO_MAXIMO + 1) as usize];
        std::fs::write(&arquivo, &cheio).unwrap();
        const TAREFAS: usize = 2;
        const LINHAS: usize = 24;
        let largada = std::sync::Barrier::new(TAREFAS);
        std::thread::scope(|s| {
            for id in 0..TAREFAS {
                let barreira = &largada;
                s.spawn(move || {
                    for n in 0..LINHAS {
                        barreira.wait();
                        anotar(&format!("tarefa-{id}-mensagem-{n}"));
                    }
                });
            }
        });
        assert!(std::fs::read(pasta.join("registro/rustinho.log.1")).unwrap() == cheio, "rotação em dobro");
        let log = std::fs::read_to_string(&arquivo).unwrap();
        let mut lidas = log
            .lines()
            .map(|linha| {
                let (_, texto) = linha.split_once(' ').expect("hora e mensagem");
                texto.to_owned()
            })
            .collect::<Vec<_>>();
        let mut esperadas = (0..TAREFAS)
            .flat_map(|id| (0..LINHAS).map(move |n| format!("v{} tarefa-{id}-mensagem-{n}", crate::VERSAO)))
            .collect::<Vec<_>>();
        lidas.sort();
        esperadas.sort();
        assert_eq!(lidas, esperadas, "mensagens ausentes, repetidas ou misturadas");
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
