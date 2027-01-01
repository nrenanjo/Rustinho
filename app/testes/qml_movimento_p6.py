#!/usr/bin/env python3
"""P6 (0.9.19-dev.1-D): provas determinísticas de `Movimento.qml`, `Tema.qml` e barreira `T-02` (`Main.qml`).

Roda no `qmltestrunner` do Qt 6 (offscreen, sem janela) na cópia para computador, provando:
  1. A2: rolagem de distância média ocorre em múltiplos passos (250..450 ms planejados), chegando ao destino exato.
  2. A3: grande distância (> 3 alturas da área) usa esmaecimento (opacity <= 0.25) + salto para perto + rolagem curta final.
  3. A8: interrupção manual (mudança de contentY durante o movimento) interrompe no mesmo quadro, restaura opacity=1 e NÃO puxa de volta.
  4. A9: movimento reduzido (`Tema.modoMovimento = "ligado"`) posiciona imediatamente em 0 ms sem passos intermediários.
  5. T-02: `onFrameSwapped` só chama `Api.confirmarEntrega()` depois de `onAfterSynchronizing` ter sincronizado a gravação pendente.

O T-02 precisa da linha de desenho própria (`QSG_RENDER_LOOP=threaded`), e o Qt às vezes trava ao destruir uma janela
desenhada assim pelo processador (`QSGSoftwareRenderThread::run`; o programa não usa esse desenho). Só essa trava, depois
de todos os casos e do `cleanupTestCase` passarem, vira AVISO; falha, caso faltando ou trava no meio reprovam.

Uso:
    python3 app/testes/qml_movimento_p6.py [raiz do projeto]
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

RAIZ = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", ".."))

TESTE = """import QtQuick
import QtTest
import rustinho

TestCase {
    name: "P6Movimento_%COPIA%"
    width: 600
    height: 400
    when: windowShown

    Flickable {
        id: area
        width: 400
        height: 400
        contentWidth: 400
        contentHeight: 3200
        Item { width: 400; height: 3200 }
    }

    Movimento { id: mov }

    // Barreira T-02 extraída de Main.qml (simulada com Api local).
    Item {
        id: barreiraT02
        property int confirmacoes: 0
        property int updates: 0
        property var apiSim: QtObject {
            property bool _entregaPendente: false
            function confirmarEntrega() { barreiraT02.confirmacoes++; _entregaPendente = false }
        }
        property var janelaSim: QtObject {
            function update() { barreiraT02.updates++ }
        }
        property bool _entregaSincronizadaNoQuadro: false
        function dispararAfterSynchronizing() {
            if (apiSim._entregaPendente)
                _entregaSincronizadaNoQuadro = true
        }
        function dispararFrameSwapped() {
            if (_entregaSincronizadaNoQuadro) {
                _entregaSincronizadaNoQuadro = false
                apiSim.confirmarEntrega()
            } else if (apiSim._entregaPendente) {
                janelaSim.update()
            }
        }
    }

    function init() {
        failOnWarning(/TypeError|ReferenceError/)
        mov.cancelar(true)
        Tema.modoMovimento = "desligado"
        Tema.movimentoReduzidoSistema = false
        area.contentY = 0
        area.opacity = 1
    }

    function cleanup() {
        mov.cancelar(true)
    }

    // Os passos com o quadro certo, de 16 ms, sem devolver a vez à janela: nenhum relógio anda no meio, e a conta não muda
    // com o computador ocupado (nele, o relógio do programa dá passos maiores de propósito, para não atrasar a rolagem).
    function passos16(quantos) {
        for (let i = 0; i < quantos && mov.ativo; ++i) {
            mov.ultimoTickMs = 0  // na cópia do Android, o passo olha a hora; sem a hora do anterior, ele vale 16 ms
            mov._passo(16)
        }
    }

    function test_1_a2_rolagem_suave_multiplos_passos() {
        let terminou = false
        let interrompido = true
        let passos = 0
        let anteriorY = 0
        let maiorPasso = 0
        mov.rolarSuave(area, 500, {
            aoAtualizar: () => {
                passos++
                const dy = Math.abs(area.contentY - anteriorY)
                if (dy > maiorPasso)
                    maiorPasso = dy
                anteriorY = area.contentY
            },
            aoTerminar: (interr) => { terminou = true; interrompido = interr }
        })
        verify(mov.ativo, "movimento deveria estar ativo")
        const planejado = mov.duracaoMs
        verify(planejado >= 250 && planejado <= 450, "duração fora de 250..450 ms: " + planejado)
        passos16(100)
        verify(terminou, "rolagem não concluiu")
        verify(!interrompido, "não deveria ter sido interrompida")
        verify(passos >= 10, "deveria ter múltiplos passos suaves a ~60 Hz, teve " + passos)
        verify(Math.abs(passos - planejado / 16) <= 1.5, passos + " passos de 16 ms, e não a duração planejada (A2): " + planejado + " ms")
        // Pico matemático de InOutCubic (derivada máxima normalizada 1.5 por metade: 3 vezes a média).
        verify(maiorPasso <= 500 * 3 * 17 / planejado, "passo por quadro excessivo (A1): " + maiorPasso + " px")
        verify(Math.abs(area.contentY - 500) <= 1, "destino final incorreto: " + area.contentY)
        compare(area.opacity, 1)
    }

    // O relógio do programa, com a hora de verdade: anda sozinho no compasso de 16 ms, segue a curva e, mesmo com o
    // computador ocupado, termina no primeiro passo depois do tempo planejado (nunca em câmera lenta).
    Timer { id: compasso; interval: 16; repeat: true; property int marcas: 0; onTriggered: ++marcas }
    function test_1b_a2_rolagem_no_relogio() {
        let terminou = false
        let interrompido = true
        const passos = []
        const t0 = Date.now()
        compasso.marcas = 0
        compasso.start()
        mov.rolarSuave(area, 500, {
            aoAtualizar: () => passos.push([Date.now(), area.contentY]),
            aoTerminar: (interr) => { terminou = true; interrompido = interr; compasso.stop() }
        })
        const planejado = mov.duracaoMs
        tryVerify(() => terminou, 10000, "rolagem não concluiu")
        verify(!interrompido, "não deveria ter sido interrompida")
        const primeiro = passos[0][0], ultimo = passos[passos.length - 1][0]
        verify(ultimo - t0 >= 220, "duração real fora do alvo (A2): " + (ultimo - t0) + " ms")
        // Dois relógios de 16 ms na mesma janela andam juntos, com o computador livre ou ocupado.
        verify(passos.length >= compasso.marcas / 2, "poucos passos: " + passos.length + " em " + compasso.marcas + " quadros")
        const curva = t => t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2
        // A hora anotada vem depois da conta do programa, e o computador pode parar bem no meio das duas. Certo é que o passo
        // leu a hora depois do passo anterior: é dela que ele não pode ficar para trás.
        for (let i = 1; i < passos.length; ++i) {
            const desde = passos[i - 1][0] - primeiro, y = passos[i][1]
            verify(y >= 500 * curva(Math.min(1, desde / planejado)) - 1, "câmera lenta: " + y + " em " + desde + " ms")
            verify(i === passos.length - 1 || desde <= planejado, "passou do tempo planejado (A2)")
        }
        verify(Math.abs(area.contentY - 500) <= 1, "destino final incorreto: " + area.contentY)
        compare(area.opacity, 1)
    }

    function test_2_a3_grande_distancia_esmaece_salta_e_desliza() {
        let terminou = false
        let minOpacidade = 1.0
        let naOrigem = 1.0
        // Anotada a cada mudança: olhar de tempos em tempos perdia o esmaecimento, que dura menos de 100 ms.
        const anotar = () => {
            minOpacidade = Math.min(minOpacidade, area.opacity)
            if (area.contentY === 0)
                naOrigem = Math.min(naOrigem, area.opacity)
        }
        area.opacityChanged.connect(anotar)
        mov.rolarSuave(area, 2400, {
            aoTerminar: () => { terminou = true }
        })
        compare(mov.estado, "fadeOut", "grande distância (>3x altura) deve iniciar em fadeOut")
        tryVerify(() => terminou, 5000, "rolagem longa não concluiu")
        area.opacityChanged.disconnect(anotar)
        verify(minOpacidade <= 0.2, "esmaecimento <= 0.2 não ocorreu (minOp=" + minOpacidade + ")")
        verify(naOrigem <= 0.2, "saltou antes de esmaecer (" + naOrigem + ")")
        verify(Math.abs(area.contentY - 2400) <= 1, "destino final incorreto: " + area.contentY)
        compare(area.opacity, 1, "opacidade final deve voltar a 1")
    }

    function test_3_a8_interrupcao_manual_para_e_nao_puxa_de_volta() {
        let terminou = false
        let interrompido = false
        let passos = 0
        mov.rolarSuave(area, 600, {
            aoAtualizar: () => {
                passos++
                if (passos === 2) {
                    // Simula intervenção manual (ex.: roda do mouse puxando para cima).
                    area.contentY = 120
                }
            },
            aoTerminar: (interr) => { terminou = true; interrompido = interr }
        })
        passos16(3)
        verify(terminou, "interrupção manual não encerrou o movimento")
        verify(interrompido, "deveria sinalizar interrupção manual")
        verify(!mov.ativo, "movimento deve ficar inativo após interrupção")
        compare(area.opacity, 1, "opacidade deve voltar a 1 após interrupção")
        wait(120)
        verify(Math.abs(area.contentY - 120) <= 1, "não pode puxar de volta após interrupção (y=" + area.contentY + ")")

        // 2º caminho (A8): interrupção explícita por gesto/tecla durante grande distância (fadeOut).
        let term2 = false
        let interr2 = false
        mov.rolarSuave(area, 2600, {
            aoTerminar: (interr) => { term2 = true; interr2 = interr }
        })
        compare(mov.estado, "fadeOut")
        passos16(2)
        compare(mov.estado, "fadeOut")
        verify(area.opacity < 1)
        mov.interromperPorUsuario()
        verify(term2 && interr2, "interromperPorUsuario deve encerrar no mesmo quadro")
        verify(!mov.ativo)
        compare(area.opacity, 1, "opacidade deve voltar imediatamente a 1 após interrupção em fadeOut")
    }

    function test_4_a9_movimento_reduzido_imediato() {
        Tema.modoMovimento = "ligado"
        verify(Tema.movimentoReduzido, "Tema.movimentoReduzido deveria ser true")
        let terminou = false
        let passos = 0
        mov.rolarSuave(area, 700, {
            aoAtualizar: () => { passos++ },
            aoTerminar: () => { terminou = true }
        })
        verify(!mov.ativo, "em movimento reduzido não deve ligar animação contínua")
        compare(area.contentY, 700, "deve ir direto ao destino em 0 ms")
        tryVerify(() => terminou, 1000, "callback aoTerminar deve rodar em movimento reduzido")
        compare(passos, 1)
    }

    // T-02: prova real em Window do Qt Quick sob QSG_RENDER_LOOP=threaded com animação contínua
    // (sem mock JS), garantindo 0 confirmações prematuras antes do afterSynchronizing pós-gravação.
    Window {
        id: winT02
        width: 160
        height: 120
        visible: false
        property bool entregaPendente: false
        property bool sincronizadaNoQuadro: false
        property int geracaoGravacao: 0
        property int geracaoSync: 0
        property int confirmacoes: 0
        property int prematuras: 0
        Rectangle {
            id: animBox
            width: 30
            height: 30
            color: "magenta"
            NumberAnimation on x {
                running: winT02.visible
                loops: Animation.Infinite
                from: 0
                to: 120
                duration: 400
            }
        }
        onAfterSynchronizing: {
            if (entregaPendente) {
                sincronizadaNoQuadro = true
                geracaoSync = geracaoGravacao
            }
        }
        onFrameSwapped: {
            if (sincronizadaNoQuadro) {
                sincronizadaNoQuadro = false
                if (geracaoSync < geracaoGravacao)
                    prematuras++
                entregaPendente = false
                confirmacoes++
            } else if (entregaPendente) {
                winT02.update()
            }
        }
    }

    function test_5_t02_barreira_afterSynchronizing_frameSwapped() {
        barreiraT02.confirmacoes = 0
        barreiraT02.updates = 0
        barreiraT02._entregaSincronizadaNoQuadro = false
        barreiraT02.apiSim._entregaPendente = true
        // Quadro anterior (já em voo antes da gravação) termina swap sem ter sincronizado a gravação:
        barreiraT02.dispararFrameSwapped()
        compare(barreiraT02.confirmacoes, 0, "não pode confirmar entrega antes de afterSynchronizing")
        compare(barreiraT02.updates, 1, "deve solicitar novo quadro quando gravação chegou após sync")
        // Próximo quadro sincroniza e exibe:
        barreiraT02.dispararAfterSynchronizing()
        barreiraT02.dispararFrameSwapped()
        compare(barreiraT02.confirmacoes, 1, "deve confirmar entrega após afterSynchronizing + frameSwapped")
        verify(!barreiraT02.apiSim._entregaPendente)

        // Sonda real em Window Qt Quick sob QSG_RENDER_LOOP=threaded com animação ativa:
        winT02.confirmacoes = 0
        winT02.prematuras = 0
        winT02.geracaoGravacao = 0
        winT02.geracaoSync = 0
        winT02.sincronizadaNoQuadro = false
        winT02.entregaPendente = false
        winT02.visible = true
        tryVerify(() => winT02.visible, 1000)
        for (let i = 1; i <= 15; i++) {
            const antes = winT02.confirmacoes
            winT02.geracaoGravacao = i
            winT02.entregaPendente = true
            winT02.update()
            tryVerify(() => winT02.confirmacoes === antes + 1, 2000, "quadro real T-02 não confirmou entrega #" + i)
        }
        winT02.visible = false
        compare(winT02.confirmacoes, 15, "todas as 15 entregas reais deveriam confirmar")
        compare(winT02.prematuras, 0, "zero confirmações prematuras em Window real com animação contínua")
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


def tudo_passou(saida):
    """Todos os casos do TESTE e o cleanupTestCase com PASS, e nenhuma reprovação."""
    casos = re.findall(r"function (test_\w+)\(", TESTE) + ["cleanupTestCase"]
    return (all(re.search(rf"^PASS .*::{c}\(\)", saida, re.M) for c in casos)
            and not re.search(r"^(FAIL!|XPASS|QFATAL|SKIP)", saida, re.M))


def rodar(cmd, pasta, limite=180, depois_do_fim=10):
    """(código, saída, preso). Espera até `limite`; com o cleanupTestCase já escrito, só mais `depois_do_fim` s."""
    caminho = os.path.join(pasta, "saida.log")
    with open(caminho, "w") as f:
        p = subprocess.Popen(cmd, env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QSG_RENDER_LOOP="threaded"),
                             stdout=f, stderr=subprocess.STDOUT)
        fim, acabou = time.monotonic() + limite, False
        while p.poll() is None and time.monotonic() < fim:
            time.sleep(0.1)
            if not acabou and "::cleanupTestCase()" in open(caminho, errors="replace").read():
                acabou, fim = True, time.monotonic() + depois_do_fim
        preso = p.poll() is None
        if preso:
            p.kill()
        p.wait()
    return p.returncode, open(caminho, errors="replace").read(), preso


def main():
    qmltestrunner = runner()
    falhou = []
    for copia, base_dir, qml_dir in (
        ("app", "app/base", "app/qml"),
        ("android", "android/rust/base", "android/rust/qml"),
    ):
        if copia != "app":  # Android suspenso na 0.9.20.
            continue
        main_txt = open(os.path.join(RAIZ, qml_dir, "Main.qml"), encoding="utf-8").read()
        if "onAfterSynchronizing:" not in main_txt or "_entregaSincronizadaNoQuadro" not in main_txt:
            print(f"✘ {copia}: Main.qml sem barreira T-02")
            falhou.append(copia)
            continue
        pasta = tempfile.mkdtemp(prefix=f"rustinho-qml-p6-{copia}-")
        try:
            mod = os.path.join(pasta, "rustinho")
            os.makedirs(mod)
            shutil.copy(os.path.join(RAIZ, base_dir, "Tema.qml"), os.path.join(mod, "Tema.qml"))
            if copia == "app":
                shutil.copy(os.path.join(RAIZ, base_dir, "Paleta019.qml"), os.path.join(mod, "Paleta019.qml"))
                shutil.copy(os.path.join(RAIZ, base_dir, "ServicosDaTela.qml"), mod)
            shutil.copy(os.path.join(RAIZ, qml_dir, "Movimento.qml"), os.path.join(mod, "Movimento.qml"))
            with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
                f.write("module rustinho\nsingleton Tema 1.0 Tema.qml\nMovimento 1.0 Movimento.qml\n"
                        + ("Paleta019 1.0 Paleta019.qml\n" if copia == "app" else ""))
                if copia == "app":
                    f.write("singleton ServicosDaTela 1.0 ServicosDaTela.qml\n")
            arquivo = os.path.join(pasta, f"tst_p6_{copia}.qml")
            with open(arquivo, "w", encoding="utf-8") as f:
                f.write(TESTE.replace("%COPIA%", copia))
            codigo, saida, preso = rodar([qmltestrunner, "-import", pasta, "-input", arquivo], pasta)
            print(saida)
            if preso and tudo_passou(saida):
                print(f"AVISO: {copia}: todos os casos passaram; o Qt prendeu ao destruir a janela (encerrado)")
            elif preso:
                print(f"{copia}: PRESO antes de todos os casos passarem")
                falhou.append(copia)
            elif codigo != 0:
                falhou.append(copia)
        finally:
            shutil.rmtree(pasta, ignore_errors=True)
    print("RESULTADO:", "reprovou em " + ", ".join(falhou) if falhou else "a cópia do computador passou")
    sys.exit(1 if falhou else 0)


if __name__ == "__main__":
    main()
