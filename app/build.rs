//! Compila a parte em C++/Qt e junta as telas (QML) e as fontes no programa.

use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

#[cfg(feature = "build-de-teste")]
#[path = "testes/diagnostico_lista.rs"]
mod diagnostico_lista;

/// Lista os arquivos de uma pasta com a extensão pedida, em ordem.
fn arquivos(pasta: &str, extensoes: &[&str]) -> Vec<String> {
    println!("cargo::rerun-if-changed={pasta}");
    let mut lista: Vec<String> = std::fs::read_dir(pasta)
        .unwrap_or_else(|e| panic!("não achei a pasta {pasta}: {e}"))
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()).map(|x| extensoes.contains(&x)).unwrap_or(false))
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .collect();
    lista.sort();
    lista
}

/// As pastas dos cabeçalhos internos do Qt (`QtGui/private/...`), no mesmo Qt que o cxx-qt usa. O `cpp/tela_partida.cpp`
/// precisa do `qeventpoint_p.h`. Sem ele a montagem para aqui: o abismo não pode sair com o toque no lugar errado.
fn cabecalhos_internos_do_qt() -> Vec<std::path::PathBuf> {
    let qt = qt_build_utils::QtBuild::new(vec!["Core".into(), "Gui".into()]).expect("não achei o Qt");
    let v = qt.version();
    let versao = format!("{}.{}.{}", v.major, v.minor, v.patch);
    let mut pastas = Vec::new();
    for base in qt.include_paths() {
        for modulo in ["QtCore", "QtGui"] {
            let pasta = base.join(modulo).join(&versao);
            if pasta.join(modulo).join("private").is_dir() {
                pastas.push(pasta.join(modulo));
                pastas.push(pasta);
            }
        }
    }
    assert!(
        pastas.iter().any(|p| p.join("QtGui/private/qeventpoint_p.h").is_file()),
        "faltam os cabeçalhos internos do Qt {versao} (QtGui/private/qeventpoint_p.h). No Debian e no Ubuntu eles \
         ficam no pacote qt6-base-private-dev; no Fedora, no qt6-qtbase-private-devel."
    );
    pastas
}

fn main() {
    // Telas e componentes (pasta qml) e singletons (pasta base).
    // TEL-26 / MOR-07. As bancadas ainda leem estes arquivos diretamente.
    // Reincluir cada componente quando a primeira tela passar a usá-lo.
    let mut telas = arquivos("qml", &["qml"]);
    #[cfg(feature = "build-de-teste")]
    if matches!(std::env::var("CARGO_CFG_TARGET_OS").as_deref(), Ok("linux" | "windows")) {
        telas.retain(|nome| !matches!(nome.as_str(), "qml/Main.qml" | "qml/SecaoEncomendas.qml"));
    }
    if matches!(std::env::var("CARGO_CFG_TARGET_OS").as_deref(), Ok("linux" | "windows")) {
        telas.retain(|caminho| {
            !matches!(
                caminho.as_str(),
                "qml/AvisosInicio019.qml"
                    | "qml/ContinuarInicio019.qml"
                    | "qml/RodapeTema019.qml"
                    | "qml/CartaoAviso019.qml"
            )
        });
    }
    let mut qml: Vec<QmlFile> = telas.into_iter().map(QmlFile::from).collect();
    qml.push(QmlFile::from("base/Tema.qml").singleton(true));
    qml.push(QmlFile::from("base/Paleta019.qml"));
    qml.push(QmlFile::from("base/Api.qml").singleton(true));
    qml.push(QmlFile::from("base/PreferenciasCorretor.qml").singleton(true));
    qml.push(QmlFile::from("base/ServicosDaTela.qml").singleton(true));
    // Só no celular: a câmera como leitor de código de barras (QtMultimedia).
    let android = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android");
    if android {
        qml.extend(arquivos("qml_android", &["qml"]).into_iter().map(QmlFile::from));
    }

    let mut construtor = CxxQtBuilder::new_qml_module(QmlModule::new("rustinho").qml_files(qml))
        .qrc_resources(arquivos("fontes", &["ttf", "woff2"]))
        .qrc_resources(arquivos("icone", &["png"]))
        .files(["src/ponte.rs"])
        // Impressão em PDF (QTextDocument + QPdfWriter, do QtGui).
        .cpp_file("cpp/pdf.cpp")
        .cpp_file("cpp/janela.cpp")
        // A limpeza de memória do Qt 6.8.3 (antes do primeiro motor de telas).
        .cpp_file("cpp/coleta.cpp")
        // T023 (016, D17, D35): o cartão do código de recuperação (QPainter).
        .cpp_file("cpp/cartao.cpp")
        // T024 (016, D17, D18): a gravação do "Print" e a marca anti-captura do Windows.
        .cpp_file("cpp/print.cpp")
        // O abismo de notificações: a troca do lugar visto pelo de dentro e a remontagem da tela por processador (as
        // classes do cabeçalho são usadas no QML).
        .qt_module("Quick")
        .cpp_file("cpp/tela_partida.h")
        .cpp_file("cpp/tela_partida.cpp");
    println!("cargo::rerun-if-changed=cpp");
    // SAFETY: só acrescenta pastas de cabeçalhos ao compilador.
    construtor = unsafe {
        construtor.cc_builder(|cc| {
            for pasta in cabecalhos_internos_do_qt() {
                cc.include(pasta);
            }
        })
    };
    // T023: o modo de teste do cartão e o plano do desenho só entram no build de teste (`--features build-de-teste`).
    // O programa da loja não tem o `cartao_teste.cpp` nem o RUSTINHO_BUILD_DE_TESTE (sem ele, o plano não existe).
    if std::env::var_os("CARGO_FEATURE_BUILD_DE_TESTE").is_some() {
        #[cfg(feature = "build-de-teste")]
        if matches!(std::env::var("CARGO_CFG_TARGET_OS").as_deref(), Ok("linux" | "windows")) {
            construtor = construtor.qrc(diagnostico_lista::preparar());
        }
        construtor = construtor.cpp_file("cpp/cartao_teste.cpp");
        // SAFETY: só acrescenta uma definição ao compilador.
        construtor = unsafe {
            construtor.cc_builder(|cc| {
                cc.define("RUSTINHO_BUILD_DE_TESTE", None);
            })
        };
    }
    // Montagem do Android (android/rust): os cabeçalhos "rustinho/cpp/..."
    // ficam numa pasta à parte, porque lá o pacote tem outro nome.
    if std::path::Path::new("include").is_dir() {
        let pasta = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("include");
        // SAFETY: só acrescenta uma pasta de cabeçalhos ao compilador.
        construtor = unsafe {
            construtor.cc_builder(move |cc| {
                cc.include(&pasta);
            })
        };
    }
    // No Windows (MSVC), sem /utf-8 o compilador lê os .cpp como a página de
    // código do sistema (CP-1252). Os textos das telas que o qmlcachegen
    // transforma em C++ (QStringLiteral, que é u"...") saíam com os acentos
    // trocados: "Ninguém" virava "NinguÃ©m". Os arquivos são UTF-8; aqui só se
    // diz isso ao compilador (Linux e Android já leem UTF-8).
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // SAFETY: só acrescenta uma opção ao compilador.
        construtor = unsafe {
            construtor.cc_builder(|cc| {
                cc.flag("/utf-8");
            })
        };
    }
    // No Windows, imprime direto na impressora padrão (QPrinter) e consulta
    // a preferência de animações do sistema (`SystemParametersInfoW` em `user32`).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        construtor = construtor.qt_module("PrintSupport");
        println!("cargo::rustc-link-lib=user32");
    }
    if android {
        construtor = construtor.qt_module("Multimedia");
        // O rcc do computador comprime com zstd, que o Qt for Android não lê.
        if std::env::var_os("CXX_QT_AUTORCC_OPTIONS").is_none() {
            std::env::set_var("CXX_QT_AUTORCC_OPTIONS", "--no-zstd");
        }
    }
    construtor.build();

    // Ícone do programa no Windows (o .exe e a barra de tarefas).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo::rerun-if-changed=../instalador/rustinho.ico");
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../instalador/rustinho.ico");
        r.set("FileDescription", "Rustinho");
        r.set("ProductName", "Rustinho");
        if let Err(e) = r.compile() {
            println!("cargo::warning=sem ícone no .exe: {e}");
        }
    }
}
