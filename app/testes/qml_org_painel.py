"""Dev4. Painel real e núcleo de bancada. RUSTINHO_CAPTURAS recebe a pasta das fotos."""
import json
import os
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
    name: "PainelOrg"
    when: windowShown
    property var w
    property var pilha
    property var memoria: ({})
    readonly property var t: pilha?.currentItem || null
    function ok(dados) { return {ok:true, dados} }
    function barras(nomes, valores, destaque, unidade) {
        return nomes.map((rotulo, i) => ({rotulo:String(rotulo), valor:String(valores[i])+(unidade ? "" : ",00"),
            curto:String(valores[i]).replace(".",","), parte:valores[i]/Math.max(...valores),
            dica:String(rotulo)+" · 4 vendas", destaque:i===destaque, futuro:false}))
    }
    function dados() {
        const nomes = ["Óleo 5W30","Filtro de óleo","Pastilha de freio","Filtro de ar","Correia dentada"]
        const formas = ["Pix","Dinheiro","Crédito","Débito","Crediário"]
        const vendedores = ["Ana","Bruno","Renan"]
        const linha = (nome,i) => ({nome, detalhe:(8-i)+" vendas", parte:[1,.7,.56,.45,.31][i],
            percentual:["35%","26%","18%","13%","8%"][i], valor:["8.200,00","5.400,00","3.200,00","2.600,00","1.000,00"][i]})
        const resumo = {hoje:{total:"1.620,00",vendas:8},mes:{total:"20.400,00",vendas:102,ticket:"200,00"},
            ano:{total:"331.400,00",vendas:1040}, mesNome:"dezembro",anoNumero:"2026",comparacao:"+12% que novembro, até o dia 12",
            comparacaoSubiu:true, resultados:true, financeiro:true, semCusto:0, lucroMes:"7.200,00", margemMes:"35,29%",
            aReceber:"5.000,00",receberVencido:"450,00",pagar7Dias:"1.910,00",pagarVencido:"180,00",
            porDia:barras(["01","02","03","04","05","06","07","08","09","10","11","12"],
                [1810,1970,1550,2200,1860,0,1920,2180,1510,1830,1950,1620],11),
            porMes:barras("jan fev mar abr mai jun jul ago set out nov dez".split(" "),[23,26,28,25,30,28,25,32,27,33,34,20.4],11),
            porHora:barras("8h 9h 10h 11h 12h 13h 14h 15h 16h 17h".split(" "),[16,24,29,25,10,15,22,38,26,14],7,true),
            formas:formas.map(linha),maisVendidos:nomes.map((n,i)=>Object.assign(linha(n,i),{produtoId:"p"+i,detalhe:(84-i*12)+" UN"})),
            vendedores:vendedores.map(linha),devolucoesPecas:[]}
        const periodo={rotulo:"Dezembro de 2026",tipo:"mes",de:"2026-12-01",ate:"2026-12-12",parcial:true}
        const comercial={quantidade:102,vendasLiquidas:"20.400,00",ticket:"200,00",itensPorVenda:"3,5",descontos:"120,00",
            devolucoes:2,devolucoesValor:"80,00",canceladas:1,canceladasValor:"45,00"}
        const produtos=nomes.slice(0,3).map((nome,i)=>({nome,produtoId:"p"+i,unidade:"UN",quantidade:["84","59","42"][i],
            parte:[1,.7,.5][i],receita:["5.040,00","3.864,00","1.652,00"][i],lucro:["1.680,00","1.200,00","826,00"][i],
            margem:["50,00%","34,78%","33,33%"][i]}))
        const equipe=vendedores.map((nome,i)=>({nome,id:"u"+i,vendas:[36,24,42][i],receita:["8.620,00","5.480,00","6.300,00"][i],
            lucro:["3.020,00","1.970,00","2.210,00"][i],margem:["35,03%","35,95%","35,08%"][i],ticket:"200,00",descontos:"35,00",
            devolucoes:2,devolucoesValor:"80,00",canceladas:1,canceladasValor:"45,00",semCusto:false}))
        const curta=[
            ["receita_liquida","Receita líquida","20.400,00","100%"],["cmv","Custo das mercadorias","-13.200,00","64,71%"],
            ["lucro_bruto","Lucro bruto","7.200,00","35,29%"],["despesas","Despesas","-3.100,00","15,20%"],
            ["resultado","Resultado gerencial estimado","4.100,00","20,10%"]
        ].map(([id,nome,valor,percentual])=>({id,nome,valor,percentual,detalhavel:id==="cmv",subtotal:["lucro_bruto","resultado"].includes(id)}))
        const itens=nomes.map((n,i)=>({data:"12/12/2026",descricao:"Venda "+(1842-i)+" · "+n,categoria:"",fornecedor:"",
            valor:"332,00",origem:"venda",origemId:"v"+i,semCompetencia:false}))
        const categorias=["Ocupação","Serviços","Tributos","Energia"].map((categoria,i)=>({
            categoria,grupo:"Despesas fixas",quantidade:i+1,valor:["1.500,00","700,00","490,00","410,00"][i],
            percentual:["48,39%","22,58%","15,81%","13,22%"][i],parte:[1,.47,.33,.27][i]}))
        const grupos=[{id:"fixas",nome:"Despesas fixas",descricao:"Aluguel e energia."},
                      {id:"tributos",nome:"Tributos sobre vendas",descricao:"Impostos da venda."}]
        return {
            trabalho_abrir:ok(null),trabalho_guardar:ok({id:"t1"}),trabalho_descartar:ok(null),
            dre_apurar:d=>d.preverDatas ? (d.ate==="30/11/2026" ? {ok:false,campo:"ate",erro:"A data final é antes da inicial."}
                :ok({periodo:{dias:11},comercial})) :ok({periodo,comercial,curta,linhas:curta,base:"Por competência",comparacao:{rotulo:"Novembro de 2026"},
                margemBruta:"35,29%",margemContribuicao:"30%",resultadoComparavel:true,estado:"completo",estadoTexto:"Completo",
                pendencias:[],avisos:["As vendas entram no dia em que foram concluídas."],vendedor:"",
                variacoes:["Vendas líquidas","Lucro bruto","Margem bruta","Despesas"].map((nome,i)=>({nome,
                    atual:["20.400,00","7.200,00","35,29%","3.100,00"][i],anterior:["34.000,00","12.200,00","35,88%","3.600,00"][i],
                    variacao:["-40%","-41%","-0,59 p.p.","-14%"][i],melhorou:i===3,subiu:false}))}),
            dre_serie:ok(resumo.porMes.map(b=>Object.assign({},b,{vendas:"20.400,00",receita:"20.400,00",lucroBruto:"7.200,00",
                despesas:"3.100,00",resultado:"4.100,00",parcial:b.destaque,estado:"completo",vVendas:2040000,vResultado:410000}))),
            dre_despesas:ok({total:"3.100,00",totalFiltrado:"1.500,00",quantidade:5,categorias,lancamentos:itens}),
            dre_detalhe:ok({nome:"Custo das mercadorias",quantidade:5,total:"13.200,00",itens}),
            dre_metas:ok([{id:"m",indicador:"vendas",indicadorNome:"Vendas líquidas",periodo:"mes",periodoRotulo:periodo.rotulo,
                vendedor:"Loja",vendedorId:"",realizado:"R$ 13.600,00",meta:"R$ 20.000,00",percentual:"68%",diferenca:"R$ -6.400,00",
                parte:.68,unidade:"R$",atingida:false}]),
            dre_classificacao:ok({confirmada:false,grupos,nota:"Confira com o contador.",categorias:categorias.map((c,i)=>({
                id:"c"+i,ativo:true,nome:c.categoria,grupo:i===2?"tributos":"fixas",tipo:"saida"}))}),
            dre_indicadores:ok({periodo,comercial,porQuantidade:produtos,porReceita:produtos,porLucro:produtos,porMargem:produtos,
                vendedores:equipe,semCusto:[],devolucoesPecas:[],criterioVendedor:"Cada venda conta para quem a concluiu no caixa.",
                nota:"Serviços não entram. As devoluções são descontadas e o desconto geral é dividido entre os itens."}),
            produto_abrir:d=>ok(Object.assign(vazia(),{id:d.id,nome:"Filtro de óleo",codigo:"0142",unidade:"UN",estoque:"12",estoqueValor:12,verCustos:true,precos:[]})),
            ufs_listar:ok({ufs:["SP"]}),pessoa_abrir:d=>ok({id:d.id,codigo:"1",codigoAviso:"",historico:[],nome:"Oficina",ativo:true,tipo:"J",veiculos:[],
                cliente:d.id.startsWith("cl"),fornecedor:d.id.startsWith("fo"),documento:"",fantasia:"",ie:"",indicadorIe:0,
                telefone:"",celular:"",email:"",cep:"",logradouro:"",numero:"",complemento:"",bairro:"",municipio:"",uf:"SP",
                limiteCredito:"",diaVencimento:"",observacoes:""}),
            menu:ok({todos:[]}),avisos_do_dia:ok([]),permissao:ok({pode:true}),usuarios_listar:ok(vendedores.map((nome,i)=>({nome,id:"u"+i,ativo:true}))),
            lembranca_ler: p => Api.lerLembranca(p, w.estado, memoria[p.tela] || null),
            lembranca_guardar: p => {
                const r = Api.guardarLembranca(p, w.estado)
                if (r.ok) memoria[p.tela] = JSON.parse(JSON.stringify(p.estado))
                return r
            },
            painel_resumo:ok(resumo),dre_resumo:ok({despesas:"3.100,00",resultado:"4.100,00",estado:"completo",ticket:"200,00",
                resultadoNegativo:false,devolucoes:"80,00",avisos:[],metas:[]}),
            painel_clientes:ok({totalComCliente:"25.200,00",parteComCliente:"82%",clientes:84,novos:12,ticket:"210,00",
                itens:["Oficina Central","Marina Costa","Carlos Pereira","Jonas Ribeiro","Sérgio Castro"].map((nome,i)=>({
                    nome,clienteId:"cl"+i,posicao:i+1,ultima:"08/12/2026",compras:12-i,ticket:"350,00",deve:i?"":"120,00",
                    vencido:i===0,parte:linha(nome,i).parte,total:["4.200,00","3.000,00","2.240,00","1.880,00","1.320,00"][i]}))}),
            painel_fornecedores:ok({total:"16.000,00",resultados:true,notas:25,fornecedores:5,
                itens:["Serra Distribuidora","Auto Sul","Rota Peças","Vale Autopeças","Pioneira Lubrificantes"].map((nome,i)=>({
                    nome,fornecedorId:"fo"+i,cidade:"São Paulo",posicao:i+1,pecas:48-i,ultima:"08/12/2026",notas:[10,6,4,3,2][i],
                    percentual:["40%","30%","15%","10%","5%"][i],parte:[1,.75,.375,.25,.125][i],
                    total:["6.400,00","4.800,00","2.400,00","1.600,00","800,00"][i]}))}),
            painel_pagamentos:ok({total:"20.400,00",vendas:102,naHora:"19.400,00",naHoraParte:"95%",depois:"1.000,00",
                depoisParte:"5%",itens:resumo.formas}),
            gerente_encerrar:ok(null),menu_usar:ok(null)
        }
    }
    function initTestCase() {
        Api.respostas = dados()
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        w.requestActivate()
        tryVerify(()=>w.active,3000)
        Api.esperaTerminou()
        w.estado = {usuario:{id:"ana",nome:"Ana",gerente:true,papel:"gerente"},loja:"Teste",caixa:"1"}
        verify(w.trocarPara("TelaInicio"))
        pilha = achar(w.contentItem, i=>i.depth!==undefined && typeof i.pop==="function")
        verify(!!pilha)
    }
    function cleanupTestCase() { w.visible=false; w.destroy() }
    function achar(o,f) {
        if (!o || !o.visible) return null
        if (f(o)) return o
        for (const filho of o.children) {
            const a=achar(filho,f)
            if (a) return a
        }
        return null
    }
    function init() {
        w.trocarPara("TelaInicio")
        memoria=({})
        Api.respostas=dados()
        Api.respostas.olho_privacidade = d => ok({protegidos:[], liberados:d.grupos || [], autorizado:false})
        Api.chamados=[]
        Tema.oculto=false
        Tema.tema="dely"
        w.width=1366; w.height=768
    }
    function abrir(secao) {
        w.abrir("TelaPainel",{secao:secao||"resumo"})
        tryVerify(()=>!pilha.busy && t && t.nomeNaNavegacao==="Painel")
        assentar(w.contentItem,80)
        verify(!!achar(t,i=>i.source!==undefined && i.item && typeof i.item.carregar==="function"),"a seção não abriu")
    }
    function janela() { return w.janelinhasAbertas[w.janelinhasAbertas.length-1] || null }
    function fecharJanelas() {
        while (janela()) {
            const j=janela()
            j.close()
            tryVerify(()=>janela()!==j,3000)
        }
        passar(100)
    }
    function cleanup() { fecharJanelas() }
    function botao(texto) {
        const a=achar(janela()?.contentItem || w.contentItem,i=>i.text===texto && typeof i.clicked==="function")
        verify(!!a, texto)
        return a
    }
    function tecla(texto) {
        botao(texto).forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        assentar(w.contentItem,60)
    }
    function test_so_teclado() {
        abrir()
        for (const texto of ["Últimos 12 meses","Mais vendidos e meios de pagamento"]) {
            const alvo=botao(texto)
            for (let i=0;i<80 && !alvo.activeFocus;++i)
                keyClick(Qt.Key_Tab)
            verify(alvo.activeFocus,"Tab não chegou a "+texto)
            keyClick(Qt.Key_Return)
            assentar(w.contentItem,80)
        }
        verify(!!achar(t,i=>i.titulo==="Mais vendidos no mês"))
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!!achar(t,i=>i.titulo==="Movimento por hora"))
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!!achar(t,i=>i.rotulo==="Hoje"))
    }
    function test_resumo() {
        abrir()
        const grafico=achar(t,i=>i.barras!==undefined && i.rotuloCada!==undefined)
        verify(!!grafico)
        verify(!achar(t,i=>i.titulo==="Movimento por hora"), "A evolução tem sua própria vista")
        verify(!!achar(t,i=>i.rotulo==="Vencido a receber"))
        const barra=findChild(grafico,"barra0")
        verify(!!barra)
        barra.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Right)
        const segunda=findChild(grafico,"barra1")
        verify(segunda.activeFocus && segunda.Accessible.name.includes("1970,00"))
        keyClick(Qt.Key_F12)
        verify(Tema.oculto)
        verify(!segunda.Accessible.name.includes("1970"))
        keyClick(Qt.Key_F12)
        verify(!Tema.oculto)
        verify(segunda.Accessible.name.includes("1970,00"),"T121_VALOR_ACESSIVEL_AO_REABRIR")
        const n=Api.chamados.filter(c=>c.cmd==="painel_resumo").length
        tecla("Últimos 12 meses")
        verify(!!achar(t,i=>i.titulo==="Movimento por hora"))
        tecla("Mais vendidos e meios de pagamento")
        verify(!!achar(t,i=>i.titulo==="Mais vendidos no mês"))
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!!achar(t,i=>i.titulo==="Movimento por hora"))
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!!achar(t,i=>i.rotulo==="Hoje"))
        compare(Api.chamados.filter(c=>c.cmd==="painel_resumo").length,n)
    }
    function test_financeiro_no_resumo_data() {
        return [{tag:"só financeiro", grupo:"financeiro"}, {tag:"só resultados", grupo:"resultados"}]
    }
    function test_financeiro_no_resumo(d) {
        Api.respostas.olho_privacidade = p => ok({
            protegidos:["financeiro","resultados"].filter(g => g !== d.grupo),
            liberados:(p.grupos || []).filter(g => g === d.grupo), autorizado:false})
        Tema.oculto = true
        abrir()
        Tema.trocarOlho()
        const pagar = achar(t,i=>i.rotulo==="A pagar em 7 dias")
        const receber = achar(t,i=>i.rotulo==="A receber no crediário")
        verify(!!pagar && !!receber)
        compare(pagar.mostrado.includes("1.910,00"), d.grupo === "financeiro", "T121_PAGAR_ORIGEM")
        compare(pagar.Accessible.name.includes("1.910,00"), d.grupo === "financeiro")
        compare(receber.mostrado.includes("5.000,00"), d.grupo === "resultados")
        Tema.trocarOlho()
        verify(!pagar.mostrado.includes("1.910,00"))
    }
    function test_falta_custo_coberta() {
        Api.respostas.painel_resumo.dados.semCusto = 1
        Tema.oculto = true
        abrir()
        const lucro = achar(t, i => i.rotulo === "Lucro bruto do mês")
        verify(!!lucro)
        verify(!lucro.nota.includes("falta custo"), "T121_AVISO_FECHADO")
        compare(lucro.corNota, Tema.apagado)
        Tema.trocarOlho()
        verify(lucro.nota.includes("falta custo"))
        compare(lucro.corNota, Tema.erro)
        Tema.gruposProtegidos = ["resultados"]
        Tema.cobrirProtegidos()
        verify(!lucro.nota.includes("falta custo"))
        compare(lucro.corNota, Tema.apagado)
    }
    function test_financeiro_com_falha_na_dre() {
        Api.respostas.dre_resumo = {ok:false, erro:"Leitura interrompida"}
        abrir()
        const pagar = achar(t,i=>i.rotulo==="A pagar em 7 dias")
        verify(!!pagar)
        verify(pagar.mostrado.includes("1.910,00"), "T121_PAGAR_COM_DRE_INDISPONIVEL")
        Tema.oculto = true
        verify(!pagar.mostrado.includes("1.910,00"))
    }
    function test_sem_permissao() {
        memoria.TelaPainel={secao:"dre",vista:"calculo"}
        Api.respostas.permissao=ok({pode:false})
        Api.respostas.painel_resumo.dados.resultados=false
        Api.respostas.painel_resumo.dados.financeiro=false
        abrir()
        compare(t.secao,"resumo")
        verify(!!achar(t,i=>i.rotulo==="Média por venda no mês" && i.valor==="200,00"))
        verify(!achar(t,i=>i.rotulo==="A pagar em 7 dias"))
        verify(!Api.chamados.some(c=>["dre_resumo","dre_apurar"].includes(c.cmd)))
    }
    function test_vendidos() {
        abrir()
        tecla("Mais vendidos")
        const lista=findChild(t,"maisVendidosDoMes")
        verify(!!lista)
        lista.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(lista,"currentIndex",0)
        keyClick(Qt.Key_Down)
        compare(lista.currentItem.item.produtoId,"p1")
        keyClick(Qt.Key_Return)
        tryVerify(()=>Api.chamados.some(c=>c.cmd==="produto_abrir" && c.dados.id==="p1"),3000,"ficha da segunda peça")
        tryVerify(()=>t.produtoId==="p1")
    }
    function test_receber() {
        Api.respostas.receber_painel=ok({clientes:[],total:"0,00",vencido:"0,00",venceHoje:"0,00",vence7Dias:"0,00"})
        abrir()
        const lista=findChild(t,"contasDoResumo")
        verify(!!lista)
        lista.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(lista,"currentIndex",0)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        tryVerify(()=>String(t).startsWith("TelaReceber"))
    }
    function test_leitura() {
        Api.respostas.dre_resumo={ok:false,erro:"Leitura interrompida"}
        abrir()
        verify(!!botao("Tentar de novo"))
        Api.respostas=dados()
        tecla("Tentar de novo")
        tecla("Movimento por hora")
        verify(!!achar(t,i=>i.rotulo==="Resultado gerencial estimado" && i.valor==="4.100,00"))
    }
    function conferir(o) {
        if (!o.visible || o.opacity===0) return
        if (o.text && o.paintedWidth!==undefined && o.width>0) {
            const p=o.mapToItem(null,0,0)
            verify(p.x>=-1 && p.x+o.width<=w.width+1, o.text+" fora da largura "+p.x+" "+o.width)
            verify(!o.truncated && o.paintedWidth<=o.width+2 && o.paintedHeight<=o.height+2,
                   o.text+" cortado "+o.width+"x"+o.height+" / "+o.paintedWidth+"x"+o.paintedHeight)
        }
        for (const filho of o.children) conferir(filho)
    }
    function fotos(nome, secao, caminho) {
        const pasta=@PASTA@
        for (const z of [["dely",1366,768],["dely_noite",1366,768],["cerejeira",1366,768],["cerejeira_noite",1366,768],
                         ["dely",1920,1080],["dely",1024,600],["dely",400,800]]) {
            fecharJanelas()
            w.trocarPara("TelaInicio")
            memoria=({})
            Tema.tema=z[0]; w.width=z[1]; w.height=z[2]
            abrir(secao)
            if (caminho) caminho()
            if (!janela()) w.contentItem.forceActiveFocus()
            passar(650)
            assentar(w.contentItem,20)
            const foto=grabImage(w.contentItem)
            compare(foto.width,z[1]); compare(foto.height,z[2])
            if (pasta) foto.save(pasta+"/"+nome+"_"+z[0]+"_"+z[1]+"x"+z[2]+".png")
            conferir(t)
            if (["Classificar", "Lancamentos", "Metas"].includes(nome)) {
                const j=w.janelinhasAbertas[w.janelinhasAbertas.length-1]
                verify(!!j && j.opened,nome+" no abismo")
                conferir(j.contentItem)
                const p=j.background.mapToItem(null,0,0)
                verify(p.y>=-1 && p.y+j.height<=w.height+1, nome+" fora da janela")
            }
            if (["Clientes","Fornecedores"].includes(nome)) {
                const lista=findChild(t,"listaDe"+nome+"DoPainel")
                verify(lista.itemAtIndex(0).height <= Tema.medida.linhaDupla*2,"a linha cabe inteira")
            }
        }
    }
    function test_pessoas_data() { return [{tag:"clientes",nome:"Clientes",id:"cl1"},{tag:"fornecedores",nome:"Fornecedores",id:"fo1"}] }
    function test_pessoas(d) {
        abrir(d.tag)
        const lista=findChild(t,"listaDe"+d.nome+"DoPainel")
        verify(!!lista)
        lista.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Down)
        compare(lista.currentIndex,1)
        keyClick(Qt.Key_Return)
        tryVerify(()=>t.pessoaId===d.id)
    }
    function test_pagamentos() {
        abrir("pagamentos")
        verify(!!achar(t,i=>i.text==="Cartão de crédito"))
        Tema.oculto=true
        verify(!achar(t,i=>String(i.text).includes("8.200,00")))
        t.dias=90
        compare(Api.chamados.filter(c=>c.cmd==="painel_pagamentos").pop().dados.dias,90)
        Api.respostas.painel_pagamentos={ok:false,erro:"Sem leitura"}
        t.dias=365
        verify(!achar(t,i=>i.rotulo==="Vendido" && i.valor==="20.400,00"))
    }
    function datas() {
        const g=achar(t,i=>i.nome==="Período")
        g.escolhido("personalizado")
        const de=achar(t,i=>i.rotulo==="De"), ate=achar(t,i=>i.rotulo==="Até")
        verify(!!de && !!ate)
        de.texto="01/12/2026"
        ate.texto="11/12/2026"
    }
    function test_indicadores() {
        abrir("pecas")
        const n=Api.chamados.filter(c=>c.cmd==="dre_indicadores").length
        tecla("Lucro e margem por peça")
        compare(Api.chamados.filter(c=>c.cmd==="dre_indicadores").length,n)
        const lista=findChild(t,"porMargem")
        verify(!!lista)
        lista.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        tryVerify(()=>Api.chamados.some(c=>c.cmd==="produto_abrir" && c.dados.id==="p1"),3000,"ficha da segunda peça")
        tryVerify(()=>t.produtoId==="p1")
    }
    function test_vendedores() {
        abrir("pecas")
        tecla("Vendedores")
        const lista=findChild(t,"vendedoresDoPainel")
        verify(!!lista)
        lista.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        tryCompare(t.filtro,"vendedorId","u1")
        verify(!!achar(t,i=>i.titulo==="Maior receita líquida"))
    }
    function test_datas() {
        abrir("pecas")
        datas()
        const ate=achar(t,i=>i.rotulo==="Até")
        ate.texto="30/11/2026"
        tecla("Ver")
        compare(t.filtro.periodo,"mes")
        compare(ate.erro,"A data final vem antes da inicial.")
        ate.texto="11/12/2026"
        tecla("Ver")
        compare(t.filtro.periodo,"personalizado")
        tecla("Mudar")
        compare(ate.texto,"11/12/2026")
    }
    function lancamentos() {
        const lista=findChild(t,"linhasDaDre")
        verify(!!lista)
        lista.irParaLinha(1,false)
        lista.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Return)
        tryVerify(()=>!!achar(janela()?.contentItem,i=>i.objectName==="lancamentosDaDre"))
    }
    function test_dre() {
        Api.respostas.dre_serie.dados[0].estado="antes"
        abrir("dre")
        const n=Api.chamados.filter(c=>c.cmd==="dre_apurar").length
        tecla("Comparar períodos")
        const inicio=findChild(t,"barra1")
        verify(inicio.activeFocusOnTab)
        inicio.forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_End)
        verify(findChild(t,"barra11").activeFocus)
        keyClick(Qt.Key_Home)
        verify(inicio.activeFocus)
        tecla("Ver despesas e tributos")
        verify(!!achar(t,i=>i.titulo==="Despesas e tributos por categoria" || i.text==="Despesas e tributos por categoria"))
        compare(Api.chamados.filter(c=>c.cmd==="dre_apurar").length,n)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!!achar(t,i=>i.titulo==="Comparação"))
        keyClick(Qt.Key_Escape)
        tecla("Como foi calculado")
        verify(!!achar(t,i=>i.titulo==="Pendências"))
        Tema.oculto=true
        verify(!achar(t,i=>/20[.]400,00|35,29%|4[.]100,00/.test(i.text)))
    }
    function test_imprimir() {
        abrir("dre")
        Tema.oculto=true
        tecla("Imprimir")
        const i=Api.chamados.find(c=>c.cmd==="impressao_de_teste")
        verify(!!i)
        compare(i.dados.tipo,"dre")
        compare(JSON.parse(i.dados.filtro),t.filtro)
    }
    function test_voltar_ao_periodo() {
        abrir("pecas")
        datas()
        tecla("Ver")
        tecla("Lucro e margem por peça")
        verify(t.guardarRascunhoAgora())
        w.trocarPara("TelaInicio")
        abrir()
        compare(t.secao,"pecas")
        compare(t.filtro.de,"01/12/2026")
        compare(t.filtro.ate,"11/12/2026")
        verify(!!achar(t,i=>i.titulo==="Maior margem"))
    }
    // Com o olho fechado, nem a cor conta que o mês deu prejuízo.
    function test_prejuizo_com_o_olho_fechado() {
        const d=Api.respostas.dre_apurar({}).dados
        const mes=[...(d.curta||[]),...(d.linhas||[])].filter(x=>x.id==="resultado")
        verify(mes.length>0)
        mes.forEach(x=>x.valor="-4.100,00")
        Api.respostas.dre_apurar=ok(d)
        abrir("dre")
        const linha=()=>achar(t,i=>i.prejuizo!==undefined && i.modelData?.id==="resultado")
        tryVerify(()=>!!linha() && linha().prejuizo,3000,"com o olho aberto o prejuízo tem a cor dele")
        keyClick(Qt.Key_F12)
        verify(Tema.oculto)
        verify(!linha().prejuizo,"A_COR_CONTOU_O_PREJUIZO")
        keyClick(Qt.Key_F12)
        verify(!Tema.oculto)
        verify(Tema.gruposLiberados.includes("resultados"),"T121_REABRIR_RESULTADOS_LIVRES")
        verify(linha().prejuizo)
    }
    function test_aviso_do_resultado() {
        const d=Api.respostas.dre_apurar({}).dados
        d.estado="incompleto"
        d.pendencias=[{codigo:"sem_custo",texto:"Falta custo de uma peça."}]
        Api.respostas.dre_apurar=ok(d)
        abrir("dre")
        const timer=findChild(t,"lembreteDoResultado")
        const fila=w.avisosDoAbismo
        const aviso=()=>fila.vivas().find(c=>fila.dizer(c).texto==="O resultado do mês está incompleto.")
        tryVerify(()=>aviso()!==undefined)
        compare(timer.interval,45*60*1000)
        fila.sair(aviso(),"toque")
        verify(timer.running)
        verify(!!achar(t,i=>i.texto==="Falta informação"))
        verify(!!achar(t,i=>i.text==="Falta custo de uma peça."))
        passar(650)
        timer.stop()
        timer.triggered()
        tryVerify(()=>aviso()!==undefined)
    }
    function test_conferir_custo_data() {
        return [{tag:"uma",quantidade:1},{tag:"varias",quantidade:2}]
    }
    function test_conferir_custo(caso) {
        const d=Api.respostas.dre_apurar({}).dados
        d.pendencias=[{codigo:"sem_custo",texto:"Falta custo."}]
        Api.respostas.dre_apurar=ok(d)
        const detalhe=Api.respostas.dre_detalhe.dados
        detalhe.itens=detalhe.itens.slice(0,caso.quantidade)
        detalhe.quantidade=caso.quantidade
        detalhe.itens.forEach((m,i)=>m.produtoId="p"+i)
        abrir("dre")
        tecla("Conferir a peça")
        if (caso.quantidade>1) {
            tryVerify(()=>!!janela())
            const lista=findChild(janela(),"lancamentosDaDre")
            lista.forceActiveFocus(Qt.TabFocusReason)
            tryCompare(lista,"currentIndex",0)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
        }
        tryVerify(()=>t.produtoId===(caso.quantidade===1 ? "p0" : "p1"))
        verify(Api.chamados.some(c=>c.cmd==="dre_detalhe" && c.dados.linha==="sem_custo"))
    }
    function test_categoria() {
        abrir("dre")
        tecla("Comparar períodos")
        tecla("Ver despesas e tributos")
        const lista=findChild(t,"despesasDoPainel")
        lista.forceActiveFocus(Qt.TabFocusReason)
        tryCompare(lista,"currentIndex",0)
        keyClick(Qt.Key_Return)
        tryVerify(()=>!!achar(janela()?.contentItem,i=>i.objectName==="lancamentosDaDre"))
        const pedido=Api.chamados.filter(c=>c.cmd==="dre_despesas").pop().dados
        compare(pedido.categoria,"Ocupação")
        compare(pedido.grupo,"Despesas fixas")
        verify(!!achar(janela()?.contentItem,i=>String(i.text).endsWith("total R$ 1.500,00")))
    }
    function test_tirar_meta() {
        abrir("dre")
        tecla("Metas")
        passar(600)
        verify(!!botao("Trocar a meta"))
        tecla("Trocar a meta")
        verify(!Api.chamados.some(c=>c.cmd==="dre_meta_salvar"))
        tecla("Tirar")
        passar(550)
        verify(!Api.chamados.some(c=>c.cmd==="dre_meta_salvar"))
        keyClick(Qt.Key_Escape)
        passar(450)
        verify(!!botao("Tirar"))
        verify(!Api.chamados.some(c=>c.cmd==="dre_meta_salvar"))
    }
    function test_anotar_classificacao() {
        abrir("dre")
        tecla("Classificar categorias")
        passar(550)
        const grupo=()=>achar(janela()?.contentItem,i=>i.tituloDaEscolha==="Grupo de Ocupação")
        tryVerify(()=>!!grupo(),3000,"categoria na janela de classificação")
        grupo().indice=2
        grupo().escolhido()
        keyClick(Qt.Key_Escape)
        passar(600)
        tecla("Anotar")
        passar(700)
        verify(!Api.chamados.some(c=>c.cmd==="dre_classificacao_salvar"))
        tecla("Classificar categorias")
        passar(500)
        compare(grupo().indice,2)
        keyClick(Qt.Key_Escape)
        passar(450)
        tecla("Descartar")
        passar(700)
        verify(!memoria.ClassificarCategorias)
    }
    function test_foto152() { fotos("Dre","dre") }
    function test_foto153() { fotos("Lancamentos","dre",lancamentos) }
    function test_foto154() { fotos("Classificar","dre",()=>tecla("Classificar categorias")) }
    function test_foto155() { fotos("Metas","dre",()=>tecla("Metas")) }
    function test_foto156() { fotos("Comparacao","dre",()=>tecla("Comparar períodos")) }
    function test_foto157() { fotos("Despesas","dre",()=>{tecla("Comparar períodos");tecla("Ver despesas e tributos")}) }
    function test_foto158() {
        const d = Api.respostas.dre_apurar({}).dados
        d.pendencias=[{codigo:"sem_custo",texto:"1 peça vendida está sem custo no cadastro."},
                      {codigo:"sem_classificacao",texto:"Há uma conta sem classificação."}]
        d.linhas = [["receita_bruta","Receita bruta","20.600,00"],["descontos","(−) Descontos","120,00"],
            ["devolucoes","(−) Devoluções","80,00"],["cancelamentos","(−) Cancelamentos","0,00"],
            ["tributos","(−) Tributos sobre as vendas","0,00"],["receita_liquida","Receita líquida","20.400,00"],
            ["cmv","(−) Custo das mercadorias vendidas","13.200,00"],["lucro_bruto","Lucro bruto","7.200,00"],
            ["variaveis","(−) Despesas variáveis","1.080,00"],["margem_contribuicao","Margem de contribuição","6.120,00"],
            ["fixas","(−) Despesas fixas","2.000,00"],["outras_receitas","(+) Outras receitas operacionais","0,00"],
            ["outras_despesas","(−) Outras despesas","0,00"],["sem_classificacao","Sem classificação","20,00"],
            ["resultado_operacional","Resultado operacional","4.100,00"],["receitas_financeiras","Receitas financeiras","0,00"],
            ["despesas_financeiras","Despesas financeiras","0,00"],["resultado_financeiro","Resultado financeiro","0,00"],
            ["receitas_nao_operacionais","Receitas não operacionais","0,00"],["despesas_nao_operacionais","Despesas não operacionais","0,00"],
            ["resultado","Resultado gerencial estimado","4.100,00"]].map(([id,nome,valor])=>{
                const l=d.curta.find(l=>l.id===id)
                const subtotal = id.startsWith("resultado") || ["margem_contribuicao","receita_liquida","lucro_bruto"].includes(id)
                return {id,nome,valor,subtotal,detalhavel:!subtotal,percentual:l?.percentual||""}
            })
        Api.respostas.dre_apurar=ok(d)
        fotos("Calculo","dre",()=>tecla("Como foi calculado"))
    }
    function test_foto159() { fotos("Datas","pecas",datas) }
    function test_foto160() { fotos("Indicadores","pecas") }
    function test_foto161() { fotos("Lucro","pecas",()=>tecla("Lucro e margem por peça")) }
    function test_foto162() { fotos("Vendedores","pecas",()=>tecla("Vendedores")) }
    function test_foto163() { fotos("Clientes","clientes") }
    function test_foto164() { fotos("Fornecedores","fornecedores") }
    function test_foto165() { fotos("Pagamentos","pagamentos") }
    function test_foto149() { fotos("Resumo","resumo") }
    function test_foto150() { fotos("Evolucao","resumo",()=>tecla("Últimos 12 meses")) }
    function test_foto151() { fotos("VendasMes","resumo",()=>tecla("Mais vendidos")) }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).resolve().parents[2]
    sistema = bancada.SISTEMA.replace("signal aberto", "function ocupado() { return false }\n    function excluir_da_captura(sim) { return true }\n    signal salvou(int pedido, string resposta)\n    signal aberto")
    fonte = Path(__file__).with_name("qml_precos_telas.py").read_text(encoding="utf-8")
    vazia = fonte[fonte.index("    function vazia()"):fonte.index("    function estado(p)")]
    cena = CENA.replace("    function dados()", vazia+"    function dados()").replace("@PASTA@", json.dumps(os.environ.get("RUSTINHO_CAPTURAS", "")))
    api = bancada.API.replace("    function esquecer(canal) {}", """
    function esquecer(canal) {}
    function comResumo(cmd, dados) { return dados }
    property bool consultasSuspensas: false
    function semChave(objeto,chave) { const novo=Object.assign({},objeto);delete novo[chave];return novo }
    function imprimir(tipo, filtro, depois) { responder("impressao_de_teste",{tipo,filtro}); depois({ok:true,dados:{impresso:true}}) }""")
    raise SystemExit(bancada.rodar(raiz, cena, api=api, extras={"Sistema": sistema}, casos=["PainelOrg::"+x for x in sys.argv[2:]]))
