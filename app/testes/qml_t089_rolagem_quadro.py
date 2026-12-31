#!/usr/bin/env python3
"""016 T089: a rolagem automática anda pelo quadro da tela quando a placa de vídeo desenha.

Roda no `qmltestrunner` do Qt 6 (offscreen), com o `Movimento.qml` real da cópia do computador (`app/qml`):
  1. Pelo quadro: a rolagem média chega ao destino, todos os passos vêm da FrameAnimation e o relógio não anda junto
     (cada passo de tela é um passo do quadro, sem passo dobrado).
  2. Pelo relógio (desenho por processador): nenhum passo vem da FrameAnimation e a rolagem chega igual.
  3. O passo do quadro usa o tempo do quadro: um quadro de 7 ms (tela de 144 Hz) avança 7 ms, e não 12 ms como o
     piso do relógio (senão, numa tela rápida, a rolagem corre mais que o tempo planejado).
  4. Grande distância pelo quadro: esmaece, salta e desliza até o destino.
  5. O modo automático: com a placa (OpenGL, Vulkan, Metal, Direct3D) escolhe o quadro; no software, o relógio.
  6. A expressão `apiDoDesenho` do Main.qml lê a api de verdade (no 6.8.3, lida direto na janela, vem indefinida).
  7. Pelo quadro, a rolagem leva o tempo planejado (o tempo do quadro vem em segundos).
  8. A escolha automática com cada api, trocada no teste (o offscreen é sempre Software).
  9. A janela que fecha antes do aviso de que a rolagem acabou: ninguém procura mais nada nela.

Sem a linha de desenho própria (`QSG_RENDER_LOOP=threaded`): com ela, o desenho pelo processador do Qt trava ao fechar a
janela do caso 6 (20 de 30 no 6.12, com o computador ocupado; sem ela, 0 de 100), e nenhum caso daqui precisa dela.

Uso:
    python3 app/testes/qml_t089_rolagem_quadro.py [raiz do projeto]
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
    name: "T089RolagemPeloQuadro"
    width: 600
    height: 400
    when: windowShown

    Flickable {
        id: area
        width: 400
        height: 400
        contentWidth: 400
        contentHeight: 3200
        Item {
            width: 400; height: 3200
            property Item visivel: Item { parent: area.contentItem; y: 100; width: 400; height: 40 }
        }
    }
    ListView { id: linhas; width: 400; height: 100; model: 60; delegate: Item { width: 400; height: 40 } }

    Movimento { id: mov }
    QtObject { id: medidor; property bool medirMovimento: true }

    function test_c4_retorno_sem_alvo_data() {
        return ["area", "item", "indice"].map(tag => ({tag:tag}))
    }
    function test_c4_retorno_sem_alvo(caso) {
        const resultados = []
        function solicitar(rotulo) {
            const fim = interrompido => resultados.push([rotulo, interrompido])
            if (caso.tag === "area")
                mov.rolarSuave(null, 0, {aoTerminar:fim})
            else if (caso.tag === "item")
                mov.rolarAteItem(area, null, 0, fim)
            else
                mov.rolarAteIndice(null, -1, 0, fim)
        }
        solicitar("cancelado")
        mov.cancelar(true)
        solicitar("substituído")
        solicitar("válido")
        compare(resultados.length, 0)
        tryVerify(() => resultados.length > 0)
        wait(0)
        compare(resultados, [["válido", false]])
    }
    function test_c4_medicao_registrada() {
        verify(ServicosDaTela.registrar(medidor))
        try {
            mov._log("medicao_c4", 10, {})
        } finally {
            ServicosDaTela.desregistrar(medidor)
        }
        mov._log("medicao_c4_sem_servico", 10, {})
    }
    // Os quadros que a janela deu enquanto a rolagem andava: o computador ocupado dá menos quadros, e a rolagem também.
    FrameAnimation { id: quadros; running: mov.ativo && mov.porQuadro; property int vistos: 0; onTriggered: ++vistos }
    // E as marcas de um relógio igual ao do programa, no mesmo tempo.
    Timer { id: compasso; interval: 16; repeat: true; running: mov.ativo; property int marcas: 0; onTriggered: ++marcas }

    function init() {
        failOnWarning(/TypeError|ReferenceError/)
        mov.cancelar(true)
        mov.pulsoForcado = ""
        mov.passosPorQuadro = 0
        quadros.vistos = compasso.marcas = 0
        Tema.modoMovimento = "desligado"
        Tema.movimentoReduzidoSistema = false
        area.contentY = 0
        area.opacity = 1
    }

    function cleanup() {
        mov.cancelar(true)
        mov.pulsoForcado = ""
        mov.apiDoDesenho = Qt.binding(() => mov.GraphicsInfo.api)
    }

    function rolar(destino) {
        const r = { terminou: false, interrompido: true, passos: 0, horas: [], esmaeceu: 1 }
        // Anotada a cada mudança: olhar de tempos em tempos perdia o esmaecimento, que dura menos de 100 ms.
        const anotar = () => r.esmaeceu = Math.min(r.esmaeceu, area.opacity)
        area.opacityChanged.connect(anotar)
        mov.rolarSuave(area, destino, {
            aoAtualizar: () => { r.passos++; r.horas.push(Date.now()) },
            aoTerminar: (i) => { r.terminou = true; r.interrompido = i; area.opacityChanged.disconnect(anotar) }
        })
        return r
    }

    function umPassoPorQuadro() {
        verify(mov.passosPorQuadro >= 2 && Math.abs(mov.passosPorQuadro - quadros.vistos) <= 1,
               mov.passosPorQuadro + " passos em " + quadros.vistos + " quadros")
    }

    function test_1_pelo_quadro() {
        mov.pulsoForcado = "quadro"
        verify(mov.porQuadro)
        const r = rolar(500)
        tryVerify(() => r.terminou, 4000, "a rolagem pelo quadro não terminou")
        verify(!r.interrompido)
        verify(Math.abs(area.contentY - 500) <= 1, "destino errado: " + area.contentY)
        umPassoPorQuadro()
        // Cada passo de tela veio de um quadro: o relógio não andou junto.
        compare(r.passos, mov.passosPorQuadro, "passos de tela (" + r.passos + ") diferentes dos passos do quadro")
        compare(area.opacity, 1)
    }

    function test_2_pelo_relogio_no_software() {
        mov.pulsoForcado = "relogio"
        verify(!mov.porQuadro)
        const r = rolar(500)
        tryVerify(() => r.terminou, 4000, "a rolagem pelo relógio não terminou")
        verify(Math.abs(area.contentY - 500) <= 1, "destino errado: " + area.contentY)
        compare(mov.passosPorQuadro, 0, "no software nenhum passo vem do quadro")
        verify(r.passos >= 2 && Math.abs(r.passos - compasso.marcas) <= 1, r.passos + " passos em " + compasso.marcas + " marcas do relógio")
    }

    function test_3_o_quadro_rapido_anda_no_tempo_dele() {
        mov.pulsoForcado = "quadro"
        const r = rolar(500)
        mov._passo(16)  // o primeiro passo, sem devolver a vez à janela: nenhum quadro de verdade entra no meio da conta
        verify(mov.ativo)
        const antes = mov.decorridoMs
        mov._passo(7)
        const avancou = mov.decorridoMs - antes
        verify(Math.abs(avancou - 7) < 0.01, "um quadro de 7 ms avançou " + avancou + " ms")
        tryVerify(() => r.terminou, 4000)
    }

    function test_4_grande_distancia_pelo_quadro() {
        mov.pulsoForcado = "quadro"
        const r = rolar(2400)
        compare(mov.estado, "fadeOut")
        tryVerify(() => r.terminou, 5000, "a rolagem longa pelo quadro não terminou")
        verify(r.esmaeceu <= 0.2, "não esmaeceu: " + r.esmaeceu)
        verify(Math.abs(area.contentY - 2400) <= 1, "destino errado: " + area.contentY)
        compare(area.opacity, 1)
        umPassoPorQuadro()
    }

    function test_5_modo_automatico() {
        const api = GraphicsInfo.api
        console.info("T089_API:" + api + " software=" + (api === GraphicsInfo.Software))
        if (api === GraphicsInfo.Software || api === GraphicsInfo.Unknown)
            verify(!mov.porQuadro, "no software deveria andar pelo relógio")
        else
            verify(mov.porQuadro, "com a placa (api " + api + ") deveria andar pelo quadro")
    }

    // Revisão T089 (m2): o tempo do quadro vem em segundos; sem a conversão a rolagem levaria 4 vezes o planejado.
    function test_7_pelo_quadro_no_tempo_planejado() {
        mov.pulsoForcado = "quadro"
        const inicio = Date.now()
        const r = rolar(500)
        const planejado = mov.duracaoMs
        tryVerify(() => r.terminou, 6000, "a rolagem pelo quadro não terminou")
        const levou = Date.now() - inicio
        console.info("T089_TEMPO: planejado " + planejado + " ms, levou " + levou + " ms")
        verify(levou >= 0.5 * planejado, "planejado " + planejado + " ms, levou " + levou + " ms")
        // Com o computador ocupado o último quadro pode demorar, mas nenhum outro passa do tempo planejado.
        const antes = r.horas.length > 1 ? r.horas[r.horas.length - 2] - r.horas[0] : 0
        verify(antes <= planejado + 20, "planejado " + planejado + " ms, e em " + antes + " ms ainda andava")
    }

    // O aviso de que a rolagem acabou sai no fim da vez. Se a janela fechou antes, ele não procura mais nada nela.
    function test_9_fechar_antes_do_aviso() {
        Tema.modoMovimento = "ligado"  // sem movimento, os três caminhos avisam na hora
        const c = Qt.createComponent("rustinho/Movimento.qml")
        compare(c.status, Component.Ready, c.errorString())
        const pedidos = {
            "já à vista": m => m.rolarAteItem(area, area.contentItem.children[0].visivel, 24, () => {}),
            "rolar": m => m.rolarSuave(area, 500, { aoTerminar: () => {} }),
            "na lista": m => m.rolarAteIndice(linhas, 30, ListView.Beginning, () => {})
        }
        for (const qual in pedidos) {
            const m = c.createObject(area)
            let pediu = false
            const t = Qt.createQmlObject("import QtQml; Timer { interval: 1; running: true }", area)
            t.triggered.connect(() => { pediu = true; m.destroy(); pedidos[qual](m) })
            tryVerify(() => pediu, 5000, qual)
            t.destroy()
            wait(20)
        }
    }

    // Revisão T089 (m1): a escolha automática com cada desenho. O offscreen é sempre Software, então a api é trocada.
    function test_8_escolha_automatica_por_api() {
        const casos = [[GraphicsInfo.OpenGL, true], [GraphicsInfo.Vulkan, true], [GraphicsInfo.Metal, true],
                       [GraphicsInfo.Direct3D11, true], [GraphicsInfo.Software, false], [GraphicsInfo.Unknown, false]]
        for (const [api, quadro] of casos) {
            mov.apiDoDesenho = api
            compare(mov.porQuadro, quadro, "api " + api)
        }
        mov.apiDoDesenho = GraphicsInfo.OpenGL
        const r = rolar(300)
        tryVerify(() => r.terminou, 4000, "a rolagem com a api OpenGL não terminou")
        umPassoPorQuadro()
        compare(r.passos, mov.passosPorQuadro)
        mov.apiDoDesenho = Qt.binding(() => mov.GraphicsInfo.api)
    }

    // O registro DESENHO do Main.qml: a mesma expressão, numa janela de verdade.
    // No Qt 6.8.3 o GraphicsInfo lido direto na janela vem indefinido.
    function test_6_janela_le_a_api_do_desenho() {
        const janela = Qt.createQmlObject(
            "import QtQuick\\nimport QtQuick.Controls.Basic\\n"
            + "ApplicationWindow { visible: true; width: 80; height: 60\\n"
            + "readonly property int apiDoDesenho: __EXPR_API__ }", this, "janela_t089")
        tryVerify(() => janela.contentItem.GraphicsInfo.api !== GraphicsInfo.Unknown, 3000,
                  "a janela não ganhou desenho")
        compare(janela.apiDoDesenho, janela.contentItem.GraphicsInfo.api,
                "o registro DESENHO leu a api " + janela.apiDoDesenho)
        janela.destroy()
    }
}
"""


def expressao_api():
    with open(os.path.join(RAIZ, "app/qml", "Main.qml"), encoding="utf-8") as f:
        for linha in f:
            linha = linha.strip()
            if linha.startswith("readonly property int apiDoDesenho:"):
                return linha.split(":", 1)[1].strip()
    sys.exit("o Main.qml não tem a apiDoDesenho")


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
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-t089-")
    try:
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        shutil.copy(os.path.join(RAIZ, "app/base", "Tema.qml"), os.path.join(mod, "Tema.qml"))
        shutil.copy(os.path.join(RAIZ, "app/base", "Paleta019.qml"), os.path.join(mod, "Paleta019.qml"))
        shutil.copy(os.path.join(RAIZ, "app/qml", "Movimento.qml"), os.path.join(mod, "Movimento.qml"))
        shutil.copy(os.path.join(RAIZ, "app/base", "ServicosDaTela.qml"), mod)
        with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
            f.write("module rustinho\nsingleton Tema 1.0 Tema.qml\nPaleta019 1.0 Paleta019.qml\nMovimento 1.0 Movimento.qml\n")
            f.write("singleton ServicosDaTela 1.0 ServicosDaTela.qml\n")
        arquivo = os.path.join(pasta, "tst_t089.qml")
        with open(arquivo, "w", encoding="utf-8") as f:
            f.write(TESTE.replace("__EXPR_API__", expressao_api()))
        r = subprocess.run(
            [qmltestrunner, "-import", pasta, "-input", arquivo],
            env=dict({k: v for k, v in os.environ.items() if k != "QSG_RENDER_LOOP"}, QT_QPA_PLATFORM="offscreen"),
            capture_output=True, text=True, errors="replace",
        )
        print(r.stdout + r.stderr)
        codigo = r.returncode
        medidas = [l for l in (r.stdout + r.stderr).splitlines() if "MOV:" in l and "medicao_c4" in l]
        if len(medidas) != 1 or '"fase":"medicao_c4"' not in medidas[0]:
            print("Esperava uma medição apenas com o serviço registrado. Recebi", medidas)
            codigo = 1
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
    print("RESULTADO:", "APROVADO" if codigo == 0 else "REPROVADO")
    sys.exit(0 if codigo == 0 else 1)


if __name__ == "__main__":
    main()
