#!/usr/bin/env python3
"""024 T071. Clique de verdade em cada botão de cada janelinha do programa, na tela dela, com o Main de verdade.

Uma propriedade nova na janelinha pode tapar o nome de algo da tela, e o botão fica mudo sem ninguém ver. Aqui:
- cada `Painel` do código (e o que nasce dele: a pergunta, a senha, as escolhas) ganha um nome de prova, e todos têm de abrir;
- cada botão aceso e à vista recebe um clique do mouse. O clique tem de chegar, e algo tem de mudar: um pedido ao núcleo,
  outra janelinha, um recado, a tela;
- a tela que troca com a janelinha aberta: a pergunta sem resposta não some calada, e a que só informa não diz "Nada foi
  feito" (PERGUNTAS);
- nenhum erro do QML ("is not a function", nome que não existe).

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_janelinhas_telas.py [raiz] [caso...]
"""
import json
import re
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402

API = bancada.API.replace("function cancelarAperto(n) {}", """function cancelarAperto(n) {}
    function chamarAperto(quem, cmd, dados, depois) { depois(responder(cmd, dados)); return 1 }
    function comResumo(cmd, dados) { return dados }
    function semChave(objeto, chave) { const novo = Object.assign({}, objeto); delete novo[chave]; return novo }
    function comGerenteEscolhido(dados, gerentes, i) { return dados }
    function chamarDemorado(cmd, dados, texto, depois) { depois(responder(cmd, dados)) }
    function gravarDemorado(cmd, dados, texto, depois, chave) { depois(responder(cmd, dados)) }
    function gerentesParaEscolher() { return [] }
    // Para a volta em que o núcleo aceita: o pedido do botão dá certo, com estes dados; o que a tela relê depois, não.
    // Num objeto comum: numa propriedade, a conta refaria as ligações da tela que perguntam ao núcleo.
    readonly property var volta: ({aceita: 0, dados: null})
""").replace('return r !== undefined ? r : {ok: false, erro: "Prova"}',
                                              'return r !== undefined ? r : volta.aceita && volta.aceita-- ? {ok: true, dados: volta.dados} : {ok: false, erro: "Prova"}')
SISTEMA = bancada.SISTEMA.replace("function abrir_em_segundo_plano() {}", """function abrir_em_segundo_plano() {}
    function excluir_da_captura(sim) { return true }
    function ocupado() { return false }
    function imprimir(tipo, id) { Api.responder("imprimir", {tipo: tipo, id: id}); return JSON.stringify({ok: true, dados: {impresso: true}}) }
    function nome_do_print(loja) { Api.responder("print"); return "codigo.png" }
    function destino_de_teste_do_print() { return "cancelar" }
    function desenhos_do_print() { return "" }""")

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "JanelinhasTelas024"
    when: windowShown
    width: 100; height: 100
    property var w: null
    property int cliques: 0
    property var abertas: []
    readonly property var nomes: NOMES

    function ok(d) { return {ok: true, dados: d} }
    function initTestCase() {
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        responder()
        w = c.createObject(null)
        w.showNormal()
        w.width = 1366
        w.height = 768
        Api.esperaTerminou()
        w.estado = {usuario: {id: "u1", nome: "Ana", papel: "gerente", gerente: true}, loja: "Loja", caixa: "Caixa 1", validadeOrcamento: 7}
        w.requestActivate()
        tryVerify(() => w.active, 3000)
    }
    function cleanupTestCase() {
        w.visible = false
        w.destroy()
        wait(30)
    }
    readonly property var peca: ({id: "p1", codigo: "101", nome: "Amortecedor", marca: "Cofap", preco: "10,00", precoPadrao: "10,00", estoque: "3", unidade: "UN", ativo: true, aplicacoes: "", local: ""})
    readonly property var contaPaga: ({id: "c1", descricao: "Aluguel", fornecedor: "", categoria: "", categoriaId: "", documento: "", parcela: "1/1", competencia: "",
        vencimento: "10/12/2026", valor: "150,00", saldo: "50,00", pago: "100,00", observacoes: "", situacao: "aberta", compraId: "k1", diasAtraso: 0})
    readonly property var compra: ({id: "k1", situacao: "lancada", numero: "1", fornecedor: "ABC", fornecedorDocumento: "", fornecedorCidade: "", natureza: "", totalProdutos: "", frete: "", ipi: "",
        icmsSt: "", desconto: "", total: "", custoTotal: "", itens: [], duplicatas: [], freteExtra: "", observacoes: "", atualizarPrecos: true, gerarPagar: false, assinaturaTexto: "", autorizacaoTexto: "",
        autorizacao: "", avisoDestinatario: "", chave: "35260611111111000111550010000000421000000421", pendentes: 0, novas: 0, ignorados: 0, parcelasPagar: 0, podeLancar: true})
    readonly property var fichaDaPeca: ({id: "p1", tipo: "peca", nome: "Amortecedor", codigo: "6625", codigoAviso: "", marca: "", unidade: "PC", codigoBarras: "", codigoOriginal: "", categoria: "", ativo: true,
        verCustos: true, custo: "14,09", precos: [{tabela: 1, nome: "Revenda", preco: "28,18", lucro: "100"}], acompanha: true, estoqueInicial: "", estoqueMinimo: "", local: "", ncm: "", cest: "", origem: 0,
        csosn: "102", monofasico: false, anpCodigo: "", anpDescricao: "", variacao: "", variacoes: [], precoAberto: false, ofertaPreco: "", ofertaAte: "", fiscal: {issAliquota: ""}, peso: "", descontoMaximo: "",
        comissao: "", observacoes: "", aplicacoes: [], equivalentes: [], fornecedores: []})
    function responder() {
        const cliente = {id: "p1", nome: "Marina", telefone: "", documento: "", ativo: true}
        Api.respostas = {
            menu: ok({todos: []}), avisos_do_dia: ok([]), permissao: ok({pode: true}),
            contas_loja: ok([{id: "caixa-geral", nome: "Caixa geral", saldo: "500,00", saldoInicial: "0,00", ativo: true, tipo: "caixa"},
                             {id: "b1", nome: "Banco", saldo: "900,00", saldoInicial: "0,00", ativo: true, tipo: "banco"}]),
            categorias: ok([{id: "k1", nome: "Aluguel", tipo: "despesa", ativo: true}]),
            unidades_listar: ok(["UN", "PC", "KG"].map(s => ({sigla: s, descricao: "Unidade " + s, fracionada: false, produtos: 0, vendida: 0, linha: 1}))),
            unidade_uso: ok({pecas: 0}),
            produtos_buscar: ok({itens: [peca], total: 1}),
            formas_pagamento: ok([{forma: "dinheiro", nome: "Dinheiro", disponivel: true}, {forma: "pix", nome: "Pix", disponivel: true}]),
            pagar_formas: ok({formas: [{forma: "dinheiro", nome: "Dinheiro", disponivel: true}, {forma: "boleto", nome: "Boleto", disponivel: true}],
                contas: [{id: "caixa-geral", nome: "Caixa geral", saldo: "500,00", tipo: "caixa"}, {id: "b1", nome: "Banco", saldo: "9,00", tipo: "banco"}],
                gaveta: null, categorias: [{id: "k1", nome: "Aluguel", tipo: "despesa", ativo: true}]}),
            pagar_ficha: ok({motivoCancelamento: "", parcela: contaPaga,
                pagamentos: [{id: "g1", data: "10/12/2026", forma: "Pix", chequeNumero: "", origem: "Banco", usuario: "Ana", juros: "0,00", desconto: "0,00",
                              estornado: false, motivoEstorno: "", total: "100,00"}]}),
            receber_calcular: ok({saldo: "120,00", jurosSugerido: "0,00", juros: "0,00", desconto: "0,00", total: "120,00", troco: "0,00",
                                  continuaDevendo: "0,00", abates: [], cheques: null, erro: ""}),
            numero_somar: ok({texto: "150,00"}),
            dre_classificacao: ok({categorias: [{id: "k1", nome: "Aluguel", grupo: "g1"}], grupos: [{id: "g1", nome: "Despesas fixas"}]}),
            dre_metas: ok([{periodo: "2026-12", periodoNome: "dezembro de 2026", indicador: "vendas", nomeIndicador: "Vendas", vendedor: "", vendedorId: "", valor: "10,00", texto: "10,00"}]),
            dre_detalhe: ok({nome: "Vendas", quantidade: 1, total: "10,00", itens: [{data: "23/12/2026", descricao: "Venda", detalhe: "", valor: "10,00"}]}),
            usuarios_listar: ok([{id: "u1", nome: "Ana", ativo: true}]),
            codigo_de_recuperacao_ver: ok({codigo: "ABCD-EFGH", matriz: ["101", "010", "101"], loja: "Loja", computador: "Caixa 1", geradoEm: "23/12/2026"}),
            compra_abrir: ok(compra), compra_estornar: ok(Object.assign({}, compra, {situacao: "estornada"})),
            produto_abrir: ok(fichaDaPeca), inicio_copias: ok([{caminho: "/c", quando: "ontem", loja: "Loja"}]),
            precos_previa: ok({precisaConfirmar: true, lucros: [], alcancadas: 1, pecasComPrecoNovo: 1, precosNovos: 1, mudancas: [], previa: "x",
                deFora: {mudadasAMao: 0, precoAberto: 0, semCusto: 0, juntadas: 0, apagadas: 0, acimaDoLimite: 0}}),
            os_abrir: ok({id: "o1", situacao: "orcamento", atrasada: false, historico: [], numero: "12", clienteId: "c", cliente: "Ana", telefone: "", placa: "ABC1234",
                veiculo: "Fiat", km: "", defeito: "", diagnostico: "", observacoes: "", previsao: "", descontoTexto: "", mecanicoId: "", calculo: {itens: [], total: "0,00"}}),
            os_calcular: ok({itens: [], total: "0,00"}), mecanicos: ok([]),
            caixa_fechar_previa: ok({contado: "150,00", esperado: "150,00", diferenca: "0,00", certo: true}),
            conta_saida_previa: ok({ultimoGerente: false, esperando: null, permissoesParaDeixar: 0, gerentes: [], candidatos: [], escolhasRestantes: 3, lojaCheia: false,
                texto: "", textoSemEscolha: "", textoSemSenha: "", textoSoSairDaLoja: "", textoOutraConta: "", textoRascunhos: "Fica guardado."})
        }
        Api.chamados = []
        Api.volta.aceita = 0
        Tema.oculto = false
    }

    // ---- Achar as coisas ----
    function filhosDe(o) {
        const l = []
        for (const nome of ["contentData", "data", "children", "resources"])
            if (o[nome] !== undefined && o[nome] !== null && o[nome].length !== undefined)
                for (const f of Array.from(o[nome])) l.push(f)
        for (const nome of ["contentItem", "item", "currentItem", "background"])
            if (o[nome]) l.push(o[nome])
        return l
    }
    function achar(nome) {
        const vistos = new Set(), fila = [w]
        while (fila.length) {
            const o = fila.pop()
            if (!o || typeof o !== "object" || vistos.has(o)) continue
            vistos.add(o)
            if (o._prova === nome) return o
            for (const f of filhosDe(o)) fila.push(f)
        }
        return null
    }
    // A seção (ou a tela) onde a janelinha foi escrita.
    function dono(nome) { return achar(nome).parent }
    function todos(item, passa, lista) {
        lista = lista || []
        if (!item) return lista
        if (passa(item)) lista.push(item)
        for (const f of item.children) todos(f, passa, lista)
        return lista
    }
    function aVista(item) {
        for (let i = item; i; i = i.parent)
            if (!i.visible || i.opacity === 0) return false
        return true
    }
    function pilha() { return todos(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)[0] }
    function janelinhasAbertas() { return Array.from(ServicosDaTela.janelinhasAbertas || []) }
    function botoes(j) { return todos(j.contentItem, i => i.tipo !== undefined && i.altura !== undefined && i.text !== undefined && aVista(i) && i.enabled && i.width > 0) }

    // Tudo o que a pessoa (ou o núcleo) percebe: os pedidos, as janelinhas abertas, a tela e os textos à vista.
    function retrato() {
        const textos = todos(w.contentItem, i => typeof i.text === "string" && i.text !== "" && aVista(i)).concat(
                       todos(w.Overlay.overlay, i => typeof i.text === "string" && i.text !== "" && aVista(i)))
        return JSON.stringify([Api.chamados.length, janelinhasAbertas().map(j => j._prova + j.titulo), String(pilha().currentItem),
                               textos.map(i => i.text + (i.checked === true) + (i.tipo || ""))])
    }

    function limparTudo() {
        for (let i = 0; i < 8 && janelinhasAbertas().length; ++i) {
            for (const j of janelinhasAbertas().reverse()) j.close()
            wait(20)
        }
        if (typeof w.estado === "object")
            responder()
    }
    readonly property var casos: ({CASOS})

    function test_janelinha_data() {
        const l = []
        for (const n in casos) l.push({tag: n})
        return l
    }
    function abrirCaso(nome) {
        limparTudo()
        const c = casos[nome] || {}
        const tela = c.tela || ["TelaInicio", {}]
        w.trocarPara(tela[0], tela[1] || {})
        tryVerify(() => pilha().currentItem !== null && !pilha().busy, 2000)
        wait(80)
        const t = pilha().currentItem
        if (c.preparar) c.preparar(t)
        const j = c.qual ? c.qual(t) : achar(nome)
        verify(j, "não achei a janelinha " + nome + " em " + tela[0])
        if (c.abrir) c.abrir(j, t)
        else j.open()
        tryVerify(() => j.opened, 2000, "não abriu: " + nome)
        waitForRendering(j.contentItem)
        wait(40)
        return j
    }
    function test_janelinha(d) {
        const c = casos[d.tag]
        let quantos = 1
        for (let k = 0; k < quantos; ++k) {
            const j = abrirCaso(d.tag)
            const lista = botoes(j)
            quantos = lista.length
            if (k === 0) {
                abertas = abertas.concat([d.tag])
                console.log("JANELINHA", d.tag, JSON.stringify(lista.map(b => b.text)))
                if (c.botoes !== undefined)
                    compare(lista.map(b => b.text).sort(), c.botoes.slice().sort(), "os botões de " + d.tag)
                verify(j.height <= w.height && j.y >= 0 && j.x >= 0 && j.x + j.width <= w.width, "FORA_DA_JANELA")
            }
            const b = lista[k]
            if (!b) break
            // Dentro de um miolo que rola, primeiro ele fica à vista.
            for (let p = b.parent; p; p = p.parent)
                if (p instanceof Flickable && p.contentHeight > p.height + 1)
                    p.contentY = Math.max(0, Math.min(p.contentHeight - p.height, b.mapToItem(p.contentItem, 0, 0).y - 20))
            wait(20)
            const o = b.mapToItem(null, 0, 0)
            verify(o.x >= j.x - 0.5 && o.x + b.width <= j.x + j.width + 0.5 && o.y >= j.y && o.y + b.height <= j.y + j.height + 0.5, "BOTAO_CORTADO: " + b.text)
            let chegou = 0
            const texto = b.text, contar = () => { ++chegou }
            b.clicked.connect(contar)
            // Logo depois de gravar, os botões seguram o clique por um instante, de propósito (YVZ4).
            tryVerify(() => !ServicosDaTela.descartandoCliqueNaLista && !ServicosDaTela.conferindoLinhaDoToque, 2000)
            // Nada pode mudar sozinho enquanto se espera a resposta do botão: sem aviso de antes na tela, e ela parada.
            calarOAviso()
            let antes = ""
            tryVerify(() => { const parado = antes !== "" && retrato() === antes; antes = retrato(); return parado }, 2000, "a tela não parou")
            mouseClick(b)
            compare(chegou, 1, "O_CLIQUE_NAO_CHEGOU: " + d.tag + " › " + texto)
            // O aviso entra andando: com a máquina ocupada, leva mais do que 60 ms para aparecer.
            if (!(c.calados || []).includes(texto))
                tryVerify(() => retrato() !== antes, 2000, "BOTAO_MUDO: " + d.tag + " › " + texto)
            wait(60)
            ++cliques
        }
    }
    // Quando o núcleo aceita, o botão termina o que prometeu: a janelinha fecha. Aqui aparece o nome da tela tapado dentro
    // de uma função da janelinha (o recado de "deu certo", a lista que se relê).
    function test_da_certo_data() {
        return test_janelinha_data().filter(d => casos[d.tag].certo !== undefined)
    }
    function test_da_certo(d) {
        const c = casos[d.tag], j = abrirCaso(d.tag)
        for (const f of todos(j.contentItem, i => typeof i.focar === "function" && i.rotulo !== undefined && i.numerico !== undefined && i.senha !== true && aVista(i)))
            if (f.texto === "") f.texto = f.numerico ? "10,00" : "prova"
        const b = botoes(j).find(x => x.text === c.certo[0])
        verify(b, "não há o botão " + c.certo[0] + ": " + botoes(j).map(x => x.text))
        for (let p = b.parent; p; p = p.parent)
            if (p instanceof Flickable && p.contentHeight > p.height + 1)
                p.contentY = p.contentHeight - p.height
        tryVerify(() => !ServicosDaTela.descartandoCliqueNaLista && !ServicosDaTela.conferindoLinhaDoToque, 2000)
        Api.volta.aceita = 1
        Api.volta.dados = typeof c.certo[1] === "function" ? c.certo[1]() : c.certo[1]
        mouseClick(b)
        tryVerify(() => !j.visible, 2000, "NAO_TERMINOU: " + d.tag + " › " + c.certo[0])
    }
    // ---- A tela troca com a janelinha aberta (abrir-e-fechar, item 1) ----
    readonly property var perguntas: (PERGUNTAS)
    function oAviso() { return todos(w.contentItem, i => i.objectName === "cartaoDoAviso")[0] }
    // Só o recado das perguntas: abrir a janelinha com o núcleo de mentira já deixa outros avisos.
    function recados() {
        const a = oAviso()
        return (a.ativo ? [a.texto] : []).concat(a.fila.map(f => f.texto)).filter(x => x.indexOf("A tela mudou") >= 0)
    }
    function calarOAviso() {
        const a = oAviso()
        a.fila = []
        a.ativo = false
    }
    function trocarComElaAberta() {
        calarOAviso()
        verify(w.trocarPara("TelaInicio", {}))
        wait(60)
        return recados()
    }
    function test_a_tela_troca_data() { return nomes.concat(SEM_BOTAO).map(n => ({tag: n})) }
    function test_a_tela_troca(d) {
        verify(perguntas[d.tag] !== undefined, "SEM_CLASSE: diga em PERGUNTAS o que a janelinha pergunta, ou [] se ela só informa")
        const j = abrirCaso(d.tag)
        const titulos = perguntas[d.tag].map(x => '"' + x + '"').join(" e em ")
        const recado = trocarComElaAberta()
        // As do Main (o código de recuperação e o quadro da imagem) continuam abertas: não ficam para o caso seguinte.
        if (w.janelinhaViva(j))
            j.close()
        compare(recado, titulos === "" ? [] : ["A tela mudou antes da sua resposta em " + titulos + ". Nada foi feito."])
    }
    // A que grava e continua aberta (Metas, Categorias): "Nada foi feito" seria falso, e o que foi digitado depois de salvar
    // não some calado.
    function test_a_tela_troca_depois_de_gravar_data() { return ["MetasDre#1", "SecaoPagar#5"].map(n => ({tag: n})) }
    function test_a_tela_troca_depois_de_gravar(d) {
        const j = abrirCaso(d.tag)
        Api.gravou()
        verify(j.opened)
        compare(trocarComElaAberta(), ['A tela mudou antes de você terminar em "' + perguntas[d.tag][0]
                                       + '". Nada foi feito além do que você já tinha confirmado.'], "FALSO ou CALADA: ela já gravou")
    }
    // A conta nova foi criada de dentro da "Transferir": nela também, "Nada foi feito" seria falso.
    function test_a_tela_troca_com_uma_por_cima_que_gravou() {
        abrirCaso("SecaoContas#3")
        const cadastro = achar("SecaoContas#1")
        cadastro.abrirCom(null)
        tryVerify(() => cadastro.opened, 2000)
        Api.gravou()
        cadastro.close()
        wait(40)
        compare(trocarComElaAberta(), ['A tela mudou antes de você terminar em "Transferir de Caixa geral". Nada foi feito além do que você já tinha confirmado.'])
    }
    // A que abriu depois da gravação não fez nada, mas o recado é um só: o que vale para as duas.
    function test_a_tela_troca_com_uma_que_abriu_depois_da_gravacao() {
        const transferir = abrirCaso("SecaoContas#3")
        Api.gravou()
        const cadastro = achar("SecaoContas#1")
        cadastro.abrirCom(null)
        tryVerify(() => cadastro.opened, 2000)
        verify(transferir.opened)
        compare(trocarComElaAberta(), ['A tela mudou antes de você terminar em "Transferir de Caixa geral" e em "Nova conta da loja". '
                                       + 'Nada foi feito além do que você já tinha confirmado.'])
    }

    // Nenhuma janelinha do código ficou de fora.
    function test_zz_todas_abriram() {
        console.log("CLIQUES", cliques, "em", abertas.length, "janelinhas")
        compare(nomes.filter(n => !abertas.includes(n)), [])
        verify(cliques >= MINIMO, "poucos cliques: " + cliques)
    }
}
"""

# As janelinhas sem botão: nada para clicar (o quadro "Salvando a imagem…").
SEM_BOTAO = {"PrintDoCodigo#1": "o quadro enquanto a imagem do código é salva"}

# Em que tela mora cada uma e como ela abre lá (`j` é a janelinha, `t` a tela). Sem `abrir`, ela só se abre.
CASOS = {
    "AjusteEstoque#1": 'tela: ["TelaPeca", {produtoId: "p1"}], abrir: j => j.abrirCom("p1", "3", "UN"), certo: ["Ajustar", fichaDaPeca]',
    "ClassificarCategorias#1": 'tela: ["TelaPainel", {secao: "dre"}], abrir: j => j.abrir(), certo: ["Salvar", null]',
    "ConferirPrecos#1": 'tela: ["TelaPeca", {produtoId: "p1"}], abrir: j => j.reaplicar([{numero: 1, nome: "Revenda", lucroPadrao: "100"}], () => {})',
    "ConflitoCnpj#1": 'tela: ["TelaCompras"], abrir: j => j.mostrar({arquivo: "a.xml", lojaNome: "Loja", lojaDocumento: "1", destinatarioNome: "Outra", destinatarioDocumento: "2", emitenteNome: "D", emitenteDocumento: "3", numero: "42", emissao: "hoje", total: "10,00", itens: []}), certo: ["Descartar nota", null]',
    "DetalheDre#1": 'tela: ["TelaPainel", {secao: "dre"}], abrir: j => j.abrir("dre_detalhe", {}), botoes: []',
    "Dialogo#1": 'abrir: () => ServicosDaTela.confirmarDescarteOuAnotar("Descartar?", "Você mudou a ficha.", () => Api.responder("descartou"), () => { Api.responder("anotou"); return true })',
    "EmissaoFiscal#1": """tela: ["TelaFiscal"], qual: () => findChild(w.contentItem, "x") || achar("EmissaoFiscal#1"),
            preparar: () => { const e = dono("EmissaoFiscal#1"); e.pastaLida = "/n"; e.achado = {loja: null, descoberta: {lidas: 3, qrVersao3: false, identificadorCsc: null,
                candidatos: [{cnpj: "11", notas: 2, denegadas: 0, nome: "Loja"}], ignorados: [],
                crt: {valor: "1", outros: [], chaveDaNota: "35260611111111000111650010000000091000000091"}, series: [{modelo: 65, serie: 1, ambiente: 1, ultimoNumero: 9, notas: 2}]}} }""",
    "EscolhaDoRascunho#1": """abrir: j => { j.mostrar([{chave: "nome", rotulo: "Nome", agora: "a", anotado: "b"}], () => Api.responder("escolheu"), () => {}); j.marcar("nome", "agora") },
            botoes: ["Ficar com o de agora", "Usar o anotado", "Continuar"], calados: ["Ficar com o de agora"]""",
    "EscolherOpcao#1": """tela: ["TelaPessoa"], botoes: [],
            abrir: j => j.abrir(["a", "b"], 0), qual: t => Array.from(todos(t, i => i.combo !== undefined && aVista(i))[0].data).find(d => d && d.objectName === "escolherOpcao")""",
    "EscolherPeca#1": 'tela: ["TelaOrdem"], abrir: j => j.abrirCom("AMORT", ""), certo: ["Usar esta peça", null]',
    "EscolherUnidade#1": 'tela: ["TelaPeca", {produtoId: "p1"}], abrir: j => j.abrirCom("PC"), certo: ["Criar e usar", {sigla: "QD", lista: []}]',
    "EscolherUnidade#2": 'tela: ["TelaPeca", {produtoId: "p1"}], abrir: j => { achar("EscolherUnidade#1").abrirCom("PC"); j.abrirCom("KG", 0) }, certo: ["Apagar", {lista: [], pecas: 0, substituta: ""}]',
    # A de uma pendência, na aba da importação (T119): ela só existe depois que alguém a chama.
    "DescartarPendencia#1": 'tela: ["TelaPecas"], qual: t => { const i = t.importacao(); i.abrirCom(); tryVerify(() => i.liberada, 2000); i.irParaAba("pendencias"); '
                            'const a = findChild(i.contentItem, "pendenciasDaImportacao"); a.aberta = {id: "x1", descricao: "PASTILHA", codigoFornecedor: "FR-1", numeroNfe: "9", candidatos: []}; '
                            'a.descartar(); return achar("DescartarPendencia#1") }, abrir: () => {}, certo: ["Descartar", {loteId: "l1", ligacao: "descartada", pendentes: 0}]',
    "ImportarCadastros#1": 'tela: ["TelaPecas"], qual: t => t.importacao(), abrir: j => j.abrirCom(), calados: ["Escolher arquivos", "Escolher uma pasta"]',
    "JanelaDaSaida#1": 'abrir: j => j.abrir("sair_da_loja"), botoes: ["Sair da loja"]',
    "JanelaOfertasDePermissoes#1": 'abrir: j => j.abrir([{de: "cb", nome: "Bia", quantas: 5}]), botoes: ["Agora não", "Aceitar"]',
    "Main#1": 'abrir: () => w.mostrarCodigoDeRecuperacao()',
    "MetasDre#1": 'tela: ["TelaPainel", {secao: "dre"}], abrir: j => j.abrir()',
    "PedirGerente#1": 'abrir: j => j.paraChamada("x", {}, "Só o gerente pode: apagar uma peça.", () => Api.responder("feito"), () => {})',
    "PerguntaMotivo#1": 'tela: ["TelaTrocas"], abrir: j => j.perguntar("Cancelar?", "", "Cancelar o vale", m => ({ok: false, erro: "Diga o motivo."}))',
    "SecaoCheques#1": 'tela: ["TelaFinanceiro", {secao: "cheques"}], abrir: j => j.abrirCom({id: "x1", numero: "77", clienteId: ""}), certo: ["Depositar", null]',
    "SecaoCheques#2": 'tela: ["TelaFinanceiro", {secao: "cheques"}], abrir: j => j.abrirCom({id: "x1", numero: "77", clienteId: "c1"}), certo: ["Registrar", null]',
    "SecaoComissoes#1": 'tela: ["TelaFinanceiro", {secao: "comissoes"}], abrir: j => { j.abrirCom({usuarioId: "u1", nome: "Ana"}); j.jaFechado = "f1" }',
    "SecaoContas#1": 'tela: ["TelaFinanceiro", {secao: "contas"}], abrir: j => j.abrirCom(null), certo: ["Salvar", "b1"]',
    "SecaoContas#2": 'tela: ["TelaFinanceiro", {secao: "contas"}], abrir: j => j.abrirCom("saida"), certo: ["Lançar", null]',
    "SecaoContas#3": 'tela: ["TelaFinanceiro", {secao: "contas"}], abrir: j => j.abrirCom(), certo: ["Transferir", null]',
    "SecaoContas#4": 'tela: ["TelaFinanceiro", {secao: "contas"}], abrir: j => j.abrirCom(), certo: ["Conferir", "0,00"]',
    "SecaoEncomendas#1": 'tela: ["TelaEstoque", {secao: "encomendas"}], abrir: j => j.abrir(), certo: ["Anotar encomenda", {numero: "9"}]',
    "SecaoNotasFiscais#1": """tela: ["TelaFiscal"], preparar: () => { dono("SecaoNotasFiscais#1").detalhe = {explicacao: "A SEFAZ recusou.", pedeConsulta: false, cstat: "539", motivo: "Duplicidade",
                xmlNome: "", chave: "", eventos: [], podeDescartar: true, nota: {id: "n1", modelo: 65, numero: 9, serie: 1, estado: "rejeitada", valor: "10,00", quando: ""}} }""",
    "SecaoNotasFiscais#2": 'tela: ["TelaFiscal"], preparar: () => { dono("SecaoNotasFiscais#2").troca = {ambiente: 1, impedimentos: []} }',
    "SecaoPagar#1": 'tela: ["TelaFinanceiro", {secao: "pagar"}], abrir: j => j.abrirCom(), certo: ["Lançar", [1]]',
    "SecaoPagar#2": 'tela: ["TelaFinanceiro", {secao: "pagar"}], abrir: j => j.abrirCom(contaPaga), calados: ["Boleto"], certo: ["Pagar", null]',
    "SecaoPagar#3": 'tela: ["TelaFinanceiro", {secao: "pagar"}], abrir: j => j.abrirCom("c1")',
    "SecaoPagar#4": 'tela: ["TelaFinanceiro", {secao: "pagar"}], abrir: j => j.abrirCom(contaPaga), certo: ["Salvar", {parcela: contaPaga, pagamentos: []}]',
    "SecaoPagar#5": 'tela: ["TelaFinanceiro", {secao: "pagar"}], abrir: j => j.abrirCom()',
    "TelaBoasVindas#1": 'tela: ["TelaBoasVindas"]',
    "TelaCaixa#1": 'tela: ["TelaCaixa"], abrir: j => j.abrirCom("sangria"), certo: ["Confirmar", null]',
    "TelaCaixa#2": 'tela: ["TelaCaixa"], abrir: j => j.abrirCom(), certo: ["Salvar", {texto: "Caixa da loja aberto"}]',
    "TelaCaixa#3": 'tela: ["TelaCaixa"], abrir: j => j.abrirCom()',
    "TelaCompra#1": 'tela: ["TelaCompra", {compraId: "k1"}]',
    "TelaCompra#2": 'tela: ["TelaCompra", {compraId: "k1"}], certo: ["Estornar", null]',
    "TelaCompras#1": 'tela: ["TelaCompras"]',
    "TelaConfiguracoes#1": 'tela: ["TelaConfiguracoes"], abrir: j => j.solicitar("x", {}, "", () => {}, null)',
    "TelaDevolucao#1": 'tela: ["TelaDevolucao", {vendaId: "v1"}], preparar: t => { t.feita = {id: "d1", numero: "3", total: "10,00"} }',
    "TelaFiscal#1": 'tela: ["TelaFiscal"]',
    "TelaFiscal#2": 'tela: ["TelaFiscal"]',
    "TelaOrdem#1": 'tela: ["TelaOrdem", {osId: "o1"}], certo: ["Salvar rascunho", () => Api.respostas.os_abrir.dados]',
    "TelaPeca#1": 'tela: ["TelaPeca", {produtoId: "p1"}], certo: ["Criar", {variacao: "G", codigo: "9"}]',
    "TelaPendenciasXml#1": 'tela: ["TelaPendenciasXml"]',
    "TelaPendenciasXml#2": """tela: ["TelaPendenciasXml"], preparar: t => {
                t.tri = {itens: [{pendenciaId: "x1", id: "x1", destino: "escolha", motivo: "gtin_ambiguo", candidatas: [], notas: []}], porFornecedor: {}, porMotivo: {gtin_ambiguo: 1}, resumo: {}, impressao: "i",
                         contagem: {certezas: 0, novas: 0, escolhas: 1, gerente: 0}}
                t.opcaoMarcada = 0 }""",
    "TelaReceber#1": 'tela: ["TelaReceber"], abrir: j => j.abrirCom()',
    "TelaReceber#2": 'tela: ["TelaReceber"], abrir: j => { j.recibo = {id: "r1", valor: "10,00", troco: "0,00", continuaDevendo: "0,00"}; j.open() }',
    "TelaReceber#3": 'tela: ["TelaReceber"], abrir: j => j.abrirCom({clienteId: "c1", nome: "Marina"})',
    "TelaVenda#1": 'tela: ["TelaVenda", {vendaId: "v1"}], certo: ["Cancelar venda", null]',
    "TelaVender#1": 'tela: ["TelaVender"]',
    "TelaVender#2": 'tela: ["TelaVender"], abrir: (j, t) => { t.ultimaVenda = {id: "v1", numero: "9", total: "10,00", troco: "0,00", pagamentos: [], parcelas: []}; j.open() }',
    "TelaVender#3": 'tela: ["TelaVender"], abrir: j => j.abrirCom()',
}
MINIMO = 80

# O que cada uma pergunta, no recado de quando a tela troca antes da resposta. [] é a que só informa: "Nada foi feito" seria
# falso nela.
PERGUNTAS = {
    "AjusteEstoque#1": ["Ajustar estoque"],
    "ClassificarCategorias#1": ["Classificar categorias"],
    "ConferirPrecos#1": ["Confira os preços"],
    "ConflitoCnpj#1": ["CNPJ da nota é diferente"],
    "DescartarPendencia#1": ["Importar cadastros por XML", "Descartar a pendência"],
    "DetalheDre#1": [],
    "Dialogo#1": ["Descartar?"],
    "EmissaoFiscal#1": ["O que achei nas notas da loja"],
    "EscolhaDoRascunho#1": ["O cadastro mudou"],
    "EscolherOpcao#1": ["UF"],
    "EscolherPeca#1": ["Qual é a peça?"],
    "EscolherUnidade#1": ["Unidade"],
    "EscolherUnidade#2": ["Unidade", "Apagar a unidade KG"],
    "ImportarCadastros#1": ["Importar cadastros por XML"],
    "JanelaDaSaida#1": ["Sair da loja"],
    "JanelaOfertasDePermissoes#1": ["Permissões para você"],
    "Main#1": [],
    "MetasDre#1": ["Metas"],
    "PedirGerente#1": ["Senha do gerente"],
    "PerguntaMotivo#1": ["Cancelar?"],
    "PrintDoCodigo#1": [],
    "SecaoCheques#1": ["Depositar o nº 77"],
    "SecaoCheques#2": ["Cheque nº 77 devolvido"],
    "SecaoComissoes#1": ["Fechar comissão de Ana"],
    "SecaoContas#1": ["Nova conta da loja"],
    "SecaoContas#2": ["Saída de Caixa geral"],
    "SecaoContas#3": ["Transferir de Caixa geral"],
    "SecaoContas#4": ["Conferir saldo"],
    "SecaoEncomendas#1": ["Nova encomenda"],
    "SecaoNotasFiscais#1": [],
    "SecaoNotasFiscais#2": ["Voltar para a homologação"],
    "SecaoPagar#1": ["Lançar conta a pagar"],
    "SecaoPagar#2": ["Pagar Aluguel"],
    "SecaoPagar#3": [],
    "SecaoPagar#4": ["Corrigir a conta"],
    "SecaoPagar#5": ["Categorias"],
    "TelaBoasVindas#1": ["Restaurar a loja"],
    "TelaCaixa#1": ["Sangria"],
    "TelaCaixa#2": ["Caixa da loja toda"],
    "TelaCaixa#3": ["Fechar o caixa"],
    "TelaCompra#1": ["Conferência no portal da NF-e"],
    "TelaCompra#2": ["Estornar a compra?"],
    "TelaCompras#1": ["Trazer notas de compra pelo XML"],
    "TelaConfiguracoes#1": ["Senha do gerente"],
    "TelaDevolucao#1": [],
    "TelaFiscal#1": ["Ligar o fiscal neste computador"],
    "TelaFiscal#2": ["Nova regra de ST"],
    "TelaOrdem#1": ["Sair da OS?"],
    "TelaPeca#1": ["Tamanho ou cor"],
    "TelaPendenciasXml#1": ["Não é peça nova?"],
    "TelaPendenciasXml#2": ["Fazer o mesmo nestes 0?"],
    "TelaReceber#1": ["Receber de "],
    "TelaReceber#2": [],
    "TelaReceber#3": ["Lançar dívida"],
    "TelaVenda#1": ["Cancelar a venda?"],
    "TelaVender#1": ["Receber R$ 0,00"],
    "TelaVender#2": [],
    "TelaVender#3": ["Salvar como orçamento"],
}


def com_nomes(raiz):
    """As fontes com um nome de prova em cada Painel, na mesma linha, e a lista dos nomes."""
    novas, nomes = {}, []
    for nome, texto in bancada.fontes(raiz).items():
        n = 0

        def marcar(m):
            nonlocal n
            n += 1
            nomes.append(f"{nome}#{n}")
            return f'{m[1]}Painel {{ readonly property string _prova: "{nome}#{n}"'
        mudado = re.sub(r"^( *)Painel \{", marcar, texto, flags=re.M)
        if n:
            novas[nome] = mudado
    return novas, nomes


if __name__ == "__main__":
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else AQUI.parents[1]
    extras, nomes = com_nomes(raiz)
    pedidos = [n for n in nomes if n not in SEM_BOTAO]
    cena = (CENA.replace("NOMES", json.dumps(pedidos)).replace("SEM_BOTAO", json.dumps(list(SEM_BOTAO))).replace("MINIMO", str(MINIMO))
            .replace("(PERGUNTAS)", "(" + json.dumps(PERGUNTAS, ensure_ascii=False) + ")")
            .replace("{CASOS}", "{" + ",\n        ".join(f'"{n}": {{{CASOS.get(n, "")}}}' for n in pedidos) + "}"))
    raise SystemExit(bancada.rodar(raiz, cena, api=API, extras=dict(extras, Sistema=SISTEMA), casos=["JanelinhasTelas024::" + c for c in sys.argv[2:]], tempo=600))
