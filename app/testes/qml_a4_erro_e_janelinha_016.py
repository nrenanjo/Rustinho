#!/usr/bin/env python3
"""016, item 4 (T054; revisão 24, nota A4): o erro avisado e a janelinha fechada no MESMO gesto continuam juntos.

O erro pertence à tela e às janelinhas do fim do gesto que o criou (T3-2; `Aviso.marcarDonoDoErro`, chamado depois do
gesto). Antes, a janelinha só saía do registro (`registrarJanelinha`) no `closed`, que vem DEPOIS da transição de saída:
uma janelinha com saída animada (150 ms) sairia do registro depois de o erro ser marcado, e o erro sumiria sozinho.
A guarda: a janelinha sai do registro já no `aboutToHide` (o começo do fechar), no mesmo gesto.

Roda no `qmltestrunner` do Qt 6 (offscreen), com o `Painel`, o `Aviso` e o `Tema` de verdade (app/qml, app/base) e uma
janela com o mesmo registro de janelinhas do `Main.qml`:
  1. Um erro avisado e uma janelinha COM SAÍDA DE 150 ms fechada no mesmo gesto: o erro continua 1 s depois.
  2. Depois, uma janelinha que abre por cima tira o erro ("janelinha").
  3. O erro nascido com a janelinha aberta sai quando ela fecha depois (o T-41 com o Painel de verdade).
  4. O caso 1 com uma janelinha sem saída animada (a de hoje).
  5. Revisão 28 (achado 1): com a guarda, o campo da tela cujo foco esperava a janelinha com saída animada recebe o
     foco depois da saída (no Qt 6.12 ele se perdia). A janela guarda a lista das que estão saindo (`marcarFechando`).
  6. O mesmo com o campo de uma janelinha de baixo.
  7. Reaberta no meio da saída, ela sai da lista das que estão saindo; fechada de vez, a lista fica vazia.

    python3 app/testes/qml_a4_erro_e_janelinha_016.py [raiz do projeto]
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

    ApplicationWindow {
        id: j
        Component.onCompleted: ServicosDaTela.registrar(j)
        Component.onDestruction: ServicosDaTela.desregistrar(j)
        width: 900
        height: 700
        visible: true
        // O mesmo registro do Main.qml (registrarJanelinha, janelinhaViva, marcarFechando e janelinhaFechando).
        property var janelinhasAbertas: []
        property int focosAdiados: 0
        property string ultimoFocoAdiado: ""
        function anotarFocoAdiado(nome) {
            focosAdiados++
            ultimoFocoAdiado = nome
        }
        function registrarJanelinha(p, aberta) {
            const lista = janelinhasAbertas.filter(x => x !== p && janelinhaViva(x))
            if (aberta)
                lista.push(p)
            janelinhasAbertas = lista
        }
        function janelinhaViva(p) {
            try {
                return !!p && typeof p.close === "function" && typeof p.open === "function" && p.opened === true
            } catch (e) {
                return false
            }
        }
        property var janelinhasFechando: []
        function marcarFechando(p, fechando) {
            const lista = janelinhasFechando.filter(x => x !== p && janelinhaFechando(x))
            if (fechando)
                lista.push(p)
            janelinhasFechando = lista
        }
        function janelinhaFechando(p) {
            try {
                return !!p && typeof p.close === "function" && p.visible === true && p.opened !== true
            } catch (e) {
                return false
            }
        }

        Item { id: telaA }
        Campo { id: campoTela; objectName: "campoTela"; width: 300 }

        Item {
            id: palco
            anchors.fill: parent
            Aviso {
                id: aviso
                topo: 0
                telaAtual: telaA
                janelinhas: j.janelinhasAbertas.length
            }
        }

        // Uma janelinha com saída animada (150 ms): o caso da nota A4.
        Painel {
            id: lenta
            comSeta: false
            width: 400
            exit: Transition { NumberAnimation { property: "opacity"; from: 1; to: 0; duration: 150 } }
            Text { text: "Janelinha com saída de 150 ms" }
            Campo { id: campoLenta; objectName: "campoLenta"; Layout.fillWidth: true }
        }
        // Uma janelinha de baixo, com campo (caso 6).
        Painel {
            id: base
            comSeta: false
            width: 500
            Campo { id: campoBase; objectName: "campoBase"; Layout.fillWidth: true }
        }
        // A janelinha de hoje (sem saída animada).
        Painel {
            id: rapida
            comSeta: false
            width: 400
            Text { text: "Janelinha sem saída animada" }
        }
        Painel {
            id: outra
            comSeta: false
            width: 300
            Text { text: "Outra janelinha" }
        }
    }

    TestCase {
        name: "A4ErroEJanelinha016"
        when: windowShown

        // As pausas do programa contam no relógio da janela, que atrasa quando o computador está ocupado: esta espera conta nos
        // dois relógios. O que o programa faz no tempo dele já aconteceu quando ela acaba; o que ele atrasa, não.
        Timer { id: relogio }
        function passar(ms) {
            const de = Date.now()
            relogio.interval = ms
            relogio.restart()
            tryVerify(() => !relogio.running, 60000, "o relógio da janela parou")
            if (Date.now() - de < ms)
                wait(ms - (Date.now() - de))
        }
        function abrir(p) {
            p.open()
            tryVerify(() => p.opened, 3000, "a janelinha não abriu")
        }
        function fechar(p) {
            p.close()
            tryVerify(() => !p.opened && !p.visible, 3000, "a janelinha não fechou")
        }
        function init() {
            for (const p of [outra, rapida, lenta, base])
                if (p.opened || p.visible) fechar(p)
            aviso.fila = []
            aviso.ativo = false
            aviso.fechadoPor = ""
            compare(j.janelinhasAbertas.length, 0, "sobrou janelinha no registro")
            compare(j.janelinhasFechando.length, 0, "sobrou janelinha na lista das que estão saindo")
            j.focosAdiados = 0
            j.requestActivate()
            wait(20)
        }

        function test_1_e_2_erro_e_janelinha_lenta_no_mesmo_gesto() {
            abrir(lenta)
            compare(aviso.janelinhas, 1)
            // O mesmo gesto: o erro e o fechar (como o "Salvar" que avisa e fecha a janelinha).
            aviso.mostrar("Não deu para salvar.", "erro")
            lenta.close()
            tryVerify(() => !lenta.visible, 3000, "a janelinha não fechou")
            wait(1000)
            verify(aviso.ativo, "A4: o erro sumiu com a janelinha que fechou no próprio gesto (fechadoPor="
                   + aviso.fechadoPor + ")")
            // Uma janelinha que abre depois, por cima, tira o erro.
            abrir(outra)
            wait(20)
            verify(!aviso.ativo, "a janelinha aberta depois não tirou o erro")
            compare(aviso.fechadoPor, "janelinha")
        }

        function test_3_erro_nascido_com_a_janelinha_sai_quando_ela_fecha() {
            abrir(lenta)
            aviso.mostrar("Não deu para salvar.", "erro")
            wait(200)
            fechar(lenta)
            passar(300)
            verify(!aviso.ativo, "o erro ficou depois de a janelinha em que nasceu fechar")
            compare(aviso.fechadoPor, "janelinha")
        }

        function test_4_erro_e_janelinha_de_hoje_no_mesmo_gesto() {
            abrir(rapida)
            aviso.mostrar("Não deu para salvar.", "erro")
            rapida.close()
            tryVerify(() => !rapida.visible, 3000, "a janelinha não fechou")
            wait(1000)
            verify(aviso.ativo, "o erro sumiu com a janelinha (sem saída animada) que fechou no próprio gesto")
        }

        function test_5_foco_adiado_da_tela_com_saida_animada() {
            abrir(lenta)
            campoLenta.focarSempre()
            tryVerify(() => campoLenta.entrada.activeFocus, 2000, "o campo da janelinha não pegou o foco")
            campoTela.focarSempre()
            wait(100)
            compare(j.focosAdiados, 1, "o foco do campo da tela não foi adiado")
            lenta.close()
            tryVerify(() => !lenta.visible, 3000, "a janelinha não fechou")
            wait(300)
            verify(campoTela.entrada.activeFocus,
                   "revisão 28: o campo da tela não recebeu o foco adiado depois da saída animada")
        }

        function test_6_foco_adiado_da_janelinha_de_baixo_com_saida_animada() {
            abrir(base)
            abrir(lenta)
            campoLenta.focarSempre()
            tryVerify(() => campoLenta.entrada.activeFocus, 2000, "o campo da janelinha não pegou o foco")
            campoBase.focarSempre()
            wait(100)
            compare(j.focosAdiados, 1, "o foco do campo da janelinha de baixo não foi adiado")
            lenta.close()
            tryVerify(() => !lenta.visible, 3000, "a janelinha não fechou")
            wait(300)
            verify(campoBase.entrada.activeFocus,
                   "revisão 28: o campo da janelinha de baixo não recebeu o foco adiado depois da saída animada")
        }

        function test_7_reaberta_no_meio_da_saida() {
            abrir(lenta)
            lenta.close()
            wait(30)
            compare(j.janelinhasFechando.length, 1, "a janelinha na saída não entrou na lista das que estão saindo")
            lenta.open()
            tryVerify(() => lenta.opened, 3000, "não reabriu")
            compare(j.janelinhasFechando.length, 0, "reaberta, ela continuou na lista das que estão saindo")
            compare(j.janelinhasAbertas.length, 1, "reaberta, ela não voltou ao registro")
            fechar(lenta)
            compare(j.janelinhasFechando.length, 0, "fechada de vez, ela ficou na lista das que estão saindo")
            compare(j.janelinhasAbertas.length, 0)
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


def funcao(texto, nome):
    """O corpo da função `nome` (de `function nome(` até a chave que a fecha), sem comentários nem espaços."""
    i = texto.index(f"function {nome}(")
    abre = texto.index("{", i)
    nivel = 0
    for k in range(abre, len(texto)):
        nivel += {"{": 1, "}": -1}.get(texto[k], 0)
        if nivel == 0:
            break
    corpo = re.sub(r"//[^\n]*", "", texto[i:k + 1])
    return re.sub(r"\s+", "", corpo)


def registro_igual_ao_main():
    """O teste copia o registro do Main.qml; se o Main mudar, o teste avisa."""
    main_qml = open(os.path.join(RAIZ, "app", "qml", "Main.qml"), encoding="utf-8").read()
    for nome in ("anotarFocoAdiado", "registrarJanelinha", "janelinhaViva", "marcarFechando", "janelinhaFechando"):
        if f"function {nome}(" not in main_qml:
            print(f"✘ o Main.qml não tem a função {nome}")
            return False
        if funcao(main_qml, nome) != funcao(TESTE, nome):
            print(f"✘ {nome} do teste difere do Main.qml: copie de novo a função para o teste")
            return False
    print("✔ anotarFocoAdiado, registrarJanelinha, janelinhaViva, marcarFechando e janelinhaFechando iguais às do Main.qml")
    return True


def main():
    if not registro_igual_ao_main():
        print("RESULTADO: REPROVOU")
        return 1
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-a4-")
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
        with open(os.path.join(pasta, "tst_a4_erro_e_janelinha_016.qml"), "w", encoding="utf-8") as f:
            f.write(TESTE)
        r = subprocess.run([runner(), "-import", pasta, "-input",
                            os.path.join(pasta, "tst_a4_erro_e_janelinha_016.qml")],
                           env=dict(os.environ, QT_QPA_PLATFORM="offscreen"), capture_output=True, text=True,
                           errors="replace", timeout=300)
        print(r.stdout + r.stderr)
        ok = (r.returncode == 0 and "Totals:" in r.stdout and " 0 failed" in r.stdout
              and not any(erro in r.stdout + r.stderr for erro in ("TypeError:", "ReferenceError:", "Cannot open:")))
        print("RESULTADO: " + ("PASSOU" if ok else "REPROVOU"))
        return 0 if ok else 1
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
