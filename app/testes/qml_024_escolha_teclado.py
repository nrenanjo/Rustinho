#!/usr/bin/env python3
"""024 (escolha-teclado, parte A5 da T072 da 016). A janelinha de escolha inteira no teclado.

- Início e Fim levam ao primeiro e ao último cartão, à vista também numa lista que rola;
- o leitor de tela sabe qual é a escolha de agora, e só ela, e a ação dele escolhe como o clique;
- com o Enter (ou o Espaço) preso, a janelinha abre uma vez, não escolhe e não reabre; só um toque novo escolhe.

A tecla presa e a leitura do que o leitor de tela recebe saem do executável do qml_inicio019 (app/testes/inicio.cpp),
compilado na hora, como no qml_024_teclas.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_escolha_teclado.py [raiz] [caso...]
"""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402
import qml_inicio019  # noqa: E402

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

Item {
    id: palco
    width: 900; height: 420
    readonly property var ufs: ["AC", "AL", "AM", "AP", "BA", "CE", "DF", "ES", "GO", "MA", "MG", "MS", "MT", "PA", "PB", "PE", "PI",
                                "PR", "RJ", "RN", "RO", "RR", "RS", "SC", "SE", "SP", "TO"]
    property int avisos: 0
    EscolherUnidade { id: unidades; onEscolhida: palco.avisos++ }
    Selecao { id: periodo; width: 300; rotulo: "Período"; modelo: ["Hoje", "Esta semana", "Este mês", "Este ano"]; indice: 1; onEscolhido: palco.avisos++ }
    Selecao { id: estado; y: 100; width: 300; rotulo: "Estado"; modelo: palco.ufs; indice: 4 }

    TestCase {
        name: "EscolhaTeclado024"
        when: windowShown

        function initTestCase() { Tema.largura = 900; Tema.altura = 420 }
        function janelinha(s) { return Array.from(s.data).find(d => d && d.objectName === "escolherOpcao") }
        function cartao(j, i) { return findChild(j.contentItem, "opcao_" + i) }
        function foco() { return palco.Window.activeFocusItem }
        function abrir(s) {
            s.combo.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
            const j = janelinha(s)
            tryVerify(() => j.opened, 1000, "a janelinha não abriu")
            tryVerify(() => foco() === cartao(j, s.indice), 1000, "o foco não nasceu na escolha de agora")
            assentar(palco, 0)
            return j
        }
        // O teclado manda um par de soltar e apertar a cada repetição, para quem estiver com o foco na hora.
        function repetir(tecla, vezes) {
            for (let i = 0; i < vezes; ++i) {
                N.tecla(foco(), tecla, false, true)
                N.tecla(foco(), tecla, true, true)
                wait(5)
            }
        }
        function init() {
            for (const s of [periodo, estado]) {
                const j = janelinha(s)
                j.close()
                tryVerify(() => !j.visible, 1000)
            }
            periodo.indice = 1
            palco.avisos = 0
        }

        function test_inicio_e_fim_data() {
            return [{tag: "quatro opções", quem: periodo, ultimo: 3}, {tag: "27 estados", quem: estado, ultimo: 26}]
        }
        function test_inicio_e_fim(d) {
            const j = abrir(d.quem), antes = d.quem.indice
            keyClick(Qt.Key_End)
            compare(foco(), cartao(j, d.ultimo), "FIM não foi à última opção")
            keyClick(Qt.Key_Home)
            compare(foco(), cartao(j, 0), "INICIO não foi à primeira opção")
            if (d.quem === estado)
                verify(j.contentItem.contentHeight > j.contentItem.height + 1, "a prova precisa de uma lista que rola")
            for (const [tecla, i] of [[Qt.Key_End, d.ultimo], [Qt.Key_Home, 0]]) {
                keyClick(tecla)
                const c = cartao(j, i), y = c.mapToItem(j.contentItem, 0, 0).y
                verify(y >= -0.5 && y + c.height <= j.contentItem.height + 0.5, "FORA_DA_VISTA: opção " + i)
            }
            compare(d.quem.indice, antes, "andar não escolhe")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !j.visible, 1000)
            compare(d.quem.indice, antes)
        }
        function test_marcada_data() {
            return ["dely", "dely_noite", "cerejeira", "cerejeira_noite"].map(tag => ({tag}))
        }
        function test_marcada(d) {
            Tema.tema = d.tag
            const j = abrir(periodo)
            const marcas = () => [0, 1, 2, 3].map(i => { const x = N.ax(cartao(j, i), -1); return x.marca ? x.fixa : "não se marca" })
            compare(marcas(), [false, true, false, false], "MARCADA")
            compare([0, 1, 2, 3].map(i => cartao(j, i).Accessible.checked), [false, true, false, false], "MARCADA no Accessible")
            // A marca é da escolha, e não do foco.
            keyClick(Qt.Key_End)
            compare(marcas(), [false, true, false, false], "MARCADA com o foco em outra")
        }
        function test_leitor_escolhe_data() { return test_marcada_data() }
        function test_leitor_escolhe(d) {
            Tema.tema = d.tag
            const j = abrir(periodo)
            N.ax(cartao(j, 2), 0)
            tryVerify(() => !j.visible, 1000, "a ação do leitor de tela não escolheu")
            compare(periodo.indice, 2)
            compare(palco.avisos, 1)
        }
        function test_unidade_marcada_data() {
            const casos = []
            for (const tema of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"])
                for (const troca of [false, true])
                    casos.push({tag: tema + (troca ? "_substituta" : "_unidade"), tema, troca})
            return casos
        }
        function test_unidade_recortada_data() {
            const casos = []
            for (const troca of [true, false])
                for (const tecla of [Qt.Key_Return, Qt.Key_Enter])
                    casos.push({tag:(troca ? "troca " : "unidade ")+tecla, troca, tecla})
            return casos
        }
        function test_unidade_recortada(d) {
            unidades.lista = ["UN", "KG", "CX"].concat(Array.from({length:80}, (_,i) => "U"+i))
                .map(s => ({sigla:s, descricao:s, linha:1, fracionada:false}))
            unidades.atual = "UN"
            unidades.open()
            tryCompare(unidades, "opened", true)
            const j = d.troca ? findChild(unidades, "apagarUnidade") : unidades
            try {
                if (d.troca) {
                    j.abrirCom("CX", 1)
                    tryCompare(j, "opened", true)
                    j.substituta = "UN"
                }
                const kg = findChild(j.contentItem, d.troca ? "substituta_KG" : "unidade_KG")
                kg.forceActiveFocus(Qt.TabFocusReason)
                assentar(palco, 0)
                let lista = kg.parent
                while (lista && !(lista instanceof Flickable)) lista = lista.parent
                verify(!!lista)
                lista.contentY = lista.contentHeight - lista.height
                verify(kg.activeFocus && kg.mapToItem(lista,0,0).y < 0)
                N.tecla(foco(), d.tecla, true, false)
                if (d.troca) compare(j.substituta, "UN", "primeiro toque só revela")
                repetir(d.tecla, 3)
                N.tecla(foco(), d.tecla, false, false)
                compare(palco.avisos, 0, "tecla presa não escolhe")
                if (d.troca) compare(j.substituta, "UN")
                verify(j.opened && kg.mapToItem(lista,0,0).y >= 0)
                keyClick(d.tecla)
                if (d.troca) compare(j.substituta, "KG")
                else compare(palco.avisos, 1)
            } finally {
                j.close()
                unidades.close()
            }
        }
        function test_unidade_marcada(d) {
            Tema.tema = d.tema
            unidades.lista = ["UN", "KG", "CX"].map(s => ({sigla:s, descricao:s, linha:1, fracionada:s === "KG"}))
            unidades.atual = "UN"
            unidades.open()
            tryCompare(unidades, "opened", true)
            const j = d.troca ? findChild(unidades, "apagarUnidade") : unidades
            try {
                if (d.troca) {
                    j.abrirCom("CX", 1)
                    tryCompare(j, "opened", true)
                    j.substituta = "UN"
                }
                assentar(palco, 0)
                const item = s => findChild(j.contentItem, (d.troca ? "substituta_" : "unidade_") + s)
                const marcas = () => ["UN", "KG"].map(s => {
                    const x = N.ax(item(s), -1)
                    verify(x.nome.startsWith(s + ", ") && x.press && !x.fora)
                    return x.marca ? x.fixa : "não se marca"
                })
                compare(marcas(), [true, false], "seleção confirmada da unidade")
                item("KG").forceActiveFocus(Qt.TabFocusReason)
                compare(marcas(), [true, false], "mover o foco não escolhe")
                N.ax(item("KG"), 0)
                if (d.troca) {
                    tryCompare(j, "substituta", "KG")
                    compare(marcas(), [false, true])
                    compare(palco.avisos, 0)
                } else {
                    tryCompare(j, "visible", false)
                    compare(palco.avisos, 1)
                }
                compare(unidades.atual, "UN", "quem confirma é a ficha")
            } finally {
                j.close()
                unidades.close()
                tryCompare(unidades, "visible", false)
                Tema.tema = "dely"
            }
        }
        function test_tecla_presa_data() {
            return [{tag: "Return", tecla: Qt.Key_Return}, {tag: "Enter", tecla: Qt.Key_Enter}, {tag: "Espaço", tecla: Qt.Key_Space}]
        }
        function test_tecla_presa(d) {
            const j = janelinha(periodo)
            let abriu = 0
            const contar = () => { ++abriu }
            j.aboutToShow.connect(contar)
            periodo.combo.forceActiveFocus(Qt.TabFocusReason)
            verify(N.tecla(foco(), d.tecla, true, false))
            tryVerify(() => j.opened && foco() === cartao(j, 1), 1000)
            // Presa, nada é escolhido, nem com o foco em outro cartão.
            repetir(d.tecla, 6)
            compare([j.opened, periodo.indice, palco.avisos, abriu], [true, 1, 0, 1], "PRESA: escolheu sozinha")
            keyClick(Qt.Key_End)
            repetir(d.tecla, 6)
            compare([j.opened, periodo.indice, palco.avisos, abriu], [true, 1, 0, 1], "PRESA no último: escolheu sozinha")
            N.tecla(foco(), d.tecla, false, false)
            wait(20)
            verify(j.opened, "soltar a tecla que abriu não escolhe")
            // Um toque novo escolhe, uma vez, e a repetição dele não reabre.
            verify(N.tecla(foco(), d.tecla, true, false))
            if (d.tecla === Qt.Key_Space)
                N.tecla(foco(), d.tecla, false, false)
            tryVerify(() => !j.visible, 1000, "o toque novo não escolheu")
            tryVerify(() => foco() === periodo.combo, 1000, "o foco volta ao campo")
            repetir(d.tecla, 6)
            compare([j.visible, periodo.indice, palco.avisos, abriu], [false, 3, 1, 1], "REABRIU sozinha")
            j.aboutToShow.disconnect(contar)
        }
        // A tecla solta e apertada de novo continua abrindo.
        function test_abre_de_novo() {
            const j = abrir(periodo)
            keyClick(Qt.Key_Return)
            tryVerify(() => !j.visible, 1000)
            keyClick(Qt.Key_Return)
            tryVerify(() => j.opened, 1000)
        }
    }
}
"""


def rodar_com_teclas(raiz, cena, casos):
    """A cena no executável que sabe repetir tecla e ler a acessibilidade, com o Qt do qmltestrunner indicado."""
    qmake = os.environ.get("QMAKE") or str(Path(os.environ.get("RUSTINHO_QMLTESTRUNNER", "/usr/lib/qt6/bin/qmltestrunner")).with_name("qmake"))
    qt = dict(l.split(":", 1) for l in subprocess.check_output([qmake, "-query"], text=True).splitlines() if ":" in l)
    with tempfile.TemporaryDirectory(prefix="rustinho-024-teclas-") as pasta:
        qml_inicio019.compilar(Path(pasta), (AQUI / "inicio.cpp").read_text(encoding="utf-8"), qt)
        os.environ["RUSTINHO_QMLTESTRUNNER"] = str(Path(pasta) / "build/inicio")
        return max(bancada.rodar(raiz, cena, casos=casos, escala=e) for e in ("1", "1.5"))


if __name__ == "__main__":
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else AQUI.parents[1]
    raise SystemExit(rodar_com_teclas(raiz, CENA, ["EscolhaTeclado024::" + c for c in sys.argv[2:]]))
