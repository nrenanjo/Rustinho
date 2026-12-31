#!/usr/bin/env python3
"""Acabamento da dev3: por que o foco chegou à linha das encomendas, sem vigia no programa inteiro.

Estoque › Encomendas só rola sozinha até a linha com o foco quando quem trouxe o foco foi a pessoa, pelo Tab, ou quando
a lista acabou de ser recarregada. Se a pessoa arrastou a lista durante a recarga, o foco que o programa põe na linha não
mexe no lugar em que ela deixou a lista; o Tab continua a levar a linha para dentro da vista. O motivo do foco
(`motivoDaEncomenda`) vinha de um filtro de eventos ligado em todo o programa, em qualquer uso. Agora é da própria linha.
  M1  o motivo é o certo no instante em que a linha recebe o foco: Tab, Shift+Tab e o foco posto pelo programa;
  M2  depois de um arrasto durante a recarga, o Tab e o Shift+Tab mostram a linha inteira;
  M3  no mesmo caso, o foco posto pelo programa não mexe na lista;
  M4  o programa só liga o filtro com as duas opções de teste (`--textos-da-tela` e `--diagnostico-lista=`), e ele não
      escreve nada nas telas de uso comum.

Teste de QML (qmltestrunner, sem janela) com a SecaoEncomendas de verdade; só o núcleo (`Sistema`) é simulado. O M4 é
lido no fonte de app/cpp/janela.cpp.

    python3 app/testes/qml_k2_encomendas.py [raiz do projeto]
"""

import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import sys
import tempfile

RAIZ = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]).resolve()
APP = RAIZ / "app"
CASOS = 9

SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    signal guardou(string erro, string pasta)
    signal aberto(string erro)
    function anotar_desenho(api) {}
    function abrir_em_segundo_plano() {}
    function fazendo() { return "" }
    function chamar_demorado(c, j) { return 0 }
    function chamar(c, j) {
        if (c !== "encomendas_painel")
            return JSON.stringify({ok: false, erro: "Simulado.", campo: ""})
        const lista = []
        for (let i = 0; i < 16; ++i)
            lista.push({id: "e" + i, numero: i + 1, situacao: "pedida", nomeSituacao: "Pedida", quantidade: "1",
                        descricao: "Encomenda " + i, cliente: "Cliente", clienteId: "c", telefone: "", desde: "hoje",
                        caixa: "", avisado: false, avisadoEm: "", motivo: "", observacoes: "", pagamento: "falta",
                        nomePagamento: "Falta pagar", temWhatsapp: false, podeVender: false, podeEntregar: false})
        return JSON.stringify({ok: true, dados: {encomendas: lista, aPedir: 0, pedidas: 16, chegaram: 0}})
    }
}
"""

TESTE = r"""import QtQuick
import QtTest
import rustinho

Item {
    id: raiz
    width: 1280
    height: 560

    Loader { id: secao; anchors.fill: parent; focus: true }
    QtObject {
        id: porIndice
        property int destino: -1
        property bool destacou: false
        function rolarAteIndice(lista, indice, modo, fim) {
            destino = indice
            lista.positionViewAtIndex(indice, modo)
            fim()
        }
        function destacarAlvo(item, lista) { destacou = item === lista.itemAtIndex(3) }
    }
    QtObject {
        id: porItem
        property bool destacou: false
        function rolarAteItem() {}
        function destacarAlvo(item, lista) { destacou = item === lista.itemAtIndex(3) }
    }

    TestCase {
        name: "k2Encomendas"
        when: windowShown

        property var lista: null

        function init() {
            Tema.simularCelular = false
            Tema.largura = raiz.width
            Tema.altura = raiz.height
            secao.source = "rustinho/SecaoEncomendas.qml"
            compare(secao.status, Loader.Ready)
            lista = secao.item.listaDeItens
            tryCompare(lista, "count", 16)
            lista.forceLayout()
            tryVerify(() => lista.itemAtIndex(3) !== null)
            verify(lista.contentHeight > lista.height + 200, "a lista precisa rolar")
            wait(50)
        }
        function test_tel22_alvo_data() {
            return [{tag:"por índice", alvo:porIndice}, {tag:"só por item", alvo:porItem}]
        }
        function test_tel22_alvo(d) {
            verify(ServicosDaTela.registrar(d.alvo))
            try {
                secao.item.alvo = "encomenda:e3"
                secao.item.mostrarAlvo()
                if (d.alvo === porIndice)
                    compare(porIndice.destino, 3)
                tryCompare(d.alvo, "destacou", true, 1000)
                compare(secao.item.linhaEscolhida, "e3")
            } finally {
                ServicosDaTela.desregistrar(d.alvo)
            }
        }
        function cleanup() {
            // As linhas fora da vista não ficam a meio da criação quando a seção sai.
            lista.cacheBuffer = 0
            lista.forceLayout()
            wait(20)
            secao.source = ""
            wait(0)
        }
        // A pessoa arrasta a lista e, com o dedo ainda nela, a lista recarrega. A linha `i` fica com o alto cortado.
        function arrastarNaRecarga(i) {
            const y = lista.height - 40
            mousePress(lista, 40, y)
            for (let k = 1; k <= 8; ++k)
                mouseMove(lista, 40, y - 12 * k, 10, Qt.LeftButton)
            verify(lista.dragging, "o arrasto pegou a lista")
            secao.item.carregar()
            compare(secao.item.cancelada, secao.item.geracao, "a recarga no meio do arrasto")
            mouseRelease(lista, 40, y - 96, Qt.LeftButton, Qt.NoModifier, 160)
            tryCompare(lista, "moving", false)
            lista.positionViewAtIndex(i, ListView.Beginning)
            lista.forceLayout()
            const linha = lista.itemAtIndex(i)
            verify(linha && linha.e.id === "e" + i)
            return linha
        }
        function cortar(linha) {
            lista.contentY = linha.y + 20
            wait(20)
            verify(lista.contentY > linha.y + 10, "a linha com o alto cortado")
        }
        function inteira(linha) {
            return lista.contentY <= linha.y + 0.5
                && lista.contentY + lista.height >= linha.y + linha.height - 0.5
        }
        function dados() {
            return [{tag: "Tab", tecla: Qt.Key_Tab, mod: Qt.NoModifier, motivo: Qt.TabFocusReason},
                    {tag: "ShiftTab", tecla: Qt.Key_Tab, mod: Qt.ShiftModifier, motivo: Qt.BacktabFocusReason}]
        }
        // Põe o foco no vizinho e chega à linha pela tecla. Devolve os motivos lidos quando a linha recebeu o foco.
        function chegarPelaTecla(linha, d) {
            const vizinho = linha.nextItemInFocusChain(d.motivo === Qt.BacktabFocusReason)
            verify(vizinho && vizinho !== linha)
            vizinho.forceActiveFocus(Qt.OtherFocusReason)
            tryCompare(vizinho, "activeFocus", true)
            cortar(linha)
            const vistos = []
            const anotar = () => { if (linha.activeFocus) vistos.push(linha.motivoDaEncomenda) }
            linha.activeFocusChanged.connect(anotar)
            keyClick(d.tecla, d.mod)
            tryCompare(linha, "activeFocus", true)
            linha.activeFocusChanged.disconnect(anotar)
            return vistos
        }

        function test_m1_motivo_do_tab_data() { return dados() }
        function test_m1_motivo_do_tab(d) {
            compare(chegarPelaTecla(arrastarNaRecarga(3), d), [d.motivo], "K2_MOTIVO " + d.tag)
        }
        function test_m2_tab_mostra_a_linha_data() { return dados() }
        function test_m2_tab_mostra_a_linha(d) {
            const linha = arrastarNaRecarga(3)
            chegarPelaTecla(linha, d)
            wait(30)
            verify(inteira(linha), "K2_TAB_NAO_MOSTRA_A_LINHA " + d.tag + " " + lista.contentY + " " + linha.y)
            compare(secao.item.linhaEscolhida, "e3", "e a linha fica escolhida")
        }
        function test_m3_o_programa_nao_mexe_na_lista() {
            const linha = arrastarNaRecarga(3)
            // O Tab passou por ela antes: o motivo antigo não vale para o foco de agora.
            chegarPelaTecla(linha, dados()[0])
            linha.nextItemInFocusChain(true).forceActiveFocus(Qt.OtherFocusReason)
            compare(linha.activeFocus, false)
            cortar(linha)
            const antes = lista.contentY
            linha.forceActiveFocus(Qt.OtherFocusReason)
            tryCompare(linha, "activeFocus", true)
            compare(linha.motivoDaEncomenda, Qt.OtherFocusReason)
            wait(30)
            compare(lista.contentY, antes, "K2_LISTA_ANDOU_SOZINHA")
        }
        // Fora do arrasto, o foco posto pelo programa na linha recém-criada continua a mostrá-la.
        function test_m3_sem_arrasto_a_linha_aparece() {
            lista.positionViewAtIndex(3, ListView.Beginning)
            const linha = lista.itemAtIndex(3)
            cortar(linha)
            linha.forceActiveFocus(Qt.OtherFocusReason)
            wait(30)
            verify(inteira(linha))
        }
        // O clique na linha escolhe a encomenda e mostra as ações dela; um arrasto não escolhe nada.
        function test_m3_clique_escolhe() {
            const linha = lista.itemAtIndex(2)
            const p = linha.mapToItem(lista, 40, 30)
            mousePress(lista, p.x, p.y)
            for (let k = 1; k <= 6; ++k)
                mouseMove(lista, p.x, p.y - 12 * k, 10, Qt.LeftButton)
            mouseRelease(lista, p.x, p.y - 72, Qt.LeftButton, Qt.NoModifier, 160)
            tryCompare(lista, "moving", false)
            compare(secao.item.linhaEscolhida, "", "o arrasto não escolhe")
            lista.positionViewAtBeginning()
            mouseClick(lista.itemAtIndex(2), 40, 30)
            compare(secao.item.linhaEscolhida, "e2")
        }
    }
}
"""


def conferir_programa():
    """TEL-31 e M4. O filtro exige a compilação de teste e as duas opções de diagnóstico."""
    fonte = (APP / "cpp/janela.cpp").read_text(encoding="utf-8")
    codigo = re.sub(r"//[^\n]*", "", fonte)
    for nome in ("Main", "SecaoEncomendas"):
        qml = (APP / f"qml/{nome}.qml").read_text(encoding="utf-8")
        if re.search(r'\b(?:k2|\w+K2)\b|"k-B"|"K2@', re.sub(r"//[^\n]*", "", qml)):
            sys.exit("TEL-31: diagnóstico de teste no QML da loja em " + nome)
    blocos = re.findall(r"^#if defined\(RUSTINHO_BUILD_DE_TESTE\)[^\n]*\n(.*?)^#endif", codigo, re.M | re.S)
    for trecho in ("class RegistroK2", "--diagnostico-lista=", "installEventFilter"):
        if codigo.count(trecho) != 1 or not any(trecho in b for b in blocos):
            sys.exit("TEL-31: filtro fora da compilação de teste em " + trecho)
    if "motivoDaEncomenda" in codigo:
        sys.exit("K2_FILTRO_ESCREVE_NA_TELA: o motivo do foco voltou a vir do filtro do programa")
    if codigo.count("installEventFilter") != 1:
        sys.exit("K2_FILTRO: era esperado um único filtro de eventos no programa")
    if not re.search(r'if\s*\(args\.contains\("--textos-da-tela"\)\s*&&\s*!modo\.isEmpty\(\)\)\s*'
                     r"qApp->installEventFilter\(new RegistroK2\(modo\)\);", codigo):
        sys.exit("K2_FILTRO_SEMPRE_LIGADO: o filtro de eventos entra também no uso comum")
    print("K2_FILTRO_OK")


def main():
    runner = os.environ.get("RUSTINHO_QMLTESTRUNNER") or shutil.which("qmltestrunner")
    if not runner:
        sys.exit("qmltestrunner não encontrado")
    conferir_programa()
    with tempfile.TemporaryDirectory(prefix="k2-encomendas-") as tmp:
        pasta = Path(tmp)
        mod = pasta / "rustinho"
        mod.mkdir()
        linhas = ["module rustinho", "singleton Sistema 1.0 Sistema.qml"]
        (mod / "Sistema.qml").write_text(SISTEMA, encoding="utf-8")
        for sub in ("base", "qml"):
            for f in sorted((APP / sub).glob("*.qml")):
                texto = f.read_text(encoding="utf-8")
                if f.name == "Tema.qml":
                    texto = texto.replace("qrc:/qt/qml/rustinho/", APP.as_uri() + "/")
                (mod / f.name).write_text(texto, encoding="utf-8")
                singleton = "singleton " if texto.startswith("pragma Singleton") else ""
                linhas.append(f"{singleton}{f.stem} 1.0 {f.name}")
        (mod / "qmldir").write_text("\n".join(linhas) + "\n", encoding="utf-8")
        q = pasta / "tst_k2_encomendas.qml"
        q.write_text(TESTE, encoding="utf-8")
        r = sp.run([runner, "-import", tmp, "-input", str(q)], stdout=sp.PIPE, stderr=sp.STDOUT, text=True, timeout=600,
                   env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software"))
    print(r.stdout, flush=True)
    if r.returncode:
        sys.exit(1)
    if f"Totals: {CASOS + 2} passed, 0 failed, 0 skipped," not in r.stdout:
        sys.exit(f"K2_ENCOMENDAS: a contagem não é {CASOS + 2} aprovados")
    if re.search(r"TypeError|ReferenceError|Binding loop|is not a type", r.stdout):
        sys.exit("K2_ENCOMENDAS: erro de QML na saída")
    print("K2_ENCOMENDAS_OK", CASOS)


main()
