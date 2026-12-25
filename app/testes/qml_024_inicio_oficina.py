#!/usr/bin/env python3
"""024 T003: no Início, cada aviso da Oficina leva à lista dele: os carros prontos às prontas, os atrasados às abertas.

Abre a TelaInicio de verdade, com o núcleo e a janela de teste, e segue o caminho do botão do aviso.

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
    function aviso(id, texto, atraso) {
        return { id: id, titulo: "Oficina", texto: texto, atraso: atraso, funcao: "oficina", secao: "", alvo: "", categoria: "informativa",
                 minimizado: false, acao: "Ver ordens de serviço", resolver: "", tituloLongo: "Oficina", descricao: "", resumo: "", detalhes: [] }
    }
    function chamar(comando, d) {
        if (comando === "menu")
            return { ok: true, dados: { todos: [{ id: "oficina", titulo: "Oficina", descricao: "", icone: "prancheta", disponivel: true,
                                                  podeFixar: true, fixo: false }] } }
        if (comando === "avisos_do_dia")
            return { ok: true, dados: [aviso("oficina_prontas", "2 carros prontos para entregar", ""),
                                       aviso("oficina_atrasadas", "", "1 OS passou da previsão")] }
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
            tela.carregar()
            compare(tela.avisos.map(a => a.id), ["oficina_prontas", "oficina_atrasadas"])
            tela.avisos.forEach(a => tela.abrirAviso(a))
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
