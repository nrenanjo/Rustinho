#!/usr/bin/env python3
"""024 T003: no Início, cada aviso da Oficina leva à lista dele: os carros prontos às prontas, os atrasados às abertas.

Abre a TelaInicio de verdade, com o núcleo e a janela de teste, e clica no botão de cada aviso. A janela de teste não tem o
abismo: os avisos ficam no próprio Início.

Uso: RUSTINHO_QMLTESTRUNNER=<qt>/bin/qmltestrunner python3 -I app/testes/qml_024_inicio_oficina.py [raiz] [opções]
"""
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

API = r'''pragma Singleton
import QtQuick
QtObject {
    function aviso(id, frase, vista) {
        return { id: id, assunto: id, classe: "dia", frase: frase, marca: "", guardado: false, funcao: "oficina", categoria: "informativa",
                 botoes: [{ nome: "Ver ordens de serviço", acao: "abrir", funcao: "oficina", secao: "", vista: vista, alvo: "" }] }
    }
    function chamar(comando, d) {
        if (comando === "menu")
            return { ok: true, dados: { todos: [{ id: "oficina", titulo: "Oficina", descricao: "", icone: "prancheta", disponivel: true,
                                                  podeFixar: true, fixo: false }] } }
        if (comando === "avisos_do_dia")
            return { ok: true, dados: { avisos: [aviso("oficina_prontas", "2 carros prontos para entregar.", "prontas"),
                                                 aviso("oficina_atrasadas", "1 OS passou da previsão.", "abertas")], dispensados: [] } }
        if (comando === "trabalho_listar")
            return { ok: true, dados: { meus: [], deOutroCaixa: [], deUsuariosDesativados: [], deixadosNaQueda: [],
                                        outrosAtivos: { usuariosComTrabalho: 0, totalTrabalhos: 0 } } }
        return { ok: true, dados: {} }
    }
}
'''
CENA = r'''import QtQuick
import QtTest
import QtQuick.Controls.Basic
import rustinho

Item {
    ApplicationWindow {
        id: janela
        visible: true
        width: 1366
        height: 768
        color: Tema.fundo
        palette.window: color
        property var estado: ({ usuario: { id: "u", nome: "Ana", papel: "gerente" }, loja: { nome: "Loja" }, caixa: "Caixa 1" })
        property var janelinhasAbertas: []
        property var abertas: []
        property bool quedaConferida: false
        property var rascunhosDaQueda: []
        function abrir(tela, dados) { abertas.push(tela + ":" + (dados.quais || "")) }
        function abrirFuncao(f) { abertas.push("função " + f.id) }
        function avisar(m) {}
        function avisarVersoesConcorrentes(m) {}
        StackView { id: pilha; anchors.fill: parent }
        Component { id: inicio; TelaInicio {} }
    }
    TestCase {
        name: "InicioOficina"
        when: windowShown
        function initTestCase() { verify(ServicosDaTela.registrar(janela)) }
        function cleanupTestCase() { ServicosDaTela.desregistrar(janela) }
        function test_cada_aviso_leva_a_lista_dele() {
            const tela = pilha.push(inicio, {}, StackView.Immediate)
            const todos = (i, passa) => (passa(i) ? [i] : []).concat(...Array.from(i.children).map(f => todos(f, passa)))
            const pilulas = () => todos(tela, i => i.objectName === "pilulaDoAviso")
            tryVerify(() => pilulas().length === 2, 2000, "os avisos não apareceram")
            compare(pilulas().map(p => p.texto), ["2 carros prontos para entregar.", "1 OS passou da previsão."])
            wait(300)
            for (const p of pilulas())
                mouseClick(todos(p, i => i.text === "Ver ordens de serviço" && i.clicked !== undefined)[0])
            compare(janela.abertas, ["TelaOrdens:prontas", "TelaOrdens:abertas"])
            pilha.clear(StackView.Immediate)
        }
    }
}
'''


def suite(raiz):
    fontes = {p.name: p.read_text(encoding="utf-8") for p in (raiz / "app/qml").glob("*.qml")}
    for nome in ("Tema", "Paleta019", "ServicosDaTela"):
        fontes[nome + ".qml"] = (raiz / "app/base" / (nome + ".qml")).read_text(encoding="utf-8")
    fontes["Api.qml"] = API
    fontes["Sistema.qml"] = "pragma Singleton\nimport QtQuick\nQtObject { }\n"
    modulo = ["module rustinho"]
    for arq in sorted(fontes):
        unico = "singleton " if arq[:-4] in ("Tema", "ServicosDaTela", "Api", "Sistema") else ""
        modulo.append(f"{unico}{arq[:-4]} 1.0 {arq}")
    fontes["qmldir"] = "\n".join(modulo) + "\n"
    return {"tst_prova.qml": CENA, **{"rustinho/" + k: v for k, v in fontes.items()}}


if __name__ == "__main__":
    args = sys.argv[1:]
    raiz = Path(args.pop(0)) if args and not args[0].startswith("-") else Path(__file__).resolve().parents[2]
    with TemporaryDirectory(prefix="024-inicio-") as tmp:
        pasta = Path(tmp)
        (pasta / "rustinho").mkdir()
        for nome, dados in suite(raiz).items():
            (pasta / nome).write_text(dados, encoding="utf-8")
        cmd = [os.environ["RUSTINHO_QMLTESTRUNNER"], "-import", tmp, "-input", str(pasta / "tst_prova.qml"), *args]
        saida = subprocess.call(cmd, env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software"))
    sys.exit(saida)
