#!/usr/bin/env python3
"""016 T078 (achado da T074, 09/12/2026): no desenho por processador (QT_QUICK_BACKEND=software, o computador sem
placa de vídeo), o ícone (`Icone.qml`) não respeitava o recorte da área que rola. As lixeiras das linhas fora da parte
visível de uma lista apareciam por cima do cabeçalho ("Nova unidade") e do que vinha embaixo.

Carrega o `app/qml/Icone.qml` de verdade, sem mudar nada nele, numa cena mínima: um cabeçalho, uma lista rolada e
recortada (`clip: true`) com uma lixeira vermelha por linha, e um rodapé. Tira a foto da janela e conta os pontos
vermelhos:

  R1  dentro da lista, as lixeiras aparecem (o teste não passa por não desenhar nada);
  R2  no cabeçalho e no rodapé, nenhum ponto vermelho (nada vaza do recorte);

no desenho por processador e no normal, com a tela em 100%, 150% e 200% (a camada antiga cortava o ícone a 150% e o
sumia a 200%: R1 pega isso também).

    python3 app/testes/icone_recorte_t078.py [pasta para as fotos]
"""

import os
import subprocess
import sys
import tempfile

AQUI = os.path.dirname(os.path.abspath(__file__))
ICONE = os.path.normpath(os.path.join(AQUI, "..", "qml", "Icone.qml"))

# A cena, em pontos lógicos: cabeçalho 0–60, lista 60–180 (recortada), rodapé 180–240.
CENA = """
import QtQuick
import "."

Rectangle {
    width: 240; height: 240
    color: "white"
    Flickable {
        id: lista
        objectName: "lista"
        x: 0; y: 60; width: 240; height: 120
        clip: true
        contentHeight: coluna.height
        contentY: 70
        Column {
            id: coluna
            Repeater {
                model: 12
                Item {
                    width: 240; height: 40
                    Icone { x: 100; y: 6; nome: "lixeira"; tamanho: 28; espessura: 3; cor: "#ff0000" }
                }
            }
        }
    }
}
"""

TEMA = 'pragma Singleton\nimport QtQuick\nQtObject { property color tinta: "black" }\n'

RODAR = r"""
import os, sys
from PySide6.QtCore import QUrl, QTimer
from PySide6.QtGui import QGuiApplication
from PySide6.QtQuick import QQuickView, QQuickWindow, QSGRendererInterface
pasta, modo, saida = sys.argv[1], sys.argv[2], sys.argv[3]
if modo == "software":
    QQuickWindow.setGraphicsApi(QSGRendererInterface.GraphicsApi.Software)
app = QGuiApplication(sys.argv[:1])
v = QQuickView()
v.engine().addImportPath(pasta)
v.setSource(QUrl.fromLocalFile(os.path.join(pasta, "cena.qml")))
if v.status() != QQuickView.Status.Ready:
    for e in v.errors():
        print("ERRO_QML", e.toString())
    sys.exit(3)
v.show()
codigo = [5]
def foto():
    try:
        img = v.grabWindow()
        if img.isNull() or not img.save(saida):
            print("ERRO_FOTO a foto não foi gravada")
            codigo[0] = 4
        else:
            print("API", v.rendererInterface().graphicsApi().name, "DPR", img.devicePixelRatio(), img.width(),
                  img.height())
            codigo[0] = 0
    finally:
        app.quit()
QTimer.singleShot(900, foto)
app.exec()
sys.exit(codigo[0])
"""


def vermelhos(caminho, de, ate, dpr):
    from PIL import Image
    im = Image.open(caminho).convert("RGB")
    w, h = im.size
    y0, y1 = int(de * dpr), min(h, int(ate * dpr))
    n = 0
    px = im.load()
    for y in range(y0, y1):
        for x in range(w):
            r, g, b = px[x, y]
            if r > 150 and g < 110 and b < 110:
                n += 1
    return n


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="t078_")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="t078_cena_")
    with open(ICONE, encoding="utf-8") as f:
        icone = f.read()
    with open(os.path.join(pasta, "Icone.qml"), "w", encoding="utf-8") as f:
        f.write(icone)
    with open(os.path.join(pasta, "cena.qml"), "w", encoding="utf-8") as f:
        f.write(CENA)
    os.makedirs(os.path.join(pasta, "rustinho"))
    with open(os.path.join(pasta, "rustinho", "qmldir"), "w", encoding="utf-8") as f:
        f.write("module rustinho\nsingleton Tema 1.0 Tema.qml\n")
    with open(os.path.join(pasta, "rustinho", "Tema.qml"), "w", encoding="utf-8") as f:
        f.write(TEMA)
    rodar = os.path.join(pasta, "rodar.py")
    with open(rodar, "w", encoding="utf-8") as f:
        f.write(RODAR)

    falhas = 0
    total = 0
    nao_medido = []
    # Na CI não há PySide6 (o Qt de lá é o dos pacotes, medido abaixo pelo RUSTINHO_QT683): sem ele, esta parte não
    # mede nada e fica escrita como não medida, nunca como aprovada.
    import importlib.util
    modos = ("software", "normal")
    if importlib.util.find_spec("PySide6") is None:
        print("INCONCLUSIVO pyside6: o PySide6 não está aqui, o Qt dele não foi conferido")
        nao_medido.append("PySide6")
        modos = ()
    for modo in modos:
        for escala in ("1", "1.5", "2"):
            total += 1
            nome = f"t078-{modo}-{escala.replace('.', '_')}.png"
            saida = os.path.join(fotos, nome)
            amb = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_SCALE_FACTOR=escala,
                       QT_ENABLE_HIGHDPI_SCALING="1", QML_DISABLE_DISK_CACHE="1")
            amb.pop("QT_QUICK_BACKEND", None)
            # Revisão Sonnet (10/12): nunca medir a foto de uma rodada anterior na mesma pasta.
            if os.path.exists(saida):
                os.remove(saida)
            p = subprocess.run([sys.executable, rodar, pasta, modo, saida], env=amb, capture_output=True,
                               text=True, timeout=60)
            linha = [l for l in p.stdout.splitlines() if l.startswith(("API", "ERRO_QML"))]
            if p.returncode != 0 or not os.path.exists(saida):
                print(f"FALHA {modo} {escala}: não abriu ({p.returncode}) {linha} {p.stderr[-400:]}")
                falhas += 1
                continue
            if modo == "normal" and any("API Software" in l for l in linha):
                # Sem placa de vídeo (a tela virtual), o "normal" cai no desenho por processador: não confere nada
                # do desenho normal. Não conta como aprovado.
                print(f"INCONCLUSIVO {modo} {escala}: sem placa de vídeo aqui, o desenho normal não foi conferido")
                nao_medido.append(f"desenho normal {escala}")
                total -= 1
                continue
            dpr = float(escala)
            dentro = vermelhos(saida, 62, 178, dpr)
            cabecalho = vermelhos(saida, 0, 58, dpr)
            rodape = vermelhos(saida, 182, 240, dpr)
            ok1 = dentro > 50
            ok2 = cabecalho == 0 and rodape == 0
            print(f"{'OK   ' if ok1 else 'FALHA'} R1 {modo} {escala}: lixeiras na lista ({dentro} pontos) {linha}")
            print(f"{'OK   ' if ok2 else 'FALHA'} R2 {modo} {escala}: nada vaza (cabeçalho {cabecalho}, rodapé "
                  f"{rodape} pontos) foto {saida}")
            falhas += (not ok1) + (not ok2)
    # O Qt dos pacotes (6.8.3, o da CI), se estiver aqui: a mesma cena numa janela, pela ferramenta `qml` dele, que
    # tira a foto sozinha (grabToImage) e sai.
    qml683 = os.environ.get("RUSTINHO_QT683", os.path.expanduser("~/.cache/rustinho-0918/qt683/6.8.3/gcc_64"))
    if os.path.exists(os.path.join(qml683, "bin", "qml")):
        janela = CENA.replace("Rectangle {\n    width: 240; height: 240",
                              "Window { id: jan; visible: true; width: 240; height: 240\nRectangle {\n    "
                              "anchors.fill: parent", 1).rstrip()
        janela = ("import QtQuick.Window\n" + janela + "\nTimer { interval: 900; running: true; onTriggered: "
                  "jan.contentItem.grabToImage(function(r) { r.saveToFile(Qt.application.arguments["
                  "Qt.application.arguments.length - 1]); Qt.quit() }) }\n}\n")
        with open(os.path.join(pasta, "cena_janela.qml"), "w", encoding="utf-8") as f:
            f.write(janela)
        for escala in ("1", "1.5", "2"):
            total += 1
            saida = os.path.join(fotos, f"t078-qt683-software-{escala.replace('.', '_')}.png")
            amb = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_SCALE_FACTOR=escala, QT_QUICK_BACKEND="software",
                       QML_DISABLE_DISK_CACHE="1", LD_LIBRARY_PATH=os.path.join(qml683, "lib"))
            if os.path.exists(saida):
                os.remove(saida)
            p = subprocess.run([os.path.join(qml683, "bin", "qml"), "-I", pasta,
                                os.path.join(pasta, "cena_janela.qml"), "--", saida],
                               env=amb, capture_output=True, text=True, timeout=60)
            if p.returncode != 0 or not os.path.exists(saida):
                print(f"FALHA qt683 {escala}: não abriu ({p.returncode}) {p.stderr[-400:]}")
                falhas += 1
                continue
            dpr = float(escala)
            dentro = vermelhos(saida, 62, 178, dpr)
            cabecalho = vermelhos(saida, 0, 58, dpr)
            rodape = vermelhos(saida, 182, 240, dpr)
            ok1 = dentro > 50
            ok2 = cabecalho == 0 and rodape == 0
            print(f"{'OK   ' if ok1 else 'FALHA'} R1 qt683 software {escala}: lixeiras na lista ({dentro} pontos)")
            print(f"{'OK   ' if ok2 else 'FALHA'} R2 qt683 software {escala}: nada vaza (cabeçalho {cabecalho}, "
                  f"rodapé {rodape} pontos) foto {saida}")
            falhas += (not ok1) + (not ok2)
    else:
        print("INCONCLUSIVO qt683: o Qt 6.8.3 não está aqui (RUSTINHO_QT683)")
        nao_medido.append("Qt 6.8.3")
    # O que não foi medido fica escrito na linha final: o resultado vale só para o que foi medido.
    falta = f"; NÃO MEDIDO (inconclusivo): {', '.join(nao_medido)}" if nao_medido else ""
    print(f"RESULTADO T078: {2 * total - falhas}/{2 * total} conferências, {falhas} falha(s){falta}")
    if total == 0:
        sys.exit(2)
    sys.exit(1 if falhas else 0)


if __name__ == "__main__":
    main()
