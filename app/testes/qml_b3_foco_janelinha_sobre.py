#!/usr/bin/env python3
"""016, B3 (risco da revisão Sonnet do foco do Campo, 10/12): um campo de DENTRO de uma janelinha não tira o foco de
outra janelinha aberta depois, por cima dela. Antes, a guarda do `Campo.qml` só valia para os campos da tela: o campo
da janelinha de baixo (a ficha) que pedisse o foco com a pergunta aberta por cima ("Descartar alterações?", a senha do
gerente) puxava o foco para baixo, e o Esc e o Enter deixavam de ser da janelinha de cima.

Roda no `qmltestrunner` do Qt 6 (offscreen), com os `Painel` e o `Campo` de verdade (app/qml) e uma janela com o
mesmo registro de janelinhas do `Main.qml` (`registrarJanelinha`, na ordem em que abriram):
  1. Com só a janelinha A aberta, o campo de A foca na hora (nada adiado).
  2. Com B aberta por cima de A, o campo de A não tira o foco do campo de B: fica adiado (focosAdiados conta 1, e o
     nome do campo adiado é o de A).
  3. Quando B fecha, o campo de A recebe o foco que esperava.
  4. Com B aberta ANTES de A (A por cima), o campo de A foca na hora: só a de cima manda.
  5. O campo da tela, com uma janelinha aberta, continua adiado (a guarda de antes não muda).
  6. O foco adiado não fica velho: o campo que sai de vista desiste do pedido e não rouba o foco depois.
  7. Campo de uma janelinha que não está no registro (dona fora do registro) foca na hora, como antes.
(Revisão 33, B6: são 7 casos; o 6 e o 7 vieram da revisão do Sonnet de 10/12.)

    python3 app/testes/qml_b3_foco_janelinha_sobre.py [raiz do projeto]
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
        // O mesmo registro do Main.qml (registrarJanelinha e janelinhaViva).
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

        Campo { id: campoTela; objectName: "campoTela"; width: 300 }

        Painel {
            id: a
            comSeta: false
            width: 500
            Campo { id: campoA; objectName: "campoA"; Layout.fillWidth: true }
            Campo { id: campoA2; objectName: "campoA2"; Layout.fillWidth: true }
        }
        // Uma janelinha que não é Painel e não se registra (a dona do campo não é achada no registro).
        Popup {
            id: solto
            width: 300
            height: 120
            Campo { id: campoSolto; objectName: "campoSolto"; width: 260 }
        }
        Painel {
            id: b
            comSeta: false
            width: 400
            Campo { id: campoB; objectName: "campoB"; Layout.fillWidth: true }
        }
    }

    TestCase {
        name: "B3FocoJanelinhaSobre"
        when: windowShown

        function abrir(p) {
            p.open()
            tryVerify(() => p.opened, 3000, "a janelinha não abriu")
        }
        function fechar(p) {
            p.close()
            tryVerify(() => !p.opened && !p.visible, 3000, "a janelinha não fechou")
        }
        function init() {
            if (solto.opened) fechar(solto)
            if (b.opened) fechar(b)
            if (a.opened) fechar(a)
            j.focosAdiados = 0
            j.ultimoFocoAdiado = ""
            j.requestActivate()
        }

        function test_1_sozinha_foca_na_hora() {
            abrir(a)
            campoA.focarSempre()
            tryVerify(() => campoA.entrada.activeFocus, 2000, "o campo de A devia focar na hora")
            compare(j.focosAdiados, 0, "nada a adiar com só a janelinha A")
        }

        function test_2_e_3_por_baixo_espera_a_de_cima() {
            abrir(a)
            abrir(b)
            campoB.focarSempre()
            tryVerify(() => campoB.entrada.activeFocus, 2000, "o campo de B devia ter o foco")
            campoA.focarSempre()
            wait(100)
            verify(campoB.entrada.activeFocus, "B3: o campo de A (por baixo) tirou o foco da janelinha B, que está por cima")
            verify(!campoA.entrada.activeFocus, "B3: o campo de A ficou com o foco com B aberta por cima")
            compare(j.focosAdiados, 1, "o pedido de foco de A devia ficar adiado")
            compare(j.ultimoFocoAdiado, "campoA")
            fechar(b)
            tryVerify(() => campoA.entrada.activeFocus, 2000, "com B fechada, o campo de A devia receber o foco que esperava")
        }

        function test_4_a_de_cima_foca_na_hora() {
            abrir(b)
            abrir(a)
            campoA.focarSempre()
            tryVerify(() => campoA.entrada.activeFocus, 2000, "A está por cima: o campo dela devia focar na hora")
            compare(j.focosAdiados, 0, "a janelinha de cima não espera ninguém")
        }

        function test_5_campo_da_tela_continua_adiado() {
            abrir(a)
            campoA.focarSempre()
            tryVerify(() => campoA.entrada.activeFocus, 2000)
            campoTela.focarSempre()
            wait(100)
            verify(campoA.entrada.activeFocus, "o campo da tela tirou o foco da janelinha")
            compare(j.focosAdiados, 1)
            fechar(a)
            tryVerify(() => campoTela.entrada.activeFocus, 2000, "o campo da tela devia receber o foco depois")
        }

        // Revisão do Sonnet (achado 1): A fecha com o foco ainda adiado (B por cima); o pedido velho não pode
        // voltar quando A reabrir e roubar o foco de outro campo.
        function test_6_foco_adiado_nao_fica_velho() {
            abrir(a)
            abrir(b)
            campoB.focarSempre()
            tryVerify(() => campoB.entrada.activeFocus, 2000)
            campoA.focarSempre()
            wait(50)
            compare(j.focosAdiados, 1, "o pedido de A devia ficar adiado")
            fechar(a)
            compare(campoA._focoAdiado, "", "A fechou: o foco adiado do campo dela devia ser esquecido")
            fechar(b)
            abrir(a)
            campoA2.focarSempre()
            tryVerify(() => campoA2.entrada.activeFocus, 2000)
            wait(200)
            verify(campoA2.entrada.activeFocus, "o pedido velho do campo de A roubou o foco depois de reabrir")
            verify(!campoA.entrada.activeFocus, "o pedido velho do campo de A voltou depois de reabrir")
        }

        // Revisão do Sonnet (achado 2): a dona do campo não está no registro (Popup que não é Painel): foca na
        // hora, como antes, mesmo com outra janelinha registrada aberta.
        function test_7_dona_fora_do_registro_foca_na_hora() {
            abrir(b)
            abrir(solto)
            campoSolto.focarSempre()
            tryVerify(() => campoSolto.entrada.activeFocus, 2000, "o campo do Popup sem registro devia focar na hora")
            compare(j.focosAdiados, 0, "o campo do Popup sem registro não devia esperar")
        }
    }
}
"""


C3 = """import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

Item {
    id: raiz
    width: 800
    height: 600
    QtObject {
        id: j
        property var janelinhasAbertas: []
        property string passos: ""
        property string nome: ""
        property int focos: 0
        property bool descartandoCliqueNaLista: false
        property bool descartandoCliqueNoMovimento: false
        property int toques: 0
        property string aviso: ""
        property var oferta: null
        function registrarJanelinha(p, aberta) {
            passos += aberta ? "A" : "R"
            janelinhasAbertas = aberta ? [p] : []
        }
        function marcarFechando(p, sim) { passos += sim ? "F" : "L" }
        function anotarFocoAdiado(n) { focos++; nome = n }
        function anotarToqueNoBotao() { toques++ }
        function oferecerReferencia(r, p) { oferta = [r, p]; return false }
        function avisar(t, tipo) { aviso = t }
        function lerCodigo(depois) { depois("123") }
    }
    QtObject {
        id: outro
        property int erros: 0
        function registrarJanelinha(p, aberta) { erros++ }
        function marcarFechando(p, sim) { erros++ }
    }
    Campo { id: campo; objectName: "busca"; width: 350; camera: true; sugestoes: ["banana"] }
    Painel { id: painel; comSeta: false; width: 300; height: 160 }
    Component { id: fabrica; Painel { comSeta: false; width: 300; height: 160 } }
    Botao { id: botao; y: 200; text: "Provar"; property int vezes: 0; onClicked: vezes++ }
    Selecao { id: sel; y: 300; width: 250; modelo: ["Um", "Dois"] }
    PerguntaMotivo { id: motivo; property int feitos: 0; onFeito: feitos++ }

    TestCase {
        name: "C3"
        when: windowShown
        function init() {
            verify(!campo.ApplicationWindow.window)
            verify(ServicosDaTela.registrar(j))
            j.passos = ""
            j.focos = 0
        }
        function cleanup() {
            campo._focoAdiado = ""
            painel.close()
            j.janelinhasAbertas = []
            j.descartandoCliqueNaLista = false
            j.descartandoCliqueNoMovimento = false
            Tema.simularCelular = false
            ServicosDaTela.desregistrar(j)
            ServicosDaTela.desregistrar(outro)
            wait(30)
        }
        function abrir(p) {
            p.open()
            tryCompare(p, "opened", true)
        }
        function test_registro() {
            abrir(painel)
            verify(j.janelinhasAbertas[0] === painel, "C3_registro")
            painel.close()
            tryCompare(painel, "visible", false)
            compare(j.passos, "ALFRRL", "C3_ordem")
        }
        function test_foco() {
            abrir(painel)
            j.janelinhasAbertas = [painel]
            campo.focarSempre()
            compare(j.focos, 1, "C3_adiar")
            compare(j.nome, "busca")
            compare(campo._focoAdiado, "sempre")
            verify(!campo.entrada.activeFocus)
            painel.close()
            tryCompare(campo, "_focoAdiado", "", 2000, "C3_alvo")
            tryCompare(campo.entrada, "activeFocus", true)
        }
        function test_geracao() {
            abrir(painel)
            ServicosDaTela.desregistrar(j)
            verify(ServicosDaTela.registrar(outro))
            painel.close()
            tryCompare(painel, "visible", false)
            compare(outro.erros, 0, "C3_geracao")
        }
        function test_destruicao() {
            const p = fabrica.createObject(raiz)
            abrir(p)
            p.destroy()
            tryVerify(() => j.passos.endsWith("RL"), 2000, "C3_destruicao")
            compare(j.janelinhasAbertas.length, 0)
        }
        function test_botao() {
            j.descartandoCliqueNaLista = true
            mouseClick(botao)
            compare(botao.vezes, 0, "C3_botao")
            compare(j.toques, 1)
            j.descartandoCliqueNaLista = false
            mouseClick(botao)
            compare(botao.vezes, 1)
            compare(j.toques, 2)
        }
        function test_motivo() {
            const r = {ok: false, erro: "recusa"}
            motivo.terminar(r)
            verify(j.oferta && j.oferta[0] === r && j.oferta[1] === motivo, "C3_oferta")
            compare(motivo.erro, r.erro)
            compare(motivo.feitos, 0)
        }
        SignalSpy { id: cliques; signalName: "clicked" }
        function test_camera_sem_atendente() {
            ServicosDaTela.desregistrar(j)
            verify(!ServicosDaTela.disponivel)
            campo.texto = "intacto"
            Tema.simularCelular = true
            tryCompare(campo, "comCamera", true)
            const botaoCamera = findChild(campo, "buscaAcao")
            verify(botaoCamera && botaoCamera.visible)
            cliques.target = botaoCamera.children.find(f => f instanceof MouseArea)
            verify(cliques.valid)
            cliques.clear()
            failOnWarning(/TypeError.*lerCodigo/)
            mouseClick(botaoCamera)
            compare(cliques.count, 1)
            compare(campo.texto, "intacto")
        }
        function test_campo() {
            campo.texto = ""
            campo.copiar()
            compare(j.aviso, "Nada para copiar.", "C3_aviso")
            Tema.simularCelular = true
            wait(50)
            mouseClick(findChild(campo, "buscaAcao"))
            compare(campo.texto, "123")
            campo.texto = "ban"
            campo.filtrar()
            wait(100)
            j.descartandoCliqueNoMovimento = true
            mouseClick(campo, 40, campo.height + 28)
            compare(campo.texto, "ban")
            j.descartandoCliqueNoMovimento = false
            mouseClick(campo, 40, campo.height + 28)
            compare(campo.texto, "banana")
        }
        function test_selecao() {
            j.descartandoCliqueNoMovimento = true
            mouseClick(sel.combo)
            compare(j.passos, "")
            j.descartandoCliqueNoMovimento = false
            mouseClick(sel.combo)
            tryCompare(j, "passos", "AL", 2000, "C3_selecao")
            j.janelinhasAbertas[0].close()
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
    """Revisão do Sonnet (nota 3): o teste copia o registro do Main.qml; se o Main mudar, o teste avisa."""
    main_qml = open(os.path.join(RAIZ, "app", "qml", "Main.qml"), encoding="utf-8").read()
    for nome in ("anotarFocoAdiado", "registrarJanelinha", "janelinhaViva"):
        if funcao(main_qml, nome) != funcao(TESTE, nome):
            print(f"✘ {nome} do teste difere do Main.qml: copie de novo a função para o teste")
            return False
    print("✔ anotarFocoAdiado, registrarJanelinha e janelinhaViva iguais às do Main.qml")
    return True


def main():
    if not registro_igual_ao_main():
        print("RESULTADO: REPROVOU")
        return 1
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-b3-")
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
            # O corretor do campo pede uma chave ao nascer, mesmo sem consultar o núcleo.
            f.write("pragma Singleton\nimport QtQuick\nQtObject {\n"
                    '    function novaChave() { return "corretor-c3" }\n'
                    "    signal sessaoEncerrada(string motivo)\n    signal esperaComecou(string texto)\n"
                    "    signal esperaTerminou()\n    signal gravou()\n}\n")
        with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
            f.write("module rustinho\nsingleton ServicosDaTela 1.0 ServicosDaTela.qml\nsingleton Tema 1.0 Tema.qml\nPaleta019 1.0 Paleta019.qml\nsingleton Api 1.0 Api.qml\n")
            for t in tipos:
                f.write(f"{t} 1.0 {t}.qml\n")
        arquivo = os.path.join(pasta, "tst_b3.qml")
        with open(arquivo, "w", encoding="utf-8") as f:
            f.write(C3 if sys.argv[2:] == ["--c3"] else TESTE)
        r = subprocess.run([runner(), "-import", pasta, "-input", arquivo],
                           env=dict(os.environ, QT_QPA_PLATFORM="offscreen"),
                           capture_output=True, text=True, errors="replace", timeout=180)
        print(r.stdout + r.stderr)
        passou = (r.returncode == 0 and "Totals:" in r.stdout and " 0 failed" in r.stdout
                  and not any(erro in r.stdout + r.stderr for erro in ("TypeError:", "ReferenceError:", "Cannot open:")))
        print("RESULTADO:", ("C3 provado" if sys.argv[2:] == ["--c3"] else "B3 provado (7 casos)") if passou else "REPROVOU")
        return 0 if passou else 1
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
