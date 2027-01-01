"""Oficina e Usuários. Rodar com a raiz da cópia e, opcionalmente, casos Organizacao::test_...
RUSTINHO_FOTOS aponta para a pasta das capturas com dados fictícios.
"""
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
    name: "Organizacao"
    when: windowShown
    property var w
    property var pilha
    property var loja: ({usuario:{id:"ana", nome:"Ana", gerente:true}, loja:"Teste", caixa:"Nosso Caixa"})
    property var ordens: []
    function ok(dados) { return {ok:true, dados:dados} }
    function ordem(i, situacao, nome, carro, placa, cliente, problema, total) {
        return {id:"os"+i, numero:i, caixa:"Nosso Caixa", situacao:situacao, nomeSituacao:nome,
                cliente:cliente, veiculo:carro, placa:placa, defeito:problema, mecanico:"Carlos",
                quando:"10/12/2026", previsao:"12/12/2026", atrasada:false, total:total}
    }
    function initTestCase() {
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        w.abismoLigado = false
        Api.esperaTerminou()
        pilha = achar(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)
        verify(pilha)
    }
    function cleanupTestCase() { w.visible = false; w.destroy() }
    function init() {
        w.estado = loja
        w.width = 1366
        w.height = 768
        Tema.tema = "dely"
        Tema.oculto = false
        Tema.modoMovimento = "reduzido"
        ordens = [ordem(154,"aprovada","Em serviço","Gol 1.6","ABC1D23","Marina Costa","Troca de óleo e filtro","272,00"),
                  ordem(153,"orcamento","Orçamento","Onix 1.0","DEF4G56","Marina Costa","Freio traseiro","590,00"),
                  ordem(0,"rascunho","Rascunho","Polo 1.6","GHI7J89","Clara Rocha","Pneu dianteiro","0,00")]
        Api.respostas = {
            lembranca_ler:ok({de:"ana", estado:null}), lembranca_guardar:ok({guardado:true,apagado:true}),
            estado:ok(loja), menu:ok({todos:[]}), avisos_do_dia:ok([]), permissao:ok({pode:true}),
            mecanicos:ok([]), pessoas_buscar:ok({itens:[],total:0}),
            os_rascunho_pode:ok({pode:true,caixas:[]}),
            os_listar:d => ok({itens:d.texto ? ordens.filter(o => o.placa.includes(d.texto)) : ordens,
                               contagem:{abertas:3,prontas:2,atrasadas:0}})
        }
        const aviso=findChild(w,"cartaoDoAviso")
        if (aviso && aviso.ativo) {
            aviso.fila=[]
            aviso.sair("toque")
        }
        verify(w.trocarPara("TelaInicio"))
        tryVerify(()=>!w.descartandoClique && !w.conferindoLinhaDoToque)
        Api.chamados = []
    }
    function achar(item, serve) {
        if (!item || !item.visible) return null
        if (serve(item)) return item
        for (let i of item.children) {
            const f = achar(i, serve)
            if (f) return f
        }
        return null
    }
    function abrir(t, dados) {
        w.abrir(t, dados || {})
        tryVerify(() => !pilha.busy && String(pilha.currentItem).split("(")[0].split("_")[0] === t, 3000, t)
        assentar(pilha.currentItem, 100)
        tryVerify(()=>!w.descartandoClique && !w.conferindoLinhaDoToque)
        return pilha.currentItem
    }
    function botao(t) { return achar(pilha.currentItem, i => i.text === t && typeof i.clicked === "function") }
    function nome(n) { return achar(pilha.currentItem, i => i.objectName === n) }
    function visuais() {
        const dados = ["dely","dely_noite","cerejeira","cerejeira_noite"].map(t => [t,1366,768])
        for (let [x,y] of [[1920,1080],[1024,600],[400,800]]) dados.push(["dely",x,y])
        return dados.map(([t,x,y]) => ({tag:t+"_"+x+"x"+y, tema:t, x:x, y:y}))
    }
    function ajustar(d) {
        w.width = d.x; w.height = d.y
        Tema.tema = d.tema
        assentar(w.contentItem,100)
    }
    function foto(t, d) {
        assentar(w.contentItem,100)
        if ("@FOTOS@") grabImage(w.contentItem).save("@FOTOS@/"+t+"_"+d.tag+".png")
    }
    function cabe(i) {
        verify(!!i)
        const p = i.mapToItem(w.contentItem,0,0)
        verify(p.x>=-1 && p.y>=-1 && p.x+i.width<=w.width+1 && p.y+i.height<=w.height+1,
               String(i)+" "+[p.x,p.y,i.width,i.height])
    }
    function test_ordens_data() { return visuais() }
    function test_ordens(d) {
        ajustar(d)
        const t = abrir("TelaOrdens")
        const l = nome("listaDeOrdens")
        foto("TelaOrdens",d)
        compare(l.count,3)
        cabe(l)
        cabe(botao("Nova OS"))
        verify(l.itemAtIndex(0).duasLinhas === true)
        const numero = achar(l, i => i.text === "154")
        cabe(numero)
        verify(numero.mapToItem(l,0,0).x <= Tema.medida.folgaLinha)
        if (!Tema.estreito) cabe(nome("colunasDasOrdens"))
        verify(achar(l, i => i.text === "R$ 272,00"))
        keyClick(Qt.Key_F12)
        tryVerify(() => Tema.oculto)
        verify(!l.itemAtIndex(0).nomeDaLinha.includes("272"))
        verify(!achar(l, i => i.text === "R$ 272,00"))
        verify(achar(l, i => i.text === "154"))
    }
    function test_caixas_e_retorno() {
        Api.respostas.os_rascunho_pode = ok({pode:false, caixas:[{nome:"Caixa 2"},{nome:"Caixa 3"}]})
        const t = abrir("TelaOrdens"), l = nome("listaDeOrdens")
        for (let n of ["Caixa 2", "Caixa 3"])
            verify(!!achar(t, i => String(i.text).startsWith(n+" está desatualizado")))
        l.irParaLinha(1)
        ordens = [ordens[1],ordens[0]]
        t.carregar()
        compare(l.currentIndex,0)
        compare(l.currentItem.modelData.id,"os153")
    }
    function test_teclado_lista() {
        const t = abrir("TelaOrdens"), l = nome("listaDeOrdens")
        keyClick(Qt.Key_Down)
        tryCompare(l,"currentIndex",0)
        keyClick(Qt.Key_End)
        compare(l.currentIndex,2)
        keyClick(Qt.Key_Home)
        keyClick(Qt.Key_Down)
        compare(l.currentIndex,1)
        keyClick(Qt.Key_Return)
        tryVerify(() => Api.chamados.some(p => p.cmd === "os_abrir" && p.dados.id === "os153"))
    }
    function test_buscar_em_todas() {
        const t = abrir("TelaOrdens")
        keyClick(Qt.Key_X)
        tryVerify(() => !!botao("Procurar em Todas"))
        mouseClick(botao("Procurar em Todas"))
        compare(t.quais,"todas")
        compare(Api.chamados.filter(c => c.cmd==="os_listar").pop().dados.texto,"x")
        mouseClick(botao("Limpar busca"))
        compare(nome("listaDeOrdens").count,3)
    }
    function ficha(s) {
        const pecas = [{tipo:"peca",produtoId:"p1",codigo:"0142",descricao:"Óleo sintético 5W30",unidade:"UN",estoque:"8",quantidade:"4",preco:"46,00",desconto:"",total:"184,00"},
                       {tipo:"peca",produtoId:"p2",codigo:"0180",descricao:"Filtro de óleo",unidade:"UN",estoque:"5",quantidade:"1",preco:"28,00",desconto:"",total:"28,00"},
                       {tipo:"servico",produtoId:"",descricao:"Troca de óleo e filtro",quantidade:"1",preco:"60,00",desconto:"",total:"60,00"}]
        const f = Object.assign({},ordens[0],{situacao:s,clienteId:"c",telefone:"(15) 90000-0000",km:"84200",
            defeito:"Quero trocar o óleo e o filtro antes de viajar.",diagnostico:"Revisão de óleo e filtro.",observacoes:"Usar óleo 5W30.",
            descontoTexto:"",mecanicoId:"m",criadoEm:"10/12/2026",criadoPor:"Ana",atualizadoEm:"v1",historico:[],
            aprovadaEm:"10/12/2026 12:34",prontaEm:"11/12/2026 10:00",entregueEm:"12/12/2026 08:55",
            vendaId:"v",vendaNumero:1841,motivoCancelamento:"Cliente desistiu.",
            calculo:{itens:pecas,total:"272,00",servicos:"60,00",pecas:"212,00",desconto:"0,00",numeroWhatsapp:"5515900000000"}})
        Api.respostas.os_abrir=ok(f)
        Api.respostas.mecanicos=ok([{id:"m",nome:"Carlos"}])
        Api.respostas.os_calcular=e => ok(e.itens.length
            ? Object.assign({}, f.calculo, {itens:e.itens.map(i => Object.assign({total:i.preco},i))})
            : {itens:[],pecas:"0,00",servicos:"0,00",total:"0,00"})
        Api.respostas.trabalho_guardar=ok({id:"tr",guardadoHora:"12:00"})
        Api.respostas.trabalho_concluir=ok({})
        Api.respostas.os_placa=ok(null)
        return f
    }
    function test_ficha_data() {return visuais()}
    function test_ficha(d) {
        ajustar(d)
        const f = ficha("aprovada")
        const t = abrir("TelaOrdem",{osId:f.id})
        foto("TelaOrdem", d)
        cabe(botao("Salvar"))
        cabe(nome("abasDaOrdem"))
        verify(!nome("listaDeItensDaOs"))
        compare(t.entrada().placa, f.placa)
        t.parte = "pecas"
        foto("Itens", d)
        cabe(nome("listaDeItensDaOs"))
        cabe(nome("totalDaOrdem"))
        compare(t.entrada().itens.length,3)
        compare(t.entrada().defeito, f.defeito)
        compare(nome("totalDaOrdem").text,"R$ 272,00")
        const l = nome("listaDeItensDaOs")
        l.forceActiveFocus()
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_Return)
        tryVerify(() => !!nome("editorDaOs"))
        foto("Item",d)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !!nome("listaDeItensDaOs"))
        compare(l.currentIndex,2)
    }
    function test_trocar_a_peca_data() {
        return [{tag:"inteira", qtd:"4"}, {tag:"quebrada", qtd:"1,5"}]
    }
    function test_trocar_a_peca(d) {
        const f = ficha("aprovada")
        Object.assign(f.calculo.itens[0], {quantidade:d.qtd, unidade:"L", desconto:"8,00"})
        const nova = {id:"p3", nome:"Óleo diesel 15W40 · 1 litro", codigo:"0340", unidade:"UN", estoque:"16", preco:"50,00"}
        Api.respostas.produtos_buscar = ok({itens:[nova]})
        const calcular = Api.respostas.os_calcular, aviso = "UN é vendido inteiro (sem vírgula)."
        Api.respostas.os_salvar = e => ok(Object.assign({}, f, {calculo:Api.respostas.os_calcular(e).dados}))
        Api.respostas.os_calcular = e => {
            const r = calcular(e)
            for (const i of r.dados.itens)
                if (i.produtoId === nova.id)
                    Object.assign(i, nova, {descricao:nova.nome, total:"192,00", erro:i.quantidade.includes(",") ? aviso : ""})
            return r
        }
        const t = abrir("TelaOrdem",{osId:f.id,parte:"pecas"})
        t.abrirItem(0)
        const antes = JSON.stringify(t.edicaoItem)
        for (const tecla of [Qt.Key_Escape, Qt.Key_Return]) {
            assentar(t,100)
            mouseClick(botao("Trocar a peça"))
            tryVerify(()=>ServicosDaTela.janelinhasAbertas.some(j=>j.opened && j.paraOrdem))
            keyClick(tecla)
            tryVerify(()=>!ServicosDaTela.janelinhasAbertas.some(j=>j.visible && j.paraOrdem))
            if (tecla === Qt.Key_Escape) compare(JSON.stringify(t.edicaoItem),antes)
        }
        const i = t.edicaoItem.dados
        compare([i.produtoId,i.descricao,i.preco], [nova.id,nova.nome,nova.preco])
        compare([i.quantidade,i.desconto], [d.qtd,"8,00"])
        if (d.tag === "inteira") foto("TrocarPeca",{tag:"1366x768"})
        else verify(!!achar(t, x=>x.text === aviso))
        t.concluirItem()
        compare(t.itemAberto, d.tag === "quebrada")
        compare(t.itens[0].produtoId, t.itemAberto ? "p1" : nova.id)
    }
    function test_resumo_data() {
        return ["orcamento","pronta","entregue","cancelada"].map(s=>({tag:s}))
    }
    function test_resumo(d) {
        const f = ficha(d.tag)
        const t = abrir("TelaOrdem",{osId:f.id})
        foto("Resumo", {tag:d.tag+"_1366x768"})
        verify(!!nome("resumoDaOs"))
        const leitura = ["entregue","cancelada"].includes(d.tag)
        compare(!!botao("Alterar"),!leitura)
        verify(!!botao("Imprimir"))
        keyClick(Qt.Key_F2)
        verify(!Api.chamados.some(c=>c.cmd==="os_salvar"))
        if (d.tag==="entregue") verify(!!botao("Ver a venda 1841"))
        if (d.tag==="pronta") verify(!!botao("Entregar e receber") && !!botao("Avisar no WhatsApp"))
        if (d.tag==="orcamento") verify(!!botao("Cliente aprovou") && !!botao("Apagar orçamento"))
        if (!leitura) {
            mouseClick(botao("Alterar"))
            tryVerify(()=>!!botao("Salvar"))
        }
    }
    function test_item_incompleto() {
        ficha("aprovada")
        const t = abrir("TelaOrdem",{parte:"pecas"})
        foto("Vazia", {tag:"dely_1366x768"})
        const comum = botao("+ Revisão")
        verify(!!comum)
        cabe(comum)
        mouseClick(comum)
        tryVerify(()=>!!nome("editorDaOs"))
        tryVerify(()=>!!achar(t,i=>i.prefixo==="R$" && i.entrada?.activeFocus))
        // A volta é só pela seta e pelo Esc (dono, 07/11): nenhum botão faz o mesmo.
        verify(!botao("Voltar aos itens"), "VOLTA_REPETIDA")
        keyClick(Qt.Key_5)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!!nome("listaDeItensDaOs"))
        compare(t.entrada().itens.length,0)
        t.guardarRascunhoAgora()
        const rec = Api.chamados.filter(c=>c.cmd==="trabalho_guardar").pop().dados
        compare(rec.estado.edicaoItem.dados.preco,"5")
        const outra = abrir("TelaOrdem",{rascunhoRecuperado:{estado:rec.estado,resumo:{id:"tr"}}})
        compare(outra.itens.length,0)
        mouseClick(botao("Continuar item"))
        tryVerify(()=>!!nome("editorDaOs"))
        assentar(outra,100)
        mouseClick(botao("Adicionar"))
        tryVerify(()=>outra.itens.length===1)
        compare(outra.itens[0].preco,"5")
    }
    // Com mais itens do que cabem, o pé encosta no fim da janela; com poucos, ele vem logo depois da lista.
    function test_o_pe_e_os_itens_data() { return [{tag: "3 itens", n: 3}, {tag: "40 itens", n: 40}] }
    function test_o_pe_e_os_itens(d) {
        const f = ficha("aprovada"), um = f.calculo.itens[2]
        f.calculo.itens = Array.from({length: d.n}, (_, i) => Object.assign({}, um, {descricao: "Serviço " + i}))
        abrir("TelaOrdem", {osId: f.id, parte: "pecas"})
        const l = nome("listaDeItensDaOs"), pe = nome("peDaOs")
        tryCompare(l, "count", d.n)
        tryVerify(() => l.contentHeight > 0)
        wait(100)
        const pai = pe.parent
        compare(Math.round(pe.y - l.y - l.height) <= 24, true, "a lista e o pé ficaram longe")
        if (d.n > 10)
            verify(Math.abs(pai.height - pe.y - pe.height) <= 1, "SOBRA: " + (pai.height - pe.y - pe.height))
        else
            verify(Math.abs(l.height - l.contentHeight) <= 1, "ESTICOU: " + l.height + " de " + l.contentHeight)
    }
    function test_itens_teclado() {
        const f = ficha("aprovada")
        const t = abrir("TelaOrdem",{osId:f.id,parte:"pecas"})
        const l = nome("listaDeItensDaOs")
        l.forceActiveFocus()
        keyClick(Qt.Key_End)
        compare(l.currentIndex,2)
        keyClick(Qt.Key_Delete)
        tryCompare(l,"count",2)
        mouseClick(botao("Desfazer"))
        tryCompare(l,"count",3)
        compare(t.itens[2].descricao,"Troca de óleo e filtro")
        compare(t.alterado,false)
        l.forceActiveFocus()
        if (l.currentIndex!==0) keyClick(Qt.Key_Home)
        tryCompare(l,"currentIndex",0)
        // A lista recusa o segundo toque por 0,4 s quando as linhas se refazem.
        tryVerify(()=>l.currentIndex===0 && l.currentItem && !l.linhaTrocouSozinha())
        keyClick(Qt.Key_Return)
        tryVerify(()=>!!nome("editorDaOs"))
        compare(t.edicaoItem.indice,0)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!t.itemAberto)
        compare(t.edicaoItem,null)
    }
    function test_aviso_de_preco_da_ordem() {
        const f = ficha("aprovada")
        const t = abrir("TelaOrdem",{osId:f.id,parte:"pecas"})
        const calcular = Api.respostas.os_calcular
        Api.respostas.os_calcular = e => {
            const r = calcular(e)
            r.dados.exigeGerente = e.id !== f.id || e.itens[0].preco !== f.calculo.itens[0].preco
            return r
        }
        t.recalcular()
        verify(!nome("gerenteNoDesconto"))
        t.mudarItem(0,"preco","30")
        verify(!!nome("gerenteNoDesconto"))
        t.mudarItem(0,"preco",f.calculo.itens[0].preco)
        verify(!nome("gerenteNoDesconto"))
    }
    function test_encerrar_parcial_data() {
        const dados = [{tag:"dely_800x600",tema:"dely",x:800,y:600},
                       {tag:"dely_1920x1080",tema:"dely",x:1920,y:1080}]
        for (const tema of ["dely","dely_noite","cerejeira","cerejeira_noite"])
            for (const x of [1366,1024])
                dados.push({tag:tema+"_"+x+"x768", tema:tema, x:x, y:768})
        return dados
    }
    function test_encerrar_parcial(d) {
        ajustar(d)
        const f = ficha("pronta")
        f.veiculo = "Caminhão 24.280"
        f.podeEncerrar = true
        f.calculo = {itens:[],total:"0,00",pecas:"0,00",servicos:"0,00",desconto:"0,00"}
        Api.respostas.os_situacao = e => ok(Object.assign({},f,{situacao:"entregue"}))
        const t = abrir("TelaOrdem",{osId:f.id,parte:"pecas"})
        const encerrar = botao("Conferir e encerrar")
        cabe(encerrar)
        foto("Encerrar",d)
        mouseClick(encerrar)
        const confirmar = () => achar(t.Overlay.overlay,i=>i.text==="Encerrar" && i.clicked)
        tryVerify(()=>!!confirmar())
        confirmar().clicked()
        tryCompare(t,"situacao","entregue")
        const chamadas = Api.chamados.filter(c=>c.cmd==="os_situacao")
        compare(chamadas.length,1)
        compare(chamadas[0].dados.situacao,"encerrar")
        verify(!Api.chamados.some(c=>c.cmd==="os_para_venda" || c.cmd==="venda_concluir"))
    }
    function test_apagar_orcamento() {
        const f = ficha("orcamento")
        const t = abrir("TelaOrdem",{osId:f.id})
        Api.respostas.os_cancelar = e => {
            if (!e.motivo) return {ok:false,erro:"Informe o motivo."}
            Api.respostas.os_abrir=ok(Object.assign({},f,{situacao:"cancelada",motivoCancelamento:e.motivo}))
            return ok({})
        }
        mouseClick(botao("Apagar orçamento"))
        const motivo = () => achar(t.Overlay.overlay,i=>i.rotulo==="Motivo" && i.entrada)
        tryVerify(()=>!!motivo())
        motivo().texto="Cliente desistiu."
        const apagar=achar(t.Overlay.overlay,i=>i.text==="Apagar orçamento" && i.clicked)
        verify(!!apagar)
        apagar.clicked()
        tryCompare(t,"situacao","cancelada")
        compare(t.ficha.motivoCancelamento,"Cliente desistiu.")
        verify(!botao("Alterar"))
        verify(!Api.chamados.some(c=>c.cmd==="os_rascunho_excluir"))
    }
    function test_previsao_e_placa() {
        ficha("aprovada")
        const t = abrir("TelaOrdem")
        const dia = botao("Amanhã")
        verify(!!dia)
        dia.clicked()
        const d = new Date()
        d.setDate(d.getDate()+1)
        compare(t.entrada().previsao,Qt.formatDate(d,"dd/MM/yyyy"))
        const placa = achar(t,i=>i.rotulo==="Placa" && !!i.entrada)
        placa.texto = "ABC1D23"
        placa.confirmado()
        compare(t.historico.length,1)
        verify(!!botao("OS 154 (Nosso Caixa, 10/12/2026)"))
        t.parte="pecas"
        compare(t.entrada().placa,"ABC1D23")
    }

    function equipe() {
        const lista = [
            {id:"ana",nome:"Ana Souza",ativo:true,gerente:true,voce:true,contasDeGerente:1,ultimoAcesso:"2026-12-30T08:00:00"},
            {id:"bruno",nome:"Bruno Lima",ativo:true,gerente:false,contasDeGerente:0,ultimoAcesso:"2026-12-29T12:20:00"},
            {id:"carla",nome:"Carla Dias",ativo:true,gerente:false,contasDeGerente:0,senhaFraca:true},
            {id:"diego",nome:"Diego Alves",ativo:false,gerente:false,contasDeGerente:0}]
        Api.respostas.usuarios_listar=ok(lista)
        Api.respostas.gerentes_que_posso_criar=ok({quantos:2})
        Api.respostas.p4_mudancas_restantes=ok({restantes:3})
        return lista
    }
    function test_usuarios_data() {return visuais()}
    function test_usuarios(d) {
        ajustar(d)
        equipe()
        const t = abrir("TelaUsuarios")
        foto("TelaUsuarios",d)
        const l=nome("listaDeUsuarios")
        cabe(l)
        cabe(botao("Novo usuário"))
        cabe(botao("Sair"))
        verify(!!botao("Permissões do gerente"))
        if (d.x>500) verify(!!botao("Trocar minha senha"))
        l.forceActiveFocus()
        compare(l.currentIndex,0)
        keyClick(Qt.Key_Down)
        compare(l.currentIndex,1)
        verify(t.editando?.id!=="bruno")
        keyClick(Qt.Key_Return)
        tryVerify(()=>t.editando?.id==="bruno")
        foto("EditarUsuario",d)
        const campo=achar(t,i=>i.rotulo==="Nome" && !!i.entrada)
        cabe(campo)
        cabe(botao("Salvar"))
        compare(campo.texto,"Bruno Lima")
        campo.focarSempre()
        keyClick(Qt.Key_Return)
        tryVerify(()=>!!achar(t,i=>i.senha && i.entrada?.activeFocus))
        keyClick(Qt.Key_Return)
        tryVerify(()=>nome("repitaASenha").entrada.activeFocus)
        if (d.x<=500) {
            keyClick(Qt.Key_Escape)
            tryVerify(()=>!!botao("Novo usuário"))
        }
        mouseClick(botao("Novo usuário"))
        tryVerify(()=>!t.editando)
        foto("NovoUsuario",d)
        cabe(botao("Salvar"))
    }
    function test_so_sair() {
        w.estado=Object.assign({},loja,{usuario:{id:"b",nome:"Bruno",gerente:false}})
        const t=abrir("TelaUsuarios",{soSair:true})
        foto("SoSair",{tag:"dely_1366x768"})
        verify(!nome("listaDeUsuarios") && !botao("Novo usuário"))
        verify(!Api.chamados.some(c=>c.cmd==="usuarios_listar"))
        cabe(nome("botaoUsuariosComGerente"))
        cabe(botao("Sair"))
        keyClick(Qt.Key_F2)
        verify(!Api.chamados.some(c=>c.cmd==="usuario_salvar"))
    }
    function test_retomar_usuario() {
        equipe()
        const t=abrir("TelaUsuarios",{comecarNovo:true})
        const campo=achar(t,i=>i.rotulo==="Nome" && !!i.entrada)
        campo.texto="Novo nome"
        campo.editado()
        nome("repitaASenha").texto="segredo-ficticio"
        t.guardarRascunhoAgora()
        const pedidos=Api.chamados.filter(c=>c.cmd==="lembranca_guardar" && c.dados.tela==="TelaUsuarios/novo")
        verify(pedidos.length>0)
        const rec=pedidos.pop().dados
        verify(!JSON.stringify(rec).includes("segredo-ficticio"))
        compare(rec.estado.nome,"Novo nome")
        verify(!Api.chamados.some(c=>c.cmd==="trabalho_guardar"))
        Api.respostas.lembranca_ler=p=>ok({estado:p.tela===rec.tela ? rec.estado : null,de:"ana"})
        const outra=abrir("TelaUsuarios",{comecarNovo:true})
        compare(achar(outra,i=>i.rotulo==="Nome" && !!i.entrada).texto,"Novo nome")
        compare(nome("repitaASenha").texto,"")
    }

    function test_mudar_de_usuario_data() {
        return ["Salvar","Anotar","Descartar"].map(tag=>({tag:tag}))
    }
    function test_mudar_de_usuario(d) {
        const pessoas = equipe()
        const t = abrir("TelaUsuarios",{pessoaParaAbrir:"bruno"})
        const campo = achar(t,i=>i.rotulo==="Nome" && !!i.entrada)
        campo.texto="Bruno Rocha"
        campo.editado()
        Api.respostas.usuario_salvar=p=>{
            pessoas[1].nome = p.nome
            return ok({id:p.id})
        }
        const escolher=texto=>achar(t.Overlay.overlay,i=>i.text===texto && typeof i.clicked==="function")
        mouseClick(botao("Novo usuário"))
        tryVerify(()=>!!escolher("Descartar"))
        keyClick(Qt.Key_F2)
        verify(!Api.chamados.some(c=>c.cmd==="usuario_salvar"))
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!escolher("Descartar"))
        compare(campo.texto,"Bruno Rocha")
        mouseClick(botao("Novo usuário"))
        tryVerify(()=>!!escolher("Descartar"))
        assentar(t,100)
        if (d.tag==="Anotar") {
            Api.respostas.lembranca_guardar={ok:false,erro:"Sem espaço"}
            mouseClick(escolher("Anotar"))
            tryVerify(()=>t.rascunhoFalhou)
            compare(campo.texto,"Bruno Rocha")
            Api.respostas.lembranca_guardar=ok({guardado:true})
        }
        tryVerify(()=>!w.descartandoClique && !w.conferindoLinhaDoToque)
        mouseClick(escolher(d.tag))
        tryVerify(()=>!t.editando)
        compare(campo.texto,"")
        const salvos=Api.chamados.filter(c=>c.cmd==="usuario_salvar")
        compare(salvos.length,d.tag==="Salvar" ? 1 : 0)
        if (salvos.length) {
            compare(w.erroGeral,"")
            compare(salvos[0].dados.id,"bruno")
            compare(salvos[0].dados.nome,"Bruno Rocha")
        }
        if (d.tag==="Anotar")
            verify(Api.chamados.some(c=>c.cmd==="lembranca_guardar" && c.dados.tela==="TelaUsuarios/bruno" && c.dados.estado?.nome==="Bruno Rocha"))
    }
    function test_tornar_gerente() {
        equipe()
        const t = abrir("TelaUsuarios",{pessoaParaAbrir:"diego"})
        const ativo=nome("usuarioAtivo")
        verify(!ativo.checked)
        mouseClick(nome("virarGerente"))
        tryVerify(()=>ativo.checked && !ativo.enabled)
        const confirma=nome("senhaDoGerenteQuePromove")
        foto("Promocao",{tag:"dely_1366x768"})
        cabe(confirma)
        confirma.texto="ficticia-do-gerente"
        nome("repitaASenha").texto="ficticia-do-caixa"
        t.guardarRascunhoAgora()
        verify(!JSON.stringify(Api.chamados).includes("ficticia-"))
        nome("virarGerente").checked=false
        compare(confirma.texto,"")
        verify(ativo.enabled)
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    cena = CENA.replace("@FOTOS@", os.environ.get("RUSTINHO_FOTOS", ""))
    sistema = bancada.SISTEMA.replace("signal aberto", "function movimento_reduzido_sistema() { return true }\n    signal salvou(int pedido, string resposta)\n    signal aberto")
    api = bancada.API.replace("function comChave", """function comResumo(cmd, dados) { return dados }
    function chamarDemorado(cmd, dados, texto, depois) { depois(responder(cmd, dados)) }
    function comChave""")
    raise SystemExit(bancada.rodar(raiz, cena, api=api, extras={"Sistema": sistema}, casos=sys.argv[2:]))
