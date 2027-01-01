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
  7. (A4) A janelinha diz de que é a escolha (tituloDaEscolha, depois o rótulo, por fim "Escolha").
  8. (revisão 33, M3) Escolher pelo cartão apaga o erro, e fechar os cartões devolve o foco ao campo.
  9. (revisão 33, M3 e B4, no texto dos .qml de verdade) Toda Selecao do app tem rótulo ou tituloDaEscolha: nenhuma
     janelinha abre com o "Escolha" genérico (antes, a do vale-troca da TelaVender abria assim).
  R35 a8. Sem opções, a janelinha não abre vazia; a escolha fora da lista para na ponta, sem travar.

    python3 app/testes/qml_t072_selecao_ligacao.py [raiz do projeto]
"""
import os
import re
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
        Component.onCompleted: ServicosDaTela.registrar(j)
        Component.onDestruction: ServicosDaTela.desregistrar(j)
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
        Selecao {
            id: vazia
            y: 360
            width: 300
            rotulo: "Sem opções"
            modelo: []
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

        // Revisão 33, M3: escolher pelo CARTÃO (não pela letra) também apaga o erro, e fechar os cartões devolve o
        // foco ao campo (e não ao campo que tinha o foco antes).
        function test_8_cartao_apaga_o_erro_e_devolve_o_foco() {
            uf.indice = 0
            uf.erro = "Escolha o estado"
            sel.combo.forceActiveFocus()
            verify(sel.combo.activeFocus)
            const c = cartoesDe(uf)
            uf.abrirEscolha()
            tryCompare(c, "opened", true)
            c.escolhida(6)
            c.close()
            tryCompare(c, "opened", false)
            compare(uf.indice, 6, "o cartão escolhido vira a escolha")
            compare(uf.erro, "", "escolher pelo cartão apaga o erro")
            tryCompare(uf.combo, "activeFocus", true, 2000, "fechar os cartões devolve o foco ao campo")
        }

        // Revisão 35, achado 8: sem opções, a janelinha não abre vazia; e uma escolha fora da lista não trava a tela
        // (os passos são contados).
        function test_r35_a8_lista_vazia_nao_abre() {
            const c = cartoesDe(vazia)
            verify(c !== null, "a Selecao vazia tem a janelinha de cartões")
            vazia.abrirEscolha()
            wait(150)
            verify(!c.opened, "a janelinha abriu sem nenhuma opção")
            const antes = vazia.indice
            c.escolhida(5)
            compare(vazia.indice, antes, "a escolha fora da lista mudou a Selecao vazia")
            uf.indice = 1
            cartoesDe(uf).escolhida(99)
            compare(uf.indice, 7, "a escolha além do fim para no último")
            cartoesDe(uf).escolhida(-4)
            compare(uf.indice, 0, "a escolha antes do começo para no primeiro")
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


def selecoes_sem_titulo():
    """Caso 9: as Selecao dos .qml do app sem `rotulo:` nem `tituloDaEscolha:` (arquivo e linha)."""
    faltam = []
    pasta = os.path.join(RAIZ, "app", "qml")
    for nome in sorted(os.listdir(pasta)):
        if not nome.endswith(".qml") or nome == "Selecao.qml":
            continue
        with open(os.path.join(pasta, nome), encoding="utf-8") as f:
            texto = f.read()
        for m in re.finditer(r"(?<![\w.])Selecao\s*\{", texto):
            j = m.end() - 1
            nivel = 0
            for k in range(j, len(texto)):
                if texto[k] == "{":
                    nivel += 1
                elif texto[k] == "}":
                    nivel -= 1
                    if nivel == 0:
                        break
            corpo = texto[j:k]
            if not re.search(r"\brotulo\s*:", corpo) and not re.search(r"\btituloDaEscolha\s*:", corpo):
                faltam.append(f"{nome}:{texto[:m.start()].count(chr(10)) + 1}")
    return faltam


def main():
    faltam = selecoes_sem_titulo()
    print(("✔" if not faltam else "✘") + " 9 toda Selecao tem rótulo ou título da janelinha"
          + ("" if not faltam else f" (faltam: {', '.join(faltam)})"))
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-t072-")
    try:
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        from pathlib import Path
        tipos = []
        for f in sorted(os.listdir(os.path.join(RAIZ, "app", "qml"))):
            if f.endswith(".qml") and f != "Main.qml":
                shutil.copy(os.path.join(RAIZ, "app", "qml", f), os.path.join(mod, f))
                tipos.append(f[:-4])
        shutil.copy(os.path.join(RAIZ, "app", "base", "Tema.qml"), os.path.join(mod, "Tema.qml"))
        shutil.copy(os.path.join(RAIZ, "app", "base", "ServicosDaTela.qml"), os.path.join(mod, "ServicosDaTela.qml"))
        shutil.copy(os.path.join(RAIZ, "app", "base", "Paleta019.qml"), os.path.join(mod, "Paleta019.qml"))
        # O runner não embute o qrc da aplicação. Resolva os recursos nas cópias.
        for nome in ("Tema.qml", "Aviso.qml", "Sombra.qml"):
            arq = Path(mod) / nome
            url = (Path(RAIZ) / "app").as_uri() + "/"
            arq.write_text(arq.read_text(encoding="utf-8").replace("qrc:/qt/qml/rustinho/", url), encoding="utf-8")
        with open(os.path.join(mod, "Api.qml"), "w", encoding="utf-8") as f:
            f.write("pragma Singleton\nimport QtQuick\nQtObject {\n"
                    "    signal sessaoEncerrada(string motivo)\n    signal esperaComecou(string texto)\n"
                    "    signal esperaTerminou()\n    signal gravou()\n}\n")
        with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
            f.write("module rustinho\nsingleton ServicosDaTela 1.0 ServicosDaTela.qml\nsingleton Tema 1.0 Tema.qml\nPaleta019 1.0 Paleta019.qml\nsingleton Api 1.0 Api.qml\n")
            for t in tipos:
                f.write(f"{t} 1.0 {t}.qml\n")
        arquivo = os.path.join(pasta, "tst_t072.qml")
        with open(arquivo, "w", encoding="utf-8") as f:
            f.write(TESTE)
        r = subprocess.run([runner(), "-import", pasta, "-input", arquivo],
                           env=dict(os.environ, QT_QPA_PLATFORM="offscreen"),
                           capture_output=True, text=True, errors="replace", timeout=180)
        print(r.stdout + r.stderr)
        passou = (r.returncode == 0 and "Totals:" in r.stdout and " 0 failed" in r.stdout
                  and " 0 skipped" in r.stdout and not faltam
                  and not any(erro in r.stdout + r.stderr for erro in ("TypeError:", "ReferenceError:", "Cannot open:")))
        print("RESULTADO:", "T072 A1, A2, A4, M3 e B4 provados (9 casos)" if passou else "REPROVOU")
        return 0 if passou else 1
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
