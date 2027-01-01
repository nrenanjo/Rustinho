#!/usr/bin/env python3
"""024 T068. A barra de busca nas telas de verdade: o brilho dela não encosta em nenhum cartão.

Abre a janela do Rustinho com o núcleo de mentira, passa pelas telas que têm busca, nos quatro modos, com o foco na barra
e fora dela, e fotografa duas vezes: com o brilho e sem ele. Na beirada de cada cartão, a 1 px por fora, o brilho não
pode mudar o contraste: o cartão se separa do fundo do mesmo jeito que se separaria sem busca nenhuma por perto.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_busca_telas.py [raiz] [caso...]
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

# O que o Financeiro pergunta ao Api enquanto está à vista (ConferirConsulta): nenhum pedido em andamento.
API = bancada.API.rstrip()[:-1] + """    signal conferirConsultas()
    function comandoAtivo() { return false }
}
"""
FUNCOES = [("vender", "Vender / Receber"), ("pecas", "Peças"), ("estoque", "Estoque"), ("painel", "Painel")]
MENU = {"ok": True, "dados": {"todos": [
    {"id": i, "titulo": t, "icone": "carrinho", "disponivel": True, "fixo": False, "podeFixar": True} for i, t in FUNCOES]}}
AVISOS = {"ok": True, "dados": [{"id": "minimo", "titulo": "Estoque no mínimo", "texto": "4 peças", "funcao": "estoque",
                                  "tela": "TelaEstoque", "botao": "Ver", "tipo": "atencao"}]}

CENA = """
import QtQuick
import QtTest
import rustinho

TestCase {
    id: teste
    name: "BuscaTelas024"
    when: windowShown
    width: 100; height: 100
    property var w: null

    function initTestCase() {
        // A busca de cada tela (R8, BuscasDaTela): recusada, o programa avisa, e o recado empurra a tela que vai ser medida.
        Api.respostas = {menu: MENU, avisos_do_dia: AVISOS,
                         lembranca_ler: () => ({ok: true, dados: {de: "u1", estado: null}}),
                         lembranca_guardar: d => ({ok: true, dados: d.estado === null ? {guardado: false, apagado: true} : {guardado: true}})}
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        Api.esperaTerminou()
        w.estado = {usuario: {id: "u1", nome: "Ana", papel: "gerente", gerente: true}, loja: "Loja", caixa: "Caixa 1"}
    }
    function cleanupTestCase() {
        w.visible = false
        w.destroy()
        Tema.tema = "dely"
        wait(30)
    }

    function luz(c) {
        const canal = v => v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
        return 0.2126 * canal(c.r) + 0.7152 * canal(c.g) + 0.0722 * canal(c.b)
    }
    function razao(a, b) { const x = luz(a) + 0.05, y = luz(b) + 0.05; return Math.max(x, y) / Math.min(x, y) }
    // Os itens à vista que passam em `serve`, com o pedaço da janela em que aparecem (o que as áreas que rolam cortam).
    function achar(item, serve, area, lista) {
        if (!item.visible || item.opacity === 0)
            return lista
        const p = item.mapToItem(null, 0, 0)
        if (item.clip)
            area = {x: Math.max(area.x, p.x), y: Math.max(area.y, p.y),
                    fimX: Math.min(area.fimX, p.x + item.width), fimY: Math.min(area.fimY, p.y + item.height)}
        if (serve(item) && item.width > 40 && item.height > 24)
            lista.push({item: item, x: p.x, y: p.y, fimX: p.x + item.width, fimY: p.y + item.height, area: area})
        for (const f of item.children)
            achar(f, serve, area, lista)
        return lista
    }
    function foto() {
        const q = Qt.createQmlObject("import QtQuick; Item { anchors.fill: parent }", w.contentItem)
        const f = grabImage(q)
        q.destroy()
        return f
    }

    // Onde estão os brilhos e os cartões.
    function medir() {
        const area = {x: 0, y: 0, fimX: w.width, fimY: w.height}
        return {brilhos: achar(w.contentItem, i => i.source !== undefined && String(i.source).indexOf("brilho-busca-") >= 0, area, []),
                cartoes: achar(w.contentItem, i => i.focoDoCartao !== undefined, area, [])}
    }
    function lugares(m) { return m.brilhos.concat(m.cartoes).map(c => [c.x, c.y, c.fimX, c.fimY, c.area.y, c.area.fimY].map(Math.round).join()).join(";") }
    // Com a tela ainda se arrumando (computador ocupado), a medida aponta para onde o cartão já não está: espera ela parar.
    function medirParada() {
        let antes = "", iguais = 0
        for (let i = 0; i < 120; ++i) {
            const m = medir(), agora = lugares(m)
            iguais = agora === antes ? iguais + 1 : 0
            if (iguais === 4)
                return m
            antes = agora
            wait(40)
        }
        fail("a tela não parou de se mexer")
    }

    readonly property var telas: ["TelaInicio", "TelaVender", "TelaPecas", "TelaPessoas", "TelaOrcamentos", "TelaTrocas", "TelaCompras",
                                  "TelaReceber", "TelaEtiquetas", "TelaOrdens", "TelaFinanceiro#pagar", "TelaFinanceiro#cheques",
                                  "TelaEstoque#comprar", "TelaEstoque#encomendas", "TelaEstoque#vendidos", "TelaEstoque#parados",
                                  "TelaPainel#pecas"]
    function test_brilho_longe_dos_cartoes_data() {
        const casos = []
        for (const m of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"])
            for (const t of telas)
                casos.push({tag: m + " " + t, modo: m, tela: t})
        return casos
    }
    function test_brilho_longe_dos_cartoes(d) {
        Tema.tema = d.modo
        const ruins = [], [nome, secao] = d.tela.split("#")
        let buscas = 0
        for (const [largura, altura] of [[1366, 768], [400, 800]]) {
            w.width = largura
            w.height = altura
            w.trocarPara(nome, secao ? {secao: secao} : {})
            passar(350)
            const barras = medirParada().brilhos
            buscas += barras.length
            for (const foco of [false, true]) {
                if (foco && barras.length > 0) {
                    let entrada = barras[0].item
                    while (entrada && entrada.focar === undefined)
                        entrada = entrada.parent
                    verify(entrada !== null, "a barra de busca não recebe o foco")
                    entrada.focar()
                } else {
                    w.contentItem.forceActiveFocus()
                }
                passar(250)
                let medida, com, sem
                // As duas fotos valem só se nada saiu do lugar entre uma e outra.
                for (let vez = 0; ; ++vez) {
                    verify(vez < 5, "a tela se mexe entre as fotos")
                    medida = medirParada()
                    const brilhos = medida.brilhos
                    com = foto()
                    brilhos.forEach(b => b.item.opacity = 0)
                    wait(30)
                    sem = foto()
                    brilhos.forEach(b => b.item.opacity = Qt.binding(() => foco ? 0.85 : 0.45))
                    if (lugares(medir()) === lugares(medida))
                        break
                }
                for (const c of medida.cartoes) {
                    const x0 = Math.round(c.x), y0 = Math.round(c.y), x1 = Math.round(c.fimX), y1 = Math.round(c.fimY)
                    const lados = {
                        alto: [c.y >= c.area.y, t => [x0 + (x1 - x0) * t, y0 - 1], t => [x0 + (x1 - x0) * t, y0 + 4]],
                        baixo: [c.fimY <= c.area.fimY, t => [x0 + (x1 - x0) * t, y1], t => [x0 + (x1 - x0) * t, y1 - 5]],
                        esquerda: [c.x >= c.area.x, t => [x0 - 1, y0 + (y1 - y0) * t], t => [x0 + 4, y0 + (y1 - y0) * t]],
                        direita: [c.fimX <= c.area.fimX, t => [x1, y0 + (y1 - y0) * t], t => [x1 - 5, y0 + (y1 - y0) * t]]}
                    for (const n in lados) {
                        const [aVista, fora, dentro] = lados[n]
                        if (!aVista)
                            continue
                        for (const t of [0.15, 0.3, 0.5, 0.7, 0.85]) {
                            const a = fora(t).map(Math.floor), b = dentro(t).map(Math.floor)
                            // Com o abismo aberto, a tela (e a foto dela) é mais baixa que a janela.
                            if (a[0] < 0 || a[1] < 0 || a[0] >= com.width || a[1] >= com.height || b[1] < 0 || b[1] >= com.height)
                                continue
                            const r = razao(com.pixel(a[0], a[1]), com.pixel(b[0], b[1])), s = razao(sem.pixel(a[0], a[1]), sem.pixel(b[0], b[1]))
                            if (Math.abs(r - s) > 0.03 && r < 1.2) {
                                ruins.push(largura + (foco ? " com foco " : " ") + [x0, y0, x1 - x0, y1 - y0] + " " + n + " " + r.toFixed(2) + ", sem o brilho " + s.toFixed(2))
                                break
                            }
                        }
                    }
                }
            }
        }
        verify(buscas > 0, "a tela não tem barra de busca")
        compare(ruins.join("; "), "", "o brilho da busca encosta num cartão")
    }
}
""".replace("MENU", json.dumps(MENU, ensure_ascii=False)).replace("AVISOS", json.dumps(AVISOS, ensure_ascii=False))

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(bancada.rodar(raiz, CENA, api=API, casos=["BuscaTelas024::" + c for c in sys.argv[2:]], tempo=900))
