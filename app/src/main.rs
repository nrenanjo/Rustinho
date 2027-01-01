//! Rustinho: abre a janela principal.
// No Windows, sem a janela preta do console atrás.
#![cfg_attr(windows, windows_subsystem = "windows")]
//!
//! As regras e o banco de dados ficam no núcleo (pasta `nucleo`). Aqui só
//! se cria a aplicação Qt e se carrega a tela principal (qml/Main.qml).

mod ponte;
// T024 (016): o que o Print do código decide antes de gravar (o nome sugerido, o caminho e os avisos do destino).
mod print;
// T023 (016): o modo de teste do cartão do código; só no build de teste.
#[cfg(feature = "build-de-teste")]
mod teste_cartao;

use std::sync::atomic::{AtomicBool, Ordering};

use cxx_qt_lib::{QByteArray, QGuiApplication, QQmlApplicationEngine, QString, QUrl};

/// J04 (dev.3.3): se a tela principal não carrega, o Rustinho ficava aberto e
/// invisível (nada na tela, o processo rodando). Agora mostra este aviso e
/// sai com erro quando ele é fechado (como o Android, que avisa e sai). Só
/// QtQuick: se o que falhou foi outra parte das telas, o aviso ainda abre.
const AVISO_SEM_TELA: &str = r##"
import QtQuick
import QtQuick.Window
Window {
    width: 560
    height: 220
    visible: true
    title: "Rustinho"
    color: "#f4eff7"
    onClosing: Qt.exit(1)
    Item {
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: Qt.exit(1)
        Keys.onReturnPressed: Qt.exit(1)
    }
    Column {
        anchors.centerIn: parent
        width: parent.width - 48
        spacing: 18
        Text {
            width: parent.width
            wrapMode: Text.WordWrap
            font.pixelSize: 17
            color: "#2a1f33"
            text: "A tela principal do Rustinho não abriu. Feche e abra de novo. Se continuar, instale o Rustinho de novo ou chame o suporte."
        }
        Text {
            text: "Fechar"
            font.pixelSize: 17
            font.bold: true
            color: "#8a1a8f"
            MouseArea { anchors.fill: parent; onClicked: Qt.exit(1) }
        }
    }
}
"##;

/// A tela principal já falhou uma vez (então o que falhou agora foi o aviso).
static SEM_TELA: AtomicBool = AtomicBool::new(false);

fn main() {
    // PEND-09: um programa montado com a raiz de TESTE aceitaria notas
    // assinadas por ela. Isso nunca pode chegar à loja.
    if rustinho_nucleo::nfe_assinatura::ANCORAS_DE_TESTE_COMPILADAS {
        eprintln!("Rustinho montado com as âncoras de TESTE da NF-e: este programa não pode ser usado.");
        std::process::exit(2);
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--receber-png-do-cartao")) {
        std::process::exit(ponte::qobject::rustinho_receber_png());
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--receber-pdf-do-rustinho")) {
        std::process::exit(ponte::receber_pdf());
    }
    // T023 (016): `--teste-cartao-codigo` desenha o cartão do código e sai. Só no build de teste: o programa da loja
    // não tem o argumento nem o código.
    #[cfg(feature = "build-de-teste")]
    teste_cartao::talvez_rodar();
    // Rustinho portátil: nada fora da própria pasta. O Qt guardaria a cópia
    // compilada das telas na pasta de sempre do usuário (no Windows,
    // %LOCALAPPDATA%\rustinho, a mesma do Rustinho instalado).
    if rustinho_nucleo::portatil::ligado() {
        std::env::set_var("QML_DISABLE_DISK_CACHE", "1");
    }
    // Linux (AppImage): janelas de arquivo e de pasta do sistema (T-16).
    if let Some(tema) =
        tema_do_portal(std::env::var_os("APPIMAGE").is_some(), std::env::var_os("QT_QPA_PLATFORMTHEME").as_deref())
    {
        std::env::set_var("QT_QPA_PLATFORMTHEME", tema);
    }
    // O desenho por processador do Qt com linha própria pode travar ao fechar; sem a variável, ele usa a linha da janela.
    if laco_de_desenho_que_trava(std::env::var_os("QT_QUICK_BACKEND").as_deref()) {
        std::env::remove_var("QSG_RENDER_LOOP");
        resposta_do_desenho_por_processador();
    }
    ponte::qobject::rustinho_preparar_coleta();
    let mut app = QGuiApplication::new();
    if let Some(mut app) = app.as_mut() {
        app.as_mut().set_application_name(&QString::from("rustinho"));
        app.as_mut().set_application_display_name(&QString::from("Rustinho"));
        app.as_mut().set_organization_name(&QString::from("rustinho"));
    }
    ponte::qobject::rustinho_preparar_janela();
    if ponte::qobject::rustinho_desenhar_sem_placa() {
        resposta_do_desenho_por_processador();
        eprintln!("Rustinho: o OpenGL não abriu neste computador; a tela será desenhada pelo processador.");
        if std::env::var_os("QSG_RENDER_LOOP").is_some() {
            std::env::remove_var("QSG_RENDER_LOOP");
        }
    }

    // Os dicionários são locais e carregam em paralelo à abertura da tela.
    rustinho_nucleo::corretor::vocabulario::aquecer();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        // Necessário no Qt 6.4 (nas versões novas já é o padrão).
        engine.as_mut().add_import_path(&QString::from("qrc:/qt/qml"));
        // J04: a tela principal não carregou → o aviso; nem o aviso → sai.
        engine
            .as_mut()
            .on_object_creation_failed(|engine, url| {
                eprintln!("Rustinho: a tela {url} não carregou (o motivo está nas mensagens acima).");
                if SEM_TELA.swap(true, Ordering::SeqCst) {
                    std::process::exit(1);
                }
                engine.load_data(&QByteArray::from(AVISO_SEM_TELA), &QUrl::from("rustinho:aviso-sem-tela.qml"));
            })
            .release();
        #[cfg(feature = "build-de-teste")]
        if let Some(qml) = teste_cartao::janela() {
            engine.as_mut().load_data(&QByteArray::from(qml.as_str()), &QUrl::from("rustinho:teste-cartao.qml"));
        } else {
            engine.as_mut().load(&QUrl::from("qrc:/qt/qml/rustinho/qml/Main.qml"));
        }
        #[cfg(not(feature = "build-de-teste"))]
        engine.load(&QUrl::from("qrc:/qt/qml/rustinho/qml/Main.qml"));
    }

    if let Some(mut app) = app.as_mut() {
        #[cfg(feature = "build-de-teste")]
        teste_cartao::talvez_fechar_gravando();
        let codigo = codigo_de_saida(app.as_mut().exec(), SEM_TELA.load(Ordering::SeqCst));
        // R2.8 (016): o cartão do código que ainda está sendo gravado termina antes de o programa sair (senão ele se
        // perderia, e num pen drive um pedaço do arquivo ficaria na pasta). Enquanto o aplicativo Qt existe: o desenho
        // usa as fontes dele.
        #[cfg(feature = "build-de-teste")]
        if std::env::var_os("RUSTINHO_TESTE_PRINT_PARADO").is_some() {
            eprintln!("teste: início do encerramento");
        }
        ponte::encerrar_impressoes();
        let fechamento = print::ao_fechar();
        if let Some(aviso) = fechamento.aviso {
            // A fila da janela principal parou. Exibir apenas o aviso, sem
            // reabrir a loja, o cartão ou qualquer janela da sessão anterior.
            drop(engine);
            let mut janela = QQmlApplicationEngine::new();
            if let Some(mut janela) = janela.as_mut() {
                let qml = aviso_do_cartao(aviso);
                janela
                    .as_mut()
                    .on_object_creation_failed(|_, _| {
                        eprintln!("Rustinho: não foi possível exibir o aviso do cartão.");
                        std::process::exit(1);
                    })
                    .release();
                janela.load_data(&QByteArray::from(qml.as_str()), &QUrl::from("rustinho:aviso-do-cartao.qml"));
                app.as_mut().exec();
            }
        }
        if fechamento.ainda_gravando {
            ponte::qobject::rustinho_sair_ja(codigo);
        }
        if codigo != 0 {
            std::process::exit(codigo);
        }
    }
}

fn aviso_do_cartao(aviso: &str) -> String {
    let teste = "";
    #[cfg(feature = "build-de-teste")]
    let teste = if std::env::var_os("RUSTINHO_TESTE_AVISO_CARTAO").is_some() {
        r#"onFrameSwapped: if (visible && mensagem.visible && mensagem.paintedHeight > 0) {
            console.log("teste: aviso visível: " + mensagem.text)
            Qt.callLater(function() { Qt.quit() })
        }
        Timer { interval: 4000; running: true; onTriggered: Qt.quit() }"#
    } else {
        teste
    };
    format!(
        r##"
import QtQuick
import QtQuick.Controls.Basic
Window {{
    id: janela
    visible: true
    title: "Rustinho"
    width: 500
    height: itens.implicitHeight + 48
    color: "#f4eff7"
    onClosing: Qt.quit()
    Column {{
        id: itens
        anchors.centerIn: parent
        width: parent.width - 48
        spacing: 20
        Text {{
            id: mensagem
            width: parent.width
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            font.pixelSize: 17
            color: "#2a1f33"
            text: {texto}
        }}
        Button {{
            text: "Entendi"
            focus: true
            onClicked: janela.close()
            Keys.onReturnPressed: janela.close()
            Keys.onEscapePressed: janela.close()
        }}
    }}
    {teste}
}}
"##,
        texto = serde_json::json!(aviso)
    )
}

/// O programa que não abriu a tela principal sai com erro, também quando o aviso é fechado pelo X da janela (o Qt sai
/// com 0 quando a última janela fecha).
fn codigo_de_saida(codigo: i32, sem_tela: bool) -> i32 {
    if codigo == 0 && sem_tela {
        1
    } else {
        codigo
    }
}

/// O desenho por processador, quando pedido no ambiente: é o único que trava ao fechar com `QSG_RENDER_LOOP=threaded`.
fn laco_de_desenho_que_trava(desenho: Option<&std::ffi::OsStr>) -> bool {
    desenho == Some(std::ffi::OsStr::new("software"))
}

// A janela por software atende a edição e pinta na mesma linha. Deixar
// um milissegundo para agrupar atualizações antes de pintar o que se digitou.
// Preservar a opção de quem já configurou o Qt.
fn resposta_do_desenho_por_processador() {
    if std::env::var_os("QT_QPA_UPDATE_IDLE_TIME").is_none() {
        std::env::set_var("QT_QPA_UPDATE_IDLE_TIME", "1");
    }
}

/// T-16: no Linux, as janelas de arquivo e de pasta do sistema (KDE, GNOME,
/// XFCE...) vêm pelo portal (xdg-desktop-portal). O Rustinho é um
/// QGuiApplication: o tema do Plasma só dá a janela do KDE a programas
/// QApplication, e sem o tema do portal o Qt mostra a janela de arquivos dele.
///
/// Só no AppImage (`APPIMAGE` definido): ele traz o tema do portal e nenhum
/// tema de desktop, e o Qt volta sozinho à janela dele quando a sessão não
/// tem portal. Fora do AppImage (Qt do sistema, testes) nada muda: com o tema
/// do Plasma instalado e o portal fora do ar, o Qt pediria a janela de
/// widgets do Plasma, que não existe num QGuiApplication.
///
/// Quem já escolheu um tema em `QT_QPA_PLATFORMTHEME` (mesmo vazio, para
/// ficar com a janela do Qt) fica com a escolha. A exceção é "gtk2", que o
/// gancho do linuxdeploy põe no GNOME e no XFCE e que não existe no Qt 6.
fn tema_do_portal(appimage: bool, atual: Option<&std::ffi::OsStr>) -> Option<&'static str> {
    if !cfg!(target_os = "linux") || !appimage {
        return None;
    }
    match atual {
        None => Some("xdgdesktopportal"),
        Some(t) if t == "gtk2" => Some("xdgdesktopportal"),
        Some(_) => None,
    }
}

#[cfg(test)]
mod testes {
    use super::{codigo_de_saida, laco_de_desenho_que_trava, tema_do_portal};
    use std::ffi::OsStr;

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[test]
    fn tel26_mor07_modulo_desktop_so_com_componentes_em_uso() {
        let modulo = include_str!(concat!(
            env!("OUT_DIR"),
            "/qt-build-utils/qml_modules/rustinho/qml_module_resources_rustinho.qrc"
        ));
        #[cfg(feature = "build-de-teste")]
        let modulo = format!("{modulo}{}", include_str!(concat!(env!("OUT_DIR"), "/lista_teste.qrc")));
        let reservado = ["AvisosInicio019", "ContinuarInicio019", "RodapeTema019", "CartaoAviso019"];
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let no_modulo = |nome: &str| {
            modulo.contains(&format!("alias=\"qml/{nome}.qml\"")) || modulo.contains(&format!("alias=\"{nome}.qml\""))
        };
        for nome in ["Main", "SecaoEncomendas", "TelaInicio", "Campo", "BuscaDaLista"] {
            assert!(no_modulo(nome), "faltou {nome} no módulo desktop");
        }
        for nome in reservado {
            assert!(pasta.join(format!("qml/{nome}.qml")).is_file(), "preservar {nome} para as bancadas");
        }
        for dir in ["qml", "base"] {
            for arq in std::fs::read_dir(pasta.join(dir)).unwrap() {
                let arq = arq.unwrap().path();
                if arq.extension() != Some(OsStr::new("qml"))
                    || reservado.iter().any(|n| arq.ends_with(format!("{n}.qml")))
                {
                    continue;
                }
                let fonte = std::fs::read_to_string(&arq).unwrap();
                for nome in reservado {
                    assert!(!fonte.contains(nome), "reincluir {nome} no programa ao usá-lo em {arq:?}");
                }
            }
        }
        let extras: Vec<_> = reservado.into_iter().filter(|n| no_modulo(n)).collect();
        assert!(extras.is_empty(), "sem uso no módulo desktop: {extras:?}");
    }

    #[test]
    fn sem_a_tela_principal_sai_com_erro_por_qualquer_caminho() {
        assert_eq!(codigo_de_saida(0, true), 1, "o aviso fechado pelo X");
        assert_eq!(codigo_de_saida(1, true), 1, "o botão e o Esc");
        assert_eq!(codigo_de_saida(0, false), 0, "o Rustinho fechado como sempre");
        assert_eq!(codigo_de_saida(3, false), 3);
    }

    #[test]
    fn so_o_desenho_por_processador_perde_a_linha_propria() {
        assert!(laco_de_desenho_que_trava(Some(OsStr::new("software"))));
        assert!(!laco_de_desenho_que_trava(None), "pela placa, a linha própria fica");
        assert!(!laco_de_desenho_que_trava(Some(OsStr::new("rhi"))));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn t16_appimage_usa_o_portal_quando_ninguem_escolheu() {
        assert_eq!(tema_do_portal(true, None), Some("xdgdesktopportal"));
        // O linuxdeploy põe "gtk2" no GNOME e no XFCE; o Qt 6 não tem esse tema.
        assert_eq!(tema_do_portal(true, Some(OsStr::new("gtk2"))), Some("xdgdesktopportal"));
    }

    #[test]
    fn t16_escolha_da_pessoa_e_fora_do_appimage_nada_muda() {
        assert_eq!(tema_do_portal(false, None), None, "Qt do sistema e testes");
        assert_eq!(tema_do_portal(false, Some(OsStr::new("gtk2"))), None);
        assert_eq!(tema_do_portal(true, Some(OsStr::new(""))), None, "vazio = janela do Qt, de propósito");
        assert_eq!(tema_do_portal(true, Some(OsStr::new("kde"))), None);
        assert_eq!(tema_do_portal(true, Some(OsStr::new("xdgdesktopportal"))), None, "já está");
    }
}
