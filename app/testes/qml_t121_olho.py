#!/usr/bin/env python3
"""016 T121. Olho e Campo reais, com a resposta da autorização controlada pela cena.

Esta prova acompanha o pedido e a cobertura. A senha no abismo, o F12 global,
a auditoria e a contagem de atividade pertencem às provas do programa.

RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_t121_olho.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402


CENA = """
import QtQuick
import QtTest
import rustinho

TestCase {
    id: caso
    name: "OlhoT121"
    visible: true
    width: 520
    height: 260
    when: windowShown

    Rectangle {
        id: fundo
        anchors.fill: parent
        color: Tema.cartao
        palette.window: color
        Olho { id: olho; x: 32; y: 26 }
        Campo { id: custo; x: 32; y: 92; width: 340; rotulo: "Custo"; sensivel: true }
        TextInput { id: prancheta; x: 32; y: 210; width: 140; height: 22 }
    }
    SignalSpy {
        id: pedidos
        target: "pedirRevelacao" in Tema ? Tema : null
        signalName: "pedirRevelacao"
    }

    function init() {
        olho.forceActiveFocus(Qt.TabFocusReason)
        // Na árvore anterior à T121 ainda é possível observar o clique e o foco.
        Tema.oculto = true
        if ("gruposProtegidos" in Tema)
            Tema.gruposProtegidos = ["financeiro", "custos_ficha"]
        if ("grupoPrivado" in custo)
            custo.grupoPrivado = "custos_ficha"
        custo.texto = "37,42"
        pedidos.clear()
    }

    function fechou() {
        compare(Tema.oculto, true)
        compare(Tema.protegidos, true)
        compare(Tema.avisoOlho, false)
        verify(Tema.sigilo("ABCD") !== "ABCD")
        verify(Tema.ocultarGrupo("financeiro"))
        verify(Tema.ocultarGrupo("resultados"))
    }

    function parcial() {
        compare(Tema.oculto, false)
        compare(Tema.sigilo("ABCD"), "ABCD")
        compare(Tema.protegidos, true)
        compare(Tema.avisoOlho, false)
        verify(Tema.ocultarGrupo("financeiro"))
        verify(Tema.ocultarGrupo("custos_ficha"))
        verify(!Tema.ocultarGrupo("resultados"))
        verify(!Tema.ocultarGrupo("comissao"))
        compare(Tema.mascaraGrupo("79,51", "resultados"), "79,51")
        const protegido = Tema.mascaraGrupo("79,51", "financeiro")
        verify(typeof protegido === "string" && !/[0-9]/.test(protegido), "valor financeiro visível")
    }

    function revelou() {
        compare(Tema.oculto, false)
        compare(Tema.protegidos, false)
        verify(!Tema.ocultarGrupo("financeiro"))
        verify(!Tema.ocultarGrupo("custos_ficha"))
        compare(Tema.mascaraGrupo("79,51", "financeiro"), "79,51")
    }

    function test_clique_cancelar_fechar_e_reabrir() {
        mouseClick(olho)
        compare(pedidos.count, 1, "T121_ABRIU_SEM_PEDIR")
        const cancelada = Tema.geracaoOlho
        // Cancelamento no abismo: não há confirmação do núcleo.
        Tema.cobrirProtegidos()
        parcial()
        // Uma resposta que já estava a caminho não reabre o pedido cancelado.
        Tema.revelarOlho(cancelada)
        parcial()
        mouseClick(olho)
        fechou()
        compare(pedidos.count, 1, "fechar não pede senha")
        mouseClick(olho)
        compare(pedidos.count, 2)
        parcial()
        Tema.revelarOlho(Tema.geracaoOlho)
        revelou()
        mouseClick(olho)
        fechou()
        compare(pedidos.count, 2)
    }

    function test_teclado_e_acessibilidade() {
        for (const tecla of [Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter, null]) {
            pedidos.clear()
            olho.forceActiveFocus(Qt.TabFocusReason)
            if (tecla === null)
                olho.Accessible.pressAction()
            else
                keyClick(tecla)
            compare(pedidos.count, 1, "T121_ATIVACAO " + tecla)
            parcial()
            keyClick(Qt.Key_Space)
            fechou()
            compare(pedidos.count, 1)
        }
    }

    function test_resposta_da_abertura_anterior() {
        mouseClick(olho)
        compare(pedidos.count, 1)
        const antiga = Tema.geracaoOlho
        mouseClick(olho)
        Tema.revelarOlho(antiga)
        fechou()
        mouseClick(olho)
        const nova = Tema.geracaoOlho
        verify(antiga !== nova)
        Tema.revelarOlho(antiga)
        parcial()
        Tema.revelarOlho(nova)
        revelou()
        compare(pedidos.count, 2)
    }

    function test_liberacoes_da_loja() {
        Tema.gruposProtegidos = []
        mouseClick(olho)
        compare(pedidos.count, 0)
        compare(Tema.oculto, false)
        for (const grupo of ["financeiro", "custos_ficha", "resultados", "comissao"]) {
            verify(!Tema.ocultarGrupo(grupo))
            compare(Tema.mascaraGrupo("81,32", grupo), "81,32")
        }
        mouseClick(olho)
        compare(pedidos.count, 0)
        Tema.gruposProtegidos = ["comissao", "resultados"]
        mouseClick(olho)
        compare(pedidos.count, 1)
        verify(!Tema.ocultarGrupo("financeiro"))
        verify(!Tema.ocultarGrupo("custos_ficha"))
        verify(Tema.ocultarGrupo("comissao"))
        verify(Tema.ocultarGrupo("resultados"))
    }

    function test_nomes_publicos() {
        for (const nome of ["Fornecedor de teste", "Emitente de teste"]) {
            compare(Tema.mascaraGrupo(nome, "publico"), nome)
            mouseClick(olho)
            parcial()
            compare(Tema.mascaraGrupo(nome, "publico"), nome)
            mouseClick(olho)
        }
    }

    function imagem() {
        quadros(olho, 2)
        return grabImage(olho)
    }

    function test_aparencia_parcial() {
        mouseMove(fundo, 480, 220)
        const fechado = imagem()
        keyClick(Qt.Key_Space)
        parcial()
        const misto = imagem()
        Tema.revelarOlho(Tema.geracaoOlho)
        revelou()
        const aberto = imagem()
        verify(!misto.equals(aberto), "T121_PARECE_TOTALMENTE_ABERTO")
        verify(!misto.equals(fechado), "T121_PARECE_TOTALMENTE_FECHADO")
        Tema.cobrirProtegidos()
        parcial()
        verify(!imagem().equals(aberto), "T121_VENCEU_MAS_PARECE_ABERTO")
    }

    function copiado() {
        prancheta.text = ""
        prancheta.paste()
        return prancheta.text
    }

    function campoCoberto() {
        verify(custo.entrada.activeFocus)
        verify(custo.escondido, "T121_FOCO_REVELOU_CUSTO")
        verify(!/[0-9]/.test(custo.entrada.displayText))
        verify(!custo.mostrarCopiar)
        prancheta.text = "CONTROLE"
        prancheta.selectAll()
        prancheta.copy()
        compare(copiado(), "CONTROLE")
        custo.entrada.selectAll()
        keyClick(Qt.Key_C, Qt.ControlModifier)
        compare(copiado(), "CONTROLE", "Ctrl+C copiou o custo")
        custo.copiar()
        compare(copiado(), "CONTROLE", "Campo.copiar() copiou o custo")
    }

    function test_campo_com_foco_e_edicao_preservada() {
        custo.entrada.forceActiveFocus()
        campoCoberto()
        Tema.trocarOlho()
        campoCoberto()
        compare(pedidos.count, 1)
        Tema.revelarOlho(Tema.geracaoOlho)
        compare(custo.entrada.displayText, "37,42")
        custo.entrada.selectAll()
        keyClick(Qt.Key_8)
        compare(custo.texto, "8")
        Tema.cobrirProtegidos()
        parcial()
        campoCoberto()
        compare(custo.texto, "8", "a cobertura apagou a edição")
        compare(pedidos.count, 1, "atividade depois de vencer não renova a autorização")
        Tema.trocarOlho()
        Tema.trocarOlho()
        compare(pedidos.count, 2)
        Tema.revelarOlho(Tema.geracaoOlho)
        compare(custo.entrada.displayText, "8")
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(bancada.rodar(raiz, CENA, casos=sys.argv[2:]))
