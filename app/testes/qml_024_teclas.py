#!/usr/bin/env python3
"""024 T064, T066 e T069. Tecla presa e leitor de tela de verdade: o botão, as pílulas, o olho e a seta.

- quem segura o Enter ou o Espaço aciona uma vez só (não grava duas vezes, não volta duas telas, o valor não fica
  piscando à vista de quem está no balcão); nas pílulas, a seta presa continua andando, e na já escolhida nada acontece;
- o leitor de tela recebe o nome, o papel e a ação de cada um, e a ação dele faz o mesmo que o clique.

O teste do Qt em QML não repete tecla nem lê a acessibilidade do sistema: as teclas saem de um executável pequeno
(app/testes/inicio.cpp, o mesmo do qml_inicio019), compilado na hora com o Qt do qmltestrunner indicado.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_teclas.py [raiz] [caso...]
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
import QtTest
import rustinho

Item {
    width: 600; height: 400
    Rectangle {
        anchors.fill: parent
        color: Tema.fundo
        palette.window: color
        // A volta do Enter que o botão ou a seta deixassem passar chegaria aqui.
        Keys.onReleased: e => { if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) ++voltasDoEnter }
        Botao { id: botao; x: 20; y: 20; text: "Salvar"; onClicked: ++vezes }
        Botao { id: parado; x: 200; y: 20; text: "Receber"; enabled: false; motivoDesabilitado: "Escolha um cliente primeiro." }
        Pilulas {
            id: pilulas
            x: 20; y: 90; width: 500
            modelo: ["um", "dois", "três", "quatro"].map(n => ({id: n, nome: n}))
            atual: "um"
            // Como nas telas em que a escolha ainda depende de uma resposta: aqui ela só conta.
            property bool soConta: false
            onEscolhido: id => { ++vezes; if (!soConta) atual = id }
        }
        Olho { id: olho; x: 20; y: 160 }
        Seta { id: seta; x: 200; y: 160; onClicked: ++vezes }
    }
    property int vezes: 0
    property int voltasDoEnter: 0
    // O olho trocou: conta as vezes, porque um número par de trocas acabaria igual.
    Connections { target: Tema; function onOcultoChanged() { ++vezes } }

  TestCase {
    name: "Teclas024"
    when: windowShown
    function todos(item, achar, lista) {
        lista = lista || []
        if (achar(item)) lista.push(item)
        for (const f of item.children) todos(f, achar, lista)
        return lista
    }
    function pilula(id) { return todos(pilulas, i => i.modelData !== undefined && i.modelData.id === id)[0] }
    function init() { pilulas.soConta = false; pilulas.atual = "um"; Tema.oculto = true; vezes = 0; voltasDoEnter = 0 }
    // Aperta, repete dez vezes (como o teclado faz quando a tecla fica presa) e solta.
    function segurar(item, tecla) {
        item.forceActiveFocus(Qt.TabFocusReason)
        verify(item.activeFocus)
        verify(N.tecla(item, tecla, true, false))
        for (let i = 0; i < 10; ++i) {
            verify(N.tecla(item, tecla, false, true))
            verify(N.tecla(item, tecla, true, true))
        }
        verify(N.tecla(item, tecla, false, false))
    }
    function test_tecla_presa_data() {
        const l = []
        for (const q of ["botao", "seta", "olho", "pilula"])
            for (const [n, t] of [["Enter", Qt.Key_Return], ["Enter do lado", Qt.Key_Enter], ["Espaço", Qt.Key_Space]])
                l.push({tag: q + " " + n, quem: q, tecla: t})
        return l
    }
    function test_tecla_presa(d) {
        pilulas.soConta = true
        segurar({botao: botao, seta: seta, olho: olho, pilula: pilula("dois")}[d.quem], d.tecla)
        compare(vezes, 1, "TECLA_PRESA em " + d.quem)
        if (d.quem === "pilula") {
            segurar(pilula("um"), d.tecla)
            compare(vezes, 1, "JA_ESCOLHIDA")
        }
        // Em alguns ambientes o Qt aperta de novo na volta do Enter: ela morre no botão.
        if (d.quem === "botao" || d.quem === "seta")
            compare(voltasDoEnter, 0, "VOLTA_DO_ENTER em " + d.quem)
    }
    function test_seta_presa_nas_pilulas() {
        const p = pilula("um")
        p.forceActiveFocus(Qt.TabFocusReason)
        verify(N.tecla(p, Qt.Key_Right, true, false))
        verify(pilula("dois").activeFocus)
        verify(N.tecla(pilula("dois"), Qt.Key_Right, true, true))
        verify(pilula("três").activeFocus, "SETA_PRESA")
        compare(pilulas.atual + vezes, "um0", "SETA_ESCOLHE")
    }
    function test_leitor() {
        // 0 = a ação de apertar; -1 = só ler. Papéis do Qt: 0x2B botão, 0x25 aba.
        for (const [i, nome, papel] of [[botao, "Salvar", 0x2B], [seta, "Voltar", 0x2B], [olho, "Mostrar valores", 0x2B], [pilula("dois"), "dois", 0x25]]) {
            const x = N.ax(i, -1)
            compare(x.nome, nome, "LEITOR nome")
            compare(x.tipo, papel, "LEITOR papel de " + nome)
            verify(x.press && x.tab && !x.inativa, "LEITOR ação de " + nome)
        }
        N.ax(botao, 0)
        compare(vezes, 1, "LEITOR aperta o botão")
        N.ax(seta, 0)
        compare(vezes, 2, "LEITOR aperta a seta")
        N.ax(olho, 0)
        compare(Tema.oculto, false, "LEITOR aperta o olho")
        N.ax(pilula("três"), 0)
        compare(pilulas.atual, "três", "LEITOR escolhe a pílula")
        const antes = vezes
        N.ax(pilula("três"), 0)
        compare(vezes, antes, "LEITOR na já escolhida")
        verify(N.ax(parado, -1).inativa, "LEITOR: o desabilitado")
    }
  }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else AQUI.parents[1]
    qmake = os.environ.get("QMAKE") or str(Path(os.environ.get("RUSTINHO_QMLTESTRUNNER", "/usr/lib/qt6/bin/qmltestrunner")).with_name("qmake"))
    qt = dict(l.split(":", 1) for l in subprocess.check_output([qmake, "-query"], text=True).splitlines() if ":" in l)
    with tempfile.TemporaryDirectory(prefix="rustinho-024-teclas-") as pasta:
        qml_inicio019.compilar(Path(pasta), (raiz / "app/testes/inicio.cpp").read_text(encoding="utf-8"), qt)
        os.environ["RUSTINHO_QMLTESTRUNNER"] = str(Path(pasta) / "build/inicio")
        raise SystemExit(bancada.rodar(raiz, CENA, casos=["Teclas024::" + c for c in sys.argv[2:]]))
