#!/usr/bin/env python3
"""016 T089: bancada de medida da rolagem automática, quadro a quadro.

Abre uma janela só com o motor de rolagem real (`app/qml/Movimento.qml`) e uma lista de 300 cartões. Não abre o
Rustinho, não lê nem grava dados e não abre porta de rede. A janela rola sozinha (rolagens médias e longas, ida e
volta) duas vezes: primeiro pelo relógio de 16 ms (como era), depois pelo quadro da tela (T089). Em cada quadro
anota a hora e a posição.

Para cada modo, imprime uma linha `T089_MEDIDA:{json}` com:
  - `api`: o desenho da janela (OpenGL, Vulkan… ou processador);
  - `quadros`, `intervalo_p50/p95/max` (ms) entre quadros durante a rolagem;
  - `perdidos`: intervalos maiores que 1,5× a mediana (quadro que a tela esperou e não veio);
  - `parados`: quadros no meio da rolagem sem andar nada (a imagem repete: engasgo);
  - `dobrados`: quadros que andaram mais que 1,8× a média dos vizinhos (passo dobrado: tranco);
  - `irregularidade`: o desvio da velocidade quadro a quadro, em % da velocidade média (quanto menor, mais liso).

Uso:
    python3 app/testes/medir_quadros_t089.py [--qml /caminho/do/qml] [--rodadas N] [--modos relogio,quadro]
Com `--luzes N`, N cartões ficam acesos pelo Guia real (contorno e luz difusa) e a rolagem é a ida e a volta curta, com
eles à vista: mede o custo das luzes (D3 da revisão 12).
A janela abre na tela de `DISPLAY`. Com placa de vídeo, a medida é da placa; numa tela virtual, do processador.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile

RAIZ = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))

CENA = r"""import QtQuick
import QtQuick.Controls.Basic
import rustinho

ApplicationWindow {
    id: w
    width: 900
    height: 700
    visible: true
    color: "#1e1b2e"
    title: "Rustinho · medida da rolagem (T089)"

    property var modos: %MODOS%
    property int rodadas: %RODADAS%
    property int modoAtual: 0
    property int rolagem: 0
    property bool gravando: false
    property var amostras: []
    property int luzes: %LUZES%

    Flickable {
        id: area
        anchors.fill: parent
        contentWidth: width
        contentHeight: coluna.height
        Column {
            id: coluna
            spacing: 6
            Repeater {
                id: cartoes
                model: 300
                Rectangle {
                    width: w.width - 20
                    x: 10
                    height: 44
                    radius: 10
                    color: index % 2 ? "#352f55" : "#2a2545"
                    border.color: "#6c5fc7"
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        x: 16
                        text: "Cartão " + index + " · Filtro de óleo · R$ " + (index * 3.7).toFixed(2)
                        color: "#ece9ff"
                        font.pixelSize: 16
                    }
                }
            }
        }
    }

    Movimento { id: mov }

    // Carga (D3 da revisão 12): N cartões acesos pelo Guia real, que acompanha a rolagem quadro a quadro.
    Guia { id: guia; visible: w.luzes > 0 }
    function acender() {
        if (luzes <= 0)
            return
        const acesos = []
        for (let k = 0; k < luzes; k++)
            acesos.push(cartoes.itemAt(1 + 2 * k))
        guia.destacar(acesos[0], area, false, null, acesos)
    }

    Connections {
        target: w
        function onAfterAnimating() {
            if (w.gravando)
                w.amostras.push([Date.now(), area.contentY, mov.ativo, mov.estado])
        }
    }

    // Destinos: médias (dentro de 3 alturas) e uma longa (esmaece e salta) a cada quatro.
    function destino(i) {
        if (luzes > 0)   // com luzes, a ida e a volta curtas: os cartões acesos continuam à vista
            return area.contentY < 300 ? 600 : 0
        const longa = i % 4 === 3
        if (longa)
            return area.contentY < 4000 ? 9000 : 300
        return area.contentY < 1200 ? area.contentY + 1100 : area.contentY - 1100
    }

    function proxima() {
        if (rolagem >= rodadas) {
            terminarModo()
            return
        }
        const i = rolagem++
        mov.rolarSuave(area, destino(i), { aoTerminar: () => pausa.restart() })
    }
    Timer { id: pausa; interval: 160; onTriggered: w.proxima() }

    function comecarModo() {
        mov.pulsoForcado = modos[modoAtual]
        area.contentY = 0
        rolagem = 0
        amostras = []
        gravando = true
        acender()
        aquece.restart()
    }
    Timer { id: aquece; interval: 600; onTriggered: w.proxima() }

    function pct(v, p) {
        if (v.length === 0)
            return 0
        const s = v.slice().sort((a, b) => a - b)
        return s[Math.min(s.length - 1, Math.floor(p * (s.length - 1)))]
    }

    function terminarModo() {
        gravando = false
        const a = amostras
        const intervalos = [], passos = []
        // A regularidade do passo só se mede no deslizar ("normal"): o esmaecer e o salto da longa ficam fora.
        // `null` separa as rolagens e as fases, para um vizinho nunca vir de outra.
        for (let k = 1; k < a.length; k++) {
            if (!a[k][2] || !a[k - 1][2]) {
                passos.push(null)
                continue
            }
            intervalos.push(a[k][0] - a[k - 1][0])
            passos.push(a[k][3] === "normal" && a[k - 1][3] === "normal"
                        ? [Math.abs(a[k][1] - a[k - 1][1]), a[k][0] - a[k - 1][0]] : null)
        }
        const p50 = pct(intervalos, 0.5)
        let perdidos = 0, parados = 0, dobrados = 0
        for (const d of intervalos)
            if (p50 > 0 && d > 1.5 * p50)
                perdidos++
        const vel = []
        for (let k = 1; k + 1 < passos.length; k++) {
            if (!passos[k - 1] || !passos[k] || !passos[k + 1])
                continue
            const dy = passos[k][0]
            const viz = (passos[k - 1][0] + passos[k + 1][0]) / 2
            if (dy < 0.01 && viz > 2)
                parados++
            if (viz > 2 && dy > 1.8 * viz)
                dobrados++
            if (viz > 2)
                vel.push(dy / viz)
        }
        let media = 0
        for (const v of vel) media += v
        media = vel.length ? media / vel.length : 0
        let desvio = 0
        for (const v of vel) desvio += (v - media) * (v - media)
        desvio = vel.length ? Math.sqrt(desvio / vel.length) : 0
        const nomes = {}
        nomes[GraphicsInfo.Software] = "processador"
        nomes[GraphicsInfo.OpenGL] = "OpenGL"
        nomes[GraphicsInfo.Vulkan] = "Vulkan"
        nomes[GraphicsInfo.Direct3D11] = "Direct3D 11"
        nomes[GraphicsInfo.Metal] = "Metal"
        console.info("T089_MEDIDA:" + JSON.stringify({
            modo: modos[modoAtual],
            luzes: luzes,
            luzes_acesas: luzes > 0 && guia.destacando ? guia.luzes.length : 0,
            api: nomes[w.contentItem.GraphicsInfo.api] !== undefined ? nomes[w.contentItem.GraphicsInfo.api]
                 : ("api " + w.contentItem.GraphicsInfo.api),
            rolagens: rodadas,
            quadros: intervalos.length,
            intervalo_p50: p50,
            intervalo_p95: pct(intervalos, 0.95),
            intervalo_max: pct(intervalos, 1),
            perdidos: perdidos,
            parados: parados,
            dobrados: dobrados,
            irregularidade: Math.round(desvio * 1000) / 10
        }))
        modoAtual++
        if (modoAtual < modos.length)
            comecarModo()
        else
            Qt.quit()
    }

    Component.onCompleted: Qt.callLater(comecarModo)
}
"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--qml", default=os.environ.get("RUSTINHO_QML", shutil.which("qml6") or shutil.which("qml") or ""))
    ap.add_argument("--rodadas", type=int, default=16)
    ap.add_argument("--modos", default="relogio,quadro")
    ap.add_argument("--luzes", type=int, default=0, help="cartões acesos pelo Guia durante a rolagem (carga)")
    a = ap.parse_args()
    if not a.qml or not os.access(a.qml, os.X_OK):
        sys.exit("falta o programa qml do Qt 6 (--qml)")
    modos = [m for m in a.modos.split(",") if m in ("relogio", "quadro")]
    pasta = tempfile.mkdtemp(prefix="rustinho-t089-quadros-")
    try:
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        # O módulo com os componentes do app (o Guia usa a Notificação, os ícones etc.); os tipos só carregam se usados.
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
        cena = os.path.join(pasta, "cena.qml")
        with open(cena, "w", encoding="utf-8") as f:
            f.write(CENA.replace("%MODOS%", json.dumps(modos)).replace("%RODADAS%", str(a.rodadas))
                    .replace("%LUZES%", str(max(0, a.luzes))))
        env = dict(os.environ, QT_FORCE_STDERR_LOGGING="1", QML_IMPORT_PATH=pasta)
        env.pop("WAYLAND_DISPLAY", None)
        env.setdefault("QT_QPA_PLATFORM", "xcb")
        r = subprocess.run([a.qml, "-I", pasta, cena], env=env, capture_output=True, text=True, errors="replace",
                           timeout=300)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
    medidas = []
    for linha in (r.stdout + r.stderr).splitlines():
        if "T089_MEDIDA:" in linha:
            medidas.append(json.loads(linha.split("T089_MEDIDA:", 1)[1]))
            print("T089_MEDIDA:" + json.dumps(medidas[-1], ensure_ascii=False))
        elif "rror" in linha or "arning" in linha:
            print(linha)
    if len(medidas) != len(modos):
        print("\n".join((r.stdout + r.stderr).splitlines()[-15:]))
        print("RESULTADO: INCONCLUSIVO (a janela não terminou as medidas; código %d)" % r.returncode)
        sys.exit(2)
    print("RESULTADO: MEDIDO (" + ", ".join(m["modo"] + " em " + m["api"] for m in medidas) + ")")


if __name__ == "__main__":
    main()
