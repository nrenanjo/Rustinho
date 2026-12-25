#!/usr/bin/env python3
"""024 T054. "Anotar" numa janelinha fecha só a janelinha, e a pergunta aparece uma vez.

A tela e as duas janelinhas são de prova; a pergunta, a navegação e o guardado sozinho (`RascunhoDaTela`) são os do
programa. `daTela`: o que se digita na janelinha mora no rascunho da própria tela (como a contagem do caixa).

- "Anotar": guarda, fecha a janelinha e a pessoa continua na mesma tela;
- depois, sair da tela não pergunta de novo (e o que mudou desde então também é guardado);
- não deu para guardar: a janelinha fica aberta, com tudo;
- "Descartar" fecha só a janelinha; Esc na pergunta deixa a janelinha como estava;
- outra janelinha aberta depois volta a perguntar.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_anotar_janelinha.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

TELA = """
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

FocusScope {
    id: tela
    objectName: "telaProva024"
    property alias painel: painel
    property alias campo: campo
    property alias campoDaTela: campoDaTela
    property bool daTela: false
    property int descartes: 0
    function aoEsc() { r.sair("Descartar a contagem?", "Você contou o caixa.") }
    RascunhoDaTela {
        id: r
        janela: ServicosDaTela
        tipo: "caixa"
        temOQueGuardar: () => campoDaTela.text !== "" || (tela.daTela && campo.text !== "")
        retrato: () => ({ tela: campoDaTela.text, janelinha: campo.text })
        titulo: () => "Prova"
    }
    TextField { id: campoDaTela }
    Painel {
        id: painel
        titulo: "Fechar o caixa"
        voltarUmPasso: () => {
            if (campo.text === "")
                return false
            ServicosDaTela.confirmarDescarteOuAnotarNaJanelinha("Descartar a contagem?", "Você contou o caixa.", painel,
                () => { tela.descartes++; campo.text = "" }, () => r.guardar(true), tela.daTela)
            return true
        }
        contentItem: TextField { id: campo }
    }
}
"""

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Anotar024"
    when: windowShown
    width: 200; height: 100
    property var w: null
    property var t: null
    property bool recusar: false

    function procurar(item, achar) {
        if (!item)
            return null
        if (achar(item))
            return item
        for (const f of item.children) {
            const r = procurar(f, achar)
            if (r)
                return r
        }
        return null
    }
    function pilha() { return procurar(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined) }
    function pergunta() { return procurar(w.Overlay.overlay, i => i.visible && i.objectName === "dialogoOutro") }
    function botao(texto) { return procurar(w.Overlay.overlay, i => i.visible && i.text === texto && i.tipo !== undefined) }
    function guardas() { return Api.chamados.filter(c => c.cmd === "trabalho_guardar") }

    function init() {
        recusar = false
        Api.chamados = []
        Api.respostas = {
            menu: {ok: true, dados: {todos: []}}, avisos_do_dia: {ok: true, dados: []},
            trabalho_guardar: () => teste.recusar ? {ok: false, erro: "x"} : {ok: true, dados: {id: "r1", guardadoHora: "09:32"}},
            trabalho_concluir: {ok: true, dados: null}, trabalho_descartar: {ok: true, dados: null}
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        w.width = 1280
        w.height = 760
        Api.esperaTerminou()  // a cobertura de "aguarde" da abertura
        w.estado = {usuario: {id: "u1", nome: "Ana"}}
        verify(w.trocarPara("TelaInicio"))
        passar(200)
        w.abrir("TelaProva024", {})
        passar(200)
        t = pilha().currentItem
        compare(t.objectName, "telaProva024")
        w.requestActivate()
    }
    function cleanup() {
        w.visible = false
        w.destroy()
        w = null
        wait(20)
    }
    function digitarNaJanelinha(texto) {
        t.painel.open()
        tryCompare(t.painel, "opened", true)
        t.campo.text = texto
    }
    function sairDaJanelinha() {
        t.painel.retornar()
        tryVerify(() => pergunta() !== null, 2000, "a pergunta não abriu")
        passar(250)
    }
    function naTela() { return pilha().currentItem === t }

    function test_anotar_fecha_so_a_janelinha_data() {
        return [{tag: "no rascunho da tela", daTela: true}, {tag: "à parte", daTela: false}]
    }
    function test_anotar_fecha_so_a_janelinha(d) {
        t.daTela = d.daTela
        digitarNaJanelinha("150,00")
        if (!d.daTela)
            t.campoDaTela.text = "a"
        sairDaJanelinha()
        botao("Anotar").clicked()
        tryCompare(t.painel, "opened", false)
        passar(300)
        verify(naTela(), "SAIU_DA_TELA: anotar na janelinha tirou a pessoa da tela")
        compare(guardas().length, 1)
        compare(guardas()[0].dados.anotar, true)
        compare(guardas()[0].dados.estado.janelinha, "150,00")
        compare(findChild(w.contentItem, "cartaoDoAviso").texto, "Anotado nos Rascunhos.")
        compare(t.campo.text, "150,00", "nada se apaga ao anotar")
    }
    function test_sair_da_tela_nao_pergunta_de_novo() {
        t.daTela = true
        digitarNaJanelinha("150,00")
        sairDaJanelinha()
        botao("Anotar").clicked()
        tryCompare(t.painel, "opened", false)
        passar(300)
        // O que mudou depois de anotar também fica guardado.
        t.campo.text = "151,00"
        w.retornar(false)
        passar(300)
        verify(!pergunta(), "PERGUNTOU_DUAS_VEZES")
        verify(!naTela(), "não saiu da tela")
        const g = guardas()
        compare(g[g.length - 1].dados.estado.janelinha, "151,00")
        compare(g[g.length - 1].dados.anotar, true)
    }
    function test_sem_guardar_na_saida_pergunta() {
        t.daTela = true
        digitarNaJanelinha("150,00")
        sairDaJanelinha()
        botao("Anotar").clicked()
        tryCompare(t.painel, "opened", false)
        passar(300)
        recusar = true
        w.retornar(false)
        passar(300)
        verify(naTela() && pergunta(), "saiu da tela sem guardar")
    }
    function test_o_que_e_so_da_tela_continua_perguntando() {
        t.daTela = false
        t.campoDaTela.text = "digitado na tela"
        digitarNaJanelinha("150,00")
        sairDaJanelinha()
        botao("Anotar").clicked()
        tryCompare(t.painel, "opened", false)
        passar(300)
        w.retornar(false)
        tryVerify(() => pergunta() !== null, 2000, "a tela tem coisa própria e não perguntou")
        verify(naTela())
    }
    function test_outra_janelinha_volta_a_perguntar() {
        t.daTela = true
        digitarNaJanelinha("150,00")
        sairDaJanelinha()
        botao("Anotar").clicked()
        tryCompare(t.painel, "opened", false)
        passar(300)
        digitarNaJanelinha("200,00")
        sairDaJanelinha()
        botao("Descartar").clicked()
        tryCompare(t.painel, "opened", false)
        passar(300)
        t.campoDaTela.text = "novo"
        w.retornar(false)
        tryVerify(() => pergunta() !== null, 2000, "a escolha antiga valeu para o que veio depois")
    }
    function test_nao_deu_para_guardar() {
        recusar = true
        t.daTela = true
        digitarNaJanelinha("150,00")
        sairDaJanelinha()
        botao("Anotar").clicked()
        passar(300)
        verify(t.painel.opened && naTela(), "a janelinha fechou sem guardar")
        compare(t.campo.text, "150,00")
        compare(findChild(w.contentItem, "cartaoDoAviso").tipo, "erro")
    }
    function test_descartar() {
        t.daTela = true
        digitarNaJanelinha("150,00")
        sairDaJanelinha()
        botao("Descartar").clicked()
        tryCompare(t.painel, "opened", false)
        passar(300)
        verify(naTela())
        compare(t.descartes, 1)
        compare(guardas().length, 0)
    }
    function test_desistir_da_pergunta() {
        digitarNaJanelinha("150,00")
        sairDaJanelinha()
        const p = w.janelinhasAbertas[w.janelinhasAbertas.length - 1]
        verify(p !== t.painel)
        p.retornar()
        passar(300)
        verify(t.painel.opened && naTela())
        compare(t.campo.text, "150,00")
        compare(guardas().length, 0)
    }
}
"""

if __name__ == "__main__":
    raiz = sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    # Contra o código de antes: sem a variante, a tela de prova cai na pergunta de sempre, a que sai da tela.
    antes = "function confirmarDescarteOuAnotarNaJanelinha(" not in (
        Path(raiz) / "app/base/ServicosDaTela.qml").read_text(encoding="utf-8")
    tela = TELA
    if antes:
        tela = tela.replace('confirmarDescarteOuAnotarNaJanelinha("Descartar a contagem?", "Você contou o caixa.", painel,',
                            'confirmarDescarteOuAnotar("Descartar a contagem?", "Você contou o caixa.",')
        tela = tela.replace("() => r.guardar(true), tela.daTela)",
                            "() => { if (!r.guardar(true)) return false; painel.close(); return true })")
    sys.exit(bancada.rodar(raiz, CENA, extras={"TelaProva024": tela}, casos=["Anotar024::" + c for c in sys.argv[2:]]))
