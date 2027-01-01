#!/usr/bin/env python3
"""Organização de Pessoas e Compras. Qt 6.8, com a janela, a pilha e o abismo reais.
RUSTINHO_FOTOS aponta para a pasta das capturas. Aceita os nomes dos casos depois da raiz.
"""
import json
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada
import partida_real
import qml_023_guardado as base

CENA = base.CENA.split("    function test_nao_salvo_e_depois_guardado()")[0].replace('name: "Guardado023"', 'name: "Organizacao"') + r"""
    function visuais() {
        return ["dely", "cerejeira", "dely_noite", "cerejeira_noite"].map(m => [m,1366,768])
            .concat([["dely",1920,1080],["dely",1024,600],["dely",400,800]])
    }
    function ajustar(v) {
        Tema.tema = v[0]
        tamanho(v[1],v[2])
        assentar(w.contentItem, 80)
    }
    function dentro(i) {
        verify(!!i && i.visible && i.width > 0 && i.height > 0, "faltou " + i)
        const p = i.mapToItem(null,0,0)
        verify(p.x >= -1 && p.x + i.width <= w.width+1 && p.y >= -1 && p.y + i.height <= w.height+1,
               "fora da janela " + i + " " + p + " " + i.width + "x" + i.height)
    }
    function registrar(nome, v) {
        assentar(w.contentItem, 60)
        dentro(findChild(tela,"cabecalhoDaTela"))
        for (const i of todos(tela, f => f.visible && typeof f.clicked === "function" && f.tipo !== undefined && aVista(f))) {
            const p = i.mapToItem(null,0,0)
            verify(p.x >= -1 && p.x + i.width <= w.width+1, "botão cortado " + i.text)
        }
        foto(nome+"_"+v[0]+"_"+v[1]+"x"+v[2])
    }
    function pessoas(papel) {
        comecar()
        const fo = papel === "fornecedor"
        const nomes = fo ? ["Serra Distribuidora", "Auto Sul", "Oficina Central", "Norte Peças", "Vale Autopeças", "Via Norte"]
                         : ["Marina Costa", "Oficina Central", "Clara Rocha", "João Ribeiro", "Alves Transportes", "Ana Pereira", "José Lopes"]
        const itens = nomes.map((s,i) => ({id:"p"+i,nome:s,codigo:"0"+(128-i),ativo:true,cliente:!fo || i===2,fornecedor:fo,
            fantasia:i===1?"Central Diesel":"",veiculos:!fo && !i?"ABC-1D23 · DEF-4567":"",cidade:["Apiaí","Ribeira","Itapeva"][i%3]+" · SP",
            telefone:"(15) 90000-00"+(31+i),documento:fo?"00.000.000/0001-00":"000.000.000-00"}))
        Api.respostas.pessoas_buscar = d => ok({itens:d.texto ? [] : itens,total:itens.length})
        Api.respostas.pessoa_nova = d => ok(Object.assign({},nucleo.chamar("pessoa_abrir",{id:d.papel}).dados,
            {id:"",nome:"",tipo:d.papel==="fornecedor"?"J":"F",limiteCredito:"",uf:"",codigo:""}))
        ir("TelaPessoas",{papel:papel})
    }
    // O código automático de um computador só muda no fim: ele cabe inteiro na janela comum e, na menor, guarda o número.
    function test_codigo_automatico_a_vista() {
        const codigos = ["CWFXSMW2XQ7ZK-0001", "CWFXSMW2XQ7ZK-0002"]
        pessoas("fornecedor")
        const itens = codigos.map((c,i) => ({id:"p"+i,nome:"Serra Distribuidora "+i,codigo:c,ativo:true,fornecedor:true,telefone:"",cidade:"",documento:""}))
        Api.respostas.pessoas_buscar = () => ok({itens:itens,total:2})
        ir("TelaPessoas",{papel:"fornecedor"})
        for (const [l,a] of [[1366,768],[1920,1080],[1024,768]]) {
            tamanho(l,a)
            assentar(w.contentItem, 80)
            const textos = todos(tela,i => i.visible && codigos.includes(i.text))
            compare(textos.length, 2, "os códigos em " + l)
            for (const t of textos)
                verify(!t.truncated || (l < 1366 && t.elide === Text.ElideMiddle), "O_NUMERO_DO_CODIGO_SUMIU em " + l)
            foto("codigos_"+l)
        }
    }
    function test_pessoas() {
        for (const papel of ["cliente","fornecedor"]) {
            pessoas(papel)
            Tema.oculto = true
            for (const v of visuais()) {
                ajustar(v)
                const l=lista("listaDePessoas"), busca=todos(tela,i=>i.intervaloBusca!==undefined)[0]
                dentro(busca)
                dentro(l)
                verify(l.height >= l.currentItem.height)
                verify(!!findChild(l,"traveDaLista"), "lista sem trave")
                const inativos = botao("Mostrar inativos").mapToItem(busca,0,0)
                if (Tema.estreito) verify(inativos.y >= busca.height)
                else { verify(inativos.x >= busca.width); verify(inativos.y >= 0 && inativos.y < busca.height, "a pílula gastou uma linha") }
                const linha = l.currentItem
                const telefone = linha.item.telefone, documento = linha.item.documento
                verify(telefone.includes("(15)") && documento.includes("000.000"))
                function cobertos() {
                    verify(Tema.oculto)
                    verify(!linha.nomeDaLinha.includes("(15)"))
                    verify(!linha.nomeDaLinha.includes("000.000"))
                    compare(linha.telefone, telefone.replace(/[0-9]/g,"•"))
                    compare(linha.documento, documento.replace(/[0-9]/g,"•"))
                    verify(linha.nomeDaLinha.includes(linha.telefone))
                    verify(linha.nomeDaLinha.includes(linha.documento))
                }
                cobertos()
                keyClick(Qt.Key_F12)
                tryVerify(() => !Tema.oculto && linha.nomeDaLinha.includes(telefone)
                          && linha.nomeDaLinha.includes(documento))
                keyClick(Qt.Key_F12)
                cobertos()
                verify(todos(tela,i=>i.visible && i.text==="Cidade").length>0 || Tema.estreito)
                registrar(papel==="cliente"?"clientes":"fornecedores",v)
            }
            ajustar(visuais()[0])
            tela.focarBusca()
            keyClick(Qt.Key_Down)
            compare(lista("listaDePessoas").currentIndex,1)
            keyClick(Qt.Key_Return)
            tryVerify(abriu)
            compare(pilha().currentItem.pessoaId,"p1")
        }
    }
    function test_cadastrar_da_busca_data() { return [{tag:"Marina"}, {tag:"00000000000000"}] }
    function test_cadastrar_da_busca(d) {
        const texto=d.tag
        pessoas("cliente")
        digitar(texto)
        keyClick(Qt.Key_Return)
        compare(tela.itens.length,0)
        verify(!abriu())
        const b=botao("Cadastrar “"+texto+"”")
        verify(!!b, "faltou o cadastro pela busca")
        for (let i=0;i<10 && !b.activeFocus;i++) keyClick(Qt.Key_Tab)
        verify(b.activeFocus)
        keyClick(Qt.Key_Return)
        tryVerify(abriu)
        tela=pilha().currentItem
        compare(texto==="Marina"?tela.coletar().nome:tela.coletar().documento,texto)
        verify(tela.alterado)
    }
    function fichaDaLista(fo,nova) {
        pessoas(fo?"fornecedor":"cliente")
        Api.respostas.pessoa_abrir = d => ok(Object.assign({},nucleo.chamar("pessoa_abrir",{id:fo?"fornecedor":"cliente"}).dados, {
            id:d.id,codigo:"0128",nome:fo?"Serra Distribuidora":"Marina Costa",fantasia:fo?"Serra":"",tipo:fo?"J":"F",
            documento:fo?"00.000.000/0001-00":"000.000.000-00",celular:"(15) 90000-0031",email:"contato@example.com",
            municipio:"Apiaí",logradouro:"Rua das Acácias",numero:"150",bairro:"Centro",cep:"18320-000",compras:fo?12:0,
            limiteCredito:fo?"":"1000,00",diaVencimento:fo?"":"12",observacoes:"Prefere contato pelo telefone.",
            veiculos:fo?[]:[{placa:"ABC1D23",descricao:"Scania R 450"},{placa:"DEF4567",descricao:"Volvo FH 540"}],
            atualizadoEm:"2026-12-12T10:15:00",atualizadoPor:"Ana",
            historico:["Contato atualizado","Cadastro criado"].map((d,i)=>({quando:"2026-12-1"+(2-i)+"T10:15:00",usuario:"Ana",
                descricao:d,detalhes:[i?"Importação por XML":"Telefone comercial"]}))}))
        Api.respostas.receber_cliente=ok({situacao:{emAberto:"300,00",limite:"1.000,00",disponivel:"700,00",vencido:"0,00"}})
        if(nova) keyClick(Qt.Key_F2)
        else keyClick(Qt.Key_Return)
        tryVerify(()=>abriu() && !pilha().busy)
        tela=pilha().currentItem
        compare(tela.nova,nova)
        Tema.oculto=true
    }
    function test_ficha_data() { return [{tag:"cliente"},{tag:"fornecedor"}] }
    function test_ficha(d) {
        const fo=d.tag==="fornecedor"
        for(const nova of [false,true]) {
            fichaDaLista(fo,nova)
            const link=findChild(tela,"segundaParteDaPessoa")
            verify(!!link,"faltou o caminho para a segunda parte")
            for (const v of visuais()) {
                ajustar(v)
                const nome=campo(fo?"Razão social":"Nome"), cep=campo("CEP")
                if(!Tema.estreito) {
                    verify(cep.mapToItem(nome,0,0).x>nome.width,"endereço não está à direita")
                    verify(campo("Celular / WhatsApp").mapToItem(cep,0,0).y>cep.height)
                }
                registrar((nova?"novo_":"ficha_")+d.tag,v)
            }
            ajustar(visuais()[0])
            if(nova) continue
            for(let i=0;i<55 && !link.activeFocus;++i) keyClick(Qt.Key_Tab)
            verify(link.activeFocus)
            keyClick(Qt.Key_Return)
            tryCompare(tela,"segundaParte",true)
            for (const v of visuais()) {
                ajustar(v)
                compare(botao("Adicionar carro")!==undefined,!fo)
                verify(!todos(tela,i=>i.visible && i.rotulo==="CEP").length)
                registrar("historico_"+d.tag,v)
            }
            ajustar(visuais()[0])
            keyClick(Qt.Key_Escape)
            tryCompare(tela,"segundaParte",false)
            compare(pilha().currentItem,tela)
        }
    }
    function test_carro_e_guia() {
        fichaDaLista(false,false)
        tela.mostrarErro("diaVencimento","Confira o dia.")
        tryVerify(()=>campo("Dia do convênio").visible)
        tela.mostrarErro("veiculos.1.placa","Confira a placa.")
        tryCompare(tela,"carroEmEdicao",1)
        tela.adicionarVeiculo()
        tryCompare(tela,"carroEmEdicao",2)
        wait(100)
        for (const l of "ABC") keyClick(l)
        const r=tela.coletarRetrato()
        compare(r.ficha.veiculos[2].placa,"ABC")
        for (const v of visuais()) { ajustar(v); registrar("carros",v) }
        tela.aoEsc()
        compare(tela.segundaParte,false)
        tela.restaurarRetrato(r)
        compare(tela.segundaParte,true)
        compare(tela.carroEmEdicao,2)
        compare(tela.coletar().veiculos[2].placa,"ABC")
    }
    function abrirCompras(comFila) {
        comecar()
        // A janela é compartilhada. Peças ainda pode limpar a sua busca quando
        // Compras aparece. Manter a sessão de entrada para as duas telas.
        Api.respostas.lembranca_guardar = p => {
            const r = Api.guardarLembranca(p, w.estado)
            if (p.tela.startsWith("busca/")) {
                const origem = Api.lerLembranca(p, w.estado, null).dados
                verify(!!origem.geracaoBusca)
                compare(p.de, origem.de)
                compare(p.geracaoBusca, origem.geracaoBusca)
                verify(r.ok && (p.estado === null ? r.dados.apagado : r.dados.guardado) === true)
            }
            return r
        }
        const notas=["Serra Distribuidora","Auto Sul","Auto Sul","Serra Distribuidora","Vale Autopeças","Via Norte"].map((s,i)=>({
            id:"k"+i,numero:String(9431-i),fornecedor:s,emissao:(12-i)+"/12/2026",itens:2,pendentes:i===3?1:0,
            situacao:[0,2,3].includes(i)?"rascunho":"lancada",podeLancar:i!==0 && i!==2,autorizacao:i===2?"negada":"",
            total:["1.080,00","590,00","480,00","180,00","720,00","320,00"][i]}))
        const arquivos=["9431.xml","9432.xml","9433.xml"].map(nome=>({caminho:"/notas/"+nome,nome:nome}))
        const outras=[{id:"outra",numero:"9425",emitenteNome:"Auto Sul",arquivo:"9425.xml",arquivos:["9425.xml","cópia.xml"]}]
        Api.respostas.compras_espera=ok({arquivos:comFila?arquivos:[],notas:comFila?outras:[],recusados:[]})
        Api.respostas.compras_listar=d=>ok(d.texto?[]:notas)
        Api.respostas.compras_contagem=ok({aguardandoAutorizacao:comFila?0:1,negadas:1})
        Api.respostas.requisito_conferir=ok({satisfeito:true})
        ir("TelaCompras")
    }
    // A troca de tela não troca a sessão. A saída de Peças pode ocorrer depois
    // de a bancada preparar as respostas de Compras e vice-versa.
    function test_compras_mesma_sessao_da_busca() {
        comecar()
        ir("TelaPecas")
        const origem = Api.lerLembranca({tela:"busca/TelaPecas"}, w.estado, null).dados
        verify(!!origem.geracaoBusca)
        abrirCompras(false)
        const saiu = nome => Api.chamados.find(c => c.cmd === "lembranca_guardar"
            && c.dados.tela === "busca/" + nome && c.dados.estado === null)
        tryVerify(() => !!saiu("TelaPecas"))
        compare(saiu("TelaPecas").dados.geracaoBusca, origem.geracaoBusca)
        compare(saiu("TelaPecas").dados.de, origem.de)
        ir("TelaPecas")
        tryVerify(() => !!saiu("TelaCompras"))
        compare(saiu("TelaCompras").dados.geracaoBusca, origem.geracaoBusca)
        compare(saiu("TelaCompras").dados.de, origem.de)
        compare(ServicosDaTela._limpezas.length, 0)
    }
    function test_compras_data() { return [{tag:"compras"},{tag:"fila"}] }
    function test_compras(d) {
        abrirCompras(d.tag==="fila")
        for(const v of visuais()) {
            ajustar(v)
            const pasta=botao("Escolher uma pasta"), xml=botao("Importar XML"), l=lista("listaDeCompras")
            verify(!!pasta,"faltou a pasta no cabeçalho")
            dentro(pasta)
            dentro(xml)
            dentro(l)
            dentro(todos(tela,i=>i.icone==="busca" && i.entrada)[0])
            verify(!!findChild(l,"traveDaLista"))
            verify(l.height>=Tema.medida.linhaDupla)
            verify(l.currentItem.height<=l.height, "linha maior que a lista "+l.currentItem.height+"/"+l.height)
            if (!Tema.estreito)
                compare(l.currentItem.height,Tema.medida.linhaDupla)
            if(d.tag==="fila") {
                dentro(lista("botaoVerNotasDeOutroCnpj"))
                dentro(lista("botaoVerArquivosQueEsperam"))
                verify(!Api.chamados.some(c=>c.cmd==="compra_importar"))
            }
            registrar(d.tag,v)
        }
        ajustar(visuais()[0])
        tela.focarBusca()
        keyClick(Qt.Key_Down)
        compare(lista("listaDeCompras").currentIndex,1)
        digitar("sem")
        keyClick(Qt.Key_Return)
        compare(tela.itens.length,0)
        verify(!abriu())
    }
    function nota(estado) {
        const aguarda=estado==="itens", lancada=estado==="lancada" || estado==="estornada"
        const itens=["Filtro de óleo", "Pastilha dianteira", "Correia do alternador", "Filtro de cabine"].map((nome,i)=>{
            const falta=aguarda && i===1
            return {id:"i"+i,ordem:i+1,descricao:nome,codigoFornecedor:"FO-10"+i,gtin:"7890000000000",ncm:"84212300",
                    fator:i?"1":"10",quantidade:"2",unidade:i?"UN":"CX",quantidadePecas:i?"2":"20",
                    custoUnitario:i?"50,00":"14,00",valorUnitario:i?"50,00":"140,00",valorProdutos:i?"100,00":"280,00",
                    acao:falta?"":"ligar",achadoPor:"gtin",motivoPendencia:falta?"Há duas peças com o mesmo código de barras.":"",
                    peca:falta?null:{id:"produto"+i,nome:nome,codigo:"014"+i,marca:"Auto",unidade:"UN",estoque:"12",
                        precoAtual:i?"70,00":"28,00",precoNovo:i?"70,00":"28,00",custoAtual:i?"50,00":"16,00",
                        custoBaixou:i===0,variacaoCusto:i?"":"-12,5",baixarPreco:false,precoSeBaixar:i?"":"24,50"}}
        })
        return Object.assign(nucleo.chamar("compra_abrir",{id:"k1"}).dados,{
            id:"k1",situacao:lancada?estado:"rascunho",numero:"9431",fornecedor:"Serra Distribuidora",fornecedorCidade:"Apiaí, SP",
            fornecedorDocumento:"00.000.000/0001-00",natureza:"Venda de mercadoria",chave:"12345678901234567890123456789012345678901234",
            assinaturaTexto:"Assinatura conferida.",autorizacaoTexto:aguarda?"Falta conferir a autorização.":"Autorização conferida.",
            podeLancar:!aguarda,autorizacao:aguarda?"aguardando":"confirmada_gerente",lancadaEm:"2026-12-12T15:20:00",lancadaPor:"Ana",
            itens:itens,pendentes:aguarda?1:0,novas:0,ignorados:0,emissao:"12/12/2026",serie:"1",freteExtra:"0,00",atualizarPrecos:true,
            total:"580,00",totalProdutos:"580,00",custoTotal:"580,00",gerarPagar:true,parcelasPagar:estado==="lancada"?2:0,
            duplicatas:["1ª · 11/01/2027 · R$ 290,00","2ª · 10/02/2027 · R$ 290,00"],observacoes:"Entrega na oficina.",
            historico:[{quando:"2026-12-12T15:00:00",usuario:"Ana",descricao:"Nota importada",detalhes:[]}]})
    }
    function comprar(estado) {
        comecar()
        const ficha=nota(estado)
        Api.respostas.compra_abrir=ok(ficha)
        ir("TelaCompra",{compraId:"k1"})
        Tema.oculto=false
    }
    function test_nota_data() { return ["itens","pronta","lancada","estornada"].map(tag=>({tag:tag})) }
    function test_nota(d) {
        comprar(d.tag)
        const l=lista("itensDaCompra"), abas=lista("partesDaCompra")
        verify(!!l && !!abas,"faltaram o quadro e as abas")
        compare(tela.itemAberto,d.tag==="itens"?1:-1)
        for(const v of visuais()) {
            ajustar(v)
            dentro(l)
            dentro(abas)
            dentro(lista("totalDaNota"))
            verify(l.height>=Tema.medida.linhaDupla)
            registrar(d.tag,v)
        }
        ajustar(visuais()[0])
        Tema.oculto=true
        verify(!todos(tela,i=>i.visible && i.text==="Custo por peça R$").length)
        verify(!lista("totalDaNota").text.includes("580"))
        Tema.oculto=false
        if(d.tag==="itens") {
            keyClick(Qt.Key_Tab,Qt.ControlModifier)
            tryCompare(tela,"parte","nota")
            for(const v of visuais()) {
                ajustar(v)
                const frete=campo("Frete pago à parte")
                dentro(frete)
                if(!Tema.estreito) verify(todos(tela,i=>i.titulo==="Pagamento")[0].mapToItem(frete,0,0).x>frete.width)
                registrar("nota_custos",v)
            }
            ajustar(visuais()[0])
            keyClick(Qt.Key_Tab,Qt.ControlModifier)
            tryCompare(tela,"parte","itens")
        } else if(d.tag==="pronta") {
            l.currentIndex=0
            l.forceActiveFocus()
            keyClick(Qt.Key_Down)
            compare(l.currentIndex,1)
            keyClick(Qt.Key_Up)
            keyClick(Qt.Key_Return)
            tryCompare(tela,"itemAberto",0)
            const custo=todos(l,i=>i.visible && i.text==="Ver custo" && i.clicked)[0]
            verify(!!custo)
            for(let i=0;i<18 && !custo.activeFocus;i++) keyClick(Qt.Key_Tab)
            verify(custo.activeFocus)
            keyClick(Qt.Key_Return)
            tryVerify(()=>l.currentItem.custoAberto)
            for(const v of visuais()) {
                ajustar(v)
                l.currentItem.mostrarCusto()
                registrar("custo_menor",v)
            }
        }
    }
    function test_fator_recusado_na_troca() {
        comprar("pronta")
        const l=lista("itensDaCompra")
        verify(!!l)
        tela.abrirItem(0)
        assentar(w.contentItem,80)
        const fator=findChild(l.currentItem,"fatorDaCompra")
        verify(!!fator && fator.visible)
        Api.respostas.compra_atualizar = {ok:false,campo:"itens.0.fator",erro:"Confira a quantidade."}
        fator.focarSempre()
        fator.texto="0"
        fator.editado()
        tela.abrirItem(1)
        compare(tela.itemAberto,0)
        compare(fator.texto,"0")
        verify(!!tela.recusadas.i0)
        const nova=nota("pronta")
        nova.itens[0].fator="12"
        Api.respostas.compra_atualizar=ok(nova)
        fator.texto="12"
        fator.editado()
        tela.abrirItem(1)
        compare(tela.itemAberto,1)
        compare(tela.compra.itens[0].fator,"12")
    }

    function test_olho_na_segunda_janela_data() {
        return [[1280,760],[1024,600],[800,520],[640,480],[340,480]].map(([largura,altura]) =>
            ({tag:largura+"x"+altura,largura,altura}))
    }
    function test_olho_na_segunda_janela(d) {
        abrirCompras(true)
        tamanho(d.largura,d.altura)
        Tema.oculto=true
        const olhos=()=>todos(raizDaJanela(),i=>i.objectName==="olho" && i.visible)
        tryVerify(()=>olhos().length===1)
        const olho=olhos()[0]
        const centro=()=>olho.mapToItem(null,olho.width/2,olho.height/2)
        const antes=centro()
        lista("botaoVerNotasDeOutroCnpj").clicked()
        tryVerify(()=>ServicosDaTela.janelinhasAbertas.length===1)
        parado()
        const nota=Object.assign({},tela.naoImportadas[0],{id:"", lojaNome:"Central",lojaDocumento:"11.111.111/0001-11",
            emissao:"12/12/2026", serie:"1",emitenteNome:"Auto Sul",emitenteDocumento:"00.000.000/0001-00",
            destinatarioNome:"Oficina Serra",destinatarioDocumento:"22.222.222/0001-22",itens:[],total:"20,00"})
        tela.verNota(nota)
        tryVerify(()=>ServicosDaTela.janelinhasAbertas.length===2)
        parado()
        compare(olhos().length,1)
        compare(centro(),antes)
        mouseClick(olho)
        tryCompare(Tema,"oculto",false)
        compare(ServicosDaTela.janelinhasAbertas.length,2)
        mouseClick(olho)
        tryCompare(Tema,"oculto",true)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>ServicosDaTela.janelinhasAbertas.length===1)
        parado()
        mouseClick(olho)
        tryCompare(Tema,"oculto",false)
        keyClick(Qt.Key_F12)
        tryCompare(Tema,"oculto",true)
    }

    function test_descarte_no_fim_da_lista() {
        abrirCompras(false)
        tamanho(1280,760)
        tela.naoImportadas=Array.from({length:350},(_,i)=>({numero:String(i+1),arquivo:"nota-"+(i+1)+".xml",emitenteNome:"Auto Sul"}))
        lista("botaoVerNotasDeOutroCnpj").clicked()
        tryVerify(()=>ServicosDaTela.janelinhasAbertas.length>0)
        parado()
        const l=todos(raizDaJanela(),i=>i.objectName==="listaNaoImportadas" && i.visible)[0]
        verify(!!l)
        tryCompare(l,"count",350)
        l.positionViewAtEnd()
        tryVerify(()=>l.atYEnd)
        tela.descartarNaoImportada(tela.naoImportadas[349])
        tryCompare(l,"count",349)
        parado()
        const ultima=l.itemAtIndex(348)
        verify(!!ultima && ultima.y >= l.contentY && ultima.y+ultima.height <= l.contentY+l.height+1)
        // Também cobre o corte do abismo que muda depois que a lista voltou ao lugar.
        tamanho(1280,650)
        parado()
        tryVerify(()=>l.atYEnd)
        compare(l.itemAtIndex(348).modelData.numero,"349")
    }
    function test_janelas_data() {
        return ["espera","outro_cnpj","recusados","destinatario","conferencia","descarte","estorno","lancar"].map(tag=>({tag:tag}))
    }
    function test_janelas(d) {
        const painel=()=>Array.from(ServicosDaTela.janelinhasAbertas || []).pop()
        if(["espera","outro_cnpj","recusados","destinatario"].includes(d.tag))
            abrirCompras(true)
        else
            comprar(d.tag==="estorno"?"lancada":d.tag==="conferencia"?"itens":"pronta")
        // O tema se escolhe em Aparência, antes de abrir a janelinha.
        for(const v of visuais()) {
            ajustar(v)
            if(["espera","outro_cnpj","recusados","destinatario"].includes(d.tag)) {
                if(d.tag==="espera") lista("botaoVerArquivosQueEsperam").clicked()
                if(d.tag==="outro_cnpj") lista("botaoVerNotasDeOutroCnpj").clicked()
                if(d.tag==="recusados") {
                    tela.errosImportacao=["9433.xml: A nota está incompleta.", "9434.xml: Confira o arquivo e tente novamente."]
                    tela.verMotivos()
                }
                if(d.tag==="destinatario") {
                    const outra=Object.assign({},tela.naoImportadas[0],{
                        serie:"1",emissao:"12/12/2026",emitenteDocumento:"00.000.000/0001-00",lojaNome:"Central",
                        lojaDocumento:"11.111.111/0001-11",destinatarioNome:"Oficina Serra",destinatarioDocumento:"22.222.222/0001-22",
                        total:"480,00",itens:[{codigo:"FI-01",descricao:"Filtro de óleo",quantidade:"2",unidade:"CX",total:"480,00"}]})
                    Api.respostas.compras_espera_nota=ok(outra)
                    tela.verNota(outra)
                }
            } else {
                if(d.tag==="estorno") tela.estornar()
                if(d.tag==="descarte") tela.descartar()
                if(d.tag==="conferencia") tela.abrirConferencia()
                if(d.tag==="lancar") tela.lancar()
            }
            tryVerify(()=>painel() && painel().opened,3000)
            parado()
            foto(d.tag+"_"+v[0]+"_"+v[1]+"x"+v[2])
            keyClick(Qt.Key_Escape)
            tryVerify(()=>!painel(),3000)
            parado()
        }
    }

    function test_historico_do_fornecedor() {
        fichaDaLista(true,false)
        Api.respostas.pessoa_abrir = ok({historico:[
            {quando:"2026-12-12T09:00:00",usuario:"Ana",descricao:"Cadastro alterado",detalhes:["CPF/CNPJ: 00000000000"]},
            {quando:"2026-12-11T09:00:00",usuario:"Ana",descricao:"NF 9431 · R$ 580,00",compraId:"k1",detalhes:[]}]})
        Api.respostas.compra_abrir=ok(nota("lancada"))
        tela.mudarParte(true)
        const l=lista("historicoDaPessoa")
        tryCompare(l,"count",2)
        assentar(w.contentItem,60)
        verify(!l.itemAtIndex(0).recebeTrave)
        verify(!l.itemAtIndex(0).nomeDaLinha.includes("00000000000"))
        verify(!l.itemAtIndex(1).nomeDaLinha.includes("580,00"))
        l.currentIndex=-1
        l.andarNaLista(1)
        compare(l.currentIndex,1)
        l.forceActiveFocus()
        tryVerify(()=>l.currentItem.cursorNaLinha && !l.linhaTrocouSozinha())
        keyClick(Qt.Key_Return)
        tryVerify(abriu)
        compare(pilha().currentItem.compraId,"k1")
    }
    function test_conferencia_unica() {
        abrirCompras(false)
        Api.respostas.compras_listar = ok([{id:"k1",podeLancar:false}])
        Api.respostas.compra_abrir=ok(nota("itens"))
        lista("botaoVerConferencia").clicked()
        tryVerify(abriu)
        compare(pilha().currentItem.compraId,"k1")
        tryVerify(()=>ServicosDaTela.janelinhasAbertas.length>0)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!ServicosDaTela.janelinhasAbertas.length)
    }

    function test_novo_depois_de_salvar_data() { return test_ficha_data() }
    function test_novo_depois_de_salvar(d) {
        const fo=d.tag==="fornecedor"
        fichaDaLista(fo,true)
        Api.respostas.pessoa_salvar=dados=>ok(Object.assign(nucleo.chamar("pessoa_abrir",{id:d.tag}).dados,
                {nome:dados.nome,tipo:fo?"J":"F"}))
        const rotulo=fo?"Razão social":"Nome"
        escrever(campo(rotulo),"R")
        keyClick(Qt.Key_F2)
        tryVerify(()=>tela.oferecerNovo)
        const novo=botao("Novo "+d.tag)
        verify(!!novo && !novo.enabled)
        keyClick(Qt.Key_F2)
        compare(Api.chamados.filter(c=>c.cmd==="pessoa_salvar").length,1)
        tryVerify(()=>novo.enabled,2500)
        escrever(campo(rotulo),"S")
        verify(tela.alterado && !tela.oferecerNovo)
        verify(!!botao("Salvar"))
    }
    function test_encomenda() {
        comprar("lancada")
        Api.respostas.compra_abrir = d => ok(Object.assign(nota("lancada"), {encomendas:d.comEncomendas?[{numero:12,cliente:"Ana",peca:"Filtro",semAviso:true}]:[]}))
        tela.estornar()
        const painel=()=>Array.from(ServicosDaTela.janelinhasAbertas || []).pop()
        tryVerify(()=>painel() && painel().opened)
        verify(todos(painel().contentItem,i=>i.visible && String(i.text).includes("A encomenda 12 volta a esperar.")).length>0)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!painel())
        compare(Api.chamados.filter(c=>c.cmd==="compra_estornar").length,0)
    }

    function test_volta_a_nota() {
        comprar("pronta")
        tela.abrirItem(2)
        keyClick(Qt.Key_Tab,Qt.ControlModifier)
        tryCompare(tela,"parte","nota")
        const frete=campo("Frete pago à parte")
        frete.texto="23,90"
        frete.editado()
        const r=tela.coletarRetrato()
        compare(r.parte,"nota")
        compare(r.itemAbertoId,"i2")
        verify(!JSON.stringify(r).includes("senha"))
        tela.parte="itens"
        tela.itemAberto=-1
        frete.texto=""
        tela.restaurarRetrato(r)
        compare(tela.itemAberto,2)
        compare(tela.parte,"nota")
        compare(frete.texto,"23,90")
    }

    function test_decisao_sem_perder_o_item() {
        comprar("itens")
        const passos=[]
        Api.respostas.compra_atualizar = d => {
            const atual=nota("itens")
            const acao=d.itens[1].acao
            passos.push(acao)
            atual.itens[1].acao=acao
            atual.pendentes=0
            atual.ignorados=acao==="ignorar"?1:0
            atual.novas=acao==="nova"?1:0
            return ok(atual)
        }
        const l=lista("itensDaCompra")
        tryVerify(()=>!!botao("Não lançar"))
        botao("Não lançar").forceActiveFocus()
        keyClick(Qt.Key_Return)
        tryVerify(()=>passos.length===1)
        compare(passos[0],"ignorar")
        compare(tela.compra.itens[1].id,"i1")
        // O aviso de Guardado aparece depois da gravação e sai sozinho.
        tryVerify(()=>frases().some(t => t.startsWith("Guardado às")),4000)
        fila.prazo=400
        fechado()
        for(const v of visuais()) {
            ajustar(v)
            l.positionViewAtIndex(1,ListView.Contain)
            registrar("fora_do_estoque",v)
        }
        ajustar(visuais()[0])
        l.positionViewAtIndex(1,ListView.Contain)
        tryVerify(()=>!!botao("Escolher peça") && !!botao("Cadastrar nova"))
        botao("Cadastrar nova").forceActiveFocus()
        keyClick(Qt.Key_Return)
        tryVerify(()=>passos.length===2)
        compare(passos[1],"nova")
        compare(tela.compra.itens[1].id,"i1")
        verify(!tela.compra.ignorados)
    }
    function test_duplicidade_sem_confundir_pessoas() {
        fichaDaLista(false,true)
        const doc=campo("CPF")
        doc.texto="00000000000"
        doc.editado()
        const uma={id:"p9",nome:"Marina",documento:"000.000.000-00"}
        const motivo="Este documento já está cadastrado em “Marina”."
        Api.respostas.pessoas_buscar=ok({itens:[uma,{id:"p8",nome:"Marina",documento:"00000000000"}]})
        tela.mostrarErro("documento",motivo)
        compare(tela.cadastroRepetido,"")
        Api.respostas.pessoas_buscar=ok({itens:[uma]})
        tela.mostrarErro("documento",motivo)
        compare(tela.cadastroRepetido,"p9")
        compare(doc.texto,"00000000000")
    }

}
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else AQUI.parents[1]
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    with TemporaryDirectory(prefix="rustinho-org-") as pasta:
        os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, pasta)
        return bancada.rodar(raiz, CENA.replace("FOTOS", json.dumps(fotos)), api=base.API,
                             extras={**partida_real.TIPOS, "Fichas": base.FICHAS, "Sistema": base.SISTEMA.replace("signal aberto", "signal salvou(int pedido, string resposta)\n    signal aberto")},
                             casos=[c if "::" in c else "Organizacao::" + c for c in sys.argv[2:]])


if __name__ == "__main__":
    sys.exit(main())
