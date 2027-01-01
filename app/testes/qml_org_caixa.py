"""Organização do balcão, com o Main e as peças reais. Use ORG_FOTOS para guardar as capturas."""
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_024_cortes as cortes

CASOS = """
    property string pasta: @PASTA@
    function visuais() {
        const r = []
        for (const tema of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"])
            for (const z of tema === "dely" ? ["1366x768", "1920x1080", "1024x600", "400x800"] : ["1366x768"])
                r.push({tag: tema + "_" + z, tema, z})
        return r
    }
    function ok(dados) { return {ok:true, dados} }
    property var basicas: null
    function iniciar(d) {
        if (!basicas) basicas = Object.assign({},Api.respostas)
        w.avisosDoAbismo.esvaziar()
        Api.respostas = Object.assign({},basicas)
        for (const nome of ["TelaReceber","TelaCaixa","TelaTrocas","TelaDevolucao"]) {
            const componente = Qt.createComponent("rustinho/" + nome + ".qml")
            compare(componente.status, Component.Ready, componente.errorString())
        }
        cheio = true
        Tema.tema = d.tema
        Tema.oculto = false
        w.estado = Object.assign({},w.estado,{geracaoBusca:"sessao-caixa"})
        Api.respostas.lembranca_ler = p => ok({de:"u1", estado:null,
            geracaoBusca:p.tela.startsWith("busca/") ? w.estado.geracaoBusca : ""})
        Api.respostas.lembranca_guardar = p => {
            if (p.tela.startsWith("busca/"))
                compare(p.geracaoBusca,w.estado.geracaoBusca)
            return ok({apagado:p.estado === null, guardado:p.estado !== null})
        }
    }
    function acao(nome) {
        const b = todos(t, i => i.text === nome && typeof i.clicked === "function" && aVista(i))[0]
        verify(!!b, "Faltou " + nome)
        return b
    }
    function tabAte(b) {
        for (let i = 0; i < 35 && !b.activeFocus; ++i) keyClick(Qt.Key_Tab)
        verify(b.activeFocus, "Tab não chegou a " + (b.text || b.objectName))
    }
    function ver(nome, d) {
        passar(180)
        waitForRendering(t)
        compare(Tema.modo, d.tema)
        if (pasta) grabImage(w.contentItem).save(pasta + "/" + nome + "_" + d.tag + ".png")
        compare(defeitos(t).slice(0, 8).join(" | "), "", nome)
    }
    function janela(titulo) {
        const abertas = () => ServicosDaTela.janelinhasAbertas.filter(j => j.opened && j.titulo.startsWith(titulo))
        tryVerify(() => abertas().length > 0, 3000, titulo)
        passar(250)
        return abertas()[0]
    }
    function clicar(b) {
        tryVerify(() => !w.descartandoClique && !w.descidaAnimando && !w.conferindoLinhaDoToque, 5000)
        mouseClick(b)
    }
    function sairDaJanela(j) {
        j.close()
        tryVerify(() => !j.visible)
    }
    function test_receber_data() { return visuais() }
    function test_receber(d) {
        iniciar(d)
        Api.respostas.receber_cliente = p => ok({clienteId:p.id, nome:"Marina Costa", telefone:"(11) 98888-7777",
            documento:"123.456.789-09", revisaoBase:"r1", situacao:{limite:"500,00", disponivel:"200,00", emAberto:"300,00", vencido:"0,00"},
            parcelas:[1,2].map(i => ({id:"p" + i, vendaId:"v1", descricao:"Venda 1736", parcela:i + "/2", vencimento:i===1?"12/12/2026":"12/01/2027",
                valor:"150,00", pago:"0,00", saldo:"150,00", juros:"", diasAtraso:0, situacao:"aberta", manual:false})),
            recebimentos:lote.recebimentos.map((r,i) => Object.assign({},r,{origem:i?"1614":"1682, 1683", quando:"12/12/2026 14:32"}))})
        abrir("TelaReceber", {}, d.z)
        const clientes = findChild(t, "listaDeClientes")
        verify(!!clientes.irParaLinha, "Lista de clientes com trave")
        if (Tema.estreito) ver("devedores", d)
        keyClick(Qt.Key_Down)
        tryVerify(() => t.clienteId !== "")
        const parcelas = findChild(t, "listaDeParcelas")
        verify(!!parcelas.irParaLinha)
        if (!Tema.estreito) {
            verify(clientes.currentItem.linhaAberta)
            verify(caixa(clientes,true).x + clientes.width < caixa(parcelas,true).x)
            clientes.irParaLinha(1)
            compare(t.clienteId,"c0")
        }
        tabAte(parcelas)
        keyClick(Qt.Key_Space)
        compare(t.marcadas.join(), "p1")
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Space)
        compare(t.marcadas.join(), "p1,p2")
        const link = acao("Ver pagamentos")
        verify(caixa(link,true).y >= caixa(parcelas,true).y + parcelas.height - 1)
        ver("receber",d)
        tabAte(link)
        keyClick(Qt.Key_Return)
        tryVerify(() => !parcelas.visible)
        const pagamentos = findChild(t,"listaDePagamentos")
        tryVerify(() => pagamentos.visible && pagamentos.width > t.width * 0.75)
        compare(pagamentos.count,3)
        tryVerify(() => textos(t).some(i => i.text.includes("1682, 1683")))
        acao("Recibo")
        acao("Estornar")
        ver("pagamentos",d)
        if (d.tag === "dely_1366x768") {
            clicar(acao("Recibo"))
            compare(Api.chamados.filter(p => p.tipo === "recibo").pop().id, "r0")
            clicar(acao("Estornar"))
            const estorno = janela("Estornar")
            verify(estorno.mensagem.includes("1.250,00"))
            sairDaJanela(estorno)
        }
        Tema.oculto = true
        wait(80)
        verify(!textos(t).some(i => i.text.includes("1.250,00")))
        keyClick(Qt.Key_Escape)
        tryVerify(() => parcelas.visible)
        compare(t.marcadas.join(), "p1,p2")
        if (d.tag === "dely_1366x768") {
            Tema.oculto = false
            clicar(acao("Extrato"))
            compare(Api.chamados.filter(p => p.tipo === "extrato").pop().id, "c0")
            const dividas = todos(t, i => i.text === "Lançar dívida" && i.clicked && aVista(i))
            compare(dividas.length,2)
            clicar(dividas[1])
            const lancar = janela("Lançar dívida")
            compare(lancar.cliente, "c0")
            sairDaJanela(lancar)
            clicar(acao("Receber escolhidas"))
            const pagar = janela("Receber de")
            compare(pagar.entrada().contas.join(), "p1,p2")
            compare(pagar.entrada().totalConferido, "12.488,20")
            const pix = todos(pagar.contentItem, i => i.text === "Pix" && i.clicked)[0]
            verify(!!pix)
            pix.clicked()
            compare(pagar.entrada().forma, "pix")
            pagar.aposReceber(ok({id:"r4",valor:"300,00",cliente:"Marina Costa",emAberto:"0,00",troco:"0,00",partes:[{resta:"0,00"},{resta:"0,00"}]}))
            const feito = janela("Recebido")
            verify(textos(feito.contentItem).some(i => i.text === "As 2 parcelas foram pagas."))
            keyClick(Qt.Key_Return)
            tryVerify(() => !feito.visible)
        }
    }
    function caixaFechado(anotacao) {
        iniciar({tema:"dely"})
        const aviso = findChild(w,"cartaoDoAviso")
        if (aviso.ativo) { aviso.fila = []; aviso.sair("toque") }
        const estado = {caixa:"Balcão", aberto:false, computadores:[{eu:true, dispositivo:"pc1"}],
            historico:[{id:"s1", abertoPor:"Ana", fechadoPor:"Ana", abertoEm:"2026-12-12T08:00:00",
                        fechadoEm:"2026-12-12T18:00:00", contado:"350,00", diferenca:"0,00", diferencaCentavos:0}]}
        Api.respostas.caixa_estado = () => ok(estado)
        Api.respostas.gerente_encerrar = ok({})
        abrir("TelaCaixa",{anotacao:anotacao || null},"1366x768")
        return aviso
    }
    function troco(tela) { return todos(tela, i=>i.rotulo==="Troco na gaveta")[0] }
    function test_troco_e_comissoes_data() {
        return ["ocultar","vencer","sair","novo fechamento"].map(tag=>({tag}))
    }
    function test_troco_e_comissoes(d) {
        const aviso = caixaFechado(), campo = troco(t)
        let salvo
        Api.respostas.trabalho_guardar = p => {
            salvo = {resumo:{id:"tr", tipo:p.tipo, alvoId:p.alvoId}, estado:p.estado}
            return ok({id:"tr", guardadoHora:"08:00"})
        }
        campo.texto = "125,50"
        verify(t.guardarRascunhoAgora())
        const ver = acao("Ver outras comissões")
        clicar(ver)
        verify(ver.liberada, "A consulta das comissões não abriu")
        verify(!aviso.ativo, "Aviso inesperado " + aviso.texto)
        compare(campo.texto,"125,50")
        if (d.tag === "vencer") {
            Api.respostas.permissao = p => ok({pode:p.acao!=="caixa_comissoes"})
            Api.conferirConsultas()
        } else if (d.tag === "sair") {
            w.abrir("TelaInicio")
            tryVerify(()=>!t.visible)
        } else {
            if (d.tag === "novo fechamento")
                Api.respostas.caixa_estado = ok(Object.assign({},t.estado,{historico:[Object.assign({},t.historico[0],{id:"s2"})]}))
            clicar(acao("Ocultar outras comissões"))
        }
        verify(!ver.liberada)
        compare([salvo.estado.valor,salvo.estado.computador,salvo.estado.fechamento],["125,50","pc1","s1"])
        if (d.tag === "novo fechamento") {
            compare(campo.texto,"")
            compare(aviso.texto,"O caixa mudou. O troco ficou nos Rascunhos.")
            return
        }
        verify(!aviso.ativo,aviso.texto)
        compare(campo.texto,"125,50")
        Api.respostas.trabalho_abrir = ok(salvo)
        const pilha = todos(w.contentItem,i=>i.depth!==undefined && typeof i.pop==="function")[0]
        w.retomarTrabalho(salvo.resumo)
        tryVerify(()=>!pilha.busy && !!troco(pilha.currentItem) && pilha.currentItem!==t)
        compare(troco(pilha.currentItem).texto,"125,50")
        verify(!aviso.ativo,aviso.texto)
    }
    function test_troco_antigo() {
        const aviso = caixaFechado({resumo:{tipo:"janelinha", alvoId:"caixa_abrir", id:"antigo"},
                                    estado:{valor:"85,00", computador:"pc1", fechamento:"s0", chave:"antiga"}})
        verify(aviso.ativo && aviso.texto.startsWith("A gaveta mudou"))
        const campo = troco(t), abrirCaixa = acao("Abrir caixa")
        compare(campo.texto,"")
        compare([campo.enabled,abrirCaixa.enabled],[true,true])
        campo.texto = "90,00"
        clicar(abrirCaixa)
        const pedido = Api.chamados.filter(c=>c.cmd==="caixa_abrir").pop().dados
        compare(pedido.valor,"90,00")
        verify(pedido.trabalhoId!=="antigo" && pedido.chaveOperacao!=="antiga")
    }
    function test_caixa_data() { return visuais() }
    function test_caixa(d) {
        iniciar(d)
        const historico = [11,10,9,8].map((dia,i) => ({id:"s"+i, caixaNome:"Nosso Caixa",
            abertoEm:"2026-12-"+String(dia).padStart(2,"0")+"T08:00:00", abertoPor:i===1?"Ana":"Renan",
            fechadoEm:"2026-12-"+String(dia).padStart(2,"0")+"T18:12:00", fechadoPor:"Renan",
            contado:"395,00", diferenca:i?"-5,00":"0,00", diferencaCentavos:i?-500:0, observacoes:"Conferido"}))
        const resumo = Object.assign({valorInicial:"150,00",porUsuario:[],recebidoPorForma:[],devolvido:"0,00",desfeitasFora:0},{
            sessao:{id:"atual",abertoEm:"2026-12-12T08:00:00",abertoPor:"Renan"},
            vendas:8, totalVendido:"1.620,00", esperado:"480,00", sangrias:"100,00", suprimentos:"50,00",
            canceladas:0, recebimentos:0, totalRecebido:"0,00",
            porForma:["Dinheiro","Pix","Débito","Crédito"].map((nome,i)=>({forma:nome.toLowerCase(),nome,valor:["380,00","632,00","324,00","284,00"][i]})),
            movimentos:[{tipo:"suprimento",valor:"50,00",motivo:"Troco",quando:"2026-12-12T09:00:00",usuario:"Ana"},
                        {tipo:"sangria",valor:"100,00",motivo:"Cofre",quando:"2026-12-12T10:20:00",usuario:"Renan"}]})
        const estado = {caixa:"Nosso Caixa",aberto:true, resumo, historico, computadores:[]}
        Api.respostas.caixa_fechar_previa = ok({diferencaCentavos:-47500,diferenca:"-475,00",esperado:"480,00",contado:"5,00"})
        Api.respostas.caixa_estado = () => ok(estado)
        Api.respostas.caixa_resumo = p => ok(Object.assign({},resumo,historico[0],{sessao:historico[0]}))
        Api.respostas.contas_loja = ok([])
        const vendas = () => ok(lote.devedores.map((c,i) => ({id:"v"+i,numero:1842-i,cliente:c.nome,caixa:"Nosso Caixa",vendedor:"Ana",itens:2,total:"332,00",formas:"Dinheiro + Pix",criadoEm:"2026-12-12T09:32:00",situacao:"concluida"})))
        Api.respostas.vendas_listar = () => ok(vendas().dados.slice(0,8))
        abrir("TelaCaixa",{},d.z)
        const abas = findChild(t,"abasDoCaixa")
        verify(!!abas && abas.visible, "Resumo e Vendas em qualquer largura")
        const gaveta = todos(t, i=>i.visible && i.objectName === "dinheiroNaGaveta")[0], hoje = todos(t,i=>i.visible && i.objectName === "hojeNesteCaixa")[0]
        if (Tema.estreito) verify(caixa(gaveta,true).y < caixa(hoje,true).y)
        else verify(caixa(gaveta,true).x + gaveta.width < caixa(hoje,true).x)
        ver("caixa",d)
        tabAte(abas)
        keyClick(Qt.Key_Right)
        keyClick(Qt.Key_Return)
        const lista = findChild(t,"vendasDoCaixa")
        tryVerify(()=>lista.visible && lista.count === 8)
        tabAte(lista)
        keyClick(Qt.Key_Down)
        verify(lista.currentIndex >= 0)
        ver("caixa_vendas",d)
        tabAte(abas)
        keyClick(Qt.Key_Left)
        keyClick(Qt.Key_Return)
        tryVerify(()=>gaveta.visible)
        const link = acao("Caixas anteriores")
        tabAte(link)
        keyClick(Qt.Key_Return)
        const anteriores = findChild(t,"listaDeCaixas")
        tryVerify(()=>anteriores.visible && anteriores.count === 4)
        anteriores.forceActiveFocus()
        ver("caixa_anteriores",d)
        keyClick(Qt.Key_Return)
        tryVerify(()=>!!t.anterior)
        verify(!todos(t,i=>i.visible && i.text === "Fechar caixa").length)
        acao("Imprimir")
        Tema.oculto = true
        wait(80)
        verify(!textos(t).some(i => i.text.includes("395,00")))
        keyClick(Qt.Key_Escape)
        tryVerify(()=>anteriores.visible)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>gaveta.visible)
        Tema.oculto = false
        if (d.tag === "dely_1366x768") {
            for (const nome of ["Sangria","Suprimento","Fechar caixa"]) {
                passar(500)
                tabAte(acao(nome))
                keyClick(Qt.Key_Return)
                const j = janela(nome === "Fechar caixa" ? "Fechar o caixa" : nome)
                keyClick("5")
                keyClick(Qt.Key_Return)
                verify(j.visible)
                sairDaJanela(j)
            }
        }
        Api.respostas.caixa_estado = () => ok(Object.assign({},estado,{aberto:false,resumo:null}))
        t.carregar()
        tryVerify(()=>!abas.visible)
        ver("caixa_fechado",d)
        acao("Abrir caixa")
        acao("Ver todos")
    }
    // O quadro acompanha as linhas: com todas à vista, a roda do mouse não pode cortar a primeira.
    function cabeSemRolar(l) {
        // Na janela pequena o quadro já ocupa tudo o que há, e aí ela rola.
        const quadro = l.parent, lugar = quadro.parent
        tryVerify(()=>l.height > 0 && (l.contentHeight <= l.height + 1 || quadro.y + quadro.height >= lugar.height - 1), 2000,
                  l.objectName + " rola sem precisar: " + l.contentHeight + " em " + l.height)
    }
    function test_trocas_data() { return visuais() }
    function test_trocas(d) {
        iniciar(d)
        const itens = ["Marina Costa","Diogo Reis","Lúcia Alves"].map((cliente,i) => ({
            id:"id"+i, numero:82-i, caixa:"Nosso Caixa", cliente, vendaId:"v"+i, vendaNumero:1842-i,
            quando:"12/12/2026 14:20", usuario:"Ana", saldo:"28,50", valor:"52,50", itens:"1 × Filtro de ar",
            motivo:"Comprou a mais", como:"Vale-troca nº " + (82-i), valeId:"vale"+i, valeUsado:i===1,
            cancelada:i===2, situacao:"concluida", criadoEm:"2026-12-12T14:20:00", total:"332,00", formas:"Dinheiro + Pix"}))
        Api.respostas.vendas_listar = ok(itens.map(x=>Object.assign({},x,{numero:x.vendaNumero,itens:1})))
        Api.respostas.vales_abertos = ok(itens)
        Api.respostas.devolucoes_listar = ok(itens)
        abrir("TelaTrocas",{},d.z)
        const vendas = findChild(t,"listaDeVendasDaTroca")
        verify(!!vendas && !!vendas.irParaLinha,"Devolver tem trave e colunas")
        ver("trocas",d)
        if (d.z !== "400x800") verify(vendas.parent.height < t.height / 2, "Quadro acompanha a última venda")
        cabeSemRolar(vendas)
        const abas = findChild(t,"abasDeTrocas")
        tabAte(abas)
        keyClick(Qt.Key_Right)
        keyClick(Qt.Key_Return)
        const vales = findChild(t,"listaDeVales")
        tryVerify(()=>vales.visible && vales.count === 3)
        cabeSemRolar(vales)
        acao("Usar no Vender")
        acao("Imprimir")
        tabAte(vales)
        ver("vales",d)
        keyClick(Qt.Key_Return)
        const vale = janela("Vale-troca")
        verify(textos(vale.contentItem).some(i=>i.text.includes("28,50")))
        sairDaJanela(vale)
        if (d.tag === "dely_1366x768") {
            t.focarBusca()
            for (const l of "lucia") keyClick(l)
            tryCompare(vales,"count",1)
            compare(vales.model[0].numero,80)
            clicar(acao("Imprimir"))
            compare(Api.chamados.filter(x=>x.tipo==="vale").pop().id,"id2")
            passar(550)
            w.avisosDoAbismo.esvaziar()
            passar(600)
        }
        tabAte(abas)
        keyClick(Qt.Key_Right)
        keyClick(Qt.Key_Return)
        const feitas = findChild(t,"listaDeTrocasFeitas")
        tryVerify(()=>feitas.visible && feitas.count === 3)
        cabeSemRolar(feitas)
        tabAte(feitas)
        ver("ja_devolvidas",d)
        Tema.oculto = true
        wait(100)
        verify(!textos(t).some(i=>i.text.includes("52,50")))
        keyClick(Qt.Key_Return)
        const detalhe = janela("Devolução 82")
        verify(!textos(detalhe.contentItem).some(i=>i.text.includes("52,50")))
        const desfazer = todos(detalhe.contentItem,i=>i.text==="Desfazer" && i.clicked)[0]
        verify(!!desfazer)
        if (d.tag === "dely_1366x768") {
            clicar(desfazer)
            const pergunta = janela("Desfazer a devolução 82")
            sairDaJanela(pergunta)
        } else sairDaJanela(detalhe)
    }
    function test_devolucao_data() { return visuais() }
    function test_devolucao(d) {
        iniciar(d)
        const itens = ["Filtro de óleo", "Jogo de pastilhas de freio", "Correia do alternador"].map((descricao,i) => ({
            vendaItemId:"i"+i, descricao, codigo:"F"+(2701+i), unidade:"UN", vendido:"2", pode:i===2?"0":"2",
            devolvido:i===2?"2":"", encomendado:"0", entregue:"2", valorUnitario:"28,00"}))
        const venda = {id:"v1", numero:1842, caixa:"Nosso Caixa", quando:"12/12/2026 às 09:32", cliente:"Marina Costa",
                       situacao:"concluida", total:"332,00", crediarioAberto:"0,00", itens}
        Api.respostas.devolucao_venda = ok(venda)
        Api.respostas.devolucao_calcular = p => {
            const selecionado = p.itens.some(i=>i.quantidade==="1")
            return ok({precisaResto:false, itens:selecionado?1:0, valor:selecionado?"27,99":"0,00", valoresDosItens:selecionado?{i0:"27,99"}:{},
                itensConferidos:[{id:"i0",fisica:1000,defeito:false}], erro:"", carteira:[], chequesDevolvidos:[],
                partes:selecionado?[{destino:p.destino,nome:"Vale-troca",valor:"27,99"}]:[]})
        }
        Api.respostas.devolucao_gravar = ok({id:"d1",valeId:"vale1",venda:{devolucoes:[{id:"d1",como:"vale-troca nº 82",saldoVale:"27,99"}]}})
        abrir("TelaDevolucao",{vendaId:"v1"},d.z)
        const abas = findChild(t,"abasDaDevolucao"), lista = findChild(t,"listaDaDevolucao")
        verify(!!abas && abas.visible && !!lista.irParaLinha,"Peças e Como devolver em abas com trave")
        verify(!acao("Como devolver").enabled)
        if (d.z !== "400x800") cabeSemRolar(lista)
        acao("Devolver tudo")
        tabAte(lista)
        keyClick(Qt.Key_Return)
        const campo = i => findChild(lista.itemAtIndex(i),"quantidadeDaDevolucao")
        tryVerify(()=>campo(0).entrada.activeFocus)
        keyClick("1")
        tryVerify(()=>t.calc.valor==="27,99")
        keyClick(Qt.Key_Return)
        tryVerify(()=>campo(1).entrada.activeFocus)
        keyClick(Qt.Key_Return)
        tryVerify(()=>acao("Como devolver").activeFocus)
        verify(textos(lista).some(i=>i.text.includes("27,99")))
        ver("devolucao",d)
        keyClick(Qt.Key_Return)
        tryCompare(t,"parte","como")
        const motivos = findChild(t,"motivosDaDevolucao")
        tabAte(motivos)
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_Return)
        tryVerify(()=>t.entrada().motivo==="Comprou a mais")
        ver("como_devolver",d)
        Tema.oculto = true
        passar(150)
        verify(!textos(t).some(i=>i.text.includes("27,99") || i.text.includes("332,00")))
        keyClick(Qt.Key_Escape)
        tryCompare(t,"parte","pecas")
        compare(t.entrada().itens[0].quantidade,"1")
        compare(t.entrada().motivo,"Comprou a mais")
        Tema.oculto = false
        tabAte(acao("Como devolver"))
        keyClick(Qt.Key_Return)
        tryCompare(t,"parte","como")
        const troca = findChild(t,"trocarAgora")
        tabAte(troca)
        keyClick(Qt.Key_Space)
        tryVerify(()=>troca.checked)
        acao("Devolver e trocar")
        keyClick(Qt.Key_Space)
        tabAte(acao("Devolver"))
        keyClick(Qt.Key_Return)
        const j = janela("Devolução feita")
        if (pasta) grabImage(w.contentItem).save(pasta + "/devolucao_feita_" + d.tag + ".png")
        compare(defeitos(j.contentItem).slice(0,8).join(" | "), "", "Comprovante")
        compare(Api.chamados.filter(x=>x.cmd==="devolucao_gravar").pop().dados.itensConferidos[0].fisica,1000)
        verify(textos(j.contentItem).some(i=>i.text.includes("27,99")))
        const imprimir = todos(j.contentItem,i=>i.text==="Imprimir comprovante" && i.clicked)[0]
        if (d.tag === "dely_1366x768") {
            clicar(imprimir)
            compare(Api.chamados.filter(x=>x.tipo==="devolucao").pop().id,"d1")
            verify(j.visible)
        }
        sairDaJanela(j)
    }
    function test_retomada() {
        iniciar({tema:"dely"})
        const tamanho = "1366x768"
        const venda = {numero:18, total:"27,99", situacao:"concluida", crediarioAberto:"0,00",
            itens:[{vendaItemId:"i0", descricao:"Filtro de óleo", codigo:"F2701", unidade:"UN", vendido:"1", pode:"1",
                    devolvido:"", encomendado:"0", entregue:"1", valorUnitario:"27,99"}]}
        Api.respostas.devolucao_venda = ok(venda)
        Api.respostas.devolucao_calcular = p => ok({valor:"27,99", itens:1, partes:[{nome:"Vale-troca", destino:"vale", valor:"27,99"}],
                                                   valoresDosItens:{i0:"27,99"}, precisaResto:false})
        const antigo = {escolha:{i0:{quantidade:"1",defeito:true}}, destino:"vale", resto:"pix", motivo:"Anel danificado",
                        chave:"chave-original", vencimento:"", cheques:null}
        const retomar = estado => abrir("TelaDevolucao",{vendaId:"v1",rascunhoRecuperado:{resumo:{id:"t1"},estado}},tamanho)
        retomar(antigo)
        compare(t.parte,"pecas")
        compare(t.trocarAgora,false)
        compare(t.entrada().itens[0].defeito,true)
        t.mudarParte("como")
        tabAte(findChild(t,"trocarAgora"))
        keyClick(Qt.Key_Space)
        verify(t.trocarAgora)
        t.guardarRascunhoAgora()
        const rec = Api.chamados.filter(p=>p.cmd==="trabalho_guardar" && p.dados.tipo==="devolucao").pop().dados.estado
        verify(!JSON.stringify(rec).includes("senha"))
        compare(rec.chave,"chave-original")
        abrir("TelaTrocas",{},tamanho)
        retomar(rec)
        compare(t.parte,"como")
        compare(t.trocarAgora,true)
        compare(t.entrada().motivo,"Anel danificado")
        compare(t.entrada().resto,"pix")
        compare(t.chaveDevolucao,"chave-original")
        acao("Devolver e trocar")
    }
    function test_desfazer_e_vale_usado() {
        iniciar({tema:"dely"})
        const venda = {id:"d", numero:23, vendaNumero:163, itens:"Filtro", valor:"47,00", como:"dinheiro",
                       emDinheiro:"47,00", motivo:"Não serviu", usuario:"Lúcia", quando:"Ontem"}
        Api.respostas.devolucoes_listar = ok([venda, Object.assign({},venda,{id:"d2",numero:24,como:"vale-troca nº 4",
                                                emDinheiro:"",valeUsado:true,valeVendaId:"v2"})])
        abrir("TelaTrocas",{secao:"feitas"},"1366x768")
        const lista = findChild(t,"listaDeTrocasFeitas")
        tryVerify(()=>lista.count===2)
        tabAte(lista)
        keyClick(Qt.Key_Return)
        const j = janela("Devolução 23")
        clicar(todos(j.contentItem,i=>i.text==="Desfazer" && i.clicked)[0])
        const p = janela("Desfazer a devolução 23")
        verify(p.mensagem.includes("47,00") && p.mensagem.includes("gaveta"))
        Tema.oculto = true
        tryVerify(()=>!p.mensagem.includes("47,00"))
        sairDaJanela(p)
        tabAte(lista)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        const usado = janela("Devolução 24")
        verify(!todos(usado.contentItem,i=>i.text==="Desfazer" && i.visible).length)
        verify(todos(usado.contentItem,i=>i.text==="Ver a venda" && i.visible).length>0)
        sairDaJanela(usado)
    }
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1])
    cena = cortes.cena(CASOS.replace("@PASTA@", json.dumps(os.getenv("ORG_FOTOS", ""))))
    api = cortes.API.rstrip()[:-1] + """
    function comResumo(cmd, d) { return d }
    function imprimir(tipo, id, feito) { chamados.push({cmd:"imprimir",tipo,id}); feito({ok:true,dados:{impresso:true}}) }
}
"""
    sistema = cortes.bancada.SISTEMA.replace("signal aberto", "signal salvou(int pedido, string resposta)\n    signal aberto")
    raise SystemExit(cortes.bancada.rodar(raiz, cena, api=api, tempo=45, extras={"Sistema": sistema}, casos=["Cortes024::test_" + c.removeprefix("test_") for c in sys.argv[2:]]))
