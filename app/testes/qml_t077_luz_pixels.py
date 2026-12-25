#!/usr/bin/env python3
"""016 T077 (revisão 12 do Sonnet, D1): o que a luz da navegação guiada desenha, conferido na imagem.

O `Guia.qml` de verdade, no desenho por software (o mesmo das telas), sobre um cabeçalho fixo e uma área que rola com
campos. A imagem é tirada pelo próprio QtTest (`grabImage`) e os pontos são conferidos um a um:
  1. o contorno do campo aceso tem 2 px de `Tema.buscaBorda`; o 3º px para dentro já é o campo, sem nada por cima;
  2. o escurecimento: longe da luz (na área que rola e no cabeçalho) a cor é a do fundo com o véu do tema por cima;
     dentro do campo aceso não há véu; sem a guia, nada escurece;
  3. várias pendências: três campos acesos juntos, cada um claro e com o contorno; o que é preenchido apaga (fica com
     o véu e sem o contorno) e os outros continuam acesos, até sobrar um;
  4. o recorte pela rolagem: o campo aceso que passa por baixo do cabeçalho não leva a luz nem o contorno para cima
     do cabeçalho (lá só o véu), e a parte dele que está à vista continua clara.

    python3 app/testes/qml_t077_luz_pixels.py [raiz]   (RUSTINHO_QMLTESTRUNNER escolhe o Qt)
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
    name: "T077LuzNaImagem"
    width: 900
    height: 600
    visible: true
    when: windowShown

    readonly property color fundo: "#808080"
    readonly property color papel: "#FFFFFF"
    readonly property color corCabecalho: "#406080"

    Rectangle { anchors.fill: parent; color: caso.fundo }

    Flickable {
        id: area
        y: 100
        width: 900
        height: 500
        clip: true
        contentWidth: 900
        contentHeight: 1400
        Repeater {
            id: campos
            model: 6
            Rectangle {
                id: campo
                property Item caixaDaLuz: campo
                x: 100
                y: 10 + 110 * index
                width: 300
                height: 40
                color: caso.papel
            }
        }
    }
    // O cabeçalho fixo fica por cima da área que rola, como nas telas.
    Rectangle { id: cabecalho; width: 900; height: 100; color: caso.corCabecalho }

    Guia { id: guia }

    property real larguraAntes: 0

    function initTestCase() {
        larguraAntes = Tema.largura
        Tema.largura = 1280   // o alcance da luz de sempre (30 px), não o do celular
        Tema.modoMovimento = "desligado"
    }
    function cleanupTestCase() { Tema.largura = larguraAntes }
    function init() {
        failOnWarning(/TypeError|ReferenceError/)
        area.contentY = 0
    }
    function cleanup() {
        guia.semDestaque(true)
        tryVerify(() => !guia.destacando, 2000)
    }

    function acender(lista, alvo) {
        guia.destacar(alvo || lista[0], area, false, null, lista)
        tryVerify(() => guia.destacando && guia.opacidadeDestaque >= 0.999 && guia.luzes.length === lista.length,
                  3000, "as luzes não acenderam")
        wait(50)
    }
    function foto() { return grabImage(caso) }
    function rgb(c) { return [c.r, c.g, c.b] }
    function perto(a, b, tol) { return Math.abs(a[0] - b[0]) <= tol && Math.abs(a[1] - b[1]) <= tol && Math.abs(a[2] - b[2]) <= tol }
    function txt(a) { return "(" + a.map(v => Math.round(v * 255)).join(", ") + ")" }
    function confere(img, x, y, esperado, oque, tol) {
        const v = rgb(img.pixel(x, y))
        verify(perto(v, esperado, tol === undefined ? 0.025 : tol),
               oque + " em (" + x + ", " + y + "): " + txt(v) + ", esperado " + txt(esperado))
    }
    function comVeu(base) {
        const v = guia.corVeu
        return [base.r * (1 - v.a) + v.r * v.a, base.g * (1 - v.a) + v.g * v.a, base.b * (1 - v.a) + v.b * v.a]
    }
    function magenta(img, x, y) {
        const v = rgb(img.pixel(x, y))
        return v[0] - v[1] > 0.12 && v[2] - v[1] > 0.12
    }
    // Onde o campo está nesta camada (inteiro: os campos ficam em pixels inteiros).
    function caixa(i) {
        const c = campos.itemAt(i), p = c.mapToItem(caso, 0, 0)
        return { x: Math.round(p.x), y: Math.round(p.y), w: c.width, h: c.height }
    }


    function test_cerejeira_noite_queda_estrita() {
        const antes = Tema.tema
        try {
            Tema.tema = "cerejeira_noite"
            acender([campos.itemAt(1)])
            const img = foto(), b = caixa(1), x = b.x + b.w / 2
            const excesso = d => {
                const y = b.y - d
                return (img.red(x, y) + img.blue(x, y)) / 2 - img.green(x, y)
            }
            const base = excesso(56)
            const a = excesso(2) - base, b8 = excesso(8) - base, c = excesso(16) - base
            const msg = "T019_LUZ 2/8/16 px: " + [a, b8, c].join(" / ")
            console.log(msg)
            verify(a >= 25 && a > b8 && b8 > c && b8 >= 0.2 * a && c >= 2
                   && Math.abs(excesso(40) - base) <= 4, msg)
        } finally {
            Tema.tema = antes
        }
    }

    function test_1_contorno_de_2_px() {
        acender([campos.itemAt(1)])
        const img = foto(), b = caixa(1), meioY = b.y + b.h / 2, meioX = b.x + b.w / 2
        const borda = rgb(Tema.buscaBorda), dentro = rgb(caso.papel)
        for (const d of [0, 1]) {
            confere(img, b.x + d, meioY, borda, "contorno à esquerda, " + (d + 1) + "º px")
            confere(img, b.x + b.w - 1 - d, meioY, borda, "contorno à direita, " + (d + 1) + "º px")
            confere(img, meioX, b.y + d, borda, "contorno em cima, " + (d + 1) + "º px")
            confere(img, meioX, b.y + b.h - 1 - d, borda, "contorno embaixo, " + (d + 1) + "º px")
        }
        for (const d of [2, 3]) {
            confere(img, b.x + d, meioY, dentro, "dentro do contorno à esquerda, " + (d + 1) + "º px")
            confere(img, meioX, b.y + d, dentro, "dentro do contorno em cima, " + (d + 1) + "º px")
        }
        verify(magenta(img, b.x - 1, meioY), "a luz começa logo fora do contorno")
    }

    function test_2_escurecimento() {
        acender([campos.itemAt(1)])
        const img = foto(), b = caixa(1)
        confere(img, 850, 560, comVeu(caso.fundo), "longe da luz, na área que rola")
        confere(img, 850, 50, comVeu(caso.corCabecalho), "no cabeçalho")
        confere(img, 100 + 150, 100 + 10 + 20, comVeu(caso.papel), "no campo apagado de cima")
        confere(img, b.x + b.w / 2, b.y + b.h / 2, rgb(caso.papel), "dentro do campo aceso (sem véu)")
        const medido = rgb(img.pixel(850, 560)), claro = rgb(caso.fundo)
        verify(medido.every((v, k) => v < claro[k] - 0.05), "na imagem, longe da luz ficou mais escuro: " + txt(medido))
        guia.semDestaque(true)
        tryVerify(() => !guia.destacando, 2000)
        wait(50)
        const sem = foto()
        confere(sem, 850, 560, rgb(caso.fundo), "sem a guia, a área que rola")
        confere(sem, 850, 50, rgb(caso.corCabecalho), "sem a guia, o cabeçalho")
    }

    function test_3_varias_pendencias_apagam_uma_a_uma() {
        const c = [campos.itemAt(1), campos.itemAt(2), campos.itemAt(3)]
        acender(c)
        const passos = [[0, 1, 2], [1, 2], [2]]
        for (let p = 0; p < passos.length; p++) {
            if (p > 0) {
                guia.definirPecas(passos[p].map(i => c[i]))
                tryVerify(() => guia.luzes.length === passos[p].length, 2000, "passo " + p + ": as luzes não mudaram")
                wait(50)
            }
            const img = foto()
            for (let i = 0; i < 3; i++) {
                const b = caixa(1 + i), meioY = b.y + b.h / 2, aceso = passos[p].indexOf(i) >= 0
                const oque = "passo " + p + ", campo " + (i + 1) + (aceso ? " (aceso)" : " (apagado)")
                confere(img, b.x + b.w / 2, meioY, aceso ? rgb(caso.papel) : comVeu(caso.papel), oque + ", o meio")
                if (aceso)
                    confere(img, b.x, meioY, rgb(Tema.buscaBorda), oque + ", o contorno")
                else
                    verify(!magenta(img, b.x, meioY) && !magenta(img, b.x - 2, meioY),
                           oque + ": sobrou luz em volta do campo preenchido")
            }
        }
    }

    function test_4_recorte_pela_rolagem() {
        // O campo 1 (no conteúdo em y 120) passa por baixo do cabeçalho: começa 20 px acima da área que rola.
        area.contentY = 140
        const c = campos.itemAt(1)
        acender([c])
        const img = foto(), b = caixa(1)
        compare(b.y, 80, "o campo está 20 px acima da área que rola")
        const meioX = b.x + b.w / 2
        for (const y of [b.y - 10, b.y, b.y + 1, 95, 99]) {
            confere(img, meioX, y, comVeu(caso.corCabecalho), "acima da área que rola, a coluna do campo")
            verify(!magenta(img, b.x - 2, y), "a luz da esquerda passou para cima do cabeçalho em y " + y)
        }
        confere(img, meioX, 103, rgb(caso.papel), "a parte do campo à vista continua clara")
        // Em y 104, fora da curva do canto (024, T067: o canto do campo tem 14).
        confere(img, b.x, 104, rgb(Tema.buscaBorda), "o contorno da parte à vista")
        verify(magenta(img, b.x - 2, 104), "a luz da parte à vista")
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
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-t077-pixels-")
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
        arquivo = os.path.join(pasta, "tst_t077_pixels.qml")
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
