#!/usr/bin/env python3
# Prova das fichas reais com API em memória e contagem dos pedidos ao núcleo.
import json
import os
import re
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
    property var horaDaGuarda: []
    property var concluidos: []
    property var descartados: []
    property var compraGravada: null
    // A OS que o núcleo devolve, com o que o teste pedir de diferente; `erroDaOs`: a recusa do cálculo e do salvar.
    property var ordemTeste: ({})
    property string erroDaOs: ""
    property bool recusar: false
    property bool recusarGuarda: false
    property var valesTeste: []
    property bool calcularFalta: false
    property var guardadoTeste: null
    property bool caixaVenda: false
    property bool calcularCarrinho: false
    property bool preverDescontos: false
    // O caixa deste computador fechado, até alguém tocar em "Abrir caixa".
    property bool caixaFechado: false
    property bool ofertaTeste: false
    property var estoqueTeste: null
    // A peça segue as tabelas de preço? Nela, escrever de novo o mesmo preço ou lucro já é uma mudança.
    property bool acompanhaTeste: true
    property bool empresaTeste: false
    property var pendenciaTeste: null
    property int buscas: 0
    property var cfg: ({})
    property var acoesSalvas: ({})
    property var encerradas: []
    property var apuradas: []
    property string taxaTeste: "2,5"
    property var autorizada: null
    property var consultasComSenha: []
    property string emCurso: ""
    property bool consultasSuspensas: false
    signal conferirConsultas()
    onEmCursoChanged: {
        if (emCurso) consultasSuspensas = true
        else {
            conferirConsultas()
            consultasSuspensas = false
        }
    }
    function comandoAtivo() { return emCurso }
    property int gravacoesTaxa: 0
    function comResumo(cmd,d) { return d }
    function chamarAperto(popup,cmd,d,fim) {
        if (cmd !== "gerente_liberar" || d.senha !== "senha-sintetica") {
            fim({ok:false,erro:"Senha recusada",campo:"senha"})
            return
        }
        if (d.acao) consultasComSenha=consultasComSenha.concat([d.acao])
        else autorizada=JSON.stringify(d.dados)
        fim({ok:true})
    }
    property bool percentuaisLiberados: false
    property string tipo: "servico"
    property string nome: "AROMATIZANTE CRYSTAL TUTTI FRUTTI 9ML - AUTOFRESH"
    function novaChave() { return "chave" }
    function comChave(d) { return d }
    property bool aceitaBaixa: false
    property var gravados: []
    property bool recusarCompra: false
    property var fretesRecusados: []
    property var fatoresEnviados: []
    // O campo da recusa da compra: outro que não a quantidade do item.
    property string campoRecusado: "freteExtra"
    // Como no núcleo: o pagamento a mais só passa em dinheiro.
    property bool regraDoTroco: false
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
        if (cmd === "caixa_abrir") { caixaFechado = false; caixaVenda = true; return {ok:true, dados:{}} }
        if (regraDoTroco) {
            const soma = l => l.reduce((t, p) => t + centavos(p.valor), 0)
            const dinheiro = cmd === "receber_baixar" ? (d.forma === "dinheiro" ? centavos(d.valor) : 0)
                                                      : soma(d.pagamentos.filter(p => p.forma === "dinheiro"))
            const troco = cmd === "receber_baixar" ? centavos(d.valor) + centavos(d.desconto) - centavos(saldoTeste)
                                                   : soma(d.pagamentos) - centavos(totalVenda)
            if (troco > dinheiro)
                return {ok:false, campo:"pagamentos", erro:"Pagamento a mais só em dinheiro (para dar troco)."}
        }
        if (aceitaBaixa) return {ok:true, dados:{id:"r", numero:"1", valor:"9,00", total:"9,00", troco:"0,00", cliente:"Ana", emAberto:"0,00",
                                                   itens:[], pagamentos:[], parcelas:[]}}
        return {ok:false, erro:"Sem resposta"}
    }
    property bool equipePagar: false
    property bool falhaListaPagar: false
    property var consultarFinanceiro: null
    property var acessosFinanceiros: []
    property var painelRepasse: null
    property var conferenciaCheque: null
    property var retiradaGerente: null
    property var juntou: null
    function gravarDemorado(cmd,d,texto,fim,chave) {
        if (!chave || chave!==d.chaveOperacao) throw Error("Chave ausente ou divergente")
        chamarDemorado(cmd,d,texto,fim)
    }
    function chamarDemorado(cmd,d,texto,fim) {
        if (cmd==="p4_identidade") { fim({ok:true,dados:{codigoPedido:"TESTE",cofreSistema:true}}); return }
        if (cmd==="usuario_conferir_juncao") {
            if (d.senha!=="autorizada") fim({ok:false,campo:"senha",erro:"Senha incorreta."})
            else fim({ok:true,dados:{principal:d.id,nome:"Maria1",senhaDeCaixa:true,escolherCargo:true,
                       escolherTaxa:true,primeira:"Maria1 · 3%",segunda:"Maria2 · 7%"}})
        }
        if (cmd==="usuario_juntar") {
            juntou={id:d.id,outro:d.outro,senha:d.senha==="autorizada",atual:d.senhaCaixa==="atual",
                    cargo:d.cargo,taxaDe:d.taxaDe,principal:d.conferencia.principal}
            fim({ok:true,dados:{id:d.id,pendentes:["Caixa 2"],eventos:[]}})
        }
        if (cmd==="usuario_confirmar_gerencia") {
            retiradaGerente={id:d.id,gerente:d.senha==="autorizada" && d.senhaCaixa==="atual"}
            fim({ok:retiradaGerente.gerente,dados:{gerente:true},erro:"Confira as senhas."})
        }
        if (cmd==="usuario_retirar_gerencia") {
            retiradaGerente={id:d.id,destino:d.destino}
            if (d.senha!=="autorizada") fim({ok:false,campo:"senha",erro:"Senha incorreta."})
            else fim({ok:true,dados:{ativo:d.destino==="caixa",gerente:false,pendentes:["Caixa de teste"],eventos:["e"]}})
        }
    }
    // Como no Api de verdade: a resposta chega depois, e só a do último pedido do canal que ninguém esqueceu.
    readonly property var _consultas: new Map()
    property int _pedido: 0
    function consultar(canal, cmd, d, depois) {
        const n = ++_pedido
        _consultas.set(canal, n)
        Qt.callLater(() => {
            if (_consultas.get(canal) !== n)
                return
            _consultas.delete(canal)
            if (depois)
                depois(chamar(cmd, d))
        })
    }
    function esquecer(canal) { _consultas.delete(canal) }
    property var idsDoLeitor: ["a","b"]
    property var buscasDePecas: []
    property string grupoConsultado: ""
    property var leiturasDaLista: null
    property var consultaEstoque: null
    property var consultaPainel: null
    property var itensParaDesfazer: null
    property var loteConfirmado: null
    property var respostaImpressao: null
    property var impressoes: []
    function imprimir(tipo, id, depois) {
        impressoes.push([tipo,id])
        depois(respostaImpressao)
    }
    property var abertasDaLista: []
    property var recusaConfig: null
    function gerentesParaEscolher() { return Array.from({length:9}, (_,i) => ({id:"g"+i,nome:"Nome "+i})) }
    function comGerenteEscolhido(dados, gerentes, indice) {
        if (indice >= 0 && indice < gerentes.length) dados.gerente = gerentes[indice].id
        return dados
    }
    property var respostaBalcao: null
    function chamar(cmd, d) {
        if (respostaBalcao) {
            const resposta = respostaBalcao(cmd, d)
            if (resposta) return resposta
        }
        if (cmd==="computador_salvar" && recusaConfig) return recusaConfig
        if (cmd==="produtos_buscar" && d.limite===100) {
            buscasDePecas=buscasDePecas.concat([d.texto])
            return {ok:true,dados:{itens:[],total:0}}
        }
        if (cmd==="produto_juntar_previa") return {ok:true,dados:{paraId:d.paraId==="unida" ? "outra" : d.paraId,versao:"v1",divergencias:{fiscal:false,itens:[]}}}
        if (cmd==="produto_por_codigo" && d.texto==="7") return {ok:true,dados:{id:null,repetidos:2,esperando:1,
            opcoes:idsDoLeitor.map(id=>({id:id,nome:"Peça "+id,codigo:"7",unidade:"UN",marca:"",aplicacoes:"",
                                       preco:"1,00",estoque:"2",ativo:true,local:""}))}}
        const ok = dados => ({ok: true, dados: dados})
        // O que o núcleo responde quando o arquivo do Laya não veio (nucleo/src/laya.rs): a lista fica como está.
        if (cmd === "laya_buscar") return ok({ordem:[],parecidas:[],falta:false})
        if (cmd === "laya_sugerir") return ok({sugestoes:[]})
        if (cmd === "laya_aprender") return ok({})
        if (["conta_loja_extrato","fluxo_caixa","comissoes","pagar_painel","pagar_ficha","pagar_formas"].includes(cmd))
            acessosFinanceiros.push({comando:cmd,semRenovar:d?.semRenovar===true})
        if (cmd==="cheques_painel" && d?.conferirId)
            return ok(conferenciaCheque || {usos:[]})
        if (consultarFinanceiro && ["contas_loja","conta_loja_extrato","cheques_painel","fluxo_caixa","financeiro_resumo"].includes(cmd))
            return consultarFinanceiro(cmd)
        if (consultaPainel && ["painel_clientes","painel_fornecedores"].includes(cmd))
            return consultaPainel(cmd,d.dias)
        if (cmd==="xml_lote_itens" && itensParaDesfazer)
            return itensParaDesfazer
        if (consultaEstoque && ["estoque_sugestao","estoque_parados","estoque_mais_vendidos","encomendas_painel"].includes(cmd)) {
            consultaEstoque(cmd,d.texto)
            return ok({itens:[],encomendas:[],diasDeVenda:90,dias:60,diasCompra:30,quantidade:0,nuncaVenderam:0,
                       aPedir:0,pedidas:0,chegaram:0,acabou:0,acabando:0,resultados:false,pecas:0,curvaA:0,total:"0,00"})
        }
        if (leiturasDaLista && ["pessoas_buscar","os_listar","vendas_listar"].includes(cmd)) {
            leiturasDaLista=leiturasDaLista.concat([d.texto])
            if (d.texto==="FALHA") return {ok:false,erro:"Consulta indisponível"}
            const linha={id:d.texto || "anterior",situacao:"concluida",nome:"Teste",numero:"1",
                         codigo:"P",cliente:"Teste",total:"10,00",criadoEm:"",validade:"",telefone:"",
                         placa:"",veiculo:"",documento:"",ativo:true,fone:"",cidade:"",apelido:"",
                         caixa:"",nomeSituacao:"Concluída"}
            return ok(cmd==="vendas_listar" ? [linha] : {itens:[linha],total:1,contagem:{abertas:1,prontas:0,atrasadas:0}})
        }
        if (cmd==="usuario_retirada_estado" && d.eventos[0]==="e")
            return ok({pendentes:[],anulada:retiradaGerente.destino==="excluir"})
        if (cmd === "trabalho_gerente_descartar") {
            if (autorizada!==JSON.stringify(d)) return {ok:false,campo:"gerente",erro:"Peça a senha."}
            autorizada=null
            if (recusar) return {ok:false,erro:"Descarte recusado"}
            descartados.push(d.id)
            return ok({})
        }
        if (cmd === "gerente_encerrar") {
            encerradas.push(d ? d.acoes : ["*"])
            consultasComSenha = d && d.acoes ? consultasComSenha.filter(a=>!d.acoes.includes(a)) : []
            return ok({})
        }
        if (cmd === "produto_variacao_criar") {
            if (autorizada!==JSON.stringify(d)) return {ok:false,campo:"gerente",erro:"Confira a comissão."}
            autorizada=null
            gravacoesTaxa++
            return ok({id:"novo",variacao:d.nova,codigo:"novo"})
        }
        if (cmd === "config_comissao_salvar") {
            if (autorizada !== JSON.stringify(d))
                return {ok:false,campo:"gerente",erro:"Peça a senha do gerente."}
            autorizada=null
            gravacoesTaxa++
            taxaTeste=d.percentual
            return ok({salvo:true})
        }
        if (cmd === "numero_somar") {
            const soma = lista=>(lista||[]).reduce((v,n)=>v+centavos(n),0)
            const valor = soma(d.somar)-soma(d.subtrair)
            return ok({texto:(valor<0 ? "-" : "") + reais(Math.abs(valor))})
        }
        if (cmd === "pagar_calcular") {
            const principal = centavos(d.valor || (d.contaId==="din21"?"150,04":"5,00"))
            const desc = d.desconto.endsWith("%") ? Math.round(principal * centavos(d.desconto)/10000) : centavos(d.desconto.replace("R$",""))
            if (desc > principal) return {ok:false,campo:"desconto",erro:"Confira o desconto."}
            return ok({total:reais(principal+centavos(d.juros)-desc-centavos(d.credito)),desconto:reais(desc)})
        }
        if (cmd === "pagar_formas") return ok({formas:[],contas:[],categorias:[]})
        if (cmd === "pagar_painel" && falhaListaPagar) return {ok:false, erro:"Lista indisponível"}
        if (cmd === "pagar_painel") return ok(painelRepasse || {parcelas:[],total:"0,00",vencido:"0,00",venceHoje:"0,00",vence7Dias:"0,00"})
        if (cmd === "pagar_ficha") return d.id==="ana" && !equipePagar
            ? {ok:false,campo:"gerente",erro:"Peça a autorização do gerente."}
            : ok({parcela:{id:d.id,descricao:"Comissão de "+d.id,situacao:"aberta",parcela:"1/1",pago:"0,00",
                valor:"1,00",saldo:"1,00",vencimento:"20/12/2026",observacoes:""},pagamentos:[]})
        if (cmd === "config_comissao_ler") {
            apuradas.push(d.usuarioId || "bia")
            const outra = d.usuarioId === "ana"
            return ok({usuarioId:outra?"ana":"bia", nome:outra?"Ana":"Bia", percentual:outra?"7":taxaTeste,
                       comissao:outra?"7,00":"2,50", vendas:1, vendido:"100,00", saldoAnterior:"", fechamentos:[],
                       itens:[{venda:1, data:"20/12/2026", descricao:"Item de teste", percentual:"2,5", base:"100,00", comissao:"2,50", tipo:"Venda"}], de:"01/12/2026", ate:"27/12/2026"})
        }
        if (cmd === "usuarios_listar")
            return ok([{id:"ana",nome:"Ana",ativo:true,comissao:percentuaisLiberados?"7":null},
                       {id:"bia",nome:"Bia",ativo:true,comissao:percentuaisLiberados?"2,5":null}])
        if (cmd === "pessoas_buscar") { buscas++; return ok({itens:[{id:"homonimo",nome:"Ana"}]}) }
        if (cmd === "etiquetas_opcoes")
            return ok({modelo:"33",barras:true,loja:false,ajusteX:0,ajusteY:0,modelos:[{id:"33",nome:"33",detalhe:"3 × 11",colunas:3,linhas:11},{id:"21",nome:"21",detalhe:"3 × 7",colunas:3,linhas:7}]})
        if (cmd === "etiqueta_previa") return ok({produtoId:d.id,nome:"Peça",preco:"10,00",codigo:"1",barras:"1",textoBarras:"1"})
        if (cmd === "receber_calcular") {
            if (saldoTeste === "200,00") {
                const parcial = d.desconto.endsWith("%") && d.valor==="90"
                const desc = parcial && d.baseDesconto==="parte" ? 1000 : d.desconto.endsWith("%") ? 2000 : centavos(d.desconto.replace("R$",""))
                const falta = parcial && !d.baseDesconto
                return ok({saldo:saldoTeste,total:reais(20000-desc),juros:"0,00",jurosSugerido:"0,00",desconto:reais(desc),
                    campo:falta?"baseDesconto":"",erro:falta?"Escolha a base.":"", escolherBase:parcial,exigeGerente:parcial&&d.baseDesconto==="saldo",
                    troco:"0,00",continuaDevendo:reais(20000-desc-centavos(d.valor)),abates:[{contaId:"p1",valor:"110,00",resta:"90,00",descricao:"Teste"}],acertadas:["p1","p2"],cheques:{valor:"0,00",cheques:[],erro:""}})
            }
            // como no núcleo: em branco, o valor é o total de agora, já com o desconto; o que falta continua devendo
            const total = Math.max(0, centavos(saldoTeste) - centavos(d.desconto)), semConta = saldoTeste === "10,00"
            const falta = total - (String(d.valor).replace(/R\$|%|\s/g, "") === "" ? total : centavos(d.valor))
            return ok({saldo:saldoTeste,total:saldoTeste,juros:"0,00",jurosSugerido:"0,00",desconto:reais(centavos(d.desconto)),
                       troco:semConta ? "0,00" : reais(-falta),continuaDevendo:semConta ? "0,00" : reais(falta),
                       abates:[],cheques:{valor:"10,00",cheques:[],erro:""}})
        }
        if (cmd === "trabalho_guardar") {
            if (recusarGuarda)
                return {ok:false, erro:"Guarda recusada"}
            guardas.push(JSON.parse(JSON.stringify(d)))
            horaDaGuarda.push(Date.now())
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
            return ok({descontoPeca:"10", descontoServico:"5", marcas:["VW","GM"], categorias:["A","B"], montadoras:["VW","GM"], modelos:["Gol","Uno"], locais:["A","B"], unidades:["PC","KG"],
                       origens:["Nacional","Importada"], ufs:["SP","RJ"],
                       csosns:[{valor:"102", texto:"102"},{valor:"500",texto:"500"}],
                       cstPis:[{valor:"",texto:"—"},{valor:"01",texto:"01"}], cstIpi:[{valor:"",texto:"—"},{valor:"50",texto:"50"}],
                       exigibilidades:[{valor:"1", texto:"Exigível"},{valor:"2",texto:"Não"}]})
        if (cmd === "produto_abrir" && estoqueTeste && estoqueTeste.erro)
            return {ok:false,erro:estoqueTeste.erro}
        if (cmd === "produto_abrir" || cmd === "produto_novo")
            return ok({id:d ? d.id : "", tipo:tipo, nome:d ? nome : "", codigo:"6625", codigoAviso:"", marca:"",
                       unidade:estoqueTeste ? estoqueTeste.unidade : "PC",
                       estoque:estoqueTeste ? estoqueTeste.saldo : "0", estoqueValor:estoqueTeste ? estoqueTeste.valor : 0,
                       apagada:!!(estoqueTeste && estoqueTeste.apagada),
                       codigoBarras:"", codigoOriginal:"", categoria:"", ativo:true, verCustos:true, custo:"14,09",
                       precos:[{tabela:1, nome:"Revenda", preco:"28,18", lucro:"100"}], acompanha:acompanhaTeste, estoqueInicial:"",
                       estoqueMinimo:"", local:"", ncm:"", cest:"", origem:0, csosn:"102", monofasico:false,
                       anpCodigo:"", anpDescricao:"", variacao:"", precoAberto:false, ofertaPreco:ofertaTeste ? "30,00" : "", ofertaAte:"",
                       fiscal:{issAliquota:"2,5"}, peso:"", descontoMaximo:"", comissao:"", observacoes:"",
                       aplicacoes:[], equivalentes:[], fornecedores:[{fornecedorId:"X", fornecedor:"Loja", codigo:"01", fator:"1"}]})
        if (cmd === "sync_ler")
            return itensParaDesfazer ? {ok:false,erro:"Lista indisponível"}
                : ok({ligado:false, enderecos:"", interfaces:"", interfacesIgnoradas:[], pares:[], tarefasComFalha:[]})
        if (cmd === "ufs_listar")
            return ok({ufs:["SP"]})
        if (cmd === "config_ler")
            return ok(Object.assign({loja:"Loja", caixa:"Caixa", cnpj:"", endereco:"", telefone:"", imprimirDireto:false, imprimirLocal:false,
                       crediarioMulta:"2,5", crediarioJuros:"", crediarioCarencia:"0", orcamentoValidade:"30",
                       rodapeVenda:"", rodapeOrcamento:"", rodapeOs:"", uf:"", ufs:["SP"], verLucro:true,
                       tabelas:[{numero:1, nome:"Revenda", lucroPadrao:"100"}], dispositivo:"", dados:""},cfg))
        if (cmd === "gerente_ler" || cmd === "gerente_salvar") {
            if (cmd === "gerente_salvar")
                acoesSalvas = d.acoes
            return ok({usuarios:[{id:"u", nome:"Ana", gerente:true}], acoes:[
                {id:"a", nome:"Limitar", soGerente:true},
                {id:"configuracoes", nome:"Configurações da loja", soGerente:true},
                {id:"comissao", nome:"Acessar a aba Comissão em Configurações", soGerente:acoesSalvas.comissao !== false},
                {id:"financeiro", nome:"Financeiro", soGerente:true}]})
        }
        if (cmd === "pessoa_abrir")
            return ok({id:d.id, nome:"Ana", cliente:d.id === "cliente", fornecedor:d.id === "fornecedor", tipo:empresaTeste ? "J" : "F",
                       ativo:true, codigo:"1", codigoAviso:"", historico:[], fantasia:"", documento:"", ie:"", telefone:"", celular:"", email:"", cep:"",
                       logradouro:"", numero:"", complemento:"", bairro:"", municipio:"", municipioIbge:"", uf:"SP",
                       limiteCredito:"50,00", diaVencimento:"", observacoes:"", veiculos:[]})
        if (cmd === "mecanicos")
            return ok([{id:"u", nome:"Ana"}])
        if (cmd === "os_abrir")
            return ok(Object.assign({id:d.id, situacao:"orcamento", atrasada:false, historico:[], numero:"12", clienteId:"c", cliente:"Ana", telefone:"",
                       placa:"ABC1234", veiculo:"Fiat", km:"", defeito:"", diagnostico:"", observacoes:"",
                       previsao:"", descontoTexto:"10%", mecanicoId:"u", calculo:{itens:[], total:"0,00"}}, ordemTeste))
        if (preverDescontos && (cmd==="os_calcular" || cmd==="venda_calcular")) {
            const reduzir = (n,t)=>String(t||"").endsWith("%") ? Math.round(n*centavos(t)/10000):centavos(t)
            const itens=d.itens.map(i=>{
                const desc=reduzir(20000,i.desconto)
                return Object.assign({},i,{descricao:"Teste",unidade:"UN",erro:"",total:reais(20000-desc),desconto:reais(desc)})
            })
            const soma=itens.reduce((n,i)=>n+centavos(i.total),0)
            const geral=reduzir(soma,d.desconto)
            return ok({itens:itens,numeroWhatsapp:"",erro:"",erroDesconto:d.desconto==="101%"?"Use até 100%.":"",desconto:reais(geral),total:reais(soma-geral),
                       exigeGerente:itens.length>0 && soma-geral <18000,pecas:reais(soma),servicos:"0,00",subtotal:"200,00",
                       quantidadeItens:"1",descontoItens:itens.length ? itens[0].desconto : "0,00",cliente:"Ana",avisos:[]})
        }
        if (cmd === "os_calcular" && ordemTeste.calculo && ordemTeste.calculo.numeroWhatsapp !== undefined)
            return ok(ordemTeste.calculo)
        if (erroDaOs !== "" && cmd === "os_calcular")
            return ok({itens:d.itens.map(it => Object.assign({}, it, {erro:it.quantidade.includes(",") ? erroDaOs : ""})), total:"0,00",
                       erro:d.itens.some(it => it.quantidade.includes(",")) ? erroDaOs : ""})
        if (erroDaOs !== "" && cmd === "os_salvar" && d.itens.some(it => it.quantidade.includes(",")))
            return {ok:false, campo:"itens", erro:erroDaOs}
        if (cmd === "compra_atualizar") {
            // como no núcleo: cada gravação leva as decisões dos itens, o frete, as observações e as opções
            fatoresEnviados = fatoresEnviados.concat(d.itens.map(it => it.fator))
            if (fretesRecusados.includes(d.freteExtra))
                return {ok: false, campo: "freteExtra", erro: "Frete recusado"}
            if (recusarCompra)
                return {ok: false, campo: campoRecusado, erro: campoRecusado === "freteExtra" ? "Frete recusado" : "Outra recusa"}
            const semQuantidade = d.itens.findIndex(it => it.fator === "0" || it.fator.trim() === "")
            if (semQuantidade >= 0)
                return {ok: false, campo: "itens." + semQuantidade + ".fator", erro: "Quantas peças vêm em cada unidade da nota? (1 ou mais)"}
            const antes = chamar("compra_abrir",{id:d.id}).dados
            // o frete zero volta vazio, como no núcleo
            compraGravada = JSON.parse(JSON.stringify({freteExtra:["0", "0,00"].includes(d.freteExtra) ? "" : d.freteExtra, observacoes:d.observacoes,
                atualizarPrecos:d.atualizarPrecos, gerarPagar:d.gerarPagar,
                itens:d.itens.map((it, i) => Object.assign({}, antes.itens[i], {acao:it.acao, fator:it.fator},
                    antes.itens[i].quantidade ? {quantidadePecas:String(Number(it.fator) * Number(antes.itens[i].quantidade))} : {}))}))
            return ok(Object.assign({}, antes, compraGravada))
        }
        if (cmd === "compra_abrir")
            return ok(Object.assign({id:d.id, situacao:"rascunho", numero:"1", fornecedor:"ABC", fornecedorDocumento:"", fornecedorCidade:"", natureza:"",
                       totalProdutos:"", frete:"", ipi:"", icmsSt:"", desconto:"", total:"",
                       itens:[{id:"i",ordem:1,descricao:"Filtro",acao:"",peca:null,fator:"1",motivoPendencia:""}], duplicatas:[],
                       freteExtra:"10,00", observacoes:"Entrega", atualizarPrecos:true, gerarPagar:false,
                       assinaturaTexto:"", autorizacaoTexto:"", avisoDestinatario:"", chave:"", pendentes:0},compraGravada || {}))
        if (cmd === "dre_despesas") {
            grupoConsultado=d.grupo || ""
            const corte=d.categoria==="Muitos"
            return ok({total:"800,00",totalFiltrado:corte?"501,00":"500,00",
                       quantidade:corte ? 501 : 500,lancamentos:Array(corte ? 501 : 500).fill({
                descricao:"Despesa",data:"01/01/2026",valor:"1,00",fornecedor:"",categoria:d.categoria,
                origem:"resumo",origemId:"",semCompetencia:false})})
        }
        if (cmd === "devolucao_venda" && d.id==="reaberta")
            return ok({numero:"1",situacao:"concluida",crediarioAberto:"0,00",itens:[
                {vendaItemId:"i",descricao:"Peça",codigo:"PC",unidade:"UN",vendido:"3",devolvido:"",pode:"3",
                 valorUnitario:"10,00",encomendado:"1",entregue:"2"}]})
        if (cmd === "devolucao_calcular" && d.vendaId==="reaberta" && d.itens.length)
            return ok({itens:1,valor:"10,00",partes:[],precisaResto:false,comDefeito:"",
                       campo:d.itens[0].daEncomenda ? "" : "itens.0.daEncomenda",
                       erro:d.itens[0].daEncomenda ? "" : "Quanto sai da encomenda?"})
        if (cmd === "devolucao_venda")
            return ok({numero:"1", situacao:"concluida", crediarioAberto:"0,00", itens:d.id==="mista" ?
                [{vendaItemId:"i",descricao:"Peça",codigo:"PC",unidade:"UN",vendido:"4",devolvido:"",pode:"4",
                  valorUnitario:"10,00",encomendado:"2",entregue:"2"}] : []})
        if (cmd === "devolucao_calcular" && d.vendaId==="mista" && d.itens.length && d.itens[0].quantidade==="4")
            return ok({itens:1,valor:"40,00",partes:[],precisaResto:false,comDefeito:d.itens[0].defeito ? "2 UN" : "",
                       itensConferidos:[{id:"i",fisica:2000,defeito:d.itens[0].defeito}]})
        if (cmd === "devolucao_calcular")
            return ok(null)
        if (cmd === "os_para_venda")
            return ok({osId:d.id, numero:2, clienteId:"c", clienteNome:"Ana", desconto:d.id==="parcial" ? "9,00" : "",
                       itens:[{produtoId:"p", preco:"10,00", quantidade:"1", desconto:""}]})
        if (cmd === "encomenda_para_venda" && d.id==="enc-so")
            return ok({encomendaId:d.id, numero:3, clienteId:"c", clienteNome:"Ana",
                       itens:[{produtoId:"p", preco:"10,00", quantidade:"1", desconto:""}]})
        if (cmd === "vales_abertos")
            return ok(valesTeste)
        if (cmd === "trabalho_abrir" && guardadoTeste)
            return ok({estado: guardadoTeste, resumo: {id: "auto", resumoSha256: "outro"}})
        if (cmd === "formas_pagamento")
            return ok([{forma:"dinheiro",nome:"Dinheiro",disponivel:true},{forma:"pix",nome:"Pix",disponivel:true},
                       {forma:"cheque",nome:"Cheque",disponivel:true},{forma:"crediario",nome:"Crediário",disponivel:true}])
        if (cmd === "caixa_estado" && caixaFechado)
            return ok({aberto:false, caixa:"Caixa 1", historico:[]})
        if (cmd === "caixa_estado" && caixaVenda)
            return ok({aberto:true, caixa:"Caixa 1", historico:[], resumo:{sessao:{id:"s", abertoEm:"2026-12-22T10:00:00Z", usuario:"Ana"},
                       esperado:"0,00", valorInicial:"0,00", vendas:0, totalVendido:"0,00", porForma:[], recebimentos:0, recebidoPorForma:[],
                       suprimentos:"0,00", sangrias:"0,00", devolvido:"0,00", canceladas:0, desfeitasFora:0, porUsuario:[], movimentos:[]}})
        if (cmd === "requisito_conferir")
            return ok({satisfeito:!caixaFechado, falta:"Abra o caixa."})
        if (cmd === "venda_calcular")
        {
            if (calcularCarrinho) {
                const itens = d.itens.map(i => Object.assign({}, i, {descricao:"Teste", unidade:"UN", erro:"",
                                              total:i.quantidade === "2" ? "20,00" : "10,00"}))
                return ok({itens:itens, total:itens.length ? itens[0].total : "0,00", cliente:"Ana",
                           escolherPedido:d.osId==="juntos" && d.encomendaId==="pedido" || d.osId==="os-so" || d.encomendaId==="enc-so",
                           confirmarEntrega:d.osId==="maior" ? "Entregou 3 peças?" : "",
                           outrosPedidos:d.osId==="os-so" ? [{id:"enc-so",numero:3,tipo:"encomenda"}]
                                     : d.encomendaId==="enc-so" ? [{id:"os-so",numero:2,tipo:"os"}] : [],
                           desconto:d.osId==="parcial" && d.desconto==="9,00" ? (itens[0].quantidade==="2" ? "6,00" : "3,00") : d.desconto,
                           escolhaEntrega:d.encomendaId==="sem-peca" ? "Peça anotada" : "",
                           avisoEntrega:d.encomendaId ? "A encomenda continuará aberta." : "",
                           erroDesconto:"", erroEncomenda:"", encomendas:0})
            }
            const pago = (d.pagamentos || []).reduce((t, p) => t + Math.round(parseFloat(String(p.valor).replace(",", ".")) * 100 || 0), 0)
            const total = centavos(totalVenda)
            return ok({itens:[], total:totalVenda, cliente:"Ana", erroDesconto:"", erroEncomenda:"", encomendas:0,
                       falta: calcularFalta ? reais(total - pago) : undefined, troco: calcularFalta ? reais(pago - total) : undefined})
        }
        if (cmd === "xml_triagem")
            return ok({itens:pendenciaTeste ? [{id:pendenciaTeste.pendenciaId, destino:"nova"}] : [], porFornecedor:{}, porMotivo:{},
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
        property int ofertas: 0
        readonly property var dialogo: ({ perguntar: (t, m, b, acao) => { ofertas++; acao() } })
        // Com `guiaReal`, a ida e a volta são as do Main (extraídas pela `cena`), com as telas de verdade na pilha.
        property bool guiaReal: false
        // Aqui a guia abre a tela do Caixa. A janela de teste não tem a folha do abismo.
        property var requisitos: ({REQUISITO_DO_CAIXA})
        property var fimDaGuia: null
        property var validacaoAtiva: null
        property var focoDaTela: null
        readonly property Item folhaDoVao: null
        function quandoOVaoParar(f) { f(); return true }
        property bool voltandoParaEntrada: false
        QtObject {
            id: guia
            property var faixas: []
            function mostrar(tipo, titulo) { faixas = faixas.concat([[tipo, titulo]]) }
            property int encerradas: 0
            function semDestaque() {}
            function encerrar() { encerradas++ }
        }
        function abrir(tela, props) {
            if (Api.leiturasDaLista) {
                Api.abertasDaLista=Api.abertasDaLista.concat([{tela:tela,props:props}])
                return
            }
            return pilha.push("rustinho/" + tela + ".qml", props || {})
        }
        function guiaDestacar() { return false }
        function guiar(campo, erro, aoVoltar, textoSatisfeito, fim) {
            if (guiaReal)
                return guiarDeVerdade(campo, erro, aoVoltar, textoSatisfeito, fim)
            voltaDaGuia = aoVoltar
            return true
        }
        readonly property bool temJanelinhaAberta: janelinhasAbertas.length > 0
        property var lote
        function chamarGerenteDemorado(cmd, dados, texto, depois) { lote = { cmd: cmd, dados: dados, depois: depois } }
        property var janelinhasAbertas: []
        QtObject { id: codigoNovo; function close() {} }
        function registrarJanelinha(p, aberta) {
            const l = janelinhasAbertas.filter(x => x !== p)
            if (aberta) l.push(p)
            janelinhasAbertas = l
        }
        function confirmarComOutro(t, m, d, fd, o, fo) { perguntas++; outro = o; descartar = fd; anotar = fo }
        function retornar() { (pilha.currentItem || pagina.item).aoEsc() }
        property bool testarPilha: false
        function voltar() {
            if (testarPilha) voltarDeVerdade()
            else voltas++
        }
        property string titulo: ""
        property string enderecoTeste: ""
        function registrarEndereco(url) { enderecoTeste = url }
        property string mensagem: ""
        property var aoFecharCaixa: null
        property string textoConfirmar: ""
        property var aoConfirmarPeca: null
        function confirmar(t, m, botao, acao) {
            perguntas++; titulo = t; textoConfirmar = m
            if (botao === "Fechar o caixa") aoFecharCaixa = acao
            if (botao === "Apagar")
                aoConfirmarPeca = acao
            if (botao === "Excluir rascunho" || (botao === "Sair" && t === "Sair sem salvar?"))
                descartar = acao
        }
        // Com `perguntaReal`, a pergunta é a do Main (extraída pela `cena`) na janelinha de verdade.
        property bool perguntaReal: false
        Dialogo { id: dialogoReal }
        PerguntaMotivo { id: motivoReal }
        property bool abismoVariacao: false
        function orientarVariacao(ativa) { abismoVariacao=ativa }
        function confirmarDescarteOuAnotarNaJanelinha(t,m,p,d,a,r) {
            perguntas++; titulo=t; mensagem=m; descartar=()=>{if(d()!==false)p.close()}; anotar=()=>{if(a())p.close()}
        }
        function confirmarDescarteOuAnotar(t, m, d, a) {
            perguntas++; titulo = t; mensagem = m; descartar = d; anotar = a
            if (perguntaReal)
                perguntarDeVerdade(t, m, d, a)
        }
        function reavaliarValidacaoProgressiva() {}
        function encerrarValidacaoProgressiva() {}
        function largarGuia() {}
        property var pilhaSuspensaoF11: []
        Movimento { id: movimento }
        property var rolarAteItem: null
        property var saidas: ({fechar:()=>{}})
        property var escolhaDoRascunho: ({close:()=>{}})
        property var perguntaDeFechar: null
        property bool fecharDepoisDaPergunta: false
        property string erroGeral: ""
        property var janelinhasFechando: []
        function perguntasSemResposta() { return [] }
        function iniciarValidacaoProgressiva() { return false }
        property var ultimaAlteracao: null
        property bool conferirSenhaReal: false
        PedirGerente { id: pedirGerente }
        ResolverAli { id: resolverAli }
        property var gerenteConcluiu: []
        property var descarteDoGerente: null
        property var retomadaGerente: null
        PERGUNTA_DESCARTE_DESATIVADO
        property int baixasConferidas: 0
        property var pedidoOrdem: null
        property bool suspenderOrdem: false
        property var pedidosDeVenda: []
        function chamarGerente(cmd, dados, fim, chave) {
            if(cmd==="xml_lote_desfazer") { Api.loteConfirmado=dados; return }
            if(cmd==="produto_apagar" || cmd==="codigos_registrar_caixa_novo") { ultimaAlteracao={cmd:cmd,dados:dados}; return }
            if (conferirSenhaReal)
                return gravarComGerente(cmd,dados,fim,chave)
            if(cmd==="config_comissao_salvar") { ultimaAlteracao={cmd:cmd,dados:dados}; fim({ok:false,erro:"Recusado"}); return }
            if(cmd==="comissao_fechar") { ultimaAlteracao={cmd:cmd,dados:dados}; fim({ok:true,dados:{}}); return }
            if(cmd==="cheque_desfazer") { ultimaAlteracao={cmd:cmd,dados:dados}; fim({ok:false,campo:"versao",erro:"Mudou"}); return }
            if(cmd==="cheque_repassar" || cmd==="pagar_pagar" || cmd==="pagar_lancar") { ultimaAlteracao={cmd:cmd,dados:dados}; fim({ok:false,erro:"Teste"}); return }
            if (cmd === "os_salvar") {
                if (suspenderOrdem) pedidoOrdem={dados:dados,chave:chave,responder:fim}
                else fim(Api.gravar(cmd,dados,chave))
                return
            }
            if (cmd === "venda_concluir" || cmd === "orcamento_salvar") {
                pedidosDeVenda.push(cmd)
                if (Api.preverDescontos) {
                    ultimaAlteracao={cmd:cmd,dados:dados}
                    fim({ok:false,campo:"totalConferido",erro:"Confira os preços."})
                    return
                }
                fim(Api.gravar(cmd, dados, chave))
                return
            }
            if (cmd === "receber_baixar") { baixasConferidas++; fim(Api.gravar(cmd, dados, chave)); return }
            if (cmd === "trabalho_gerente_abrir") { fim({ok:dados.id===retomadaGerente.resumo.id,dados:retomadaGerente}); return }
            if (cmd === "trabalho_gerente_descartar") { descarteDoGerente=dados; fim({ok:true}); return }
            if (cmd === "trabalho_gerente_concluir") { gerenteConcluiu.push(dados.id); fim({ok:true, dados:{}}); return }
            if (cmd === "config_salvar") {
                if (Api.recusaConfig) { fim(Api.recusaConfig); return }
                Api.cfg=dados; fim({ok:true,dados:{}}); return
            }
            if (cmd === "produto_salvar")
                fim({ok:true, dados:Object.assign(Api.chamar("produto_abrir",{id:"salva"}).dados, {nome:dados.nome})})
        }
        property var avisos: []
        property string tipoDoAviso: ""
        function avisar(m, tipo) { avisos.push(m); tipoDoAviso = tipo || "" }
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
        // Sem andar aos poucos: já no lugar, e avisa quem espera a chegada (a luz da guia).
        function rolarSuave(area, y, opcoes) { if (opcoes && opcoes.aoTerminar) { area.contentY = y; opcoes.aoTerminar() } }
        function rolarAteIndice() {}
        QtObject {
            id: rolagemEscolher
            property var chamada: []
            function rolarAteIndice(lista, indice, modo) { chamada=[lista,indice,modo] }
        }
        function atualizarEstado() {}
        property var acessos: ["configuracoes","gerente","custos_ficha"]
        readonly property var nomesDasAcoes: ({configuracoes:"Configurações da loja",comissao:"Comissão"})
        function podeGerente(acao) {
            // Durante o pedido demorado o núcleo retorna ocupado, sem conceder nova autorização.
            return !Api.emCurso && (acessos.includes(acao) || Api.consultasComSenha.includes(acao))
        }
        property var senhasPedidas: []
        property bool autorizarTeste: false
        function comGerenteVarias(acoes,nome,depois,desistiu) {
            if (acoes.every(a=>podeGerente(a))) depois()
            else if (desistiu) desistiu()
        }
        function comGerente(acao, depois, desistiu) {
            if (conferirSenhaReal) return consultaReal(acao,depois,desistiu)
            if (!podeGerente(acao)) {
                senhasPedidas.push(acao)
                if (autorizarTeste)
                    acessos = acessos.concat([acao])
            }
            if (podeGerente(acao)) depois()
            else if (desistiu) desistiu()
        }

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
        // As pausas do programa (a de 600 ms, que guarda o rascunho) contam no relógio da janela, que atrasa quando o
        // computador está ocupado: ali, uma espera de 700 ms no relógio da parede acabava antes delas. Esta espera conta no
        // mesmo relógio: a pausa que começou antes dela, e é mais curta, já acabou quando ela acaba.
        Timer { id: relogio }
        function passar(ms) {
            if (ms <= 0)
                return
            relogio.interval = ms
            relogio.restart()
            tryVerify(() => !relogio.running, 60000, "o relógio da janela parou")
        }
        function init() {
            Api.respostaBalcao = null
            Api.emCurso = ""
            Api.estoqueTeste=null
            Api.consultarFinanceiro=null
            Api.falhaListaPagar=false
            Api.acessosFinanceiros=[]
            janela.conferirSenhaReal=false; Api.taxaTeste="2,5"; Api.autorizada=null; Api.gravacoesTaxa=0; Api.consultasComSenha=[]
            janela.senhasPedidas=[]; janela.autorizarTeste=false
            janela.testarPilha=false
            Api.apuradas=[]; Api.encerradas=[]; Api.percentuaisLiberados=false
            janela.estado = {usuario:{id:"u",gerente:true}}
            // A ficha de peça da simulação vem com verCustos e preços preenchidos.
            janela.acessos = ["configuracoes","gerente","custos_ficha"]
            janela.entrou = 0
            Api.acoesSalvas = ({})
            Api.horaDaGuarda=[]
            Api.guardas=[]; Api.concluidos=[]; Api.recusar=false
            janela.perguntas = janela.voltas = 0
            janela.anotar = janela.descartar = janela.outro = janela.lote = janela.voltaDaGuia = null
            janela.perguntasManter = 0
            Api.recusarGuarda = false; Api.calcularFalta = false; Api.pendenciaTeste = null
            Api.ordemTeste = ({}); Api.erroDaOs = ""
            Api.descartados = []; Api.compraGravada = null; Api.gravados = []; Api.recusarCompra = false
            Api.campoRecusado = "freteExtra"; Api.regraDoTroco = false; Api.fatoresEnviados = []; Api.fretesRecusados = []
            janela.titulo = janela.mensagem = ""; janela.perguntaReal = false; janela.avisos = []
            Api.totalVenda = Api.saldoTeste = "10,00"; Api.parcelasTeste = []; Api.painelRepasse = null
            Api.preverDescontos = false; Api.calcularCarrinho = false; janela.enderecoTeste = ""
            janela.seguraManter = false; janela.aoManter = null; janela.gerenteConcluiu = []; janela.descarteDoGerente = janela.retomadaGerente = null
            Api.caixaFechado = janela.guiaReal = false; janela.guiaAtiva = null; janela.fimDaGuia = null; guia.faixas = []; guia.encerradas = 0
        }
        function cleanup() { Api.aceitaBaixa=false; Api.caixaVenda=false; Api.ofertaTeste=false; Api.acompanhaTeste=true; Api.empresaTeste=false; Api.cfg=({}); dialogoReal.close(); pilha.clear(StackView.Immediate); pagina.source = ""; wait(1) }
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
        // Na ficha, o título do preço é o nome da tabela. Os mesmos editores passam para Outros preços.
        function campoDaFicha(nome) {
            const t = pagina.item
            if (!t || typeof t.linhasDePreco !== "function") return null
            if (nome === "% sobre o custo") return t.linhasDePreco()[0].campoLucro
            if (nome === "Preço de revenda") return t.linhasDePreco()[0].campoPreco
            if (nome === "Peça ativa (aparece na busca e na venda)") return procurar(t, i => i.text === (t.servico ? "Serviço ativo" : "Peça ativa") && i.checked !== undefined)
            if (nome === "Estoque mínimo" || nome === "Local na prateleira")
                return procurar(t, i => i.rotulo === (nome === "Estoque mínimo" ? "Mínimo" : "Local") && i.entrada)
            return null
        }
        function campo(rotulo) {
            const c = campoDaFicha(rotulo) || procurar(pagina.item, i => i.rotulo === rotulo && i.texto !== undefined)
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
        function test_comcfg_variacao_enter_depois_de_corrigir_cor() {
            Api.tipo="produto"
            janela.estado={usuario:{id:"bia",gerente:true}}
            janela.conferirSenhaReal=true
            const t=abrir("Peca",{produtoId:"p"})
            t.abrirVariacao()
            const p=findChild(t,"painelVariacao")
            tryVerify(()=>p.opened)
            editar(localizar("Este produto é",p.contentItem),"P")
            const novo=localizar("Novo tamanho ou cor",p.contentItem)
            editar(novo,"M")
            novo.confirmado()
            tryVerify(()=>p.conferindo)
            editar(novo,"G")
            novo.confirmado()
            verify(!p.gravando && !pedirGerente.visible)
            compare(Api.gravacoesTaxa,0)
            p.close()
        }
        function test_comcfg_variacao_gerente_tambem_confirma() {
            janela.estado={usuario:{id:"bia",gerente:true}}
            janela.conferirSenhaReal=true
            janela.chamarGerente("produto_variacao_criar",{id:"p",nova:"M",atual:"P",comissao:"0",comissaoOrigem:"0"},()=>{},Api.novaChave())
            tryVerify(()=>pedirGerente.opened)
            compare(Api.gravacoesTaxa,0)
            const c=procurar(pedirGerente.contentItem,i=>i.rotulo==="Senha do gerente")
            c.texto="senha-sintetica"
            pedirGerente.liberar()
            tryVerify(()=>!pedirGerente.visible)
            compare(Api.gravacoesTaxa,1)
        }
        function test_comcfg_variacao_confere_taxa_antes_de_criar() {
            Api.tipo="produto"
            const t=abrir("Peca",{produtoId:"p"})
            t.ficha=Object.assign({},t.ficha,{comissao:"0"})
            t.abrirVariacao()
            const p=findChild(t,"painelVariacao")
            tryVerify(()=>p.opened)
            editar(localizar("Este produto é",p.contentItem),"P")
            editar(localizar("Novo tamanho ou cor",p.contentItem),"M")
            t.criarVariacao()
            const campo=findChild(p.contentItem,"comissaoVariacao")
            verify(campo.visible)
            compare(campo.texto,"0")
            verify(p.conferindo)
            const luz=procurar(p.contentItem,i=>i.luzes!==undefined && i.destacar!==undefined)
            tryVerify(()=>luz && luz.luzes.length===1 && Math.abs(luz.luzes[0].width-campo.caixaDaLuz.width)<1)
            editar(campo,"6")
            const r=t.coletarRetrato()
            compare(r.variacaoEmCurso.comissao,"6")
            compare(r.variacaoEmCurso.nova,"M")
            verify(t.alterado)
            tryVerify(()=>janela.abismoVariacao)
            const antes=janela.perguntas
            p.retornar()
            compare(janela.perguntas,antes+1)
            verify(p.opened)
            janela.anotar()
            tryVerify(()=>!p.opened)
            compare(Api.guardas[Api.guardas.length-1].chaveOperacao,r.variacaoEmCurso.chave)
            tryVerify(()=>!janela.abismoVariacao)
            const outra=abrir("Peca",{produtoId:"p",rascunhoRecuperado:{estado:r,resumo:{id:"auto"}}})
            const q=findChild(outra,"painelVariacao")
            tryVerify(()=>q.opened)
            compare(findChild(q.contentItem,"comissaoVariacao").texto,"6")
            janela.requestActivate()
            tryVerify(()=>janela.active && q._eDeCima)
            findChild(q.contentItem,"comissaoVariacao").focarSempre()
            tryVerify(()=>findChild(q.contentItem,"comissaoVariacao").entrada.activeFocus)
            verify(q.emCurso && !!outra.estadoVariacao())
            const antesDoEsc=janela.perguntas
            keyClick(Qt.Key_Escape)
            tryCompare(janela,"perguntas",antesDoEsc+1)
            janela.descartar()
            tryVerify(()=>!q.opened)
        }
        function test_din02_ficha_acompanha_desconto_ou_guarda_excecao() {
            Api.tipo = "produto"
            const t = abrir("Peca",{produtoId:"p"})
            const c = localizar("Desconto máximo",t)
            compare(c.texto,"10")
            compare(t.alterado,false)
            t.tipo = "servico"
            compare(c.texto,"5")
            t.mudarAcompanha(false)
            compare(c.texto,"")
            editar(c,"0")
            compare(t.coletar().descontoMaximo,"0")
            t.mudarAcompanha(true)
            compare(c.texto,"5")
            t.mudarAcompanha(false)
            compare(c.texto,"0")
        }

        function test_din02_desfazer_desconto_preserva_a_escolha_da_tabela() {
            Api.tipo="produto"
            const t=abrir("Peca",{produtoId:"p"})
            const c=localizar("Desconto máximo",t)
            const original=t.coletar().descontoMaximo
            compare(c.texto,"10")
            editar(c,"")
            verify(!t.acompanha)
            editar(c,"10")
            verify(t.acompanha)
            compare(t.coletar().descontoMaximo,original)
            verify(!t.alterado)
            editar(c,"8")
            verify(!t.acompanha)
            const gravado=JSON.parse(JSON.stringify(t.coletarRetrato()))
            t.restaurarRetrato(gravado)
            compare(c.texto,"8")
            editar(c,"10,00")
            verify(t.acompanha)
            verify(!t.alterado)
            t.mudarAcompanha(false)
            editar(c,"10")
            verify(!t.acompanha,"o interruptor foi desligado pela pessoa")
            verify(t.alterado)
            compare(t.coletar().descontoMaximo,"10")
        }
        function test_din02_religar_a_tabela_descarta_so_a_digitacao() {
            Api.tipo="produto"
            const t=abrir("Peca",{produtoId:"p"})
            const c=localizar("Desconto máximo",t)
            const antes=t.coletar().descontoMaximo
            editar(c,"8")
            verify(!t.acompanha)
            t.mudarAcompanha(true)
            compare(c.texto,"10")
            compare(t.coletar().descontoMaximo,antes)
            verify(!t.alterado)
            t.mudarAcompanha(false)
            compare(c.texto,antes)
        }
        function test_din02_preco_antes_do_desconto() {
            Api.tipo="produto"
            const t=abrir("Peca",{produtoId:"p"})
            const c=localizar("Desconto máximo",t)
            const antes=t.coletar().descontoMaximo
            editar(t.linhasDePreco()[0].campoPreco,"30")
            verify(!t.acompanha)
            editar(c,"8")
            compare(t.coletar().descontoMaximo,"8")
            t.mudarAcompanha(true)
            verify(t.acompanha)
            compare(c.texto,"10")
            compare(t.coletar().descontoMaximo,antes)
            verify(!t.alterado)
            t.mudarAcompanha(false)
            compare(c.texto,"8")
            editar(c,"7")
            t.mudarAcompanha(true)
            compare(t.coletar().descontoMaximo,antes)
        }
        function test_din02_rascunho_da_tabela_religada() {
            Api.tipo="produto"
            const t=abrir("Peca",{produtoId:"p"})
            const antes=t.coletar().descontoMaximo
            editar(localizar("Nome da peça",t),"Exemplo")
            editar(t.linhasDePreco()[0].campoPreco,"30")
            editar(localizar("Desconto máximo",t),"8")
            t.mudarAcompanha(true)
            verify(t.acompanha && t.alterado)
            verify(t.guardarRascunhoAgora(true))
            const guarda=Api.guardas[Api.guardas.length-1]
            verify(guarda.anotar)
            Api.guardadoTeste=guarda.estado
            let rec
            try {
                rec=Api.chamar("trabalho_abrir",{id:"auto"})
                verify(rec.ok)
            } finally {
                Api.guardadoTeste=null
            }
            const novo=abrir("Peca",{produtoId:"p",rascunhoRecuperado:rec.dados})
            verify(novo.acompanha)
            compare(novo.coletar().descontoMaximo,antes)
            compare(localizar("Desconto máximo",novo).texto,"10")
            novo.mudarAcompanha(false)
            compare(localizar("Desconto máximo",novo).texto,"8")
        }
        function test_din02_venda_confere_antes_de_gravar() {
            janela.pedidosDeVenda = []
            const t = vendaComPagamento()
            t.concluir([{forma:"dinheiro", valor:"10"}])
            t.salvarOrcamento(3,"")
            compare(janela.pedidosDeVenda, ["venda_concluir","orcamento_salvar"])
        }

        function test_pec09_enviar_quantidade_vista() {
            Api.tipo="produto"
            Api.estoqueTeste={saldo:"0",valor:0,unidade:"PC"}
            const t=abrir("Peca",{produtoId:"p"})
            janela.ultimaAlteracao=null
            janela.aoConfirmarPeca=null
            t.apagar()
            verify(!!janela.aoConfirmarPeca)
            Api.estoqueTeste={saldo:"30",valor:30000,unidade:"PC"}
            janela.aoConfirmarPeca()
            compare(janela.ultimaAlteracao.cmd,"produto_apagar")
            compare(janela.ultimaAlteracao.dados.estoqueConferido,"0")
            compare(janela.ultimaAlteracao.dados.unidadeConferida,"PC")
        }
        function test_pec09_estoque_ao_perguntar_data() {
            return [{tag:"com estoque",saldo:"30",valor:30000,unidade:"PC"},
                    {tag:"fracionado",saldo:"2,75",valor:2750,unidade:"KG"},
                    {tag:"negativo",saldo:"-1",valor:-1000,unidade:"PC"},
                    {tag:"zerado",saldo:"0",valor:0,unidade:"PC"},
                    {tag:"serviço",saldo:"0",valor:0,unidade:"UN",servico:true},
                    {tag:"já apagada",saldo:"5",valor:5000,unidade:"PC",apagada:true},
                    {tag:"falha de leitura",erro:"Não consegui atualizar a peça."}]
        }
        function test_pec09_estoque_ao_perguntar(d) {
            Api.tipo=d.servico?"servico":"produto"
            const t=abrir("Peca",{produtoId:"p"})
            // Outra pessoa mudou a quantidade depois de a ficha abrir.
            Api.estoqueTeste=d
            janela.ultimaAlteracao=null
            const avisos=janela.avisos.length
            const botao=findChild(t,"botaoApagarPeca")
            tryVerify(()=>!!botao && botao.visible)
            botao.click()
            compare(janela.ultimaAlteracao,null)
            if(d.erro || d.apagada) {
                compare(janela.perguntas,0)
                compare(janela.avisos.length,avisos+1)
                compare(janela.avisos[avisos],d.erro || "Esta peça já foi apagada.")
                return
            }
            compare(janela.perguntas,1)
            const texto=janela.textoConfirmar
            verify(texto.includes("não se desfaz"))
            if(d.valor)
                verify(texto.includes(d.saldo+" "+d.unidade) && texto.toLowerCase().includes("estoque"),texto)
            else
                verify(!texto.toLowerCase().includes("estoque"))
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
                passar(710)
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
        function test_tel20_confirmacao_na_origem_data() {
            return [{tag:"outra-tela"},{tag:"outro-usuario"},{tag:"troca-integral"}]
        }
        function test_tel20_confirmacao_na_origem(d) {
            janela.requestActivate()
            tryVerify(()=>janela.active)
            const tela=pilha.push("rustinho/TelaOrdem.qml",{osId:"o"},StackView.Immediate)
            tela.trabalhoDesativadoId="de-outra-pessoa"
            let voltas=0
            tela.descartarRascunho(()=>++voltas,true)
            tryVerify(()=>perguntaDescartarDesativado.opened)
            if (d.tag==="troca-integral") {
                verify(janela.trocarPara("TelaReceber"))
                compare(pilha.depth,1)
                verify(pilha.currentItem!==tela)
            } else {
                if (d.tag==="outro-usuario") janela.estado={usuario:{id:"novo",gerente:false}}
                else pilha.push("rustinho/TelaReceber.qml",{},StackView.Immediate)
                perguntaDescartarDesativado.close()
            }
            tryVerify(()=>!perguntaDescartarDesativado.visible)
            compare(voltas,0)
            compare(janela.descarteDoGerente,null)
            compare(Api.descartados,[])
            verify(!janela.avisos.some(m=>m.includes("Rascunhos")))
        }
        function test_tel20_recusa_descarte_data() {
            return ["Pessoa","Ordem","Receber","Peca","Etiquetas"].map(tag=>({tag}))
        }
        function test_tel20_recusa_descarte(d) {
            Api.tipo="produto"
            // Sem peças a posição da folha é uma preferência. Aqui há lista para descartar.
            const tela=abrir(d.tag,({Pessoa:{pessoaId:"cliente"},Ordem:{osId:"o"},
                                    Peca:{produtoId:"p"},Etiquetas:{produtoId:"p"}})[d.tag])
            if (d.tag==="Receber") {
                tela.abrirCliente("c")
                tela.marcadas=["p1"]
            } else if (d.tag==="Etiquetas") {
                compare(tela.itens.length,1)
                tela.comLoja=!tela.comLoja
            } else editar(campo(({Pessoa:"Nome",Ordem:"Cliente (cadastrado)",Peca:"Nome da peça"})[d.tag]),"Mudança")
            tela.guardarRascunhoAgora()
            compare(Api.guardas.length,1)
            // A OS pergunta na janelinha dela; as outras, na do programa.
            function pedir() {
                tela.aoEsc()
                if (d.tag!=="Ordem") return verify(!!janela.descartar)
                tryVerify(()=>findChild(tela,"saidaDaOrdem").opened)
            }
            function descartar() {
                if (d.tag!=="Ordem") return janela.descartar()
                procurar(findChild(tela,"saidaDaOrdem").contentItem,i=>i.text==="Sair sem salvar" && i.clicked).clicked()
                tryVerify(()=>!findChild(tela,"saidaDaOrdem").visible)
            }
            pedir()
            Api.recusar=true
            descartar()
            compare(janela.voltas,0,"A saída precisa esperar o descarte")
            compare(Api.descartados,[])
            verify(janela.avisos.includes("Descarte recusado"))
            if (d.tag!=="Etiquetas") compare(tela.rascunhoId,"auto")
            if (d.tag==="Receber") compare(tela.marcadas,["p1"])
            janela.descartar=null
            Api.recusar=false
            pedir()
            descartar()
            compare(Api.descartados,["auto"])
            compare(janela.voltas,1)
        }
        function test_tel20_desativado_data() {
            return ["Pessoa","Ordem","Receber","Vender"].map(tag=>({tag}))
        }
        function test_tel20_desativado(d) {
            janela.requestActivate()
            tryVerify(()=>janela.active)
            const tipo=({Pessoa:"pessoa",Ordem:"os",Receber:"receber",Vender:"venda"})[d.tag]
            const alvo=({Pessoa:"cliente",Ordem:"o",Receber:"c",Vender:"o"})[d.tag]
            const inicial=d.tag==="Vender" ? vendaComPagamento()
                : abrir(d.tag,({Pessoa:{pessoaId:alvo},Ordem:{osId:alvo}})[d.tag])
            if (d.tag==="Receber") inicial.abrirCliente(alvo)
            const estado=JSON.parse(JSON.stringify(inicial.coletarRetrato()))
            pagina.source=""
            pilha.clear(StackView.Immediate)
            const id="de-outra-pessoa"
            janela.retomadaGerente={resumo:{id,tipo,alvoId:alvo,resumoSha256:"rev"},estado}
            janela.retomarTrabalhoDesativado({id},"Conferir")
            tryVerify(()=>!!pilha.currentItem && !pilha.busy)
            const tela=pilha.currentItem
            compare(tela.trabalhoDesativadoId,id)
            const antes=tela.rascunhoId
            let voltas=0
            tela.descartarRascunho(()=>++voltas)
            tryVerify(()=>perguntaDescartarDesativado.opened)
            keyClick(Qt.Key_Escape)
            tryVerify(()=>!perguntaDescartarDesativado.visible)
            compare(tela.rascunhoId,antes)
            compare(tela.trabalhoDesativadoId,id)
            compare(voltas,0)
            compare(janela.descarteDoGerente,null)
            tela.descartarRascunho(()=>++voltas)
            tryVerify(()=>perguntaDescartarDesativado.opened)
            editar(localizar("Motivo do descarte",perguntaDescartarDesativado.contentItem),"Conferido")
            perguntaDescartarDesativado.confirmar()
            compare(janela.descarteDoGerente,{id,motivo:"Conferido"})
            compare(voltas,1)
            compare(tela.trabalhoDesativadoId,"")
            compare(tela.rascunhoId,"")
            compare(Api.descartados,[])
            tela.trabalhoDesativadoId="segundo"
            tela.concluirRascunho("recebimento")
            compare(janela.gerenteConcluiu,["segundo"])
            compare(tela.trabalhoDesativadoId,"")
            compare(Api.concluidos,[])
        }
        function test_tel20_gravar_data() {
            return ["pessoa","os","receber","venda"].map(tag=>({tag}))
        }
        function test_tel20_gravar(d) {
            let tela
            if (d.tag==="os") {
                Api.ordemTeste={atualizadoEm:"rev-os"}
                tela=abrir("Ordem",{osId:"o"})
                editar(campo("Cliente (cadastrado)"),"Bia")
            } else if (d.tag==="pessoa") {
                tela=abrir("Pessoa",{pessoaId:"cliente",papel:"cliente"})
                tela.ficha.atualizadoEm="rev-pessoa"
                editar(campo("Nome"),"Bia")
            } else if (d.tag==="receber") {
                tela=r2_divida(true)
                tela.conta.revisaoBase="rev-receber"
            } else {
                tela=vendaComPagamento()
                tela.rascunhoId="anterior"
                tela.rascunhoResumo="conferido"
                tela.exigeConferencia=true
            }
            const salvar=()=>d.tag==="venda" ? tela.guardarRascunhoAgora(true,true)
                                            : tela.guardarRascunhoAgora(true)
            const id=tela.rascunhoId
            const antes=Api.guardas.length
            Api.recusarGuarda=true
            salvar()
            compare(tela.rascunhoId,id)
            verify(tela.rascunhoFalhou)
            compare(Api.guardas.length,antes)
            Api.recusarGuarda=false
            salvar()
            compare(Api.guardas.length,antes+1)
            const pedido=Api.guardas[antes]
            compare(pedido.tipo,d.tag)
            compare(pedido.id,id)
            compare(pedido.alvoId,({os:"o",pessoa:"cliente",receber:"c",venda:"o"})[d.tag])
            verify(!!pedido.chaveOperacao)
            if (d.tag==="venda") {
                compare(pedido.resumoEsperado,"conferido")
                verify(pedido.exigeConferencia)
                compare(pedido.chaveOperacao,tela.chaveVenda)
                compare(pedido.estado.chaveOrcamento,tela.chaveOrcamento)
                compare(tela.rascunhoResumo,"resumo")
            } else compare(pedido.baseAtualizadoEm,"rev-"+d.tag)
            if (d.tag!=="os") verify(pedido.anotar)
            verify(!tela.rascunhoFalhou)
            compare(tela.rascunhoId,"auto")
            compare(tela.rascunhoStatus,"Guardado às 18:26")
        }
        function test_tel10_encerrar_rascunho_os_data() {
            return [{tag:"excluir", excluir:true}, {tag:"cancelar", excluir:false},
                    {tag:"excluida-com-copia", excluir:true, recusar:true},
                    {tag:"cancelada-com-copia", excluir:false, recusar:true},
                    {tag:"excluida-sem-motivo", excluir:true, desativado:"motivo"},
                    {tag:"cancelada-sem-senha", excluir:false, desativado:"senha"},
                    {tag:"excluida-sem-descarte", excluir:true, desativado:"recusa"},
                    {tag:"cancelada-sem-descarte", excluir:false, desativado:"recusa"},
                    {tag:"cancelada-com-gerente", excluir:false, desativado:"confirmada"}]
        }
        function test_tel10_encerrar_rascunho_os(d) {
            janela.requestActivate()
            tryVerify(()=>janela.active)
            Api.ordemTeste = {situacao:d.excluir ? "rascunho" : "orcamento"}
            const t = abrir("Ordem", {osId:"o"})
            t.rascunhoId = "trabalho"
            let executar
            if (d.excluir) {
                t.excluirRascunho()
                verify(!!janela.descartar)
                executar = janela.descartar
            } else {
                const botao = procurar(t, i => i.text === "Cancelar OS" && typeof i.clicked === "function")
                verify(!!botao)
                botao.clicked()
                const painel = () => janela.janelinhasAbertas.find(p => p.textoBotao === "Cancelar OS")
                tryVerify(() => !!painel())
                const p = painel()
                executar = () => p.confirmar()
            }
            Api.aceitaBaixa = false
            executar()
            compare([Api.descartados.length,t.rascunhoId], [0,"trabalho"])
            Api.aceitaBaixa = true
            Api.recusar=!!d.recusar
            if (d.desativado) {
                t.trabalhoDesativadoId="de-outra-pessoa"
                janela.estado={usuario:{id:"cx",gerente:false}}
                janela.conferirSenhaReal=true
                Api.recusar=d.desativado==="recusa"
                Api.ordemTeste={situacao:"cancelada"}
            }
            executar()
            compare(Api.gravados[1].cmd, d.excluir ? "os_rascunho_excluir" : "os_cancelar")
            if (d.desativado) {
                tryVerify(()=>perguntaDescartarDesativado.opened)
                if (d.desativado!=="motivo") {
                    editar(localizar("Motivo do descarte",perguntaDescartarDesativado.contentItem),"Conferido")
                    perguntaDescartarDesativado.confirmar()
                    tryVerify(()=>pedirGerente.opened)
                    if (d.desativado==="senha") keyClick(Qt.Key_Escape)
                    else {
                        editar(localizar("Senha do gerente",pedirGerente.contentItem),"senha-sintetica")
                        pedirGerente.liberar()
                    }
                    tryVerify(()=>!pedirGerente.visible)
                    if (d.desativado==="recusa") compare(perguntaDescartarDesativado.erro,"Descarte recusado")
                }
                if (d.desativado!=="confirmada") keyClick(Qt.Key_Escape)
                tryVerify(()=>!perguntaDescartarDesativado.visible)
                compare(Api.descartados,d.desativado==="confirmada" ? ["de-outra-pessoa"] : [])
                compare(janela.avisos.filter(m=>m.includes("Rascunhos")).length,d.desativado==="confirmada" ? 0 : 1)
                tryCompare(t,"trabalhoDesativadoId","",1000)
                compare(t.rascunhoId,"")
                compare(janela.voltas,d.excluir ? 1 : 0)
                if (!d.excluir) compare(t.ficha.situacao,"cancelada")
                compare(Api.gravados.length,2)
                return
            }
            compare(Api.descartados, d.recusar ? [] : ["trabalho"])
            compare(t.rascunhoId, "")
            if (d.recusar) {
                compare(janela.voltas,d.excluir ? 1 : 0)
                verify(janela.avisos.some(a=>a.includes("Descarte recusado")))
                compare(janela.tipoDoAviso,"erro")
            }
        }
        function test_tel13_oferta_exige_preco() {
            Api.tipo = "produto"
            const t = abrir("Peca",{produtoId:"p"})
            const oferta = procurar(t, i => i.text === "Em oferta" && i.checked !== undefined)
            const falta = () => t.pendenciasDeValidacao().some(x => x.chave === "ofertaPreco")
            verify(!falta())
            oferta.click()
            verify(falta())
            editar(campo("Preço da oferta"), "9,00")
            verify(!falta())
            editar(campo("Preço da oferta"), "  ")
            verify(falta())
            oferta.click()
            verify(!falta())
        }
        function test_tel14_nome_local_na_recusa() {
            const t = abrir("Compras", {})
            compare(t.nomeArquivo("file:///pasta/item%2010%25.xml"), "item 10%.xml")
            compare(t.nomeArquivo("content://pasta/item%2010%25.xml"), "item 10%.xml")
            compare(t.nomeArquivo("/pasta/item%20.xml"), "item%20.xml")
            compare(t.nomeArquivo("C:\\pasta\\item 10%.xml"), "item 10%.xml")
            compare(t.nomeArquivo("file:///pasta/nome%.xml"), "nome%.xml")
        }
        function test_numeros_e_caixas() {
            Api.tipo = "servico"
            Api.acompanhaTeste = false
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
        // 0.9.20 (dono, 20/12/2026): digitar um preço ou um lucro, mesmo repetindo o valor, protege a peça que acompanhava
        // as tabelas. É uma mudança por salvar, e quem a desfaz é o interruptor. Na peça que já não acompanhava, repetir o
        // valor continua sendo desfazer (test_campo e test_numeros_e_caixas).
        function test_preco_repetido_na_peca_que_acompanha_data() {
            const casos = []
            for (const tipo of ["produto", "servico"])
                for (const nome of ["% sobre o custo", "Preço de revenda"])
                    casos.push({tag:tipo + "-" + nome, tipo:tipo, nome:nome})
            return casos
        }
        function test_preco_repetido_na_peca_que_acompanha(d) {
            Api.tipo = d.tipo
            const t = abrir("Peca",{produtoId:"p"})
            estado(false)
            const c = campo(d.nome)
            const original = c.texto
            editar(c, original + "7")
            estado(true)
            editar(c, original)
            estado(true)
            t.guardarRascunhoAgora()
            compare(Api.guardas[0].estado.ficha.acompanha, false)
            const marca = findChild(t, "acompanharTabela")
            compare(marca.checked, false)
            marca.click()
            compare(marca.checked, true)
            estado(false)
            seta(false)
            compare(Api.concluidos,["auto"])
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
        function test_din06_ordem_cadastra_servico_na_ficha() {
            Api.tipo="produto"
            const t=abrir("Peca",{produtoId:"",novoServico:true,voltarAoConcluir:true})
            tryVerify(()=>t.servico)
            compare(t.tipo,"servico")
        }
        function test_din08_saldo_da_ordem_da_ficha_e_do_rascunho() {
            Api.ordemTeste={versaoSaldo:"lida"}
            const t=abrir("Ordem",{osId:"o"})
            compare(t.entrada().versaoSaldo,"lida")
            const r=t.coletarRetrato()
            Api.ordemTeste={versaoSaldo:"atual"}
            t.preencher(Api.chamar("os_abrir",{id:"o"}).dados)
            compare(t.entrada().versaoSaldo,"atual")
            t.restaurarRetrato(r)
            compare(t.entrada().versaoSaldo,"lida")
        }
        function test_din06_os_somente_continua_depois_da_senha() {
            const linha={tipo:"peca",produtoId:"p",descricao:"Peça",quantidade:"1",preco:"20,00",desconto:""}
            Api.ordemTeste={calculo:{itens:[linha],total:"20,00",erro:""}}
            const t=abrir("Ordem",{osId:"o"})
            t.mudarItem(0,"preco","13,00")
            const chave=t.chave
            janela.suspenderOrdem=true
            let continuou=0
            try {
                t.salvar(()=>continuou++)
                verify(!!janela.pedidoOrdem)
                compare(janela.pedidoOrdem.chave,chave)
                compare(janela.pedidoOrdem.dados.itens[0].preco,"13,00")
                compare(continuou,0)
                janela.pedidoOrdem.responder({ok:false,campo:"gerente",erro:"Cancelado"})
                compare(continuou,0)
                compare(t.chave,chave)
                compare(t.itens[0].preco,"13,00")
                verify(t.alterado)
                t.salvar(()=>continuou++)
                const f=Api.chamar("os_abrir",{id:"o"}).dados
                f.calculo.itens[0].preco="13,00"
                janela.pedidoOrdem.responder({ok:true,dados:f})
                compare(continuou,1)
                verify(!t.alterado)
            } finally {
                janela.pedidoOrdem=null
                janela.suspenderOrdem=false
            }
        }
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
        function test_din02_limites_configuracao() {
            const t = abrir("Configuracoes")
            t.secao = "vendas"
            const p = findChild(t,"descontoPeca")
            const s = findChild(t,"descontoServico")
            verify(!!p && !!s, "os dois limites em Vendas")
            editar(p, "10")
            editar(s, "5")
            compare([t.dadosLoja().descontoPeca, t.dadosLoja().descontoServico], ["10", "5"])
            verify(t.secoesMudadas().includes("vendas"))
        }

        function test_comcfg_bloqueio_direto() {
            janela.acessos = ["comissao","financeiro"]
            pagina.setSource("rustinho/TelaConfiguracoes.qml",{secao:"loja"})
            compare(pagina.status,Loader.Ready)
            const t = pagina.item
            tryCompare(janela,"voltas",1,600)
            verify(!t.config)
        }
        function test_comcfg_bloqueio_da_pilula() {
            janela.acessos = ["configuracoes","financeiro"]
            const t = abrir("Configuracoes")
            t.escolherSecao("comissao")
            compare(t.secao,"loja")
            verify(!findChild(t,"abaComissao"))
        }
        function test_comcfg_espera_nao_e_revogacao() {
            janela.acessos = ["configuracoes","simultaneidade"]
            const t = abrir("Configuracoes")
            t.escolherSecao("caixas")
            verify(t.completo)
            Api.emCurso = "p4_gerar_convite"
            try {
                wait(1250)
                compare(janela.voltas, 0)
                compare(t.opacity,0)
                verify(t.completo && !!t.config)
                compare(t.secao, "caixas")
                janela.acessos = []
            } finally {
                Api.emCurso = ""
            }
            compare(janela.voltas,1,"Revalidar antes de mostrar os dados")
            verify(!t.completo && !t.config)
        }
        function test_comcfg_expira_so_gerente() {
            janela.acessos = ["configuracoes","gerente"]
            const t = abrir("Configuracoes",{secao:"gerente"})
            verify(t.verGerente && !!t.gerente)
            const marca = procurar(t, i=>i.text === "Acessar a aba Comissão em Configurações" && i.checked !== undefined)
            marca.click()
            verify(t.secoesMudadas().includes("gerente"))
            janela.acessos = ["configuracoes"]
            tryVerify(()=>!t.verGerente && !t.gerente && t.secao==="loja",1800)
            verify(t.completo && !!t.config && !t.secoesMudadas().includes("gerente"))
            t.escolherSecao("gerente")
            compare(t.secao,"loja")
            verify(!t.gerente)
            compare(janela.senhasPedidas,["gerente"])
        }
        function test_comcfg_geral_revogada_na_tela() {
            janela.acessos = ["configuracoes","comissao"]
            const t = abrir("Configuracoes")
            janela.acessos = ["comissao"]
            t.escolherSecao("comissao")
            compare(janela.voltas,1)
            verify(!t.completo && !t.verComissao)
        }
        function test_comcfg_direta_sem_permissao() {
            janela.acessos = ["configuracoes"]
            pagina.setSource("rustinho/TelaConfiguracoes.qml",{secao:"comissao"})
            compare(pagina.status,Loader.Ready)
            tryCompare(janela,"voltas",1,600)
            verify(!pagina.item.verComissao)
        }
        function test_comcfg_volta_sem_permissao() {
            janela.acessos = ["configuracoes","comissao"]
            const t = pilha.push("rustinho/TelaConfiguracoes.qml", {secao:"comissao"}, StackView.Immediate)
            compare(t.secao,"comissao")
            pilha.push(Qt.createQmlObject("import QtQuick; Item {}", janela), {}, StackView.Immediate)
            janela.acessos = ["configuracoes"]
            pilha.pop(StackView.Immediate)
            compare(pilha.currentItem,t)
            verify(!t.verComissao && t.secao !== "comissao")
        }
        function test_comcfg_expira_com_nomes_abertos_data() {
            return [{tag:"na lista",espera:false},{tag:"durante espera",espera:true}]
        }
        function test_comcfg_expira_com_nomes_abertos(d) {
            janela.estado = {usuario:{id:"bia",gerente:false}}
            janela.acessos = ["configuracoes","comissao","comissao_outros"]
            const t = abrir("Configuracoes",{secao:"comissao"})
            const a = findChild(t,"abaComissao")
            findChild(a,"comissaoOutros").click()
            const campo = findChild(a,"comissaoPessoa")
            const lista = findChild(campo,"opcoesDaEscolha")
            verify(!!lista, "Lista de pessoas")
            const ana = () => procurar(lista.contentItem,i=>i.visible && i.text==="Ana")
            tryVerify(()=>!!ana())
            if (d.espera) Api.emCurso="gerente_liberar"
            janela.acessos = ["configuracoes","comissao"]
            try {
                if (d.espera) {
                    let oculto=false
                    for (let item=ana();item;item=item.parent)
                        if (!item.visible || item.opacity===0) oculto=true
                    verify(oculto,"Nomes continuam legíveis enquanto aguarda")
                }
            } finally {
                Api.emCurso=""
            }
            tryVerify(()=>!campo.visible && !lista.visible && !ana(),2000,"A janela com os nomes ficou aberta")
            compare(a.dados.usuarioId,"bia")
        }
        function test_comcfg_pessoal_e_terceiros() {
            janela.estado = {usuario:{id:"bia",gerente:false}}
            janela.acessos = ["configuracoes","comissao","financeiro"]
            const t = abrir("Configuracoes",{secao:"comissao"})
            const a = findChild(t,"abaComissao")
            verify(!!a && a.visible)
            compare(Api.apuradas,["bia"])
            compare(a.dados.comissao,"2,50")
            const b = findChild(t,"comissaoOutros")
            verify(!!b && b.visible)
            b.click()
            compare(Api.apuradas,["bia"])
            a.consultar("ana")
            compare(Api.apuradas,["bia"])
            janela.acessos = janela.acessos.concat(["comissao_outros"])
            b.click()
            const escolher = findChild(a,"comissaoPessoa")
            verify(escolher.visible)
            escolher.indice = escolher.modelo.indexOf("Ana")
            escolher.escolhido()
            compare(a.dados.usuarioId,"ana")
            compare(a.dados.comissao,"7,00")
            compare(janela.estado.usuario.id,"bia")
            t.escolherSecao("loja")
            tryVerify(()=>!findChild(t,"abaComissao"))
            verify(Api.encerradas.some(l=>l.includes("comissao_outros") && !l.includes("financeiro")))
        }
        function test_comcfg_encerrar_so_a_propria_tela() {
            for (const par of [["Usuarios","usuarios"],["Financeiro","financeiro"]]) {
                const t = abrir(par[0])
                Api.encerradas = []
                pagina.source = ""
                tryVerify(()=>Api.encerradas.length>0)
                compare(Api.encerradas,par[0]==="Financeiro" ? [["financeiro","financeiro_comissoes"]] : [[par[1]]])
            }
        }
        function test_comcfg_acoes_gerente_data() {
            return [{tag:"excluir",destino:"excluir",botao:"excluirGerente"},{tag:"caixa",destino:"caixa",botao:"retirarCargo"}]
        }
        function test_comcfg_acoes_gerente(d) {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["usuarios"]
            Api.retiradaGerente=null
            const t=abrir("Usuarios",{})
            const u={id:"ana",nome:"Ana",ativo:true,gerente:true,contasDeGerente:1,voce:false}
            t.editar(Object.assign({},u,{voce:true}))
            const b=findChild(t,d.botao)
            verify(!!b && !b.visible)
            t.editar(u)
            verify(b.visible)
            b.click()
            const p=findChild(t,"retiradaGerente")
            tryVerify(()=>p.opened)
            const a=findChild(p,"avisoCopiaAnterior")
            verify(a.visible && a.text.includes("cópias anteriores"))
            const senha=procurar(p.contentItem,i=>i.rotulo==="Senha do gerente" && i.texto!==undefined)
            verify(!!senha)
            p.confirmar()
            compare(Api.retiradaGerente,null)
            editar(senha,"errada")
            p.confirmar()
            compare(senha.texto,"")
            verify(p.visible)
            compare(senha.erro,"Senha incorreta.")
            editar(senha,"autorizada")
            p.confirmar()
            compare(Api.retiradaGerente,{id:"ana",destino:d.destino})
            compare(senha.texto,"")
            compare(janela.estado.usuario.id,"bia")
            const r=findChild(p,"caixasSemConfirmacao")
            tryVerify(()=>r.visible && r.text.includes("Caixa de teste"))
            tryVerify(()=>r.text.includes(d.destino==="excluir" ? "anuladas" : "Todos os caixas confirmaram"))
            p.close()
        }
        function test_pec06_destino_substituido_exige_reler() {
            const t=abrir("Duplicatas")
            const k={id:"unida",nome:"Antes"}
            t.juntarNesta({pecas:[k,{id:"d",nome:"Origem"}]},k)
            compare(janela.perguntas,0)
            verify(janela.avisos.some(m=>m.includes("mudou")))
        }
        function test_tel11_caixa_novo_precisa_de_outro_nome() {
            const antes=janela.estado
            janela.estado=Object.assign({},antes,{caixa:"Caixa 1"})
            try {
                const t=abrir("Duplicatas")
                t.codigos={repetidos:[],esperando:[],minhas:[],cruzadas:[],juntadas:[],pessoasEsperando:[],
                           pessoasRepetidas:[],pendentes:0,pendentesDeste:0,pessoasPendentes:0,
                           bloqueio:{texto:"Cópia",podeRegistrar:true,podeConfirmar:false}}
                t.confirmarCaixaNovo=true
                const campo=procurar(t,i=>String(i.rotulo).startsWith("Nome deste caixa"))
                const botao=procurar(t,i=>i.text==="Registrar" && typeof i.clicked==="function")
                verify(!!campo && !!botao)
                janela.ultimaAlteracao=null
                for(const nome of ["","  ","Caixa 1","  cAIXA   1 "]) {
                    editar(campo,nome)
                    botao.clicked()
                    compare(janela.ultimaAlteracao,null)
                    verify(campo.erro.length>0)
                    verify(t.confirmarCaixaNovo)
                }
                editar(campo," Caixa 2 ")
                botao.clicked()
                compare(janela.ultimaAlteracao.dados.nome,"Caixa 2")
            } finally { janela.estado=antes }
        }
        function test_tel12_codigo_depois_do_quinquagesimo() {
            const t=abrir("Duplicatas")
            const repetidos=Array.from({length:55},(_,i)=>({tipo:"original",codigo:"A"+i,
                pecas:[1,2].map(n=>({id:"p"+i+"-"+n,nome:"Peça "+n,codigo:"B"+i+"-"+n,variacao:"",antigo:false}))}))
            t.codigos={repetidos:repetidos,esperando:[],minhas:[],cruzadas:[],juntadas:[],pessoasEsperando:[],
                       pessoasRepetidas:[],pendentes:0,pendentesDeste:0,pessoasPendentes:0}
            t.alvo="codigo:original|A54"
            tryVerify(()=>!!t.linhaDoAlvo())
            compare(t.linhaDoAlvo().modelData.codigo,"A54")
            t.alvo="codigo:|B52-2|"
            tryVerify(()=>!!t.linhaDoAlvo())
            compare(t.linhaDoAlvo().modelData.codigo,"A52")
            const pessoas=Array.from({length:55},(_,i)=>({tipo:"codigo",codigo:"T"+i,pessoas:[1,2].map(n=>({
                nome:"Cadastro "+i+"-"+n,id:"t"+i+"-"+n,papel:"cliente",caixa:"Caixa 1"}))}))
            t.codigos=Object.assign({},t.codigos,{pessoasRepetidas:pessoas})
            tryVerify(()=>!!procurar(t,i=>i.text==="Código T54"))
            compare(t.pendencias.length,110)
        }
        function test_pec06_selecionar_duas_fichas_sem_juntar_a_terceira() {
            const t=abrir("Duplicatas")
            const itens=["P","P","M"].map((v,i)=>({id:"p"+i,codigo:String(i+1),nome:"Camisa "+(i+1),variacao:v,antigo:false}))
            t.codigos={repetidos:[{tipo:"original",codigo:"A",pecas:itens}],esperando:[],minhas:[],cruzadas:[],
                juntadas:[],pessoasEsperando:[],pessoasRepetidas:[],pendentes:0,pendentesDeste:0,pessoasPendentes:0}
            function botoes() {
                const resultado=[]
                procurar(t,i=>{ if(i.objectName==="botaoJuntarNesta") resultado.push(i); return false })
                return resultado
            }
            tryVerify(()=>botoes().length===3)
            botoes()[0].click()
            compare(janela.perguntas,0,"tem que escolher a segunda ficha")
            botoes()[1].click()
            compare(janela.perguntas,1)
            verify(janela.textoConfirmar.includes("Camisa 1") && janela.textoConfirmar.includes("Camisa 2"))
            verify(!janela.textoConfirmar.includes("Camisa 3"))
        }
        function test_pec05_duplicatas_no_assistente_sem_configuracoes() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=[]
            const t=abrir("PendenciasXml")
            const b=findChild(t,"abrirDuplicatasXml")
            verify(!!b && b.visible)
            b.click()
            tryVerify(()=>pilha.currentItem && pilha.currentItem.objectName==="duplicatasXml")
            compare(pilha.currentItem.orientar,true)
            compare(pilha.currentItem.conflitos.length,0)
            pilha.pop(StackView.Immediate)
            compare(pagina.item,t)
        }
        function test_pec05_pecas_sem_pendencias() {
            const t=abrir("Pecas")
            t.pendenciasXml=0
            verify(!findChild(t,"assistenteXmlSempre"))
            verify(!findChild(t,"botaoPendenciasXml").visible)
        }
        function test_pec05_sem_duplicatas_na_simultaneidade() {
            janela.estado={usuario:{id:"ana",gerente:true}}
            janela.acessos=["configuracoes","simultaneidade","backup"]
            const t=abrir("Configuracoes",{secao:"historico"})
            verify(!t.partesSimultaneidade.includes("duplicatas"))
            compare(t.ultimaSimultaneidade,"historico")
        }
        function test_comcfg_conflitos_tem_consulta_separada() {
            janela.estado={usuario:{id:"ana",gerente:true}}
            janela.acessos=["configuracoes","simultaneidade","backup"]
            const t=abrir("Duplicatas")
            const botao=findChild(t,"consultaComissaoDasDiferencas")
            verify(!!botao && botao.visible)
            compare(botao.acao,"historico_comissoes")
        }
        function test_avisos016_data() {
            const casos=[]
            for (const tela of ["usuarios","pagar","receber"])
                for (const toque of [false,true])
                    casos.push({tag:tela+(toque?"Toque":"Mouse"),tela,toque})
            return casos
        }
        function gesto016(d, texto, protegido) {
            let f=texto
            while (f && !(f instanceof Flickable)) f=f.parent
            verify(!!f && texto.visible,d.tag)
            tryVerify(()=>f.contentHeight-f.height>60,2000,"Faltou rolagem em "+d.tag)
            wait(120)
            const y=texto.mapToItem(f.contentItem,0,0).y+Math.min(texto.height/2,16)
            f.contentY=Math.max(0, Math.min(f.contentHeight-f.height,y-70))
            wait(50)
            const p=texto.mapToItem(f,texto.width/3,Math.min(texto.height/2,16))
            verify(f.contains(p),d.tag+" "+p)
            const antes=f.contentY
            const deslocamento=antes>55 ? 1 : -1
            const seq=d.toque ? touchEvent(f) : null
            if (seq) seq.press(0,f,p.x,p.y).commit()
            else mousePress(f,p.x,p.y)
            wait(50)
            const travou=!f.interactive
            for (const dy of [14,28,42,56]) {
                wait(26)
                if (seq) seq.move(0,f,p.x,p.y+deslocamento*dy).commit()
                else mouseMove(f,p.x,p.y+deslocamento*dy,1,Qt.LeftButton)
            }
            wait(100)
            const distancia=Math.abs(f.contentY-antes)
            if (seq) seq.release(0,f,p.x,p.y+deslocamento*56).commit()
            else mouseRelease(f,p.x,p.y+deslocamento*56)
            tryVerify(()=>f.interactive)
            compare(travou,protegido,d.tag+" no início")
            if (protegido) {
                compare(distancia,0)
                compare(f.contentY,antes)
            } else {
                // O ScrollView pode completar o arrasto com o mouse apenas na soltura.
                tryVerify(()=>Math.abs(f.contentY-antes)>5,1000,"A linha comum precisa rolar em "+d.tag)
            }
        }
        function test_avisos016(d) {
            janela.requestActivate()
            tryVerify(()=>janela.active)
            if (d.tela==="usuarios") {
                janela.estado={usuario:{id:"bia",gerente:false}}
                janela.acessos=["usuarios"]
                const t=abrir("Usuarios",{})
                const p=findChild(t,"confirmacaoJuncao")
                p.alturaLivre=332
                p.abrir({id:"a",nome:"Maria1"},[{id:"b",nome:"Maria2"}])
                tryVerify(()=>p.opened)
                p.resultado={pendentes:Array.from({length:120},(_,i)=>"Caixa "+(i+1)),eventos:[]}
                const aviso=procurar(p.contentItem,i=>typeof i.text==="string" && i.text.includes("Falta confirmar em"))
                verify(!!aviso)
                gesto016(d,aviso,true)
                const nomes=procurar(p.contentItem,i=>typeof i.text==="string" && i.text.startsWith("Caixa 1,"))
                verify(!!nomes && nomes.text.endsWith("Caixa 120."))
                gesto016(d,nomes,false)
                let rolagem=nomes
                while (rolagem && !(rolagem instanceof Flickable)) rolagem=rolagem.parent
                const fim=procurar(p.contentItem,i=>i.text==="Concluir" && i.visible && typeof i.click==="function")
                verify(!!fim)
                tryVerify(()=>!rolagem.moving)
                rolagem.contentY=rolagem.originY+rolagem.contentHeight-rolagem.height
                wait(40)
                verify(rolagem.contains(nomes.mapToItem(rolagem,12,nomes.height-3)),"Último caixa cortado")
                // O botão não rola: fica inteiro embaixo da lista.
                verify(!rolagem.contains(fim.mapToItem(rolagem,fim.width/2,2)),"Concluir rola com os nomes")
                verify(p.contentItem.contains(fim.mapToItem(p.contentItem,fim.width/2,fim.height-2)),"Concluir cortado")
                fim.click()
                tryVerify(()=>!p.visible)
            } else if (d.tela==="receber") {
                Api.saldoTeste="200,00"
                const t=conferenciaPreenchida({pagar:pagarVeio({valor:"90",saldo:"200,00",marcadas:["p1","p2"]})})
                tryVerify(()=>t.coletarRetrato().pagarAberto)
                const p=r2_janelinha("pagar")
                p.alturaLivre=530
                editar(localizar("Desconto",p.contentItem),"10%")
                findChild(p,"baseSaldo").click()
                gesto016(d,findChild(p,"avisoLimiteDesconto"),true)
                const valor=procurar(p.contentItem,i=>typeof i.text==="string" && i.text.startsWith("Deve R$"))
                verify(!!valor)
                gesto016(d,valor,false)
                p.close()
            } else {
                janela.acessos=["financeiro"]
                const conta={id:"c",fornecedorId:"f0",fornecedor:"Oficina",descricao:"Pedido",
                             valor:"5,00",saldo:"5,00",vencimento:"10/01/2027"}
                Api.painelRepasse={parcelas:[],total:"5,00",vencido:"0,00",venceHoje:"0,00",vence7Dias:"0,00",
                    creditos:Array.from({length:10},(_,i)=>({fornecedorId:"f"+i,fornecedor:"Oficina "+i,
                        numero:"10"+i,valor:"8,00",repasseId:"id"+i}))}
                const t=abrir("Financeiro",{secao:"pagar"})
                const s=procurar(t,i=>typeof i.abrirConta==="function")
                s.carregar()
                gesto016(d,findChild(s,"avisoCreditoFornecedor"),false)
                const p=findChild(s,"pagarComCredito")
                p.alturaLivre=430
                p.abrirCom(conta)
                tryVerify(()=>p.opened)
                const aviso=procurar(p.contentItem,i=>typeof i.text==="string" && i.text.includes("Confira quanto quer usar"))
                verify(!!aviso)
                gesto016(d,aviso,true)
                const comum=procurar(p.contentItem,i=>typeof i.text==="string" && i.text.startsWith("Falta R$"))
                verify(!!comum)
                gesto016(d,comum,false)
                p.close()
            }
        }
        function test_comcfg_usuarios_juntar() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["usuarios"]
            const t=abrir("Usuarios",{})
            t.editar({id:"a",nome:"Maria1",ativo:true,gerente:false,contasDeGerente:0,voce:false,
                      possiveisDuplicatas:[{id:"b",nome:"Maria2",gerente:true}]})
            const b=findChild(t,"juntarUsuarios")
            verify(!!b && b.visible)
            b.click()
            const p=findChild(t,"confirmacaoJuncao")
            tryVerify(()=>p.opened)
            const senha=procurar(p.contentItem,i=>i.rotulo==="Senha do gerente" && i.texto!==undefined)
            const atual=findChild(p.contentItem,"senhaCaixaJuncao")
            verify(!atual.visible)
            verify(!p.previa)
            editar(senha,"autorizada")
            p.confirmar()
            tryVerify(()=>!!p.previa)
            compare(senha.texto,"")
            const cargo=findChild(p.contentItem,"cargoJuncao")
            const taxa=findChild(p.contentItem,"taxaJuncao")
            compare(cargo.indice,-1)
            compare(taxa.indice,-1)
            p.confirmar()
            compare(Api.juntou,null)
            cargo.indice=1
            taxa.indice=1
            verify(atual.visible)
            editar(atual,"atual")
            editar(senha,"autorizada")
            p.confirmar()
            compare(Api.juntou,{id:"a",outro:"b",senha:true,atual:true,cargo:"gerente",taxaDe:"b",principal:"a"})
            compare(senha.texto,"")
            compare(atual.texto,"")
            verify(!p.previa)
            p.close()
        }
        function test_comcfg_usuarios_confirmar_promocao() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["usuarios"]
            const t=abrir("Usuarios",{})
            t.editar({id:"ana",nome:"Ana",ativo:true,gerente:false,contasDeGerente:0,voce:false,cargoPendente:true})
            const b=findChild(t,"confirmarCargoGerente")
            verify(!!b && b.visible)
            b.click()
            const p=findChild(t,"retiradaGerente")
            tryVerify(()=>p.opened)
            const senha=procurar(p.contentItem,i=>i.rotulo==="Senha do gerente" && i.texto!==undefined)
            const atual=findChild(p.contentItem,"senhaAtualDoCaixa")
            verify(atual.visible)
            editar(atual,"atual")
            editar(senha,"autorizada")
            p.confirmar()
            compare(Api.retiradaGerente,{id:"ana",gerente:true})
            compare(senha.texto,"")
            compare(atual.texto,"")
            p.close()
        }
        function test_comcfg_usuarios_conflito_cargo() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["usuarios"]
            const t=abrir("Usuarios",{})
            const u={id:"ana",nome:"Ana",ativo:true,gerente:false,contasDeGerente:0,voce:false,cargoPendente:true}
            t.editar(u)
            const b=findChild(t,"confirmarCargoCaixa")
            verify(!!b && b.visible)
            verify(findChild(t,"avisoCargoPendente").visible)
            verify(!findChild(t,"virarGerente").visible)
            b.click()
            const p=findChild(t,"retiradaGerente")
            tryVerify(()=>p.opened)
            const senha=procurar(p.contentItem,i=>i.rotulo==="Senha do gerente" && i.texto!==undefined)
            editar(senha,"autorizada")
            p.confirmar()
            compare(Api.retiradaGerente,{id:"ana",destino:"manter_caixa"})
            compare(senha.texto,"")
            p.close()
        }
        function test_comcfg_usuarios_perde_poderes_na_ficha() {
            janela.estado={usuario:{id:"bia",gerente:true}}
            janela.acessos=["usuarios"]
            const t=abrir("Usuarios",{})
            t.editar({id:"ana",nome:"Ana",ativo:true,gerente:true,contasDeGerente:1,voce:false})
            const b=findChild(t,"retirarCargo")
            verify(b.visible)
            b.click()
            const p=findChild(t,"retiradaGerente")
            tryVerify(()=>p.opened)
            Api.emCurso="usuario_retirar_gerencia"
            wait(1050)
            compare(t.opacity,0)
            compare(p.opacity,0)
            Api.emCurso=""
            compare(t.opacity,1)
            compare(p.opacity,1)
            verify(!t.soSair && p.opened && b.visible)
            Api.emCurso="gerente_liberar"
            janela.acessos=[]
            janela.estado={usuario:{id:"bia",gerente:false}}
            Api.emCurso=""
            verify(!t.editando && !p.alvo && !p.resultado)
            tryVerify(()=>t.soSair && !p.visible && !b.visible,2000)
            compare(t.editando,null)
            compare(t.usuarios.length,0)
        }
        function test_comcfg_usuarios_revisar_nomes() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["usuarios"]
            const t=abrir("Usuarios",{})
            const n=findChild(t,"notaDuasContas")
            t.editar(Object.assign({},t.usuarios[1],{possiveisDuplicatas:[{id:"terceira",nome:"Bia (2)",gerente:true}]}))
            verify(n.visible && n.text.includes("Bia (2)") && n.text.includes("gerente"))
            t.editar(t.usuarios[0])
            verify(!n.visible && !n.text.includes("Bia (2)"))
        }
        function test_comcfg_usuarios_edicao() {
            janela.estado = {usuario:{id:"bia",gerente:false}}
            janela.acessos = ["usuarios","comissao","configuracoes","comissao_outros"]
            const t = abrir("Usuarios",{soSair:true})
            const b = findChild(t,"botaoUsuariosComGerente")
            verify(!!b && b.visible)
            const topo = procurar(t,i=>i.titulo==="Usuários" && i.subtitulo!==undefined)
            verify(!!topo && topo.subtitulo.includes("Sair"))
            b.click()
            verify(!t.soSair)
            verify(topo.subtitulo.includes("senha") && topo.subtitulo.includes("gerente"))
            verify(!topo.subtitulo.includes("Todos acessam todas as funções"))
            t.editar(t.usuarios[1])
            verify(!procurar(t,i=>i.rotulo==="Comissão nas vendas"))
            verify(!findChild(t,"abrirComissaoCadastro"))
            editar(campo("Nome"),"Bia teste")
            t.salvar()
            compare(janela.lote.dados.nome,"Bia teste")
            verify(janela.lote.dados.comissao === undefined)
        }
        function test_comcfg_sem_atalho_de_senha() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            const t=abrir("Configuracoes",{secao:"gerente"})
            compare(t.secao,"gerente")
            verify(!procurar(t,i=>i.visible && i.text==="Trocar minha senha"))
        }
        function test_t101_escolher_peca_por_indice() {
            janela.acessos=["configuracoes","comissao"]
            const t=abrir("Configuracoes",{secao:"comissao"})
            const a=findChild(t,"abaComissao")
            procurar(a,i=>i.text==="Escolher peça ou serviço").click()
            const raiz=findChild(a,"nomeNaNota").parent.parent
            const lista=procurar(raiz,i=>typeof i.positionViewAtIndex==="function")
            verify(!!lista)
            lista.model=Array.from({length:30},(_,n)=>({id:String(n),nome:"Teste "+n,ativo:true,servico:true}))
            tryVerify(()=>lista.count===30 && lista.contentHeight>lista.height)
            ServicosDaTela.desregistrar(janela)
            try {
                verify(ServicosDaTela.registrar(rolagemEscolher))
                rolagemEscolher.chamada=[]
                lista.currentIndex=7
                compare(rolagemEscolher.chamada,[lista,7,ListView.Contain])
                ServicosDaTela.desregistrar(rolagemEscolher)
                lista.currentIndex=29
                tryVerify(()=>lista.contentY>0 && !!lista.itemAtIndex(29))
                lista.currentIndex=0
                tryVerify(()=>lista.contentY<=lista.originY)
                compare(rolagemEscolher.chamada,[lista,7,ListView.Contain])
            } finally {
                ServicosDaTela.desregistrar(rolagemEscolher)
                verify(ServicosDaTela.registrar(janela))
            }
            // Só nesta prova o atendente troca com a janelinha aberta, e ela não se tira mais da conta do primeiro. No programa há
            // um atendente só. Sem isto, a prova seguinte não abre a janelinha dela.
            for (const j of janela.janelinhasAbertas.slice())
                j.close()
            janela.janelinhasAbertas = []
        }
        function test_comcfg_busca_servico() {
            janela.acessos=["configuracoes","comissao"]
            const t=abrir("Configuracoes",{secao:"comissao"})
            const a=findChild(t,"abaComissao")
            procurar(a,i=>i.text==="Escolher peça ou serviço").click()
            const nr=findChild(a,"nomeNaNota")
            verify(!!nr)
            wait(280)
            verify(!nr.visible)
            // O campo e a nota dividem uma grade; a lista e o botão ficam na coluna de fora.
            const miolo=nr.parent.parent
            verify(!!procurar(miolo,i=>i.text==="Usar este item"))
            verify(!!procurar(miolo,i=>i.text==="Nenhuma peça ou serviço encontrado."))
        }
        function test_comcfg_minha_senha_so_gerente() {
            janela.acessos=["configuracoes"]
            janela.estado={usuario:{id:"bia",gerente:false},loja:"Auto Peças Serra",caixa:"Caixa 1"}
            const t=abrir("Configuracoes",{secao:"loja"})
            const faixa=procurar(t,i=>i.titulo==="Minha senha")
            verify(!!faixa)
            verify(!faixa.visible)
            const topo=procurar(t,i=>i.titulo==="Configurações" && typeof i.subtitulo==="string")
            verify(!!topo)
            // PDF dos modelos: embaixo do título ficam a loja e o caixa.
            compare(topo.subtitulo,"Auto Peças Serra · Caixa 1")
            janela.estado={usuario:{id:"ana",gerente:true},loja:"Auto Peças Serra",caixa:"Caixa 1"}
            tryVerify(()=>faixa.visible,500)
            compare(topo.subtitulo,"Auto Peças Serra · Caixa 1")
        }
        function test_comcfg_orientar_retirada_do_cargo() {
            janela.acessos=["configuracoes","gerente"]
            const t=abrir("Configuracoes",{secao:"gerente"})
            t.gerente={usuarios:[{nome:"Ana",gerente:true,travado:true}],acoes:[]}
            const nota=findChild(t,"notaGerentesTravados")
            tryVerify(()=>nota.visible,500)
            verify(nota.text.includes("Usuários") && nota.text.includes("Passar para caixa"))
            verify(nota.text.includes("Minha conta") && !nota.text.includes("Só a própria pessoa"))
        }
        function test_comcfg_aviso_de_senha() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=[]
            const t=abrir("Usuarios",{soSair:true,pessoaParaAbrir:"bia"})
            verify(!t.editando)
            const b=findChild(t,"botaoUsuariosComGerente")
            b.click()
            verify(!t.editando && t.soSair)
            janela.autorizarTeste=true
            b.click()
            verify(!t.soSair)
            compare(t.editando.id,"bia")
        }
        function test_comcfg_modo_discreto() {
            janela.estado = {usuario:{id:"bia",gerente:false}}
            janela.acessos = ["configuracoes","comissao"]
            const t = abrir("Configuracoes",{secao:"comissao"})
            const a = findChild(t,"abaComissao")
            a.dados = Object.assign({},a.dados,{saldoAnterior:"-91,21",vendido:"88,44",
                fechamentos:[{de:"01/10/2026",ate:"31/10/2026",valor:"76,31"}]})
            const b = procurar(a,i=>i.text==="Ver últimos fechamentos" && typeof i.click==="function")
            verify(!!b)
            b.click()
            const visiveis=()=>["91,21","88,44","100,00","76,31","2,50"].filter(v=>
                !!procurar(a,i=>i.visible && typeof i.text==="string" && i.text.includes(v)))
            tryVerify(()=>visiveis().length===5)
            Tema.oculto=true
            compare(visiveis(),[])
            Tema.oculto=false
            compare(visiveis().length,5)
        }
        function test_comcfg_novo_conteudo() {
            janela.estado = {usuario:{id:"bia",gerente:false}}
            janela.acessos = ["configuracoes","comissao"]
            const t = abrir("Configuracoes",{secao:"comissao"})
            const a = findChild(t,"abaComissao")
            verify(!!findChild(a,"itensDaComissao"))
            verify(!!findChild(a,"regrasDaComissao"))
            const pct=findChild(a,"taxaVendedor")
            verify(!!pct && pct.visible)
            compare(pct.texto,"2,5")
            editar(pct,"4")
            findChild(a,"salvarTaxa").click()
            compare(janela.ultimaAlteracao.cmd,"config_comissao_salvar")
            compare(janela.ultimaAlteracao.dados.usuarioId,"bia")
            compare(janela.ultimaAlteracao.dados.anterior,"2,5")
            compare(janela.ultimaAlteracao.dados.percentual,"4")
            compare(a.dados.percentual,"2,5")
            a.abrirItem("servico")
            const exc=findChild(a,"taxaItem")
            verify(exc.visible)
            editar(exc,"0")
            findChild(a,"salvarExcecao").click()
            compare(janela.ultimaAlteracao.dados.produtoId,"servico")
            compare(janela.ultimaAlteracao.dados.percentual,"0")
        }
        function test_comcfg_recusa_na_pilha() {
            janela.testarPilha=true
            janela.acessos=["configuracoes"]
            const origem=pilha.push(Qt.createQmlObject("import QtQuick; Item {}", janela),{},StackView.Immediate)
            janela.abrirDeVerdade("TelaConfiguracoes",{secao:"comissao"})
            tryVerify(()=>!pilha.busy && pilha.currentItem===origem)
            compare(pilha.depth,1)
            compare(Api.apuradas.length,0)
        }
        function test_comcfg_fim_da_consulta() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["configuracoes","comissao","comissao_outros"]
            const t = pilha.push("rustinho/TelaConfiguracoes.qml",{secao:"comissao"},StackView.Immediate)
            const a = findChild(t,"abaComissao")
            a.consultar("ana")
            compare(a.dados.nome,"Ana")
            Api.emCurso="senha_trocar"
            wait(1250)
            Api.emCurso=""
            compare(a.dados.nome,"Ana")
            pilha.push(Qt.createQmlObject("import QtQuick; Item {}", janela),{},StackView.Immediate)
            janela.acessos=["configuracoes","comissao"]
            pilha.pop(StackView.Immediate)
            tryVerify(()=>a.dados.nome==="Bia",200)
            janela.acessos=janela.acessos.concat(["comissao_outros"])
            a.consultar("ana")
            janela.acessos=["configuracoes","comissao"]
            tryVerify(()=>a.dados.nome==="Bia",2500)
        }
        function test_comcfg_senha_sem_troca() {
            janela.acessos = []
            janela.estado = {usuario:{id:"bia",gerente:false}}
            // Dono, 29/12/2026: sem dizer a aba, abre nas que são de todos, sem senha.
            janela.abrirDeVerdade("TelaConfiguracoes",{})
            compare(janela.senhasPedidas,[])
            compare(janela.entrou,1)
            // As partes da loja continuam pedindo o gerente: sem a senha, não abre.
            janela.abrirDeVerdade("TelaConfiguracoes",{secao:"loja"})
            compare(janela.senhasPedidas,["configuracoes"])
            compare(janela.entrou,1)
            janela.autorizarTeste=true
            janela.abrirDeVerdade("TelaConfiguracoes",{secao:"loja"})
            compare(janela.entrou,2)
            const t=abrir("Configuracoes")
            t.escolherSecao("comissao")
            compare(t.secao,"comissao")
            compare(janela.senhasPedidas,["configuracoes","configuracoes","comissao"])
            compare(janela.estado.usuario.id,"bia")
        }
        function test_comcfg_direta_gerente() {
            janela.acessos = []
            janela.autorizarTeste=true
            const t=abrir("Configuracoes",{secao:"comissao"})
            compare(janela.senhasPedidas,["configuracoes","comissao"])
            verify(t.completo && t.verComissao)
            compare(t.secao,"comissao")
        }
        function test_comcfg_aviso_fechamento_data() {
            return [{tag:"positivo",conta:true},{tag:"sem_saldo",conta:false}]
        }
        function test_comcfg_aviso_fechamento(d) {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["financeiro"]
            const f=abrir("Financeiro",{secao:"comissoes"})
            const s=procurar(f,i=>typeof i.verEquipe==="function")
            const p=findChild(f,"fecharComissao")
            verify(!!s && !!p && !s.equipe)
            s.consulta=s.estado()
            s.dados={de:s.consulta.de,ate:s.consulta.ate,vendedores:[],fechamentos:[],total:"1,00"}
            p.abrirCom({nome:"Bia",usuarioId:"bia",vendas:1,comissao:d.conta?"1,00":"0,00",geraConta:d.conta})
            tryVerify(()=>p.opened)
            p.salvar()
            compare(janela.ultimaAlteracao.cmd,"comissao_fechar")
            compare(janela.avisos[janela.avisos.length-1], d.conta
                    ? "Comissão lançada no A pagar." : "Comissão fechada sem conta a pagar.")
            tryVerify(()=>!p.visible && !p.vendedor)
        }
        function test_comcfg_ficha_sem_lista() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["financeiro","financeiro_comissoes"]
            const t=abrir("Financeiro",{secao:"pagar"})
            const s=procurar(t,i=>typeof i.abrirConta==="function")
            const ficha=findChild(s,"fichaPagar")
            s.abrirConta("bia")
            tryVerify(()=>ficha.opened && !!ficha.dados)
            Api.falhaListaPagar=true
            janela.acessos=["financeiro"]
            tryVerify(()=>!s.equipe && !s.painel,2400)
            verify(ficha.opened && !!ficha.dados)
            janela.acessos=[]
            tryVerify(()=>!ficha.visible && !ficha.dados && ficha.contaId==="",2400)
        }
        function test_comcfg_prazo_financeiro_data() {
            return [{tag:"contas",comando:"conta_loja_extrato"}, {tag:"fluxo",comando:"fluxo_caixa"},
                    {tag:"comissoes",comando:"comissoes"}, {tag:"pagar",comando:"pagar_painel"}]
        }
        function test_comcfg_prazo_financeiro(d) {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["financeiro","financeiro_comissoes"]
            Api.consultarFinanceiro=cmd=>cmd==="contas_loja" ? {ok:true,dados:[]} : {ok:false,erro:"Sem dados"}
            const t=abrir("Financeiro",{secao:d.tag})
            const iniciais=Api.acessosFinanceiros.filter(a=>a.comando===d.comando)
            verify(iniciais.length>0)
            // A pagar pode vir da busca da visita. Essa leitura é automática.
            if (d.tag==="pagar")
                verify(iniciais.every(a=>a.semRenovar))
            else
                verify(iniciais.some(a=>!a.semRenovar))
            if (d.tag==="pagar") {
                const s=procurar(t,i=>typeof i.abrirConta==="function")
                s.abrirConta("bia")
                tryVerify(()=>findChild(s,"fichaPagar").opened)
                verify(Api.acessosFinanceiros.some(a=>a.comando==="pagar_ficha" && !a.semRenovar))
                Api.emCurso="gerente_liberar"
                wait(1250)
                Api.emCurso=""
                verify(findChild(s,"fichaPagar").opened)
            }
            Api.acessosFinanceiros=[]
            janela.acessos=["financeiro"]
            tryVerify(()=>Api.acessosFinanceiros.some(a=>a.comando===d.comando),2400)
            if (d.tag==="pagar") {
                verify(Api.acessosFinanceiros.some(a=>a.comando==="pagar_ficha"))
                verify(Api.acessosFinanceiros.some(a=>a.comando==="pagar_formas"))
                verify(findChild(t,"fichaPagar").opened)
            }
            verify(Api.acessosFinanceiros.every(a=>a.semRenovar),JSON.stringify(Api.acessosFinanceiros))
        }
        function test_comcfg_nova_conta_apos_expirar() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["financeiro"]
            Api.consultarFinanceiro=cmd=>({ok:true,dados:cmd==="contas_loja" ? [] : {linhas:[]}})
            const t=abrir("Financeiro",{secao:"contas"})
            const b=procurar(t,i=>i.text==="Nova conta" && typeof i.clicked==="function")
            verify(!!b)
            janela.acessos=[]
            b.clicked()
            compare(janela.senhasPedidas,["financeiro"])
            const ficha=findChild(t,"cadastroContaLoja")
            verify(!!ficha && !ficha.visible)
            janela.autorizarTeste=true
            b.clicked()
            tryVerify(()=>ficha.opened)
            passar(1150)
            verify(ficha.opened)
            janela.acessos=[]
            tryVerify(()=>!ficha.visible,2400)
        }
        function test_comcfg_saldo_sem_permissao_data() {
            return [{tag:"resumo",resumo:true},{tag:"nomes_sem_saldo",resumo:false}]
        }
        function test_comcfg_saldo_sem_permissao(d) {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["financeiro"]
            let expirou=false
            Api.consultarFinanceiro=cmd=>{
                if (cmd==="contas_loja") {
                    const conta={id:"caixa-geral",nome:"Cofre",tipo:"caixa",ativo:true}
                    return {ok:true,dados:[expirou ? conta : Object.assign(conta,{saldo:"1,00",saldoInicial:"1,00"})]}
                }
                if (expirou) return {ok:false,campo:"gerente",erro:"Consulta encerrada."}
                return {ok:true,dados:cmd==="financeiro_resumo" ? {saldo:"1,00"} : {linhas:[]}}
            }
            const t=abrir("Financeiro",{secao:"contas"})
            const s=procurar(t,i=>typeof i.carregarExtrato==="function")
            compare(s.atual.saldo,"1,00")
            t.carregarResumo()
            compare(t.resumo.saldo,"1,00")
            expirou=true
            if (d.resumo) {
                t.carregarResumo()
                compare(t.resumo,null)
            } else {
                s.carregar()
                compare(s.atual,null)
                compare(s.extrato,null)
            }
        }
        function test_comcfg_retrato_financeiro_data() {
            const casos=[]
            for (const parte of ["contas","fluxo","cheques"]) {
                for (const modo of ["expira","recusa"])
                    casos.push({tag:parte+"_"+modo,parte:parte,modo:modo})
                if (parte!=="cheques")
                    casos.push({tag:parte+"_equipe",parte:parte,modo:"equipe"})
            }
            return casos
        }
        function test_comcfg_retrato_financeiro(d) {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["financeiro","financeiro_comissoes"]
            let recusar=false
            Api.consultarFinanceiro=cmd=>{
                if (recusar || !janela.acessos.includes("financeiro"))
                    return {ok:false,campo:"gerente",erro:"Consulta encerrada."}
                const texto=janela.acessos.includes("financeiro_comissoes") ? "Comissão de Ana" : "Comissões do dia"
                const ok=dados=>({ok:true,dados:dados})
                if (cmd==="contas_loja")
                    return ok([{id:"caixa-geral",nome:"Cofre",tipo:"caixa",ativo:true,saldo:"7,00",saldoInicial:"8,00"}])
                if (cmd==="conta_loja_extrato")
                    return ok({linhas:[{data:"01/02",descricao:texto,valor:"1,00",saldo:"7,00",estornado:false,estornavel:false}]})
                if (cmd==="cheques_painel")
                    return ok({emCarteira:"1,00",quantosEmCarteira:1,bonsAteHoje:"0,00",proximos30Dias:"0,00",devolvidos:"0,00",cheques:[]})
                return ok({entradas:"0,00",saidas:"1,00",resultado:"-1,00",saldoHoje:"7,00",saldoPrevisto:"7,00",
                           atrasadoReceber:"0,00",atrasadoPagar:"0,00",previsto:[],realizado:[{data:"01/02",hoje:true,
                           entradas:"0,00",saidas:"1,00",barraEntrada:0,barraSaida:1,saldo:"7,00",detalhes:[texto]}]})
            }
            const t=abrir("Financeiro",{secao:d.parte})
            const s=procurar(t,i=>typeof i.carregar==="function" &&
                    (typeof i.carregarExtrato==="function" || typeof i.desfazer==="function" || i.fluxo!==undefined))
            verify(!!s)
            // No Fluxo, os detalhes do dia abrem ao tocar na linha (organização da Dev4).
            const texto=nome=>{
                const dia=d.parte==="fluxo" ? procurar(s,i=>i.expandida===false && i.dia!==undefined) : null
                if (dia) dia.abriuLinha()
                return !!procurar(s,i=>i.visible && i.text===nome)
            }
            const cheque=d.parte==="cheques"
            const repasse=cheque ? findChild(t,"pagarFornecedorComCheque") : null
            if (cheque) {
                verify(!!s.painel && s.contas.length===1)
                s.linhaEscolhida="ch"
                repasse.abrirCom({id:"ch",numero:"102",valor:"1,00"})
                tryVerify(()=>repasse.opened && !!repasse.cheque)
                Api.emCurso="gerente_liberar"
                wait(1250)
                Api.emCurso=""
                verify(repasse.opened && !!repasse.cheque)
            } else {
                tryVerify(()=>texto("Comissão de Ana"))
            }
            if (d.modo==="equipe") {
                janela.acessos=["financeiro"]
                tryVerify(()=>texto("Comissões do dia") && !texto("Comissão de Ana"),2400)
                compare(d.parte==="fluxo" ? s.fluxo.saldoHoje : s.contas[0].saldo,"7,00")
                return
            }
            if (d.modo==="recusa") {
                recusar=true
                s.carregar()
            } else {
                janela.acessos=[]
            }
            tryVerify(()=>cheque ? !s.painel && s.contas.length===0 && !s.linhaEscolhida && !repasse.visible && !repasse.cheque
                : d.parte==="fluxo" ? !s.fluxo : !s.extrato && s.contas.length===0,2400)
            verify(!texto("Comissão de Ana"))
        }
        function test_comcfg_fechamento_expira_data() {
            return [{tag:"equipe",perde:"financeiro_comissoes"},{tag:"financeiro",perde:"financeiro"}]
        }
        function test_comcfg_fechamento_expira(d) {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["financeiro","financeiro_comissoes"]
            const f=abrir("Financeiro",{secao:"comissoes"})
            const s=procurar(f,i=>typeof i.verEquipe==="function")
            const p=findChild(f,"fecharComissao")
            verify(!!s && !!p && s.equipe)
            s.dados={de:"01/01/2026",ate:"31/01/2026",vendedores:[],fechamentos:[],total:"1,00"}
            p.abrirCom({nome:"Ana",usuarioId:"ana",vendas:1,comissao:"1,00"})
            tryVerify(()=>p.opened)
            Api.emCurso="gerente_liberar"
            try {
                wait(1200)
                verify(p.opened && !!p.vendedor && s.equipe,"A espera desfez a consulta")
                compare(s.opacity,0)
                compare(p.opacity,0)
                janela.acessos=janela.acessos.filter(v=>v!==d.perde)
            } finally { Api.emCurso="" }
            verify(!p.vendedor && !s.equipe,"Revalidar antes de restaurar a visibilidade")
            tryVerify(()=>!p.visible && !p.vendedor && p.titulo==="" && !s.equipe,2400)
        }
        function test_comcfg_movimento_agrupado_do_dia() {
            const t=abrir("Caixa")
            Api.caixaVenda=true
            t.carregar()
            const r=Object.assign({},t.estado.resumo,{movimentos:[{tipo:"sangria",quando:"2026-02-15",valor:"10,00",motivo:"Comissões do dia",usuario:""}]})
            t.estado=Object.assign({},t.estado,{resumo:r})
            const linha = () => procurar(t,i=>i.nomeDaLinha?.includes("Comissões do dia"))
            tryVerify(()=>!!linha())
            verify(!!procurar(linha(),i=>i.text==="Comissões do dia"))
            verify(!!procurar(linha(),i=>typeof i.text==="string" && i.text.includes("15/02/2026") && !i.text.endsWith(" · ")))
        }
        function test_comcfg_sigilo_telas_data() {
            return [{tag:"DRE",tela:"Painel",secao:"dre",acao:"resultados_comissoes"},
                    {tag:"Caixa",tela:"Caixa",secao:"",acao:"caixa_comissoes"},
                    {tag:"Histórico",tela:"Configuracoes",secao:"historico",acao:"historico_comissoes"}]
        }
        function test_comcfg_sigilo_telas(d) {
            janela.acessos=["configuracoes","resultados","simultaneidade","backup"]
            const t=abrir(d.tela,d.secao ? {secao:d.secao} : {})
            if (d.tela==="Configuracoes") t.secao="historico"
            if (d.tela==="Caixa") {
                Api.caixaVenda=true
                t.carregar()
            }
            const botao=findChild(t,d.acao)
            verify(!!botao,"faltou o pedido na tela")
            janela.senhasPedidas=[]
            botao.click()
            compare(janela.senhasPedidas,[d.acao])
            verify(!botao.liberada)
            janela.autorizarTeste=true
            botao.click()
            verify(botao.liberada)
            Api.emCurso="gerente_liberar"
            wait(1050)
            Api.emCurso=""
            verify(botao.liberada)
            janela.acessos=janela.acessos.filter(x=>x!==d.acao)
            tryVerify(()=>!botao.liberada)
            botao.click()
            verify(botao.liberada)
            Api.encerradas=[]
            pagina.source=""
            tryVerify(()=>Api.encerradas.some(l=>l.length===1 && l[0]===d.acao))
        }
        function test_din21_venda_e_os_data() {
            return [{tag:"item-venda",os:false,item:true},{tag:"total-venda",os:false,item:false},
                    {tag:"item-os",os:true,item:true},{tag:"total-os",os:true,item:false}]
        }
        function test_din21_venda_e_os(d) {
            janela.requestActivate()
            tryVerify(()=>janela.active)
            Api.preverDescontos=true
            const t=d.os?abrir("Ordem"):vendaComPagamento()
            if (d.os) {
                t.parte = "pecas"
                t.addPeca("p")
                t.recalcular()
                if (d.item) t.abrirItem(0)
            }
            const calc=()=>d.os ? (d.item ? t.previaItem.calculo : t.calc) : t.calculo
            const obter=()=>d.os && d.item ? localizar("Desconto do item",t) : d.item ? procurar(t,i=>i.dica===(d.os?"desconto":"R$ ou %") && !i.rotulo && i.texto!==undefined)
                                  :localizar(d.os?"Desconto":"Desconto na venda",t)
            tryVerify(()=>!!obter())
            const campo=obter()
            campo.focarSempre()
            tryVerify(()=>campo.entrada.activeFocus)
            campo.entrada.selectAll()
            for (const k of [Qt.Key_1,Qt.Key_2,Qt.Key_Comma,Qt.Key_5,Qt.Key_Percent]) {
                keyClick(k)
                verify(campo.entrada.activeFocus,"foco na tecla "+k)
            }
            compare(campo.texto,"12,5%")
            compare(calc().total,"175,00")
            const eq=procurar(t,i=>i.objectName===(d.item ? (d.os ? "equivalenteDoItem" : "reaisDoItem") : "reaisDoTotal"))
            verify(!!eq && eq.visible && (d.os && d.item ? eq.valor : eq.text).includes("25,00"))
            const aviso=procurar(t,i=>i.objectName==="gerenteNoDesconto")
            verify(!!aviso && aviso.visible)
            keyClick(Qt.Key_Backspace)
            compare(calc().total,"187,50")
            verify(!eq.visible && !aviso.visible)
            campo.entrada.selectAll()
            keyClick(Qt.Key_Backspace)
            compare(calc().total,"200,00")
            verify(campo.entrada.activeFocus)
        }
        function test_titulo_e_campo_na_abertura_data() {
            return [{tag:"Financeiro", props:{secao:"pagar"}}, {tag:"Ordem", props:{parte:"carro"}}]
        }
        function test_titulo_e_campo_na_abertura(d) {
            const w = janela.width, h = janela.height
            try {
                janela.width = Tema.largura = 340
                janela.height = Tema.altura = 480
                janela.acessos = ["financeiro"]
                janela.requestActivate()
                tryVerify(() => janela.active)
                const tela = abrir(d.tag, d.props)
                const topo = findChild(tela, "cabecalhoDaTela")
                const titulo = findChild(topo, "tituloDoTopo")
                tryVerify(() => !!procurar(tela, i => i.visible && i.entrada?.activeFocus))
                verify(waitForPolish(janela, 20000))
                passar(350)
                const campo = procurar(tela, i => i.visible && i.entrada?.activeFocus)
                const inicio = topo.mapToItem(tela, 0, 0).y
                const y = campo.entrada.mapToItem(tela, 0, 0).y
                verify(y >= inicio + topo.height && y + campo.entrada.height <= tela.height + 1,
                       "O campo em foco precisa ficar inteiro abaixo do cabeçalho")
                // O Financeiro segue o alto das telas novas (Peças); na janela baixa, o respiro é menor.
                const alto = d.tag === "Financeiro" ? Tema.e2 : Tema.margem - 12
                verify(Math.abs(inicio - alto) <= 1 && titulo.mapToItem(tela, 0, 0).y >= 0,
                       "O cabeçalho saiu da tela ao focar o campo. Posição " + inicio)
                const paginaRolavel = findChild(tela, d.tag === "Ordem" ? "rolagemDaOrdem" : "rolagemDoFinanceiro")
                // T-32 mede a página inteira do Financeiro. O recorte dos campos
                // pode ser uma área menor dentro dela, sempre abaixo da seta.
                let recorte = campo.entrada.parent
                while (recorte && recorte !== paginaRolavel && recorte.parent !== paginaRolavel.contentItem)
                    recorte = recorte.parent
                if (recorte && !recorte.clip)
                    recorte = paginaRolavel
                verify(recorte && recorte.clip && recorte.mapToItem(tela, 0, 0).y >= inicio + topo.height,
                       "A parte que rola invade o lugar do cabeçalho")
                if (d.tag === "Financeiro") {
                    compare(paginaRolavel.mapToItem(tela, 0, 0).y, 0)
                    compare(paginaRolavel.height, tela.height)
                    const partes = procurar(tela, i => i.nome === "Parte do Financeiro")
                    for (let i = 0; i < 16 && !partes.activeFocus; ++i)
                        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
                    tryVerify(() => partes.activeFocus && partes.mapToItem(tela, 0, 0).y >= inicio + topo.height,
                              1500, "Shift+Tab deve alcançar a pílula sem escondê-la")
                    const barra = paginaRolavel.ScrollBar.vertical
                    verify(barra.visible && barra.size < 1)
                    for (const descer of [true,false]) {
                        const x = barra.width / 2
                        const yBarra = (barra.visualPosition + barra.visualSize / 2) * barra.height
                        const ate = descer ? barra.height - 1 : 1
                        mousePress(barra, x, yBarra)
                        mouseMove(barra, x, (yBarra + ate) / 2, 25)
                        mouseMove(barra, x, ate, 25)
                        mouseRelease(barra, x, ate)
                        tryVerify(() => descer ? paginaRolavel.atYEnd : paginaRolavel.atYBeginning, 1500,
                                  "A barra precisa alcançar as duas pontas")
                    }
                    campo.entrada.forceActiveFocus()
                    paginaRolavel.contentY = paginaRolavel.contentHeight - paginaRolavel.height
                    partes.forceActiveFocus(Qt.BacktabFocusReason)
                    tryVerify(() => partes.activeFocus && partes.mapToItem(tela, 0, 0).y >= inicio + topo.height,
                              1500, "Ao voltar pelo teclado, a pílula ficou atrás do cabeçalho")
                }
                const seta = findChild(topo, "setaDeRetorno")
                mouseClick(seta, seta.width / 2, seta.height / 2)
                tryCompare(janela, "voltas", 1)
            } finally {
                pagina.source = ""
                janela.width = Tema.largura = w
                janela.height = Tema.altura = h
            }
        }
        function test_ordem_vazia_atalhos_data() {
            return test_din21_ordem_janela_pequena_data().concat([{tag:"800",w:800,h:520}])
        }
        function test_ordem_vazia_atalhos(d) {
            const w = janela.width, h = janela.height
            try {
                janela.width = Tema.largura = d.w
                janela.height = Tema.altura = d.h
                Api.preverDescontos = true
                const os = abrir("Ordem", {parte:"pecas"})
                const lista = findChild(os, "listaDeItensDaOs")
                tryVerify(() => lista.visible && lista.width > 0)
                verify(waitForPolish(janela, 20000))
                const rotulos = []
                function buscar(item) {
                    if (!item.visible) return
                    if (typeof item.text === "string" && item.paintedWidth !== undefined && (item.text.startsWith("Busque uma peça")
                        || item.text === "Peças e mão de obra" || item.text.startsWith("+ ")))
                        rotulos.push(item)
                    for (const filho of item.children) buscar(filho)
                }
                buscar(lista)
                compare(rotulos.length, 8)
                const paginaOs = findChild(os, "rolagemDaOrdem")
                paginaOs.contentY = Math.max(0, paginaOs.contentHeight - paginaOs.height)
                verify(waitForPolish(janela, 20000))
                function cabeNaPagina(alvo) {
                    const canto = alvo.mapToItem(paginaOs, 0, 0)
                    return canto.x >= -1 && canto.y >= -1 && canto.x + alvo.width <= paginaOs.width + 1
                        && canto.y + alvo.height <= paginaOs.height + 1
                }
                for (const r of rotulos) {
                    let alvo = r
                    if (r.text.startsWith("+ "))
                        while (alvo && !alvo.clicked) alvo = alvo.parent
                    verify(!!alvo)
                    lista.contentY += Math.max(0, alvo.mapToItem(lista,0,alvo.height).y - lista.height)
                    paginaOs.contentY += Math.min(0, alvo.mapToItem(paginaOs,0,0).y)
                    const p = alvo.mapToItem(lista, 0, 0)
                    verify(cabeNaPagina(alvo), "Fora da página: " + r.text.slice(0, 20))
                    verify(p.x >= -1 && p.y >= -1 && p.x + alvo.width <= lista.width + 1
                        && p.y + alvo.height <= lista.height + 1 && !r.truncated
                        && r.paintedWidth <= r.width + 1 && r.paintedHeight <= r.height + 1,
                        r.text.slice(0, 20) + " em " + [p.x, p.y, alvo.width, alvo.height, lista.width, lista.height])
                }
                janela.requestActivate()
                tryVerify(() => janela.active)
                const ultimo = rotulos.find(r => r.text === "+ " + os.servicosComuns[5])
                verify(!!ultimo)
                mouseClick(ultimo)
                const editor = findChild(os,"editorDaOs")
                tryVerify(() => editor.visible && !!procurar(editor, i => i.prefixo === "R$" && i.entrada?.activeFocus && cabeNaPagina(i)))
                compare(os.itens.length,0)
                compare(os.edicaoItem.dados.descricao, os.servicosComuns[5])
                keyClick(Qt.Key_5)
                compare(os.edicaoItem.dados.preco,"5")
                procurar(editor,i=>i.text==="Adicionar" && i.clicked).clicked()
                tryCompare(lista, "count", 1)
                compare(os.itens[0].descricao, os.servicosComuns[5])
                tryVerify(() => os.itens[0].preco === "5")
            } finally {
                pagina.source = ""
                janela.width = Tema.largura = w
                janela.height = Tema.altura = h
            }
        }
        function test_din21_ordem_janela_pequena_data() {
            return [{tag:"340",w:340,h:480},{tag:"400",w:400,h:800},{tag:"1024",w:1024,h:600}]
        }
        function test_din21_ordem_janela_pequena(d) {
            const w = janela.width, h = janela.height
            try {
                janela.width = Tema.largura = d.w
                janela.height = Tema.altura = d.h
                janela.requestActivate()
                tryVerify(() => janela.active)
                Api.preverDescontos = true
                const os = abrir("Ordem", {parte:"pecas"})
                os.addPeca("p")
                os.recalcular()
                const rolagem = findChild(os, "rolagemDaOrdem")
                const campo = localizar("Desconto", os)
                const total = findChild(os, "totalDaOrdem")
                const reais = findChild(os, "reaisDoTotal")
                const aviso = findChild(os, "gerenteNoDesconto")
                function inteiro(item) {
                    const p = item.mapToItem(os, 0, 0)
                    return item.visible && item.width > 0 && item.height > 0 && p.x >= -1 && p.y >= -1
                        && p.x + item.width <= os.width + 1 && p.y + item.height <= os.height + 1
                }
                campo.focarSempre()
                tryVerify(() => campo.entrada.activeFocus && inteiro(campo))
                campo.entrada.selectAll()
                for (const k of [Qt.Key_1, Qt.Key_2, Qt.Key_Comma, Qt.Key_5, Qt.Key_Percent])
                    keyClick(k)
                tryVerify(() => reais.visible && aviso.visible)
                compare(os.calc.total, "175,00")
                verify(waitForPolish(janela, 20000))
                rolagem.contentY = Math.max(0, rolagem.contentHeight - rolagem.height)
                tryVerify(() => inteiro(campo) && inteiro(reais) && inteiro(total) && inteiro(aviso), 1500,
                          "Desconto, equivalente, total e aviso devem caber juntos no fim da página")
                verify(campo.mapToItem(total, campo.width, 0).x <= 1)
                verify(!total.truncated && total.paintedWidth <= total.width + 1)
                compare(total.text, "R$ 175,00")
                verify(reais.text.includes("25,00"))
                compare(campo.entrada.activeFocus, true)
                os.parte = "carro"
                tryVerify(() => findChild(os, "rolagemDoCarro").visible)
                os.parte = "pecas"
                tryVerify(() => findChild(os, "listaDeItensDaOs").visible)
                compare(campo.texto, "12,5%")
            } finally {
                pagina.source = ""
                janela.width = Tema.largura = w
                janela.height = Tema.altura = h
            }
        }
        function test_fechar_ao_mudar_altura_data() {
            return [{tag:"Ordem", props:{parte:"pecas"}, area:"rolagemDaOrdem"},
                    {tag:"Financeiro", props:{secao:"pagar"}, area:"rolagemDoFinanceiro"}]
        }
        function test_fechar_ao_mudar_altura(d) {
            failOnWarning(/TypeError|ReferenceError|destroyed object|SeguirFoco/)
            janela.requestActivate()
            tryVerify(() => janela.active)
            janela.acessos = ["financeiro"]
            const anterior = abrir(d.tag, d.props)
            const area = findChild(anterior, d.area)
            const campo = d.tag === "Ordem" ? localizar("Desconto", anterior)
                : procurar(area, i => i.visible && i.entrada && i.entrada.visible && i.entrada.enabled)
            verify(!!campo)
            campo.entrada.forceActiveFocus()
            tryVerify(() => campo.entrada.activeFocus)
            const altura = area.height
            verify(altura > 40)
            // Fechar antes da conferência de foco agendada pela mudança de altura.
            const margem = pagina.anchors.bottomMargin
            try {
                pagina.anchors.bottomMargin = margem + 40
                compare(area.height, altura - 40)
                pagina.source = ""
            } finally {
                pagina.anchors.bottomMargin = margem
            }
            pagina.setSource("rustinho/TelaOrdem.qml", {parte:"pecas"})
            compare(pagina.status, Loader.Ready)
            const novo = localizar("Desconto", pagina.item)
            novo.focarSempre()
            passar(350)
            verify(novo.entrada.activeFocus)
            keyClick(Qt.Key_5)
            tryCompare(novo, "texto", "5")
        }
        function test_din21_redimensionar_ordem() {
            const w = janela.width, h = janela.height
            try {
                janela.width = Tema.largura = 340
                janela.height = Tema.altura = 510
                janela.requestActivate()
                tryVerify(() => janela.active)
                Api.preverDescontos = true
                const os = abrir("Ordem", {parte:"pecas"})
                os.addPeca("p")
                os.addServico("Revisão")
                os.mudarItem(0, "desconto", "10%")
                os.mudarItem(1, "desconto", "15%")
                os.recalcular()
                const area = findChild(os, "rolagemDaOrdem")
                const lista = findChild(os, "listaDeItensDaOs")
                const campo = localizar("Desconto", os)
                const geral = findChild(os, "reaisDoTotal")
                function cabe(item, visor) {
                    if (!item || !item.visible || item.width <= 0 || item.height <= 0)
                        return false
                    const p = item.mapToItem(visor, 0, 0)
                    return p.x >= -1 && p.y >= -1 && p.x + item.width <= visor.width + 1
                         && p.y + item.height <= visor.height + 1
                }
                // O preço mora no editor, que volta à mesma linha com Esc.
                os.abrirItem(1)
                tryVerify(() => !!procurar(os, i => i.prefixo === "R$" && i.entrada?.activeFocus))
                os.aoEsc()
                tryVerify(() => lista.visible && lista.currentIndex === 1)
                campo.focarSempre()
                tryVerify(() => campo.entrada.activeFocus && cabe(campo, os))
                campo.entrada.selectAll()
                keyClick(Qt.Key_1)
                keyClick(Qt.Key_0)
                keyClick(Qt.Key_Percent)
                tryVerify(() => geral.visible && geral.text.includes("35,00"))
                verify(waitForPolish(janela, 20000))
                passar(350)
                // A primeira redução ainda pode mudar a altura do conteúdo.
                // A segunda reduz só o visor, com o mesmo campo em foco. Na primeira, o cabeçalho já passou a rolar com a página.
                janela.height = Tema.altura = 480
                tryCompare(os, "height", 480)
                verify(waitForPolish(janela, 20000))
                passar(350)
                const conteudo = area.contentHeight
                janela.height = Tema.altura = 470
                tryCompare(os, "height", 470)
                passar(350)
                compare(area.contentHeight, conteudo)
                tryVerify(() => campo.entrada.activeFocus && cabe(campo, os), 1500,
                          "o foco do desconto ficou fora da janela ao baixar a altura")
                for (const largura of [340, 400, 800, 1024, 340]) {
                    janela.width = Tema.largura = largura
                    tryCompare(os, "width", largura)
                    verify(waitForPolish(janela, 20000))
                    area.contentY = Math.max(0, area.contentHeight - area.height)
                    tryVerify(() => cabe(geral, os) && cabe(campo, os))
                    for (const i of [0, 1]) {
                        lista.positionViewAtIndex(i, ListView.Contain)
                        tryVerify(() => !!lista.itemAtIndex(i))
                        const reais = findChild(lista.itemAtIndex(i), "reaisDoItem")
                        tryVerify(() => cabe(reais, lista) && cabe(reais, os), 1200,
                                  "largura " + largura + " item " + i)
                        verify(reais.text.includes(i ? "30,00" : "20,00"))
                    }
                    compare(os.calc.total, "315,00")
                }
            } finally {
                pagina.source = ""
                janela.width = Tema.largura = w
                janela.height = Tema.altura = h
            }
        }
        function test_din21_invalido_nao_abre_pagamento() {
            janela.requestActivate()
            tryVerify(()=>janela.active)
            Api.preverDescontos=true
            const t=vendaComPagamento()
            const campo=localizar("Desconto na venda",t)
            campo.focarSempre()
            tryVerify(()=>campo.entrada.activeFocus)
            for (const k of [Qt.Key_1,Qt.Key_0,Qt.Key_1,Qt.Key_Percent]) keyClick(k)
            compare(campo.erro,"Use até 100%.")
            t.abrirReceber()
            wait(100)
            verify(!janela.temJanelinhaAberta)
            keyClick(Qt.Key_Backspace)
            compare(campo.erro,"")
        }
        function test_din21_venda_confere_previa() {
            Api.preverDescontos=true
            const t=vendaComPagamento()
            editar(localizar("Desconto na venda",t),"10%")
            t.concluir([{forma:"dinheiro",valor:"180"}])
            compare(janela.ultimaAlteracao.dados.totalConferido,"180,00")
            compare(janela.ultimaAlteracao.dados.descontoConferido,"20,00")
            const linhas=janela.ultimaAlteracao.dados.itensConferidos
            verify(!!linhas && linhas.length===1)
            compare(linhas[0].preco,t.calculo.itens[0].preco)
            compare(linhas[0].total,t.calculo.itens[0].total)
        }
        function test_din21_pagar_teclas() {
            janela.requestActivate()
            tryVerify(()=>janela.active)
            janela.acessos=["financeiro"]
            const f=abrir("Financeiro",{secao:"pagar"})
            const s=procurar(f,i=>typeof i.abrirConta==="function")
            s.carregar()
            const p=findChild(s,"pagarComCredito")
            p.abrirCom({id:"din21",fornecedorId:"f",descricao:"Teste",valor:"150,04",saldo:"150,04",vencimento:"10/01/2027"})
            tryVerify(()=>p.opened)
            tryVerify(()=>localizar("Valor (da conta)",p.contentItem).entrada.activeFocus)
            const d=localizar("Desconto",p.contentItem)
            editar(localizar("Juros e multa",p.contentItem),"10")
            d.focar()
            tryVerify(()=>d.entrada.activeFocus)
            for(const k of [Qt.Key_1,Qt.Key_2,Qt.Key_Comma,Qt.Key_5]) keyClick(k)
            compare(d.texto,"12,5")
            compare(p.total,"147,54")
            keyClick(Qt.Key_Percent)
            compare(d.texto,"12,5%")
            compare(p.total,"141,28")
            p.concluir()
            compare(janela.ultimaAlteracao.dados.totalConferido,"141,28")
            compare(janela.ultimaAlteracao.dados.descontoConferido,"18,76")
            const eq = findChild(p,"descontoPagarEmReais")
            verify(eq.visible && eq.text.includes("18,76"))
            keyClick(Qt.Key_Backspace)
            compare(p.total,"147,54")
            verify(!eq.visible)
            editar(d,"101%")
            verify(findChild(p,"avisoPagamento").text.includes("desconto"))
            compare(p.total,"—")
            editar(d,"")
            editar(localizar("Valor (da conta)",p.contentItem),"")
            compare(p.total,"160,04")
            verify(d.entrada.activeFocus)
            p.close()
        }
        function test_din21_reconferir_percentual() {
            Api.saldoTeste = "200,00"
            const t=conferenciaPreenchida({pagar:pagarVeio({valor:"",desconto:"10%",saldo:"200,00",marcadas:["p1","p2"]})})
            tryVerify(()=>t.coletarRetrato().pagarAberto)
            const p=r2_janelinha("pagar")
            verify(p.avisoPercentual.includes("porcentagem"))
            editar(localizar("Desconto",p.contentItem),"10% ")
            verify(p.avisoPercentual.includes("porcentagem"))
            const antes=Api.gravados.length
            p.concluir()
            compare(Api.gravados.length,antes)
            editar(localizar("Desconto",p.contentItem),"")
            compare(p.avisoPercentual,"")
        }
        function test_din21_receber_parcial() {
            Api.saldoTeste = "200,00"
            const t=conferenciaPreenchida({pagar:pagarVeio({valor:"90",saldo:"200,00",marcadas:["p1","p2"]})})
            tryVerify(()=>t.coletarRetrato().pagarAberto)
            const p=r2_janelinha("pagar")
            const d=localizar("Desconto",p.contentItem)
            editar(d,"10%")
            compare(p.calc.campo,"baseDesconto")
            const parte=findChild(p,"baseParte")
            const saldo=findChild(p,"baseSaldo")
            verify(!!parte && parte.visible && !!saldo && saldo.visible)
            parte.click()
            compare(p.calc.continuaDevendo,"100,00")
            compare(t.coletarRetrato().pagar.baseDesconto,"parte")
            const eq = findChild(p,"descontoReceberEmReais")
            verify(eq.visible && eq.text.includes("10,00"))
            saldo.click()
            verify(eq.text.includes("20,00"))
            compare(p.calc.continuaDevendo,"90,00")
            verify(findChild(p,"avisoLimiteDesconto").visible)
            const guardado=Object.assign({},t.coletarRetrato().pagar,{marcadas:t.marcadas})
            editar(d,"R$ 10")
            verify(!saldo.visible && !eq.visible)
            editar(d,"10%")
            compare(p.calc.campo,"baseDesconto")
            t.preencherPagamento(guardado)
            compare(p.entrada().baseDesconto,"saldo")
            compare(p.entrada().totalConferido,p.calc.total)
            compare(p.entrada().descontoConferido,"20,00")
            compare(p.entrada().abatesConferidos,[{contaId:"p1",valor:"110,00",resta:"90,00"}])
            compare(p.entrada().jurosConferidos,["p1","p2"])
            compare(p.calc.continuaDevendo,"90,00")
            editar(d,"")
            verify(!eq.visible && !saldo.visible && !findChild(p,"avisoLimiteDesconto").visible)
        }
        function test_mor14_campo_confere_o_codigo_com_o_nucleo() {
            const comp=Qt.createComponent("rustinho/Campo.qml")
            compare(comp.status,Component.Ready,comp.errorString())
            const c=createTemporaryObject(comp,janela.contentItem,{conferir:"gtin",texto:"789-1234567895"})
            verify(!!c)
            verify(c.validoAgora)
            verify(c.gtinValido(c.texto))
            verify(!c.cpfValido("00000000000"))
            verify(!c.cnpjValido("00000000000000"))
            c.texto="00000000"
            verify(!c.validoAgora)
            c.texto="7891234567894"
            verify(!c.validoAgora)
        }
        function test_mor14_preco_e_lucro() {
            const t=abrir("Peca",{produtoId:"p"})
            verify(t._numeroPositivo("0,01"))
            verify(!t._numeroPositivo("0.001"))
            verify(t._numeroPositivo("2,5%",true))
            verify(!t._numeroPositivo("2,5%",false))
        }
        function test_mor14_ranking_recebe_proporcao() {
            const comp=Qt.createComponent("rustinho/SecaoIndicadores.qml")
            compare(comp.status,Component.Ready,comp.errorString())
            const secao=createTemporaryObject(comp,janela.contentItem,{width:900,height:650})
            verify(!!secao)
            const linhas=secao.linhas([{nome:"A",receita:"100,00",parte:1},{nome:"B",receita:"50.00",parte:0.5}],"receita")
            compare(linhas[0].parte,1)
            compare(linhas[1].parte,0.5)
            compare(linhas[1].valor,"50.00")
        }
        function test_mor14_vale_com_ponto() {
            const v=vale5("A","Ana")
            v.saldo="2.50"
            Api.valesTeste=[v]
            const t=vendaComPagamento()
            t.valeTroca=v
            t.abrirReceber()
            tryVerify(()=>!!seletorVale(t))
            compare(campoVale5(t).texto,"2,50")
            compare(campoForma(t.Overlay.overlay,"Dinheiro").texto,"7,50")
            voltarDoPopup(t)
        }
        function test_tel21_enter_na_espera_data() {
            return [{tag:"Pessoas",alvo:"TelaPessoa",chave:"pessoaId",tempo:160},
                    {tag:"Ordens",alvo:"TelaOrdem",chave:"osId",tempo:200},
                    {tag:"Orcamentos",alvo:"TelaVenda",chave:"vendaId",tempo:200},
                    {tag:"Trocas",alvo:"TelaDevolucao",chave:"vendaId",tempo:200}]
        }
        function test_tel21_enter_na_espera(d) {
            Api.leiturasDaLista=[]
            Api.abertasDaLista=[]
            try {
                const t=abrir(d.tag)
                const c=procurar(t,i=>i.icone==="busca" && typeof i.confirmado==="function")
                verify(!!c)
                Api.leiturasDaLista=[]
                editar(c,"A")
                editar(c,"ABC")
                c.confirmado()
                compare(Api.abertasDaLista.length,0)
                compare(Api.leiturasDaLista,["ABC"])
                tryCompare(c.entrada,"selectedText","ABC")
                passar(d.tempo+50)
                compare(Api.leiturasDaLista,["ABC"],"a espera já foi consumida")
                c.confirmado()
                compare(Api.abertasDaLista.length,1)
                compare(Api.abertasDaLista[0].tela,d.alvo)
                compare(Api.abertasDaLista[0].props[d.chave],"ABC")
                editar(c,"D")
                editar(c,"DEF")
                tryVerify(()=>Api.leiturasDaLista.length===2)
                compare(Api.leiturasDaLista,["ABC","DEF"])
                compare(c.intervaloBusca,d.tempo,"o campo compartilhado conserva o tempo da tela")
            } finally {
                Api.leiturasDaLista=null
                Api.abertasDaLista=[]
            }
        }
        function test_tel21_erro_nao_abre_anterior_data() { return test_tel21_enter_na_espera_data() }
        function test_tel21_erro_nao_abre_anterior(d) {
            Api.leiturasDaLista=[]
            Api.abertasDaLista=[]
            try {
                const t=abrir(d.tag)
                const c=procurar(t,i=>i.icone==="busca" && typeof i.confirmado==="function")
                editar(c,"A")
                c.confirmado()
                compare((t.itens || t.vendas)[0].id,"A")
                editar(c,"FALHA")
                c.confirmado()
                c.confirmado()
                compare(Api.abertasDaLista.length,0)
                compare((t.itens || t.vendas).length,0)
                verify(!t.buscou,"não anunciar lista vazia em caso de falha")
                verify(janela.avisos.includes("Consulta indisponível"))
                editar(c,"B")
                c.confirmado()
                c.confirmado()
                compare(Api.abertasDaLista[0].props[d.chave],"B")
            } finally {
                Api.leiturasDaLista=null
                Api.abertasDaLista=[]
            }
        }
        function test_tel22_recarga_da_lista_data() {
            return [{tag:"Comprar",cmd:"estoque_sugestao"},{tag:"Parados",cmd:"estoque_parados"},
                    {tag:"Vendidos",cmd:"estoque_mais_vendidos"},{tag:"Encomendas",cmd:"encomendas_painel"}]
        }
        function test_tel22_recarga_da_lista(d) {
            const comp=Qt.createComponent("rustinho/Secao"+d.tag+".qml")
            compare(comp.status,Component.Ready,comp.errorString())
            let consultas=[], perderFoco=false
            Api.consultaEstoque=(cmd,texto)=>{
                consultas.push([cmd,texto])
                if (perderFoco) janela.contentItem.forceActiveFocus()
            }
            try {
                const sec=createTemporaryObject(comp,janela.contentItem,{width:950,height:680})
                verify(!!sec)
                janela.requestActivate()
                tryVerify(()=>janela.active)
                const c=procurar(sec,i=>i.icone==="busca" && !!i.entrada)
                verify(!!c)
                compare(consultas[0],[d.cmd,""])
                if (d.tag==="Comprar")
                    verify(sec.rodapeDaLista.text.includes("últimos 90 dias para 30 dias"))
                c.texto="correia"
                c.entrada.forceActiveFocus()
                tryVerify(()=>c.entrada.activeFocus,1000,"obter foco antes da carga")
                c.entrada.cursorPosition=3
                perderFoco=true
                sec.carregar()
                tryVerify(()=>c.entrada.activeFocus,1000,"recuperar foco após a carga")
                compare(c.entrada.cursorPosition,3)
                compare(consultas[1],[d.cmd,"correia"])
                perderFoco=false
                verify(sec.aoEsc())
                compare(c.texto,"")
                compare(consultas[2],[d.cmd,""])
                verify(!sec.aoEsc())
                compare(consultas.length,3)
                verify(sec.campoDaBusca===c,"a seção deve usar a busca comum da lista de estoque")
                c.texto="correia"
                c.entrada.select(1,4)
                for (const largura of [740,950]) {
                    sec.width=largura
                    Tema.largura=largura
                    const destino=largura<760 ? sec.listaDeItens.contentItem : sec.lugarFixo
                    tryVerify(()=>sec.topoDaBusca.parent===destino)
                    tryVerify(()=>c.entrada.activeFocus)
                    compare(c.entrada.selectedText,"orr")
                    if (d.tag!=="Encomendas") {
                        compare(sec.rodapeDaLista.parent,sec.listaDeItens.contentItem)
                        tryCompare(sec.rodapeDaLista,"width",sec.listaDeItens.larguraUtil)
                    }
                }
            } finally {
                Tema.largura=janela.width
                Api.consultaEstoque=null
            }
        }
        function test_tel17_categoria_mostra_tudo() {
            const comp=Qt.createComponent("rustinho/SecaoDre.qml")
            compare(comp.status,Component.Ready,comp.errorString())
            const secao=createTemporaryObject(comp,janela.contentItem,{width:900,height:650})
            verify(!!secao)
            // A lista não tem mais corte nos 500 primeiros (30/12): com 501, os 501 e a soma deles.
            for(const muitos of [false,true]) {
                // A faixa ficou desatualizada enquanto outra pessoa lançou a despesa.
                secao.desp={categorias:[{categoria:muitos?"Muitos":"Todos",grupo:"Teste",valor:"499,00",parte:1}]}
                const faixa=secao.desp.categorias[0]
                secao.abrirCategoria(faixa.categoria,faixa.grupo)
                compare(Api.grupoConsultado,faixa.grupo)
                const tela=secao.Overlay.overlay
                const n=muitos?501:500
                const resumo=()=>procurar(tela,i=>i.visible && String(i.text).includes(n+" lançamentos"))
                tryVerify(()=>!!resumo(),1000)
                verify(resumo().text.endsWith("R$ "+n+",00"),resumo().text)
                verify(!procurar(tela,i=>String(i.text).includes("primeiros")),"CORTE")
            }
        }
        function test_tel07_fornecedor_digitado_pede_escolha() {
            janela.acessos=["financeiro"]
            const f=abrir("Financeiro",{secao:"pagar"})
            const s=procurar(f,i=>typeof i.abrirConta==="function")
            janela.ultimaAlteracao=null
            s.lancar()
            const overlay=f.Overlay.overlay
            const fornecedor=procurar(overlay,i=>i.rotulo==="Fornecedor (opcional)")
            const salvar=procurar(overlay,i=>i.text==="Lançar" && typeof i.clicked==="function")
            verify(!!fornecedor && !!salvar)
            editar(fornecedor,"Ana")
            salvar.clicked()
            compare(janela.ultimaAlteracao,null,"nome sem escolha não pode ir vazio")
            verify(fornecedor.erro.length>0)
            wait(300)
            fornecedor.confirmado()
            compare(fornecedor.erro,"")
            compare(fornecedor.texto,"Ana")
            salvar.clicked()
            compare(janela.ultimaAlteracao.dados.fornecedorId,"homonimo")
            janela.ultimaAlteracao=null
            editar(fornecedor,"Ana nova")
            salvar.clicked()
            compare(janela.ultimaAlteracao,null,"não pode gravar o fornecedor anterior durante a busca")
            editar(fornecedor," ")
            salvar.clicked()
            compare(janela.ultimaAlteracao.dados.fornecedorId,"")
        }
        function test_din09_credito_no_pagamento() {
            janela.requestActivate()
            tryVerify(()=>janela.active)
            janela.acessos=["financeiro"]
            const conta={id:"conta",fornecedorId:"f",fornecedor:"Oficina",descricao:"Pedido",valor:"5,00",saldo:"5,00",vencimento:"10/01/2027"}
            Api.painelRepasse={parcelas:[],total:"5,00",vencido:"0,00",venceHoje:"0,00",vence7Dias:"0,00",
                 creditos:[{fornecedorId:"f",fornecedor:"Oficina",numero:"102",valor:"8,00",repasseId:"id"}]}
            try {
                const f=abrir("Financeiro",{secao:"pagar"})
                const s=procurar(f,i=>typeof i.abrirConta==="function")
                s.carregar()
                const resumo=findChild(s,"avisoCreditoFornecedor")
                verify(!!resumo && resumo.visible)
                verify(resumo.text.includes("Oficina") && resumo.text.includes("102") && resumo.text.includes("8,00"))
                const p=findChild(s,"pagarComCredito")
                janela.ultimaAlteracao=null
                p.abrirCom(conta)
                tryVerify(()=>p.opened)
                const campo=findChild(p,"valorCreditoFornecedor")
                verify(!!campo && campo.visible)
                compare(campo.texto,"5,00")
                const luz=findChild(p,"luzCreditoFornecedor")
                verify(!!luz)
                tryVerify(()=>!!luz.alvo,2000,"crédito sem destaque")
                tryVerify(()=>luz.luzes.length>0,2000,"destaque sem área")
                tryVerify(()=>campo.entrada.activeFocus,2000,"crédito sem foco")
                compare(p.total,"0,00")
                editar(campo,"3,00")
                compare(p.total,"2,00")
                keyClick(Qt.Key_Return)
                compare(janela.ultimaAlteracao,null)
                p.concluir()
                compare(janela.ultimaAlteracao.dados.credito,"3,00")
                findChild(p,"naoUsarCredito").click()
                tryVerify(()=>!luz.alvo)
                compare(p.total,"5,00")
                p.concluir()
                compare(janela.ultimaAlteracao.dados.credito,"")
                p.close()
                tryVerify(()=>!p.visible)
                p.abrirCom(Object.assign({},conta,{saldo:"12,00"}))
                tryCompare(campo,"texto","8,00")
                tryVerify(()=>p.opened && !!luz.alvo)
                keyClick(Qt.Key_Escape)
                tryVerify(()=>!p.visible && !luz.alvo)
                p.abrirCom(Object.assign({},conta,{fornecedorId:"outro"}))
                tryVerify(()=>p.opened)
                verify(!campo.visible)
                compare(campo.texto,"")
                p.close()
            } finally {Api.painelRepasse=null}
        }
        function test_tro03_carteira_com_deposito() {
            janela.acessos=["financeiro"]
            const ch={id:"ch",numero:"102",situacao:"carteira",valor:"20,00"}
            Api.conferenciaCheque={versao:"c",situacao:"carteira",usos:[
                {id:"dep",tipo:"deposito",destino:"Conta Azul",quando:"Hoje",caixa:"Balcão",pessoa:"Bia",afetadas:[]},
                {id:"carteira",tipo:"carteira",destino:"Em carteira",quando:"Hoje",caixa:"",pessoa:"Ana",afetadas:[]}]}
            try {
                const t=abrir("Financeiro",{secao:"cheques"})
                const s=procurar(t,i=>typeof i.desfazer==="function" && typeof i.carregar==="function")
                const p=findChild(t,"conferirCheque")
                janela.ultimaAlteracao=null
                for (const abrirUso of [()=>s.repassar(ch),()=>findChild(t,"pagarFornecedorComCheque").abrirCom(ch),
                          ()=>findChild(t,"depositarCheque").abrirCom(ch),()=>findChild(t,"devolverCheque").abrirCom(ch)]) {
                    abrirUso()
                    tryVerify(()=>p.opened,1200,"Primeiro conferir com o gerente")
                    verify(!p.manter)
                    verify(!!procurar(p.contentItem,i=>i.visible && i.text && String(i.text).includes("em carteira")))
                    compare(janela.ultimaAlteracao,null)
                    p.close()
                    tryVerify(()=>!p.visible)
                }
            } finally { Api.conferenciaCheque=null }
        }
        function test_tro03_gerente_escolhe_o_uso() {
            janela.acessos=["financeiro"]
            const usos=[{id:"dep",tipo:"deposito",destino:"Conta Azul",quando:"Hoje",caixa:"Balcão",pessoa:"Bia",afetadas:[]},
                        {id:"rep",tipo:"repasse",destino:"Repassado para Loja",quando:"Hoje",caixa:"Fundos",pessoa:"Ana",
                         afetadas:["Pedido 2 · R$ 10,00 (crédito)"]}]
            Api.conferenciaCheque={versao:"um",usos:usos,situacao:"depositado",novaConferencia:true}
            try {
                const t=abrir("Financeiro",{secao:"cheques"})
                const s=procurar(t,i=>typeof i.desfazer==="function" && typeof i.carregar==="function")
                janela.ultimaAlteracao=null
                s.desfazer({id:"ch",numero:"102",situacao:"depositado"})
                const p=findChild(t,"conferirCheque")
                verify(!!p, "Faltou a escolha dos usos")
                tryVerify(()=>p.opened)
                const salvar=findChild(p,"confirmarUso")
                verify(!salvar.enabled && !p.manter)
                verify(!!procurar(p.contentItem,i=>i.visible && i.text && String(i.text).includes("anuladas")),
                       "Avisar que as duas escolhas foram anuladas")
                const escolha=()=>procurar(p.contentItem,i=>i.objectName==="manter-dep" && i.visible)
                tryVerify(()=>!!escolha(),1500,"A lista não mostrou o depósito")
                const primeiro=escolha()
                primeiro.click()
                compare(p.manter,"dep")
                verify(salvar.enabled)
                tryVerify(()=>!!procurar(p.contentItem,i=>i.visible && i.text && String(i.text).includes("Pedido 2 · R$ 10,00")),
                          1400,"Faltou mostrar a parcela e o valor a reabrir")
                compare(janela.ultimaAlteracao,null)
                Api.conferenciaCheque={versao:"dois",usos:usos,situacao:"depositado"}
                salvar.click()
                compare(janela.ultimaAlteracao.cmd,"cheque_desfazer")
                compare(janela.ultimaAlteracao.dados,{id:"ch",manterUso:"dep",versao:"um",confirmado:true})
                compare(p.versao,"dois")
                verify(!p.manter && !salvar.enabled && p.erro!=="")
                s.protegerConsulta(false)
                tryVerify(()=>!p.visible)
                compare(p.usos.length,0)
            } finally { Api.conferenciaCheque=null }
        }
        function test_din09_escolher_contas_do_repasse(){
            janela.acessos=["financeiro"]
            Api.painelRepasse={parcelas:[{id:"c1",fornecedorId:"f",fornecedor:"Loja",descricao:"Pedido",saldo:"8,00",vencimento:"10/01/2027"},
                {id:"c2",fornecedorId:"f",fornecedor:"Loja",descricao:"Pedido 2",saldo:"10,00",vencimento:"20/01/2027"}]}
            try {
                const t=abrir("Financeiro",{secao:"cheques"})
                const secao=procurar(t,i=>typeof i.desfazer==="function" && typeof i.carregar==="function")
                secao.desfazer({id:"ch",numero:"102",situacao:"repassado"})
                verify(janela.textoConfirmar.includes("contas") && janela.textoConfirmar.includes("crédito"))
                const r=findChild(t,"pagarFornecedorComCheque")
                verify(!!r)
                r.abrirCom({id:"ch",numero:"102",valor:"20,00"})
                tryVerify(()=>r.opened)
                r.marcar(r.parcelas[0],true)
                r.marcar(r.parcelas[1],true)
                compare(r.sobra,"2,00")
                r.cheque={id:"ch",numero:"102",valor:"10,00"}
                compare(r.sobra,"-8,00")
                r.cheque={id:"ch",numero:"102",valor:"20,00"}
                r.salvar()
                compare(janela.ultimaAlteracao.cmd,"cheque_repassar")
                compare(janela.ultimaAlteracao.dados.contas.length,2)
                compare(janela.ultimaAlteracao.dados.fornecedorId,"f")
                r.close()
            }finally{Api.painelRepasse=null}
        }
        function test_comcfg_pagar() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["financeiro","comissao_outros"]
            const f=abrir("Financeiro",{secao:"pagar"})
            const b=findChild(f,"verEquipePagar")
            verify(!!b && b.visible)
            b.click()
            compare(janela.senhasPedidas,["financeiro_comissoes"])
            janela.autorizarTeste=true
            b.click()
            const s=procurar(f,i=>typeof i.abrirConta==="function")
            verify(s.equipe)
            const p=findChild(s,"fichaPagar")
            Api.equipePagar=true
            s.abrirConta("ana")
            tryVerify(()=>p.opened && !!p.dados)
            Api.equipePagar=false
            janela.acessos=["financeiro"]
            tryVerify(()=>!s.equipe && !p.visible && !p.dados && p.contaId==="")
            compare(s.painel.parcelas.length,0)
        }
        function test_comcfg_financeiro() {
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=["financeiro","comissao_outros"]
            const f=abrir("Financeiro",{secao:"comissoes"})
            const b=findChild(f,"verComissoesEquipe")
            verify(!!b && b.visible)
            b.click()
            compare(janela.senhasPedidas,["financeiro_comissoes"])
            janela.autorizarTeste=true
            b.click()
            verify(janela.acessos.includes("financeiro_comissoes"))
        }
        function test_comcfg_fim_na_aba() {
            janela.acessos=["configuracoes","comissao"]
            janela.estado={usuario:{id:"bia",gerente:false}}
            const t=abrir("Configuracoes",{secao:"comissao"})
            janela.acessos=["configuracoes"]
            tryVerify(()=>!findChild(t,"abaComissao"),2300)
            compare(t.secao,"loja")
            janela.acessos=[]
            tryCompare(janela,"voltas",1,2300)
            verify(!t.completo)
        }
        function test_comcfg_janelinha_de_gravacao_data() {
            return [{tag:"caixa",gerente:false},{tag:"gerente",gerente:true}]
        }
        function test_comcfg_janelinha_de_gravacao(d) {
            janela.acessos=["configuracoes","comissao"]
            janela.estado={usuario:{id:"bia",gerente:d.gerente}}
            janela.conferirSenhaReal=true
            const t=abrir("Configuracoes",{secao:"comissao"})
            const a=findChild(t,"abaComissao")
            const pct=findChild(a,"taxaVendedor")
            editar(pct,"5")
            findChild(a,"salvarTaxa").click()
            tryVerify(()=>pedirGerente.opened)
            compare(pedirGerente.comando,"config_comissao_salvar")
            const campoSenha=procurar(pedirGerente.contentItem,i=>i.rotulo==="Senha do gerente")
            campoSenha.texto="errada"
            pedirGerente.liberar()
            compare(Api.gravacoesTaxa,0)
            compare(campoSenha.texto,"")
            compare(a.dados.percentual,"2,5")
            campoSenha.texto="senha-sintetica"
            pedirGerente.liberar()
            tryVerify(()=>!pedirGerente.visible)
            compare(Api.gravacoesTaxa,1)
            compare(campoSenha.texto,"")
            compare(a.dados.percentual,"5")
            compare(janela.estado.usuario.id,"bia")
        }
        function test_comcfg_janelinhas_de_acesso_data() {
            return [{tag:"livres",geral:true,aba:true},{tag:"so_geral",geral:false,aba:true},
                {tag:"so_aba",geral:true,aba:false},{tag:"ambas",geral:false,aba:false}]
        }
        function test_comcfg_janelinhas_de_acesso(d) {
            janela.testarPilha=true
            janela.conferirSenhaReal=true
            janela.estado={usuario:{id:"bia",gerente:false}}
            janela.acessos=[d.geral?"configuracoes":"",d.aba?"comissao":""]
            const origem=pilha.push(Qt.createQmlObject("import QtQuick; Item {}",janela),{},StackView.Immediate)
            janela.abrirDeVerdade("TelaConfiguracoes",{secao:"comissao"})
            for (const nome of ["configuracoes","comissao"]) {
                if (janela.acessos.includes(nome)) continue
                tryVerify(()=>pedirGerente.opened && pedirGerente.acao===nome)
                compare(Api.apuradas.length,0)
                const senha=procurar(pedirGerente.contentItem,i=>i.rotulo==="Senha do gerente")
                senha.texto="senha-sintetica"
                pedirGerente.liberar()
                compare(senha.texto,"")
            }
            tryVerify(()=>!pilha.busy && !pedirGerente.visible && pilha.currentItem!==origem)
            compare(pilha.currentItem.secao,"comissao")
            compare(Api.apuradas,["bia"])
            compare(janela.estado.usuario.id,"bia")
            pilha.pop(StackView.Immediate)
            tryVerify(()=>Api.consultasComSenha.length===0)
        }
        function test_comcfg_pelo_menu() {
            janela.acessos = ["financeiro","comissao"]
            janela.abrirDeVerdade("TelaConfiguracoes",{secao:"comissao"})
            compare(janela.entrou,0)
            janela.acessos = ["configuracoes","comissao"]
            janela.abrirDeVerdade("TelaConfiguracoes",{secao:"comissao"})
            compare(janela.entrou,1)
        }
        function test_comcfg_gerente_marca_so_comissao() {
            const t = abrir("Configuracoes",{secao:"gerente"})
            const marca = () => procurar(t, i=>i.text === "Acessar a aba Comissão em Configurações" && i.checked !== undefined)
            verify(!!marca() && marca().visible && marca().checked)
            for (const valor of [false,true]) {
                marca().click()
                verify(t.secoesMudadas().includes("gerente"))
                t.salvarGerente()
                compare(Api.acoesSalvas.comissao,valor)
                compare(Api.acoesSalvas.configuracoes,true)
                compare(Api.acoesSalvas.financeiro,true)
            }
        }
        function test_comcfg_pilula() {
            janela.acessos = ["configuracoes","comissao"]
            const t = abrir("Configuracoes")
            const p = procurar(t,i => i.nome === "Partes das Configurações")
            verify(!!p && p.modelo.some(i=>i.id === "comissao" && i.nome === "Comissão"))
            p.escolhido("comissao")
            compare(t.secao,"comissao")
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
            passar(710)
            estado(false)
            seta(false)
            compare(Api.guardas.length,0)
        }
        function test_nova_e_salva() {
            Api.tipo = "produto"
            const t = abrir("Peca")
            verify(t.verCustos && janela.podeGerente("custos_ficha"))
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
            localizar("Alterar").click()
            const c = campo("Cliente (cadastrado)")
            editar(c,"Bia")
            estado(true)
            editar(c,"Ana")
            compare(t.entrada().clienteId,"c")
            estado(false)
            t.parte="pecas"
            editar(campo("Desconto"),"10,00 %")
            estado(false)
            editar(campo("Desconto"),"10,00")
            estado(true)
            // A mesma pergunta agora também oferece Anotar.
            mouseClick(findChild(t, "setaDeRetorno"))
            const pergunta = findChild(t,"saidaDaOrdem")
            tryVerify(() => pergunta.opened)
            verify(!!procurar(pergunta.contentItem,i=>i.visible && i.text==="Sair sem salvar"))
            verify(!!procurar(pergunta.contentItem,i=>i.visible && i.text==="Anotar"))
            compare(janela.voltas,0)
            pergunta.close()
            compare(t.entrada().desconto,"10,00")
        }
        function test_balcao_completar_sem_calculo_data() {
            return [{tag:"entrega",entrega:true,falha:1},{tag:"pix",falha:1},
                    {tag:"outras",falha:2},{tag:"vale",vale:true,falha:1}]
        }
        function test_balcao_completar_sem_calculo(d) {
            Api.calcularFalta = true
            Api.valesTeste = [vale5("A","c")]
            try {
                if (d.entrega)
                    Api.respostaBalcao = cmd => cmd==="venda_calcular" ? {ok:true,dados:{itens:[],encomendas:1,
                        total:"10,00",falta:"0,00",troco:"0,00",crediario:{valor:"3,00",avisos:[],erro:"",parcelas:[]}}} : null
                const t = vendaComPagamento()
                abrirPagamento(t)
                const p = r2_janelinha("Receber R$ 10,00")
                const dinheiro = campoForma(t.Overlay.overlay,"Dinheiro")
                const forma = d.entrega ? "Crediário" : "Pix"
                const c = d.vale ? campoVale5(t) : campoForma(t.Overlay.overlay,forma)
                editar(c,"3")
                if (d.entrega)
                    editar(localizar("Parcelas",p.contentItem),"2")
                let vezes = 0
                Api.respostaBalcao = cmd => cmd==="venda_calcular" && ++vezes===d.falha ? {ok:false,erro:"Sem cálculo"} : null
                if (d.vale) p.completarVale()
                else if (d.entrega) procurar(t.Overlay.overlay,i=>i.text==="Resto na entrega" && typeof i.clicked==="function").clicked()
                else procurar(t.Overlay.overlay,i=>i.text==="Pix" && typeof i.clicked==="function").clicked()
                compare(c.texto,"3")
                compare(dinheiro.texto,"10,00")
                compare(p.erro,"Sem cálculo")
                verify(t.guardarRascunhoAgora())
                const pagamento = r3_ultimo().pagamentoEmEdicao
                const id = d.entrega ? "crediario" : "pix"
                compare(d.vale ? pagamento.vale.valor : pagamento.formas.find(f=>f.forma===id).valor,"3")
                if (d.entrega) compare(pagamento.parcelas,"2")
            } finally {
                Api.valesTeste = []
            }
        }
        function test_balcao_vale_indisponivel() {
            Api.valesTeste = [vale5("A","c")]
            try {
                const t = vendaComPagamento()
                abrirPagamento(t)
                editar(campoVale5(t),"6")
                verify(janela.guardarRascunhosDaPilha())
                const rec = {resumo:{id:"auto",resumoSha256:"resumo"},estado:r3_ultimo()}
                pilha.clear(StackView.Immediate)
                Api.respostaBalcao = cmd => cmd==="vales_abertos" ? {ok:false,erro:"Sem consulta"} : null
                const novo = vendaComPagamento({rascunhoRecuperado:rec})
                verify(janela.guardarRascunhosDaPilha())
                compare(novo.coletarRetrato().pagamentoEmEdicao.vale,rec.estado.pagamentoEmEdicao.vale)
                verify(janela.avisos.includes("Sem consulta"))
                Api.respostaBalcao = null
                novo.abrirReceber()
                tryCompare(campoVale5(novo),"texto","6")
            } finally {
                Api.valesTeste = []
            }
        }
        function test_balcao_parcelas_data() {
            return [{tag:"venda",venda:true,valor:"0"},{tag:"divida",valor:"2,"}]
        }
        function test_balcao_parcelas(d) {
            const t = d.venda ? vendaComPagamento() : rev_abrirDivida()
            if (d.venda) {
                abrirPagamento(t)
                Api.respostaBalcao = cmd => cmd==="venda_calcular" ? {ok:true,dados:{itens:[],total:"10,00",
                    falta:"0,00",troco:"0,00",crediario:{valor:"10,00",avisos:[],erro:"",
                    parcelas:[{numero:1,valor:"10,00",vencimento:"12/01/2030"}]}}} : null
                editar(campoForma(t.Overlay.overlay,"Dinheiro"),"")
                editar(campoForma(t.Overlay.overlay,"Crediário"),"10")
            }
            const p = r2_janelinha(d.venda ? "Receber R$ 10,00" : "Lançar dívida")
            const c = localizar("Parcelas",p.contentItem)
            editar(c,d.valor)
            if (d.venda) p.concluir()
            else p.salvar()
            compare(Api.gravados.length,0)
            compare(c.texto,d.valor)
            verify((p.erro || c.erro).toLowerCase().includes("parcela"))
            editar(c,"2")
            if (d.venda) p.concluir()
            else p.salvar()
            compare(Api.gravados[0].dados.parcelas,2)
        }
        function test_balcao_escolha_do_mesmo_cliente() {
            Api.parcelasTeste = [Api.parcela("p1"),Api.parcela("p2")]
            const t = abrir("Receber")
            t.abrirCliente("c")
            t.marcar("p1",true)
            t.abrirCliente("c")
            compare(t.marcadas,["p1"])
            t.abrirPagamento()
            const p = r2_janelinha("pagar")
            compare(p.entrada().contas,["p1"])
        }
        function test_balcao_titulo_da_divida() {
            const t = rev_abrirDivida()
            const p = r2_janelinha("Lançar dívida")
            Api.respostaBalcao = cmd => cmd==="pessoas_buscar" ? {ok:true,dados:{itens:[
                {nome:"Cliente do lançamento",id:"outro",documento:"",telefone:""}]}} : null
            const campo = localizar("Cliente",p.contentItem)
            editar(campo,"Cliente do lançamento")
            tryVerify(()=>p.achados.length>0)
            campo.confirmado()
            compare(p.cliente,"outro")
            editar(localizar("Valor",p.contentItem),"20")
            verify(t.guardarRascunhoAgora())
            const guarda = Api.guardas[Api.guardas.length-1]
            verify(guarda.titulo.includes("Cliente do lançamento"))
            compare(guarda.estado.lancar.cliente,"outro")
        }
        function test_balcao_variacao_data() { return [{tag:"anotar",anotar:true},{tag:"recusa"}] }
        function test_balcao_variacao(d) {
            Api.tipo = "produto"
            const t = abrir("Peca",{produtoId:"p"})
            t.abrirVariacao()
            const p = findChild(t,"painelVariacao")
            tryVerify(()=>p.opened)
            const tamanho = localizar("Novo tamanho ou cor",p.contentItem)
            editar(tamanho,"G")
            verify(t.guardarRascunhoAgora())
            p.retornar()
            if (!d.anotar) {
                Api.recusar = true
                janela.descartar()
                verify(p.opened)
                compare(tamanho.texto,"G")
                verify(janela.avisos.includes("Descarte recusado"))
                return
            }
            janela.anotar()
            tryVerify(()=>!p.visible)
            const anotada = Api.guardas[Api.guardas.length-1]
            compare(anotada.estado.variacaoEmCurso.nova,"G")
            editar(campo("Nome da peça"),"Peça teste")
            verify(t.guardarRascunhoAgora())
            compare(Api.guardas[Api.guardas.length-1].id,"","a ficha não pode substituir a variação anotada")
        }
        function vendaDoBalcao(n) {
            const parcelas = []
            for (let i=1; i<=n; ++i)
                parcelas.push({parcela:i+"/"+n,vencimento:Qt.formatDate(new Date(2030,i-1,5),"dd/MM/yyyy"),saldo:"10,00",situacao:"aberta"})
            return abrir("Venda",{v:{tipo:"venda",situacao:"concluida",vencido:false,numero:"1",criadoEm:"2026-12-30T10:00:00Z",
                caixa:"Caixa",vendedor:"Teste",clienteId:"c",cliente:"Cliente de teste",itens:[],observacoes:"",
                desconto:"0,00",subtotal:"240,00",total:"240,00",troco:"0,00",cheques:[],parcelas:parcelas,
                pagamentos:[{nome:"Crediário",valor:"240,00"}]}})
        }
        function test_balcao_parcelas_na_ficha() {
            const w=janela.width, h=janela.height
            try {
                janela.width = Tema.largura = 1024
                janela.height = Tema.altura = 600
                const t = vendaDoBalcao(24)
                procurar(t, i=>i.nome==="O que mostrar" && i.escolhido).escolhido("total")
                const b = procurar(t,i=>i.text==="Ver no Receber" && typeof i.clicked==="function")
                tryVerify(()=>b.visible && b.height>0)
                let area = b.parent
                while (area && area !== t && area.contentY===undefined) area = area.parent
                if (area && area !== t)
                    area.contentY = Math.max(0,area.contentHeight-area.height)
                waitForRendering(b)
                const fotos = PASTA_FOTOS_BALCAO
                if (fotos) grabImage(t).save(fotos+"/parcelas.png")
                const pos = b.mapToItem(t,0,0)
                verify(pos.y>=0 && pos.y+b.height<=t.height,"Ver no Receber termina em "+(pos.y+b.height)+" de "+t.height)
                if (area && area !== t)
                    verify(b.mapToItem(area,0,b.height).y<=area.height)
            } finally {
                janela.width = Tema.largura = w
                janela.height = Tema.altura = h
            }
        }
        function test_balcao_sair_da_janelinha_data() {
            return [{tag:"sangria",titulo:"Sangria",campo:"Valor",valor:"7"},
                    {tag:"encomenda",titulo:"Nova encomenda",campo:"Peça",valor:"Teste"},
                    {tag:"cancelamento",titulo:"Cancelar a venda 1?",campo:"Motivo",valor:"Teste"}]
        }
        function test_balcao_sair_da_janelinha(d) {
            if (d.tag === "sangria") {
                Api.caixaVenda = true
                Api.respostaBalcao = cmd => cmd === "contas_loja" ? {ok:true,dados:[]} : null
                const t = pilha.push("rustinho/TelaCaixa.qml",{},StackView.Immediate)
                tryCompare(t,"aberto",true)
                procurar(t,i=>i.text==="Sangria" && typeof i.clicked==="function").clicked()
            } else if (d.tag === "encomenda") {
                pilha.push("rustinho/SecaoEncomendas.qml",{},StackView.Immediate).nova()
            } else {
                vendaDoBalcao(1).cancelar()
            }
            const p = r2_janelinha(d.titulo)
            tryVerify(()=>p.opened)
            const c = localizar(d.campo,p.contentItem)
            editar(c,d.valor)
            // A saída agora oferece Anotar e Descartar, como na meta e na categoria.
            const antes = janela.perguntas
            p.retornar()
            compare(janela.perguntas,antes + 1)
            verify(p.opened)
            compare(c.texto,d.valor)
            verify(typeof janela.anotar === "function")
            janela.descartar()
            tryVerify(()=>!p.visible)
            compare(Api.gravados.length,0)
        }
        function test_balcao_encomenda_celular() {
            pilha.push("rustinho/SecaoEncomendas.qml",{},StackView.Immediate).nova()
            const p = r2_janelinha("Nova encomenda")
            tryVerify(()=>p.opened)
            const c = localizar("Celular (para o WhatsApp)",p.contentItem)
            editar(c,"111")
            p.escolherCliente({id:"c",nome:"Teste",telefone:"222"})
            compare(c.texto,"111")
            p.editarCliente()
            compare(c.texto,"111")
        }
        function test_balcao_sangria_sem_contas() {
            Api.caixaVenda = true
            Api.respostaBalcao = cmd => cmd === "contas_loja" ? {ok:false,erro:"Sem contas"} : null
            const t = pilha.push("rustinho/TelaCaixa.qml",{},StackView.Immediate)
            tryCompare(t,"aberto",true)
            procurar(t,i=>i.text==="Sangria" && typeof i.clicked==="function").clicked()
            verify(!r2_janelinha("Sangria"))
            verify(janela.avisos.includes("Sem contas"))
        }
        function test_balcao_troco_proximo_turno() {
            Api.caixaFechado = true
            const t = pilha.push("rustinho/TelaCaixa.qml",{},StackView.Immediate)
            tryCompare(t,"aberto",false)
            const c = localizar("Troco na gaveta",t)
            editar(c,"17")
            c.confirmado()
            tryCompare(t,"aberto",true)
            Api.caixaFechado = true
            t.carregar()
            compare(c.texto,"")
        }
        function test_balcao_sessao_da_contagem() {
            Api.caixaVenda = true
            const t = pilha.push("rustinho/TelaCaixa.qml",{},StackView.Immediate)
            tryCompare(t,"aberto",true)
            const botao = procurar(t,i=>i.text==="Fechar caixa" && typeof i.clicked==="function")
            botao.clicked()
            const p = r2_janelinha("Fechar o caixa")
            tryVerify(()=>p.opened)
            editar(localizar("Dinheiro contado",p.contentItem),"7")
            p.retornar()
            tryVerify(()=>!p.visible)
            const outro = Api.chamar("caixa_estado").dados
            outro.resumo.sessao.id = "outra"
            Api.respostaBalcao = cmd => cmd==="caixa_estado" ? {ok:true,dados:outro} : null
            t.carregar()
            verify(t.guardarRascunhoAgora(true))
            compare(Api.guardas[Api.guardas.length-1].alvoId,"s")
            botao.clicked()
            verify(!p.visible)
            verify(janela.avisos.length > 0)
        }
        function test_balcao_sem_formas() {
            Api.caixaVenda = true
            Api.respostaBalcao = cmd => cmd==="formas_pagamento" ? {ok:false,erro:"Sem formas"} : null
            const t = pilha.push("rustinho/TelaVender.qml",{osId:"o"},StackView.Immediate)
            tryCompare(t,"osCarregada","o")
            t.abrirReceber()
            verify(janela.avisos.includes("Sem formas"))
            compare(janela.janelinhasAbertas.length,0)
            Api.respostaBalcao = null
            abrirPagamento(t)
        }
        function test_balcao_venda_sem_peca_data() {
            return [{tag:"cliente",campo:"Nome, CPF, telefone ou placa",texto:"Teste"},
                    {tag:"desconto",campo:"Desconto na venda",texto:"5%"}]
        }
        function test_balcao_venda_sem_peca(d) {
            const t = pilha.push("rustinho/TelaVender.qml",{},StackView.Immediate)
            editar(localizar(d.campo,t),d.texto)
            verify(janela.guardarRascunhosDaPilha())
            compare(Api.guardas.length,1)
            const rec = {resumo:{id:"auto",resumoSha256:"resumo"},estado:r3_ultimo()}
            pilha.clear(StackView.Immediate)
            const novo = pilha.push("rustinho/TelaVender.qml",{rascunhoRecuperado:rec},StackView.Immediate)
            compare(localizar(d.campo,novo).texto,d.texto)
            novo.aoEsc()
            compare(janela.perguntas,1)
        }
        function test_balcao_venda_os_indisponivel() {
            const t = vendaComPagamento()
            abrirPagamento(t)
            editar(campoForma(t.Overlay.overlay,"Pix"),"3,25")
            editar(campoForma(t.Overlay.overlay,"Dinheiro"),"6,75")
            verify(janela.guardarRascunhosDaPilha())
            const rec = {resumo:{id:"auto",resumoSha256:"resumo"},estado:r3_ultimo()}
            pilha.clear(StackView.Immediate)
            Api.respostaBalcao = cmd => cmd === "venda_calcular" ? {ok:false,erro:"A ordem mudou."} : null
            const novo = vendaComPagamento({rascunhoRecuperado:rec})
            janela.guardarRascunhosDaPilha()
            compare(Api.concluidos,[],"não encerrar o pagamento se a OS não pôde ser calculada")
            verify(janela.avisos.includes("A ordem mudou."))
            compare(novo.coletarRetrato().pagamentoEmEdicao.formas,rec.estado.pagamentoEmEdicao.formas)
            Api.respostaBalcao = null
            novo.abrirReceber()
            tryCompare(campoForma(novo.Overlay.overlay,"Pix"),"texto","3,25")
            compare(campoForma(novo.Overlay.overlay,"Dinheiro").texto,"6,75")
        }
        function test_balcao_pagamento_sem_ficha() {
            Api.respostaBalcao = cmd => cmd === "receber_cliente" ? {ok:false,erro:"Conta indisponível"} : null
            const estado = {clienteId:"c",marcadas:["p1"],pagarAberto:true,pagar:pagarVeio({valor:"9,75"})}
            const t = pilha.push("rustinho/TelaReceber.qml",{rascunhoRecuperado:{resumo:{id:"orig"},estado:estado}},StackView.Immediate)
            wait(50)
            janela.guardarRascunhosDaPilha()
            compare(Api.concluidos,[])
            compare(Api.guardas.length,0,"sem a ficha, não substituir o pagamento por uma lista")
            verify(janela.avisos.some(a=>a.includes("Conta indisponível")))
        }
        function test_balcao_total_da_ordem_data() {
            return [{tag:"quantidade",campo:"quantidade",valor:"2"},{tag:"preco",campo:"preco",valor:"20,00"},
                    {tag:"falha",campo:"preco",valor:"20,00",falha:true}]
        }
        function test_balcao_total_da_ordem(d) {
            const item = {tipo:"peca",produtoId:"p",descricao:"Teste",quantidade:"1",preco:"10,00",desconto:""}
            Api.ordemTeste = {descontoTexto:"",calculo:{itens:[item],total:"10,00",erro:""}}
            const t = abrir("Ordem",{osId:"o"})
            const total = findChild(t,"totalDaOrdem")
            compare(total.text,"R$ 10,00")
            Api.respostaBalcao = (cmd,e) => {
                if (cmd!=="os_calcular") return null
                if (d.falha) return {ok:false,erro:"Cálculo indisponível"}
                const valor = e.itens[0][d.campo]===d.valor ? "20,00" : "10,00"
                return {ok:true,dados:{itens:e.itens,total:valor,erro:""}}
            }
            t.mudarItem(0,d.campo,d.valor)
            // Antes de qualquer pausa, o pedido para salvar já leva a edição.
            compare(t.entrada().itens[0][d.campo],d.valor)
            if (d.falha) {
                t.recalcular()
                verify(!total.text.includes("10,00"))
                verify(!!procurar(t,i=>i.visible && i.text==="Cálculo indisponível"))
                t.guardarRascunhoAgora()
                compare(r3_ultimo().entrada.itens[0].preco,d.valor)
            } else {
                compare(total.text,"R$ 20,00")
            }
        }
        function test_balcao_telefone_da_ordem() {
            const t = abrir("Ordem")
            const cliente = campo("Cliente")
            t.escolherCliente({id:"a",nome:"Teste A",telefone:"0001"})
            editar(cliente,"Teste B")
            t.escolherCliente({id:"b",nome:"Teste B",telefone:"0002"})
            compare(t.entrada().telefone,"0002","não mandar o aviso para o cliente anterior")
            editar(campo("Celular (para avisar)"),"0003")
            editar(cliente,"Teste C")
            t.escolherCliente({id:"c",nome:"Teste C",telefone:"0004"})
            compare(t.entrada().telefone,"0003","o telefone digitado pela pessoa continua")
        }
        function test_balcao_estado_indisponivel() {
            Api.respostaBalcao = cmd => cmd === "ufs_listar" ? {ok:false,erro:"Lista indisponível"} : null
            const t = abrir("Pessoa",{pessoaId:"cliente"})
            compare(t.coletar().uf,"SP","a ficha não perde o estado se a lista falha")
            verify(janela.avisos.length>0)
        }
        function test_balcao_cliente_da_diferenca() {
            const t = abrir("Devolucao",{vendaId:"mista"})
            t.mudar("i","quantidade","4")
            t.parte = "como"
            t.calc = {valor:"10,00",itens:1,partes:[],precisaResto:false,precisaCliente:true,diferenca:"20,00"}
            editar(localizar("Buscar pelo nome",t),"Cliente em busca")
            editar(localizar("Vencimento da diferença",t),"12/01")
            verify(t.guardarRascunhoAgora())
            const rec = {resumo:{id:"r"},estado:r3_ultimo()}
            const novo = abrir("Devolucao",{vendaId:"mista",rascunhoRecuperado:rec})
            compare(localizar("Buscar pelo nome",novo).texto,"Cliente em busca")
            compare(novo.clienteDiferenca,null)
            compare(localizar("Vencimento da diferença",novo).texto,"12/01")
        }
        function test_balcao_validade_do_orcamento() {
            const t = vendaComPagamento()
            comTeclado()
            keyClick(Qt.Key_F6)
            tryVerify(() => !!r2_janelinha("Salvar como orçamento"))
            const p = r2_janelinha("Salvar como orçamento")
            editar(localizar("Válido por",p.contentItem),"400")
            procurar(p.contentItem,i=>i.text==="Salvar e imprimir" && typeof i.clicked==="function").clicked()
            compare(Api.gravados.length,0,"o núcleo reduziria para 365 dias")
            verify(p.opened)
            editar(localizar("Válido por",p.contentItem),"")
            verify(t.guardarRascunhoAgora())
            compare(r3_ultimo().orcamentoEmEdicao.validadeDias,"")
        }

        function test_balcao_conta_indisponivel() {
            const t = abrir("Receber")
            t.abrirCliente("primeiro")
            Api.respostaBalcao = cmd => cmd === "receber_cliente" ? {ok:false,erro:"Conta indisponível"} : null
            t.abrirCliente("segundo")
            verify(!t.conta || t.clienteId === t.conta.clienteId, "a ficha e o pagamento têm de ser do mesmo cliente")
            verify(janela.avisos.includes("Conta indisponível"))
        }
        function test_balcao_cliente_editado() {
            const t = rev_abrirDivida()
            const p = r2_janelinha("Lançar dívida")
            editar(localizar("Do que é",p.contentItem),"Teste")
            editar(localizar("Valor",p.contentItem),"20")
            editar(localizar("Cliente",p.contentItem),"Outro")
            // Enter no vencimento, ainda dentro dos 200 ms da busca.
            localizar("1º vencimento",p.contentItem).confirmado()
            compare(Api.gravados.length,0,"nenhuma dívida para o cliente anterior")
            t.guardarRascunhoAgora()
            compare(r3_ultimo().lancar.cliente,"")
            compare(r3_ultimo().lancar.campoCliente,"Outro")
        }
        function test_balcao_prazo_cliente() {
            Api.respostaBalcao = (cmd,d) => cmd === "receber_previa" ? {ok:true,dados:[
                {numero:1,valor:"20,00",vencimento:d.clienteId === "homonimo" ? "12/01/2030" : "04/01/2030"}]} : null
            const t = rev_abrirDivida()
            const p = r2_janelinha("Lançar dívida")
            editar(localizar("Valor",p.contentItem),"20")
            compare(p.previa[0].vencimento,"04/01/2030")
            const cliente = localizar("Cliente",p.contentItem)
            editar(cliente,"Outro")
            tryVerify(() => p.achados.length > 0)
            cliente.confirmado()
            compare(p.cliente,"homonimo")
            compare(p.previa[0].vencimento,"12/01/2030")
            p.salvar()
            compare(Api.gravados[0].dados.vencimentosConferidos,["12/01/2030"])
        }
        function test_balcao_prazo_venda() {
            const t = vendaComPagamento()
            abrirPagamento(t)
            Api.respostaBalcao = cmd => cmd === "venda_calcular" ? {ok:true,dados:{itens:[],total:"10,00",
                falta:"0,00",troco:"0,00",crediario:{valor:"10,00",avisos:[],erro:"",
                parcelas:[{numero:1,valor:"10,00",vencimento:"12/01/2030"}]}}} : null
            editar(campoForma(t.Overlay.overlay,"Dinheiro"),"")
            editar(campoForma(t.Overlay.overlay,"Crediário"),"10")
            procurar(t.Overlay.overlay,i=>i.text==="Concluir venda" && typeof i.clicked==="function").clicked()
            compare(Api.gravados[0].dados.vencimentosConferidos,["12/01/2030"])
        }
        function test_balcao_esperado() {
            Api.caixaVenda = true
            Api.respostaBalcao = cmd => cmd === "caixa_fechar_previa" ? {ok:true,dados:{
                contado:"7,00",esperado:"8,00",diferenca:"-1,00",diferencaCentavos:-100}} : null
            const t = pilha.push("rustinho/TelaCaixa.qml",{},StackView.Immediate)
            tryCompare(t,"aberto",true)
            procurar(t,i=>i.text==="Fechar caixa" && typeof i.clicked==="function").clicked()
            const p = r2_janelinha("Fechar o caixa")
            editar(localizar("Dinheiro contado",p.contentItem),"7")
            procurar(p.contentItem,i=>i.text==="Fechar e imprimir" && typeof i.clicked==="function").clicked()
            verify(janela.textoConfirmar.includes("8,00"))
            janela.aoFecharCaixa()
            const pedido = Api.gravados.find(x=>x.cmd==="caixa_fechar").dados
            compare([pedido.esperadoConferido,pedido.sessaoConferida],["8,00","s"])
        }
        function test_balcao_vale_da_troca_sumiu() {
            const t = vendaComPagamento()
            t.valeTroca = vale5("da-troca","c")
            const outro = vale5("anterior","c")
            outro.saldo = "2.50"
            Api.valesTeste = [outro]
            try {
                t.abrirReceber()
                tryVerify(() => !!seletorVale(t))
                compare(campoVale5(t).texto,"","não usar outro vale do mesmo cliente")
                compare(campoForma(t.Overlay.overlay,"Dinheiro").texto,"10,00")
                verify(janela.avisos.some(a=>a.includes("vale")))
            } finally {
                Api.valesTeste = []
            }
        }
        function test_balcao_calculo_falhou_data() { return [{tag:"venda",venda:true},{tag:"receber"}] }
        function test_balcao_calculo_falhou(d) {
            const t = d.venda ? vendaComPagamento() : abrir("Receber")
            if (d.venda) abrirPagamento(t)
            else { t.abrirCliente("c"); t.abrirPagamento() }
            const p = r2_janelinha(d.venda ? "Receber R$ 10,00" : "pagar")
            verify(!!p.calc)
            Api.respostaBalcao = cmd => cmd.endsWith("_calcular") ? {ok:false,erro:"Falha no cálculo"} : null
            const campo = d.venda ? campoForma(t.Overlay.overlay,"Dinheiro") : valorPago(t)
            editar(campo,"25")
            p.concluir()
            compare(Api.gravados.length,0,"não confirmar o cálculo anterior")
            compare(p.calc,null)
            compare(campo.texto,"25")
            verify(p.erro.includes("Falha"))
            Api.respostaBalcao = null
            editar(campo,"26")
            verify(!!p.calc)
            p.concluir()
            compare(Api.gravados.length,1)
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
        function test_din01_diferenca_exige_cliente_e_vencimento() {
            const t = abrir("Devolucao", {vendaId:"v"})
            t.parte = "como"
            t.calc = {valor:"10,00", itens:1, partes:[{destino:"cheque", nome:"Cheque nº 028", valor:"30,00"}],
                      chequesDevolvidos:["c1"], precisaResto:false, precisaCliente:true, diferenca:"20,00"}
            t.devolver(false)
            verify(t.erro.includes("cliente"))
            compare(janela.perguntas, 0)
            t.clienteDiferenca = {id:"p1",nome:"Cliente teste"}
            t.devolver(false)
            verify(t.erro.includes("vencimento"))
            const campo = localizar("Vencimento da diferença",t)
            verify(!!campo && campo.visible)
            editar(campo,"09/10/2099")
            t.devolver(false)
            compare(janela.perguntas,1)
            for (const x of ["09/10/2099","20,00","Cliente teste","028"])
                verify(janela.textoConfirmar.includes(x))
        }

        function test_din01_gerente_pode_escolher_outro_cheque() {
            const t = abrir("Devolucao", {vendaId:"v"})
            t.parte = "como"
            t.calc = {valor:"10,00", itens:1, partes:[{destino:"cheque", nome:"Cheque nº 022", valor:"10,00"}],
                      chequesDevolvidos:["c2"], precisaResto:false, carteira:[
                        {id:"c2",numero:"022",valor:"10,00",bomPara:"01/02/2099"},
                        {id:"c1",numero:"021",valor:"10,00",bomPara:"01/01/2099"}]}
            const m = procurar(t,i=>i.checked !== undefined && String(i.text).includes("021"))
            verify(!!m && m.visible && !m.checked)
            m.checked = true
            m.toggled()
            compare(t.entrada().chequesDevolvidos,["c2","c1"])
        }

        function test_din01_confirmar_o_proprio_cheque() {
            const t = abrir("Devolucao", {vendaId:"v"})
            t.calc = {valor:"10,00", itens:1, partes:[{destino:"cheque", nome:"Cheque nº 027", valor:"10,00"}],
                      chequesDevolvidos:["c1"], precisaResto:false}
            t.devolver(false)
            compare(janela.perguntas, 1)
            verify(janela.textoConfirmar.includes("027"))
            compare(Api.gravados.length, 0)
        }

        function test_din01_troca_so_quando_sobra_vale() {
            const t = abrir("Devolucao", {vendaId:"v"})
            t.parte = "como"
            const troca = procurar(t, i => i.text === "Trocar agora" && i.checked !== undefined)
            verify(!!troca)
            const abate = {destino:"crediario", nome:"Abater do crediário", valor:"10,00"}
            t.calc = {valor:"10,00", itens:1, partes:[abate], precisaResto:false}
            verify(!troca.visible, "abater a dívida inteira não gera vale")
            t.calc = {valor:"15,00", itens:1, partes:[abate, {destino:"vale", nome:"Vale-troca", valor:"5,00"}], precisaResto:false}
            verify(troca.visible)
        }

        function test_din07_devolucao_mista() {
            const t=abrir("Devolucao",{vendaId:"mista"})
            const lista=findChild(t,"listaDaDevolucao")
            tryCompare(lista,"count",1)
            tryVerify(()=>!!lista.itemAtIndex(0))
            const campo=findChild(lista.itemAtIndex(0),"parteDaEncomenda")
            verify(!!campo)
            verify(!campo.visible)
            t.mudar("i","quantidade","2")
            tryVerify(()=>campo.visible)
            editar(campo,"1")
            compare(t.entrada().itens[0].daEncomenda,"1")
            t.tudo()
            tryVerify(()=>!campo.visible)
            compare(t.entrada().itens[0].daEncomenda,"")
            t.mudar("i","quantidade","1")
            tryVerify(()=>campo.visible)
            compare(campo.texto,"")
        }
        function test_tel09_reabertura_data() {
            return [{tag:"gravar",gravar:true},{tag:"previa",gravar:false}]
        }
        function test_tel09_reabertura(d) {
            const t=abrir("Devolucao",{vendaId:"reaberta"})
            tryVerify(()=>!!t.venda)
            const anterior=Object.assign({},t.venda.itens[0],{encomendado:"0",pode:"2",devolvido:"1"})
            t.venda=Object.assign({},t.venda,{itens:[anterior]})
            t.mudar("i","quantidade","1")
            t.mudar("i","defeito",true)
            const lista=findChild(t,"listaDaDevolucao")
            const campo=()=>lista.itemAtIndex(0) && findChild(lista.itemAtIndex(0),"parteDaEncomenda")
            tryVerify(()=>!!campo() && !campo().visible)
            const chave=t.chaveDevolucao
            if (d.gravar)
                t.aposDevolver({ok:false,campo:"itens.0.daEncomenda",erro:"Quanto sai da encomenda?"},false)
            else
                t.recalcular()
            compare(t.venda.itens[0].encomendado,"1")
            tryVerify(()=>!!campo() && campo().visible)
            compare(t.chaveDevolucao,chave)
            compare(t.entrada().itens[0].defeito,true)
            compare(t.entrada().itens[0].quantidade,"1")
            editar(campo(),"1")
            tryVerify(()=>t.calc && !t.calc.erro)
            compare(t.entrada().itens[0].daEncomenda,"1")
            verify(!Api.gravados.some(g=>g.cmd==="devolucao_gravar"))
        }
        function test_tel09_ordem_data() {
            return [{tag:"quantidade", tudo:false},{tag:"tudo", tudo:true},{tag:"antes", antes:true}]
        }
        function test_tel09_confere_quantidade_fisica() {
            const t = abrir("Devolucao",{vendaId:"mista"})
            tryVerify(()=>t.venda && t.venda.itens.length===1)
            t.tudo()
            t.mudar("i","defeito",true)
            tryVerify(()=>t.resumoDefeito.includes("2 UN"))
            wait(350)
            t.devolver(false)
            const gravado = Api.gravados.find(g => g.cmd==="devolucao_gravar")
            verify(!!gravado)
            compare(gravado.dados.itensConferidos,[{id:"i",fisica:2000,defeito:true}])
        }
        function test_tel09_ordem(d) {
            const t = abrir("Devolucao",{vendaId:"mista"})
            const lista = findChild(t,"listaDaDevolucao")
            tryVerify(()=>!!lista.itemAtIndex(0))
            if(d.antes) t.tudo()
            t.mudarParte("como")
            const atalho=procurar(findChild(t,"motivosDaDevolucao"),i=>i.text==="Veio com defeito")
            verify(!!atalho)
            waitForRendering(atalho)
            mouseClick(atalho)
            compare(t.entrada().motivo,"Veio com defeito")
            t.mudarParte("pecas")
            waitForRendering(lista)
            if(!d.antes) {
                if(d.tudo) t.tudo()
                else t.mudar("i","quantidade","4")
            }
            compare(t.entrada().itens[0].defeito,true)
            const marca=procurar(lista,i=>i.text==="Com defeito" && i.checked!==undefined)
            tryVerify(()=>!!marca && marca.visible && marca.checked)
            const resumo=findChild(t,"resumoDefeito")
            verify(!!resumo)
            tryVerify(()=>resumo.visible && resumo.text.includes("2 UN"))
            mouseClick(marca)
            compare(t.entrada().itens[0].defeito,false)
            t.tudo()
            compare(t.entrada().itens[0].defeito,false)
            tryVerify(()=>resumo.visible && resumo.text.includes("Nenhuma"))
            t.guardarRascunhoAgora()
            const estado=Api.guardas[Api.guardas.length-1].estado
            const retomada=abrir("Devolucao",{vendaId:"mista",rascunhoRecuperado:{estado:estado}})
            compare(retomada.entrada().itens[0].defeito,false)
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
        function test_inicio_da_linha_da_os_data() {
            return [400, 1280, 1918].map(l => ({tag: String(l), largura: l}))
        }
        function test_inicio_da_linha_da_os(d) {
            const anterior = janela.width, oculto = Tema.oculto
            Tema.oculto = false
            try {
                janela.width = Tema.largura = d.largura
                const os = {id:"os1", numero:"1", caixa:"Caixa A", placa:"ABC1D23", veiculo:"Carro",
                            cliente:"Ana", situacao:"orcamento", nomeSituacao:"Orçamento", previsao:"",
                            defeito:"Ruído", mecanico:"", quando:"25/12/2026", total:"15,00"}
                const t = abrir("Ordens", {itens:[os, Object.assign({}, os, {id:"os2", numero:"123456"})]})
                const lista = findChild(t, "listaDeOrdens")
                tryVerify(() => !!lista.itemAtIndex(0) && !!lista.itemAtIndex(1))
                verify(waitForPolish(janela, 20000))
                for (let i = 0; i < 2; i++) {
                    const linha = lista.itemAtIndex(i)
                    const numero = procurar(linha, c => c.text === t.itens[i].numero)
                    const caixa = procurar(linha, c => c.text === os.caixa)
                    const placa = procurar(linha, c => c.text === os.placa + " · " + os.defeito)
                    const total = procurar(linha, c => c.visible && c.text === "R$ 15,00")
                    verify(!!numero && !!caixa && !!placa && !!total)
                    for (const c of [numero, caixa]) {
                        verify(c.visible)
                        compare(c.effectiveHorizontalAlignment, Text.AlignLeft)
                        compare(c.mapToItem(linha, 0, 0).x, linha.folgaDaLinha)
                    }
                    verify(numero.width >= numero.implicitWidth)
                    const fim = numero.mapToItem(linha, numero.width, 0).x
                    const inicio = placa.parent.mapToItem(linha, 0, 0).x
                    verify(inicio >= fim, "a placa não cobre o número")
                    // R3 no quadro da Oficina: a mesma folga de LinhaBase, uma coluna fixa e o vão da próxima.
                    compare(inicio, linha.folgaDaLinha + (Tema.estreito ? Tema.medida.linhaDupla : 2 * Tema.medida.seta)
                            + Tema.medida.vaoLinha, "a coluna do número não estica")
                    compare(total.effectiveHorizontalAlignment, Text.AlignRight)
                }
            } finally {
                Tema.oculto = oculto
                janela.width = Tema.largura = anterior
            }
        }
        function test_etiquetas() {
            const t = abrir("Etiquetas", {produtoId:"p"})
            compare(t.itens.length, 1)
            verify(!t.alterado)
            t.comLoja = !t.comLoja
            t.guardarRascunhoAgora()
            compare(Api.guardas.length,1)
            t.comLoja = !t.comLoja
            seta(false)
            compare(Api.concluidos,["auto"])
        }
        function test_tel25_trocar_periodo_no_painel() {
            let pedidos=[]
            Api.consultaPainel=(cmd,dias)=>{
                pedidos.push(cmd+"-"+dias)
                return {ok:true,dados:{itens:[],resultados:false,totalComCliente:"0,00",clientes:0,
                                       novos:0,ticket:"0,00",notas:0,fornecedores:0}}
            }
            try {
                const t=abrir("Painel",{secao:"clientes"})
                const periodos=procurar(t,i=>Array.isArray(i.modelo) && i.modelo.some(m=>m.id==="365"))
                verify(!!periodos)
                periodos.escolhido("90")
                tryVerify(()=>pedidos[pedidos.length-1]==="painel_clientes-90")
                t.escolherSecao("fornecedores")
                tryVerify(()=>pedidos[pedidos.length-1]==="painel_fornecedores-90")
                periodos.escolhido("365")
                tryVerify(()=>pedidos[pedidos.length-1]==="painel_fornecedores-365")
                t.escolherSecao("clientes")
                tryVerify(()=>pedidos[pedidos.length-1]==="painel_clientes-365")
            } finally {
                Api.consultaPainel=null
            }
        }
        function test_tel25_paineis_data() {
            return [{tag:"Clientes",papel:"cliente",pode:true},
                    {tag:"Fornecedores",papel:"fornecedor",pode:true},
                    {tag:"Fornecedores sem custos",papel:"fornecedor",pode:false}]
        }
        function test_tel25_paineis(d) {
            const cliente=d.papel==="cliente"
            const nome=cliente?"Clientes":"Fornecedores"
            const comp=Qt.createComponent("rustinho/Secao"+nome+".qml")
            compare(comp.status,Component.Ready,comp.errorString())
            let pedidos=[]
            Api.leiturasDaLista=[]
            Api.abertasDaLista=[]
            Api.consultaPainel=(cmd,dias)=>{
                pedidos.push([cmd,dias])
                if (dias===60) return {ok:false,erro:"Indisponível"}
                const itens=dias===90?[]:[{clienteId:"cl",fornecedorId:"fo",posicao:"1",nome:"Exemplo",cidade:"Cidade",
                                         compras:2,notas:2,pecas:3,parte:0.5,percentual:"50%",ultima:"ontem",
                                         total:"17,30",ticket:"8,65",deve:"",vencido:false}]
                return {ok:true,dados:{itens:itens,resultados:d.pode,total:"17,30",totalComCliente:"17,30",
                                       clientes:1,novos:1,ticket:"8,65",notas:2,fornecedores:1}}
            }
            try {
                const t=createTemporaryObject(comp,janela.contentItem,{width:1100,height:700})
                verify(!!t)
                const lista=findChild(t,"listaDe"+nome+"DoPainel")
                tryVerify(()=>!!lista.itemAtIndex(0))
                const linha=lista.itemAtIndex(0)
                const texto=s=>procurar(linha,i=>i.text===s)
                tryVerify(()=>!!texto("Exemplo"))
                compare(!!texto("R$ 17,30"),d.pode)
                if (!cliente)
                    verify(!!texto("50% das compras"))
                janela.requestActivate()
                tryVerify(()=>janela.active)
                mouseClick(texto("Exemplo"))
                tryCompare(Api.abertasDaLista,"length",1,1000)
                compare(Api.abertasDaLista[0],{tela:"TelaPessoa",props:{pessoaId:cliente?"cl":"fo",papel:d.papel}})
                t.dias=60
                compare(t.dados,null,"falha não deve conservar o resultado do período anterior")
                t.dias=90
                compare(lista.count,0)
                const cmd=cliente?"painel_clientes":"painel_fornecedores"
                compare(pedidos,[[cmd,30],[cmd,60],[cmd,90]])
            } finally {
                Api.consultaPainel=null
                Api.leiturasDaLista=null
                Api.abertasDaLista=[]
            }
        }
        function test_tel25_periodos_data() {
            return [{tag:"Fluxo",opcao:"semana",outra:"quinzena"},{tag:"Comissoes",opcao:"quinzena",outra:"semana"}]
        }
        function test_tel25_periodos(d) {
            const comp=Qt.createComponent("rustinho/Secao"+d.tag+".qml")
            compare(comp.status,Component.Ready,comp.errorString())
            const t=createTemporaryObject(comp,janela.contentItem,{width:950,height:680})
            verify(!!t)
            const p=findChild(t,"periodoFinanceiro")
            verify(!!p,"período comum às duas seções")
            compare(t.periodo,"mes")
            const h=new Date(2028,2,2,12)
            compare(p.datas("mes",h),["01/03/2028","02/03/2028"])
            compare(p.datas("passado",h),["01/02/2028","29/02/2028"])
            compare(p.datas("passado",new Date(2028,0,2)),["01/12/2027","31/12/2027"])
            compare(p.datas(d.opcao,h),[d.tag==="Fluxo"?"25/02/2028":"01/03/2028","02/03/2028"])
            if (d.tag==="Comissoes") {
                compare(p.datas("quinzena",new Date(2028,2,15))[0],"01/03/2028")
                compare(p.datas("quinzena",new Date(2028,2,16))[0],"16/03/2028")
            }
            p.usar(d.opcao)
            compare(t.periodo,d.opcao)
            compare([p.inicio.texto,p.fim.texto],p.datas(d.opcao))
            p.inicio.texto="01/01/2025"
            p.fim.texto="02/01/2025"
            compare(p.datas(""),["01/01/2025","02/01/2025"])
            compare(p.datas(d.outra),["01/01/2025","02/01/2025"])
        }
        function test_tel25_desfazer_lote_data() {
            return [{tag:"um caixa",varios:false},{tag:"vários caixas",varios:true}]
        }
        function test_tel25_desfazer_lote(d) {
            janela.seguraManter=true
            Api.loteConfirmado=null
            try {
                const t=abrir("PendenciasXml")
                const itens=[{acao:"criar"},{acao:"ligar"},{acao:"descartar"}]
                for (const falha of [{ok:false,erro:"Indisponível"},{ok:true,dados:null},{ok:true,dados:[]},
                        {ok:true,dados:{itens:itens}},{ok:true,dados:{desativarCriadas:false,itens:[]}}]) {
                    Api.itensParaDesfazer=falha
                    janela.avisos=[]
                    t.desfazer("L")
                    compare(janela.perguntasManter,0,"não oferecer desfazer sem consultar os itens")
                    compare(janela.tipoDoAviso,"erro")
                    compare(janela.avisos.length,1)
                }
                Api.itensParaDesfazer={ok:true,dados:{itens:itens,desativarCriadas:d.varios}}
                t.desfazer("L")
                compare(janela.perguntasManter,1)
                compare(janela.titulo,"Desfazer este lote?")
                verify(janela.mensagem.includes(d.varios?"desativada":"apagada"))
                verify(janela.mensagem.includes("1 ligação volta"))
                verify(janela.mensagem.includes("3 itens voltam"))
                verify(janela.mensagem.includes("descartados"))
                verify(!!janela.aoManter)
                compare(Api.loteConfirmado,null)
                janela.aoManter()
                compare(Api.loteConfirmado,{lote:"L",desativarCriadas:d.varios})
            } finally {
                Api.loteConfirmado=null
                Api.itensParaDesfazer=null
            }
        }
        function test_tel25_aviso_da_impressao_data() {
            return [{tag:"Vender",tipo:"venda"},{tag:"Receber",tipo:"recibo"},{tag:"Trocas",tipo:"devolucao"}]
        }
        function test_tel25_aviso_da_impressao(d) {
            const t=abrir(d.tag)
            janela.avisos=[]
            Api.impressoes=[]
            for (const r of [null,{ok:true,dados:{impresso:false}},{ok:false,erro:"Indisponível"},{ok:true,dados:{impresso:true}}]) {
                Api.respostaImpressao=r
                t.imprimir(d.tipo,"registro")
            }
            compare(Api.impressoes.length,4)
            for (const pedido of Api.impressoes)
                compare(pedido,[d.tipo,"registro"])
            compare(janela.avisos,["Indisponível","Enviado para a impressora."])
            compare(typeof ServicosDaTela.avisarImpressao,"function")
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
        function test_din08_escolher_linha_para_entregar() {
            Api.calcularCarrinho=true
            const t=pilha.push("rustinho/TelaVender.qml",{},StackView.Immediate)
            t.encomendaCarregada="sem-peca"
            t.carrinho=[{produtoId:"a",quantidade:"1"},{produtoId:"b",quantidade:"2"}]
            t.recalcular()
            const lista=findChild(t,"linhaDaEncomenda")
            verify(!!lista && lista.visible)
            compare(lista.modelo.length,4)
            verify(!!procurar(t,i=>i.visible && String(i.text).includes("continuará aberta")))
            lista.indice=3
            lista.escolhido()
            compare(t.entrada().linhaEncomenda,1)
            const r=t.coletarRetrato()
            t.removerItem(0)
            verify(t.entrada().linhaEncomenda == null)
            t.restaurarRetrato(r)
            compare(t.entrada().linhaEncomenda,1)
            lista.indice=1
            lista.escolhido()
            compare(t.entrada().linhaEncomenda,-1)
            Api.calcularCarrinho=false
            pilha.pop(StackView.Immediate)
        }
        function test_pec05_venda_codigo_repetido_de_um_digito() {
            const t=pilha.push("rustinho/TelaVender.qml",{},StackView.Immediate)
            const busca=procurar(t,i=>i.camera && i.icone==="busca" && i.texto!==undefined)
            verify(!!busca)
            editar(busca,"7")
            t.confirmarBusca()
            compare(t.resultados.map(p=>p.id),["a","b"])
            compare(t.carrinho.length,0)
            compare(findChild(t,"listaDeResultados").count,2)
            Api.idsDoLeitor=["b","c"]
            t.confirmarBusca()
            compare(t.carrinho.length,0)
            compare(t.resultados.map(p=>p.id),["b","c"])
            Api.idsDoLeitor=["a","b"]
            t.limparBusca()
            pilha.pop(StackView.Immediate)
        }
        function test_din08_abrir_venda_por_cada_pedido() {
            Api.calcularCarrinho=true
            for (const pelaOs of [true,false]) {
                const t=pilha.push("rustinho/TelaVender.qml",pelaOs ? {osId:"os-so"} : {encomendaId:"enc-so"},StackView.Immediate)
                const campo=findChild(t,"pedidoPrimeiro")
                tryVerify(()=>!!campo && campo.visible)
                verify(campo.modelo.some(x=>x.includes(pelaOs?"3":"2")))
                campo.indice=2
                campo.escolhido()
                const dados=t.entrada()
                compare(dados.pedidoPrimeiro,pelaOs?"encomenda":"os")
                compare(dados.osId,"os-so")
                compare(dados.encomendaId,"enc-so")
                pilha.pop(StackView.Immediate)
            }
        }
        function test_din08_pedido_em_disputa() {
            Api.calcularCarrinho=true
            const t=pilha.push("rustinho/TelaVender.qml",{},StackView.Immediate)
            t.osCarregada="juntos"
            t.encomendaCarregada="pedido"
            t.carrinho=[{produtoId:"a",quantidade:"1"}]
            t.recalcular()
            const campo=findChild(t,"pedidoPrimeiro")
            verify(!!campo && campo.visible)
            compare(t.entrada().pedidoPrimeiro,"")
            campo.indice=1
            campo.escolhido()
            compare(t.entrada().pedidoPrimeiro,"os")
            campo.indice=2
            campo.escolhido()
            compare(t.entrada().pedidoPrimeiro,"encomenda")
            const r=t.coletarRetrato()
            t.limparCamposVenda()
            t.restaurarRetrato(r)
            compare(t.entrada().pedidoPrimeiro,"encomenda")
            t.removerItem(0)
            compare(t.entrada().pedidoPrimeiro,"")
            pilha.pop(StackView.Immediate)
        }
        function test_din08_confirmar_entrega_fisica(){
            Api.calcularCarrinho=true
            Api.caixaVenda=true
            const t=pilha.push("rustinho/TelaVender.qml",{osId:"maior"},StackView.Immediate)
            tryCompare(t,"osCarregada","maior")
            verify(t.caixaAberto)
            janela.perguntas=0
            t.abrirReceber()
            compare(janela.perguntas,1)
            verify(janela.textoConfirmar.includes("3 peças"))
            verify(!t.entrada().entregaConfirmada)
            pilha.pop(StackView.Immediate)
        }
        function test_din08_encerra_so_depois_de_conferir(){
            Api.ordemTeste={situacao:"pronta",podeEncerrar:true}
            const t=abrir("Ordem",{osId:"o"})
            const b=procurar(t,i=>i.visible && i.text==="Conferir e encerrar")
            verify(!!b && b.enabled)
            janela.perguntas=0
            b.click()
            compare(janela.perguntas,1)
        }
        function test_din08_os_encomenda_paga() {
            Api.ordemTeste={situacao:"pronta",encomendasPagas:[{id:"enc",numero:12,quantidade:"2",descricao:"Filtro"}]}
            const t=abrir("Ordem",{osId:"o"})
            const aviso=findChild(t,"jaPagaNaOrdem")
            verify(!!aviso && aviso.visible)
            verify(aviso.text.includes("12") && aviso.text.includes("Filtro") && aviso.text.includes("paga"))
            verify(!procurar(t,i=>i.visible && i.enabled && i.text==="Entregar e receber"))
        }
        function test_din08_desconto_visivel_da_entrega() {
            Api.calcularCarrinho=true
            const t=pilha.push("rustinho/TelaVender.qml",{osId:"parcial"},StackView.Immediate)
            tryCompare(t,"osCarregada","parcial")
            const campo=procurar(t,i=>i.rotulo==="Desconto na venda")
            verify(!!campo)
            compare(campo.texto,"3,00")
            t.mudarItem(0,"quantidade","2")
            compare(campo.texto,"6,00")
            const estado=t.coletarRetrato()
            t.limparCamposVenda()
            t.restaurarRetrato(estado)
            compare(campo.texto,"6,00")
            t.mudarItem(0,"quantidade","1")
            compare(campo.texto,"3,00")
            editar(campo,"1,00")
            t.recalcular()
            compare(t.entrada().desconto,"1,00")
            Api.calcularCarrinho=false
            pilha.pop(StackView.Immediate)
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
            passar(900)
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
            passar(900)
            console.log("REV original: guardas=" + Api.guardas.length + " concluidos=" + JSON.stringify(Api.concluidos))
            compare(Api.concluidos, ["auto"], "voltou ao original: o rascunho sai")
            compare(Api.guardas.length, 1)
        }

        // A pausa que guarda, em cada tela: sai só depois de 600 ms sem mexer, uma vez, e com o que ficou escrito por último.
        // As horas são as de verdade: o computador ocupado só atrasa a gravação, nunca a adianta.
        function test_pausa_que_guarda_data() {
            return [{tag:"receber", campo:() => { rev_abrirDivida(); return localizar("Do que é", pagina.item.Overlay.overlay) }},
                    {tag:"peca", campo:() => { Api.tipo = "produto"; abrir("Peca", {produtoId:"p"}); return campo("Nome da peça") }},
                    {tag:"pessoa", campo:() => { abrir("Pessoa", {pessoaId:"cliente", papel:"cliente"}); return campo("Nome") }},
                    {tag:"ordem", campo:() => { abrir("Ordem", {osId:"o"}); return campo("Cliente (cadastrado)") }},
                    {tag:"compra", campo:() => { abrir("Compra", {compraId:"n"}).parte = "nota"; return campo("Frete pago à parte") }}]
        }
        function test_pausa_que_guarda(d) {
            const c = d.campo()
            verify(!!c)
            passar(700)
            compare(Api.guardas.length, 0, "abrir não guarda")
            const teclas = []
            for (const texto of ["1", "12", "123"]) {
                editar(c, texto)
                teclas.push(Date.now())
                passar(200)
            }
            passar(1400)
            const horas = Api.horaDaGuarda
            verify(horas.length > 0, "a pausa não guardou")
            // Cada gravação vem 600 ms depois da última tecla antes dela (o Qt pode adiantar o relógio em até 50 ms).
            const daTecla = horas.map(h => teclas.filter(x => x <= h).pop())
            for (let i = 0; i < horas.length; ++i)
                verify(horas[i] - daTecla[i] >= 540, "guardou " + (horas[i] - daTecla[i]) + " ms depois da tecla")
            compare(daTecla.filter((x, i) => daTecla.indexOf(x) !== i), [], "a mesma pausa guardou duas vezes")
            compare(daTecla[daTecla.length - 1], teclas[2], "a última tecla ficou sem guardar")
            verify(JSON.stringify(Api.guardas[Api.guardas.length - 1].estado).indexOf('"123"') >= 0, "guardou outro texto")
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
            passar(700)
            compare(Api.guardas.length, 1, "a pausa guardou")
            return t
        }
        function r2_pagamento() {
            const t = abrir("Receber")
            t.abrirCliente("c")
            t.abrirPagamento()
            tryVerify(() => t.coletarRetrato().pagarAberto)
            passar(700)
            editar(localizar("Desconto", t.Overlay.overlay), "1,00")
            passar(700)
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
            passar(900)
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
            passar(900)
            // durante a guia: F11/troca de usuário (guardarRascunhosDaPilha chama guardarRascunhoAgora de cada tela)
            // guardam o que estava na janelinha, sem retirar nada
            verify(t.guardarRascunhoAgora())
            compare(Api.guardas.length, n + 1)
            const g = Api.guardas[Api.guardas.length - 1]
            verify(d.tipo === "divida" ? g.estado.lancarAberto && g.estado.lancar.descricao === "Freio"
                                       : g.estado.pagarAberto && g.estado.pagar.desconto === "1,00", JSON.stringify(g.estado))
            janela.voltaDaGuia(true)
            tryVerify(() => p.opened)
            passar(900)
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
            passar(900)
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
                t.marcar("p", true); passar(700)
                t.abrirPagamento(); tryVerify(() => t.coletarRetrato().pagarAberto); passar(700)
                editar(localizar("Desconto", t.Overlay.overlay), "1,00"); passar(700)
                compare(r3_ultimo().pagar.desconto, "1,00")
                editar(localizar("Desconto", t.Overlay.overlay), "")
            } else if (d.tag === "desmarca-abre-pagamento-fecha") {
                t.marcar("p", true); passar(700)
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
            passar(900)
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
                t.abrirPagamento(); tryVerify(() => t.coletarRetrato().pagarAberto); passar(700)
                editar(localizar("Desconto", t.Overlay.overlay), "1,00")
            }
            passar(700)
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
            if (d.cliente === false) {
                // Sem o cliente escolhido não há dívida: nada se grava, e o que foi escrito continua.
                compare([p.erro, p.opened, Api.concluidos.length], ["Escolha o cliente na lista.", true, 0])
                return
            }
            tryVerify(() => !p.opened)
            passar(900)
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
            passar(900)
            compare(Api.concluidos, ["auto"], "a pessoa desfez tudo: o rascunho sai")
            verify(p.opened)
            compare(p.chave, chave, "a chave não se apaga com a janelinha aberta")
        }
        function test_r2_abrir_e_fechar_sem_mexer_mantem_o_retrato_vazio() {
            const t = abrir("Receber")
            t.abrirCliente("c")
            t.marcar("p", true)
            passar(700)
            t.marcar("p", false)
            passar(700)
            compare(Api.guardas.length, 2, "2.3.B: o retrato vazio se guarda")
            t.abrirPagamento()
            tryVerify(() => t.coletarRetrato().pagarAberto)
            passar(700)
            voltarDoPopup(t)
            compare(janela.perguntas, 0)
            passar(900)
            compare(Api.concluidos, [], "abrir e fechar sem mexer não apaga")
            compare(t.rascunhoId, "auto")
        }
        function test_r2_descartar_pagamento() {
            const t = r2_pagamento()
            voltarDoPopup(t)
            compare(janela.perguntas, 1)
            janela.descartar()
            passar(900)
            compare(Api.concluidos, ["auto"], "o Descartar retira")
            compare(Api.guardas.length, 1)
        }

        function walk(i, f) { f(i); for (const c of i.children) walk(c, f) }
        function localizar(nome, raiz) {
            if (!raiz && campoDaFicha(nome)) return campoDaFicha(nome)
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
                    "campoLucroTabela","campoLucroServico","Vale por","Multa (uma vez)","Juros ao mês","Tolerância",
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
            Api.acompanhaTeste=!["% sobre o custo","Preço de revenda"].includes(d.nome)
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
        function test_mor10_ajuste_sem_porcentagem() {
            const t=abrir("Etiquetas",{produtoId:"p"})
            for(const nome of ["Para baixo","Para a direita"]) {
                const c=campo(nome)
                for (const erro of ["10%","R$ 1","1,2,3","1mm","-"]) {
                    editar(c,erro)
                    compare(t.total,0)
                    verify(t.acerto.includes("mm"))
                    compare(t.retratoDaLista()[nome==="Para baixo"?"ajusteY":"ajusteX"],erro)
                }
                editar(c,"-1,5")
                compare(t.total,1)
                compare(t.decimos(c.texto),-15)
                editar(c,"")
                compare(t.total,1)
            }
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
        function test_convite_versao() {
            const t=abrir("Juntar")
            tryCompare(t,"codigo","TESTE")
            function texto(parte) {
                return !!procurar(t,i=>i.visible && typeof i.text==="string" && i.text.includes(parte))
            }
            verify(texto("mesma versão do Rustinho"),"requisito de versão")
            verify(!texto("ou mais novo"))
            verify(texto("Configurações › Simultaneidade › Caixas"),"local da aprovação")
            verify(texto("Gerar convite"),"ação do gerente")
        }
        function test_recusa_config_data() {
            return [{tag:"nome da loja",chave:"loja"},{tag:"nome deste computador",chave:"caixa"}]
        }
        function test_recusa_config(d) {
            janela.requestActivate()
            tryVerify(()=>janela.active)
            const t=abrir("Configuracoes")
            const alvo=t.campoChamado(d.chave)[0]
            const altura=janela.height
            let entregas=0, movimentos=0
            function gravar() {
                function terminou(ok,cancelou,erro) {
                    verify(!ok && !cancelou)
                    compare(erro,"")
                    entregas++
                }
                if(d.chave==="caixa") t.salvarComputador(terminou)
                else t.salvar(true,terminou)
            }
            try {
                Api.recusaConfig={ok:false,campo:d.chave,erro:"Confira o nome"}
                compare(janela.rolarAteItem,null)
                gravar()
                compare(alvo.erro,"Confira o nome")
                compare(entregas,1)
                janela.rolarAteItem=(area,item,folga,terminar)=>{
                    verify(!!area)
                    compare(item,alvo)
                    compare(folga,24)
                    movimentos++
                    terminar()
                }
                gravar()
                compare(movimentos,1)
                compare(entregas,2)
                janela.height=540
                janela.rolarAteItem=janela.rolarDaJanela
                let area=alvo.parent
                while (area && area.contentY===undefined) area=area.parent
                tryVerify(()=>area && area.height<janela.height && area.contentHeight>area.height)
                const outro=t.campoChamado(d.chave==="loja" ? "caixa" : "loja")[0]
                outro.entrada.forceActiveFocus()
                tryVerify(()=>outro.entrada.activeFocus)
                area.contentY=area.contentHeight-area.height
                verify(!alvo.entrada.activeFocus,"o campo já tinha o foco")
                verify(alvo.mapToItem(area,0,0).y+alvo.height<0,"o campo ainda estava à vista")
                gravar()
                compare(entregas,3)
                tryVerify(()=>!movimento.ativo && alvo.entrada.activeFocus)
                const y=alvo.mapToItem(area,0,0).y
                verify(y>=0 && y+alvo.height<=area.height,"rótulo, entrada e mensagem à vista")
            } finally {
                movimento.cancelar(true)
                janela.height=altura
                Api.recusaConfig=null
                janela.rolarAteItem=null
            }
        }
        function test_caixas_salva_loja() {
            const t=abrir("Configuracoes")
            editar(campo("Nome da loja"),"Loja Nova")
            t.secao="caixas"
            const sync=findChild(t,"syncLigado")
            sync.click()
            t.salvar()
            compare(Api.cfg.loja,"Loja Nova","a gravação da loja")
            compare(t.alterado,true,"os Caixas são outra gravação")
        }

        function test_linhas_data() {
            const campos={
                aplicacoes:["montadora","modelo","motor","anoInicio","anoFim","observacao"],
                equivalentes:["marca","codigo"],veiculos:["placa","descricao"]}
            const rows=[]
            for (const lista in campos) for (const campo of campos[lista]) rows.push({tag:lista+"-"+campo,lista:lista,campo:campo})
            return rows
        }
        function test_mor15_depois_da_animacao_data() { return [{tag:"Pessoa"},{tag:"Peca"}] }
        function test_mor15_depois_da_animacao(d) {
            janela.requestActivate()
            tryVerify(()=>janela.active)
            Api.tipo="produto"
            const altura=janela.height
            const modo=Tema.modoMovimento
            try {
                janela.height=510
                Tema.modoMovimento="desligado"
                janela.rolarAteItem=janela.rolarDaJanela
                verify(ServicosDaTela.temRolagemPorItem)
                const pessoa=d.tag==="Pessoa"
                const t=abrir(d.tag,pessoa ? {pessoaId:"cliente",papel:"cliente"} : {produtoId:"p"})
                const alvo=campo(pessoa ? "Nome" : "Nome da peça")
                let area=alvo.parent
                while (area && area.contentY===undefined) area=area.parent
                verify(!!area && area.contentHeight>area.height)
                area.contentY=area.contentHeight-area.height
                t.forceActiveFocus()
                verify(!alvo.entrada.activeFocus && alvo.mapToItem(area,0,0).y<0)
                t.mostrarErro("nome","Confira o nome")
                verify(movimento.ativo)
                verify(!alvo.entrada.activeFocus,"O foco chegou antes de terminar a rolagem")
                tryVerify(()=>!movimento.ativo && alvo.entrada.activeFocus)
                const y=alvo.entrada.mapToItem(area,0,0).y
                verify(y>=0 && y+alvo.entrada.height<=area.height)
            } finally {
                movimento.cancelar(true)
                janela.rolarAteItem=null
                janela.height=altura
                Tema.modoMovimento=modo
            }
        }
        function test_mor15_foco_da_ficha_data() {
            return [{tag:"pessoa",campo:"email",rotulo:"E-mail"},
                    {tag:"peca",campo:"codigoOriginal",rotulo:"Código original / fabricante"},
                    {tag:"aplicacao",dica:"Montadora"},{tag:"equivalente",dica:"Marca (ex.: SKF)"}]
        }
        function test_mor15_foco_da_ficha(d) {
            janela.requestActivate()
            tryVerify(()=>janela.active)
            Api.tipo="produto"
            const t=d.tag==="pessoa" ? abrir("Pessoa",{pessoaId:"cliente",papel:"cliente"})
                                     : abrir("Peca",{produtoId:"p"})
            if (d.campo) t.mostrarErro(d.campo,"Confira o campo")
            else if (d.tag==="aplicacao") t.adicionarAplicacao()
            else t.adicionarEquivalente()
            const alvo=d.campo ? campo(d.rotulo) : procurar(t, i=>i.dica===d.dica && !!i.entrada)
            verify(!!alvo)
            tryVerify(()=>alvo.entrada.activeFocus)
            if (d.campo) compare(alvo.erro,"Confira o campo")
            tryVerify(()=>{
                const pos=alvo.entrada.mapToItem(t,0,0)
                return pos.y>=0 && pos.y+alvo.entrada.height<=t.height
            })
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
            const t=abrir("Etiquetas",{produtoId:"p"}),antes=t[d.c]
            compare(t.itens.length,1)
            verify(!t.alterado)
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
            const c=procurar(t,i=>i.corretor==="devolucao_gravar" && i.texto!==undefined && Array.isArray(i.sugestoes))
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
        // Sem a janela ativa a tecla se perde; o menu do botão direito a deixa inativa por um instante.
        function comTeclado() {
            janela.requestActivate()
            tryCompare(janela, "active", true)
        }
        // Rodada r150: o campo do nome é refeito pelo `nomeDe`, e tirar o espaço do fim apagava a tecla.
        function test_xml_nome_com_espaco() {
            Api.pendenciaTeste = {pendenciaId:"i", nomeProposto:"FILTRO DE AR", noXml:"FILTRO DE AR"}
            const t = abrir("PendenciasXml")
            tryCompare(t, "estado", "pronto")
            t.irPara("novas")
            tryVerify(() => !!findChild(t, "nomeLinha0"))
            comTeclado()
            tryCompare(findChild(t, "caixaLinha0"), "activeFocus", true)  // a tela ainda ia levar o foco à primeira linha
            const c = findChild(t, "nomeLinha0")
            // Teclas de verdade, no fim do nome: `c.text = …` desfaria a ligação do campo.
            const tecla = k => {
                c.forceActiveFocus()
                tryCompare(c, "activeFocus", true)
                c.cursorPosition = c.length
                keyClick(k)
            }
            const teclar = letra => tecla(letra === " " ? Qt.Key_Space : letra)
            const apagar = () => tecla(Qt.Key_Backspace)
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
        // O menu do botão direito (Qt 6.9 ou mais novo) tira o foco do campo antes de mexer no texto: o que mudou por
        // ele também é trabalho da pessoa. Sem o menu, a mesma ação é feita com o campo sem foco.
        function copiar(texto) {
            const aux = createTemporaryQmlObject("import QtQuick; TextInput {}", pagina)
            aux.text = texto
            aux.selectAll()
            aux.copy()
        }
        function doMenu(c, acao) {
            const nomes = {paste:/^(Paste|Colar)$/i, cut:/^(Cut|Recortar)$/i, remove:/^(Delete|Apagar|Excluir)$/i,
                           undo:/^(Undo|Desfazer)$/i, redo:/^(Redo|Refazer)$/i}
            const doQt = c.ContextMenu
            if (!doQt) {
                const de = c.selectionStart, ate = c.selectionEnd
                createTemporaryQmlObject("import QtQuick; TextInput {}", janela.contentItem).forceActiveFocus()
                compare(c.activeFocus, false)
                c.select(de, ate)
                if (acao === "remove")
                    c.remove(de, ate)
                else
                    c[acao]()
                return
            }
            mouseClick(c, Math.min(c.width - 4, 250), Math.min(c.height / 2, 20), Qt.RightButton)
            const m = doQt.menu
            tryVerify(() => m.opened)
            tryCompare(c, "activeFocus", false)
            let item = null
            for (let i = 0; i < m.count; ++i)
                if (m.itemAt(i) && nomes[acao].test((m.itemAt(i).text || "").replace("&", "")))
                    item = m.itemAt(i)
            verify(!!item && item.enabled, "o menu oferece " + acao)
            mouseClick(item)
            tryVerify(() => !m.visible)
        }
        function test_xml_nome_pelo_menu_data() {
            return [{tag:"colar", acao:"paste", antes:"FILTRO", depois:"FILTRO DE AR"},
                    {tag:"recortar", acao:"cut", antes:"FILTRO DE AR", depois:"FILTRO"},
                    {tag:"apagar", acao:"remove", antes:"FILTRO DE AR", depois:"FILTRO"}]
        }
        function test_xml_nome_pelo_menu(d) {
            Api.pendenciaTeste = {pendenciaId:"i", nomeProposto:d.antes, noXml:d.antes}
            const t = abrir("PendenciasXml")
            tryCompare(t, "estado", "pronto")
            t.irPara("novas")
            tryVerify(() => !!findChild(t, "nomeLinha0"))
            comTeclado()
            tryCompare(findChild(t, "caixaLinha0"), "activeFocus", true)  // a tela ainda ia levar o foco à primeira linha
            const c = findChild(t, "nomeLinha0")
            copiar(" DE AR")
            c.forceActiveFocus()
            tryCompare(c, "activeFocus", true)
            c.cursorPosition = c.length
            if (d.acao !== "paste")
                c.select(6, 12)
            doMenu(c, d.acao)
            compare(c.text, d.depois)
            compare(t.nomes, {i:d.depois}, "o nome da tela é o nome guardado")
            compare(t.contagemNovas().mudados, 1)
            t.alternar("i"); t.alternar("i")
            compare(c.text, d.depois, "desmarcar e marcar a linha não desfaz o nome")
            t.guardarRascunhoAgora()
            compare(Api.guardas[Api.guardas.length - 1].estado.nomes, {i:d.depois})
            t.cadastrar()
            compare(janela.lote.dados.nomes, {i:d.depois}, "e é ele que vai para o cadastro")
            t.estado = "pronto"
            doMenu(c, "undo")
            compare(c.text, d.antes)
            compare(t.nomes, {}, "desfazer pelo menu tira o nome das decisões")
            doMenu(c, "redo")
            compare(t.nomes, {i:d.depois})
        }
        // No Qt 6.8.3 (o dos pacotes), a mesma chave que sai e volta muitas vezes num objeto derruba o programa.
        function test_xml_decisoes_muitas_vezes_data() {
            return ["marcar","nome","descartar","ligar"].map(n => ({tag:n}))
        }
        function test_xml_decisoes_muitas_vezes(d) {
            const t = abrir("PendenciasXml")
            const ids = Array.from({length:60}, (_, i) => "p" + i)
            const info = {}
            for (const id of ids)
                info[id] = {nomeProposto:"PECA " + id, noXml:"PECA " + id}
            t.infoNovas = info
            t.ordemNovas = ids
            const fazer = {
                "marcar": id => { t.alternar(id); compare(t.marcada(id), false); t.alternar(id); compare(t.marcada(id), true) },
                "nome": id => { t.mudarNome(id, "OUTRA " + id); compare(t.nomeDe(id), "OUTRA " + id)
                                t.mudarNome(id, info[id].nomeProposto); compare(t.nomes, {}) },
                "descartar": id => { t.descartar(id); verify(t.descartes[id]); t.voltarAtras(id); compare(t.descartes, {}) },
                "ligar": id => { t.ligar(id, "peca"); compare(t.ligacoes[id].produtoId, "peca"); t.voltarAtras(id); compare(t.ligacoes, {}) }
            }[d.tag]
            for (const id of ids)
                fazer(id)
            for (let i = 0; i < 200; ++i)
                fazer("p50")
        }
        // O campo troca o espaço especial do XML por um comum ao mostrar: isso não é a pessoa mudando o nome.
        function test_xml_nome_so_mostrado() {
            Api.pendenciaTeste = {pendenciaId:"i", nomeProposto:"FILTRO\u00a0DE AR", noXml:"FILTRO\u00a0DE AR"}
            const t = abrir("PendenciasXml")
            tryCompare(t, "estado", "pronto")
            t.irPara("novas")
            tryVerify(() => !!findChild(t, "nomeLinha0"))
            compare(findChild(t, "nomeLinha0").text, "FILTRO DE AR")
            compare(t.nomes, {})
            t.guardarRascunhoAgora()
            compare(Api.guardas.length, 0)
        }
        function test_area_de_texto_pelo_menu() {
            const t = abrir("Ordem", {osId:"o"})
            const area = localizar("Ex.: barulho ao frear, luz da injeção acesa")
            verify(!!area)
            area.texto = "Barulho"
            passar(700)
            compare(t.alterado, false, "o que a tela preenche não é trabalho da pessoa")
            compare(Api.guardas.length, 0)
            const c = area.entrada
            comTeclado()
            copiar(" ao frear")
            c.forceActiveFocus()
            tryCompare(c, "activeFocus", true)
            c.cursorPosition = c.length
            area.erro = "Escreva o defeito."
            doMenu(c, "paste")
            compare(area.texto, "Barulho ao frear")
            compare(area.erro, "", "o aviso sai quando a pessoa escreve")
            compare(t.alterado, true, "colar pelo menu é trabalho da pessoa")
            t.guardarRascunhoAgora()
            compare(Api.guardas.length, 1)
            verify(JSON.stringify(Api.guardas[0].estado).indexOf("Barulho ao frear") > 0)
            // O campo já mexido e sem foco: a ficha que a tela lê de novo entra calada.
            let avisos = 0
            const contar = () => ++avisos
            area.editado.connect(contar)
            createTemporaryQmlObject("import QtQuick; TextInput {}", janela.contentItem).forceActiveFocus()
            compare(c.activeFocus, false)
            verify(c.canUndo)
            area.texto = "Luz acesa"
            area.texto = ""
            area.editado.disconnect(contar)
            compare(avisos, 0, "o que a tela troca não é trabalho da pessoa")
        }
        // As quatro ações do menu, com o campo sem foco: cada uma avisa a tela e chega ao rascunho.
        function test_area_de_texto_cada_acao_do_menu_data() {
            return [{tag:"colar", acao:"paste", antes:"Barulho", depois:"Barulho ao frear"},
                    {tag:"recortar", acao:"cut", antes:"Barulho ao frear", depois:"Barulho"},
                    {tag:"apagar", acao:"remove", antes:"Barulho ao frear", depois:"Barulho"}]
        }
        function test_area_de_texto_cada_acao_do_menu(d) {
            const t = abrir("Ordem", {osId:"o"})
            const area = localizar("Ex.: barulho ao frear, luz da injeção acesa")
            const c = area.entrada
            area.texto = d.antes
            comTeclado()
            copiar(" ao frear")
            c.forceActiveFocus()
            tryCompare(c, "activeFocus", true)
            passar(700)
            compare(t.alterado, false, "o que a tela preenche não é trabalho da pessoa")
            compare(Api.guardas.length, 0)
            const naTela = []
            const anotar = () => naTela.push(area.texto)
            area.editado.connect(anotar)
            try {
                const conferir = (acao, texto) => {
                    const n = naTela.length
                    doMenu(c, acao)
                    compare(area.texto, texto, acao)
                    verify(naTela.length > n, "T019_MENU_NAO_AVISA " + acao)
                    compare(naTela[naTela.length - 1], texto, "T019_MENU_NAO_AVISA " + acao)
                    t.guardarRascunhoAgora()
                }
                c.cursorPosition = c.length
                if (d.acao !== "paste")
                    c.select(7, 16)
                conferir(d.acao, d.depois)
                compare(t.alterado, true, "é trabalho da pessoa")
                compare(Api.guardas.length, 1)
                compare(Api.guardas[0].estado.entrada.defeito, d.depois, "e vai para o rascunho")
                conferir("undo", d.antes)
                conferir("redo", d.depois)
                compare(Api.guardas[Api.guardas.length - 1].estado.entrada.defeito, d.depois)
            } finally {
                area.editado.disconnect(anotar)
            }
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
            passar(700)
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
            passar(700)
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
            const caminho = () => {
                const p = r2_janelinha(divida ? "Lançar dívida" : "pagar")
                verify(!!p && p.opened)
                passar(d.antes)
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
                passar(d.depois)
                compare(t.rascunhoFalhou, !!d.parcela, "depois de fechar")
            }
            if (d.abrir)
                t.abrirPagamento()
            caminho()
            if (d.reabrir) {
                t.abrirPagamento()
                caminho()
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
            passar(700)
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
        function test_din02_receber_confere_gerente_sem_trocar_chave() {
            const t = conferenciaPreenchida({pagar:pagarVeio({desconto:"10,00", valor:"", forma:"pix"})})
            tryVerify(() => t.coletarRetrato().pagarAberto)
            const p = r2_janelinha("pagar")
            const antes = janela.baixasConferidas
            p.concluir()
            compare(janela.baixasConferidas, antes + 1)
            compare(Api.gravados.length, 1)
            compare(Api.gravados[0].chave, "k-orig")
            verify(p.opened, "recusa mantém a ficha aberta")
        }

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
            compare([p.avisoRascunho, p.erro], ["", ""])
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
            compare([p.avisoRascunho, p.erro], [conferir, ""])
            compare(!!naJanelinha(t), conferir !== "")
            compare(t.coletarRetrato().pagar.valor, "10,00", "nada do que veio se perde")
            if (d.gerente) {
                voltarDoPopup(t)
                tryVerify(() => !p.opened)
                t.abrirPagamento()
                tryVerify(() => p.opened)
                compare(p.avisoRascunho, conferir, "reabrir avisa de novo")
                return
            }
            // Guardado de novo sem acertar o valor, o rascunho avisa outra vez.
            passar(700)
            verify(Api.guardas.length > 0)
            const guardado = Api.guardas[Api.guardas.length - 1].estado
            pilha.clear(StackView.Immediate)
            wait(50)
            t = abrirTela(guardado)
            tryVerify(() => t.coletarRetrato().pagarAberto)
            compare(r2_janelinha("pagar").avisoRascunho, conferir)
            // Com o valor acertado, o próximo rascunho já vale para a dívida de agora.
            if (d.tag === "tudo-baixou") {
                const c = procurar(t.Overlay.overlay, i => typeof i.rotulo === "string" && i.rotulo.indexOf("Valor pago") === 0)
                editar(c, "5,00")
                compare(t.coletarRetrato().pagar.saldo, "5,00")
                compare(r2_janelinha("pagar").avisoRascunho, "", "conferido")
            }
        }
        // O valor do rascunho já não fecha: o Enter (que já nasce no campo do valor) e o botão perguntam antes de dar troco.
        // O aviso não sai ao escolher a forma, nem quando o recebimento é recusado depois da resposta.
        function test_receber_troco_do_rascunho_data() {
            const casos = [{tag:"paga", marcadas:["p1","p2"]}, {tag:"divida-menor", marcadas:[]}]
            return [].concat(...casos.map(c => [].concat(...[false, true].map(g => ["", "Pix", "Dinheiro"].map(f =>
                Object.assign({}, c, {gerente:g, forma:f, tag:c.tag + (g ? "-gerente" : "") + (f ? "-" + f : "")}))))))
        }
        function test_receber_troco_do_rascunho(d) {
            Api.parcelasTeste = [Api.parcela("p2")]
            Api.saldoTeste = "5,00"
            Api.regraDoTroco = true
            janela.seguraManter = true
            const t = pilha.push("rustinho/TelaReceber.qml", {trabalhoDesativadoId:d.gerente ? "td" : "", rascunhoRecuperado:{resumo:{id:"orig"},
                estado:{clienteId:"c", marcadas:d.marcadas, busca:"", todas:false, pagarAberto:true, pagar:pagarVeio({}),
                        lancarAberto:false, lancar:null}}}, StackView.Immediate)
            tryVerify(() => t.coletarRetrato().pagarAberto)
            const p = r2_janelinha("pagar")
            tryVerify(() => p.opened)
            wait(50)
            const texto = (d.marcadas.length ? "1 parcela do rascunho já não está em aberto."
                                             : "A dívida mudou depois que o rascunho foi guardado.")
                        + " Confira o desconto e o valor, que vieram do rascunho."
            const avisos = () => {
                const a = procurar(t.Overlay.overlay, i => i.ehAviso === true && i.visible && typeof i.text === "string" && i.text.indexOf(texto) === 0)
                return a ? a.text.split("\n") : []
            }
            const botao = nome => procurar(t.Overlay.overlay, i => i.text === nome && typeof i.clicked === "function" && i.visible)
            const enter = () => {
                janela.requestActivate()
                tryCompare(janela, "active", true)
                // O caso que roda primeiro acabou de ativar a janela: o foco chega ao campo um instante depois.
                valorPago(t).focar()
                tryCompare(valorPago(t).entrada, "activeFocus", true)
                keyClick(Qt.Key_Return)
            }
            const perguntou = () => {
                compare([janela.titulo, janela.mensagem], ["Dar R$ 5,00 de troco?", texto])
                janela.titulo = janela.mensagem = ""
            }
            compare(avisos(), [texto])
            if (d.forma) {
                botao(d.forma).clicked()
                compare(p.forma, d.forma === "Pix" ? "pix" : "dinheiro")
                compare(avisos(), [texto], "escolher a forma não apaga o aviso")
            }
            enter()
            compare(Api.gravados, [], "nada sai sem a resposta")
            perguntou()
            // Quem não responde continua na janelinha, e o botão pergunta de novo.
            botao("Receber").clicked()
            compare(Api.gravados, [])
            perguntou()
            // Recusado depois da resposta, o aviso continua junto do motivo e a próxima vez pergunta de novo.
            Api.aceitaBaixa = d.forma === "Pix"
            janela.aoManter()
            compare(Api.gravados.length, 1)
            verify(p.opened)
            compare(avisos(), [texto, d.forma === "Pix" ? "Pagamento a mais só em dinheiro (para dar troco)." : "Sem resposta"])
            botao("Dinheiro").clicked()
            compare(avisos(), [texto], "o motivo da recusa sai; o aviso fica")
            enter()
            compare(Api.gravados.length, 1)
            perguntou()
            Api.aceitaBaixa = true
            janela.aoManter()
            compare(Api.gravados.length, 2)
            compare([Api.gravados[1].cmd, Api.gravados[1].dados.valor, Api.gravados[1].dados.forma], ["receber_baixar", "10,00", "dinheiro"])
            tryVerify(() => !p.opened)
        }
        function valorPago(t) {
            const c = procurar(t.Overlay.overlay, i => typeof i.rotulo === "string" && i.rotulo.indexOf("Valor pago") === 0)
            verify(!!c)
            return c
        }
        // Acertado o valor, o aviso sai e o Enter recebe; o troco que a pessoa digita depois é o de sempre, sem pergunta.
        function test_receber_troco_do_rascunho_acertado_data() { return [{tag:"certo", valor:"5,00"}, {tag:"nota-de-vinte", valor:"5,00", depois:"20,00"}] }
        function test_receber_troco_do_rascunho_acertado(d) {
            Api.parcelasTeste = [Api.parcela("p2")]
            Api.saldoTeste = "5,00"
            Api.aceitaBaixa = true
            janela.seguraManter = true
            const t = pilha.push("rustinho/TelaReceber.qml", {rascunhoRecuperado:{resumo:{id:"orig"},
                estado:{clienteId:"c", marcadas:["p1","p2"], busca:"", todas:false, pagarAberto:true, pagar:pagarVeio({}),
                        lancarAberto:false, lancar:null}}}, StackView.Immediate)
            tryVerify(() => t.coletarRetrato().pagarAberto)
            const p = r2_janelinha("pagar")
            verify(p.avisoRascunho !== "")
            editar(valorPago(t), "7,00")
            verify(p.avisoRascunho !== "", "ainda não fecha")
            editar(valorPago(t), "3,00")
            verify(p.avisoRascunho !== "", "continua devendo: ainda não fecha")
            editar(valorPago(t), d.valor)
            compare(p.avisoRascunho, "")
            if (d.depois)
                editar(valorPago(t), d.depois)
            p.concluir()
            compare(janela.perguntasManter, 0)
            compare(Api.gravados.length, 1)
        }
        function receberComDividaMenor(pagar) {
            Api.parcelasTeste = [Api.parcela("p2")]
            Api.saldoTeste = "5,00"
            const t = pilha.push("rustinho/TelaReceber.qml", {rascunhoRecuperado:{resumo:{id:"orig"},
                estado:{clienteId:"c", marcadas:[], busca:"", todas:false, pagarAberto:true, pagar:pagarVeio(pagar), lancarAberto:false, lancar:null}}},
                StackView.Immediate)
            tryVerify(() => t.coletarRetrato().pagarAberto)
            tryVerify(() => r2_janelinha("pagar").opened)
            compare(r2_janelinha("pagar").avisoRascunho, dividaMudou)
            return t
        }
        readonly property string dividaMudou: "A dívida mudou depois que o rascunho foi guardado. Confira o desconto e o valor, que vieram do rascunho."
        // O aviso é daquele preenchimento: descartado, o pagamento aberto de novo começa sem ele e recebe sem pergunta.
        function test_receber_aviso_nao_passa_para_o_proximo() {
            const t = receberComDividaMenor({}), p = r2_janelinha("pagar")
            voltarDoPopup(t)
            janela.descartar()
            tryVerify(() => !p.opened)
            t.abrirPagamento()
            tryVerify(() => p.opened)
            compare([p.avisoRascunho, t.coletarRetrato().pagar.valor], ["", "5,00"])
            verify(!procurar(t.Overlay.overlay, i => i.ehAviso === true && i.visible && i.text === dividaMudou))
            Api.aceitaBaixa = true
            editar(valorPago(t), "20,00")
            p.concluir()
            compare([janela.perguntasManter, Api.gravados.length], [0, 1], "a nota de vinte não vira pergunta")
        }
        // A pessoa passa por um valor menor que a dívida e volta a um que dá troco: o rascunho guardado ainda é o da dívida de
        // antes e, retomado, avisa de novo.
        function test_receber_saldo_antigo_continua_com_o_aviso() {
            let t = receberComDividaMenor({})
            editar(valorPago(t), "3,00")
            compare([r2_janelinha("pagar").avisoRascunho, t.coletarRetrato().pagar.saldo], [dividaMudou, "10,00"])
            editar(valorPago(t), "9,00")
            Api.guardas = []
            tryVerify(() => Api.guardas.length > 0)
            const guardado = Api.guardas[Api.guardas.length - 1].estado
            pilha.clear(StackView.Immediate)
            wait(50)
            t = pilha.push("rustinho/TelaReceber.qml", {rascunhoRecuperado:{resumo:{id:"orig"}, estado:guardado}}, StackView.Immediate)
            tryVerify(() => t.coletarRetrato().pagarAberto)
            compare([valorPago(t).texto, r2_janelinha("pagar").avisoRascunho], ["9,00", dividaMudou])
        }
        // Apagar o valor para digitar outro não confere o desconto do rascunho: o aviso fica até o valor novo fechar, ou até a
        // pessoa mexer no desconto. Sem desconto, em branco é a dívida de agora, e nada do rascunho sobra.
        function test_receber_apagar_o_valor_data() {
            return [{tag:"valor-novo", desconto:"2,00", valor:"3,00"}, {tag:"tira-o-desconto", desconto:"2,00", semDesconto:""},
                    {tag:"outro-desconto", desconto:"2,00", semDesconto:"1,00"}, {tag:"espacos", desconto:"2", branco:"  ", valor:"3,00"},
                    {tag:"so-o-simbolo", desconto:"2,00", branco:"R$ ", valor:"3,00"},
                    {tag:"sem-desconto", desconto:"", sai:true}, {tag:"desconto-zero", desconto:"0,00", sai:true}]
        }
        function test_receber_apagar_o_valor(d) {
            const t = receberComDividaMenor({desconto:d.desconto, valor:"8,00"}), p = r2_janelinha("pagar")
            editar(valorPago(t), d.branco || "")
            compare(p.avisoRascunho, d.sai ? "" : dividaMudou)
            compare(t.coletarRetrato().pagar.saldo, d.sai ? "5,00" : "10,00")
            if (d.sai)
                return
            editar(valorPago(t), "4,00")
            compare(p.avisoRascunho, dividaMudou, "com o desconto, dá troco")
            editar(valorPago(t), "")
            if (d.valor)
                editar(valorPago(t), d.valor)
            else
                editar(localizar("Desconto", t.Overlay.overlay), d.semDesconto)
            compare([p.avisoRascunho, t.coletarRetrato().pagar.saldo], ["", "5,00"], "conferido")
        }
        // 016 T088: com o caixa fechado, o Receber leva ao Caixa pela guia e, aberto o caixa, volta com o pagamento aberto. Se
        // uma janelinha estiver aberta na volta (uma pergunta, a senha do gerente), ele abre assim que ela fechar.
        function test_receber_volta_do_caixa_data() {
            return [{tag:"sem-nada"}, {tag:"pergunta", janelinhas:1}, {tag:"pergunta-atras-de-pergunta", janelinhas:2},
                    {tag:"outro-cliente", janelinhas:1, desiste:"cliente"}, {tag:"foi-para-outra-tela", janelinhas:1, desiste:"tela"},
                    {tag:"desistiu-do-caixa", janelinhas:1, desiste:"seta"}, {tag:"tudo-pago-no-caminho", desiste:"pago"},
                    // As duas condições valem cada uma por si: quem desistiu não recebe, mesmo com o caixa já aberto por outro
                    // caminho; e o caixa que fechou de novo no meio da volta não leva a pessoa outra vez para lá.
                    {tag:"desistiu-com-o-caixa-aberto", desiste:"seta", caixaAbriu:true},
                    {tag:"caixa-fechou-de-novo", desiste:"fechou"}]
        }
        function test_receber_volta_do_caixa(d) {
            Api.parcelasTeste = [Api.parcela("p1"), Api.parcela("p2")]
            Api.caixaFechado = janela.guiaReal = true
            const t = pilha.push("rustinho/TelaReceber.qml", {clienteInicial:"c"}, StackView.Immediate)
            wait(50)
            t.marcar("p1", true)
            mouseClick(procurar(t, i => i.text === "Receber escolhidas" && i.visible && typeof i.clicked === "function"))
            tryVerify(() => pilha.currentItem !== t && !pilha.busy)
            const caixa = pilha.currentItem
            compare([caixa.nomeNaNavegacao, guia.faixas], ["Caixa", [["pendente", "Abra o caixa para receber"]]])
            verify(!r2_janelinha("pagar"))
            if (d.desiste === "pago")
                Api.parcelasTeste = []
            if (d.caixaAbriu)
                Api.gravar("caixa_abrir", {})
            if (d.desiste === "seta")
                caixa.aoEsc()
            else
                mouseClick(procurar(caixa, i => i.text === "Abrir caixa" && i.visible && typeof i.clicked === "function"))
            if (d.desiste === "fechou") {
                compare(guia.faixas.length, 1, "o Receber ainda não voltou")
                Api.caixaFechado = true
            }
            // A pergunta aparece no meio da volta.
            if (d.janelinhas) {
                dialogoReal.perguntar("Fechar o Rustinho?", "", "Fechar", () => {})
                tryVerify(() => dialogoReal.opened)
            }
            tryVerify(() => pilha.currentItem === t && !pilha.busy)
            // Quem desistiu volta sem frase nenhuma (dono, 30/12/2026): ela some com a luz.
            if (d.desiste !== "seta")
                tryVerify(() => guia.faixas.length === 2)
            wait(50)
            compare(guia.faixas.slice(1), d.desiste === "seta" ? [] : [["satisfeito", "Caixa aberto. Confira o recebimento e conclua."]])
            compare(guia.encerradas > 0, d.desiste === "seta")
            const abriu = () => !!r2_janelinha("pagar") && r2_janelinha("pagar").opened
            if (d.janelinhas) {
                compare(abriu(), false, "nada abre por cima da pergunta")
                if (d.desiste === "cliente")
                    t.abrirCliente("outro")
                if (d.desiste === "tela")
                    pilha.push(Qt.createQmlObject("import QtQuick; Item {}", janela), {}, StackView.Immediate)
                dialogoReal.close()
                if (d.janelinhas > 1) {
                    motivoReal.perguntar("Motivo?", "", "Guardar", () => {})
                    tryVerify(() => motivoReal.opened)
                    passar(400)
                    compare(abriu(), false)
                    motivoReal.close()
                }
            }
            if (d.desiste) {
                passar(500)
                if (d.desiste === "tela") {
                    pilha.pop(StackView.Immediate)
                    passar(300)
                }
                compare(abriu(), false, "o pagamento não aparece do nada")
                compare(pilha.currentItem, t, "nem o Caixa de novo")
                return
            }
            tryVerify(abriu)
            compare([t.marcadas, t.coletarRetrato().pagar.valor, janela.janelinhasAbertas.length], [["p1"], "10,00", 1])
            r2_janelinha("pagar").close()
            passar(400)
            compare(abriu(), false, "fechado pela pessoa, não volta sozinho")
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
            passar(700)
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
            // O fundo do cartão não é dono de nada: o texto é da Faixa do item aberto, e ela é da linha.
            compare(janela.componente(x), "Faixa")
            let faixa = x
            while (faixa && !String(faixa).startsWith("Faixa")) faixa = faixa.parent
            compare(janela.componente(faixa.parent), "LinhaItemCompra")
        }
        function test_tel24_abre_pela_descricao_data() {
            const provas=[]
            for(const origem of ["compra","escolha","nova"]) {
                for(const par of [["DE PASTILHA NOVA","pastilha"],["DE\tÓLEO\nAZUL","óleo"],["DA A DE",""],["",""]])
                    provas.push({tag:origem+"-"+provas.length,origem:origem,descricao:par[0],termo:par[1]})
            }
            return provas
        }
        function test_tel24_abre_pela_descricao(d) {
            Api.buscasDePecas=[]
            let t
            if (d.origem==="compra") {
                t=notaComDoze()
                const item=procurar(t,i=>typeof i.desfazerFator==="function")
                verify(!!item)
                item.item.descricao=d.descricao
                item.escolherPeca()
                compare(t.itemEscolhendo,0)
            } else {
                t=abrir("PendenciasXml")
                t.dic={a:{descricao:d.origem==="nova"?"":d.descricao,codigoFornecedor:"FORN-TESTE"}}
                t.infoNovas={a:{noXml:d.descricao}}
                if (d.origem==="nova")
                    t.escolherExistente("a")
                else {
                    t.tri={itens:[{pendenciaId:"a",destino:"escolha",motivo:"codigo_repetido",candidatos:[]}],
                           porFornecedor:{},porMotivo:{},contagem:{escolhas:1,novas:0,gerente:0,certezas:0}}
                    t.marcarOpcao(0)
                }
            }
            compare(Api.buscasDePecas,[d.termo])
            const ref="Na nota: "+d.descricao+"  ·  cód. "+(d.origem==="compra"?"1":"FORN-TESTE")
            tryVerify(()=>!!procurar(t.Overlay.overlay,i=>i.visible && i.text===ref),1000,ref)
        }
        function test_tel23_da_compra_ao_assistente() {
            Api.compraGravada={chave:"nota-ficticia",pendentes:2,itens:[]}
            const t=pilha.push("rustinho/TelaCompra.qml",{compraId:"n",rascunhoRecuperado:{
                resumo:{id:"anotada"},estado:{freteExtra:"24,50",observacoes:"Conferir",atualizarPrecos:true}}},StackView.Immediate)
            const b=procurar(t,i=>i.visible && i.text==="Conferir pendências (2)")
            verify(!!b && b.enabled)
            const montou=!!findChild(t,"importarCadastros")
            compare(t.coletarRetrato().freteExtra,"24,50")
            b.clicked()
            tryVerify(()=>pilha.currentItem.objectName==="telaPendenciasXml" && !pilha.busy)
            compare(pilha.currentItem.chaveNfe,"nota-ficticia")
            Api.compraGravada={chave:"nota-ficticia",pendentes:1,itens:[]}
            pilha.pop(StackView.Immediate)
            tryCompare(pilha,"currentItem",t)
            tryVerify(()=>t.compra.pendentes===1)
            compare(t.coletarRetrato().freteExtra,"24,50")
            compare(t.rascunhoId,"anotada")
            verify(!montou,"o atalho não precisa criar a tela de importação")
        }
        function test_tel27_destaque_acompanha_a_peca() {
            Api.calcularCarrinho=true
            const t=pilha.push("rustinho/TelaVender.qml",{},StackView.Immediate)
            for (const id of ["a","b","c","b"])
                t.adicionar(id,"1")
            compare(t.itemAtual,1)
            compare(t.carrinho[t.itemAtual].produtoId,"b")
            t.removerItem(0)
            compare(t.carrinho[t.itemAtual].produtoId,"b")
            t.removerItem(1)
            compare(t.carrinho[t.itemAtual].produtoId,"b")
            t.removerItem(0)
            compare(t.itemAtual,-1)
        }
        function test_tel27_linha_do_carrinho() {
            Api.calcularCarrinho=true
            const t=pilha.push("rustinho/TelaVender.qml",{},StackView.Immediate)
            t.carrinho=[{produtoId:"a",quantidade:"1",preco:"10,00"},{produtoId:"b",quantidade:"3",preco:"7,00"}]
            t.itemAtual=1
            t.recalcular()
            const lista=findChild(t,"listaDoCarrinho")
            tryVerify(()=>!!lista.itemAtIndex(1))
            const primeira=lista.itemAtIndex(0)
            verify(!primeira.atual)
            verify(lista.itemAtIndex(1).atual)
            lista.itemAtIndex(1).remover()
            tryCompare(t,"itemAtual",0)
            tryVerify(()=>!!lista.itemAtIndex(0) && lista.itemAtIndex(0).atual)
            const linha=lista.itemAtIndex(0)
            compare(t.carrinho[0].produtoId,"a")
            const ociosos=["selecionar","focarQuantidade"].filter(nome=>typeof linha[nome]==="function")
            compare(ociosos,[],"membros sem chamada na linha do carrinho")
        }
        function test_abismo_carrinho_fora_de_uso() {
            Api.calcularCarrinho=true
            const t=pilha.push("rustinho/TelaVender.qml",{},StackView.Immediate)
            t.carrinho=Array.from({length:40},(_,i)=>({produtoId:"p"+i,quantidade:"1",preco:"10,00",desconto:""}))
            t.recalcular()
            const lista=findChild(t,"listaDoCarrinho")
            tryVerify(()=>!!lista.itemAtIndex(1))
            const origem=lista.itemAtIndex(1)
            let guardou=false, visivelNaReserva=false, voltou=false
            origem.ListView.pooled.connect(function() {
                guardou=true
                visivelNaReserva=visivelNaReserva || origem.visible
            })
            origem.ListView.reused.connect(function() { voltou=true })
            for(const i of [12,24,38,24,12,1]) {
                lista.positionViewAtIndex(i,ListView.Center)
                tryVerify(()=>!!lista.itemAtIndex(i))
                wait(40)
                verify(lista.itemAtIndex(i).visible,"a peça de volta à tela deve aparecer")
            }
            verify(guardou && voltou, "a prova exige que a mesma linha saia e volte")
            verify(!visivelNaReserva,"linha sem uso continua na lista de textos da janela")
        }
        function test_abismo_carrinho_lixeira() {
            janela.requestActivate()
            tryCompare(janela,"active",true)
            Api.calcularCarrinho=true
            const t=pilha.push("rustinho/TelaVender.qml",{},StackView.Immediate)
            t.carrinho=Array.from({length:40},(_,i)=>({produtoId:"p"+i,quantidade:"1",preco:"10,00",desconto:""}))
            t.recalcular()
            const lista=findChild(t,"listaDoCarrinho")
            tryVerify(()=>!!lista.itemAtIndex(1))
            const origem=lista.itemAtIndex(1)
            const botao=procurar(origem,i=>i.icone==="lixeira" && typeof i.clicked==="function")
            botao.forceActiveFocus(Qt.TabFocusReason)
            tryCompare(botao,"activeFocus",true)
            let outro=-1
            for(const i of [8,16,24,32,39,32,24,16,8]) {
                lista.positionViewAtIndex(i,ListView.Center)
                tryVerify(()=>!!lista.itemAtIndex(i))
                wait(35)
                for(let j=2;j<40;j++)
                    if(lista.itemAtIndex(j)===origem) outro=j
                if(outro!==-1) break
            }
            verify(outro!==-1,"a mesma lixeira precisa representar outra peça")
            keyClick(Qt.Key_Space)
            compare(t.carrinho.length,40,"a tecla não pode excluir a peça nova")
            verify(!botao.activeFocus && !botao.focus,"o Tab ficou na peça errada")
            botao.forceActiveFocus()
            keyClick(Qt.Key_Space)
            tryCompare(t.carrinho,"length",39)
            verify(!t.carrinho.some(i=>i.produtoId==="p"+outro))
        }
        function test_abismo_carrinho_rolagem_data() {
            return ["quantidade","preco","desconto"].map(campo=>({tag:campo,campo:campo}))
        }
        function test_abismo_carrinho_rolagem(d) {
            janela.requestActivate()
            tryCompare(janela,"active",true)
            Api.calcularCarrinho=true
            const t=pilha.push("rustinho/TelaVender.qml",{},StackView.Immediate)
            t.carrinho=Array.from({length:40},(_,i)=>({produtoId:"p"+i,quantidade:"1",preco:"10,00",desconto:""}))
            t.recalcular()
            const lista=findChild(t,"listaDoCarrinho")
            const campo=l=>procurar(l,i=>i.numerico && (d.campo==="quantidade" ? i.sufixo==="UN" :
                                            d.campo==="preco" ? i.prefixo==="R$" : i.dica==="R$ ou %")).entrada
            tryVerify(()=>!!lista.itemAtIndex(1))
            const editor=campo(lista.itemAtIndex(1))
            editor.forceActiveFocus()
            tryCompare(editor,"activeFocus",true)
            editor.selectAll()
            keyClick(Qt.Key_2)
            compare(editor.text,"2")
            const vistas=[]
            let reutilizou=false
            for(const i of [1,8,16,24,32,39,32,24,16,8,1]) {
                lista.positionViewAtIndex(i,ListView.Center)
                tryVerify(()=>!!lista.itemAtIndex(i))
                wait(35)
                for(let j=0;j<40;j++) {
                    const l=lista.itemAtIndex(j)
                    if (!l) continue
                    if (vistas.some(v=>v.linha===l && v.i!==j)) reutilizou=true
                    vistas.push({linha:l,i:j})
                    if (j!==1) {
                        compare(campo(l).text,t.carrinho[j][d.campo],"texto de outra peça na linha "+j)
                        verify(!campo(l).activeFocus,"o foco passou a outra peça")
                    }
                }
            }
            verify(reutilizou,"a volta pelo carrinho não deve criar cada linha de novo")
            tryCompare(t.carrinho[1],d.campo,"2")
            compare(campo(lista.itemAtIndex(1)).text,"2")
            for(let i=0;i<40;i++) if(i!==1)
                compare(t.carrinho[i][d.campo],d.campo==="quantidade" ? "1" : d.campo==="preco" ? "10,00" : "")
        }
        function test_tel15_quantidade_para_preco_data() {
            return [{tag:"clique"}, {tag:"tab",tab:true}]
        }
        function test_tel15_quantidade_para_preco(d) {
            janela.requestActivate()
            tryCompare(janela,"active",true)
            Api.calcularCarrinho=true
            const t=pilha.push("rustinho/TelaVender.qml",{},StackView.Immediate)
            t.carrinho=[{produtoId:"a",quantidade:"1",preco:"10,00"},{produtoId:"b",quantidade:"3",preco:"7,00"}]
            t.recalcular()
            const lista=findChild(t,"listaDoCarrinho")
            tryVerify(()=>!!lista.itemAtIndex(1))
            const linha=lista.itemAtIndex(0)
            const quantidade=procurar(linha,i=>i.sufixo==="UN" && i.numerico).entrada
            const preco=procurar(linha,i=>i.prefixo==="R$" && i.numerico).entrada
            quantidade.forceActiveFocus()
            tryCompare(quantidade,"activeFocus",true)
            quantidade.selectAll()
            keyClick(Qt.Key_2)
            compare(quantidade.text,"2")
            if (d.tab)
                keyClick(Qt.Key_Tab)
            else
                mouseClick(preco)
            tryCompare(t.calculo,"total","20,00")
            wait(30)
            verify(!!linha && lista.itemAtIndex(0)===linha,"a linha continua no carrinho após recalcular")
            verify(preco.activeFocus,"editar o preço sem outro clique")
            preco.selectAll()
            keyClick(Qt.Key_9)
            keyClick(Qt.Key_Tab)
            compare(t.carrinho[0].preco,"9")
            compare(t.carrinho[1].preco,"7,00")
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

        // BUG-20261224-Q7RD: a OS salva antes da regra, com 1,5 de uma peça que se vende inteira, abre e já diz o que
        // corrigir, sem a pessoa mexer em nada. A entregue e a cancelada não têm mais o que corrigir.
        function test_os_antiga_diz_o_que_corrigir_data() {
            return [{tag:"orcamento", diz:true}, {tag:"rascunho", diz:true}, {tag:"pronta", diz:true}, {tag:"entregue"}, {tag:"cancelada"},
                    {tag:"certa", s:"orcamento", certa:true}]
        }
        function test_os_antiga_diz_o_que_corrigir(d) {
            const recusa = "UN é vendido inteiro (sem vírgula)."
            const item = {tipo:"peca", produtoId:"p", descricao:"Peça", quantidade:"1,5", preco:"10,00", desconto:"", erro:d.certa ? "" : recusa}
            Api.ordemTeste = {situacao:d.s || d.tag, calculo:{itens:[item], total:"15,00", erro:d.certa ? "" : recusa}}
            const t = abrir("Ordem", {osId:"o"})
            compare([t.alterado, t.itens[0].quantidade], [false, "1,5"], "a ordem abre como foi salva")
            const frase = procurar(t, i => i.ehAviso === true && i.text === recusa && i.visible)
            compare(!!frase, !!d.diz, "a frase do que corrigir")
        }
        // A recusa não apaga o que a pessoa digitou: ela corrige no próprio item.
        function test_os_recusa_guarda_o_digitado() {
            const recusa = "UN é vendido inteiro (sem vírgula)."
            Api.erroDaOs = recusa
            Api.ordemTeste = {calculo:{itens:[{tipo:"peca", produtoId:"p", descricao:"Peça", quantidade:"1", preco:"10,00", desconto:""}], total:"10,00", erro:""}}
            const t = abrir("Ordem", {osId:"o"})
            verify(!procurar(t, i => i.ehAviso === true && i.text === recusa && i.visible))
            t.mudarItem(0, "quantidade", "1,5")
            tryVerify(() => !!procurar(t, i => i.ehAviso === true && i.text === recusa && i.visible))
            compare(t.salvar(), false)
            compare([t.itens[0].quantidade, t.alterado, janela.voltas], ["1,5", true, 0], "o digitado continua na tela")
            t.mudarItem(0, "quantidade", "2")
            tryVerify(() => !procurar(t, i => i.ehAviso === true && i.text === recusa && i.visible))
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
            const tipos=findChild(t,"tipoDePessoa")
            const escolher=nome=>mouseClick(procurar(tipos, i=>i.text===nome))
            escolher("Empresa (CNPJ)");compare(t.alterado,true)
            escolher("Pessoa física");compare(t.alterado,false)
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
            // A janelinha tem duas: a do vão e a dela, para onde não há vão. À vista está uma só.
            const s = procurar(tela.Overlay.overlay, i => i.objectName === "setaDeRetorno" && i.visible)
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
            const s = procurar(t.Overlay.overlay, i => i.objectName === "setaDeRetorno" && i.visible)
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
        function test_tel04_observacao_compra_data() {
            return ["rascunho", "lancada", "cancelada"].map(s => ({tag:s, situacao:s}))
        }
        function test_tel04_observacao_compra(d) {
            Api.compraGravada = {situacao:d.situacao, observacoes:"Entrega"}
            const t = abrir("Compra", {compraId:"n"})
            t.parte = "nota"
            const obs = localizar("Ex.: faltou 1 jogo de pastilha, fornecedor vai mandar")
            compare(obs.texto, "Entrega")
            compare(obs.entrada.readOnly, d.situacao !== "rascunho")
            janela.requestActivate()
            tryCompare(janela, "active", true)
            obs.entrada.forceActiveFocus()
            tryCompare(obs.entrada, "activeFocus", true)
            keyClick(Qt.Key_A)
            if (d.situacao === "rascunho")
                verify(obs.texto !== "Entrega")
            else
                compare(obs.texto, "Entrega")
        }

        // O Descartar da conferência só tira o lembrete e o que falta gravar; o que já foi gravado fica na nota, e a
        // pergunta diz isso.
        function test_com13_aviso() {
            const t = abrir("Compra", {compraId:"n"})
            t.compra = Object.assign({},t.compra,{avisoOperacao:"Confira a remessa.",avisoDestinatario:"Confira a loja."})
            tryVerify(()=>!!procurar(t,i=>i.visible && typeof i.text==="string" &&
                       i.text.includes("Confira a remessa.") && i.text.includes("Confira a loja.")))
            t.compra = Object.assign({},t.compra,{avisoDestinatario:""})
            verify(!!procurar(t,i=>i.visible && i.text==="Confira a remessa."))
        }
        function test_com13_aviso_ao_lancar_data() {
            return [{tag:"nota-f2", codigo:"5922", tecla:true}, {tag:"nota-botao", codigo:"5117", tecla:false}]
        }
        function test_com13_aviso_ao_lancar(d) {
            const w = janela.width
            try {
                janela.width = Tema.largura = 360
                const t = notaComDoze({})
                const aviso = "Confira a entrega futura. CFOP " + d.codigo + "."
                t.compra = Object.assign({}, t.compra, {avisoOperacao:aviso})
                t.parte = "nota"
                wait(30)
                if (d.tecla)
                    keyClick(Qt.Key_F2)
                else
                    t.lancar()
                compare(janela.perguntas, 1)
                verify(janela.textoConfirmar.includes(aviso), janela.textoConfirmar)
            } finally {
                janela.width = Tema.largura = w
            }
        }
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
        // Os casos de recusa forçam a perda do foco, inclusive com duas recusas antigas.
        // Os campos continuam vivos, mas ficam em abas e cartões diferentes.
        function mostrarCampoDaCompra(c) {
            if (c.visible)
                return
            let linha = -1
            for (let i = c; i; i = i.parent) {
                if (typeof i.desfazerFator === "function")
                    linha = i.ordemDaLinha
                if (typeof i.abrirItem === "function") {
                    // Como no clique na aba, a saída do campo (e a eventual recusa do frete) vem antes da troca.
                    if (i.parte !== (linha < 0 ? "nota" : "itens"))
                        findChild(i, "partesDaCompra").forceActiveFocus()
                    i.parte = linha < 0 ? "nota" : "itens"
                    if (linha >= 0)
                        i.itemAberto = linha
                    // A ListaBase recolhe o foco do cartão na volta do evento da aba anterior.
                    wait(1)
                    verify(c.visible, "O campo da compra ficou fora da aba: " + c.rotulo)
                    break
                }
            }
        }
        function cursorEm(c) {
            mostrarCampoDaCompra(c)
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
            t.abrirItem(0)
            const l = procurar(t, i => typeof i.desfazerFator === "function" && i.item !== undefined)
            verify(!!l)
            const c = procurar(l, i => i.maximo === 8 && i.texto !== undefined && !!i.entrada)
            verify(!!c && c.visible)
            compare(c.texto, "1")
            return {t:t, c:c}
        }
        function test_com05_baixar_preco_uma_escolha_por_peca() {
            const {t} = compraComQuantidade()
            const base = t.compra.itens[0]
            t.compra.itens = ["p","q","p"].map((p,i) => Object.assign({},base,
                {acao:"ligar", id:"item"+i, peca:{id:p,baixarPreco:false}}))
            compare(t.entrada(2, {baixarPreco:true}).itens.map(i => i.baixarPreco), [true,false,true])
            t.compra.itens[0].peca.baixarPreco = true
            compare(t.entrada(2, {baixarPreco:false}).itens.map(i => i.baixarPreco), [false,false,false])
        }
        function test_r13_conserto_e_parcelas_na_conferencia_data() {
            return [{tag:"tecla", tecla:true}, {tag:"botao", tecla:false},
                    {tag:"tecla-oculta", tecla:true, oculto:true}, {tag:"botao-oculto", tecla:false, oculto:true}]
        }
        function test_r13_conserto_e_parcelas_na_conferencia(d) {
            Tema.oculto = false
            const item = {id:"a", acao:"nova", peca:null, fator:"1", unidade:"PC", quantidade:"1",
                          quantidadePecas:"1", ordem:1, descricao:"Peça vendida", codigoFornecedor:"1"}
            Api.compraGravada = {
                itens:[item, Object.assign({},item,{id:"b", ordem:2, descricao:"Peça para revisão", acao:"ignorar",
                                                    codigoFornecedor:"2", conserto:true})],
                duplicatas:["001 · R$ 547,75","002 · R$ 547,75"], totalComprado:"725,50",
                diferencaParcelas:"370,00", parcelasDivergentes:true, gerarPagar:true, podeLancar:true, ignorados:1
            }
            const t = pilha.push("rustinho/TelaCompra.qml", {compraId:"n"}, StackView.Immediate)
            const linha = id => procurar(t, i => i.visible && i.item?.id === id && i.botoesDecisao !== undefined)
            tryVerify(()=>!!linha("b"))
            verify(!!procurar(linha("b"), i => i.visible && typeof i.text === "string" && i.text.toLowerCase().includes("conserto")))
            compare(linha("b").botoesDecisao.length,0)
            verify(linha("a").botoesDecisao.length>0)
            t.restaurarRetrato({quantidades:{b:"9"}})
            verify(t.quantidades.b === undefined)
            const mostraDiferenca = s => typeof s === "string" && s.includes("725,50") && s.includes("370,00")
            const temValor = s => typeof s === "string" && /725,50|370,00|547,75/.test(s)
            t.mudarParte("nota")
            verify(!!procurar(t,i=>i.visible && mostraDiferenca(i.text)))
            if (d.oculto) {
                Tema.oculto = true
                wait(0)
                if (!d.tecla)
                    verify(!procurar(t,i=>i.visible && temValor(i.text)), "A conferência mostrou valores ocultos")
                verify(!!procurar(t,i=>i.visible && typeof i.text === "string" && i.text.includes("a mais")))
            }
            tryVerify(() => t.StackView.status === StackView.Active && t.rascunho)
            wait(0)
            if (d.tecla)
                keyClick(Qt.Key_F2)
            else
                localizar("Lançar no estoque", t).click()
            tryCompare(janela, "perguntas", 1)
            if (d.oculto) {
                verify(!temValor(janela.textoConfirmar), "A confirmação mostrou valores ocultos")
                verify(janela.textoConfirmar.includes("a mais"))
            } else
                verify(mostraDiferenca(janela.textoConfirmar))
            verify(janela.textoConfirmar.includes("conserto"))
            verify(janela.textoConfirmar.includes("gerente"))
            Tema.oculto = false
        }
        function test_com06_data_na_parcela() {
            Api.compraGravada = {itens:[], duplicatas:["001 · sem data","002 · com data"],
                semVencimento:[0], parcelasDivergentes:true, gerarPagar:true, podeLancar:true, ignorados:0}
            const t = abrir("Compra",{compraId:"n"})
            t.lancar()
            compare(janela.perguntas,0)
            const c = campo("Vencimento da parcela 1")
            editar(c, "12/02/2027")
            compare(t.entrada(-1,{}).vencimentos[0], "12/02/2027")
            compare(t.coletarRetrato().vencimentos[0], "12/02/2027")
            t.lancar()
            compare(janela.perguntas,1)
            verify(janela.textoConfirmar.indexOf("gerente") !== -1)
        }
        function com14_tela(sugestao) {
            const comp = Qt.createComponent("rustinho/SecaoBackup.qml")
            compare(comp.status, Component.Ready, comp.errorString())
            const t = createTemporaryObject(comp, janela.contentItem, {width:1000,height:720})
            const c = {caminho:"teste.rbk", quando:"hoje"}
            t.pedirSenhaDe = c
            t.restaurar(c, "ficticia")
            tryVerify(() => !!janela.lote && typeof janela.lote.depois === "function")
            janela.lote.depois({ok:false, campo:"notaFiscal." + sugestao + ".teste", erro:"Nota de teste. Confira na SEFAZ."})
            janela.lote = null
            const aviso = procurar(t, i => i.text === "Nota de teste. Confira na SEFAZ.")
            verify(!!aviso && aviso.visible, "A nota e a orientação devem aparecer antes de tentar de novo")
            t.restaurar(c,"ficticia")
            wait(180)
            verify(!janela.lote, "nem a sugestão única dispensa confirmação")
            return t
        }
        function test_com14_confirmar_sugestao() {
            const t = com14_tela("computador")
            const confirmar = procurar(t, i => i.text === "Confirmar o histórico do computador")
            verify(!!confirmar && confirmar.visible)
            confirmar.clicked()
            t.restaurar(t.pedirSenhaDe,"ficticia")
            tryVerify(() => !!janela.lote)
            compare(janela.lote.dados.conferencias,[{revisao:"teste",origem:"computador",conferiSefaz:true}])
            janela.lote.depois({ok:false, campo:"notaFiscal.manual.outra", erro:"Outra nota"})
            verify(t.aoEsc())
            compare(t.conferencias.length,0)
            compare(t.conflitoNota,null)
        }
        function test_com14_manual_sem_preselecao() {
            const t = com14_tela("manual")
            const computador = procurar(t, i => i.text === "Conferi na SEFAZ e escolho o computador")
            const copia = procurar(t, i => i.text === "Conferi na SEFAZ e escolho a cópia")
            verify(!!computador && computador.visible && !!copia && copia.visible)
            copia.clicked()
            compare(t.conferencias[0].origem,"copia")
            t.visible = false
            compare(t.conferencias.length,0)
            compare(t.pedirSenhaDe,null)
        }
        function test_com14_escolha_do_gerente_no_reparo() {
            const t = com14_tela("manual")
            t.escolherHistorico("copia")
            t.restaurar(t.pedirSenhaDe, "ficticia")
            tryVerify(() => !!janela.lote)
            janela.lote.depois({ok:false,campo:"gerenteReparo",erro:"Escolha seu nome"})
            janela.lote = null
            const nome = findChild(t, "gerenteDoReparo")
            verify(!!nome && nome.visible, "o gerente precisa poder escolher o nome")
            compare(nome.modelo.length,9)
            compare(nome.indice,-1)
            nome.indice = 8
            t.restaurar(t.pedirSenhaDe, "ficticia")
            tryVerify(() => !!janela.lote)
            compare(janela.lote.dados.gerente,"g8")
            compare(janela.lote.dados.conferencias[0].origem,"copia")
            janela.lote.depois({ok:false,campo:"senha",erro:"Digite a senha atual"})
            verify(t.aoEsc())
            compare(nome.visible,false)
            compare(nome.indice,-1)
        }
        function test_com14_duas_escolhas_ate_restaurar() {
            const t = com14_tela("manual")
            const escolher = fim => procurar(t, i => i.text === "Conferi na SEFAZ e escolho " + fim).clicked()
            escolher("o computador")
            t.restaurar(t.pedirSenhaDe,"ficticia")
            tryVerify(() => !!janela.lote)
            janela.lote.depois({ok:false, campo:"notaFiscal.manual.outra", erro:"Outra nota"})
            janela.lote = null
            compare(t.conflitoNota.revisao,"outra")
            verify(procurar(t, i => i.text === "Outra nota").visible)
            escolher("a cópia")
            t.restaurar(t.pedirSenhaDe,"ficticia")
            tryVerify(() => !!janela.lote)
            compare(janela.lote.dados.conferencias,[
                {revisao:"teste",origem:"computador",conferiSefaz:true},
                {revisao:"outra",origem:"copia",conferiSefaz:true}
            ])
            janela.lote.depois({ok:true,dados:{conferido:true}})
            compare(t.conferencias.length,0)
            compare(t.conflitoNota,null)
            compare(t.pedirSenhaDe,null)
            tryVerify(() => pilha.depth === 1 && !!findChild(pilha.currentItem, "esqueciMinhaSenha"))
        }
        function test_dev4_troca_motivos_da_pausa() {
            const comp = Qt.createComponent("rustinho/SecaoBackup.qml")
            compare(comp.status, Component.Ready, comp.errorString())
            const secao = createTemporaryObject(comp, janela.contentItem, {width:1000, height:720})
            secao.b = {limpezaSuspensa:true, pausaLimpeza:"teste", situacao:{erro:"",ultimo:"",nuvemErro:""},
                       lista:[], dias:"30", pasta:"", hora:"18:00", ocupado:false, temSenha:true, nuvem:false, drive:false,
                       driveNaVersao:false, interrompida:null}
            const nota = procurar(secao, i => typeof i.text === "string" && i.text.includes("data futura"))
            verify(!!nota && nota.visible)
            verify(nota.text.includes("mais de 7 dias sem backup"))
            verify(nota.text.includes("Retomar limpeza"))
        }
        function test_dad02_confirmar_para_retomar() {
            const comp = Qt.createComponent("rustinho/SecaoBackup.qml")
            compare(comp.status, Component.Ready, comp.errorString())
            const secao = createTemporaryObject(comp, janela.contentItem, {width:1000,height:720})
            const buscar = () => procurar(secao, i => i.text === "Retomar limpeza" && typeof i.clicked === "function")
            secao.b = {limpezaSuspensa:true, pausaLimpeza:"teste", situacao:{erro:"",ultimo:"",nuvemErro:""},
                       lista:[], dias:"30", pasta:"", hora:"18:00", ocupado:false, temSenha:true, nuvem:false, drive:false,
                       driveNaVersao:false, interrompida:null}
            tryVerify(() => !!buscar() && buscar().visible)
            buscar().clicked()
            compare(janela.perguntas,1)
            secao.b = Object.assign({},secao.b,{limpezaSuspensa:false})
            tryVerify(() => !buscar() || !buscar().visible)
        }
        function test_rev4_rele_observacao_sem_sobrescrever_edicao_local() {
            const {t} = compraComQuantidade()
            const atual = Object.assign({}, t.compra, {observacoes:"Outro caixa"})
            t.trocarCompra(atual)
            compare(t.entrada(-1, {}).observacoes, "Outro caixa")
            editar(localizar(dicaObs), "Anotação local")
            t.trocarCompra(Object.assign({}, atual, {observacoes:"Mudou de novo"}))
            compare(t.entrada(-1, {}).observacoes, "Anotação local")
        }
        function test_rev4_trocar_de_peca_nao_leva_embalagem_automatica_data() {
            return [{tag:"unidade", fator:"1"}, {tag:"caixa", fator:"12"}, {tag:"nova", fator:"1", nova:true}]
        }
        function test_rev4_trocar_de_peca_nao_leva_embalagem_automatica(d) {
            const {t} = compraComQuantidade()
            const caixa = Object.assign({}, t.compra.itens[0], {acao:"ligar", achadoPor:"fornecedor", fator:"12", peca:{id:"p"}})
            t.compra.itens = [caixa]
            t.gravar(0, d.nova ? {acao:"nova",produtoId:""} : {acao:"ligar",produtoId:"q"})
            compare(janela.perguntas, 1)
            compare(Api.fatoresEnviados, [])
            compare(janela.outro, "Usar 1")
            if (d.fator === "1") janela.anotar()
            else janela.descartar()
            compare(Api.fatoresEnviados, [d.fator])
        }
        function test_com02_so_marca_fator_digitado() {
            const {t} = compraComQuantidade()
            const id = t.compra.itens[0].id
            compare(t.entrada(-1, {}).fatoresEditados, [])
            compare(t.entrada(0, {fator:"12"}).fatoresEditados, [id])
            t.guardarQuantidade(0, "12")
            compare(t.entrada(-1, {}).fatoresEditados, [id])
        }
        function test_com02_enter_sem_editar_nao_regrava_embalagem() {
            const {t, c} = compraComQuantidade()
            cursorEm(c)
            keyClick(Qt.Key_Return)
            wait(60)
            compare(Api.fatoresEnviados, [], "Enter sem digitar não é uma escolha manual")
            compare(t.entrada(-1, {}).fatoresEditados, [])
            cursorEm(c)
            editar(c, "12")
            keyClick(Qt.Key_Return)
            tryCompare(Api, "fatoresEnviados", ["12"])
        }
        function test_com02_nao_leva_quantidade_da_peca_antiga_para_a_nova() {
            const {t} = compraComQuantidade()
            t.guardarQuantidade(0, "4")
            Api.compraGravada = {itens:[Object.assign({},t.compra.itens[0],{acao:"ignorar",fator:"12"})]}
            t.mostrarErro({campo:"escolhaMudou",erro:"Confira a peça."}, false)
            const d = t.entrada(-1,{})
            compare(d.itens[0].acao, "ignorar")
            compare(d.itens[0].fator, "12")
            compare(d.fatoresEditados, [])
            compare(janela.avisos, ["Confira a peça."])
        }
        function test_com02_retomar_quantidade_da_mesma_peca_data() {
            return [{tag:"volta", recuperar:false}, {tag:"retoma", recuperar:true},
                    {tag:"base-conferida", recuperar:true, base:true},
                    {tag:"base-da-linha", recuperar:true, itens:true},
                    {tag:"mesma", recuperar:true, mesma:true}]
        }
        function test_com02_retomar_quantidade_da_mesma_peca(d) {
            const {t} = compraComQuantidade()
            const linha = t.compra.itens[0]
            t.compra.itens = [Object.assign({}, linha, {acao:"ligar",peca:{id:"p"}})]
            t.guardarQuantidade(0, "4")
            const retrato = JSON.parse(JSON.stringify(t.coletarRetrato()))
            if (d.base || d.itens) {
                delete retrato.pecasDasQuantidades
                retrato.baseConferencia = d.base ? {escolhasConferidas:{i:["ligar","p"]}}
                                                : {itens:[{id:"i",acao:"ligar",produtoId:"p"}]}
            }
            Api.compraGravada = {itens:[Object.assign({}, linha,
                {acao:"ligar", peca:{id:d.mesma ? "p" : "q",custoBaixou:false,baixarPreco:false}, fator:"12",quantidadePecas:"12"})]}
            const agora = d.recuperar ? abrir("Compra", {compraId:"n", rascunhoRecuperado:{estado:retrato}}) : t
            if (!d.recuperar)
                t.carregar()
            const enviaria = agora.entrada(-1,{})
            compare(enviaria.itens[0].produtoId, d.mesma ? "p" : "q")
            compare(enviaria.itens[0].fator, d.mesma ? "4" : "12")
            compare(enviaria.fatoresEditados, d.mesma ? ["i"] : [])
            compare(janela.avisos.length, d.mesma ? 0 : 1)
        }
        function test_com02_retomar_apos_substituir_peca_na_propria_tela_data() {
            return [{tag:"manteve",outra:false}, {tag:"voltou",outra:true}]
        }
        function test_com02_retomar_apos_substituir_peca_na_propria_tela(d) {
            const linha = pid => ({id:"i", ordem:1, descricao:"Amostra", acao:"ligar", fator:"12",
                quantidade:"1", quantidadePecas:"12", unidade:"CX", codigoFornecedor:"1", motivoPendencia:"",
                peca:{id:pid,baixarPreco:false,custoBaixou:false}})
            Api.compraGravada = {itens:[linha("p")]}
            const t = abrir("Compra", {compraId:"n"})
            t.trocarCompra(Object.assign({},t.compra,{itens:[linha("q")]}))
            t.guardarQuantidade(0, "4")
            const r = JSON.parse(JSON.stringify(t.coletarRetrato()))
            compare(r.baseConferencia.itens[0].produtoId,"p")
            compare(r.pecasDasQuantidades.i,["ligar","q"])
            Api.compraGravada = {itens:[linha(d.outra ? "p" : "q")]}
            const agora = abrir("Compra",{compraId:"n",rascunhoRecuperado:{estado:r}})
            compare(agora.entrada(-1,{}).itens[0].fator,d.outra ? "12" : "4")
        }
        function test_com05_ligar_outra_linha_usa_escolha_da_peca_de_destino() {
            const {t} = compraComQuantidade()
            const b = t.compra.itens[0]
            t.compra.itens = [b, Object.assign({},b,{id:"j",acao:"ligar",peca:{id:"p",baixarPreco:true}})]
            const ligar = (i,pid) => t.entrada(i,{acao:"ligar",produtoId:pid}).itens.map(x => x.baixarPreco)
            compare(ligar(0,"p"), [true,true])
            compare(ligar(1,"q"), [false,false])
            compare(t.entrada(1,{acao:"ignorar",produtoId:""}).itens[1].baixarPreco, false)
        }
        function test_com05_envia_preco_conferido_antes_de_mudar() {
            const {t} = compraComQuantidade()
            t.compra.itens = [Object.assign({}, t.compra.itens[0], {acao:"ligar", peca:{id:"p",baixarPreco:true}})]
            const d = t.entrada(0, {baixarPreco:false})
            compare(d.itens[0].baixarPreco, false)
            compare(d.baixasConferidas, {i:true})
            compare(t.entrada(-1, {}).baixasConferidas, d.baixasConferidas)
        }
        function test_com02_trocar_peca_conserva_referencia_da_ficha() {
            const {t} = compraComQuantidade()
            const anterior = Object.assign({}, t.compra.itens[0], {acao:"ligar", peca:{id:"p"}})
            t.compra.itens = [anterior]
            const d = t.entrada(0, {acao:"ligar", produtoId:"q"})
            compare(d.itens[0].produtoId, "q")
            compare(d.escolhasConferidas, {i:["ligar","p"]})
            compare(t.entrada(-1, {}).escolhasConferidas, d.escolhasConferidas)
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
        // A nota recusou outra coisa (o frete, uma peça apagada): a quantidade digitada continua no campo, a pergunta diz que
        // ela falta, e o lembrete dos Rascunhos volta com ela.
        function linhaDaNota(t) {
            const l = procurar(t, i => typeof i.desfazerFator === "function")
            verify(!!l)
            return procurar(l, i => i.maximo === 8 && i.texto !== undefined && !!i.entrada)
        }
        function test_compra_outra_recusa_guarda_a_quantidade_data() {
            return [{tag:"frete", campo:"freteExtra", erro:"Frete recusado"}, {tag:"peca-apagada", campo:"pecaApagada", erro:"Outra recusa"},
                    {tag:"outro-item", campo:"itens.0.produto", erro:"Outra recusa"}, {tag:"sem-campo", campo:"", erro:"Outra recusa"}]
        }
        function test_compra_outra_recusa_guarda_a_quantidade(d) {
            const {t, c} = compraComQuantidade()
            Api.recusarCompra = true
            Api.campoRecusado = d.campo
            cursorEm(c)
            editar(c, "12")
            t.aoEsc()
            compare(janela.avisos[0], d.erro)
            compare(linhaDaNota(t).texto, "12", "a quantidade não some por causa de outra recusa")
            compare(janela.titulo, "Descartar alterações da conferência?", "a falha não prende a pessoa na tela")
            compare(janela.mensagem, "O que já foi gravado (escolhas, frete, observações e demais opções) continua na nota, em Compras. "
                    + "Descartar perde só o que falta gravar: a quantidade digitada. Anotar guarda tudo num lembrete nos Rascunhos.")
            compare(janela.voltas, 0)
            verify(janela.anotar())
            const estado = JSON.parse(JSON.stringify(Api.guardas[Api.guardas.length - 1].estado))
            pagina.source = ""
            Api.recusarCompra = false
            const nova = abrir("Compra", {compraId:"n", rascunhoRecuperado:{estado:estado, resumo:{id:"auto"}}})
            compare(linhaDaNota(nova).texto, "12", "volta do lembrete")
            verify(nova.alterado)
            verify(nova.gravar(-1, {}))
            compare(Api.compraGravada.itens[0].fator, "12", "vai com a próxima gravação")
            compare(nova.quantidades, {})
        }
        // Acertado o frete, a quantidade que ficou de fora entra junto; antes, ela voltava calada ao que estava na nota.
        function test_compra_frete_acertado_leva_a_quantidade() {
            const {t, c} = compraComQuantidade()
            const frete = localizar("Frete pago à parte")
            Api.recusarCompra = true
            cursorEm(frete)
            editar(frete, "9")
            cursorEm(c)
            editar(c, "12")
            cursorEm(frete)
            compare(c.texto, "12")
            compare(Api.compraGravada.itens[0].fator, "1", "a nota ainda não recebeu")
            Api.recusarCompra = false
            editar(frete, "35")
            frete.confirmado()
            compare([Api.compraGravada.freteExtra, Api.compraGravada.itens[0].fator], ["35", "12"])
            tryVerify(() => linhaDaNota(t).texto === "12")
        }
        // Com a peça apagada, a nota é lida de novo; o frete digitado e a opção marcada continuam na tela.
        function test_compra_peca_apagada_mantem_o_digitado() {
            const {t} = compraComQuantidade()
            const frete = localizar("Frete pago à parte"), precos = localizar("Atualizar o preço de revenda pelo % de lucro de cada peça")
            Api.recusarCompra = true
            Api.campoRecusado = "pecaApagada"
            cursorEm(frete)
            editar(frete, "35")
            cursorEm(linhaDaNota(t))
            compare(janela.avisos.length, 1)
            compare(frete.texto, "35")
            const parcelas = localizar("Lançar as parcelas no A pagar")
            precos.click()
            parcelas.click()
            compare([frete.texto, precos.checked, parcelas.checked], ["35", false, true])
            t.aoEsc()
            verify(janela.mensagem.indexOf("falta gravar: o frete digitado e as opções marcadas. ") >= 0, janela.mensagem)
        }
        // Abrir outra tela (a peça, o F11) e voltar lê a nota de novo; o que ela não recebeu continua na tela.
        function test_compra_volta_de_outra_tela_mantem_o_digitado() {
            Api.compraGravada = {itens:[{id:"i", acao:"nova", peca:null, fator:"1", motivoPendencia:"", unidade:"CX", quantidade:"1",
                                         quantidadePecas:"1", ordem:1, descricao:"Peça", codigoFornecedor:"1"}]}
            const t = pilha.push("rustinho/TelaCompra.qml", {compraId:"n"}, StackView.Immediate)
            wait(50)
            const frete = localizar("Frete pago à parte", t), precos = localizar("Atualizar o preço de revenda pelo % de lucro de cada peça", t)
            Api.recusarCompra = true
            cursorEm(frete)
            editar(frete, "35")
            const parcelas = localizar("Lançar as parcelas no A pagar", t)
            precos.click()
            parcelas.click()
            cursorEm(linhaDaNota(t))
            editar(linhaDaNota(t), "12")
            mostrarCampoDaCompra(frete)
            frete.entrada.forceActiveFocus()
            pilha.push(Qt.createQmlObject("import QtQuick; Item {}", janela), {}, StackView.Immediate)
            Api.recusarCompra = false
            pilha.pop(StackView.Immediate)
            tryVerify(() => pilha.currentItem === t)
            wait(50)
            compare([frete.texto, precos.checked, parcelas.checked, linhaDaNota(t).texto], ["35", false, true, "12"])
            verify(t.gravar(-1, {}))
            compare([Api.compraGravada.freteExtra, Api.compraGravada.atualizarPrecos, Api.compraGravada.gerarPagar,
                     Api.compraGravada.itens[0].fator], ["35", false, true, "12"])
        }
        // O campo da quantidade em branco não é uma quantidade: a nota continua com a que tem, e nada em branco vai para ela
        // nem para os Rascunhos. Para o núcleo, o branco era 1: a caixa com 12 peças entrava como uma só, 12 vezes mais cara.
        function notaComDoze(props, acao) {
            Api.compraGravada = {podeLancar:true, ignorados:acao === "ignorar" ? 1 : 0, itens:[{id:"i", acao:acao || "nova", peca:null, fator:"12", motivoPendencia:"",
                                 unidade:"CX", quantidade:"2", quantidadePecas:"24", ordem:1, descricao:"Peça", codigoFornecedor:"1"}]}
            const t = pilha.push("rustinho/TelaCompra.qml", Object.assign({compraId:"n"}, props || {}), StackView.Immediate)
            wait(50)
            return t
        }
        function continuaComDoze(t) {
            const nota = Api.compraGravada.itens[0].fator
            compare([nota, t.entrada(-1, {}).itens[0].fator, t.quantidades], ["12", "12", {}])
            verify(!Api.fatoresEnviados.some(f => f.trim() === ""), "nada em branco vai para a nota")
            for (const g of Api.guardas)
                compare(g.estado.quantidades, {}, "nem para os Rascunhos")
        }
        function test_compra_quantidade_em_branco_gerente_data() { return [{tag:"vazio", digita:""}, {tag:"espacos", digita:"  "}] }
        function test_compra_quantidade_em_branco_gerente(d) {
            const t = notaComDoze({trabalhoDesativadoId:"td", rascunhoRecuperado:{resumo:{id:"orig"},
                estado:{freteExtra:"10,00", observacoes:"Entrega", atualizarPrecos:true}}})
            cursorEm(linhaDaNota(t))
            editar(linhaDaNota(t), d.digita)
            verify(janela.guardarRascunhosDaPilha(), "não há nada a perder")
            continuaComDoze(t)
            compare([linhaDaNota(t).texto, janela.avisos], ["12", []])
        }
        // A queda depois da pausa: o lembrete guarda o resto do preenchimento e volta com a quantidade da nota.
        function test_compra_quantidade_em_branco_queda() {
            const t = notaComDoze()
            editar(localizar(dicaObs, t), "Nova")
            cursorEm(linhaDaNota(t))
            editar(linhaDaNota(t), "")
            tryCompare(t, "rascunhoId", "auto")
            continuaComDoze(t)
            const estado = JSON.parse(JSON.stringify(Api.guardas[Api.guardas.length - 1].estado))
            pilha.clear(StackView.Immediate)
            const nova = notaComDoze({rascunhoRecuperado:{resumo:{id:"auto"}, estado:estado}})
            compare(localizar(dicaObs, nova).texto, "Nova")
            compare(linhaDaNota(nova).texto, "12")
            continuaComDoze(nova)
        }
        // O lembrete guardado antes desta correção pode trazer a quantidade em branco: ela não conta.
        function test_compra_quantidade_em_branco_no_lembrete_data() {
            return [{tag:"vazio", guardada:""}, {tag:"espaco", guardada:" "}, {tag:"so-o-simbolo", guardada:"R$ "}, {tag:"so-o-por-cento", guardada:"%"}]
        }
        function test_compra_quantidade_em_branco_no_lembrete(d) {
            const t = notaComDoze({rascunhoRecuperado:{resumo:{id:"auto"}, estado:{freteExtra:"10,00", observacoes:"Entrega",
                atualizarPrecos:true, quantidades:{i:d.guardada}}}})
            compare([linhaDaNota(t).texto, t.alterado], ["12", false])
            continuaComDoze(t)
        }
        // A nota recusa o frete; a pessoa digita a quantidade, apaga e acerta o frete: a nota recebe só o frete.
        function test_compra_quantidade_em_branco_com_outra_recusa_data() { return [{tag:"apagou"}, {tag:"digitou-e-apagou", antes:"30"}] }
        function test_compra_quantidade_em_branco_com_outra_recusa(d) {
            const t = notaComDoze(), frete = localizar("Frete pago à parte", t)
            Api.recusarCompra = true
            cursorEm(frete)
            editar(frete, "9")
            if (d.antes) {
                cursorEm(linhaDaNota(t))
                editar(linhaDaNota(t), d.antes)
                cursorEm(frete)
                compare([linhaDaNota(t).texto, t.quantidades], [d.antes, {i:d.antes}])
            }
            cursorEm(linhaDaNota(t))
            editar(linhaDaNota(t), "")
            cursorEm(frete)
            compare(linhaDaNota(t).texto, "12")
            Api.recusarCompra = false
            editar(frete, "35")
            frete.confirmado()
            compare(Api.compraGravada.freteExtra, "35")
            continuaComDoze(t)
        }
        // O Enter e a saída do campo em branco: ele volta ao que está na nota, e a pessoa fica sabendo (uma vez).
        function test_compra_quantidade_em_branco_no_campo_data() { return [{tag:"enter", enter:true}, {tag:"saiu"}, {tag:"esc", esc:true}] }
        function test_compra_quantidade_em_branco_no_campo(d) {
            const t = notaComDoze()
            cursorEm(linhaDaNota(t))
            editar(linhaDaNota(t), "")
            if (d.esc)
                t.aoEsc()
            else if (d.enter)
                linhaDaNota(t).confirmado()
            cursorEm(localizar("Frete pago à parte", t))
            compare(linhaDaNota(t).texto, "12")
            compare(janela.avisos, d.esc ? [] : ["A quantidade ficou em branco e continua como está na nota: 12."])
            compare([janela.perguntas, janela.voltas], [0, d.esc ? 1 : 0], "sem mudança, a saída não pergunta")
            continuaComDoze(t)
        }
        // O Lançar leva para a nota a quantidade que está no campo antes de perguntar: a linha e a pergunta dizem o que entra.
        function test_compra_lancar_mostra_a_quantidade_data() {
            const levou = "1 item entra no estoque; 1 peça nova será cadastrada; Peça: 30 peças em cada CX, 60 no estoque; os preços de revenda seguem o % de lucro de cada peça."
            const igual = "1 item entra no estoque; 1 peça nova será cadastrada; os preços de revenda seguem o % de lucro de cada peça."
            const recusa = "Quantas peças vêm em cada unidade da nota? (1 ou mais)"
            const ficouEmBranco = "A quantidade ficou em branco e continua como está na nota: 12."
            return [
                {tag:"nada-mudou", pergunta:igual, nota:"12", campo:"12", enviados:[]},
                {tag:"do-lembrete", lembrete:"30", pergunta:levou, nota:"30", campo:"30"},
                {tag:"item-que-nao-entra", acao:"ignorar", lembrete:"30", nota:"30", campo:"30",
                 pergunta:"nenhum item entra no estoque; 1 item fica fora do estoque."},
                {tag:"com-o-cursor", digita:"30", pergunta:levou, nota:"30", campo:"30"},
                {tag:"em-branco", digita:"", avisos:[ficouEmBranco], pergunta:igual, nota:"12", campo:"12", enviados:[]},
                {tag:"em-branco-f2", digita:"", tecla:true, avisos:[ficouEmBranco], pergunta:igual, nota:"12", campo:"12", enviados:[]},
                {tag:"espacos-f2", digita:"  ", tecla:true, avisos:[ficouEmBranco], pergunta:igual, nota:"12", campo:"12", enviados:[]},
                {tag:"do-lembrete-invalida", lembrete:"0", avisos:[recusa], nota:"12", campo:"12"},
                {tag:"recusada", digita:"0", avisos:[recusa], nota:"12", campo:"12"},
                {tag:"recusada-antes", digita:"0", enter:true, avisos:[recusa, recusa], nota:"12", campo:"12"},
                {tag:"outra-recusa", lembrete:"30", recusar:true, avisos:["Frete recusado"], nota:"12", campo:"30"}
            ]
        }
        function test_compra_lancar_mostra_a_quantidade(d) {
            const t = notaComDoze(d.lembrete ? {rascunhoRecuperado:{resumo:{id:"auto"}, estado:{freteExtra:"10,00", observacoes:"Entrega",
                atualizarPrecos:true, quantidades:{i:d.lembrete}}}} : {}, d.acao)
            Api.recusarCompra = !!d.recusar
            if (d.digita !== undefined) {
                cursorEm(linhaDaNota(t))
                editar(linhaDaNota(t), d.digita)
                if (d.enter)
                    linhaDaNota(t).confirmado()
            }
            if (d.tecla)
                keyClick(Qt.Key_F2)
            else
                t.lancar()
            compare(janela.avisos, d.avisos || [])
            compare(janela.perguntas, d.pergunta ? 1 : 0, "recusada, a nota não é lançada")
            if (d.pergunta)
                compare(janela.textoConfirmar, d.pergunta)
            compare([Api.compraGravada.itens[0].fator, linhaDaNota(t).texto], [d.nota, d.campo])
            compare(t.compra.itens[0].quantidadePecas, d.nota === "30" ? "60" : "24", "a linha diz o que entra")
            if (d.enviados)
                compare(Api.fatoresEnviados, d.enviados)
            if (d.avisos && !d.recusar && !d.pergunta) {
                t.lancar()
                compare([janela.perguntas, janela.textoConfirmar], [1, test_compra_lancar_mostra_a_quantidade_data()[0].pergunta])
            }
        }
        // A quantidade digitada junto com a peça que fica sem preço: a confirmação diz as duas coisas.
        function test_compra_lancar_quantidade_e_sem_preco_data() {
            const levou = "Peça a: 30 peças em cada CX, 60 no estoque; "
            return [{tag:"no-mesmo-item", ids:["a"], pergunta:"1 item entra no estoque; 1 peça nova será cadastrada; " + levou
                                                               + "1 peça fica sem preço de revenda."},
                    {tag:"com-outra-peca", ids:["a", "b"], pergunta:"2 itens entram no estoque; 2 peças novas serão cadastradas; " + levou
                                                                    + "os preços de revenda seguem o % de lucro de cada peça; 1 peça fica sem preço de revenda."}]
        }
        function test_compra_lancar_quantidade_e_sem_preco(d) {
            const t = duasLinhas({}, d.ids)
            Api.compraGravada.itens[0].novaSemPreco = true
            t.trocarCompra(Api.chamar("compra_abrir", {id:"n"}).dados)
            cursorEm(linhaDe(t, "a"))
            editar(linhaDe(t, "a"), "30")
            keyClick(Qt.Key_F2)
            compare([janela.avisos, janela.perguntas, janela.textoConfirmar], [[], 1, d.pergunta])
            compare(Api.compraGravada.itens[0].fator, "30", "a quantidade foi para a nota antes da pergunta")
        }
        // A seta e o Esc com a quantidade recusada: os dois ficam na tela, com o aviso, e o campo volta ao que está na nota; na
        // vez seguinte, saem. O clique na seta tira o cursor do campo antes (e grava): o teste clica nela de verdade.
        function duasLinhas(props, ids) {
            Api.compraGravada = {podeLancar:true, ignorados:0, itens:(ids || ["a", "b"]).map((id, i) => ({id:id, acao:"nova", peca:null, fator:"12",
                motivoPendencia:"", unidade:"CX", quantidade:"2", quantidadePecas:"24", ordem:i + 1, descricao:"Peça " + id, codigoFornecedor:id}))}
            const t = pilha.push("rustinho/TelaCompra.qml", Object.assign({compraId:"n"}, props || {}), StackView.Immediate)
            wait(50)
            return t
        }
        function linhaDe(t, id) {
            const l = procurar(t, i => typeof i.desfazerFator === "function" && !!i.item && i.item.id === id)
            verify(!!l, id)
            return procurar(l, i => i.maximo === 8 && i.texto !== undefined && !!i.entrada)
        }
        function sairDaCompra(t, esc) {
            if (esc) {
                t.aoEsc()
                return
            }
            const s = findChild(t, "setaDeRetorno")
            verify(!!s && s.visible)
            mouseClick(s)
        }
        // Do gerente: o lembrete dele, com as quantidades dadas.
        function lembreteCom(quantidades, gerente) {
            return {trabalhoDesativadoId:gerente ? "td" : "", rascunhoRecuperado:{resumo:{id:"auto"}, estado:{freteExtra:"10,00", observacoes:"Entrega",
                atualizarPrecos:true, quantidades:quantidades}}}
        }
        // As quantidades que não valeram, num aviso só: a frase da peça, se foi uma, ou quantas foram e o nome da primeira da nota.
        function variasSemQuantidade(quantas, primeira) {
            return quantas + " peças ficaram sem a quantidade digitada: vale a da nota. A primeira é " + primeira + "."
        }
        function comSetaEEsc(casos) {
            return [].concat(...casos.map(c => ["seta", "esc", "seta-gerente", "esc-gerente"].map(s =>
                Object.assign({}, c, {esc:s.indexOf("esc") === 0, gerente:s.indexOf("gerente") > 0, tag:c.tag + "-" + s}))))
        }
        function test_compra_recusada_seta_igual_ao_esc_data() {
            return comSetaEEsc([{tag:"com-o-cursor", a:"0"}, {tag:"recusada-antes", a:"0", sai:true}, {tag:"enter-antes", a:"0", enter:true},
                                {tag:"duas", a:"0", b:"0"}, {tag:"do-lembrete-com-o-cursor", lembrete:{a:"0"}, cursor:true}])
        }
        function test_compra_recusada_seta_igual_ao_esc(d) {
            const t = duasLinhas(d.lembrete ? lembreteCom(d.lembrete, d.gerente) : d.gerente ? lembreteCom({}, true) : {})
            for (const id of ["a", "b"])
                if (d[id]) {
                    cursorEm(linhaDe(t, id))
                    editar(linhaDe(t, id), d[id])
                }
            if (d.cursor) {
                cursorEm(linhaDe(t, "a"))
                compare(linhaDe(t, "a").texto, "0")
            }
            if (d.enter)
                linhaDe(t, "a").confirmado()
            if (d.sai) {
                cursorEm(localizar("Frete pago à parte", t))
                compare(linhaDe(t, "a").texto, "0", "a pessoa ainda vê o que digitou")
            }
            janela.avisos = []
            sairDaCompra(t, d.esc)
            compare([janela.voltas, janela.perguntas], [0, 0], "a pessoa vê a recusa antes de sair")
            // O clique na seta tira o cursor do campo antes, e a nota recusa a linha dele ali: essa frase é a do digitar, e a da
            // saída vem depois. Com uma recusada, as duas são iguais, e o aviso igual não repete.
            const daLinha = id => "Peça " + id + ": Quantas peças vêm em cada unidade da nota? (1 ou mais)"
            const doDigitar = d.esc || d.sai ? [] : [daLinha(d.b ? "b" : "a")]
            compare(janela.avisos, doDigitar.concat([d.b ? variasSemQuantidade(2, "Peça a") : daLinha("a")]), "a saída dá um aviso só")
            compare([linhaDe(t, "a").texto, linhaDe(t, "b").texto], ["12", "12"], "o campo mostra o que está na nota")
            compare(Api.compraGravada.itens.map(it => it.fator), ["12", "12"])
            compare(t.quantidades, {})
            janela.avisos = []
            sairDaCompra(t, d.esc)
            compare(janela.avisos, [])
            compare([janela.voltas, janela.titulo], d.gerente ? [0, "Manter trabalho guardado e voltar?"] : [1, ""], "na vez seguinte, sai")
        }
        // Uma linha recusada e outra mudança com o cursor: a seta e o Esc terminam igual. Se a mudança entra na nota, a linha
        // recusada volta junto e a pessoa sai; se a nota recusa também o frete, ela fica, e a vez seguinte pergunta por ele.
        function test_compra_recusada_com_outra_mudanca_data() {
            return comSetaEEsc([{tag:"outra-linha-certa", b:"30", ficam:["12", "30"], sai:true}, {tag:"frete-certo", frete:"35", ficam:["12", "12"], sai:true},
                                {tag:"frete-recusado", frete:"9", recusar:true, ficam:["12", "12"]},
                                {tag:"do-lembrete", lembrete:{a:"0"}, frete:"35", ficam:["12", "12"], sai:true}])
        }
        function test_compra_recusada_com_outra_mudanca(d) {
            const t = duasLinhas(d.gerente || d.lembrete ? lembreteCom(d.lembrete || {}, d.gerente) : {}), frete = localizar("Frete pago à parte", t)
            if (!d.lembrete) {
                cursorEm(linhaDe(t, "a"))
                editar(linhaDe(t, "a"), "0")
            }
            cursorEm(d.b ? linhaDe(t, "b") : frete)
            editar(d.b ? linhaDe(t, "b") : frete, d.b || d.frete)
            Api.fretesRecusados = d.recusar ? ["9"] : []
            sairDaCompra(t, d.esc)
            compare(janela.voltas + janela.perguntas, d.sai ? 1 : 0)
            const invalida = "Peça a: a quantidade digitada (0) não pode ser usada e continua como está na nota: 12."
            compare(janela.avisos.filter(a => a === invalida).length, d.lembrete ? 1 : 0)
            tryVerify(() => linhaDe(t, "a").texto === d.ficam[0] && linhaDe(t, "b").texto === d.ficam[1])
            compare(Api.compraGravada.itens.map(it => it.fator), d.ficam)
            if (d.frete)
                compare([frete.texto, Api.compraGravada.freteExtra], d.recusar ? ["9", undefined] : ["35", "35"], "o frete não some")
            if (d.sai)
                return
            verify(janela.avisos.includes("Frete recusado"), "a recusa do frete também é dita")
            verify(janela.avisos.indexOf("Peça a: Quantas peças vêm em cada unidade da nota? (1 ou mais)", 1) > 0, "a recusa da quantidade aparece de novo")
            compare(janela.perguntasManter, 0)
            sairDaCompra(t, d.esc)
            compare(d.gerente ? janela.perguntasManter : janela.perguntas, 1)
            verify(janela.mensagem.indexOf(d.gerente ? "O frete que você digitou e ainda não está na nota será perdido." : "o frete digitado") >= 0, janela.mensagem)
        }
        // Nota longa: a linha recusada já rolou para fora da vista. A seta e o Esc ainda param uma vez, e o aviso diz de que
        // peça é; com várias recusadas, um aviso só, com quantas são e o nome da primeira da nota.
        function test_compra_recusada_fora_da_vista_data() {
            return comSetaEEsc([{tag:"uma", recusadas:["p1"]}, {tag:"duas", recusadas:["p1", "p2"]},
                                {tag:"seis", recusadas:["p5", "p3", "p1", "p2", "p6", "p4"]}])
        }
        function test_compra_recusada_fora_da_vista(d) {
            const t = duasLinhas(d.gerente ? lembreteCom({}, true) : {}, Array.from({length:60}, (_, i) => "p" + i))
            const invalida = id => "Peça " + id + ": Quantas peças vêm em cada unidade da nota? (1 ou mais)"
            const itens = procurar(t, i => i.count === 60 && typeof i.positionViewAtEnd === "function")
            for (const id of d.recusadas) {
                itens.positionViewAtIndex(Number(id.slice(1)), ListView.Contain)
                tryVerify(() => !!itens.itemAtIndex(Number(id.slice(1))))
                cursorEm(linhaDe(t, id))
                editar(linhaDe(t, id), "0")
                linhaDe(t, id).confirmado()
            }
            compare([...new Set(janela.avisos)], d.recusadas.map(invalida), "a recusa já diz a peça")
            cursorEm(localizar("Frete pago à parte", t))
            itens.positionViewAtEnd()
            tryVerify(() => d.recusadas.every(id => !itens.itemAtIndex(Number(id.slice(1)))), 5000, "as linhas saíram da vista")
            janela.avisos = []
            sairDaCompra(t, d.esc)
            compare([janela.voltas, janela.perguntas, janela.avisos],
                    [0, 0, [d.recusadas.length > 1 ? variasSemQuantidade(d.recusadas.length, "Peça p1") : invalida("p1")]])
            janela.avisos = []
            sairDaCompra(t, d.esc)
            compare(janela.avisos, [])
            compare([janela.voltas, janela.titulo], d.gerente ? [0, "Manter trabalho guardado e voltar?"] : [1, ""], "na vez seguinte, sai")
        }
        // Duas linhas com a mesma descrição: o aviso igual não repete, e a pessoa saberia de uma só. O aviso conta as duas, também
        // com uma parte vinda do lembrete.
        function test_compra_recusadas_com_o_mesmo_nome_data() {
            return comSetaEEsc([{tag:"digitadas"}, {tag:"lembrete-e-digitada", lembrete:{a:"0", b:"0"}}])
        }
        function test_compra_recusadas_com_o_mesmo_nome(d) {
            const t = duasLinhas(d.lembrete || d.gerente ? lembreteCom(d.lembrete || {}, d.gerente) : {}, ["a", "b", "c"])
            const nota = Api.chamar("compra_abrir", {id:"n"}).dados
            nota.itens.forEach(it => it.descricao = "Filtro de óleo")
            Api.compraGravada.itens = nota.itens
            t.trocarCompra(nota)
            tryVerify(() => linhaDe(t, "b").texto === (d.lembrete ? "0" : "12"))
            for (const id of d.lembrete ? ["c"] : ["a", "c"]) {
                cursorEm(linhaDe(t, id))
                editar(linhaDe(t, id), "0")
            }
            if (!d.lembrete)
                cursorEm(localizar("Frete pago à parte", t))
            janela.avisos = []
            sairDaCompra(t, d.esc)
            compare([janela.voltas, janela.perguntas], [0, 0], "a pessoa vê a recusa antes de sair")
            // Com o cursor na linha digitada, o clique na seta grava antes (as duas do lembrete voltam, a dela é recusada), e
            // a saída repete a frase dela, que o aviso não mostra de novo.
            const daLinha = "Filtro de óleo: Quantas peças vêm em cada unidade da nota? (1 ou mais)"
            compare(janela.avisos, !d.lembrete ? [variasSemQuantidade(2, "Filtro de óleo")]
                                   : d.esc ? [variasSemQuantidade(3, "Filtro de óleo")]
                                   : [variasSemQuantidade(2, "Filtro de óleo"), daLinha, daLinha])
            compare(Api.compraGravada.itens.map(it => it.fator), ["12", "12", "12"])
            compare(janela.tipoDoAviso, "erro", "com uma recusada agora, o aviso espera o clique")
            for (const id of ["a", "b", "c"])
                compare(linhaDe(t, id).texto, "12")
        }
        // A primeira é a da nota, e não a que a nota recusou primeiro.
        function test_compra_recusadas_diz_a_primeira_da_nota() {
            const t = duasLinhas(lembreteCom({b:"0"}), ["a", "b", "c"])
            for (const id of ["a", "c"]) {
                cursorEm(linhaDe(t, id))
                editar(linhaDe(t, id), "0")
            }
            janela.avisos = []
            sairDaCompra(t, true)
            compare([janela.voltas, janela.avisos], [0, [variasSemQuantidade(3, "Peça a")]])
        }
        // O lembrete com muitas quantidades que a nota não aceita: outra ação vale, com um aviso só.
        function test_compra_lembrete_com_muitas_invalidas() {
            const t = duasLinhas(lembreteCom({p7:"0", p2:"0", p3:"0", p9:"0", p5:"0", p4:"0"}), Array.from({length:12}, (_, i) => "p" + i))
            t.gravar(0, {acao:"ignorar"})
            compare(Api.compraGravada.itens[0].acao, "ignorar", "a ação vale na primeira vez")
            compare([janela.avisos, janela.tipoDoAviso], [[variasSemQuantidade(6, "Peça p2")], "info"])
            compare(t.quantidades, {})
        }
        // O lembrete trouxe uma quantidade que a nota não aceita, numa linha que a pessoa nem vê: o Lançar para e diz a peça.
        function test_compra_lancar_nota_longa_diz_a_peca() {
            const t = duasLinhas(lembreteCom({p50:"0"}), Array.from({length:60}, (_, i) => "p" + i))
            t.lancar()
            compare([janela.perguntas, janela.avisos], [0, ["Peça p50: Quantas peças vêm em cada unidade da nota? (1 ou mais)"]])
            t.lancar()
            compare(janela.perguntas, 1, "a quantidade voltou ao que está na nota, e o Lançar segue")
        }
        // No Qt 6.8.3 (o dos pacotes), a mesma chave que sai e volta muitas vezes ao mesmo objeto derruba o programa.
        function test_compra_recusa_muitas_vezes() {
            const t = duasLinhas({}, Array.from({length:60}, (_, i) => "p" + i))
            const recusarECorrigir = i => {
                t.gravar(i, {fator:"0"})
                verify(t.recusadas["p" + i] !== undefined, "a tela sabe que a quantidade foi recusada")
                t.guardarQuantidade(i, "12")
                compare(t.recusadas, {}, "corrigida, a recusa sai")
            }
            for (let i = 0; i < 60; ++i)
                recusarECorrigir(i)
            for (let i = 0; i < 600; ++i)
                recusarECorrigir(50)
        }
        // Corrigida depois da recusa, ou relida a nota na volta de outra tela, a recusa já passou: a pessoa sai na primeira vez.
        function test_compra_recusada_que_passou_data() { return comSetaEEsc([{tag:"corrigida"}, {tag:"outra-tela", tela:true}]) }
        function test_compra_recusada_que_passou(d) {
            const t = duasLinhas(d.gerente ? lembreteCom({}, true) : {})
            cursorEm(linhaDe(t, "a"))
            editar(linhaDe(t, "a"), "0")
            linhaDe(t, "a").confirmado()
            compare([linhaDe(t, "a").texto, janela.avisos.length], ["0", 1])
            if (d.tela) {
                pilha.push(Qt.createQmlObject("import QtQuick; Item {}", janela), {}, StackView.Immediate)
                Api.compraGravada.itens[1].quantidadePecas = "25"
                pilha.pop(StackView.Immediate)
                tryVerify(() => pilha.currentItem === t)
                wait(50)
            } else {
                editar(linhaDe(t, "a"), "12")
            }
            compare(linhaDe(t, "a").texto, "12")
            janela.avisos = []
            sairDaCompra(t, d.esc)
            compare(janela.avisos, [])
            compare([janela.voltas, janela.titulo], d.gerente ? [0, "Manter trabalho guardado e voltar?"] : [1, ""])
        }
        // O lembrete guardou uma quantidade que a nota não aceita (a queda veio antes de sair do campo). Ela não trava outra
        // ação: o campo volta ao que está na nota, a pessoa fica sabendo, e a ação vale.
        function test_compra_lembrete_invalido_data() {
            const casos = [{tag:"nao-lancar", botao:"Não lançar", acao:"ignorar"}, {tag:"cadastrar-nova", botao:"Cadastrar nova", acao:"nova"},
                           {tag:"frete", frete:"35"}, {tag:"opcao", opcao:true}, {tag:"outra-quantidade", outra:"30"},
                           {tag:"duas-invalidas", botao:"Não lançar", acao:"ignorar", tambem:true},
                           {tag:"no-mesmo-item", botao:"Não lançar", acao:"ignorar", mesmo:true}]
            return [].concat(...casos.map(c => [Object.assign({}, c), Object.assign({}, c, {gerente:true, tag:c.tag + "-gerente"})]))
        }
        function test_compra_lembrete_invalido(d) {
            const t = duasLinhas(lembreteCom(d.tambem ? {a:"0", b:"0"} : {a:"0"}, d.gerente))
            Api.compraGravada.itens[1].acao = d.acao === "nova" ? "ignorar" : "nova"
            t.trocarCompra(Api.chamar("compra_abrir", {id:"n"}).dados)
            tryVerify(() => linhaDe(t, "a").texto === "0")
            const alvo = d.mesmo ? "a" : "b"
            if (d.botao) {
                const l = procurar(t, i => typeof i.desfazerFator === "function" && !!i.item && i.item.id === alvo)
                t.abrirItem(l.ordemDaLinha)
                wait(50)
                mouseClick(procurar(l, i => i.text === d.botao && i.visible && typeof i.clicked === "function"))
            } else if (d.outra) {
                cursorEm(linhaDe(t, "b"))
                editar(linhaDe(t, "b"), d.outra)
                linhaDe(t, "b").confirmado()
            } else if (d.opcao) {
                localizar("Atualizar o preço de revenda pelo % de lucro de cada peça", t).click()
            } else {
                const frete = localizar("Frete pago à parte", t)
                cursorEm(frete)
                editar(frete, d.frete)
                frete.confirmado()
            }
            const nota = Api.compraGravada.itens
            if (d.acao)
                compare(nota.find(it => it.id === alvo).acao, d.acao, "a ação vale na primeira vez")
            if (d.frete)
                compare(Api.compraGravada.freteExtra, d.frete)
            if (d.opcao)
                compare(Api.compraGravada.atualizarPrecos, false)
            const naNota = ["12", d.outra || "12"]
            compare(nota.map(it => it.fator), naNota)
            tryVerify(() => linhaDe(t, "a").texto === naNota[0] && linhaDe(t, "b").texto === naNota[1], 5000, "o campo e a nota mostram o mesmo")
            compare(t.quantidades, {})
            compare(janela.avisos, [d.tambem ? variasSemQuantidade(2, "Peça a")
                                             : "Peça a: a quantidade digitada (0) não pode ser usada e continua como está na nota: 12."])
        }
        // Falta uma decisão do gerente: campo a campo, a oferta do "Ver o registro" aparece uma vez; o Lançar oferece sempre.
        function test_compra_lancar_oferece_o_registro() {
            const t = notaComDoze({rascunhoRecuperado:{resumo:{id:"auto"}, estado:{freteExtra:"10,00", observacoes:"Entrega",
                atualizarPrecos:true, quantidades:{i:"30"}}}})
            Api.recusarCompra = true
            Api.campoRecusado = "requisito:caixas.referencia|x"
            janela.ofertas = 0
            t.gravar(-1, {})
            t.gravar(-1, {})
            compare([janela.ofertas, janela.avisos], [1, ["Outra recusa"]])
            t.lancar()
            compare([janela.ofertas, janela.perguntas, janela.avisos.length], [2, 0, 1], "nada é lançado")
            compare([linhaDaNota(t).texto, Api.compraGravada.itens[0].fator], ["30", "12"])
        }
        function test_compra_lancar_muitas_quantidades() {
            const ids = ["a", "b", "c", "d"], quantidades = {}
            for (const id of ids)
                quantidades[id] = "30"
            Api.compraGravada = {podeLancar:true, ignorados:0, itens:ids.map((id, i) => ({id:id, acao:"nova", peca:null, fator:"12", motivoPendencia:"",
                unidade:"CX", quantidade:"1", quantidadePecas:"12", ordem:i + 1, descricao:"Peça " + id, codigoFornecedor:id}))}
            const t = pilha.push("rustinho/TelaCompra.qml", {compraId:"n", rascunhoRecuperado:{resumo:{id:"auto"}, estado:{freteExtra:"10,00",
                observacoes:"Entrega", atualizarPrecos:true, quantidades:quantidades}}}, StackView.Immediate)
            wait(50)
            t.lancar()
            compare(janela.textoConfirmar, "4 itens entram no estoque; 4 peças novas serão cadastradas; as 4 quantidades que você digitou já estão na nota; "
                    + "os preços de revenda seguem o % de lucro de cada peça.")
            compare(Api.compraGravada.itens.map(it => it.fator), ["30", "30", "30", "30"])
        }
        // A quantidade que está sendo digitada também fica nos Rascunhos (a pausa, o F11, a troca de usuário e a queda).
        function test_compra_quantidade_nos_rascunhos() {
            const {t, c} = compraComQuantidade()
            cursorEm(c)
            editar(c, "12")
            tryCompare(t, "rascunhoId", "auto")
            compare(Api.guardas[0].estado.quantidades, {i:"12"})
            compare(Api.compraGravada.itens[0].fator, "1", "a pausa não grava o que ainda está sendo digitado")
            editar(c, "1")
            compare(t.alterado, false)
            compare(Api.concluidos, ["auto"], "desfeita, o lembrete sai")
            verify(janela.guardarRascunhosDaPilha())
        }
        // O gerente troca de usuário (ou F11, ou fecha) no meio da conferência: o que está com o cursor vai para a nota, e do
        // que falta a tela avisa em vez de perder calada. O que veio no rascunho continua nele.
        function test_compra_conferencia_troca_de_usuario_data() {
            return [
                {tag:"so-abriu", guardou:true},
                {tag:"a-do-rascunho", rascunho:"De quem saiu", guardou:true},
                {tag:"observacao", obs:"Do gerente", guardou:false},
                {tag:"sobre-a-do-rascunho", rascunho:"De quem saiu", obs:"De quem saiu e mais isto", guardou:false},
                {tag:"desfez", rascunho:"De quem saiu", obs:"De quem saiu ", guardou:true},
                {tag:"observacao-guardada", obs:"Do gerente", guardar:true, guardou:true},
                {tag:"quantidade-com-o-cursor", fator:"12", guardou:true, nota:{fator:"12"}},
                {tag:"quantidade-recusada", fator:"0", guardou:false, nota:{fator:"1"}},
                {tag:"quantidade-outra-recusa", fator:"12", recusar:true, guardou:false, nota:{fator:"1"}},
                {tag:"frete-com-o-cursor", frete:"40", guardou:true, nota:{frete:"40"}},
                {tag:"frete-recusado", frete:"40", recusar:true, guardou:false}
            ]
        }
        function test_compra_conferencia_troca_de_usuario(d) {
            Api.compraGravada = {itens:[{id:"i", acao:"nova", peca:null, fator:"1", motivoPendencia:"", unidade:"CX", quantidade:"1",
                                         quantidadePecas:"1", ordem:1, descricao:"Peça", codigoFornecedor:"1"}]}
            // Na pilha, como no programa: guardarRascunhosDaPilha percorre a pilha.
            const t = pilha.push("rustinho/TelaCompra.qml", {compraId:"n", trabalhoDesativadoId:"td", rascunhoRecuperado:{resumo:{id:"orig"},
                estado:{freteExtra:"35", observacoes:d.rascunho || "Entrega", atualizarPrecos:false}}}, StackView.Immediate)
            wait(50)
            if (d.obs)
                editar(localizar(dicaObs, t), d.obs)
            if (d.guardar)
                procurar(t, i => i.text === "Guardar observação" && typeof i.clicked === "function").clicked()
            Api.recusarCompra = !!d.recusar
            const c = d.fator ? linhaDaNota(t) : d.frete ? localizar("Frete pago à parte", t) : null
            if (c) {
                cursorEm(c)
                editar(c, d.fator || d.frete)
            }
            compare(janela.guardarRascunhosDaPilha(), d.guardou)
            compare(Api.guardas, [], "o gerente não guarda por cima do rascunho de quem saiu")
            if (d.nota && d.nota.fator)
                compare(Api.compraGravada.itens[0].fator, d.nota.fator)
            if (d.nota && d.nota.frete)
                compare(Api.compraGravada.freteExtra, d.nota.frete)
            if (d.recusar)
                compare(c.texto, d.fator || d.frete, "continua na tela")
        }
        // Na pausa, a tela diz que o que o gerente digitou ainda não está na nota; desfeito, o aviso sai.
        function test_compra_conferencia_avisa_na_pausa() {
            const {t, c} = compraComQuantidade({trabalhoDesativadoId:"td", rascunhoRecuperado:{resumo:{id:"orig"},
                estado:{freteExtra:"10,00", observacoes:"Entrega", atualizarPrecos:true}}})
            cursorEm(c)
            editar(c, "12")
            tryCompare(t, "rascunhoStatus", "Há mudanças que ainda não estão na nota")
            compare([Api.compraGravada.itens[0].fator, Api.guardas.length], ["1", 0], "a pausa não grava o que ainda está sendo digitado")
            editar(c, "1")
            tryCompare(t, "rascunhoStatus", "")
            compare(t.rascunhoFalhou, false)
        }
        // A saída pelo Esc diz tudo o que o gerente digitou e a nota não tem.
        function test_compra_conferencia_diz_o_que_se_perde() {
            const {t, c} = compraComQuantidade({trabalhoDesativadoId:"td", rascunhoRecuperado:{resumo:{id:"orig"},
                estado:{freteExtra:"10,00", observacoes:"Entrega", atualizarPrecos:true}}})
            editar(localizar(dicaObs), "Do gerente")
            Api.recusarCompra = true
            cursorEm(c)
            editar(c, "12")
            janela.seguraManter = true
            t.aoEsc()
            compare(janela.titulo, "Voltar sem guardar as alterações?")
            compare(janela.mensagem, "O trabalho original continuará guardado nos Rascunhos. A quantidade que você digitou e ainda não está "
                    + "na nota será perdida. A observação que você digitou e não guardou será perdida. O que já foi gravado continua na nota, "
                    + "em Compras.")
            compare(c.texto, "12")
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
            let fez = "", desistiu = false
            janela.requestActivate()
            tryCompare(janela, "active", true)
            dialogoReal.prepararPergunta("Descartar?", "", "Descartar", () => { fez = "descartar" }, "perigo")
            dialogoReal.textoOutro = d.outro
            dialogoReal.aoOutro = () => { fez = "outro" }
            dialogoReal.aoDesistir = () => { desistiu = true }
            dialogoReal.open()
            tryVerify(() => dialogoReal.opened)
            if (d.tecla)
                keyClick(d.tecla)
            keyClick(Qt.Key_Return)
            compare(fez, d.fez)
            // Só com o vermelho, a pergunta nasce na seta (024, 05 §8): o Enter volta, sem fazer nada.
            tryVerify(() => !dialogoReal.opened)
            compare(desistiu, d.fez === "")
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
            passar(700)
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
            // Dev4: a pílula e o campo ficam em fileiras diferentes.
            return procurar(raiz, i => i.rotulo === nome && i.prefixo === "R$" && i.entrada)
        }
        function abrirPagamento(t) {
            t.abrirReceber()
            tryVerify(() => !!campoForma(t.Overlay.overlay, "Dinheiro"))
            tryCompare(campoForma(t.Overlay.overlay, "Dinheiro"), "texto", "10,00")
        }
        function test_c11_completar_forma() {
            Api.calcularFalta=true
            const t=vendaComPagamento()
            abrirPagamento(t)
            const dinheiro=campoForma(t.Overlay.overlay,"Dinheiro")
            const pix=campoForma(t.Overlay.overlay,"Pix")
            editar(dinheiro,"4,25")
            const botao=procurar(t.Overlay.overlay,i=>i.text==="Pix" && typeof i.clicked==="function")
            botao.clicked()
            compare(pix.texto,"5,75")
            compare(dinheiro.texto,"4,25")
            editar(pix,"3,75")
            procurar(t.Overlay.overlay,i=>i.text==="Dinheiro" && typeof i.clicked==="function").clicked()
            compare(dinheiro.texto,"6,25")
            compare(pix.texto,"3,75")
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
            // 023: a frase fica só dentro do Receber, junto do pagamento a acertar; não vira também um aviso.
            verify(!janela.avisos.some(m => m.indexOf("vale-troca guardado não está mais disponível") >= 0),
                   "o recado do vale saiu duas vezes: " + JSON.stringify(janela.avisos))
            // Ressalva da v5: o aviso de que o vale guardado sumiu aparece dentro do Receber (receber.erro).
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
            passar(700)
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
        function test_tel02_f2_confirma_campo_atual() {
            Api.calcularCarrinho = true
            const t = vendaComPagamento()
            janela.requestActivate()
            tryVerify(() => janela.active)
            const lista = procurar(t, i => i.objectName === "listaDoCarrinho")
            tryVerify(() => !!lista.itemAtIndex(0))
            const campo = procurar(lista.itemAtIndex(0), i => i.sufixo === "UN" && i.entrada !== undefined)
            verify(!!campo)
            campo.entrada.forceActiveFocus()
            tryVerify(() => campo.entrada.activeFocus)
            campo.texto = "2"
            compare(t.carrinho[0].quantidade, "1")
            keyClick(Qt.Key_F2)
            tryVerify(() => !!campoForma(t.Overlay.overlay, "Dinheiro"))
            compare(t.carrinho[0].quantidade, "2")
            compare(campoForma(t.Overlay.overlay, "Dinheiro").texto, "20,00")
        }
        function test_c14_mecanico_padrao() {
            janela.estado={usuario:{id:"u",gerente:false}}
            const t=abrir("Ordem")
            compare(t.entrada().mecanicoId,"u")
        }
        function test_tel03_numero_da_ordem() {
            janela.estado={usuario:{id:"u",gerente:false},loja:"Oficina & Peças"}
            Api.ordemTeste = {situacao:"pronta", telefone:"+55 00 00000-0001",
                calculo:{itens:[], total:"0,00", numeroWhatsapp:"5500000000001"}}
            const t = abrir("Ordem", {osId:"o"})
            tryCompare(t, "situacao", "pronta")
            t.whatsapp()
            compare(janela.enderecoTeste.split("?")[0], "https://wa.me/5500000000001")
            verify(decodeURIComponent(janela.enderecoTeste.split("?text=")[1]).includes("Aqui é da Oficina & Peças."))
        }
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
                passar(700)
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
                // O núcleo de mentira recusou: a venda não foi concluída, e o aviso continua valendo.
                verify(aviso(t), "a venda não saiu, o aviso fica")
                if (!d.gerente)
                    compare(t.coletarRetrato().pagamentoEmEdicao.total, "10,00", "e o rascunho avisa de novo")
            } else {
                compare(janela.titulo, "", "sem troco, não pergunta: se falta, o núcleo recusa")
                compare(aviso(t), muda)
            }
            compare(Api.gravados.length, n + 1)
            compare(Api.gravados[n].cmd, "venda_concluir")
        }
        // A venda que não foi concluída depois da resposta (o carrinho não pôde ser guardado, o Pix a mais recusado) pergunta
        // de novo na próxima vez, e o rascunho continua avisando.
        function test_venda_troco_pergunta_de_novo_data() {
            const falhas = [{tag:"nucleo-recusa", dinheiro:"4", pix:"6"}, {tag:"nao-guardou", dinheiro:"4", pix:"6", semGuardar:true},
                            {tag:"pix-a-mais", dinheiro:"", pix:"10"}]
            return [].concat(...falhas.map(f => [false, true].map(g => Object.assign({}, f, {gerente:g, tag:f.tag + (g ? "-gerente" : "")}))))
                     .filter(d => !(d.semGuardar && d.gerente))
        }
        function test_venda_troco_pergunta_de_novo(d) {
            const texto = "O total da venda mudou de R$ 10,00 para R$ 6,00 depois que este pagamento foi preenchido. Confira o valor de cada forma."
            const avisos = t => {
                const a = procurar(t.Overlay.overlay, i => i.ehAviso === true && i.visible && typeof i.text === "string" && i.text.indexOf(texto) === 0)
                return a ? a.text.split("\n") : []
            }
            Api.calcularFalta = true
            let t = vendaComPagamento()
            abrirPagamento(t)
            editar(campoForma(t.Overlay.overlay, "Dinheiro"), d.dinheiro)
            editar(campoForma(t.Overlay.overlay, "Pix"), d.pix)
            verify(janela.guardarRascunhosDaPilha())
            const estado = JSON.parse(JSON.stringify(Api.guardas[Api.guardas.length - 1].estado))
            pilha.clear(StackView.Immediate)
            wait(50)
            Api.guardas = []
            Api.totalVenda = "6,00"
            Api.regraDoTroco = true
            janela.seguraManter = true
            t = vendaComPagamento({trabalhoDesativadoId:d.gerente ? "td" : "", rascunhoRecuperado:{resumo:{id:"orig", resumoSha256:"r"}, estado:estado}})
            tryVerify(() => !!campoForma(t.Overlay.overlay, "Dinheiro"))
            const concluir = () => procurar(t.Overlay.overlay, i => i.text === "Concluir venda" && typeof i.clicked === "function").clicked()
            for (let vez = 1; vez <= 2; vez++) {
                const antes = Api.gravados.length
                janela.titulo = ""
                concluir()
                compare(janela.titulo, "Dar R$ 4,00 de troco?", "pergunta " + vez)
                compare(Api.gravados.length, antes, "nada sai sem a resposta")
                Api.recusarGuarda = !!d.semGuardar
                janela.aoManter()
                Api.recusarGuarda = false
                compare(Api.gravados.length, antes + (d.semGuardar ? 0 : 1))
                compare(avisos(t), [texto, d.semGuardar ? "Não foi possível guardar o carrinho."
                                           : d.dinheiro ? "Sem resposta" : "Pagamento a mais só em dinheiro (para dar troco)."])
                if (!d.gerente)
                    compare(t.coletarRetrato().pagamentoEmEdicao.total, "10,00", "o rascunho avisa de novo")
            }
            // Quando passa, conclui uma vez só.
            Api.aceitaBaixa = true
            if (!d.dinheiro)
                procurar(t.Overlay.overlay, i => i.text === "Dinheiro" && typeof i.clicked === "function").clicked()
            const antes = Api.gravados.length
            janela.titulo = ""
            concluir()
            compare(janela.titulo, d.dinheiro ? "Dar R$ 4,00 de troco?" : "", "com o valor acertado não pergunta")
            if (d.dinheiro)
                janela.aoManter()
            compare(Api.gravados.length, antes + 1)
            compare(t.carrinho, [])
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

def trecho(main, comeco):
    """Do começo dado até a chave que fecha a primeira que ele abre."""
    inicio=main.index(comeco)
    nivel=1
    fim=main.index("{",inicio)+1
    while nivel:
        nivel += (main[fim]=="{") - (main[fim]=="}")
        fim+=1
    return main[inicio:fim]

def cena(main):
    funcs=['        property int entrou: 0\n        property bool telaEntrando: false\n        property bool voltarDepoisDeEntrar: false',
           trecho(main,"    function entrando(").replace("function entrando(f) {","function entrando(f) { entrou++; if (!testarPilha) return;"),
           trecho(main,"    function voltar(").replace("function voltar(", "function voltarDeVerdade("),
           trecho(main,"    function abrir(").replace("function abrir(", "function abrirDeVerdade(")
               .replace("Qt.resolvedUrl(tela", 'Qt.resolvedUrl("rustinho/" + tela')]
    funcs.append(trecho(main, "    readonly property var telas: (") + ")")
    funcs.append(trecho(main, "    function trocarPara(")
                 .replace("Qt.resolvedUrl(tela", 'Qt.resolvedUrl("rustinho/" + tela'))
    funcs.append(trecho(main, "    function fecharJanelinhas(").replace("dialogo.", "dialogoReal."))
    funcs.append(trecho(main, "    function encerrarApertosDaTela("))
    funcs.append(trecho(main, "    function rolarAteItem(").replace("function rolarAteItem(", "function rolarDaJanela("))
    funcs.append(trecho(main, "    function chamarGerente(").replace("function chamarGerente(","function gravarComGerente("))
    funcs.append(trecho(main, "    function comGerente(").replace("function comGerente(","function consultaReal("))
    for nome in ("abrirTelaDoTrabalho","retomarTrabalhoDesativado","descartarTrabalhoDesativado",
                 "formaErradaGerente","guardarJanelinhas","guardarRascunhosDaPilha","telaComRascunhoNaPilha","ehReferenciaInconsistente","oferecerReferencia",
                 "janelinhaViva","classe","componente","confirmarSaidaTrabalhoDesativado","confirmarDescarteOuAnotar",
                 "guiar","pedirAli","levarNaGuia","comecarGuia","guiaOrientar","concluirGuia","finalizarRetornoGuia","calarGuia","dizerOFimDaGuia","mostrarFimDaGuia",
                 "apontarBotao","acabarFimDaGuia","lerCursor","devolverCursor","_pertenceATela","depoisDaTroca","abandonarGuia"):
        func = trecho(main, "    function "+nome+"(")
        if nome == "confirmarDescarteOuAnotar":  # a cena tem a de mentira; esta abre a janelinha de verdade
            func = func.replace("function " + nome, "function perguntarDeVerdade").replace("dialogo.", "dialogoReal.")
        if nome == "guiar":
            func = func.replace("function guiar(", "function guiarDeVerdade(")
        funcs.append(func)
    funcs.append(re.search(r"^    function botaoAVista\(.*\}$", main, re.M).group(0))
    pergunta = trecho(main, "    PerguntaMotivo {\n        id: perguntaDescartarDesativado")
    return CENA.replace("PERGUNTA_DESCARTE_DESATIVADO", pergunta).replace("REQUISITO_DO_CAIXA", trecho(main, '        "caixa.aberto": {')).replace("        function retornar()", "\n".join(funcs)+"\n        function retornar()")

def suite(raiz):
    fontes = {p.name: p.read_text(encoding="utf-8") for p in (raiz / "app/qml").glob("*.qml")}
    # TEL-20. Cada tela monta o próprio retrato. Só o registro comum envia a gravação.
    for tela in ("TelaOrdem", "TelaPessoa", "TelaReceber", "TelaVender"):
        fonte = fontes[tela + ".qml"]
        if 'Api.chamar("trabalho_guardar"' in fonte or 'RascunhoDaTela.Registro {' not in fonte:
            raise ValueError("Gravação de rascunho fora do registro comum em " + tela)
    fontes["TelaOrdem.qml"] = fontes["TelaOrdem.qml"].replace("Qt.openUrlExternally(", "ApplicationWindow.window.registrarEndereco(")
    for nome in ("Tema", "Paleta019", "ServicosDaTela"):
        fontes[nome + ".qml"] = (raiz / "app/base" / (nome + ".qml")).read_text(encoding="utf-8")
    # O qmltestrunner não incorpora os recursos da montagem do programa.
    for pasta in ("icone", "fontes"):
        local = (raiz / "app" / pasta).resolve().as_uri() + "/"
        for arquivo, texto in fontes.items():
            fontes[arquivo] = texto.replace(f"qrc:/qt/qml/rustinho/{pasta}/", local)
    fontes["Api.qml"] = API
    # Respostas da ponte para os textos da prova. As contas reais são testadas em ponte.rs.
    fontes["Sistema.qml"] = """pragma Singleton
import QtQuick
QtObject {
    function conferir_campo(tipo,texto) {
        if(tipo==="gtin") return texto==="789-1234567895"
        if(tipo==="percentual_positivo") return texto==="2,5%" || texto==="50,00"
        return tipo==="dinheiro_positivo" && ["0,01","10,00","15,00","20,00"].includes(texto)
    }
    function sugerir_vale(saldo,total) {
        if(saldo==="80,00" && total==="0,00") return JSON.stringify({vale:"0,00",dinheiro:""})
        if(saldo==="2.50" && total==="10,00") return JSON.stringify({vale:"2,50",dinheiro:"7,50"})
        throw new Error("Faltou resposta de teste para o vale")
    }
}"""
    modulo = ["module rustinho"]
    for arq in sorted(fontes):
        tipo = arq[:-4]
        unico = "singleton " if tipo in ("Tema", "ServicosDaTela", "Api", "Sistema") else ""
        modulo.append(f"{unico}{tipo} 1.0 {arq}")
    fontes["qmldir"] = "\n".join(modulo) + "\n"
    prova = cena(fontes["Main.qml"]).replace("PASTA_FOTOS_BALCAO", json.dumps(os.environ.get("RUSTINHO_FOTOS", "")))
    return {"tst_prova.qml": prova, **{"rustinho/" + k: v for k, v in fontes.items()}}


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
