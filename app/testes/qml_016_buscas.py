"""R8. Telas e pilha reais com as respostas de uma loja de teste."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = r"""
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    name: "BuscaPilulas"
    when: windowShown
    property var w
    property var pilha
    property var linhas
    property bool recusar: false
    property int falhas: 0
    property bool lendoPendente: false
    property string sessaoTeste: "primeira"
    onSessaoTesteChanged: if (w) w.estado = Object.assign({},w.estado,{geracaoBusca:sessaoTeste})

    // A folha e os filtros não podem dividir a chave com a busca.
    function chave(tela) { return tela.startsWith("busca/") ? tela.slice(6) : "estado/" + tela }
    function ok(dados) { return {ok: true, dados: dados} }
    function copiar(v) { return JSON.parse(JSON.stringify(v)) }
    function initTestCase() {
        Api.respostas = {
            lembranca_ler: d => {
                if (d.tela.startsWith("busca/") && falhas > 0) {
                    falhas--
                    return {ok: false}
                }
                return ok({de: "ana", pendente: lendoPendente, geracaoBusca: d.tela.startsWith("busca/") ? sessaoTeste : "", estado: copiar(linhas[chave(d.tela)] || null)})
            },
            lembranca_guardar: d => {
                if (recusar || d.de !== "ana")
                    return {ok: false}
                if (d.geracaoBusca && d.geracaoBusca !== sessaoTeste)
                    return ok({superada:true})
                linhas[chave(d.tela)] = copiar(d.estado)
                return ok({guardado: d.estado !== null, apagado: d.estado === null})
            },
            menu: ok({todos: []}), avisos_do_dia: ok([]), permissao: ok({pode: true}),
            estoque_sugestao: ok({itens: [], encomendas: [], diasCompra: 30, janela: 90, acabou: 0,
                                  acabando: 0, abaixoMinimo: 0, custoTotal: "0,00"}),
            estoque_parados: ok({dias: 180, quantidade: 0, valor: "0,00", resultados:false, nuncaVenderam: 0, itens: []}),
            estoque_mais_vendidos: ok({dias: 90, total: "0,00", lucro: "0,00", resultados:false, pecas: 0, itens: [],
                                        curvaA: 0, curvaB: 0, curvaC: 0}),
            encomendas_painel: ok({aPedir: 0, pedidas: 0, chegaram: 0, semAviso: 0, encomendas: []}),
            pessoas_buscar: ok({itens: [], total: 0}), produtos_buscar: ok({itens: [], total: 0, temMais: false}),
            pagar_painel: ok({total: "0,00", vencido: "0,00", venceHoje: "0,00", vence7Dias: "0,00", parcelas: []}),
            cheques_painel: ok({emCarteira: "0,00", quantosEmCarteira: 0, bonsAteHoje: "0,00",
                                proximos30Dias: "0,00", devolvidos: "0,00", cheques: []}),
            receber_painel: ok({clientes: [], total: "0,00", vencido: "0,00", venceHoje: "0,00", vence7Dias: "0,00"}),
            vendas_listar: ok([]), devolucoes_listar: ok([]), vales_abertos: ok([]),
            os_listar: ok({itens: [], contagem: {abertas: 0, prontas: 0, atrasadas: 0}}),
            compras_listar: ok([]), compras_contagem: ok({aguardandoAutorizacao: 1, negadas: 1}),
            compras_espera: ok({arquivos:[],notas:[],recusados:[]}),
            usuarios_listar: ok([]), dre_indicadores: ok(null), formas_pagamento: ok([]),
            caixa_estado: ok({aberto: false, lojaToda: false, caixa: "Caixa 1", historico: []})
        }
        linhas = ({})
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        verify(w)
        w.showNormal()
        w.width = 1366
        w.height = 880
        // As margens são medidas com a janela inteira para a lista, e o recado de uma delas sai no cartão do alto. O vão dos
        // avisos tira a altura dele da tela, e isso é provado em qml_023_abismo.
        w.abismoLigado = false
        Api.esperaTerminou()
        w.estado = {geracaoBusca:sessaoTeste, usuario: {id: "ana", nome: "Ana", gerente: true}, loja: "Teste", caixa: "1"}
        verify(w.trocarPara("TelaInicio"))
        pilha = achar(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)
        verify(pilha)
    }
    function cleanupTestCase() { w.visible = false; w.destroy() }
    function init() {
        recusar = false
        falhas = 0
        sessaoTeste = "primeira"
        linhas = ({})
        verify(w.trocarPara("TelaInicio"))
        Api.chamados = []
    }
    function achar(item, serve) {
        if (!item || !item.visible)
            return null
        if (serve(item))
            return item
        for (const filho of item.children) {
            const achou = achar(filho, serve)
            if (achou)
                return achou
        }
        return null
    }
    function abrir(nome, props) {
        w.abrir(nome, props || {})
        tryVerify(() => !pilha.busy && String(pilha.currentItem).startsWith(nome), 5000, nome)
    }
    function voltar() {
        const antes = pilha.depth
        w.retornar(false)
        tryVerify(() => !pilha.busy && pilha.depth === antes - 1, 5000)
    }
    function campo() {
        const c = achar(pilha.currentItem, i => i.busca === true && !!i.entrada)
        verify(c, "sem busca em " + pilha.currentItem)
        return c
    }
    function escolher(id) {
        const g = achar(pilha.currentItem, i => typeof i._escolher === "function" && Array.isArray(i.modelo) && i.modelo.some(m => m.id === id))
        verify(g, "sem a pílula " + id)
        g._escolher(id)
    }
    function ultimo(cmd) {
        const p = Api.chamados.filter(x => x.cmd === cmd).pop()
        verify(p, "faltou a consulta " + cmd)
        return p.dados
    }

    function verificarSemTrabalho() {
        verify(!Api.chamados.some(x => x.cmd === "trabalho_guardar"))
    }

    function test_conferencia_de_etiquetas() {
        const pessoal = {textos: {"etiquetas/pecas": "correia"}, vistas: {etiquetas: "pecas"}}
        linhas.TelaEtiquetas = copiar(pessoal)
        abrir("TelaEtiquetas", {trabalhoDesativadoId: "t1", rascunhoRecuperado: {
            resumo: {id: "t1", usuarioId: "bia", usuarioAtivo: false}, estado: {itens: [], inicio: 3}}})
        compare(pilha.currentItem.inicio, 3)
        compare(campo().texto, "")
        campo().texto = "filtro"
        w.voltar()
        tryVerify(() => !pilha.busy && pilha.depth === 1)
        verify(!Api.chamados.some(p => ["lembranca_ler", "lembranca_guardar"].includes(p.cmd) && p.dados.tela === "busca/TelaEtiquetas"))
        compare(linhas.TelaEtiquetas, pessoal)
        abrir("TelaEtiquetas")
        compare(campo().texto, "correia")
    }

    function test_etiquetas_peca_indicada() {
        linhas.TelaEtiquetas = {textos: {"etiquetas/pecas":"codigo-antigo"}, vistas: {etiquetas:"pecas"}}
        Api.respostas.etiqueta_previa = d => ok({produtoId:d.id,nome:"Peça",preco:"10,00",codigo:"1",barras:"1",textoBarras:"1"})
        abrir("TelaEtiquetas", {produtoId:"indicada"})
        compare(campo().texto, "")
        compare(pilha.currentItem.itens[0].etiqueta.produtoId, "indicada")
        compare(linhas.TelaEtiquetas.textos["etiquetas/pecas"], "codigo-antigo")
    }

    Component { id: destinos; DestinosDosAvisos {} }
    function test_aviso_de_ordem_data() {
        return [{tag:"atrasadas", quais:"abertas"}, {tag:"prontas", quais:"prontas"}]
    }
    function test_aviso_de_ordem(d) {
        linhas.TelaOrdens = {textos: {"ordens/prontas":"uno", "ordens/abertas":"gol"}, vistas: {ordens:"prontas"}}
        pilha.currentItem.menu = {todos:[{id:"oficina",disponivel:true,nome:"Oficina"}]}
        const caminho = destinos.createObject(w)
        caminho.levar({funcao:"oficina", vista:d.quais}, {id:"oficina_"+d.tag})
        caminho.destroy()
        tryVerify(() => !pilha.busy && String(pilha.currentItem).startsWith("TelaOrdens"))
        compare(pilha.currentItem.quais, d.quais)
        compare(campo().texto, "")
        compare(ultimo("os_listar"), {quais:d.quais, texto:""})
        campo().texto = "atual"
        compare(linhas.TelaOrdens.textos["ordens/"+d.quais], "atual")
        compare(linhas.TelaOrdens.vistas.ordens,d.quais)
    }
    function test_apagar_ultima_letra() {
        abrir("TelaOrdens")
        campo().texto = "a"
        recusar = true
        campo().texto = ""
        compare(linhas.TelaOrdens.textos["ordens/abertas"], "a")
        recusar = false
        tryVerify(() => linhas.TelaOrdens.textos["ordens/abertas"] === "",3000)
        wait(700)
        compare(linhas.TelaOrdens.textos["ordens/abertas"], "")
    }

    function test_etiquetas_sobre_etiquetas() {
        abrir("TelaEtiquetas")
        campo().texto = "  correia  "
        const primeira = copiar(linhas.TelaEtiquetas)
        w.abrirBuscaLivreF11()
        tryVerify(() => !pilha.busy && String(pilha.currentItem).startsWith("TelaPecas"), 5000)
        const botao = achar(pilha.currentItem, i => i.text === "Etiquetas" && typeof i.clicked === "function")
        verify(botao)
        botao.clicked()
        tryVerify(() => !pilha.busy && String(pilha.currentItem).startsWith("TelaEtiquetas"), 5000)
        campo().texto = "filtro"
        const duas = copiar(linhas.TelaEtiquetas)
        voltar()
        compare(linhas.TelaEtiquetas, primeira, "ainda em Peças, a primeira busca precisa estar no disco")
        voltar()
        compare(campo().texto, "  correia  ")
        voltar()
        compare(linhas.TelaEtiquetas, null)

        // A queda ocorreu enquanto as duas telas estavam abertas.
        linhas.TelaEtiquetas = duas
        abrir("TelaEtiquetas")
        compare(campo().texto, "  correia  ")
        abrir("TelaEtiquetas")
        compare(campo().texto, "filtro")
        voltar()
        compare(linhas.TelaEtiquetas, primeira)
        voltar()
        compare(linhas.TelaEtiquetas, null)
    }

    function test_duas_visitas_aguardando_a_ponte_data() {
        return [{tag:"aguarda as duas"},{tag:"volta antes de gravar", volta:true},{tag:"falha tardia", falha:true}]
    }
    function test_duas_visitas_aguardando_a_ponte(d) {
        abrir("TelaEtiquetas")
        const enviados = []
        let ocupada = !d.falha
        Sistema.enviarBusca = p => {
            if (ocupada) return 0
            enviados.push(p)
            return enviados.length
        }
        try {
            campo().texto = "correia"
            abrir("TelaEtiquetas")
            ocupada = !!d.volta
            campo().texto = "filtro"
            if (d.volta) {
                voltar()
                ocupada = false
            }
            if (d.falha)
                Sistema.memorizou(1,false,30)
            const chave = "etiquetas/pecas"
            const itens = () => enviados.filter(p => p.estado.sobrepostas?.[0]?.textos?.[chave] === "filtro")
            tryVerify(() => itens().length > 0,3000)
            wait(600)
            compare(enviados[0].estado.textos[chave],"correia")
            verify(!enviados[0].estado.sobrepostas)
            const ultima = enviados[enviados.length-1].estado
            compare(ultima.textos[chave],"correia")
            if (d.volta)
                verify(!ultima.sobrepostas)
            else
                compare(ultima.sobrepostas?.[0]?.textos?.[chave],"filtro")
            for (let i=1;i<=enviados.length;i++) Sistema.memorizou(i,true,20)
            if (!d.volta)
                voltar()
            compare(campo().texto,"correia")
        } finally {
            Sistema.enviarBusca = null
        }
    }

    function test_f11_antes_da_confirmacao() {
        abrir("TelaOrdens")
        const pedidos = []
        Sistema.enviarBusca = d => {
            pedidos.push(d)
            return pedidos.length
        }
        try {
            campo().texto = "rolam"
            compare(pedidos.length,1)
            w.abrirBuscaLivreF11()
            tryVerify(() => !pilha.busy && String(pilha.currentItem).startsWith("TelaPecas"),5000)
            linhas.TelaOrdens = copiar(pedidos[0].estado)
            Sistema.memorizou(1,true,25)
            voltar()
            compare(campo().texto,"rolam")
            campo().texto = "rolamento"
            compare(pedidos[pedidos.length - 1].estado.textos["ordens/abertas"],"rolamento")
            voltar()
            Sistema.memorizou(pedidos.length,false,20)
            wait(800)
            compare(linhas.TelaOrdens,null)
        } finally {
            Sistema.enviarBusca = null
        }
    }

    function test_retomada_e_f11() {
        abrir("TelaOrdens")
        campo().texto = "gol"
        escolher("prontas")
        campo().texto = "uno"
        const antes = copiar(linhas)
        w.abrirBuscaLivreF11()
        tryVerify(() => !pilha.busy && String(pilha.currentItem).startsWith("TelaPecas"), 5000)
        compare(linhas, antes)
        voltar()
        compare(campo().texto, "uno")
        voltar()
        compare(linhas.TelaOrdens, null)
        linhas = antes
        abrir("TelaOrdens")
        compare(campo().texto, "uno")
        escolher("abertas")
        compare(campo().texto, "gol")
    }

    function test_edicoes_em_pilulas_antes_da_leitura() {
        linhas.TelaOrdens = {textos: {"ordens/prontas":"original"}, vistas:{ordens:"abertas"}}
        falhas = 1000
        abrir("TelaOrdens")
        const enviados = []
        Sistema.enviarBusca = p => {
            enviados.push(p)
            return enviados.length
        }
        try {
            campo().texto = "a"
            escolher("prontas")
            campo().texto = "b"
            compare(enviados.length,0)
            falhas = 0
            tryVerify(() => enviados.length >= 2,3000)
            compare(enviados[0].estado.textos["ordens/abertas"],"a")
            compare(enviados[0].estado.textos["ordens/prontas"],"original")
            compare(enviados[enviados.length-1].estado.textos["ordens/prontas"],"b")
            for (let n=1;n<=enviados.length;n++)
                Sistema.memorizou(n,true,10)
        } finally {
            Sistema.enviarBusca = null
        }
    }

    function test_ponte_na_troca_de_pilula_data() {
        return [{tag:"recusa inicial"}, {tag:"falha da confirmacao", aceitou:true}]
    }
    function test_ponte_na_troca_de_pilula(d) {
        abrir("TelaEstoque")
        const enviados = []
        let ocupada = !d.aceitou
        Sistema.enviarBusca = p => {
            if (ocupada) return 0
            enviados.push(p)
            return enviados.length
        }
        try {
            for (const t of ["a","ab","a"])
                campo().texto = t
            if (d.aceitou) {
                compare(enviados.length,3)
                linhas.TelaEstoque = copiar(enviados[2].estado)
                lendoPendente = true
                ocupada = true
            }
            escolher("fornecedores")
            compare(campo().texto,"")
            lendoPendente = false
            if (d.aceitou) {
                linhas.TelaEstoque = null
                Sistema.memorizou(1,true,10)
                Sistema.memorizou(2,true,10)
                Sistema.memorizou(3,false,10)
            }
            ocupada = false
            tryVerify(() => enviados.length >= (d.aceitou ? 4 : 3),3000)
            compare(enviados.slice(0,3).map(p => p.estado.textos["comprar/"]).join("|"),"a|ab|a")
            compare(enviados[enviados.length-1].estado.textos["comprar/"],"a")
            linhas.TelaEstoque = copiar(enviados[enviados.length-1].estado)
            Sistema.memorizou(enviados.length,true,15)
            escolher("estoque")
            compare(campo().texto,"a")
        } finally {
            lendoPendente = false
            Sistema.enviarBusca = null
        }
    }

    function test_estoque_e_fornecedores() {
        abrir("TelaEstoque")
        const b = campo()
        b.focarSempre()
        tryVerify(() => b.entrada.activeFocus)
        keyClick(Qt.Key_X)
        compare(ultimo("lembranca_guardar").estado.textos["comprar/"], "x", "sem esperar a lista")
        campo().texto = "  óleo  "
        escolher("fornecedores")
        compare(campo().texto, "")
        campo().texto = "Sul"
        escolher("estoque")
        compare(campo().texto, "  óleo  ")
        compare(ultimo("estoque_sugestao").texto, "  óleo  ")
        escolher("encomendas")
        campo().texto = "Ana"
        escolher("todas")
        compare(campo().texto, "")
        campo().texto = "Bia"
        escolher("fornecedores")
        compare(campo().texto, "Sul")
        escolher("estoque")
        compare(campo().texto, "Bia")
        escolher("abertas")
        compare(campo().texto, "Ana")
        escolher("comprar")
        campo().texto = ""
        escolher("parados")
        campo().texto = "filtro"
        escolher("comprar")
        compare(campo().texto, "")
        escolher("parados")
        compare(campo().texto, "filtro")
        escolher("fornecedores")
        voltar()
        compare(linhas.TelaEstoque, null)
        abrir("TelaEstoque")
        compare(campo().texto, "")
        escolher("fornecedores")
        compare(campo().texto, "")
    }

    function test_ver_todos_no_estoque() {
        const periodo = {total: "0,00", vendas: 0, ticket: "0,00"}
        Api.respostas.painel_resumo = ok({hoje: periodo, mes: periodo, ano: periodo, mesNome: "dezembro",
            anoNumero: 2026, resultados: false, semCusto: 0, porDia: [], porMes: [], porHora: [],
            formas: [], maisVendidos: [{nome: "Vela", valor: "10,00"}], vendedores: [], financeiro: false,
            aReceber: "0,00", receberVencido: "0,00"})
        linhas.TelaEstoque = {textos: {"vendidos/90/valor": "pneu", "vendidos/30/quantidade": "óleo"},
                              vistas: {estoque: "vendidos", vendidos: "30/quantidade"}}
        abrir("TelaPainel")
        const mais = achar(pilha.currentItem, i => i.text === "Mais vendidos" && typeof i.clicked === "function")
        verify(mais)
        mais.clicked()
        const ver = achar(pilha.currentItem, i => i.text === "Ver todos no Estoque" && typeof i.clicked === "function")
        verify(ver)
        ver.clicked()
        tryVerify(() => !pilha.busy && String(pilha.currentItem).startsWith("TelaEstoque"))
        compare(pilha.currentItem.secao, "vendidos")
        compare(campo().texto, "")
        compare(linhas.TelaEstoque.vistas, {estoque: "vendidos", vendidos: "30/quantidade"})
        const consultas = Api.chamados.filter(p => p.cmd === "estoque_mais_vendidos")
        verify(consultas.length > 0 && consultas.every(p => p.dados.texto === "" && p.dados.dias === 90 && p.dados.ordem === "valor"))
        escolher("30")
        escolher("quantidade")
        compare(campo().texto, "óleo")
        escolher("90")
        escolher("valor")
        compare(campo().texto, "pneu")
    }

    function test_balcao_conferencia_data() {
        return [{tag: "venda", tela: "TelaVender", opcao: "vender", texto: "3*vela"},
                {tag: "recebimento", tela: "TelaReceber", opcao: "receber", texto: " Bia "}]
    }
    function test_balcao_conferencia(d) {
        const chave = "balcao/" + d.opcao
        const antigo = {busca: d.texto, carrinho: [], marcadas: []}
        const pessoal = {textos: {[chave]: "minha"}, vistas: {balcao: d.opcao}}
        for (const existente of [null, pessoal]) {
            linhas.TelaVender = copiar(existente)
            Api.chamados = []
            abrir(d.tela, {trabalhoDesativadoId: "t1",
                  rascunhoRecuperado: {resumo: {id: "t1", usuarioId: "bia", usuarioAtivo: false}, estado: copiar(antigo)}})
            compare(campo().texto, d.texto)
            compare(linhas.TelaVender, existente)
            campo().texto += "x"
            verify(!("busca" in pilha.currentItem.coletarRetrato()))
            const antes = pilha.depth
            w.voltar()
            tryVerify(() => !pilha.busy && pilha.depth === antes - 1)
            compare(linhas.TelaVender, existente)
            verify(!Api.chamados.some(p => ["lembranca_ler","lembranca_guardar"].includes(p.cmd) && p.dados.tela === "busca/TelaVender"))
            verificarSemTrabalho()
        }
        linhas.TelaVender = null
        abrir(d.tela, {rascunhoRecuperado: {resumo: {usuarioId: "ana"}, estado: antigo}})
        compare(campo().texto, d.texto)
        compare(linhas.TelaVender.textos[chave], d.texto)
        voltar()
        compare(linhas.TelaVender, null)
    }

    function test_vender_com_destino_data() {
        return ["osId", "encomendaId", "orcamentoId", "valeId"].map(id => ({tag: id}))
    }
    function test_vender_com_destino(d) {
        const salva = {textos: {"balcao/vender": "vela", "balcao/receber": "Ana"}, vistas: {balcao: "receber"}}
        linhas.TelaVender = copiar(salva)
        const item = {produtoId: "p", preco: "10,00", quantidade: "1", desconto: ""}
        const origem = ok({[d.tag]: "1", numero: 1, clienteId: "c", clienteNome: "Bia", desconto: "", itens: [item]})
        const antes = Api.respostas
        Api.respostas = Object.assign({}, antes, {
            os_para_venda: origem, encomenda_para_venda: origem, orcamento_carregar: origem,
            vales_abertos: ok([{id: "1", numero: 1, saldo: "10,00", clienteId: "c", cliente: "Bia"}]),
            venda_calcular: ok({itens: [Object.assign({descricao: "Filtro", total: "10,00"}, item)], quantidadeItens: "1",
                                subtotal: "10,00", total: "10,00", descontoItens: "0,00", erroDesconto: "", erroEncomenda: ""})
        })
        try {
            abrir("TelaVender", {[d.tag]: "1"})
            compare(pilha.currentItem.clienteId, "c")
            compare(pilha.currentItem.carrinho, d.tag === "valeId" ? [] : [item])
            compare(campo().texto, "")
            verify(!Api.chamados.some(p => p.cmd === "produtos_buscar"))
            compare(linhas.TelaVender, salva)
            campo().texto = "  óleo  "
            compare(linhas.TelaVender.textos, {"balcao/vender": "  óleo  ", "balcao/receber": "Ana"})
        } finally {
            Api.respostas = antes
        }
    }

    function test_balcao_data() {
        return [{tag: "lista vazia", encontrou: false}, {tag: "peça encontrada", encontrou: true}]
    }
    function test_balcao(d) {
        abrir("TelaVender")
        campo().texto = "3*vela"
        escolher("receber")
        compare(campo().texto, "")
        campo().texto = "Ana"
        const resposta = Api.respostas.produtos_buscar
        const peca = {id: "v1", nome: "Vela de ignição", codigo: "V1", local: "A", estoque: "8", unidade: "UN", preco: "15,00"}
        const inicio = Api.chamados.length
        try {
            if (d.encontrou)
                Api.respostas.produtos_buscar = p => p.texto === "vela" ? ok({itens: [peca], total: 1, temMais: false}) : resposta
            escolher("vender")
        } finally {
            Api.respostas.produtos_buscar = resposta
        }
        compare(campo().texto, "3*vela")
        const volta = Api.chamados.slice(inicio)
        compare(volta.filter(p => p.cmd === "produtos_buscar").map(p => p.dados.texto), ["vela"])
        verify(!volta.some(p => p.cmd === "produto_por_codigo"))
        if (d.encontrou) {
            compare(pilha.currentItem.resultados.length, 1)
            compare(pilha.currentItem.resultados[0].id, "v1")
            tryVerify(() => !!achar(pilha.currentItem, i => i.text === peca.nome))
        } else {
            compare(pilha.currentItem.resultados.length, 0)
        }
        compare(pilha.currentItem.carrinho.length, 0)
        pilha.currentItem.limparBusca()
        escolher("receber")
        compare(campo().texto, "Ana")
        compare(ultimo("receber_painel").texto, "Ana")
        escolher("vender")
        compare(campo().texto, "")
        verificarSemTrabalho()
        voltar()
        compare(linhas.TelaVender, null)
    }

    function test_balcao_retomada_data() {
        return [{tag:"venda"},{tag:"venda atrasada",falha:true},{tag:"receber",receber:true},
                {tag:"receber atrasada",receber:true,falha:true},{tag:"resumo",receber:true,atalho:true}]
    }
    function test_balcao_retomada(d) {
        linhas.TelaVender={textos:{"balcao/vender":"3*V1","balcao/receber":"cliente"}}
        const antes=Api.respostas
        const peca={id:"p1",nome:"Vela",codigo:"V1",local:"A",estoque:"8",unidade:"UN",preco:"15,00"}
        const cliente={nome:"Cliente",clienteId:"c",vencido:"0,00",parcelas:1,emAberto:"1,00"}
        Api.respostas=Object.assign({},antes,{
            produtos_buscar:ok({itens:[peca],total:1,temMais:false}),
            produto_por_codigo:ok({id:"p1"}),
            receber_painel:ok({clientes:[cliente],total:"1,00",vencido:"0,00",venceHoje:"0,00",vence7Dias:"1,00"})})
        try {
            falhas=d.falha?2:0
            abrir(d.receber?"TelaReceber":"TelaVender",d.atalho?{comDestino:true}:{})
            tryCompare(campo(),"texto",d.atalho?"":d.receber?"cliente":"3*V1",4000)
            if(!d.atalho) {
                campo().confirmado()
                campo().confirmado()
            }
            compare(pilha.currentItem.clienteId,"")
            if(!d.receber) {
                compare(pilha.currentItem.carrinho.length,0)
                verify(!Api.chamados.some(p=>p.cmd==="produto_por_codigo"))
            }
            verify(!("busca" in pilha.currentItem.coletarRetrato()))
            verificarSemTrabalho()
            voltar()
            compare(linhas.TelaVender,null)
        } finally {Api.respostas=antes}
    }
    function test_balcao_falha_na_lista_data() {
        return [{tag:"receber",receber:true},{tag:"vender"}]
    }
    function test_balcao_falha_na_lista(d) {
        const antes=Api.respostas
        linhas.TelaVender={textos:{"balcao/vender":"outra","balcao/receber":"outro"}}
        const rec={resumo:{usuarioId:"ana"},estado:{busca:"primeira",carrinho:[],marcadas:[]}}
        const peca={id:"p1",nome:"Vela",codigo:"V1",local:"A",estoque:"8",unidade:"UN",preco:"15,00"}
        const cliente={nome:"Cliente",clienteId:"c",vencido:"0,00",parcelas:1,emAberto:"1,00"}
        const falhou={ok:false,erro:"Falha simulada na consulta"}
        Api.respostas=Object.assign({},antes,{
            produtos_buscar:p=>p.texto==="outra"?falhou:ok({itens:[peca],total:1,temMais:false}),
            receber_painel:p=>p.texto==="outro"?falhou:ok({clientes:[cliente],total:"1,00",vencido:"0,00",venceHoje:"0,00",vence7Dias:"1,00"})})
        try {
            falhas=3
            abrir(d.receber?"TelaReceber":"TelaVender",d.receber?{}:{rascunhoRecuperado:rec})
            const tela=pilha.currentItem
            compare(d.receber?tela.painel.clientes.length:tela.resultados.length,1)
            tryCompare(campo(),"texto",d.receber?"outro":"outra",4500)
            compare(d.receber?(tela.painel?.clientes.length||0):tela.resultados.length,0,"a lista anterior não pode aceitar clique")
            compare(tela.clienteId,"")
        } finally {Api.respostas=antes}
    }
    function test_balcao_falha_ao_trocar() {
        abrir("TelaVender")
        recusar=true
        campo().texto="correia"
        escolher("receber")
        campo().texto="cliente"
        recusar=false
        escolher("vender")
        compare(campo().texto,"correia")
        compare(linhas.TelaVender.textos["balcao/receber"],"cliente")
        voltar()
        compare(linhas.TelaVender,null)
    }

    function test_financeiro_da_compra() {
        const anterior = {textos:{"cheques/todos":"teste","pagar/abertas":"filtro anterior"},
                          vistas:{financeiro:"cheques",cheques:"todos"}}
        linhas.TelaFinanceiro=copiar(anterior)
        const respostas=Api.respostas
        Api.respostas=Object.assign({},respostas,{compra_abrir:ok({
            id:"cp",numero:"1",situacao:"lancada",fornecedor:"Teste",fornecedorDocumento:"",fornecedorCidade:"",
            natureza:"",totalProdutos:"",frete:"",ipi:"",icmsSt:"",desconto:"",total:"",itens:[],duplicatas:[],
            parcelasPagar:1,freteExtra:"",observacoes:"",atualizarPrecos:true,gerarPagar:true,assinaturaTexto:"",
            autorizacaoTexto:"",avisoDestinatario:"",chave:"",pendentes:0,emissao:"hoje"})})
        try {
            abrir("TelaCompra",{compraId:"cp"})
            const ver=achar(pilha.currentItem,i=>i.text==="Ver no A pagar"&&i.clicked!==undefined)
            verify(!!ver)
            ver.clicked()
            tryVerify(()=>!pilha.busy&&String(pilha.currentItem).startsWith("TelaFinanceiro"))
            compare(pilha.currentItem.secao,"pagar")
            compare(campo().texto,"")
            compare(linhas.TelaFinanceiro,anterior)
        } finally {Api.respostas=respostas}
    }
    // 016 T011. Com a busca e os filtros acima da lista, a página e a lista
    // podem rolar juntas. A última conta tem uma única margem abaixo dela.
    function test_fim_da_lista_pagar_data() {
        return [[800,520], [340,480], [1366,768]].map(([x,y]) => ({tag:x+"x"+y,x:x,y:y}))
    }
    function test_financeiro_uma_margem_data() {
        const casos = []
        for (const [secao,lista] of [["cheques","listaDeCheques"],["contas","listaDeContas"],
                                     ["comissoes","listaDeComissoes"],["fluxo","listaDoRealizado"]])
            for (const altura of (secao === "cheques" || secao === "comissoes") ? [480,580] : [480])
                casos.push({tag:secao+" "+altura,secao:secao,lista:lista,altura:altura})
        casos.push({tag:"extrato",secao:"contas",parte:"extrato",lista:"listaDoExtrato",altura:480})
        casos.push({tag:"cheque por teclado",secao:"cheques",lista:"listaDeCheques",altura:480,teclado:true})
        casos.push({tag:"cheque pela busca",secao:"cheques",lista:"listaDeCheques",altura:480,daBusca:true})
        casos.push({tag:"cheque sob aviso",secao:"cheques",lista:"listaDeCheques",altura:480,daBusca:true,aviso:true})
        casos.push({tag:"cheque sem ação",secao:"cheques",lista:"listaDeCheques",altura:480,semAcao:true})
        casos.push({tag:"previsto",secao:"fluxo",parte:"frente",lista:"listaDoPrevisto",altura:480})
        return casos
    }
    function test_financeiro_uma_margem(d) {
        const antes = Api.respostas
        const oculto = Tema.oculto
        const recado = "Aviso para conferir o espaço da lista"
        const avisoDaProva = () => achar(w.contentItem, i => i.ativo && i.texto === recado && typeof i.sair === "function")
        verify(!avisoDaProva(), "o aviso do ensaio anterior ainda ocupa a janela")
        try {
            const vendedores = Array.from({length:24}, (_,i) => ({id:"v"+i, nome:"Pessoa "+i, percentual:"",
                comissao:"1,00", vendas:1, vendido:"10,00", temMovimento:true}))
            const cheques = Array.from({length:24}, (_,i) => ({id:"ch"+i, numero:String(i+1), situacao:"carteira",
                emitente:"Teste", bomPara:"10/12/2026", valor:"1,00", podeDepositar:true, atrasado:false}))
            if (d.semAcao)
                Object.assign(cheques[23], {situacao:"depositado",nomeSituacao:"Depositado",podeDepositar:false})
            const contas = Array.from({length:24}, (_,i) => ({id:"c"+i, nome:"Conta "+i, saldo:"1,00",
                saldoInicial:"0,00", ativo:true, tipo:"banco"}))
            const movimentos = Array.from({length:24}, (_,i) => ({id:"m"+i, data:"10/12/2026", descricao:"Entrada "+i,
                tipo:"Entrada", categoria:"", futuro:false, estornado:false, motivoEstorno:"", entrada:true,
                valor:"12.345,67", saldo:"123.456,78", estornavel:true}))
            const dias = Array.from({length:24}, (_,i) => ({data:String(i+1)+"/12", diaSemana:"dia", hoje:false,
                entradas:"1,00", saidas:"0,00", saldo:"1,00", negativo:false, barraEntrada:1, barraSaida:0, detalhes:[]}))
            Api.respostas = Object.assign({}, antes, {
                contas_loja:ok(contas), categorias:ok([]), conta_loja_extrato:ok({linhas:movimentos}),
                fluxo_caixa:ok({de:"01/12/2026", ate:"24/12/2026", entradas:"24,00", saidas:"0,00", resultado:"24,00",
                    resultadoNegativo:false, realizado:dias, saldoHoje:"24,00", atrasadoReceber:"0,00", atrasadoPagar:"0,00",
                    previsto:dias, saldoPrevisto:"48,00", saldoPrevistoNegativo:false}),
                comissoes:ok({podeFechar:false, fechamentos:[], vendedores:vendedores}),
                cheques_painel:ok(Object.assign({}, antes.cheques_painel.dados, {cheques:cheques, quantosEmCarteira:24, usos:[]}))})
            w.width = 340
            w.height = d.altura
            abrir("TelaFinanceiro", {secao:d.secao})
            const pagina = findChild(pilha.currentItem,"rolagemDoFinanceiro")
            if (d.parte) {
                const secao = achar(pagina, i => i.parte === "contas" || i.parte === "aconteceu")
                verify(!!secao)
                secao.parte = d.parte
            }
            const lista = findChild(pilha.currentItem,d.lista)
            tryVerify(() => lista && lista.visible && !w.descartandoClique)
            waitForRendering(lista)
            verify(pagina.contentHeight > pagina.height && pagina.interactive, "a página precisa rolar")
            if (d.daBusca) {
                const busca = campo().entrada
                mouseMove(w.contentItem, 1, 1)
                tryCompare(busca, "activeFocus", true)
                if (d.aviso) {
                    w.avisar(recado, "info")
                    tryVerify(() => avisoDaProva() && pagina.mapToItem(w.contentItem, 0, 0).y >= w.descidaDasTelas-1)
                    waitForRendering(pagina)
                }
                const inteira = i => {
                    for (let p = i.parent; p; p = p.parent) {
                        if (!p.clip && p !== w.contentItem) continue
                        const q = i.mapToItem(p, 0, 0)
                        if (q.x < -1 || q.x+i.width > p.width+1 || q.y < -1 || q.y+i.height > p.height+1)
                            return false
                        if (p === w.contentItem) return true
                    }
                    return false
                }
                tryVerify(() => inteira(busca), 1000, "busca fora da janela")
                keyClick(Qt.Key_Tab)
                const primeira = lista.itemAtIndex(0)
                tryVerify(() => primeira.activeFocus, 1000, "Tab não chegou ao primeiro cheque")
                waitForRendering(primeira)
                tryVerify(() => inteira(primeira), 1000, "primeiro cheque cortado pela página")
                for (const nome of ["Depositar","Devolvido","Pagar conta","Repassar"]) {
                    keyClick(Qt.Key_Tab)
                    tryVerify(() => w.activeFocusItem?.text === nome && inteira(w.activeFocusItem),
                              1000, nome+" fora da janela")
                }
                for (let k = 0; k < 5; k++) keyClick(Qt.Key_Backtab)
                tryVerify(() => busca.activeFocus && inteira(busca), 1000, "Shift+Tab não voltou à busca")
                if (d.aviso) verify(!!avisoDaProva(), "aviso sumiu antes da conferência")
                return
            }
            pagina.contentY = pagina.contentHeight - pagina.height
            tryVerify(() => pagina.atYEnd)
            // O extrato e a previsão ficam dentro de cartões com recuo próprio.
            let recuo = d.parte === "extrato" ? 20 : 0
            if (d.parte === "frente") {
                const nota = achar(pagina, i => typeof i.text === "string" && i.text.startsWith("Começa com o saldo"))
                verify(!!nota)
                fuzzyCompare(nota.mapToItem(w.contentItem,0,nota.height).y, w.height-Tema.margem-16, 1, "fim da nota")
                recuo = Tema.margem + 16 + nota.height + 8
            }
            verify(lista.height > 0, "lista sem altura em "+d.lista+" com página de "+pagina.contentHeight)
            fuzzyCompare(lista.mapToItem(w.contentItem, 0, lista.height).y, w.height-recuo, 1, "borda da lista")
            tryCompare(lista, "count", 24)
            verify(lista.contentHeight > lista.height)
            lista.positionViewAtEnd()
            tryVerify(() => lista.atYEnd && lista.itemAtIndex(23))
            waitForRendering(lista)
            const fim = findChild(lista, "fimDeL"+d.lista.slice(1))
            verify(!!fim)
            fuzzyCompare(fim.height, Tema.margem, 1, "margem interna em "+d.lista)
            const ultima = lista.itemAtIndex(23)
            if (d.parte === "extrato") {
                // O extrato desta loja de teste é livre. Usar a abertura real do olho.
                Api.respostas.olho_privacidade = p => ok({protegidos:[], liberados:p.grupos || [], autorizado:false})
                if (!Tema.oculto)
                    keyClick(Qt.Key_F12)
                verify(Tema.oculto && !achar(ultima, i => i.text === "+ R$ 12.345,67" || i.text === "R$ 123.456,78"))
                keyClick(Qt.Key_F12)
                waitForRendering(ultima)
                verify(!Tema.ocultarGrupo("financeiro"), "T121_EXTRATO_COBERTO_NA_LOJA_LIVRE")
                const alvos = ["+ R$ 12.345,67","R$ 123.456,78","Estornar"].map(
                    texto => achar(ultima, i => i.text === texto))
                const caixas = []
                for (const item of alvos) {
                    verify(!!item, "faltou valor, saldo ou ação")
                    const p = item.mapToItem(lista,0,0)
                    verify(p.x >= -1 && p.x+item.width <= lista.width+1 && p.y >= -1 && p.y+item.height <= lista.height+1,
                           item.text+" fora do extrato em "+p+" de "+lista.width+"×"+lista.height)
                    verify(!item.truncated && item.width > 0 && item.height > 0 && !caixas.some(c => p.x < c.x+c.w-1 && p.x+item.width > c.x+1
                           && p.y < c.y+c.h-1 && p.y+item.height > c.y+1), item.text+" cortado ou sobreposto")
                    caixas.push({x:p.x,y:p.y,w:item.width,h:item.height})
                }
                mouseClick(alvos[2])
                tryVerify(() => ServicosDaTela.janelinhasAbertas.some(j => j.titulo === "Estornar o movimento?"),
                          2000, "o botão Estornar da última linha não abriu a pergunta")
                ServicosDaTela.janelinhasAbertas[0].close()
                tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 0)
                verify(!Api.chamados.some(c => c.cmd === "movimento_estornar"), "fechar a confirmação executou o estorno")
                // A pergunta devolve o foco ao movimento. Medir o rodapé com
                // as duas rolagens no fim, depois de comprovar o clique.
                waitForRendering(lista)
                pagina.contentY = pagina.contentHeight - pagina.height
                lista.positionViewAtEnd()
                tryVerify(() => lista.atYEnd && pagina.atYEnd)
            }
            if (d.secao === "cheques" || d.secao === "comissoes") {
                compare(ultima.modelData.id, d.secao === "cheques" ? "ch23" : "v23")
                if (d.semAcao) {
                    mouseMove(w.contentItem, 1, 1)
                    waitForRendering(ultima)
                    compare(ultima.height, 62, "sem espaço reservado a ações invisíveis")
                } else if (d.secao === "cheques") {
                    if (d.teclado) {
                        mouseMove(w.contentItem, 1, 1)
                        const penultima = lista.itemAtIndex(22)
                        verify(!!penultima)
                        const anterior = achar(penultima, i => i.text === "Depositar" && typeof i.clicked === "function")
                        verify(!!anterior)
                        anterior.forceActiveFocus()
                        keyClick(Qt.Key_Tab)
                        tryVerify(() => ultima.activeFocus, 1000, "Tab não chegou ao último cheque")
                        keyClick(Qt.Key_Backtab)
                        tryVerify(() => w.activeFocusItem?.text === "Repassar" && penultima.ch.id === "ch22"
                                  && achar(penultima, i => i === w.activeFocusItem), 1000,
                                  "Shift+Tab pulou as ações do penúltimo cheque")
                        waitForRendering(lista)
                        const volta = w.activeFocusItem.mapToItem(lista, 0, 0)
                        verify(volta.y >= -1 && volta.y+w.activeFocusItem.height <= lista.height+1,
                               "Repassar do penúltimo cheque fora da lista")
                        keyClick(Qt.Key_Tab)
                        tryVerify(() => ultima.activeFocus, 1000, "Tab não voltou ao último cheque")
                    } else mouseClick(ultima, 18, 20)
                    mouseMove(w.contentItem, 1, 1)
                    const botao = texto => achar(ultima, i => i.text === texto && typeof i.clicked === "function")
                    tryVerify(() => botao("Repassar"))
                    waitForRendering(ultima)
                    waitForRendering(lista)
                    const caixas = []
                    verify(ultima.y >= lista.contentY-1, "o começo do cheque ficou escondido")
                    for (const nome of ["Depositar","Devolvido","Pagar conta","Repassar"]) {
                        const b = botao(nome)
                        verify(!!b, nome)
                        if (d.teclado) {
                            keyClick(Qt.Key_Tab)
                            tryVerify(() => b.activeFocus, 1000, "Tab não chegou a "+nome)
                        }
                        const p = b.mapToItem(lista,0,0)
                        verify(p.x >= -1 && p.x+b.width <= lista.width+1 && p.y >= -1 && p.y+b.height <= lista.height+1,
                               nome+" fora da lista em "+p+" tamanho "+b.width+"×"+b.height+" de "+lista.width+"×"+lista.height)
                        verify(b.width > 0 && b.height > 0 && !caixas.some(c => p.x < c.x+c.w && p.x+b.width > c.x
                            && p.y < c.y+c.h && p.y+b.height > c.y), nome+" sobre o botão anterior")
                        caixas.push({x:p.x,y:p.y,w:b.width,h:b.height})
                    }
                    if (d.teclado) {
                        keyClick(Qt.Key_Backtab)
                        tryVerify(() => botao("Pagar conta").activeFocus, 1000, "não voltou a Pagar conta")
                        keyClick(Qt.Key_Tab)
                        tryVerify(() => botao("Repassar").activeFocus, 1000, "não retornou a Repassar")
                        keyClick(Qt.Key_Space)
                        tryVerify(() => ServicosDaTela.janelinhasAbertas.some(j => j.titulo === "Repassar o cheque nº 24?"),
                                  2000, "Espaço não abriu a pergunta do último cheque")
                        keyClick(Qt.Key_Escape)
                        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 0)
                        verify(!Api.chamados.some(c => c.cmd === "cheque_repassar"), "Esc repassou o cheque")
                        waitForRendering(lista)
                        tryVerify(() => botao("Repassar").activeFocus, 1000, "Esc perdeu o foco do cheque")
                        keyClick(Qt.Key_Tab)
                        tryVerify(() => w.activeFocusItem && !lista.activeFocus, 1000, "Tab não saiu da lista")
                        pagina.contentY = pagina.contentHeight - pagina.height
                    }
                    lista.positionViewAtEnd()
                    tryVerify(() => lista.atYEnd)
                }
            }
            fuzzyCompare(lista.mapToItem(w.contentItem, 0, lista.height).y, w.height-recuo, 1, "borda após a seleção")
            fuzzyCompare(fim.mapToItem(w.contentItem,0,0).y, w.height-recuo-Tema.margem, 1, "margem interna")
            verify(ultima.height <= lista.height, "não cabe uma linha inteira")
            lista.positionViewAtIndex(23, ListView.Contain)
            tryVerify(() => ultima.y >= lista.contentY-1 && ultima.y+ultima.height <= lista.contentY+lista.height+1)
        } finally {
            const cartao = avisoDaProva()
            if (cartao) cartao.sair("toque")
            Tema.oculto = oculto
            Api.respostas = antes
            w.width = 1366
            w.height = 880
            if (cartao) tryVerify(() => !avisoDaProva() && w.descidaDasTelas === 0)
        }
    }
    function test_fim_da_lista_pagar(d) {
        const antes = Api.respostas.pagar_painel
        const parcelas = Array.from({length:40}, (_,i) => ({id:"c"+i, descricao:"Parcela teste "+i, fornecedor:"Teste",
            fornecedorId:"f", categoria:"Aluguel", categoriaId:"a", documento:"", compraId:"", parcela:"1/1",
            vencimento:"10/12/2026", valor:"1,00", pago:"0,00", saldo:"1,00", diasAtraso:0, situacao:"aberta",
            observacoes:"", competencia:"12/2026"}))
        try {
            Api.respostas.pagar_painel = ok(Object.assign({}, antes.dados, {parcelas:parcelas}))
            w.width = d.x
            w.height = d.y
            abrir("TelaFinanceiro", {secao:"pagar"})
            const pagina = findChild(pilha.currentItem,"rolagemDoFinanceiro")
            const lista = findChild(pilha.currentItem,"listaAPagar")
            tryCompare(lista, "count", parcelas.length)
            tryVerify(() => !w.descidaAnimando && !w.descartandoClique)
            if (d.y <= 520) verify(pagina.contentHeight > pagina.height)
            pagina.contentY = pagina.contentHeight - pagina.height
            lista.positionViewAtEnd()
            tryVerify(() => pagina.atYEnd && lista.atYEnd)
            const fim = lista.footerItem
            fuzzyCompare(fim.mapToItem(w.contentItem, 0, 0).y, w.height - Tema.margem, 1, "margem da última conta")
            fuzzyCompare(lista.mapToItem(w.contentItem, 0, lista.height).y, w.height, 1, "borda da lista")
        } finally {
            Api.respostas.pagar_painel = antes
            w.width = 1366
            w.height = 880
        }
    }
    function test_financeiro_por_lista() {
        abrir("TelaFinanceiro")
        campo().texto="oficina"
        escolher("pagas")
        compare(campo().texto,"")
        campo().texto="aluguel"
        escolher("todas")
        compare(campo().texto,"")
        campo().texto="seguro"
        escolher("cheques")
        campo().texto="banco"
        escolher("todos")
        compare(campo().texto,"")
        campo().texto="recebido"
        escolher("pagar")
        compare(campo().texto,"seguro")
        compare(ultimo("pagar_painel").quais,"todas")
        escolher("pagas")
        compare(campo().texto,"aluguel")
        escolher("abertas")
        compare(campo().texto,"oficina")
        escolher("cheques")
        compare(campo().texto,"recebido")
        escolher("carteira")
        compare(campo().texto,"banco")
        compare(ultimo("cheques_painel").texto,"banco")
        verificarSemTrabalho()
        voltar()
        compare(linhas.TelaFinanceiro,null)
    }
    function test_financeiro_retomar_data() {
        return [{tag:"pagar",secao:"pagar"},{tag:"cheques",secao:"cheques"},
                {tag:"pagar tarde",secao:"pagar",falhou:true},{tag:"cheques tarde",secao:"cheques",falhou:true},
                {tag:"aviso",secao:"cheques",aviso:true},{tag:"resumo",secao:"pagar",aviso:true}]
    }
    function test_financeiro_retomar(d) {
        const estado={textos:{"cheques/todos":"cliente","pagar/pagas":"oficina","cheques/carteira":"anterior","pagar/abertas":"outro"},
                      vistas:{financeiro:d.secao,pagar:"pagas",cheques:"todos"}}
        linhas.TelaFinanceiro=copiar(estado)
        falhas=d.falhou?2:0
        abrir("TelaFinanceiro",d.aviso?{secao:d.secao,comDestino:true}:{})
        tryCompare(pilha.currentItem,"secao",d.secao,4000)
        const pagar=d.secao==="pagar"
        const alvo=d.aviso?"":pagar?"oficina":"cliente"
        tryVerify(()=>campo().texto===alvo,4000)
        const consulta=ultimo(d.secao+"_painel")
        compare(consulta.texto,alvo)
        compare(consulta.quais,d.aviso?(pagar?"abertas":"carteira"):(pagar?"pagas":"todos"))
        if(d.falhou) {
            const resumos=Api.chamados.filter(x=>x.cmd==="financeiro_resumo")
            verify(resumos.length>0 && resumos.every(x=>x.dados?.semRenovar===true),"o resumo renovou a autorização")
            const consultas=Api.chamados.filter(x=>x.cmd===d.secao+"_painel")
            verify(consultas.every(x=>x.dados.semRenovar===true),"uma leitura automática renovou a autorização")
        }
        if(d.aviso) compare(linhas.TelaFinanceiro,estado)
        voltar()
        compare(linhas.TelaFinanceiro,null)
    }

    function test_painel_por_periodo_data() {
        return [{tag:"normal"},{tag:"leitura tardia",falha:true}]
    }
    function test_painel_por_periodo(d) {
        linhas.TelaPainel={textos:{"indicadores/mes":"óleo","indicadores/hoje":"pneu"}}
        Api.respostas.painel_pagamentos=ok(null)
        falhas=d.falha ? 2 : 0
        abrir("TelaPainel",{secao:"pecas"})
        const painel=pilha.currentItem
        tryCompare(campo(),"texto","óleo",4000)
        compare(ultimo("dre_indicadores").busca,"óleo")
        painel.mudarFiltro({periodo:"hoje"})
        compare(campo().texto,"pneu")
        campo().texto="vela"
        compare(linhas.TelaPainel.textos["indicadores/hoje"],"vela")
        painel.mudarFiltro({periodo:"mes"})
        compare(campo().texto,"óleo")
        painel.secao="pagamentos"
        painel.escolherSecao("pecas")
        tryCompare(painel,"secao","pecas")
        compare(campo().texto,"óleo")
        painel.mudarFiltro({periodo:"hoje"})
        compare(campo().texto,"vela")
        voltar()
        compare(linhas.TelaPainel,null)
    }

    function test_vendidos() {
        abrir("TelaEstoque", {secao: "vendidos"})
        campo().texto = "90v"
        escolher("30")
        compare(campo().texto, "")
        campo().texto = "30v"
        escolher("quantidade")
        compare(campo().texto, "")
        campo().texto = "30q"
        escolher("90")
        compare(campo().texto, "")
        escolher("valor")
        compare(campo().texto, "90v")
        escolher("30")
        compare(campo().texto, "30v")
        escolher("quantidade")
        compare(campo().texto, "30q")
        compare(ultimo("estoque_mais_vendidos").texto, "30q")
    }

    function test_saida_sem_leitura_na_mesma_sessao() {
        linhas.TelaOrdens = {textos: {"ordens/abertas":"antiga"}, vistas:{ordens:"abertas"}}
        falhas = 1000
        abrir("TelaOrdens")
        recusar = true
        voltar()
        falhas = 0
        recusar = false
        abrir("TelaOrdens")
        compare(campo().texto,"")
        compare(linhas.TelaOrdens,null)
    }

    function test_ordem_na_recusa_temporaria_data() {
        return [{tag:"ponte"}, {tag:"leitura", leitura:true}]
    }
    function test_ordem_na_recusa_temporaria(d) {
        const enviados = []
        linhas.TelaEstoque = {textos: {"comprar/":"x", "outro/":"original"}}
        falhas = d.leitura ? 1000 : 0
        abrir("TelaEstoque")
        let ocupada = true
        const grava = () => Api.chamados.filter(p => p.cmd === "lembranca_guardar" && p.dados.tela === "busca/TelaEstoque")
        const antes = grava().length
        Sistema.enviarBusca = p => {
            if (ocupada) return 0
            enviados.push(p)
            return enviados.length
        }
        try {
            for (const t of ["a","ab","a"])
                campo().texto = t
            compare(campo().texto,"a")
            compare(enviados.length,0)
            falhas = 0
            ocupada = false
            tryVerify(() => enviados.length === 3,3000)
            compare(enviados.map(p => p.estado.textos["comprar/"]).join("|"),"a|ab|a")
            for (const p of enviados) {
                compare(p.geracaoBusca,sessaoTeste)
                compare(p.estado.textos["outro/"],"original")
            }
            compare(grava().length,antes)
            compare(campo().texto,"a")
            for (let i = 1; i <= 3; ++i)
                Sistema.memorizou(i,true,10)
        } finally {
            Sistema.enviarBusca = null
        }
    }

    function test_limpeza_antes_de_ler_e_nova_entrada() {
        for (const erroLeitura of [true,false]) {
            sessaoTeste = "antiga"
            falhas = erroLeitura ? 1000 : 0
            abrir("TelaOrdens")
            recusar = true
            voltar()
            sessaoTeste = "nova"
            linhas.TelaOrdens = {textos: {"ordens/abertas":"nova"}, vistas:{ordens:"abertas"}}
            recusar = false
            falhas = 0
            wait(800)
            abrir("TelaOrdens")
            compare(campo().texto,"nova")
            voltar()
        }
    }

    function test_edicoes_enviadas_sem_esperar_o_disco() {
        abrir("TelaEstoque")
        const gravacoes = () => Api.chamados.filter(p => p.cmd === "lembranca_guardar" && p.dados.tela === "busca/TelaEstoque")
        const antes = gravacoes().length
        const enviados = []
        Sistema.enviarBusca = d => {
            enviados.push(d)
            return enviados.length
        }
        try {
            for (const t of ["r", "ro", "r", "rol", "rolam"])
                campo().texto = t
            compare(enviados.length,5)
            compare(gravacoes().length, antes)
            compare(campo().texto, "rolam")
            compare(enviados.map(d => d.estado.textos["comprar/"]).join("|"), "r|ro|r|rol|rolam")
            for (let d of enviados) {
                compare(d.de,"ana")
                compare(d.geracaoBusca,sessaoTeste)
                compare(d.tela,"busca/TelaEstoque")
            }
            // Só o pedido mais recente pode provocar uma nova tentativa.
            Sistema.memorizou(1, false, 10)
            Sistema.memorizou(5, false, 20)
            tryVerify(() => enviados.length === 6,3000)
            compare(enviados[5], enviados[4])
            compare(gravacoes().length,antes)
            linhas.TelaEstoque = copiar(enviados[5].estado)
            Sistema.memorizou(6,true,20)
            compare(linhas.TelaEstoque.textos["comprar/"], "rolam")
            campo().texto = "rolamento"
            compare(enviados.length,7)
            voltar()
            Sistema.memorizou(7,false,20)
            wait(750)
            compare(linhas.TelaEstoque, null)
        } finally {
            Sistema.enviarBusca = null
        }
    }

    function test_ultima_tecla_sem_outra_edicao() {
        abrir("TelaEstoque")
        const gravacoes = () => Api.chamados.filter(p => p.cmd === "lembranca_guardar" && p.dados.tela === "busca/TelaEstoque")
        campo().texto = "vel"
        recusar = true
        const antes = gravacoes().length
        campo().texto = "vela"
        compare(gravacoes().length, antes + 1)
        tryVerify(() => gravacoes().length >= antes + 2, 3000, "não repetiu a gravação recusada")
        compare(linhas.TelaEstoque.textos["comprar/"], "vel")
        recusar = false
        tryVerify(() => linhas.TelaEstoque.textos["comprar/"] === "vela", 3000)
        const salva = copiar(linhas.TelaEstoque)
        const total = gravacoes().length
        wait(800)
        compare(gravacoes().length, total)
        recusar = true
        campo().texto = "velas"
        recusar = false
        voltar()
        wait(800)
        compare(linhas.TelaEstoque, null)
        linhas.TelaEstoque = salva
        abrir("TelaEstoque")
        compare(campo().texto, "vela")
    }

    function test_recusa_e_nova_tentativa() {
        abrir("TelaEstoque")
        recusar = true
        campo().texto = "ainda aqui"
        escolher("fornecedores")
        recusar = false
        escolher("estoque")
        compare(campo().texto, "ainda aqui")
        compare(linhas.TelaEstoque.textos["comprar/"], "ainda aqui")
    }
    function test_filtros_data() {
        return [
            {tag: "OS", tela: "TelaOrdens", a: "abertas", b: "prontas", cmd: "os_listar"},
            {tag: "compras", tela: "TelaCompras", a: "", b: "rascunho", cmd: "compras_listar"},
            {tag: "trocas", tela: "TelaTrocas", a: "devolver", b: "feitas", cmd: "vendas_listar"},
        ]
    }
    function test_filtros(d) {
        abrir(d.tela, d.props)
        campo().texto = "um"
        escolher(d.b)
        compare(campo().texto, "")
        campo().texto = "dois"
        escolher(d.a)
        compare(campo().texto, "um")
        const p = ultimo(d.cmd)
        compare(p.texto, "um")
        if (d.tag === "trocas")
            escolher("vales")
        escolher(d.b)
        compare(campo().texto, "dois")
        voltar()
        compare(linhas[d.tela], null)
    }

    function test_devolver_nao_abre_venda_recuperada_data() {
        return [{tag:"direta"}, {tag:"tardia",reler:true}]
    }
    function test_devolver_nao_abre_venda_recuperada(d) {
        const antes = Api.respostas
        Api.respostas = Object.assign({}, antes, {
            vendas_listar: ok([{id:"v1", numero:1, cliente:"Sul", situacao:"concluida", total:"1,00", quando:"hoje"}])
        })
        try {
            linhas.TelaTrocas = {textos: {"trocas/devolver":"Sul"},vistas:{trocas:"devolver"}}
            falhas = d.reler ? 2 : 0
            abrir("TelaTrocas")
            const t=pilha.currentItem
            const b=campo()
            tryCompare(b,"texto","Sul",4000)
            const lista=findChild(t,"listaDeVendasDaTroca")
            tryVerify(()=>!!lista.itemAtIndex(0))
            b.focarSempre()
            tryVerify(()=>b.entrada.activeFocus)
            const abertas = () => Api.chamados.filter(p => p.cmd==="devolucao_venda").length
            keyClick(Qt.Key_Return)
            compare(abertas(),0,"não abrir uma venda só por repor o texto")
            lista.itemAtIndex(0).abrir()
            tryVerify(()=>abertas()===1)
            compare(ultimo("devolucao_venda").id,"v1")
        } finally { Api.respostas = antes }
    }

    function test_enter_sem_escolha_data() {
        return [{tag: "compras"}, {tag: "compras ao reler", reler: true},
                {tag: "fornecedores", pessoas: true}, {tag: "fornecedores ao reler", pessoas: true, reler: true}]
    }
    function test_enter_sem_escolha(d) {
        const antes = Api.respostas
        Api.respostas = Object.assign({}, antes, {
            compras_listar: ok([{id: "c1", fornecedor: "Sul", situacao: "rascunho", itens: 1}]),
            pessoas_buscar: ok({itens: [{id: "f1", nome: "Sul", fornecedor: true, documento: ""}], total: 1})
        })
        try {
            linhas.TelaCompras = {textos: {"compras/rascunho": "Sul"}, vistas: {compras: "rascunho"}}
            linhas.TelaEstoque = {textos: {"fornecedores/": "Sul"}, vistas: {fornecedores: ""}}
            falhas = d.reler ? 2 : 0
            if (d.pessoas)
                abrir("TelaPessoas", {papel: "fornecedor"})
            else
                abrir("TelaCompras")
            const tela = pilha.currentItem
            const b = campo()
            tryCompare(b, "texto", "Sul", 4000)
            const lista = findChild(tela, d.pessoas ? "listaDePessoas" : "listaDeCompras")
            tryCompare(lista, "count", 1)
            compare(ultimo(d.pessoas ? "pessoas_buscar" : "compras_listar").texto, "Sul")
            b.focarSempre()
            tryVerify(() => b.entrada.activeFocus)
            compare(lista.currentIndex, -1)
            keyClick(Qt.Key_Return)
            compare(pilha.currentItem, tela)
            keyClick(Qt.Key_Down)
            compare(lista.currentIndex, 0)
            if (!d.pessoas) {
                abrir("TelaOrdens")
                voltar()
                compare(lista.currentIndex, 0, "a nota escolhida deve continuar selecionada")
                escolher("")
                compare(lista.currentIndex, 0)
                if (d.reler)
                    Api.respostas.compras_listar = {ok: false, erro: "Prova"}
                escolher("rascunho")
                compare(lista.currentIndex, -1)
            }
        } finally {
            Api.respostas = antes
        }
    }

    function test_compras_sem_contagem() {
        const contagem = Api.respostas.compras_contagem
        Api.respostas.compras_contagem = ok({aguardandoAutorizacao: 0, negadas: 0})
        try {
            abrir("TelaCompras", {filtro: "prontas"})
            campo().texto = "nota"
            escolher("")
            compare(campo().texto, "")
            escolher("prontas")
            compare(campo().texto, "nota")
            escolher("aguardando_autorizacao")
            campo().texto = "fornecedor"
            findChild(pilha.currentItem, "botaoMostrarTodasConferencia").clicked()
            compare(campo().texto, "")
            escolher("aguardando_autorizacao")
            compare(campo().texto, "fornecedor")
        } finally {
            Api.respostas.compras_contagem = contagem
        }
    }
    function test_pecas_vindas_do_inicio() {
        linhas.TelaPecas = {textos: {"pecas/": "antiga"}, vistas: {pecas: ""}}
        falhas = 2
        abrir("TelaPecas", {buscaInicial: "8PK"})
        compare(ultimo("produtos_buscar").texto, "8PK")
        tryVerify(() => linhas.TelaPecas.textos["pecas/"] === "8PK", 3000)
        compare(campo().texto, "8PK")
    }

    function test_falha_depois_da_releitura_data() { return test_retomar_lista_data() }
    function test_falha_depois_da_releitura(d) {
        const anterior = Api.respostas[d.cmd]
        const itens = [{id:"1",nome:"Sul",ativo:true,documento:"",numero:"1",tipo:"orcamento",
                        cliente:"Sul",criadoEm:"2026-12-01",itens:1,validade:"10/12/2026"}]
        Api.respostas[d.cmd] = p => p.texto !== "" ? {ok:false,erro:"Consulta recusada"}
            : ok(d.tag === "orcamentos" ? itens : {itens:itens,total:1,temMais:false})
        try {
            linhas[d.tela] = {textos:{[d.tag+"/"]:"Norte"},vistas:{[d.tag]:""}}
            falhas = 2
            abrir(d.tela)
            const lista = findChild(pilha.currentItem,d.lista)
            tryCompare(lista,"count",1)
            tryCompare(campo(),"texto","Norte",4000)
            compare(ultimo(d.cmd).texto,"Norte")
            compare(lista.count,0,"a lista anterior não corresponde à busca recuperada")
            compare(lista.currentIndex,-1)
        } finally { Api.respostas[d.cmd] = anterior }
    }
    function test_retomar_lista_data() {
        return [{tag: "pecas", tela: "TelaPecas", lista: "listaDePecas", cmd: "produtos_buscar"},
                {tag: "orcamentos", tela: "TelaOrcamentos", lista: "listaDeOrcamentos", cmd: "vendas_listar"},
                {tag: "clientes", tela: "TelaPessoas", lista: "listaDePessoas", cmd: "pessoas_buscar"}]
    }
    function test_retomar_lista(d) {
        const anterior = Api.respostas[d.cmd]
        const itens = [{id: "1", nome: "Sul", ativo: true, documento: "", numero: "1", tipo: "orcamento",
                        cliente: "Sul", criadoEm: "2026-12-01", itens: 1, validade: "10/12/2026"}]
        Api.respostas[d.cmd] = ok(d.tag === "orcamentos" ? itens : {itens: itens, total: 1, temMais: false})
        try {
            linhas[d.tela] = {textos: {[d.tag + "/"]: "  Sul  "}, vistas: {[d.tag]: ""}}
            abrir(d.tela)
            const lista = findChild(pilha.currentItem, d.lista)
            tryCompare(lista, "count", 1)
            compare(campo().texto, "  Sul  ")
            compare(ultimo(d.cmd).texto, "  Sul  ")
            compare(lista.currentIndex, -1)
            campo().texto = "  Sul 2  "
            compare(linhas[d.tela].textos[d.tag + "/"], "  Sul 2  ")
            voltar()
            compare(linhas[d.tela], null)
        } finally {
            Api.respostas[d.cmd] = anterior
        }
    }

    function test_reler_sem_tecla_data() {
        return [
            {tag: "pecas", tela: "TelaPecas", chave: "pecas/", cmd: "produtos_buscar"},
            {tag: "orcamentos", tela: "TelaOrcamentos", chave: "orcamentos/", cmd: "vendas_listar"},
            {tag: "clientes", tela: "TelaPessoas", chave: "clientes/", cmd: "pessoas_buscar"},
            {tag: "abertas", tela: "TelaOrdens", chave: "ordens/abertas", cmd: "os_listar"},
            {tag: "prontas", tela: "TelaOrdens", chave: "ordens/prontas", cmd: "os_listar"},
            {tag: "trocas", tela: "TelaTrocas", chave: "trocas/feitas", cmd:"devolucoes_listar"},
            {tag: "compras", tela: "TelaCompras", chave: "compras/rascunho", cmd:"compras_listar"},
            {tag: "estoque", tela: "TelaEstoque", chave: "comprar/", cmd: "estoque_sugestao"},
            {tag: "fornecedores", tela: "TelaPessoas", nome:"TelaEstoque", props:{papel:"fornecedor"},
             chave:"fornecedores/", cmd:"pessoas_buscar"},
        ]
    }
    function test_reler_sem_tecla(d) {
        const nome = d.nome || d.tela
        const [grupo, opcao] = d.chave.split("/")
        const salva = {textos:{[d.chave]:"vela"}, vistas:{[grupo]:opcao}}
        linhas[nome] = copiar(salva)
        falhas = 2
        abrir(d.tela, d.props)
        tryCompare(campo(), "texto", "vela", 4000)
        const dados = ultimo(d.cmd)
        compare(dados.texto,"vela")
        if (grupo === "ordens") compare(dados.quais,opcao)
        compare(linhas[nome], salva)
        verify(!Api.chamados.some(p => p.cmd === "lembranca_guardar" && p.dados.tela === "busca/"+nome))
    }
    function test_limpeza_recusada_data() {
        return [{tag: "fora da tela"}, {tag: "ao voltar"}, {tag: "ainda ocupada"}]
    }
    function test_limpeza_recusada(d) {
        abrir("TelaOrdens")
        campo().texto = "antiga"
        recusar = true
        voltar()
        compare(linhas.TelaOrdens.textos["ordens/abertas"], "antiga")
        recusar = d.tag === "ainda ocupada"
        if (d.tag === "fora da tela")
            tryVerify(() => linhas.TelaOrdens === null, 3000, "a tela saiu e a busca ficou")
        Api.chamados = []
        abrir("TelaOrdens")
        compare(campo().texto, "")
        if (recusar)
            verify(!Api.chamados.some(p => p.cmd === "lembranca_ler" && p.dados.tela === "busca/TelaOrdens"))
        else
            compare(linhas.TelaOrdens, null)
        campo().texto = "nova"
        recusar = false
        tryVerify(() => linhas.TelaOrdens && linhas.TelaOrdens.textos["ordens/abertas"] === "nova", 3000)
        wait(800)
        compare(linhas.TelaOrdens.textos["ordens/abertas"], "nova")
    }

    function test_sair_antes_de_ler_as_tres_visitas() {
        const visita = (a, p) => ({textos: {"ordens/abertas": a, "ordens/prontas": p}, vistas: {ordens: "abertas"}})
        const primeira = visita("  gol  ", "uno")
        linhas.TelaOrdens = Object.assign(copiar(primeira), {sobrepostas: [visita("fiat", "polo"), visita("ka", "fox")]})
        falhas = 1000
        abrir("TelaOrdens")
        abrir("TelaOrdens")
        abrir("TelaOrdens")
        voltar()
        // A segunda grava antes que o temporizador da primeira consiga ler.
        falhas = 0
        campo().texto = "  nova  "
        compare(linhas.TelaOrdens, Object.assign({}, primeira, {sobrepostas: [visita("  nova  ", "polo")]}))
        escolher("prontas")
        compare(campo().texto, "polo")
        voltar()
        tryCompare(campo(), "texto", "  gol  ")
        compare(linhas.TelaOrdens, primeira)
    }

    function test_leitura_pendente_em_baixo() {
        const primeira = {textos: {"ordens/abertas": "gol", "ordens/prontas": "uno"}, vistas: {ordens: "abertas"}}
        const segunda = {textos: {"ordens/abertas": "fiat"}, vistas: {ordens: "abertas"}}
        linhas.TelaOrdens = copiar(Object.assign({}, primeira, {sobrepostas: [segunda]}))
        falhas = 1000
        abrir("TelaOrdens")
        abrir("TelaOrdens")
        abrir("TelaOrdens")
        falhas = 0
        campo().texto = "ka"
        compare(linhas.TelaOrdens, Object.assign({}, primeira, {
            sobrepostas: [segunda, {textos: {"ordens/abertas": "ka"}, vistas: {ordens: "abertas"}}]
        }))
        voltar()
        tryCompare(campo(), "texto", "fiat")
        voltar()
        tryCompare(campo(), "texto", "gol")
        compare(linhas.TelaOrdens, primeira)
    }

    function test_escolher_antes_da_releitura() {
        const textos = {"ordens/abertas": "  gol  ", "ordens/prontas": "uno"}
        linhas.TelaOrdens = {textos: textos, vistas: {ordens: "abertas"}}
        falhas = 1000
        abrir("TelaOrdens")
        escolher("prontas")
        compare(campo().texto, "")
        falhas = 0
        tryCompare(campo(), "texto", "uno", 3000)
        compare(linhas.TelaOrdens, {textos: textos, vistas: {ordens: "prontas"}})
    }

    function test_reler_ao_gravar_outra_pilula() {
        linhas.TelaOrdens = {textos: {"ordens/abertas": "antes", "ordens/prontas": "uno"}, vistas: {ordens: "abertas"}}
        falhas = 1000
        abrir("TelaOrdens")
        campo().texto = " gol "
        escolher("prontas")
        compare(campo().texto, "")
        falhas = 0
        tryVerify(() => linhas.TelaOrdens.textos["ordens/abertas"] === " gol ", 3000)
        compare(campo().texto, "uno")
        compare(ultimo("os_listar"), {quais: "prontas", texto: "uno"})
        escolher("abertas")
        compare(campo().texto, " gol ")
    }

    function test_leitura_falhou() {
        linhas.TelaOrdens = {textos: {"ordens/prontas": "uno"}, vistas: {ordens: "prontas"}}
        falhas = 1
        abrir("TelaOrdens")
        campo().texto = "gol"
        escolher("prontas")
        compare(campo().texto, "uno")
        escolher("abertas")
        compare(campo().texto, "gol")
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    sistema = bancada.SISTEMA.replace("signal aberto", "signal salvou(int pedido, string resposta)\n    signal aberto")
    sistema = sistema.replace("    signal aberto", """    signal memorizou(int pedido, bool ok, int ms)
    property var enviarBusca: null
    readonly property var guardar_busca: enviarBusca ? (json => enviarBusca(JSON.parse(json))) : null
    signal aberto""")
    api = bancada.API.replace("    function esquecer(canal) {}", """    function esquecer(canal) {}
    signal conferirConsultas()
    function comandoAtivo() { return false }""")
    raise SystemExit(bancada.rodar(raiz, CENA, api=api, extras={"Sistema": sistema}, casos=sys.argv[2:]))
