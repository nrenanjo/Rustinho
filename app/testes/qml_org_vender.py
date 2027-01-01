"""Dev4. Balcão, lista e ficha com o Main real. RUSTINHO_FOTOS aponta para a pasta de capturas."""
import json
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada
import partida_real
import qml_024_cortes as cortes

# A busca digitada consulta pelo canal do Laya, inclusive ao voltar de outra tela.
API = cortes.API.replace("function consultar() {}", """function consultar(canal, cmd, dados, depois) {
        if (cmd === "produtos_buscar") depois(responder(cmd, dados))
    }""").rstrip()[:-1] + """
    function comResumo(cmd, dados) { return dados }
    function imprimir(tipo, id, depois) { depois(responder("imprimir", {tipo:tipo, id:id})) }
}
"""
SISTEMA = bancada.SISTEMA.rstrip()[:-1] + """
    signal salvou(string erro, string arquivo)
}
"""

CASOS = r"""
    function ok(d) { return {ok:true, dados:d} }
    function ver(p, pred) { return todos(p, i => aVista(i) && pred(i)) }
    function botao(p, nome) {
        const b = ver(p, i => i.clicked && i.text === nome)
        compare(b.length, 1, nome)
        return b[0]
    }
    function campo(p, nome) {
        const c = ver(p, i => i.entrada && i.rotulo === nome)
        compare(c.length, 1, nome)
        return c[0]
    }
    function aqui(i) { return i.mapToItem(w.contentItem, 0, 0) }
    function inteiro(i) {
        verify(!!i, "controle ausente")
        const p = aqui(i)
        verify(aVista(i) && i.width > 0 && i.height > 0 && p.x >= -1 && p.y >= -1 &&
               p.x + i.width <= w.width + 1 && p.y + i.height <= w.height + 1, i + " " + p)
    }
    function visuais() {
        const r = ["dely","dely_noite","cerejeira","cerejeira_noite"].map(m => ({m:m,z:"1366x768"}))
        for (const z of ["1920x1080","1024x600","400x800"]) r.push({m:"dely",z:z})
        return r.map(d => Object.assign(d, {tag:d.m+"_"+d.z}))
    }
    function foto(nome, d, painel) {
        assentar(w.contentItem, 150)
        let raiz = w.contentItem
        while (raiz.parent) raiz = raiz.parent
        if (FOTOS) grabImage(raiz).save(FOTOS+"/"+nome+"_"+d.tag+".png")
        const erros = defeitos(painel || t)
        compare(erros.slice(0,8).join(" | "), "", nome + " " + d.tag)
    }
    readonly property var pecas: [
        {codigo:"0142",nome:"Pastilha dianteira",marca:"Fras-le",local:"A-3",preco:"120,00",total:"120,00",estoque:"12"},
        {codigo:"0108",nome:"Filtro de óleo",marca:"Tecfil",local:"B-2",preco:"28,00",total:"28,00",estoque:"26"},
        {codigo:"0087",nome:"Óleo sintético 5W30",marca:"Mobil",local:"C-06",preco:"46,00",total:"184,00",estoque:"12"}
    ].map((p,i)=>Object.assign(p,{id:"p"+i,produtoId:"p"+i,descricao:p.nome,unidade:"UN",quantidade:i===2?"4":"1",desconto:"0,00",erro:""}))
    function init() {
        Tema.oculto = false
        w.abismoLigado = false
        w.avisosDoAbismo.esvaziar()
        Api.chamados = []
        Api.respostas.formas_pagamento = ok([["dinheiro","Dinheiro"],["pix","Pix"],["debito","Cartão de débito"],
            ["credito","Cartão de crédito"],["cheque","Cheque"],["outro","Outro"],["crediario","Crediário"]].map(f=>({forma:f[0],nome:f[1],disponivel:true})))
        Api.respostas.produtos_buscar = p => ok({itens:p.texto==="óleo" ? [pecas[2],pecas[1]] : pecas,temMais:false})
        Api.respostas.produto_por_codigo = p => ok({id:p.texto==="0142" ? "p0" : "",repetidos:0})
        Api.respostas.venda_calcular = d => {
            const soma = d.pagamentos.reduce((v,p)=>v+Math.round(Number(p.valor.replace(",","."))*100),0)
            const reais = n => (n/100).toFixed(2).replace(".",",")
            const valor = f => d.pagamentos.find(p=>p.forma===f)?.valor || "0,00"
            const total = d.itens.length===1 ? 12000 : 33200
            return ok({itens:d.itens.map((p,i)=>Object.assign({},pecas[i%3],{quantidade:p.quantidade})),
                subtotal:reais(total),total:reais(total),descontoItens:"0,00",desconto:"0,00",quantidadeItens:"6",
                falta:reais(Math.max(0,total-soma)),troco:reais(Math.max(0,soma-total)),pago:reais(soma),
                erroDesconto:"",erroEncomenda:"",encomendas:0,
                crediario:{valor:valor("crediario"),disponivel:"145,00",excesso:"187,00",parcelas:[{numero:1,vencimento:"11/01/2027",valor:valor("crediario")}],
                    avisos:["Passa do limite de crédito (limite R$ 700,00, já deve R$ 555,00). Precisa da autorização de um gerente."],erro:""},
                cheques:{valor:valor("cheque"),erro:"",cheques:[]}})
        }
    }
    function dimensionar(z) {
        const [largura,altura]=z.split("x").map(Number)
        if (w.width!==largura || w.height!==altura) {
            // Ao ampliar a janela entre fotos, o Qt por software pode reaproveitar pedaços da captura anterior.
            w.visible=false
            passar(80)
            w.width=largura
            w.height=altura
            w.visible=true
            passar(250)
        }
    }
    function venda(z, cheia) {
        dimensionar(z)
        abrir("TelaVender",{},z)
        if (cheia) {
            t.carrinho = pecas.map(p=>({produtoId:p.id,quantidade:p.quantidade,preco:"",desconto:""}))
            t.escolherCliente({id:"c1",nome:"Marina Costa"})
        }
        assentar(t,100)
        return ver(t,i=>i.icone==="busca" && i.entrada)[0]
    }
    function test_vender_data() { return visuais() }
    function test_vender(d) {
        Tema.tema = d.m
        const b = venda(d.z,true), l = findChild(t,"listaDoCarrinho")
        foto("TelaVender",d)
        inteiro(b)
        inteiro(botao(t,"Receber"))
        const salvar = findChild(t,"salvarOrcamento")
        inteiro(salvar)
        verify(aqui(l).y > aqui(b).y && aqui(salvar).y >= aqui(l).y+l.height-1)
        if (d.z!=="400x800") {
            const cliente = ver(t,i=>i.dica==="Nome, CPF, telefone ou placa" && i.entrada)[0]
            inteiro(cliente)
            verify(aqui(cliente).x > aqui(b).x+b.width && aqui(cliente).y < aqui(campo(t,"Desconto na venda")).y)
        }
        b.focarSempre()
        b.texto = "óleo"; b.editado()
        passar(400)
        foto("Busca",d)
        verify(b.entrada.activeFocus)
        compare(findChild(t,"listaDeResultados").count,2)
        verify(Math.abs(b.width-findChild(t,"listaDeResultados").width)<2)
        verify(b.width > w.width*0.85)
        keyClick(Qt.Key_Down)
        compare(findChild(t,"listaDeResultados").currentIndex,1)
    }
    function test_vazio() {
        const b = venda("1366x768",false)
        botao(t,"Buscar peça").clicked()
        verify(b.entrada.activeFocus)
        verify(!botao(t,"Receber").enabled)
        t.caixaEstado = {caixa:"Balcão",aberto:false}
        verify(botao(t,"Abrir caixa").enabled)
    }
    function painel() {
        tryVerify(()=>ServicosDaTela.janelinhasAbertas.length>0 && ServicosDaTela.janelinhasAbertas[0].opened)
        return ServicosDaTela.janelinhasAbertas[0]
    }
    function pilha() { return todos(w.contentItem, i => i.pop && i.depth !== undefined)[0] }
    function test_f11() {
        venda("1366x768",true)
        botao(t,"F11 · Buscar peça").clicked()
        tryCompare(pilha(),"depth",2)
        compare(w.pilhaSuspensaoF11.length,1)
        verify(Api.chamados.some(c=>c.cmd==="trabalho_guardar"))
        passar(400)
        w.voltar()
        tryCompare(pilha(),"currentItem",t)
        compare(t.carrinho.length,3)
    }
    function test_mais_pecas() {
        const b = venda("1366x768",false)
        Api.respostas.produtos_buscar = ok({itens:pecas,temMais:true})
        b.texto = "óleo"; b.editado()
        tryVerify(()=>ver(t,i=>i.text && i.text.startsWith("Mostrando as 30")).length>0)
        botao(t,"Adicionar ao carrinho").clicked()
        compare(t.carrinho[0].produtoId,"p0")
        Api.respostas.produtos_buscar = ok({itens:[],temMais:false})
        b.texto="vazia"; b.editado()
        tryVerify(()=>ver(t,i=>i.text && i.text.includes("Nenhuma peça com")).length>0)
        botao(t,"Limpar busca").clicked()
        compare(b.texto,"")
        compare(t.carrinho.length,1)
    }
    function test_cadastro() {
        venda("1366x768",false)
        const c=ver(t,i=>i.dica==="Nome, CPF, telefone ou placa" && i.entrada)[0]
        Api.respostas.pessoas_buscar=ok({itens:[]})
        Api.respostas.ufs_listar=ok({ufs:["SP"]})
        Api.respostas.pessoa_nova=ok({id:"",cliente:true,fornecedor:false,ativo:true,tipo:"F",codigo:"",codigoAviso:"",documento:"",
            nome:"",fantasia:"",ie:"",telefone:"",celular:"",email:"",cep:"",logradouro:"",numero:"",complemento:"",
            bairro:"",municipio:"",uf:"",limiteCredito:"",diaVencimento:"",observacoes:"",veiculos:[]})
        c.texto="Marina"; c.editado()
        tryCompare(t,"clienteNaoEncontrado","Marina")
        botao(t,"Cadastrar “Marina”").clicked()
        tryCompare(pilha(),"depth",2)
        compare(pilha().currentItem.papel,"cliente")
        compare(t.coletarRetrato().campoClienteTexto,"Marina")
        Api.respostas.pessoas_buscar=ok({itens:[{nome:"Marina",id:"c2",documento:"",telefone:""}]})
        passar(450)
        w.voltar()
        tryVerify(()=>pilha().currentItem===t && t.clientesAchados.length===1)
        compare(t.clienteId,"")
        const nome="Marina Costa da Silva Transportes de Cargas e Manutenção de Caminhões Ltda."
        t.clientesAchados=[{nome:nome,id:"c2",documento:"",telefone:"",veiculos:"Caminhão branco, placa ABC 1234"}]
        assentar(t,300)
        const linha=textos(t).find(i=>i.text===nome)
        verify(linha && !linha.truncated && linha.height>=linha.contentHeight-1)
    }
    function test_vale_do_rascunho() {
        venda("1366x768",true)
        t.valeTroca={id:"v5",numero:5,saldo:"850,00"}
        verify(!("valeDaTroca" in t.coletarRetrato()))
        verify(ver(t,i=>i.texto && i.texto.startsWith("Vale-troca nº 5") && i.texto.includes("850")).length>0)
        Tema.oculto=true
        verify(ver(t,i=>i.texto && i.texto.startsWith("Vale-troca nº 5") && !i.texto.includes("850")).length>0)
    }
    function test_pagamento_data() { return visuais() }
    function test_pagamento(d) {
        Tema.tema = d.m
        w.abismoLigado = true
        venda(d.z,true)
        keyClick(Qt.Key_F2)
        const j = painel()
        const dinheiro = campo(j.contentItem,"Dinheiro")
        dinheiro.texto="100,00"; dinheiro.editado()
        botao(j.contentItem,"Pix").clicked()
        passar(800)
        foto("Pagamento",d,j.contentItem)
        compare(campo(j.contentItem,"Pix").texto,"232,00")
        inteiro(botao(j.contentItem,"Concluir venda"))
    }
    function test_orcar_data() { return visuais() }
    function test_orcar(d) {
        Tema.tema = d.m
        w.abismoLigado = true
        venda(d.z,true)
        findChild(t,"salvarOrcamento").clicked()
        const j=painel()
        passar(750)
        foto("SalvarOrcamento",d,j.contentItem)
        const obs=campo(j.contentItem,"Observações").entrada
        inteiro(obs)
        verify(aparece(obs).h >= caixa(obs).h-1, "Observações fora da área visível")
        inteiro(botao(j.contentItem,"Salvar e imprimir"))
    }
    function test_teclado() {
        const b = venda("1366x768",false)
        b.focarSempre()
        for (const letra of "3*0142") keyClick(letra)
        keyClick(Qt.Key_Return)
        compare(t.carrinho.length,1)
        compare(t.carrinho[0].quantidade,"3")
        compare(b.texto,"")
        keyClick(Qt.Key_F6)
        const j = painel()
        const data = findChild(j.contentItem,"dataDaValidade")
        verify(data && data.visible)
        const v = campo(j.contentItem,"Válido por")
        const ate = new Date()
        ate.setDate(ate.getDate()+Number(v.texto))
        compare(data.text,"até "+Qt.formatDate(ate,"dd/MM/yyyy"))
        compare(campo(j.contentItem,"Observações").texto,"")
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!j.visible)
        keyClick(Qt.Key_F2)
        const r = painel()
        tryVerify(()=>campo(r.contentItem,"Dinheiro").entrada.activeFocus)
        keyClick(Qt.Key_Return)
        verify(botao(r.contentItem,"Concluir venda").activeFocus)
        compare(Api.chamados.filter(c=>c.cmd==="venda_concluir").length,0)
        const dinheiro = campo(r.contentItem,"Dinheiro")
        dinheiro.texto="50,00"; dinheiro.editado()
        botao(r.contentItem,"Pix").clicked()
        compare(campo(r.contentItem,"Pix").texto,"70,00")
        dinheiro.focarSempre()
        keyClick(Qt.Key_Return)
        verify(campo(r.contentItem,"Pix").entrada.activeFocus)
        keyClick(Qt.Key_Return)
        verify(botao(r.contentItem,"Concluir venda").activeFocus)
        compare(Api.chamados.filter(c=>c.cmd==="venda_concluir").length,0)
        const e = t.coletarRetrato()
        verify(e.pagamentoEmEdicao.formas.some(f=>f.forma==="pix" && f.valor==="70,00"))
        Tema.oculto=true
        botao(r.contentItem,"Crediário").clicked()
        assentar(t,100)
        const avisos=ver(r.contentItem,i=>i.text && i.text.includes("limite de crédito"))
        verify(avisos.length>0 && avisos.every(i=>!i.text.includes("700") && !i.text.includes("555") && i.text.includes("gerente")))
        verify(ver(r.contentItem,i=>i.texto && i.texto.startsWith("Passa do limite em") && !i.texto.includes("187")).length>0)
    }
    readonly property var propostas: ["Marina Costa","Oficina Central","Clara Rocha","Jonas Ribeiro","Sérgio Castro",""].map((nome,i)=>({
        id:"o"+i, tipo:"orcamento", numero:318-i, cliente:nome, caixa:"Nosso Caixa", vendedor:"Ana Souza", itens:3,
        criadoEm:"2026-12-"+["12","11","10","05","01","01"][i]+"T10:32:00", validade:["19","18","17","12","08","08"][i]+"/12/2026",
        situacao:i===1?"vendido":i===5?"cancelado":"aberto", vencido:i===4, venceHoje:i===3,
        total:["332,00","590,00","184,00","79,90","240,00","89,90"][i]}))
    function orcamentos(z) {
        Api.respostas.vendas_listar=ok(propostas)
        abrir("TelaOrcamentos",{},z)
        return findChild(t,"listaDeOrcamentos")
    }
    function test_propostas_data() { return visuais() }
    function test_propostas(d) {
        Tema.tema=d.m
        const l=orcamentos(d.z)
        foto("TelaOrcamentos",d)
        inteiro(botao(t,"Novo orçamento"))
        const b=ver(t,i=>i.entrada && i.icone==="busca")[0]
        inteiro(b)
        verify(aqui(b).y<aqui(l).y && b.dica.includes("peça"))
        compare(l.count,6)
        for(const [i,n] of ["Em aberto","Vendido","Em aberto","Vence hoje","Vencido","Cancelado"].entries()) {
            l.positionViewAtIndex(i,ListView.Contain)
            tryVerify(()=>!!l.itemAtIndex(i))
            const linha=l.itemAtIndex(i)
            verify(linha.nomeDaLinha.includes(n),n)
            verify(!ver(linha,x=>x.text==="Abrir").length)
        }
        verify(l.itemAtIndex(5).nomeDaLinha.includes("Balcão"))
        compare(Api.chamados.filter(c=>c.cmd==="vendas_listar").pop().dados.todas,true)
    }
    function test_voltar_a_proposta() {
        const l=orcamentos("1366x768")
        const b=ver(t,i=>i.entrada && i.icone==="busca")[0]
        b.focarSempre()
        keyClick(Qt.Key_Down)
        compare(l.currentIndex,1)
        Api.respostas.vendas_listar=ok(propostas.slice(1))
        t.buscar()
        compare(l.currentIndex,0)
        compare(l.currentItem.item.id,"o1")
        Api.respostas.vendas_listar={ok:false,erro:"Consulta indisponível."}
        t.buscar()
        compare(l.count,5)
        b.texto="outro"; b.editado()
        keyClick(Qt.Key_Return)
        compare(l.count,0)
        compare(pilha().currentItem,t)
        Api.respostas.vendas_listar=ok([])
        t.buscar()
        botao(t,"Limpar busca").clicked()
        compare(b.texto,"")
        keyClick(Qt.Key_F2)
        tryVerify(()=>pilha().currentItem!==t && pilha().currentItem.carrinho!==undefined)
    }
    function dadosFicha(orc,mais) {
        return Object.assign({},propostas[0],{id:orc?"o0":"v8", tipo:orc?"orcamento":"venda",numero:orc?318:1842,
            situacao:orc?"aberto":"concluida",clienteId:"c1",tabela:1,nomeTabela:"Revenda",subtotal:"332,00",desconto:"0,00",
            troco:"0,00",validade:orc?"19/12/2026":"",observacoes:"",itens:pecas,pagamentos:orc?[]:[
                {nome:"Dinheiro",forma:"dinheiro",valor:"100,00"},{nome:"Pix",forma:"pix",valor:"232,00"}],
            dinheiroLiquido:"100,00",origemDinheiro:"aqui",cheques:[],parcelas:[]},mais||{})
    }
    function abrirFicha(v,z,cobrir) {
        dimensionar(z)
        w.abismoLigado=true
        Api.respostas.venda_abrir=ok(v)
        const dados={vendaId:v.id}
        if(cobrir) dados.cobrirValores=true
        abrir("TelaVenda",dados,z)
        if (t.v===undefined) {
            const tela=Qt.createComponent(Qt.resolvedUrl("rustinho/TelaVenda.qml"),Component.PreferSynchronous)
            fail(tela.errorString() || "A ficha não abriu em " + t)
        }
        tryVerify(()=>!!t.v)
        compare(t.v.numero,v.numero)
    }
    function aba(id) {
        const p=ver(t,i=>i.nome==="O que mostrar" && i.escolhido)[0]
        inteiro(p)
        p.escolhido(id)
        assentar(t,100)
        compare(t.parte,id)
    }
    function fotosFicha(d,orc) {
        Tema.tema=d.m
        const nome=orc?"Orcamento":"Venda"
        abrirFicha(dadosFicha(orc),d.z)
        foto("Tela"+nome,d)
        const l=findChild(t,"listaDaVenda")
        inteiro(l)
        inteiro(findChild(t,"totalDaFicha"))
        verify(aqui(l).y+l.height<=aqui(findChild(t,"totalDaFicha")).y+1)
        inteiro(botao(t,"Imprimir"))
        inteiro(botao(t,orc?"Vender":"Devolver ou trocar"))
        aba("total")
        foto("Total"+nome,d)
        const a=findChild(t,"resumoDaFicha"), b=findChild(t,"totalDoPedido")
        verify(a.visible && b.visible)
        if (d.z==="400x800") verify(aqui(a).y!==aqui(b).y)
        else verify(orc ? aqui(a).x<aqui(b).x : aqui(b).x<aqui(a).x)
        verify(ver(t,x=>x.text===(orc?"Revenda":"Pix")).length>0)
        aba("itens")
        botao(t,orc?"Cancelar orçamento":"Cancelar venda").clicked()
        const j=painel()
        passar(750)
        foto("Cancelar"+nome,d,j.contentItem)
        inteiro(botao(j.contentItem,orc?"Cancelar orçamento":"Cancelar venda"))
        const frase=ver(j.contentItem,i=>i.text && String(i.text).includes(orc?"fica guardado":"por Pix"))
        verify(frase.length>0)
        if(!orc) verify(frase.some(i=>i.text.includes("232,00") && i.text.includes("100,00") && i.text.includes("não faz")))
    }
    function test_ficha_data() { return visuais() }
    function test_ficha(d) { fotosFicha(d,false) }
    function test_proposta_data() { return visuais() }
    function test_proposta(d) { fotosFicha(d,true) }
    function test_do_orcamento_ao_carrinho() {
        const v=dadosFicha(true,{vencido:true})
        abrirFicha(v,"1024x600")
        verify(ver(t,i=>i.texto==="Vencido").length>0)
        Api.respostas.orcamento_carregar=ok({orcamentoId:v.id,clienteId:"c1",clienteNome:v.cliente,
            desconto:v.desconto,itens:v.itens.map(p=>({produtoId:p.id,quantidade:p.quantidade,preco:p.preco,desconto:""}))})
        botao(t,"Vender").clicked()
        tryVerify(()=>pilha().currentItem.orcamentoCarregado===v.id)
        compare(pilha().currentItem.carrinho[2].quantidade,"4")
        compare(pilha().currentItem.clienteId,"c1")
        compare(Api.chamados.filter(i=>i.cmd==="orcamento_carregar").pop().dados.id,v.id)
    }
    function test_vencido_e_caixa_fechado_data() { return visuais() }
    function test_vencido_e_caixa_fechado(d) {
        Tema.tema=d.m
        abrirFicha(dadosFicha(true,{vencido:true}),d.z)
        passar(650)
        foto("OrcamentoVencido",d)
        inteiro(botao(t,"Cancelar orçamento"))
        inteiro(botao(t,"Vender"))
        w.avisosDoAbismo.esvaziar()
        abrirFicha(dadosFicha(false,{caixaFechado:true,origemDinheiro:"geral"}),d.z)
        botao(t,"Cancelar venda").clicked()
        const j=painel()
        passar(750)
        foto("CaixaFechado",d,j.contentItem)
        compare(j.titulo,"Cancelar venda de caixa fechado?")
        verify(ver(j.contentItem,i=>i.text && String(i.text).includes("Caixa geral")).length>0)
        inteiro(botao(j.contentItem,"Cancelar venda"))
    }
    function test_antes_do_motivo() {
        abrirFicha(dadosFicha(false,{caixaFechado:true,origemDinheiro:"geral",ordemEntregue:151,encomendaPaga:true}),"1366x768")
        verify(t.efeitos().includes("Caixa geral") && t.efeitos().includes("OS 151") && t.efeitos().includes("encomenda paga"))
        for(const [dados,frase] of [[{chequeFora:{numero:"99",situacao:"depositado"}},"99 já foi depositado"],
                                    [{outraGaveta:"Balcão"},"Balcão"],[{devolucao:{id:"d82",numero:82}},"devolução 82"]]) {
            t.v=dadosFicha(false,dados)
            t.cancelar()
            const j=painel()
            verify(ver(j.contentItem,i=>i.text && String(i.text).includes(frase)).length>0)
            verify(!ver(j.contentItem,i=>i.rotulo==="Motivo" || (i.text==="Cancelar venda" && i.clicked)).length)
            if (dados.devolucao) {
                conferirDevolucao(botao(j.contentItem,"Ir para a devolução"),false)
            } else {
                j.close()
                tryVerify(()=>!j.visible)
            }
        }
        verify(!Api.chamados.some(c=>c.cmd==="venda_cancelar"))
    }
    function test_atalho_da_devolucao() {
        abrirFicha(dadosFicha(false,{devolucao:{id:"d82",numero:82}}),"1366x768")
        conferirDevolucao(botao(t,"Devolução 82"),true)
    }
    function conferirDevolucao(botaoDaVenda,seta) {
        const feitas=Array.from({length:130},(_,i)=>({id:"d"+(190-i),numero:190-i,vendaNumero:1950-i,
            cliente:i===108?"Marina Costa":"Auto Peças "+(130-i),itens:"Filtro de óleo",como:"Pix",
            quando:"12/12/2026",usuario:"Ana",valor:"28,00",motivo:"Modelo diferente"}))
        Api.respostas.venda_abrir=ok(t.v)
        Api.respostas.devolucoes_listar=p=>ok(p.texto ? [] : feitas)
        botaoDaVenda.clicked()
        tryVerify(()=>pilha().currentItem!==t && !pilha().busy)
        const lista=findChild(pilha().currentItem,"listaDeTrocasFeitas")
        tryCompare(lista,"count",feitas.length)
        assentar(w.contentItem,350)
        compare(lista.currentItem?.d.id,"d82")
        const j=painel()
        compare(j.titulo,"Devolução 82")
        compare(j.item.id,"d82")
        tryVerify(()=>!w.descartandoClique && !w.descidaAnimando && !w.conferindoLinhaDoToque)
        const linha=lista.currentItem, y=linha.mapToItem(lista,0,0).y
        verify(linha.linhaAtual && aVista(linha) && y>=-1 && y+linha.height<=lista.height+1,
               "A linha 82 ficou fora da lista. Posição "+y+", altura "+linha.height+" em "+lista.height)
        if (j.noVao) {
            const topo=aqui(linha).y, partida=w.telaPartida
            verify(partida.visto(topo,false,true)>=0 && partida.visto(topo+linha.height,true,true)<=w.height)
        }
        if (seta) {
            foto("Devolucao82",{tag:"1366x768"},j.contentItem)
            mouseClick(ver(j.background,i=>i.objectName==="setaDeRetorno")[0])
        } else keyClick(Qt.Key_Escape)
        tryVerify(()=>pilha().currentItem===t && !pilha().busy && !ServicosDaTela.janelinhasAbertas.length)
        compare(t.v.numero,1842)
    }
    function test_atalhos_da_ficha() {
        const v=dadosFicha(false)
        abrirFicha(v,"1366x768")
        Api.respostas.imprimir=ok({impresso:true})
        botao(t,"Imprimir").clicked()
        compare(Api.chamados.filter(c=>c.cmd==="imprimir").pop().dados,{id:v.id,tipo:"venda"})
        const l=findChild(t,"listaDaVenda")
        l.currentIndex=0
        l.currentItem.forceActiveFocus()
        passar(500)
        keyClick(Qt.Key_Return)
        tryVerify(()=>pilha().currentItem.produtoId==="p0")
        passar(400)
        w.voltar()
        tryCompare(pilha(),"currentItem",t)
        passar(500)
        t.v=dadosFicha(true,{situacao:"vendido",vendaGerada:"v8"})
        botao(t,"Ver a venda").clicked()
        tryVerify(()=>pilha().currentItem!==t && pilha().currentItem.vendaId==="v8")
    }
    function test_cancelamento() {
        const v=dadosFicha(false)
        abrirFicha(v,"1366x768")
        Api.respostas.venda_cancelar={ok:false,erro:"Diga o motivo do cancelamento."}
        t.cancelar()
        const j=painel(), c=campo(j.contentItem,"Motivo")
        c.confirmado()
        compare(c.erro,"Diga o motivo do cancelamento.")
        Api.respostas.venda_cancelar=ok(dadosFicha(false,{situacao:"cancelada",motivoCancelamento:"Em dobro"}))
        c.texto="Em dobro"; c.editado()
        keyClick(Qt.Key_Return)
        tryCompare(t.v,"situacao","cancelada")
        compare(Api.chamados.filter(i=>i.cmd==="venda_cancelar").pop().dados,
                {id:v.id,motivo:"Em dobro",chaveOperacao:"prova",trabalhoId:"t1"})
        tryVerify(()=>!j.visible)
        verify(!ver(t,i=>i.text==="Cancelar venda" && i.clicked).length)
        t.v=dadosFicha(true)
        Api.respostas.venda_cancelar=ok(dadosFicha(true,{situacao:"cancelado"}))
        t.cancelar()
        campo(painel().contentItem,"Motivo").confirmado()
        compare(Api.chamados.filter(i=>i.cmd==="venda_cancelar").pop().dados.motivo,"")
    }
    function test_sigilo_da_ficha() {
        const v=dadosFicha(false,{comRecebimento:true,parcelas:[{parcela:"1/2",valor:"112,00",pago:"10,00",saldo:"102,00",vencimento:"20/01/2027",situacao:"aberta"}],
            cheques:["nº 12 · Bom para 01/02/2027 · R$ 220,00"],observacoes:"Entrada de R$ 100,00"})
        abrirFicha(v,"400x800",true)
        Tema.oculto=true
        for(const id of ["itens","total"]) {
            aba(id)
            verify(!textos(t).some(x=>/\d+,\d\d/.test(x.text)),id)
        }
        Tema.oculto=false
        verify(textos(t).some(x=>x.text.includes("102,00")))
        verify(textos(t).some(x=>x.text.includes("220,00")))
        inteiro(findChild(t,"resumoRolagem"))
        t.cancelar()
        const j=painel()
        verify(!ver(j.contentItem,i=>i.rotulo==="Motivo").length)
        botao(j.contentItem,"Ir para Receber").clicked()
        tryVerify(()=>Api.chamados.some(c=>c.cmd==="receber_cliente" && c.dados.id==="c1"))
        verify(!Api.chamados.some(c=>c.cmd==="venda_cancelar"))
    }
    function test_venda_ate_o_fim() {
        Api.respostas.venda_concluir=ok({id:"v8",numero:1842,total:"332,00",troco:"0,00",parcelas:[],pagamentos:[{nome:"Dinheiro"}]})
        const b=venda("1366x768",true)
        keyClick(Qt.Key_F2)
        const r=painel()
        tryVerify(()=>campo(r.contentItem,"Dinheiro").entrada.activeFocus)
        keyClick(Qt.Key_Return)
        compare(Api.chamados.filter(c=>c.cmd==="venda_concluir").length,0)
        keyClick(Qt.Key_Return)
        tryVerify(()=>t.ultimaVenda?.numero===1842)
        const chamadas=Api.chamados.filter(c=>c.cmd==="venda_concluir")
        compare(chamadas.length,1)
        compare(chamadas[0].dados.pagamentos,[{forma:"dinheiro",valor:"332,00"}])
        compare(t.carrinho.length,0)
        tryVerify(()=>!r.visible)
        const fim=painel()
        tryVerify(()=>botao(fim.contentItem,"Nova venda").activeFocus)
        keyClick(Qt.Key_Return)
        tryVerify(()=>!fim.visible && b.entrada.activeFocus)
    }
"""


# 025: a busca digitada não trava a tela: a resposta dela chega pelo canal.
API = API.replace("function consultar() {}", """function consultar(canal, cmd, dados, depois) {
        if (cmd === "produtos_buscar") Qt.callLater(() => depois(responder(cmd, dados)))
    }""")


def main():
    raiz = Path(sys.argv[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    cena = cortes.cena(CASOS.replace("FOTOS", json.dumps(fotos))).replace('name: "Cortes024"', 'name: "BalcaoDev4"')
    with TemporaryDirectory(prefix="org-vender-") as tmp:
        os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, tmp)
        return bancada.rodar(raiz, cena, api=API, extras=dict(partida_real.TIPOS, Sistema=SISTEMA),
                             casos=["BalcaoDev4::" + c for c in sys.argv[2:]])


if __name__ == "__main__":
    sys.exit(main())
