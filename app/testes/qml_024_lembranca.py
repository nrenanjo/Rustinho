#!/usr/bin/env python3
"""024 T002: a peça da lembrança da tela (LembrancaDaTela.qml), numa página de teste com o Campo de verdade.

Uma página com busca, aba e filtro é destruída e criada de novo (é o que o F11, a guia, a queda e a entrada nova fazem) e:
- a busca, a aba e o filtro voltam calados, sem gravar nada por cima;
- a busca volta selecionada, qualquer que seja o jeito de o foco chegar, e a primeira tecla troca o texto inteiro;
- grava em 600 ms depois da última tecla, e na hora ao sumir, ao sair e ao fechar;
- quem chega com a própria busca vê a que trouxe, e a guardada não se perde;
- a de tela de acesso sai com esquecer() e não volta pela última gravação;
- a falha avisa uma vez só e a gravação seguinte tenta de novo;
- a leitura que falhou não faz a tela perder o que vem depois: antes de guardar, ela pergunta de novo de quem é;
- o que o núcleo diz que não guardou não conta como guardado.

O núcleo aqui é de mentira (guarda em memória, por computador, pessoa e tela); o de verdade está em
`nucleo/tests/lembranca_024_t002.rs`.

Uso: RUSTINHO_QMLTESTRUNNER=<qt>/bin/qmltestrunner python3 -I app/testes/qml_024_lembranca.py [raiz] [opções do Qt Test]
"""
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

API = r'''pragma Singleton
import QtQuick
QtObject {
    property string usuario: "ana"
    property var linhas: ({})
    property var pedidos: []
    property real horaDoPedido: 0
    property bool recusar: false
    property bool modoSeguro: false
    // Quantas leituras ainda falham.
    property int leiturasComFalha: 0
    function dono(d) { return d.acesso ? (usuario === "" ? "" : null) : (usuario !== "" ? usuario : null) }
    function chamar(comando, d) {
        const ok = dados => ({ ok: true, dados: dados })
        const quem = dono(d)
        if (comando === "lembranca_ler" && leiturasComFalha > 0) {
            leiturasComFalha--
            return { ok: false, erro: "O computador está ocupado" }
        }
        if (comando === "lembranca_ler")
            return ok({ estado: quem !== null && linhas[quem + "/" + d.tela] || null, de: usuario })
        if (comando === "lembranca_guardar") {
            pedidos.push(JSON.parse(JSON.stringify(d)))
            horaDoPedido = Date.now()
            if (recusar)
                return { ok: false, erro: "Recusado" }
            if (modoSeguro || quem === null || (d.de !== undefined && d.de !== quem))
                return ok({ guardado: false })
            if (d.estado === null)
                delete linhas[quem + "/" + d.tela]
            else
                linhas[quem + "/" + d.tela] = JSON.parse(JSON.stringify(d.estado))
            return ok({ guardado: d.estado !== null })
        }
        return { ok: false, erro: "Sem resposta de teste" }
    }
}
'''
SISTEMA = '''pragma Singleton
import QtQuick
QtObject { }
'''
CENA = r'''import QtQuick
import QtTest
import QtQuick.Controls.Basic
import rustinho

Item {
    id: raiz
    width: 900
    height: 600
    QtObject {
        id: janela
        property var avisos: []
        function avisar(texto, tipo) { avisos = avisos.concat([texto]) }
    }
    Component {
        id: pagina
        FocusScope {
            id: tela
            property alias busca: campo.texto
            property alias campo: campo
            property alias lembranca: lembranca
            property string aba: "Todas"
            property var marcados: []
            property bool acesso: false
            property bool trouxe: false
            property int filtrou: 0
            property int janelinhas: 0
            width: 900
            height: 600
            onAbaChanged: lembranca.mudou()
            onMarcadosChanged: lembranca.mudou()
            Column {
                Button { id: outro; text: "Outro" }
                Campo { id: campo; objectName: "campo"; icone: "busca"; width: 400; onEditado: { tela.filtrou++; lembranca.mudou() } }
            }
            LembrancaDaTela {
                id: lembranca
                nomeDaTela: "TelaDeTeste"
                acesso: tela.acesso
                trouxe: tela.trouxe
                campoDaBusca: campo
                retrato: () => ({ busca: campo.texto, aba: tela.aba, marcados: tela.marcados })
                aplicar: e => { campo.texto = e.busca; tela.aba = e.aba; tela.marcados = e.marcados }
            }
            Component.onCompleted: lembranca.ler()
        }
    }

    TestCase {
        name: "LembrancaDaTela"
        when: windowShown
        property var t: null
        // A guarda sozinha conta no relógio da janela, que atrasa quando o computador está ocupado: esta espera conta nos dois.
        Timer { id: relogio }
        function passar(ms) {
            const de = Date.now()
            relogio.interval = ms
            relogio.restart()
            tryVerify(() => !relogio.running, 60000, "o relógio da janela parou")
            if (Date.now() - de < ms)
                wait(ms - (Date.now() - de))
        }
        function initTestCase() { verify(ServicosDaTela.registrar(janela)) }
        function cleanupTestCase() { ServicosDaTela.desregistrar(janela) }
        function init() {
            Api.usuario = "ana"; Api.linhas = ({}); Api.pedidos = []; Api.recusar = false
            Api.modoSeguro = false; Api.leiturasComFalha = 0
            janela.avisos = []
        }
        function cleanup() { fechar() }
        function abrir(props) {
            t = pagina.createObject(raiz, props || {})
            verify(t, "a página de teste abriu")
            return t
        }
        function fechar() {
            if (!t)
                return
            t.destroy()
            t = null
            wait(20)
        }
        function digitar(texto) {
            for (const c of texto)
                keyClick(c)
        }
        function guardada(quem) { return Api.linhas[(quem === undefined ? "ana" : quem) + "/TelaDeTeste"] || null }

        function test_01_busca_aba_e_filtro_voltam() {
            abrir()
            t.campo.focar()
            digitar("filtro")
            t.aba = "Em falta"
            t.marcados = ["b1", "b2"]
            fechar()
            compare(guardada().busca, "filtro")
            abrir()
            compare(t.busca, "filtro")
            compare(t.aba, "Em falta")
            compare(JSON.stringify(t.marcados), '["b1","b2"]')
            compare(t.filtrou, 0, "voltar não é a pessoa digitando: nada abre sozinho")
            compare(janela.avisos.length, 0, "volta calada")
        }

        function test_02_voltar_nao_grava() {
            Api.linhas = { "ana/TelaDeTeste": { busca: "vela", aba: "Em falta", marcados: [] } }
            abrir()
            passar(750)
            fechar()
            compare(Api.pedidos.length, 0, "voltar, sozinho, não grava")
            abrir({ aba: "Todas" })
            compare(t.busca, "vela")
        }

        function test_03_busca_volta_selecionada_data() {
            return [ { tag: "focar" }, { tag: "focarSempre" }, { tag: "focarCursor" }, { tag: "focarNoFim" }, { tag: "Tab" },
                     { tag: "clique" }, { tag: "ja com foco" } ]
        }
        function test_03_busca_volta_selecionada(d) {
            Api.linhas = { "ana/TelaDeTeste": { busca: "óleo de motor", aba: "Todas", marcados: [] } }
            abrir()
            const e = t.campo.entrada
            compare(t.busca, "óleo de motor")
            if (d.tag === "clique")
                mouseClick(e, 60, e.height / 2)
            else if (d.tag === "Tab") {
                t.children[0].children[0].forceActiveFocus()
                keyClick(Qt.Key_Tab)
            } else if (d.tag === "ja com foco") {
                fechar()
                abrir({ focus: true })
                t.campo.entrada.focus = true
            } else
                t.campo[d.tag]()
            tryCompare(t.campo.entrada, "activeFocus", true)
            wait(30)
            compare(t.campo.entrada.selectedText, "óleo de motor", "a busca inteira selecionada")
            keyClick("7")
            compare(t.busca, "7", "a primeira tecla troca o texto inteiro")
            keyClick("8")
            compare(t.busca, "78", "e a segunda continua o que ela começou")
        }

        // Uma vez só: quem volta ao campo para corrigir uma letra não pode perder o resto da busca.
        function test_03b_depois_o_cursor_e_da_pessoa() {
            Api.linhas = { "ana/TelaDeTeste": { busca: "óleo de motor", aba: "Todas", marcados: [] } }
            abrir()
            const e = t.campo.entrada
            mouseClick(e, 60, e.height / 2)
            tryCompare(e, "selectedText", "óleo de motor")
            t.children[0].children[0].forceActiveFocus()
            tryCompare(e, "activeFocus", false)
            mouseClick(e, 60, e.height / 2)
            tryCompare(e, "activeFocus", true)
            wait(30)
            compare(e.selectedText, "", "a segunda vez não seleciona")
            verify(e.cursorPosition > 0 && e.cursorPosition < e.text.length, "o cursor fica onde a pessoa clicou")
            keyClick("x")
            compare(t.busca.length, "óleo de motor".length + 1, "nada do que estava escrito sai")
        }

        function test_04_seiscentos_ms_e_uma_vez() {
            abrir()
            t.campo.focar()
            digitar("correia")
            const tecla = Date.now()
            compare(Api.pedidos.length, 0, "não grava a cada tecla")
            passar(650)
            verify(Api.pedidos.length > 0, "grava em até 600 ms depois da última tecla")
            compare(Api.pedidos.length, 1)
            // O computador ocupado só atrasa a gravação; o Qt pode adiantar o relógio dela em até 50 ms.
            verify(Api.horaDoPedido - tecla >= 540, "gravou " + (Api.horaDoPedido - tecla) + " ms depois da última tecla")
            compare(guardada().busca, "correia")
            t.lembranca.mudou()
            passar(700)
            compare(Api.pedidos.length, 1, "sem mudança, sem gravação")
        }

        function test_05_na_hora_ao_sumir_ao_sair_e_no_agora() {
            abrir()
            t.campo.focar()
            digitar("a")
            t.visible = false
            compare(guardada().busca, "a", "ao ficar escondida")
            t.visible = true
            t.campo.focarNoFim()
            digitar("b")
            verify(t.lembranca.agora())
            compare(guardada().busca, "ab", "quando a tela manda")
            digitar("x")
            Qt.application.aboutToQuit()
            compare(guardada().busca, "abx", "ao fechar o Rustinho")
            keyClick(Qt.Key_Backspace)
            digitar("c")
            t.destroy()
            t = null
            tryVerify(() => guardada().busca === "abc", 100, "ao sair, sem esperar os 600 ms")
        }

        function test_06_antes_de_ler_nao_guarda() {
            Api.linhas = { "ana/TelaDeTeste": { busca: "vela", aba: "Todas", marcados: [] } }
            const solta = Qt.createQmlObject('import rustinho; LembrancaDaTela { nomeDaTela: "TelaDeTeste"; retrato: () => ({ busca: "" }) }', raiz)
            solta.mudou()
            verify(solta.agora())
            solta.destroy()
            passar(700)
            compare(Api.pedidos.length, 0)
            compare(guardada().busca, "vela")
        }

        function test_07_quem_chega_com_a_propria_busca() {
            Api.linhas = { "ana/TelaDeTeste": { busca: "vela", aba: "Em falta", marcados: [] } }
            abrir({ trouxe: true, busca: "disco" })
            compare(t.busca, "disco", "vê a que trouxe")
            passar(700)
            fechar()
            compare(guardada().busca, "vela", "a guardada não se perde")
            abrir({ trouxe: true, busca: "disco" })
            t.campo.focarNoFim()
            digitar("s")
            fechar()
            compare(guardada().busca, "discos", "o que a pessoa mudou depois é guardado")
        }

        function test_08_tela_de_acesso() {
            Api.usuario = ""
            abrir({ acesso: true })
            t.campo.focar()
            digitar("renan")
            fechar()
            compare(guardada("").busca, "renan", "sem ninguém conectado, volta")
            abrir({ acesso: true })
            compare(t.busca, "renan")
            verify(t.lembranca.esquecer())
            compare(guardada(""), null)
            t.busca = "outra"
            t.lembranca.mudou()
            fechar()
            compare(guardada(""), null, "depois de terminar, nada é guardado de novo")
            // Quem esqueceu de avisar que terminou: com alguém conectado, a tela ainda manda o pedido, e o núcleo apaga.
            abrir({ acesso: true })
            const antes = Api.pedidos.length
            Api.usuario = "ana"
            fechar()
            compare(Api.pedidos.length, antes + 1)
        }

        function test_09_a_pessoa_mudou_no_meio() {
            abrir()
            t.campo.focar()
            digitar("da ana")
            Api.usuario = "bia"
            fechar()
            compare(guardada("bia"), null, "a busca de uma não vai para a outra")
            compare(Api.pedidos[Api.pedidos.length - 1].de, "ana")
        }

        function test_10_falha_avisa_uma_vez_e_tenta_de_novo() {
            Api.recusar = true
            abrir()
            t.campo.focar()
            digitar("a")
            tryVerify(() => Api.pedidos.length === 1, 900)
            verify(t.lembranca.falhou)
            digitar("b")
            tryVerify(() => Api.pedidos.length === 2, 900)
            compare(janela.avisos, ["Não deu para guardar a busca e as escolhas desta tela. Pode continuar: elas só não"
                                    + " vão voltar sozinhas quando você abrir esta tela de novo."], "um aviso só")
            Api.recusar = false
            fechar()
            compare(guardada().busca, "ab", "o que faltava guardar vai na saída")
        }

        // 024 T002, sobra da revisão: a leitura falhou uma vez. Antes, a tela mandava "de ninguém", o núcleo não guardava
        // e ela achava que tinha guardado: nada mais daquela tela voltava.
        function test_11_a_leitura_falhou_uma_vez() {
            Api.linhas = { "ana/TelaDeTeste": { busca: "vela", aba: "Em falta", marcados: [] } }
            Api.leiturasComFalha = 1
            abrir()
            compare(t.busca, "", "a tela abre limpa")
            passar(700)
            compare(Api.pedidos.length, 0, "abrir, sozinho, não grava por cima da guardada")
            t.campo.focar()
            digitar("correia")
            tryVerify(() => Api.pedidos.length === 1, 900)
            compare(Api.pedidos[0].de, "ana", "a tela soube de quem é antes de guardar")
            compare(guardada().busca, "correia")
            verify(!t.lembranca.falhou)
            compare(janela.avisos.length, 0, "nada a dizer: foi guardado")
            fechar()
            abrir()
            compare(t.busca, "correia", "a busca volta")
        }

        function test_12_sem_saber_de_quem_nada_e_guardado_as_cegas() {
            Api.leiturasComFalha = 1000
            abrir()
            t.campo.focar()
            digitar("a")
            tryVerify(() => t.lembranca.falhou, 900)
            verify(!t.lembranca.agora(), "não deu para guardar")
            compare(Api.pedidos.length, 0)
            compare(janela.avisos.length, 1, "a pessoa sabe, uma vez só")
            Api.leiturasComFalha = 0
            verify(t.lembranca.agora())
            verify(!t.lembranca.falhou)
            compare(guardada().busca, "a", "voltou a dar: guarda o que está na tela")
        }

        function test_13_a_leitura_falhou_e_a_pessoa_mudou() {
            Api.leiturasComFalha = 1
            abrir()
            t.campo.focar()
            digitar("da ana")
            Api.usuario = "bia"
            fechar()
            compare(guardada("bia"), null, "a busca de uma não vai para a outra")
        }

        function test_14_o_que_nao_foi_guardado_nao_conta_como_guardado() {
            abrir()
            t.campo.focar()
            digitar("a")
            verify(t.lembranca.agora())
            Api.modoSeguro = true
            digitar("b")
            verify(t.lembranca.agora(), "no modo seguro não é falha")
            compare(janela.avisos.length, 0)
            compare(guardada().busca, "a")
            Api.modoSeguro = false
            verify(t.lembranca.agora())
            compare(guardada().busca, "ab", "a tela não achou que já estava guardado")
        }

        function test_15_a_de_acesso_guarda_mesmo_sem_a_leitura() {
            Api.usuario = ""
            Api.leiturasComFalha = 1
            abrir({ acesso: true })
            t.campo.focar()
            digitar("renan")
            fechar()
            compare(guardada("").busca, "renan", "sem pessoa: não há de quem confundir")
        }
    }
}
'''


def suite(raiz):
    fontes = {p.name: p.read_text(encoding="utf-8") for p in (raiz / "app/qml").glob("*.qml")}
    for nome in ("Tema", "Paleta019", "ServicosDaTela"):
        fontes[nome + ".qml"] = (raiz / "app/base" / (nome + ".qml")).read_text(encoding="utf-8")
    fontes["Api.qml"] = API
    fontes["Sistema.qml"] = SISTEMA
    modulo = ["module rustinho"]
    for arq in sorted(fontes):
        unico = "singleton " if arq[:-4] in ("Tema", "ServicosDaTela", "Api", "Sistema") else ""
        modulo.append(f"{unico}{arq[:-4]} 1.0 {arq}")
    fontes["qmldir"] = "\n".join(modulo) + "\n"
    return {"tst_prova.qml": CENA, **{"rustinho/" + k: v for k, v in fontes.items()}}


if __name__ == "__main__":
    args = sys.argv[1:]
    raiz = Path(args.pop(0)) if args and not args[0].startswith("-") else Path(__file__).resolve().parents[2]
    with TemporaryDirectory(prefix="024-lembranca-") as tmp:
        pasta = Path(tmp)
        (pasta / "rustinho").mkdir()
        for nome, dados in suite(raiz).items():
            (pasta / nome).write_text(dados, encoding="utf-8")
        cmd = [os.environ["RUSTINHO_QMLTESTRUNNER"], "-import", tmp, "-input", str(pasta / "tst_prova.qml"), *args]
        sys.exit(subprocess.call(cmd, env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software")))
