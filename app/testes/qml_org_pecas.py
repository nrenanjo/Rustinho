#!/usr/bin/env python3
"""Dev4. Lista de Peças, filtros e escolha de peça. Dados inventados, Main e tela partida reais."""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada
import partida_real
import qml_023_faixas as faixas

CENA = faixas.CENA[:faixas.CENA.index("    // ================================================================== Peças")].replace(
    'name: "Faixas023"', 'name: "OrgPecas"') + r"""
    property var lembradas: ({})
    property int contagens: 0
    property int quantidade: 1800
    property int versao: 1
    property var ultima: null
    function montar() {
        zerarCompras()
        xmlEsperando = 2
        lembradas = {}
        contagens = 0
        quantidade = 1800
        versao = 1
        const r = Object.assign({}, Api.respostas)
        r.lembranca_ler = p => Api.lerLembranca(p, w.estado, lembradas[p.tela] || null)
        r.lembranca_guardar = p => {
            const resposta = Api.guardarLembranca(p, w.estado)
            if (resposta.ok) lembradas[p.tela] = p.estado
            return resposta
        }
        r.produtos_buscar = d => {
            if (d.contadores) {
                contagens++
                return ok({precoManual: 12, noMinimo: d.inativas ? 39 : 37, semEstoque: 8 + versao, versao: versao})
            }
            ultima = d
            const o = d.organizacao || {}, termo = (d.texto || "").toLowerCase()
            const nomes = ["Pastilha de freio dianteira", "Filtro de óleo", "Óleo diesel 15W40", "Amortecedor dianteiro",
                           "Correia do alternador", "Filtro de ar", "Rolamento de roda", "Jogo de lonas", "Válvula de descarga", "Retentor do cubo"]
            const marca = ["Fras-le", "Tecfil", "Mobil", "Cofap", "Gates", "Mann", "SKF", "Fras-le", "Wabco", "Sabó"]
            const n = termo === "xxy" ? 0 : termo === "fora" && o.noMinimo ? 0 : termo === "pastilha scania" ? 2 : termo ? 3 : o.noMinimo && o.semEstoque ? 46 : quantidade
            const de = d.deslocamento || 0, ate = Math.min(n, de + d.limite)
            const itens = []
            for (let i = de; i < ate; ++i) {
                const compras = o.noMinimo && o.semEstoque
                const k = compras ? [3,4,6,3,6,4][i % 6] : i % nomes.length, saldo = [18,26,12,4,3,34,0,15,7,21][k]
                const p = resumo("p" + i, termo === "pastilha scania" && i === 1 ? "Pastilha de freio traseira" : nomes[k])
                Object.assign(p, {codigoFornecedor: ["FR-0142","PH-108","MO-87","AM-219","G-0193","C-160","SKF-75","FR-884","VB-30","S-25"][k],
                    marca: marca[k], local: ["A-03","B-12","C-06","D-21","A-12","C-03","A-20","B-07","E-01","F-10"][k],
                    estoque: "" + saldo, estoqueValor: saldo * 1000, estoqueBaixo: saldo < 5, unidade: k === 0 ? "JG" : "UN",
                    preco: ["120,00","28,00","46,00","215,00","32,00","36,00","89,90","238,70","345,00","24,00"][k],
                    precoManual: k === 0 || k === 6, oferta: k === 4, aplicacoes: i < 3 ? "Scania 124" : ""})
                if (["dia","entrada","ambos"].includes(o.ordem)) {
                    p.bloco = i < 3 ? (o.ordem === "entrada" ? "XML nº 4521 · Bosch · 30/12/26" : "Hoje") : "Ontem"
                    p.entrada = i < 2 && o.ordem === "ambos" ? "XML nº 4521 · Bosch" : ""
                }
                itens.push(p)
            }
            return ok({itens:itens, total:quantidade, totalFiltrado:n, foraDosFiltros:termo === "fora" && !n ? 3 : 0,
                       lidas:ate, continuar:"" + ate, temMais:ate < n})
        }
        Api.respostas = r
    }
    function tamanhos() {
        return ["dely", "dely_noite", "cerejeira", "cerejeira_noite"].map(t => ({tema:t,l:1366,a:768,tag:t+"_1366x768"}))
            .concat([[1920,1080],[1024,600],[400,800]].map(t => ({tema:"cerejeira",l:t[0],a:t[1],tag:"cerejeira_"+t.join("x")})))
    }
    function abrirLista(d) {
        montar()
        tamanho(d.l, d.a)
        Tema.tema = d.tema
        ir("TelaPecas")
        tryVerify(() => tela.buscou)
        wait(100)
    }
    function naTela(nome) { return todos(tela, i => i.objectName === nome && i.visible)[0] }
    function botao(texto) { return todos(tela, i => i.text === texto && i.clicked !== undefined && i.visible)[0] }
    function botoesSemCorte(raiz) {
        const botoes = todos(raiz, i => i.visible && i.tipo !== undefined && i.clicked !== undefined && i.text)
        for (const b of botoes) {
            const p = b.mapToItem(null,0,0)
            verify(p.x >= 0 && p.x + b.width <= w.width + 1 && p.y >= 0 && p.y + b.height <= w.height + 1, "Fora: " + b.text)
            nadaCortado(b)
        }
        semSobrepor(botoes)
    }
    function conferirQuadro(l) {
        verify(l.width > 0 && l.height >= Tema.medida.linha)
        const linha = l.currentItem
        verify(linha && linha.nomeDaLinha && linha.nomeDaLinha.includes("FR-0142") && linha.nomeDaLinha.includes("120,00"))
        verify(linha.nomeDaLinha.includes("preço mudado à mão"))
        verify(findChild(l, "traveDaLista").visible)
        for (let i = 0; i < Math.min(l.count, 10); i++) {
            const a = l.itemAtIndex(i)
            if (!a) continue
            const textos = todos(a, t => t.visible && t.paintedWidth !== undefined && t.text)
            semSobrepor(textos)
            for (const t of textos) {
                const p = t.mapToItem(a,0,0)
                verify(!t.truncated && p.x >= -0.5 && p.x + t.width <= a.width + 0.5 && p.y >= -0.5 && p.y+t.height <= a.height+0.5, "Corte: " + t.text)
            }
        }
    }
    function test_lista_data() { return tamanhos() }
    function test_lista(d) {
        abrirLista(d)
        const l = lista("listaDePecas")
        foto("lista_" + d.tag)
        verify(naTela("olho"), "FALTA_OLHO")
        verify(aTela().includes("1.800 peças cadastradas"))
        verify(naTela("botaoPendenciasXml").text.includes("2 pendências XML"))
        verify(botao("Etiquetas") && botao("Nova peça") && botao("Importar XML"))
        verify(naTela("campoBuscaPecas").width >= l.width - 1)
        if (d.l >= 760) {
            verify(aTela().includes("Peça e marca") && aTela().includes("Cód. forn."))
            compare(l.currentItem.height, Tema.medida.linha)
            verify(l.y + l.mapToItem(null,0,0).y >= naTela("campoBuscaPecas").mapToItem(null,0,0).y)
        }
        if (d.l === 1366) verify(l.height >= 8 * Tema.medida.linha)
        botoesSemCorte(tela)
        conferirQuadro(l)
    }
    function test_busca_data() { return tamanhos() }
    function test_busca(d) {
        abrirLista(d)
        digitar("scania 124")
        tryCompare(tela,"textoDaLista","scania 124")
        foto("busca_" + d.tag)
        verify(aTela().includes("3 resultados"), "FALTA_CONTAGEM")
        compare(contagens, 1)
        botoesSemCorte(tela)
        conferirQuadro(lista("listaDePecas"))
    }
    function test_teclado() {
        abrirLista(tamanhos()[0])
        const l = lista("listaDePecas")
        keyClick(Qt.Key_PageDown); compare(l.currentIndex, 8)
        keyClick(Qt.Key_PageUp); compare(l.currentIndex, 0)
        keyClick(Qt.Key_Down); compare(l.currentIndex, 1)
        keyClick(Qt.Key_Up); compare(l.currentIndex, 0)
        digitar("1234")
        keyClick(Qt.Key_Return)
        verify(!abriu())
        tryCompare(tela,"textoDaLista","1234")
        compare(w.activeFocusItem.selectedText,"1234")
        keyClick(Qt.Key_Tab)
        tryVerify(() => naTela("botaoPendenciasXml").activeFocus)
        keyClick(Qt.Key_Tab)
        tryVerify(() => botao("Mostrar inativas").activeFocus)
        keyClick(Qt.Key_Space)
        verify(ultima.inativas && botao("↓ No mínimo · 39"))
        keyClick(Qt.Key_Right); keyClick(Qt.Key_Space)
        verify(ultima.organizacao.precoManual)
        keyClick(Qt.Key_Right); keyClick(Qt.Key_Space)
        keyClick(Qt.Key_Right); keyClick(Qt.Key_Space)
        verify(ultima.organizacao.semEstoque && ultima.organizacao.noMinimo)
        keyClick(Qt.Key_Tab)
        verify(botao("Modificado/incluso por último").activeFocus, "Tab em " + w.activeFocusItem + " " + w.activeFocusItem.text)
        keyClick(Qt.Key_Right)
        verify(botao("A-Z").activeFocus, "Seta em " + w.activeFocusItem + " " + w.activeFocusItem.text)
        keyClick(Qt.Key_Space)
        compare(ultima.organizacao.ordem, "dia", JSON.stringify(naTela("filtrosPecas").escolhas()))
        keyClick(Qt.Key_Tab)
        const grupo = naTela("agrupamentoPecas")
        tryVerify(() => grupo.activeFocus, 500, "Agrupamento: " + w.activeFocusItem)
        keyClick(Qt.Key_Right)
        compare(grupo.parada, 1)
        keyClick(Qt.Key_Space)
        compare(ultima.organizacao.ordem, "entrada")
        keyClick(Qt.Key_End); keyClick(Qt.Key_Space)
        compare(ultima.organizacao.ordem, "ambos")
        keyClick(Qt.Key_Tab); tryVerify(() => l.activeFocus)
        keyClick(Qt.Key_Tab); tryVerify(() => botao("Limpar filtros").activeFocus)
        keyClick(Qt.Key_Space)
        compare(ultima.texto,"1234")
        compare(ultima.organizacao.ordem,"ambos")
        verify(!ultima.inativas && !ultima.organizacao.precoManual && !ultima.organizacao.noMinimo && !ultima.organizacao.semEstoque)
    }
    function test_lista_continua_e_volta() {
        abrirLista(tamanhos()[0])
        const l = lista("listaDePecas")
        compare(l.count,100)
        for (let i = 2; i <= 18; ++i) {
            l.positionViewAtEnd()
            tryCompare(l,"count",i*100,2000)
        }
        compare(tela.diferentes,1800)
        compare(contagens,1)
        verify(findChild(l,"fimDeListaDePecas"))
        l.currentIndex = 1200
        l.positionViewAtIndex(1200,ListView.Center)
        wait(300)
        // O Qt pode mudar a origem quando a lista é refeita. O que a pessoa vê é a distância a ela.
        const y = l.contentY - l.originY
        const linhaNaTela = l.currentItem.y - l.contentY
        peca("p1200", Object.assign({},fichaVazia, resumo("p1200","Filtro"),{aplicacoes:[],precoAberto:false}))
        keyClick(Qt.Key_Return)
        tryVerify(() => abriu() && !pilha().busy)
        compare(pilha().currentItem.produtoId,"p1200")
        keyClick(Qt.Key_Escape)
        tryVerify(() => !abriu() && !pilha().busy)
        compare(l.currentIndex,1200)
        verify(Math.abs(l.contentY - l.originY - y) < 1, "Posição " + y + " para " + (l.contentY - l.originY))
        verify(Math.abs(l.currentItem.y - l.contentY - linhaNaTela) < 1, "A linha mudou de lugar")
        compare(contagens,2)
    }
    function test_filtros_data() { return tamanhos() }
    function test_filtros(d) {
        abrirLista(d)
        const filtros = naTela("filtrosPecas")
        botao("↓ No mínimo · 37").click()
        botao("○ Sem estoque · 9").click()
        botao("A-Z").click()
        wait(150)
        foto("filtros_" + d.tag)
        botoesSemCorte(tela)
        verify(naTela("agrupamentoPecas"))
        const l = lista("listaDePecas"), limpar = botao("Limpar filtros")
        verify(l.height >= Tema.medida.linha)
        verify(l.y + l.height >= l.parent.height - 1, "BARRA_EMBAIXO")
        verify(l.mapToItem(limpar,0,l.height).y >= limpar.height, "LIMPAR_NAO_FLUTUA")
        compare(ultima.organizacao.ordem, "dia", JSON.stringify(filtros.escolhas()))
        verify(findChild(l,"tituloDoBloco") && findChild(l,"fioDoBloco"), "SEM_BLOCO " + JSON.stringify(l.model.get(0)))
        verify(lembradas.TelaPecas.az && lembradas.TelaPecas.minimo && lembradas.TelaPecas.sem)
        compare(contagens,1)
        ir("TelaPecas")
        compare(ultima.organizacao.ordem, "dia", JSON.stringify(naTela("filtrosPecas").escolhas()))
        verify(ultima.organizacao.noMinimo && ultima.organizacao.semEstoque)
        botao("Modificado/incluso por último").click()
        compare(ultima.organizacao.ordem,"az")
        botao("A-Z").click()
        compare(ultima.organizacao.ordem,"recente")
    }
    function test_fora_e_zero() {
        abrirLista(tamanhos()[0])
        digitar("fora")
        tryCompare(tela,"textoDaLista","fora")
        botao("↓ No mínimo · 37").click()
        tryVerify(() => aTela().includes("Há 3 peças fora dos filtros ligados."))
        const f = naTela("filtrosPecas")
        f.totais = {noMinimo:0,semEstoque:0,precoManual:0}
        verify(botao("↓ No mínimo · 0").enabled && !botao("○ Sem estoque · 0").enabled)
        botao("Limpar filtros").click()
        compare(ultima.texto,"fora")
        compare(lista("listaDePecas").count,3)
        versao++
        tela.contar(true)
        verify(botao("○ Sem estoque · 10"))
    }
    function test_falha_na_busca_nao_abre_a_anterior() {
        abrirLista(tamanhos()[0])
        const l = lista("listaDePecas")
        const consultar = Api.respostas.produtos_buscar
        Api.respostas.produtos_buscar = () => ({ok:false, erro:"Não deu para ler as peças."})
        digitar("filtro")
        tryVerify(() => tela.falhou)
        compare(l.count, 100)
        l.currentItem.abrir()
        verify(!abriu())
        Api.respostas.produtos_buscar = consultar
        tela.novaBusca()
        tryCompare(tela, "textoDaLista", "filtro")
        compare(l.count, 3)
    }
    function test_caminhos_do_topo() {
        abrirLista(tamanhos()[0])
        const antes = Tema.oculto
        keyClick(Qt.Key_F12)
        tryCompare(Tema,"oculto",!antes)
        verify(aTela().includes("R$ 120,00"))
        keyClick(Qt.Key_F11)
        digitar("lona")
        tryCompare(tela,"textoDaLista","lona")
        clicar(naTela("botaoPendenciasXml"))
        tryVerify(() => pilha().currentItem.objectName === "telaPendenciasXml")
        xmlEsperando = 0
        ir("TelaPecas")
        verify(!naTela("botaoPendenciasXml") && !botao("Assistente de XML"))
        clicar(botao("Etiquetas"))
        tryVerify(() => String(pilha().currentItem).includes("TelaEtiquetas"))
    }
    function test_cadastrar_com_busca() {
        abrirLista(tamanhos()[0])
        Api.respostas.produto_novo = ok(Object.assign({}, fichaVazia, resumo("",""), {aplicacoes:[],precoAberto:false}))
        digitar("xxy")
        tryVerify(() => !!botao("Cadastrar “xxy”"))
        clicar(botao("Cadastrar “xxy”"))
        tryVerify(() => abriu() && !pilha().busy)
        compare(pilha().currentItem.coletar().nome,"xxy")
        verify(pilha().currentItem.alterado)
    }
    function test_primeira_e_f2() {
        abrirLista(tamanhos()[0])
        Api.respostas.produto_novo = ok(Object.assign({}, fichaVazia, resumo("",""), {aplicacoes:[],precoAberto:false}))
        quantidade = 0
        tela.buscar()
        tryVerify(() => !!botao("Cadastrar a primeira peça"))
        verify(aTela().includes("Nenhuma peça cadastrada ainda"))
        keyClick(Qt.Key_F2)
        tryVerify(() => abriu() && !pilha().busy)
        compare(pilha().currentItem.produtoId,"")
    }
    property string confirmou: ""
    Component {
        id: escolher
        EscolherPeca {
            onEscolhida: id => confirmou = id
            onNovoServico: confirmou = "novo"
        }
    }
    function escolherUma(d, referencia, termo, props) {
        abrirLista(d)
        confirmou = ""
        const j = createTemporaryObject(escolher, w.contentItem, props || {})
        verify(j)
        j.abrirCom(referencia, termo)
        tryVerify(() => j.opened && w.activeFocusItem && w.activeFocusItem.text === termo, 3000, "Foco na busca")
        wait(300)
        return j
    }
    function botoesDe(j) { return todos(j.contentItem, i => i.visible && i.clicked !== undefined && i.tipo !== undefined) }
    function listaDe(j) { return todos(j.contentItem, i => i instanceof ListView)[0] }
    function test_escolher_data() { return tamanhos() }
    function test_escolher(d) {
        const j = escolherUma(d, "", "pastilha scania"), l = listaDe(j)
        foto("escolher_" + d.tag)
        verify(!findChild(j.contentItem,"nomeNaNota").visible, "REFERENCIA_VAZIA")
        const ajuda = todos(j.contentItem, i => i.text === "Use as setas para escolher e Enter para confirmar." && i.visible)[0]
        verify(ajuda)
        verify(l.y >= 0 && l.mapToItem(ajuda,0,l.height).y <= 0)
        verify(l.height >= l.currentItem.height)
        if (d.l >= 1024) {
            compare(j.width,Tema.medida.janelinhaMaxima)
            verify(findChild(j.contentItem,"cabecalhoDaEscolha").visible)
        }
        conferirQuadro(l)
        botoesSemCorte(j.contentItem)
        compare(l.count,2)
        verify(l.itemAtIndex(1).y + l.itemAtIndex(1).height <= l.contentY + l.height + 1)
        keyClick(Qt.Key_Down); compare(l.currentIndex,1)
        keyClick(Qt.Key_Up); compare(l.currentIndex,0)
        keyClick(Qt.Key_Tab)
        tryVerify(() => l.activeFocus)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        tryCompare(j,"visible",false)
        compare(confirmou,"p1")
    }
    function test_escolher_leitor_e_erro() {
        const j = escolherUma(tamanhos()[0], "SC-124 · Kit completo", "abc"), l = listaDe(j)
        compare(findChild(j.contentItem,"nomeNaNota").text, "Na nota: SC-124 · Kit completo")
        const produto = Api.respostas.produtos_buscar
        Api.respostas.produtos_buscar = () => ({ok:false,erro:"Não deu para consultar a peça."})
        digitar("789123")
        keyClick(Qt.Key_Return)
        compare(confirmou,"")
        compare(l.count,0)
        verify(!botoesDe(j).find(b => b.text === "Usar esta peça").enabled)
        verify(j.erroBusca.includes("consultar a peça"))
        Api.respostas.produtos_buscar = produto
        keyClick(Qt.Key_Return)
        compare(l.count,3)
        compare(confirmou,"")
        digitar("xxy")
        keyClick(Qt.Key_Return)
        compare(l.count,0)
        verify(todos(j.contentItem, i => i.visible && (i.text || "").toString().startsWith("Nenhuma peça encontrada.")).length > 0)
        digitar("xyz")
        keyClick(Qt.Key_Return)
        compare(confirmou,"")
        keyClick(Qt.Key_Return)
        tryCompare(j,"visible",false)
        compare(confirmou,"p0")
    }
    function test_escolher_mais_de_cem() {
        const j = escolherUma(tamanhos()[0], "", ""), l = listaDe(j)
        compare(l.count,100)
        for (let i = 0; i < 13; i++) keyClick(Qt.Key_PageDown)
        tryVerify(() => l.count >= 200)
        compare(l.currentIndex,104)
        compare(new Set(j.itens.map(p => p.id)).size,l.count)
        keyClick(Qt.Key_Return)
        tryCompare(j,"visible",false)
        compare(confirmou,"p104")
    }
    function test_escolher_lembranca() {
        abrirLista(tamanhos()[0])
        confirmou = ""
        const j = createTemporaryObject(escolher, w.contentItem)
        j.abrirPorDescricao("SC-124", "KIT FREIO", "xml1")
        tryVerify(() => j.opened && w.activeFocusItem.text === "kit")
        digitar("lona")
        tryCompare(j,"itensDe","lona")
        keyClick(Qt.Key_Down)
        const chave = "EscolherPeca/xml"
        tryVerify(() => lembradas[chave] && lembradas[chave].id === "p1")
        const estado = lembradas[chave]
        compare(estado.texto,"lona")
        keyClick(Qt.Key_Escape)
        tryCompare(j,"visible",false)
        verify(!lembradas[chave])
        // Repetir a abertura com a lembrança que ficaria no disco depois da queda.
        lembradas[chave] = estado
        j.abrirPorDescricao("SC-124", "KIT FREIO", "xml1")
        tryVerify(() => j.opened && w.activeFocusItem.text === "lona")
        compare(listaDe(j).currentIndex,1)
        compare(confirmou,"")
        j.close()
        tryCompare(j,"visible",false)
        lembradas[chave] = estado
        j.abrirPorDescricao("SC-124", "KIT FREIO", "xml2")
        tryVerify(() => j.opened && w.activeFocusItem.text === "kit")
        compare(listaDe(j).currentIndex,0)
        j.close()
        tryCompare(j,"visible",false)
    }
    function test_escolher_servico_e_comissao() {
        let j = escolherUma(tamanhos()[6], "", "xxy", {paraOrdem:true,titulo:"Qual é a peça ou serviço?"})
        const novo = botoesDe(j).find(b => b.text.includes("serviço"))
        verify(novo)
        botoesSemCorte(j.contentItem)
        novo.click()
        compare(confirmou,"novo")
        tryCompare(j,"visible",false)
        j = escolherUma(tamanhos()[0], "", "abc", {paraComissao:true,titulo:"Escolher peça ou serviço"})
        verify(!findChild(j.contentItem,"nomeNaNota").visible)
        verify(botoesDe(j).find(b => b.text === "Usar este item"))
        keyClick(Qt.Key_Escape)
        tryCompare(j,"visible",false)
        compare(confirmou,"")
    }
}
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    with TemporaryDirectory(prefix="org-pecas-") as pasta:
        os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, pasta)
        sistema = bancada.SISTEMA.replace("QtObject {", "QtObject {\n    signal salvou(int numero, string resposta)\n    function conferir_campo(tipo, texto) { return Number(texto.replace(',', '.')) > 0 }", 1)
        return bancada.rodar(raiz, CENA.replace("FOTOS", '"' + fotos + '"'), api=faixas.API, extras=dict(partida_real.TIPOS, Sistema=sistema),
                             casos=["OrgPecas::" + c for c in sys.argv[2:]], tempo=260)


if __name__ == "__main__":
    sys.exit(main())
