#!/usr/bin/env python3
"""024, sobras dos componentes. O topo do Estoque muda de lugar sem tirar nada de quem está nele.

Com o Main de verdade e o núcleo de mentira do qml_024_cortes: em O que comprar, Parados, Encomendas e Mais vendidos, o topo
(cartões, busca, dias e pílulas) rola junto com a lista na janela estreita e fica parado na larga. Quando a janela cruza os
760 de largura, nos dois sentidos, com a pessoa no meio do que fazia:
- quem tinha o foco continua com ele: a busca, o campo dos dias e a pílula onde a pessoa estava com as setas;
- o texto, o cursor e a seleção ficam como estavam, e a próxima tecla entra no mesmo lugar;
- os dias digitados pela metade não são gravados (nenhum estoque_dias): só o Enter da pessoa grava, uma vez, o número todo;
- andar com as setas nas pílulas continua só andando, sem escolher;
- o campo dentro de um escopo de foco também volta com a seleção.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_topo.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parent / "bancada024")]
import bancada  # noqa: E402
from qml_024_cortes import CASOS as CORTES, cena  # noqa: E402

# Só as ajudas do qml_024_cortes (rolar, esperar a tela parar), sem os casos dele.
AJUDAS = CORTES[:CORTES.index("    // ---- lista vazia no Estoque ----")]

CASOS = AJUDAS + """
    function dias(lista) { return lista.filter(c => c.cmd === "estoque_dias") }
    function grupo() { return todos(t, i => i.modelo !== undefined && i.atual !== undefined && i.numeroPara !== undefined && aVista(i))[0] }
    function alvo(qual) {
        if (qual === "pilula")
            return todos(grupo(), i => i.modelData !== undefined && i.ativa === false && aVista(i))[0]
        const c = todos(t, i => i.entrada !== undefined && (qual === "dias" ? i.sufixo === "dias" : i.icone === "busca") && aVista(i))[0]
        return c ? c.entrada : null
    }
    function comFoco(item) {
        let r = item.activeFocus ? item : null
        for (const f of item.children) r = comFoco(f) || r
        return r
    }
    function estado(e) {
        return e.text === undefined ? "foco=" + e.activeFocus
            : "foco=" + e.activeFocus + " texto=" + e.text + " cursor=" + e.cursorPosition + " seleção=" + e.selectionStart + "-" + e.selectionEnd
    }
    function mudar(q) {
        const [l, a] = q.split("x").map(Number)
        w.width = l; w.height = a
        passar(250)
        quieta(t)
        wait(100)
    }

    function test_foco_ao_mudar_a_janela_data() {
        const r = []
        for (const [s, alvos] of [["comprar", ["busca", "dias"]], ["parados", ["busca", "dias"]], ["encomendas", ["busca", "pilula"]], ["vendidos", ["busca", "pilula"]]])
            for (const a of alvos)
                for (const ida of [["1200x760", "700x760"], ["700x760", "1366x768"]])
                    r.push({tag: s + " " + a + " " + ida.join(">"), s: s, a: a, ida: ida})
        return r
    }
    function test_foco_ao_mudar_a_janela(d) {
        cheio = true
        Tema.oculto = false
        abrir("TelaEstoque", {secao: d.s}, d.ida[0])
        quieta(t)
        const e = alvo(d.a)
        verify(!!e, "achar " + d.a)
        e.forceActiveFocus(Qt.TabFocusReason)
        wait(50)
        verify(e.activeFocus, "foco no começo")
        let esperado = ""
        if (d.a === "dias") {
            keyClick("9")
            esperado = "foco=true texto=9 cursor=1 seleção=1-1"
        } else if (d.a === "busca") {
            for (const c of "fil")
                keyClick(c)
            passar(500)
            quieta(t)
            tryVerify(() => e.activeFocus, 2000, "a busca recarregada fica com o foco")
            e.select(3, 1)
            esperado = "foco=true texto=fil cursor=1 seleção=1-3"
        } else {
            esperado = "foco=true"
        }
        compare(estado(e), esperado, "antes de mudar a janela")
        const escolhida = d.a === "pilula" ? grupo().atual : ""
        Api.chamados = []

        mudar(d.ida[1])
        compare(JSON.stringify(dias(Api.chamados)), "[]", "GRAVOU os dias pela metade ao cruzar para " + d.ida[1])
        compare(estado(e), esperado, "FOCO depois de cruzar para " + d.ida[1])

        // A próxima tecla entra no mesmo lugar.
        if (d.a === "dias") {
            keyClick("0")
            esperado = "foco=true texto=90 cursor=2 seleção=2-2"
            compare(estado(e), esperado, "a tecla seguinte")
        } else if (d.a === "busca") {
            keyClick("x")
            esperado = "foco=true texto=fx cursor=2 seleção=2-2"
            compare(estado(e), esperado, "a tecla seguinte")
            passar(500)
            quieta(t)
            tryVerify(() => e.activeFocus, 2000, "a busca recarregada fica com o foco")
        } else {
            keyClick(Qt.Key_Left)
            wait(50)
            const agora = comFoco(grupo())
            verify(!!agora && agora !== e && agora.modelData !== undefined, "a seta anda para outra pílula")
            compare(grupo().atual, escolhida, "a seta não escolhe")
            keyClick(Qt.Key_Right)
            wait(50)
            verify(e.activeFocus, "a seta volta à pílula de antes")
        }

        mudar(d.ida[0])
        compare(JSON.stringify(dias(Api.chamados)), "[]", "GRAVOU os dias pela metade ao voltar para " + d.ida[0])
        compare(estado(e), esperado, "FOCO depois de voltar para " + d.ida[0])
        if (d.a === "pilula")
            compare(grupo().atual, escolhida, "mudar a janela não escolhe pílula")

        // Só o Enter da pessoa grava, uma vez, o número todo.
        if (d.a === "dias") {
            keyClick(Qt.Key_Return)
            wait(100)
            compare(JSON.stringify(dias(Api.chamados).map(c => c.dados)),
                    JSON.stringify([{qual: d.s === "comprar" ? "compra" : "parado", dias: "90"}]), "o Enter grava")
        }
    }
    // O campo dentro de um escopo de foco (FocusScope): quem volta a ter o foco é ele, o de mais dentro, com a seleção, e não o
    // escopo (que devolveria o foco sem a seleção).
    function test_campo_dentro_de_um_escopo() {
        abrir("TelaEstoque", {secao: "comprar"}, "1200x760")
        tryVerify(() => w.active, 2000, "a janela não ficou ativa")
        const c = Qt.createQmlObject(`import QtQuick; import rustinho
            Item {
                width: 400; height: 200
                property alias campo: campo
                Item { id: a; width: 200; height: 100 }
                Item { id: b; y: 100; width: 200; height: 100 }
                property Item casa: a
                Item {
                    id: pedaco; parent: casa; width: 200; height: 40
                    FocusScope { width: 200; height: 40; TextInput { id: campo; anchors.fill: parent; text: "filtro"; focus: true } }
                }
                MudarDeLugar { id: mudanca }
                function trocar() { mudanca.levar(pedaco, () => casa = casa === a ? b : a) }
            }`, w.contentItem)
        try {
            c.campo.forceActiveFocus()
            c.campo.select(4, 1)
            const esperado = "foco=true texto=filtro cursor=1 seleção=1-4"
            compare(estado(c.campo), esperado, "antes")
            for (const vez of [1, 2]) {
                c.trocar()
                compare(estado(c.campo), esperado, "ESCOPO, na mudança " + vez)
            }
        } finally {
            c.destroy()
        }
    }
"""


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(bancada.rodar(raiz, cena(CASOS).replace('name: "Cortes024"', 'name: "Topo024"'),
                                   casos=["Topo024::" + c for c in sys.argv[2:]], escala="1", tempo=600))
