#!/usr/bin/env python3
"""024 T062. Papel de parede: uma camada só atrás das telas, com o degradê do tema e a figura só no Início (01 §5).

O programa inteiro (Main.qml) roda aqui, com o núcleo de mentira.

- a figura aparece no Início e some em qualquer outra tela, e na janela estreita ou baixa;
- só as figuras do tema em uso são carregadas, nos quatro modos;
- o degradê vai de um canto ao outro, sem degrau, e nenhum texto solto do Início fica por cima do ramo: as três
  saudações, com nomes curtos e compridos, em todas as larguras, a qualquer hora do dia;
- uma camada só: nenhuma tela pinta fundo próprio;
- rolar uma lista não mexe no papel nem em um píxel fora da lista.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_papel.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

# Telas que ainda pintam o próprio fundo, com a tarefa que tira cada uma.
FUNDO_PROPRIO = {}

# Configurações pede a senha do gerente ao abrir (decisão do dono de 27/12/2026). Trocar de tela com o pedido aberto faz o
# Main perguntar ao Sistema se ainda há operação rodando, para dizer o que ficou sem resposta.
SISTEMA = bancada.SISTEMA.rstrip()[:-1] + """    signal salvou(int pedido, string resposta)
    function ocupado() { return false }
}
"""

CENA = """
import QtQuick
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Papel024"
    when: windowShown
    width: 200; height: 100
    property var w: null
    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
    readonly property var figurasDoTema: ({dely: ["marca-dely"], cerejeira: ["estrelas", "lua-florida", "ramo"]})

    function initTestCase() {
        const funcoes = []
        for (let i = 0; i < 15; ++i)
            funcoes.push({id: "f" + i, titulo: "Função " + i, icone: "caixa", disponivel: true, fixo: false, podeFixar: true})
        const pecas = []
        for (let i = 0; i < 40; ++i)
            pecas.push({id: "p" + i, nome: "Peça " + i, marca: "Marca", estoque: "3", preco: "10,00", ativo: true, unidade: "UN"})
        Api.respostas = {
            menu: {ok: true, dados: {todos: funcoes}}, avisos_do_dia: {ok: true, dados: []}, trabalho_listar: {ok: true, dados: []},
            produtos_buscar: {ok: true, dados: {itens: pecas, total: 40, temMais: false}},
            // Sem resposta, a falha de guardar a busca vira um aviso que fica, e a tela medida encolhe.
            lembranca_ler: {ok: true, dados: {de: "u1", estado: null}},
            lembranca_guardar: d => ({ok: true, dados: {guardado: d.estado !== null, apagado: d.estado === null}}),
            caixa_estado: {ok: true, dados: {aberto: false, resumo: null, caixa: "Caixa 1", historico: [], lojaToda: false, gaveta: null,
                                          souGaveta: false, caixaDaLoja: null, computadores: []}}
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        Api.esperaTerminou()  // a cobertura de "aguarde" da abertura
        w.estado = {usuario: {id: "u1", nome: "Ana Souza"}, loja: "Loja Teste Auto Peças", caixa: "Caixa 1"}
    }
    function cleanupTestCase() {
        w.visible = false
        w.destroy()
        Tema.tema = "dely"
        wait(20)
    }
    function init() { tamanho(1366, 768) }
    function tamanho(l, a) { w.width = l; w.height = a; wait(30) }
    function abrir(nome) {
        w.trocarPara(nome, {})
        passar(400)
    }
    function todos(item, achar, lista) {
        lista = lista || []
        if (achar(item))
            lista.push(item)
        for (const f of item.children)
            todos(f, achar, lista)
        return lista
    }
    function opacidade(item) {
        let o = 1
        for (let i = item; i; i = i.parent) {
            if (!i.visible)
                return 0
            o *= i.opacity
        }
        return o
    }
    // As figuras do fundo da janela, pelo arquivo: carregadas e à vista.
    function figuras() {
        const l = todos(w.background, i => i.source !== undefined && String(i.source).indexOf("tema019-") >= 0)
        const nome = i => String(i.source).split("tema019-")[1].replace("-2x.png", "")
        return {carregadas: l.map(nome).sort(), aVista: l.filter(i => opacidade(i) > 0).map(nome).sort(), itens: l}
    }

    function test_figura_so_no_inicio_data() { return modos.map(m => ({tag: m})) }
    function test_figura_so_no_inicio(d) {
        Tema.tema = d.tag
        abrir("TelaPecas")
        compare(figuras().aVista.join(), "", "FIGURA_FORA_DO_INICIO")
        abrir("TelaInicio")
        const esperadas = figurasDoTema[d.tag.split("_")[0]].join()
        tryVerify(() => figuras().aVista.join() === esperadas, 3000, "figuras: " + figuras().aVista + ", e não " + esperadas)
        compare(figuras().carregadas.join(), esperadas, "FIGURA_DE_OUTRO_TEMA")
        for (const f of figuras().itens)
            compare(f.status, Image.Ready)
        abrir("TelaConfiguracoes")
        compare(figuras().aVista.join(), "", "FIGURA_FORA_DO_INICIO")
    }

    function test_janela_pequena_data() { return [{tag: "estreita", l: 400, a: 800}, {tag: "baixa", l: 1366, a: 500}] }
    function test_janela_pequena(d) {
        Tema.tema = "cerejeira"
        abrir("TelaInicio")
        tamanho(d.l, d.a)
        passar(250)
        const f = figuras()
        compare(f.aVista.join() + f.carregadas.join(), "", "na janela pequena fica só o degradê")
    }

    // Nenhum texto do Início por cima do ramo, a não ser dentro de um cartão ou da busca, que têm fundo próprio.
    // A hora é a do teste, e não a do relógio: "Boa tarde" é mais larga que "Bom dia", e o defeito só aparecia de tarde.
    readonly property var saudacoes: ({"Bom dia": 9, "Boa tarde": 15, "Boa noite": 21})
    readonly property var nomes: ["Ana", "Ana Souza", "Maria Aparecida Vasconcelos de Albuquerque Figueiredo"]
    readonly property var nomesCurtos: ["Ana", "Ana Souza"]
    readonly property var tamanhos: [[760, 768], [900, 760], [1000, 760], [1024, 768], [1100, 760], [1180, 800], [1280, 760], [1366, 768],
                                     [1440, 900], [1600, 900], [1920, 1080], [2560, 1440]]
    function test_texto_por_cima_data() {
        const l = []
        for (const s in saudacoes)
            for (const n of nomes)
                l.push({tag: s + " " + n, saudacao: s, nome: n})
        return l
    }
    function test_texto_por_cima(d) {
        Tema.tema = "cerejeira"
        abrir("TelaInicio")
        const tela = findChild(w.contentItem, "telaInicio"), estado = w.estado
        if (tela.agora !== undefined)
            tela.agora = new Date(2026, 11, 22, saudacoes[d.saudacao])
        w.estado = Object.assign({}, estado, {usuario: {id: "u1", nome: d.nome}})
        try {
            for (const [l, a] of tamanhos)
                textosForaDoRamo(l, a, l >= 1000 && (nomesCurtos.includes(d.nome) || l >= 2560))
            verify(todos(tela, i => i.visible && String(i.text).indexOf(d.saudacao + ",") === 0).length === 1, "a saudação não é " + d.saudacao)
        } finally {
            w.estado = estado
        }
    }
    function textosForaDoRamo(l, a, temRamo) {
        tamanho(l, a)
        const noAlto = () => figuras().itens.find(i => String(i.source).indexOf("ramo") > 0 && opacidade(i) > 0)
        // De 1000 de largura em diante o ramo cabe e aparece. O nome da pessoa vale mais que ele: com um nome comprido, o
        // ramo encolhe ou some (qml_024_inicio_novo, test_nome_vale_mais_que_o_ramo). Se aparecer, vale a mesma regra.
        if (temRamo)
            tryVerify(() => noAlto() !== undefined, 3000, "o ramo sumiu em " + l)
        const ramo = noAlto()
        if (!ramo)
            return
        const r = ramo.mapToItem(w.contentItem, 0, 0)
        const textos = todos(w.contentItem, i => i.contentWidth !== undefined && i.text !== undefined && i.text !== "" && opacidade(i) > 0)
        verify(textos.length > 10)
        const opacos = todos(w.contentItem, i => i.radius !== undefined && i.color !== undefined && i.color.a === 1 && opacidade(i) === 1)
            .map(i => ({p: i.mapToItem(w.contentItem, 0, 0), l: i.width, a: i.height}))
        for (const t of textos) {
            const p = t.mapToItem(w.contentItem, 0, 0)
            if (opacos.some(o => p.x >= o.p.x && p.x < o.p.x + o.l && p.y >= o.p.y && p.y < o.p.y + o.a))
                continue
            verify(p.x + t.contentWidth <= r.x || p.x >= r.x + ramo.width || p.y >= r.y + ramo.height, l + ": o ramo passa atrás de " + t.text)
        }
    }

    function perto(a, b, folga) { return Math.max(Math.abs(a.r - b.r), Math.abs(a.g - b.g), Math.abs(a.b - b.b)) * 255 <= folga }
    function meio(a, b) { return Qt.rgba((a.r + b.r) / 2, (a.g + b.g) / 2, (a.b + b.b) / 2, 1) }
    function test_degrade_data() { return modos.map(m => ({tag: m})) }
    function test_degrade(d) {
        Tema.tema = d.tag
        abrir("TelaPecas")
        const f = grabImage(w.contentItem), L = f.width - 1, A = f.height - 1
        const esperado = [["alto-esquerdo", 0, 0, Tema.fundoAlto], ["baixo-direito", L, A, Tema.fundoBaixo],
                          ["alto-direito", L, 0, meio(Tema.fundoAlto, Tema.fundoBaixo)]]
        for (const [nome, x, y, cor] of esperado)
            verify(perto(f.pixel(x, y), cor, 3), "canto " + nome + " " + f.pixel(x, y) + ", e não " + cor)
        // Sem degrau: de um píxel para o seguinte, a borda da janela muda no máximo dois níveis.
        for (let y = 1; y <= A; ++y)
            verify(perto(f.pixel(L, y), f.pixel(L, y - 1), 2), "degrau em y " + y)
    }

    function test_uma_camada_data() { return telas.map(t => ({tag: t})) }
    readonly property var telas: @TELAS@
    readonly property var fundoProprio: (@FUNDO_PROPRIO@)
    function test_uma_camada(d) {
        Tema.tema = "dely"
        abrir(d.tag)
        compare(todos(w.background, i => i.gradient !== undefined && i.width === w.width && i.height === w.height).length, 2,
                "o papel de parede são dois retângulos do tamanho da janela")
        const pilha = todos(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)[0]
        const tela = pilha.currentItem
        verify(String(tela).indexOf(d.tag) >= 0, "abriu " + tela)
        const fundos = todos(tela, i => i.radius !== undefined && i.color !== undefined && i.color.a > 0 && opacidade(i) > 0
                                        && i.width >= tela.width * 0.98 && i.height >= tela.height * 0.98)
        compare(fundos.length, fundoProprio[d.tag] ? 1 : 0, "a tela pinta fundo próprio: " + fundos.map(i => i.color))
    }

    Component { id: espia; SignalSpy {} }
    function test_rolar_nao_mexe_no_papel() {
        Tema.tema = "cerejeira"
        abrir("TelaPecas")
        const lista = todos(w.contentItem, i => i.contentY !== undefined && i.count === 40 && opacidade(i) > 0)[0]
        verify(lista, "a lista de peças não apareceu")
        const partes = todos(w.background, () => true)
        verify(partes.length > 2)
        const espias = []
        for (const p of partes)
            for (const s of ["xChanged", "yChanged", "widthChanged", "heightChanged", "opacityChanged", "visibleChanged"])
                espias.push(espia.createObject(teste, {target: p, signalName: s}))
        const antes = grabImage(w.contentItem)
        lista.contentY += 300
        passar(200)
        verify(lista.contentY >= 300)
        const depois = grabImage(w.contentItem)
        const cartao = lista.mapToItem(w.contentItem, 0, 0)
        for (let y = 0; y < antes.height; y += 3)
            for (const x of [1, Math.floor(cartao.x) - 12, antes.width - 2])
                verify(Qt.colorEqual(antes.pixel(x, y), depois.pixel(x, y)), "emenda em " + x + "," + y)
        compare(espias.filter(e => e.count > 0).length, 0, "rolar mexeu no papel")
        espias.forEach(e => e.destroy())
    }
}
"""

if __name__ == "__main__":
    import json
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    telas = ["TelaInicio", "TelaPecas", "TelaPeca", "TelaVender", "TelaPessoas", "TelaCompras", "TelaEstoque", "TelaFinanceiro",
             "TelaFiscal", "TelaConfiguracoes", "TelaPainel", "TelaOrdens", "TelaPendenciasXml", "TelaRascunhos", "TelaUsuarios"]
    cena = CENA.replace("@TELAS@", json.dumps(telas)).replace("@FUNDO_PROPRIO@", json.dumps(FUNDO_PROPRIO))
    raise SystemExit(bancada.rodar(raiz, cena, extras={"Sistema": SISTEMA}, casos=["Papel024::" + c for c in sys.argv[2:]]))
