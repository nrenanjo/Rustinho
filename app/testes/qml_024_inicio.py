#!/usr/bin/env python3
"""024 T050. Início: o menu que não abre, a função que ainda não está pronta e o aviso do vale.

- menu que falha: diz "Não deu para abrir as funções." e oferece "Tentar de novo"; a saudação, a busca e os Rascunhos
  continuam; "Tentar de novo" devolve o menu. Com as funções já à vista, uma releitura que falha não tira nenhuma;
- "em breve": "A função Notas fiscais ainda não está pronta. Chega numa próxima versão.", sem número de etapa;
- vale acertado a mais: "Ver crediário" abre o Receber na pessoa do vale, e nunca o Vender.

O programa inteiro (Main.qml) roda aqui, com o núcleo de mentira.
Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_inicio.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Inicio024"
    when: windowShown
    width: 200; height: 100
    property var w: null
    readonly property var menuInteiro: ({todos: [
        {id: "vender", titulo: "Vender / Receber", icone: "carrinho", disponivel: true, fixo: false, podeFixar: true},
        {id: "notas", titulo: "Notas fiscais", icone: "nota", disponivel: false, etapa: 5, fixo: false, podeFixar: true}]})

    function init() {
        Api.chamados = []
        Api.respostas = {
            menu: {ok: true, dados: menuInteiro}, avisos_do_dia: {ok: true, dados: []}, menu_usar: {ok: true, dados: null},
            trabalho_listar: {ok: false, erro: "Prova"}
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        verify(w)
        w.showNormal()
        w.width = 1280
        w.height = 760
        Api.esperaTerminou()  // a cobertura de "aguarde" da abertura
        w.estado = {usuario: {id: "u1", nome: "Ana"}, loja: "Loja", caixa: "Caixa 1"}
    }
    function cleanup() {
        w.visible = false
        w.destroy()
        w = null
        wait(20)
    }
    function inicio() {
        verify(w.trocarPara("TelaInicio"))
        passar(250)
        const t = findChild(w.contentItem, "telaInicio")
        verify(t)
        return t
    }
    function procurar(item, achar) {
        if (achar(item))
            return item
        for (const f of item.children) {
            const r = procurar(f, achar)
            if (r)
                return r
        }
        return null
    }
    function texto(item, t) { return procurar(item, i => i.visible && i.text === t) }
    function aviso() { return w.avisosDoAbismo }
    function pilha() { return procurar(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined) }

    function test_menu_que_falha() {
        Api.respostas.menu = {ok: false, erro: "falha interna 42"}
        const t = inicio()
        verify(texto(t, "Não deu para abrir as funções."), "MENU_MUDO: a tela não diz o que houve")
        compare(aviso().texto, "Não deu para abrir as funções.")
        compare(aviso().tipo, "erro")
        verify(!procurar(w.contentItem, i => i.visible && String(i.text).indexOf("falha interna") >= 0), "termo técnico na tela")
        verify(findChild(t, "saudacaoDoInicio").visible && /^(Bom dia|Boa tarde|Boa noite),$/.test(findChild(t, "saudacaoDoInicio").text)
               && findChild(t, "nomeNoInicio").visible && findChild(t, "nomeNoInicio").text === "Ana", "a saudação sumiu")
        verify(procurar(t, i => i.visible && i.colarCopiar === true), "a busca sumiu")
        verify(findChild(t, "pilula_rascunhos").visible, "os Rascunhos sumiram")
        const b = findChild(t, "tentarMenuDeNovo")
        verify(b && b.visible)
        // O aviso empurra a tela para baixo; enquanto ela anda, o clique é descartado de propósito (N6).
        passar(800)
        // Falhou de novo: continua oferecendo.
        Api.chamados = []
        mouseClick(b)
        wait(60)
        compare(Api.chamados.filter(c => c.cmd === "menu").length, 1)
        verify(b.visible && t.menuFalhou)
        Api.respostas.menu = {ok: true, dados: menuInteiro}
        mouseClick(b)
        wait(100)
        compare(t.menu.todos.length, 2)
        verify(texto(t, "Vender / Receber"), "o menu não voltou")
        verify(!b.visible && !texto(t, "Não deu para abrir as funções."), "a frase ficou depois de o menu voltar")
        verify(!aviso().vivas().some(c => aviso().dizer(c).texto === "Não deu para abrir as funções."),
               "o aviso ficou, com um botão que não faz mais nada")
    }
    function test_tentar_pelo_teclado() {
        Api.respostas.menu = {ok: false, erro: "x"}
        const t = inicio()
        const b = findChild(t, "tentarMenuDeNovo")
        b.forceActiveFocus(Qt.TabFocusReason)
        verify(b.activeFocus)
        Api.respostas.menu = {ok: true, dados: menuInteiro}
        keyClick(Qt.Key_Return)
        tryVerify(() => texto(t, "Vender / Receber") !== null)
    }
    function test_releitura_que_falha_nao_tira_as_funcoes() {
        const t = inicio()
        verify(texto(t, "Vender / Receber"))
        Api.respostas.menu = {ok: false, erro: "x"}
        t.carregar()
        wait(60)
        verify(texto(t, "Vender / Receber"), "as funções sumiram")
        verify(!t.menuFalhou && !aviso().ativo)
    }
    function test_em_breve() {
        const t = inicio()
        w.abrirFuncao(menuInteiro.todos[1])
        compare(aviso().texto, "A função Notas fiscais ainda não está pronta. Chega numa próxima versão.")
        compare(aviso().tipo, "info")
        compare(w.contentItem !== null && findChild(w.contentItem, "telaInicio") === t, true)
    }
    function test_vale_data() { return [{tag: "com a pessoa", alvo: "pessoa:cliente7"}, {tag: "sem a pessoa", alvo: ""}] }
    function test_vale(d) {
        const frase = "O vale 31 de Marina foi acertado a mais: R$ 48,00."
        Api.respostas.avisos_do_dia = {ok: true, dados: {dispensados: [], avisos: [
            {id: "vale_acertado_a_mais", assunto: "vale_acertado_a_mais", classe: "acao", categoria: "atencao", marca: "", guardado: false, frase: frase,
             botoes: [{nome: "Ver crediário", acao: "abrir", funcao: "receber", secao: "", vista: "", alvo: d.alvo}]}]}}
        const t = inicio()
        Api.chamados = []
        passar(700)
        let raiz = w.contentItem
        while (raiz.parent)
            raiz = raiz.parent
        const pilula = procurar(raiz, i => i.objectName === "pilulaDoAviso" && i.texto === frase)
        verify(pilula, "o aviso do vale não apareceu")
        mouseClick(procurar(pilula, i => i.text === "Ver crediário" && i.clicked !== undefined))
        passar(250)
        const aberta = pilha().currentItem
        verify(aberta !== t, "o aviso não abriu nada")
        verify(String(aberta).indexOf("TelaReceber") >= 0, "VALE_ERRADO: abriu " + aberta)
        const naPessoa = Api.chamados.some(c => c.dados && JSON.stringify(c.dados).indexOf("cliente7") >= 0)
        compare(naPessoa, d.alvo !== "", "a pessoa do vale")
    }
}
"""

if __name__ == "__main__":
    raiz = sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    sys.exit(bancada.rodar(raiz, CENA, casos=["Inicio024::" + c for c in sys.argv[2:]]))
