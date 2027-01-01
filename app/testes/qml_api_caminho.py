#!/usr/bin/env python3
"""O endereço que o seletor de arquivos devolve vira o caminho certo do computador, também numa pasta de rede.

No Windows, uma pasta compartilhada chega como "file://servidor/pasta". Sem as duas barras da frente, o caminho virava
"servidor/pasta", outro lugar: as cópias de segurança e as notas em XML que estavam lá não apareciam.
Aqui roda a função de verdade, tirada do app/base/Api.qml.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_api_caminho.py [raiz]
"""
import os
import re
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

RAIZ = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]).resolve()
RUNNER = os.environ.get("RUSTINHO_QMLTESTRUNNER", "qmltestrunner")

TELA = """
import QtQuick
import QtTest

TestCase {
    name: "Caminho"
    QtObject { id: sistema; function arquivo_local(e) { return "copia:" + e } }
    property alias copias: sistema
@FUNCAO@
    function test_caminho_data() {
        return [
            {tag: "pasta de rede", vem: "file://servidor/Backups/a%20b.rbk", quer: "//servidor/Backups/a b.rbk"},
            {tag: "disco do Windows", vem: "file:///C:/x/a.xml", quer: "C:/x/a.xml"},
            {tag: "Linux", vem: "file:///home/x/a%23.xml", quer: "/home/x/a#.xml"},
            {tag: "já é caminho", vem: "/home/x/a.xml", quer: "/home/x/a.xml"},
            {tag: "nome solto", vem: "a.xml", quer: "a.xml"},
            {tag: "nada", vem: "", quer: ""},
            {tag: "Android", vem: "content://x", quer: "copia:content://x"}
        ]
    }
    function test_caminho(d) { compare(caminho(d.vem), d.quer) }
}
"""


def principal():
    fonte = (RAIZ / "app/base/Api.qml").read_text(encoding="utf-8")
    achada = re.search(r"^    function caminho\(endereco\) \{\n.*?^    \}\n", fonte, re.M | re.S)
    if not achada:
        print("não achei a função caminho no Api.qml")
        return 1
    with TemporaryDirectory(prefix="caminho-") as tmp:
        prova = Path(tmp) / "tst_caminho.qml"
        prova.write_text(TELA.replace("@FUNCAO@", achada[0].replace("Sistema.", "copias.")), encoding="utf-8")
        r = subprocess.run([RUNNER, "-input", str(prova)], timeout=60, text=True, errors="replace", stdout=subprocess.PIPE,
                           stderr=subprocess.STDOUT, env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_FORCE_STDERR_LOGGING="1"))
    print(r.stdout, end="")
    return 0 if r.returncode == 0 and re.search(r"^Totals: \d+ passed, 0 failed, 0 skipped", r.stdout, re.M) else 1


if __name__ == "__main__":
    sys.exit(principal())
