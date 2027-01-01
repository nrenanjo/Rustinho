#!/usr/bin/env python3
"""Revisão de Peças com o Main.
O banco e as continuações reais são medidos em catalogo/busca.rs, testes rev_filtros.
"""
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_org_pecas as autor

CENA = autor.CENA.split("    function test_lista_data()")[0] + r"""
    function ligarEstoques() {
        botao("↓ No mínimo · 37").click()
        botao("○ Sem estoque · 9").click()
    }
    function test_xml() {
        abrirLista(tamanhos()[2])
        const b = naTela("botaoPendenciasXml")
        verify(b.text === "2 pendências XML")
        verify(!["luaFina","info","lua"].includes(b.icone) && findChild(b,"informacaoXml"), "Falta o i em círculo")
    }
    function test_sem_pendencia() {
        montar()
        xmlEsperando = 0
        ir("TelaPecas")
        verify(!naTela("botaoPendenciasXml"))
        // Com zero, nada (dono, 30/12): o caminho fixo é a pílula "Assistente de XML" do Início.
        verify(!naTela("assistenteXmlSempre"))
        keyClick(Qt.Key_Tab)
        verify(botao("Mostrar inativas").activeFocus)
    }
    function test_teclado_e_ordem() {
        abrirLista(tamanhos()[2])
        keyClick(Qt.Key_Tab)
        verify(naTela("botaoPendenciasXml").activeFocus)
        keyClick(Qt.Key_Tab)
        verify(botao("Mostrar inativas").activeFocus)
        keyClick(Qt.Key_Space)
        verify(ultima.inativas)
        for (const nome of ["precoManual","noMinimo","semEstoque"]) {
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Space)
            verify(ultima.organizacao[nome])
        }
        keyClick(Qt.Key_Tab)
        keyClick(Qt.Key_Space)
        compare(ultima.organizacao.ordem,"az")
        keyClick(Qt.Key_Right); keyClick(Qt.Key_Space)
        compare(ultima.organizacao.ordem,"recente")
        keyClick(Qt.Key_Space)
        compare(ultima.organizacao.ordem,"dia")
        keyClick(Qt.Key_Tab)
        keyClick(Qt.Key_Right); keyClick(Qt.Key_Space)
        compare(ultima.organizacao.ordem,"entrada")
        keyClick(Qt.Key_Right); keyClick(Qt.Key_Space)
        compare(ultima.organizacao.ordem,"ambos")
        keyClick(Qt.Key_Tab); keyClick(Qt.Key_Tab)
        tryVerify(() => naTela("limparFiltros").activeFocus)
        keyClick(Qt.Key_Space)
        verify(!naTela("filtrosPecas").ligados)
        compare(ultima.organizacao.ordem,"ambos")
    }
    function test_icones() {
        abrirLista(tamanhos()[2])
        ligarEstoques()
        wait(150)
        foto("compras")
        const l = lista("listaDePecas")
        verify(l.itemAtIndex(0).minimo && l.itemAtIndex(2).zerou)
        verify(l.itemAtIndex(2).nomeDaLinha.includes("preço mudado à mão"))
        verify(findChild(l.itemAtIndex(0), "trianguloMinimo"), "Falta o triângulo salmão")
        verify(findChild(l.itemAtIndex(2), "circuloZerado"), "Falta o círculo vazado")
        for (const b of [botao("↓ No mínimo · 37"), botao("○ Sem estoque · 9")])
            verify(findChild(b,"sinalFiltro"), "Falta o desenho em " + b.text)
        for (const b of [botao("Preço à mão · 12"), botao("Modificado/incluso por último")])
            verify(b.tamanhoIcone >= 21)
    }
    function test_tamanhos_data() {
        const casos = []
        for (const t of ["cerejeira","cerejeira_noite","dely","dely_noite"])
            for (const [l,a] of [[1366,768],[1024,600],[400,800]])
                casos.push({tema:t,l:l,a:a,tag:t+"_"+l+"x"+a})
        return casos
    }
    function test_tamanhos(d) {
        failOnWarning(/LinhaPeca.qml.*TypeError/)
        abrirLista(d)
        verify(!botao("Limpar filtros") && !naTela("agrupamentoPecas"))
        ligarEstoques()
        botao("A-Z").click()
        const f = naTela("filtrosPecas"), l = lista("listaDePecas")
        tryVerify(() => naTela("agrupamentoPecas") && l.count === 46)
        wait(120)
        foto(d.tag)
        botoesSemCorte(tela)
        nadaCortado(f)
        verify(l.height >= Tema.medida.linha)
        const limpar = naTela("limparFiltros")
        compare(limpar.text,"Limpar filtros")
        // Dono, 30/12/2026: sem barra embaixo. A lista vai até o pé do quadro, e a pílula flutua por cima das linhas.
        const quadro = l.parent
        verify(l.y + l.height >= quadro.height - 1, "BARRA_EMBAIXO " + (quadro.height - l.y - l.height))
        fuzzyCompare(quadro.mapToItem(tela,0,quadro.height).y, tela.height, 1, "VAO_NA_BORDA")
        const cobre = l.mapToItem(limpar,0,l.height).y
        verify(cobre >= limpar.height, "NAO_FLUTUA " + cobre)
        // As setas não deixam a linha atual embaixo dela.
        l.positionViewAtBeginning()
        tela.focarBusca()
        for (let i = 0; i < 12; ++i) {
            keyClick(Qt.Key_Down)
            wait(20)
            tryVerify(() => {
                const c = l.currentItem
                return c && (c.mapToItem(limpar,0,c.height).y <= 0 || c.mapToItem(limpar,0,0).y >= limpar.height)
            }, 3000, "ATUAL_COBERTA " + l.currentIndex)
        }
        l.positionViewAtEnd()
        wait(120)
        foto(d.tag + "_fim")
        const fim = l.itemAtIndex(45)
        verify(fim && fim.mapToItem(limpar,0,fim.height).y <= 0, "Última peça coberta")
        tela.focarBusca()
        digitar("scania")
        tryCompare(tela,"textoDaLista","scania")
        f.totais = {precoManual: 12000, noMinimo: 10237, semEstoque: 9000}
        wait(90)
        botoesSemCorte(tela)
        nadaCortado(f)
        const selo = todos(f, i => i.visible && i.texto === "3 resultados")[0]
        verify(selo)
        semSobrepor([selo].concat(todos(f, i => i.visible && i.tipo && i.clicked && i.text)))
        compare(contagens,1)
    }
    // Poucas peças: a pílula fica fora do quadro, e o quadro não ganha um pé vazio.
    function test_lista_curta() {
        abrirLista(tamanhos()[2])
        ligarEstoques()
        tela.focarBusca()
        digitar("scania")
        tryCompare(tela,"textoDaLista","scania")
        wait(200)
        foto("curta")
        const l = lista("listaDePecas"), limpar = naTela("limparFiltros"), quadro = l.parent
        const fim = l.itemAtIndex(l.count - 1)
        verify(fim && limpar.mapToItem(quadro,0,0).y >= quadro.height, "PILULA_NO_QUADRO")
        verify(quadro.height - fim.mapToItem(quadro,0,fim.height).y <= Tema.margem + 1, "PE_VAZIO")
        limpar.click()
        verify(!naTela("filtrosPecas").ligados)
    }
    function test_pacote() {
        abrirLista(tamanhos()[2])
        botao("A-Z").click()
        wait(120)
        const l = lista("listaDePecas")
        verify(todos(l,i => i.visible && i.text === "Hoje").length)
        verify(todos(l,i => i.visible && i.text === "Ontem").length)
        verify(todos(l,i => i.visible && i.objectName === "fioDoBloco" && i.height === 1).length, "Pacote sem fio")
    }
    function test_limpar_mesmo_sem_resultado() {
        abrirLista(tamanhos()[1])
        digitar("xxy")
        tryCompare(tela,"textoDaLista","xxy")
        botao("↓ No mínimo · 37").click()
        tryVerify(() => !!botao("Cadastrar “xxy”"))
        verify(naTela("limparFiltros"), "Falta limpar sem perder o cadastro")
        botao("Limpar filtros").click()
        compare(ultima.texto,"xxy")
        verify(!ultima.organizacao.noMinimo && !botao("Limpar filtros"))
    }
    function test_f11_da_venda() {
        montar()
        ir("TelaVender")
        const venda = tela
        digitar("lona")
        keyClick(Qt.Key_F11)
        tryVerify(() => pilha().currentItem.objectName === "telaPecas" && !pilha().busy)
        tela = pilha().currentItem
        ligarEstoques()
        verify(ultima.organizacao.noMinimo && ultima.organizacao.semEstoque)
        keyClick(Qt.Key_Escape)
        tryVerify(() => pilha().currentItem === venda && !pilha().busy)
        tryCompare(w.activeFocusItem, "text", "lona")
        keyClick(Qt.Key_F11)
        tryVerify(() => pilha().currentItem.objectName === "telaPecas" && !pilha().busy)
        verify(ultima.organizacao.noMinimo && ultima.organizacao.semEstoque)
    }
    function test_trave_e_volta() {
        abrirLista(tamanhos()[2])
        ligarEstoques()
        botao("A-Z").click()
        const l = lista("listaDePecas")
        tela.focarBusca()
        digitar("scania")
        tryCompare(tela,"textoDaLista","scania")
        wait(450)
        const alvo = l.itemAtIndex(2)
        mouseMove(l.itemAtIndex(0), 40, 20)
        mouseMove(alvo, 50, 20)
        tryCompare(l, "currentIndex", 2)
        keyClick(Qt.Key_Up)
        compare(l.currentIndex,1)
        verify(findChild(l,"traveDaLista").visible)
        for (const x of [-1, 5, l.width / 2, l.width - 28]) {
            const p = l.model.get(1)
            peca(p.id, Object.assign({}, fichaVazia, resumo(p.id,p.nome),{aplicacoes:[],precoAberto:false}))
            if (x < 0) keyClick(Qt.Key_Return)
            else clicarOndeVe(l.itemAtIndex(1),x,20)
            tryVerify(() => abriu() && !pilha().busy)
            compare(pilha().currentItem.produtoId,"p1")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !abriu() && !pilha().busy)
            compare(l.currentIndex,1)
            compare(ultima.organizacao.ordem,"dia")
            verify(ultima.organizacao.noMinimo && ultima.organizacao.semEstoque)
            compare(w.activeFocusItem.selectedText,"scania")
            wait(450)
        }
    }
    function test_rolagem_nao_espera_o_banco() {
        abrirLista(tamanhos()[2])
        const l = lista("listaDePecas")
        Api.reterParte = true
        try {
            l.positionViewAtEnd()
            tryVerify(() => Api.parte || l.count > 100)
            compare(l.count, 100, "A continuação parou a janela para ler o banco")
            verify(tela.carregando)
            const antiga = Api.parte
            ligarEstoques()
            antiga()
            compare(l.count,46,"A página antiga invadiu o filtro novo")
            verify(!tela.carregando)
        } finally { Api.reterParte = false; Api.parte = null }
    }
    function test_mostrar_inativas_nao_para_a_janela_para_contar() {
        abrirLista(tamanhos()[2])
        Api.reterParte = true
        try {
            botao("Mostrar inativas").click()
            compare(contagens, 1, "Contou o estoque inteiro na janela")
            verify(ultima.inativas && Api.parte)
            Api.parte()
            verify(botao("↓ No mínimo · 39"))
        } finally { Api.reterParte = false; Api.parte = null }
    }
    function test_teclado_na_virada_da_parte_data() {
        return [{tag:"busca",linha:false},{tag:"linha",linha:true}]
    }
    function test_teclado_na_virada_da_parte(d) {
        abrirLista(tamanhos()[2])
        const l = lista("listaDePecas")
        Api.reterParte = true
        try {
            l.currentIndex = 99
            tryVerify(() => !!Api.parte)
            if (d.linha) l.currentItem.forceActiveFocus()
            keyClick(Qt.Key_Down)
            Api.parte()
            compare(l.currentIndex,100,"A seta ficou na página anterior")
            l.currentIndex = 197
            tryVerify(() => tela.carregando)
            keyClick(Qt.Key_PageDown)
            Api.parte()
            compare(l.currentIndex,205)
            l.currentIndex = 299
            tryVerify(() => tela.carregando)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Up)
            Api.parte()
            compare(l.currentIndex,298,"A resposta tirou a trave da linha escolhida")
        } finally { Api.reterParte = false; Api.parte = null }
    }
    function test_setas_nos_extremos() {
        abrirLista(tamanhos()[2])
        ligarEstoques()
        const l = lista("listaDePecas")
        keyClick(Qt.Key_Up)
        compare(l.currentIndex,0)
        l.currentIndex = 45
        l.currentItem.forceActiveFocus()
        keyClick(Qt.Key_Down)
        compare(l.currentIndex,45)
    }
    function test_reaproveita_linhas_ao_rolar() {
        abrirLista(tamanhos()[2])
        const l = lista("listaDePecas")
        const primeiras = Array.from({length:8}, (_,i) => l.itemAtIndex(i+1)).filter(x => x)
        let reaproveitou = false
        for (const n of [12,24,36,48,60]) {
            l.positionViewAtIndex(n,ListView.Beginning)
            wait(90)
            for (let i=n; i<n+6; ++i) {
                const linha = l.itemAtIndex(i)
                verify(!!linha)
                compare(linha.item.id,"p"+i)
                compare(linha.codigoFornecedorExibido,l.model.get(i).codigoFornecedor)
                reaproveitou = reaproveitou || primeiras.includes(linha)
            }
        }
        verify(reaproveitou, "Remontou as linhas do zero em toda a rolagem")
    }
    function test_rolagem_data() { return [{tag:"1800",n:1800},{tag:"20000",n:20000}] }
    function test_rolagem(d) {
        montar()
        quantidade = d.n
        ir("TelaPecas")
        const l = lista("listaDePecas"), b = botao("↓ No mínimo · 37")
        wait(300)
        const quadros = []
        function quadro() { quadros.push(Date.now()) }
        w.frameSwapped.connect(quadro)
        try {
            const inicio = Date.now()
            b.click()
            l.forceLayout()
            tryVerify(() => quadros.length > 0)
            const filtro = quadros[0] - inicio
            wait(250)
            quadros.length = 0
            l.positionViewAtIndex(55,ListView.Beginning)
            wait(100)
            quadros.length = 0
            l.flick(0,-5400)
            tryVerify(() => l.moving)
            tryVerify(() => !l.moving,8000)
            const tempos = quadros.slice(1).map((x,i) => x-quadros[i]).sort((a,b) => a-b)
            console.info("MEDIDA",d.n,"filtro",filtro,"ms, quadros",tempos.length,
                         "p95",tempos[Math.ceil(tempos.length*.95)-1],"máx",tempos[tempos.length-1],"ms, linhas",l.count)
            verify(tempos.length > 10 && l.contentY > l.originY && l.count >= 200)
        } finally { w.frameSwapped.disconnect(quadro) }
    }
}
"""

if __name__ == "__main__":
    autor.faixas.API = autor.faixas.API.replace("    function consultar(canal, cmd, dados, depois) {", """
    property bool reterParte: false
    property var parte: null
    function consultar(canal, cmd, dados, depois) {
        if (reterParte && cmd === "produtos_buscar" && (dados.contadores || dados.deslocamento > 0)) {
            parte = () => depois(responder(cmd, dados))
            return
        }""")
    autor.CENA = CENA
    sys.exit(autor.main())
