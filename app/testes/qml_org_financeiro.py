#!/usr/bin/env python3
"""Dev4. Cenas do balcão com o Main real, sem loja. FOTOS_ORG escolhe a pasta das capturas."""
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from qml_024_cortes import API, DADOS, bancada, cena
from qml_024_topo import AJUDAS

for i, p in enumerate(DADOS["comprar"]):
    p.update(minimo="4", observacao="mínimo 4", fornecedor="União Rolamentos", sugerido="8", estoque="2")
for i, p in enumerate(DADOS["parados"]):
    p.update(custoUnitario="102,76", dataUltimaVenda=p["ultimaVenda"])
for i, p in enumerate(DADOS["vendidos"]):
    p.update(codigo=f"02{i:02d}")

CASOS = AJUDAS + """
    readonly property string fotos: @FOTOS@
    function tamanhos() {
        return ["cerejeira", "cerejeira_noite", "dely_noite", "dely"].map(v => ({v:v, q:"1366x768", tag:v}))
            .concat(["1920x1080", "1024x600", "400x800"].map(q => ({v:"dely", q:q, tag:q})))
    }
    function salvarFoto(s, d) {
        if (fotos === "") return
        const imagem = grabImage(w.contentItem)
        compare(imagem.width + "x" + imagem.height, d.q, s + " " + d.tag)
        imagem.save(fotos + "/" + s + "_" + d.v + "_" + d.q + ".png")
    }
    function capturar(s, d) {
        quieta(t)
        salvarFoto(s, d)
        compare(defeitos(t).slice(0,6).join(" | "), "", s + " " + d.tag)
    }
    function ver(s, d, lista, titulos) {
        cheio = true
        Tema.oculto = false
        preparar(s)
        abrir(["comprar", "encomendas", "vendidos", "parados"].includes(s) ? "TelaEstoque" : "TelaFinanceiro", {secao:s}, d.q)
        Tema.tema = d.v
        passar(130)
        capturar(s, d)
        const l = findChild(t, lista)
        verify(!!l && l.count > 0 && l.height > Tema.medida.linhaDupla, "a lista tem espaço")
        if (!Tema.estreito) {
            const h = todos(t, i => i.colunasDaLista !== undefined && aVista(i))[0]
            verify(!!h, "cabeçalho das colunas")
            compare(h.colunasDaLista.map(c => c.titulo).filter(Boolean).join("/"), titulos)
            verify(caixa(h).y + h.height <= caixa(l).y + 1)
        }
        verify(typeof l.irParaLinha === "function", "trave e teclado")
        return l
    }
    function tabAte(item) {
        for (let n = 0; n < 45 && !item.activeFocus; n++) keyClick(Qt.Key_Tab)
        verify(item.activeFocus, "o Tab chega a " + item)
    }
    function tecla(l) {
        tabAte(l)
        keyClick(Qt.Key_Home)
        keyClick(Qt.Key_Down)
        verify(findChild(l,"traveDaLista").linha === l.currentItem)
        return l.currentItem
    }
    property var respostasDaBancada: null
    function preparar(s) {
        // Pagas e Repassar trocam a lista de contas. O caso seguinte precisa da lista original.
        if (respostasDaBancada === null) respostasDaBancada = Api.respostas
        Api.respostas = Object.assign({}, respostasDaBancada)
        Api.chamados = []
        w.abismoLigado = false
        const ok = dados => ({ok:true, dados:dados})
        // A loja fictícia destas provas libera a consulta e a visualização.
        Api.respostas.olho_privacidade = p => ok({protegidos:[], liberados:p.grupos || [], autorizado:false})
        const contas = ["Caixa geral", "Conta corrente", "Cofre"].map((nome,i) => ({
            id:["caixa-geral", "banco", "cofre"][i], tipo:i === 1 ? "banco":"dinheiro", nome:nome,
            saldo:"7.280,00", saldoInicial:"1.000,00", ativo:true}))
        Api.respostas.contas_loja = () => ok(contas)
        Api.respostas.conta_loja_extrato = d => ok({conta:contas.find(c => c.id === d.id),
            linhas:lote.pagar.map((p,i) => ({id:p.id, tipo:i % 2 ? "Saída" : "Entrada", categoria:"Serviços",
                origem:"manual", data:"12/12/2026", descricao:i % 2 ? "Embalagens" : "Acerto de viagem",
                valor:"232,00", entrada:i % 2 === 0, saldo:"7.280,00", estornavel:true, estornado:false}))})
        const dias = lote.pagar.slice(0,5).map((p,i) => ({data:(12+i)+"/12/2026", diaSemana:"sexta", hoje:i===0,
            entradas:"1.290,00", saidas:"200,00", resultado:"1.090,00", saldo:"7.280,00",
            barraEntrada:0.8, barraSaida:0.2, negativo:false, detalhes:["Vendas (2)", "Aluguel R$ 200,00"]}))
        Api.respostas.fluxo_caixa = () => ok({realizado:dias, previsto:dias, entradas:"6.450,00", saidas:"1.000,00",
            resultado:"5.450,00", saldoHoje:"7.280,00", saldoPrevisto:"12.730,00", atrasadoReceber:"200,00",
            atrasadoPagar:"900,00", aReceber:"6.450,00", aPagar:"1.000,00"})
        Api.respostas.comissoes = d => ok({de:d.de, ate:d.ate, ontem:"29/12/2026", deAteOntem:"01/12/2026",
            podeFechar:false, total:"492,00", vendedores:["Ana", "Bruno", "Carla"].map((n,i) => ({nome:n, usuarioId:"u"+i,
                percentual:"2", vendas:34, vendido:"8.200,00", comissao:"164,00", temMovimento:true, geraConta:true,
                jaFechado:"", saldoAnterior:"0,00"})), fechamentos:[{nome:"Ana", id:"f1", contaPagarId:"g0",
                vendas:34, vendido:"8.200,00", valor:"164,00", pago:false, cancelado:false, periodo:"01/11 a 30/11",
                criadoEm:"01/12/2026"}]})
        Api.respostas.cheques_painel = () => ok({usos:[], emCarteira:"880,00", quantosEmCarteira:4, bonsAteHoje:"440,00",
            proximos30Dias:"440,00", devolvidos:"110,00", cheques:lote.encomendas.slice(0,4).map((e,i) => ({
                id:e.id, numero:"00021"+i, banco:"Banco da Serra", emitente:e.cliente, cliente:e.cliente,
                clienteId:e.clienteId, situacao:"carteira", nomeSituacao:"Em carteira", valor:"220,00", bomPara:"30/12/2026",
                bomHoje:i<2, podeDepositar:i<2, diasPara:i, atrasado:false, conta:"", observacoes:"", situacaoEm:""}))})
        const formas = [["boleto","Boleto"],["dinheiro","Dinheiro"],["pix","Pix"],["transferencia","Transferência"],
            ["cartao","Cartão"],["cheque","Cheque"],["debito","Débito automático"]].map(v => ({forma:v[0],nome:v[1]}))
        Api.respostas.pagar_formas = () => ok({contas:contas, gaveta:null, categorias:[], formas:formas})
        Api.respostas.pagar_calcular = () => ok({total:"11.450,00", desconto:"0,00"})
        Api.respostas.pagar_ficha = d => ok({parcela:lote.pagar.find(p => p.id === d.id), pagamentos:[],motivoCancelamento:""})
        Api.respostas.categorias = () => ok([])
        Api.respostas.pagar_previa = () => ok([])
        Api.respostas.estoque_dias = d => ({ok:true, dados:Number(d.dias)})
        Api.respostas.encomenda_pedir = d => ({ok:true, dados:{}})
    }
    function test_comprar_data() { return tamanhos() }
    function test_comprar(d) {
        const l = ver("comprar", d, "listaDoEstoque", "Peça/Fornecedor/Estoque/Mínimo/Comprar/Custo estimado")
        if (d.tag !== "dely") return
        const abas = todos(t, i => ["Parte do Estoque", "Estoque ou Fornecedores"].includes(i.nome))
        fuzzyCompare(caixa(abas[0]).y, caixa(abas[1]).y, Tema.e2)
        const card = todos(t, i => i.rotulo === "Custo estimado")[0]
        verify(card.visible && !Tema.ocultarGrupo("resultados"), "T121_CUSTO_ANTES_DE_FECHAR")
        keyClick(Qt.Key_F12)
        verify(Tema.oculto)
        // Com o olho fechado o custo some com o título dele (dono, 24/11), e volta com ele aberto.
        verify(!card.visible && !textos(t).some(x => x.text === "Custo estimado"), "TITULO_DO_CUSTO")
        verify(!textos(t).some(x => x.text.includes("128.450,00") || x.text.includes("12.450,00")))
    }
    // O número em destaque do alto se lê nos quatro jeitos, do começo ao fim do degradê (o mínimo do T023 é 4,5).
    function test_destaque_se_le_data() { return ["dely", "dely_noite", "cerejeira", "cerejeira_noite"].map(x => ({tag: x})) }
    function test_destaque_se_le(d) {
        const c = createTemporaryQmlObject('import rustinho; CartaoNumero { width: 260; emDestaque: true; rotulo: "Acabou"; valor: "12"; nota: "peças" }', w.contentItem)
        Tema.tema = d.tag
        wait(20)
        for (const x of todos(c, i => typeof i.text === "string" && i.text !== "" && i.visible))
            for (const fundo of [Tema.destaqueInicio, Tema.destaqueFim]) {
                const a = Tema.luminancia(x.color) + 0.05, b = Tema.luminancia(fundo) + 0.05
                verify(Math.max(a, b) / Math.min(a, b) >= 4.5, "CONTRASTE: " + x.text + " " + (Math.max(a, b) / Math.min(a, b)).toFixed(2))
            }
    }
    function test_encomendas_data() { return tamanhos() }
    function test_encomendas(d) {
        const l = ver("encomendas", d, "listaDoEstoque", "Cliente/Peça/Qtd./Situação")
        if (d.tag === "dely") tecla(l)
        else l.irParaLinha(1)
        const escolhida = l.currentIndex
        l.forceActiveFocus()
        keyClick(Qt.Key_Return)
        const ficha = findChild(t, "detalheDaEncomenda")
        tryVerify(() => ficha && ficha.visible)
        compare(ficha.e.id, "e" + escolhida)
        capturar("detalhe", d)
        verify(textos(ficha).some(i => i.text === "Copiar telefone"))
        keyClick(Qt.Key_Escape)
        tryVerify(() => !ficha.visible)
        compare(l.currentIndex, escolhida)
    }
    function test_da_reposicao_ao_cliente() {
        cheio = true
        preparar("comprar")
        abrir("TelaEstoque", {secao:"comprar"}, "1366x768")
        const l = findChild(t, "listaDoEstoque")
        tabAte(l)
        keyClick(Qt.Key_Home)
        const id = l.currentItem.p.id, i = l.currentIndex
        verify(id !== "")
        keyClick(Qt.Key_Return)
        tryCompare(t, "secao", "encomendas")
        const detalhe = findChild(t, "detalheDaEncomenda")
        tryVerify(() => detalhe.visible && detalhe.e.id === id)
        verify(!Api.chamados.some(a => a.cmd === "encomenda_whatsapp"))
        keyClick(Qt.Key_Escape)
        tryCompare(t, "secao", "comprar")
        tryCompare(findChild(t, "listaDoEstoque"), "currentIndex", i)
    }
    function botao(raiz, nome) {
        const b = todos(raiz, i => i.text === nome && i.clicked !== undefined && aVista(i))[0]
        verify(!!b, nome)
        return b
    }
    function test_nova_data() { return tamanhos() }
    function test_nova(d) {
        cheio = true
        preparar("encomendas")
        abrir("TelaEstoque", {secao:"encomendas"}, d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        const b = botao(t, "Nova encomenda")
        tabAte(b)
        keyClick(Qt.Key_Return)
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length > 0)
        const j = ServicosDaTela.janelinhasAbertas[0]
        passar(550)
        quieta(j.contentItem)
        salvarFoto("nova", d)
        compare(defeitos(j.contentItem).slice(0,6).join(" | "), "", d.tag)
        verify(!!botao(j.contentItem, "Procurar"))
        if (d.tag !== "dely") return
        const campo = nome => todos(j.contentItem, i => i.rotulo === nome && i.entrada)[0]
        const cliente = campo("Cliente")
        cliente.focar()
        keyClick(Qt.Key_A)
        tabAte(campo("Peça").entrada)
        keyClick(Qt.Key_X)
        Api.respostas.encomenda_criar = () => ({ok:false, campo:"cliente", erro:"Confira o nome."})
        tabAte(botao(j.contentItem,"Anotar encomenda"))
        keyClick(Qt.Key_Return)
        tryCompare(j,"erro","Confira o nome.")
        compare(cliente.texto.toLowerCase(),"a")
        compare(campo("Peça").texto.toLowerCase(),"x")
    }
    function test_nao_pedi() {
        cheio = true
        preparar("encomendas")
        abrir("TelaEstoque", {secao:"encomendas"}, "1366x768")
        const lista = findChild(t, "listaDoEstoque")
        const linha = lista.itemAtIndex(2)
        verify(!!linha)
        mouseClick(linha, Tema.medida.linha, linha.height / 2)
        const detalhe = findChild(t, "detalheDaEncomenda")
        tryVerify(() => detalhe.visible)
        compare(detalhe.e.id, "e2")
        const botao = todos(detalhe, i => i.text === "Não pedi" && i.clicked !== undefined)[0]
        tabAte(botao)
        keyClick(Qt.Key_Return)
        tryVerify(() => Api.chamados.some(a => a.cmd === "encomenda_pedir" && a.dados.id === "e2" && a.dados.desfazer))
    }
    function painel(s,d) {
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length > 0)
        const j = ServicosDaTela.janelinhasAbertas[0]
        passar(450)
        quieta(j.contentItem)
        salvarFoto(s, d)
        compare(defeitos(j.contentItem).slice(0,6).join(" | "), "", s + " " + d.tag)
        return j
    }
    function test_pagamento_data() { return tamanhos() }
    function test_pagamento(d) {
        cheio = true
        preparar("pagar")
        abrir("TelaFinanceiro", {secao:"pagar"}, d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        const l = findChild(t,"listaAPagar")
        const linha = tecla(l)
        keyClick(Qt.Key_Tab)
        verify(botao(linha,"Pagar").activeFocus)
        keyClick(Qt.Key_Return)
        const j = painel("pagamento",d)
        compare(j.conta.id, linha.item.id)
        for (const forma of ["pix","cheque"]) {
            tabAte(botao(j.contentItem,forma === "pix" ? "Pix" : "Cheque"))
            keyClick(Qt.Key_Return)
            tryCompare(j,"forma",forma)
            painel(forma,d)
        }
        j.escolherForma("boleto")
        if (d.tag !== "dely") return
        const campo = rotulo => todos(j.contentItem, i => i.rotulo === rotulo && i.entrada)[0]
        const origem = todos(j.contentItem, i => i.rotulo === "De onde sai o dinheiro" && i.modelo !== undefined)[0]
        compare(j.origens[origem.indice],"banco")
        origem.indice = 2
        origem.escolhido()
        Tema.oculto = true
        verify(!origem.modelo.some(n => n.includes("7.280,00")))
        j.escolherForma("pix")
        compare(j.origens[origem.indice],"cofre")
        Tema.oculto = false
        compare(j.origens[origem.indice],"cofre")
        campo("Observações").focar()
        keyClick(Qt.Key_X)
        keyClick(Qt.Key_Return)
        verify(j.visible && !Api.chamados.some(a => a.cmd === "pagar_pagar"))
        verify(botao(j.contentItem,"Pagar").activeFocus)
        Api.respostas.pagar_pagar = () => ({ok:false,erro:"Confira a data.",campo:"data"})
        keyClick(Qt.Key_Return)
        tryVerify(() => Api.chamados.some(a => a.cmd === "pagar_pagar" && a.dados.observacoes.toLowerCase() === "x"
            && a.dados.origem === "cofre" && a.dados.totalConferido === "11.450,00"))
        compare(campo("Observações").texto.toLowerCase(),"x")
    }
    function test_lancar_data() { return tamanhos() }
    function test_lancar(d) {
        cheio = true
        preparar("pagar")
        abrir("TelaFinanceiro", {secao:"pagar"}, d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        tabAte(botao(t,"Lançar conta"))
        keyClick(Qt.Key_Return)
        const j = painel("lancar",d)
        const obs = todos(j.contentItem, i => i.rotulo === "Observações" && i.entrada)[0]
        tabAte(obs.entrada)
        keyClick(Qt.Key_X)
        compare(j.entrada().observacoes.toLowerCase(),"x")
    }
    function test_corrigir_data() { return tamanhos() }
    function test_corrigir(d) {
        cheio = true
        preparar("pagar")
        const ler = Api.respostas.pagar_ficha
        Api.respostas.pagar_ficha = dados => {
            const r = ler(dados)
            r.dados.veioDeComissao = true
            return r
        }
        abrir("TelaFinanceiro", {secao:"pagar"},d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        const lista = findChild(t,"listaAPagar")
        tabAte(lista)
        const id = lista.currentItem.item.id
        keyClick(Qt.Key_Return)
        tryVerify(() => ServicosDaTela.janelinhasAbertas.some(j => j.objectName === "fichaPagar" && j.contaId === id))
        passar(430)
        tabAte(botao(ServicosDaTela.janelinhasAbertas[0].contentItem,"Corrigir"))
        keyClick(Qt.Key_Return)
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 2)
        passar(480)
        const j = ServicosDaTela.janelinhasAbertas.find(i => i.titulo === "Corrigir a conta")
        compare(j.contaId,id)
        quieta(j.contentItem)
        salvarFoto("corrigir", d)
        compare(defeitos(j.contentItem).slice(0,6).join(" | "), "", "Corrigir " + d.tag)
        verify(textos(j.contentItem).some(i => i.text.includes("não muda o fechamento")))
        const campo = nome => todos(j.contentItem, i => i.rotulo === nome && i.entrada)[0]
        campo("Vencimento").focar()
        keyClick(Qt.Key_Return)
        verify(campo("Mês de referência").entrada.activeFocus)
        keyClick(Qt.Key_Return)
        verify(campo("Observações").entrada.activeFocus)
        keyClick(Qt.Key_Return)
        verify(botao(j.contentItem,"Salvar").activeFocus)
        verify(!Api.chamados.some(a => a.cmd === "pagar_alterar"))
    }
    function perguntar(raiz, acao, foto, d) {
        const antes = ServicosDaTela.janelinhasAbertas.slice()
        tabAte(botao(raiz,acao))
        keyClick(Qt.Key_Return)
        const nova = () => ServicosDaTela.janelinhasAbertas.find(j => !antes.includes(j))
        tryVerify(() => !!nova())
        const j = nova()
        passar(540)
        quieta(j.contentItem)
        salvarFoto(foto, d)
        compare(defeitos(j.contentItem).slice(0,6).join(" | "), "", foto + " " + d.tag)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !nova())
        passar(340)
    }
    function test_chegou_data() { return tamanhos() }
    function test_chegou(d) {
        cheio = true
        preparar("encomendas")
        abrir("TelaEstoque", {secao:"encomendas"}, d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        const l = findChild(t, "listaDoEstoque")
        tabAte(l)
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_Home)
        keyClick(Qt.Key_Return)
        const ficha = findChild(t, "detalheDaEncomenda")
        tryVerify(() => ficha && ficha.visible)
        compare(ficha.e.situacao, "chegou")
        capturar("chegou", d)
        perguntar(ficha,"Cancelar encomenda","cancelar",d)
        verify(!Api.chamados.some(a => a.cmd === "encomenda_cancelar"))
    }
    function test_categorias_data() { return tamanhos() }
    function test_categorias(d) {
        cheio = true
        preparar("pagar")
        Api.respostas.categorias = () => ({ok:true,dados:["Serviços","Fretes","Energia"].map((nome,i) =>
            ({id:"ct"+i, tipo:"despesa", nome:nome, ativo:i!==2}))})
        abrir("TelaFinanceiro", {secao:"pagar"}, d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        tabAte(botao(t,"Categorias"))
        keyClick(Qt.Key_Return)
        const j = painel("categorias",d)
        verify(j.itens.length >= 2)
        verify(!Api.chamados.some(a => a.cmd === "categoria_salvar"))
    }
    function test_tirar_data() { return tamanhos() }
    function test_tirar(d) {
        cheio = true
        preparar("pagar")
        abrir("TelaFinanceiro", {secao:"pagar"}, d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        const l = findChild(t,"listaAPagar")
        tabAte(l)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 1)
        passar(480)
        perguntar(ServicosDaTela.janelinhasAbertas[0].contentItem,"Tirar","tirar",d)
        verify(!Api.chamados.some(a => a.cmd === "pagar_cancelar"))
    }
    function test_ficha_data() { return tamanhos() }
    function test_ficha(d) {
        cheio = true
        preparar("pagar")
        abrir("TelaFinanceiro", {secao:"pagar"}, d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        Api.respostas.pagar_ficha = dados => ({ok:true, dados:{parcela:lote.pagar.find(p => p.id === dados.id),
            pagamentos:[{id:"p0", data:"20/12/2026", forma:"Pix", origem:"Conta corrente", usuario:"Ana", total:"1.000,00",
                juros:"0,00", desconto:"0,00", estornado:false}],motivoCancelamento:""}})
        const lista = findChild(t, "listaAPagar")
        tabAte(lista)
        const id = lista.currentItem.item.id
        keyClick(Qt.Key_Return)
        const j = painel("ficha",d)
        compare(j.p.id, id)
        janelinhaCoberta(j)
        verify(!botao(j.contentItem,"Tirar").enabled)
        perguntar(j.contentItem,"Estornar","estorno",d)
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 1)
        verify(!Api.chamados.some(a => a.cmd === "pagamento_estornar"))
    }
    function test_pagas_data() { return tamanhos() }
    function test_pagas(d) {
        cheio = true
        preparar("pagar")
        Api.respostas.pagar_painel = dados => ({ok:true,dados:{total:"0,00", vencido:"0,00", venceHoje:"0,00", vence7Dias:"0,00",
            parcelas:lote.pagar.map(p => Object.assign({}, p, {situacao:"paga",saldo:"0,00",pago:p.valor,diasAtraso:0}))}})
        abrir("TelaFinanceiro", {secao:"pagar"}, d.q)
        Tema.tema = d.v
        const filtro = todos(t, i => i.nome === "Quais contas mostrar")[0]
        tabAte(filtro)
        keyClick(Qt.Key_Right)
        keyClick(Qt.Key_Return)
        tryVerify(() => Api.chamados.some(a => a.cmd === "pagar_painel" && a.dados.quais === "pagas"))
        capturar("pagas", d)
        verify(!textos(t).some(x => x.text === "Total a pagar" || x.text === "Pagar"))
        coberto()
    }
    function test_pagar_data() { return tamanhos() }
    function test_pagar(d) {
        const l = ver("pagar", d, "listaAPagar", "Vencimento/Conta/Categoria/Saldo (R$)/Situação")
        if (d.tag !== "dely") return
        Tema.oculto = true
        const linha = tecla(l)
        verify(!linha.nomeDaLinha.includes("11.450,00"))
        verify(!textos(t).some(x => x.text.includes("450,00")))
        keyClick(Qt.Key_Tab)
        verify(todos(linha, i => i.text === "Pagar" && i.activeFocus).length > 0)
    }
    function abrirPeca(lista, s, d) {
        const p = lista.itemAtIndex(0)
        verify(!!p && textos(p).some(x => x.text.includes(p.modelData.nome) && x.width > Tema.medida.linhaDupla), "nome da peça à vista")
        if (d.tag !== "dely") return
        const linha = tecla(lista)
        const id = linha.modelData.produtoId
        Tema.oculto = true
        quieta(t)
        verify(!textos(t).some(x => /[0-9],[0-9][0-9]|33%/.test(x.text)), "valor ou margem ainda à vista")
        verify(!/[0-9],[0-9][0-9]|33%/.test(linha.nomeDaLinha))
        const n = Api.chamados.length
        keyClick(Qt.Key_Return)
        tryVerify(() => Api.chamados.slice(n).some(c => c.cmd === "produto_abrir" && c.dados.id === id), 2000, s)
    }
    function test_vendidos_data() { return tamanhos() }
    function test_vendidos(d) {
        const l = ver("vendidos", d, "listaDoEstoque", "Peça/Quantidade/Vendido (R$)/Lucro bruto (R$)/Curva")
        abrirPeca(l, "vendidos", d)
    }
    function test_parados_data() { return tamanhos() }
    function test_parados(d) {
        const l = ver("parados", d, "listaDoEstoque", "Peça/Última venda/Estoque/Custo unitário (R$)/Valor parado (R$)")
        abrirPeca(l, "parados", d)
    }
    // Com o olho fechado o custo some com o título, na janela larga e na estreita, e volta com ele aberto.
    function test_parados_olho_fechado_data() { return [{tag:"larga", q:"1366x768"}, {tag:"estreita", q:"800x600"}] }
    function test_parados_olho_fechado(d) {
        cheio = true
        Tema.oculto = false
        preparar("parados")
        abrir("TelaEstoque", {secao:"parados"}, d.q)
        passar(130)
        const l = findChild(t, "listaDoEstoque")
        const custos = () => todos(t, i => aVista(i) && typeof i.text === "string" && /(^| · )Custo (unitário|R\$)/.test(i.text)).length
        tryVerify(() => custos() > 0)
        keyClick(Qt.Key_F12)
        verify(Tema.oculto)
        quieta(t)
        compare(custos(), 0, "O_CUSTO_FICOU_COM_O_TITULO")
        verify(l.count > 0)
        keyClick(Qt.Key_F12)
        verify(!Tema.ocultarGrupo("resultados"))
        tryVerify(() => custos() > 0)
    }
    // A encomenda aberta de "O que comprar" volta para lá. Se ela sai da lista, a próxima ficha já não volta.
    function test_volta_da_encomenda() {
        cheio = true
        preparar("comprar")
        abrir("TelaEstoque", {secao:"comprar"}, "1366x768")
        const abrirDeComprar = () => {
            t.encomendas("e2")
            tryVerify(() => t.secao === "encomendas" && findChild(t, "detalheDaEncomenda")?.visible)
            compare(findChild(t, "detalheDaEncomenda").e.id, "e2")
        }
        abrirDeComprar()
        t.aoEsc()
        tryCompare(t, "secao", "comprar")
        passar(130)
        abrirDeComprar()
        const secao = todos(t, i => i.detalheId !== undefined && i.abrirDetalhe !== undefined)[0]
        secao.voltarDaFicha()   // é o que a tela faz quando a encomenda sai da lista
        tryVerify(() => !secao.detalheId)
        secao.abrirDetalhe("e1")
        tryCompare(secao, "detalheId", "e1")
        t.aoEsc()
        compare(t.secao, "encomendas", "O_ESC_FOI_PARA_O_QUE_COMPRAR")
        tryCompare(secao, "detalheId", "")
    }
    function coberto() {
        Tema.oculto = true
        quieta(t)
        const vazou = todos(t, i => aVista(i) && [i.text, i.dica, i.nomeDaLinha, i.Accessible.name]
            .some(x => typeof x === "string" && /[0-9],[0-9][0-9]/.test(x)))
        compare(vazou.map(i => i.text || i.nomeDaLinha || i.dica || i.Accessible.name).join("/"), "")
    }
    // Com o olho fechado, a janelinha também não mostra o valor que a lista escondeu.
    function janelinhaCoberta(j) {
        Tema.oculto = true
        const vazou = todos(j.contentItem, i => aVista(i) && [i.text, i.dica, i.Accessible.name]
            .some(x => typeof x === "string" && /[0-9],[0-9][0-9]/.test(x)))
        Tema.oculto = false
        compare(vazou.map(i => i.text || i.dica || i.Accessible.name).join("/"), "")
    }
    function test_deposito_data() { return tamanhos() }
    function test_deposito(d) {
        cheio = true
        preparar("cheques")
        abrir("TelaFinanceiro", {secao:"cheques"}, d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        const l = findChild(t, "listaDeCheques")
        tabAte(l)
        const id = l.currentItem.ch.id
        keyClick(Qt.Key_Return)
        const j = painel("depositar",d)
        compare(j.objectName,"depositarCheque")
        janelinhaCoberta(j)
        compare(j.cheque.id,id)
        verify(Api.chamados.some(a => a.cmd === "cheques_painel" && a.dados.conferirId === id))
        verify(!Api.chamados.some(a => a.cmd === "cheque_depositar"))
    }
    function test_repassar_data() { return tamanhos() }
    function test_repassar(d) {
        cheio = true
        preparar("cheques")
        Api.respostas.pagar_painel = () => ({ok:true, dados:{parcelas:lote.pagar.slice(0,3).map(p =>
            Object.assign({}, p, {fornecedorId:"f1",fornecedor:"Metal",descricao:"Rolamento"}))}})
        abrir("TelaFinanceiro", {secao:"cheques"},d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        const l = findChild(t,"listaDeCheques")
        tabAte(l)
        const ch = l.currentItem
        for (const [nome,foto] of [["Pagar conta","fornecedor"],["Repassar","repassar"]]) {
            tabAte(botao(ch,nome))
            if (nome === "Repassar")
                Tema.oculto = true
            keyClick(Qt.Key_Return)
            const j = painel(foto,d)
            if (nome === "Repassar")
                janelinhaCoberta(j)
            if (nome === "Pagar conta") {
                compare(j.cheque.id,ch.ch.id)
                compare(j.parcelas.length,3)
            }
            j.close()
            tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 0)
            passar(350)
        }
        verify(!Api.chamados.some(a => a.cmd === "cheque_repassar"))
    }
    function test_devolvido_data() { return tamanhos() }
    function test_devolvido(d) {
        devolver(d, true)
    }
    function test_sem_cliente_data() { return tamanhos() }
    function test_sem_cliente(d) {
        devolver(d, false)
    }
    function devolver(d, comCliente) {
        cheio = true
        preparar("cheques")
        if (!comCliente) {
            const r = Api.respostas.cheques_painel()
            for (const ch of r.dados.cheques) Object.assign(ch, {clienteId:"", cliente:""})
            Api.respostas.cheques_painel = () => r
        }
        abrir("TelaFinanceiro", {secao:"cheques"}, d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        const l = findChild(t, "listaDeCheques")
        tabAte(l)
        const ch = l.currentItem
        tabAte(botao(ch,"Devolvido"))
        keyClick(Qt.Key_Return)
        tryVerify(() => ServicosDaTela.janelinhasAbertas.some(j => j.objectName === "devolverCheque"))
        const j = painel(comCliente ? "devolvido" : "sem_cliente",d)
        janelinhaCoberta(j)
        compare(textos(j.contentItem).some(i => i.text.includes("Sem cliente cadastrado")), !comCliente)
        const motivo = todos(j.contentItem, i => i.rotulo === "Motivo" && i.entrada)[0]
        motivo.focar()
        keyClick(Qt.Key_A)
        keyClick(Qt.Key_Return)
        verify(botao(j.contentItem,"Registrar").activeFocus)
        verify(!Api.chamados.some(a => a.cmd === "cheque_devolver"))
        if (d.tag === "dely") {
            Api.respostas.cheque_devolver = () => ({ok:true, dados:{}})
            keyClick(Qt.Key_Return)
            tryVerify(() => !j.visible)
            const chamadas = Api.chamados.filter(a => a.cmd === "cheque_devolver")
            compare(chamadas.length, 1)
            compare(chamadas[0].dados.divida, comCliente)
        }
    }
    function test_todos_data() { return tamanhos() }
    function test_todos(d) {
        cheio = true
        preparar("cheques")
        const r = Api.respostas.cheques_painel()
        Object.assign(r.dados.cheques[0], {situacao:"depositado", nomeSituacao:"Depositado",conta:"Banco",situacaoEm:"28/12/2026"})
        Api.respostas.cheques_painel = () => r
        abrir("TelaFinanceiro", {secao:"cheques"}, d.q)
        Tema.tema = d.v
        const grupo = todos(t, i => i.nome === "Quais cheques mostrar")[0]
        tabAte(grupo)
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_Return)
        passar(180)
        const l = findChild(t, "listaDeCheques")
        verify(Api.chamados.some(a => a.cmd === "cheques_painel" && a.dados.quais === "todos"))
        capturar("todos",d)
        if (!Tema.estreito) {
            const nome = textos(l.itemAtIndex(0)).find(i => i.text === r.dados.cheques[0].cliente)
            verify(nome && nome.width >= Tema.medida.linhaDupla, "cliente visível com a situação")
        }
        verify(!textos(t).some(i => i.text === "Próximos 30 dias"))
        tabAte(l)
        if (l.currentIndex !== 0) keyClick(Qt.Key_Home)
        keyClick(Qt.Key_Return)
        verify(!ServicosDaTela.janelinhasAbertas.length)
        w.abismoLigado = true
        perguntar(l.currentItem,"Desfazer","desfazer_cheque",d)
        verify(!Api.chamados.some(a => a.cmd === "cheque_desfazer"))
        coberto()
    }
    function test_cheques_data() { return tamanhos() }
    function test_cheques(d) {
        const l = ver("cheques", d, "listaDeCheques", "Cheque/Cliente/Bom para/Valor (R$)/Ações")
        if (d.tag === "dely") tecla(l)
        coberto()
    }
    function test_movimento() {
        cheio = true
        preparar("contas")
        const ler = Api.respostas.conta_loja_extrato
        Api.respostas.conta_loja_extrato = d => {
            const r = ler(d)
            r.dados.linhas[1].contaPagarId = lote.pagar[1].id
            r.dados.linhas[2].tipo = "Depósito de cheque"
            return r
        }
        abrir("TelaFinanceiro", {secao:"contas"}, "1366x768")
        const l = findChild(t, "listaDoExtrato")
        passar(500)
        tabAte(l)
        if (l.currentIndex !== 0) keyClick(Qt.Key_Home)
        compare(l.currentIndex,0)
        keyClick(Qt.Key_Down)
        const linha = l.currentItem
        compare(l.currentIndex,1)
        compare(linha.m.contaPagarId,lote.pagar[1].id)
        verify(linha.cursorNaLinha)
        keyClick(Qt.Key_Return)
        tryCompare(t,"secao","pagar")
        tryVerify(() => ServicosDaTela.janelinhasAbertas.some(j => j.objectName === "fichaPagar" && j.contaId === lote.pagar[1].id))
        ServicosDaTela.janelinhasAbertas[0].close()
        tryVerify(() => !!findChild(t, "listaDoExtrato"))
        const volta = findChild(t, "listaDoExtrato")
        tryCompare(volta,"currentIndex",1)
        passar(500)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        tryVerify(() => !!findChild(t, "listaDeCheques"))
        verify(Api.chamados.some(a => a.cmd === "cheques_painel" && a.dados.quais === "todos"))
    }
    function test_estornar_movimento_data() { return tamanhos() }
    function test_estornar_movimento(d) {
        cheio = true
        preparar("contas")
        abrir("TelaFinanceiro", {secao:"contas"}, d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        if (Tema.estreito) {
            const grupo = todos(t,i => i.nome === "O que mostrar")[0]
            tabAte(grupo)
            keyClick(Qt.Key_End)
            keyClick(Qt.Key_Return)
        }
        const l = findChild(t,"listaDoExtrato")
        tryVerify(() => l.visible)
        passar(400)
        tabAte(l)
        perguntar(l.currentItem, "Estornar", "estornar_movimento",d)
        verify(!Api.chamados.some(a => a.cmd === "movimento_estornar"))
    }
    function test_conta_desativada() {
        cheio = true
        preparar("contas")
        const contas = Api.respostas.contas_loja()
        contas.dados[1].ativo = false
        Api.respostas.contas_loja = () => contas
        abrir("TelaFinanceiro", {secao:"contas"}, "1366x768")
        const l = findChild(t, "listaDeContas")
        l.irParaLinha(1)
        l.currentItem.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(() => textos(t).some(i => i.text.startsWith("Conta desativada.")))
        const editar = botao(t,"Editar")
        tabAte(editar)
        keyClick(Qt.Key_Return)
        tryVerify(() => ServicosDaTela.janelinhasAbertas.some(j => j.objectName === "cadastroContaLoja" && j.id_ === "banco"))
        verify(!Api.chamados.some(a => a.cmd === "conta_loja_salvar"))
    }
    function test_acoes_contas_data() { return tamanhos() }
    function test_acoes_contas(d) {
        cheio = true
        preparar("contas")
        abrir("TelaFinanceiro", {secao:"contas"},d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        passar(500)
        if (Tema.estreito) {
            const grupo = todos(t,i => i.nome === "O que mostrar")[0]
            tabAte(grupo)
            keyClick(Qt.Key_End)
            keyClick(Qt.Key_Return)
            tryVerify(() => findChild(t, "listaDoExtrato").visible)
            passar(180)
        }
        for (const [acao,foto] of [["Nova conta","cadastro"],["Editar","editar"],["Entrada","entrada"],["Saída","saida"],["Transferir","transferir"]]) {
            tabAte(botao(t,acao))
            keyClick(Qt.Key_Return)
            const j = painel(foto,d)
            if (acao === "Editar") compare(j.id_,"caixa-geral")
            if (acao === "Nova conta") compare(j.id_,"")
            if (acao === "Entrada" || acao === "Saída") compare(j.tipo,foto)
            j.close()
            tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 0)
            passar(350)
        }
        verify(!Api.chamados.some(a => ["movimento_lancar","transferir","conta_loja_salvar"].includes(a.cmd)))
    }
    function test_conferir_data() { return tamanhos() }
    function test_conferir(d) {
        cheio = true
        preparar("contas")
        abrir("TelaFinanceiro", {secao:"contas"}, d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        if (Tema.estreito) {
            const l = findChild(t,"listaDeContas")
            passar(500)
            tabAte(l)
            keyClick(Qt.Key_End)
            keyClick(Qt.Key_Home)
            verify(l.currentItem.cursorNaLinha)
            keyClick(Qt.Key_Return)
            tryVerify(() => findChild(t, "listaDoExtrato").visible)
            passar(180)
        }
        tabAte(botao(t,"Conferir saldo"))
        keyClick(Qt.Key_Return)
        const j = painel("conferir",d)
        Tema.oculto = true
        quieta(j.contentItem)
        verify(!textos(j.contentItem).some(x => x.text.includes("7.280,00")))
        const saldo = todos(j.contentItem, i => i.rotulo === "Saldo de verdade" && i.entrada)[0]
        compare(saldo.texto, "")
        Api.respostas.numero_somar = d => ({ok:true, dados:{texto:"-7.277,00"}})
        saldo.focar()
        keyClick(Qt.Key_3)
        compare(saldo.texto,"3","T121_ENTRADA_DA_CONTAGEM")
        verify(saldo.privadoCoberto && !saldo.entrada.displayText.includes("3"))
        verify(!saldo.mostrarCopiar && !saldo.mostrarColar)
        compare(j.diferenca,"")
        keyClick(Qt.Key_F12)
        verify(!Tema.ocultarGrupo("financeiro"))
        compare(saldo.entrada.displayText,"3")
        tryCompare(j,"diferenca","-7.277,00")
        verify(Api.chamados.some(a => a.cmd === "numero_somar" && a.dados.subtrair[0] === "7.280,00"))
        Tema.oculto = true
        compare(j.diferenca,"")
        compare(saldo.texto,"3")
        verify(!saldo.entrada.displayText.includes("3"))
        keyClick(Qt.Key_Return)
        verify(botao(j.contentItem,"Conferir").activeFocus)
        verify(!Api.chamados.some(a => a.cmd === "conta_loja_conferir"))
    }
    function test_contas_data() { return tamanhos() }
    function test_contas(d) {
        const l = ver("contas", d, "listaDeContas", "Nome/Saldo")
        if (d.tag === "dely") {
            const antes = Api.chamados.filter(a => a.cmd === "conta_loja_extrato").length
            tecla(l)
            compare(Api.chamados.filter(a => a.cmd === "conta_loja_extrato").length, antes)
            keyClick(Qt.Key_Return)
            verify(Api.chamados.filter(a => a.cmd === "conta_loja_extrato").length > antes)
        }
        coberto()
    }
    function test_fluxo_data() { return tamanhos() }
    function test_fluxo(d) {
        const l = ver("fluxo", d, "listaDoRealizado", "Período/Entrou (R$)/Saiu (R$)/Resultado (R$)")
        if (d.tag === "dely") {
            tecla(l)
            keyClick(Qt.Key_Return)
            verify(textos(t).some(i => i.text.includes("Vendas (2)")))
            coberto()
            Tema.oculto = false
        }
        const grupo = todos(t, i => i.nome === "O que mostrar")[0]
        tabAte(grupo)
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_Return)
        passar(130)
        verify(findChild(t, "listaDoPrevisto").visible && !l.visible)
        capturar("previsto", d)
        coberto()
        if (d.tag === "dely") {
            tabAte(botao(t,"Ver no A pagar"))
            keyClick(Qt.Key_Return)
            tryCompare(t,"secao","pagar")
        }
    }
    function test_voltar_comissao() {
        cheio = true
        preparar("comissoes")
        abrir("TelaFinanceiro", {secao:"comissoes"}, "1366x768")
        tabAte(findChild(t,"verAteOntem"))
        keyClick(Qt.Key_Return)
        passar(450)
        const l = findChild(t,"listaDeComissoes")
        tabAte(botao(l.footerItem,"Ver no A pagar"))
        keyClick(Qt.Key_Return)
        tryVerify(() => ServicosDaTela.janelinhasAbertas.some(j => j.objectName === "fichaPagar" && j.contaId === "g0"))
        ServicosDaTela.janelinhasAbertas[0].close()
        tryCompare(t,"secao","comissoes")
        tryVerify(() => todos(t,i => i.dica === "até" && i.texto === "29/12/2026" && aVista(i)).length === 1)
        verify(!Api.chamados.some(a => a.cmd === "comissao_reabrir"))
    }
    function test_fechamento_data() {
        // O aviso de sucesso ocupa parte da janela até fechar. Confirme depois das outras fotos.
        const casos = tamanhos()
        return casos.filter(d => d.tag !== "dely").concat(casos.find(d => d.tag === "dely"))
    }
    function test_fechamento(d) {
        cheio = true
        preparar("comissoes")
        const ler = Api.respostas.comissoes
        Api.respostas.comissoes = dados => {
            const r = ler(dados)
            r.dados.podeFechar = dados.ate === r.dados.ontem
            return r
        }
        abrir("TelaFinanceiro", {secao:"comissoes"},d.q)
        Tema.tema = d.v
        w.abismoLigado = true
        tabAte(findChild(t, "verAteOntem"))
        keyClick(Qt.Key_Return)
        passar(180)
        const l = findChild(t, "listaDeComissoes")
        const v = tecla(l)
        tabAte(botao(v,"Fechar"))
        keyClick(Qt.Key_Return)
        const j = painel("fechamento",d)
        compare(j.objectName,"fecharComissao")
        janelinhaCoberta(j)
        compare(j.vendedor.usuarioId, v.modelData.usuarioId)
        compare(j.fim,"29/12/2026")
        keyClick(Qt.Key_Return)
        verify(botao(j.contentItem, "Fechar e lançar").activeFocus)
        verify(!Api.chamados.some(a => a.cmd === "comissao_fechar"))
        if (d.tag === "dely") {
            const vendedor = j.vendedor.usuarioId
            Api.respostas.comissao_fechar = () => ({ok:true, dados:{}})
            keyClick(Qt.Key_Return)
            tryVerify(() => !j.visible)
            const pedidos = Api.chamados.filter(a => a.cmd === "comissao_fechar")
            compare(pedidos.length,1)
            compare(pedidos[0].dados.usuarioId,vendedor)
            compare(pedidos[0].dados.ate,"29/12/2026")
            compare(pedidos[0].dados.conferido.comissao,"164,00")
        }
    }
    function test_comissoes_data() { return tamanhos() }
    function test_comissoes(d) {
        const l = ver("comissoes", d, "listaDeComissoes", "Vendedor/Vendas/Vendido (R$)/Comissão (R$)")
        if (d.tag === "dely") tecla(l)
        verify(textos(t).some(i => i.text === "Total do período"))
        w.abismoLigado = true
        perguntar(l.footerItem,"Desfazer","desfazer_comissao",d)
        verify(!Api.chamados.some(a => a.cmd === "comissao_reabrir"))
        coberto()
    }
    function test_pedir() {
        const l = ver("comprar", {v:"dely",q:"1366x768"}, "listaDoEstoque", "Peça/Fornecedor/Estoque/Mínimo/Comprar/Custo estimado")
        const linha = tecla(l)
        keyClick(Qt.Key_Tab)
        const pedir = todos(linha, i => i.text === "Já pedi" && i.activeFocus)[0]
        verify(!!pedir, "Já pedi no Tab")
        keyClick(Qt.Key_Return)
        tryVerify(() => Api.chamados.some(a => a.cmd === "encomenda_pedir" && a.dados.ids?.length === 1))
    }
"""

if __name__ == "__main__":
    pasta = os.environ.get("FOTOS_ORG", "")
    fonte = cena(CASOS.replace("@FOTOS@", json.dumps(pasta))).replace("Cortes024", "OrgFinanceiro")
    casos = ["OrgFinanceiro::" + c for c in sys.argv[2:]]
    api = API.rstrip()[:-1] + "    function comResumo(cmd, dados) { return dados }\n}"
    raise SystemExit(bancada.rodar(sys.argv[1], fonte, api=api, casos=casos))
