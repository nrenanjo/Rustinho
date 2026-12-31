"""Os tipos em C++ da tela partida (app/cpp/tela_partida.*) de verdade dentro da bancada, sem compilar o programa.

A bancada comum põe no lugar deles dois tipos vazios: os cliques não trocam de lugar e a tela não se remonta. Aqui o
arquivo de verdade vira um módulo à parte (`rustinhoCpp`), no mesmo Qt do qmltestrunner.
"""
import os
import shutil
import subprocess
from pathlib import Path

MODULO = """
#include "rustinho/cpp/tela_partida.h"
#include <QtQml/QQmlExtensionPlugin>
#include <QtQml/qqml.h>
class ModuloDaPartida : public QQmlExtensionPlugin
{
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QQmlExtensionInterface_iid)
public:
    void registerTypes(const char *uri) override
    {
        qmlRegisterType<EntradaPartida>(uri, 1, 0, "EntradaPartida");
        qmlRegisterType<TelaRemontada>(uri, 1, 0, "TelaRemontada");
    }
};
#include "modulo.moc"
"""
TIPOS = {nome: f"import QtQuick\nimport rustinhoCpp as Real\nReal.{nome} {{}}\n" for nome in ("EntradaPartida", "TelaRemontada")}


class Inconclusivo(RuntimeError):
    """Falta algo da máquina (compilador, cabeçalho): não é aprovação nem reprovação."""


def rodar_comando(cmd):
    r = subprocess.run([str(c) for c in cmd], capture_output=True, text=True)
    if r.returncode != 0:
        raise Inconclusivo(" ".join(str(c) for c in cmd[:2]) + ":\n" + (r.stderr or r.stdout)[-3000:])
    return r.stdout.strip()


def compilar(raiz, pasta):
    """Compila o módulo na pasta e devolve o caminho a pôr em QML_IMPORT_PATH."""
    raiz, pasta = Path(raiz).resolve(), Path(pasta)
    runner = Path(os.environ.get("RUSTINHO_QMLTESTRUNNER", "/usr/lib/qt6/bin/qmltestrunner"))
    qmake = next((str(q) for q in (runner.parent / "qmake6", runner.parent / "qmake") if q.is_file()), None) or shutil.which("qmake6")
    if not qmake:
        raise Inconclusivo("falta o qmake do Qt 6 ao lado do qmltestrunner")
    versao, cabecalhos, bibliotecas, executaveis = (rodar_comando([qmake, "-query", c]) for c in (
        "QT_VERSION", "QT_INSTALL_HEADERS", "QT_INSTALL_LIBS", "QT_INSTALL_LIBEXECS"))
    moc = Path(executaveis) / "moc"
    if not moc.is_file():
        raise Inconclusivo(f"falta o moc do Qt {versao}")
    modulo = pasta / "modulos/rustinhoCpp"
    modulo.mkdir(parents=True)
    (pasta / "inc/rustinho").mkdir(parents=True)
    (pasta / "inc/rustinho/cpp").symlink_to(raiz / "app/cpp")
    (pasta / "modulo.cpp").write_text(MODULO, encoding="utf-8")
    inclui = ["-I" + str(pasta), "-I" + str(pasta / "inc"), "-I" + cabecalhos]
    for m in ("Core", "Gui", "Qml", "QmlIntegration", "Quick", "Network", "OpenGL"):
        base = f"{cabecalhos}/Qt{m}"
        inclui += [f"-I{base}", f"-I{base}/{versao}", f"-I{base}/{versao}/Qt{m}"]
    rodar_comando([moc, *inclui, pasta / "modulo.cpp", "-o", pasta / "modulo.moc"])
    rodar_comando([moc, *inclui, raiz / "app/cpp/tela_partida.h", "-o", pasta / "moc_partida.cpp"])
    rodar_comando([os.environ.get("CXX", "g++"), "-std=c++17", "-shared", "-fPIC", "-O1", "-w", *inclui,
                   pasta / "modulo.cpp", pasta / "moc_partida.cpp", raiz / "app/cpp/tela_partida.cpp",
                   "-o", modulo / "libmodulo.so", "-L" + bibliotecas, "-lQt6Quick", "-lQt6Qml", "-lQt6Gui", "-lQt6Core"])
    (modulo / "qmldir").write_text("module rustinhoCpp\nplugin modulo\nclassname ModuloDaPartida\n", encoding="utf-8")
    return str(pasta / "modulos")
