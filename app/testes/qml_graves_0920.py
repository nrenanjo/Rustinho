"""Regressões da 016 em telas reais, com a API simulada da bancada."""
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path.insert(0, str(AQUI))
import qml_024_pecas_novas as pecas  # noqa: E402

CENA = pecas.COMUM.replace('name: "PecasNovas024"', 'name: "Graves0920"') + """
    function test_mor01_data() {
        return [
            {tag: "centavos", custo: "45,50", texto: "R$ 45,50"},
            {tag: "milhar", custo: "1.234,56", texto: "R$ 1.234,56"},
            {tag: "zero", custo: "0,00", texto: "preço na hora"}
        ]
    }
    function test_mor01(d) {
        nova("n0", forns[0], {custo: d.custo})
        abrir()
        if (tela.pagina !== "novas") apertar("botaoRevisarNovas")
        tryCompare(tela, "pagina", "novas")
        tryVerify(() => tela.listaNovas && !!tela.listaNovas.itemAtIndex(0))
        const linha = tela.listaNovas.itemAtIndex(0)
        compare(linha.custo, d.texto)
        if (!linha.semCusto) {
            compare(tela.dinheiro(d.custo), d.texto)
            Tema.oculto = true
            compare(linha.custo, "R$ •••")
        }
    }
    function test_sugestao_xml() {
        escolha("e1", "conflito_gtin_fornecedor", forns[0], ["a", "b"])
        abrir()
        apertar("botaoComecarEscolhas")
        tryVerify(() => todos(tela, i => i.text === "Sugestão do Rustinho" && aVista(i)).length === 2)
        compare(tela.opcaoMarcada, -1)
    }
    function test_aviso_xml_data() {
        const casos = []
        for (const pagina of ["TelaInicio", "TelaPecas"]) {
            for (const botao of [true, false])
                casos.push({tag: pagina + (botao ? "_botao" : "_corpo"), pagina: pagina, botao: botao, falhaMenu:false})
            casos.push({tag: pagina + "_falha_menu", pagina: pagina, botao:false, falhaMenu:true})
        }
        return casos
    }
    // 023: no Início, o aviso do núcleo é uma pílula do abismo. A dispensada continua na lista, com `guardado`, por 45 minutos.
    function avisoDoXml(guardado) {
        return {id:"xml_pendencias", classe:"acao", categoria:"atencao", frase:"1 item de XML espera virar peça.", assunto:"xml_pendencias",
                titulo:"Pendências de identificação", acao:"Resolver com o assistente", funcao:"pecas", marca:"", guardado:!!guardado,
                botoes:[{nome:"Resolver com o assistente", acao:"abrir", funcao:"pecas", secao:"pendencias_xml", vista:"", alvo:""}]}
    }
    function pilulaDo(texto) {
        let raiz = w.contentItem
        while (raiz.parent) raiz = raiz.parent
        return todos(raiz, i => i.objectName === "pilulaDoAviso" && !i.saindo && i.texto === texto)[0] || null
    }
    // A releitura de 20 s do Início.
    function reler() { Array.from(tela.data).find(x => x && x.interval === 20000 && x.repeat === true).triggered() }
    function test_aviso_xml(d) {
        let ocultou = 0
        const aviso = avisoDoXml(false), noInicio = d.pagina === "TelaInicio"
        Api.respostas = Object.assign({}, Api.respostas, {
            menu: () => d.falhaMenu && ocultou ? {ok:false, erro:"Falha de leitura"} :
                ok({todos:[{id:"pecas", titulo:"Peças", icone:"pecas", pendencias:1, disponivel:true}]}),
            avisos_do_dia: () => ok({avisos:[avisoDoXml(ocultou > 0)], dispensados:[]}),
            aviso_dispensar: p => { if (p.id === aviso.id) ++ocultou; return ok({dispensado:true}) }
        })
        w.trocarPara(d.pagina, {})
        tryVerify(() => pilha().currentItem && !pilha().busy)
        tela = pilha().currentItem
        const alvo = () => noInicio ? pilulaDo(aviso.frase) : todos(tela, i => aVista(i) && i.objectName === "faixaPendenciasXml")[0]
        tryVerify(() => !!alvo())
        assentar(tela, 0)
        parar(alvo())
        // Enquanto o vão abre, o clique é de quem mirava a tela de antes.
        if (noInicio)
            wait(700)
        if (d.botao) {
            const botoes = () => todos(alvo(), i => (noInicio ? i.text === aviso.acao : i.objectName === "botaoPendenciasXml") && i.clicked !== undefined && i.visible)
            tryVerify(() => botoes().length > 0)
            mouseClick(botoes()[0])
            tryVerify(() => pilha().currentItem.objectName === "telaPendenciasXml")
            compare(ocultou, 0)
        } else if (d.pagina === "TelaPecas") {
            // 023: em Peças a frase é da tela, e não um aviso: o clique nela não a tira, nem a volta com o menu falhando.
            mouseClick(alvo(), 12, alvo().height / 2)
            // A pílula inteira abre o assistente. Ao voltar a pendência continua lá.
            tryVerify(() => pilha().currentItem.objectName === "telaPendenciasXml" && !pilha().busy)
            keyClick(Qt.Key_Escape)
            tryVerify(() => pilha().currentItem === tela && !pilha().busy)
            compare(quantos("aviso_dispensar"), 0)
            verify(alvo(), "a frase sumiu com um clique")
            compare(todos(tela, i => i.text === "Assistente de XML" && i.clicked !== undefined && aVista(i)).length, 0, "dois botões para o mesmo lugar")
            if (d.falhaMenu) {
                Api.respostas.menu = () => ({ok:false, erro:"Falha de leitura"})
                tela.atualizarPendenciasXml()
                compare(tela.pendenciasXml, 1)
                verify(alvo(), "a frase sumiu com a falha")
            }
        } else {
            mouseClick(alvo(), 40, alvo().height / 2)
            tryVerify(() => quantos("aviso_dispensar") === 1, 1200, "o clique no corpo dispensa pelo núcleo")
            tryVerify(() => ocultou === 1 && !alvo())
            const botao = () => todos(tela, i => i.text === "Assistente de XML" && i.clicked !== undefined && aVista(i))
            tryVerify(() => botao().length === 1, 2000, "O botão continua disponível durante a pausa")
            mouseClick(botao()[0])
            tryVerify(() => pilha().currentItem.objectName === "telaPendenciasXml")
            compare(ocultou, 1)
        }
    }
    function test_arrastar_xml_nao_recolhe_outro_aviso() {
        const xml = avisoDoXml(false), outro = Object.assign({}, xml, {id:"outro", assunto:"outro", frase:"Conferir.", botoes:[]})
        Api.respostas = Object.assign({}, Api.respostas, {
            menu: () => ok({todos:[{id:"pecas", titulo:"Peças", icone:"pecas", pendencias:1, disponivel:true}]}),
            avisos_do_dia: () => ok({avisos:[xml, outro], dispensados:[]}),
            aviso_dispensar: () => ok({dispensado:true})
        })
        w.trocarPara("TelaInicio", {})
        tryVerify(() => pilha().currentItem && !pilha().busy)
        tela = pilha().currentItem
        for (const sinal of [-1, 1]) {
            tryVerify(() => !!pilulaDo(xml.frase))
            wait(700)
            const f = pilulaDo(xml.frase)
            mouseDrag(f, f.width / 2, f.height / 2, sinal * f.width * 0.36, 0, Qt.LeftButton)
            wait(400)
            verify(!Api.chamados.some(c => c.cmd === "aviso_dispensar" && c.dados.id === "outro"), "o arrasto do XML não interfere nos outros avisos")
            verify(pilulaDo(outro.frase))
            tela.carregar()
        }
    }
    function test_volta_ao_inicio_durante_a_pausa() {
        let pausa = true
        const aviso = avisoDoXml(false)
        Api.respostas = Object.assign({}, Api.respostas, {
            menu: () => ok({todos:[{id:"pecas", titulo:"Peças", icone:"pecas", pendencias:1, disponivel:true}]}),
            avisos_do_dia: () => ok({avisos:[avisoDoXml(pausa)], dispensados:[]})
        })
        w.trocarPara("TelaInicio", {})
        tryVerify(() => pilha().currentItem && !pilha().busy)
        tela = pilha().currentItem
        const atalho = () => todos(tela, i => i.text === "Assistente de XML" && i.clicked !== undefined && aVista(i))
        tryVerify(() => atalho().length === 1, 2000, "A pausa sobrevive à volta para o Início")
        verify(!pilulaDo(aviso.frase))
        pausa = false
        reler()
        tryVerify(() => !!pilulaDo(aviso.frase) && atalho().length === 1, 3000, "Ao vencer, trazer o aviso e manter o atalho fixo")
    }
    function test_pausa_em_pecas() {
        Api.respostas = Object.assign({}, Api.respostas, {
            menu: () => ok({todos:[{id:"pecas",pendencias:1}]})
        })
        w.trocarPara("TelaPecas", {})
        tryVerify(() => pilha().currentItem && !pilha().busy && pilha().currentItem.pendenciasXml === 1)
        // 023: a pausa de 45 minutos é do aviso do Início. Aqui a frase fica até o item virar peça.
        const frase = todos(pilha().currentItem, i => i.objectName === "faixaPendenciasXml")[0]
        verify(aVista(frase))
        compare(frase.frase, "1 item de XML espera virar peça.")
    }
    function test_din03_categoria_data() {
        return [{tag:"entrada", texto:"Entrada", inicial:"Escolha a categoria"},
                {tag:"saida", texto:"Saída", inicial:"Sem categoria"}]
    }
    function test_din03_categoria(d) {
        const c = Qt.createComponent("rustinho/SecaoContas.qml")
        compare(c.status, Component.Ready, c.errorString())
        Api.respostas = Object.assign({}, Api.respostas, {
            permissao: p => ok({pode:p.acao==="financeiro"}),
            contas_loja: () => ok([{id:"caixa-geral", nome:"Caixa geral", saldo:"0,00", saldoInicial:"0,00", ativo:true}]),
            categorias: () => ok([{id:"receita",tipo:"receita",nome:"Rendimento"},{id:"despesa",tipo:"despesa",nome:"Tarifa"}]),
            conta_loja_extrato: () => ok({linhas:[]})
        })
        const s = createTemporaryObject(c, w.contentItem, {width:1180, height:640})
        compare(s.atual.id, "caixa-geral")
        const botao = todos(s, i => i.text === d.texto && typeof i.clicked === "function")[0]
        verify(!!botao)
        botao.clicked()
        const escolha = () => {
            for (const j of Array.from(ServicosDaTela.janelinhasAbertas || [])) {
                const itens = todos(j.contentItem, i => i.rotulo === "Categoria" && i.modelo !== undefined)
                if (itens.length) return itens[0]
            }
            return null
        }
        tryVerify(() => !!escolha())
        compare(escolha().modelo[0], d.inicial)
        compare(escolha().modelo[1], d.texto === "Entrada" ? "Rendimento" : "Tarifa")
    }
    function test_comissao_sem_conta_data() {
        return [{tag:"zero", valor:"0,00", vendas:1, movimento:true},
                {tag:"negativa", valor:"-3,00", vendas:0, movimento:true},
                {tag:"vazio", valor:"0,00", vendas:0, movimento:false}]
    }
    function test_comissao_sem_conta(d) {
        failOnWarning(/onConferirConsultas|TypeError|ReferenceError/)
        const comp = Qt.createComponent("rustinho/SecaoComissoes.qml")
        compare(comp.status, Component.Ready, comp.errorString())
        const s = createTemporaryObject(comp, w.contentItem, {width:1180, height:640})
        const v = {nome:"Ana", usuarioId:"u1", vendas:d.vendas, vendido:"0,00", comissao:d.valor,
                   temMovimento:d.movimento, geraConta:false, jaFechado:""}
        const r = {de:"01/02/2025", ate:"28/02/2025", podeFechar:true, vendedores:[v], fechamentos:[]}
        Api.respostas = Object.assign({}, Api.respostas, {comissoes: p => ok(r)})
        s.restaurar({de:r.de, ate:r.ate, periodo:""})
        const fechar = () => todos(s, i => i.text === "Fechar" && i.tipo !== undefined && aVista(i))
        tryVerify(() => todos(s, i => i.text === "Ana").length > 0)
        compare(fechar().length, d.movimento ? 1 : 0)
        if (!d.movimento) return
        fechar()[0].clicked()
        const painel = () => Array.from(ServicosDaTela.janelinhasAbertas || []).find(x => x.vendedor)
        tryVerify(() => !!painel())
        const visivel = f => todos(painel().contentItem, i => f(i) && i.visible).length
        compare(visivel(i => i.rotulo === "Pagar em"), 0)
        compare(visivel(i => i.text === "Fechar sem lançar" && typeof i.clicked === "function"), 1)
        let enviado = null
        Api.respostas = Object.assign({}, Api.respostas, {comissao_fechar: p => {
            enviado = p
            return {ok:false, campo:"conferido", erro:"Confira de novo."}
        }})
        painel().salvar()
        tryVerify(() => !!enviado)
        compare(enviado.conferido, {vendas:d.vendas, vendido:"0,00", comissao:d.valor, saldoAnterior:""})
        tryVerify(() => !painel() || !painel().visible)
        compare(s.erro, "Confira de novo.")
    }
    function test_tel08_trocar_cliente_na_encomenda() {
        Api.respostas = Object.assign({}, Api.respostas, {
            encomendas_painel:() => ok({encomendas:[]}), pessoas_buscar:() => ok({itens:[]})
        })
        const comp = Qt.createComponent("rustinho/SecaoEncomendas.qml")
        compare(comp.status, Component.Ready, comp.errorString())
        const s = createTemporaryObject(comp, w.contentItem, {width:1180,height:640})
        s.nova()
        const popup = () => Array.from(ServicosDaTela.janelinhasAbertas || []).find(x => x.escolherCliente)
        tryVerify(() => !!popup())
        const p = popup()
        const cliente = todos(p.contentItem, i => i.rotulo === "Cliente")[0]
        const fone = todos(p.contentItem, i => i.rotulo === "Celular (para o WhatsApp)")[0]
        p.escolherCliente({id:"a",nome:"Cliente A",telefone:"000"})
        compare(fone.texto, "000")
        cliente.texto = "Outro"
        cliente.editado()
        compare([p.clienteId, fone.texto], ["",""])
        fone.texto = "001"
        cliente.texto = "Outro cliente"
        cliente.editado()
        compare(fone.texto, "001")
    }
    function test_tel06_sair_do_resultado() {
        const encerradas = []
        Api.respostas = Object.assign({}, Api.respostas, {
            gerente_encerrar:d => { encerradas.push(d || {}); return ok(null) },
            dre_indicadores:() => ok(null), dre_apurar:() => ok(null),
            dre_serie:() => ok([]), dre_despesas:() => ok({categorias:[]}), painel_resumo:() => ok(null)
        })
        const comp = Qt.createComponent("rustinho/TelaPainel.qml")
        compare(comp.status, Component.Ready, comp.errorString())
        const t = createTemporaryObject(comp, w.contentItem, {width:1180, height:640, secao:"dre"})
        tryVerify(() => todos(t, i => i.objectName === "rolagemDaDre").length === 1)
        t.secao = "pecas"
        tryVerify(() => todos(t, i => i.objectName === "rolagemDosIndicadores").length === 1)
        wait(70)
        compare(encerradas.length, 0)
        t.secao = "resumo"
        tryCompare(encerradas, "length", 1)
        compare(encerradas[0].acoes, ["resultados"])
        t.secao = "dre"
        t.destroy()
        tryCompare(encerradas, "length", 2)
        compare(encerradas[1].acoes, ["resultados"])
    }
    function test_pec08_conferir_uma_peca_que_ja_tem_etiqueta() {
        const c = Qt.createComponent("rustinho/TelaEtiquetas.qml")
        const s = createTemporaryObject(c,w.contentItem,{width:1180,height:680})
        const oferta = {preco:"8,50",validade:"Até 31/12/2099"}
        const e = {produtoId:"p",nome:"Peça",codigo:"P1",preco:"10,00",semPreco:false,barras:"101",textoBarras:"P1",oferta:oferta,bloqueio:""}
        Api.respostas = Object.assign({},Api.respostas,{etiqueta_previa:()=>ok(e)})
        s.itens = [{etiqueta:e,quantidade:1}]
        s.escolherPreco(s.itens[0],"oferta")
        s.bloqueadas = [{etiqueta:Object.assign({},e,{bloqueio:"Conferir código"}),quantidade:2}]
        s.reconferirBloqueadas()
        let itens = s.pedidoImpressao().itens
        compare(itens.length,2)
        compare(itens[0].oferta,oferta)
        compare(itens[0].quantidade,1)
        verify(!itens[1].oferta)
        compare(itens[1].quantidade,2)
        s.bloqueadas = [{etiqueta:e,quantidade:2,promocional:true}]
        s.reconferirBloqueadas()
        itens = s.pedidoImpressao().itens
        compare(itens.length,2)
        compare(itens[0].oferta,oferta)
        compare(itens[0].quantidade,3)
    }
    function test_pec08_anotar_a_escolha_da_oferta() {
        const c = Qt.createComponent("rustinho/TelaEtiquetas.qml")
        compare(c.status, Component.Ready, c.errorString())
        const s = createTemporaryObject(c,w.contentItem,{width:1180,height:680})
        const oferta = {preco:"8,50",validade:"Até 31/12/2099"}
        let e = {produtoId:"p",nome:"Peça",codigo:"P1",preco:"10,00",semPreco:false,barras:"101",textoBarras:"P1",oferta:oferta}
        Api.respostas = Object.assign({},Api.respostas,{etiqueta_previa:()=>ok(e)})
        s.itens = [{etiqueta:e,quantidade:1}]
        s.escolherPreco(s.itens[0],"oferta")
        const est = JSON.parse(JSON.stringify(s.dadosDaLista()))
        s.retomar(est)
        compare(s.pedidoImpressao().itens[0].oferta,oferta)
        e = Object.assign({},e,{bloqueio:"Código repetido"})
        s.retomar(est)
        compare(s.bloqueadas.length,1)
        e = Object.assign({},e,{bloqueio:"",oferta:{preco:"8,99",validade:oferta.validade}})
        s.reconferirBloqueadas()
        compare(s.itens.length,1)
        verify(!s.pedidoImpressao().itens[0].oferta,"Não escolher sozinha uma oferta diferente após Duplicatas")
        e = Object.assign({},e,{bloqueio:"Em conferência",oferta:oferta})
        s.retomar(est)
        e = Object.assign({},e,{oferta:{preco:"8,99",validade:oferta.validade}})
        s.reconferirBloqueadas()
        compare(s.bloqueadas.length,1)
        e = Object.assign({},e,{bloqueio:""})
        s.reconferirBloqueadas()
        verify(!s.pedidoImpressao().itens[0].oferta,"Não marcar a nova oferta após duas conferências")
        s.retomar(est)
        verify(!s.pedidoImpressao().itens[0].oferta)
    }
    function test_pec08_data() {
        return [{tag:"janela", largura:1180}, {tag:"estreita", largura:540}]
    }
    function test_pec08(d) {
        const c = Qt.createComponent("rustinho/TelaEtiquetas.qml")
        compare(c.status, Component.Ready, c.errorString())
        const s = createTemporaryObject(c, w.contentItem, {width:d.largura,height:680})
        const normal = {produtoId:"p",nome:"Peça",codigo:"P1",preco:"10,00",semPreco:false,barras:"101",textoBarras:"P1"}
        const oferta = {preco:"8,50",validade:"Até 31/12/2099"}
        s.opcoes = {modelos:[{id:"33",nome:"33",detalhe:"Teste",largura:63.5,altura:25.4,colunas:3,linhas:11,esquerda:7,topo:8,espacoH:2,espacoV:0}]}
        s.itens = [{etiqueta:Object.assign({},normal,{oferta:oferta}),quantidade:1},
                   {etiqueta:Object.assign({},normal,{produtoId:"q"}),quantidade:2}]
        const escolhas = () => todos(s,i => i.objectName === "precoDaEtiqueta")
        tryVerify(() => escolhas().length === 1,1500)
        compare(escolhas()[0].atual,"normal")
        compare(s.pedidoImpressao().itens[0].precoNormal,"10,00")
        verify(!s.pedidoImpressao().itens[0].oferta)
        escolhas()[0].escolhido("oferta")
        tryCompare(escolhas()[0],"atual","oferta")
        const itens = s.pedidoImpressao().itens
        compare(itens[0].oferta,oferta)
        verify(!itens[1].oferta)
        s.parte = "folha"
        tryVerify(() => todos(s,i => i.objectName === "validadeNaPrevia" && i.text === oferta.validade).length === 1)
        compare(todos(s,i => i.objectName === "precoNaPrevia")[0].text,"R$ 8,50")
        s.parte = "pecas"
        escolhas()[0].escolhido("normal")
        compare(todos(s,i => i.objectName === "precoNaPrevia")[0].text,"R$ 10,00")
        verify(!s.pedidoImpressao().itens[0].oferta)
    }
    function test_din18_data() {
        return [{tag:"Painel", tela:"SecaoResumo"}, {tag:"DRE", tela:"SecaoIndicadores"}]
    }
    function test_din18(d) {
        const c = Qt.createComponent("rustinho/" + d.tela + ".qml")
        compare(c.status, Component.Ready, c.errorString())
        const s = createTemporaryObject(c,w.contentItem,{width:1180,height:640})
        const vazio = {total:"0,00",vendas:0,ticket:"0,00"}
        s.r = {periodo:{rotulo:"Hoje"}, porQuantidade:[], porReceita:[], porLucro:[], porMargem:[],
            vendedores:[], nota:"", criterioVendedor:"", hoje:vazio, mes:vazio, ano:vazio, mesNome:"Mês",
            anoNumero:"2026", comparacao:"", comparacaoSubiu:false, margemMes:"", lucroMes:"0,00",
            resultados:false, financeiro:false, semCusto:0, formas:[], maisVendidos:[], porHora:[], porDia:[], porMes:[],
            devolucoesPecas:[{nome:"Filtro de teste", quantidade:"1", unidade:"UN", valor:"8,00", saldo:"-8,00"}]}
        const linha = () => todos(s, i => i.objectName === "devolucaoDoRanking")[0]
        tryVerify(() => !!linha(), 1000)
        verify(linha().text.includes("Filtro de teste"))
        verify(linha().text.includes("8,00"))
        verify(linha().text.includes("-8,00"))
        Tema.oculto = true
        verify(!linha().text.includes("8,00"))
        s.r = Object.assign({},s.r,{devolucoesPecas:[]})
        tryVerify(() => !linha())
    }
    function test_tel01() {
        const comp = Qt.createComponent("rustinho/SecaoComissoes.qml")
        compare(comp.status, Component.Ready, comp.errorString())
        const s = createTemporaryObject(comp, w.contentItem, {width: 1180, height: 640})
        const vendedor = {nome: "Ana", usuarioId: "u1", vendas: 1, vendido: "80,00", comissao: "8,00", jaFechado: ""}
        const r = {de: "01/02/2025", ate: "28/02/2025", podeFechar: true, vendedores: [vendedor], fechamentos: []}
        Api.respostas = Object.assign({}, Api.respostas, {comissoes: p => ok(r)})
        s.restaurar({de: r.de, ate: r.ate, periodo: ""})
        const fechar = () => todos(s, i => i.text === "Fechar" && i.tipo !== undefined && aVista(i))
        tryVerify(() => fechar().length === 1)
        const campo = todos(s, i => i.dica === "até" && i.texto === r.ate)[0]
        verify(!!campo)
        campo.texto = "10/02/2025"
        compare(fechar().length, 0, "Não fechar com vendas de outro período")
        r.ate = campo.texto
        s.carregar()
        tryVerify(() => fechar().length === 1)
        Api.respostas = Object.assign({}, Api.respostas, {comissoes: p => ({ok: false, erro: "Falha de leitura"})})
        s.carregar()
        compare(fechar().length, 0)
    }
}
"""

if __name__ == "__main__":
    sistema = pecas.bancada.SISTEMA.replace("QtObject {", "QtObject {\n    signal salvou(int numero, string resposta)")
    api = pecas.assistente.API.replace("    function esquecer(canal) {}", """    function esquecer(canal) {}
    signal conferirConsultas()
    function comandoAtivo() { return false }""")
    raise SystemExit(pecas.bancada.rodar(AQUI.parents[1], CENA, api=api, extras={"Sistema": sistema}))
