#!/usr/bin/env python3
"""024 T070. Tecla presa e leitor de tela de verdade, na linha de lista.

- quem segura o Enter ou o Espaço abre a linha uma vez só; na lixeira, apaga uma vez só, e a linha que subiu não abre;
- a seta presa continua andando;
- o leitor de tela recebe o nome inteiro da linha, "aberta" quando ela está, e a ação dele faz o mesmo que o clique; no
  menu da linha, cada ação tem nome.

O teste do Qt em QML não repete tecla nem lê a acessibilidade do sistema: as teclas saem do mesmo executável do
qml_024_teclas (app/testes/inicio.cpp), compilado na hora com o Qt do qmltestrunner indicado.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_listas_teclas.py [raiz] [caso...]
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
import QtQuick.Layouts
import QtTest
import rustinho

Item {
    id: cena
    width: 600; height: 400
    property var abertas: []
    property var apagadas: []
    function apagar(id) { apagadas.push(id); lista.refazerNoLugar(() => { lista.model = lista.model.filter(p => p.id !== id) }) }
    Rectangle {
        anchors.fill: parent
        color: Tema.fundo
        palette.window: color
        ListaBase {
            id: lista
            anchors.fill: parent
            delegate: LinhaBase {
                id: linha
                required property int index
                required property var modelData
                ordemDaLinha: index
                nomeDaLinha: modelData.nome + ", R$ 10,00"
                linhaAberta: modelData.id === "p2"
                acoesDoMenu: [{nome: "Pagar", fazer: () => {}}, {nome: "Apagar", perigo: true, fazer: () => cena.apagar(modelData.id)}]
                onAbriuLinha: cena.abertas.push(modelData.id)
                Text { text: linha.modelData.nome; color: linha.corDoNome; Layout.fillWidth: true }
                botoesDaLinha: Botao { objectName: "lixeira"; pequeno: true; tipo: "discreto"; icone: "lixeira"; Accessible.name: "Apagar"; onClicked: cena.apagar(linha.modelData.id) }
            }
        }
    }

  TestCase {
    name: "ListasTeclas024"
    when: windowShown
    function init() {
        lista.model = Array.from({length: 30}, (_, i) => ({id: "p" + i, nome: "Peça " + i}))
        lista.currentIndex = 3
        abertas = []; apagadas = []
        wait(450)
    }
    function apertar(tecla, desce, repetida) { verify(N.tecla(cena.Window.activeFocusItem, tecla, desce, repetida)) }
    // Aperta, repete dez vezes (como o teclado faz quando a tecla fica presa) e solta, sempre onde o cursor estiver.
    function segurar(tecla) {
        apertar(tecla, true, false)
        for (let i = 0; i < 10; ++i) { apertar(tecla, false, true); apertar(tecla, true, true); if (i === 5) wait(450) }
        apertar(tecla, false, false)
    }
    function teclas() { return [["Enter", Qt.Key_Return], ["Enter do lado", Qt.Key_Enter], ["Espaço", Qt.Key_Space]].map(t => ({tag: t[0], tecla: t[1]})) }
    function test_presa_na_linha_data() { return teclas() }
    function test_presa_na_linha(d) {
        lista.forceActiveFocus()
        segurar(d.tecla)
        compare(abertas, ["p3"], "TECLA_PRESA na linha")
        compare(apagadas.length, 0)
    }
    function test_presa_na_lixeira_data() { return teclas() }
    function test_presa_na_lixeira(d) {
        findChild(lista.itemAtIndex(3), "lixeira").forceActiveFocus(Qt.TabFocusReason)
        segurar(d.tecla)
        compare(apagadas, ["p3"], "TECLA_PRESA na lixeira")
        compare(abertas.length, 0, "ABRIU_A_QUE_SUBIU")
        verify(lista.itemAtIndex(3).cursorNaLinha, "o cursor se perdeu")
    }
    function test_seta_presa() {
        lista.forceActiveFocus()
        apertar(Qt.Key_Down, true, false)
        for (let i = 0; i < 4; ++i) { apertar(Qt.Key_Down, false, true); apertar(Qt.Key_Down, true, true) }
        apertar(Qt.Key_Down, false, false)
        compare(lista.currentIndex, 8, "SETA_PRESA")
        compare(abertas.length, 0)
    }
    function test_leitor() {
        // 0 = a ação de apertar; -1 = só ler. Papéis do Qt: 0x22 item de lista, 0x2B botão, 0x0C ação de menu.
        const quem = i => findChild(lista.itemAtIndex(i), "alvoDaLinha"), l = quem(1), x = N.ax(l, -1)
        compare(x.nome, "Peça 1, R$ 10,00", "LEITOR nome")
        compare(x.tipo, 0x22, "LEITOR papel")
        verify(x.press && !x.inativa, "LEITOR ação")
        compare(N.ax(quem(2), -1).nome, "Peça 2, R$ 10,00, aberta", "LEITOR aberta")
        N.ax(l, 0)
        compare(abertas, ["p1"], "LEITOR abre a linha")
        compare(lista.currentIndex, 1, "LEITOR: a trave não veio")
        lista.abrirMenuDaLinha(lista.itemAtIndex(1), 20, 20)
        tryVerify(() => lista._menu.opened)
        const m = N.ax(lista._menu.itemAt(0), -1)
        compare(m.nome, "Pagar", "LEITOR menu"); compare(m.tipo, 0x0C, "LEITOR papel do menu")
        lista._menu.close()
    }
  }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else AQUI.parents[1]
    qmake = os.environ.get("QMAKE") or str(Path(os.environ.get("RUSTINHO_QMLTESTRUNNER", "/usr/lib/qt6/bin/qmltestrunner")).with_name("qmake"))
    qt = dict(l.split(":", 1) for l in subprocess.check_output([qmake, "-query"], text=True).splitlines() if ":" in l)
    with tempfile.TemporaryDirectory(prefix="rustinho-024-listas-teclas-") as pasta:
        qml_inicio019.compilar(Path(pasta), (raiz / "app/testes/inicio.cpp").read_text(encoding="utf-8"), qt)
        os.environ["RUSTINHO_QMLTESTRUNNER"] = str(Path(pasta) / "build/inicio")
        raise SystemExit(bancada.rodar(raiz, CENA, casos=["ListasTeclas024::" + c for c in sys.argv[2:]]))
