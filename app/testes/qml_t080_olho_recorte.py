#!/usr/bin/env python3
"""016 T080 (revisão 12 do Sonnet, E1): o olho não vaza do recorte no desenho por processador.

No desenho por processador (QT_QUICK_BACKEND=software, o computador sem placa de vídeo), o `Shape` do Qt não respeita o
recorte de quem o contém (a mesma família da T078). O olho tem um `Shape` próprio: o halo claro atrás do olho aberto. O
olho mora no cabeçalho, mas vai para dentro das janelinhas que pedem (`casaDoOlho`), e nada garante que nunca fique sob
um recorte.

A cena: fundo preto, uma lista rolada e recortada (`clip: true`, de y 100 a 200) com um `Olho` de verdade por linha e,
ao lado, uma lixeira do `Icone` (o controle da T078). A imagem é a do próprio QtTest (`grabImage`):
  O1  com os valores à mostra (o halo aceso), nada do olho aparece fora da lista;
  O2  com os valores ocultos, também não;
  O3  o halo continua desenhado: no olho que está inteiro à vista, há pontos claros dele (o teste não passa por não
      desenhar o halo);
  O4  o controle: a lixeira da T078 não vaza (o mesmo método pega o defeito antigo).

    python3 app/testes/qml_t080_olho_recorte.py [raiz]   (RUSTINHO_QMLTESTRUNNER escolhe o Qt)
"""

import os
import shutil
import subprocess
import sys
import tempfile

RAIZ = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", ".."))

TESTE = """import QtQuick
import QtTest
import rustinho

TestCase {
    id: caso
    name: "T080OlhoNoRecorte"
    width: 300
    height: 300
    visible: true
    when: windowShown

    Rectangle { anchors.fill: parent; color: "black" }
    Flickable {
        id: lista
        x: 0; y: 100; width: 300; height: 100
        clip: true
        contentHeight: 12 * 50
        contentY: 125   // a linha 2 está meio para cima da lista, a 3 inteira à vista e a 4 meio para baixo
        Column {
            Repeater {
                model: 12
                Item {
                    width: 300; height: 50
                    Olho { x: 40; y: 4 }
                    Icone { x: 200; y: 11; nome: "lixeira"; tamanho: 28; espessura: 3; cor: "#ff0000" }
                }
            }
        }
    }

    property bool ocultoAntes: false
    function initTestCase() { ocultoAntes = Tema.oculto }
    function cleanupTestCase() { Tema.oculto = ocultoAntes }

    // Conta os pontos do olho (x < 150, qualquer coisa acesa sobre o preto), os claros do halo e os da lixeira.
    function medir() {
        wait(100)
        const img = grabImage(caso)
        const m = { olhoFora: 0, olhoDentro: 0, haloInteiro: 0, lixeiraFora: 0, lixeiraDentro: 0 }
        for (let y = 0; y < 300; y++) {
            for (let x = 0; x < 300; x++) {
                const c = img.pixel(x, y), fora = y < 100 || y >= 200
                const r = c.r * 255, g = c.g * 255, b = c.b * 255
                if (x < 150 && (r > 20 || g > 20 || b > 20)) {
                    if (fora) m.olhoFora++
                    else m.olhoDentro++
                    // O olho da linha 3 (y 125 a 175 na janela, centro em 68, 150) está inteiro à vista. Por dentro
                    // da pílula, longe da borda clara dela, o halo é claro (verde alto) e a pílula lilás não (verde
                    // 0x80 no máximo).
                    if (x >= 54 && x < 82 && y >= 140 && y < 160 && g > 170 && r > 200 && b > 220)
                        m.haloInteiro++
                }
                if (x >= 150 && r > 120 && g < 80) {
                    if (fora) m.lixeiraFora++
                    else m.lixeiraDentro++
                }
            }
        }
        console.log("MEDIDA " + JSON.stringify(m))
        return m
    }

    function test_1_valores_a_mostra() {
        Tema.oculto = false
        const m = medir()
        verify(m.olhoDentro > 0, "O1: o olho não apareceu dentro da lista")
        compare(m.olhoFora, 0, "O1: pontos do olho fora da lista (vazou do recorte)")
        verify(m.haloInteiro > 20, "O3: o halo do olho aberto não foi desenhado (" + m.haloInteiro + " pontos claros)")
        verify(m.lixeiraDentro > 0, "O4: a lixeira não apareceu dentro da lista")
        compare(m.lixeiraFora, 0, "O4: a lixeira vazou do recorte")
    }

    function test_2_valores_ocultos() {
        Tema.oculto = true
        const m = medir()
        verify(m.olhoDentro > 0, "O2: o olho não apareceu dentro da lista")
        compare(m.olhoFora, 0, "O2: pontos do olho fora da lista (vazou do recorte)")
    }
}
"""


def runner():
    candidatos = [os.environ.get("RUSTINHO_QMLTESTRUNNER", "")]
    if os.environ.get("QT_ROOT_DIR"):
        candidatos.append(os.path.join(os.environ["QT_ROOT_DIR"], "bin", "qmltestrunner"))
    candidatos += [
        "/usr/lib/qt6/bin/qmltestrunner",
        "/usr/lib64/qt6/bin/qmltestrunner",
        shutil.which("qmltestrunner6") or "",
        shutil.which("qmltestrunner") or "",
    ]
    for c in candidatos:
        if c and os.access(c, os.X_OK):
            return c
    sys.exit("falta o qmltestrunner do Qt 6")


def main():
    qmltestrunner = runner()
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-t080-olho-")
    try:
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        linhas = ["module rustinho"]
        for sub in ("app/base", "app/qml"):
            for nome in sorted(os.listdir(os.path.join(RAIZ, sub))):
                if not nome.endswith(".qml") or nome == "Main.qml":
                    continue
                origem = os.path.join(RAIZ, sub, nome)
                shutil.copy(origem, os.path.join(mod, nome))
                with open(origem, encoding="utf-8") as f:
                    unico = "pragma Singleton" in f.read(2000)
                linhas.append(("singleton " if unico else "") + nome[:-4] + " 1.0 " + nome)
        with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
            f.write("\n".join(linhas) + "\n")
        arquivo = os.path.join(pasta, "tst_t080_olho.qml")
        with open(arquivo, "w", encoding="utf-8") as f:
            f.write(TESTE)
        r = subprocess.run(
            [qmltestrunner, "-import", pasta, "-input", arquivo],
            env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software"),
            capture_output=True, text=True, errors="replace", timeout=180,
        )
        print(r.stdout + r.stderr)
        passou = r.returncode == 0 and "Totals:" in r.stdout and " 0 failed" in r.stdout and " 0 skipped" in r.stdout
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
    print("RESULTADO:", "APROVADO" if passou else "REPROVADO")
    sys.exit(0 if passou else 1)


if __name__ == "__main__":
    main()
