#!/usr/bin/env python3
"""024 T063. O cartão nas telas de verdade: a 1 px da borda, nos quatro lados, 1,20:1 ou mais (01 §10.3, RF-09).

Abre a janela do Rustinho com o núcleo de mentira, passa pelas telas nos quatro modos e mede, na foto, cada cartão em
destaque: o que está em volta dele é o papel de parede, um cartão vizinho ou a beirada de uma área que rola. Mede também
as alturas dos cartões de número, que são iguais na mesma linha, em janela larga e estreita.

Abre também os avisos de uma linha (a venda e o orçamento cancelados, o orçamento vencido, a devolução de uma venda
cancelada), de 40 a 46 de altura: a imagem da sombra de cada cartão cabe nele, sem as bordas de cima e de baixo (ou da
esquerda e da direita) passarem uma por cima da outra, o que parte a sombra num degrau seco.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_cartao_telas.py [raiz] [caso...]
"""
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

FUNCOES = [("vender", "Vender / Receber"), ("pecas", "Peças"), ("orcamentos", "Orçamentos"), ("caixa", "Caixa"),
           ("trocas", "Trocas e devoluções"), ("clientes", "Clientes"), ("estoque", "Estoque"), ("financeiro", "Financeiro"),
           ("painel", "Painel"), ("configuracoes", "Configurações")]
MENU = {"ok": True, "dados": {"todos": [
    {"id": i, "titulo": t, "icone": "carrinho", "disponivel": True, "fixo": False, "podeFixar": True} for i, t in FUNCOES]}}
AVISOS = {"ok": True, "dados": [{"id": "minimo", "titulo": "Estoque no mínimo", "texto": "4 peças", "funcao": "estoque",
                                  "tela": "TelaEstoque", "botao": "Ver", "tipo": "atencao"}]}
PECA = {"vendaItemId": "1", "descricao": "Pastilha de freio dianteira", "codigo": "PF-220", "vendido": "2", "unidade": "un",
        "devolvido": "", "valorUnitario": "92,45", "pode": "2"}
DEVOLUCAO = {"ok": True, "dados": {"numero": "118", "situacao": "cancelada", "crediarioAberto": "0,00", "quando": "20/12/2026 10:12",
                                   "caixa": "Caixa 1", "cliente": "", "total": "184,90", "itens": [PECA]}}
VENDA = {"tipo": "venda", "numero": "118", "cliente": "", "clienteId": "", "criadoEm": "2026-12-20T10:12:00", "caixa": "Caixa 1",
         "vendedor": "Ana", "validade": "", "vencido": False, "motivoCancelamento": "", "observacoes": "",
         "itens": [{"codigo": "PF-220", "descricao": "Pastilha de freio dianteira", "quantidade": "2", "unidade": "un",
                    "preco": "92,45", "desconto": "0,00", "total": "184,90"}],
         "pagamentos": [{"nome": "Dinheiro", "valor": "184,90"}], "parcelas": [], "cheques": [],
         "subtotal": "184,90", "desconto": "0,00", "total": "184,90", "troco": "0,00"}
# O que muda na venda de mentira, pelo número que a tela pede.
VENDAS = {"cancelada": {"situacao": "cancelada"},
          "orcamento": {"tipo": "orcamento", "situacao": "cancelado", "validade": "27/12/2026", "pagamentos": []},
          "vencido": {"tipo": "orcamento", "situacao": "aberto", "vencido": True, "validade": "19/12/2026", "pagamentos": []},
          "vendido": {"tipo": "orcamento", "situacao": "vendido", "validade": "27/12/2026", "pagamentos": []}}

CENA = """
import QtQuick
import QtTest
import rustinho

TestCase {
    id: teste
    name: "CartaoTelas024"
    when: windowShown
    width: 100; height: 100
    property var w: null

    function initTestCase() {
        Api.respostas = {menu: MENU, avisos_do_dia: AVISOS, devolucao_venda: DEVOLUCAO, devolucao_calcular: {ok: true, dados: null},
                         venda_abrir: d => ({ok: true, dados: Object.assign({}, VENDA, VENDAS[d.id])})}
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        Api.esperaTerminou()
        // A medida é a da tela inteira: o aviso que o núcleo de mentira provoca sai no cartão, sem abrir o vão (023).
        w.abismoLigado = false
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
    // "Tela#secao" abre a seção; "Tela@id", a venda de mentira com esse número.
    function abrir(tela, largura, altura) {
        w.width = largura
        w.height = altura
        const [nome, secao] = tela.split("#"), [nomeDaTela, venda] = nome.split("@")
        // O cartão Total da venda está na segunda aba.
        w.trocarPara(nomeDaTela, secao ? {secao: secao} : nomeDaTela === "TelaVenda" ? {vendaId: venda, parte: "total"}
                    : venda ? {vendaId: venda} : {})
        passar(350)
    }
    function naJanela() { return {x: 0, y: 0, fimX: w.width, fimY: w.height} }
    function foto() {
        const q = Qt.createQmlObject("import QtQuick; Item { anchors.fill: parent }", w.contentItem)
        const f = grabImage(q)
        q.destroy()
        return f
    }

    // O Início não tem mais cartão em destaque: os avisos dele são pílulas do abismo (023).
    readonly property var telas: ["TelaReceber", "TelaFinanceiro#pagar", "TelaFinanceiro#cheques", "TelaFinanceiro#fluxo",
                                  "TelaEstoque#comprar", "TelaEstoque#encomendas", "TelaEstoque#parados", "TelaPainel",
                                  "TelaPainel#fornecedores", "TelaDevolucao@cancelada", "TelaVenda@cancelada", "TelaVenda@orcamento",
                                  "TelaVenda@vencido"]
    function test_quatro_lados_data() {
        const casos = []
        for (const m of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"])
            // Receber, Financeiro e Estoque não têm mais cartão em destaque (PDF de 19/12): as listas moram no QuadroDaLoja.
            for (const t of telas.filter(t => !/^Tela(Receber|Financeiro|Estoque)/.test(t)))
                casos.push({tag: m + " " + t, modo: m, tela: t})
        return casos
    }
    function test_quatro_lados(d) {
        Tema.tema = d.modo
        abrir(d.tela, 1366, 768)
        // O brilho da busca com o foco chega ao cartão de baixo; aqui a medida é a do papel de parede.
        w.contentItem.forceActiveFocus()
        passar(250)
        const f = foto(), ruins = []
        const pasta = @PASTA@
        if (pasta && d.tela === "TelaPainel") f.save(pasta + "/" + d.modo + "_painel.png")
        const cartoes = achar(w.contentItem, i => i.focoDoCartao !== undefined && Qt.colorEqual(i.color, Tema.cartaoDestaque), naJanela(), [])
        verify(cartoes.length > 0, "nenhum cartão em destaque")
        for (const c of cartoes) {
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
                // Nos três pontos do meio do lado, não em um só. Perto do canto a sombra se apaga, como em todo cartão.
                let menor = 99
                for (const t of [0.4, 0.5, 0.6]) {
                    const a = fora(t).map(Math.floor), b = dentro(t).map(Math.floor)
                    menor = Math.min(menor, razao(f.pixel(a[0], a[1]), f.pixel(b[0], b[1])))
                }
                if (!(menor >= 1.2))
                    ruins.push((c.item.rotulo || c.item.titulo || "cartão") + " " + [x0, y0, x1 - x0, y1 - y0] + " " + n + " " + menor.toFixed(2))
            }
        }
        compare(ruins.join("; "), "", "o cartão em destaque some")
    }

    // A imagem da sombra de cada cartão à vista cabe nele: as bordas de 9 partes não passam uma por cima da outra.
    function test_sombra_inteira_data() {
        const casos = []
        for (const m of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"])
            for (const t of telas.concat(["TelaVenda@vendido"]))
                for (const [l, a] of [[1366, 768], [400, 800]])
                    casos.push({tag: m + " " + t + " " + l + "x" + a, modo: m, tela: t, l: l, a: a})
        return casos
    }
    function test_sombra_inteira(d) {
        Tema.tema = d.modo
        abrir(d.tela, d.l, d.a)
        const sombras = achar(w.contentItem, i => i.border !== undefined && String(i.source).indexOf("sombra-") >= 0, naJanela(), [])
        verify(sombras.length > 0, "nenhuma sombra")
        const ruins = []
        for (const s of sombras) {
            const b = s.item.border, c = s.item.parent
            if (b.top + b.bottom > s.item.height || b.left + b.right > s.item.width)
                ruins.push("cartão " + Math.round(c.width) + "x" + Math.round(c.height) + ": bordas " + [b.left, b.right, b.top, b.bottom]
                           + " numa sombra de " + Math.round(s.item.width) + "x" + Math.round(s.item.height))
        }
        compare(ruins.join("; "), "", "a sombra do cartão se parte")
        // O aviso apareceu, baixo como nas telas de verdade: uma linha na janela larga, até duas no celular.
        if (d.tela.startsWith("TelaVenda@")) {
            // A situação da ficha passou a ser um selo, ao lado das abas ou abaixo delas.
            const avisos = achar(w.contentItem, i => i.ehAviso === true, naJanela(), [])
            verify(avisos.some(a => a.y >= a.area.y && a.fimY <= a.area.fimY && a.item.height < (d.l > 1000 ? 60 : 90)),
                   "o aviso da venda não está inteiro à vista")
        } else if (d.tela.indexOf("@") >= 0)
            verify(sombras.some(s => s.item.parent.height >= 36 && s.item.parent.height < (d.l > 1000 ? 60 : 90)),
                   "o aviso de uma linha não apareceu: " + sombras.map(s => Math.round(s.item.parent.height)))
    }

    function test_alturas_data() {
        const casos = []
        for (const t of ["TelaFinanceiro#pagar", "TelaFinanceiro#cheques", "TelaFinanceiro#fluxo", "TelaEstoque#comprar", "TelaEstoque#vendidos",
                         "TelaEstoque#encomendas", "TelaEstoque#parados", "TelaPainel", "TelaPainel#clientes", "TelaPainel#fornecedores", "TelaPainel#pagamentos"])
            for (const [l, a] of [[1920, 1080], [1366, 768], [1024, 600], [400, 800]])
                casos.push({tag: t + " " + l + "x" + a, tela: t, l: l, a: a})
        return casos
    }
    function test_alturas(d) {
        abrir(d.tela, d.l, d.a)
        const linhas = {}, ruins = []
        const cartoes = achar(w.contentItem, i => i.alturaPropria !== undefined, naJanela(), [])
        verify(cartoes.length > 1, "nenhum cartão de número")
        for (const c of cartoes) {
            const k = Math.round(c.y)
            linhas[k] = linhas[k] || []
            linhas[k].push(c)
        }
        for (const k in linhas) {
            const alturas = linhas[k].map(c => c.item.height), maior = Math.max(...linhas[k].map(c => c.item.alturaPropria))
            if (Math.max(...alturas) - Math.min(...alturas) > 0.5)
                ruins.push("alturas " + alturas + " em " + linhas[k].map(c => c.item.rotulo))
            // A sobra da tela não estica os cartões.
            if (Math.max(...alturas) > Math.max(...cartoes.map(c => c.item.alturaPropria)) + 0.5 || Math.min(...alturas) < maior - 0.5)
                ruins.push("altura " + alturas + " e o conteúdo pede " + maior)
        }
        compare(ruins.join("; "), "", "cartões da mesma linha")
        // Duas linhas desencontradas por poucos píxeis também são a mesma linha, desalinhada.
        const altos = Object.keys(linhas).map(Number).sort((a, b) => a - b)
        for (let i = 1; i < altos.length; ++i)
            verify(altos[i] - altos[i - 1] > 40, "cartões desalinhados: " + altos)
    }
}
""".replace("MENU", json.dumps(MENU, ensure_ascii=False)).replace("AVISOS", json.dumps(AVISOS, ensure_ascii=False)) \
    .replace("DEVOLUCAO", json.dumps(DEVOLUCAO, ensure_ascii=False)).replace("VENDAS", json.dumps(VENDAS, ensure_ascii=False)) \
    .replace("VENDA,", json.dumps(VENDA, ensure_ascii=False) + ",")

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    cena = CENA.replace("@PASTA@", json.dumps(os.environ.get("RUSTINHO_CAPTURAS", "")))
    api = bancada.API.replace("QtObject {", "QtObject {\n    signal conferirConsultas()", 1)
    sistema = bancada.SISTEMA.replace("QtObject {", "QtObject {\n    signal salvou(int numero, string resposta)", 1)
    raise SystemExit(bancada.rodar(raiz, cena, api=api, extras={"Sistema": sistema},
                                  casos=["CartaoTelas024::" + c for c in sys.argv[2:]], tempo=900))
