#!/usr/bin/env python3
# Prova das fichas reais com API em memória e contagem dos pedidos ao núcleo.
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

API = r'''pragma Singleton
import QtQuick
QtObject {
    signal esperaComecou(string texto)
    signal esperaTerminou()
    signal gravou()
    property var guardas: []
    property var concluidos: []
    property bool recusar: false
    property bool recusarGuarda: false
    property var valesTeste: []
    property bool calcularFalta: false
    property var guardadoTeste: null
    property bool caixaVenda: false
    property bool ofertaTeste: false
    property bool empresaTeste: false
    property var pendenciaTeste: null
    property int buscas: 0
    property var cfg: ({})
    property string tipo: "servico"
    property string nome: "AROMATIZANTE CRYSTAL TUTTI FRUTTI 9ML - AUTOFRESH"
    function novaChave() { return "chave" }
    function comChave(d) { return d }
    property bool aceitaBaixa: false
    function gravar(cmd, d, chave) {
        if (aceitaBaixa) return {ok:true, dados:{id:"r", valor:"9,00", troco:"0,00", cliente:"Ana", emAberto:"0,00"}}
        return {ok:false, erro:"Sem resposta"}
    }
    function chamar(cmd, d) {
        const ok = dados => ({ok: true, dados: dados})
        if (cmd === "pessoas_buscar") { buscas++; return ok({itens:[{id:"homonimo",nome:"Ana"}]}) }
        if (cmd === "etiquetas_opcoes")
            return ok({modelo:"33",barras:true,loja:false,ajusteX:0,ajusteY:0,modelos:[{id:"33",colunas:3,linhas:11},{id:"21",colunas:3,linhas:7}]})
        if (cmd === "etiqueta_previa") return ok({produtoId:d.id,nome:"Peça",preco:"10,00",codigo:"1",barras:"1"})
        if (cmd === "receber_calcular")
            return ok({saldo:"10,00",total:"10,00",juros:"0,00",jurosSugerido:"0,00",troco:"0,00",continuaDevendo:"0,00",
                       abates:[],cheques:{valor:"10,00",cheques:[],erro:""}})
        if (cmd === "trabalho_guardar") {
            if (recusarGuarda)
                return {ok:false, erro:"Guarda recusada"}
            guardas.push(JSON.parse(JSON.stringify(d)))
            return ok({id: "auto", resumoSha256: "resumo", guardadoHora: "18:26"})
        }
        if (cmd === "trabalho_concluir") {
            if (recusar)
                return {ok: false, campo: "resumoEsperado"}
            concluidos.push(d.id)
            return ok({})
        }
        if (cmd === "numero_formatar") {
            const formatos = {"14.09":"14,09", "100,00":"100", "28.18":"28,18", "2.50":"2,5",
                              "2,50":"2,5", "14,090":"14,09", "14.090":"14.090,00", "15":"2015", "1,000":"1", "50":"50,00", "10":"10,00", "0,000":"0"}
            if (d.tipo !== "ano" && d.texto === "15") return ok({texto:"15"})
            return ok({texto: formatos[d.texto] || d.texto})
        }
        if (cmd === "preco_calcular" && ["14,09","14.09"].includes(d.custo))
            return ok({lucro:"100", preco:"28,18"})
        if (cmd === "produto_sugestoes")
            return ok({marcas:["VW","GM"], categorias:["A","B"], montadoras:["VW","GM"], modelos:["Gol","Uno"], locais:["A","B"], unidades:["PC","KG"],
                       origens:["Nacional","Importada"], ufs:["SP","RJ"],
                       csosns:[{valor:"102", texto:"102"},{valor:"500",texto:"500"}],
                       cstPis:[{valor:"",texto:"—"},{valor:"01",texto:"01"}], cstIpi:[{valor:"",texto:"—"},{valor:"50",texto:"50"}],
                       exigibilidades:[{valor:"1", texto:"Exigível"},{valor:"2",texto:"Não"}]})
        if (cmd === "produto_abrir" || cmd === "produto_novo")
            return ok({id:d ? d.id : "", tipo:tipo, nome:d ? nome : "", codigo:"6625", codigoAviso:"", marca:"", unidade:"PC",
                       codigoBarras:"", codigoOriginal:"", categoria:"", ativo:true, verCustos:true, custo:"14,09",
                       precos:[{tabela:1, nome:"Revenda", preco:"28,18", lucro:"100"}], estoqueInicial:"",
                       estoqueMinimo:"", local:"", ncm:"", cest:"", origem:0, csosn:"102", monofasico:false,
                       anpCodigo:"", anpDescricao:"", variacao:"", precoAberto:false, ofertaPreco:ofertaTeste ? "30,00" : "", ofertaAte:"",
                       fiscal:{issAliquota:"2,5"}, peso:"", descontoMaximo:"", comissao:"", observacoes:"",
                       aplicacoes:[], equivalentes:[], fornecedores:[{fornecedorId:"X", fornecedor:"Loja", codigo:"01", fator:"1"}]})
        if (cmd === "sync_ler")
            return ok({ligado:false, enderecos:"", interfaces:"", interfacesIgnoradas:[], pares:[], tarefasComFalha:[]})
        if (cmd === "config_ler")
            return ok(Object.assign({loja:"Loja", caixa:"Caixa", cnpj:"", endereco:"", telefone:"", imprimirDireto:false, imprimirLocal:false,
                       crediarioMulta:"2,5", crediarioJuros:"", crediarioCarencia:"0", orcamentoValidade:"30",
                       rodapeVenda:"", rodapeOrcamento:"", rodapeOs:"", uf:"", ufs:["SP"], verLucro:true,
                       tabelas:[{numero:1, nome:"Revenda", lucroPadrao:"100"}], dispositivo:"", dados:""},cfg))
        if (cmd === "gerente_ler" || cmd === "gerente_salvar")
            return ok({usuarios:[{id:"u", nome:"Ana", gerente:true}], acoes:[{id:"a", nome:"Limitar", soGerente:true}]})
        if (cmd === "pessoa_abrir")
            return ok({id:d.id, nome:"Ana", cliente:d.id === "cliente", fornecedor:d.id === "fornecedor", tipo:empresaTeste ? "J" : "F",
                       ativo:true, codigo:"1", codigoAviso:"", historico:[], fantasia:"", documento:"", ie:"", telefone:"", celular:"", email:"", cep:"",
                       logradouro:"", numero:"", complemento:"", bairro:"", municipio:"", municipioIbge:"", uf:"SP",
                       limiteCredito:"50,00", diaVencimento:"", observacoes:"", veiculos:[]})
        if (cmd === "mecanicos")
            return ok([{id:"u", nome:"Ana"}])
        if (cmd === "os_abrir")
            return ok({id:d.id, situacao:"orcamento", atrasada:false, historico:[], numero:"12", clienteId:"c", cliente:"Ana", telefone:"",
                       placa:"ABC1234", veiculo:"Fiat", km:"", defeito:"", diagnostico:"", observacoes:"",
                       previsao:"", descontoTexto:"10%", mecanicoId:"u", calculo:{itens:[], total:"0,00"}})
        if (cmd === "compra_atualizar")
            return ok(Object.assign({},chamar("compra_abrir",{id:d.id}).dados,d))
        if (cmd === "compra_abrir")
            return ok({id:d.id, situacao:"rascunho", numero:"1", fornecedor:"ABC", fornecedorDocumento:"", fornecedorCidade:"", natureza:"",
                       totalProdutos:"", frete:"", ipi:"", icmsSt:"", desconto:"", total:"", itens:[{id:"i",acao:"",peca:null,fator:"1",motivoPendencia:""}], duplicatas:[],
                       freteExtra:"10,00", observacoes:"Entrega", atualizarPrecos:true, gerarPagar:false,
                       assinaturaTexto:"", autorizacaoTexto:"", avisoDestinatario:"", chave:"", pendentes:0})
        if (cmd === "devolucao_venda")
            return ok({numero:"1", situacao:"concluida", crediarioAberto:"0,00", itens:[]})
        if (cmd === "devolucao_calcular")
            return ok(null)
        if (cmd === "os_para_venda")
            return ok({osId:"o", numero:2, clienteId:"c", clienteNome:"Ana", desconto:"",
                       itens:[{produtoId:"p", preco:"10,00", quantidade:"1", desconto:""}]})
        if (cmd === "vales_abertos")
            return ok(valesTeste)
        if (cmd === "trabalho_abrir" && guardadoTeste)
            return ok({estado: guardadoTeste, resumo: {id: "auto", resumoSha256: "outro"}})
        if (cmd === "formas_pagamento")
            return ok([{forma:"dinheiro",nome:"Dinheiro",disponivel:true},{forma:"pix",nome:"Pix",disponivel:true},
                       {forma:"cheque",nome:"Cheque",disponivel:true},{forma:"crediario",nome:"Crediário",disponivel:true}])
        if (cmd === "caixa_estado" && caixaVenda)
            return ok({aberto:true})
        if (cmd === "venda_calcular")
        {
            const pago = (d.pagamentos || []).reduce((t, p) => t + Math.round(parseFloat(String(p.valor).replace(",", ".")) * 100 || 0), 0)
            const falta = calcularFalta ? (Math.max(0, 1000 - pago) / 100).toFixed(2).replace(".", ",") : undefined
            return ok({itens:[], total:"10,00", cliente:"Ana", erroDesconto:"", erroEncomenda:"", falta: falta})
        }
        if (cmd === "xml_triagem")
            return ok({itens:pendenciaTeste ? [{id:pendenciaTeste.pendenciaId, destino:"nova"}] : [], porFornecedor:{},
                       contagem:{novas:1, escolhas:0, certezas:0, gerente:0}, impressao:"i"})
        if (cmd === "xml_pendencias_listar")
            return ok(pendenciaTeste ? [{id:pendenciaTeste.pendenciaId, descricao:pendenciaTeste.noXml, fornecedorDocumento:""}] : [])
        if (cmd === "xml_pendencias_pagina")
            return ok({itens:pendenciaTeste ? [pendenciaTeste] : []})
        if (cmd === "receber_cliente")
            return ok({clienteId:d.id, nome:"Ana", telefone:"", documento:"", parcelas:[], recebimentos:[],
                       situacao:{limite:0, vencido:"0,00", emAberto:"1,00"}})
        return {ok:false, erro:"Sem resposta de teste"}
    }
}
'''
CENA = r'''import QtQuick
import QtTest
import QtQuick.Controls.Basic
import rustinho

Item {
    ApplicationWindow {
        id: janela
        width: 1460
        height: 920
        visible: true
        property var estado: ({usuario:{id:"u", gerente:true}})
        property int voltas: 0
        property int perguntas: 0
        property var anotar
        property var outro
        property var descartar
        // O "Ver o registro" é o do Main (oferecerReferencia, extraído pela `cena`); aqui a resposta é sempre sim.
        property bool fechandoParaGuia: false
        property var guiaAtiva: null
        property var voltaDaGuia
        readonly property var dialogo: ({ perguntar: (t, m, b, acao) => acao() })
        function guiar(campo, erro, aoVoltar) { voltaDaGuia = aoVoltar; return true }
        property var lote
        function chamarGerenteDemorado(cmd, dados) { lote = { cmd: cmd, dados: dados } }
        property var janelinhasAbertas: []
        function registrarJanelinha(p, aberta) {
            const l = janelinhasAbertas.filter(x => x !== p)
            if (aberta) l.push(p)
            janelinhasAbertas = l
        }
        function confirmarComOutro(t, m, d, fd, o, fo) { perguntas++; outro = o; descartar = fd; anotar = fo }
        function retornar() { (pilha.currentItem || pagina.item).aoEsc() }
        function voltar() { voltas++ }
        function confirmar() { perguntas++ }
        function confirmarDescarteOuAnotar(t, m, d, a) { perguntas++; descartar = d; anotar = a }
        function reavaliarValidacaoProgressiva() {}
        function encerrarValidacaoProgressiva() {}
        function iniciarValidacaoProgressiva() { return false }
        function chamarGerente(cmd, dados, fim) {
            if (cmd === "config_salvar") { Api.cfg=dados; fim({ok:true,dados:{}}); return }
            if (cmd === "produto_salvar")
                fim({ok:true, dados:Object.assign(Api.chamar("produto_abrir",{id:"salva"}).dados, {nome:dados.nome})})
        }
        property var avisos: []
        function avisar(m) { avisos.push(m) }
        property int perguntasManter: 0
        function confirmarComManter(t, m, b, acao) { perguntasManter++; acao() }
        function mesclarRascunho(base, anotada) { return {ficha:anotada, conflitos:[]} }
        function rolarSuave() {}
        function atualizarEstado() {}
        function podeGerente(acao) { return ["configuracoes","gerente"].includes(acao) }

        StackView { id: pilha; anchors.fill: parent; visible: depth > 0 }
        Loader { id: pagina; anchors.fill: parent }
    }

    TestCase {
        name: "Alteracoes019"
        when: windowShown
        function initTestCase() {
            verify(ServicosDaTela.registrar(janela))
            Tema.oculto = false
            Tema.largura = janela.width
            Tema.altura = janela.height
        }
        function cleanupTestCase() { ServicosDaTela.desregistrar(janela) }
        function abrir(nome, props) {
            pagina.source = ""
            janela.voltas = janela.perguntas = 0
            janela.anotar = janela.descartar = janela.outro = null
            Api.guardas = []
            Api.concluidos = []
            Api.recusar = false
            pagina.setSource("rustinho/Tela" + nome + ".qml", props || {})
            compare(pagina.status, Loader.Ready)
            wait(40)
            compare(janela.voltas, 0)
            return pagina.item
        }
        function init() {
            Api.guardas=[]; Api.concluidos=[]; Api.recusar=false
            janela.perguntas = janela.voltas = 0
            janela.anotar = janela.descartar = janela.outro = janela.lote = janela.voltaDaGuia = null
            janela.perguntasManter = 0
            Api.recusarGuarda = false; Api.calcularFalta = false; Api.pendenciaTeste = null
        }
        function cleanup() { Api.aceitaBaixa=false; Api.caixaVenda=false; Api.ofertaTeste=false; Api.empresaTeste=false; Api.cfg=({}); pilha.clear(StackView.Immediate); pagina.source = ""; wait(1) }
        function procurar(i, predicado) {
            if (predicado(i))
                return i
            for (const f of i.children) {
                const c = procurar(f, predicado)
                if (c)
                    return c
            }
            return null
        }
        function campo(rotulo) {
            const c = procurar(pagina.item, i => i.rotulo === rotulo && i.texto !== undefined)
            verify(!!c, rotulo)
            return c
        }
        function editar(c, valor) { c.texto = valor; c.editado() }
        function seta(suja) {
            const s = findChild(pilha.currentItem || pagina.item, "setaDeRetorno")
            verify(!!s && s.visible)
            mouseClick(s)
            compare(janela.perguntas, suja ? 1 : 0, "pergunta ao voltar")
            compare(janela.voltas, suja ? 0 : 1, "saída pela seta")
        }
        function pilula(tipo) {
            const p = procurar(pagina.item, i => i.modelData && i.modelData.id === tipo && i.ativa !== undefined)
            verify(!!p && p.visible)
            mouseClick(p)
            compare(pagina.item.tipo, tipo)
        }
        function estado(suja) {
            compare(pagina.item.alterado, suja, "estado")
            const aviso = procurar(pagina.item, i => i.text === "Não salvo")
            verify(!!aviso)
            compare(aviso.visible, suja, "Não salvo")
        }
        function test_peca_data() {
            const casos = []
            for (const tema of ["dely","dely_noite","cerejeira","cerejeira_noite"])
                for (const tipo of ["produto","servico"])
                    for (const acao of ["abrir","ativa","redigitar","mudar","desfazer","retomada"])
                        casos.push({tag: tema+"-"+tipo+"-"+acao, tema:tema, tipo:tipo, acao:acao})
            return casos
        }
        function test_peca(d) {
            Tema.tema = d.tema
            Api.tipo = d.tipo
            const props = {produtoId:"p"}
            if (d.acao === "retomada")
                props.rascunhoRecuperado = {resumo:{id:"anterior"}, estado:{ficha:{nome:Api.nome}, mostrarOutros:true}}
            const t = abrir("Peca", props)
            compare(t.tipo, d.tipo)
            const c = campo(d.tipo === "produto" ? "Nome da peça" : "Nome do serviço")
            compare(c.texto, Api.nome)
            if (d.acao === "ativa" || d.acao === "retomada")
                pilula(d.tipo)
            if (d.acao === "redigitar") {
                janela.requestActivate()
                tryCompare(janela, "active", true)
                c.entrada.forceActiveFocus()
                tryCompare(c.entrada, "activeFocus", true)
                c.entrada.selectAll()
                keyClick(Qt.Key_Delete)
                compare(c.texto, "")
                estado(true)
                for (const letra of Api.nome)
                    keyClick(letra)
                compare(c.texto, Api.nome)
            }
            if (d.acao === "mudar" || d.acao === "desfazer") {
                pilula(d.tipo === "produto" ? "servico" : "produto")
                estado(true)
                if (d.acao === "desfazer")
                    pilula(d.tipo)
            }
            if (d.acao === "mudar")
                tryCompare(t, "rascunhoId", "auto", 5000)
            else if (d.acao === "ativa")
                wait(710)
            else
                t.guardarRascunhoAgora()
            const suja = d.acao === "mudar"
            seta(suja)
            estado(suja)
            compare(Api.guardas.length, suja ? 1 : 0, "autossalvamento")
            if (suja) {
                compare(Api.guardas[0].estado.ficha.tipo, t.tipo)
                verify(t.rascunhoStatus.includes("18:26"))
                verify(janela.anotar())
                compare(Api.guardas[1].anotar, true)
            }
        }
        function test_volta_apos_guarda() {
            Api.tipo = "servico"
            const t = abrir("Peca",{produtoId:"p"})
            const c = campo("Nome do serviço")
            editar(c,"Alterado")
            tryCompare(t,"rascunhoId","auto")
            editar(c,Api.nome)
            seta(false)
            estado(false)
            compare(t.rascunhoId,"")
            compare(t.rascunhoStatus,"")
            compare(Api.concluidos,["auto"])
            compare(Api.guardas.length,1)
        }
        function test_numeros_e_caixas() {
            Api.tipo = "servico"
            const t = abrir("Peca",{produtoId:"p"})
            editar(campo("Custo"),"14.09")
            editar(campo("ISS"),"2.50")
            editar(campo("% sobre o custo"),"100,00")
            editar(campo("Preço de revenda"),"28.18")
            estado(false)
            const oferta = procurar(t, i => i.text === "Em oferta" && i.checked !== undefined)
            oferta.click()
            estado(true)
            t.guardarRascunhoAgora()
            const rec = Api.guardas[0]
            oferta.click()
            estado(false)
            const outra = abrir("Peca",{produtoId:"p",rascunhoRecuperado:{estado:rec.estado,resumo:{id:"auto"}}})
            estado(true)
            verify(procurar(outra, i => i.text === "Em oferta" && i.checked === true) !== null)
            editar(campo("Custo"),"14,x")
            estado(true)
        }
        function test_cadastros_data() { return [{tag:"cliente"},{tag:"fornecedor"}] }
        function test_cadastros(d) {
            const t = abrir("Pessoa",{pessoaId:d.tag,papel:d.tag})
            const c = campo("Nome")
            editar(c,"")
            estado(true)
            t.guardarRascunhoAgora()
            compare(Api.guardas[0].estado.ficha.nome,"")
            editar(c,"Ana")
            estado(false)
            seta(false)
            compare(Api.concluidos,["auto"])
        }
        function test_os_data() { return [{tag:"nova"},{tag:"gravada"}] }
        function test_os(d) {
            const t = abrir("Ordem",{osId:d.tag === "nova" ? "" : "o"})
            estado(false)
            t.addServico("Troca")
            estado(true)
            t.guardarRascunhoAgora()
            compare(Api.guardas[0].estado.entrada.itens.length,1)
            t.tirar(0)
            estado(false)
            seta(false)
            compare(Api.concluidos,["auto"])
        }
        function test_config() {
            const t = abrir("Configuracoes")
            const c = campo("Nome deste computador")
            editar(c,"Novo")
            estado(true)
            t.salvarGerente()
            estado(true)
            editar(c,"Caixa")
            estado(false)
            const g = procurar(t, i => i.text === "Limitar" && i.checked !== undefined)
            t.secao = "gerente"
            g.click()
            estado(true)
            g.click()
            estado(false)
            t.secao = "vendas"
            const lucro = findChild(t,"campoLucroTabela")
            editar(lucro,"50")
            estado(true)
            editar(lucro,"100,00")
            estado(false)
            t.secao = "caixas"
            const sync = findChild(t,"syncLigado")
            sync.click()
            estado(true)
            sync.click()
            estado(false)
            t.secao = "receber"
            editar(campo("Multa (uma vez)"),"2,50")
            estado(false)
            seta(false)
        }
        function test_retomada_fornecedor() {
            Api.tipo = "produto"
            const t = abrir("Peca",{produtoId:"p"})
            const c = procurar(t, i => i.dica === "Código" && i.texto === "01")
            verify(!!c)
            editar(c,"001")
            estado(true)
            t.guardarRascunhoAgora()
            const rec = Api.guardas[0]
            const p = abrir("Peca",{produtoId:"p",rascunhoRecuperado:{estado:rec.estado,resumo:{id:"auto"}}})
            estado(true)
            compare(p.coletar().codigosFornecedor[0].codigo,"001")
            const campoNovo = procurar(p, i => i.dica === "Código" && i.texto === "001")
            editar(campoNovo,"01")
            estado(false)
        }
        function test_evento_sem_mudanca() {
            Api.tipo = "servico"
            const t = abrir("Peca",{produtoId:"p"})
            campo("Nome do serviço").editado()
            pilula("servico")
            wait(710)
            estado(false)
            seta(false)
            compare(Api.guardas.length,0)
        }
        function test_nova_e_salva() {
            Api.tipo = "produto"
            const t = abrir("Peca")
            estado(false)
            const c = campo("Nome da peça")
            editar(c,"Peça")
            estado(true)
            editar(c,"")
            estado(false)
            editar(c,"Peça")
            t.salvar()
            compare(t.produtoId,"salva")
            estado(false)
            editar(c,"Outro")
            estado(true)
            editar(c,"Peça")
            estado(false)
            seta(false)
        }
        function test_recusa_retirada() {
            Api.tipo = "produto"
            const t = abrir("Peca",{produtoId:"p"})
            const c = campo("Nome da peça")
            editar(c,"Alterado")
            t.guardarRascunhoAgora()
            Api.recusar = true
            editar(c,Api.nome)
            compare(t.rascunhoId,"auto")
            verify(t.rascunhoFalhou)
            Api.recusar = false
            t.guardarRascunhoAgora()
            compare(t.rascunhoId,"")
            compare(Api.concluidos,["auto"])
        }
        function test_os_cliente() {
            const t = abrir("Ordem",{osId:"o"})
            const c = campo("Cliente (cadastrado)")
            editar(c,"Bia")
            estado(true)
            editar(c,"Ana")
            compare(t.entrada().clienteId,"c")
            estado(false)
            editar(campo("Desconto"),"10,00 %")
            estado(false)
            editar(campo("Desconto"),"10,00")
            estado(true)
            seta(true)
        }
        function test_caixa() {
            const t = abrir("Caixa")
            t.estado = {aberto:true, caixa:"Caixa", historico:[], resumo:{sessao:{id:"s", abertoPor:"Ana",
                        abertoEm:"2026-12-19T10:00:00"}, porForma:[], recebidoPorForma:[], porUsuario:[], movimentos:[]}}
            const botao = procurar(t,i => i.text === "Fechar caixa" && i.clicked !== undefined)
            verify(!!botao)
            botao.clicked()
            const contado = procurar(t.Overlay.overlay,i => i.rotulo === "Dinheiro contado")
            verify(!!contado)
            contado.texto = "50"
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,1)
            contado.texto = ""
            t.aoEsc()
            compare(janela.voltas,1)
            compare(Api.concluidos,["auto"])
        }
        function test_devolucao() {
            const t = abrir("Devolucao",{vendaId:"v"})
            compare(t.alterado,false)
            t.mudar("i","defeito",true)
            compare(t.alterado,true)
            t.mudar("i","defeito",false)
            t.mudar("i","quantidade","0,000")
            compare(t.alterado,false)
            t.destino = "dinheiro"
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,1)
            t.destino = "vale"
            seta(false)
            compare(Api.concluidos,["auto"])
        }
        function test_etiquetas() {
            const t = abrir("Etiquetas")
            verify(!t.alterado)
            t.comLoja = !t.comLoja
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,1)
            t.comLoja = !t.comLoja
            seta(false)
            compare(Api.concluidos,["auto"])
        }
        function test_xml() {
            const t = abrir("PendenciasXml")
            t.pagina = "novas"
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,0)
            t.alternar("1")
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,1)
            t.alternar("1")
            t.guardarRascunhoAgora()
            compare(Api.concluidos,["auto"])
        }
        function test_venda_de_os() {
            janela.perguntas = janela.voltas = 0
            Api.guardas = []
            Api.concluidos = []
            const t = pilha.push("rustinho/TelaVender.qml", {osId:"o"}, StackView.Immediate)
            tryCompare(t,"osCarregada","o")
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,0)
            t.mudarItem(0,"quantidade","2")
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,1)
            t.mudarItem(0,"quantidade","1,000")
            seta(false)
            compare(Api.concluidos,["auto"])
            verify(t.guardarRascunhoAgora(true))
            compare(Api.guardas.length,2)
        }
        function test_receber() {
            const t = abrir("Receber")
            t.abrirCliente("c")
            t.abrirPagamento()
            tryVerify(() => t.coletarRetrato().pagarAberto)
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,0)
            t.marcar("p",true)
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,1)
            t.marcar("p",false)
            verify(!t.temRascunhoSignificativo())
        }


        // ---- revisão independente: descarte/volta ao original da dívida com o cliente aberto ----
        function rev_abrirDivida() {
            const t = abrir("Receber")
            t.abrirCliente("c")
            const botoes = []
            walk(t, i => { if (i.text === "Lançar dívida" && typeof i.clicked === "function") botoes.push(i) })
            botoes[botoes.length - 1].clicked()
            tryVerify(() => t.coletarRetrato().lancarAberto)
            return t
        }
        function test_zrev_descartar_divida_do_cliente() {
            const t = rev_abrirDivida()
            editar(localizar("Do que é", t.Overlay.overlay), "Freio")
            t.guardarRascunhoAgora()
            compare(Api.guardas.length, 1)
            voltarDoPopup(t)
            compare(janela.perguntas, 1)
            janela.descartar()
            wait(900)
            console.log("REV descartar: guardas=" + Api.guardas.length + " concluidos=" + JSON.stringify(Api.concluidos)
                        + " ultimo=" + JSON.stringify(Api.guardas[Api.guardas.length - 1].estado)
                        + " titulo=" + Api.guardas[Api.guardas.length - 1].titulo)
            compare(Api.concluidos, ["auto"], "Descartar retira o rascunho")
            compare(Api.guardas.length, 1, "Descartar não regrava")
        }
        function test_zrev_voltar_ao_original_e_fechar() {
            const t = rev_abrirDivida()
            const c = localizar("Do que é", t.Overlay.overlay)
            const antes = c.texto
            editar(c, "Freio")
            t.guardarRascunhoAgora()
            compare(Api.guardas.length, 1)
            editar(c, antes)
            voltarDoPopup(t)
            compare(janela.perguntas, 0)
            wait(900)
            console.log("REV original: guardas=" + Api.guardas.length + " concluidos=" + JSON.stringify(Api.concluidos))
            compare(Api.concluidos, ["auto"], "voltou ao original: o rascunho sai")
            compare(Api.guardas.length, 1)
        }

        // ---- volta 2 da junção: cada caminho de fechamento das janelinhas do Receber ----
        function r2_janelinha(titulo) {
            const l = janela.janelinhasAbertas.filter(p => p.titulo === titulo || (titulo === "pagar" && p.titulo.indexOf("Receber de") === 0))
            return l.length ? l[l.length - 1] : null
        }
        function r2_divida(comCliente) {
            const t = abrir("Receber")
            if (comCliente)
                t.abrirCliente("c")
            const botoes = []
            walk(t, i => { if (i.text === "Lançar dívida" && typeof i.clicked === "function") botoes.push(i) })
            botoes[botoes.length - 1].clicked()
            tryVerify(() => t.coletarRetrato().lancarAberto)
            editar(localizar("Do que é", t.Overlay.overlay), "Freio")
            wait(700)
            compare(Api.guardas.length, 1, "a pausa guardou")
            return t
        }
        function r2_pagamento() {
            const t = abrir("Receber")
            t.abrirCliente("c")
            t.abrirPagamento()
            tryVerify(() => t.coletarRetrato().pagarAberto)
            wait(700)
            editar(localizar("Desconto", t.Overlay.overlay), "1,00")
            wait(700)
            compare(Api.guardas.length, 1, "a pausa guardou")
            return t
        }
        function test_r2_anotar_data() {
            return [{tag:"divida-sem-cliente", tipo:"divida", cliente:false},
                    {tag:"divida-com-cliente", tipo:"divida", cliente:true},
                    {tag:"receber-tudo-desconto", tipo:"pagar"}]
        }
        function test_r2_anotar(d) {
            const t = d.tipo === "divida" ? r2_divida(d.cliente) : r2_pagamento()
            voltarDoPopup(t)
            compare(janela.perguntas, 1)
            verify(janela.anotar())
            const r = Api.guardas[Api.guardas.length - 1]
            compare(r.anotar, true)
            wait(900)
            compare(Api.concluidos, [], "o Anotar nunca retira o rascunho")
            compare(t.rascunhoId, "auto")
            compare(Api.guardas[Api.guardas.length - 1], r, "nada regravou por cima do anotado")
            verify(d.tipo === "divida" ? !!r.estado.lancar.descricao : r.estado.pagar.desconto === "1,00")
        }
        function test_r2_ver_o_registro_data() {
            return [{tag:"pagar", tipo:"pagar"}, {tag:"divida-sem-cliente", tipo:"divida", cliente:false},
                    {tag:"divida-com-cliente", tipo:"divida", cliente:true}]
        }
        function test_r2_ver_o_registro(d) {
            const t = d.tipo === "divida" ? r2_divida(d.cliente) : r2_pagamento()
            const p = r2_janelinha(d.tipo === "divida" ? "Lançar dívida" : "pagar")
            verify(!!p)
            const chave = p.chave
            verify(chave !== "")
            const n = Api.guardas.length
            verify(janela.oferecerReferencia({ok:false, campo:"requisito:caixas.referencia|x", erro:"Falta decidir."}, p))
            tryVerify(() => !p.opened)
            wait(900)
            // durante a guia: F11/troca de usuário (guardarRascunhosDaPilha chama guardarRascunhoAgora de cada tela)
            // guardam o que estava na janelinha, sem retirar nada
            verify(t.guardarRascunhoAgora())
            compare(Api.guardas.length, n + 1)
            const g = Api.guardas[Api.guardas.length - 1]
            verify(d.tipo === "divida" ? g.estado.lancarAberto && g.estado.lancar.descricao === "Freio"
                                       : g.estado.pagarAberto && g.estado.pagar.desconto === "1,00", JSON.stringify(g.estado))
            janela.voltaDaGuia(true)
            tryVerify(() => p.opened)
            wait(900)
            compare(Api.concluidos, [], "a guia não retira o rascunho")
            compare(p.chave, chave, "a chave continua")
            compare(t.rascunhoId, "auto")
            verify(t.temRascunhoSignificativo(), "o preenchimento continua alterado depois da volta")
            compare(p.pausadaPelaGuia, false, "reabriu: a pausa acabou")
            voltarDoPopup(t)
            compare(janela.perguntas, 1, "depois da volta, a seta pergunta como sempre")
            janela.descartar()
            tryVerify(() => !p.opened)
            compare(p.emUso, false, "fechada pela pessoa, não fica em uso")
        }
        function test_r2_f11_troca_de_usuario_data() {
            return [{tag:"pagar-desfeito", tipo:"pagar", desfazer:true}, {tag:"pagar", tipo:"pagar", desfazer:false},
                    {tag:"divida-desfeita", tipo:"divida", desfazer:true}, {tag:"divida", tipo:"divida", desfazer:false}]
        }
        function test_r2_f11_troca_de_usuario(d) {
            const t = d.tipo === "divida" ? r2_divida(false) : r2_pagamento()
            if (d.desfazer)
                editar(localizar(d.tipo === "divida" ? "Do que é" : "Desconto", t.Overlay.overlay), "")
            // o que o F11 e a troca de usuário chamam em cada tela da pilha (guardarRascunhosDaPilha), antes da pausa
            verify(t.guardarRascunhoAgora())
            if (d.desfazer) {
                // volta 3: a pessoa desfez tudo antes da pausa; o desfazer dela retira (nada do apagado fica guardado)
                compare(Api.concluidos, ["auto"], "o desfeito não fica no rascunho")
                compare(t.rascunhoId, "")
                compare(Api.guardas.length, 1, "o valor apagado não se regrava")
            } else {
                compare(Api.concluidos, [], "o F11 e a troca de usuário nunca retiram o rascunho")
                compare(Api.guardas.length, 2)
                compare(t.rascunhoId, "auto")
            }
            wait(900)
            compare(Api.concluidos, d.desfazer ? ["auto"] : [])
        }

        // ---- volta 3 da junção: gravação pendente e os demais caminhos de fechamento ----
        function r3_ultimo() { return Api.guardas[Api.guardas.length - 1].estado }
        function r3_lancar(t) {
            const botoes = []
            walk(t, i => { if (i.text === "Lançar dívida" && typeof i.clicked === "function") botoes.push(i) })
            botoes[botoes.length - 1].clicked()
            tryVerify(() => t.coletarRetrato().lancarAberto)
        }
        function test_r3_fechar_sem_alteracao_grava_o_pendente_data() {
            return [{tag:"desconto-desfeito-com-parcela"}, {tag:"desmarca-abre-pagamento-fecha"},
                    {tag:"marca-abre-receber-fecha"}, {tag:"marca-abre-lancar-fecha"}]
        }
        function test_r3_fechar_sem_alteracao_grava_o_pendente(d) {
            const t = abrir("Receber")
            t.abrirCliente("c")
            let marcadasEsperadas = ["p"]
            if (d.tag === "desconto-desfeito-com-parcela") {
                t.marcar("p", true); wait(700)
                t.abrirPagamento(); tryVerify(() => t.coletarRetrato().pagarAberto); wait(700)
                editar(localizar("Desconto", t.Overlay.overlay), "1,00"); wait(700)
                compare(r3_ultimo().pagar.desconto, "1,00")
                editar(localizar("Desconto", t.Overlay.overlay), "")
            } else if (d.tag === "desmarca-abre-pagamento-fecha") {
                t.marcar("p", true); wait(700)
                t.marcar("p", false)
                t.abrirPagamento(); tryVerify(() => t.coletarRetrato().pagarAberto)
                marcadasEsperadas = []
            } else if (d.tag === "marca-abre-receber-fecha") {
                t.marcar("p", true)
                t.abrirPagamento(); tryVerify(() => t.coletarRetrato().pagarAberto)
            } else {
                t.marcar("p", true)
                r3_lancar(t)
            }
            // fecha pela seta antes dos 600 ms
            voltarDoPopup(t)
            compare(janela.perguntas, 0)
            wait(900)
            verify(Api.guardas.length > 0, "a gravação pendente não se perde")
            const e = r3_ultimo()
            compare(e.marcadas, marcadasEsperadas, JSON.stringify(e))
            verify(!e.pagarAberto && !e.lancarAberto, JSON.stringify(e))
            compare(Api.concluidos, [])
            compare(t.rascunhoId, "auto")
        }
        function test_r3_fechar_o_programa_com_a_janelinha_aberta_data() {
            return [{tag:"pagar", tipo:"pagar", desfazer:false}, {tag:"pagar-desfeito", tipo:"pagar", desfazer:true},
                    {tag:"divida", tipo:"divida", desfazer:false}, {tag:"divida-desfeita", tipo:"divida", desfazer:true}]
        }
        function test_r3_fechar_o_programa_com_a_janelinha_aberta(d) {
            // a tela vai na pilha, como no programa: guardarRascunhosDaPilha percorre a pilha
            pagina.source = ""
            const t = pilha.push("rustinho/TelaReceber.qml", {}, StackView.Immediate)
            wait(40)
            if (d.tipo === "divida") {
                r3_lancar(t)
                editar(localizar("Do que é", t.Overlay.overlay), "Freio")
            } else {
                t.abrirCliente("c")
                t.abrirPagamento(); tryVerify(() => t.coletarRetrato().pagarAberto); wait(700)
                editar(localizar("Desconto", t.Overlay.overlay), "1,00")
            }
            wait(700)
            compare(Api.guardas.length, 1, "a pausa guardou")
            const campo = localizar(d.tipo === "divida" ? "Do que é" : "Desconto", t.Overlay.overlay)
            editar(campo, d.desfazer ? "" : (d.tipo === "divida" ? "Freio dianteiro" : "2,00"))
            // o X do programa e a troca de usuário: guardarRascunhosDaPilha, antes da pausa
            verify(janela.guardarRascunhosDaPilha(), "sem falha a avisar")
            if (d.desfazer) {
                compare(Api.concluidos, ["auto"], "o apagado não fica guardado")
                compare(Api.guardas.length, 1)
            } else {
                compare(Api.concluidos, [])
                compare(Api.guardas.length, 2)
                const e = r3_ultimo()
                verify(d.tipo === "divida" ? e.lancarAberto && e.lancar.descricao === "Freio dianteiro"
                                           : e.pagarAberto && e.pagar.desconto === "2,00", JSON.stringify(e))
            }
        }
        function test_r3_concluido_data() {
            return [{tag:"receber", tipo:"pagar"}, {tag:"lancar-com-cliente", tipo:"divida", cliente:true},
                    {tag:"lancar-sem-cliente", tipo:"divida", cliente:false}]
        }
        function test_r3_concluido(d) {
            const t = d.tipo === "divida" ? r2_divida(d.cliente) : r2_pagamento()
            const p = r2_janelinha(d.tipo === "divida" ? "Lançar dívida" : "pagar")
            verify(!!p)
            Api.aceitaBaixa = true
            if (d.tipo === "divida") p.salvar(); else p.concluir()
            Api.aceitaBaixa = false
            tryVerify(() => !p.opened)
            wait(900)
            compare(Api.concluidos, ["auto"], "concluído: o rascunho sai")
            compare(t.rascunhoId, "")
            compare(Api.guardas.length, 1, "nada se regrava depois de concluir")
        }
        function test_r2_desfazer_com_a_janelinha_aberta() {
            // item 3 do parecer: desfazer tudo retira o rascunho (ação da pessoa), mas a chave continua com a janela aberta
            const t = r2_pagamento()
            const p = r2_janelinha("pagar")
            const chave = p.chave
            editar(localizar("Desconto", t.Overlay.overlay), "")
            wait(900)
            compare(Api.concluidos, ["auto"], "a pessoa desfez tudo: o rascunho sai")
            verify(p.opened)
            compare(p.chave, chave, "a chave não se apaga com a janelinha aberta")
        }
        function test_r2_abrir_e_fechar_sem_mexer_mantem_o_retrato_vazio() {
            const t = abrir("Receber")
            t.abrirCliente("c")
            t.marcar("p", true)
            wait(700)
            t.marcar("p", false)
            wait(700)
            compare(Api.guardas.length, 2, "2.3.B: o retrato vazio se guarda")
            t.abrirPagamento()
            tryVerify(() => t.coletarRetrato().pagarAberto)
            wait(700)
            voltarDoPopup(t)
            compare(janela.perguntas, 0)
            wait(900)
            compare(Api.concluidos, [], "abrir e fechar sem mexer não apaga")
            compare(t.rascunhoId, "auto")
        }
        function test_r2_descartar_pagamento() {
            const t = r2_pagamento()
            voltarDoPopup(t)
            compare(janela.perguntas, 1)
            janela.descartar()
            wait(900)
            compare(Api.concluidos, ["auto"], "o Descartar retira")
            compare(Api.guardas.length, 1)
        }

        function walk(i, f) { f(i); for (const c of i.children) walk(c, f) }
        function localizar(nome, raiz) {
            return procurar(raiz || pagina.item, i =>
                (i.rotulo === nome || i.dica === nome || i.objectName === nome || i.text === nome)
                && (i.texto !== undefined || i.checked !== undefined || i.indice !== undefined))
        }
        function test_campo_data() {
            const grupos = [
                ["Peca","produto",["Nome da peça","Código interno","Código de barras","Código original / fabricante",
                    "Marca","Unidade","Categoria","Tamanho ou cor deste","Peça ativa (aparece na busca e na venda)",
                    "Peso","Desconto máximo","Comissão do vendedor","Observações","Custo","% sobre o custo",
                    "Preço de revenda","Em oferta","Preço da oferta","Até o dia","Preço digitado na hora da venda",
                    "Estoque inicial","Estoque mínimo","Local na prateleira","Código","NCM","CEST",
                    "Origem da mercadoria","CSOSN na venda","PIS/Cofins monofásico (a receita sai separada no Simples)",
                    "CST do PIS","PIS","PIS por unidade","CST da Cofins","Cofins","Cofins por unidade",
                    "Natureza da receita","CST do IPI","IPI","Ou valor fixo","Enquadramento","Selo","Qtde. de selos",
                    "Código ANP","Descrição conforme a ANP","GLP","Gás natural","GN importado","Valor da partida",
                    "CODIF","Qtde. temp. ambiente","Mistura de biodiesel","CIDE por unidade","Importado",
                    "Estado de origem","Percentual originário"]],
                ["Peca","servico",["Nome do serviço","Código interno","Marca","Unidade","Categoria",
                    "Tamanho ou cor deste","Peça ativa (aparece na busca e na venda)","Peso","Desconto máximo",
                    "Comissão do vendedor","Observações","Custo","% sobre o custo","Preço de revenda",
                    "Em oferta","Preço da oferta","Até o dia","Preço digitado na hora da venda",
                    "Código","Código do serviço","CNAE","ISS","Código no município","NBS","Exigibilidade do ISS",
                    "Incentivo fiscal","Descrição do serviço (vai na nota)"]],
                ["Pessoa","cliente",["Cliente","Fornecedor","CPF","Nome","Código","Nome fantasia","Inscrição estadual",
                    "Isento de IE","Ativo (aparece na busca)","CEP","Rua","Número","Complemento","Bairro","Cidade","UF",
                    "Celular / WhatsApp","Telefone","E-mail","Limite de crédito","Dia do convênio",
                    "Ex.: mecânico, prefere peça original"]],
                ["Pessoa","fornecedor",["Nome","Código","Nome fantasia","Inscrição estadual","Rua","Número",
                    "Complemento","Bairro","Cidade","UF","Telefone","E-mail","Limite de crédito"]],
                ["Ordem","",["Placa","Carro","Km","Cliente (cadastrado)","Celular (para avisar)",
                    "Ex.: barulho ao frear, luz da injeção acesa","Ex.: pastilhas no fim e disco riscado",
                    "Mecânico","Previsão","Ex.: cliente pediu para guardar as peças velhas","Desconto"]],
                ["Compra","",["Frete pago à parte","Atualizar o preço de revenda pelo % de lucro de cada peça",
                    "Lançar as parcelas no A pagar","Ex.: faltou 1 jogo de pastilha, fornecedor vai mandar"]],
                ["Configuracoes","",["Nome da loja","Nome deste computador","CNPJ da loja","Estado",
                    "Endereço (sai no comprovante e no orçamento)","Telefone / WhatsApp","campoNomeTabela",
                    "campoLucroTabela","Vale por","Multa (uma vez)","Juros ao mês","Tolerância",
                    "Imprimir direto na impressora padrão (sem abrir o PDF antes)",
                    "Mostrar o local da peça (prateleira) no comprovante de venda","Comprovante de venda",
                    "Orçamento","Ordem de serviço","Trocar dados com os outros caixas","Endereço dos outros caixas",
                    "Interfaces extras (VPN, rede virtual, dados móveis)","Ana","Limitar"]]
            ]
            const rows=[]
            for (const [tela,tipo,nomes] of grupos)
                for (const nome of nomes)
                    rows.push({tag:tela+"-"+tipo+"-"+nome,tela:tela,tipo:tipo,nome:nome})
            return rows
        }
        function test_campo(d) {
            Api.tipo=d.tipo || "produto"
            Api.ofertaTeste=true
            Api.empresaTeste=d.tela==="Pessoa" && ["Nome fantasia","Inscrição estadual","Isento de IE"].includes(d.nome)
            const props={Peca:{produtoId:"p"},Pessoa:{pessoaId:d.tipo,papel:d.tipo},Ordem:{osId:"o"},Compra:{compraId:"n"}}[d.tela] || {}
            const t=abrir(d.tela,props)
            let c=localizar(d.nome)
            verify(!!c,d.nome)
            let key=c.texto !== undefined ? "texto" : c.indice !== undefined ? "indice" : "checked"
            const baseRetrato=typeof t.coletarRetrato === "function" ? JSON.parse(JSON.stringify(t.coletarRetrato())) : null
            const original=c[key]
            // O alvo vem desta tabela independente, nunca do coletor de produção.
            const modificar = v => {
                c[key]=v
                if (key==="texto") c.editado()
                else if (key==="indice") c.escolhido()
                else c.toggled()
            }
            if (key==="indice") verify(c.modelo.length>1,d.nome)
            modificar(key==="texto" ? original+"7" : key==="indice" ? (original+1)%c.modelo.length : !original)
            const modificado=c[key]
            compare(t.alterado,true,"mudou "+d.nome)
            if (typeof t.guardarRascunhoAgora === "function") {
                t.guardarRascunhoAgora()
                verify(Api.guardas.length>0,"retrato "+d.nome)
            }
            if (typeof t.restaurarRetrato === "function") {
                const gravado=JSON.parse(JSON.stringify(Api.guardas[Api.guardas.length-1].estado))
                t.restaurarRetrato(baseRetrato)
                t.restaurarRetrato(gravado)
                c=localizar(d.nome) || c
                compare(c[key],modificado,"restaurou integralmente "+d.nome)
                t.restaurarRetrato(baseRetrato)
                c=localizar(d.nome) || c
            }
            modificar(original)
            compare(t.alterado,false,"desfez "+d.nome)
            if (typeof t.guardarRascunhoAgora === "function") t.guardarRascunhoAgora()
            compare(janela.perguntas,0)
            t.aoEsc()
            compare(janela.perguntas,0,"saída limpa "+d.nome)
            Api.ofertaTeste=false
        }
        function test_listas_data() {
            return ["aplicacoes","equivalentes","veiculos","itens","compra"].map(n=>({tag:n,n:n}))
        }
        function test_listas(d) {
            Api.tipo="produto"
            const nome={veiculos:"Pessoa",itens:"Ordem",compra:"Compra"}[d.n] || "Peca"
            const t=abrir(nome,({Peca:{produtoId:"p"},Pessoa:{pessoaId:"cliente",papel:"cliente"},Ordem:{osId:"o"},Compra:{compraId:"n"}})[nome])
            if (d.n==="itens") {
                t.addServico("Troca")
                compare(t.alterado,true); t.guardarRascunhoAgora()
                t.mudarItem(0,"descricao","Troca de óleo")
                compare(t.alterado,true);t.tirar(0)
            } else if (d.n==="compra") {
                t.gravar(0,{fator:"2"});compare(t.alterado,true)
                t.gravar(0,{fator:"1"})
            } else {
                const ficha=JSON.parse(JSON.stringify(t.ficha))
                const outra=JSON.parse(JSON.stringify(ficha))
                outra[d.n]=[{montadora:"VW",modelo:"Gol",motor:"1.0",anoInicio:"2015",anoFim:"2016",observacao:"nova",
                    marca:"Bosch",codigo:"9",placa:"ABC1234",descricao:"Fiat"}]
                t.preencher(outra,true);t.conferirAlteracao()
                compare(t.alterado,true,"adicionou "+d.n);t.guardarRascunhoAgora()
                const rec=Api.guardas[0].estado
                verify(!!rec)
                t.preencher(ficha,true);t.conferirAlteracao()
            }
            compare(t.alterado,false,"restaurou "+d.n)
        }
        function test_venda_excluir_ultimo() {
            const t=pilha.push("rustinho/TelaVender.qml",{osId:"o"},StackView.Immediate)
            tryCompare(t,"osCarregada","o")
            t.removerItem(0)
            compare(t.carrinho.length,0)
            verify(t.temRascunhoSignificativo(),"exclusão é edição")
            verify(t.guardarRascunhoAgora(),"guarda usada pelo F11")
            compare(Api.guardas.length,1)
            compare(Api.guardas[0].estado.carrinho,[])
            t.aoEsc()
            compare(janela.perguntas,1,"pergunta com carrinho vazio")
            const rec=Api.guardas[0]
            const p=abrir("Vender",{rascunhoRecuperado:{estado:rec.estado,resumo:{id:"auto",resumoSha256:"resumo"}}})
            p.restaurarRetrato(rec.estado)
            verify(p.temRascunhoSignificativo(),"exclusão retomada")
            p.carrinho=rec.estado.baseVenda.carrinho
            verify(!p.temRascunhoSignificativo(),"restaurou origem")
        }
        function test_cheques_data() {
            return [
                {tag:"numero",rotulo:"Nº do 1º cheque",chave:"numero",novo:"000123"},
                {tag:"banco",rotulo:"Banco",chave:"banco",novo:"001"},
                {tag:"quantidade",rotulo:"Cheques",chave:"quantidade",novo:"2"},
                {tag:"data",rotulo:"Bom para (1º)",chave:"primeiroBomPara",novo:"20/12/2026"}
            ]
        }
        function test_cheques(d) {
            const t=abrir("Receber");t.abrirCliente("c");t.abrirPagamento()
            tryVerify(()=>t.coletarRetrato().pagarAberto)
            const painel=procurar(t.Overlay.overlay,i=>typeof i.usarPrazo === "function")
            verify(!!painel)
            const c=localizar(d.rotulo,painel), original=c.texto
            editar(c,d.novo)
            verify(t.temRascunhoSignificativo(),d.tag+" alterado")
            t.guardarRascunhoAgora()
            const rec=Api.guardas[0]
            compare(rec.estado.pagar.cheques[d.chave],d.novo)
            editar(c,original)
            verify(!t.temRascunhoSignificativo(),d.tag+" limpo")
            // volta 3 da junção: o desfazer da pessoa retira, mesmo que o guardar (F11, troca de usuário) chegue antes da pausa
            verify(t.guardarRascunhoAgora())
            compare(t.rascunhoId,"")
            compare(Api.concluidos,["auto"])
            compare(Api.guardas.length,1)
            t.restaurarRetrato(rec.estado)
            tryCompare(c,"texto",d.novo)
            verify(t.temRascunhoSignificativo(),d.tag+" retomado")
        }
        function test_etiquetas_ajustes_data() {
            return [{tag:"x",rotulo:"Para a direita",chave:"ajusteX"},{tag:"y",rotulo:"Para baixo",chave:"ajusteY"}]
        }
        function test_etiquetas_ajustes(d) {
            const t=abrir("Etiquetas",{produtoId:"p"})
            const c=campo(d.rotulo), antes=c.texto
            editar(c,"2")
            compare(t.alterado,true)
            t.guardarRascunhoAgora()
            const rec=Api.guardas[0]
            compare(rec.estado[d.chave],"2")
            verify(!!rec.estado.baseEtiquetas)
            editar(c,antes);compare(t.alterado,false)
            t.retomar(rec.estado);compare(c.texto,"2");compare(t.alterado,true)
            editar(c,antes);compare(t.alterado,false)
        }
        function test_etiquetas_referencia() {
            const t=abrir("Etiquetas",{produtoId:"p"})
            compare(t.itens[0].quantidade,1)
            t.mudarQuantidade(0,"2");compare(t.alterado,true)
            t.guardarRascunhoAgora()
            const rec=Api.guardas[0]
            const p=abrir("Etiquetas",{rascunhoRecuperado:{estado:rec.estado,resumo:{id:"auto"}}})
            compare(p.itens[0].quantidade,2)
            p.mudarQuantidade(0,"1")
            compare(p.alterado,false,"base original acompanha rascunho")
        }
        function test_normalizacao() {
            const cmp=Qt.createQmlObject("import rustinho; RascunhoDaTela.ComparacaoDaFicha {}",pagina)
            for (const valor of ["14,09","14.09","14,090"]) {
                cmp.fixar({custo:"14,09",nome:"Ana",vazio:null,aplicacoes:[{anoInicio:"2015"}]})
                verify(!cmp.mudou({custo:valor,nome:" Ana ",vazio:"",aplicacoes:[{anoInicio:"15"}]}),valor)
            }
            cmp.fixar({custo:"14,09"})
            verify(cmp.mudou({custo:"14.090"}),"ponto de milhar")
            verify(cmp.mudou({custo:"14,x"}),"inválido")
            cmp.fixar({lista:[{nome:"a"},{nome:"b"}]})
            verify(cmp.mudou({lista:[{nome:"b"},{nome:"a"}]}),"ordem persistida")
            cmp.destroy()
        }
        function test_ano_na_ficha() {
            Api.tipo="produto"
            const t=abrir("Peca",{produtoId:"p"})
            const f=JSON.parse(JSON.stringify(t.ficha))
            f.aplicacoes=[{montadora:"VW",modelo:"Gol",motor:"",anoInicio:"2015",anoFim:"",observacao:""}]
            t.preencher(f)
            const nova=JSON.parse(JSON.stringify(f))
            nova.aplicacoes[0].anoInicio="15"
            t.preencher(nova,true);t.conferirAlteracao()
            compare(t.alterado,false)
        }
        function test_os_cliente_espacos() {
            const t=abrir("Ordem",{osId:"o"})
            editar(campo("Cliente (cadastrado)")," Ana ")
            compare(t.entrada().clienteId,"c")
            compare(t.alterado,false)
            t.buscarCliente()
            verify(Api.buscas>0,"busca permite homônimo")
        }
        function test_caixas_salva_loja() {
            const t=abrir("Configuracoes")
            editar(campo("Nome da loja"),"Loja Nova")
            t.secao="caixas"
            const sync=findChild(t,"syncLigado")
            sync.click()
            t.salvar()
            compare(Api.cfg.loja,"Loja Nova","atalho mantém contrato")
            compare(t.alterado,true,"rede ainda tem botão próprio")
        }

        function test_linhas_data() {
            const campos={
                aplicacoes:["montadora","modelo","motor","anoInicio","anoFim","observacao"],
                equivalentes:["marca","codigo"],veiculos:["placa","descricao"]}
            const rows=[]
            for (const lista in campos) for (const campo of campos[lista]) rows.push({tag:lista+"-"+campo,lista:lista,campo:campo})
            return rows
        }
        function test_linhas(d) {
            Api.tipo="produto"
            const nome=d.lista==="veiculos" ? "Pessoa" : "Peca"
            const t=abrir(nome,nome==="Pessoa" ? {pessoaId:"cliente",papel:"cliente"} : {produtoId:"p"})
            const base=JSON.parse(JSON.stringify(t.ficha))
            base[d.lista]=[{montadora:"VW",modelo:"Gol",motor:"1.0",anoInicio:"2015",anoFim:"2016",observacao:"Obs",
                marca:"Bosch",codigo:"9",placa:"ABC1234",descricao:"Fiat"}]
            t.preencher(base)
            const nova=JSON.parse(JSON.stringify(base))
            nova[d.lista][0][d.campo]=d.campo==="anoInicio" ? "2014" : d.campo==="anoFim" ? "2017" : nova[d.lista][0][d.campo]+"7"
            t.preencher(nova,true);t.conferirAlteracao()
            compare(t.alterado,true,d.tag);t.guardarRascunhoAgora()
            t.preencher(base,true);t.conferirAlteracao();compare(t.alterado,false)
        }
        function test_venda_campos_data() {
            // Volta 4: parcelas e vencimento são do painel de pagamento (test_v4_pagamento_seta).
            return ["desconto","campoClienteTexto"].map(c=>({tag:c,c:c}))
        }
        function test_venda_campos(d) {
            const t=pilha.push("rustinho/TelaVender.qml",{osId:"o"},StackView.Immediate)
            tryCompare(t,"osCarregada","o")
            const base=JSON.parse(JSON.stringify(t.coletarRetrato()))
            const novo=JSON.parse(JSON.stringify(base));novo[d.c]=d.c==="parcelas" ? "2" : "Outro7"
            t.restaurarRetrato(novo)
            verify(t.temRascunhoSignificativo(),d.c)
            t.guardarRascunhoAgora()
            compare(Api.guardas[0].estado[d.c],novo[d.c])
            t.restaurarRetrato(base);verify(!t.temRascunhoSignificativo(),d.c+" voltou")
        }
        function test_receber_campos_data() {
            return ["Juros e multa","Desconto","Valor pago","Cliente","Do que é","Valor","Parcelas","1º vencimento"]
                .map((n,i)=>({tag:n,n:n,divida:i>2}))
        }
        function test_receber_campos(d) {
            const t=abrir("Receber")
            if (d.divida) {
                const b=procurar(t,i=>i.text==="Lançar dívida" && typeof i.clicked==="function")
                verify(!!b);b.clicked()
                tryVerify(()=>t.coletarRetrato().lancarAberto)
            } else {
                t.abrirCliente("c");t.abrirPagamento();tryVerify(()=>t.coletarRetrato().pagarAberto)
            }
            const c=procurar(t.Overlay.overlay,i=>i.texto!==undefined && typeof i.rotulo==="string"
                && (i.rotulo===d.n || (d.n==="Valor pago" && i.rotulo.startsWith("Valor pago"))))
            verify(!!c,d.n)
            const antes=c.texto
            editar(c,antes+"7")
            verify(t.temRascunhoSignificativo(),d.n)
            t.guardarRascunhoAgora();compare(Api.guardas.length,1)
            editar(c,antes);verify(!t.temRascunhoSignificativo(),d.n+" voltou")
        }
        function test_etiquetas_campos_data() {
            return ["modelo","inicio","comBarras","comLoja"].map(c=>({tag:c,c:c}))
        }
        function test_etiquetas_campos(d) {
            const t=abrir("Etiquetas"),antes=t[d.c]
            t[d.c]=d.c==="modelo" ? "21" : d.c==="inicio" ? 2 : !antes
            compare(t.alterado,true);t.guardarRascunhoAgora();compare(Api.guardas.length,1)
            t[d.c]=antes;compare(t.alterado,false)
        }
        function test_main_guarda_exclusao() {
            const t=pilha.push("rustinho/TelaVender.qml",{osId:"o"},StackView.Immediate)
            tryCompare(t,"osCarregada","o")
            t.removerItem(0)
            compare(janela.telaComRascunhoNaPilha(),t)
            verify(janela.guardarRascunhosDaPilha())
            compare(Api.guardas.length,1)
            compare(Api.guardas[0].estado.carrinho,[])
        }

        function test_devolucao_campos_data() {
            return ["quantidade","defeito","destino","resto","motivo"].map(c=>({tag:c,c:c}))
        }
        function test_devolucao_campos(d) {
            const t=abrir("Devolucao",{vendaId:"v"})
            const c=procurar(t,i=>i.texto!==undefined && Array.isArray(i.sugestoes))
            if (d.c==="destino" || d.c==="resto") t[d.c]="dinheiro"
            else if (d.c==="motivo") { verify(!!c);editar(c,"Defeito") }
            else t.mudar("i",d.c,d.c==="defeito" ? true : "1")
            compare(t.alterado,true);t.guardarRascunhoAgora();compare(Api.guardas.length,1)
            if (d.c==="destino" || d.c==="resto") t[d.c]="vale"
            else if (d.c==="motivo") editar(c,"")
            else t.mudar("i",d.c,d.c==="defeito" ? false : "0")
            compare(t.alterado,false)
        }
        function test_caixa_campos_data() {
            return ["Dinheiro contado","Observações"].map(n=>({tag:n,n:n}))
        }
        function test_caixa_campos(d) {
            const t=abrir("Caixa")
            t.estado={aberto:true,caixa:"Caixa",historico:[],resumo:{sessao:{id:"s",abertoPor:"Ana",abertoEm:"2026-12-19T10:00:00"},
                porForma:[],recebidoPorForma:[],porUsuario:[],movimentos:[]}}
            procurar(t,i=>i.text==="Fechar caixa" && typeof i.clicked==="function").clicked()
            const c=localizar(d.n,t.Overlay.overlay);verify(!!c)
            editar(c,"7");compare(t.alterado,true);t.guardarRascunhoAgora();compare(Api.guardas.length,1)
            editar(c,"");compare(t.alterado,false)
        }
        function test_xml_campos_data() {
            return ["desmarcadas","nomes","descartes","ligacoes","pulados"].map(c=>({tag:c,c:c}))
        }
        function test_xml_campos(d) {
            const t=abrir("PendenciasXml")
            t[d.c]=({i:d.c==="nomes" ? "Novo nome" : d.c==="ligacoes" ? {produtoId:"p"} : true})
            t.mudou();t.guardarRascunhoAgora();compare(Api.guardas.length,1)
            compare(Api.guardas[0].estado[d.c],t[d.c])
            t[d.c]=({});t.mudou();t.guardarRascunhoAgora();compare(Api.concluidos,["auto"])
        }
        // Rodada r150: o campo do nome é refeito pelo `nomeDe`, e tirar o espaço do fim apagava a tecla.
        function test_xml_nome_com_espaco() {
            Api.pendenciaTeste = {pendenciaId:"i", nomeProposto:"FILTRO DE AR", noXml:"FILTRO DE AR"}
            const t = abrir("PendenciasXml")
            tryCompare(t, "estado", "pronto")
            t.irPara("novas")
            tryVerify(() => !!findChild(t, "nomeLinha0"))
            const c = findChild(t, "nomeLinha0")
            // como o teclado: muda o texto sem desfazer a ligação do campo (`c.text = …` a desfaria) e avisa
            const teclar = letra => { c.insert(c.length, letra); c.textEdited() }
            const apagar = () => { c.remove(c.length - 1, c.length); c.textEdited() }
            teclar(" ")
            compare(c.text, "FILTRO DE AR ", "o espaço digitado fica no campo")
            compare(t.contagemNovas().mudados, 0, "espaço no fim não é nome mudado")
            t.guardarRascunhoAgora()
            compare(Api.guardas.length, 0)
            t.cadastrar()
            compare(janela.lote.dados.nomes, {}, "e não vai no lote")
            t.estado = "pronto"
            teclar("A")
            compare(c.text, "FILTRO DE AR A")
            compare(t.contagemNovas().mudados, 1)
            t.guardarRascunhoAgora()
            compare(Api.guardas[Api.guardas.length - 1].estado.nomes, {i:"FILTRO DE AR A"})
            t.cadastrar()
            compare(janela.lote.dados.nomes, {i:"FILTRO DE AR A"})
            t.estado = "pronto"
            apagar()
            compare(c.text, "FILTRO DE AR ")
            apagar()
            compare(c.text, "FILTRO DE AR")
            compare(t.nomes, {}, "o nome original de volta sai das decisões")
        }
        // A conferência do gerente não guarda nada: abrir a janelinha recuperada e fechar sem mudar não é perda.
        function test_receber_conferencia_do_gerente_data() {
            return [{tag:"sem-mudar", valor:""}, {tag:"mudou", valor:"2,00"}]
        }
        function test_receber_conferencia_do_gerente(d) {
            const t = pilha.push("rustinho/TelaReceber.qml", {trabalhoDesativadoId:"td", rascunhoRecuperado:{resumo:{id:"orig"},
                estado:{clienteId:"c", marcadas:[], busca:"", todas:false, pagarAberto:true,
                        pagar:{forma:"dinheiro", desconto:"", juros:"", valor:"10,00", chave:"k"}}}}, StackView.Immediate)
            tryVerify(() => t.coletarRetrato().pagarAberto)
            wait(700)
            compare(t.rascunhoFalhou, false)
            const p = r2_janelinha("pagar")
            verify(!!p)
            compare(p.alterado, false)
            if (d.valor !== "")
                editar(localizar("Desconto", t.Overlay.overlay), d.valor)
            voltarDoPopup(t)
            tryVerify(() => !p.opened)
            compare(janela.perguntas, 0, "nunca oferece Anotar na conferência")
            compare(janela.perguntasManter, d.valor === "" ? 0 : 1)
            wait(700)
            compare(t.rascunhoFalhou, false, "nada se perdeu")
            compare(Api.guardas, [])
            compare(Api.concluidos, [], "o original continua")
        }
        // O despejo dos testes de tela (RET:) diz de quem é o texto; o fundo do cartão não é dono.
        function test_medir_dono_do_texto() {
            const t = abrir("Compra", {compraId:"n"})
            tryVerify(() => !!procurar(t, i => i.text === "Que peça é esta?"))
            const x = procurar(t, i => i.text === "Que peça é esta?")
            compare(janela.componente(x), "LinhaItemCompra")
        }
        function test_venda_itens_data() {
            return ["quantidade","preco","desconto","encomendar"].map(c=>({tag:c,c:c}))
        }
        function test_venda_itens(d) {
            const t=pilha.push("rustinho/TelaVender.qml",{osId:"o"},StackView.Immediate)
            tryCompare(t,"osCarregada","o")
            const antes=t.carrinho[0][d.c]
            t.mudarItem(0,d.c,d.c==="encomendar" ? true : "7")
            verify(t.temRascunhoSignificativo());t.guardarRascunhoAgora();compare(Api.guardas.length,1)
            t.mudarItem(0,d.c,antes);verify(!t.temRascunhoSignificativo())
        }

        function test_os_itens_data() {
            return ["descricao","quantidade","preco","desconto"].map(c=>({tag:c,c:c}))
        }
        function test_os_itens(d) {
            const t=abrir("Ordem",{osId:"o"})
            const f=JSON.parse(JSON.stringify(t.ficha))
            f.calculo.itens=[{tipo:"servico",produtoId:"",descricao:"Troca",quantidade:"1",preco:"10,00",desconto:""}]
            t.preencher(f)
            const antes=t.itens[0][d.c]
            t.mudarItem(0,d.c,d.c==="descricao" ? "Troca de óleo" : "7")
            compare(t.alterado,true);t.guardarRascunhoAgora();compare(Api.guardas.length,1)
            t.mudarItem(0,d.c,antes);compare(t.alterado,false)
        }
        function test_tipo_pessoa() {
            const t=abrir("Pessoa",{pessoaId:"cliente",papel:"cliente"})
            const j=localizar("Empresa (CNPJ)"),f=localizar("Pessoa física")
            j.click();compare(t.alterado,true)
            f.click();compare(t.alterado,false)
        }
        function test_forma_receber() {
            const t=abrir("Receber")
            t.formas=[{forma:"dinheiro",nome:"Dinheiro",disponivel:true},{forma:"cheque",nome:"Cheque",disponivel:true}]
            t.abrirCliente("c");t.abrirPagamento();tryVerify(()=>t.coletarRetrato().pagarAberto)
            const click=n=>procurar(t.Overlay.overlay,i=>i.text===n && typeof i.clicked==="function").clicked()
            click("Cheque");verify(t.temRascunhoSignificativo())
            t.guardarRascunhoAgora();compare(Api.guardas[0].estado.pagar.forma,"cheque")
            click("Dinheiro");verify(!t.temRascunhoSignificativo())
        }

        function voltarDoPopup(tela) {
            const s = findChild(tela.Overlay.overlay, "setaDeRetorno")
            verify(!!s && s.visible, "seta da janelinha")
            mouseClick(s)
        }
        function test_v3_receber_seta_data() {
            return [{tag:"cheque", divida:false, rotulo:"Nº do 1º cheque", valor:"000123"},
                    {tag:"divida", divida:true, rotulo:"Do que é", valor:"Serviço de freio"}]
        }
        function test_v3_receber_seta(d) {
            const t = abrir("Receber")
            if (d.divida) {
                procurar(t, i => i.text === "Lançar dívida" && typeof i.clicked === "function").clicked()
                tryVerify(() => t.coletarRetrato().lancarAberto)
            } else {
                t.formas = [{forma:"cheque", nome:"Cheque", disponivel:true}]
                t.abrirCliente("c")
                t.abrirPagamento()
                tryVerify(() => t.coletarRetrato().pagarAberto)
                procurar(t.Overlay.overlay, i => i.text === "Cheque" && typeof i.clicked === "function").clicked()
            }
            editar(localizar(d.rotulo, t.Overlay.overlay), d.valor)
            voltarDoPopup(t)
            compare(janela.perguntas, 1, "pergunta antes de fechar")
            verify(typeof janela.anotar === "function")
            Api.recusarGuarda = true
            verify(!janela.anotar(), "a recusa mantém o preenchimento")
            compare(localizar(d.rotulo, t.Overlay.overlay).texto, d.valor)
            Api.recusarGuarda = false
            verify(janela.anotar())
            const r = Api.guardas[Api.guardas.length - 1]
            compare(r.anotar, true)
            compare(d.divida ? r.estado.lancar.descricao : r.estado.pagar.cheques.numero, d.valor)
            pagina.source = ""
            const novo = pilha.push("rustinho/TelaReceber.qml",
                {rascunhoRecuperado:{estado:r.estado, resumo:{id:"auto"}}}, StackView.Immediate)
            tryVerify(() => d.divida ? novo.coletarRetrato().lancarAberto : novo.coletarRetrato().pagarAberto)
            tryCompare(localizar(d.rotulo, novo.Overlay.overlay), "texto", d.valor)
        }
        function test_v3_venda_cliente_pela_pilha() {
            const t = pilha.push("rustinho/TelaVender.qml", {osId:"o"}, StackView.Immediate)
            tryCompare(t, "osCarregada", "o")
            editar(localizar("Nome, CPF, telefone ou placa", t), "Bia")
            verify(janela.guardarRascunhosDaPilha())
            const r = Api.guardas[0]
            compare(r.estado.campoClienteTexto, "Bia")
            pilha.clear(StackView.Immediate)
            const retomada = pilha.push("rustinho/TelaVender.qml",
                {rascunhoRecuperado:{estado:r.estado, resumo:{id:"auto", resumoSha256:"resumo"}}}, StackView.Immediate)
            compare(localizar("Nome, CPF, telefone ou placa", retomada).texto, "Bia")
            compare(retomada.clienteId, "")
            verify(retomada.temRascunhoSignificativo())
        }
        function test_v3_orcamento_seta_data() {
            return [{tag:"observacoes", campo:"Observações", chave:"observacoes", valor:"Entregar na sexta"},
                    {tag:"validade", campo:"Válido por", chave:"validadeDias", valor:"12"}]
        }
        function test_v3_orcamento_seta(d) {
            const t = pilha.push("rustinho/TelaVender.qml", {osId:"o"}, StackView.Immediate)
            tryCompare(t, "osCarregada", "o")
            const botao = procurar(t, i => i.text === "Salvar como orçamento" && typeof i.clicked === "function")
            verify(!!botao)
            botao.clicked()
            tryVerify(() => !!localizar(d.campo, t.Overlay.overlay))
            const c = localizar(d.campo, t.Overlay.overlay), antes = c.texto
            editar(c, d.valor)
            voltarDoPopup(t)
            compare(janela.perguntas, 1, "a seta conserva a edição até a escolha")
            verify(typeof janela.anotar === "function")
            verify(janela.anotar())
            const r = Api.guardas[Api.guardas.length - 1]
            compare(r.anotar, true)
            compare(r.estado.orcamentoEmEdicao[d.chave], d.valor)
            const overlay = t.Overlay.overlay
            pilha.clear(StackView.Immediate)
            tryVerify(() => !localizar(d.campo, overlay))
            const novo = pilha.push("rustinho/TelaVender.qml",
                {rascunhoRecuperado:{estado:r.estado, resumo:{id:"auto", resumoSha256:"resumo"}}}, StackView.Immediate)
            tryVerify(() => !!localizar(d.campo, novo.Overlay.overlay))
            const restaurado = localizar(d.campo, novo.Overlay.overlay)
            compare(restaurado.texto, d.valor)
            verify(novo.temRascunhoSignificativo())
            editar(restaurado, antes)
            verify(!novo.temRascunhoSignificativo())
            voltarDoPopup(novo)
            compare(janela.perguntas, 1, "desfazer permite fechar sem outro aviso")
        }
        function test_v3_orcamento_aberto_limpo() {
            const t = pilha.push("rustinho/TelaVender.qml", {osId:"o"}, StackView.Immediate)
            tryCompare(t, "osCarregada", "o")
            procurar(t, i => i.text === "Salvar como orçamento" && typeof i.clicked === "function").clicked()
            tryVerify(() => !!localizar("Válido por", t.Overlay.overlay))
            const s = findChild(t.Overlay.overlay, "setaDeRetorno")
            tryVerify(() => !!s && s.visible)
            verify(janela.guardarRascunhosDaPilha(), "o painel só aberto não impede a guarda")
            compare(Api.guardas.length, 0)
            voltarDoPopup(t)
            compare(janela.perguntas, 0)
        }
        function test_v3_etiquetas_ordem_das_chaves() {
            const t = abrir("Etiquetas", {produtoId:"p"})
            t.mudarQuantidade(0, "2")
            verify(t.guardarRascunhoAgora())
            const r = Api.guardas[0].estado, b = r.baseEtiquetas
            // Ordem lexicográfica devolvida pelo núcleo, inclusive nas linhas.
            r.baseEtiquetas = {ajusteX:b.ajusteX, ajusteY:b.ajusteY, barras:b.barras,
                inicio:b.inicio, itens:b.itens.map(i => ({produtoId:i.produtoId, quantidade:i.quantidade})),
                loja:b.loja, modelo:b.modelo}
            const novo = abrir("Etiquetas", {rascunhoRecuperado:{estado:r, resumo:{id:"auto"}}})
            verify(novo.alterado)
            novo.mudarQuantidade(0, "1")
            compare(novo.alterado, false)
            seta(false)
        }
        function test_v3_compra_anotar() {
            const t = abrir("Compra", {compraId:"n"})
            t.parte = "nota"
            editar(localizar("Ex.: faltou 1 jogo de pastilha, fornecedor vai mandar"), "Conferir frete")
            seta(true)
            verify(typeof janela.anotar === "function")
            verify(janela.anotar())
            const r = Api.guardas[Api.guardas.length - 1]
            compare(r.anotar, true)
            compare(r.estado.observacoes, "Conferir frete")
            const novo = abrir("Compra",
                {compraId:"n", rascunhoRecuperado:{estado:r.estado, resumo:{id:"auto"}}})
            if (novo.rascunhoRecuperado)
                novo.carregar()
            compare(localizar("Ex.: faltou 1 jogo de pastilha, fornecedor vai mandar").texto, "Conferir frete")
        }
        function test_v3_config_salvar_na_saida_data() { return [{tag:"caixas"}, {tag:"gerente"}] }
        function test_v3_config_salvar_na_saida(d) {
            const t = abrir("Configuracoes")
            editar(campo("Nome da loja"), "Loja nova")
            t.secao = d.tag
            seta(true)
            compare(janela.outro, "Salvar")
            janela.anotar()
            compare(Api.cfg.loja, "Loja nova")
            compare(t.alterado, false)
            janela.perguntas = 0
            seta(false)
        }
        function test_v3_venda_anotar_seta() {
            const t = pilha.push("rustinho/TelaVender.qml", {osId:"o"}, StackView.Immediate)
            tryCompare(t, "osCarregada", "o")
            t.removerItem(0)
            seta(true)
            verify(typeof janela.anotar === "function")
            verify(janela.anotar())
            const r = Api.guardas[Api.guardas.length - 1]
            compare(r.anotar, true)
            compare(r.estado.carrinho, [])
            pilha.clear(StackView.Immediate)
            const novo = pilha.push("rustinho/TelaVender.qml",
                {rascunhoRecuperado:{estado:r.estado, resumo:{id:"auto", resumoSha256:"resumo"}}}, StackView.Immediate)
            compare(novo.carrinho, [])
            verify(novo.temRascunhoSignificativo())
        }

        // 019 volta 4: o painel de pagamento da Venda.
        function vendaComPagamento(props) {
            Api.caixaVenda = true
            const t = pilha.push("rustinho/TelaVender.qml", props || {osId:"o"}, StackView.Immediate)
            tryCompare(t, "osCarregada", "o")
            tryVerify(() => t.formas.length === 4 && t.caixaAberto)
            return t
        }
        function campoForma(raiz, nome) {
            const b = procurar(raiz, i => i.text === nome && typeof i.clicked === "function")
            verify(!!b, nome)
            for (const c of b.parent.children)
                if (c.prefixo === "R$")
                    return c
            return null
        }
        function abrirPagamento(t) {
            t.abrirReceber()
            tryVerify(() => !!campoForma(t.Overlay.overlay, "Dinheiro"))
            tryCompare(campoForma(t.Overlay.overlay, "Dinheiro"), "texto", "10,00")
        }
        function test_v4_pagamento_seta_data() {
            return [{tag:"dividido", editar:[["Dinheiro","40"],["Pix","60"]], ver:e => e.formas.find(f => f.forma === "pix").valor === "60"},
                    {tag:"cheque", editar:[["@Nº do 1º cheque","000123"]], ver:e => e.cheques.numero === "000123"},
                    {tag:"banco", editar:[["@Banco","Itaú"]], ver:e => e.cheques.banco === "Itaú"},
                    {tag:"quantidade", editar:[["@Cheques","3"]], ver:e => e.cheques.quantidade === "3"},
                    {tag:"bompara", editar:[["@Bom para (1º)","10/01/2027"]], ver:e => e.cheques.primeiroBomPara === "10/01/2027"},
                    {tag:"parcelas", editar:[["@Parcelas","3"]], ver:e => e.parcelas === "3"},
                    {tag:"vencimento", editar:[["@1º vencimento","05/01/2027"]], ver:e => e.primeiroVencimento === "05/01/2027"}]
        }
        function test_v4_pagamento_seta(d) {
            const t = vendaComPagamento()
            abrirPagamento(t)
            const achar = (raiz, n) => n[0] === "@" ? localizar(n.slice(1), raiz) : campoForma(raiz, n)
            const antes = d.editar.map(e => achar(t.Overlay.overlay, e[0]).texto)
            for (const e of d.editar)
                editar(achar(t.Overlay.overlay, e[0]), e[1])
            verify(t.temRascunhoSignificativo(), "mudança real no pagamento")
            voltarDoPopup(t)
            compare(janela.perguntas, 1, "a seta pergunta antes de apagar o pagamento")
            for (const e of d.editar)
                compare(achar(t.Overlay.overlay, e[0]).texto, e[1], "o preenchimento continua até a escolha")
            verify(typeof janela.anotar === "function")
            Api.recusarGuarda = true
            verify(!janela.anotar(), "a recusa mantém o painel")
            Api.recusarGuarda = false
            verify(janela.anotar())
            const r = Api.guardas[Api.guardas.length - 1]
            compare(r.anotar, true)
            verify(!!r.estado.pagamentoEmEdicao, "o pagamento vai aos Rascunhos")
            verify(d.ver(r.estado.pagamentoEmEdicao), JSON.stringify(r.estado.pagamentoEmEdicao))
            const overlay = t.Overlay.overlay
            pilha.clear(StackView.Immediate)
            tryVerify(() => !procurar(overlay, i => i.text === "Pix" && typeof i.clicked === "function"))
            janela.perguntas = 0
            const novo = vendaComPagamento({rascunhoRecuperado:{estado:r.estado, resumo:{id:"auto", resumoSha256:"resumo"}}})
            tryVerify(() => !!campoForma(novo.Overlay.overlay, "Dinheiro"))
            for (const e of d.editar)
                tryCompare(achar(novo.Overlay.overlay, e[0]), "texto", e[1])
            verify(novo.temRascunhoSignificativo())
            d.editar.forEach((e, i) => editar(achar(novo.Overlay.overlay, e[0]), antes[i]))
            verify(!novo.temRascunhoSignificativo(), "voltar ao que era limpa")
            voltarDoPopup(novo)
            compare(janela.perguntas, 0, "desfazer fecha sem aviso")
            tryVerify(() => !procurar(novo.Overlay.overlay, i => i.text === "Pix" && typeof i.clicked === "function" && i.visible))
        }
        function test_v4_pagamento_aberto_limpo() {
            const t = vendaComPagamento()
            abrirPagamento(t)
            verify(janela.guardarRascunhosDaPilha(), "painel só aberto não impede a guarda")
            compare(Api.guardas.length, 0)
            voltarDoPopup(t)
            compare(janela.perguntas, 0)
            verify(!t.temRascunhoSignificativo(), "abrir e fechar o pagamento não muda a venda")
        }

        // 019 volta 5: o vale-troca guardado sumiu; o valor não vai para outro vale.
        function seletorVale(t) { return procurar(t.Overlay.overlay, i => i.tituloDaEscolha === "Qual vale-troca usar" && i.indice !== undefined) }
        function campoVale5(t) {
            const s = seletorVale(t)
            for (const c of s.parent.children) if (c.prefixo === "R$") return c
            return null
        }
        function vale5(id, cli) { return {id:id, clienteId:cli, cliente:cli, saldo:"80,00", rotulo:id+" "+cli} }
        function test_v5_vale_sumido_data() {
            return [{tag:"outros", restam:[vale5("A","Outro Cliente")]}, {tag:"nenhum", restam:[]}]
        }
        function test_v5_vale_sumido(d) {
            Api.valesTeste = [vale5("A","Outro Cliente"), vale5("B","Ana")]
            const t = vendaComPagamento()
            abrirPagamento(t)
            seletorVale(t).indice = 1
            editar(campoVale5(t), "6")
            editar(campoForma(t.Overlay.overlay, "Dinheiro"), "4")
            verify(janela.guardarRascunhosDaPilha())
            const est = JSON.parse(JSON.stringify(Api.guardas[Api.guardas.length - 1].estado))
            compare(est.pagamentoEmEdicao.vale.valeId, "B")
            pilha.clear(StackView.Immediate); wait(50)
            Api.valesTeste = d.restam
            janela.avisos = []
            const novo = vendaComPagamento({rascunhoRecuperado:{estado:est, resumo:{id:"auto", resumoSha256:"resumo"}}})
            tryVerify(() => !!campoForma(novo.Overlay.overlay, "Dinheiro"))
            compare(campoForma(novo.Overlay.overlay, "Dinheiro").texto, "4")
            if (d.restam.length)
                compare(campoVale5(novo).texto, "", "o valor não vai para o vale de outro cliente")
            verify(janela.avisos.some(m => m.indexOf("vale-troca guardado não está mais disponível") >= 0),
                   "avisa que o vale guardado sumiu: " + JSON.stringify(janela.avisos))
            // Ressalva da v5: o mesmo aviso aparece dentro do Receber (receber.erro).
            const erroReceber = procurar(novo.Overlay.overlay, i => i.visible && i.ehAviso === true && typeof i.text === "string"
                                         && i.text.indexOf("vale-troca guardado não está mais disponível") >= 0)
            verify(!!erroReceber, "o aviso do vale aparece dentro do Receber")
            // Acertado o pagamento (nada falta), o aviso do vale sai de dentro do Receber.
            Api.calcularFalta = true
            editar(campoForma(novo.Overlay.overlay, "Dinheiro"), "1")
            verify(erroReceber.visible, "com o pagamento ainda faltando, o aviso continua")
            editar(campoForma(novo.Overlay.overlay, "Dinheiro"), "10,00")
            verify(!erroReceber.visible, "pagamento acertado: o aviso do vale sai")
            Api.calcularFalta = false
            Api.valesTeste = []
        }
        function test_v5_vale_mesmo_volta() {
            Api.valesTeste = [vale5("A","Outro Cliente"), vale5("B","Ana")]
            const t = vendaComPagamento()
            abrirPagamento(t)
            seletorVale(t).indice = 1
            editar(campoVale5(t), "6")
            verify(janela.guardarRascunhosDaPilha())
            const est = JSON.parse(JSON.stringify(Api.guardas[Api.guardas.length - 1].estado))
            pilha.clear(StackView.Immediate); wait(50)
            Api.valesTeste = [vale5("B","Ana"), vale5("A","Outro Cliente")]
            janela.avisos = []
            const novo = vendaComPagamento({rascunhoRecuperado:{estado:est, resumo:{id:"auto", resumoSha256:"resumo"}}})
            tryVerify(() => !!campoForma(novo.Overlay.overlay, "Dinheiro"))
            compare(seletorVale(novo).indice, 0)
            compare(campoVale5(novo).texto, "6")
            compare(janela.avisos.length, 0)
            Api.valesTeste = []
        }
        // "Carrinho alterado": se a versão guardada reabre o painel, não mandar "Abra Receber de novo".
        function test_v5_carrinho_alterado_aviso() {
            const t = vendaComPagamento()
            abrirPagamento(t)
            editar(campoForma(t.Overlay.overlay, "Pix"), "3")
            verify(janela.guardarRascunhosDaPilha())
            Api.guardadoTeste = JSON.parse(JSON.stringify(Api.guardas[Api.guardas.length - 1].estado))
            verify(!!Api.guardadoTeste.pagamentoEmEdicao)
            janela.avisos = []
            t.rascunhoId = ""
            t.resolverMudanca(true)
            Api.guardadoTeste = null
            const aberto = !!procurar(t.Overlay.overlay, i => i.text === "Concluir venda" && i.visible)
            verify(aberto, "a versão guardada reabre o pagamento")
            verify(janela.avisos.length > 0)
            const m = janela.avisos[janela.avisos.length - 1]
            verify(m.indexOf("Abra Receber de novo") < 0, m)
            verify(m.indexOf("Confira o total e os pagamentos") >= 0, m)
        }
        function test_v4_pagamento_f11() {
            const t = vendaComPagamento()
            abrirPagamento(t)
            editar(campoForma(t.Overlay.overlay, "Dinheiro"), "40")
            editar(campoForma(t.Overlay.overlay, "Pix"), "60")
            verify(janela.guardarRascunhosDaPilha(), "o F11 guarda a venda com o pagamento")
            const e = Api.guardas[Api.guardas.length - 1].estado.pagamentoEmEdicao
            verify(!!e)
            compare(e.formas.find(f => f.forma === "dinheiro").valor, "40")
            compare(e.formas.find(f => f.forma === "pix").valor, "60")
        }

        function test_compra() {
            const t = abrir("Compra",{compraId:"n"})
            t.parte = "nota"
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,0)
            const c = campo("Frete pago à parte")
            editar(c,"11")
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,1)
            editar(c,"10")
            seta(false)
            compare(Api.concluidos,["auto"])
        }
    }
}
'''

def cena(main):
    funcs=[]
    for nome in ("guardarRascunhosDaPilha","telaComRascunhoNaPilha","ehReferenciaInconsistente","oferecerReferencia",
                 "janelinhaViva","classe","componente"):
        inicio=main.index("    function "+nome+"(")
        abre=main.index("{",inicio)
        nivel=1
        fim=abre+1
        while nivel:
            nivel += (main[fim]=="{") - (main[fim]=="}")
            fim+=1
        funcs.append(main[inicio:fim])
    return CENA.replace("        function retornar()", "\n".join(funcs)+"\n        function retornar()")

def suite(raiz):
    fontes = {p.name: p.read_text(encoding="utf-8") for p in (raiz / "app/qml").glob("*.qml")}
    for nome in ("Tema", "Paleta019", "ServicosDaTela"):
        fontes[nome + ".qml"] = (raiz / "app/base" / (nome + ".qml")).read_text(encoding="utf-8")
    fontes["Api.qml"] = API
    modulo = ["module rustinho"]
    for arq in sorted(fontes):
        tipo = arq[:-4]
        unico = "singleton " if tipo in ("Tema", "ServicosDaTela", "Api") else ""
        modulo.append(f"{unico}{tipo} 1.0 {arq}")
    fontes["qmldir"] = "\n".join(modulo) + "\n"
    return {"tst_prova.qml": cena(fontes["Main.qml"]), **{"rustinho/" + k: v for k, v in fontes.items()}}


if __name__ == "__main__":
    with TemporaryDirectory(prefix="t019-alteracoes-") as tmp:
        pasta = Path(tmp)
        (pasta / "rustinho").mkdir()
        for nome, dados in suite(Path(sys.argv[1])).items():
            (pasta / nome).write_text(dados, encoding="utf-8")
        cmd = [os.environ["RUSTINHO_QMLTESTRUNNER"], "-import", tmp,
               "-input", str(pasta / "tst_prova.qml"), *sys.argv[2:]]
        sys.exit(subprocess.call(cmd, env=dict(os.environ, QT_QPA_PLATFORM="offscreen",
                                               QT_QUICK_BACKEND="software")))
