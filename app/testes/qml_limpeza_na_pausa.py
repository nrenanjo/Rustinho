#!/usr/bin/env python3
"""0.9.20: a limpeza de memória das telas vem na pausa, e nunca no meio de um movimento (`LimpezaNaPausa.qml` de verdade).

    python3 app/testes/qml_limpeza_na_pausa.py [raiz]
A prova no programa inteiro, com a limpeza do Qt, é a `telas_abismo_limpeza.py`.
"""
import os
import shutil
import subprocess
import sys
import tempfile

RAIZ = sys.argv[1] if len(sys.argv) > 1 else os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))

TESTE = r"""import QtQuick
import QtQuick.Window
import QtTest

Item {
    id: w
    width: 400; height: 300
    property int vezes: 0
    property int noMeio: 0
    Rectangle {
        id: folha
        width: 100; height: 100; color: "black"
        NumberAnimation on x { id: anda; from: 0; to: 250; duration: 240; running: false }
    }
    Rectangle { id: cursor; x: 300; width: 2; height: 20; color: "black" }
    LimpezaNaPausa {
        id: limpeza
        programa: w.Window.window
        abismoAndando: anda.running
        limpar: () => { w.vezes++; if (anda.running) w.noMeio++ }
    }
    TestCase {
        name: "Limpeza"
        when: windowShown
        function andar() { anda.start(); tryCompare(anda, "running", false, 3000) }
        function init() {
            anda.stop()
            wait(400)
            limpeza.andados = 0
            w.vezes = w.noMeio = 0
        }
        function test_um_movimento_e_a_pausa() {
            andar()
            verify(limpeza.andados >= 8, "não viu o movimento: " + limpeza.andados)
            wait(900)
            compare(w.vezes, 0, "CEDO: limpou antes da pausa")
            tryCompare(w, "vezes", 1, 3000, "não limpou na pausa")
            wait(1200)
            compare(w.vezes, 1, "DE_NOVO: limpou sem nada ter andado")
        }
        function test_abre_e_fecha_sem_parar() {
            for (let i = 0; i < 20; i++) { andar(); wait(120) }
            verify(w.vezes >= 1, "SEM_PAUSA: o próximo movimento pagaria a limpeza")
            verify(w.vezes <= 5, "DEMAIS: " + w.vezes)
            compare(w.noMeio, 0, "NO_MEIO")
        }
        function test_rolar_sem_parar_nao_limpa() {
            // Fora do abismo, a tela que ainda anda não é interrompida.
            limpeza.abismoAndando = false
            for (let i = 0; i < 8; i++) { andar(); wait(150) }
            compare(w.vezes, 0, "INTERROMPEU")
            limpeza.abismoAndando = Qt.binding(() => anda.running)
        }
        function test_cursor_que_pisca_nao_conta() {
            for (let i = 0; i < 8; i++) { cursor.opacity = i % 2; wait(300) }
            compare(limpeza.andados, 0)
            compare(w.vezes, 0, "CURSOR")
        }
    }
}
"""


def main():
    runner = os.environ.get("RUSTINHO_QMLTESTRUNNER") or shutil.which("qmltestrunner6") or shutil.which("qmltestrunner")
    if not runner:
        sys.exit("falta o qmltestrunner do Qt 6")
    with tempfile.TemporaryDirectory(prefix="rustinho-limpeza-") as pasta:
        shutil.copy(os.path.join(RAIZ, "app/qml/LimpezaNaPausa.qml"), pasta)
        arquivo = os.path.join(pasta, "tst_limpeza.qml")
        with open(arquivo, "w", encoding="utf-8") as f:
            f.write(TESTE)
        r = subprocess.run([runner, "-input", arquivo], env=dict(os.environ, QT_QPA_PLATFORM="offscreen"),
                           capture_output=True, text=True, errors="replace")
        print(r.stdout + r.stderr)
        return r.returncode


if __name__ == "__main__":
    sys.exit(main())
