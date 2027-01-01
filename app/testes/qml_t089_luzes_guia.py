#!/usr/bin/env python3
"""016 T089 (D3 da revisão 12): as luzes do Guia acompanham a rolagem sem refazer os pedaços a cada quadro.

Medido na APU (10/12): com 8 campos acesos, a rolagem perdia quadros (pior quadro 25-30 ms). O Guia refazia os
pedaços das luzes a cada passo da rolagem, em 960 vagas fixas. A rolagem não muda a forma das luzes, só a posição.

Casos:
  1. rolar com 8 luzes acesas não refaz os pedaços, e os pedaços não têm vagas vazias;
  2. as luzes andam com os campos (o contorno fica na caixa de cada campo, depois da rolagem);
  3. quando a forma muda (um campo cresce), os pedaços se refazem e batem com a conta de agora;
  4. sem luzes, nenhum pedaço.

Uso: python3 app/testes/qml_t089_luzes_guia.py [raiz]   (RUSTINHO_QMLTESTRUNNER escolhe o Qt)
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
    name: "T089LuzesDoGuia"
    width: 700
    height: 500
    visible: true   // o TestCase nasce invisível, e o Guia não acende campo invisível
    when: windowShown

    Flickable {
        id: area
        width: 700
        height: 500
        contentWidth: 700
        contentHeight: coluna.height
        Column {
            id: coluna
            spacing: 6
            Repeater {
                id: cartoes
                model: 40
                Rectangle { width: 600; x: 20; height: 44; color: "#333" }
            }
        }
    }

    Guia { id: guia }
    QtObject {
        id: atendimento
        property bool movimentoAtivo: false
        property bool descidaAnimando: false
        property int chamadas: 0
        property var chegada: null
        // Em cima do campo sobra o lugar da luz inteira.
        function rolarSuave(rolagem, destinoY, opcoes) {
            compare(rolagem, area)
            compare(destinoY, cartoes.itemAt(25).mapToItem(area.contentItem, 0, 0).y - Tema.buscaAlcance)
            chamadas++
            chegada = opcoes.aoTerminar
        }
    }
    QtObject { id: parcial }

    property int refeitos: 0
    Connections {
        target: guia
        function onPedacosLuzChanged() { caso.refeitos++ }
    }

    function acesos(n) {
        const l = []
        for (let k = 0; k < n; k++)
            l.push(cartoes.itemAt(1 + 2 * k))
        return l
    }

    function init() {
        failOnWarning(/TypeError|ReferenceError/)
        Tema.modoMovimento = "desligado"
        area.contentY = 0
        for (let k = 0; k < 40; k++)
            cartoes.itemAt(k).height = 44
    }

    function cleanup() {
        guia.semDestaque(true)
        ServicosDaTela.desregistrar(atendimento)
        ServicosDaTela.desregistrar(parcial)
        atendimento.movimentoAtivo = atendimento.descidaAnimando = false
        atendimento.chegada = null
        atendimento.chamadas = 0
    }

    function test_c4_guia_local_sem_rolagem_data() {
        return [{tag:"sem serviço",servico:null}, {tag:"sem rolagem",servico:parcial}]
    }
    function test_c4_guia_local_sem_rolagem(d) {
        if (d.servico)
            verify(ServicosDaTela.registrar(d.servico))
        let chegou = 0
        guia.destacar(cartoes.itemAt(25), area, false, () => chegou++)
        tryVerify(() => chegou === 1)
        compare(guia.aguardandoChegada, false)
        compare(guia.precisaAcompanhar, false)
        compare(area.contentY, 0)
    }

    function test_c4_guia_local_acompanha_servico() {
        verify(ServicosDaTela.registrar(atendimento))
        let chegou = 0
        guia.destacar(cartoes.itemAt(25), area, false, () => chegou++)
        compare(atendimento.chamadas, 1)
        compare(guia.aguardandoChegada, true)
        compare(chegou, 0)
        atendimento.movimentoAtivo = true
        compare(guia.precisaAcompanhar, true)
        area.contentY = 1100
        atendimento.movimentoAtivo = false
        atendimento.chegada(false)
        // Dev4 (dono, 29/12/2026): a luz acende e só então o cursor chega.
        compare(chegou, 0, "o cursor chegou antes da luz")
        compare(guia.chegadaDiretaPendente, true)
        tryVerify(() => chegou === 1)
        compare(guia.opacidadeDestaque, 1, "o cursor chegou antes de a luz acender toda")
        compare(guia.aguardandoChegada, false)
        compare(guia.precisaAcompanhar, false)
        atendimento.descidaAnimando = true
        compare(guia.precisaAcompanhar, true)
        ServicosDaTela.desregistrar(atendimento)
        compare(guia.precisaAcompanhar, false)
        guia.semDestaque(true)
        atendimento.chegada(false)
        compare(chegou, 1)
    }

    function test_c4_trocar_atendimento_durante_chegada_data() {
        return [{tag:"com rolagem",indice:25}, {tag:"à vista",indice:1}]
    }
    function test_c4_trocar_atendimento_durante_chegada(d) {
        verify(ServicosDaTela.registrar(atendimento))
        let antiga = 0, nova = 0
        const item = cartoes.itemAt(d.indice)
        guia.destacar(item, area, false, () => antiga++)
        verify(guia.aguardandoChegada || guia.chegadaDiretaPendente)
        ServicosDaTela.desregistrar(atendimento)
        verify(ServicosDaTela.registrar(parcial))
        if (atendimento.chegada)
            atendimento.chegada(false)
        wait(30)
        compare(antiga, 0)
        compare(guia.aguardandoChegada, false)
        compare(guia.chegadaDiretaPendente, false)
        compare(guia.alvo, null)
        guia.destacar(item, area, false, () => nova++)
        if (atendimento.chegada)
            atendimento.chegada(false)
        tryVerify(() => nova === 1)
        compare(antiga, 0)
        compare(guia.alvo, item)
    }

    function test_c4_guia_cancelada_durante_rolagem() {
        verify(ServicosDaTela.registrar(atendimento))
        let chegou = 0
        guia.destacar(cartoes.itemAt(25), area, false, () => chegou++)
        compare(atendimento.chamadas, 1)
        guia.semDestaque(true)
        atendimento.chegada(false)
        wait(30)
        compare(chegou, 0)
        compare(guia.alvo, null)
    }

    function acender(n) {
        const l = acesos(n)
        guia.destacar(l[0], area, false, null, l)
        tryVerify(() => guia.destacando && guia.luzes.length === n, 3000, "as luzes não acenderam")
        return l
    }

    function test_1_rolar_nao_refaz_os_pedacos() {
        acender(8)
        const pedacos = guia.pedacosLuz.length
        verify(pedacos > 0)
        verify(pedacos <= 8 * 8, "vagas vazias nos pedaços: " + pedacos + " pedaços para 8 luzes")
        for (let i = 0; i < guia.pedacosLuz.length; i++)
            verify(guia.pedacosLuz[i].luz >= 0, "vaga vazia no pedaço " + i)
        caso.refeitos = 0
        for (let i = 1; i <= 12; i++)
            area.contentY = i * 7.5
        compare(caso.refeitos, 0, "a rolagem refez os pedaços das luzes " + caso.refeitos + " vezes")
    }

    function test_2_as_luzes_andam_com_os_campos() {
        const l = acender(8)
        area.contentY = 61.5
        for (let k = 0; k < 8; k++) {
            const p = l[k].mapToItem(guia, 0, 0)
            const r = guia.luzes[k]
            verify(Math.abs(r.x - (p.x - guia.folga)) < 0.5 && Math.abs(r.y - (p.y - guia.folga)) < 0.5,
                   "a luz " + k + " ficou em " + r.y + ", o campo está em " + p.y)
        }
    }

    function test_3_a_forma_muda_e_os_pedacos_se_refazem() {
        const l = acender(8)
        caso.refeitos = 0
        l[0].height = 120
        tryVerify(() => caso.refeitos > 0, 2000, "o campo cresceu e os pedaços não se refizeram")
        compare(JSON.stringify(guia.pedacosLuz), JSON.stringify(guia._pedacosDasLuzes(guia.luzes, Tema.buscaAlcance)))
    }

    // Revisão T089 (g2, g3, g7, g9, g10): a forma é de TODAS as luzes, das posições relativas e do alcance. Depois de
    // cada mudança a rolagem anda um pixel inteiro (só para o Guia medir de novo; a rolagem sozinha não muda a forma).
    function refazOuNao(mudar, esperaRefazer, oque) {
        caso.refeitos = 0
        mudar()
        // Os cartões de baixo só vão para o lugar no quadro seguinte.
        verify(waitForPolish(area.Window.window, 20000), "a tela não terminou de se arrumar")
        area.contentY = area.contentY + 1
        const conta = guia._pedacosDasLuzes(guia.luzes, Tema.buscaAlcance)
        if (esperaRefazer) {
            tryVerify(() => caso.refeitos > 0, 2000, oque + ": os pedaços não se refizeram")
            compare(JSON.stringify(guia.pedacosLuz), JSON.stringify(conta), oque + ": pedaços diferentes da conta")
        } else {
            wait(50)
            compare(caso.refeitos, 0, oque + ": refez os pedaços sem a forma mudar")
            // Abaixo de 1/64 px os pedaços ficam os de antes, de propósito: a diferença não se vê.
            compare(guia.pedacosLuz.length, conta.length, oque + ": quantidade de pedaços")
            for (let i = 0; i < conta.length; i++) {
                const a = guia.pedacosLuz[i], b = conta[i]
                verify(a.luz === b.luz && Math.abs(a.r.x - b.r.x) < 1 / 64 && Math.abs(a.r.y - b.r.y) < 1 / 64
                       && Math.abs(a.r.width - b.r.width) < 1 / 64 && Math.abs(a.r.height - b.r.height) < 1 / 64,
                       oque + ": o pedaço " + i + " ficou longe da conta")
            }
        }
    }

    function test_5_so_a_ultima_luz_muda() {
        const l = acender(8)
        refazOuNao(() => { l[7].height = 90 }, true, "a última luz cresceu")
        refazOuNao(() => { l[3].height = 60 }, true, "uma luz do meio cresceu")
    }

    function test_6_so_a_distancia_entre_as_luzes_muda() {
        acender(8)
        // Um cartão APAGADO entre a 2ª e a 3ª luz cresce: as luzes de baixo descem, os tamanhos não mudam.
        refazOuNao(() => { cartoes.itemAt(4).height = 70 }, true, "a distância entre as luzes mudou")
    }

    function test_7_o_alcance_muda() {
        acender(3)
        const antes = Tema.largura
        try {
            refazOuNao(() => { Tema.largura = 500 }, true, "a tela ficou estreita")
            verify(Tema.buscaAlcance !== 30, "o alcance não mudou com a tela estreita")
        } finally {
            Tema.largura = antes
        }
    }

    function test_8_fracao_de_pixel() {
        const l = acender(4)
        refazOuNao(() => { l[2].height = 44.25 }, true, "a luz cresceu 1/4 de pixel")
        refazOuNao(() => { l[2].height = 44.253 }, false, "a luz cresceu 0,003 px")
    }

    function test_4_sem_luzes_nenhum_pedaco() {
        acender(3)
        guia.semDestaque(true)
        guia.definirPecas([])
        guia.alvo = null
        guia.area = Qt.rect(0, 0, 0, 0)
        tryVerify(() => guia.luzes.length === 0, 2000)
        compare(guia.pedacosLuz.length, 0)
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
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-t089-luzes-")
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
        arquivo = os.path.join(pasta, "tst_t089_luzes.qml")
        with open(arquivo, "w", encoding="utf-8") as f:
            f.write(TESTE)
        r = subprocess.run(
            [qmltestrunner, "-import", pasta, "-input", arquivo],
            env=dict(os.environ, QT_QPA_PLATFORM="offscreen"),
            capture_output=True, text=True, errors="replace",
        )
        print(r.stdout + r.stderr)
        codigo = r.returncode
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
    print("RESULTADO:", "APROVADO" if codigo == 0 else "REPROVADO")
    sys.exit(0 if codigo == 0 else 1)


if __name__ == "__main__":
    main()
