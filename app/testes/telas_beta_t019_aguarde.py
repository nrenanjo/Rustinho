#!/usr/bin/env python3
"""0.9.19 Beta, T019 (parecer 73, B-2 e N-4): o "Aguarde" de quem pede a senha do gerente de novo antes do fim da
conferência anterior. Teste de QML (qmltestrunner, sem janela), no molde do `qml_t01_entrega_e_repeticao.py`: usa o
`Api.qml` de verdade (app/base) com um núcleo simulado (`Sistema`).

Por que aqui, e não no roteiro de tela: o "Aguarde" só aparece se o pedido novo chega enquanto a derivação anterior
ainda roda (menos de 1 s por conta). No roteiro de tela (`telas_beta_t019_aperto.py`, A7), com o Rustinho disputado
para alongar a derivação, os toques e a digitação do pedido novo se perdiam no Xvfb (04/12, seis rodadas); o A7 ficou
com o que é estável (o Voltar da espera, nada gravado, depois liga), e o texto do "Aguarde" é conferido aqui, onde o
núcleo simulado diz exatamente quando há conferência em curso.

  G1: conferência anterior em curso (o núcleo recusa o pedido, nada mais rodando): "a senha anterior ainda está sendo
      conferida", campo "ocupado"; a janelinha continua livre (nenhum pedido preso nela) e sem espera.
  G2: operação comum em curso (o núcleo ocupado): o texto de sempre, "terminando a operação anterior".
  G3: o Voltar (a janelinha fecha e desiste): o núcleo recebe o cancelamento daquele pedido, a espera some e a
      janelinha volta livre; o pedido seguinte sai normalmente.
  G4: com um pedido em curso na mesma janelinha, um segundo Enter não manda nada ao núcleo.

    python3 app/testes/telas_beta_t019_aguarde.py <raiz do projeto>
"""

import os
import shutil
import subprocess
import sys
import tempfile

def _raiz():
    """A raiz do projeto. Parecer 75, N-12: na CI o particionador das telas chama todo `telas_*.py` com a pasta das
    fotos no lugar da raiz; então a raiz dada só vale se tiver o `app/base/Api.qml`, e senão é a deste arquivo."""
    dada = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else ""
    if dada and os.path.isfile(os.path.join(dada, "app", "base", "Api.qml")):
        return dada
    return os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


RAIZ = _raiz()

SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    property int proximo: 1
    property bool emUso: false
    property var chamados: []
    signal terminou(int pedido, string resposta)
    signal consultado(string canal, int pedido, string resposta)
    function chamar(comando, dados) { chamados.push(comando); return '{"ok": true, "dados": null}' }
    function chamar_demorado(comando, dados) { chamados.push("demorado:" + comando); return proximo }
    function cancelar_aperto(n) { chamados.push("cancelar:" + n) }
    function ocupado() { return emUso }
    function limpar() { chamados = [] }
}
"""

TESTE = """import QtQuick
import QtTest
import rustinho

TestCase {
    name: "T019Aguarde"
    QtObject {
        id: painel
        property bool opened: true
        property int pedidoAperto: 0
    }
    QtObject {
        id: espera
        property bool visivel: false
        property string texto: ""
    }
    Connections {
        target: Api
        function onEsperaComecou(t) { espera.visivel = true; espera.texto = t }
        function onEsperaTerminou() { espera.visivel = false; espera.texto = "" }
    }

    function init() {
        Sistema.limpar(); Sistema.proximo = 1; Sistema.emUso = false
        painel.opened = true; painel.pedidoAperto = 0
        espera.visivel = false; espera.texto = ""
    }

    function test_g1_conferencia_anterior_em_curso() {
        Sistema.proximo = 0
        let r = null
        Api.chamarAperto(painel, "fiscal_ligar", { senha: "x" }, x => { r = x })
        verify(r !== null, "a tela recebe a resposta")
        compare(r.ok, false)
        compare(r.campo, "ocupado")
        compare(r.erro, "Aguarde: a senha anterior ainda está sendo conferida. Tente de novo em alguns segundos.")
        compare(painel.pedidoAperto, 0, "nenhum pedido preso na janelinha")
        compare(Api.painelDoAperto, null)
        verify(!espera.visivel, "sem espera: nada novo está rodando")
    }
    function test_g2_operacao_comum_em_curso() {
        Sistema.proximo = 0; Sistema.emUso = true
        let r = null
        Api.chamarAperto(painel, "fiscal_ligar", { senha: "x" }, x => { r = x })
        compare(r.erro, "Aguarde: o Rustinho ainda está terminando a operação anterior.")
        compare(r.campo, "ocupado")
    }
    function test_g3_voltar_desiste_e_libera() {
        Sistema.proximo = 7
        let r = null
        Api.chamarAperto(painel, "fiscal_ligar", { senha: "x" }, x => { r = x })
        compare(painel.pedidoAperto, 7)
        verify(espera.visivel)
        compare(espera.texto, "Conferindo a senha… pode levar alguns segundos.")
        // O Voltar fecha a janelinha; o Painel.cancelarAperto (no aboutToHide) faz isto:
        Api.cancelarAperto(painel.pedidoAperto); painel.pedidoAperto = 0
        verify(Sistema.chamados.indexOf("cancelar:7") >= 0, "o núcleo recebe a desistência daquele pedido")
        verify(!espera.visivel, "a espera some")
        compare(Api.painelDoAperto, null)
        // A resposta da conferência desistida não chega à tela.
        Sistema.terminou(7, '{"ok": true, "dados": {"estado": "ligado", "nome": "Ana"}}')
        compare(r, null, "o resultado desistido não aparece")
        // O pedido seguinte sai normalmente.
        Sistema.proximo = 8
        Api.chamarAperto(painel, "fiscal_ligar", { senha: "x" }, x => { r = x })
        compare(painel.pedidoAperto, 8)
    }
    function test_g4_segundo_enter_com_pedido_em_curso() {
        Sistema.proximo = 9
        Api.chamarAperto(painel, "fiscal_ligar", { senha: "x" }, x => {})
        Sistema.limpar()
        Api.chamarAperto(painel, "fiscal_ligar", { senha: "x" }, x => {})
        compare(Sistema.chamados.length, 0, "o segundo Enter não chega ao núcleo")
        Api.cancelarAperto(9); painel.pedidoAperto = 0
    }
}
"""


def runner():
    # Na CI, o passo das telas não define o RUSTINHO_QMLTESTRUNNER; o Qt da CI está no QT_ROOT_DIR (N-12).
    qt_ci = os.path.join(os.environ["QT_ROOT_DIR"], "bin", "qmltestrunner") if os.environ.get("QT_ROOT_DIR") else ""
    for c in [os.environ.get("RUSTINHO_QMLTESTRUNNER", ""), qt_ci, "/usr/lib/qt6/bin/qmltestrunner",
              shutil.which("qmltestrunner6") or "", shutil.which("qmltestrunner") or ""]:
        if c and os.access(c, os.X_OK):
            return c
    sys.exit("falta o qmltestrunner do Qt 6")


def main():
    pasta = tempfile.mkdtemp(prefix="rustinho-t019-aguarde-")
    try:
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        shutil.copy(os.path.join(RAIZ, "app", "base", "Api.qml"), os.path.join(mod, "Api.qml"))
        with open(os.path.join(mod, "Sistema.qml"), "w", encoding="utf-8") as f:
            f.write(SISTEMA)
        with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
            f.write("module rustinho\nsingleton Sistema 1.0 Sistema.qml\nsingleton Api 1.0 Api.qml\n")
        with open(os.path.join(pasta, "tst_t019_aguarde.qml"), "w", encoding="utf-8") as f:
            f.write(TESTE)
        r = subprocess.run([runner(), "-import", pasta, "-input", os.path.join(pasta, "tst_t019_aguarde.qml")],
                           env=dict(os.environ, QT_QPA_PLATFORM="offscreen"), capture_output=True, text=True,
                           errors="replace")
        print(r.stdout + r.stderr)
        sys.exit(r.returncode)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    main()
