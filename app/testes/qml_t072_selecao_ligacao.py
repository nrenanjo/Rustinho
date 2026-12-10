#!/usr/bin/env python3
"""016, T072 (revisão Sonnet de 10/12, A1 e A2): a Selecao que abre os cartões não pode trocar a escolha em silêncio
nem quebrar a ligação do `indice:` de quem a usa.

Roda no `qmltestrunner` do Qt 6 (offscreen), com a `Selecao`, a `EscolherOpcao` e o `Painel` de verdade (app/qml):
  1. (A2) `indice: raiz.periodo` ligado; escolher o cartão 3 muda o índice e avisa uma vez (`escolhido`); depois
     "Limpar filtros" (periodo = 0) leva o campo de volta ao 0. Antes, a escolha escrevia `currentIndex` por JS e a
     ligação morria: o campo ficava no 3.
  2. (A2) Escolher o cartão 0 a partir do 2 (andar para trás) também mantém a ligação.
  3. (A1) Com o foco no campo, uma letra muda a escolha e avisa (`escolhido`), e apaga o erro. Antes, a letra mudava o
     índice e ninguém era avisado (a luz da guia ficava acesa e a ficha não marcava "alterada").
  4. (A1) Home e End também avisam.
  5. (A3) Uma Selecao dentro de outra janelinha: o Esc fecha só os cartões; a janelinha de baixo fica aberta e o
     índice não muda.
  6. (A3) A roda do mouse não troca a escolha.

    python3 app/testes/qml_t072_selecao_ligacao.py [raiz do projeto]
"""
import os
import shutil
import subprocess
import sys
import tempfile

RAIZ = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", ".."))

TESTE = """import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import rustinho

Item {
    width: 900
    height: 700

    // A janela do próprio teste (o teclado do qmltestrunner vai para ela).
    Item {
        id: j
        anchors.fill: parent
        property int periodo: 2

        Selecao {
            id: sel
            width: 300
            rotulo: "Período"
            modelo: ["Hoje", "Semana", "Mês", "Ano"]
            indice: j.periodo
        }
        Selecao {
            id: uf
            y: 120
            width: 300
            rotulo: "Estado"
            modelo: ["AC", "BA", "MG", "PR", "RS", "SC", "SP", "TO"]
            indice: 0
        }
        Selecao {
            id: semRotulo
            y: 240
            width: 300
            tituloDaEscolha: "Grupo de Aluguel"
            modelo: ["Sem classificação", "Fixas"]
            indice: 0
        }
        Painel {
            id: fundo
            comSeta: false
            width: 500
            Selecao {
                id: dentro
                rotulo: "Tipo"
                modelo: ["Todas", "NF-e", "NFC-e"]
                indice: 1
                Layout.fillWidth: true
            }
        }
    }

    SignalSpy { id: espiaSel; target: sel; signalName: "escolhido" }
    SignalSpy { id: espiaUf; target: uf; signalName: "escolhido" }

    function cartoesDe(s) {
        for (let i = 0; i < s.data.length; i++)
            if (s.data[i] && s.data[i].objectName === "escolherOpcao")
                return s.data[i]
        return null
    }

    TestCase {
        name: "T072"
        when: windowShown

        function init() {
            espiaSel.clear()
            espiaUf.clear()
        }

        function test_1_escolher_nao_quebra_a_ligacao() {
            j.periodo = 2
            compare(sel.indice, 2)
            const c = cartoesDe(sel)
            verify(c !== null, "a Selecao tem a janelinha de cartões")
            sel.abrirEscolha()
            tryCompare(c, "opened", true)
            c.escolhida(3)
            c.close()
            compare(sel.indice, 3, "o cartão escolhido vira a escolha")
            compare(espiaSel.count, 1, "escolher avisa uma vez")
            j.periodo = 0
            compare(sel.indice, 0, "Limpar filtros: a ligação do indice continua viva")
        }

        function test_2_para_tras_tambem() {
            j.periodo = 2
            const c = cartoesDe(sel)
            sel.abrirEscolha()
            tryCompare(c, "opened", true)
            c.escolhida(0)
            c.close()
            compare(sel.indice, 0)
            compare(espiaSel.count, 1)
            j.periodo = 3
            compare(sel.indice, 3, "a ligação continua depois de andar para trás")
        }

        function test_3_letra_avisa() {
            uf.indice = 0
            uf.erro = "Escolha o estado"
            uf.combo.forceActiveFocus()
            keyClick(Qt.Key_S)
            verify(uf.indice !== 0, "a letra mudou a escolha")
            compare(uf.combo.currentText.charAt(0), "S")
            compare(espiaUf.count, 1, "a letra avisa quem usa (escolhido)")
            compare(uf.erro, "", "o erro some ao escolher")
        }

        function test_4_home_end_avisam() {
            uf.indice = 3
            uf.combo.forceActiveFocus()
            keyClick(Qt.Key_End)
            compare(uf.indice, 7)
            keyClick(Qt.Key_Home)
            compare(uf.indice, 0)
            compare(espiaUf.count, 2, "Home e End avisam")
        }

        function test_5_esc_fecha_so_os_cartoes() {
            fundo.open()
            tryCompare(fundo, "opened", true)
            const c = cartoesDe(dentro)
            dentro.abrirEscolha()
            tryCompare(c, "opened", true)
            wait(50)
            keyClick(Qt.Key_Escape)
            tryCompare(c, "opened", false)
            wait(50)
            verify(fundo.opened, "a janelinha de baixo continua aberta")
            compare(dentro.indice, 1, "o Esc não muda a escolha")
            fundo.close()
            tryCompare(fundo, "opened", false)
        }

        function test_6_roda_nao_troca() {
            uf.indice = 2
            mouseWheel(uf.combo, 20, 20, 0, -120)
            mouseWheel(uf.combo, 20, 20, 0, 120)
            compare(uf.indice, 2)
            compare(espiaUf.count, 0)
        }

        // A4: numa linha de tabela (sem rótulo à vista), a janelinha diz de que é a escolha; sem nada, "Escolha".
        function test_7_titulo_da_janelinha() {
            compare(cartoesDe(semRotulo).titulo, "Grupo de Aluguel")
            compare(cartoesDe(sel).titulo, "Período")
            semRotulo.tituloDaEscolha = ""
            compare(cartoesDe(semRotulo).titulo, "Escolha")
        }
    }
}
"""


def runner():
    candidatos = [os.environ.get("RUSTINHO_QMLTESTRUNNER", "")]
    if os.environ.get("QT_ROOT_DIR"):
        candidatos.append(os.path.join(os.environ["QT_ROOT_DIR"], "bin", "qmltestrunner"))
    candidatos += ["/usr/lib/qt6/bin/qmltestrunner", "/usr/lib64/qt6/bin/qmltestrunner",
                   shutil.which("qmltestrunner6") or "", shutil.which("qmltestrunner") or ""]
    for c in candidatos:
        if c and os.access(c, os.X_OK):
            return c
    sys.exit("falta o qmltestrunner do Qt 6")


def main():
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-t072-")
    try:
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        tipos = []
        for f in sorted(os.listdir(os.path.join(RAIZ, "app", "qml"))):
            if f.endswith(".qml") and f != "Main.qml":
                shutil.copy(os.path.join(RAIZ, "app", "qml", f), os.path.join(mod, f))
                tipos.append(f[:-4])
        shutil.copy(os.path.join(RAIZ, "app", "base", "Tema.qml"), os.path.join(mod, "Tema.qml"))
        with open(os.path.join(mod, "Api.qml"), "w", encoding="utf-8") as f:
            f.write("pragma Singleton\nimport QtQuick\nQtObject {\n"
                    "    signal sessaoEncerrada(string motivo)\n    signal esperaComecou(string texto)\n"
                    "    signal esperaTerminou()\n    signal gravou()\n}\n")
        with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
            f.write("module rustinho\nsingleton Tema 1.0 Tema.qml\nsingleton Api 1.0 Api.qml\n")
            for t in tipos:
                f.write(f"{t} 1.0 {t}.qml\n")
        arquivo = os.path.join(pasta, "tst_t072.qml")
        with open(arquivo, "w", encoding="utf-8") as f:
            f.write(TESTE)
        r = subprocess.run([runner(), "-import", pasta, "-input", arquivo],
                           env=dict(os.environ, QT_QPA_PLATFORM="offscreen"),
                           capture_output=True, text=True, errors="replace", timeout=180)
        print(r.stdout + r.stderr)
        passou = r.returncode == 0 and "Totals:" in r.stdout and " 0 failed" in r.stdout and " 0 skipped" in r.stdout
        print("RESULTADO:", "T072 A1, A2 e A4 provados (7 casos)" if passou else "REPROVOU")
        return 0 if passou else 1
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
