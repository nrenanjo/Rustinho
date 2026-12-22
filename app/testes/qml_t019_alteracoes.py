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
    property var descartados: []
    property var compraGravada: null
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
    property var gravados: []
    property bool recusarCompra: false
    property string totalVenda: "10,00"
    property string saldoTeste: "10,00"
    property var parcelasTeste: []
    function parcela(id, situacao) {
        return {id:id, vendaId:"", descricao:"Venda", parcela:"1/1", vencimento:"10/01/2027", valor:"5,00", pago:"0,00",
                saldo:"5,00", juros:"", diasAtraso:0, situacao:situacao || "aberta", manual:false}
    }
    function centavos(t) { return Math.round(parseFloat(String(t).replace(",", ".")) * 100) || 0 }
    function reais(c) { return (Math.max(0, c) / 100).toFixed(2).replace(".", ",") }
    function gravar(cmd, d, chave) {
        gravados.push({cmd: cmd, chave: chave, dados: JSON.parse(JSON.stringify(d))})
        if (aceitaBaixa) return {ok:true, dados:{id:"r", valor:"9,00", troco:"0,00", cliente:"Ana", emAberto:"0,00"}}
        return {ok:false, erro:"Sem resposta"}
    }
    function chamar(cmd, d) {
        const ok = dados => ({ok: true, dados: dados})
        if (cmd === "pessoas_buscar") { buscas++; return ok({itens:[{id:"homonimo",nome:"Ana"}]}) }
        if (cmd === "etiquetas_opcoes")
            return ok({modelo:"33",barras:true,loja:false,ajusteX:0,ajusteY:0,modelos:[{id:"33",colunas:3,linhas:11},{id:"21",colunas:3,linhas:7}]})
        if (cmd === "etiqueta_previa") return ok({produtoId:d.id,nome:"Peça",preco:"10,00",codigo:"1",barras:"1"})
        if (cmd === "receber_calcular") {
            const troco = saldoTeste === "10,00" ? "0,00" : reais(centavos(d.valor) + centavos(d.desconto) - centavos(saldoTeste))
            return ok({saldo:saldoTeste,total:saldoTeste,juros:"0,00",jurosSugerido:"0,00",troco:troco,continuaDevendo:"0,00",
                       abates:[],cheques:{valor:"10,00",cheques:[],erro:""}})
        }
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
        if (cmd === "trabalho_descartar") {
            if (recusar)
                return {ok: false, erro: "Descarte recusado"}
            descartados.push(d.id)
            return ok({})
        }
        if (cmd === "numero_formatar") {
            const formatos = {"14.09":"14,09", "100,00":"100", "28.18":"28,18", "2.50":"2,5",
                              "2,50":"2,5", "14,090":"14,09", "14.090":"14.090,00", "15":"2015", "1,000":"1", "50":"50,00", "10":"10,00", "0,000":"0"}
            if (d.tipo !== "ano" && d.texto === "15") return ok({texto:"15"})
            if (d.tipo === "dinheiro" && d.texto === "0") return ok({texto:"0,00"})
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
        if (cmd === "compra_atualizar") {
            // como no núcleo: cada gravação leva as decisões dos itens, o frete, as observações e as opções
            if (recusarCompra)
                return {ok: false, campo: "freteExtra", erro: "Frete recusado"}
            if (d.itens.some(it => it.fator === "0"))
                return {ok: false, campo: "itens.0.fator", erro: "Quantas peças vêm em cada unidade da nota? (1 ou mais)"}
            const antes = chamar("compra_abrir",{id:d.id}).dados
            // o frete zero volta vazio, como no núcleo
            compraGravada = JSON.parse(JSON.stringify({freteExtra:["0", "0,00"].includes(d.freteExtra) ? "" : d.freteExtra, observacoes:d.observacoes,
                atualizarPrecos:d.atualizarPrecos, gerarPagar:d.gerarPagar,
                itens:d.itens.map((it, i) => Object.assign({}, antes.itens[i], {acao:it.acao, fator:it.fator}))}))
            return ok(Object.assign({}, antes, compraGravada))
        }
        if (cmd === "compra_abrir")
            return ok(Object.assign({id:d.id, situacao:"rascunho", numero:"1", fornecedor:"ABC", fornecedorDocumento:"", fornecedorCidade:"", natureza:"",
                       totalProdutos:"", frete:"", ipi:"", icmsSt:"", desconto:"", total:"", itens:[{id:"i",acao:"",peca:null,fator:"1",motivoPendencia:""}], duplicatas:[],
                       freteExtra:"10,00", observacoes:"Entrega", atualizarPrecos:true, gerarPagar:false,
                       assinaturaTexto:"", autorizacaoTexto:"", avisoDestinatario:"", chave:"", pendentes:0},compraGravada || {}))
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
            const total = centavos(totalVenda)
            return ok({itens:[], total:totalVenda, cliente:"Ana", erroDesconto:"", erroEncomenda:"",
                       falta: calcularFalta ? reais(total - pago) : undefined, troco: calcularFalta ? reais(pago - total) : undefined})
        }
        if (cmd === "xml_triagem")
            return ok({itens:pendenciaTeste ? [{id:pendenciaTeste.pendenciaId, destino:"nova"}] : [], porFornecedor:{},
                       contagem:{novas:1, escolhas:0, certezas:0, gerente:0}, impressao:"i"})
        if (cmd === "xml_pendencias_listar")
            return ok(pendenciaTeste ? [{id:pendenciaTeste.pendenciaId, descricao:pendenciaTeste.noXml, fornecedorDocumento:""}] : [])
        if (cmd === "xml_pendencias_pagina")
            return ok({itens:pendenciaTeste ? [pendenciaTeste] : []})
        if (cmd === "receber_cliente")
            return ok({clienteId:d.id, nome:"Ana", telefone:"", documento:"", parcelas:parcelasTeste, recebimentos:[],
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
        property string titulo: ""
        property string mensagem: ""
        function confirmar(t, m) { perguntas++; titulo = t }
        // Com `perguntaReal`, a pergunta é a do Main (extraída pela `cena`) na janelinha de verdade.
        property bool perguntaReal: false
        Dialogo { id: dialogoReal }
        PerguntaMotivo { id: motivoReal }
        function confirmarDescarteOuAnotar(t, m, d, a) {
            perguntas++; titulo = t; mensagem = m; descartar = d; anotar = a
            if (perguntaReal)
                perguntarDeVerdade(t, m, d, a)
        }
        function reavaliarValidacaoProgressiva() {}
        function encerrarValidacaoProgressiva() {}
        function iniciarValidacaoProgressiva() { return false }
        property var gerenteConcluiu: []
        function chamarGerente(cmd, dados, fim) {
            if (cmd === "trabalho_gerente_concluir") { gerenteConcluiu.push(dados.id); fim({ok:true, dados:{}}); return }
            if (cmd === "config_salvar") { Api.cfg=dados; fim({ok:true,dados:{}}); return }
            if (cmd === "produto_salvar")
                fim({ok:true, dados:Object.assign(Api.chamar("produto_abrir",{id:"salva"}).dados, {nome:dados.nome})})
        }
        property var avisos: []
        function avisar(m) { avisos.push(m) }
        property int perguntasManter: 0
        // A resposta é sempre sim; com `seguraManter`, o teste responde por `aoManter`.
        property bool seguraManter: false
        property var aoManter
        function confirmarComManter(t, m, b, acao) {
            perguntasManter++; titulo = t; mensagem = m
            if (seguraManter)
                aoManter = acao
            else
                acao()
        }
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
            Api.descartados = []; Api.compraGravada = null; Api.gravados = []; Api.recusarCompra = false
            janela.titulo = janela.mensagem = ""; janela.perguntaReal = false; janela.avisos = []
            Api.totalVenda = Api.saldoTeste = "10,00"; Api.parcelasTeste = []
            janela.seguraManter = false; janela.aoManter = null; janela.gerenteConcluiu = []
        }
        function cleanup() { Api.aceitaBaixa=false; Api.caixaVenda=false; Api.ofertaTeste=false; Api.empresaTeste=false; Api.cfg=({}); dialogoReal.close(); pilha.clear(StackView.Immediate); pagina.source = ""; wait(1) }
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
        // A saída da conferência só fala em perder alterações quando o gerente alterou algo. `aberta` é a janelinha que
        // veio aberta no rascunho; `abrir` é a que o gerente abre; `antes`/`depois` são as esperas em volta do fechar
        // (a pausa do guardar é de 600 ms).
        function test_receber_saida_da_conferencia_data() {
            return [
                {tag:"veio-aberta", aberta:"pagar", antes:700, depois:0, avisa:false},
                {tag:"veio-aberta-fecha-antes-da-pausa", aberta:"pagar", antes:0, depois:700, avisa:false},
                {tag:"veio-aberta-sai-na-hora", aberta:"pagar", antes:0, depois:0, avisa:false},
                {tag:"divida-veio-aberta", aberta:"lancar", antes:0, depois:700, avisa:false},
                {tag:"gerente-abriu", abrir:true, antes:700, depois:0, avisa:false},
                {tag:"gerente-abriu-fecha-antes-da-pausa", abrir:true, antes:0, depois:700, avisa:false},
                {tag:"reabriu", aberta:"pagar", reabrir:true, antes:700, depois:700, avisa:false},
                {tag:"descartou-com-parcelas", aberta:"pagar", editar:"2,00", antes:0, depois:700, avisa:false},
                {tag:"descartou-na-que-abriu", abrir:true, editar:"2,00", antes:700, depois:0, avisa:false},
                {tag:"mudou-parcela-e-fechou", abrir:true, parcela:true, antes:0, depois:700, avisa:true},
                {tag:"mudou-parcela-e-descartou", abrir:true, parcela:true, editar:"2,00", antes:700, depois:0, avisa:true},
                {tag:"mudou-parcela-depois-de-fechar", aberta:"pagar", parcelaDepois:true, antes:0, depois:0, avisa:true}
            ]
        }
        function test_receber_saida_da_conferencia(d) {
            const divida = d.aberta === "lancar"
            Api.parcelasTeste = [Api.parcela("p1"), Api.parcela("p2")]
            const t = pilha.push("rustinho/TelaReceber.qml", {trabalhoDesativadoId:"td", rascunhoRecuperado:{resumo:{id:"orig"},
                estado:{clienteId:"c", marcadas:["p1","p2"], busca:"", todas:false, pagarAberto:d.aberta === "pagar",
                        pagar:d.aberta === "pagar" ? {forma:"dinheiro", desconto:"", juros:"", valor:"10,00", chave:"k"} : null,
                        lancarAberto:divida, lancar:divida ? {cliente:"c", clienteNome:"Ana", campoCliente:"Ana", descricao:"",
                        valor:"", parcelas:"1", vencimento:"", chave:"k"} : null}}}, StackView.Immediate)
            wait(50)
            compare(t.marcadas, ["p1","p2"])
            if (d.parcela)
                t.marcar("p2", false)
            const passar = () => {
                const p = r2_janelinha(divida ? "Lançar dívida" : "pagar")
                verify(!!p && p.opened)
                wait(d.antes)
                if (!d.parcela)
                    compare(t.rascunhoFalhou, false, "só abrir não é mudança")
                if (d.editar) {
                    editar(localizar("Desconto", t.Overlay.overlay), d.editar)
                    t.guardarRascunhoAgora()
                    compare(t.rascunhoFalhou, true, "o preenchimento do gerente conta enquanto está na tela")
                }
                voltarDoPopup(t)
                tryVerify(() => !p.opened)
                compare(janela.perguntasManter, d.editar ? 1 : 0)
                if (!d.parcela)
                    compare(t.rascunhoFalhou, false, "logo depois de fechar")
                wait(d.depois)
                compare(t.rascunhoFalhou, !!d.parcela, "depois de fechar")
            }
            if (d.abrir)
                t.abrirPagamento()
            passar()
            if (d.reabrir) {
                t.abrirPagamento()
                passar()
            }
            if (d.parcelaDepois)
                t.marcar("p2", false)
            compare(janela.titulo, d.editar ? "Descartar alterações do preenchimento?" : "")
            janela.titulo = ""
            t.aoEsc()
            compare(janela.titulo, d.avisa ? "Voltar sem guardar as alterações?" : "Manter trabalho guardado e voltar?")
            compare(Api.guardas, [], "a conferência não guarda por cima do original")
            compare(Api.concluidos, [], "o original continua")
            compare(Api.descartados, [])
        }
        // O rascunho veio com a janelinha preenchida: fechar sem tocar não pergunta, e reabrir traz sempre o que veio
        // (nunca o valor cheio), também depois do Descartar.
        function conferenciaPreenchida(d) {
            Api.parcelasTeste = [Api.parcela("p1"), Api.parcela("p2")]
            return pilha.push("rustinho/TelaReceber.qml", {trabalhoDesativadoId:"td", rascunhoRecuperado:{resumo:{id:"orig"},
                estado:{clienteId:"c", marcadas:["p1","p2"], busca:"", todas:false,
                        pagarAberto:!!d.pagar, pagar:d.pagar || null, lancarAberto:!!d.lancar, lancar:d.lancar || null}}},
                StackView.Immediate)
        }
        function pagarVeio(mudancas) {
            return Object.assign({valor:"10,00", juros:"", desconto:"", forma:"dinheiro", chave:"k-orig", saldo:"10,00",
                cheques:{quantidade:"1", primeiroBomPara:"", banco:"", numero:"", prazo:"vista"}}, mudancas)
        }
        function test_receber_conferencia_preenchida_data() {
            const mudar = ["Desconto", "3,00"]
            return [
                {tag:"desconto", pagar:pagarVeio({desconto:"2,00", valor:"8,00"}), mudar:mudar},
                {tag:"pix", pagar:pagarVeio({forma:"pix"}), mudar:mudar},
                {tag:"cartao", pagar:pagarVeio({forma:"credito"}), mudar:mudar},
                {tag:"valor-parcial", pagar:pagarVeio({valor:"4,00"}), mudar:mudar},
                {tag:"cheque", pagar:pagarVeio({forma:"cheque", juros:"1,00", cheques:{quantidade:"3", primeiroBomPara:"10/01/2027",
                    banco:"Itaú", numero:"000123", prazo:""}}), mudar:["Banco", "Outro"]},
                {tag:"tirar-o-que-veio", pagar:pagarVeio({desconto:"2,00"}), mudar:["Desconto", ""]},
                {tag:"divida", lancar:{cliente:"c", clienteNome:"Ana", campoCliente:"Ana", descricao:"Freio", valor:"50,00",
                    parcelas:"3", vencimento:"05/01/2027", chave:"k-orig"}, mudar:["Do que é", "Outra"]}
            ]
        }
        function test_receber_conferencia_preenchida(d) {
            const t = conferenciaPreenchida(d), divida = !!d.lancar
            const naTela = () => divida ? t.coletarRetrato().lancar : t.coletarRetrato().pagar
            const aberta = () => {
                tryVerify(() => naTela() !== null)
                const p = r2_janelinha(divida ? "Lançar dívida" : "pagar")
                verify(!!p)
                compare(naTela(), d.lancar || d.pagar, "o que veio no rascunho")
                return p
            }
            const fechar = p => { voltarDoPopup(t); tryVerify(() => !p.opened) }
            const reabrir = () => {
                if (divida)
                    procurar(t, i => i.text === "Lançar dívida" && typeof i.clicked === "function").clicked()
                else
                    t.abrirPagamento()
                return aberta()
            }
            let p = aberta()
            wait(700)
            verify(janela.guardarRascunhosDaPilha(), "nada a perder")
            fechar(p)
            compare(janela.perguntasManter, 0, "fechar sem tocar não pergunta")
            p = reabrir()
            fechar(p)
            compare(janela.perguntasManter, 0, "reabrir e fechar também não")
            p = reabrir()
            editar(localizar(d.mudar[0], t.Overlay.overlay), d.mudar[1])
            verify(!janela.guardarRascunhosDaPilha(), "a mudança do gerente conta")
            fechar(p)
            compare(janela.perguntasManter, 1)
            compare(janela.titulo, "Descartar alterações do preenchimento?")
            p = reabrir()
            fechar(p)
            compare(janela.perguntasManter, 1, "o Descartar devolveu o que veio")
            t.aoEsc()
            compare(janela.titulo, "Manter trabalho guardado e voltar?")
            compare(janela.perguntas, 1)
            compare(Api.guardas, [])
            compare(Api.concluidos, [], "o original continua")
            compare(Api.descartados, [])
        }
        // Depois do Descartar, o que se recebe é o combinado do rascunho, com a chave dele.
        function test_receber_conferencia_recebe_o_combinado() {
            const t = conferenciaPreenchida({pagar:pagarVeio({desconto:"2,00", valor:"8,00", forma:"pix"})})
            tryVerify(() => t.coletarRetrato().pagarAberto)
            const p = r2_janelinha("pagar")
            editar(localizar("Desconto", t.Overlay.overlay), "")
            voltarDoPopup(t)
            tryVerify(() => !p.opened)
            t.abrirPagamento()
            tryVerify(() => p.opened)
            Api.aceitaBaixa = true
            p.concluir()
            compare(Api.gravados.length, 1)
            const g = Api.gravados[0]
            compare([g.cmd, g.chave, g.dados.valor, g.dados.desconto, g.dados.forma, g.dados.trabalhoId],
                    ["receber_baixar", "k-orig", "8,00", "2,00", "pix", "td"])
            // A operação terminou: o recebimento seguinte é outro, sem o preenchimento do rascunho.
            tryVerify(() => !p.opened)
            for (const j of janela.janelinhasAbertas.slice())
                j.close()
            tryCompare(janela.janelinhasAbertas, "length", 0)
            t.abrirPagamento()
            tryVerify(() => p.opened)
            compare(t.coletarRetrato().pagar.desconto, "")
            compare(t.coletarRetrato().pagar.valor, "10,00")
            verify(t.coletarRetrato().pagar.chave !== "k-orig")
        }
        // Com outras parcelas, o combinado volta com um aviso na janelinha; marcar de novo as mesmas não é mudança.
        function test_receber_conferencia_parcelas_data() { return [{tag:"mudou", muda:true}, {tag:"desfez", muda:false}] }
        function test_receber_conferencia_parcelas(d) {
            const t = conferenciaPreenchida({pagar:pagarVeio({desconto:"2,00", valor:"8,00"})})
            tryVerify(() => t.coletarRetrato().pagarAberto)
            const p = r2_janelinha("pagar")
            compare(p.erro, "")
            voltarDoPopup(t)
            tryVerify(() => !p.opened)
            t.marcar("p1", false)
            if (!d.muda)
                t.marcar("p1", true)
            t.abrirPagamento()
            tryVerify(() => p.opened)
            compare(t.coletarRetrato().pagar.valor, "8,00")
            compare(t.coletarRetrato().pagar.desconto, "2,00")
            const aviso = procurar(t.Overlay.overlay, i => i.ehAviso === true && i.visible && typeof i.text === "string"
                                   && i.text.indexOf("As parcelas marcadas mudaram") === 0)
            compare(!!aviso, d.muda)
            voltarDoPopup(t)
            tryVerify(() => !p.opened)
            compare(janela.perguntasManter, 0)
            t.aoEsc()
            compare(janela.titulo, d.muda ? "Voltar sem guardar as alterações?" : "Manter trabalho guardado e voltar?")
        }
        // O rascunho volta e a dívida já é outra: parcela marcada que alguém recebeu, ou o total que baixou. O valor
        // antigo daria troco indevido: a janelinha pede para conferir, para quem fez o rascunho e para o gerente.
        function test_receber_rascunho_de_outra_divida_data() {
            const uma = "1 parcela do rascunho já não está em aberto.", duas = "2 parcelas do rascunho já não estão em aberto."
            const casos = [
                {tag:"paga", marcadas:["p1","p2"], abertas:["p2"], saldo:"5,00", aviso:uma},
                {tag:"paga-na-lista-toda", marcadas:["p1","p2"], abertas:["p2"], pagas:["p1"], saldo:"5,00", aviso:uma},
                {tag:"nenhuma-sobrou", marcadas:["p1","p2"], abertas:["p3"], saldo:"0,00", aviso:duas},
                {tag:"tudo-baixou", marcadas:[], abertas:["p2"], saldo:"5,00", aviso:"A dívida mudou depois que o rascunho foi guardado."},
                {tag:"tudo-subiu", marcadas:[], abertas:["p1","p2","p3"], saldo:"15,00", aviso:""},
                {tag:"igual", marcadas:["p1","p2"], abertas:["p1","p2"], saldo:"10,00", aviso:""},
                {tag:"so-marcadas", fechado:true, marcadas:["p1","p2"], abertas:["p2"], saldo:"5,00", aviso:uma},
                {tag:"so-marcadas-igual", fechado:true, marcadas:["p1","p2"], abertas:["p1","p2"], saldo:"10,00", aviso:""}
            ]
            return [].concat(...casos.map(c => [false, true].map(g => Object.assign({}, c, {gerente:g, tag:c.tag + (g ? "-gerente" : "")}))))
        }
        function test_receber_rascunho_de_outra_divida(d) {
            Api.parcelasTeste = d.abertas.map(p => Api.parcela(p)).concat((d.pagas || []).map(p => Api.parcela(p, "paga")))
            Api.saldoTeste = d.saldo
            const estado = {clienteId:"c", marcadas:d.marcadas, busca:"", todas:!!d.pagas, pagarAberto:!d.fechado,
                            pagar:d.fechado ? null : pagarVeio({}), lancarAberto:false, lancar:null}
            const abrirTela = est => pilha.push("rustinho/TelaReceber.qml", {trabalhoDesativadoId:d.gerente ? "td" : "",
                rascunhoRecuperado:{resumo:{id:"orig"}, estado:est}}, StackView.Immediate)
            const conferir = d.aviso ? d.aviso + " Confira o desconto e o valor, que vieram do rascunho." : ""
            const naJanelinha = t => procurar(t.Overlay.overlay, i => i.ehAviso === true && i.visible && i.text === conferir)
            let t = abrirTela(estado)
            if (d.fechado) {
                wait(50)
                compare(janela.avisos.filter(m => m.indexOf("rascunho") >= 0), d.aviso ? [d.aviso] : [])
                compare(t.marcadas, d.marcadas, "a escolha não vira \"receber tudo\"")
                return
            }
            tryVerify(() => t.coletarRetrato().pagarAberto)
            const p = r2_janelinha("pagar")
            compare(p.erro, conferir)
            compare(!!naJanelinha(t), conferir !== "")
            compare(t.coletarRetrato().pagar.valor, "10,00", "nada do que veio se perde")
            if (d.gerente) {
                voltarDoPopup(t)
                tryVerify(() => !p.opened)
                t.abrirPagamento()
                tryVerify(() => p.opened)
                compare(p.erro, conferir, "reabrir avisa de novo")
                return
            }
            // Guardado de novo sem acertar o valor, o rascunho avisa outra vez.
            wait(700)
            verify(Api.guardas.length > 0)
            const guardado = Api.guardas[Api.guardas.length - 1].estado
            pilha.clear(StackView.Immediate)
            wait(50)
            t = abrirTela(guardado)
            tryVerify(() => t.coletarRetrato().pagarAberto)
            compare(r2_janelinha("pagar").erro, conferir)
            // Com o valor acertado, o próximo rascunho já vale para a dívida de agora.
            if (d.tag === "tudo-baixou") {
                const c = procurar(t.Overlay.overlay, i => typeof i.rotulo === "string" && i.rotulo.indexOf("Valor pago") === 0)
                editar(c, "5,00")
                compare(t.coletarRetrato().pagar.saldo, "5,00")
            }
        }
        // O gerente confere um rascunho e, no meio, faz a outra operação do Receber para o mesmo cliente: ela não leva
        // o ID do rascunho nem o conclui. A operação do rascunho, sim.
        function test_receber_conferencia_outra_operacao_data() {
            const divida = {cliente:"c", clienteNome:"Ana", campoCliente:"Ana", descricao:"Freio", valor:"50,00",
                            parcelas:"3", vencimento:"05/01/2027", chave:"k-orig"}
            return [
                {tag:"recebimento-lanca-divida", pagar:pagarVeio({desconto:"2,00", valor:"8,00"}), outra:"divida"},
                {tag:"so-parcelas-lanca-divida", outra:"divida"},
                {tag:"so-parcelas-mudadas-lanca-divida", outra:"divida", desmarcar:true},
                {tag:"divida-recebe", lancar:divida, outra:"recebimento"},
                {tag:"divida-recebe-as-parcelas", lancar:divida, outra:"recebimento", paga:true}
            ]
        }
        function test_receber_conferencia_outra_operacao(d) {
            const t = conferenciaPreenchida(d)
            Api.aceitaBaixa = true
            const janelinha = op => r2_janelinha(op === "divida" ? "Lançar dívida" : "pagar")
            const fecharTudo = () => {
                for (const j of janela.janelinhasAbertas.slice())
                    j.close()
                tryCompare(janela.janelinhasAbertas, "length", 0)
            }
            const abrirOp = op => {
                if (op === "divida")
                    procurar(t, i => i.text === "Lançar dívida" && typeof i.clicked === "function").clicked()
                else
                    t.abrirPagamento()
                tryVerify(() => !!janelinha(op) && janelinha(op).opened)
                return janelinha(op)
            }
            if (d.pagar || d.lancar) {
                tryVerify(() => janela.janelinhasAbertas.length === 1)
                wait(50)
                voltarDoPopup(t)
                tryCompare(janela.janelinhasAbertas, "length", 0)
            }
            if (d.desmarcar)
                t.marcar("p2", false)
            // A outra operação.
            let p = abrirOp(d.outra)
            const chave = p.chave
            verify(chave !== "k-orig")
            if (d.outra === "divida") {
                p.cliente = "c"
                editar(localizar("Do que é", t.Overlay.overlay), "Outra dívida")
                editar(localizar("Valor", t.Overlay.overlay), "7,00")
            } else if (d.paga) {
                Api.parcelasTeste = [Api.parcela("p3")]
            }
            if (d.outra === "divida")
                p.salvar()
            else
                p.concluir()
            compare(Api.gravados.length, 1)
            compare([Api.gravados[0].cmd, Api.gravados[0].dados.trabalhoId],
                    [d.outra === "divida" ? "receber_lancar" : "receber_baixar", ""], "a outra operação vai sem o rascunho")
            compare(janela.gerenteConcluiu, [], "e não conclui o rascunho")
            compare(t.trabalhoDesativadoId, "td", "a conferência continua")
            compare(p.chave, "", "a próxima leva outra chave")
            compare(t.rascunhoFalhou, !!d.desmarcar)
            tryVerify(() => !p.opened)
            fecharTudo()
            wait(700)
            compare(t.rascunhoFalhou, !!d.desmarcar)
            t.aoEsc()
            compare(janela.titulo, d.desmarcar ? "Voltar sem guardar as alterações?" : "Manter trabalho guardado e voltar?",
                    "só o que o gerente mudou conta")
            // A operação do rascunho conclui o rascunho, com a chave dele.
            const propria = d.outra === "divida" ? "recebimento" : "divida"
            p = abrirOp(propria)
            if (d.lancar)
                compare(t.coletarRetrato().lancar, d.lancar, "o que veio no rascunho continua")
            else if (d.pagar)
                compare(t.coletarRetrato().pagar, d.pagar, "o que veio no rascunho continua")
            if (propria === "divida")
                p.salvar()
            else
                p.concluir()
            compare(Api.gravados.length, 2)
            compare([Api.gravados[1].cmd, Api.gravados[1].dados.trabalhoId],
                    [propria === "divida" ? "receber_lancar" : "receber_baixar", "td"])
            if (d.lancar || d.pagar)
                compare(Api.gravados[1].chave, "k-orig")
            compare(janela.gerenteConcluiu, ["td"])
            compare(t.trabalhoDesativadoId, "")
            fecharTudo()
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
        // O Descartar da conferência só tira o lembrete e o que falta gravar; o que já foi gravado fica na nota, e a
        // pergunta diz isso.
        function test_compra_descartar_mantem_o_gravado() {
            const frete = "Frete pago à parte", obs = "Ex.: faltou 1 jogo de pastilha, fornecedor vai mandar"
            const t = abrir("Compra", {compraId:"n"})
            verify(t.gravar(0, {acao:"ignorar", produtoId:""}))
            t.parte = "nota"
            localizar("Atualizar o preço de revenda pelo % de lucro de cada peça").click()
            editar(localizar(frete), "12,00")
            editar(localizar(obs), "Guardada")
            procurar(t, i => i.text === "Guardar observação" && typeof i.clicked === "function").clicked()
            editar(localizar(obs), "Guardada e mais isto")
            tryCompare(t, "rascunhoId", "auto")
            seta(true)
            compare(janela.titulo, "Descartar alterações da conferência?")
            // A observação digitada depois da última gravação ainda não está na nota, e a pergunta não diz que está.
            compare(janela.mensagem, "O que já foi gravado (escolhas, frete e demais opções) continua na nota, em Compras. "
                    + "Descartar perde só o que falta gravar: a observação digitada. Anotar guarda tudo num lembrete nos Rascunhos.")
            janela.descartar()
            compare(Api.descartados, ["auto"], "o lembrete sai")
            compare(janela.voltas, 1)
            const novo = abrir("Compra", {compraId:"n"})
            compare(novo.compra.itens[0].acao, "ignorar", "a escolha da peça continua")
            compare(localizar(frete).texto, "12,00")
            compare(localizar("Atualizar o preço de revenda pelo % de lucro de cada peça").checked, false)
            compare(localizar(obs).texto, "Guardada", "só se perde o que faltava gravar")
            seta(false)
        }
        // A pergunta diz o que está e o que não está na nota naquela hora.
        function test_compra_pergunta_diz_o_que_falta_data() {
            const tudo = "(escolhas, frete, observações e demais opções)"
            return [
                {tag:"so-digitou", obs:"Nova", gravado:"(escolhas, frete e demais opções)", falta:"a observação digitada"},
                {tag:"guardou", obs:"Nova", guardar:true, gravado:tudo, falta:""},
                {tag:"outra-gravacao-levou", obs:"Nova", escolha:true, gravado:tudo, falta:""},
                {tag:"so-espacos", escolha:true, obsDepois:"Entrega  ", gravado:tudo, falta:""},
                {tag:"rascunho-de-antes", rascunho:{freteExtra:"35", observacoes:"Nova", atualizarPrecos:false},
                 gravado:"(escolhas)", falta:"o frete digitado, a observação digitada e as opções marcadas"},
                {tag:"recusado", obs:"Nova", recusar:true, frete:"9", gravado:"(escolhas e demais opções)",
                 falta:"o frete digitado e a observação digitada"},
                {tag:"frete-com-o-cursor", obs:"Nova", frete:"35", gravado:tudo, falta:""}
            ]
        }
        function test_compra_pergunta_diz_o_que_falta(d) {
            const obs = "Ex.: faltou 1 jogo de pastilha, fornecedor vai mandar"
            const t = abrir("Compra", Object.assign({compraId:"n"},
                d.rascunho ? {rascunhoRecuperado:{estado:d.rascunho, resumo:{id:"auto"}}} : {}))
            t.parte = "nota"
            if (d.obs)
                editar(localizar(obs), d.obs)
            if (d.guardar)
                procurar(t, i => i.text === "Guardar observação" && typeof i.clicked === "function").clicked()
            if (d.escolha)
                verify(t.gravar(0, {acao:"ignorar", produtoId:""}))
            if (d.obsDepois)
                editar(localizar(obs), d.obsDepois)
            Api.recusarCompra = !!d.recusar
            if (d.frete) {
                const c = localizar("Frete pago à parte")
                janela.requestActivate()
                tryCompare(janela, "active", true)
                c.entrada.forceActiveFocus()
                tryCompare(c.entrada, "activeFocus", true)
                editar(c, d.frete)
            }
            t.aoEsc()
            compare(janela.titulo, "Descartar alterações da conferência?", "a falha não prende a pessoa na tela")
            compare(janela.mensagem, "O que já foi gravado " + d.gravado + " continua na nota, em Compras. "
                    + (d.falta ? "Descartar perde só o que falta gravar: " + d.falta + ". " : "Descartar só tira o lembrete dos Rascunhos. ")
                    + "Anotar guarda tudo num lembrete nos Rascunhos.")
            if (d.frete && !d.recusar) {
                compare(Api.compraGravada.freteExtra, "35")
                compare(Api.compraGravada.observacoes, "Nova", "a gravação do frete levou a observação")
            }
        }
        // O frete digitado: a pergunta tira o foco do campo, e sair do campo grava. Fica na nota, como a pergunta diz.
        function test_compra_frete_digitado_fica_na_nota() {
            janela.perguntaReal = true
            const t = abrir("Compra", {compraId:"n"})
            t.parte = "nota"
            const c = localizar("Frete pago à parte")
            janela.requestActivate()
            tryCompare(janela, "active", true)
            c.entrada.forceActiveFocus()
            tryCompare(c.entrada, "activeFocus", true)
            c.entrada.selectAll()
            for (const letra of "35")
                keyClick(letra)
            compare(Api.compraGravada, null, "ainda falta gravar")
            t.aoEsc()
            tryVerify(() => dialogoReal.opened)
            tryVerify(() => Api.compraGravada !== null)
            compare(Api.compraGravada.freteExtra, "35")
            botaoDaPergunta("Descartar").clicked()
            tryVerify(() => !dialogoReal.opened)
            compare(abrir("Compra", {compraId:"n"}).compra.freteExtra, "35")
        }
        readonly property string dicaObs: "Ex.: faltou 1 jogo de pastilha, fornecedor vai mandar"
        function cursorEm(c) {
            janela.requestActivate()
            tryCompare(janela, "active", true)
            c.entrada.forceActiveFocus()
            tryCompare(c.entrada, "activeFocus", true)
        }
        // Frete zero e campo vazio são a mesma coisa na nota.
        function test_compra_frete_zero_data() {
            return [
                {tag:"zero-no-vazio", tinha:"", digita:"0", obs:"", pergunta:false, grava:false},
                {tag:"zero-com-centavos-no-vazio", tinha:"", digita:"0,00", obs:"", pergunta:false, grava:false},
                {tag:"zero-no-vazio-com-observacao", tinha:"", digita:"0", obs:"Nova", pergunta:true, grava:false,
                 mensagem:"O que já foi gravado (escolhas, frete e demais opções) continua na nota, em Compras. "
                          + "Descartar perde só o que falta gravar: a observação digitada. "},
                {tag:"tirou-o-frete", tinha:"10,00", digita:"0", obs:"Nova", pergunta:true, grava:true,
                 mensagem:"O que já foi gravado (escolhas, frete, observações e demais opções) continua na nota, em Compras. "
                          + "Descartar só tira o lembrete dos Rascunhos. "}
            ]
        }
        function test_compra_frete_zero(d) {
            Api.compraGravada = {freteExtra:d.tinha}
            const t = abrir("Compra", {compraId:"n"})
            t.parte = "nota"
            if (d.obs)
                editar(localizar(dicaObs), d.obs)
            const c = localizar("Frete pago à parte")
            cursorEm(c)
            editar(c, d.digita)
            t.aoEsc()
            compare(janela.perguntas, d.pergunta ? 1 : 0)
            compare(janela.voltas, d.pergunta ? 0 : 1)
            if (d.pergunta)
                compare(janela.mensagem, d.mensagem + "Anotar guarda tudo num lembrete nos Rascunhos.")
            compare(Api.compraGravada.observacoes !== undefined, d.grava)
            if (d.grava) {
                compare(Api.compraGravada.freteExtra, "")
                compare(Api.compraGravada.observacoes, "Nova")
            }
        }
        // A quantidade de um item com o cursor nela: sair do campo grava e leva a observação junto. Recusada, a tela
        // fica com o aviso e o campo volta ao que está na nota; o Esc seguinte pergunta como sempre.
        function compraComQuantidade(props) {
            Api.compraGravada = {itens:[{id:"i", acao:"nova", peca:null, fator:"1", motivoPendencia:"", unidade:"CX", quantidade:"1",
                                         quantidadePecas:"1", ordem:1, descricao:"Peça", codigoFornecedor:"1"}]}
            const t = abrir("Compra", Object.assign({compraId:"n"}, props || {}))
            const l = procurar(t, i => typeof i.desfazerFator === "function" || (typeof i.focarFator === "function" && i.item !== undefined))
            verify(!!l)
            const c = procurar(l, i => i.maximo === 8 && i.texto !== undefined && !!i.entrada)
            verify(!!c && c.visible)
            compare(c.texto, "1")
            return {t:t, c:c}
        }
        function test_compra_quantidade_com_o_cursor_data() {
            return [{tag:"grava", digita:"12", obs:"Nova"}, {tag:"so-a-quantidade", digita:"12", obs:""},
                    {tag:"recusada", digita:"0", obs:"Nova", recusada:true}, {tag:"recusada-sozinha", digita:"0", obs:"", recusada:true}]
        }
        function test_compra_quantidade_com_o_cursor(d) {
            const {t, c} = compraComQuantidade()
            if (d.obs)
                editar(localizar(dicaObs), d.obs)
            cursorEm(c)
            editar(c, d.digita)
            t.aoEsc()
            if (d.recusada) {
                compare(janela.avisos, ["Quantas peças vêm em cada unidade da nota? (1 ou mais)"])
                compare(janela.perguntas, 0)
                compare(janela.voltas, 0, "a pessoa vê a recusa antes de sair")
                compare(c.texto, "1", "o campo mostra o que está na nota")
                t.aoEsc()
                compare(janela.avisos.length, 1)
                if (!d.obs) {
                    compare([janela.perguntas, janela.voltas], [0, 1])
                    return
                }
            } else {
                compare(Api.compraGravada.itens[0].fator, "12")
                compare(Api.compraGravada.observacoes, d.obs || "Entrega")
            }
            compare(janela.titulo, "Descartar alterações da conferência?")
            compare(janela.mensagem, d.recusada
                    ? "O que já foi gravado (escolhas, frete e demais opções) continua na nota, em Compras. "
                      + "Descartar perde só o que falta gravar: a observação digitada. Anotar guarda tudo num lembrete nos Rascunhos."
                    : "O que já foi gravado (escolhas, frete, observações e demais opções) continua na nota, em Compras. "
                      + "Descartar só tira o lembrete dos Rascunhos. Anotar guarda tudo num lembrete nos Rascunhos.")
        }
        // Conferência do gerente: as escolhas vão direto para a nota; a observação digitada e não guardada se perde.
        function test_compra_conferencia_observacao_data() {
            return [
                {tag:"so-abriu", avisa:false},
                {tag:"digitou", obs:"Do gerente", avisa:true},
                {tag:"digitou-e-guardou", obs:"Do gerente", guardar:true, avisa:false},
                {tag:"so-escolheu", escolha:true, avisa:false},
                {tag:"outra-gravacao-levou", obs:"Do gerente", escolha:true, avisa:false},
                {tag:"a-do-rascunho", rascunho:"De quem saiu", avisa:false},
                {tag:"sobre-a-do-rascunho", rascunho:"De quem saiu", obs:"De quem saiu e mais isto", avisa:true},
                {tag:"desfez", rascunho:"De quem saiu", obs:"De quem saiu ", avisa:false},
                {tag:"com-o-cursor-na-quantidade", obs:"Do gerente", fator:"12", avisa:false}
            ]
        }
        function test_compra_conferencia_observacao(d) {
            const {t, c} = compraComQuantidade({trabalhoDesativadoId:"td", rascunhoRecuperado:{resumo:{id:"orig"},
                estado:{freteExtra:"35", observacoes:d.rascunho || "Entrega", atualizarPrecos:false}}})
            compare(t.alterado, true, "o rascunho já veio diferente da nota")
            if (d.obs)
                editar(localizar(dicaObs), d.obs)
            if (d.guardar)
                procurar(t, i => i.text === "Guardar observação" && typeof i.clicked === "function").clicked()
            if (d.escolha)
                verify(t.gravar(0, {acao:"ignorar", produtoId:""}))
            if (d.fator) {
                cursorEm(c)
                editar(c, d.fator)
            }
            janela.seguraManter = true
            t.aoEsc()
            compare(janela.titulo, d.avisa ? "Voltar sem guardar as alterações?" : "Manter trabalho guardado e voltar?")
            compare(janela.voltas, 0, "só sai com a resposta")
            if (d.avisa) {
                compare(janela.mensagem, "O trabalho original continuará guardado nos Rascunhos. A observação que você digitou e não "
                        + "guardou será perdida. O que já foi gravado continua na nota, em Compras.")
                janela.aoManter()
                compare(janela.voltas, 1)
            }
            if (d.fator)
                compare([Api.compraGravada.itens[0].fator, Api.compraGravada.observacoes], ["12", "Do gerente"])
            compare(Api.guardas, [])
            compare(Api.descartados, [])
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

        // A venda com o carrinho cheio, com a pergunta e a janelinha de verdade.
        function botaoDaPergunta(texto) {
            const b = procurar(dialogoReal.contentItem, i => i.text === texto && typeof i.clicked === "function")
            verify(!!b && b.visible, texto)
            return b
        }
        // O que o manual promete em "Enter sem susto", na janelinha de verdade.
        function test_enter_nas_perguntas_data() {
            return [{tag:"anotar", outro:"Anotar", tecla:0, fez:"outro"}, {tag:"tab-ate-o-descartar", outro:"Anotar", tecla:Qt.Key_Tab, fez:"descartar"},
                    {tag:"ficar", outro:"Continuar editando", tecla:0, fez:"outro"}, {tag:"so-vermelho", outro:"", tecla:0, fez:""}]
        }
        function test_enter_nas_perguntas(d) {
            let fez = ""
            janela.requestActivate()
            tryCompare(janela, "active", true)
            dialogoReal.prepararPergunta("Descartar?", "", "Descartar", () => { fez = "descartar" }, "perigo")
            dialogoReal.textoOutro = d.outro
            dialogoReal.aoOutro = () => { fez = "outro" }
            dialogoReal.open()
            tryVerify(() => dialogoReal.opened)
            if (d.tecla)
                keyClick(d.tecla)
            keyClick(Qt.Key_Return)
            compare(fez, d.fez)
            compare(dialogoReal.opened, d.fez === "")
        }
        function test_enter_no_motivo_confirma() {
            let motivo = ""
            janela.requestActivate()
            tryCompare(janela, "active", true)
            motivoReal.perguntar("Estornar o pagamento?", "", "Estornar", m => { motivo = m; return {ok:true} })
            tryVerify(() => motivoReal.opened)
            for (const letra of "erro")
                keyClick(letra)
            keyClick(Qt.Key_Return)
            compare(motivo, "erro")
            tryVerify(() => !motivoReal.opened)
        }
        function vendaCheia() {
            const t = pilha.push("rustinho/TelaVender.qml", {}, StackView.Immediate)
            for (const [id, qtd] of [["p1","2"], ["p2","1,5"], ["p3","4"]])
                t.adicionar(id, qtd)
            t.mudarItem(0, "preco", "9,90")
            t.mudarItem(1, "desconto", "10%")
            t.mudarItem(2, "encomendar", true)
            editar(localizar("Nome, CPF, telefone ou placa", t), "Bia")
            editar(localizar("Desconto na venda", t), "5,00")
            compare(t.carrinho.length, 3)
            tryCompare(t, "rascunhoId", "auto")
            janela.perguntaReal = true
            return t
        }
        function test_venda_cheia_anotar_data() { return [{tag:"seta"}, {tag:"esc"}] }
        function test_venda_cheia_anotar(d) {
            const t = vendaCheia(), antes = JSON.parse(JSON.stringify(t.coletarRetrato()))
            const perguntar = () => {
                janela.requestActivate()
                tryCompare(janela, "active", true)
                janela.perguntas = 0
                if (d.tag === "seta") seta(true); else t.aoEsc(false)
                tryVerify(() => dialogoReal.opened)
                compare(dialogoReal.titulo, "Descartar alterações da venda?")
                tryCompare(botaoDaPergunta("Anotar"), "activeFocus", true)
            }
            // O núcleo recusou: a pessoa fica na tela com tudo.
            perguntar()
            Api.recusarGuarda = true
            keyClick(Qt.Key_Return)
            tryVerify(() => !dialogoReal.opened)
            compare(janela.voltas, 0, "sem guardar, não volta")
            compare(t.coletarRetrato(), antes)
            verify(janela.avisos.some(m => m.indexOf("continua aqui") >= 0), JSON.stringify(janela.avisos))
            Api.recusarGuarda = false
            // Desistir da pergunta (o Esc da janelinha) também não mexe em nada.
            perguntar()
            keyClick(Qt.Key_Escape)
            tryVerify(() => !dialogoReal.opened)
            compare(janela.voltas, 0)
            compare(t.coletarRetrato(), antes)
            // O Enter anota.
            const n = Api.guardas.length
            perguntar()
            keyClick(Qt.Key_Return)
            tryCompare(janela, "voltas", 1)
            compare(Api.guardas.length, n + 1)
            const r = Api.guardas[n]
            compare(r.anotar, true)
            compare(r.id, "auto", "o mesmo rascunho, sem duplicar")
            compare(r.estado, antes, "a venda inteira vai aos Rascunhos")
            verify(janela.avisos.some(m => m === "Anotado nos Rascunhos."))
            compare(Api.descartados, [])
            compare(Api.concluidos, [])
            pilha.clear(StackView.Immediate)
            const novo = pilha.push("rustinho/TelaVender.qml",
                {rascunhoRecuperado:{estado:r.estado, resumo:{id:"auto", resumoSha256:"resumo"}}}, StackView.Immediate)
            compare(novo.carrinho, antes.carrinho)
            compare(localizar("Nome, CPF, telefone ou placa", novo).texto, "Bia")
            compare(localizar("Desconto na venda", novo).texto, "5,00")
        }
        function test_venda_cheia_descartar() {
            const t = vendaCheia(), antes = JSON.parse(JSON.stringify(t.coletarRetrato()))
            const descartar = () => {
                janela.perguntas = 0
                seta(true)
                tryVerify(() => dialogoReal.opened)
                mouseClick(botaoDaPergunta("Descartar"))
                tryVerify(() => !dialogoReal.opened)
            }
            // O núcleo recusou o descarte: a venda continua na tela e nos Rascunhos.
            Api.recusar = true
            descartar()
            compare(t.coletarRetrato(), antes)
            compare(t.rascunhoId, "auto")
            compare(Api.descartados, [])
            Api.recusar = false
            const n = Api.guardas.length
            descartar()
            compare(Api.descartados, ["auto"])
            compare(t.carrinho, [])
            compare(t.rascunhoId, "")
            compare(t.clienteId, "")
            compare(localizar("Nome, CPF, telefone ou placa", t).texto, "")
            compare(localizar("Desconto na venda", t).texto, "")
            compare(janela.voltas, 0, "a venda limpa continua na tela")
            wait(700)
            compare(Api.guardas.length, n, "a venda descartada não volta aos Rascunhos")
            janela.perguntas = 0
            seta(false)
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
        // Conferência do gerente: o pagamento e o orçamento que vieram preenchidos no rascunho.
        function test_venda_conferencia_data() {
            return [
                {tag:"dividido", editar:[["Dinheiro","4"],["Pix","6"]], mudar:["Pix","9"]},
                {tag:"parcial", editar:[["Dinheiro","4"]], mudar:["Dinheiro","9"]},
                {tag:"cheque", editar:[["Dinheiro",""],["Cheque","10"],["@Nº do 1º cheque","000123"],["@Cheques","3"]], mudar:["@Banco","Itaú"]},
                {tag:"crediario", editar:[["Dinheiro",""],["Crediário","10"],["@Parcelas","3"],["@1º vencimento","05/01/2027"]], mudar:["@Parcelas","5"]},
                {tag:"orcamento-obs", orcamento:true, editar:[["@Observações","Entregar na sexta"]], mudar:["@Observações","Outra"]},
                {tag:"orcamento-validade", orcamento:true, editar:[["@Válido por","12"]], mudar:["@Válido por","30"]}
            ]
        }
        function test_venda_conferencia(d) {
            const achar = n => n[0] === "@" ? localizar(n.slice(1), pilha.currentItem.Overlay.overlay)
                                            : campoForma(pilha.currentItem.Overlay.overlay, n)
            const titulo = d.orcamento ? "Salvar como orçamento" : "Receber R$ 10,00"
            const painel = () => {
                tryVerify(() => !!r2_janelinha(titulo))
                return r2_janelinha(titulo)
            }
            const abrirNela = t => {
                if (d.orcamento)
                    procurar(t, i => i.text === "Salvar como orçamento" && typeof i.clicked === "function").clicked()
                else
                    t.abrirReceber()
                return painel()
            }
            const fechar = (t, p) => { voltarDoPopup(t); tryVerify(() => !p.opened) }
            // O vendedor preencheu e o guardado sozinho levou para os Rascunhos.
            let t = vendaComPagamento(), p = abrirNela(t)
            for (const e of d.editar)
                editar(achar(e[0]), e[1])
            verify(janela.guardarRascunhosDaPilha())
            const estado = JSON.parse(JSON.stringify(Api.guardas[Api.guardas.length - 1].estado))
            verify(!!(d.orcamento ? estado.orcamentoEmEdicao : estado.pagamentoEmEdicao))
            pilha.clear(StackView.Immediate)
            wait(50)
            Api.guardas = []; Api.concluidos = []; janela.perguntas = 0; janela.titulo = ""
            // O gerente confere.
            t = vendaComPagamento({trabalhoDesativadoId:"td", rascunhoRecuperado:{resumo:{id:"orig", resumoSha256:"r"}, estado:estado}})
            const veio = () => {
                for (const e of d.editar)
                    compare(achar(e[0]).texto, e[1], "o que veio no rascunho: " + e[0])
                if (!d.orcamento && d.editar[0][0] === "Dinheiro")
                    verify(campoForma(t.Overlay.overlay, "Dinheiro").texto !== "10,00", "nunca o total cheio no lugar")
            }
            p = painel()
            veio()
            wait(700)
            verify(janela.guardarRascunhosDaPilha(), "nada a perder com o painel aberto")
            fechar(t, p)
            compare(janela.perguntasManter, 0, "fechar sem tocar não pergunta")
            verify(janela.guardarRascunhosDaPilha(), "nem depois de fechar")
            p = abrirNela(t)
            veio()
            editar(achar(d.mudar[0]), d.mudar[1])
            verify(!janela.guardarRascunhosDaPilha(), "a mudança do gerente conta")
            fechar(t, p)
            compare(janela.perguntasManter, 1)
            compare(janela.titulo, d.orcamento ? "Descartar alterações do orçamento?" : "Descartar o pagamento?")
            verify(janela.guardarRascunhosDaPilha(), "descartado, nada a perder")
            p = abrirNela(t)
            veio()
            fechar(t, p)
            compare(janela.perguntasManter, 1, "o Descartar devolveu o que veio")
            t.aoEsc(false)
            compare(janela.titulo, "Manter trabalho guardado e voltar?")
            compare(janela.perguntas, 1)
            compare(Api.guardas, [])
            compare(Api.concluidos, [], "o original continua")
        }
        // O gerente abre e fecha o pagamento de uma venda que já trazia parcelas: abrir não é mudança.
        function test_venda_conferencia_so_abrir() {
            let t = vendaComPagamento()
            const estado = Object.assign(JSON.parse(JSON.stringify(t.coletarRetrato())), {parcelas:"3", primeiroVencimento:"05/01/2027"})
            pilha.clear(StackView.Immediate)
            wait(50)
            t = vendaComPagamento({trabalhoDesativadoId:"td", rascunhoRecuperado:{resumo:{id:"orig", resumoSha256:"r"}, estado:estado}})
            abrirPagamento(t)
            verify(janela.guardarRascunhosDaPilha())
            voltarDoPopup(t)
            compare(janela.perguntasManter, 0)
            t.aoEsc(false)
            compare(janela.titulo, "Manter trabalho guardado e voltar?")
            t.mudarItem(0, "quantidade", "7")
            t.aoEsc(false)
            compare(janela.titulo, "Voltar sem guardar as alterações?", "a mudança no carrinho continua contando")
        }
        // O pagamento do rascunho volta sobre outro total (o preço mudou, uma peça saiu, o gerente mexeu no carrinho):
        // os valores continuam lá, com o aviso, e o troco que sobra do total antigo não sai sem uma pergunta.
        function test_venda_pagamento_de_outro_total_data() {
            const casos = [{tag:"baixou", total:"6,00", troco:"4,00"}, {tag:"subiu", total:"12,00", troco:"0,00"},
                           {tag:"igual", total:"10,00", troco:"0,00"}]
            return [].concat(...casos.map(c => [false, true].map(g => Object.assign({}, c, {gerente:g, tag:c.tag + (g ? "-gerente" : "")}))))
        }
        function test_venda_pagamento_de_outro_total(d) {
            const texto = "O total da venda mudou de R$ 10,00 para R$ " + d.total
                        + " depois que este pagamento foi preenchido. Confira o valor de cada forma."
            const aviso = t => !!procurar(t.Overlay.overlay, i => i.ehAviso === true && i.visible && typeof i.text === "string"
                                          && i.text.indexOf(texto) === 0)
            const concluir = t => procurar(t.Overlay.overlay, i => i.text === "Concluir venda" && typeof i.clicked === "function").clicked()
            const muda = d.total !== "10,00"
            Api.calcularFalta = true
            let t = vendaComPagamento()
            abrirPagamento(t)
            editar(campoForma(t.Overlay.overlay, "Dinheiro"), "4")
            editar(campoForma(t.Overlay.overlay, "Pix"), "6")
            verify(janela.guardarRascunhosDaPilha())
            const estado = JSON.parse(JSON.stringify(Api.guardas[Api.guardas.length - 1].estado))
            const voltar = (est, props) => {
                pilha.clear(StackView.Immediate)
                wait(50)
                Api.guardas = []
                t = vendaComPagamento(Object.assign({rascunhoRecuperado:{resumo:{id:"orig", resumoSha256:"r"}, estado:est}}, props || {}))
                tryVerify(() => !!campoForma(t.Overlay.overlay, "Dinheiro"))
                compare([campoForma(t.Overlay.overlay, "Dinheiro").texto, campoForma(t.Overlay.overlay, "Pix").texto], ["4", "6"],
                        "nada do que veio se perde")
            }
            if (d.gerente) {
                // O gerente abre com o total de antes, muda o carrinho e reabre o Receber.
                voltar(estado, {trabalhoDesativadoId:"td"})
                verify(!aviso(t))
                voltarDoPopup(t)
                tryCompare(janela.janelinhasAbertas, "length", 0)
                Api.totalVenda = d.total
                t.mudarItem(0, "quantidade", "2")
                t.abrirReceber()
                tryVerify(() => janela.janelinhasAbertas.length === 1)
                compare(campoForma(t.Overlay.overlay, "Pix").texto, "6")
            } else {
                Api.totalVenda = d.total
                voltar(estado)
                compare(aviso(t), muda)
                // Guardado de novo sem acertar os valores, o rascunho avisa outra vez.
                wait(700)
                if (muda)
                    verify(Api.guardas.length > 0)
                voltar(Api.guardas.length ? Api.guardas[Api.guardas.length - 1].estado : estado)
            }
            compare(aviso(t), muda)
            janela.seguraManter = true
            janela.titulo = ""
            const n = Api.gravados.length
            concluir(t)
            if (d.troco !== "0,00") {
                compare(janela.titulo, "Dar R$ 4,00 de troco?")
                compare(janela.mensagem, texto)
                compare(Api.gravados.length, n, "não conclui sem a resposta")
                janela.aoManter()
                verify(!aviso(t), "conferido")
            } else {
                compare(janela.titulo, "", "sem troco, não pergunta: se falta, o núcleo recusa")
                compare(aviso(t), muda)
            }
            compare(Api.gravados.length, n + 1)
            compare(Api.gravados[n].cmd, "venda_concluir")
        }
        // Acertados os valores, o aviso sai e a venda conclui sem pergunta. O troco de sempre também não pergunta.
        function test_venda_pagamento_de_outro_total_acertado() {
            Api.calcularFalta = true
            let t = vendaComPagamento()
            abrirPagamento(t)
            editar(campoForma(t.Overlay.overlay, "Dinheiro"), "50")
            const concluir = () => procurar(t.Overlay.overlay, i => i.text === "Concluir venda" && typeof i.clicked === "function").clicked()
            verify(janela.guardarRascunhosDaPilha())
            const estado = JSON.parse(JSON.stringify(Api.guardas[Api.guardas.length - 1].estado))
            janela.seguraManter = true
            concluir()
            compare(janela.perguntasManter, 0, "o troco normal não pergunta")
            compare(Api.gravados.length, 1)
            pilha.clear(StackView.Immediate)
            wait(50)
            Api.totalVenda = "6,00"
            t = vendaComPagamento({rascunhoRecuperado:{resumo:{id:"orig", resumoSha256:"r"}, estado:estado}})
            const aviso = () => !!procurar(t.Overlay.overlay, i => i.ehAviso === true && i.visible && typeof i.text === "string"
                                           && i.text.indexOf("O total da venda mudou") === 0)
            tryVerify(aviso)
            editar(campoForma(t.Overlay.overlay, "Dinheiro"), "3")
            verify(aviso(), "ainda não fecha com o total")
            editar(campoForma(t.Overlay.overlay, "Pix"), "3")
            verify(!aviso())
            compare(t.coletarRetrato().pagamentoEmEdicao.total, "6,00")
            concluir()
            compare(janela.perguntasManter, 0)
            compare(Api.gravados.length, 2)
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
                 "janelinhaViva","classe","componente","confirmarSaidaTrabalhoDesativado","confirmarDescarteOuAnotar"):
        inicio=main.index("    function "+nome+"(")
        abre=main.index("{",inicio)
        nivel=1
        fim=abre+1
        while nivel:
            nivel += (main[fim]=="{") - (main[fim]=="}")
            fim+=1
        func = main[inicio:fim]
        if nome == "confirmarDescarteOuAnotar":  # a cena tem a de mentira; esta abre a janelinha de verdade
            func = func.replace("function " + nome, "function perguntarDeVerdade").replace("dialogo.", "dialogoReal.")
        funcs.append(func)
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
